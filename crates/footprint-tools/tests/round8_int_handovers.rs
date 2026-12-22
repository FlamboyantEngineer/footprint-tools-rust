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

/// FP-BODY-3.1
#[test]
fn the_3d_mark_is_in_the_corner_of_pad_1() {
    let numbered = |n: &str| {
        make(&format!(
            "jedec = 'MS-012-AA'\nbody = {{ pin1_chamfer = 0.4 }}\npins = {{ numbers = {n} }}"
        ))
    };
    let usual = make("jedec = 'MS-012-AA'\nbody = { pin1_chamfer = 0.4 }");
    let [x, y] = middle(&usual, "pin1_mark");
    assert!(x < 0.0 && y > 0.0, "{x} {y}");
    assert_eq!(cut_corner(&usual), [-1.0, 1.0]);
    for (n, side) in [
        ("['5', '6', '7', '8', '1', '2', '3', '4']", [1.0, -1.0]),
        ("['8', '7', '6', '5', '4', '3', '2', '1']", [1.0, 1.0]),
        ("['4', '3', '2', '1', '8', '7', '6', '5']", [-1.0, -1.0]),
    ] {
        let g = numbered(n);
        let mark = middle(&g, "pin1_mark");
        assert!((mark[0] - side[0] * x.abs()).abs() < 1e-9, "{n}: {mark:?}");
        assert!((mark[1] - side[1] * y.abs()).abs() < 1e-9, "{n}: {mark:?}");
        assert_eq!(cut_corner(&g), side, "{n}");
        let body = g.model.solids.iter().find(|s| s.name == "body").unwrap();
        let same = usual
            .model
            .solids
            .iter()
            .find(|s| s.name == "body")
            .unwrap();
        assert!(body.is_closed());
        assert!((body.volume() - same.volume()).abs() < 1e-9, "{n}");
    }
    // A place of its own stays, and a BGA's corner is the top left one without A1 too.
    let own = make(
        "jedec = 'MS-012-AA'\npin1 = { kind = 'dot', at = [-1, 1] }\n\
         pins = { numbers = ['5', '6', '7', '8', '1', '2', '3', '4'] }",
    );
    let at = middle(&own, "pin1_mark");
    assert!((at[0] + 1.0).abs() < 1e-9 && (at[1] - 1.0).abs() < 1e-9);
    let ball = make("jedec = 'BGA-64-5x5-0.5'\npins = { missing = ['A1:A4'] }");
    let at = middle(&ball, "pin1_mark");
    assert!(at[0] < 0.0 && at[1] > 0.0, "{at:?}");
}

/// FP-SPEC-1.1
#[test]
fn a_byte_order_mark_is_no_part_of_a_spec() {
    let json = Spec::from_json("\u{feff}{\"jedec\": \"0603\"}").expect("JSON");
    assert_eq!(json, Spec::from_json("{\"jedec\": \"0603\"}").unwrap());
    assert_eq!(
        json,
        Spec::from_toml("\u{feff}jedec = '0603'").expect("TOML")
    );
    // One mark, and only in front.
    for text in [
        "\u{feff}\u{feff}{\"jedec\": \"0603\"}",
        "{\u{feff}\"jedec\": \"0603\"}",
    ] {
        assert!(matches!(Spec::from_json(text), Err(Error::Parse(_))));
    }
}

