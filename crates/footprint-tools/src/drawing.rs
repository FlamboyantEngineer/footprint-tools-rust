//! Reads package drawings that dimension the outline itself instead of giving a table: a
//! package outline, an example board layout and an example stencil, drawn to scale as coloured
//! lines.
//!
//! The lines are exact, so shapes are measured from them. Lands and mask openings come from
//! the board layout at its printed scale, terminals from the bottom view of the outline, whose
//! scale follows from the body size printed beside it. The printed `max/min` pairs give the
//! tolerances: a measured size takes the pair whose middle it is.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ecad_model::Diagnostic;
use ecad_model::plane2d::ring_contains;
use ecad_model::sets::Sets;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::float::slice::FloatSlice;

use crate::area::bounds;
use crate::codes;
use crate::dim::{Dim, Qualifier, Table};
use crate::package::Side;
use crate::plan::{self, Ring};
use crate::solid::signed_area;
use crate::spec::{CustomPad, Family, Source, Spec, Terminal, ViaGrid};
use crate::table::{Extracted, Page, Stroke, Word};

type P2 = [f64; 2];

/// Page units (points) per millimetre of paper.
const POINTS: f64 = 72.0 / 25.4;

/// Scales a view can be printed at.
const SCALES: std::ops::RangeInclusive<f64> = 0.1..=1000.0;

/// Farthest point of a page, page units: 20 times the largest page a PDF file can state.
const MAX_PAGE: f64 = 288_000.0;

/// Most straight pieces of the lines that outline shapes on a page. The largest packages have some
/// thousand, with their round corners.
const MAX_PIECES: usize = 20_000;

/// Most places where such lines can cross. Outlines touch at their ends, and hardly cross.
const MAX_CROSSINGS: usize = 100_000;

/// Most whole and decimal numbers on a page of a drawing, and most tolerances made of them.
const MAX_NUMBERS: usize = 1_000;
const MAX_PAIRS: usize = 500;

/// Most frames and scales tried for the bottom view.
const MAX_VIEWS: usize = 64;

/// Most drawings tried until one reads.
const MAX_TRIES: usize = 8;

/// Lines meet within this distance, mm.
const TOUCH: f64 = 0.02;

/// A draft spec, and notes on what to check ([`codes`]).
pub type Draft = (Spec, Vec<Diagnostic>);

/// Why pages of a datasheet gave no draft.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DraftError {
    /// The PDF, or a page of it, does not read.
    #[cfg(feature = "pdf")]
    Pdf(crate::pdf::PdfError),
    /// The pages have neither a drawing nor a dimension table.
    Nothing,
    /// There is a drawing, and why it was not made out.
    Unreadable(String),
}

impl fmt::Display for DraftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(feature = "pdf")]
            Self::Pdf(e) => e.fmt(f),
            Self::Nothing => f.write_str(
                "no dimension table (a MIN/NOM/MAX header with symbol rows) and no example board \
                 layout found",
            ),
            Self::Unreadable(why) => write!(f, "the package drawing could not be read: {why}"),
        }
    }
}

impl std::error::Error for DraftError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            #[cfg(feature = "pdf")]
            Self::Pdf(e) => Some(e),
            Self::Nothing | Self::Unreadable(_) => None,
        }
    }
}

/// A draft spec from a datasheet's pages: from a drawing that is to scale if there is one, else from
/// a dimension table.
///
/// # Errors
/// When the pages hold neither, or no drawing can be made out and there is no table.
pub fn draft(pages: &[Page], document: &str) -> Result<Draft, DraftError> {
    either(pages, document, crate::table::extract)
}

/// Like [`draft`], from the page of a PDF that has the package outline, by its number from 1.
/// Makers put the example board layout and the stencil on the two pages behind it: they are read
/// too, and no others. A table on the page itself comes before those on them. One of those two that
/// does not read is left out, with a note.
///
/// # Errors
/// As [`draft`], and when there is no such page or it does not read. When nothing was found and a page
/// behind it does not read, that is the error.
#[cfg(feature = "pdf")]
pub fn draft_at(
    pdf: &crate::pdf::Document,
    page: usize,
    document: &str,
) -> Result<Draft, DraftError> {
    let (pages, unread) = (pdf.page_and_behind(page, 2)).map_err(DraftError::Pdf)?;
    match either(&pages, document, crate::table::extract_from_first) {
        Ok((spec, mut notes)) => {
            notes.extend(unread.iter().map(|e| {
                let text = format!("a page behind page {page} was left out: {e}");
                Diagnostic::warning(codes::PAGE_UNREAD, text)
            }));
            Ok((spec, notes))
        }
        Err(DraftError::Nothing) => {
            let why = unread.into_iter().next();
            Err(why.map_or(DraftError::Nothing, DraftError::Pdf))
        }
        Err(e) => Err(e),
    }
}

/// A draft from a drawing, else from the table that `extract` finds.
fn either(
    pages: &[Page],
    document: &str,
    extract: fn(&[Page]) -> Option<Extracted>,
) -> Result<Draft, DraftError> {
    let unread = match read(pages, document) {
        Some(Ok(found)) => return Ok(found),
        Some(Err(e)) => Some(e),
        None => None,
    };
    let Some(table) = extract(pages) else {
        return Err(unread.unwrap_or(DraftError::Nothing));
    };
    let (spec, mut notes) = crate::table::draft_spec(&table, document);
    if let Some(e) = unread {
        let why = match e {
            DraftError::Unreadable(why) => why,
            other => other.to_string(),
        };
        let text = format!(
            "a package drawing was found but could not be read ({why}): the lands are calculated \
             from the table"
        );
        notes.push(Diagnostic::warning(codes::DRAWING_UNREAD, text));
    }
    Ok((spec, notes))
}

/// Reads the first drawing with a board layout and a package outline on `pages` that can be made out,
/// or gives `None` when there is no such drawing. Notes name the others, and say why one before it was
/// not read.
///
/// # Errors
/// [`DraftError::Unreadable`] when there are drawings but the shapes of none can be made out.
pub fn read(pages: &[Page], document: &str) -> Option<Result<Draft, DraftError>> {
    let sheets: Vec<Sheet> = pages.iter().map(Sheet::of).collect();
    let mut by_code: BTreeMap<Option<&str>, Vec<usize>> = BTreeMap::new();
    for (at, sheet) in sheets.iter().enumerate() {
        by_code.entry(sheet.code.as_deref()).or_default().push(at);
    }
    let layouts: Vec<usize> = (0..sheets.len()).filter(|k| sheets[*k].is_layout).collect();
    // The pages of the drawing whose board layout is at a place.
    let outline = |at: usize| {
        let same = by_code.get(&sheets[at].code.as_deref())?;
        let (before, behind) = same.split_at(same.partition_point(|k| *k < at));
        let mut near = before.iter().rev().chain(behind);
        near.find(|k| sheets[**k].is_outline).map(|k| &pages[*k])
    };
    let stencil = |at: usize| {
        let same = by_code.get(&sheets[at].code.as_deref())?;
        let found = same.iter().find(|k| **k >= at && sheets[**k].is_stencil);
        found.map(|k| &pages[*k])
    };
    let name = |at: usize| {
        let page = outline(at).unwrap_or(&pages[at]).number;
        match &sheets[at].code {
            Some(code) => (format!("{code} (page {page})"), page),
            None => (format!("the one on page {page}"), page),
        }
    };
    layouts.first()?;
    let mut failed: Vec<(usize, String)> = Vec::new();
    for &at in layouts.iter().take(MAX_TRIES) {
        let (spec, guesses) = match assemble(&pages[at], outline(at), stencil(at), document) {
            Ok(made) => made,
            Err(why) => {
                failed.push((at, why));
                continue;
            }
        };
        let guesses = guesses.into_iter();
        let mut notes: Vec<Diagnostic> = guesses
            .map(|n| Diagnostic::warning(codes::DRAWING_GUESS, n))
            .collect();
        for (at, why) in &failed {
            let (name, page) = name(*at);
            let text = format!("the package drawing {name} could not be read: {why}");
            notes.push(Diagnostic::warning(codes::DRAWING_UNREAD, text).about(page.to_string()));
        }
        let mut told: BTreeSet<&str> = (failed.iter().map(|f| f.0).chain([at]))
            .filter_map(|k| sheets[k].code.as_deref())
            .collect();
        let others: Vec<(String, u32)> = (layouts.iter().filter(|k| **k > at))
            .filter(|k| sheets[**k].code.as_deref().is_none_or(|c| told.insert(c)))
            .map(|k| name(*k))
            .collect();
        if !others.is_empty() {
            let names: Vec<&str> = others.iter().map(|o| o.0.as_str()).collect();
            let text = format!(
                "the drawing that was read is {}: there are others too, {}",
                name(at).0,
                names.join(", ")
            );
            let note = Diagnostic::warning(codes::DRAWING_ELSEWHERE, text);
            let pages = others.iter().map(|o| o.1.to_string());
            notes.push(pages.fold(note, Diagnostic::about));
        }
        return Some(Ok((spec, notes)));
    }
    let why = match failed.as_slice() {
        [(_, why)] => why.clone(),
        several => {
            let each = several
                .iter()
                .map(|(at, why)| format!("{}: {why}", name(*at).0));
            each.collect::<Vec<_>>().join("; ")
        }
    };
    Some(Err(DraftError::Unreadable(why)))
}

