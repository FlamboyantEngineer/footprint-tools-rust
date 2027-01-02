//! The files a document carries: those that its catalog lists and those pinned to its pages.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::dict::keys;
use hayro_interpret::hayro_syntax::object::{
    Array, Dict, Name, Object, ObjectIdentifier, Stream, String as PdfString,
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
                return Err(Packing::Broken);
            }
            let stream = self
                .pdf
                .xref()
                .get::<Stream<'_>>(file.stream)
                .ok_or(Packing::Broken)?;
            unpack(&stream, MAX_FILE_BYTES)
        });
        read.unwrap_or(Err(Packing::Broken)).map_err(|why| {
            let name = file.name.clone();
            match why {
                Packing::TooLarge => PdfError::FileTooLarge { name },
                Packing::Broken => PdfError::BadFile { name },
            }
        })
    }
}

/// Why an attachment cannot be unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Packing {
    /// It unpacks to too many bytes, or could.
    TooLarge,
    /// It ends too early, is damaged, or is packed in an unknown way.
    Broken,
}

/// Keep the bytes produced by the bounded decoders. Only predictors need the PDF reader
/// to turn rows of differences back into their values after the size and end checks.
fn unpack(stream: &Stream<'_>, most: usize) -> Result<Vec<u8>, Packing> {
    let filters = filters(stream.dict())?;
    let mut data = stream.raw_data();
    for (i, (name, settings)) in filters.iter().enumerate() {
        if i == 0 && name.as_ref() == b"Crypt" {
            // The reader has already decrypted the stream.
            continue;
        }
        let last = i + 1 == filters.len();
        let predicted = settings.get::<u32>(keys::PREDICTOR).unwrap_or(1) != 1;
        if predicted && !last {
            return Err(Packing::Broken);
        }
        let (next, complete) = unpacked(name, settings, &data, most)?;
        if last && !complete {
            return Err(Packing::Broken);
        }
        data = if predicted {
            drop(next);
            stream.decoded().map_err(|_| Packing::Broken)?
        } else {
            Cow::Owned(next)
        };
    }
    if data.len() > most {
        return Err(Packing::TooLarge);
    }
    Ok(data.into_owned())
}

type Filter<'a> = (Name<'a>, Dict<'a>);

/// The filters in decoding order. A list of names has a list of settings with null
/// placeholders. A damaged name must not hide the remaining filters.
fn filters<'a>(dict: &Dict<'a>) -> Result<Vec<Filter<'a>>, Packing> {
    let filter = [keys::F, keys::FILTER]
        .into_iter()
        .find(|key| dict.contains_key(key));
    let Some(key) = filter else {
        return Ok(Vec::new());
    };
    let settings = [keys::DP, keys::DECODE_PARMS];
    match dict.get::<Object<'_>>(key) {
        Some(Object::Name(name)) => {
            let params = settings.into_iter().find_map(|k| dict.get::<Dict<'_>>(k));
            Ok(vec![(name, params.unwrap_or_default())])
        }
        Some(Object::Array(list)) => {
            let params = settings.into_iter().find_map(|k| dict.get::<Array<'_>>(k));
            let mut params = params.into_iter().flat_map(|a| a.iter::<Object<'_>>());
            let mut names = list.iter::<Name<'_>>();
            list.raw_iter()
                .map(|_| {
                    let name = names.next().ok_or(Packing::Broken)?;
                    let settings = params
                        .next()
                        .and_then(Object::into_dict)
                        .unwrap_or_default();
                    Ok((name, settings))
                })
                .collect()
        }
        Some(Object::Null(_)) => Ok(Vec::new()),
        _ => Err(Packing::Broken),
    }
}

/// What one filter makes of `data`, up to `most` bytes, and whether the mark of its end is there.
type Unpacked = Result<(Vec<u8>, bool), Packing>;

fn unpacked(filter: &[u8], settings: &Dict<'_>, data: &[u8], most: usize) -> Unpacked {
    match filter {
        b"ASCIIHexDecode" | b"AHx" => hexadecimal(data, most),
        b"ASCII85Decode" | b"A85" => base_85(data, most),
        b"RunLengthDecode" | b"RL" => runs(data, most),
        b"FlateDecode" | b"Fl" => inflated(data, most),
        b"LZWDecode" | b"LZW" => {
            let early = settings.get::<i32>(keys::EARLY_CHANGE) != Some(0);
            strings(data, early, most)
        }
        // Pictures, which files are not packed as, and what no reader knows.
        _ => Err(Packing::Broken),
    }
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, 0 | b'\t' | b'\n' | 0x0c | b'\r' | b' ')
}

