//! Reading dimension tables from datasheets.
//!
//! A datasheet's package page holds a table of JEDEC-style symbols with minimum, nominal and
//! maximum values, often twice (millimetres and inches). This module finds that table in
//! positioned words, which come from a PDF page (`pdf`, feature `pdf`) or from pasted
//! text ([`Page::from_text`], where character columns stand in for positions), and turns it into
//! a draft [`Spec`]:
//!
//! 1. Words are grouped into lines by baseline.
//! 2. A header line holds at least two of `MIN`, `NOM`, `MAX`; repeated groups are unit columns,
//!    named by `MILLIMETERS`/`mm`/`INCHES`/`mils` words on that line or the lines above.
//!    Values in brackets behind others are the same ones in another unit.
//! 3. Each following line whose cells are numbers (or dashes, `BSC`, `REF`, `MAX`, …) becomes a
//!    row of the symbol just before its first cell. Cells go to the header column nearest in x,
//!    so blank cells need not be printed. Numbers of notes are left out.
//! 4. The page with the most known symbols wins, the first of equal ones; the millimetre group is preferred.
//!
//! The package family and pin count are guessed from the page text (`SOIC`, `QFN`, `32-PIN`,
//! an `N` row, …). Everything guessed is listed in [`Extracted::notes`], to be checked before
//! the spec is used.

use ecad_model::Diagnostic;
#[cfg(feature = "serde")]
use serde::Serialize;

mod rows;

use std::collections::HashSet;

use crate::codes;
use crate::dim::{Dim, Qualifier, Table, Unit};
use crate::spec::{Family, Source, Spec};
use crate::validate::{MAX_PINS, MAX_ROWS};
use rows::{Cell, Group, Header, Line, Qual, RawRow};

/// A word with its place on the page: x from the left, y from the top, in points (or in
/// character cells for text).
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// The text.
    pub text: String,
    /// Left edge.
    pub x0: f64,
    /// Right edge.
    pub x1: f64,
    /// Baseline, from the top.
    pub y: f64,
    /// Font size.
    pub size: f64,
}

impl Word {
    fn center(&self) -> f64 {
        f64::midpoint(self.x0, self.x1)
    }
}

/// A drawn line that is not black: drawings colour metal, mask and stencil outlines.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// Points from the top left of the page; curves are flattened.
    pub points: Vec<[f64; 2]>,
    /// Red, green, blue.
    pub color: [u8; 3],
    /// Line width.
    pub width: f64,
    /// Drawn with a dash pattern.
    pub dashed: bool,
}

/// The words of one page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Page number, from 1.
    pub number: u32,
    /// Words in reading order.
    pub words: Vec<Word>,
    /// Coloured lines, for [`crate::drawing`].
    pub strokes: Vec<Stroke>,
}

impl Page {
    /// A page from plain text, such as a table copied out of a datasheet. Each character is one
    /// unit wide and each line ten units below the last, so aligned columns keep their places.
    pub fn from_text(number: u32, text: &str) -> Page {
        let mut words = Vec::new();
        for (row, line) in text.lines().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i].is_whitespace() || chars[i] == '|' {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '|' {
                    i += 1;
                }
                words.push(Word {
                    text: chars[start..i].iter().collect(),
                    x0: start as f64,
                    x1: i as f64,
                    y: row as f64 * 10.0,
                    size: 10.0,
                });
            }
        }
        Page {
            number,
            words,
            strokes: Vec::new(),
        }
    }

    /// The words line by line, from left to right.
    pub(crate) fn lines(&self) -> Vec<Vec<&Word>> {
        let mut words: Vec<&Word> = self.words.iter().filter(|w| !w.text.is_empty()).collect();
        words.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x0.total_cmp(&b.x0)));
        let mut lines: Vec<Vec<&Word>> = Vec::new();
        for w in words {
            match lines.last_mut() {
                Some(line) if (line[0].y - w.y).abs() <= 0.4 * line[0].size.min(w.size) => {
                    line.push(w);
                }
                _ => lines.push(vec![w]),
            }
        }
        for line in &mut lines {
            line.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        }
        lines
    }

    /// The page's text, one line per line.
    pub fn text(&self) -> String {
        self.lines()
            .iter()
            .map(|l| {
                l.iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// One table row as found.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Row {
    /// The datasheet's symbol.
    pub symbol: String,
    /// The value in the chosen unit, converted to millimetres.
    pub dim: Dim,
    /// The line's text, for checking.
    pub text: String,
}

/// What [`extract`] found.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Extracted {
    /// Page of the table.
    pub page: u32,
    /// Unit of the table group that was read.
    pub unit: Unit,
    /// Rows in table order, values in millimetres.
    pub rows: Vec<Row>,
    /// Package family keyword found on the page, such as `QFN`.
    pub family_hint: Option<String>,
    /// Pin, lead or ball count found on the page.
    pub pins_hint: Option<usize>,
    /// What was guessed and should be checked.
    pub notes: Vec<Diagnostic>,
}

impl Extracted {
    fn note(&mut self, code: &str, text: impl Into<String>) {
        self.notes.push(Diagnostic::warning(code, text));
    }

    /// The rows as a table in millimetres.
    pub fn table(&self) -> Table {
        Table::from_rows(self.rows.iter().map(|r| (r.symbol.as_str(), r.dim)))
    }
}

/// Symbols that name package dimensions in JEDEC-style tables. Others are read but score
/// nothing when pages are compared.
const KNOWN: &[&str] = &[
    "A", "A1", "A2", "A3", "b", "b1", "b2", "c", "c1", "D", "D1", "D2", "D3", "E", "E1", "E2",
    "E3", "e", "e1", "eD", "eE", "H", "HD", "HE", "L", "L1", "L2", "L3", "Lp", "K", "W", "T", "t",
    "Q", "R", "R1", "h", "ZD", "ZE", "SD", "SE", "N", "ND", "NE",
];

fn is_symbol(t: &str) -> bool {
    let upper = t.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "MIN"
            | "NOM"
            | "MAX"
            | "BSC"
            | "REF"
            | "TYP"
            | "DIM"
            | "MM"
            | "IN"
            | "INCH"
            | "MIL"
            | "MILS"
            | "NOTE"
            | "NOTES"
    ) {
        return false;
    }
    let mut chars = t.chars();
    let letters: String = chars
        .by_ref()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    let rest: String = t[letters.len()..].to_owned();
    (1..=3).contains(&letters.len()) && rest.len() <= 2 && rest.chars().all(|c| c.is_ascii_digit())
        || (t.strip_prefix(['θ', 'Θ', 'φ', 'α', 'β']))
            .is_some_and(|rest| rest.len() <= 2 && rest.bytes().all(|c| c.is_ascii_digit()))
}