/// What a page is of a drawing.
struct Sheet {
    code: Option<String>,
    is_layout: bool,
    is_outline: bool,
    is_stencil: bool,
}

impl Sheet {
    fn of(page: &Page) -> Self {
        Self {
            code: code(page),
            is_layout: find(page, "LAND PATTERN EXAMPLE").is_some() && !page.strokes.is_empty(),
            is_outline: find(page, "PACKAGE OUTLINE").is_some(),
            is_stencil: find(page, "SOLDER PASTE EXAMPLE").is_some(),
        }
    }
}

fn assemble(
    land_page: &Page,
    outline_page: Option<&Page>,
    stencil: Option<&Page>,
    document: &str,
) -> Result<(Spec, Vec<String>), String> {
    let outline_page =
        outline_page.ok_or("the drawing has a board layout but no package outline page")?;
    let mut notes = Vec::new();
    let mut lands = lands(land_page)?;
    let pairs = pairs(outline_page)?;
    let view = bottom_view(outline_page, &pairs, &lands)?;
    lands.shift(view.offset);
    let owners = view.owners(&lands.pads);

    // The exposed pad: the largest pad whose terminal stays clear of the body edges.
    let inside = |k: usize| {
        let mut own = owners[k].iter().map(|f| bounds(&view.faces[*f])).peekable();
        own.peek().is_some() && own.all(|b| edges(&b, view.body).is_empty())
    };
    let exposed = (0..lands.pads.len()).filter(|k| inside(*k)).max_by(|a, b| {
        let area = |k: usize| signed_area(&lands.pads[k].ring);
        area(*a).total_cmp(&area(*b))
    });
    let rows: Vec<usize> = (0..lands.pads.len())
        .filter(|k| Some(*k) != exposed)
        .collect();
    let (order, labelled) = number(&rows, &lands, view.body);
    if labelled == 0 {
        notes.push("no pin numbers found beside the pads: numbered from the top left".into());
    }

    let mut plain = 0;
    let mut size = |v: f64, extent: Extent| {
        tolerance(&pairs, v, extent).unwrap_or_else(|| {
            plain += 1;
            Dim::basic(round(v))
        })
    };
    let mut spec = Spec::default();
    for (n, &k) in order.iter().enumerate() {
        let number = (n + 1).to_string();
        let pad = &lands.pads[k];
        let mut custom = pad.custom(&number, &lands, &mut notes);
        for f in &owners[k] {
            custom
                .terminals
                .extend(terminals(&view.faces[*f], view.body, &mut size));
        }
        if custom.terminals.is_empty() {
            notes.push(format!(
                "pad {number} has no terminal in the package outline"
            ));
        }
        spec.pins.extra.push(custom);
    }

    let mut dims = Table::default();
    let [e, d] = view.size;
    dims.set("E", e);
    dims.set("D", d);
    height(outline_page, &pairs, &mut dims, &mut notes);
    if let Some(k) = exposed {
        let pad = &lands.pads[k];
        let b = bounds(&view.faces[owners[k][0]]);
        dims.set("E2", size(b[1][0] - b[0][0], Extent::Length));
        dims.set("D2", size(b[1][1] - b[0][1], Extent::Length));
        let land = bounds(&pad.ring);
        let center = middle(&land);
        let own = &mut spec.pins.exposed;
        let inner = |w: &&(u32, P2)| ring_contains(&pad.ring, w.1);
        own.number = Some(
            lands
                .labels
                .iter()
                .find(inner)
                .map_or(rows.len() + 1, |w| w.0 as usize)
                .to_string(),
        );
        own.at = Some(center.map(round)).filter(|c| c.iter().any(|v| v.abs() > 1e-9));
        // The land is the pad's own size unless drawn otherwise.
        let (land_size, pad_size) = (extent(&land), extent(&b));
        if (0..2).any(|k| !near(land_size[k], pad_size[k])) {
            own.size = Some(land_size.map(round));
        }
        own.radius = corners(&pad.ring).and_then(|c| c.first().map(|c| lands.radius(c.1)));
        own.chamfer = chamfer(&view.faces[owners[k][0]]).map(round);
        let holes: Vec<&(P2, f64)> = lands
            .holes
            .iter()
            .filter(|h| ring_contains(&pad.ring, h.0))
            .collect();
        if let Some((_, drill)) = holes.first() {
            let drill = round(*drill);
            own.vias = Some(ViaGrid {
                drill,
                diameter: round(drill + 0.2),
                pitch: 0.0,
                positions: holes
                    .iter()
                    .map(|h| [round(h.0[0] - center[0]), round(h.0[1] - center[1])])
                    .collect(),
            });
            notes.push(format!(
                "{} vias of {drill} mm as drawn; their pad diameter is not, 0.2 mm more assumed",
                holes.len()
            ));
        }
        match stencil.map(|p| windows(p, &lands, &pad.ring)) {
            Some(Some((grid, window, pitch))) => {
                own.paste_grid = Some(grid);
                own.paste_size = Some(window.map(round));
                own.paste_pitch = Some(pitch.map(round));
            }
            _ => notes.push(
                "the stencil windows of the exposed pad could not be read: check the paste".into(),
            ),
        }
    }
    spec.dims = dims;
    if plain > 0 {
        notes.push(format!(
            "{plain} terminal sizes have no printed tolerance: the same in min, nom and max"
        ));
    }

    let four = spec
        .pins
        .extra
        .iter()
        .flat_map(|c| &c.terminals)
        .any(|t| matches!(t.edge, Side::Top | Side::Bottom));
    let pitch = pitch(&spec.pins.extra).map_or(String::new(), |p| {
        format!("{}P", (p * 100.0).round() as i64)
    });
    let kind = if four { "QFN" } else { "SON" };
    spec.family = Some(Family::Custom {
        prefix: format!("{kind}{pitch}"),
    });
    spec.body.draft = Some(0.0);
    let code = code(land_page);
    let title = title(outline_page, code.as_deref());
    spec.description = [code.clone(), title]
        .into_iter()
        .flatten()
        .chain([format!("{} pads", lands.pads.len())])
        .collect::<Vec<_>>()
        .join(", ");
    spec.source = Some(Source {
        document: document.to_owned(),
        page: Some(outline_page.number),
        revision: outline_page
            .words
            .iter()
            .map(|w| &w.text)
            .find(|t| {
                let (a, b) = t.split_once('/').unwrap_or_default();
                a.len() == 7 && a.bytes().all(|c| c.is_ascii_digit()) && b.len() == 1
            })
            .cloned(),
        outline: code,
    });
    Ok((spec, notes))
}

// Words.

/// The first word of `phrase` where its words follow each other on a line.
fn find<'a>(page: &'a Page, phrase: &str) -> Option<&'a Word> {
    let want: Vec<&str> = phrase.split(' ').collect();
    page.words
        .windows(want.len())
        .find(|w| w.iter().zip(&want).all(|(w, t)| w.text == *t))
        .map(|w| &w[0])
}

/// The drawing's code, such as `VMA0023A`: letters, four digits, a letter.
fn code(page: &Page) -> Option<String> {
    page.words
        .iter()
        .map(|w| w.text.as_str())
        .find(|t| {
            let letters = t.bytes().take_while(u8::is_ascii_uppercase).count();
            let rest = &t[letters..];
            (1..=4).contains(&letters)
                && rest.len() == 5
                && rest.bytes().take(4).all(|c| c.is_ascii_digit())
                && rest.ends_with(|c: char| c.is_ascii_uppercase())
        })
        .map(str::to_owned)
}

