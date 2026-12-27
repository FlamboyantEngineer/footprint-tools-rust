//! Markings on top of the body: dot matrix characters and a dot at the first contact, a text in the
//! stroke font, and shapes of the caller.

use ecad_model::geometry::{Coord, to_mm as mm};

use super::{Error, Finish, Geometry, NamedMesh, Nm3, Role, Rule, Subject};
use crate::model::{PlacedMarking, marking_outline};
use crate::solid::{Material, Solid};
use crate::spec::Face;

/// A character of 5 × 7 pixels: seven rows from the top, bit 4 being the left column.
pub type Glyph = [u8; 7];

/// Columns and rows of a character, and columns from one to the next.
const COLUMNS: Coord = 5;
const ROWS: Coord = 7;
const ADVANCE: Coord = 6;
/// Largest and smallest distance between pixels, nanometres.
const PITCH: [Coord; 2] = [20_000, 170_000];
/// Side of a pixel and radius of the dot, in pixel pitches.
const PIXEL: f64 = 0.92;
const DOT: f64 = 0.72;
const DOT_SEGMENTS: usize = 24;
/// Largest cap height of a text by itself and as asked for, millimetres, and how much of the top it
/// fills at most by itself.
const TEXT: f64 = 1.2;
const MAX_TEXT: f64 = 1000.0;
const FILL: f64 = 0.85;
/// Height of the ink above the body, millimetres.
const LIFT: f64 = 0.001;

/// Characters and perhaps a pin 1 dot, laid out on the top of one body.
#[derive(Debug, Clone, PartialEq)]
pub struct Marking {
    /// Name of the solid it is on.
    pub surface: String,
    /// Middle of the top of that solid.
    pub anchor: Nm3,
    /// Distance between pixels; `None` for a marking of [`text`] or [`print()`].
    pub pitch: Option<Coord>,
    /// Centre of the pin 1 dot; `None` for a marking without it.
    pub dot: Option<[Coord; 2]>,
    /// The ink, which counts as part of the body.
    pub mesh: NamedMesh,
}

/// Lays out one line of characters in the middle of the top of `body`, along X, and a dot in the
/// corner at the first contact. [`super::View::with`] adds it to a view.
///
/// Without a `pitch` the pixels are as large as a line of two characters allows, up to 0.17 mm, and
/// smaller where a longer line needs it.
///
/// # Errors
/// When there is no block named `body` or no first contact, a character has more than five
/// columns, the text does not fit, or the colour is not within 0 to 1.
pub fn mark(
    geometry: &Geometry,
    glyphs: &[Glyph],
    pitch: Option<Coord>,
    finish: Finish,
) -> Result<Marking, Error> {
    lay_out(geometry, glyphs, pitch, finish, true)
}

/// As [`mark`] but without the dot, for a part that may go either way around.
///
/// # Errors
/// As [`mark`], but no first contact is needed, and there has to be a character with ink.
pub fn mark_text(
    geometry: &Geometry,
    glyphs: &[Glyph],
    pitch: Option<Coord>,
    finish: Finish,
) -> Result<Marking, Error> {
    if glyphs.iter().flatten().all(|row| *row == 0) {
        return Err(nothing());
    }
    lay_out(geometry, glyphs, pitch, finish, false)
}

/// Writes `text` with the stroke font of the generated models in the middle of the top of `body`,
/// along X. Without a cap `height`, in millimetres, it is as large as fits, up to 1.2 mm.
///
/// # Errors
/// As [`print()`], and when the height is not more than 0.
pub fn text(
    geometry: &Geometry,
    text: &str,
    height: Option<f64>,
    finish: Finish,
) -> Result<Marking, Error> {
    let (_, [low, high]) = top(geometry)?;
    let ink = |height: f64| {
        let line = PlacedMarking {
            name: "marking".into(),
            template: text.into(),
            text: text.into(),
            face: Face::Top,
            at: [0, 1].map(|k| mm(Coord::midpoint(low[k], high[k]))),
            height,
            rotation: 0.0,
            parameters: Vec::new(),
        };
        marking_outline(&line, false)
    };
    let height = match height {
        Some(h) if h > 0.0 && h <= MAX_TEXT => h,
        Some(_) => {
            let detail = format!("the text height has to be more than 0 and at most {MAX_TEXT} mm");
            return Err(Error::new(Rule::Range, Subject::Marking, detail));
        }
        None => {
            let [from, to] = around(&ink(1.0));
            let room = [0, 1].map(|k| FILL * mm(high[k] - low[k]) / (to[k] - from[k]));
            room[0].min(room[1]).min(TEXT)
        }
    };
    print(geometry, &ink(height), finish)
}

