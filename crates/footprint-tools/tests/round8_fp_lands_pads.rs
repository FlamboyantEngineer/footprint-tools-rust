//! Lands after the pin map: shapes, the pin 1 mark, numbers, holes, paste and vias.

use std::collections::BTreeMap;

use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::{Land, LandShape};
use footprint_tools::{Error, Generated, Pick, Settings, Spec, generate_with};

fn with(text: &str, settings: Settings) -> Result<Generated, Error> {
    generate_with(
        &Spec::from_toml(text)?,
        Pick::Nom,
        &BTreeMap::new(),
        &settings,
    )
}

fn make(text: &str) -> Generated {
    with(text, Settings::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

const CUSTOM: &str = "family = { type = 'custom' }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n";

fn land<'a>(g: &'a Generated, number: &str) -> &'a Land {
    (g.footprint.lands.iter())
        .find(|l| l.number == number)
        .unwrap()
}

fn dot(g: &Generated) -> ([f64; 2], f64) {
    let dots = g.footprint.draws.iter().find_map(|d| match d {
        Draw::Circle {
            layer: Layer::Silk,
            center,
            radius,
            ..
        } => Some((*center, *radius)),
        _ => None,
    });
    dots.unwrap()
}

/// The corner of the fabrication outline that is cut, as signs of X and Y.
fn cut_corner(g: &Generated) -> [f64; 2] {
    let outline = g.footprint.draws.iter().find_map(|d| match d {
        Draw::Polygon {
            layer: Layer::Fab,
            points,
            ..
        } => Some(points),
        _ => None,
    });
    let outline = outline.unwrap();
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a[0] - b[0]).abs() > 1e-6 && (a[1] - b[1]).abs() > 1e-6 {
            return [(a[0] + b[0]).signum(), (a[1] + b[1]).signum()];
        }
    }
    panic!("no cut corner in {outline:?}");
}

#[test]
fn a_circle_with_unequal_sides_is_an_oval() {
    let merged = make("jedec = 'BGA-64-5x5-0.5'\n[pins]\nmerge = [{ pins = ['A1', 'A2', 'A3'] }]");
    assert_eq!(land(&merged, "A1").shape, LandShape::Oval);
    assert_eq!(land(&merged, "B1").shape, LandShape::Circle);
    // An oval on the board too: a circle there is drawn at its larger side.
    let board = footprint_tools::ecad::to_board(&merged.footprint, vec![]);
    let pad = board.pads.iter().find(|p| p.number == "A1").unwrap();
    assert_eq!(pad.shape, ecad_model::board::PadShape::Oval);
    let round = make("jedec = 'MS-012-AA'\nfootprint = { shape = 'circle' }");
    assert!(
        round
            .footprint
            .lands
            .iter()
            .all(|l| l.shape == LandShape::Oval)
    );
    let one = make("jedec = 'MS-012-AA'\n[pins.overrides]\n2 = { shape = 'circle' }");
    assert_eq!(land(&one, "2").shape, LandShape::Oval);
    let drilled = |size: &str| {
        make(&format!(
            "{CUSTOM}[[pins.extra]]\nnumber = '1'\nsize = {size}\ndrill = 1.0"
        ))
    };
    assert_eq!(land(&drilled("[2, 3]"), "1").shape, LandShape::Oval);
    assert_eq!(land(&drilled("[2, 2]"), "1").shape, LandShape::Circle);
}

#[test]
fn the_pin_1_mark_follows_pad_1_whatever_the_order() {
    let pad = |number: &str, at: &str| {
        format!("[[pins.extra]]\nnumber = '{number}'\nat = {at}\nsize = [1, 1]\n")
    };
    let (one, two) = (pad("1", "[-2, 2]"), pad("2", "[2, -2]"));
    let first = make(&format!("{CUSTOM}{one}{two}"));
    let last = make(&format!("{CUSTOM}{two}{one}"));
    assert_eq!(dot(&first), dot(&last));
    assert_eq!(
        (cut_corner(&first), cut_corner(&last)),
        ([-1.0, 1.0], [-1.0, 1.0])
    );
    // A renumbered package.
    let numbers = |n: &str| make(&format!("jedec = 'MS-012-AA'\npins = {{ numbers = {n} }}"));
    let g = numbers("['8', '1', '2', '3', '4', '5', '6', '7']");
    assert!((dot(&g).0[1] - land(&g, "1").center[1]).abs() < 1e-9);
    assert_eq!(cut_corner(&g), [-1.0, 1.0]);
    let g = numbers("['5', '6', '7', '8', '1', '2', '3', '4']");
    assert!((dot(&g).0[1] - land(&g, "1").center[1]).abs() < 1e-9);
    assert_eq!(cut_corner(&g), [1.0, -1.0]);
    // Without a pad 1 the first one counts.
    let g = make(&format!(
        "{CUSTOM}{}{}",
        pad("K", "[2, 2]"),
        pad("A", "[-2, 2]")
    ));
    assert_eq!(cut_corner(&g), [1.0, 1.0]);
}

#[test]
fn a_bga_has_its_mark_at_the_top_left() {
    let full = make("jedec = 'BGA-64-5x5-0.5'");
    let part = make("jedec = 'BGA-64-5x5-0.5'\npins = { missing = ['A1:A4'] }");
    assert_eq!(dot(&full).0[0], dot(&part).0[0]);
    assert!(dot(&part).0[1] > 0.0);
    assert_eq!(cut_corner(&part), [-1.0, 1.0]);
}

#[test]
fn the_pin_1_dot_keeps_clear_of_other_copper_and_holes() {
    for more in [
        "[[pins.extra]]\nnumber = 'M'\nat = [-4.2, 1.905]\nsize = [1, 1]",
        "[footprint]\nholes = [{ at = [-4.2, 1.905], diameter = 1.0 }]",
    ] {
        let g = make(&format!("jedec = 'MS-012-AA'\n{more}"));
        let (at, r) = dot(&g);
        assert!(at[0] + r <= -4.7 || at[1] - r >= 2.405, "{at:?} {more}");
        assert!(at[0] < 0.0 && at[1] > 0.0);
    }
}