/// The package kind printed on the line of the drawing's code.
fn title(page: &Page, code: Option<&str>) -> Option<String> {
    let at = page
        .words
        .iter()
        .position(|w| Some(w.text.as_str()) == code)?;
    let y = page.words[at].y;
    let line: Vec<&str> = page.words[at + 1..]
        .iter()
        .take_while(|w| (w.y - y).abs() < 3.0)
        .take_while(|w| w.text != "-")
        .map(|w| w.text.as_str())
        .collect();
    (!line.is_empty()).then(|| line.join(" "))
}

fn value(w: &Word) -> Option<f64> {
    number_of(&w.text)
}

/// A plain number: no sign, exponent or `nan`.
fn number_of(text: &str) -> Option<f64> {
    let digits = text.bytes().all(|c| c.is_ascii_digit() || c == b'.');
    text.parse().ok().filter(|_| digits)
}

/// The printed tolerances: a larger value over a smaller one, or a value and what is left of
/// `± tolerance` beside it (the sign is seldom a readable character).
fn pairs(page: &Page) -> Result<Vec<Dim>, String> {
    let numbers: Vec<(&Word, f64)> = page
        .words
        .iter()
        .filter_map(|w| Some((w, value(w)?)))
        .collect();
    if numbers.len() > MAX_NUMBERS {
        return Err("the package outline has more numbers than a drawing".into());
    }
    let mut out = Vec::new();
    for (a, va) in &numbers {
        for (b, vb) in &numbers {
            let down = b.y - a.y;
            let over =
                down > 0.7 * a.size && down < 1.7 * a.size && (a.x0 - b.x0).abs() < 0.8 * a.size;
            let gap = b.x0 - a.x1;
            let beside = down.abs() < 0.2 * a.size && gap > 0.0 && gap < 1.6 * a.size;
            if over && va > vb && va - vb < 0.25 * va + 0.21 {
                out.push(Dim::new(*vb, round(f64::midpoint(*va, *vb)), *va));
            } else if beside && *vb > 0.0 && *vb <= 0.2 && *vb < 0.3 * va {
                out.push(Dim::new(round(va - vb), *va, round(va + vb)));
            }
        }
    }
    if out.len() > MAX_PAIRS {
        return Err("the package outline has more tolerances than a drawing".into());
    }
    Ok(out)
}

/// What a measured size is, to choose between printed tolerances with the same middle.
#[derive(Clone, Copy, PartialEq)]
enum Extent {
    /// Across a terminal: the tightest, as lead frames are cut.
    Width,
    /// How far a terminal or the exposed pad reaches: the widest.
    Length,
}

/// The printed tolerance of a measured size.
fn tolerance(pairs: &[Dim], v: f64, extent: Extent) -> Option<Dim> {
    let sign = if extent == Extent::Width { 1.0 } else { -1.0 };
    pairs
        .iter()
        .filter(|d| near(d.nominal(), v))
        .min_by(|a, b| (sign * a.tolerance()).total_cmp(&(sign * b.tolerance())))
        .copied()
}

/// Body height `A`, standoff `A1` and terminal thickness `A3`.
fn height(page: &Page, pairs: &[Dim], dims: &mut Table, notes: &mut Vec<String>) {
    let most = page.words.windows(4).find_map(|w| {
        (w[1].text == "mm" && w[2].text == "max" && w[3].text == "height")
            .then(|| value(&w[0]))
            .flatten()
    });
    let a = most.map(|m| {
        pairs
            .iter()
            .find(|d| near(d.maximum(), m))
            .copied()
            .unwrap_or_else(|| Dim::max_only(m))
    });
    dims.set(
        "A",
        a.unwrap_or_else(|| {
            notes.push("no body height found: 1.0 mm assumed".into());
            Dim::max_only(1.0)
        }),
    );
    let standoff = pairs
        .iter()
        .find(|d| d.minimum().abs() < 1e-9 && d.maximum() <= 0.1);
    dims.set("A1", standoff.copied().unwrap_or(Dim::new(0.0, 0.02, 0.05)));
    let thickness = page.words.windows(2).find_map(|w| {
        let inner = w[0].text.strip_prefix('(')?.strip_suffix(')')?;
        let v: f64 = inner.parse().ok()?;
        (w[1].text == "TYP" && (0.05..0.4).contains(&v)).then_some(v)
    });
    dims.set(
        "A3",
        Dim {
            nom: Some(thickness.unwrap_or(0.2)),
            qualifier: Qualifier::Reference,
            ..Dim::default()
        },
    );
}

// Lines.

#[derive(Clone, Copy, PartialEq)]
enum Ink {
    /// Blue: metal.
    Metal,
    /// Green: solder mask opening.
    Mask,
    /// Red: stencil.
    Paste,
}

fn ink(s: &Stroke) -> Option<Ink> {
    let [r, g, b] = s.color;
    if b > 200 && r < 90 {
        Some(Ink::Metal)
    } else if g > 180 && b < 90 && r < 180 {
        Some(Ink::Mask)
    } else if r > 200 && g < 90 && b < 90 {
        Some(Ink::Paste)
    } else {
        None
    }
}

/// Refuses lines that would take too long to make shapes of, which no drawing has.
fn check_lines(lines: &[Ring]) -> Result<(), String> {
    let too_many = || "the page has more coloured lines than a drawing".to_owned();
    let mut pieces: Vec<[P2; 2]> = Vec::new();
    for line in lines {
        if pieces.len() + line.len() > MAX_PIECES {
            return Err(too_many());
        }
        pieces.extend(line.windows(2).map(bounds));
    }
    // From left to right, so that the search for those a piece can meet ends behind it.
    pieces.sort_by(|a, b| a[0][0].total_cmp(&b[0][0]));
    let mut crossings = 0;
    for (k, a) in pieces.iter().enumerate() {
        let near = pieces[k + 1..].iter().take_while(|b| b[0][0] <= a[1][0]);
        crossings += near
            .filter(|b| b[0][1] <= a[1][1] && a[0][1] <= b[1][1])
            .count();
        if crossings > MAX_CROSSINGS {
            return Err(too_many());
        }
    }
    Ok(())
}

/// The closed shapes lines make: outlines, counter-clockwise, without what lies inside them.
fn faces(lines: &[Ring]) -> Vec<Ring> {
    let snapped: Vec<Ring> = lines
        .iter()
        .map(|l| {
            l.iter()
                .map(|p| p.map(|v| (v * 1e3).round() / 1e3))
                .collect()
        })
        .collect();
    let all: Vec<P2> = snapped.iter().flatten().copied().collect();
    if all.is_empty() {
        return Vec::new();
    }
    let b = bounds(&all);
    let sheet = plan::rect([b[0][0] - 1.0, b[0][1] - 1.0, b[1][0] + 1.0, b[1][1] + 1.0]);
    sheet
        .slice_by(&snapped, FillRule::NonZero)
        .into_iter()
        .filter_map(|shape| shape.into_iter().next())
        .filter(|ring| signed_area(ring) > 0.01 && bounds(ring)[0][0] > b[0][0] - 0.5)
        .collect()
}

fn middle(b: &[P2; 2]) -> P2 {
    [
        f64::midpoint(b[0][0], b[1][0]),
        f64::midpoint(b[0][1], b[1][1]),
    ]
}

fn extent(b: &[P2; 2]) -> P2 {
    [b[1][0] - b[0][0], b[1][1] - b[0][1]]
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.007
}

/// To the 5 µm these drawings are dimensioned in.
fn round(v: f64) -> f64 {
    let v = (v * 200.0).round() / 200.0;
    // Not -0.
    v + 0.0
}

fn overlap(a: &Ring, b: &Ring) -> f64 {
    a.overlay(b, OverlayRule::Intersect, FillRule::NonZero)
        .iter()
        .flatten()
        .map(|r| signed_area(r))
        .sum()
}

/// Most corners of a pad read as boxes, a comb of 12 teeth. The work of [`boxes`] grows with
/// the sixth power of the corners of a staircase.
const MAX_CORNERS: usize = 48;

