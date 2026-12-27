//! Edits to a footprint of a library.
//!
//! A [`FootprintEdit`] says what changes; [`apply`] makes the changed footprint from the board a
//! library reader gives, and the library writers put the difference into the file.

mod describe;
mod schema;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::board::{Board, Drill, Graphic, Model3d, Pad, PadKind, PadShape};
use ecad_model::geometry::{BBox, Coord, Point, Point3, mm, normalize_degrees, to_mm};
use ecad_model::layer::LayerSpan;
use serde::{Deserialize, Serialize};

use crate::footprint::Footprint;
use crate::package::{HoleSlot, Land, LandShape};
use crate::shape::{self, DrawingLayer, FootprintDrawing};
use crate::spec::{MountingHole, SuppliedModel};
use crate::supplied::Fit;
use crate::{Error, ecad, export};

pub use describe::{
    DrawingDescription, FootprintDescription, ModelDescription, PadDescription, describe,
};
pub use schema::schema;

/// What changes in a footprint. What is absent stays as it is. Lengths are in millimetres, x to
/// the right and y up.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FootprintEdit {
    /// The new name in the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Pads to change, in this order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pads: Vec<PadEdit>,
    /// Pads to add.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add_pads: Vec<NewPad>,
    /// Numbers of the pads to remove.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remove_pads: Vec<String>,
    /// Drawings to take out, by [`DrawingDescription::index`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remove_drawings: Vec<usize>,
    /// Layers to take all drawings from, before the new ones come. Texts stay.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clear_layers: Vec<DrawingLayer>,
    /// Lines and shapes to draw, after those that are there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add_drawings: Vec<FootprintDrawing>,
    /// Centers of the unplated holes to take out, before the new ones come.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remove_holes: Vec<[f64; 2]>,
    /// Unplated holes and slots to add.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add_holes: Vec<MountingHole>,
    /// The 3D model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelEdit>,
}

/// What changes in pads.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadEdit {
    /// The numbers the pads have now; `*` for every pad with a number.
    pub numbers: Vec<String>,
    /// Only the pad at this place, when several have the number; the largest one when a via of
    /// its number is there too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// The new number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_number: Option<String>,
    /// The new center.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Moves the pads by this much.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<[f64; 2]>,
    /// Moves the pads away from the origin by this much, along the axis they are further out on;
    /// negative towards it, not over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outward: Option<f64>,
    /// Width and height before rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 2]>,
    /// Degrees counter-clockwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    /// Shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Outline>,
    /// Corner radius of a rounded rectangle, as a part of the shorter side, up to 0.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<f64>,
    /// Hole diameter of a through-hole pad, less than its size; the width of a slot, whose
    /// straight part keeps its length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drill: Option<f64>,
    /// Length of a slot from end to end, more than its width `drill`; 0 makes the hole round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_length: Option<f64>,
    /// Direction of a slot, degrees counter-clockwise from the X axis of the pad.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_rotation: Option<f64>,
}

/// A pad to add.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPad {
    /// Number.
    pub number: String,
    /// Center.
    pub center: [f64; 2],
    /// The pad it copies everything else from: its size, shape, layers and hole.
    pub like: String,
    /// Width and height before rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 2]>,
    /// Degrees counter-clockwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    /// Hole diameter; the width of a slot. A copy of a pad without a hole becomes a plated
    /// through-hole pad with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drill: Option<f64>,
    /// Length of a slot from end to end, more than its width `drill`; 0 makes the hole round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_length: Option<f64>,
    /// Direction of a slot, degrees counter-clockwise from the X axis of the pad.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_rotation: Option<f64>,
}

/// The shapes an edit can give a pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outline {
    /// Rectangle.
    Rect,
    /// Rectangle with rounded corners.
    RoundRect,
    /// Circle.
    Circle,
    /// Stadium.
    Oval,
}

/// What changes in the 3D model.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelEdit {
    /// A STEP, VRML or STL file to use instead.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Degrees about X, then Y, then Z. For a new file, found when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f64; 3]>,
    /// Offset after the turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 3]>,
    /// Colours by part id, as in [`SuppliedModel::colors`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, crate::spec::Color>,
    /// Metals and plastics for its colours, as in [`SuppliedModel::finishes`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finishes: Option<BTreeMap<String, String>>,
    /// Writing and signs to take off it, as in [`SuppliedModel::remove_marks`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_marks: Option<BTreeSet<String>>,
    /// Metals and plastics for pieces of it, as in [`SuppliedModel::areas`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub areas: Option<Vec<crate::spec::ModelArea>>,
    /// Takes the model out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remove: bool,
}

/// Smallest size and hole of a pad, 1 um, as in a spec.
const MIN_LENGTH: f64 = 0.001;
/// How far a mask or paste opening may reach over the pad it belongs to: a usual mask margin.
const OPENING_MARGIN: Coord = 100_000;

fn invalid<T>(why: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(why.into()))
}

fn pt(p: [f64; 2]) -> Point {
    Point::from_mm(p[0], p[1])
}

/// The corner radius as a part of the shorter side.
fn corner_ratio(p: &Pad) -> Option<f64> {
    let side = p.size.width.min(p.size.height);
    match p.shape {
        PadShape::RoundRect { corner_radius } if side > 0 => {
            Some(corner_radius as f64 / side as f64)
        }
        _ => None,
    }
}

