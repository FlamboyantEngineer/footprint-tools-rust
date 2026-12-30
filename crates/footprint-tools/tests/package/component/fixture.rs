//! Synthetic package drawings and their meshes and carriers.

use ecad_model::geometry::{Coord, Point, Size};
use footprint_tools::Pick;
use footprint_tools::carrier::{Details, Feed, Holes, Reel, Row, Tape, Winding};
use footprint_tools::component::{
    Appearance, Component, Dimension, Drawing, Geometry, NamedMesh, Nm3, Selection, Shape,
    SourceMesh, Template, Visibility, build, meshes,
};
use footprint_tools::explicit::Contact;
use std::collections::HashMap;

/// How many solids each drawing gives.
pub const SOLIDS: [usize; 8] = [13, 5, 5, 25, 97, 18, 17, 17];

pub fn nominal() -> Selection {
    Selection::Pick(Pick::Nom)
}

pub fn custom(values: &[(&str, Coord)]) -> Selection {
    Selection::Custom(values.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect())
}

pub fn made(d: &Drawing) -> Geometry {
    build(d, &nominal()).unwrap_or_else(|e| panic!("{}: {e}", d.name))
}

pub fn shape(g: &Geometry, name: &str) -> Shape {
    let s = g.solids.iter().find(|s| s.name == name);
    s.unwrap_or_else(|| panic!("no solid {name}")).shape
}

/// Contacts from 1 counter-clockwise: down the left, along the bottom, up the right and back
/// along the top, `counts` on each, with sizes radial × tangential.
fn perimeter(counts: [i64; 4], radial: i64, pitch: i64, size: [i64; 2]) -> Vec<Contact> {
    let mut out: Vec<Contact> = Vec::new();
    for (side, count) in counts.into_iter().enumerate() {
        for i in 0..count {
            let along = (2 * i + 1 - count) * pitch / 2;
            let (x, y) = match side {
                0 => (-radial, -along),
                1 => (along, -radial),
                2 => (radial, along),
                _ => (-along, radial),
            };
            let size = if side % 2 == 0 {
                Size::new(size[0], size[1])
            } else {
                Size::new(size[1], size[0])
            };
            let id = (out.len() + 1).to_string();
            out.push(Contact::rect(id, Point::new(x, y), size, 20_000));
        }
    }
    out
}

/// Nominal values and tolerances of the dimensions, `lower` being the one that the height is
/// bound to.
fn drawing(
    name: &str,
    template: Template,
    contacts: Vec<Contact>,
    lower: &str,
    values: &[(&str, i64, i64)],
) -> Drawing {
    let mut d = Drawing::new(name, "A", template);
    d.first_contact.clone_from(&contacts[0].id);
    d.contacts = contacts;
    let nominal = |id: &str| values.iter().find(|v| v.0 == id).expect("a value").1;
    let span = nominal("height") - nominal(lower);
    for &(id, value, tolerance) in values {
        let made = if tolerance == 0 {
            Dimension::basic(id, value)
        } else {
            Dimension::bilateral(id, value, tolerance)
        };
        let mut dimension = made.expect("a known dimension");
        if id == "height" {
            dimension = dimension.minus(lower, span - 40_000, span + 40_000);
        }
        d.dimensions.push(dimension);
    }
    d
}

fn body(x: i64, y: i64, height: i64, pitch: i64) -> Vec<(&'static str, i64, i64)> {
    vec![
        ("body_width", x, 20_000),
        ("body_depth", y, 20_000),
        ("height", height, 40_000),
        ("pitch", pitch, 0),
        ("coplanarity", 0, 0),
    ]
}

fn gull(
    name: &str,
    size: [i64; 3],
    contacts: Vec<Contact>,
    pitch: i64,
    [standoff, gauge]: [i64; 2],
) -> Drawing {
    let mut v = body(size[0], size[1], size[2], pitch);
    let c = contacts[0].size;
    v.extend([
        ("contact_length", c.width, 20_000),
        ("contact_width", c.height, 20_000),
        ("standoff", standoff, 10_000),
        ("lead_thickness", gauge, 10_000),
    ]);
    drawing(name, Template::GullWing, contacts, "standoff", &v)
}

pub fn mini4() -> Drawing {
    let c = perimeter([2, 0, 2, 0], 1_300_000, 1_000_000, [400_000, 360_000]);
    let size = [2_000_000, 1_500_000, 850_000];
    gull("Mini-4", size, c, 1_000_000, [100_000, 60_000])
}

pub fn chip(name: &str) -> Drawing {
    let c = perimeter([1, 0, 1, 0], 750_000, 1_500_000, [400_000, 700_000]);
    let mut v = body(1_600_000, 800_000, 600_000, 1_500_000);
    v.extend([
        ("contact_length", 400_000, 20_000),
        ("contact_width", 700_000, 20_000),
        ("contact_thickness", 100_000, 10_000),
    ]);
    drawing(name, Template::WrappedChip, c, "contact_thickness", &v)
}

pub fn soic() -> Drawing {
    let c = perimeter([4, 0, 4, 0], 2_700_000, 1_270_000, [680_000, 400_000]);
    let size = [3_900_000, 4_900_000, 1_600_000];
    gull("SOIC-8", size, c, 1_270_000, [120_000, 120_000])
}

pub fn qfp() -> Drawing {
    let c = perimeter([8; 4], 4_300_000, 800_000, [700_000, 340_000]);
    let size = [7_000_000, 7_000_000, 1_400_000];
    gull("QFP-32", size, c, 800_000, [120_000, 120_000])
}

pub fn qfp100() -> Drawing {
    let c = perimeter([25; 4], 7_800_000, 500_000, [700_000, 220_000]);
    let size = [14_000_000, 14_000_000, 1_400_000];
    gull("QFP-100", size, c, 500_000, [120_000, 120_000])
}