/// The sharp corners of an outline of level and upright edges, each with the radius that
/// rounds it. A round end counts as two corners. `None` for other shapes and for more than
/// [`MAX_CORNERS`].
fn corners(ring: &[P2]) -> Option<Vec<(P2, f64)>> {
    // Edges as (axis they run along, direction, first point, last point), runs joined.
    struct Edge {
        axis: usize,
        way: f64,
        from: P2,
        to: P2,
        last: usize,
    }
    let n = ring.len();
    let mut edges: Vec<Edge> = Vec::new();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let axis = usize::from(d[1].abs() > d[0].abs());
        // A curve starts at a twelfth of a right angle or more from its tangent.
        if d[1 - axis].abs() > 0.05 * d[axis].abs() || d[axis].abs() < 0.004 {
            continue;
        }
        let way = d[axis].signum();
        match edges.last_mut() {
            Some(e) if e.axis == axis && e.way * way > 0.0 && near(e.to[1 - axis], a[1 - axis]) => {
                (e.to, e.last) = (b, i);
            }
            _ => edges.push(Edge {
                axis,
                way,
                from: a,
                to: b,
                last: i,
            }),
        }
    }
    if edges.len() > 2 {
        let (first, last) = (&edges[0], &edges[edges.len() - 1]);
        if first.axis == last.axis
            && first.way * last.way > 0.0
            && near(first.from[1 - first.axis], last.to[1 - first.axis])
        {
            let last = edges.pop()?;
            edges[0].from = last.from;
        }
    }
    if edges.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    for i in 0..edges.len() {
        let (e, f) = (&edges[i], &edges[(i + 1) % edges.len()]);
        if e.axis != f.axis {
            let mut c = [0.0; 2];
            c[e.axis] = f.from[e.axis];
            c[f.axis] = e.to[f.axis];
            let cut = (c[e.axis] - e.to[e.axis]).abs();
            let other = (c[f.axis] - f.from[f.axis]).abs();
            if (cut - other).abs() > 0.02 {
                return None;
            }
            out.push((c, f64::midpoint(cut, other)));
        } else if e.way * f.way < 0.0 {
            // A round end: as far as the curve between the two edges reaches.
            let mut k = e.last;
            let mut reach = e.to[e.axis] * e.way;
            for _ in 0..n {
                k = (k + 1) % n;
                reach = reach.max(ring[k][e.axis] * e.way);
                if near(ring[k][0], f.from[0]) && near(ring[k][1], f.from[1]) {
                    break;
                }
            }
            for end in [e.to, f.from] {
                let mut c = end;
                c[e.axis] = reach * e.way;
                out.push((c, (reach * e.way - end[e.axis]).abs()));
            }
        } else {
            return None;
        }
    }
    (4..=MAX_CORNERS).contains(&out.len()).then_some(out)
}

/// The leg of a 45 degree corner, if the outline has one.
fn chamfer(ring: &[P2]) -> Option<f64> {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            [(b[0] - a[0]).abs(), (b[1] - a[1]).abs()]
        })
        .find(|d| d[0] > 0.08 && (d[0] - d[1]).abs() < 0.01)
        .map(|d| d[0])
}

