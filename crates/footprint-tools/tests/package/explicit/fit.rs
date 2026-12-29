//! Placing supplied models: thermal vias, unplated holes, slots, free-form pads, dense models.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use ecad_model::board::{Board, Component, Drill, Pad, PadKind, PadShape};
use ecad_model::geometry::{Contour, Point, Polygon, Size, mm};
use ecad_model::layer::{Layer, LayerSpan};
use footprint_tools::edit::outline;
use footprint_tools::package::Land;
use footprint_tools::supplied::{Fit, Triangle, fit, fit_board};
use footprint_tools::{Generated, Pick, Settings, Spec, ecad, generate_with};

fn generate(text: &str) -> Generated {
    let spec = Spec::from_toml(text).expect("a spec");
    generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default()).expect("generates")
}

fn triangles(g: &Generated) -> Vec<Triangle> {
    let mut t = Vec::new();
    for mesh in (g.model.solids.iter()).map(footprint_tools::solid::Solid::mesh) {
        let at = |i: u32| mesh.positions[i as usize].map(f64::from);
        t.extend(mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(at)));
    }
    t
}

fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] });
    [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ]
    .iter()
    .flat_map(|q| [[p(q[0]), p(q[1]), p(q[2])], [p(q[0]), p(q[2]), p(q[3])]])
    .collect()
}

/// A pin of 0.6 mm from 3 mm below the board.
fn pin(x: f64, y: f64) -> Vec<Triangle> {
    block([x - 0.3, y - 0.3, -3.0], [x + 0.3, y + 0.3, 0.0])
}

fn stays(f: &Fit, within: f64) -> bool {
    f.rotation.iter().all(|r| r.abs() < 1e-9) && f.offset.iter().all(|v| v.abs() < within)
}

const QFN: &str = "jedec = \"QFN-32-5x5-0.5\"\n";
const VIAS: &str = "[pins.exposed]\nvias = { drill = 0.3, diameter = 0.6, pitch = 1.1 }\n";

/// FP-SUP-2.4: a via takes no pin, and no contact stands on it.
#[test]
fn thermal_vias_are_not_holes_for_pins() {
    let plain = generate(QFN);
    let f = fit(&triangles(&plain), &plain.footprint, None).expect("fits without vias");
    assert_eq!(f.matched, 33);

    let g = generate(&format!("{QFN}{VIAS}"));
    assert_eq!(
        (g.footprint.lands.iter())
            .filter(|l| l.drill.is_some())
            .count(),
        9
    );
    let model = triangles(&g);
    let mut board = ecad::to_board(&g.footprint, Vec::new());
    for f in [
        fit(&model, &g.footprint, None),
        fit(&model, &g.footprint, Some([0.0; 3])),
        fit(&model, &outline(&board), None),
        fit_board(&model, &board, None),
    ] {
        let f = f.expect("fits with vias");
        assert_eq!(f.matched, 33);
        assert!(stays(&f, 0.01), "{f:?}");
    }
    // Libraries give such a pad copper on the bottom as well.
    let mut below = (board.pads.iter())
        .find(|p| p.number == "33" && p.kind == PadKind::Smd)
        .expect("the exposed pad")
        .clone();
    below.copper = Some(LayerSpan {
        from: Layer::BOTTOM_COPPER,
        to: Layer::BOTTOM_COPPER,
    });
    board.pads.push(below);
    let f = fit_board(&model, &board, None).expect("fits with copper below");
    assert_eq!(f.matched, 33);
}

fn drilled(at: &[[f64; 2]], holes: &[[f64; 2]]) -> String {
    let mut s = String::from(
        "family = { type = \"custom\" }\ndims = { A = 6.0, D = 8.0, E = 10.0 }\n[footprint]\nholes = [",
    );
    for [x, y] in holes {
        let _ = write!(s, "{{ at = [{x:?}, {y:?}], diameter = 1.1 }}, ");
    }
    s.push_str("]\n");
    for (i, [x, y]) in at.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            s,
            "[[pins.extra]]\nnumber = \"{n}\"\nat = [{x:?}, {y:?}]\nsize = [1.6, 1.6]\ndrill = 1.0\n"
        );
    }
    s
}

/// A plain land of the same number elsewhere does not make a pin's hole a via.
#[test]
fn a_hole_beside_a_land_of_its_number_needs_a_pin() {
    let mut fp = generate(&drilled(&[[-1.27, 0.0], [1.27, 0.0]], &[])).footprint;
    fp.lands.push(Land {
        number: "1".into(),
        center: [-1.27, 5.0],
        size: [3.0, 3.0],
        drill: None,
        ..fp.lands[0].clone()
    });
    let body = block([-4.0, -4.0, 0.0], [4.0, 4.0, 5.0]);
    let both = [pin(-1.27, 0.0), pin(1.27, 0.0), body.clone()].concat();
    let f = fit(&both, &fp, None).expect("fits");
    assert_eq!(f.matched, 2);
    fit(&[pin(1.27, 0.0), body].concat(), &fp, None).expect_err("a hole stays empty");
}

