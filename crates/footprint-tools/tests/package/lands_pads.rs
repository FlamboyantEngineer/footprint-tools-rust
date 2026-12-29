//! Lands after the pin map: shapes, the pin 1 mark, numbers, holes, paste and vias.

use crate::common::{make, refused, try_make};
use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::{Land, LandShape};
use footprint_tools::{Error, Generated};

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

#[test]
fn a_blank_number_is_the_default_one() {
    for blank in ["''", "'  '"] {
        let g = make(&format!(
            "jedec = 'MS-012-AA'\n[pins]\nmerge = [{{ pins = ['1', '2'], number = {blank} }}]"
        ));
        assert_eq!(g.footprint.lands[0].number, "1");
        let g = make(&format!(
            "jedec = 'QFN-16-3x3-0.5'\n[pins.exposed]\nnumber = {blank}"
        ));
        assert_eq!(g.footprint.lands.last().unwrap().number, "17");
        let g = make(&format!(
            "family = {{ type = 'custom' }}\ndims = {{ A = 1.0, D = 5.0, E = 5.0, D2 = 2.0, E2 = 2.0 }}\n\
             pins = {{ exposed = {{ number = {blank} }}, extra = [{{ number = '4', at = [-2, 0], size = [1, 1] }}] }}"
        ));
        assert_eq!(g.footprint.lands.last().unwrap().number, "5");
        let m = refused(&format!(
            "jedec = 'MS-012-AA'\n[pins]\nrename = {{ 3 = {blank} }}"
        ));
        assert!(m.contains("pins.rename") && m.contains("\"3\""), "{m}");
    }
}

#[test]
fn a_plated_hole_leaves_a_ring() {
    let pad = |more: &str| format!("{CUSTOM}[[pins.extra]]\nnumber = '7'\n{more}");
    for more in [
        "size = [1, 1]\ndrill = 1.0",
        "size = [1, 1]\ndrill = 2.0",
        "size = [3, 1]\ndrill = 1.0\nshape = 'rect'",
        "boxes = [[0, 0, 1, 1], [0, 0, 3, 0.5]]\ndrill = 1.0",
    ] {
        let m = refused(&pad(more));
        assert!(m.contains("pad 7") && m.contains("ring"), "{m}");
    }
    // The copper counts, not the mask opening.
    make(&pad("size = [1, 1]\ndrill = 1.0\nmask_defined = 0.1"));
    make(&pad(
        "boxes = [[0, 0, 1, 1], [0, 0, 3, 0.5]]\ndrill = 1.0\nmask_defined = 0.1",
    ));
}

#[test]
fn a_terminal_ends_outside_its_setback() {
    let bar = |t: &str| {
        format!(
            "{CUSTOM}[[pins.extra]]\nnumber = '1'\nat = [-2, 0]\nsize = [1, 1]\n\
             terminals = [{{ edge = 'left', at = 0.0, width = 0.3, {t} }}]"
        )
    };
    for t in [
        "length = 0.4, setback = 0.4",
        "length = 0.4, setback = 0.5",
        "length = [0.3, 0.5], setback = 0.3",
        "length = 0.4, setback = -0.1",
    ] {
        assert!(refused(&bar(t)).contains("setback"), "{t}");
    }
    make(&bar("length = 0.4, setback = 0.39"));
}

#[test]
fn an_endless_row_name_is_no_position() {
    let name = "A".repeat(24);
    let m = refused(&format!(
        "jedec = 'BGA-64-5x5-0.5'\n[pins]\nmissing = ['{name}1:B2']"
    ));
    assert!(m.contains("pins.missing"), "{m}");
    assert_eq!(footprint_tools::spec::bga_row_index("AA"), Some(20));
    assert_eq!(footprint_tools::spec::bga_row_index(&name), None);
}

/// Edges of a closed outline that cross each other.
fn crossings(p: &[[f64; 2]]) -> usize {
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let edge = |i: usize| (p[i], p[(i + 1) % p.len()]);
    let mut n = 0;
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            let ((a, b), (c, d)) = (edge(i), edge(j));
            n += usize::from(
                turn(a, b, c) * turn(a, b, d) < -1e-15 && turn(c, d, a) * turn(c, d, b) < -1e-15,
            );
        }
    }
    n
}

fn area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    let twice: f64 = (0..n)
        .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
        .sum();
    twice / 2.0
}