/// The fewest boxes, largest first, that together cover a shape of level and upright edges.
fn boxes(ring: &[P2]) -> Vec<[f64; 4]> {
    let lines = |k: usize| {
        let mut v: Vec<f64> = ring.iter().map(|p| p[k]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    let (xs, ys) = (lines(0), lines(1));
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let full: Vec<Vec<bool>> = (0..nx)
        .map(|i| {
            (0..ny)
                .map(|j| {
                    ring_contains(
                        ring,
                        [
                            f64::midpoint(xs[i], xs[i + 1]),
                            f64::midpoint(ys[j], ys[j + 1]),
                        ],
                    )
                })
                .collect()
        })
        .collect();
    let mut left = full.clone();
    let mut out = Vec::new();
    while left.iter().flatten().any(|c| *c) {
        let mut best: Option<([usize; 4], f64, f64)> = None;
        for (i0, j0) in (0..nx).flat_map(|i| (0..ny).map(move |j| (i, j))) {
            for (i1, j1) in (i0..nx).flat_map(|i| (j0..ny).map(move |j| (i, j))) {
                let cells = || (i0..=i1).flat_map(|i| (j0..=j1).map(move |j| (i, j)));
                if !cells().all(|(i, j)| full[i][j]) {
                    continue;
                }
                let area = |i: usize, j: usize| (xs[i + 1] - xs[i]) * (ys[j + 1] - ys[j]);
                let fresh: f64 = cells()
                    .filter(|(i, j)| left[*i][*j])
                    .map(|(i, j)| area(i, j))
                    .sum();
                let whole: f64 = cells().map(|(i, j)| area(i, j)).sum();
                let better = best.is_none_or(|(_, f, w)| {
                    fresh > f + 1e-9 || ((fresh - f).abs() <= 1e-9 && whole > w + 1e-9)
                });
                if better {
                    best = Some(([i0, j0, i1, j1], fresh, whole));
                }
            }
        }
        let Some(([i0, j0, i1, j1], ..)) = best else {
            break;
        };
        for column in &mut left[i0..=i1] {
            column[j0..=j1].fill(false);
        }
        out.push([xs[i0], ys[j0], xs[i1 + 1], ys[j1 + 1]]);
    }
    out
}

// Board layout.

/// A land: the metal, or the mask opening over larger metal.
struct Pad {
    ring: Ring,
    /// Bounds of the metal under the mask, for a mask-defined pad.
    metal: Option<[P2; 2]>,
}

struct Lands {
    pads: Vec<Pad>,
    /// Vias: centre and diameter.
    holes: Vec<(P2, f64)>,
    /// Whole numbers on the page and their places.
    labels: Vec<(u32, P2)>,
    /// Corner radii printed as `(R0.05)`.
    radii: Vec<f64>,
}

/// Where a captioned view ends on the page, and its scale in page units per millimetre.
fn view(page: &Page, caption: &str) -> Result<(f64, f64), String> {
    let caption = find(page, caption).ok_or("the view has no caption")?;
    let scale = page
        .words
        .windows(2)
        .filter(|w| w[0].text == "SCALE:")
        .filter(|w| w[0].y > caption.y && w[0].y < caption.y + 60.0)
        .filter_map(|w| number_of(w[1].text.strip_suffix('X')?))
        .find(|s| SCALES.contains(s))
        .ok_or("the view gives no scale")?;
    Ok((caption.y - caption.size, scale * POINTS))
}

/// The lines of a page: strokes of two points or more, all of them possible places.
fn strokes(page: &Page) -> impl Iterator<Item = &Stroke> {
    page.strokes.iter().filter(|s| {
        // Also leaves out NaN.
        s.points.len() > 1 && s.points.iter().flatten().all(|v| v.abs() <= MAX_PAGE)
    })
}

fn to_mm(s: &Stroke, scale: f64) -> Ring {
    s.points
        .iter()
        .map(|p| [p[0] / scale, -p[1] / scale])
        .collect()
}

fn lands(page: &Page) -> Result<Lands, String> {
    let (floor, scale) = view(page, "LAND PATTERN EXAMPLE")?;
    let above = |s: &&Stroke| s.points.iter().all(|p| p[1] < floor);
    let of = |i: Ink| {
        strokes(page)
            .filter(above)
            .filter(move |s| ink(s) == Some(i))
    };
    // Metal hidden under the mask is dashed, often as separate thinner pieces.
    let pen = of(Ink::Metal).map(|s| s.width).fold(0.0, f64::max);
    let hidden = |s: &Stroke| s.dashed || s.width < 0.8 * pen;
    let rings = |i: Ink| {
        let lines: Vec<Ring> = of(i)
            .filter(|s| i != Ink::Metal || !hidden(s))
            .map(|s| to_mm(s, scale))
            .collect();
        check_lines(&lines).map(|()| faces(&lines))
    };
    let dashes: Vec<P2> = of(Ink::Metal)
        .filter(|s| hidden(s))
        .flat_map(|s| to_mm(s, scale))
        .take(MAX_PIECES + 1)
        .collect();
    if dashes.len() > MAX_PIECES {
        return Err("the board layout has more dashed lines than a drawing".into());
    }
    let metal = rings(Ink::Metal)?;
    let mut holes = Vec::new();
    let mut pads = Vec::new();
    for ring in &metal {
        let b = bounds(ring);
        let (w, h) = (b[1][0] - b[0][0], b[1][1] - b[0][1]);
        let round = near(w, h)
            && w < 0.6
            && (signed_area(ring) / (w * h) - std::f64::consts::FRAC_PI_4).abs() < 0.03;
        let within = metal
            .iter()
            .any(|o| signed_area(o) > 2.0 * w * h && ring_contains(o, middle(&b)));
        if round && within {
            holes.push((middle(&b), w));
        } else {
            pads.push(Pad {
                ring: ring.clone(),
                metal: None,
            });
        }
    }
    for ring in rings(Ink::Mask)? {
        let b = bounds(&ring);
        // An opening around metal drawn solid is that pad's own, not another pad.
        if metal
            .iter()
            .any(|m| ring_contains(&ring, middle(&bounds(m))))
        {
            continue;
        }
        let around: Vec<P2> = dashes
            .iter()
            .copied()
            .filter(|p| (0..2).all(|k| p[k] > b[0][k] - 0.2 && p[k] < b[1][k] + 0.2))
            .collect();
        pads.push(Pad {
            ring,
            metal: (!around.is_empty()).then(|| bounds(&around)),
        });
    }
    if pads.is_empty() {
        return Err("no pads found in the board layout: are its lines coloured?".into());
    }
    let labels: Vec<(u32, P2)> = page
        .words
        .iter()
        .filter(|w| w.y < floor)
        .filter_map(|w| {
            let n: u32 = w.text.parse().ok()?;
            let center = [f64::midpoint(w.x0, w.x1), w.y - 0.35 * w.size];
            Some((n, [center[0] / scale, -center[1] / scale]))
        })
        .collect();
    if labels.len() > MAX_NUMBERS {
        return Err("the board layout has more numbers than a drawing".into());
    }
    let radii = page
        .words
        .iter()
        .filter_map(|w| {
            w.text
                .trim_matches(['(', ')'])
                .strip_prefix('R')?
                .parse()
                .ok()
        })
        .collect();
    Ok(Lands {
        pads,
        holes,
        labels,
        radii,
    })
}

impl Lands {
    /// A measured corner radius: as printed when that is what was drawn.
    fn radius(&self, measured: f64) -> f64 {
        let printed = self.radii.iter().find(|r| (*r - measured).abs() < 0.01);
        printed.copied().unwrap_or_else(|| round(measured))
    }

    /// Moves everything so that the package centre is the origin.
    fn shift(&mut self, d: P2) {
        let by = |p: &mut P2| *p = [p[0] + d[0], p[1] + d[1]];
        for p in &mut self.pads {
            p.ring.iter_mut().for_each(by);
            p.metal.iter_mut().flatten().for_each(by);
        }
        self.holes.iter_mut().for_each(|h| by(&mut h.0));
        self.labels.iter_mut().for_each(|l| by(&mut l.1));
    }
}

impl Pad {
    fn custom(&self, number: &str, lands: &Lands, notes: &mut Vec<String>) -> CustomPad {
        let mut pad = CustomPad {
            number: number.to_owned(),
            ..CustomPad::default()
        };
        let b = bounds(&self.ring);
        let shape = corners(&self.ring).unwrap_or_else(|| {
            notes.push(format!(
                "pad {number} has slanted or curved sides, or too many corners: its bounding box is used"
            ));
            plan::rect([b[0][0], b[0][1], b[1][0], b[1][1]])
                .into_iter()
                .map(|p| (p, 0.0))
                .collect()
        });
        let shape: Vec<(P2, f64)> = shape
            .iter()
            .map(|(p, r)| (p.map(round), lands.radius(*r)))
            .collect();
        // The usual radius, and the corners that differ.
        let radius = shape
            .iter()
            .map(|c| c.1)
            .max_by_key(|r| shape.iter().filter(|c| near(c.1, *r)).count())
            .unwrap_or(0.0);
        pad.radius = Some(radius);
        let ring: Ring = shape.iter().map(|c| c.0).collect();
        if let ([_, _, _, _], None) = (ring.as_slice(), &self.metal) {
            let b = bounds(&ring);
            pad.at = middle(&b).map(|v| (v * 1e4).round() / 1e4);
            pad.size = extent(&b).map(round);
            return pad;
        }
        pad.boxes = boxes(&ring);
        pad.corner_radii = shape
            .iter()
            .filter(|c| !near(c.1, radius))
            .map(|(p, r)| [p[0], p[1], *r])
            .collect();
        if let Some(m) = self.metal {
            let m = m.map(|p| p.map(round));
            pad.metal = vec![[m[0][0], m[0][1], m[1][0], m[1][1]]];
        }
        pad
    }
}

/// The pads of `rows` in pin order, counter-clockwise seen from the top, starting where the
/// printed numbers fit best; also how many numbers fit.
fn number(rows: &[usize], lands: &Lands, body: P2) -> (Vec<usize>, usize) {
    let mut order: Vec<(f64, usize)> = rows
        .iter()
        .map(|k| {
            let c = middle(&bounds(&lands.pads[*k].ring));
            // From the top left corner, so that pin 1 is there without numbers.
            let turn = (c[1] / body[1]).atan2(c[0] / body[0]) - 0.75 * std::f64::consts::PI;
            (turn.rem_euclid(std::f64::consts::TAU), *k)
        })
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = order.len();
    let fits = |start: usize| {
        lands
            .labels
            .iter()
            .filter(|(v, _)| (1..=n).contains(&(*v as usize)))
            .filter(|(v, at)| {
                let b = bounds(&lands.pads[order[(start + *v as usize - 1) % n].1].ring);
                (0..2).all(|k| at[k] > b[0][k] - 0.35 && at[k] < b[1][k] + 0.35)
            })
            .count()
    };
    let start = (0..n).rev().max_by_key(|s| fits(*s)).unwrap_or_default();
    let found = if n > 0 { fits(start) } else { 0 };
    ((0..n).map(|k| order[(start + k) % n].1).collect(), found)
}

/// The smallest usual distance between neighbouring terminals on an edge.
fn pitch(pads: &[CustomPad]) -> Option<f64> {
    let mut gaps: Vec<f64> = Vec::new();
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let mut at: Vec<f64> = pads
            .iter()
            .filter_map(|p| p.terminals.first())
            .filter(|t| t.edge == side)
            .map(|t| t.at)
            .collect();
        at.sort_by(f64::total_cmp);
        gaps.extend(at.windows(2).map(|w| round(w[1] - w[0])));
    }
    let count = |g: f64| gaps.iter().filter(|o| near(**o, g)).count();
    gaps.iter()
        .copied()
        .max_by(|a, b| count(*a).cmp(&count(*b)).then(b.total_cmp(a)))
}

// Package outline.

/// The bottom view, turned to be seen from the top, its centre at the origin.
struct View {
    faces: Vec<Ring>,
    /// Body size as drawn.
    body: P2,
    /// Body size with tolerances.
    size: [Dim; 2],
    /// What to add to the board layout's coordinates to centre it on the package.
    offset: P2,
}

/// The sides of the body that a box touches.
fn edges(b: &[P2; 2], body: P2) -> Vec<Side> {
    let (hx, hy) = (body[0] / 2.0, body[1] / 2.0);
    [
        (Side::Left, b[0][0] + hx),
        (Side::Right, hx - b[1][0]),
        (Side::Bottom, b[0][1] + hy),
        (Side::Top, hy - b[1][1]),
    ]
    .into_iter()
    .filter(|(_, gap)| gap.abs() < TOUCH)
    .map(|(s, _)| s)
    .collect()
}

fn bottom_view(page: &Page, pairs: &[Dim], lands: &Lands) -> Result<View, String> {
    let lines: Vec<Ring> = strokes(page)
        .filter(|s| ink(s) == Some(Ink::Metal))
        .map(|s| s.points.clone())
        .collect();
    check_lines(&lines)?;
    let frames = connected(&lines);
    let mut views = 0;
    let mut best: Option<(f64, View)> = None;
    for frame in frames {
        let (w, h) = (frame[1][0] - frame[0][0], frame[1][1] - frame[0][1]);
        if w.min(h) < 20.0 {
            continue;
        }
        let inside: Vec<&Ring> = lines
            .iter()
            .filter(|l| {
                l.iter()
                    .all(|p| (0..2).all(|k| p[k] > frame[0][k] - 0.5 && p[k] < frame[1][k] + 0.5))
            })
            .collect();
        if inside.len() < 3 * lands.pads.len() {
            continue;
        }
        let c = middle(&frame);
        let mut tried: Vec<f64> = Vec::new();
        for e in pairs {
            let scale = w / e.nominal();
            // The body's other side must fit another printed size at the same scale.
            let Some(d) = pairs
                .iter()
                .filter(|d| (h / d.nominal() / scale - 1.0).abs() < 0.004)
                .min_by(|a, b| a.tolerance().total_cmp(&b.tolerance()))
            else {
                continue;
            };
            if tried.iter().any(|s| (s / scale - 1.0).abs() < 0.001) || w / scale < 0.5 {
                continue;
            }
            tried.push(scale);
            views += 1;
            if views > MAX_VIEWS {
                return Err("the package outline fits its printed sizes in too many ways".into());
            }
            // Seen from below: turned over about the level or the upright axis.
            for (sx, sy) in [(1.0, 1.0), (-1.0, -1.0)] {
                let turned: Vec<Ring> = inside
                    .iter()
                    .map(|l| {
                        l.iter()
                            .map(|p| [sx * (p[0] - c[0]) / scale, sy * (p[1] - c[1]) / scale])
                            .collect()
                    })
                    .collect();
                let body = [w / scale, h / scale];
                let faces: Vec<Ring> = faces(&turned)
                    .into_iter()
                    .filter(|f| edges(&bounds(f), body).len() < 3)
                    .collect();
                let mut view = View {
                    faces,
                    body,
                    size: [*e, *d],
                    offset: [0.0; 2],
                };
                let score = view.fit(&lands.pads);
                if best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, view));
                }
            }
        }
    }
    // Most of the pads must have a terminal under them.
    best.filter(|b| b.0 > 0.7).map(|b| b.1).ok_or_else(|| {
        "the bottom view of the package outline could not be matched to the board layout".into()
    })
}

