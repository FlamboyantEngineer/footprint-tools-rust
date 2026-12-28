//! The files a document carries: those that its catalog lists and those pinned to its pages.

use std::collections::HashSet;
use std::fmt;

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::dict::keys;
use hayro_interpret::hayro_syntax::object::{
    Array, Dict, Name, ObjectIdentifier, Stream, String as PdfString,
};

use super::{Document, PdfError, guarded};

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
        guarded(|| Search::default().all(&self.pdf)).unwrap_or_default()
    }

    /// The contents of a file of this document.
    ///
    /// # Errors
    /// [`PdfError::BadFile`] when they cannot be read.
    pub fn file_bytes(&self, file: &EmbeddedFile) -> Result<Vec<u8>, PdfError> {
        let read = guarded(|| {
            let stream = self.pdf.xref().get::<Stream<'_>>(file.stream)?;
            stream.decoded().ok().map(std::borrow::Cow::into_owned)
        });
        read.flatten().ok_or_else(|| PdfError::BadFile {
            name: file.name.clone(),
        })
    }
}

struct Search {
    found: Vec<EmbeddedFile>,
    entries: usize,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            found: Vec::new(),
            entries: MAX_ENTRIES,
        }
    }
}

impl Search {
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
            let mut items = names.flex_iter();
            while items.next::<PdfString<'_>>().is_some() && self.goes_on() {
                let Some(spec) = items.next::<Dict<'_>>() else {
                    break;
                };
                self.found.extend(described(&spec, None));
            }
        }
        if let Some(kids) = node.get::<Array<'_>>(keys::KIDS) {
            for kid in kids.iter::<Dict<'_>>() {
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
        for annotation in annotations.iter::<Dict<'_>>() {
            if !self.goes_on() {
                return;
            }
            let is_pin = annotation
                .get::<Name<'_>>(keys::SUBTYPE)
                .is_some_and(|kind| kind.as_str() == "FileAttachment");
            if is_pin
                && let Some(spec) = annotation.get::<Dict<'_>>(keys::FS)
                && let Some(file) = described(&spec, Some(page))
                && pinned.insert(file.stream)
            {
                self.found.push(file);
            }
        }
    }
}

/// The file that a file specification embeds.
fn described(spec: &Dict<'_>, page: Option<usize>) -> Option<EmbeddedFile> {
    let string = |key: &[u8]| {
        spec.get::<PdfString<'_>>(key)
            .map(|value| text(value.as_bytes()))
    };
    let path = string(keys::UF).or_else(|| string(keys::F))?;
    let files = spec.get::<Dict<'_>>(keys::EF)?;
    let stream = files
        .get::<Stream<'_>>(keys::F)
        .or_else(|| files.get::<Stream<'_>>(keys::UF))?;
    let stated = stream.dict().get::<Dict<'_>>(keys::PARAMS);
    Some(EmbeddedFile {
        name: path.rsplit(['/', '\\']).next().unwrap_or_default().into(),
        description: string(keys::DESC).unwrap_or_default(),
        page,
        stated_size: stated
            .and_then(|params| params.get::<i32>(keys::SIZE))
            .and_then(|size| u64::try_from(size).ok()),
        stream: stream.dict().obj_id()?,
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
