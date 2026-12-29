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
//! 3. Each following line whose cells are numbers (or dashes, `BSC`, `REF`, `MAX`, …) becomes a
//!    row of the symbol just before its first cell. Cells go to the header column nearest in x,
//!    so blank cells need not be printed.
//! 4. The page with the most known symbols wins, the first of equal ones; the millimetre group is preferred.
//!
//! The package family and pin count are guessed from the page text (`SOIC`, `QFN`, `32-PIN`,
//! an `N` row, …). Everything guessed is listed in [`Extracted::notes`], to be checked before
//! the spec is used.

use ecad_model::Diagnostic;
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::codes;
use crate::dim::{Dim, Qualifier, Table, Unit};
use crate::spec::{Family, Source, Spec};
use crate::validate::{MAX_PINS, MAX_ROWS};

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
        || matches!(t, "θ" | "Θ" | "φ" | "α" | "β")
}

/// Kinds of value columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Col {
    Min,
    Nom,
    Max,
}

#[derive(Debug, Clone)]
struct Group {
    unit: Option<Unit>,
    cols: Vec<(Col, f64)>,
}

fn col_of(t: &str) -> Option<Col> {
    match t.to_ascii_uppercase().trim_end_matches('.') {
        "MIN" | "MINIMUM" => Some(Col::Min),
        "NOM" | "NOMINAL" | "TYP" => Some(Col::Nom),
        "MAX" | "MAXIMUM" => Some(Col::Max),
        _ => None,
    }
}

fn unit_of(t: &str) -> Option<Unit> {
    let u = t.to_ascii_uppercase();
    let u = u.trim_matches(|c: char| !c.is_ascii_alphabetic());
    match u {
        "MM" | "MILLIMETERS" | "MILLIMETER" | "MILLIMETRES" | "MILLIMETRE" => Some(Unit::Mm),
        "INCH" | "INCHES" => Some(Unit::In),
        "MIL" | "MILS" => Some(Unit::Mil),
        _ => None,
    }
}

/// Whether word `i` of a line is `IN` for inches: in brackets, or alone in its column. In running
/// text, as in `DIMENSIONS IN MILLIMETERS`, it is the preposition.
fn is_inches(line: &[&Word], i: usize) -> bool {
    let t = line[i].text.to_ascii_uppercase();
    if t.trim_matches(|c: char| !c.is_ascii_alphabetic()) != "IN" {
        return false;
    }
    // Words of one phrase are about a character apart.
    let close = |a: &Word, b: &Word| {
        let of = |w: &Word| (w.x1 - w.x0) / w.text.chars().count().max(1) as f64;
        b.x0 - a.x1 <= 1.6 * of(a).max(of(b))
    };
    let before = (i > 0 && close(line[i - 1], line[i])).then(|| line[i - 1].text.as_str());
    let after = (line.get(i + 1))
        .filter(|w| close(line[i], w))
        .map(|w| w.text.as_str());
    if after.is_some_and(|w| unit_of(w).is_some()) {
        return false;
    }
    let bracketed = t.starts_with(['(', '[']) && t.ends_with([')', ']']);
    bracketed
        || before.is_none_or(|w| {
            let label = w.ends_with([':', '=']) || w.to_ascii_uppercase().starts_with("UNIT");
            label || col_of(w).is_some() || unit_of(w).is_some()
        }) && after.is_none_or(|w| col_of(w).is_some())
}

/// Splits a header line's MIN/NOM/MAX words into groups: a group ends when a kind repeats.
fn header_groups(line: &[&Word]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for w in line {
        let Some(col) = col_of(&w.text) else { continue };
        match groups.last_mut() {
            Some(g) if !g.cols.iter().any(|(c, _)| *c == col) => g.cols.push((col, w.center())),
            _ => groups.push(Group {
                unit: None,
                cols: vec![(col, w.center())],
            }),
        }
    }
    groups.retain(|g| g.cols.len() >= 2);
    groups
}

/// A cell without the marks of its footnotes: `0.25⁴`, `0.25*`, `0.25(4)`.
fn without_footnote(t: &str) -> &str {
    let marks = [
        '*', '†', '‡', '§', '⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹',
    ];
    let t = t.trim_end_matches(marks);
    let note = t.strip_suffix(')').and_then(|r| r.rsplit_once('('));
    match note {
        Some((value, n))
            if !value.is_empty()
                && (1..=2).contains(&n.len())
                && n.chars().all(|c| c.is_ascii_digit()) =>
        {
            value.trim_end_matches(marks)
        }
        _ => t,
    }
}