/// Bounds of the groups of lines that touch.
fn connected(lines: &[Ring]) -> Vec<[P2; 2]> {
    let mut groups = Sets::new(lines.len());
    let ends = |l: &Ring| [l[0], l[l.len() - 1]];
    for i in 0..lines.len() {
        for j in 0..i {
            let touch = ends(&lines[i]).iter().any(|p| {
                ends(&lines[j])
                    .iter()
                    .any(|q| (p[0] - q[0]).abs() < 0.3 && (p[1] - q[1]).abs() < 0.3)
            });
            if touch {
                groups.join(i, j);
            }
        }
    }
    let mut out: Vec<(usize, Vec<P2>)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let r = groups.find(i);
        match out.iter_mut().find(|(k, _)| *k == r) {
            Some((_, p)) => p.extend(l),
            None => out.push((r, l.clone())),
        }
    }
    out.iter().map(|(_, p)| bounds(p)).collect()
}

impl View {
    /// Finds the offset that puts the board layout over the terminals, and how well they
    /// then agree: the share of pads with a terminal under them.
    fn fit(&mut self, pads: &[Pad]) -> f64 {
        let all: Vec<P2> = pads.iter().flat_map(|p| p.ring.iter().copied()).collect();
        self.offset = middle(&bounds(&all)).map(|v| -v);
        // Along an edge a terminal and its land share their centre line.
        for _ in 0..3 {
            let mut off: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
            let mut inner: Option<(f64, P2)> = None;
            for (pad, own) in pads.iter().zip(self.owners_moved(pads)) {
                let [face] = own.as_slice() else {
                    continue;
                };
                let f = bounds(&self.faces[*face]);
                let l = bounds(&pad.ring);
                let (cf, cl) = (middle(&f), middle(&l));
                let gap = [
                    cf[0] - cl[0] - self.offset[0],
                    cf[1] - cl[1] - self.offset[1],
                ];
                match edges(&f, self.body).as_slice() {
                    [Side::Left | Side::Right] => off[1].push(gap[1]),
                    [Side::Top | Side::Bottom] => off[0].push(gap[0]),
                    [] => {
                        let area = signed_area(&pad.ring);
                        if inner.is_none_or(|i| area > i.0) {
                            inner = Some((area, gap));
                        }
                    }
                    _ => {}
                }
            }
            for (k, off) in off.iter_mut().enumerate() {
                off.sort_by(f64::total_cmp);
                let step = off.get(off.len() / 2).copied().or(inner.map(|i| i.1[k]));
                self.offset[k] += step.unwrap_or(0.0);
            }
        }
        let owned = self.owners_moved(pads);
        owned.iter().filter(|o| !o.is_empty()).count() as f64 / pads.len() as f64
    }

    fn owners_moved(&self, pads: &[Pad]) -> Vec<Vec<usize>> {
        let moved: Vec<Ring> = pads
            .iter()
            .map(|p| {
                p.ring
                    .iter()
                    .map(|q| [q[0] + self.offset[0], q[1] + self.offset[1]])
                    .collect()
            })
            .collect();
        self.match_faces(&moved)
    }

    /// The terminals under each pad, once the pads are centred on the package.
    fn owners(&self, pads: &[Pad]) -> Vec<Vec<usize>> {
        let rings: Vec<Ring> = pads.iter().map(|p| p.ring.clone()).collect();
        self.match_faces(&rings)
    }

    fn match_faces(&self, pads: &[Ring]) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); pads.len()];
        let boxes: Vec<[P2; 2]> = pads.iter().map(bounds).collect();
        for (i, f) in self.faces.iter().enumerate() {
            let area = signed_area(f);
            let [lo, hi] = bounds(f);
            // Most pairs are far apart: only boxes that meet are worth the overlay.
            let meets = |[a, b]: &[P2; 2]| (0..2).all(|k| a[k] <= hi[k] && lo[k] <= b[k]);
            // Plastic between the teeth of a terminal lies over no pad.
            let owner = pads
                .iter()
                .zip(&boxes)
                .map(|(p, b)| if meets(b) { overlap(p, f) } else { 0.0 })
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, o)| *o > 0.5 * area);
            if let Some((k, _)) = owner {
                out[k].push(i);
            }
        }
        out
    }
}

/// A terminal's outline as bars running in from the body edges.
fn terminals(ring: &Ring, body: P2, size: &mut impl FnMut(f64, Extent) -> Dim) -> Vec<Terminal> {
    let b = bounds(ring);
    let shape = corners(ring).unwrap_or_else(|| {
        plan::rect([b[0][0], b[0][1], b[1][0], b[1][1]])
            .into_iter()
            .map(|p| (p, 0.0))
            .collect()
    });
    let sharp: Ring = shape.iter().map(|c| c.0).collect();
    boxes(&sharp)
        .into_iter()
        .map(|r| {
            let [x0, y0, x1, y1] = r;
            let (hx, hy) = (body[0] / 2.0, body[1] / 2.0);
            // Distance from the edge to the near and the far end, for each side.
            let reach = |s: Side| match s {
                Side::Left => (x0 + hx, x1 + hx),
                Side::Right => (hx - x1, hx - x0),
                Side::Bottom => (y0 + hy, y1 + hy),
                Side::Top => (hy - y1, hy - y0),
            };
            let (w, h) = (x1 - x0, y1 - y0);
            let run = |s: Side| match s {
                Side::Left | Side::Right => w,
                Side::Top | Side::Bottom => h,
            };
            let sides = [Side::Left, Side::Bottom, Side::Right, Side::Top];
            let touching = edges(&[[x0, y0], [x1, y1]], body);
            let edge = touching
                .into_iter()
                .max_by(|a, b| run(*a).total_cmp(&run(*b)))
                .or_else(|| {
                    sides
                        .into_iter()
                        .min_by(|a, b| reach(*a).0.total_cmp(&reach(*b).0))
                })
                .unwrap_or(Side::Left);
            let (from, to) = reach(edge);
            let (at, width) = match edge {
                Side::Left | Side::Right => (f64::midpoint(y0, y1), h),
                Side::Top | Side::Bottom => (f64::midpoint(x0, x1), w),
            };
            // Corners of the bar's inner end that are corners of the outline too.
            let inner = |p: P2| match edge {
                Side::Left => near(p[0], x1),
                Side::Right => near(p[0], x0),
                Side::Bottom => near(p[1], y1),
                Side::Top => near(p[1], y0),
            };
            let on_box =
                |p: P2| (near(p[0], x0) || near(p[0], x1)) && (near(p[1], y0) || near(p[1], y1));
            let radius = shape
                .iter()
                .filter(|(p, _)| inner(*p) && on_box(*p))
                .map(|c| c.1)
                .fold(0.0, f64::max);
            Terminal {
                edge,
                at: round(at),
                width: size(width, Extent::Width),
                length: size(to, Extent::Length),
                setback: if from.abs() < TOUCH { 0.0 } else { round(from) },
                radius: round(radius),
            }
        })
        .collect()
}

// Stencil.

