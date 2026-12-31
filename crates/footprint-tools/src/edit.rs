//! Edits to a footprint of a library.
//!
//! A [`FootprintEdit`] says what changes; [`apply`] makes the changed footprint from the board a
//! library reader gives, and the library writers put the difference into the file.

mod changes;
mod describe;
mod schema;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ecad_model::board::{Board, Drill, Model3d, ModelSource, Pad, PadKind, PadShape};
use ecad_model::geometry::{
    BBox, Coord, Point, Point3, Size, degrees_apart, mm, normalize_degrees, to_mm,
};
use ecad_model::layer::LayerSpan;
use serde::{Deserialize, Serialize};

use crate::area::Area;
use crate::footprint::Footprint;
use crate::package::{HoleSlot, Land, LandShape, NO_RING};
use crate::shape::{self, DrawingLayer, FootprintDrawing};
use crate::spec::{MountingHole, SuppliedModel};
use crate::supplied::{Fit, ModelError, ModelReason};
use crate::validate::MIN_LENGTH;
use crate::{Error, ecad, export};

pub use changes::{Change, HoleShape, PadChange, changes, diff};
pub use describe::{
    DrawingDescription, FootprintDescription, ModelDescription, PadDescription, contact_count,
    describe,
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
    /// Centers of the unplated holes to take out, including any rotated drill offset.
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

/// What changes in the 3D models.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelEdit {
    /// Which of them, counted from 0. Without it `file` and `remove` are for all of them, and the
    /// other keys for the first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// A STEP, IGES, VRML or STL file to use instead.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Degrees about X, then Y, then Z. For a new file, found when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f64; 3]>,
    /// Offset after the turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 3]>,
    /// How much larger it is than its file along its own X, Y and Z, before the turn. A new file with
    /// it needs `rotation` and `offset`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<[f64; 3]>,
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
    #[serde(skip_serializing_if = "crate::spec::is_default")]
    pub remove: bool,
}

/// How far a mask or paste opening may reach over the pad it belongs to: a usual mask margin.
const OPENING_MARGIN: Coord = 100_000;

/// Why an edit was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditError {
    /// The kind of reason.
    pub reason: EditReason,
    /// What of the edit is wrong, when it is one thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<EditPath>,
    /// The sentence for the user.
    pub detail: String,
}

/// A key of a [`FootprintEdit`], and which item of its list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditPath {
    /// The key, such as `pads` or `model`.
    pub key: String,
    /// The item, counted from 0; `None` for a key without a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

/// The kinds of reasons to refuse an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EditReason {
    /// It leaves the footprint as it is.
    NothingChanges,
    /// It leaves nothing of the footprint, or there is none.
    NothingLeft,
    /// A name or number that has to be there is blank or missing.
    Blank,
    /// No pad has the number, or none at that place.
    UnknownPad,
    /// No drawing has the index.
    UnknownDrawing,
    /// No unplated hole is at the place.
    UnknownHole,
    /// It has to choose one of several pads.
    AmbiguousPad,
    /// A number is not finite, or outside its range.
    OutOfRange,
    /// Two of its keys contradict each other, or one needs another.
    Conflict,
    /// The pad has a shape that the edit cannot change this way.
    ShapeOfItsOwn,
    /// The pad has mask or paste openings of their own, which would not follow.
    HasOpenings,
    /// The pad has no hole.
    NoHole,
    /// The hole would leave no copper around it.
    NoRing,
    /// The new drawings cannot be drawn.
    Drawing,
    /// The footprint has no such 3D model.
    NoModel,
    /// The file of the 3D model was not given.
    NoFile,
    /// The 3D model was refused.
    Model(ModelReason),
}

impl EditPath {
    /// The key and the item at the start of the path of a field: `pads[2].shift[0]` is in `pads`, item 2.
    fn of(path: &str) -> Self {
        let first = path.split('.').next().unwrap_or(path);
        let (key, rest) = first.split_once('[').unwrap_or((first, ""));
        let index = rest.split(']').next().and_then(|i| i.parse().ok());
        Self {
            key: key.to_owned(),
            index,
        }
    }
}

