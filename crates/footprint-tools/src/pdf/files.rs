//! The files a document carries: those that its catalog lists and those pinned to its pages.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::dict::keys;
use hayro_interpret::hayro_syntax::object::{
    Array, Dict, Name, ObjectIdentifier, Stream, String as PdfString,
};

use super::{Document, PdfError, guarded};

/// The most bytes that a file of a document can have, unpacked.
pub const MAX_FILE_BYTES: usize = 1 << 28;
/// The most files of a document, and the most entries looked at to find them. A tree can list
/// its branches again and again.
const MAX_FILES: usize = 10_000;
const MAX_ENTRIES: usize = 100_000;
/// How deep the tree of names is followed.
const MAX_DEPTH: usize = 32;

/// A file that a PDF carries; [`Document::file_bytes`] reads its contents.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmbeddedFile {
    /// Its name, without folders. It comes from the document: it can be empty, and need not be a
    /// name that a file system takes.
    pub name: String,
    /// What the document says of it, often nothing.
    pub description: String,
    /// The number of the page it is pinned to, or `None` for one that the catalog lists.
    pub page: Option<usize>,
    /// How many bytes the document says that it has.
    pub stated_size: Option<u64>,
    stream: ObjectIdentifier,
    owner: Arc<()>,
}

impl fmt::Debug for EmbeddedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmbeddedFile")
            .field("name", &self.name)
            .field("description", &self.description)
            .field("page", &self.page)
            .field("stated_size", &self.stated_size)
            .finish_non_exhaustive()
    }
}

impl Document {
    /// The files that the document carries: those its catalog lists, in their order, then those
    /// pinned to its pages. One that is pinned twice comes once.
    pub fn files(&self) -> Vec<EmbeddedFile> {
        let search = Search {
            found: Vec::new(),
            entries: MAX_ENTRIES,
            owner: &self.file_owner,
        };
        guarded(|| search.all(&self.pdf)).unwrap_or_default()
    }

    /// The contents of a file of this document.
    ///
    /// # Errors
    /// [`PdfError::BadFile`] when the file belongs to another document or cannot be read, and
    /// [`PdfError::FileTooLarge`] when it is, or could be, larger than [`MAX_FILE_BYTES`].
    pub fn file_bytes(&self, file: &EmbeddedFile) -> Result<Vec<u8>, PdfError> {
        let read = guarded(|| {
            if !Arc::ptr_eq(&self.file_owner, &file.owner) {
                return None;
            }
            let stream = self.pdf.xref().get::<Stream<'_>>(file.stream)?;
            match packing(&stream, MAX_FILE_BYTES) {
                Packing::Whole => {}
                Packing::TooLarge => return Some(None),
                Packing::Broken => return None,
            }
            Some(Some(stream.decoded().ok()?.into_owned()))
        });
        let name = || file.name.clone();
        match read.flatten() {
            Some(Some(bytes)) if bytes.len() <= MAX_FILE_BYTES => Ok(bytes),
            Some(_) => Err(PdfError::FileTooLarge { name: name() }),
            None => Err(PdfError::BadFile { name: name() }),
        }
    }
}

/// What a stream is found to be before it is unpacked. Its own reader takes what it gets of a
/// stream that is cut off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Packing {
    Whole,
    /// It unpacks to too many bytes, or could.
    TooLarge,
    /// It ends too early, is damaged, or is packed in an unknown way.
    Broken,
}