/// The exposed pad's paste windows as a grid: count, window size and pitch.
fn windows(page: &Page, lands: &Lands, exposed: &Ring) -> Option<([usize; 2], P2, P2)> {
    let (floor, scale) = view(page, "SOLDER PASTE EXAMPLE").ok()?;
    let lines: Vec<Ring> = strokes(page)
        .filter(|s| ink(s) == Some(Ink::Paste) && s.points.iter().all(|p| p[1] < floor))
        .map(|s| to_mm(s, scale))
        .collect();
    check_lines(&lines).ok()?;
    let found: Vec<[P2; 2]> = faces(&lines).iter().map(bounds).collect();
    if found.is_empty() {
        return None;
    }
    // The other apertures follow the pads, so the two pages share their extent.
    let center = |b: &[[P2; 2]]| {
        let points: Vec<P2> = b.iter().flatten().copied().collect();
        middle(&bounds(&points))
    };
    let pads: Vec<[P2; 2]> = lands.pads.iter().map(|p| bounds(&p.ring)).collect();
    let (from, to) = (center(&found), center(&pads));
    let inside: Vec<[P2; 2]> = found
        .iter()
        .map(|b| b.map(|p| [p[0] - from[0] + to[0], p[1] - from[1] + to[1]]))
        .filter(|b| ring_contains(exposed, middle(b)))
        .collect();
    let first = extent(inside.first()?);
    if !inside
        .iter()
        .all(|b| near(extent(b)[0], first[0]) && near(extent(b)[1], first[1]))
    {
        return None;
    }
    let mut count = [0; 2];
    let mut pitch = [0.0; 2];
    for k in 0..2 {
        let mut at: Vec<f64> = inside.iter().map(|b| middle(b)[k]).collect();
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| near(*a, *b));
        count[k] = at.len();
        pitch[k] = if at.len() > 1 {
            (at[at.len() - 1] - at[0]) / (at.len() - 1) as f64
        } else {
            first[k]
        };
        if at.windows(2).any(|w| !near(w[1] - w[0], pitch[k])) {
            return None;
        }
    }
    (count[0] * count[1] == inside.len()).then_some((count, first, pitch))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: [u8; 3] = [0, 0, 255];
    const GREEN: [u8; 3] = [110, 242, 0];
    const RED: [u8; 3] = [255, 0, 0];

    /// One view: millimetres to page units about a centre.
    struct Sheet {
        page: Page,
        scale: f64,
        at: P2,
        /// Page direction of +Y: up in a top view, down in a bottom view.
        up: f64,
    }

    impl Sheet {
        fn new(number: u32, scale: f64, up: f64) -> Self {
            Sheet {
                page: Page {
                    number,
                    ..Page::default()
                },
                scale: scale * POINTS,
                at: [300.0, 250.0],
                up,
            }
        }

        fn place(&self, p: P2) -> P2 {
            [
                self.at[0] + p[0] * self.scale,
                self.at[1] - self.up * p[1] * self.scale,
            ]
        }

        fn ring(&mut self, ring: &Ring, color: [u8; 3], width: f64) {
            let mut points: Vec<P2> = ring.iter().map(|p| self.place(*p)).collect();
            points.push(points[0]);
            // Each side on its own, as drawings have them.
            for w in points.windows(2) {
                self.page.strokes.push(Stroke {
                    points: w.to_vec(),
                    color,
                    width,
                    dashed: false,
                });
            }
        }

        fn text(&mut self, text: &str, at: P2) {
            let mut x = at[0];
            for t in text.split(' ') {
                let w = 4.0 * t.len() as f64;
                self.page.words.push(Word {
                    text: t.into(),
                    x0: x,
                    x1: x + w,
                    y: at[1],
                    size: 7.0,
                });
                x += w + 4.0;
            }
        }

        /// A label centred on a point of the view.
        fn label(&mut self, text: &str, p: P2) {
            let [x, y] = self.place(p);
            self.text(text, [x - 2.0 * text.len() as f64, y + 2.45]);
        }
    }

    fn rounded(b: [f64; 4], r: f64) -> Ring {
        plan::round(&plan::rect(b), &[r; 4])
    }

    /// A 4 x 3 mm part: two pads on the left, a mask-defined one along the right edge and an
    /// L across the bottom left corner, about an off-centre exposed pad with vias.
    fn part() -> Vec<Page> {
        let l = |x0: f64, y0: f64| {
            vec![
                [x0, -1.1],
                [x0, -0.85],
                [-1.2, -0.85],
                [-1.2, y0],
                [-1.45, y0],
                [-1.45, -1.1],
            ]
            .into_iter()
            .rev()
            .collect::<Ring>()
        };
        let left = [0.75, 0.25];

        let mut outline = Sheet::new(4, 10.0, -1.0);
        outline.text("XYZ0004A VQFN - 1 mm max height", [60.0, 40.0]);
        outline.text("PACKAGE OUTLINE", [60.0, 55.0]);
        outline.ring(&plan::rect([-2.0, -1.5, 2.0, 1.5]), BLUE, 0.6);
        for y in left {
            outline.ring(&rounded([-2.0, y - 0.125, -1.6, y + 0.125], 0.0), BLUE, 0.6);
        }
        outline.ring(&l(-2.0, -1.5), BLUE, 0.6);
        outline.ring(&plan::rect([1.6, -1.0, 2.0, 1.0]), BLUE, 0.6);
        outline.ring(
            &vec![
                [-0.8, -0.5],
                [1.0, -0.5],
                [1.0, 0.7],
                [-0.6, 0.7],
                [-0.8, 0.5],
            ],
            BLUE,
            0.6,
        );
        for (k, (hi, lo)) in [
            ("4.1", "3.9"),
            ("3.1", "2.9"),
            ("0.3", "0.2"),
            ("0.5", "0.3"),
            ("0.05", "0.00"),
            ("1.0", "0.8"),
        ]
        .iter()
        .enumerate()
        {
            let x = 60.0 + 60.0 * k as f64;
            outline.text(hi, [x, 600.0]);
            outline.text(lo, [x, 608.0]);
        }

        let mut land = Sheet::new(5, 15.0, 1.0);
        // The view sits anywhere on its page.
        land.at = [280.0, 260.0];
        land.text("XYZ0004A VQFN", [60.0, 40.0]);
        land.text("LAND PATTERN EXAMPLE", [240.0, 500.0]);
        land.text("SCALE: 15X", [250.0, 512.0]);
        land.text("(R0.05) TYP", [60.0, 300.0]);
        let mut stencil = Sheet::new(6, 15.0, 1.0);
        stencil.text("XYZ0004A VQFN", [60.0, 40.0]);
        stencil.text("SOLDER PASTE EXAMPLE", [240.0, 500.0]);
        stencil.text("SCALE: 15X", [250.0, 512.0]);
        for (n, y) in left.iter().enumerate() {
            let ring = rounded([-2.2, y - 0.125, -1.55, y + 0.125], 0.05);
            land.ring(&ring, BLUE, 0.6);
            stencil.ring(&ring, RED, 0.6);
            land.label(&(n + 1).to_string(), [-1.9, *y]);
        }
        let ring = plan::round(&l(-2.2, -1.7), &[0.05; 6]);
        land.ring(&ring, BLUE, 0.6);
        stencil.ring(&ring, RED, 0.6);
        land.label("4", [2.0, 0.0]);
        let opening = rounded([1.55, -1.05, 2.2, 1.05], 0.05);
        land.ring(&opening, GREEN, 0.4);
        land.ring(&plan::rect([1.5, -1.1, 2.25, 1.1]), BLUE, 0.3);
        stencil.ring(&opening, RED, 0.6);
        land.ring(&rounded([-0.8, -0.5, 1.0, 0.7], 0.05), BLUE, 0.6);
        land.label("5", [0.1, 0.1]);
        for x in [-0.4, 0.6] {
            let circle: Ring = (0..32)
                .map(|k| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(k) / 32.0).sin_cos();
                    [x + 0.1 * c, -0.2 + 0.1 * s]
                })
                .collect();
            land.ring(&circle, BLUE, 0.6);
            stencil.ring(&rounded([x - 0.35, -0.4, x + 0.35, 0.6], 0.05), RED, 0.6);
        }
        vec![outline.page, land.page, stencil.page]
    }

    #[test]
    fn reads_a_drawing_without_a_table() {
        let (spec, notes) = draft(&part(), "xyz.pdf").expect("a drawing");
        assert_eq!(spec.description, "XYZ0004A, VQFN, 5 pads");
        let nominal = |s: &str| spec.dims.get(s).map(Dim::nominal);
        assert_eq!(["E", "D", "A"].map(nominal), [4.0, 3.0, 0.9].map(Some));
        assert_eq!(["E2", "D2"].map(nominal), [1.8, 1.2].map(Some));

        let pads = &spec.pins.extra;
        let numbers: Vec<&str> = pads.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(numbers, ["1", "2", "3", "4"], "{notes:?}");
        assert_eq!((pads[0].at, pads[0].size), ([-1.875, 0.75], [0.65, 0.25]));
        assert_eq!(pads[0].radius, Some(0.05));
        let t = &pads[0].terminals[0];
        assert_eq!((t.edge, t.at, t.setback), (Side::Left, 0.75, 0.0));
        assert_eq!(t.width, Dim::new(0.2, 0.25, 0.3));
        assert_eq!(t.length, Dim::new(0.3, 0.4, 0.5));
        // The L: two arms, each a terminal at its own edge.
        assert_eq!(pads[2].boxes.len(), 2);
        let edges: Vec<Side> = pads[2].terminals.iter().map(|t| t.edge).collect();
        assert!(edges.contains(&Side::Left) && edges.contains(&Side::Bottom));
        // Mask-defined: the opening, on a plate of metal.
        assert_eq!(pads[3].boxes, [[1.55, -1.05, 2.2, 1.05]]);
        assert_eq!(pads[3].metal, [[1.5, -1.1, 2.25, 1.1]]);

        let exposed = &spec.pins.exposed;
        assert_eq!(exposed.number.as_deref(), Some("5"));
        assert_eq!(exposed.at, Some([0.1, 0.1]));
        assert_eq!((exposed.size, exposed.chamfer), (None, Some(0.2)));
        let vias = exposed.vias.as_ref().expect("vias");
        assert_eq!((vias.drill, vias.positions.len()), (0.2, 2));
        assert_eq!(exposed.paste_grid, Some([2, 1]));
        assert_eq!(exposed.paste_size, Some([0.7, 1.0]));

        // FP-PDF-4.10: what is printed on the part is not in the drawing.
        assert_eq!((&spec.markings[..], spec.values.len()), (&[][..], 0));

        // The draft builds as it is.
        let made = crate::generate(&spec, crate::Pick::Nom, &BTreeMap::new());
        assert!(made.is_ok(), "{:?}", made.err());
    }

    /// A staircase outline would take [`boxes`] hours: it is read as its bounding box.
    #[test]
    fn a_staircase_is_not_cut_into_boxes() {
        let steps = |n: u32| -> Ring {
            let at = |k: u32| f64::from(k) * 0.1;
            let stairs = (0..n).flat_map(|k| [[at(k), at(k)], [at(k + 1), at(k)]]);
            stairs.chain([[at(n), at(n)], [0.0, at(n)]]).collect()
        };
        assert_eq!(corners(&steps(4)).map(|c| c.len()), Some(10));
        assert_eq!(corners(&steps(100)), None);
        let pad = Pad {
            ring: steps(100),
            metal: None,
        };
        let lands = Lands {
            pads: Vec::new(),
            holes: Vec::new(),
            labels: Vec::new(),
            radii: Vec::new(),
        };
        let mut notes = Vec::new();
        let made = pad.custom("1", &lands, &mut notes);
        assert_eq!((made.at, made.size), ([5.0, 5.0], [10.0, 10.0]));
        assert_eq!(notes.len(), 1, "{notes:?}");
    }

    const TABLE: &str = "\
8-LEAD SOIC
         MILLIMETERS