fn change(p: &mut Pad, e: &PadEdit) -> Result<(), Error> {
    let number = p.number.clone();
    let bad = |what: &str| invalid(format!("pad {number}: {what}"));
    if e.size.is_some_and(|s| s.iter().any(|v| *v < MIN_LENGTH)) {
        return bad("the size has to be more than 0, at least 0.001 mm");
    }
    if e.corner.is_some_and(|c| !(0.0..=0.5).contains(&c)) {
        return bad("the corner is a part of the shorter side, from 0 to 0.5");
    }
    if e.corner.is_some() && !matches!(e.shape, None | Some(Outline::RoundRect)) {
        return bad("only a round_rect has a corner");
    }
    if e.drill.is_some_and(|d| d < MIN_LENGTH) {
        return bad("the hole has to be more than 0, at least 0.001 mm");
    }
    if (e.new_number.as_ref()).is_some_and(|n| n.trim().is_empty()) {
        return bad("the new number is empty");
    }
    let look = e.size.is_some() || e.shape.is_some() || e.corner.is_some();
    if look && !p.layer_overrides.is_empty() {
        return bad("it has a different shape on some layers, so it takes no new size or shape");
    }
    let hole = e.drill.is_some() || e.slot_length.is_some() || e.slot_rotation.is_some();
    if hole && p.drill.is_none() {
        return bad("it has no hole; add a pad with a `drill` through add_pads");
    }
    let free = matches!(
        p.shape,
        PadShape::Custom { .. } | PadShape::Chamfered { .. } | PadShape::Trapezoid { .. }
    );
    if free && e.shape.is_none() && (e.size.is_some() || e.corner.is_some()) {
        return bad("it has a shape of its own; give it another shape along with the size");
    }
    let ratio = e.corner.or_else(|| corner_ratio(p));
    if let Some(n) = &e.new_number {
        p.number.clone_from(n);
    }
    if let Some(c) = e.center {
        p.position = pt(c);
    }
    if let Some([x, y]) = e.shift {
        p.position = Point::new(p.position.x + mm(x), p.position.y + mm(y));
    }
    if let Some(d) = e.outward {
        let at = &mut p.position;
        let v = if at.x.abs() > at.y.abs() {
            &mut at.x
        } else {
            &mut at.y
        };
        if *v != 0 && v.abs() + mm(d) <= 0 {
            return bad("`outward` would move it to the origin or over it");
        }
        *v += mm(d) * v.signum();
    }
    if let Some([w, h]) = e.size {
        p.size.width = mm(w);
        p.size.height = mm(h);
    }
    // A library may write the same turn as -90.
    if let Some(r) = e.rotation.map(normalize_degrees)
        && (r - normalize_degrees(p.rotation)).abs() > 1e-9
    {
        p.rotation = r;
    }
    let side = p.size.width.min(p.size.height);
    let rounded = |r: f64| PadShape::RoundRect {
        corner_radius: (r * side as f64).round() as Coord,
    };
    match e.shape {
        Some(Outline::Rect) => p.shape = PadShape::Rect,
        Some(Outline::Circle) => p.shape = PadShape::Circle,
        Some(Outline::Oval) => p.shape = PadShape::Oval,
        Some(Outline::RoundRect) => p.shape = rounded(ratio.unwrap_or(0.25)),
        None if e.corner.is_some()
            || e.size.is_some() && matches!(p.shape, PadShape::RoundRect { .. }) =>
        {
            p.shape = rounded(ratio.unwrap_or(0.0));
        }
        None => {}
    }
    if matches!(p.shape, PadShape::Circle) && p.size.width != p.size.height {
        if e.shape.is_some() || e.size.is_none() {
            return bad("a circle is as wide as it is high");
        }
        p.shape = PadShape::Oval;
    }
    if let Some(drill) = &mut p.drill
        && let Err(why) = change_hole(drill, e)
    {
        return bad(why);
    }
    if (look || hole) && p.has_plated_hole() && pad_ring(p).is_some_and(|ring| ring <= 5e-7) {
        return bad("the hole leaves no copper around it: the pad has to be larger");
    }
    Ok(())
}

/// Keep the offset in the pad frame, where the slot can approach either rounded corner.
fn pad_ring(p: &Pad) -> Option<f64> {
    let d = p.drill.as_ref()?;
    let size = [to_mm(p.size.width), to_mm(p.size.height)];
    let radius = match p.shape {
        PadShape::Oval | PadShape::Circle => size[0].min(size[1]) / 2.0,
        PadShape::RoundRect { corner_radius } => to_mm(corner_radius),
        PadShape::Rect => 0.0,
        _ => return land(p).ring(),
    };
    Some(crate::package::rounded_ring(
        size,
        radius,
        [to_mm(d.offset.x), to_mm(d.offset.y)],
        to_mm(d.diameter),
        slot(d),
    ))
}

fn change_hole(drill: &mut Drill, e: &PadEdit) -> Result<(), &'static str> {
    if let Some(d) = e.drill {
        // A slot keeps its proportions.
        if let Some(length) = &mut drill.slot_length {
            *length += mm(d) - drill.diameter;
        }
        drill.diameter = mm(d);
    }
    match e.slot_length.map(mm) {
        None => {}
        Some(0) => {
            drill.slot_length = None;
            drill.slot_rotation = 0.0;
        }
        Some(l) if l > drill.diameter => drill.slot_length = Some(l),
        Some(_) => return Err("a slot is longer than wide; a slot_length of 0 makes a round hole"),
    }
    if let Some(r) = e.slot_rotation {
        if slot(drill).is_none() {
            return Err("only a slot has a slot_rotation; give a slot_length");
        }
        if (normalize_degrees(r) - normalize_degrees(drill.slot_rotation)).abs() > 1e-9 {
            drill.slot_rotation = normalize_degrees(r);
        }
    }
    Ok(())
}

/// The slot that a hole is; `None` for a round one.
pub(crate) fn slot(drill: &Drill) -> Option<HoleSlot> {
    let length = drill.slot_length.filter(|l| *l > drill.diameter)?;
    Some(HoleSlot {
        length: to_mm(length),
        rotation: drill.slot_rotation,
    })
}

/// The box of a pad's copper in its own frame, mm. The size of a custom pad is only that of its
/// anchor.
fn copper(p: &Pad) -> [[f64; 2]; 2] {
    if let PadShape::Custom { polygons } = &p.shape {
        let mut b = BBox::EMPTY;
        for polygon in polygons {
            b.union(&polygon.outline.bbox());
        }
        if !b.is_empty() {
            return [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)]);
        }
    }
    let half = [to_mm(p.size.width) / 2.0, to_mm(p.size.height) / 2.0];
    [half.map(|v| -v), half]
}

/// For every pad without a number and without copper, a mask or paste opening, the pad it is
/// for: the smallest one with a number that contains it, one without a hole first.
fn owners(pads: &[Pad]) -> Vec<Option<usize>> {
    let boxes: Vec<BBox> = pads.iter().map(ecad::pad_bounds).collect();
    let area = |b: &BBox| i128::from(b.width()) * i128::from(b.height());
    let owner = |i: usize| {
        let own = boxes[i];
        (0..pads.len())
            .filter(|&k| !pads[k].number.is_empty() && pads[k].copper.is_some())
            .filter(|&k| {
                let b = boxes[k];
                own.min.x >= b.min.x - OPENING_MARGIN
                    && own.min.y >= b.min.y - OPENING_MARGIN
                    && own.max.x <= b.max.x + OPENING_MARGIN
                    && own.max.y <= b.max.y + OPENING_MARGIN
            })
            .min_by_key(|&k| (pads[k].drill.is_some(), area(&boxes[k])))
    };
    (pads.iter().enumerate())
        .map(|(i, p)| {
            (p.number.is_empty() && p.copper.is_none() && !boxes[i].is_empty())
                .then(|| owner(i))
                .flatten()
        })
        .collect()
}