fn is_known(t: &str) -> bool {
    KNOWN.contains(&t)
}

fn dim_from_sequence(cells: &[Cell]) -> Dim {
    let Some(first) = cells.first() else {
        return Dim::default();
    };
    let v = |i: usize| cells.get(i).map(Cell::value);
    let v0 = first.value();
    let (min, nom, max) = match (first.tolerance, first.qual, cells.len()) {
        (Some([less, more]), ..) => {
            return Dim::new(v0 - less, v0, v0 + more);
        }
        _ if first.is_range() => return Dim::range(first.span[0], first.span[1]),
        (_, Some(Qual::MaxOnly), _) => (None, None, v(0)),
        (_, Some(Qual::MinOnly), _) => (v(0), None, None),
        (_, Some(_), _) | (_, None, 1) => (None, v(0), None),
        (_, None, 2) => (v(0), None, v(1)),
        _ => (v(0), v(1), v(2)),
    };
    let of = |q: Option<Qual>| match q {
        Some(Qual::Basic) => Some(Qualifier::Basic),
        Some(Qual::Reference) => Some(Qualifier::Reference),
        _ => None,
    };
    let given = if first.qual.is_some() {
        of(first.qual)
    } else {
        cells.iter().take(3).rev().find_map(|c| of(c.qual))
    };
    let alone = nom.is_some() && min.is_none() && max.is_none();
    let dim = Dim {
        min,
        nom,
        max,
        qualifier: given.unwrap_or(if alone {
            Qualifier::Basic
        } else {
            Qualifier::Toleranced
        }),
    };
    if dim.is_ascending() {
        dim
    } else {
        Dim::default()
    }
}

/// The table on one page, if it has one.
fn page_table(page: &Page) -> Option<(Extracted, usize)> {
    let lines = page.lines();
    let words = page.text().to_ascii_uppercase();
    let says_mm = words.contains("MILLIMET") || words.contains("IN MM");
    let score = |found: &Extracted| {
        let known = found.rows.iter().filter(|r| is_known(&r.symbol));
        known.count()
    };
    let mut best: Option<(Extracted, usize)> = None;
    let mut i = 0;
    while i < lines.len() {
        let Some(header) = rows::header(&lines[i.saturating_sub(3)..=i]) else {
            i += 1;
            continue;
        };
        let mut raw = Vec::new();
        let mut nameless = Vec::new();
        let mut misses = 0;
        let mut j = i + 1;
        while j < lines.len() && misses < 4 {
            if rows::is_header(&lines[j]) {
                break;
            }
            match rows::parse(&lines[j], &header) {
                Line::Row(r) => {
                    raw.push(r);
                    misses = 0;
                }
                Line::Nameless(text) => nameless.push(text),
                Line::Other => misses += 1,
            }
            j += 1;
        }
        let mut found = choose(page.number, says_mm, header, raw);
        for text in nameless {
            let text = format!("no symbol was found in front of the values of {text:?}");
            found.note(codes::TABLE_ROW, text);
        }
        let score = score(&found);
        if best.as_ref().is_none_or(|b| score > b.1) {
            best = Some((found, score));
        }
        i = j;
    }
    if best.as_ref().is_none_or(|b| b.1 == 0) {
        // No header: rows read in order.
        let header = Header::default();
        let raw: Vec<RawRow> = (lines.iter())
            .filter_map(|l| match rows::parse(l, &header) {
                Line::Row(r) => Some(r),
                Line::Nameless(_) | Line::Other => None,
            })
            .collect();
        let found = choose(page.number, says_mm, header, raw);
        let score = score(&found);
        if score > best.as_ref().map_or(0, |b| b.1) {
            best = Some((found, score));
        }
    }
    best
}