impl EditError {
    fn new(reason: EditReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            at: None,
            detail: detail.into(),
        }
    }

    /// The same, about an item of a list.
    fn item(key: &str, index: usize) -> impl FnOnce(Self) -> Self {
        move |e| e.about(key, Some(index))
    }

    fn about(self, key: &str, index: Option<usize>) -> Self {
        let key = key.to_owned();
        Self {
            at: self.at.or(Some(EditPath { key, index })),
            ..self
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for EditError {}

impl From<ModelError> for EditError {
    fn from(e: ModelError) -> Self {
        Self::new(EditReason::Model(e.reason), e.detail)
    }
}

/// A number or drawing that no spec could have either, in the words for a spec.
fn as_in_a_spec(reason: EditReason, e: Error) -> EditError {
    match e {
        Error::Field { at, message } => EditError {
            at: Some(EditPath::of(&at)),
            ..EditError::new(reason, message)
        },
        Error::Invalid(detail) | Error::Parse(detail) => EditError::new(reason, detail),
        e => EditError::new(reason, e.to_string()),
    }
}

fn refuse<T>(reason: EditReason, why: impl Into<String>) -> Result<T, EditError> {
    Err(EditError::new(reason, why))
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

impl PadEdit {
    fn changes_shape(&self) -> bool {
        self.size.is_some() || self.shape.is_some() || self.corner.is_some()
    }

    fn changes_hole(&self) -> bool {
        self.drill.is_some() || self.slot_length.is_some() || self.slot_rotation.is_some()
    }
}

fn change(p: &mut Pad, e: &PadEdit) -> Result<(), EditError> {
    let number = &p.number;
    let bad = |reason, what: &str| refuse(reason, format!("pad {number}: {what}"));
    if e.size.is_some_and(|s| s.iter().any(|v| *v < MIN_LENGTH)) {
        return bad(
            EditReason::OutOfRange,
            "the size has to be more than 0, at least 0.001 mm",
        );
    }
    if e.corner.is_some_and(|c| !(0.0..=0.5).contains(&c)) {
        return bad(
            EditReason::OutOfRange,
            "the corner is a part of the shorter side, from 0 to 0.5",
        );
    }
    if e.corner.is_some() && !matches!(e.shape, None | Some(Outline::RoundRect)) {
        return bad(EditReason::Conflict, "only a round_rect has a corner");
    }
    if e.drill.is_some_and(|d| d < MIN_LENGTH) {
        return bad(
            EditReason::OutOfRange,
            "the hole has to be more than 0, at least 0.001 mm",
        );
    }
    if (e.new_number.as_ref()).is_some_and(|n| n.trim().is_empty()) {
        return bad(EditReason::Blank, "the new number is empty");
    }
    let look = e.changes_shape();
    if look && !p.layer_overrides.is_empty() {
        return bad(
            EditReason::ShapeOfItsOwn,
            "it has a different shape on some layers, so it takes no new size or shape",
        );
    }
    let hole = e.changes_hole();
    if hole && p.drill.is_none() {
        return bad(
            EditReason::NoHole,
            "it has no hole; add a pad with a `drill` through add_pads",
        );
    }
    let free = matches!(
        p.shape,
        PadShape::Custom { .. } | PadShape::Chamfered { .. } | PadShape::Trapezoid { .. }
    );
    if free && e.shape.is_none() && (e.size.is_some() || e.corner.is_some()) {
        return bad(
            EditReason::ShapeOfItsOwn,
            "it has a shape of its own; give it another shape along with the size",
        );
    }
    let ratio = e.corner.or_else(|| corner_ratio(p));
    if let Some(c) = e.center {
        p.position = pt(c);
    }
    if let Some([x, y]) = e.shift {
        let (Some(x), Some(y)) = (
            p.position.x.checked_add(mm(x)),
            p.position.y.checked_add(mm(y)),
        ) else {
            return bad(
                EditReason::OutOfRange,
                "the shifted position is out of range",
            );
        };
        p.position = Point::new(x, y);
    }
    if let Some(d) = e.outward {
        let at = &mut p.position;
        let v = if at.x.unsigned_abs() > at.y.unsigned_abs() {
            &mut at.x
        } else {
            &mut at.y
        };
        let Some(next) = mm(d)
            .checked_mul(v.signum())
            .and_then(|step| v.checked_add(step))
        else {
            return bad(
                EditReason::OutOfRange,
                "the outward position is out of range",
            );
        };
        if next.signum() != v.signum() {
            return bad(
                EditReason::OutOfRange,
                "`outward` would move it to the origin or over it",
            );
        }
        *v = next;
    }
    if let Some([w, h]) = e.size {
        p.size.width = mm(w);
        p.size.height = mm(h);
    }
    // A library may write the same turn as -90.
    if let Some(r) = e.rotation
        && degrees_apart(r, p.rotation) > 1e-9
    {
        p.rotation = normalize_degrees(r);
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
            return bad(EditReason::Conflict, "a circle is as wide as it is high");
        }
        p.shape = PadShape::Oval;
    }
    if let Some(drill) = &mut p.drill
        && let Err(why) = change_hole(drill, e)
    {
        return bad(EditReason::Conflict, why);
    }
    if (look || hole) && p.has_plated_hole() && pad_ring(p).is_some_and(|ring| ring <= NO_RING) {
        return bad(
            EditReason::NoRing,
            "the hole leaves no copper around it: the pad has to be larger",
        );
    }
    // A refusal above must identify the pad by its number before this change.
    if let Some(n) = &e.new_number {
        p.number.clone_from(n);
    }
    Ok(())
}

/// The narrowest ring in the stack. Hole and copper offsets share the pad frame.
fn pad_ring(p: &Pad) -> Option<f64> {
    let d = p.drill.as_ref()?;
    let ring = |shape: &PadShape, size: Size, offset: Point| {
        let size = [to_mm(size.width), to_mm(size.height)];
        let radius = match shape {
            PadShape::Oval | PadShape::Circle => size[0].min(size[1]) / 2.0,
            PadShape::RoundRect { corner_radius } => to_mm(*corner_radius),
            PadShape::Rect => 0.0,
            _ => return None,
        };
        Some(crate::package::rounded_ring(
            size,
            radius,
            [
                to_mm(d.offset.x) - to_mm(offset.x),
                to_mm(d.offset.y) - to_mm(offset.y),
            ],
            to_mm(d.diameter),
            slot(d),
        ))
    };
    let base = ring(&p.shape, p.size, Point::ZERO).or_else(|| land(p).ring());
    let layers = p
        .layer_overrides
        .iter()
        .filter_map(|(_, c)| ring(&c.shape, c.size, c.offset));
    base.into_iter().chain(layers).reduce(f64::min)
}

/// A slot has two identical ends, so a half turn leaves its axis in place.
fn slot_turned(from: f64, to: f64) -> bool {
    let turn = degrees_apart(from, to);
    turn.min(180.0 - turn) > 1e-9
}

fn change_hole(drill: &mut Drill, e: &PadEdit) -> Result<(), &'static str> {
    let was_slot = slot(drill).is_some();
    if let Some(d) = e.drill {
        // Without a replacement length the straight part of the slot stays the same.
        if e.slot_length.is_none()
            && let Some(length) = &mut drill.slot_length
        {
            *length = length
                .checked_sub(drill.diameter)
                .and_then(|straight| straight.checked_add(mm(d)))
                .ok_or("the new slot length is out of range")?;
        }
        drill.diameter = mm(d);
    }
    match e.slot_length {
        None => {}
        Some(0.0) => {
            drill.slot_length = None;
            drill.slot_rotation = 0.0;
        }
        Some(l) if mm(l) > drill.diameter => drill.slot_length = Some(mm(l)),
        Some(_) => return Err("a slot is longer than wide; a slot_length of 0 makes a round hole"),
    }
    if let Some(r) = e.slot_rotation {
        if slot(drill).is_none() {
            return Err("only a slot has a slot_rotation; give a slot_length");
        }
        if !was_slot || slot_turned(drill.slot_rotation, r) {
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

/// A drill on mask-only layers is still an independent hole.
fn is_opening(p: &Pad) -> bool {
    p.number.is_empty() && p.copper.is_none() && p.drill.is_none()
}

/// Group separate mask and paste openings by the smallest numbered pad that contains them,
/// preferring a pad without a hole. Most footprints need no geometry here at all.
fn openings_by_pad(pads: &[Pad]) -> BTreeMap<usize, Vec<usize>> {
    let mut grouped = BTreeMap::<usize, Vec<usize>>::new();
    let mut openings = pads
        .iter()
        .enumerate()
        .filter(|(_, p)| is_opening(p))
        .peekable();
    if openings.peek().is_none() {
        return grouped;
    }
    let boxes: Vec<BBox> = pads.iter().map(ecad::pad_bounds).collect();
    let area = |b: &BBox| i128::from(b.width()) * i128::from(b.height());
    for (i, _) in openings {
        let own = boxes[i];
        if own.is_empty() {
            continue;
        }
        let owner = (0..pads.len())
            .filter(|&k| !pads[k].number.is_empty() && pads[k].copper.is_some())
            .filter(|&k| {
                let b = boxes[k];
                own.min.x >= b.min.x.saturating_sub(OPENING_MARGIN)
                    && own.min.y >= b.min.y.saturating_sub(OPENING_MARGIN)
                    && own.max.x <= b.max.x.saturating_add(OPENING_MARGIN)
                    && own.max.y <= b.max.y.saturating_add(OPENING_MARGIN)
            })
            .min_by_key(|&k| (pads[k].drill.is_some(), area(&boxes[k])));
        if let Some(k) = owner {
            grouped.entry(k).or_default().push(i);
        }
    }
    grouped
}

/// Moves and turns an opening as its pad was.
fn follow(opening: &mut Pad, before: &Pad, (position, rotation): (Point, f64)) {
    let turn = rotation - before.rotation;
    if turn == 0.0 && before.position == position {
        return;
    }
    let at = (opening.position - before.position).rotated(Point::ZERO, turn);
    opening.position = position + at;
    if turn != 0.0 {
        opening.rotation = normalize_degrees(opening.rotation + turn);
    }
}

/// Refuses another size or shape for a pad with openings of its own, which would not fit it any
/// more.
fn keeps_shape(before: &Pad, after: &Pad) -> Result<(), EditError> {
    if before.size == after.size && before.shape == after.shape {
        return Ok(());
    }
    refuse(
        EditReason::HasOpenings,
        format!(
            "pad {}: it has mask or paste openings of a shape of their own, which would not follow \
             another size or shape",
            before.number
        ),
    )
}

fn change_pads(board: &mut Board, was: &[Pad], edit: &FootprintEdit) -> Result<(), EditError> {
    if edit.pads.is_empty() && edit.add_pads.is_empty() && edit.remove_pads.is_empty() {
        return Ok(());
    }
    // Renumbering and moving a pad must not affect later lookups in this edit.
    let mut known = BTreeMap::<&str, Vec<usize>>::new();
    for (i, pad) in was.iter().enumerate() {
        if !pad.number.is_empty() {
            known.entry(&pad.number).or_default().push(i);
        }
    }
    let named = edit.pads.iter().enumerate();
    let named = named.flat_map(|(i, e)| e.numbers.iter().map(move |n| ("pads", i, n)));
    let removed = edit.remove_pads.iter().enumerate();
    let copied = edit.add_pads.iter().enumerate();
    for (key, i, n) in (named.filter(|(.., n)| *n != "*"))
        .chain(removed.map(|(i, n)| ("remove_pads", i, n)))
        .chain(copied.map(|(i, p)| ("add_pads", i, &p.like)))
    {
        if !known.contains_key(n.as_str()) {
            let all: Vec<&str> = known.into_keys().collect();
            let detail = format!(
                "the footprint has no pad {n}; its pads are {}",
                all.join(", ")
            );
            return refuse(EditReason::UnknownPad, detail).map_err(EditError::item(key, i));
        }
    }
    let openings = openings_by_pad(was);
    let mut added = Vec::new();
    for (n, new) in edit.add_pads.iter().enumerate() {
        if new.number.trim().is_empty() {
            return refuse(EditReason::Blank, "a new pad needs a number")
                .map_err(EditError::item("add_pads", n));
        }
        // Of several pads of one number the largest is the pad, the others its vias.
        let like = known[new.like.as_str()].iter().copied();
        let Some(like) = like.max_by_key(|&i| ecad::pad_area(&was[i])) else {
            continue; // Checked above.
        };
        let old = &was[like];
        let mut pad = old.clone();
        pad.number.clone_from(&new.number);
        pad.net = None;
        pad.id = None;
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
        change(&mut pad, &look).map_err(EditError::item("add_pads", n))?;
        // The openings of a surface mount pad are not those of a pad with a hole.
        let copy = added.len();
        added.push(pad);
        if drilled.is_none()
            && let Some(own) = openings.get(&like)
        {
            keeps_shape(old, &added[copy]).map_err(EditError::item("add_pads", n))?;
            let place = (added[copy].position, added[copy].rotation);
            for &k in own {
                let mut opening = was[k].clone();
                opening.id = None;
                opening.net = None;
                follow(&mut opening, old, place);
                added.push(opening);
            }
        }
    }
    for (n, e) in edit.pads.iter().enumerate() {
        change_named(board, e, was, &known, &openings).map_err(EditError::item("pads", n))?;
    }
    // Turn each opening once, from its original coordinates. Rounding after
    // intermediate turns can move the window even when its pad comes back.
    for (&i, own) in &openings {
        let after = &board.pads[i];
        let place = (after.position, after.rotation);
        for &k in own {
            follow(&mut board.pads[k], &was[i], place);
        }
    }
    if !edit.remove_pads.is_empty() {
        let mut removed = vec![false; was.len()];
        for i in named_pads(&known, &edit.remove_pads) {
            removed[i] = true;
            if let Some(own) = openings.get(&i) {
                for &k in own {
                    removed[k] = true;
                }
            }
        }
        let mut gone = removed.into_iter();
        board.pads.retain(|_| !gone.next().unwrap_or_default());
    }
    board.pads.extend(added);
    Ok(())
}

/// Expand each checked number just once, then visit the pads in their original order.
fn named_pads(known: &BTreeMap<&str, Vec<usize>>, numbers: &[String]) -> Vec<usize> {
    if let [number] = numbers {
        return known[number.as_str()].clone();
    }
    let unique: BTreeSet<_> = numbers.iter().map(String::as_str).collect();
    let mut indices: Vec<_> = unique
        .into_iter()
        .flat_map(|n| &known[n])
        .copied()
        .collect();
    indices.sort_unstable();
    indices
}

fn resolve_mixed_pads(found: &mut Vec<usize>, was: &[Pad], at: bool) -> Result<(), EditError> {
    // Pads of one number and several kinds are an exposed pad and its vias, which must not
    // get its size.
    let mut kinds: BTreeMap<&str, (PadKind, bool, usize)> = BTreeMap::new();
    for &i in found.as_slice() {
        let kind = was[i].kind;
        let (first, mixed, largest) = kinds.entry(&was[i].number).or_insert((kind, false, i));
        *mixed |= *first != kind;
        if at && ecad::pad_area(&was[i]) >= ecad::pad_area(&was[*largest]) {
            *largest = i;
        }
    }
    if at {
        // There the largest is meant.
        found.retain(|&i| {
            let (_, mixed, largest) = kinds[was[i].number.as_str()];
            !mixed || largest == i
        });
    } else if let Some((n, _)) = kinds.iter().find(|(_, (_, mixed, _))| *mixed) {
        return refuse(
            EditReason::AmbiguousPad,
            format!(
                "there are pads {n} of different kinds, such as thermal vias in an exposed pad; \
             choose one with `at`"
            ),
        );
    }
    Ok(())
}

/// Changes the pads that `e` names by the numbers and places that all of them had before.
fn change_named(
    board: &mut Board,
    e: &PadEdit,
    was: &[Pad],
    known: &BTreeMap<&str, Vec<usize>>,
    openings: &BTreeMap<usize, Vec<usize>>,
) -> Result<(), EditError> {
    if e.numbers.is_empty() {
        return refuse(EditReason::Blank, "say the numbers of the pads to change");
    }
    let mut found: Vec<usize> = if e.numbers.iter().any(|n| n == "*") {
        (0..was.len())
            .filter(|&i| !was[i].number.is_empty())
            .collect()
    } else {
        named_pads(known, &e.numbers)
    };
    if let Some(at) = e.at {
        found.retain(|&i| near(was[i].position, at));
    }
    if found.is_empty() {
        return refuse(
            EditReason::UnknownPad,
            format!("there is no pad {} there", e.numbers.join(", ")),
        );
    }
    if found.len() > 1 && (e.at.is_some() || e.changes_shape() || e.changes_hole()) {
        resolve_mixed_pads(&mut found, was, e.at.is_some())?;
    }
    if e.center.is_some() && found.len() > 1 {
        return refuse(
            EditReason::AmbiguousPad,
            "a center is for one pad; use shift, or `at` to choose among several",
        );
    }
    for i in found {
        let pad = &mut board.pads[i];
        change(pad, e)?;
        if e.changes_shape() && openings.contains_key(&i) {
            keeps_shape(&was[i], pad)?;
        }
    }
    Ok(())
}

/// Whether an edit means what is at `p` by the place `at`.
fn near(p: Point, at: [f64; 2]) -> bool {
    let at = pt(at);
    p.x.abs_diff(at.x) < 5_000 && p.y.abs_diff(at.y) < 5_000
}

fn change_holes(board: &mut Board, edit: &FootprintEdit) -> Result<(), EditError> {
    for (n, at) in edit.remove_holes.iter().enumerate() {
        let count = board.pads.len();
        board.pads.retain(|p| {
            p.kind != PadKind::NonPlated
                || p.drill
                    .is_none_or(|d| !near(d.center(p.position, p.rotation), *at))
        });
        if board.pads.len() == count {
            let detail = format!(
                "remove_holes: there is no unplated hole at {}, {}",
                at[0], at[1]
            );
            return refuse(EditReason::UnknownHole, detail)
                .map_err(EditError::item("remove_holes", n));
        }
    }
    for (n, h) in edit.add_holes.iter().enumerate() {
        if !h.is_drillable() || h.diameter < MIN_LENGTH {
            return refuse(
                EditReason::OutOfRange,
                "add_holes: a hole has a diameter of at least 0.001 mm, and a slot is longer than \
                 that",
            )
            .map_err(EditError::item("add_holes", n));
        }
        board.pads.extend(ecad::hole_pad(h));
    }
    Ok(())
}

fn change_drawings(board: &mut Board, edit: &FootprintEdit) -> Result<(), EditError> {
    let count = board.graphics.len();
    let mut wanted = edit.remove_drawings.iter().enumerate();
    if let Some((n, i)) = wanted.find(|(_, i)| **i >= count) {
        let detail = format!(
            "remove_drawings: the footprint has no drawing {i}; it has {count}, counted from 0"
        );
        return refuse(EditReason::UnknownDrawing, detail)
            .map_err(EditError::item("remove_drawings", n));
    }
    let gone: BTreeSet<usize> = edit.remove_drawings.iter().copied().collect();
    let cleared: Vec<_> = edit.clear_layers.iter().map(|l| l.board_layer()).collect();
    let mut index = 0..;
    board.graphics.retain(|g| {
        let removed = index.next().is_some_and(|i| gone.contains(&i));
        !removed && !cleared.contains(&g.layer)
    });
    let new = shape::graphics(&edit.add_drawings, "add_drawings")
        .map_err(|e| as_in_a_spec(EditReason::Drawing, e).about("add_drawings", None))?;
    board.graphics.extend(new);
    Ok(())
}

/// The changed footprint. `file` holds the bytes of the model file the edit names.
/// [`apply_with_warnings`] also says what to check.
///
/// # Errors
/// When the edit names a pad or part that does not exist, or asks for what a pad cannot take.
pub fn apply(
    before: &Board,
    edit: &FootprintEdit,
    file: Option<&[u8]>,
) -> Result<Board, EditError> {
    apply_with_warnings(before, edit, file).map(|(board, _)| board)
}

/// Something to check in a changed footprint. As text it is a sentence for the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Warning {
    /// The new 3D model fits more than one way around.
    ModelFitsTurned {
        /// How many more.
        alternatives: usize,
    },
    /// The new 3D model lacks something that its file has.
    ModelLeftOut {
        /// What, in words.
        what: String,
    },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::ModelFitsTurned { .. } => f.write_str(crate::supplied::FITS_TURNED),
            Warning::ModelLeftOut { what } => f.write_str(what),
        }
    }
}

/// Like [`apply`], with what the user should check in the changed footprint.
///
/// # Errors
/// As [`apply`].
pub fn apply_with_warnings(
    before: &Board,
    edit: &FootprintEdit,
    file: Option<&[u8]>,
) -> Result<(Board, Vec<Warning>), EditError> {
    crate::validate::edit(edit).map_err(|e| as_in_a_spec(EditReason::OutOfRange, e))?;
    let mut board = before.clone();
    let Some(component) = board.components.first_mut() else {
        return refuse(EditReason::NothingLeft, "the footprint is empty");
    };
    if let Some(name) = &edit.name {
        let name = name.trim();
        if name.is_empty() {
            let blank = EditError::new(EditReason::Blank, "the footprint needs a name");
            return Err(blank.about("name", None));
        }
        component.footprint = export::safe_name(name);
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
    change_pads(&mut board, &before.pads, edit)?;
    change_holes(&mut board, edit)?;
    change_drawings(&mut board, edit)?;
    let mut warnings = Vec::new();
    if let Some(model) = &edit.model {
        change_model(&mut board, model, file, &mut warnings).map_err(|e| e.about("model", None))?;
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
        return refuse(
            EditReason::NothingLeft,
            "a footprint needs a pad, hole, drawing or model",
        );
    }
    if board == *before {
        return refuse(EditReason::NothingChanges, "the edit changes nothing");
    }
    Ok((board, warnings))
}

fn change_model(
    board: &mut Board,
    e: &ModelEdit,
    file: Option<&[u8]>,
    warnings: &mut Vec<Warning>,
) -> Result<(), EditError> {
    let old = &board.components[0].models;
    let of = e.index.unwrap_or(0);
    if e.index.is_some_and(|i| i >= old.len()) {
        let count = old.len();
        let detail = format!("the footprint has no 3D model {of}; it has {count}, counted from 0");
        return refuse(EditReason::NoModel, detail);
    }
    if e.remove {
        let alone = ModelEdit {
            index: e.index,
            remove: true,
            ..ModelEdit::default()
        };
        if *e != alone {
            return refuse(
                EditReason::Conflict,
                "`remove` takes the 3D model out: leave out the other keys of `model`",
            );
        }
        let models = &mut board.components[0].models;
        if let Some(index) = e.index {
            models.remove(index);
        } else {
            models.clear();
        }
        return Ok(());
    }
    if e.scale.is_some_and(|s| s.contains(&0.0)) {
        return refuse(
            EditReason::OutOfRange,
            "a scale of 0 leaves nothing of the 3D model",
        );
    }
    if e.file.is_empty() {
        let Some(own) = old.get(of) else {
            return refuse(
                EditReason::NoModel,
                "the footprint has no 3D model; name a file",
            );
        };
        let is_finished = e.finishes.as_ref().is_some_and(|f| !f.is_empty());
        let is_cleaned = e.remove_marks.as_ref().is_some_and(|m| !m.is_empty());
        let has_areas = e.areas.as_ref().is_some_and(|a| !a.is_empty());
        if !e.colors.is_empty() || is_finished || is_cleaned || has_areas {
            let source = color(own, e, board, warnings)?;
            board.components[0].models[of].source = source;
        }
        let model = &mut board.components[0].models[of];
        model.scale = e.scale.unwrap_or(model.scale);
        model.rotation = e.rotation.unwrap_or(model.rotation);
        if let Some([x, y, z]) = e.offset {
            model.offset = Point3 {
                x: mm(x),
                y: mm(y),
                z: mm(z),
            };
        }
        return Ok(());
    }
    if e.scale.is_some() && (e.rotation.is_none() || e.offset.is_none()) {
        return refuse(
            EditReason::Conflict,
            "the place of a scaled 3D model is not searched for: give its rotation and offset",
        );
    }
    let Some(bytes) = file else {
        return refuse(EditReason::NoFile, format!("{} was not read", e.file));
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
    let (mut model, fit) = supplied(&spec, bytes, board, warnings)?;
    model.scale = e.scale.unwrap_or(model.scale);
    let turned = fit.map(|f| f.alternatives).filter(|n| *n > 0);
    warnings.extend(turned.map(|alternatives| Warning::ModelFitsTurned { alternatives }));
    let models = &mut board.components[0].models;
    if let Some(index) = e.index {
        models[index] = model;
    } else {
        models.clear();
        models.push(model);
    }
    Ok(())
}

#[cfg(feature = "models")]
fn supplied(
    spec: &SuppliedModel,
    bytes: &[u8],
    board: &Board,
    warnings: &mut Vec<Warning>,
) -> Result<(Model3d, Option<Fit>), EditError> {
    let mut file = crate::supplied::ModelFile::new(&spec.file, bytes);
    let placed = file.place_on_board(spec, board)?;
    let lost = file.notes().iter();
    let lost = lost.filter(|note| note.code == crate::supplied::LEFT_OUT);
    warnings.extend(lost.map(|note| Warning::ModelLeftOut {
        what: note.message.clone(),
    }));
    Ok(placed)
}

#[cfg(feature = "models")]
fn color(
    model: &Model3d,
    e: &ModelEdit,
    board: &Board,
    warnings: &mut Vec<Warning>,
) -> Result<ModelSource, EditError> {
    let ModelSource::Embedded { name, data } = &model.source else {
        return refuse(
            EditReason::Model(ModelReason::NotEmbedded),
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
    let (colored, _) = supplied(&spec, data, board, warnings)?;
    Ok(colored.source)
}

#[cfg(not(feature = "models"))]
fn supplied(
    _: &SuppliedModel,
    _: &[u8],
    _: &Board,
    _: &mut Vec<Warning>,
) -> Result<(Model3d, Option<Fit>), EditError> {
    refuse(
        EditReason::Model(ModelReason::FormatNotBuilt),
        "3D model files need the feature `models`",
    )
}

#[cfg(not(feature = "models"))]
fn color(
    _: &Model3d,
    _: &ModelEdit,
    _: &Board,
    _: &mut Vec<Warning>,
) -> Result<ModelSource, EditError> {
    refuse(
        EditReason::Model(ModelReason::FormatNotBuilt),
        "coloring a 3D model needs the feature `models`",
    )
}

/// The pads that a part's pins can belong to.
fn numbered(board: &Board) -> impl Iterator<Item = &Pad> {
    (board.pads.iter()).filter(|p| p.kind != PadKind::NonPlated && !p.number.is_empty())
}

/// A pad as a land about its hole, or about the middle of its copper.
fn land(p: &Pad) -> Land {
    let [lo, hi] = copper(p);
    let middle = [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])];
    let (s, c) = p.rotation.to_radians().sin_cos();
    let (center, at) = if let Some(d) = p.drill {
        let hole = d.center(p.position, p.rotation);
        // Measure the copper from the rounded hole so that it stays in place.
        let delta = hole - p.position;
        let (x, y) = (to_mm(delta.x), to_mm(delta.y));
        (
            [x * c + y * s, y * c - x * s],
            [to_mm(hole.x), to_mm(hole.y)],
        )
    } else {
        let [x, y] = middle;
        (
            middle,
            [
                to_mm(p.position.x) + x * c - y * s,
                to_mm(p.position.y) + x * s + y * c,
            ],
        )
    };
    let aside = (0..2).any(|k| (center[k] - middle[k]).abs() > 1e-9);
    let size = if aside {
        // The largest box about the hole.
        [0, 1].map(|k| (2.0 * (center[k] - lo[k]).min(hi[k] - center[k])).max(0.0))
    } else {
        [hi[0] - lo[0], hi[1] - lo[1]]
    };
    let shape = match p.shape {
        _ if aside => {
            let corners = Area { lo, hi }.ring().into_iter();
            LandShape::Polygon(
                corners
                    .map(|q| [q[0] - center[0], q[1] - center[1]])
                    .collect(),
            )
        }
        PadShape::Circle => LandShape::Circle,
        PadShape::Oval => LandShape::Oval,
        _ => LandShape::Rect,
    };
    Land {
        rotation: p.rotation,
        drill: p.drill.as_ref().map(|d| to_mm(d.diameter)),
        slot: p.drill.as_ref().and_then(slot),
        ..Land::new(&p.number, at, size, shape)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pick, Spec, ecad, generate};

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

    /// FP-EDIT-4.3: pad numbers are identifiers, including case and leading zeroes.
    #[test]
    fn contacts_count_each_nonempty_number_exactly_once() {
        assert_eq!(contact_count(["", ""]), 0);
        assert_eq!(contact_count(["1", "01", "A", "a", " 1", "", "1", "A"]), 5);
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
        b.pads[2].drill = None;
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
                index: Some(0),
                scale: Some([1.0; 3]),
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
                r#"{"pads":[{"numbers":["1"],"slot_length":1e-7}]}"#,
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
            (
                r#"{"add_holes":[{"at":[0,0],"diameter":1,"slot_length":1.0000001}]}"#,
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
        assert_eq!(warnings, [Warning::ModelFitsTurned { alternatives: 1 }]);
        let said = warnings[0].to_string();
        assert!(said.contains("more than one way"), "{said}");
        // The user has chosen.
        assert_eq!(swap(r#","rotation":[0,0,180]"#).1, []);
    }

    #[cfg(feature = "step")]
    #[test]
    fn the_model_changes_color_and_place() {
        // Pin 1 has its own finish. The seven other leads share a solid id.
        let before = board("jedec = 'MS-012-AA'\nmodel.colors = { pin_1 = '#00ff00' }");
        let model = &before.components[0].models[0];
        let parts = crate::parts::of_supplied(model, &outline(&before)).unwrap();
        let lead = parts.iter().find(|p| p.pads == ["1"]).unwrap();
        assert!(parts.iter().any(|p| p.pads.len() == 7));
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

    /// FP-EDIT-1.5: the kind of the reason and the entry of the edit, for a form or an agent.
    #[test]
    fn a_refusal_says_which_entry_and_why() {
        let before = soic();
        let refused = |json: &str| apply(&before, &edit(json), None).unwrap_err();
        let place = |key: &str, index| {
            Some(EditPath {
                key: key.into(),
                index,
            })
        };
        for (json, reason, at) in [
            (
                r#"{"pads":[{"numbers":["99"],"outward":1}]}"#,
                EditReason::UnknownPad,
                place("pads", Some(0)),
            ),
            (
                r#"{"pads":[{"numbers":["1"],"outward":1},{"numbers":["2"],"drill":0.1}]}"#,
                EditReason::NoHole,
                place("pads", Some(1)),
            ),
            (
                r#"{"remove_pads":["1","x"]}"#,
                EditReason::UnknownPad,
                place("remove_pads", Some(1)),
            ),
            (
                r#"{"remove_drawings":[0,900]}"#,
                EditReason::UnknownDrawing,
                place("remove_drawings", Some(1)),
            ),
            (
                r#"{"remove_holes":[[0,0]]}"#,
                EditReason::UnknownHole,
                place("remove_holes", Some(0)),
            ),
            (r#"{"name":" "}"#, EditReason::Blank, place("name", None)),
            (
                r#"{"model":{"file":"a.step"}}"#,
                EditReason::NoFile,
                place("model", None),
            ),
            (
                r#"{"pads":[{"numbers":["1"],"shift":[1e300,0]}]}"#,
                EditReason::OutOfRange,
                place("pads", Some(0)),
            ),
            (
                r#"{"model":{"offset":[0,1e300,0]}}"#,
                EditReason::OutOfRange,
                place("model", None),
            ),
            ("{}", EditReason::NothingChanges, None),
        ] {
            let e = refused(json);
            assert_eq!((e.reason, &e.at), (reason, &at), "{json}: {e}");
            assert!(!e.to_string().contains("spec"), "{e}");
        }
        let e = refused(r#"{"pads":[{"numbers":["99"],"outward":1}]}"#);
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({
                "reason": "unknown_pad",
                "at": {"key": "pads", "index": 0},
                "detail": "the footprint has no pad 99; its pads are 1, 2, 3, 4, 5, 6, 7, 8",
            })
        );
    }

    /// FP-EDIT-3.2, FP-EDIT-3.5: one of several models is changed, scaled or taken out alone.
    #[test]
    fn several_models_are_told_apart() {
        let mut before = soic();
        let path = |p: &str| Model3d::from_path(p);
        before.components[0].models = ["a.step", "b.step", "c.step"].map(path).to_vec();
        before.components[0].models[1].scale = [25.4; 3];
        before.components[0].models[2].visible = false;
        before.components[0].models[2].opacity = 0.5;
        before.components[0].analysis_models = vec![path("fine.step")];

        let told = describe(&before);
        let scales: Vec<_> = told.models.iter().map(|m| m.scale).collect();
        assert_eq!(scales, [None, Some([25.4; 3]), None]);
        assert_eq!(
            (told.models[2].hidden, told.models[2].opacity),
            (true, Some(0.5))
        );
        assert_eq!(told.analysis_models[0].file.as_deref(), Some("fine.step"));
        assert_eq!(
            told.models[1],
            ModelDescription::of(&before.components[0].models[1])
        );

        let changed =
            |json: &str| apply(&before, &edit(json), None).map(|b| b.components[0].clone());
        let models = |json: &str| changed(json).unwrap().models;
        let moved = models(r#"{"model":{"index":1,"scale":[1,1,1],"offset":[0,0,1]}}"#);
        assert_eq!((moved[1].scale, moved[1].offset.z), ([1.0; 3], 1_000_000));
        assert_eq!(
            (&moved[0], &moved[2]),
            (
                &before.components[0].models[0],
                &before.components[0].models[2],
            )
        );
        let left = models(r#"{"model":{"index":1,"remove":true}}"#);
        assert_eq!(
            left,
            [path("a.step"), before.components[0].models[2].clone()]
        );
        // Without an index: all of them, or the first.
        assert_eq!(models(r#"{"model":{"remove":true}}"#), []);
        assert_eq!(
            models(r#"{"model":{"offset":[0,0,1]}}"#)[1..],
            before.components[0].models[1..]
        );
        for (json, reason) in [
            (
                r#"{"model":{"index":3,"remove":true}}"#,
                EditReason::NoModel,
            ),
            (r#"{"model":{"scale":[1,0,1]}}"#, EditReason::OutOfRange),
            (
                r#"{"model":{"file":"a.wrl","scale":[1,1,1]}}"#,
                EditReason::Conflict,
            ),
            (
                r#"{"model":{"index":1,"remove":true,"offset":[0,0,0]}}"#,
                EditReason::Conflict,
            ),
        ] {
            assert_eq!(changed(json).unwrap_err().reason, reason, "{json}");
        }
        let mut after = before.clone();
        after.components[0].analysis_models.clear();
        assert_eq!(changes(&before, &after), ["Analysis model removed"]);
    }

    /// FP-EDIT-4.4: the differences as data; pads that changed alike are one of them.
    #[test]
    fn differences_are_data() {
        let before = soic();
        let to = |json: &str| apply(&before, &edit(json), None).unwrap();
        let after =
            to(r#"{"name":"X","pads":[{"numbers":["*"],"outward":0.1}],"remove_pads":["8"]}"#);
        let all = diff(&before, &after);
        let moved = |numbers: &[&str], x: f64| Change::Pads {
            numbers: numbers.iter().map(ToString::to_string).collect(),
            unnumbered: 0,
            what: vec![PadChange::Moved([x, 0.0])],
        };
        assert_eq!(
            all[1..3],
            [
                moved(&["1", "2", "3", "4"], -0.1),
                moved(&["5", "6", "7"], 0.1)
            ]
        );
        assert!(matches!(&all[3], Change::PadsRemoved { numbers, .. } if numbers == &["8"]));
        let name = serde_json::to_value(&all[0]).unwrap();
        assert_eq!(name["name"]["to"], "X");
        // Told to people, the distance is the same for all of them.
        let lines = changes(&before, &after);
        assert_eq!(
            lines[1..],
            ["Pads 1, 2, 3, 4, 5, 6, 7: moved 0.100 mm", "Pad 8: removed"]
        );

        // A turn says from where to where, also besides another change.
        let turned = to(r#"{"pads":[{"numbers":["1"],"rotation":90,"outward":0.1}]}"#);
        let line = &changes(&before, &turned)[0];
        assert!(line.contains("mm, turned from 0 to 90 degrees"), "{line}");
        // The same turn in other degrees is none, and a mask is no turn.
        let mut after = before.clone();
        after.pads[0].rotation += 360.0;
        assert_eq!(diff(&before, &after), []);
        after.pads[0].mask = [false, false];
        assert_eq!(changes(&before, &after), ["Pad 1: other settings"]);
    }
}