fn number(t: &str) -> Option<f64> {
    let t = without_footnote(t);
    let t = t.trim_end_matches(['.', ')', ',']).trim_start_matches('(');
    let t = if let Some(r) = t.strip_prefix('.') {
        format!("0.{r}")
    } else {
        t.replace(',', ".")
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn is_dash(t: &str) -> bool {
    matches!(
        t,
        "-" | "--" | "---" | "–" | "—" | "−" | "N/A" | "n/a" | "N.A."
    )
}

/// A value and a tolerance written as one word, `0.90±0.10`; the value is absent in `±0.10`.
/// `None` for a word without a tolerance, and `Some((_, None))` when its number does not read or
/// follows as the next word.
fn tolerance(t: &str) -> Option<(Option<&str>, Option<f64>)> {
    let (value, tol) = t.split_once('±').or_else(|| t.split_once("+/-"))?;
    let tol = number(tol).filter(|v| *v >= 0.0);
    Some(((!value.is_empty()).then_some(value), tol))
}

/// A word that is meant as a number, such as `0.3O` with a letter for the zero: digits, a decimal
/// point or comma, and at most two other characters.
fn like_number(t: &str) -> bool {
    let digits = t.chars().filter(char::is_ascii_digit).count();
    let points = t.chars().filter(|c| matches!(c, '.' | ',')).count();
    t.starts_with(|c: char| c.is_ascii_digit())
        && points == 1
        && t.chars().count() - digits - points <= 2
}

#[derive(Debug, Clone, Copy)]
enum Qual {
    Basic,
    Reference,
    MaxOnly,
    MinOnly,
}

fn qual_of(t: &str) -> Option<Qual> {
    match t.to_ascii_uppercase().trim_end_matches('.') {
        "BSC" | "BASIC" | "TYP" => Some(Qual::Basic),
        "REF" => Some(Qual::Reference),
        "MAX" => Some(Qual::MaxOnly),
        "MIN" => Some(Qual::MinOnly),
        _ => None,
    }
}

/// A parsed row before the group is chosen: per group, its cells.
struct RawRow {
    symbol: String,
    groups: Vec<Dim>,
    text: String,
    angle: bool,
    /// Words among the cells that are no values.
    unread: Vec<String>,
}

/// A value of a row.
#[derive(Debug, Clone, Copy)]
struct Cell {
    value: f64,
    x: f64,
    qual: Option<Qual>,
    /// Symmetric tolerance.
    tolerance: Option<f64>,
}

fn parse_row(line: &[&Word], groups: &[Group]) -> Option<RawRow> {
    let first_cell = line.iter().position(|w| {
        let value = tolerance(&w.text)
            .and_then(|t| t.0)
            .unwrap_or(w.text.as_str());
        number(value).is_some() || is_dash(value) || like_number(value)
    })?;
    if first_cell == 0 {
        return None;
    }
    let symbol = line[first_cell - 1]
        .text
        .trim_end_matches([':', '§', '*'])
        .to_owned();
    if !is_symbol(&symbol) {
        return None;
    }
    let text = line
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    // Words right of the last column are remarks: the half of a column's width after it is still
    // its own.
    let end = groups.last().map_or(f64::NEG_INFINITY, |g| {
        let mut x: Vec<f64> = g.cols.iter().map(|c| c.1).collect();
        x.sort_by(f64::total_cmp);
        match x.as_slice() {
            [.., a, b] => b + (b - a) / 2.0,
            _ => f64::NEG_INFINITY,
        }
    });
    let mut cells: Vec<Cell> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut angle = false;
    let mut words = line[first_cell..].iter().peekable();
    while let Some(w) = words.next() {
        let t = w.text.trim_end_matches('°');
        if w.text.contains('°') {
            angle = true;
        }
        let mut cell = |t: &str, tolerance| {
            let value = number(t)?;
            cells.push(Cell {
                value,
                x: w.center(),
                qual: None,
                tolerance,
            });
            Some(())
        };
        if cell(t, None).is_some() || is_dash(t) || unit_of(t).is_some() {
        } else if let Some((value, tol)) = tolerance(t) {
            // `0.90 ± 0.10` is three words.
            let tol = tol.or_else(|| {
                let next = words.next_if(|_| t.ends_with(['±', '-']))?;
                number(&next.text).filter(|v| *v >= 0.0)
            });
            let read = match (value, tol) {
                (_, None) => None,
                (Some(v), Some(_)) => cell(v, tol),
                (None, Some(_)) => (cells.last_mut())
                    .filter(|c| c.tolerance.is_none())
                    .map(|c| c.tolerance = tol),
            };
            if read.is_none() {
                unread.push(w.text.clone());
            }
        } else if let Some(q) = qual_of(t) {
            if let Some(last) = cells.last_mut() {
                last.qual = Some(q);
            }
        } else if t.starts_with('(') || t.chars().all(|c| c.is_ascii_digit()) {
            // A note reference.
        } else if like_number(t) || w.x0 < end {
            unread.push(w.text.clone());
        } else {
            break;
        }
    }
    if cells.is_empty() && unread.is_empty() {
        return None;
    }
    let dims = if groups.is_empty() {
        // Without a header, cells are read in order: three per group, or the qualified ones.
        let dim = dim_from_sequence(&cells);
        if dim.is_empty() && unread.is_empty() {
            unread.push(text.clone());
        }
        vec![dim]
    } else {
        groups
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let mine: Vec<&Cell> = cells
                    .iter()
                    .filter(|c| nearest_group(groups, c.x) == gi)
                    .collect();
                let mut d = Dim::default();
                for c in &mine {
                    if let Some(tol) = c.tolerance {
                        d = Dim::new(c.value - tol, c.value, c.value + tol);
                        continue;
                    }
                    let col = g
                        .cols
                        .iter()
                        .min_by(|a, b| (a.1 - c.x).abs().total_cmp(&(b.1 - c.x).abs()))
                        .map_or(Col::Nom, |x| x.0);
                    match c.qual {
                        Some(Qual::Basic) => {
                            d.nom = Some(c.value);
                            d.qualifier = Qualifier::Basic;
                        }
                        Some(Qual::Reference) => {
                            d.nom = Some(c.value);
                            d.qualifier = Qualifier::Reference;
                        }
                        Some(Qual::MaxOnly) => d.max = Some(c.value),
                        Some(Qual::MinOnly) => d.min = Some(c.value),
                        None => match col {
                            Col::Min => d.min = Some(c.value),
                            Col::Nom => d.nom = Some(c.value),
                            Col::Max => d.max = Some(c.value),
                        },
                    }
                }
                d
            })
            .collect()
    };
    Some(RawRow {
        symbol,
        groups: dims,
        text,
        angle,
        unread,
    })
}

