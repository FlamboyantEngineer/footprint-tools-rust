//! What crosses the areas of round 8: leads that do not leave the body, the 3D mark of pin 1, what
//! a file may start with, colours of the body, and the copper of joined balls.

use std::collections::BTreeMap;

use ecad_model::board::{Pad, PadCopper};
use ecad_model::geometry::{Point, to_mm};
use footprint_tools::package::LandShape;
use footprint_tools::{Error, Generated, Pick, Spec, ecad, generate};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

fn try_make(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

fn make(text: &str) -> Generated {
    try_make(text, Pick::Nom).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn refused(text: &str, pick: Pick) -> String {
    match try_make(text, pick) {
        Err(Error::Invalid(m)) => m,
        Err(e) => panic!("{text}: {e}"),
        Ok(g) => panic!("{text}: made {} solids", g.model.solids.len()),
    }
}

/// FP-BODY-2.1
#[test]
fn a_body_wider_than_its_leads_is_refused() {
    for pick in PICKS {
        for (text, span, body) in [
            ("jedec = 'SOT-23'\ndims = { E = 1.6, E1 = 2.8 }", "E", "E1"),
            ("jedec = 'SOT-23'\ndims = { E = 2.8, E1 = 2.8 }", "E", "E1"),
            (
                "family = { type = 'gull_wing_quad', pins_x = 4, pins_y = 4 }\n\
                 dims = { e = 0.5, b = 0.2, L = 0.5, E = 4.6, D = 3.4, E1 = 3.6, D1 = 3.5, A = 1.0, c = 0.12 }",
                "D",
                "D1",
            ),
        ] {
            let m = refused(text, pick);
            let named = m.contains(&format!("{span} is")) && m.contains(&format!("{body} is"));
            assert!(named, "{text}: {m}");
        }
    }
}

/// The middle of the solid `name`, seen from the top.
fn middle(g: &Generated, name: &str) -> [f64; 2] {
    let s = g.model.solids.iter().find(|s| s.name == name);
    let (lo, hi) = s.unwrap_or_else(|| panic!("no {name}")).bounds();
    [0, 1].map(|k| f64::midpoint(lo[k], hi[k]))
}

/// The quarter that the one cut corner of the body's widest section is in.
fn cut_corner(g: &Generated) -> [f64; 2] {
    let body = g.model.solids.iter().find(|s| s.name == "body").unwrap();
    let (_, hi) = body.bounds();
    let at = |x: f64, y: f64| {
        (body.vertices.iter()).any(|v| (v[0] - x).abs() < 1e-9 && (v[1] - y).abs() < 1e-9)
    };
    let sides = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
    let cut: Vec<_> = (sides.iter())
        .filter(|s| !at(s[0] * hi[0], s[1] * hi[1]))
        .collect();
    assert_eq!(cut.len(), 1, "{cut:?}");
    *cut[0]
}