SYMBOL   MIN    NOM    MAX
A        1.35          1.75
E        5.80   6.00   6.20
e               1.27
";

    /// FP-PDF-4.8
    #[test]
    fn a_table_in_place_of_a_drawing_that_is_not_read_says_so() {
        let mut pages = part()[1..].to_vec();
        pages.push(Page::from_text(9, TABLE));
        let (spec, notes) = draft(&pages, "xyz.pdf").expect("a table");
        assert_eq!(spec.source.and_then(|s| s.page), Some(9));
        let said = notes.iter().find(|n| n.code == codes::DRAWING_UNREAD);
        let said = said.expect("a note about the drawing");
        assert!(said.message.contains("no package outline page"), "{said:?}");
        let (_, notes) = draft(&[Page::from_text(9, TABLE)], "xyz.pdf").expect("a table");
        assert!(notes.iter().all(|n| n.code != codes::DRAWING_UNREAD));
    }

    /// The drawing of [`part`] under another code, its pages from `first` on.
    fn other(first: u32) -> Vec<Page> {
        let mut pages = part();
        for (page, number) in pages.iter_mut().zip(first..) {
            page.number = number;
            for w in page.words.iter_mut().filter(|w| w.text == "XYZ0004A") {
                w.text = "DEF0010B".into();
            }
        }
        pages
    }

    /// FP-PDF-4.12
    #[test]
    fn several_drawings_are_named_and_the_first_that_reads_is_taken() {
        let of = |notes: &[Diagnostic], code: &str| {
            let those = notes.iter().filter(|n| n.code == code);
            (those.map(|n| (n.message.clone(), n.items.clone()))).collect::<Vec<_>>()
        };
        let both = [part(), other(7)].concat();
        let (spec, notes) = draft(&both, "xyz.pdf").expect("a drawing");
        assert!(spec.description.starts_with("XYZ0004A"));
        let said = of(&notes, codes::DRAWING_ELSEWHERE);
        let [(text, items)] = said.as_slice() else {
            panic!("{said:?}");
        };
        assert!(text.contains("DEF0010B (page 7)"), "{text}");
        assert_eq!(items, &["7"]);
        assert_eq!(of(&notes, codes::DRAWING_UNREAD), []);

        // The first one has no outline page.
        let broken = [part()[1..].to_vec(), other(7)].concat();
        let (spec, notes) = draft(&broken, "xyz.pdf").expect("the second drawing");
        assert!(spec.description.starts_with("DEF0010B"));
        assert_eq!(spec.source.and_then(|s| s.page), Some(7));
        let said = of(&notes, codes::DRAWING_UNREAD);
        let [(text, items)] = said.as_slice() else {
            panic!("{said:?}");
        };
        assert!(text.contains("XYZ0004A (page 5)") && text.contains("no package outline"));
        assert_eq!(items, &["5"]);
        assert_eq!(of(&notes, codes::DRAWING_ELSEWHERE), []);

        // None of them reads.
        let none = [part()[1..].to_vec(), other(7)[1..].to_vec()].concat();
        let e = draft(&none, "xyz.pdf").expect_err("no outline pages");
        assert!(matches!(&e, DraftError::Unreadable(why)
            if why.contains("XYZ0004A") && why.contains("DEF0010B")));

        // One drawing has nothing to add.
        let (_, notes) = draft(&part(), "xyz.pdf").expect("a drawing");
        assert_eq!(of(&notes, codes::DRAWING_ELSEWHERE), []);
    }

    /// FP-PDF-4.13: lines without number are refused, not followed for minutes.
    #[test]
    fn a_page_full_of_lines_is_refused() {
        // Places that look random and are the same in every run.
        let mut seed = 1_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            f64::from(seed >> 16 & 0x7fff) / 32_768.0
        };
        let mut lines = |n: usize| -> Vec<Stroke> {
            let stroke = |_| Stroke {
                points: vec![
                    [200.0 + 200.0 * next(), 175.0 + 150.0 * next()],
                    [200.0 + 200.0 * next(), 175.0 + 150.0 * next()],
                ],
                color: BLUE,
                width: 0.6,
                dashed: false,
            };
            (0..n).map(stroke).collect()
        };
        for (page, count) in [(0, 5_000), (0, 200_000), (1, 5_000), (1, 200_000)] {
            let begun = std::time::Instant::now();
            let mut pages = part();
            pages[page].strokes.extend(lines(count));
            let e = draft(&pages, "xyz.pdf").expect_err("too many lines");
            assert!(e.to_string().contains("more coloured lines"), "{e}");
            assert!(begun.elapsed().as_secs() < 20, "{:?}", begun.elapsed());
        }
        // Numbers that fit each other in every way.
        let begun = std::time::Instant::now();
        let mut pages = part();
        let numbers = (0..20_000).map(|n| Word {
            text: format!("{}", 1.0 + f64::from(n) * 1e-4),
            x0: 50.0,
            x1: 60.0,
            y: 700.0 + f64::from(n % 2) * 8.0,
            size: 7.0,
        });
        pages[0].words.extend(numbers);
        let e = draft(&pages, "xyz.pdf").expect_err("too many numbers");
        assert!(e.to_string().contains("more numbers"), "{e}");
        assert!(begun.elapsed().as_secs() < 20, "{:?}", begun.elapsed());
    }

    #[test]
    fn says_what_is_missing() {
        let e = draft(&part()[1..], "xyz.pdf").expect_err("no outline page");
        assert!(matches!(&e, DraftError::Unreadable(why) if why.contains("package outline")));
        let e = draft(&[Page::default()], "xyz.pdf").expect_err("nothing");
        assert_eq!(e, DraftError::Nothing);
        assert!(e.to_string().contains("no dimension table"), "{e}");
    }
}