/// Pitches of real packages, in millimetres: another one hints at a misread unit.
const USUAL_PITCH: std::ops::RangeInclusive<f64> = 0.2..=6.0;

impl Unit {
    fn word(self) -> &'static str {
        match self {
            Self::Mm => "millimetre",
            Self::In => "inch",
            Self::Mil => "mil",
        }
    }
}

/// Corrects the units that the header names by the values: one size in two units is 25.4 apart,
/// in two groups of columns or with the other one in brackets.
fn settle_units(header: &mut Header, raw: &[RawRow], out: &mut Extracted) {
    let mut is_wrong = false;
    let groups = &mut header.groups;
    for (k, group) in groups.iter_mut().enumerate() {
        let both = pairs(raw, |r| {
            let values = r.groups.get(k)?;
            Some((values.own, values.brackets))
        });
        if let Some((own, other)) = rows::common_units(&both) {
            let named = (group.unit, group.brackets);
            is_wrong |= named.1.is_some() && named != (Some(own), Some(other));
            (group.unit, group.brackets) = (Some(own), Some(other));
        }
    }
    for k in 1..groups.len() {
        let both = pairs(raw, |r| Some((r.groups.first()?.own, r.groups.get(k)?.own)));
        if let Some((first, other)) = rows::common_units(&both) {
            let named = (groups[0].unit, groups[k].unit);
            is_wrong |= named == (Some(other), Some(first));
            (groups[0].unit, groups[k].unit) = (Some(first), Some(other));
        }
    }
    if is_wrong {
        let text = "the values are in other units than the header says: check them";
        out.note(codes::TABLE_UNIT, text);
    }
}

/// The values that two columns of the rows both have.
fn pairs(raw: &[RawRow], of: impl Fn(&RawRow) -> Option<(Dim, Dim)>) -> Vec<[f64; 2]> {
    (raw.iter().filter_map(of))
        .flat_map(|(a, b)| [(a.min, b.min), (a.nom, b.nom), (a.max, b.max)])
        .filter_map(|(a, b)| Some([a?, b?]))
        .collect()
}