/// Two digits for a byte, up to `>`.
fn hexadecimal(data: &[u8], most: usize) -> Unpacked {
    let end = data.iter().position(|b| *b == b'>');
    let text = &data[..end.unwrap_or(data.len())];
    let mut digits = text.iter().filter(|b| !is_blank(**b)).map(|b| {
        char::from(*b)
            .to_digit(16)
            .map(|digit| digit as u8)
            .ok_or(Packing::Broken)
    });
    let mut out = Vec::new();
    while let Some(high) = digits.next() {
        let low = digits.next().transpose()?.unwrap_or(0);
        if out.len() == most {
            return Err(Packing::TooLarge);
        }
        out.push((high? << 4) | low);
    }
    Ok((out, end.is_some()))
}

/// Five characters for four bytes, up to `~>`.
fn base_85(data: &[u8], most: usize) -> Unpacked {
    let end = data.iter().position(|b| *b == b'~');
    let mut out = Vec::new();
    let mut digits = data[..end.unwrap_or(data.len())]
        .iter()
        .copied()
        .filter(|b| !is_blank(*b))
        .peekable();
    while let Some(first) = digits.next() {
        let (value, bytes) = if first == b'z' {
            (0_u32, 4)
        } else {
            // A short final group is padded with the highest digit. A zero group starts
            // a fresh group even when a writer places it after a short one.
            let mut group = [b'u'; 5];
            group[0] = first;
            let mut used = 1;
            for digit in &mut group[1..] {
                let Some(next) = digits.next_if(|b| *b != b'z') else {
                    break;
                };
                *digit = next;
                used += 1;
            }
            if used == 1 || !group.iter().all(|b| (b'!'..=b'u').contains(b)) {
                return Err(Packing::Broken);
            }
            let value = group
                .into_iter()
                .try_fold(0_u32, |all, digit| {
                    all.checked_mul(85)?.checked_add(u32::from(digit - b'!'))
                })
                .ok_or(Packing::Broken)?;
            (value, used - 1)
        };
        if out.len() + bytes > most {
            return Err(Packing::TooLarge);
        }
        out.extend_from_slice(&value.to_be_bytes()[..bytes]);
    }
    let complete = end.is_some_and(|i| data.get(i + 1) == Some(&b'>'));
    Ok((out, complete))
}

/// Bytes that follow their count, or one that is repeated, up to a count of 128.
fn runs(data: &[u8], most: usize) -> Unpacked {
    let mut out = Vec::new();
    let mut rest = data;
    while let [count, more @ ..] = rest {
        let count = usize::from(*count);
        rest = match count {
            128 => return Ok((out, true)),
            0..=127 => {
                let Some((bytes, more)) = more.split_at_checked(count + 1) else {
                    break;
                };
                if out.len() + bytes.len() > most {
                    return Err(Packing::TooLarge);
                }
                out.extend_from_slice(bytes);
                more
            }
            _ => {
                let [byte, more @ ..] = more else {
                    break;
                };
                let length = out.len() + 257 - count;
                if length > most {
                    return Err(Packing::TooLarge);
                }
                out.resize(length, *byte);
                more
            }
        };
    }
    Ok((out, false))
}

