//! Words, lines, text and pictures of the pages of a PDF (feature `pdf`; pictures need
//! `pdf-render`).
//!
//! A [`Document`] reads only the pages it is asked for. [`Document::words`] gives the input of
//! [`crate::table::extract`] and [`crate::drawing::read`], [`Document::text`] what a person or a
//! model reads and quotes, `Document::render` a picture, and [`Document::files`] the files that the
//! PDF carries.
//!
//! Pages are interpreted with `hayro-interpret`. Every glyph with a Unicode value becomes a
//! character from its origin to its advance, and characters on one baseline are joined into words
//! where the gap between them is small.
//!
//! What a page asks for is counted before it is interpreted, against one budget for each call, and
//! a page beyond it is [`PdfError::TooMuch`]: a file of a few kilobytes can ask for any amount of
//! work. [`Limits`] sets the budget of a [`Document`].
//!
//! Damaged files can make the interpreter panic. That is caught and is [`PdfError::Damaged`], where
//! panics unwind: not in WebAssembly, and not in a program that is built with `panic = "abort"`. The
//! panic hook of the program still hears of it.

#[cfg_attr(
    not(feature = "pdf-render"),
    allow(dead_code, reason = "tiles, masks and images cost only pictures")
)]
mod budget;
mod files;
mod read;
#[cfg(feature = "pdf-render")]
mod render;

use std::fmt;
use std::ops::RangeInclusive;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use hayro_interpret::hayro_syntax::page::Page as PdfPage;
use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use hayro_interpret::kurbo::{Affine, Rect};
use hayro_interpret::{Context, InterpreterCache, InterpreterSettings, interpret_page};

use crate::table::Page;
use budget::Budget;
use read::Collector;

pub use budget::Limits;
pub use files::{EmbeddedFile, MAX_FILE_BYTES};
pub use hayro_interpret::hayro_syntax::PdfData;
#[cfg(feature = "pdf-render")]
pub use render::{MAX_PAGE_SIDE, MAX_SIDE, Picture};

/// The most pages of a document. The longest manuals have some thousand.
pub const MAX_PAGES: usize = 20_000;

/// Why a PDF, or a page of it, does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PdfError {
    /// The bytes are not a PDF, or one too damaged to open.
    NotPdf,
    /// It needs a password.
    Encrypted,
    /// It has no pages.
    NoPages,
    /// It has more than [`MAX_PAGES`].
    TooManyPages {
        /// How many it has.
        count: usize,
    },
    /// There is no page of this number.
    NoPage {
        /// The number asked for.
        page: usize,
        /// How many pages the document has.
        count: usize,
    },
    /// The page draws far more than that of any document.
    TooMuch {
        /// Its number.
        page: usize,
    },
    /// The page is damaged so that it cannot be read.
    Damaged {
        /// Its number.
        page: usize,
    },
    /// The contents of a file that the PDF carries cannot be read.
    BadFile {
        /// The name of the file.
        name: String,
    },
    /// A file that the PDF carries is larger than [`MAX_FILE_BYTES`], or could be.
    FileTooLarge {
        /// The name of the file.
        name: String,
    },
    /// The view that was asked for cannot be drawn, and why.
    View(String),
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPdf => f.write_str("the file is not a readable PDF"),
            Self::Encrypted => f.write_str("the PDF is protected by a password"),
            Self::NoPages => f.write_str("the PDF has no pages"),
            Self::TooManyPages { count } => {
                write!(f, "the PDF has {count} pages, more than {MAX_PAGES}")
            }
            Self::NoPage { page, count } => {
                write!(f, "the PDF has no page {page}: its pages are 1 to {count}")
            }
            Self::TooMuch { page } => write!(f, "page {page} draws too much to be read"),
            Self::Damaged { page } => write!(f, "page {page} is damaged and cannot be read"),
            Self::BadFile { name } => write!(f, "the attached file {name} cannot be read"),
            Self::FileTooLarge { name } => write!(
                f,
                "the attached file {name} is too large: it can have {} MiB at most",
                MAX_FILE_BYTES >> 20
            ),
            Self::View(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for PdfError {}

impl From<PdfError> for crate::Error {
    fn from(e: PdfError) -> Self {
        Self::Parse(format!("PDF: {e}"))
    }
}

/// The text of a page, in two orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText {
    /// The page's number, from 1.
    pub page: usize,
    /// Line by line across the page, whatever the order the file draws it in, so that a row of a
    /// table is a line. The lines of columns of prose stand side by side. Turned text is last.
    pub rows: String,
    /// In the order the file draws it: usually column after column in prose, and in a table
    /// whatever the program that wrote it did.
    pub drawn: String,
}