/// Prints shapes of your own on the top of `body`, such as a logo or a text in another font:
/// polygons, each an outline and its holes, in millimetres of the package.
///
/// # Errors
/// When there is no solid named `body`, there is no ink, a ring has fewer than three points, the ink
/// reaches beyond the top, or the colour is not within 0 to 1.
pub fn print(
    geometry: &Geometry,
    ink: &[Vec<Vec<[f64; 2]>>],
    finish: Finish,
) -> Result<Marking, Error> {
    finish.check(Subject::Marking)?;
    let (body, [low, high]) = top(geometry)?;
    if ink.iter().flatten().next().is_none() {
        return Err(nothing());
    }
    if ink
        .iter()
        .any(|polygon| polygon.iter().any(|r| r.len() < 3))
    {
        let detail = "a ring of the ink has fewer than three points";
        return Err(Error::new(Rule::Shape, Subject::Marking, detail));
    }
    let on_top = |p: &[f64; 2]| (0..2).all(|k| (mm(low[k])..=mm(high[k])).contains(&p[k]));
    if !ink.iter().flatten().flatten().all(on_top) {
        let detail = "the ink reaches beyond the top of the body";
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    Ok(inked(body, [low, high], ink, None, None, finish))
}

fn nothing() -> Error {
    Error::new(Rule::Empty, Subject::Marking, "there is nothing to print")
}

fn around(ink: &[Vec<Vec<[f64; 2]>>]) -> [[f64; 2]; 2] {
    let mut b = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for p in ink.iter().flatten().flatten() {
        for k in 0..2 {
            b[0][k] = b[0][k].min(p[k]);
            b[1][k] = b[1][k].max(p[k]);
        }
    }
    b
}

/// The solid named body, and its bounds.
fn top(geometry: &Geometry) -> Result<(&super::Primitive, [Nm3; 2]), Error> {
    let body = (geometry.solids.iter())
        .find(|s| s.role == Role::Body && s.name == "body")
        .ok_or_else(|| {
            let detail = "there is no solid named body to mark";
            Error::new(Rule::Missing, Subject::Marking, detail)
        })?;
    let bounds = body.shape.bounds();
    within_reach(&bounds)?;
    Ok((body, bounds))
}

fn within_reach(bounds: &[Nm3; 2]) -> Result<(), Error> {
    // Not `abs`, which overflows on the smallest integer.
    let far = |v: &Coord| !(-super::MAX_COORDINATE..=super::MAX_COORDINATE).contains(v);
    if bounds.iter().flatten().any(far) {
        let detail = "the package reaches further than 1 m from its origin";
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    Ok(())
}

fn lay_out(
    geometry: &Geometry,
    glyphs: &[Glyph],
    pitch: Option<Coord>,
    finish: Finish,
    dotted: bool,
) -> Result<Marking, Error> {
    finish.check(Subject::Marking)?;
    let (body, [low, high]) = top(geometry)?;
    let first = (geometry.solids.iter())
        .find(|s| s.contact.as_ref() == Some(&geometry.first_contact))
        .filter(|_| dotted);
    if dotted && first.is_none() {
        let detail = "nothing belongs to the first contact";
        return Err(Error::new(Rule::Missing, Subject::Marking, detail));
    }
    let contact = first.unwrap_or(body).shape.bounds();
    within_reach(&contact)?;
    let size = [high[0] - low[0], high[1] - low[1]];
    // From one end of the ink to the other: whole pitches and one pixel.
    let columns = (glyphs.len() as f64).mul_add(ADVANCE as f64, -2.0);
    let is_wide =
        |pitch: Coord| !glyphs.is_empty() && (columns + PIXEL) * pitch as f64 > size[0] as f64;
    let pitch = pitch.unwrap_or_else(|| {
        let two = (size[0] / 16).min(size[1] / 11).min(PITCH[1]);
        // A longer line keeps about half a pixel free at both ends.
        let all = (size[0] as f64 / (columns + 2.0)) as Coord;
        if is_wide(two) { all } else { two }
    });
    if pitch < PITCH[0] {
        let detail = "the top of the body is too small for a pixel pitch of 0.02 mm";
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    // The dot needs two rows above the characters.
    if is_wide(pitch) || pitch > size[1] / if dotted { 11 } else { ROWS } {
        let detail = format!("{} characters are larger than the body", glyphs.len());
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    if let Some(i) = (glyphs.iter()).position(|g| g.iter().any(|row| *row >> COLUMNS != 0)) {
        let detail = format!("character {i} has more than {COLUMNS} columns");
        return Err(Error::new(Rule::Shape, Subject::Marking, detail));
    }

    // One pitch in from the corner of the first contact; the lower side for one on the middle.
    let dot = first.map(|_| {
        [0, 1].map(|k| {
            if contact[0][k] + contact[1][k] > 0 {
                high[k] - pitch
            } else {
                low[k] + pitch
            }
        })
    });
    let step = mm(pitch);
    let at = [0, 1].map(|k| mm(Coord::midpoint(low[k], high[k])));
    let mut ink = Vec::new();
    for (i, glyph) in glyphs.iter().enumerate() {
        for (row, bits) in (0..ROWS).zip(glyph) {
            for column in (0..COLUMNS).filter(|c| bits >> (COLUMNS - 1 - c) & 1 == 1) {
                let from_left = (i as Coord * ADVANCE + column) as f64 - columns / 2.0;
                let x = from_left.mul_add(step, at[0]);
                let y = ((ROWS / 2 - row) as f64).mul_add(step, at[1]);
                let r = step * PIXEL / 2.0;
                ink.push(vec![vec![
                    [x - r, y - r],
                    [x + r, y - r],
                    [x + r, y + r],
                    [x - r, y + r],
                ]]);
            }
        }
    }
    if let Some(dot) = dot {
        let round = (0..DOT_SEGMENTS).map(|i| {
            let (s, c) = (std::f64::consts::TAU * i as f64 / DOT_SEGMENTS as f64).sin_cos();
            let r = step * DOT;
            [r.mul_add(c, mm(dot[0])), r.mul_add(s, mm(dot[1]))]
        });
        ink.push(vec![round.collect()]);
    }
    Ok(inked(body, [low, high], &ink, Some(pitch), dot, finish))
}

fn inked(
    body: &super::Primitive,
    [low, high]: [Nm3; 2],
    ink: &[Vec<Vec<[f64; 2]>>],
    pitch: Option<Coord>,
    dot: Option<[Coord; 2]>,
    finish: Finish,
) -> Marking {
    let z = mm(high[2]) + LIFT;
    let sheet = Solid::region_face("marking", finish.color, Material::Marking, ink, z);
    let [from, to] = around(ink);
    Marking {
        surface: body.name.clone(),
        anchor: [
            Coord::midpoint(low[0], high[0]),
            Coord::midpoint(low[1], high[1]),
            high[2],
        ],
        pitch,
        dot,
        mesh: NamedMesh {
            name: sheet.name.clone(),
            role: Some(Role::Body),
            contact: None,
            finish,
            material: Some(Material::Marking),
            mesh: sheet.mesh(),
            bounds: [[from[0], from[1], z], [to[0], to[1], z]],
        },
    }
}