/// Moves and turns an opening as its pad was.
fn follow(opening: &mut Pad, before: &Pad, after: &Pad) {
    let turn = after.rotation - before.rotation;
    let at = Point::new(
        opening.position.x - before.position.x,
        opening.position.y - before.position.y,
    )
    .rotated(Point::ZERO, turn);
    opening.position = Point::new(after.position.x + at.x, after.position.y + at.y);
    if turn != 0.0 {
        opening.rotation = normalize_degrees(opening.rotation + turn);
    }
}

/// Refuses another size or shape for a pad with openings of its own, which would not fit it any
/// more.
fn keeps_shape(before: &Pad, after: &Pad) -> Result<(), Error> {
    if before.size == after.size && before.shape == after.shape {
        return Ok(());
    }
    invalid(format!(
        "pad {}: it has mask or paste openings of a shape of their own, which would not follow \
         another size or shape",
        before.number
    ))
}

fn change_pads(board: &mut Board, edit: &FootprintEdit) -> Result<(), Error> {
    let known: BTreeSet<String> = board
        .pads
        .iter()
        .map(|p| p.number.clone())
        .filter(|n| !n.is_empty())
        .collect();
    let named = edit.pads.iter().flat_map(|e| &e.numbers);
    let named = named.filter(|n| *n != "*").chain(&edit.remove_pads);
    for n in named.chain(edit.add_pads.iter().map(|p| &p.like)) {
        if !known.contains(n) {
            let all: Vec<&str> = known.iter().map(String::as_str).collect();
            return invalid(format!(
                "the footprint has no pad {n}; its pads are {}",
                all.join(", ")
            ));
        }
    }
    let owners = &owners(&board.pads);
    let openings = |i: usize| (0..owners.len()).filter(move |&k| owners[k] == Some(i));
    let area = |p: &Pad| i128::from(p.size.width) * i128::from(p.size.height);
    let mut added = Vec::new();
    for new in &edit.add_pads {
        if new.number.trim().is_empty() {
            return invalid("a new pad needs a number");
        }
        // Of several pads of one number the largest is the pad, the others its vias.
        let like = (0..board.pads.len()).filter(|&i| board.pads[i].number == new.like);
        let Some(like) = like.max_by_key(|&i| area(&board.pads[i])) else {
            continue; // Checked above.
        };
        let old = &board.pads[like];
        let mut pad = old.clone();
        pad.number.clone_from(&new.number);
        pad.net = None;
        let drilled = new.drill.filter(|_| old.drill.is_none());
        if let Some(d) = drilled {
            pad = Pad {
                kind: PadKind::ThroughHole,
                copper: Some(LayerSpan::THROUGH),
                mask: [true, true],
                paste: [false, false],
                drill: Some(Drill {
                    diameter: mm(d),
                    plated: true,
                    ..Drill::default()
                }),
                ..pad
            };
        }
        let look = PadEdit {
            center: Some(new.center),
            size: new.size,
            rotation: new.rotation,
            drill: new.drill,
            slot_length: new.slot_length,
            slot_rotation: new.slot_rotation,
            ..PadEdit::default()
        };
        change(&mut pad, &look)?;
        // The openings of a surface mount pad are not those of a pad with a hole.
        let own: Vec<Pad> = (openings(like).filter(|_| drilled.is_none()))
            .map(|k| {
                let mut opening = board.pads[k].clone();
                follow(&mut opening, old, &pad);
                opening
            })
            .collect();
        if !own.is_empty() {
            keeps_shape(old, &pad)?;
        }
        added.push(pad);
        added.extend(own);
    }
    // Numbers can be swapped, so every edit looks a pad up by the number it had.
    let was: Vec<(String, Point)> = board
        .pads
        .iter()
        .map(|p| (p.number.clone(), p.position))
        .collect();
    for e in &edit.pads {
        if e.numbers.is_empty() {
            return invalid("say the numbers of the pads to change");
        }
        let every = e.numbers.iter().any(|n| n == "*");
        let mut found: Vec<usize> = (0..was.len())
            .filter(|&i| {
                let (n, at) = &was[i];
                !n.is_empty()
                    && (every || e.numbers.contains(n))
                    && e.at.is_none_or(|place| near(*at, place))
            })
            .collect();
        if found.is_empty() {
            return invalid(format!("there is no pad {} there", e.numbers.join(", ")));
        }
        // Pads of one number and several kinds are an exposed pad and its vias, which must not
        // get its size.
        let mut kinds: BTreeMap<&str, (PadKind, bool)> = BTreeMap::new();
        for &i in &found {
            let kind = board.pads[i].kind;
            let (first, mixed) = kinds.entry(&was[i].0).or_insert((kind, false));
            *mixed |= *first != kind;
        }
        let mixed = |n: &str| kinds.get(n).is_some_and(|(_, mixed)| *mixed);
        if e.at.is_some() {
            // There the largest is meant.
            let largest = |n: &str| {
                (found.iter().copied())
                    .filter(|&i| was[i].0 == n)
                    .max_by_key(|&i| area(&board.pads[i]))
            };
            let pads: Vec<usize> = (found.iter().copied())
                .filter(|&i| !mixed(&was[i].0) || largest(&was[i].0) == Some(i))
                .collect();
            found = pads;
        } else if (e.size.is_some()
            || e.shape.is_some()
            || e.corner.is_some()
            || e.drill.is_some()
            || e.slot_length.is_some()
            || e.slot_rotation.is_some())
            && let Some((n, _)) = kinds.iter().find(|(_, (_, mixed))| *mixed)
        {
            return invalid(format!(
                "there are pads {n} of different kinds, such as thermal vias in an exposed pad; \
                 choose one with `at`"
            ));
        }
        if e.center.is_some() && found.len() > 1 {
            return invalid("a center is for one pad; use shift, or `at` to choose among several");
        }
        for i in found {
            let before = board.pads[i].clone();
            change(&mut board.pads[i], e)?;
            let after = board.pads[i].clone();
            for k in openings(i) {
                keeps_shape(&before, &after)?;
                follow(&mut board.pads[k], &before, &after);
            }
        }
    }
    let removed: Vec<bool> = (0..was.len())
        .map(|i| edit.remove_pads.contains(&was[owners[i].unwrap_or(i)].0))
        .collect();
    let mut gone = removed.iter();
    (board.pads).retain(|_| !gone.next().is_some_and(|gone| *gone));
    board.pads.extend(added);
    Ok(())
}

/// Whether an edit means what is at `p` by the place `at`.
fn near(p: Point, at: [f64; 2]) -> bool {
    let at = pt(at);
    (p.x - at.x).abs() < 5_000 && (p.y - at.y).abs() < 5_000
}