/// The text with single blanks between its words.
pub fn single_spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

impl PageText {
    /// Whether the page has no text, as when it is scanned.
    pub fn is_empty(&self) -> bool {
        self.rows.trim().is_empty() && self.drawn.trim().is_empty()
    }

    /// The text in drawing order first, then in rows if that gives a different reading.
    pub fn text_orders(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.drawn.as_str())
            .chain((self.rows != self.drawn).then_some(self.rows.as_str()))
    }

    /// Whether the page says `quote`, in either order, whatever the blanks and line ends are.
    pub fn contains(&self, quote: &str) -> bool {
        let quote = single_spaced(quote);
        !quote.is_empty()
            && self
                .text_orders()
                .any(|t| single_spaced(t).contains(&quote))
    }
}

/// An open PDF. Pages are numbered from 1.
pub struct Document {
    pdf: Pdf,
    limits: Limits,
    // Stream numbers are local to a document. Keep its identity without retaining its bytes.
    file_owner: Arc<()>,
}

/// The result of `read`, or `None` when it panics. What it worked on may be half done then.
fn guarded<T>(read: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(read)).ok()
}

impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Document({} pages)", self.page_count())
    }
}

impl Document {
    /// Opens a PDF without reading its pages. A `Vec<u8>` or a shared `Arc<Vec<u8>>` will do.
    ///
    /// # Errors
    /// When the bytes are not a PDF that can be opened, or it has no pages or too many.
    pub fn open(bytes: impl Into<PdfData>) -> Result<Self, PdfError> {
        let bytes = bytes.into();
        let opened = guarded(|| {
            let pdf = Pdf::new(bytes)?;
            let count = pdf.pages().len();
            Ok((pdf, count))
        });
        let opened = opened.ok_or(PdfError::NotPdf)?;
        let (pdf, count) = opened.map_err(|e| match e {
            LoadPdfError::Decryption(_) => PdfError::Encrypted,
            LoadPdfError::Invalid => PdfError::NotPdf,
        })?;
        match count {
            0 => Err(PdfError::NoPages),
            count if count > MAX_PAGES => Err(PdfError::TooManyPages { count }),
            _ => Ok(Self {
                pdf,
                limits: Limits::default(),
                file_owner: Arc::new(()),
            }),
        }
    }

