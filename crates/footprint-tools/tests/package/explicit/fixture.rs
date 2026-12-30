//! Reads the reference drawings and boards of `footprint-parity.json` (synthetic, CC0-1.0) and
//! projects a drawing onto the library's input. The boards were captured from an independent
//! generator: never write them from this library's output.

use ecad_model::Board;
use ecad_model::board::{Component, Drill, Hole, Pad, PadShape};
use ecad_model::geometry::{Contour, Coord, Point, Point3, Polygon, Size, mm};
use ecad_model::layer::{Layer, LayerSpan, Side};
use footprint_tools::explicit::{
    Artwork, Contact, Envelope, Land, Minima, ModelFrame, Mounting, Paste, Placement, Revision,
    Spec, Window,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Vector {
    pub case: String,
    drawing: Drawing,
    pub populated: Board,
    pub dnp: Board,
}

#[derive(Deserialize)]
struct Drawing {
    family: String,
    name: String,
    body_nm: Size,
    height_nm: Coord,
    terminals: Vec<Terminal>,
    pin_one: String,
    symbol: Symbol,
    land: Recommendation,
}

#[derive(Deserialize)]
struct Symbol {
    reference: String,
}

#[derive(Deserialize)]
struct Terminal {
    pin: Pin,
    size_nm: Size,
    tolerance_nm: Coord,
}

#[derive(Deserialize)]
struct Pin {
    number: String,
    position_nm: Point,
}

#[derive(Deserialize)]
struct Recommendation {
    schema_version: u16,
    policy_revision: String,
    origin_nm: Point,
    side: Side,
    rotation_deg: u16,
    centroid_nm: Point,
    model_offset_nm: Point3,
    model_rotation_deg: [i16; 3],
    clearance_nm: Coord,
    mask_web_nm: Coord,
    paste_web_nm: Coord,
    annular_ring_nm: Coord,
    courtyard_margin_nm: Coord,
    lands: Vec<FixtureLand>,
    mounting_holes: Vec<Hole>,
    keepouts: Vec<Polygon>,
}

#[derive(Deserialize)]
struct FixtureLand {
    number: String,
    position_nm: Point,
    rotation_deg: u16,
    size_nm: Size,
    shape: PadShape,
    drill: Option<Drill>,
    mask: [bool; 2],
    mask_margin_nm: Coord,
    paste: FixturePaste,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum FixturePaste {
    None,
    Inset { edge_nm: Coord },
    Windows { windows: Vec<FixtureWindow> },
}

#[derive(Deserialize)]
struct FixtureWindow {
    offset_nm: Point,
    size_nm: Size,
    shape: PadShape,
}

impl Vector {
    /// The drawing as library input. Its family only tells mounting, contact outline and
    /// polarity.
    pub fn spec(&self) -> Spec {
        let d = &self.drawing;
        let r = &d.land;
        let family = d.family.as_str();
        Spec {
            revision: Revision {
                schema: r.schema_version,
                label: r.policy_revision.clone(),
            },
            name: d.name.clone(),
            designator: d.symbol.reference.clone(),
            body: d.body_nm,
            height: d.height_nm,
            mounting: if family == "header" {
                Mounting::Through
            } else {
                Mounting::Surface
            },
            contacts: d
                .terminals
                .iter()
                .map(|t| Contact {
                    id: t.pin.number.clone(),
                    center: t.pin.position_nm,
                    size: t.size_nm,
                    envelope: if family == "bga" {
                        Envelope::Circle
                    } else {
                        Envelope::Rect
                    },
                    tolerance: t.tolerance_nm,
                })
                .collect(),
            first_contact: d.pin_one.clone(),
            lands: r.lands.iter().map(land).collect(),
            holes: r.mounting_holes.clone(),
            keepouts: r.keepouts.clone(),
            minima: Minima {
                copper_clearance: r.clearance_nm,
                mask_web: r.mask_web_nm,
                paste_web: r.paste_web_nm,
                annular_ring: r.annular_ring_nm,
            },
            artwork: Artwork {
                first_contact_mark: family != "passive",
                courtyard_margin: r.courtyard_margin_nm,
            },
            placement: Placement {
                origin: r.origin_nm,
                side: r.side,
                rotation: r.rotation_deg,
            },
            pickup: r.centroid_nm,
            model: ModelFrame {
                offset: r.model_offset_nm,
                rotation: r.model_rotation_deg,
            },
        }
    }
}

fn land(l: &FixtureLand) -> Land {
    Land {
        contact: l.number.clone(),
        center: l.position_nm,
        rotation: l.rotation_deg,
        size: l.size_nm,
        shape: l.shape.clone(),
        drill: l.drill,
        mask: l.mask,
        mask_margin: l.mask_margin_nm,
        paste: match &l.paste {
            FixturePaste::None => Paste::None,
            FixturePaste::Inset { edge_nm } => Paste::Inset(*edge_nm),
            FixturePaste::Windows { windows } => Paste::Windows(
                windows
                    .iter()
                    .map(|w| Window {
                        offset: w.offset_nm,
                        size: w.size_nm,
                        shape: w.shape.clone(),
                    })
                    .collect(),
            ),
        },
    }
}

pub fn vectors() -> &'static [Vector] {
    static CASES: std::sync::LazyLock<Vec<Vector>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("footprint-parity.json")).expect("the reference boards")
    });
    &CASES
}

/// The input of one case.
pub fn spec(case: &str) -> Spec {
    vectors()
        .iter()
        .find(|v| v.case == case)
        .expect("a reference case")
        .spec()
}

/// A rectangular pad of the first component, sizes in millimetres.
pub fn pad(number: &str, at: [f64; 2], size: [f64; 2]) -> Pad {
    Pad {
        component: Some(0),
        number: number.into(),
        position: Point::from_mm(at[0], at[1]),
        shape: PadShape::Rect,
        size: Size::new(mm(size[0]), mm(size[1])),
        copper: Some(LayerSpan::on(Layer::TOP_COPPER)),
        mask: [true, false],
        paste: [true, false],
        ..Pad::default()
    }
}

/// The board of a library footprint with these pads.
pub fn board(pads: Vec<Pad>) -> Board {
    Board {
        copper_layer_count: 2,
        pads,
        components: vec![Component {
            footprint: "X".into(),
            ..Component::default()
        }],
        ..Board::default()
    }
}

/// Three lands whose copper extends beyond the anchor pads.
pub fn lopsided() -> Board {
    let custom = |number: &str, at: [f64; 2], from: f64, to: f64| Pad {
        shape: PadShape::Custom {
            polygons: vec![Polygon::simple(Contour::rect(
                Point::from_mm(from, -0.25),
                Point::from_mm(to, 0.25),
            ))],
        },
        ..pad(number, at, [0.5, 0.5])
    };
    board(vec![
        custom("1", [1.0, 0.0], -0.25, 3.0),
        custom("2", [-1.0, 0.0], -3.0, 0.25),
        custom("3", [1.0, 2.0], -0.25, 3.0),
    ])
}
