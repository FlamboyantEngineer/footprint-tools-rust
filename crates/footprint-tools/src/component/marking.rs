//! Markings on top of the body: dot matrix characters, and a dot at the first contact.

use ecad_model::geometry::{Coord, to_mm as mm};

use super::{Error, Finish, Geometry, NamedMesh, Nm3, Role, Rule, Subject, to_mm};
use crate::solid::{Material, Solid};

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
/// Height of the ink above the body, millimetres.
const LIFT: f64 = 0.001;

/// Characters and perhaps a pin 1 dot, laid out on the top of one body.
#[derive(Debug, Clone, PartialEq)]
pub struct Marking {
    /// Name of the solid it is on.
    pub surface: String,
    /// Middle of the text, on the top of that solid.
    pub anchor: Nm3,
    /// Distance between pixels.
    pub pitch: Coord,
    /// Centre of the pin 1 dot; `None` for a marking of [`mark_text`].
    pub dot: Option<[Coord; 2]>,
    /// The ink, which counts as part of the body.
    pub mesh: NamedMesh,
}

/// Lays out one line of characters in the middle of the top of `body`, along X, and a dot in the
/// corner at the first contact. [`super::View::with`] adds it to a view.
///
/// The pixels are as large as a line of two characters allows, up to 0.17 mm.
///
/// # Errors
/// When there is no block named `body` or no first contact, a character has more than five
/// columns, the text does not fit, or the colour is not within 0 to 1.
pub fn mark(geometry: &Geometry, glyphs: &[Glyph], finish: Finish) -> Result<Marking, Error> {
    lay_out(geometry, glyphs, finish, true)
}

/// As [`mark`] but without the dot, for a part that may go either way around.
///
/// # Errors
/// As [`mark`], but no first contact is needed, and there has to be a character with ink.
pub fn mark_text(geometry: &Geometry, glyphs: &[Glyph], finish: Finish) -> Result<Marking, Error> {
    if glyphs.iter().flatten().all(|row| *row == 0) {
        let detail = "there is nothing to print";
        return Err(Error::new(Rule::Empty, Subject::Marking, detail));
    }
    lay_out(geometry, glyphs, finish, false)
}

fn lay_out(
    geometry: &Geometry,
    glyphs: &[Glyph],
    finish: Finish,
    dotted: bool,
) -> Result<Marking, Error> {
    finish.check(Subject::Marking)?;
    let missing = |what: &str| Error::new(Rule::Missing, Subject::Marking, what);
    let body = (geometry.solids.iter())
        .find(|s| s.role == Role::Body && s.name == "body")
        .ok_or_else(|| missing("there is no solid named body to mark"))?;
    let first = (geometry.solids.iter())
        .find(|s| s.contact.as_ref() == Some(&geometry.first_contact))
        .filter(|_| dotted);
    if dotted && first.is_none() {
        return Err(missing("nothing belongs to the first contact"));
    }
    let bounds = [body, first.unwrap_or(body)].map(|s| s.shape.bounds());
    // Not `abs`, which overflows on the smallest integer.
    let far = |v: &Coord| !(-super::MAX_COORDINATE..=super::MAX_COORDINATE).contains(v);
    if bounds.iter().flatten().flatten().any(far) {
        let detail = "the package reaches further than 1 m from its origin";
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    let [[low, high], contact] = bounds;
    let size = [high[0] - low[0], high[1] - low[1]];
    let pitch = (size[0] / 16).min(size[1] / 11).min(PITCH[1]);
    if pitch < PITCH[0] {
        let detail = "the top of the body is too small for a pixel pitch of 0.02 mm";
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    // From one end of the ink to the other: whole pitches and one pixel.
    let columns = (glyphs.len() as f64).mul_add(ADVANCE as f64, -2.0);
    if !glyphs.is_empty() && (columns + PIXEL) * pitch as f64 > size[0] as f64 {
        let detail = format!("{} characters are wider than the body", glyphs.len());
        return Err(Error::new(Rule::Range, Subject::Marking, detail));
    }
    if let Some(i) = (glyphs.iter()).position(|g| g.iter().any(|row| *row >> COLUMNS != 0)) {
        let detail = format!("character {i} has more than {COLUMNS} columns");
        return Err(Error::new(Rule::Shape, Subject::Marking, detail));
    }

    let anchor = [0, 1, 2].map(|k| match k {
        2 => high[2],
        _ => Coord::midpoint(low[k], high[k]),
    });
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
    let at = to_mm(anchor);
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
    let z = at[2] + LIFT;
    let sheet = Solid::region_face("marking", finish.color, Material::Marking, &ink, z);
    let mut bounds = [
        [f64::INFINITY, f64::INFINITY, z],
        [f64::NEG_INFINITY, f64::NEG_INFINITY, z],
    ];
    for p in &sheet.vertices {
        for k in 0..2 {
            bounds[0][k] = bounds[0][k].min(p[k]);
            bounds[1][k] = bounds[1][k].max(p[k]);
        }
    }
    Ok(Marking {
        surface: body.name.clone(),
        anchor,
        pitch,
        dot,
        mesh: NamedMesh {
            name: sheet.name.clone(),
            role: Some(Role::Body),
            contact: None,
            finish,
            material: Some(Material::Marking),
            mesh: sheet.mesh(),
            bounds,
        },
    })
}
