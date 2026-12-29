//! Lines and shapes that a spec or an edit draws on a footprint, at any place.
//!
//! Coordinates are millimetres, X right and Y up. The shapes are those of the drawings of symbols.

use ecad_model::board::Graphic;
use ecad_model::geometry::{BBox, Coord, Stroke};
use ecad_model::layer::{Layer as BoardLayer, Side};
pub use schematic_tools::shape::Primitive;
use schematic_tools::shape::{MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE, length, schemas};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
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
    #[serde(default, skip_serializing_if = "crate::spec::is_default")]
    pub filled: bool,
}

/// The graphics of `drawings`; `name` is where they stand, for an error.
pub(crate) fn graphics(drawings: &[FootprintDrawing], name: &str) -> Result<Vec<Graphic>, Error> {
    if drawings.len() > MAX_SHAPES {
        return Err(Error::field(
            name,
            format!("{name}: at most {MAX_SHAPES} drawings"),
        ));
    }
    let mut remaining = MAX_VERTICES;
    let one = |(i, d): (usize, &FootprintDrawing)| {
        d.graphic(&mut remaining).map_err(|e| {
            let why = match e {
                Error::Invalid(why) => why,
                other => other.to_string(),
            };
            let at = format!("{name}[{i}]");
            Error::field(&at, format!("{at}: {why}"))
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
