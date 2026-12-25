//! Schematic symbols with a pin list and optional free drawing, and edits to those of a library.
//!
//! [`SymbolSpec::build`] uses the same electrical pin types, fields, stacked pins and simulation
//! models for both layouts. [`Drawing`] replaces the rectangular body and places the wire ends
//! explicitly. Coordinates are local millimetres, with X right and Y up.

mod edit;
mod schema;

pub use crate::shape::Primitive;
pub use edit::{ShapeDescription, SymbolEdit, apply, describe_shapes, edit_schema};
pub use schema::{drawing_schema, schema};

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

use ecad_model::geometry::{BBox, Fill, HAlign, Point, Stroke};
use ecad_model::schematic::{FieldRole, SchGraphic, SchSymbol};
use schematic_tools::symbol;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::validate::shape::{
    MAX_COORD, MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE, length, point,
};
use crate::validate::symbol as check;

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// A pin list with either the automatic layout or drawn units.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolSpec {
    /// Symbol identity, electrical pins, properties and simulation model.
    #[serde(flatten)]
    pub spec: symbol::SymbolSpec,
    /// The explicit layout. Leave it out for a rectangular symbol with automatic or named sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Drawing>,
    /// Shapes at any place, drawn over the box of the automatic layout. Not with `drawing`, which
    /// has its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<Graphic>,
}

impl Deref for SymbolSpec {
    type Target = symbol::SymbolSpec;

    fn deref(&self) -> &Self::Target {
        &self.spec
    }
}

impl DerefMut for SymbolSpec {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.spec
    }
}

impl SymbolSpec {
    /// Draws a symbol for the viewer or the KiCad and Altium library writers.
    ///
    /// # Errors
    /// [`Error::Invalid`] for an invalid symbol, a drawing mixed with side or unit layouts,
    /// invalid geometry or pins without an unambiguous placement.
    pub fn build(&self) -> Result<symbol::Symbol, Error> {
        if let Some(drawing) = &self.drawing {
            check::layout(&self.spec, drawing)?;
            if !self.shapes.is_empty() {
                return Err(invalid(
                    "With symbol.drawing give all shapes in drawing.shapes",
                ));
            }
        }
        // Keep pin validation, electrical types, stacked pins, fields and simulation in one place.
        let mut built = symbol::build(&self.spec).map_err(|e| invalid(e.to_string()))?;
        if let Some(drawing) = &self.drawing {
            drawing.apply(&self.spec, &mut built.symbol)?;
        }
        add_shapes(&self.shapes, "shapes", &mut built.symbol)?;
        Ok(built)
    }
}

/// Artwork and pin placements. The pins of [`symbol::PinSpec::unit`] and the shapes of
/// [`Graphic::unit`] make the units, each about its own origin.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drawing {
    /// Body graphics, in drawing order.
    pub shapes: Vec<Graphic>,
    /// One placement per pin group, including single pins.
    pub pins: Vec<Placement>,
    /// Display the pin names. Hidden by default for discrete parts.
    #[serde(default)]
    pub show_pin_names: bool,
    /// Display the pin numbers. Hidden by default for discrete parts.
    #[serde(default)]
    pub show_pin_numbers: bool,
}

/// A pin or stack of pins at one wire end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    /// First number in the pin group's list of package pins.
    pub number: String,
    /// Wire connection in millimetres.
    pub at: [f64; 2],
    /// Direction from the wire to the body.
    pub direction: Direction,
    /// Distance to the body in millimetres, zero for a wire directly on the artwork.
    pub length: f64,
}

/// Axis of the pin from its connection toward the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// Positive X.
    Right,
    /// Positive Y.
    Up,
    /// Negative X.
    Left,
    /// Negative Y.
    Down,
}

/// One stroke and its optional fill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graphic {
    /// Local geometry in millimetres.
    #[serde(flatten)]
    pub shape: Primitive,
    /// Line width in millimetres, 0.254 by default.
    #[serde(default = "default_width")]
    pub width: f64,
    /// Only a rectangle, polygon or circle can be filled.
    #[serde(default, skip_serializing_if = "Paint::is_none")]
    pub fill: Paint,
    /// The unit it belongs to, from 1; the first when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<u32>,
}

fn default_width() -> f64 {
    0.254
}

/// Fill of a closed graphic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paint {
    /// Leave the interior transparent.
    #[default]
    None,
    /// Fill with the stroke colour.
    Outline,
    /// Fill with the symbol background colour.
    Background,
}

impl Paint {
    fn is_none(&self) -> bool {
        *self == Self::None
    }
}