    /// Sets what every call may cost from now on.
    ///
    /// ```
    /// use footprint_tools::pdf::{Document, Limits, PdfError};
    ///
    /// # fn upload(bytes: Vec<u8>) -> Result<String, PdfError> {
    /// let mut limits = Limits::default();
    /// limits.page_bytes = 16_000_000;
    /// limits.items = 500_000;
    /// let document = Document::open(bytes)?.with_limits(limits);
    /// # Ok(document.text(1)?.rows)
    /// # }
    /// ```
    #[must_use]
    pub fn with_limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// How many pages it has.
    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    fn page(&self, page: usize) -> Result<&PdfPage<'_>, PdfError> {
        let count = self.page_count();
        (page.checked_sub(1))
            .and_then(|i| self.pdf.pages().get(i))
            .ok_or(PdfError::NoPage { page, count })
    }

    /// The upright words and the coloured lines of a page.
    ///
    /// # Errors
    /// [`PdfError::NoPage`], [`PdfError::TooMuch`] and [`PdfError::Damaged`].
    pub fn words(&self, page: usize) -> Result<Page, PdfError> {
        let read = Reading::new(self).page(page)?;
        Ok(read.page(page as u32))
    }

    /// The words of several pages, which share one budget. Pages behind the last one are left out;
    /// the first has to exist. The other pages of the document cost nothing.
    ///
    /// # Errors
    /// As [`Document::words`].
    pub fn pages(&self, pages: RangeInclusive<usize>) -> Result<Vec<Page>, PdfError> {
        self.page(*pages.start())?;
        let mut reading = Reading::new(self);
        (*pages.start()..=(*pages.end()).min(self.page_count()))
            .map(|n| Ok(reading.page(n)?.page(n as u32)))
            .collect()
    }

    /// The words of a page and of up to `more` behind it, which share one budget, and why some of
    /// those behind it do not read.
    pub(crate) fn page_and_behind(
        &self,
        page: usize,
        more: usize,
    ) -> Result<(Vec<Page>, Vec<PdfError>), PdfError> {
        let mut reading = Reading::new(self);
        let mut pages = vec![reading.page(page)?.page(page as u32)];
        let mut unread = Vec::new();
        for n in (page + 1..=self.page_count()).take(more) {
            match reading.page(n) {
                Ok(read) => pages.push(read.page(n as u32)),
                Err(e) => unread.push(e),
            }
        }
        Ok((pages, unread))
    }

    /// The text of a page.
    ///
    /// # Errors
    /// As [`Document::words`].
    pub fn text(&self, page: usize) -> Result<PageText, PdfError> {
        Reading::new(self).text(page)
    }

    /// The text of every page from the first, read as it is asked for. The pages share one budget,
    /// so that a search through a document ends; nothing follows an error.
    pub fn texts(&self) -> impl Iterator<Item = Result<PageText, PdfError>> + '_ {
        let mut reading = Some(Reading::new(self));
        (1..=self.page_count()).map_while(move |page| {
            let text = reading.as_mut()?.text(page);
            if text.is_err() {
                reading = None;
            }
            Some(text)
        })
    }

    /// Reads the text of pages in any order, against one budget for all of them: for a caller that
    /// keeps what it has read and needs only the rest.
    pub fn reader(&self) -> Reader<'_> {
        Reader(Reading::new(self))
    }

    /// The upright text in the top `part` of a page, from 0 to 1, where a datasheet names its
    /// parts. What stands far apart on a line, as a part number and a title, is on lines of its own.
    ///
    /// # Errors
    /// As [`Document::words`].
    pub fn header_text(&self, page: usize, part: f64) -> Result<String, PdfError> {
        let height = f64::from(self.page(page)?.render_dimensions().1);
        let read = Reading::new(self).page(page)?;
        Ok(read.header(height * part))
    }
}

/// Reads the text of a document's pages against one budget; see [`Document::reader`].
pub struct Reader<'a>(Reading<'a>);

impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Reader({:?})", self.0.document)
    }
}

impl Reader<'_> {
    /// The text of a page.
    ///
    /// # Errors
    /// As [`Document::words`].
    pub fn text(&mut self, page: usize) -> Result<PageText, PdfError> {
        self.0.text(page)
    }
}

/// Reads pages of a document against one budget.
struct Reading<'a> {
    document: &'a Document,
    budget: Budget<'a>,
    /// Characters and points it may still keep.
    room: usize,
    cache: InterpreterCache<'a>,
}

impl<'a> Reading<'a> {
    fn new(document: &'a Document) -> Self {
        let limits = document.limits;
        Self {
            document,
            budget: Budget::new(limits),
            room: limits.items,
            cache: InterpreterCache::new(),
        }
    }

    fn page(&mut self, page: usize) -> Result<Collector, PdfError> {
        let read = guarded(|| self.interpreted(page));
        read.unwrap_or_else(|| {
            // What was kept of its fonts and forms may be half done.
            self.cache = InterpreterCache::new();
            Err(PdfError::Damaged { page })
        })
    }

    fn interpreted(&mut self, page: usize) -> Result<Collector, PdfError> {
        let sheet = self.document.page(page)?;
        let too_much = PdfError::TooMuch { page };
        self.budget.page(sheet).ok_or(too_much.clone())?;
        #[cfg(test)]
        tests::panic_if_asked();
        // The initial transform puts the page's top left at the origin, y down.
        let mut context = Context::new(
            Affine::new(sheet.initial_transform(true).as_coeffs()),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            &self.cache,
            sheet.xref(),
            InterpreterSettings::default(),
        );
        let mut collector = Collector::new(self.room);
        interpret_page(sheet, &mut context, &mut collector);
        self.room = collector.room.ok_or(too_much)?;
        Ok(collector)
    }