/// FP-SUP-2.5: a better fitting pattern of unplated holes is not where the pins go.
#[test]
fn pins_go_into_the_plated_holes() {
    let body = block([-4.0, -4.0, 0.0], [4.0, 4.0, 5.0]);
    let g = generate(&drilled(
        &[[-2.5, -2.5], [0.0, -2.5], [2.5, 0.0]],
        &[[-2.54, 2.54], [0.0, 2.54], [2.54, 5.08]],
    ));
    let model = [
        pin(-2.54, -2.54),
        pin(0.0, -2.54),
        pin(2.54, 0.0),
        body.clone(),
    ]
    .concat();
    let f = fit(&model, &g.footprint, None).expect("fits");
    assert_eq!(f.matched, 3);
    assert!(stays(&f, 0.1) && f.error < 0.06, "{f:?}");

    let g = generate(&drilled(
        &[[-1.25, -3.0], [1.25, -3.0]],
        &[[-1.27, 3.0], [1.27, 3.0]],
    ));
    let model = [pin(-1.27, -3.0), pin(1.27, -3.0), body].concat();
    let f = fit(&model, &g.footprint, Some([0.0; 3])).expect("fits");
    assert!(stays(&f, 0.1), "{f:?}");
}

fn pad(number: &str, at: [f64; 2], size: [f64; 2]) -> Pad {
    Pad {
        component: Some(0),
        number: number.into(),
        position: Point::from_mm(at[0], at[1]),
        shape: PadShape::Rect,
        size: Size::new(mm(size[0]), mm(size[1])),
        copper: Some(LayerSpan {
            from: Layer::TOP_COPPER,
            to: Layer::TOP_COPPER,
        }),
        mask: [true, false],
        paste: [true, false],
        ..Pad::default()
    }
}

fn through(number: &str, at: [f64; 2], size: [f64; 2], drill: Drill) -> Pad {
    Pad {
        kind: PadKind::ThroughHole,
        copper: Some(LayerSpan::THROUGH),
        mask: [true; 2],
        paste: [false; 2],
        drill: Some(drill),
        ..pad(number, at, size)
    }
}