fn change_holes(board: &mut Board, edit: &FootprintEdit) -> Result<(), Error> {
    for at in &edit.remove_holes {
        let count = board.pads.len();
        (board.pads).retain(|p| p.kind != PadKind::NonPlated || !near(p.position, *at));
        if board.pads.len() == count {
            return invalid(format!(
                "remove_holes: there is no unplated hole at {}, {}",
                at[0], at[1]
            ));
        }
    }
    for h in &edit.add_holes {
        if !h.is_drillable() || h.diameter < MIN_LENGTH {
            return invalid(
                "add_holes: a hole has a diameter of at least 0.001 mm, and a slot is longer than \
                 that",
            );
        }
        board.pads.extend(ecad::hole_pad(h));
    }
    Ok(())
}

fn change_drawings(board: &mut Board, edit: &FootprintEdit) -> Result<(), Error> {
    let count = board.graphics.len();
    if let Some(i) = edit.remove_drawings.iter().find(|i| **i >= count) {
        return invalid(format!(
            "remove_drawings: the footprint has no drawing {i}; it has {count}, counted from 0"
        ));
    }
    let gone: BTreeSet<usize> = edit.remove_drawings.iter().copied().collect();
    let cleared: Vec<_> = edit.clear_layers.iter().map(|l| l.board_layer()).collect();
    let mut index = 0..;
    board.graphics.retain(|g| {
        let removed = index.next().is_some_and(|i| gone.contains(&i));
        !removed && !cleared.contains(&g.layer)
    });
    let new = shape::graphics(&edit.add_drawings, "add_drawings")?;
    board.graphics.extend(new);
    Ok(())
}

/// The changed footprint. `file` holds the bytes of the model file the edit names.
/// [`apply_with_warnings`] also says what to check.
///
/// # Errors
/// When the edit names a pad or part that does not exist, or asks for what a pad cannot take.
pub fn apply(before: &Board, edit: &FootprintEdit, file: Option<&[u8]>) -> Result<Board, Error> {
    apply_with_warnings(before, edit, file).map(|(board, _)| board)
}

/// Like [`apply`], with what the user should check in the changed footprint, a sentence each:
/// a new 3D model that fits more than one way around.
///
/// # Errors
/// As [`apply`].
pub fn apply_with_warnings(
    before: &Board,
    edit: &FootprintEdit,
    file: Option<&[u8]>,
) -> Result<(Board, Vec<String>), Error> {
    crate::validate::edit(edit)?;
    let mut board = before.clone();
    let Some(component) = board.components.first_mut() else {
        return invalid("the footprint is empty");
    };
    if let Some(name) = &edit.name {
        let name = export::safe_name(name.trim());
        if name.is_empty() {
            return invalid("the footprint needs a name");
        }
        component.footprint = name;
    }
    if let Some(text) = &edit.description {
        // Altium's reader gives the description under both spellings.
        let keys = ["description", "Description"];
        let has = |k: &&str| component.properties.contains_key(*k);
        let own: Vec<&str> = keys.iter().copied().filter(|k| has(k)).collect();
        for key in if own.is_empty() { vec![keys[0]] } else { own } {
            component.properties.insert(key.to_owned(), text.clone());
        }
    }
    change_pads(&mut board, edit)?;
    change_holes(&mut board, edit)?;
    change_drawings(&mut board, edit)?;
    let mut warnings = Vec::new();
    if let Some(model) = &edit.model {
        let models = change_model(&board, model, file, &mut warnings)?;
        board.components[0].models = models;
    }
    // An explicit removal may leave only the mechanical part. Check after
    // changing models so that an edit cannot remove the last pad and body together.
    let drawings_go = !(edit.remove_drawings.is_empty() && edit.clear_layers.is_empty());
    if (!edit.remove_pads.is_empty()
        || !edit.remove_holes.is_empty()
        || drawings_go
        || edit.model.as_ref().is_some_and(|m| m.remove))
        && board.pads.is_empty()
        && board.holes.is_empty()
        && board.graphics.is_empty()
        && board.components[0].models.is_empty()
    {
        return invalid("a footprint needs a pad, hole, drawing or model");
    }
    if board == *before {
        return invalid("the edit changes nothing");
    }
    Ok((board, warnings))
}