/// Whether a stream unpacks to at most `most` bytes. The PDF reader unpacks to the end, whatever that is, so this is
/// known before: by unpacking piece by piece what is packed once, as files are, and by the most that other
/// filters can make of so many bytes.
fn packing(stream: &Stream<'_>, most: usize) -> Packing {
    let raw = stream.raw_data();
    let dict = stream.dict();
    // The reader knows the short key too.
    let named = [keys::FILTER, keys::F].into_iter().map(|key| {
        let one = dict.get::<Name<'_>>(key).into_iter();
        let all = dict.get::<Array<'_>>(key).into_iter();
        one.chain(all.flat_map(|all| all.iter::<Name<'_>>()))
            .map(|name| name.to_vec())
            .collect::<Vec<_>>()
    });
    let filters = named
        .into_iter()
        .find(|all| !all.is_empty())
        .unwrap_or_default();
    if let [one] = filters.as_slice()
        && matches!(one.as_slice(), b"FlateDecode" | b"Fl")
    {
        return inflated(&raw, most);
    }
    let grows = |filter: &Vec<u8>| match filter.as_slice() {
        b"Crypt" | b"ASCIIHexDecode" | b"AHx" => Some(1),
        b"ASCII85Decode" | b"A85" => Some(4),
        b"RunLengthDecode" | b"RL" => Some(64),
        b"FlateDecode" | b"Fl" => Some(1_032),
        // A code of nine bits or more for a string of up to 4,096 bytes.
        b"LZWDecode" | b"LZW" => Some(3_641),
        // Pictures, which files are not packed as, and what no reader knows.
        _ => None,
    };
    let times = (filters.iter().map(grows))
        .try_fold(1_usize, |all, times| Some(all.saturating_mul(times?)));
    match times {
        None => Packing::Broken,
        Some(times) if raw.len().saturating_mul(times) <= most => Packing::Whole,
        Some(_) => Packing::TooLarge,
    }
}

/// Whether zlib data unpacks to its end, within `most` bytes.
fn inflated(data: &[u8], most: usize) -> Packing {
    use miniz_oxide::inflate::stream::{InflateState, inflate};
    use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

    // Some writers leave out the header of zlib or the checksum at the end, and the PDF reader takes
    // both: what counts is the end of the packed data itself.
    let body = match data {
        [cmf, flags, body @ ..]
            if cmf & 0x0f == 8 && u16::from_be_bytes([*cmf, *flags]).is_multiple_of(31) =>
        {
            body
        }
        _ => data,
    };
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let mut piece = vec![0; 1 << 16];
    let (mut rest, mut total) = (body, 0_usize);
    loop {
        let step = inflate(&mut state, rest, &mut piece, MZFlush::None);
        total = total.saturating_add(step.bytes_written);
        rest = rest.get(step.bytes_consumed..).unwrap_or_default();
        if total > most {
            return Packing::TooLarge;
        }
        let moved = step.bytes_written > 0 || step.bytes_consumed > 0;
        match step.status {
            Ok(MZStatus::StreamEnd) => return Packing::Whole,
            Ok(MZStatus::Ok) | Err(MZError::Buf) if moved => {}
            Ok(_) | Err(_) => return Packing::Broken,
        }
    }
}

struct Search<'a> {
    found: Vec<EmbeddedFile>,
    entries: usize,
    owner: &'a Arc<()>,
}

impl Search<'_> {
    fn all(mut self, pdf: &Pdf) -> Vec<EmbeddedFile> {
        let tree = pdf
            .xref()
            .get::<Dict<'_>>(pdf.xref().root_id())
            .and_then(|catalog| catalog.get::<Dict<'_>>(keys::NAMES))
            .and_then(|names| names.get::<Dict<'_>>(keys::EMBEDDED_FILES));
        if let Some(tree) = tree {
            self.listed(&tree, 0);
        }
        let mut pinned = HashSet::new();
        for (index, page) in pdf.pages().iter().enumerate() {
            if let Some(annotations) = page.raw().get::<Array<'_>>(keys::ANNOTS) {
                self.pins(&annotations, index + 1, &mut pinned);
            }
        }
        self.found
    }

    /// Whether there is room for another file and another entry, which it takes.
    fn goes_on(&mut self) -> bool {
        let goes_on = self.entries > 0 && self.found.len() < MAX_FILES;
        self.entries = self.entries.saturating_sub(1);
        goes_on
    }

    fn listed(&mut self, node: &Dict<'_>, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Some(names) = node.get::<Array<'_>>(keys::NAMES) {
            // The names between the files say nothing, and one that does not read hides no other.
            for spec in names.filter_iter::<Dict<'_>>() {
                if !self.goes_on() {
                    return;
                }
                self.found.extend(described(&spec, None, self.owner));
            }
        }
        if let Some(kids) = node.get::<Array<'_>>(keys::KIDS) {
            for kid in kids.filter_iter::<Dict<'_>>() {
                if !self.goes_on() {
                    return;
                }
                self.listed(&kid, depth + 1);
            }
        }
    }

    fn pins(
        &mut self,
        annotations: &Array<'_>,
        page: usize,
        pinned: &mut HashSet<ObjectIdentifier>,
    ) {
        for annotation in annotations.filter_iter::<Dict<'_>>() {
            if !self.goes_on() {
                return;
            }
            let is_pin = annotation
                .get::<Name<'_>>(keys::SUBTYPE)
                .is_some_and(|kind| kind.as_str() == "FileAttachment");
            if is_pin
                && let Some(spec) = annotation.get::<Dict<'_>>(keys::FS)
                && let Some(file) = described(&spec, Some(page), self.owner)
                && pinned.insert(file.stream)
            {
                self.found.push(file);
            }
        }
    }
}

/// The file that a file specification embeds.
fn described(spec: &Dict<'_>, page: Option<usize>, owner: &Arc<()>) -> Option<EmbeddedFile> {
    let string = |key: &[u8]| {
        spec.get::<PdfString<'_>>(key)
            .map(|value| text(value.as_bytes()))
    };
    let (path, first, fallback) = match string(keys::UF) {
        Some(path) => (path, keys::UF, keys::F),
        None => (string(keys::F)?, keys::F, keys::UF),
    };
    let files = spec.get::<Dict<'_>>(keys::EF)?;
    let stream = files
        .get::<Stream<'_>>(first)
        .or_else(|| files.get::<Stream<'_>>(fallback))?;
    let stated = stream.dict().get::<Dict<'_>>(keys::PARAMS);
    Some(EmbeddedFile {
        name: path.rsplit(['/', '\\']).next().unwrap_or_default().into(),
        description: string(keys::DESC).unwrap_or_default(),
        page,
        stated_size: stated
            .and_then(|params| params.get::<i32>(keys::SIZE))
            .and_then(|size| u64::try_from(size).ok()),
        stream: stream.dict().obj_id()?,
        owner: owner.clone(),
    })
}

/// A text string of a PDF: UTF-16 or UTF-8 behind their marks, otherwise nearly Latin-1.
fn text(bytes: &[u8]) -> String {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| unit(pair))
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => bytes.iter().map(|&byte| char::from(byte)).collect(),
    }
}