fn board(pads: Vec<Pad>) -> Board {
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

/// FP-EDIT-4.1: pins go to the holes, not to the middle of long lands.
#[test]
fn holes_beside_the_middle_of_their_copper() {
    let drill = Drill {
        diameter: mm(1.0),
        plated: true,
        offset: Point::from_mm(0.6, 0.0),
        ..Drill::default()
    };
    let size = [2.6, 1.6];
    let turned = Pad {
        rotation: 180.0,
        ..through("3", [3.7, 0.0], size, drill)
    };
    let b = board(vec![
        through("1", [-1.94, 0.0], size, drill),
        through("2", [0.6, 0.0], size, drill),
        turned,
    ]);
    let body = block([-3.0, -2.0, 0.0], [4.0, 2.5, 5.0]);
    let model = [pin(-1.34, 0.0), pin(1.2, 0.0), pin(3.1, 0.0), body].concat();
    for f in [fit_board(&model, &b, None), fit(&model, &outline(&b), None)] {
        let f = f.expect("fits");
        assert!(stays(&f, 1e-6) && f.error < 1e-6, "{f:?}");
    }
    // The land is still where the copper is.
    let [lo, hi] = outline(&b).lands[0].bounds();
    assert!((lo[0] + 3.24).abs() < 1e-9 && (hi[0] + 0.64).abs() < 1e-9);
}

/// Blades in slots, such as the shell tabs of a connector, whatever way the slot is stated.
#[test]
fn blades_go_into_slots() {
    let slot = |rotation| Drill {
        diameter: mm(0.6),
        slot_length: Some(mm(1.7)),
        slot_rotation: rotation,
        plated: true,
        ..Drill::default()
    };
    let upright = Pad {
        rotation: 90.0,
        ..through("S", [4.0, 0.0], [1.1, 2.2], slot(90.0))
    };
    let b = board(vec![
        through("S", [-4.0, 0.0], [2.2, 1.1], slot(0.0)),
        upright,
        pad("1", [0.0, 3.0], [0.3, 1.0]),
    ]);
    let model = |half: [f64; 2]| {
        let [w, h] = half;
        let mut t = Vec::new();
        for x in [-4.0, 4.0] {
            t.extend(block([x - w, -h, -1.0], [x + w, h, 0.2]));
        }
        t.extend(block([-0.1, 2.8, 0.0], [0.1, 3.2, 0.3]));
        t.extend(block([-4.5, -3.0, 0.2], [4.5, 3.0, 3.0]));
        t
    };
    let f = fit_board(&model([0.6, 0.15]), &b, None).expect("fits");
    assert_eq!(f.matched, 3);
    assert!(stays(&f, 1e-6), "{f:?}");
    // Across the slots they do not go in.
    fit_board(&model([0.15, 0.6]), &b, Some([0.0; 3])).expect_err("too wide");
}

fn lopsided() -> Board {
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

/// The size of a custom pad is its anchor's: the copper counts.
#[test]
fn contacts_stand_on_all_of_a_free_form_pad() {
    let b = lopsided();
    let mut t = Vec::new();
    for [x, y] in [[2.4, 0.0], [-2.4, 0.0], [2.4, 2.0]] {
        t.extend(block([x - 0.5, y - 0.2, 0.0], [x + 0.5, y + 0.2, 0.4]));
    }
    t.extend(block([-2.6, -1.0, 0.3], [2.6, 3.0, 1.5]));
    let f = fit_board(&t, &b, None).expect("fits");
    assert_eq!(f.matched, 3);
    assert!(stays(&f, 1e-6), "{f:?}");
}

/// `n` by `n` pins of `levels` blocks each, and their holes.
fn grid(n: usize, levels: usize) -> (Vec<Triangle>, footprint_tools::footprint::Footprint) {
    let mut fp = generate("jedec = 'MS-012-AA'").footprint;
    let land = fp.lands[0].clone();
    fp.lands.clear();
    let mut t = Vec::new();
    let half = (n as f64 - 1.0) * 0.635;
    for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
        let (x, y) = (i as f64 * 1.27 - half, j as f64 * 1.27 - half);
        fp.lands.push(Land {
            number: format!("{i}_{j}"),
            center: [x, y],
            size: [0.9; 2],
            rotation: 0.0,
            drill: Some(0.6),
            ..land.clone()
        });
        for s in 0..levels {
            let z = |s: usize| -3.0 + 3.0 * s as f64 / levels as f64;
            t.extend(block(
                [x - 0.2, y - 0.2, z(s)],
                [x + 0.2, y + 0.2, z(s + 1)],
            ));
        }
    }
    let reach = half + 2.0;
    t.extend(block([-reach, -reach, 0.0], [reach, reach, 2.0]));
    (t, fp)
}

/// Took minutes unoptimised when every hole was compared with every pin and every other hole.
#[test]
fn a_dense_pin_grid_fits_soon() {
    let (model, fp) = grid(32, 2);
    let start = Instant::now();
    let f = fit(&model, &fp, None).expect("fits");
    assert_eq!((f.matched, f.alternatives), (1024, 3));
    let took = start.elapsed();
    assert!(took < Duration::from_secs(60), "{took:?}");
}

/// Nothing overflows on a vertex or an angle that no part has.
#[test]
fn impossible_numbers_are_refused() {
    let g = generate("jedec = 'MS-012-AA'");
    let model = triangles(&g);
    for r in [f64::NAN, f64::INFINITY, 1e300] {
        let e = fit(&model, &g.footprint, Some([r, 0.0, 0.0])).expect_err("no such turn");
        assert!(e.to_string().contains("rotation"), "{e}");
    }
    let far: Vec<Triangle> = vec![[[0.0; 3], [1e300, 0.0, 1.0], [0.0, 1e300, 1.0]]];
    let e = fit(&far, &g.footprint, None).expect_err("no such part");
    assert!(e.to_string().contains("farther"), "{e}");
}

/// FP-SUP-2.2: a stated placement is taken as it is, when it is one.
#[cfg(feature = "models")]
#[test]
fn an_impossible_placement_is_refused() {
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::supplied::place;
    let g = generate("jedec = 'MS-012-AA'");
    let zero = Some([0.0; 3]);
    for (rotation, offset, what) in [
        (Some([f64::NAN, 0.0, 0.0]), zero, "rotation"),
        (zero, Some([f64::NAN, 0.0, 0.0]), "offset"),
        (zero, Some([0.0, 1e300, 0.0]), "offset"),
        (None, Some([0.0, 1e300, 0.0]), "offset"),
    ] {
        let spec = SuppliedModel {
            file: "a.wrl".into(),
            rotation,
            offset,
            ..SuppliedModel::default()
        };
        let e = place(&spec, b"not read", &g.footprint).expect_err("no such place");
        assert!(e.to_string().contains(what), "{e}");
    }
}