fn change_model(
    board: &Board,
    e: &ModelEdit,
    file: Option<&[u8]>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Model3d>, Error> {
    let old = &board.components[0].models;
    if e.remove {
        let alone = ModelEdit {
            remove: true,
            ..ModelEdit::default()
        };
        if *e != alone {
            return invalid("`remove` takes the 3D model out: leave out the other keys of `model`");
        }
        return Ok(Vec::new());
    }
    if e.file.is_empty() {
        let Some(first) = old.first() else {
            return invalid("the footprint has no 3D model; name a file");
        };
        let mut model = first.clone();
        let is_finished = e.finishes.as_ref().is_some_and(|f| !f.is_empty());
        let is_cleaned = e.remove_marks.as_ref().is_some_and(|m| !m.is_empty());
        let has_areas = e.areas.as_ref().is_some_and(|a| !a.is_empty());
        if !e.colors.is_empty() || is_finished || is_cleaned || has_areas {
            model = color(&model, e, board)?;
        }
        if let Some(r) = e.rotation {
            model.rotation = r;
        }
        if let Some([x, y, z]) = e.offset {
            model.offset = Point3 {
                x: mm(x),
                y: mm(y),
                z: mm(z),
            };
        }
        let rest = old.iter().skip(1).cloned();
        return Ok(std::iter::once(model).chain(rest).collect());
    }
    let Some(bytes) = file else {
        return invalid(format!("{} was not read", e.file));
    };
    let spec = SuppliedModel {
        file: e.file.clone(),
        rotation: e.rotation,
        offset: e.offset,
        colors: e.colors.clone(),
        finishes: e.finishes.clone(),
        remove_marks: e.remove_marks.clone(),
        areas: e.areas.clone(),
    };
    let (model, fit) = supplied(&spec, bytes, board)?;
    warnings.extend(fit.and_then(|f| f.warning()).map(str::to_owned));
    Ok(vec![model])
}

#[cfg(feature = "models")]
fn supplied(
    spec: &SuppliedModel,
    bytes: &[u8],
    board: &Board,
) -> Result<(Model3d, Option<Fit>), Error> {
    Ok(crate::supplied::place_on_board(spec, bytes, board)?)
}

#[cfg(feature = "models")]
fn color(model: &Model3d, e: &ModelEdit, board: &Board) -> Result<Model3d, Error> {
    use ecad_model::board::ModelSource;
    let ModelSource::Embedded { name, data } = &model.source else {
        return invalid(
            "the 3D model is a file outside the library; name it in `file` to color and embed it",
        );
    };
    let at = model.offset;
    let spec = SuppliedModel {
        file: name.clone(),
        rotation: Some(model.rotation),
        offset: Some([to_mm(at.x), to_mm(at.y), to_mm(at.z)]),
        colors: e.colors.clone(),
        finishes: e.finishes.clone(),
        remove_marks: e.remove_marks.clone(),
        areas: e.areas.clone(),
    };
    let (colored, _) = supplied(&spec, data, board)?;
    Ok(Model3d {
        source: colored.source,
        ..model.clone()
    })
}

#[cfg(not(feature = "models"))]
fn supplied(_: &SuppliedModel, _: &[u8], _: &Board) -> Result<(Model3d, Option<Fit>), Error> {
    invalid("3D model files need the feature `models`")
}

#[cfg(not(feature = "models"))]
fn color(_: &Model3d, _: &ModelEdit, _: &Board) -> Result<Model3d, Error> {
    invalid("coloring a 3D model needs the feature `models`")
}

/// The pads that a part's pins can belong to.
pub(crate) fn numbered(board: &Board) -> impl Iterator<Item = &Pad> {
    (board.pads.iter()).filter(|p| p.kind != PadKind::NonPlated && !p.number.is_empty())
}

/// A pad as a land about its hole, or about the middle of its copper.
fn land(p: &Pad) -> Land {
    let [lo, hi] = copper(p);
    let middle = [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])];
    let center = (p.drill.as_ref()).map_or(middle, |d| [to_mm(d.offset.x), to_mm(d.offset.y)]);
    let (s, c) = p.rotation.to_radians().sin_cos();
    let aside = (0..2).any(|k| (center[k] - middle[k]).abs() > 1e-6);
    Land {
        number: p.number.clone(),
        center: [
            to_mm(p.position.x) + center[0] * c - center[1] * s,
            to_mm(p.position.y) + center[0] * s + center[1] * c,
        ],
        size: if aside {
            // The largest box about the hole.
            [0, 1].map(|k| (2.0 * (center[k] - lo[k]).min(hi[k] - center[k])).max(0.0))
        } else {
            [hi[0] - lo[0], hi[1] - lo[1]]
        },
        rotation: p.rotation,
        shape: match p.shape {
            _ if aside => LandShape::Polygon(
                [
                    [lo[0], lo[1]],
                    [hi[0], lo[1]],
                    [hi[0], hi[1]],
                    [lo[0], hi[1]],
                ]
                .map(|q| [q[0] - center[0], q[1] - center[1]])
                .to_vec(),
            ),
            PadShape::Circle => LandShape::Circle,
            PadShape::Oval => LandShape::Oval,
            _ => LandShape::Rect,
        },
        drill: p.drill.as_ref().map(|d| to_mm(d.diameter)),
        slot: p.drill.as_ref().and_then(slot),
        paste: None,
        paste_margin: 0.0,
        mask: None,
        mask_margin: None,
        side: None,
    }
}

/// The lands and holes of a footprint a library reader gave, by which 3D models are placed and
/// their parts told apart. The center of a drilled land is that of its hole. A free-form pad is
/// the box around its copper.
pub fn outline(board: &Board) -> Footprint {
    let name = board.components.first().map(|c| c.footprint.clone());
    Footprint {
        name: name.unwrap_or_default(),
        description: String::new(),
        tags: Vec::new(),
        lands: numbered(board).map(land).collect(),
        holes: board
            .pads
            .iter()
            .filter(|p| p.kind == PadKind::NonPlated)
            .filter_map(|p| {
                let drill = p.drill.as_ref()?;
                let at = drill.center(p.position, p.rotation);
                let slot = slot(drill);
                Some(MountingHole {
                    at: [to_mm(at.x), to_mm(at.y)],
                    diameter: to_mm(drill.diameter),
                    slot_length: slot.map(|s| s.length),
                    slot_rotation: slot.map_or(0.0, |s| normalize_degrees(p.rotation + s.rotation)),
                })
            })
            .collect(),
        draws: Vec::new(),
        artwork: Vec::new(),
        fields: Vec::new(),
        courtyard: [[0.0; 2]; 2],
        height: 0.0,
    }
}

/// The differences between two versions of a footprint, a line each, for people.
pub fn changes(before: &Board, after: &Board) -> Vec<String> {
    let mut out = Vec::new();
    let (Some(old), Some(new)) = (before.components.first(), after.components.first()) else {
        return out;
    };
    if old.footprint != new.footprint {
        out.push(format!("Name: {} is now {}", old.footprint, new.footprint));
    }
    let text = new.description();
    if old.description() != text {
        out.push(format!("Description: {text}"));
    }
    let mut left: Vec<&Pad> = (before.pads.iter())
        .filter(|p| !after.pads.contains(p))
        .collect();
    let mut fresh: Vec<&Pad> = (after.pads.iter())
        .filter(|p| !before.pads.contains(p))
        .collect();
    // Many pads often change alike: one line for them.
    let mut lines: Vec<(String, Vec<&str>)> = Vec::new();
    let mut line = |what: String, number| match lines.iter_mut().find(|(w, _)| *w == what) {
        Some((_, all)) => all.push(number),
        None => lines.push((what, vec![number])),
    };
    left.retain(|b| {
        let same = |a: &&Pad| a.number == b.number && a.kind == b.kind;
        let place = fresh
            .iter()
            .position(|a| same(a) && a.position == b.position)
            .or_else(|| fresh.iter().position(same))
            .or_else(|| fresh.iter().position(|a| a.position == b.position));
        let Some(a) = place.map(|i| fresh.remove(i)) else {
            return true;
        };
        let mut what = Vec::new();
        if a.number != b.number {
            what.push(format!("number {}", a.number));
        }
        if a.position != b.position {
            let (x, y) = (a.position.x - b.position.x, a.position.y - b.position.y);
            let far = to_mm(x).hypot(to_mm(y));
            what.push(format!("moved {far:.3} mm"));
        }
        let size = |p: &Pad| {
            format!(
                "{:.3} x {:.3} mm",
                to_mm(p.size.width),
                to_mm(p.size.height)
            )
        };
        if a.size != b.size {
            what.push(format!("{}, was {}", size(a), size(b)));
        } else if a.shape != b.shape {
            what.push("another shape".to_owned());
        }
        if a.drill != b.drill || slot_angle(a) != slot_angle(b) {
            what.push(hole_text(a, ""));
        }
        if what.is_empty() {
            what.push("turned".to_owned());
        }
        line(what.join(", "), b.number.as_str());
        false
    });
    let whole = |p: &Pad, what: &str| {
        if p.kind == PadKind::NonPlated && p.drill.is_some() {
            format!("unplated {}", hole_text(p, what))
        } else if slot_angle(p).is_some() {
            hole_text(p, what)
        } else {
            what.to_owned()
        }
    };
    for p in left {
        line(whole(p, "removed"), &p.number);
    }
    for p in fresh {
        line(whole(p, "added"), &p.number);
    }
    out.extend(lines.into_iter().map(|(what, numbers)| {
        // Mask and paste openings and unplated holes have no number.
        let named: Vec<&str> = numbers.iter().copied().filter(|n| !n.is_empty()).collect();
        let nameless = numbers.len() - named.len();
        let pads = if named.len() > 1 { "Pads" } else { "Pad" };
        let named = format!("{pads} {}", named.join(", "));
        match (numbers.len() - nameless, nameless) {
            (_, 0) => format!("{named}: {what}"),
            (0, n) => format!("{n} without a number: {what}"),
            (_, n) => format!("{named} and {n} without a number: {what}"),
        }
    }));
    out.extend(drawing_changes(before, after));
    if old.models != new.models {
        let what = match (old.models.is_empty(), new.models.is_empty()) {
            (true, _) => "3D model added",
            (_, true) => "3D model removed",
            _ => "3D model changed",
        };
        out.push(what.to_owned());
    }
    out
}