impl Graphic {
    fn draw(&self, remaining: &mut usize) -> Result<SchGraphic, Error> {
        let shape = self.shape.shape(remaining)?;
        let fill = match self.fill {
            Paint::None => Fill::None,
            _ if !self.shape.is_closed() => {
                return Err(invalid("Fill only a polygon, rectangle or circle"));
            }
            Paint::Outline => Fill::Outline,
            Paint::Background => Fill::Background,
        };
        let width = length("width", self.width, MIN_SIZE, MAX_WIDTH)?;
        Ok(SchGraphic {
            shape,
            fill,
            stroke: Stroke {
                width,
                ..Stroke::default()
            },
        })
    }
}

/// Draws `shapes` in their units, after what is there. `name` is where they stand, for an error.
fn add_shapes(shapes: &[Graphic], name: &str, drawn: &mut SchSymbol) -> Result<(), Error> {
    if shapes.len() > MAX_SHAPES {
        return Err(invalid(format!("{name}: at most {MAX_SHAPES} shapes")));
    }
    let mut remaining = MAX_VERTICES;
    for (i, graphic) in shapes.iter().enumerate() {
        let bad = |why: String| invalid(format!("{name}[{i}]: {why}"));
        let g = graphic.draw(&mut remaining).map_err(|e| match e {
            Error::Invalid(why) => bad(why),
            other => other,
        })?;
        let first = drawn.unit.max(1);
        let unit = graphic.unit.unwrap_or(first);
        if unit == first {
            drawn.graphics.push(g);
            continue;
        }
        let mut others = drawn.other_units.iter_mut();
        let Some(body) = others.find(|u| u.unit == unit) else {
            return Err(bad(format!("the symbol has no unit {unit}")));
        };
        body.graphics.push(g);
    }
    Ok(())
}

impl Drawing {
    fn apply(&self, spec: &symbol::SymbolSpec, drawn: &mut SchSymbol) -> Result<(), Error> {
        drawn.graphics.clear();
        for unit in &mut drawn.other_units {
            unit.graphics.clear();
        }
        add_shapes(&self.shapes, "drawing.shapes", drawn)?;
        let mut bounds = BBox::EMPTY;
        for g in &drawn.graphics {
            let b = g.shape.bbox();
            bounds.include_circle(b.min, g.stroke.width / 2);
            bounds.include_circle(b.max, g.stroke.width / 2);
        }

        // build() may reorder the pins by function and expands each stack into physical pins.
        let mut groups: BTreeMap<_, _> = spec
            .pins
            .iter()
            .map(|p| {
                (
                    p.numbers
                        .first()
                        .expect("the symbol builder checked every pin number")
                        .trim(),
                    p,
                )
            })
            .collect();
        let mut placed = BTreeMap::new();
        let mut occupied = BTreeSet::new();
        for p in &self.pins {
            let group = groups.remove(p.number.trim()).ok_or_else(|| {
                invalid(format!(
                    "Place each pin once by its first number. Unexpected placement for {:?}",
                    p.number
                ))
            })?;
            let at = point(p.at)?;
            if !occupied.insert((group.unit.unwrap_or(1), at)) {
                return Err(invalid(
                    "Pins sharing a connection point must be stacked in one numbers list",
                ));
            }
            let direction = match p.direction {
                Direction::Right => 0.0,
                Direction::Up => 90.0,
                Direction::Left => 180.0,
                Direction::Down => 270.0,
            };
            let len = length("pin length", p.length, 0.0, MAX_COORD)?;
            for number in &group.numbers {
                placed.insert(number.trim(), (at, direction, len));
            }
        }
        let others = drawn.other_units.iter_mut().flat_map(|u| &mut u.pins);
        for pin in drawn.pins.iter_mut().chain(others) {
            (pin.position, pin.direction, pin.length) = *placed
                .get(pin.number.as_str())
                .ok_or_else(|| invalid(format!("Missing placement for pin {}", pin.number)))?;
            pin.show_name = self.show_pin_names;
            pin.show_number = self.show_pin_numbers;
        }
        for pin in &drawn.pins {
            bounds.include(pin.position);
            bounds.include(pin.body_end());
        }

        // Put both fields beside vertical passives, out of the way of their connecting wires.
        let upright = |direction: f64| matches!(direction.round() as i64, 90 | 270);
        let vertical = !drawn.pins.is_empty() && drawn.pins.iter().all(|p| upright(p.direction));
        let center = bounds.center();
        for field in &mut drawn.fields {
            let above = match field.role {
                FieldRole::Reference => true,
                FieldRole::Value => false,
                _ => continue,
            };
            let gap = field.text.style.height / 2;
            field.text.position = if vertical {
                field.text.style.h_align = HAlign::Left;
                Point::new(
                    bounds.max.x + gap,
                    center.y + if above { gap } else { -gap },
                )
            } else {
                field.text.style.h_align = HAlign::Center;
                Point::new(
                    center.x,
                    if above {
                        bounds.max.y + gap
                    } else {
                        bounds.min.y - gap
                    },
                )
            };
        }
        Ok(())
    }
}
