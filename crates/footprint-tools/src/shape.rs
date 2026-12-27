//! Lines and shapes that a spec or an edit draws, at any place, in symbols and in footprints.
//!
//! Coordinates are millimetres, X right and Y up.

use ecad_model::board::Graphic;
use ecad_model::geometry::{
    BBox, Contour, Coord, PathSegment, Point, Polygon, Shape, Stroke, signed_area, to_mm,
};
use ecad_model::layer::{Layer as BoardLayer, Side};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;
use crate::validate::shape::{
    self as check, MAX_COORD, MAX_POINTS, MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE, length,
    point,
};

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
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
        /// Radius of its corners, up to half the shorter side; 0 for square ones.
        #[serde(default, alias = "corner_radius", skip_serializing_if = "is_zero")]
        corner_radius: f64,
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
        #[serde(alias = "start_angle")]
        start_angle: f64,
        /// Signed degrees, positive counterclockwise.
        sweep: f64,
    },
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference; the lint fires on 64-bit targets only"
)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Primitive {
    /// Whether it encloses an area, which can be filled.
    pub fn is_closed(&self) -> bool {
        match self {
            Self::Polygon { .. } | Self::Rect { .. } | Self::Circle { .. } => true,
            Self::Line { .. } | Self::Polyline { .. } | Self::Arc { .. } => false,
        }
    }

    /// The shape for the viewers and the library writers. `remaining` is how many more points the
    /// drawing may have.
    pub(crate) fn shape(&self, remaining: &mut usize) -> Result<Shape, Error> {
        Ok(match self {
            Self::Line { start, end } => {
                let (start, end) = (point(*start)?, point(*end)?);
                if start == end {
                    return Err(invalid("A line needs two different endpoints"));
                }
                Shape::Line { start, end }
            }
            Self::Rect {
                start,
                end,
                corner_radius,
            } => {
                let mut bounds = BBox::EMPTY;
                bounds.include(point(*start)?);
                bounds.include(point(*end)?);
                let short = bounds.width().min(bounds.height());
                if short == 0 {
                    return Err(invalid("A rectangle needs opposite corners"));
                }
                Shape::Rect {
                    min: bounds.min,
                    max: bounds.max,
                    corner_radius: length("cornerRadius", *corner_radius, 0.0, to_mm(short) / 2.0)?,
                }
            }
            Self::Polyline { points } | Self::Polygon { points } => {
                let polygon = self.is_closed();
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
            Self::Circle { center, radius } => Shape::Circle {
                center: point(*center)?,
                radius: length("radius", *radius, MIN_SIZE, MAX_COORD)?,
            },
            Self::Arc {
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
        })
    }

    /// The drawing that gives `shape`, as a library reader has it. `None` for one that this cannot
    /// say: an ellipse, a curve, a polygon with holes or arcs.
    pub fn from_shape(shape: &Shape) -> Option<Self> {
        let at = |p: Point| [to_mm(p.x), to_mm(p.y)];
        let all = |points: &[Point]| points.iter().copied().map(at).collect::<Vec<_>>();
        let ring = |points: &[Point]| Self::Polygon {
            points: all(points),
        };
        Some(match shape {
            Shape::Line { start, end } => Self::Line {
                start: at(*start),
                end: at(*end),
            },
            Shape::Polyline { points } => match points.split_last() {
                Some((last, rest)) if rest.len() > 2 && rest.first() == Some(last) => ring(rest),
                _ => Self::Polyline {
                    points: all(points),
                },
            },
            Shape::Polygon(p) if p.holes.is_empty() => {
                let mut points = vec![p.outline.start];
                for s in &p.outline.segments {
                    let PathSegment::Line { to } = s else {
                        return None;
                    };
                    points.push(*to);
                }
                if points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                ring(&points)
            }
            Shape::Rect {
                min,
                max,
                corner_radius,
            } => Self::Rect {
                start: at(*min),
                end: at(*max),
                corner_radius: to_mm(*corner_radius),
            },
            Shape::Circle { center, radius } => Self::Circle {
                center: at(*center),
                radius: to_mm(*radius),
            },
            Shape::Arc {
                center,
                radius,
                sweep,
                ..
            } if sweep.abs() >= 360.0 => Self::Circle {
                center: at(*center),
                radius: to_mm(*radius),
            },
            Shape::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => Self::Arc {
                center: at(*center),
                radius: to_mm(*radius),
                start_angle: *start_angle,
                sweep: *sweep,
            },
            Shape::Polygon(_) | Shape::Ellipse { .. } | Shape::Bezier { .. } => return None,
        })
    }
}

/// A layer that a footprint draws on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawingLayer {
    /// Silkscreen on the side of the part.
    #[serde(alias = "silkscreen")]
    TopSilkscreen,
    /// Fabrication (assembly) drawing on the side of the part.
    #[serde(alias = "fabrication")]
    TopFabrication,
    /// Courtyard on the side of the part.
    #[serde(alias = "courtyard")]
    TopCourtyard,
    /// Openings of the solder mask on the side of the part.
    #[serde(alias = "solder_mask")]
    TopSolderMask,
    /// Openings of the stencil on the side of the part.
    #[serde(alias = "solder_paste")]
    TopSolderPaste,
    /// Silkscreen on the other side.
    BottomSilkscreen,
    /// Fabrication drawing on the other side.
    BottomFabrication,
    /// Courtyard on the other side.
    BottomCourtyard,
    /// Openings of the solder mask on the other side.
    BottomSolderMask,
    /// Openings of the stencil on the other side.
    BottomSolderPaste,
}

impl DrawingLayer {
    /// Every layer, those on the side of the part first.
    pub const ALL: [Self; 10] = [
        Self::TopSilkscreen,
        Self::TopFabrication,
        Self::TopCourtyard,
        Self::TopSolderMask,
        Self::TopSolderPaste,
        Self::BottomSilkscreen,
        Self::BottomFabrication,
        Self::BottomCourtyard,
        Self::BottomSolderMask,
        Self::BottomSolderPaste,
    ];

    /// The layer of a board.
    pub fn board_layer(self) -> BoardLayer {
        match self {
            Self::TopSilkscreen => BoardLayer::Silkscreen(Side::Top),
            Self::TopFabrication => BoardLayer::Fabrication(Side::Top),
            Self::TopCourtyard => BoardLayer::Courtyard(Side::Top),
            Self::TopSolderMask => BoardLayer::SolderMask(Side::Top),
            Self::TopSolderPaste => BoardLayer::SolderPaste(Side::Top),
            Self::BottomSilkscreen => BoardLayer::Silkscreen(Side::Bottom),
            Self::BottomFabrication => BoardLayer::Fabrication(Side::Bottom),
            Self::BottomCourtyard => BoardLayer::Courtyard(Side::Bottom),
            Self::BottomSolderMask => BoardLayer::SolderMask(Side::Bottom),
            Self::BottomSolderPaste => BoardLayer::SolderPaste(Side::Bottom),
        }
    }

    /// Line width where a drawing gives none.
    fn usual_width(self) -> f64 {
        match self {
            Self::TopSilkscreen | Self::BottomSilkscreen => 0.12,
            Self::TopCourtyard | Self::BottomCourtyard => 0.05,
            Self::TopFabrication
            | Self::BottomFabrication
            | Self::TopSolderMask
            | Self::BottomSolderMask
            | Self::TopSolderPaste
            | Self::BottomSolderPaste => 0.1,
        }
    }
}

/// A line or shape of a footprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FootprintDrawing {
    /// Where it is drawn.
    pub layer: DrawingLayer,
    /// Geometry from the footprint's origin.
    #[serde(flatten)]
    pub shape: Primitive,
    /// Line width; the usual one of the layer when absent, and none around a filled shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Fill the inside of a polygon, rectangle or circle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub filled: bool,
}