fn slot_angle(p: &Pad) -> Option<f64> {
    let s = slot(p.drill.as_ref()?)?;
    Some((p.rotation + s.rotation).rem_euclid(180.0))
}

fn hole_text(p: &Pad, what: &str) -> String {
    let Some(drill) = &p.drill else {
        return "no hole".to_owned();
    };
    let width = to_mm(drill.diameter);
    let space = if what.is_empty() { "" } else { " " };
    match (slot(drill), slot_angle(p)) {
        (Some(s), Some(angle)) => format!(
            "slot {width:.3} x {:.3} mm{space}{what} at {angle:.3} degrees",
            s.length
        ),
        _ => format!("hole {width:.3} mm{space}{what}"),
    }
}

/// The drawings that came and went, a line for each layer.
fn drawing_changes(before: &Board, after: &Board) -> Vec<String> {
    let mut gone = before.graphics.clone();
    let mut layers: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    let name = |g: &Graphic| g.layer.key().replace('_', " ");
    for g in &after.graphics {
        if let Some(at) = gone.iter().position(|old| old == g) {
            gone.remove(at);
        } else {
            layers.entry(name(g)).or_default()[0] += 1;
        }
    }
    for g in &gone {
        layers.entry(name(g)).or_default()[1] += 1;
    }
    let line = |(layer, [added, removed]): (String, [usize; 2])| {
        let counts = [(added, "added"), (removed, "removed")];
        let counts = counts.iter().filter(|(n, _)| *n > 0);
        let counts: Vec<String> = counts.map(|(n, what)| format!("{n} {what}")).collect();
        format!("Drawings on {layer}: {}", counts.join(", "))
    };
    layers.into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pick, Spec, ecad, generate};
    #[cfg(feature = "step")]
    use ecad_model::board::ModelSource;

    fn board(spec: &str) -> Board {
        ecad::library_board(
            &generate(&Spec::from_toml(spec).unwrap(), Pick::Nom, &BTreeMap::new()).unwrap(),
        )
    }

    fn soic() -> Board {
        board("jedec = \"MS-012-AA\"")
    }

    fn edit(json: &str) -> FootprintEdit {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn pads_change() {
        let before = soic();
        let after = apply(
            &before,
            &edit(
                r#"{"name":"SO 8","description":"New","pads":[
                {"numbers":["*"],"size":[2.0,0.5],"outward":0.1},
                {"numbers":["1"],"new_number":"8"},{"numbers":["8"],"new_number":"1"}],
                "add_pads":[{"number":"9","like":"1","center":[0,0],"size":[2,3]}],
                "remove_pads":["4"]}"#,
            ),
            None,
        )
        .unwrap();
        let (a, b) = (&before.pads[0], &after.pads[0]);
        assert_eq!((&*a.number, &*b.number), ("1", "8"));
        assert_eq!(b.position.x, a.position.x - 100_000);
        assert_eq!((b.size.width, b.size.height), (2_000_000, 500_000));
        assert_eq!(
            corner_ratio(a).map(|r| (r * 100.0).round()),
            corner_ratio(b).map(|r| (r * 100.0).round())
        );
        assert_eq!(after.pads.len(), before.pads.len());
        let lines = changes(&before, &after);
        assert!(lines.contains(&"Pad 4: removed".to_owned()), "{lines:?}");
        assert!(lines.contains(&"Pad 9: added".to_owned()), "{lines:?}");
        assert!(lines[0].starts_with("Name:"), "{lines:?}");
    }

    /// FP-EDIT-4.3: what is described goes back into an edit as it is.
    #[test]
    fn a_described_pad_makes_an_edit_that_changes_nothing() {
        for spec in [
            "jedec = 'MS-012-AA'",
            "jedec = 'QFN-32-5x5-0.5'",
            "jedec = 'DIP-8'",
            "jedec = 'SOT-223'",
            "jedec = 'LQFP-48-7x7-0.5'",
        ] {
            let mut before = board(spec);
            // KiCad writes some turns below zero.
            before.pads[0].rotation -= 360.0;
            if let Some(drill) = &mut before.pads[0].drill {
                drill.slot_length = Some(drill.diameter + 100_000);
                drill.slot_rotation = -90.0;
            }
            let described = describe(&before);
            let pads = described.pads.iter().filter(|p| !p.number.is_empty());
            let pads: Vec<PadEdit> = pads
                .map(|p| PadEdit {
                    numbers: vec![p.number.clone()],
                    at: Some(p.center),
                    new_number: Some(p.number.clone()),
                    center: Some(p.center),
                    size: (!p.own_shape).then_some(p.size),
                    rotation: Some(p.rotation),
                    shape: serde_json::from_value(p.shape.into()).ok(),
                    corner: p.corner,
                    drill: p.drill,
                    slot_length: p.slot_length,
                    slot_rotation: p.slot_rotation,
                    ..PadEdit::default()
                })
                .collect();
            assert!(pads.len() >= 4, "{spec}");
            let edit = FootprintEdit {
                name: Some(described.name.clone()),
                description: Some(described.description.clone()),
                pads,
                ..FootprintEdit::default()
            };
            let e = apply(&before, &edit, None).expect_err(spec).to_string();
            assert!(e.contains("changes nothing"), "{spec}: {e}");
        }
    }

    /// FP-EDIT-4.3
    #[test]
    fn a_description_tells_slots_openings_and_shapes() {
        let mut b = board("jedec = 'DIP-8'");
        let drill = b.pads[0].drill.as_mut().expect("a hole");
        drill.slot_length = Some(mm(1.5));
        drill.slot_rotation = 90.0;
        drill.offset = Point::from_mm(0.1, 0.0);
        b.pads[1].shape = PadShape::Octagon;
        b.pads[2].number.clear();
        b.pads[2].copper = None;
        b.pads[3].number = "1".to_owned();
        let component = &mut b.components[0].properties;
        component.insert("description".into(), String::new());
        component.insert("ki_description".into(), "A socket".into());
        let d = describe(&b);
        assert_eq!((d.description.as_str(), d.contacts()), ("A socket", 6));
        let json = serde_json::to_value(&d).unwrap();
        let first = &json["pads"][0];
        assert_eq!(first["slot_length"], 1.5);
        assert_eq!(first["slot_rotation"], 90.0);
        assert_eq!(first["hole_offset"], serde_json::json!([0.1, 0.0]));
        assert_eq!(json["pads"][1]["shape"], "octagon");
        assert_eq!(json["pads"][1]["own_shape"], true);
        assert_eq!(json["pads"][2]["opening"], true);
        assert_eq!(json["pads"][2].get("number"), None);
        let model = &json["models"][0];
        assert_eq!(model["embedded"], true);
        assert_eq!(model["file"], format!("{}.step", d.name));
        // The names an edit takes are the names a description gives.
        for (outline, shape) in [
            (Outline::Rect, PadShape::Rect),
            (Outline::RoundRect, PadShape::RoundRect { corner_radius: 1 }),
            (Outline::Circle, PadShape::Circle),
            (Outline::Oval, PadShape::Oval),
        ] {
            assert_eq!(serde_json::to_value(outline).unwrap(), shape.as_str());
        }
    }

    /// Every key of a value and of its schema, objects within arrays included.
    fn same_keys(value: &serde_json::Value, schema: &serde_json::Value, at: &str) {
        match value {
            serde_json::Value::Object(map) if schema["properties"].is_object() => {
                let props = schema["properties"].as_object().unwrap();
                let keys = |m: &serde_json::Map<String, serde_json::Value>| -> BTreeSet<String> {
                    m.keys().cloned().collect()
                };
                assert_eq!(keys(map), keys(props), "{at}");
                assert_eq!(schema["additionalProperties"], false, "{at}");
                for (key, v) in map {
                    same_keys(v, &props[key], &format!("{at}.{key}"));
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|v| {
                same_keys(v, &schema["items"], &format!("{at}[]"));
            }),
            _ => {}
        }
    }

    /// FP-EDIT-1.4
    #[test]
    fn the_schema_has_the_fields_of_the_type() {
        let full = FootprintEdit {
            name: Some("n".into()),
            description: Some("d".into()),
            pads: vec![PadEdit {
                numbers: vec!["1".into()],
                at: Some([0.0; 2]),
                new_number: Some("2".into()),
                center: Some([0.0; 2]),
                shift: Some([0.0; 2]),
                outward: Some(0.0),
                size: Some([1.0; 2]),
                rotation: Some(0.0),
                shape: Some(Outline::Rect),
                corner: Some(0.1),
                drill: Some(0.1),
                slot_length: Some(0.2),
                slot_rotation: Some(0.0),
            }],
            add_pads: vec![NewPad {
                number: "3".into(),
                center: [0.0; 2],
                like: "1".into(),
                size: Some([1.0; 2]),
                rotation: Some(0.0),
                drill: Some(0.1),
                slot_length: Some(0.2),
                slot_rotation: Some(0.0),
            }],
            remove_pads: vec!["4".into()],
            remove_drawings: vec![0],
            clear_layers: vec![DrawingLayer::TopFabrication],
            add_drawings: vec![FootprintDrawing {
                layer: DrawingLayer::TopSilkscreen,
                shape: shape::Primitive::Line {
                    start: [0.0; 2],
                    end: [1.0; 2],
                },
                width: Some(0.1),
                filled: false,
            }],
            remove_holes: vec![[0.0; 2]],
            add_holes: vec![MountingHole {
                at: [0.0; 2],
                diameter: 1.0,
                slot_length: Some(2.0),
                slot_rotation: 45.0,
            }],
            model: Some(ModelEdit {
                file: "a.step".into(),
                rotation: Some([0.0; 3]),
                offset: Some([0.0; 3]),
                colors: BTreeMap::from([(
                    "1".to_owned(),
                    crate::spec::Color::Hex("#ffffff".into()),
                )]),
                finishes: Some(BTreeMap::from([("#808080".into(), "metal".into())])),
                remove_marks: Some(BTreeSet::from(["W1".into()])),
                areas: Some(vec![crate::spec::ModelArea {
                    name: "Contacts".into(),
                    pieces: vec!["1.*".into()],
                    finish: "gold".into(),
                }]),
                remove: true,
            }),
        };
        let schema = schema();
        same_keys(&serde_json::to_value(full).unwrap(), &schema, "edit");
        let pads = &schema["properties"]["pads"]["items"];
        for name in pads["properties"]["shape"]["enum"].as_array().unwrap() {
            serde_json::from_value::<Outline>(name.clone()).unwrap();
        }
        // What is required is enough.
        edit(
            r#"{"pads":[{"numbers":["1"]}],"add_pads":[{"number":"1","center":[0,0],"like":"1"}],"model":{}}"#,
        );
        assert_eq!(pads["required"], serde_json::json!(["numbers"]));
    }

    /// FP-EDIT-2.7, FP-EDIT-2.9, FP-EDIT-2.12
    #[test]
    fn slots_are_made_changed_and_taken_out() {
        let before = board("jedec = 'DIP-8'");
        let first = edit(
            r#"{"pads":[{"numbers":["1"],"size":[1.6,2.6],"shape":"oval","drill":0.8,
            "slot_length":1.8,"slot_rotation":90}],
            "add_holes":[{"at":[0,1],"diameter":1,"slot_length":2,"slot_rotation":30},
            {"at":[0,-1],"diameter":1}]}"#,
        );
        let slotted = apply(&before, &first, None).unwrap();
        let hole = slotted.pads[0].drill.unwrap();
        assert_eq!(
            (hole.diameter, hole.slot_length),
            (800_000, Some(1_800_000))
        );
        assert!((hole.slot_rotation - 90.0).abs() < 1e-9 && hole.plated);
        let free = slotted.pads.iter().filter(|p| p.kind == PadKind::NonPlated);
        let free: Vec<_> = free.map(|p| (p.size.width, p.size.height)).collect();
        assert_eq!(free, [(2_000_000, 1_000_000), (1_000_000, 1_000_000)]);
        let lines = changes(&before, &slotted).join("\n");
        for text in [
            "slot 0.800 x 1.800 mm",
            "unplated slot 1.000 x 2.000 mm added at 30.000 degrees",
            "unplated hole 1.000 mm added",
        ] {
            assert!(lines.contains(text), "{lines}");
        }
        let lands = outline(&slotted);
        assert_eq!(lands.lands[0].slot.map(|s| s.length), Some(1.8));
        assert_eq!(lands.holes[0].slot_length, Some(2.0));
        assert!((lands.holes[0].slot_rotation - 30.0).abs() < 1e-6);

        let back =
            edit(r#"{"pads":[{"numbers":["1"],"slot_length":0}],"remove_holes":[[0,1],[0,-1]]}"#);
        let round = apply(&slotted, &back, None).unwrap();
        assert_eq!(round.pads[0].drill.unwrap().slot_length, None);
        assert_eq!(round.pads.len(), before.pads.len());
    }

    /// FP-EDIT-2.9
    #[test]
    fn a_surface_mount_pad_is_copied_with_a_slot() {
        let new = edit(
            r#"{"add_pads":[{"number":"9","like":"1","center":[0,0],"size":[3,2],"drill":1,
            "slot_length":2}]}"#,
        );
        let after = apply(&soic(), &new, None).unwrap();
        let pad = after.pads.last().unwrap();
        assert_eq!(
            (pad.kind, pad.copper),
            (PadKind::ThroughHole, Some(LayerSpan::THROUGH))
        );
        assert_eq!((pad.mask, pad.paste), ([true; 2], [false; 2]));
        assert!(pad.has_plated_hole());
        assert_eq!(pad.drill.unwrap().slot_length, Some(2_000_000));
    }

    /// FP-EDIT-2.7, FP-EDIT-4.2
    #[test]
    fn turning_a_slot_or_rounding_its_pad_respects_the_ring() {
        let before = board("jedec = 'DIP-8'");
        let first = edit(
            r#"{"pads":[{"numbers":["1"],"size":[2,2],"rotation":30,"shape":"round_rect",
            "corner":0.2,"drill":0.6,"slot_length":2.4,"slot_rotation":45}]}"#,
        );
        let mut slotted = apply(&before, &first, None).unwrap();
        let turn = edit(r#"{"pads":[{"numbers":["1"],"slot_rotation":-45}]}"#);
        let turned = apply(&slotted, &turn, None).unwrap();
        let lines = changes(&slotted, &turned).join("\n");
        assert!(
            lines.contains("slot 0.600 x 2.400 mm at 165.000 degrees"),
            "{lines}"
        );
        let round = edit(r#"{"pads":[{"numbers":["1"],"corner":0.5}]}"#);
        let e = apply(&slotted, &round, None).unwrap_err().to_string();
        assert!(e.contains("no copper"), "{e}");

        // Only the negative end of the slot crosses this rounded corner.
        slotted.pads[0].drill.as_mut().unwrap().offset = Point::from_mm(-0.06, -0.06);
        let e = apply(&slotted, &first, None).unwrap_err().to_string();
        assert!(e.contains("no copper"), "{e}");
        apply(&slotted, &turn, None).unwrap();
    }

    #[test]
    fn impossible_slots_are_refused() {
        let b = board("jedec = 'DIP-8'");
        for (json, why) in [
            (
                r#"{"pads":[{"numbers":["1"],"slot_length":0.5}]}"#,
                "longer than wide",
            ),
            (
                r#"{"pads":[{"numbers":["1"],"slot_rotation":90}]}"#,
                "only a slot",
            ),
            (
                r#"{"pads":[{"numbers":["1"],"slot_length":9}]}"#,
                "no copper",
            ),
            (
                r#"{"add_holes":[{"at":[0,0],"diameter":1,"slot_length":1}]}"#,
                "longer than",
            ),
            (r#"{"remove_holes":[[0,0]]}"#, "no unplated hole"),
        ] {
            let e = apply(&b, &edit(json), None).expect_err(json).to_string();
            assert!(e.contains(why), "{json}: {e}");
        }
    }

    #[test]
    fn mistakes_are_refused() {
        let b = soic();
        for (json, why) in [
            (r#"{"pads":[{"numbers":["77"],"size":[1,1]}]}"#, "no pad 77"),
            (r#"{"pads":[{"numbers":["1"],"drill":1}]}"#, "no hole"),
            (r#"{"pads":[{"numbers":["*"],"center":[0,0]}]}"#, "one pad"),
            (
                r#"{"pads":[{"numbers":["1"],"size":[0,1]}]}"#,
                "more than 0",
            ),
            (
                r#"{"pads":[{"numbers":["1"],"size":[1,2],"shape":"circle"}]}"#,
                "as wide",
            ),
            (
                r#"{"pads":[{"numbers":["1"],"shift":[1e300,0]}]}"#,
                "at most",
            ),
            (r#"{"model":{"file":"a.step"}}"#, "not read"),
            ("{}", "changes nothing"),
        ] {
            let e = apply(&b, &edit(json), None).unwrap_err().to_string();
            assert!(e.contains(why), "{json}: {e}");
        }
    }

    /// FP-EDIT-3.4: a symmetric part can be the wrong way around, and only the user can tell.
    #[cfg(feature = "step")]
    #[test]
    fn a_new_model_that_fits_both_ways_is_a_warning() {
        let before = soic();
        let ModelSource::Embedded { data, .. } = &before.components[0].models[0].source else {
            panic!("the model is embedded");
        };
        let swap = |rotation: &str| {
            let json = format!(r#"{{"name":"other","model":{{"file":"a.step"{rotation}}}}}"#);
            apply_with_warnings(&before, &edit(&json), Some(data)).unwrap()
        };
        let (after, warnings) = swap("");
        assert_eq!(after.components[0].models.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("more than one way"), "{warnings:?}");
        // The user has chosen.
        assert_eq!(swap(r#","rotation":[0,0,180]"#).1, [""; 0]);
    }

    #[cfg(feature = "step")]
    #[test]
    fn the_model_changes_color_and_place() {
        let before = soic();
        let model = &before.components[0].models[0];
        let parts = crate::parts::of_supplied(model, &outline(&before)).unwrap();
        let lead = parts.iter().find(|p| p.pads == ["1"]).unwrap();
        let json = format!(
            r##"{{"model":{{"colors":{{"{}":"#ff0000"}},"offset":[0,0,1]}}}}"##,
            lead.id
        );
        let after = apply(&before, &edit(&json), None).unwrap();
        let model = &after.components[0].models[0];
        assert_eq!(model.offset.z, 1_000_000);
        let parts = crate::parts::of_supplied(model, &outline(&after)).unwrap();
        let red = parts
            .iter()
            .filter(|p| p.color == Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(red.count(), 1);
        let gone = apply(&after, &edit(r#"{"model":{"remove":true}}"#), None).unwrap();
        assert_eq!(changes(&after, &gone), ["3D model removed"]);
    }
}
