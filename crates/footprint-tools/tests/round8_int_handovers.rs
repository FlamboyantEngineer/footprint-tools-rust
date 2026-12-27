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
        Err(Error::Invalid(m) | Error::Field { message: m, .. }) => m,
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

/// FP-BODY-1.4
#[test]
fn a_colour_of_the_body_or_the_ink_that_does_not_read_is_refused() {
    let bad = [
        "[255, 0, 0]",
        "[-0.1, 0, 0]",
        "[0.1, 0.2, 0.3, 5.0]",
        "[nan, 0, 0]",
        "[0, 0]",
        "'reddish'",
        "''",
        "'#+f0000'",
        "'##ff0000'",
        "'#fff'",
    ];
    for color in bad {
        for field in ["body.color", "body.lead_color", "body.marking_color"] {
            let m = refused(&format!("jedec = 'SOT-23'\n{field} = {color}"), Pick::Nom);
            assert!(m.contains(field), "{field} = {color}: {m}");
        }
        let text = format!("jedec = 'SOT-23'\n[[markings]]\ntext = 'A'\ncolor = {color}");
        let m = refused(&text, Pick::Nom);
        assert!(m.contains("markings"), "{color}: {m}");
    }
    let g = make(
        "jedec = 'SOT-23'\nbody = { color = '#ff0000', lead_color = '00FF00', marking_color = [0, 0, 1] }\n\
         markings = [{ name = 'a', text = 'A' }, { name = 'b', text = 'B', color = [1, 1, 1, 0.5] }]",
    );
    let color = |name: &str| {
        g.model
            .solids
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .color
    };
    assert_eq!(color("body"), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(color("pin_1"), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(color("marking_a"), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(color("marking_b"), [1.0, 1.0, 1.0, 0.5]);
}

/// The outline of a pad's copper on the board, mm.
fn copper(p: &Pad) -> Vec<[f64; 2]> {
    let c = PadCopper {
        shape: p.shape.clone(),
        size: p.size,
        offset: Point::ZERO,
    };
    let placed = p.placed_polygons(&c, 0);
    assert_eq!(placed.len(), 1);
    (placed[0].outline.flatten(100.0).iter())
        .map(|q| [to_mm(q.x), to_mm(q.y)])
        .collect()
}

fn edges(p: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]))
}

fn inside(q: [f64; 2], p: &[[f64; 2]]) -> bool {
    let crossed = edges(p).filter(|(a, b)| {
        (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
    });
    crossed.count() % 2 == 1
}

/// Distance between two outlines, 0 when they meet.
fn gap(p: &[[f64; 2]], q: &[[f64; 2]]) -> f64 {
    if p.iter().any(|v| inside(*v, q)) || q.iter().any(|v| inside(*v, p)) {
        return 0.0;
    }
    let to_edge = |v: [f64; 2], (a, b): ([f64; 2], [f64; 2])| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(1e-18);
        let t = (((v[0] - a[0]) * d[0] + (v[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0);
        (v[0] - a[0] - t * d[0]).hypot(v[1] - a[1] - t * d[1])
    };
    let one = |p: &[[f64; 2]], q: &[[f64; 2]]| {
        (p.iter().flat_map(|v| edges(q).map(|e| to_edge(*v, e)))).fold(f64::MAX, f64::min)
    };
    one(p, q).min(one(q, p))
}

/// FP-PIN-2.2: one land over the lands it joins, as far from the others as they were.
#[test]
fn joined_balls_cover_their_lands_and_keep_the_distance_to_the_others() {
    let plain = ecad::to_board(&make("jedec = 'BGA-64-5x5-0.5'").footprint, vec![]);
    let ball = |n: &str| copper(plain.pads.iter().find(|p| p.number == n).unwrap());
    let usual = gap(&ball("C3"), &ball("C4"));
    assert!(usual > 0.2 && usual < 0.3, "{usual}");
    for (pins, shape) in [
        (&["C3", "C4", "C5"][..], Some(LandShape::Oval)),
        (&["C3", "D3"], Some(LandShape::Oval)),
        (&["C3", "C4", "D3", "D4"], None),
        (&["C3", "C4", "C5", "D3", "D4", "D5"], None),
        (
            &["C3", "C4", "C5", "D3", "D4", "D5", "E3", "E4", "E5"],
            None,
        ),
    ] {
        let list = pins.join("', '");
        let g = make(&format!(
            "jedec = 'BGA-64-5x5-0.5'\n[pins]\nmerge = [{{ pins = ['{list}'] }}]"
        ));
        let board = ecad::to_board(&g.footprint, vec![]);
        let joined = copper(board.pads.iter().find(|p| p.number == "C3").unwrap());
        if let Some(shape) = shape {
            let l = g.footprint.lands.iter().find(|l| l.number == "C3").unwrap();
            assert_eq!(l.shape, shape);
        }
        for p in &board.pads {
            if p.number != "C3" {
                let far = gap(&joined, &copper(p));
                assert!(far > usual - 1e-3, "{pins:?} to {}: {far}", p.number);
            }
        }
        for pin in pins {
            let land = ball(pin);
            let n = land.len() as f64;
            let c = [0, 1].map(|k| land.iter().map(|v| v[k]).sum::<f64>() / n);
            for v in &land {
                // A micrometre inside the ball's land.
                let r = [v[0] - c[0], v[1] - c[1]];
                let long = r[0].hypot(r[1]);
                let q = [0, 1].map(|k| v[k] - r[k] / long * 1e-3);
                assert!(inside(q, &joined), "{pins:?}: {pin} at {q:?}");
            }
        }
    }
}