/// The graphics of `drawings`; `name` is where they stand, for an error.
pub(crate) fn graphics(drawings: &[FootprintDrawing], name: &str) -> Result<Vec<Graphic>, Error> {
    if drawings.len() > MAX_SHAPES {
        return Err(invalid(format!("{name}: at most {MAX_SHAPES} drawings")));
    }
    let mut remaining = MAX_VERTICES;
    let one = |(i, d): (usize, &FootprintDrawing)| {
        d.graphic(&mut remaining).map_err(|e| {
            let why = match e {
                Error::Invalid(why) => why,
                other => other.to_string(),
            };
            invalid(format!("{name}[{i}]: {why}"))
        })
    };
    drawings.iter().enumerate().map(one).collect()
}

impl FootprintDrawing {
    fn graphic(&self, remaining: &mut usize) -> Result<Graphic, Error> {
        if self.filled && !self.shape.is_closed() {
            return Err(invalid("Fill only a polygon, rectangle or circle"));
        }
        let usual = if self.filled {
            0.0
        } else {
            self.layer.usual_width()
        };
        let least = if self.filled { 0.0 } else { MIN_SIZE };
        let width = length("width", self.width.unwrap_or(usual), least, MAX_WIDTH)?;
        Ok(Graphic {
            id: None,
            layer: self.layer.board_layer(),
            shape: self.shape.shape(remaining)?,
            stroke: Stroke {
                width,
                ..Stroke::default()
            },
            filled: self.filled,
            component: Some(0),
            net: None,
            clear: false,
            keepout: None,
        })
    }
}