/// Picks the unit group and converts the rows.
fn choose(page: u32, says_mm: bool, mut header: Header, raw: Vec<RawRow>) -> Extracted {
    let mut out = Extracted {
        page,
        ..Extracted::default()
    };
    settle_units(&mut header, &raw, &mut out);
    let Header { groups, labels, .. } = header;
    // A variant without values yet has columns all the same.
    let filled = |k: usize| {
        let own = raw.iter().filter_map(|r| r.groups.get(k));
        own.filter(|v| !v.own.is_empty()).count()
    };
    let most = (0..groups.len()).map(filled).max().unwrap_or(0);
    let first = |is: &dyn Fn(&Group) -> bool| {
        let all = groups.iter().enumerate();
        all.filter(|(k, _)| 2 * filled(*k) >= most)
            .find(|(_, g)| is(g))
            .map(|(k, _)| k)
    };
    let gi = first(&|g| g.unit == Some(Unit::Mm))
        .or_else(|| first(&|g| g.brackets == Some(Unit::Mm)))
        .or_else(|| first(&|_| true))
        .unwrap_or(0);
    let group = groups.get(gi);
    let own_unit = group.and_then(|g| g.unit);
    let in_brackets =
        own_unit != Some(Unit::Mm) && group.is_some_and(|g| g.brackets == Some(Unit::Mm));
    let pitch = (raw.iter().find(|r| r.symbols.iter().any(|s| s == "e")))
        .and_then(|r| r.groups.get(gi))
        .filter(|v| !v.own.is_empty())
        .map(|v| v.own.nominal());
    let unit = own_unit.unwrap_or_else(|| guess_unit(pitch, says_mm, &mut out));
    out.unit = if in_brackets { Unit::Mm } else { unit };
    if let Some(mm) = pitch
        .map(|p| p * unit.to_mm())
        .filter(|mm| !USUAL_PITCH.contains(mm))
    {
        let text = format!(
            "the pitch e is {mm:.3} mm when it is read in the {} unit: check the unit",
            unit.word()
        );
        out.note(codes::TABLE_UNIT, text);
    }
    let alike = (groups.iter().filter(|g| g.unit == own_unit)).count();
    if alike < groups.len() {
        let text = format!(
            "the table has {} unit groups; the {} group was read",
            groups.len(),
            out.unit.word()
        );
        out.note(codes::TABLE_UNIT, text);
    }
    if alike > 1 {
        let at = groups.iter().take(gi + 1).filter(|g| g.unit == own_unit);
        let which = (labels.get(gi)).map_or(String::new(), |own| {
            format!(", {own:?} of {}", labels.join(", "))
        });
        let text = format!(
            "the table has columns for {alike} variants of the package: number {} was read{which}",
            at.count()
        );
        out.note(codes::TABLE_VARIANTS, text);
    }
    let mut seen = HashSet::new();
    for r in raw.into_iter().filter(|r| !r.angle) {
        let values = r.groups.get(gi).cloned().unwrap_or_default();
        let (dim, unit) = if in_brackets && has_same_columns(&values.own, &values.brackets) {
            (values.brackets, Unit::Mm)
        } else {
            (values.own, unit)
        };
        let name = r.symbols.join("/");
        let mut note = |text: String| {
            let note = Diagnostic::warning(codes::TABLE_ROW, text);
            let note = r.symbols.iter().fold(note, Diagnostic::about);
            out.notes.push(note);
        };
        for word in &r.unread {
            note(format!("row {name}: could not read {word:?}"));
        }
        for what in &values.notes {
            note(format!("row {name}: {what}"));
        }
        if dim.is_empty() {
            continue;
        }
        if let [symbol] = r.symbols.as_slice()
            && matches!(symbol.as_str(), "N" | "ND" | "NE")
        {
            // One number: what stands beside it is that of a note.
            let (least, most) = (dim.minimum(), dim.maximum());
            let n = dim.nom.or((least - most).abs().le(&1e-9).then_some(least));
            if n.is_none() {
                note(format!("row {name} was left out: {dim} is not one count"));
            } else if symbol == "N" {
                out.pins_hint = n.and_then(|n| count(n, MAX_PINS));
            }
            continue;
        }
        let is_negative = [dim.min, dim.nom, dim.max]
            .iter()
            .flatten()
            .any(|v| *v < -1e-9);
        if is_negative || !dim.is_ascending() {
            note(format!(
                "row {name} was left out: {dim} is no minimum, nominal and maximum, read from {:?}",
                r.text
            ));
            continue;
        }
        for symbol in r.symbols {
            if seen.insert(symbol.clone()) {
                out.rows.push(Row {
                    symbol,
                    dim: dim.to_mm(unit),
                    text: r.text.clone(),
                });
            } else {
                let text = format!("symbol {symbol} appears twice; the first row was kept");
                let note = Diagnostic::warning(codes::TABLE_ROW, text);
                out.notes.push(note.about(symbol));
            }
        }
    }
    out
}

/// The unit of a table that names none: what the pitch allows, and then what the page says.
fn guess_unit(pitch: Option<f64>, says_mm: bool, out: &mut Extracted) -> Unit {
    // No pitch in millimetres is so small, and only one of the widest packages so large.
    let largest = if says_mm { *USUAL_PITCH.end() } else { 3.0 };
    let (unit, text) = match pitch.filter(|p| *p > 0.0) {
        Some(p) if p < 0.15 => {
            let text = format!("unit guessed as inches from the pitch e = {p}");
            (Unit::In, text)
        }
        Some(p) if p > largest => (Unit::Mil, "unit guessed as mils from the pitch".to_owned()),
        _ if says_mm => {
            let text = "unit not named at the table: millimetres, as the page says elsewhere";
            (Unit::Mm, text.to_owned())
        }
        _ => (Unit::Mm, "unit not named: millimetres assumed".to_owned()),
    };
    out.note(codes::TABLE_UNIT, text);
    unit
}

fn has_same_columns(a: &Dim, b: &Dim) -> bool {
    (a.min.is_some(), a.nom.is_some(), a.max.is_some())
        == (b.min.is_some(), b.nom.is_some(), b.max.is_some())
}

/// A printed or measured number as a count from 1 to `most`; `None` for a misread one, which
/// would otherwise ask for millions of pads.
fn count(v: f64, most: usize) -> Option<usize> {
    let v = v.round();
    (v >= 1.0 && v <= most as f64).then_some(v as usize)
}

/// Family keywords, most specific first, with the family kind they mean.
const FAMILIES: &[(&str, &str)] = &[
    ("SOT-223", "sot223"),
    ("SOT223", "sot223"),
    ("SOT-23", "sot23"),
    ("SOT23", "sot23"),
    ("SC-70", "sc70"),
    ("TSSOP", "dual"),
    ("MSOP", "dual"),
    ("SSOP", "dual"),
    ("SOIC", "dual"),
    ("SOP", "dual"),
    ("LQFP", "quad"),
    ("TQFP", "quad"),
    ("QFP", "quad"),
    ("VQFN", "noleadquad"),
    ("WQFN", "noleadquad"),
    ("UQFN", "noleadquad"),
    ("QFN", "noleadquad"),
    ("WSON", "noleaddual"),
    ("VSON", "noleaddual"),
    ("USON", "noleaddual"),
    ("SON", "noleaddual"),
    ("DFN", "noleaddual"),
    ("BGA", "bga"),
];

