//! What a footprint of a library has, in the names and units of an edit.

use std::collections::BTreeSet;

use ecad_model::board::{Board, Component, Graphic, Model3d, ModelSource, Pad, PadKind, PadShape};
use ecad_model::geometry::{Coord, to_mm};
use serde::Serialize;

use super::corner_ratio;
use super::pieces::{Pieces, is_opening};
use crate::shape::Primitive;
use crate::spec::is_default;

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
    /// Its lines and shapes, without the texts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drawings: Vec<DrawingDescription>,
    /// Its 3D models, for [`ModelEdit::index`](super::ModelEdit::index).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelDescription>,
    /// Its detailed models for simulation, which an edit leaves alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub analysis_models: Vec<ModelDescription>,
}

impl FootprintDescription {
    /// How many different numbers its pads have: thermal vias and split pads share one.
    pub fn contacts(&self) -> usize {
        contact_count(self.pads.iter().map(|p| p.number.as_str()))
    }
}

/// Counts distinct, nonempty pad numbers without building a footprint description.
/// Numbers are compared exactly, including case, whitespace and leading zeroes.
pub fn contact_count<'a>(numbers: impl IntoIterator<Item = &'a str>) -> usize {
    numbers
        .into_iter()
        .filter(|n| !n.is_empty())
        .collect::<BTreeSet<_>>()
        .len()
}

/// A pad. `number`, `center`, `size`, `rotation`, `corner`, `drill`, `slot_length` and
/// `slot_rotation` can go into a [`PadEdit`](super::PadEdit) as they are, and `shape` unless
/// `own_shape` is set.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct PadDescription {
    /// Its number; empty for openings and unplated holes. An edit names such a hole by its place, in
    /// [`FootprintEdit::remove_holes`](super::FootprintEdit::remove_holes).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// Pad center. To locate the drill, add the hole offset rotated by the pad rotation.
    pub center: [f64; 2],
    /// Width and height before rotation. For a custom shape, and one of copper areas as Altium has it,
    /// those of its anchor.
    pub size: [f64; 2],
    /// Degrees counter-clockwise.
    #[serde(skip_serializing_if = "is_default")]
    pub rotation: f64,
    /// Shape, by its [name](PadShape::as_str): those of [`Outline`](super::Outline) for the shapes an
    /// edit can give.
    pub shape: &'static str,
    /// An edit cannot give this shape, and changes the size only along with another one, or not at all
    /// where the copper is areas beside the pad.
    #[serde(skip_serializing_if = "is_default")]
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
    /// Its hole is not plated.
    #[serde(skip_serializing_if = "is_default")]
    pub unplated: bool,
    /// An opening in the mask or stencil, without copper or drill.
    #[serde(skip_serializing_if = "is_default")]
    pub opening: bool,
}

/// A line or shape.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrawingDescription {
    /// Its place among the drawings, for
    /// [`FootprintEdit::remove_drawings`](super::FootprintEdit::remove_drawings).
    pub index: usize,
    /// Its layer; an edit can draw on those of [`DrawingLayer`](crate::shape::DrawingLayer).
    pub layer: String,
    /// Geometry in millimetres. Absent for an ellipse, a curve and a polygon with arcs or holes.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Primitive>,
    /// The corners of the box around it, when `shape` is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[[f64; 2]; 2]>,
    /// Line width.
    pub width: f64,
    /// Whether the inside is filled.
    #[serde(skip_serializing_if = "is_default")]
    pub filled: bool,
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
    /// How much larger it is than its file along X, Y and Z, before the turn; absent for its own size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<[f64; 3]>,
    /// The library keeps it out of sight.
    #[serde(skip_serializing_if = "is_default")]
    pub hidden: bool,
    /// How much of it is seen, from 0 to 1; absent when it is not seen through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
}

impl ModelDescription {
    /// Describes one entry of a component.
    pub fn of(m: &Model3d) -> Self {
        let (file, embedded) = match &m.source {
            ModelSource::Path { path } => (Some(path.clone()), false),
            ModelSource::Embedded { name, .. } => (Some(name.clone()), true),
            ModelSource::Extruded { .. } => (None, false),
        };
        Self {
            file,
            embedded,
            rotation: m.rotation,
            offset: [m.offset.x, m.offset.y, m.offset.z].map(to_mm),
            scale: Some(m.scale).filter(|s| s.iter().any(|v| (v - 1.0).abs() > 1e-12)),
            hidden: !m.visible,
            opacity: Some(m.opacity).filter(|v| *v < 1.0),
        }
    }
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

/// A pad; `has_areas` when its copper is areas beside it.
fn pad(p: &Pad, has_areas: bool) -> PadDescription {
    let hole = p.drill.as_ref();
    let slot = hole.and_then(super::slot);
    PadDescription {
        number: p.number.clone(),
        center: [to_mm(p.position.x), to_mm(p.position.y)],
        size: [to_mm(p.size.width), to_mm(p.size.height)],
        rotation: p.rotation,
        shape: p.shape.as_str(),
        own_shape: has_areas
            || !p.layer_overrides.is_empty()
            || matches!(
                p.shape,
                PadShape::Chamfered { .. }
                    | PadShape::Octagon
                    | PadShape::Trapezoid { .. }
                    | PadShape::Custom { .. }
            ),
        corner: corner(p),
        drill: hole.map(|d| to_mm(d.diameter)),
        slot_length: slot.map(|s| s.length),
        slot_rotation: slot.map(|s| s.rotation),
        hole_offset: hole
            .filter(|d| (d.offset.x, d.offset.y) != (0, 0))
            .map(|d| [to_mm(d.offset.x), to_mm(d.offset.y)]),
        unplated: p.kind == PadKind::NonPlated,
        opening: is_opening(p),
    }
}

fn drawing((index, g): (usize, &Graphic)) -> DrawingDescription {
    let shape = Primitive::from_shape(&g.shape);
    let b = g.shape.bbox();
    let bounds = [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)]);
    DrawingDescription {
        index,
        layer: g.layer.key(),
        bounds: shape.is_none().then_some(bounds),
        shape,
        width: to_mm(g.stroke.width.max(0)),
        filled: g.filled,
    }
}

/// What a footprint that a library reader gave has, in the names and units of an edit: the
/// counterpart of [`apply`](super::apply).
pub fn describe(board: &Board) -> FootprintDescription {
    let pieces = Pieces::of(board);
    let component = board.components.first();
    let models = |of: fn(&Component) -> &Vec<Model3d>| {
        let own = component.iter().flat_map(|c| of(c));
        own.map(ModelDescription::of).collect()
    };
    FootprintDescription {
        name: component.map(|c| c.footprint.clone()).unwrap_or_default(),
        description: component.map_or("", Component::description).to_owned(),
        pads: (board.pads.iter().enumerate())
            .map(|(k, p)| pad(p, pieces.has_areas(k)))
            .collect(),
        drawings: board.graphics.iter().enumerate().map(drawing).collect(),
        models: models(|c| &c.models),
        analysis_models: models(|c| &c.analysis_models),
    }
}