fn nearest_group(groups: &[Group], x: f64) -> usize {
    let dist = |g: &Group| {
        let lo = g.cols.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
        let hi = g.cols.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max);
        if x < lo {
            lo - x
        } else if x > hi {
            x - hi
        } else {
            0.0
        }
    };
    (0..groups.len())
        .min_by(|&a, &b| dist(&groups[a]).total_cmp(&dist(&groups[b])))
        .unwrap_or(0)
}

fn dim_from_sequence(cells: &[Cell]) -> Dim {
    let Some(first) = cells.first() else {
        return Dim::default();
    };
    let v = |i: usize| cells.get(i).map(|c: &Cell| c.value);
    let (min, nom, max) = match (first.tolerance, first.qual, cells.len()) {
        (Some(tol), ..) => return Dim::new(first.value - tol, first.value, first.value + tol),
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
    let mut best: Option<(Extracted, usize)> = None;
    let mut i = 0;
    while i < lines.len() {
        let mut groups = header_groups(&lines[i]);
        if groups.is_empty() {
            i += 1;
            continue;
        }
        // Units named on the header line or up to three lines above it.
        for back in 0..=3.min(i) {
            let line = &lines[i - back];
            if back > 0 && line.len() > 4 {
                continue;
            }
            // `IN` is also a word of its own: it counts after the plain unit words.
            let plain = line
                .iter()
                .filter_map(|w| Some((w.center(), unit_of(&w.text)?)));
            let inches = (0..line.len())
                .filter(|&k| is_inches(line, k))
                .map(|k| (line[k].center(), Unit::In));
            for (x, u) in plain.chain(inches) {
                let g = nearest_group(&groups, x);
                if groups[g].unit.is_none() {
                    groups[g].unit = Some(u);
                }
            }
        }
        let mut raw = Vec::new();
        let mut misses = 0;
        let mut j = i + 1;
        while j < lines.len() && misses < 4 {
            if !header_groups(&lines[j]).is_empty() {
                break;
            }
            match parse_row(&lines[j], &groups) {
                Some(r) => {
                    raw.push(r);
                    misses = 0;
                }
                None => misses += 1,
            }
            j += 1;
        }
        let found = choose(page, &groups, raw);
        let score = found
            .rows
            .iter()
            .filter(|r| KNOWN.contains(&r.symbol.as_str()))
            .count();
        if best.as_ref().is_none_or(|b| score > b.1) {
            best = Some((found, score));
        }
        i = j;
    }
    if best.as_ref().is_none_or(|b| b.1 == 0) {
        // No header: rows read in order.
        let raw: Vec<RawRow> = lines.iter().filter_map(|l| parse_row(l, &[])).collect();
        let found = choose(page, &[], raw);
        let score = found
            .rows
            .iter()
            .filter(|r| KNOWN.contains(&r.symbol.as_str()))
            .count();
        if score > best.as_ref().map_or(0, |b| b.1) {
            best = Some((found, score));
        }
    }
    best
}

/// Pitches of real packages, in millimetres: another one hints at a misread unit.
const USUAL_PITCH: std::ops::RangeInclusive<f64> = 0.2..=6.0;

/// Picks the unit group and converts the rows.
fn choose(page: &Page, groups: &[Group], raw: Vec<RawRow>) -> Extracted {
    let mut out = Extracted {
        page: page.number,
        ..Extracted::default()
    };
    let n = groups.len().max(1);
    let gi = groups
        .iter()
        .position(|g| g.unit == Some(Unit::Mm))
        .unwrap_or(0);
    let mut unit = groups.get(gi).and_then(|g| g.unit);
    let pitch = raw
        .iter()
        .find(|r| r.symbol == "e")
        .and_then(|r| r.groups.get(gi))
        .filter(|d| !d.is_empty())
        .map(Dim::nominal);
    if let (Some(u), Some(p)) = (unit, pitch) {
        let mm = p * u.to_mm();
        if !USUAL_PITCH.contains(&mm) {
            let text =
                format!("the pitch e is {mm:.3} mm in the unit the table names: check the unit");
            out.note(codes::TABLE_UNIT, text);
        }
    }
    if unit.is_none() {
        // Guess from the pitch: 0.3 to 2.54 in millimetres, under 0.11 in inches.
        let words = page.text().to_ascii_uppercase();
        unit = Some(if words.contains("MILLIMET") || words.contains("IN MM") {
            Unit::Mm
        } else if let Some(p) = pitch.filter(|p| *p > 0.0 && *p < 0.15) {
            let text = format!("unit guessed as inches from the pitch e = {p}");
            out.note(codes::TABLE_UNIT, text);
            Unit::In
        } else if pitch.is_some_and(|p| p > 3.0) {
            out.note(codes::TABLE_UNIT, "unit guessed as mils from the pitch");
            Unit::Mil
        } else {
            out.note(codes::TABLE_UNIT, "unit not named: millimetres assumed");
            Unit::Mm
        });
    }
    let unit = unit.unwrap_or_default();
    out.unit = unit;
    if n > 1 {
        let read = match unit {
            Unit::Mm => "millimetre",
            Unit::In => "inch",
            Unit::Mil => "mil",
        };
        let text = format!("the table has {n} unit groups; the {read} group was read");
        out.note(codes::TABLE_UNIT, text);
    }
    for r in raw {
        if r.angle {
            continue;
        }
        for word in &r.unread {
            let text = format!("row {}: could not read {word:?}", r.symbol);
            let note = Diagnostic::warning(codes::TABLE_ROW, text);
            out.notes.push(note.about(&r.symbol));
        }
        let Some(dim) = r.groups.get(gi).copied().filter(|d| !d.is_empty()) else {
            continue;
        };
        if matches!(r.symbol.as_str(), "N" | "ND" | "NE") {
            if r.symbol == "N" {
                out.pins_hint = count(dim.nominal(), MAX_PINS);
            }
            continue;
        }
        if out.rows.iter().any(|x| x.symbol == r.symbol) {
            let text = format!("symbol {} appears twice; the first row was kept", r.symbol);
            let note = Diagnostic::warning(codes::TABLE_ROW, text);
            out.notes.push(note.about(r.symbol));
            continue;
        }
        out.rows.push(Row {
            symbol: r.symbol,
            dim: dim.to_mm(unit),
            text: r.text,
        });
    }
    out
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