fn family_hint(text: &str) -> Option<(&'static str, &'static str)> {
    let upper = text.to_ascii_uppercase();
    FAMILIES
        .iter()
        .filter_map(|(k, f)| {
            upper
                .match_indices(k)
                .find(|(at, _)| is_family_word(text, *at, k))
                .map(|(at, _)| (at, k.len(), *k, *f))
        })
        // The first word on the page wins; at the same place the longer keyword.
        .min_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, _, k, f)| (k, f))
}

/// Most letters before a keyword in a package name, as in `DHVQFN`.
const MAX_PREFIX: usize = 3;

/// Whether the keyword at `at` is a package name and not a part of another word: no letter follows
/// it, and the few that precede it in its word are capitals as it is (`HTSSOP`, but not
/// `Comparison`). None of those of a SON is a vowel but `U`, unlike in `REASON`.
fn is_family_word(text: &str, at: usize, keyword: &str) -> bool {
    let (Some(before), Some(word), Some(after)) = (
        text.get(..at),
        text.get(at..at + keyword.len()),
        text.get(at + keyword.len()..),
    ) else {
        return false;
    };
    if after.starts_with(char::is_alphabetic) {
        return false;
    }
    let prefix: Vec<char> = (before.chars().rev())
        .take_while(|c| c.is_alphabetic())
        .take(MAX_PREFIX + 1)
        .collect();
    prefix.is_empty()
        || prefix.len() <= MAX_PREFIX
            && prefix.iter().all(char::is_ascii_uppercase)
            && !word.contains(|c: char| c.is_ascii_lowercase())
            && !(keyword == "SON" && prefix.iter().any(|c| matches!(c, 'A' | 'E' | 'I' | 'O')))
}

/// A pin count from text such as `32-PIN`, `8 LEADS`, `QFN-32`, `SOIC8`, `64-BALL`.
fn pins_from_text(text: &str, keyword: Option<&str>) -> Option<usize> {
    let upper = text.to_ascii_uppercase();
    let words: Vec<&str> = upper
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter(|w| !w.is_empty())
        .collect();
    for (i, w) in words.iter().enumerate() {
        let (num, rest) = w.split_at(w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len()));
        let rest = rest.trim_start_matches('-');
        let unit = if rest.is_empty() {
            words.get(i + 1).copied().unwrap_or("")
        } else {
            rest
        };
        if !num.is_empty()
            && ["PIN", "LEAD", "LD", "BALL", "TERMINAL", "PAD"]
                .iter()
                .any(|k| unit.starts_with(k))
        {
            return num.parse().ok().and_then(|n| count(n, MAX_PINS));
        }
        if let Some(k) = keyword
            && let Some(tail) = w.strip_prefix(k)
        {
            let digits: String = tail
                .trim_start_matches('-')
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(n) = digits.parse::<usize>()
                && (2..=MAX_PINS).contains(&n)
            {
                return Some(n);
            }
        }
    }
    None
}

/// Finds the dimension table in `pages`: the page with the most known symbols, the first of equal
/// ones. A note names the other pages with a table at least half as good.
///
/// ```
/// use footprint_tools::table::{Page, draft_spec, extract};
///
/// let text = "\
/// 8-LEAD SOIC
///          MILLIMETERS
/// SYMBOL   MIN    NOM    MAX
/// A        1.35          1.75
/// E        5.80   6.00   6.20
/// e               1.27
/// ";
/// let found = extract(&[Page::from_text(1, text)]).expect("a table");
/// assert_eq!(found.rows.len(), 3);
/// let (spec, notes) = draft_spec(&found, "datasheet.pdf");
/// assert_eq!(spec.dims.get("A").unwrap().max, Some(1.75));
/// assert!(!notes.is_empty()); // what to check
/// ```
pub fn extract(pages: &[Page]) -> Option<Extracted> {
    best_table(pages, false)
}

/// Like [`extract`], but a table on the first of `pages` comes before all others.
#[cfg(feature = "pdf")]
pub(crate) fn extract_from_first(pages: &[Page]) -> Option<Extracted> {
    best_table(pages, true)
}