/// LZW: codes of 9 to 12 bits for strings that came before, up to code 257. With `early` the codes get
/// wider one code sooner.
fn strings(data: &[u8], early: bool, most: usize) -> Unpacked {
    const CLEAR: usize = 256;
    const END: usize = 257;
    /// The first code of a string, and how many codes there are.
    const FIRST: usize = 258;
    const CODES: usize = 4_096;

    let mut out: Vec<u8> = Vec::new();
    // Where the string of each code from `FIRST` on stands in `out`: the one before, and a byte more.
    let mut table: Vec<(usize, usize)> = Vec::new();
    let mut last: Option<(usize, usize)> = None;
    let (mut bits, mut have) = (0_u32, 0_u32);
    let mut bytes = data.iter();
    loop {
        let wide = match FIRST + table.len() + usize::from(early) {
            2_048.. => 12,
            1_024.. => 11,
            512.. => 10,
            _ => 9,
        };
        while have < wide {
            let Some(byte) = bytes.next() else {
                return Ok((out, false));
            };
            bits = (bits << 8) | u32::from(*byte);
            have += 8;
        }
        have -= wide;
        let code = (bits >> have) as usize & ((1 << wide) - 1);
        let start = out.len();
        match code {
            CLEAR => {
                table.clear();
                last = None;
                continue;
            }
            END => return Ok((out, true)),
            _ if start == most => return Err(Packing::TooLarge),
            0..CLEAR => out.push(code as u8),
            _ => {
                // The string of the newest code is not complete before this one.
                let newest = || (code == FIRST + table.len()).then_some(last).flatten();
                let known = table.get(code - FIRST).copied();
                let Some((from, long)) =
                    known.or_else(|| newest().map(|(from, long)| (from, long + 1)))
                else {
                    return Err(Packing::Broken);
                };
                if start + long > most {
                    return Err(Packing::TooLarge);
                }
                // Byte by byte, as the newest string runs into its own copy.
                for i in from..from + long {
                    out.push(out[i]);
                }
            }
        }
        if let Some((from, long)) = last
            && FIRST + table.len() < CODES
        {
            table.push((from, long + 1));
        }
        last = Some((start, out.len() - start));
    }
}

/// What zlib data unpacks to.
fn inflated(data: &[u8], most: usize) -> Unpacked {
    use miniz_oxide::inflate::stream::{InflateState, inflate};
    use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

    // Some writers leave out the header of zlib or the checksum at the end, and the PDF reader takes
    // both: what counts is the end of the packed data itself.
    let body = match data {
        [cmf, flags, body @ ..]
            if cmf & 0x0f == 8 && u16::from_be_bytes([*cmf, *flags]).is_multiple_of(31) =>
        {
            // A preset dictionary is unavailable in a PDF.
            if flags & 0x20 != 0 {
                return Err(Packing::Broken);
            }
            body
        }
        _ => data,
    };
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let mut piece = vec![0; 1 << 16];
    let (mut rest, mut out) = (body, Vec::new());
    loop {
        let step = inflate(&mut state, rest, &mut piece, MZFlush::None);
        if out.len() + step.bytes_written > most {
            return Err(Packing::TooLarge);
        }
        out.extend_from_slice(&piece[..step.bytes_written]);
        rest = &rest[step.bytes_consumed..];
        let moved = step.bytes_written > 0 || step.bytes_consumed > 0;
        match step.status {
            Ok(MZStatus::StreamEnd) => return Ok((out, true)),
            Ok(MZStatus::Ok) | Err(MZError::Buf) if moved => {}
            Ok(_) | Err(MZError::Buf) => return Ok((out, false)),
            Err(_) => return Err(Packing::Broken),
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

#[cfg(test)]
mod tests {
    use super::{Packing, base_85};

    #[test]
    fn the_last_short_group_counts_towards_the_attachment_limit() {
        // FP-PDF-1.12
        let bytes = b"87cURDZ~>";
        assert!(matches!(base_85(bytes, 4), Err(Packing::TooLarge)));
        assert!(matches!(base_85(bytes, 5), Ok((data, true)) if data == b"Hello"));
    }
}
