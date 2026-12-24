//! Schematic symbols with a pin list and optional free drawing.
//!
//! [`SymbolSpec::build`] uses the same electrical pin types, fields, stacked pins and simulation
//! models for both layouts. [`Drawing`] replaces the rectangular body and places the wire ends
//! explicitly. Coordinates are local millimetres, with X right and Y up.

mod schema;

pub use schema::{drawing_schema, schema};

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

use ecad_model::geometry::{
    BBox, Contour, Fill, HAlign, Point, Polygon, Shape, Stroke, signed_area,
};
use ecad_model::schematic::{FieldRole, SchGraphic, SchSymbol};
use schematic_tools::symbol;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::validate::symbol::{
    self as check, MAX_COORD, MAX_PINS, MAX_POINTS, MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE,
    length, point,
};

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// A pin list with either the automatic layout or a single drawn unit.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolSpec {
    /// Symbol identity, electrical pins, properties and simulation model.
    #[serde(flatten)]
    pub spec: symbol::SymbolSpec,
    /// The explicit layout. Leave it out for a rectangular symbol with automatic or named sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Drawing>,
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
        }
        // Keep pin validation, electrical types, stacked pins, fields and simulation in one place.
        let mut built = symbol::build(&self.spec).map_err(|e| invalid(e.to_string()))?;
        if let Some(drawing) = &self.drawing {
            drawing.apply(&self.spec, &mut built.symbol)?;
        }
        Ok(built)
    }
}

/// Artwork and pin placements for a single unit.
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

/// A path or shape in millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Primitive {
    /// A straight segment.
    Line {
        /// First endpoint.
        start: [f64; 2],
        /// Second endpoint.
        end: [f64; 2],
    },
    /// A series of connected segments, such as a zigzag resistor.
    Polyline {
        /// Vertices in order.
        points: Vec<[f64; 2]>,
    },
    /// A closed outline, such as a diode triangle or an arrowhead.
    Polygon {
        /// Vertices in order. The last point connects back to the first.
        points: Vec<[f64; 2]>,
    },
    /// An axis-aligned rectangle.
    Rect {
        /// One corner.
        start: [f64; 2],
        /// Opposite corner.
        end: [f64; 2],
    },
    /// A full circle.
    Circle {
        /// Centre of the circle.
        center: [f64; 2],
        /// Radius in millimetres.
        radius: f64,
    },
    /// Part of a circle.
    Arc {
        /// Centre of the circle.
        center: [f64; 2],
        /// Radius in millimetres.
        radius: f64,
        /// Degrees counterclockwise from positive X.
        start_angle: f64,
        /// Signed degrees, positive counterclockwise.
        sweep: f64,
    },
}

impl Graphic {
    fn draw(&self, remaining: &mut usize) -> Result<SchGraphic, Error> {
        let shape = match &self.shape {
            Primitive::Line { start, end } => {
                let (start, end) = (point(*start)?, point(*end)?);
                if start == end {
                    return Err(invalid("A line needs two different endpoints"));
                }
                Shape::Line { start, end }
            }
            Primitive::Rect { start, end } => {
                let mut bounds = BBox::EMPTY;
                bounds.include(point(*start)?);
                bounds.include(point(*end)?);
                if bounds.width() == 0 || bounds.height() == 0 {
                    return Err(invalid("A rectangle needs opposite corners"));
                }
                Shape::Rect {
                    min: bounds.min,
                    max: bounds.max,
                    corner_radius: 0,
                }
            }
            Primitive::Polyline { points } | Primitive::Polygon { points } => {
                let polygon = matches!(self.shape, Primitive::Polygon { .. });
                check::points(polygon, points.len(), remaining)?;
                let points = points
                    .iter()
                    .copied()
                    .map(point)
                    .collect::<Result<Vec<_>, Error>>()?;
                if points.windows(2).any(|pair| pair[0] == pair[1]) {
                    return Err(invalid("Consecutive points must differ"));
                }
                if polygon {
                    if signed_area(&points) == 0.0 {
                        return Err(invalid("A polygon needs a nonzero area"));
                    }
                    Shape::Polygon(Polygon::simple(Contour::from_points(&points)))
                } else {
                    Shape::Polyline { points }
                }
            }
            Primitive::Circle { center, radius } => Shape::Circle {
                center: point(*center)?,
                radius: length("radius", *radius, MIN_SIZE, MAX_COORD)?,
            },
            Primitive::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                check::angles(*start_angle, *sweep)?;
                Shape::Arc {
                    center: point(*center)?,
                    radius: length("radius", *radius, MIN_SIZE, MAX_COORD)?,
                    start_angle: *start_angle,
                    sweep: *sweep,
                }
            }
        };
        let fill = match self.fill {
            Paint::None => Fill::None,
            _ if matches!(
                shape,
                Shape::Line { .. } | Shape::Polyline { .. } | Shape::Arc { .. }
            ) =>
            {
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

impl Drawing {
    fn apply(&self, spec: &symbol::SymbolSpec, drawn: &mut SchSymbol) -> Result<(), Error> {
        let mut remaining = MAX_VERTICES;
        let mut bounds = BBox::EMPTY;
        drawn.graphics.clear();
        for (i, graphic) in self.shapes.iter().enumerate() {
            let g = graphic
                .draw(&mut remaining)
                .map_err(|e| invalid(format!("drawing.shapes[{i}]: {e}")))?;
            let b = g.shape.bbox();
            bounds.include_circle(b.min, g.stroke.width / 2);
            bounds.include_circle(b.max, g.stroke.width / 2);
            drawn.graphics.push(g);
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
            if !occupied.insert(at) {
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
        for pin in &mut drawn.pins {
            (pin.position, pin.direction, pin.length) = *placed
                .get(pin.number.as_str())
                .ok_or_else(|| invalid(format!("Missing placement for pin {}", pin.number)))?;
            pin.show_name = self.show_pin_names;
            pin.show_number = self.show_pin_numbers;
            bounds.include(pin.position);
            bounds.include(pin.body_end());
        }

        // Put both fields beside vertical passives, out of the way of their connecting wires.
        let vertical = !self.pins.is_empty()
            && self
                .pins
                .iter()
                .all(|p| matches!(p.direction, Direction::Up | Direction::Down));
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