/// The box around graphics with their lines.
pub(crate) fn bounds<'a>(graphics: impl IntoIterator<Item = &'a Graphic>) -> BBox {
    let mut all = BBox::EMPTY;
    for g in graphics {
        let b = g.shape.bbox();
        let half: Coord = g.stroke.width.max(0) / 2;
        all.include_circle(b.min, half);
        all.include_circle(b.max, half);
    }
    all
}

/// JSON Schemas of the shapes, each with the properties `more` gives for its kind and whether it is
/// closed.
pub(crate) fn schemas(more: impl Fn(bool) -> Vec<(&'static str, Value, bool)>) -> Value {
    let coord = json!({"type":"number","minimum":-MAX_COORD,"maximum":MAX_COORD});
    let point = json!({"type":"array","items":coord,"minItems":2,"maxItems":2});
    let points =
        |min: usize| json!({"type":"array","items":point,"minItems":min,"maxItems":MAX_POINTS});
    let radius = json!({"type":"number","minimum":MIN_SIZE,"maximum":MAX_COORD});
    let shape = |kind: &str, mut props: Value, required: &[&str]| {
        props["kind"] = json!({"const":kind});
        let mut required: Vec<&str> = ["kind"].iter().chain(required).copied().collect();
        for (name, of, needed) in more(matches!(kind, "polygon" | "rect" | "circle")) {
            props[name] = of;
            if needed {
                required.push(name);
            }
        }
        json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
    };
    json!({"anyOf":[
        shape("line", json!({"start":point,"end":point}), &["start","end"]),
        shape("polyline", json!({"points":points(2)}), &["points"]),
        shape("polygon", json!({"points":points(3)}), &["points"]),
        shape("rect", json!({"start":point,"end":point,
            "cornerRadius":{"type":"number","minimum":0,"maximum":MAX_COORD,"description":"Rounds the corners, up to half the shorter side. Default 0."}
        }), &["start","end"]),
        shape("circle", json!({"center":point,"radius":radius}), &["center","radius"]),
        shape("arc", json!({"center":point,"radius":radius,
            "startAngle":{"type":"number","minimum":-360,"maximum":360,"description":"Degrees counterclockwise from the positive X axis."},
            "sweep":{"type":"number","exclusiveMinimum":-360,"exclusiveMaximum":360,"description":"Nonzero angle in degrees, positive counterclockwise."}
        }), &["center","radius","startAngle","sweep"])
    ]})
}

/// JSON Schema of a list of [`FootprintDrawing`].
pub fn drawings_schema() -> Value {
    let layers = json!({"type":"string","enum":DrawingLayer::ALL,
        "description":"Where it is drawn. A shape on solder_mask or solder_paste is an opening."});
    let items = schemas(|closed| {
        let mut own = vec![
            ("layer", layers.clone(), true),
            (
                "width",
                json!({"type":"number","minimum":if closed { 0.0 } else { MIN_SIZE },"maximum":MAX_WIDTH,
                    "description":"Line width in mm. Default 0.12 on silkscreen, 0.05 on courtyard, else 0.1, and 0 around a filled shape."}),
                false,
            ),
        ];
        if closed {
            own.push((
                "filled",
                json!({"type":"boolean","description":"Fill the inside. Default false."}),
                false,
            ));
        }
        own
    });
    json!({"type":"array","maxItems":MAX_SHAPES,"items":items,
        "description":format!("Lines and shapes at any place, open, closed or filled, in mm from the footprint's origin, X right, Y up. At most {MAX_VERTICES} points across all polylines and polygons.")})
}