    fn text(&mut self, page: usize) -> Result<PageText, PdfError> {
        let read = self.page(page)?;
        Ok(PageText {
            page,
            rows: read.rows(),
            drawn: read.drawn(),
        })
    }
}

/// The words of every page of a PDF.
///
/// # Errors
///
/// Fails when the bytes are not a PDF this reader can open (encrypted files included), or when its
/// pages draw far more than those of any datasheet: a small file can repeat a drawing without end.
pub fn pages(bytes: impl Into<PdfData>) -> Result<Vec<Page>, crate::Error> {
    pages_in(bytes, 1..=usize::MAX)
}

/// The words of some pages of a PDF, numbered from 1, as [`Document::pages`] gives them.
///
/// # Errors
/// As [`pages`], for these pages alone, and when the first of them does not exist.
pub fn pages_in(
    bytes: impl Into<PdfData>,
    pages: RangeInclusive<usize>,
) -> Result<Vec<Page>, crate::Error> {
    Ok(Document::open(bytes)?.pages(pages)?)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// A document of one page that writes `ABC` and draws a red line, both in a form drawn twice at
    /// one place.
    fn small() -> Vec<u8> {
        let form = "1 0 0 RG 0 0 m 9 9 l S BT /F 10 Tf 20 20 Td (ABC) Tj ET";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R \
             /Resources << /XObject << /X 5 0 R >> /Font << /F 6 0 R >> >> >>"
                .to_owned(),
            "<< /Length 11 >>\nstream\n/X Do /X Do\nendstream".to_owned(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 600 800] /Length {} >>\nstream\n{form}\nendstream",
                form.len()
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ];
        let mut out = "%PDF-1.7\n".to_owned();
        let mut at = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            at.push(out.len());
            let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
        }
        let table = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
        for a in &at {
            let _ = writeln!(out, "{a:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            at.len() + 1
        );
        out.into_bytes()
    }

    thread_local! {
        static PANICS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Stands in for the interpreter, which no known file makes panic.
    pub(super) fn panic_if_asked() {
        assert!(!PANICS.take(), "a damaged page");
    }

    /// FP-PDF-1.10
    #[test]
    fn a_page_that_makes_the_interpreter_panic_is_damaged() {
        let document = Document::open(small()).unwrap();
        PANICS.set(true);
        assert_eq!(document.words(1), Err(PdfError::Damaged { page: 1 }));
        let mut reader = document.reader();
        PANICS.set(true);
        assert_eq!(reader.text(1), Err(PdfError::Damaged { page: 1 }));
        // The document and the reader go on.
        assert_eq!(reader.text(1).unwrap().rows, "AABBCC");
        #[cfg(feature = "pdf-render")]
        {
            PANICS.set(true);
            let picture = document.render(1, [0.0, 0.0, 1.0, 1.0], 100);
            assert_eq!(picture, Err(PdfError::Damaged { page: 1 }));
        }
    }

    /// FP-PDF-1.9
    #[test]
    fn every_limit_is_an_error() {
        let open = |limits| Document::open(small()).unwrap().with_limits(limits);
        let read = |limits| open(limits).pages(1..=1);
        let usual = Limits::default();
        let page = &read(usual).unwrap()[0];
        assert_eq!(page.strokes.len(), 2);
        assert_eq!(page.words[0].text, "AABBCC");
        for limits in [
            Limits {
                page_bytes: 10,
                ..usual
            },
            Limits { forms: 1, ..usual },
            Limits {
                form_bytes: 60,
                ..usual
            },
            // Two lines and six characters.
            Limits { items: 7, ..usual },
        ] {
            assert!(
                matches!(read(limits), Err(PdfError::TooMuch { page: 1 })),
                "{limits:?}"
            );
            let too_much = PdfError::TooMuch { page: 1 };
            assert_eq!(open(limits).words(1), Err(too_much.clone()));
            assert_eq!(open(limits).text(1), Err(too_much));
        }
        let exact = Limits {
            page_bytes: 11,
            forms: 2,
            form_bytes: 120,
            items: 8,
            samples: 0,
        };
        assert!(read(exact).is_ok());
        // The pages that one reader reads share it.
        let document = open(exact);
        let mut reader = document.reader();
        assert!(reader.text(1).is_ok());
        assert_eq!(reader.text(1), Err(PdfError::TooMuch { page: 1 }));
    }
}
