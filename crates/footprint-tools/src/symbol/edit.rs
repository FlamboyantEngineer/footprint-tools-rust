//! Edits to the drawings of a symbol, beside those of `schematic-tools` to all else.

use ecad_model::geometry::{Fill, to_mm};
use ecad_model::schematic::{SchGraphic, SchSymbol};
use schematic_tools::edit;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Graphic, Primitive, add_shapes, invalid};
use crate::Error;

/// What changes in a symbol. What is absent stays as it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolEdit {
    /// Fields, pins and the simulation model.
    #[serde(flatten)]
    pub edit: edit::SymbolEdit,
    /// Shapes to draw, after those that are there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_shapes: Vec<Graphic>,
    /// Shapes to take out, by [`ShapeDescription::index`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove_shapes: Vec<usize>,
}

/// A shape of a symbol of a library.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShapeDescription {
    /// Its place in the order of drawing, through all units.
    pub index: usize,
    /// The unit it belongs to.
    pub unit: u32,
    /// Geometry in millimetres. Absent for an ellipse, a curve and a polygon with arcs or holes.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Primitive>,
    /// The corners of the box around it, when `shape` is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[[f64; 2]; 2]>,
    /// Line width in millimetres; 0 for none and for the thinnest one.
    pub width: f64,
    /// `none`, `outline`, `background` or a colour as `#rrggbb`.
    pub fill: String,
}

/// Every unit's number and drawings, in the order of [`ShapeDescription::index`].
fn drawings(s: &SchSymbol) -> impl Iterator<Item = (u32, &SchGraphic)> {
    let own = s.graphics.iter().map(|g| (s.unit.max(1), g));
    let others = (s.other_units.iter()).flat_map(|u| u.graphics.iter().map(|g| (u.unit, g)));
    own.chain(others)
}

/// The shapes of a symbol that a library reader gave, as [`SymbolEdit`] names them.
pub fn describe_shapes(s: &SchSymbol) -> Vec<ShapeDescription> {
    let one = |(index, (unit, g)): (usize, (u32, &SchGraphic))| {
        let shape = Primitive::from_shape(&g.shape);
        let b = g.shape.bbox();
        let bounds = [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)]);
        ShapeDescription {
            index,
            unit,
            bounds: shape.is_none().then_some(bounds),
            shape,
            width: to_mm(g.stroke.width.max(0)),
            fill: match g.fill {
                Fill::None => "none".to_owned(),
                Fill::Outline => "outline".to_owned(),
                Fill::Background => "background".to_owned(),
                Fill::Color(c) => c.hex(),
            },
        }
    };
    drawings(s).enumerate().map(one).collect()
}

/// JSON Schema of [`SymbolEdit`].
pub fn edit_schema() -> Value {
    let mut of = edit::schema();
    of["properties"]["add_shapes"] = super::schema::shapes_schema();
    of["properties"]["remove_shapes"] = json!({"type":"array","items":{"type":"integer","minimum":0},
        "description":"Shapes to take out, by their index in the symbol as it was read. To change one, remove it and add the new one."});
    of
}

/// The changed symbol, and what its reader should look at. Shapes go first, then the rest changes,
/// and new shapes come last, so a removed box can be replaced by a larger one.
///
/// # Errors
/// As [`schematic_tools::edit::apply`], and when a shape to remove is not there or a new one cannot
/// be drawn.
pub fn apply(before: &SchSymbol, edit: &SymbolEdit) -> Result<(SchSymbol, Vec<String>), Error> {
    let mut s = before.clone();
    let count = drawings(before).count();
    if let Some(i) = edit.remove_shapes.iter().find(|i| **i >= count) {
        return Err(invalid(format!(
            "remove_shapes: the symbol has no shape {i}; it has {count}, counted from 0"
        )));
    }
    let mut index = 0;
    let mut stays = |_: &SchGraphic| {
        index += 1;
        !edit.remove_shapes.contains(&(index - 1))
    };
    s.graphics.retain(&mut stays);
    for unit in &mut s.other_units {
        unit.graphics.retain(&mut stays);
    }
    let mut warnings = Vec::new();
    // It takes no edit that changes nothing.
    let drawn = !(edit.add_shapes.is_empty() && edit.remove_shapes.is_empty());
    if !drawn || edit.edit != edit::SymbolEdit::default() {
        (s, warnings) = edit::apply(&s, &edit.edit).map_err(|e| match e {
            schematic_tools::Error::Invalid(why) => invalid(why),
            schematic_tools::Error::Parse(why) => Error::Parse(why),
        })?;
    }
    add_shapes(&edit.add_shapes, "add_shapes", &mut s)?;
    if s == *before {
        return Err(invalid("the edit changes nothing"));
    }
    Ok((s, warnings))
}