fn best_table(pages: &[Page], first_comes_first: bool) -> Option<Extracted> {
    let mut tables: Vec<(usize, Extracted, usize)> = (pages.iter().enumerate())
        .filter_map(|(at, page)| page_table(page).map(|(found, score)| (at, found, score)))
        .filter(|(_, _, score)| *score > 0)
        .collect();
    // The last of equal ones is the greatest.
    let best = (tables.iter().enumerate().rev())
        .max_by_key(|(_, (at, _, score))| (first_comes_first && *at == 0, *score))
        .map(|(k, _)| k)?;
    let (_, mut best, most) = tables.remove(best);
    let others: Vec<String> = (tables.iter())
        .filter(|(_, _, score)| 2 * score >= most)
        .map(|(_, found, _)| found.page.to_string())
        .collect();
    if !others.is_empty() {
        let page = if others.len() == 1 { "page" } else { "pages" };
        let text = format!(
            "the table is that of page {}: tables also on {page} {}",
            best.page,
            others.join(", ")
        );
        let note = Diagnostic::warning(codes::TABLE_ELSEWHERE, text);
        (best.notes).push(others.into_iter().fold(note, Diagnostic::about));
    }
    let page = pages.iter().find(|p| p.number == best.page)?;
    let text = page.text();
    let all: String = pages.iter().map(Page::text).collect::<Vec<_>>().join("\n");
    let hint = family_hint(&text).or_else(|| family_hint(&all));
    best.family_hint = hint.map(|(k, _)| k.to_owned());
    if let Some((k, _)) = hint {
        let text = format!("package family {k} read from the page text");
        best.note(codes::TABLE_GUESS, text);
    }
    if best.pins_hint.is_none() {
        best.pins_hint = pins_from_text(&text, hint.map(|h| h.0))
            .or_else(|| pins_from_text(&all, hint.map(|h| h.0)));
        if let Some(n) = best.pins_hint {
            let text = format!("pin count {n} read from the page text");
            best.note(codes::TABLE_GUESS, text);
        }
    }
    Some(best)
}

