//! What a footprint of a library has, in the names and units of an edit.

use std::collections::BTreeSet;

use ecad_model::board::{Board, Component, ModelSource, Pad, PadShape};
use ecad_model::geometry::{Coord, to_mm};
use serde::Serialize;

use super::corner_ratio;

/// A footprint as [`FootprintEdit`](super::FootprintEdit) can change it: lengths in millimetres,
/// x to the right and y up.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct FootprintDescription {
    /// Its name in the library.
    pub name: String,
    /// One line on what it is; empty when the library says nothing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Its pads, in the order of the library.
    pub pads: Vec<PadDescription>,
    /// Its 3D models. An edit changes the first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelDescription>,
}

impl FootprintDescription {
    /// How many different numbers its pads have: thermal vias and split pads share one.
    pub fn contacts(&self) -> usize {
        let numbers = self.pads.iter().map(|p| p.number.as_str());
        numbers
            .filter(|n| !n.is_empty())
            .collect::<BTreeSet<_>>()
            .len()
    }
}

/// A pad. `number`, `center`, `size`, `rotation`, `corner` and `drill` can go into a
/// [`PadEdit`](super::PadEdit) as they are, and `shape` unless `own_shape` is set.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct PadDescription {
    /// Its number; empty for openings and unplated holes, which an edit cannot name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// Center.
    pub center: [f64; 2],
    /// Width and height before rotation. For a custom shape those of its anchor.
    pub size: [f64; 2],
    /// Degrees counter-clockwise.
    #[serde(skip_serializing_if = "is_zero")]
    pub rotation: f64,
    /// Shape, by its [name](shape_name).
    pub shape: &'static str,
    /// An edit cannot give this shape, and changes the size only along with another one.
    #[serde(skip_serializing_if = "is_false")]
    pub own_shape: bool,
    /// Corner radius of a rounded rectangle, as a part of the shorter side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner: Option<f64>,
    /// Hole diameter; the width of a slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drill: Option<f64>,
    /// Length of a slot, end to end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_length: Option<f64>,
    /// Direction of the slot in degrees counter-clockwise from the pad's x axis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_rotation: Option<f64>,
    /// Middle of the hole from the pad's center, before rotation, when it is not there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hole_offset: Option<[f64; 2]>,
    /// It has no copper: an opening in the mask or the stencil.
    #[serde(skip_serializing_if = "is_false")]
    pub opening: bool,
}

/// A 3D model.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ModelDescription {
    /// The name or path of its file; absent for a plain block, which has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Whether the library holds the file itself, so that its parts can be coloured.
    pub embedded: bool,
    /// Degrees about X, then Y, then Z.
    pub rotation: [f64; 3],
    /// Offset after the turn.
    pub offset: [f64; 3],
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_false(v: &bool) -> bool {
    !v
}

/// What a pad shape is called: the names of [`Outline`](super::Outline) for the shapes an edit can
/// give, and `chamfered`, `octagon`, `trapezoid` and `custom`.
pub fn shape_name(shape: &PadShape) -> &'static str {
    match shape {
        PadShape::Circle => "circle",
        PadShape::Rect => "rect",
        PadShape::Oval => "oval",
        PadShape::RoundRect { .. } => "round_rect",
        PadShape::Chamfered { .. } => "chamfered",
        PadShape::Octagon => "octagon",
        PadShape::Trapezoid { .. } => "trapezoid",
        PadShape::Custom { .. } => "custom",
    }
}

/// The first text that says what a component is, under any of the names libraries have for it.
pub(super) fn description(component: &Component) -> &str {
    ["description", "Description", "ki_description"]
        .iter()
        .filter_map(|key| component.properties.get(*key))
        .find(|text| !text.is_empty())
        .map_or("", String::as_str)
}

/// The corner of a rounded rectangle in as few digits as give the same radius back.
fn corner(pad: &Pad) -> Option<f64> {
    let ratio = corner_ratio(pad)?;
    let PadShape::RoundRect { corner_radius } = pad.shape else {
        return None;
    };
    let side = pad.size.width.min(pad.size.height) as f64;
    let rounded = (2..=9).map(|digits| {
        let ten = 10_f64.powi(digits);
        (ratio * ten).round() / ten
    });
    let same = |r: &f64| (r * side).round() as Coord == corner_radius;
    Some(rounded.into_iter().find(same).unwrap_or(ratio))
}

fn pad(p: &Pad) -> PadDescription {
    let hole = p.drill.as_ref();
    PadDescription {
        number: p.number.clone(),
        center: [to_mm(p.position.x), to_mm(p.position.y)],
        size: [to_mm(p.size.width), to_mm(p.size.height)],
        rotation: p.rotation,
        shape: shape_name(&p.shape),
        own_shape: !p.layer_overrides.is_empty()
            || matches!(
                p.shape,
                PadShape::Chamfered { .. }
                    | PadShape::Octagon
                    | PadShape::Trapezoid { .. }
                    | PadShape::Custom { .. }
            ),
        corner: corner(p),
        drill: hole.map(|d| to_mm(d.diameter)),
        slot_length: hole.and_then(|d| d.slot_length).map(to_mm),
        slot_rotation: hole
            .filter(|d| d.slot_length.is_some())
            .map(|d| d.slot_rotation),
        hole_offset: hole
            .filter(|d| (d.offset.x, d.offset.y) != (0, 0))
            .map(|d| [to_mm(d.offset.x), to_mm(d.offset.y)]),
        opening: p.copper.is_none(),
    }
}

/// What a footprint that a library reader gave has, in the names and units of an edit: the
/// counterpart of [`apply`](super::apply).
pub fn describe(board: &Board) -> FootprintDescription {
    let component = board.components.first();
    let models = component.iter().flat_map(|c| &c.models).map(|m| {
        let (file, embedded) = match &m.source {
            ModelSource::Path { path } => (Some(path.clone()), false),
            ModelSource::Embedded { name, .. } => (Some(name.clone()), true),
            ModelSource::Extruded { .. } => (None, false),
        };
        ModelDescription {
            file,
            embedded,
            rotation: m.rotation,
            offset: [m.offset.x, m.offset.y, m.offset.z].map(to_mm),
        }
    });
    FootprintDescription {
        name: component.map(|c| c.footprint.clone()).unwrap_or_default(),
        description: component.map_or("", |c| description(c)).to_owned(),
        pads: board.pads.iter().map(pad).collect(),
        models: models.collect(),
    }
}