/// Eight terminals and an exposed pad that is not square.
pub fn dfn() -> Drawing {
    let mut c = perimeter([4, 0, 4, 0], 1_300_000, 650_000, [400_000, 300_000]);
    c.push(Contact::rect(
        "9",
        Point::ZERO,
        Size::new(1_600_000, 2_400_000),
        20_000,
    ));
    let mut v = body(3_000_000, 3_000_000, 900_000, 650_000);
    v.retain(|(id, ..)| *id != "coplanarity");
    v.extend([
        ("contact_length", 400_000, 20_000),
        ("contact_width", 300_000, 20_000),
        ("contact_thickness", 100_000, 10_000),
        ("exposed_width", 1_600_000, 20_000),
        ("exposed_depth", 2_400_000, 20_000),
    ]);
    let mut d = drawing("DFN-8", Template::NoLead, c, "contact_thickness", &v);
    d.exposed_contact = Some("9".into());
    d
}

pub fn qfn() -> Drawing {
    let mut c = perimeter([4; 4], 1_800_000, 500_000, [450_000, 200_000]);
    let exposed = Size::new(2_000_000, 2_000_000);
    c.push(Contact::rect("17", Point::ZERO, exposed, 20_000));
    let mut v = body(4_000_000, 4_000_000, 900_000, 500_000);
    v.extend([
        ("contact_length", 450_000, 20_000),
        ("contact_width", 200_000, 20_000),
        ("contact_thickness", 100_000, 10_000),
        ("exposed_side", 2_000_000, 20_000),
    ]);
    let mut d = drawing("QFN-16", Template::NoLead, c, "contact_thickness", &v);
    d.exposed_contact = Some("17".into());
    d
}

pub fn bga() -> Drawing {
    let mut c = Vec::new();
    for (row, letter) in ["A", "B", "C", "D"].into_iter().enumerate() {
        for column in 0..4 {
            let at = Point::new(
                -1_200_000 + column * 800_000,
                1_200_000 - row as i64 * 800_000,
            );
            let id = format!("{letter}{}", column + 1);
            c.push(Contact::round(id, at, 400_000, 20_000));
        }
    }
    let mut v = body(4_000_000, 4_000_000, 1_200_000, 800_000);
    v.push(("ball_diameter", 400_000, 20_000));
    drawing("BGA-16", Template::BallGrid, c, "ball_diameter", &v)
}

pub fn header() -> Drawing {
    let c = (0..6)
        .map(|i| {
            let at = Point::new(
                -1_270_000 + i % 2 * 2_540_000,
                2_540_000 - i / 2 * 2_540_000,
            );
            Contact::rect((i + 1).to_string(), at, Size::new(500_000, 500_000), 20_000)
        })
        .collect();
    let mut v = body(5_080_000, 7_620_000, 8_500_000, 2_540_000);
    v.extend([
        ("housing_height", 2_500_000, 20_000),
        ("post_size", 500_000, 20_000),
        ("tail_length", 3_000_000, 100_000),
    ]);
    drawing("Header 2x3", Template::Header, c, "housing_height", &v)
}

pub fn all() -> [Drawing; 8] {
    [
        mini4(),
        chip("Passive"),
        chip("Polarized"),
        soic(),
        qfp(),
        qfn(),
        bga(),
        header(),
    ]
}

pub fn reel(diameter: i64, quantity: u32) -> Reel {
    Reel {
        flange: diameter * 1_000_000,
        hub: 60_000_000,
        quantity,
        leader: 400_000_000,
        trailer: 300_000_000,
        winding: Winding::Estimated,
        details: Details::Illustration,
    }
}

pub fn tape(cavity: Nm3) -> Tape {
    Tape {
        width: 8_000_000,
        gauge: 300_000,
        first_pocket: Point::new(2_000_000, 2_750_000),
        pocket_pitch: 4_000_000,
        cavity,
        cavity_tolerance: [50_000; 3],
        holes: Holes {
            row: Row::Upper,
            edge: 1_750_000,
            first: 0,
            pitch: 4_000_000,
            diameter: 1_500_000,
        },
        feed: Feed::PositiveX,
        film: None,
    }
}

/// Supply a generated model as if it came from a file.
pub fn drawn_parts(component: &Component) -> Vec<SourceMesh> {
    let view = meshes(component, &Appearance::default(), Visibility::default()).expect("visible");
    view.meshes
        .into_iter()
        .map(|m| SourceMesh {
            id: m.name,
            positions: m
                .mesh
                .positions
                .into_iter()
                .map(|p| p.map(f64::from))
                .collect(),
            indices: m.mesh.indices,
            ..SourceMesh::default()
        })
        .collect()
}

type EdgeCounts = HashMap<[[u32; 3]; 2], i32>;

/// Oriented edge counts across adjoining meshes, and six times the signed volume.
pub fn tally_meshes(meshes: &[&NamedMesh]) -> (EdgeCounts, f64) {
    let mut edges = EdgeCounts::new();
    let mut volume = 0.0;
    for m in meshes {
        for t in m.mesh.indices.chunks(3) {
            let p = [0, 1, 2].map(|k| m.mesh.positions[t[k] as usize]);
            let key = p.map(|p| p.map(|v| (v + 0.0).to_bits()));
            for k in 0..3 {
                let (a, b) = (key[k], key[(k + 1) % 3]);
                *edges.entry([a, b]).or_default() += 1;
                *edges.entry([b, a]).or_default() -= 1;
            }
            volume += crate::common::determinant(p.map(|p| p.map(f64::from)));
        }
    }
    (edges, volume)
}