/// A draft spec from what [`extract`] found. The family comes from the family keyword and pin
/// count; when either is missing, `family` is left empty and a note says so.
pub fn draft_spec(found: &Extracted, document: &str) -> (Spec, Vec<Diagnostic>) {
    let mut notes = found.notes.clone();
    let mut note = |code: &str, text: String| notes.push(Diagnostic::warning(code, text));
    let table = found.table();
    let pins = found.pins_hint;
    let kind = found.family_hint.as_deref().and_then(|k| {
        FAMILIES
            .iter()
            .find(|(f, _)| *f == k)
            .map(|(_, kind)| *kind)
    });
    let mut spec = Spec {
        source: Some(Source {
            document: document.to_owned(),
            page: Some(found.page),
            ..Source::default()
        }),
        units: Unit::Mm,
        dims: table.clone(),
        ..Spec::default()
    };
    let quad = |n: usize| {
        let side = n / 4;
        (side * 4 == n).then_some((side, side))
    };
    spec.family = match (kind, pins) {
        (Some("sot223"), _) => {
            spec.jedec = Some("SOT-223".to_owned());
            None
        }
        (Some("sot23"), Some(3) | None) => {
            spec.jedec = Some("SOT-23".to_owned());
            None
        }
        (Some("sot23"), Some(5)) => {
            spec.jedec = Some("SOT-23-5".to_owned());
            None
        }
        (Some("sc70"), Some(3) | None) => {
            spec.jedec = Some("SC-70".to_owned());
            None
        }
        (Some("sc70"), Some(5)) => {
            spec.jedec = Some("SC-70-5".to_owned());
            None
        }
        // Two rows of positions: an odd count has some missing, and does not say which.
        (Some("sot23" | "sc70" | "dual" | "noleaddual"), Some(n)) if n % 2 != 0 => None,
        (Some("sot23" | "sc70" | "dual"), Some(n)) => Some(Family::GullWingDual { pins: n }),
        (Some("noleaddual"), Some(n)) => Some(Family::NoLeadDual { pins: n }),
        (Some("quad"), Some(n)) => quad(n).map(|(x, y)| Family::GullWingQuad {
            pins_x: x,
            pins_y: y,
        }),
        (Some("noleadquad"), Some(n)) => quad(n).map(|(x, y)| Family::NoLeadQuad {
            pins_x: x,
            pins_y: y,
        }),
        (Some("bga"), _) => {
            let e = table.get("e").map(Dim::nominal).filter(|e| *e > 0.0);
            let size = |s: &str| table.get(s).map(Dim::nominal);
            // Balls along an axis: the ball span (D1/E1) over the pitch, else the body less a
            // pitch.
            let balls = |span: &str, body: &str| {
                let e = e?;
                let n = size(span)
                    .map(|s| s / e + 1.0)
                    .or_else(|| size(body).map(|b| (b - e) / e))?;
                count(n, MAX_ROWS)
            };
            match (balls("D1", "D"), balls("E1", "E")) {
                (Some(rows), Some(cols)) => {
                    let text =
                        format!("ball matrix {rows} x {cols} derived from the pitch and body");
                    note(codes::TABLE_GUESS, text);
                    Some(Family::Bga { rows, cols })
                }
                _ => None,
            }
        }
        _ => None,
    };
    if spec.family.is_none() && spec.jedec.is_none() {
        let text = format!(
            "family not decided (keyword {:?}, pins {:?}): set `family` before generating",
            found.family_hint, pins
        );
        note(codes::TABLE_NO_FAMILY, text);
    } else if let Some(j) = &spec.jedec {
        let text =
            format!("outline {j} used for the layout; the table's rows override its dimensions");
        note(codes::TABLE_GUESS, text);
    }
    if matches!(spec.family, Some(Family::GullWingDual { .. }))
        && table.get("E").is_some()
        && table.get("E1").is_none()
    {
        let text = "the table has E but no E1: check which is the lead span and which the body";
        note(codes::TABLE_ROW, text.into());
    }
    spec.description = format!(
        "Drafted from {document}, page {}{}",
        found.page,
        found
            .family_hint
            .as_deref()
            .map(|k| format!(" ({k})"))
            .unwrap_or_default()
    );
    (spec, notes)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const MICROCHIP: &str = "\
8-Lead Plastic Small Outline (SN) - Narrow, 3.90 mm Body [SOIC]
                      Units          MILLIMETERS
        Dimension Limits       MIN       NOM       MAX
Number of Pins           N               8
Pitch                    e            1.27 BSC
Overall Height           A        -         -       1.75
Molded Package Thickness A2     1.25        -         -
Standoff §               A1     0.10        -       0.25
Overall Width            E            6.00 BSC
Molded Package Width     E1           3.90 BSC
Overall Length           D            4.90 BSC
Chamfer (Optional)       h      0.25        -       0.50
Foot Length              L      0.40        -       1.27
Footprint                L1           1.04 REF
Foot Angle               φ       0°         -        8°
Lead Thickness           c      0.17        -       0.25
Lead Width               b      0.31        -       0.51
";

    #[test]
    fn microchip_style_single_unit_table() {
        let found = extract(&[Page::from_text(1, MICROCHIP)]).unwrap();
        let t = found.table();
        assert_eq!(found.unit, Unit::Mm);
        assert_eq!(found.pins_hint, Some(8));
        assert_eq!(found.family_hint.as_deref(), Some("SOIC"));
        assert_eq!(t.get("e").unwrap().nom, Some(1.27));
        assert_eq!(t.get("e").unwrap().qualifier, Qualifier::Basic);
        assert_eq!(t.get("A").unwrap().max, Some(1.75));
        assert_eq!(t.get("A").unwrap().min, None);
        assert_eq!(t.get("A2").unwrap().min, Some(1.25));
        assert_eq!(t.get("A1").unwrap().min, Some(0.10));
        assert_eq!(t.get("A1").unwrap().max, Some(0.25));
        assert_eq!(t.get("L1").unwrap().qualifier, Qualifier::Reference);
        assert!(t.get("φ").is_none(), "angles are skipped");
        let b = t.get("b").unwrap();
        assert_eq!((b.min, b.nom, b.max), (Some(0.31), None, Some(0.51)));
        let (spec, _) = draft_spec(&found, "test.pdf");
        assert_eq!(spec.family, Some(Family::GullWingDual { pins: 8 }));
        let g = crate::generate(&spec, crate::Pick::Nom, &BTreeMap::new()).unwrap();
        assert_eq!(g.footprint.lands.len(), 8);
    }

    /// FP-PDF-2.8, FP-PDF-4.9
    #[test]
    fn the_first_of_equal_tables_and_the_named_page_win() {
        let tssop = MICROCHIP.replace("SOIC", "TSSOP");
        let more = format!("{tssop}Heat slug     D2    3.0   3.1   3.2\n");
        let pages = |second: &str| [Page::from_text(1, MICROCHIP), Page::from_text(2, second)];
        let found = extract(&pages(&tssop)).unwrap();
        assert_eq!(
            (found.page, found.family_hint.as_deref()),
            (1, Some("SOIC"))
        );
        let said = |found: &Extracted| {
            let at = |n: &&Diagnostic| n.code == codes::TABLE_ELSEWHERE;
            found.notes.iter().find(at).map(|n| n.items.clone())
        };
        assert_eq!(said(&found), Some(vec!["2".to_owned()]));
        // One symbol more on the page behind it.
        let found = extract(&pages(&more)).unwrap();
        assert_eq!((found.page, said(&found)), (2, Some(vec!["1".to_owned()])));
        let named = best_table(&pages(&more), true).unwrap();
        assert_eq!((named.page, said(&named)), (1, Some(vec!["2".to_owned()])));
        // A page without a table leaves it to the others, and then there is nothing more to say.
        let behind = [Page::from_text(1, "ordering"), Page::from_text(2, &tssop)];
        let behind = best_table(&behind, true).unwrap();
        assert_eq!((behind.page, said(&behind)), (2, None));
    }

    const DUAL_UNIT: &str = "\
32-PIN QFN 5x5 mm, 0.5 mm pitch
          MILLIMETERS              INCHES
 DIM    MIN    NOM    MAX     MIN    NOM    MAX
  A     0.80   0.90   1.00    0.031  0.035  0.039
  A1    0.00   0.02   0.05    0.000  0.001  0.002
  A3       0.20 REF              0.008 REF
  b     0.18   0.25   0.30    0.007  0.010  0.012
  D        5.00 BSC              0.197 BSC
  D2    3.40   3.50   3.60    0.134  0.138  0.142
  E        5.00 BSC              0.197 BSC
  E2    3.40   3.50   3.60    0.134  0.138  0.142
  e        0.50 BSC              0.020 BSC
  K     0.20                  0.008
  L     0.30   0.40   0.50    0.012  0.016  0.020
";

    #[test]
    fn dual_unit_table_reads_millimetres_and_blank_cells_by_column() {
        let found = extract(&[Page::from_text(3, DUAL_UNIT)]).unwrap();
        let t = found.table();
        assert_eq!(found.page, 3);
        assert_eq!(found.unit, Unit::Mm);
        assert_eq!(found.pins_hint, Some(32));
        assert_eq!(found.family_hint.as_deref(), Some("QFN"));
        assert_eq!(t.get("A").unwrap().max, Some(1.00));
        assert_eq!(t.get("D").unwrap().nom, Some(5.0));
        assert_eq!(t.get("A3").unwrap().qualifier, Qualifier::Reference);
        let k = t.get("K").unwrap();
        assert_eq!((k.min, k.nom, k.max), (Some(0.20), None, None));
        let (spec, _) = draft_spec(&found, "qfn.pdf");
        assert_eq!(
            spec.family,
            Some(Family::NoLeadQuad {
                pins_x: 8,
                pins_y: 8
            })
        );
        let g = crate::generate(&spec, crate::Pick::Max, &BTreeMap::new()).unwrap();
        assert_eq!(
            g.footprint.lands.len(),
            33,
            "32 terminals and the exposed pad"
        );
    }

    /// A misread count gives no family, not a package with millions of pads.
    #[test]
    fn absurd_counts_are_dropped() {
        for (from, to) in [("  8\n", "  4000000000\n"), ("  8\n", "  0\n")] {
            let text = MICROCHIP.replacen(from, to, 1).replace("8-Lead", "Small");
            assert!(text.contains(to.trim_end()));
            let found = extract(&[Page::from_text(1, &text)]).unwrap();
            assert_eq!(found.pins_hint, None);
            assert_eq!(draft_spec(&found, "x").0.family, None);
        }
        assert_eq!(pins_from_text("99999-PIN QFN", None), None);
        let bga = "\
64-BALL BGA              MILLIMETERS
 DIM    MIN    NOM    MAX
  A     0.80   0.90   1.00
  A1    0.15   0.20   0.25
  b     0.25   0.30   0.35
  D     4.90   5.00   5.10
  E     4.90   5.00   5.10
  e     PITCH BSC
";
        let family = |pitch: &str| {
            let found = extract(&[Page::from_text(1, &bga.replace("PITCH", pitch))]).unwrap();
            draft_spec(&found, "x").0.family
        };
        assert_eq!(family("0.50"), Some(Family::Bga { rows: 9, cols: 9 }));
        assert_eq!(family("0.001"), None);
    }

    #[test]
    fn inch_only_tables_are_converted() {
        let text = "\
SOIC 8 LEADS             INCHES
 DIM    MIN    MAX
  A     0.053  0.069
  A1    0.004  0.010
  b     0.013  0.020
  c     0.007  0.010
  D     0.189  0.197
  E     0.228  0.244
  E1    0.150  0.157
  e     0.050 BSC
  L     0.016  0.050
";
        let found = extract(&[Page::from_text(1, text)]).unwrap();
        assert_eq!(found.unit, Unit::In);
        let t = found.table();
        assert!((t.get("e").unwrap().nominal() - 1.27).abs() < 1e-9);
        assert!((t.get("D").unwrap().minimum() - 4.8006).abs() < 1e-9);
        let (spec, _) = draft_spec(&found, "x");
        assert_eq!(spec.family, Some(Family::GullWingDual { pins: 8 }));
    }
    /// FP-DIM-3.2: a row of a table is what a spec with the same numbers in that unit has.
    #[test]
    fn rows_in_mils_are_rounded_as_those_of_a_spec() {
        let text = "\
SOIC 8 LEADS             MILS
 DIM    MIN    MAX
  A     53     69
  b     13     20
  D     175    197
  E     228    244
  E1    150    157
  e     50 BSC
  L     16     50
";
        let found = extract(&[Page::from_text(1, text)]).unwrap();
        assert_eq!(found.unit, Unit::Mil);
        assert_eq!(found.table().get("D").unwrap().min, Some(4.445));
        let mils = Table::from_rows([
            ("A", Dim::range(53.0, 69.0)),
            ("b", Dim::range(13.0, 20.0)),
            ("D", Dim::range(175.0, 197.0)),
            ("E", Dim::range(228.0, 244.0)),
            ("E1", Dim::range(150.0, 157.0)),
            ("e", Dim::basic(50.0)),
            ("L", Dim::range(16.0, 50.0)),
        ]);
        assert_eq!(found.table(), mils.to_mm(Unit::Mil));
    }
}