#[test]
fn copper_under_the_mask_closes_a_narrow_slit() {
    let comb = |m: &str| {
        make(&format!(
            "{CUSTOM}[[pins.extra]]\nnumber = '1'\nmask_defined = {m}\nradius = 0.0\n\
             boxes = [[-1, -1, 1, -0.5], [-1, -1, -0.1, 1], [0.1, -1, 1, 1]]"
        ))
    };
    let shape = |s: &LandShape| match s {
        LandShape::Polygon(p) => p.clone(),
        other => panic!("{other:?}"),
    };
    let opening = 4.0 - 0.2 * 1.5;
    for (m, copper) in [("0.15", 2.3 * 2.3), ("0.1", 2.2 * 2.2)] {
        let g = comb(m);
        let l = land(&g, "1");
        let p = shape(&l.shape);
        assert_eq!(crossings(&p), 0, "{m}: {p:?}");
        assert!((area(&p) - copper).abs() < 1e-6, "{m}: {}", area(&p));
        // The mask and the paste keep the slit.
        let mask = l.mask.as_ref().unwrap();
        assert!((area(&shape(&mask.shape)) - opening).abs() < 1e-6);
        let paste = &l.paste.as_ref().unwrap()[0];
        assert!((area(&shape(&paste.shape)) - opening).abs() < 1e-6);
        assert_eq!((l.mask_margin, l.paste_margin), (None, 0.0));
    }
    // A slit that stays open is an even margin as before.
    let g = comb("0.05");
    let l = land(&g, "1");
    assert_eq!(l.mask_margin, Some(-0.05));
    assert!((area(&shape(&l.shape)) - (2.1 * 2.1 - 0.1 * 1.5)).abs() < 1e-6);
    let m = refused(&format!(
        "{CUSTOM}[[pins.extra]]\nnumber = '1'\nmask_defined = 0.15\n\
         boxes = [[-1, -1, 1, -0.5], [-1, -1, -0.5, 1], [0.5, -1, 1, 1], [-1, 0.5, -0.1, 1], [0.1, 0.5, 1, 1]]"
    ));
    assert!(m.contains("mask_defined"), "{m}");
}

#[test]
fn a_grid_of_vias_that_fits_exactly_is_whole() {
    let grid = |side: f64, pitch: &str| {
        try_make(&format!(
            "jedec = 'QFN-64-9x9-0.5'\ndims = {{ D2 = {side}, E2 = {side} }}\n\
                 [pins.exposed]\nvias = {{ drill = 0.3, diameter = 0.6, pitch = {pitch} }}"
        ))
        .map(|g| {
            (g.footprint.lands.iter())
                .filter(|l| l.drill.is_some())
                .count()
        })
    };
    assert_eq!(grid(3.0, "0.8"), Ok(16));
    assert_eq!(grid(2.8, "1.1"), Ok(9));
    assert_eq!(grid(3.9, "1.1"), Ok(16));
    assert_eq!(grid(3.0, "0.81"), Ok(9));
    assert_eq!(grid(0.5, "0.8"), Ok(1));
    for pitch in ["1e-30", "1e-300", "1e-18", "0.01"] {
        let Err(Error::Invalid(m)) = grid(3.0, pitch) else {
            panic!("{pitch} is accepted");
        };
        assert!(m.contains("1024"), "{m}");
    }
}

/// FP-PIN-6.2: the margin is for the balls of a full grid as for every other grid.
#[test]
fn the_paste_margin_is_for_every_grid() {
    let margins = |family: &str, footprint: &str| {
        let made = make(&format!(
            "family = {{ {family}, rows = 4, cols = 4 }}\n\
             dims = {{ A = 1.2, A1 = 0.3, b = 0.4, D = 5, E = 5, e = 0.8 }}\n{footprint}"
        ));
        let lands = made.footprint.lands.iter().map(|l| l.paste_margin);
        lands.collect::<Vec<_>>()
    };
    let set = "footprint.paste_margin = -0.03";
    assert_eq!(margins("type = 'bga'", set), [-0.03; 16]);
    assert_eq!(margins("type = 'bga'", ""), [0.0; 16]);
    for prefix in ["LGA", "CGA"] {
        let family = format!("type = 'grid_array', prefix = '{prefix}'");
        assert_eq!(margins(&family, set), [-0.03; 16], "{prefix}");
    }
}
