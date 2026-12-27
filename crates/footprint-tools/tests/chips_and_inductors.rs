//! Chip arrays, chips on a board of their own, dipped arrays, power inductors, and the bends and
//! spacers of headers (specs FP-FAM-7, FP-FAM-8 and FP-BODY-2).

use std::collections::{BTreeMap, BTreeSet};

use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::Lead;
use footprint_tools::solid::Solid;
use footprint_tools::{Generated, Pick, Spec, generate, jedec};

fn make(text: &str) -> Generated {
    let spec = Spec::from_toml(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn outline(id: &str) -> Generated {
    make(&format!("jedec = \"{id}\""))
}

fn solids<'a>(g: &'a Generated, name: &str) -> Vec<&'a Solid> {
    g.model.solids.iter().filter(|s| s.name == name).collect()
}

fn body(g: &Generated) -> &Solid {
    solids(g, "body").first().copied().expect("a body")
}

/// How many round surfaces that bend inwards a solid has.
fn hollows(s: &Solid) -> usize {
    s.curves.iter().filter(|c| c.concave).count()
}

/// FP-FAM-7.4: half holes in the terminals of a concave array, recesses between those of a convex one.
#[test]
fn arrays_are_concave_or_convex() {
    for (id, pins) in [("2X0603", 4), ("4X0603", 8), ("4X0402", 8)] {
        let convex = outline(&format!("{id}-CONVEX"));
        assert_eq!(convex, outline(id));
        // One recess fewer than terminals on a side.
        assert_eq!(hollows(body(&convex)), pins - 2, "{id}");
        let concave = outline(&format!("{id}-CONCAVE"));
        assert_eq!(hollows(body(&concave)), pins, "{id}");
        for g in [&convex, &concave] {
            assert_eq!(g.footprint.lands.len(), pins, "{id}");
            assert_eq!(solids(g, "glaze").len(), 1, "{id}");
        }
        // Metal under it, in the hole and on top.
        assert_eq!(solids(&concave, "pin_1").len(), 3, "{id}");
    }
    // The corner terminals of a convex one are wider.
    let g = outline("4X0603");
    let width = |n: usize| match g.package.pins[n].leads[..] {
        [Lead::NoLead { width, .. }] => width,
        ref other => panic!("{other:?}"),
    };
    assert!(width(0) > width(1) + 0.1);
}

/// FP-BODY-1.4: chip inductors and beads are the gray of molded inductors; a resistor stays dark.
#[test]
fn chip_inductors_are_warm_gray() {
    let hex = |id: &str| {
        let g = make(&format!(
            "[family]\ntype = \"chip\"\nprefix = \"{id}\"\n\n[dims]\nL = 1.6\nW = 0.8\nT = 0.8\nt = 0.3\n"
        ));
        body(&g).color.map(|v| (v * 255.0).round())
    };
    // #66615E.
    for id in ["INDC", "BEADC"] {
        assert_eq!(hex(id)[..3], [102.0, 97.0, 94.0], "{id}");
    }
    assert!(hex("RESC")[0] < 80.0);
}

/// FP-FAM-7.4: chip diodes are black with a light band at the cathode, bridges have pin 1 marked.
#[test]
fn chip_diodes_show_their_cathode() {
    for o in jedec::outlines() {
        let id = o.id.as_str();
        if !(id.starts_with("DIODE-") || id.starts_with("BRIDGE-")) {
            continue;
        }
        let g = outline(id);
        assert!(body(&g).color[0] < 0.2, "{id}");
        let mark = solids(&g, "pin1_mark");
        let ([x0, ..], [x1, ..]) = mark.first().expect(id).bounds();
        assert!(x0 < 0.0 && x1 < 0.0, "{id}: {x0} {x1}");
        // The band runs across the body.
        let (lo, hi) = mark[0].bounds();
        let across = hi[1] - lo[1];
        let whole = across > 0.8 * g.package.body.y;
        assert_eq!(whole, id.starts_with("DIODE-"), "{id}: {across}");
    }
}

/// FP-FAM-7.4: the middle of a chip diode can stand above its ends, which carry the terminals.
#[test]
fn a_chip_diode_can_have_a_raised_middle() {
    let text = |more: &str| format!("jedec = 'DIODE-1206'\n[dims]\n{more}");
    let g = make(&text("E1 = 1.7\nA3 = 0.4"));
    let (lo, hi) = solids(&g, "middle")[0].bounds();
    assert!((hi[0] - lo[0] - 1.7).abs() < 1e-6 && (lo[2] - body(&g).bounds().1[2]).abs() < 1e-6);
    let pins = solids(&g, "pin_1");
    let top = pins.iter().map(|s| s.bounds().1[2]).fold(0.0, f64::max);
    assert!((top - 0.4).abs() < 1e-6, "{top}");
    assert!(hi[2] > top + 0.1);
    let plain = make("jedec = 'DIODE-1206'");
    assert_eq!(g.footprint.lands, plain.footprint.lands);
    assert!((g.footprint.height - hi[2]).abs() < 0.2);

    for (more, why) in [
        ("E1 = 3.1", "is longer than"),
        ("E1 = 1.7\nA3 = 5.0", "are not lower than"),
    ] {
        let e = Spec::from_toml(&text(more))
            .and_then(|s| generate(&s, Pick::Nom, &BTreeMap::new()))
            .expect_err(more);
        assert!(e.to_string().contains(why), "{e}");
    }
}

/// FP-FAM-2.7: terminals that are narrower than the chip have lands of their width, and metal over
/// all of the end.
#[test]
fn the_terminals_of_a_chip_can_be_narrower_than_it() {
    let plain = outline("FUSE-0603-FILM");
    let g = make("jedec = 'FUSE-0603-FILM'\n[dims]\nb = 0.5");
    assert!(g.footprint.lands[0].size[1] < plain.footprint.lands[0].size[1] - 0.2);
    let wide: Vec<f64> = (solids(&g, "pin_1").iter())
        .map(|s| s.bounds().1[1] - s.bounds().0[1])
        .collect();
    let narrow = wide.iter().filter(|w| (**w - 0.5).abs() < 1e-6).count();
    let whole = (wide.iter()).filter(|w| (**w - g.package.body.y).abs() < 1e-6);
    assert_eq!((narrow, whole.count()), (2, 1), "{wide:?}");
    assert!((g.footprint.height - plain.footprint.height).abs() < 0.03);
    assert!(g.model.solids.iter().all(Solid::is_closed));
}

/// FP-FAM-7.2, 7.3 and 8.3: cans have rounded edges, and the ceramic of a crystal or an oscillator a
/// round notch in every corner.
#[test]
fn crystals_and_oscillators_are_rounded() {
    for id in ["XTAL-3225-4", "OSC-7050-4"] {
        let g = outline(id);
        assert_eq!(hollows(body(&g)), 4, "{id}");
        for corner in ["corner_1", "corner_2", "corner_3", "corner_4"] {
            assert_eq!(solids(&g, corner).len(), 1, "{id} {corner}");
        }
    }
    for id in ["HC-49-US", "HC-49-SMD", "OSC-DIP-8", "OSC-DIP-14"] {
        let g = outline(id);
        // Its top is smaller than it is lower down, by the rounded edge.
        let can = body(&g);
        let high = can.bounds().1[2];
        let wide = |keep: &dyn Fn(f64) -> bool| {
            (can.vertices.iter().filter(|v| keep(v[2])))
                .map(|v| v[0].abs())
                .fold(0.0, f64::max)
        };
        let (top, all) = (wide(&|z| z > high - 1e-6), wide(&|_| true));
        assert!(top < all - 0.2, "{id}: {top} {all}");
    }
}

/// FP-ART-1.4: a DFN has lines around the corner of pin 1's land, and neither a dot nor an angled
/// corner.
#[test]
fn a_dfn_has_a_corner_line_at_pin_1() {
    for id in ["DFN-8-3x3-0.65", "XTAL-3225-4", "DFN1006-3"] {
        let g = outline(id);
        let [lo, hi] = g.footprint.lands[0].bounds();
        let mut near = 0;
        for d in &g.footprint.draws {
            match d {
                Draw::Circle {
                    layer: Layer::Silk, ..
                } => panic!("{id}: a dot"),
                Draw::Line {
                    layer: Layer::Silk,
                    a,
                    b,
                    ..
                } => {
                    let straight = (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9;
                    assert!(straight, "{id}: an angled corner");
                    let corner =
                        |p: &[f64; 2]| (p[0] - lo[0]).abs() < 0.35 && (p[1] - hi[1]).abs() < 0.35;
                    near += usize::from(corner(a) || corner(b));
                }
                _ => {}
            }
        }
        assert!(near >= 2, "{id}: {near}");
    }
}

/// FP-FAM-8.4: the resin of a dipped array ends in a lobe over each pin, whose shoulder rests on the
/// board; the dot is on its front.
#[test]
fn dipped_arrays_stand_on_their_shoulders() {
    for pins in [4, 8, 14] {
        let g = outline(&format!("RESISTOR-SIP-{pins}"));
        assert_eq!(g.footprint.lands.len(), pins);
        let resin = body(&g);
        assert!(resin.is_closed());
        let (lo, _) = resin.bounds();
        let low = |v: &&[f64; 3]| (v[2] - lo[2]).abs() < 1e-9;
        let lobes: Vec<f64> = resin.vertices.iter().filter(low).map(|v| v[0]).collect();
        for land in &g.footprint.lands {
            let over = lobes.iter().any(|x| (x - land.center[0]).abs() < 0.7);
            assert!(over, "{pins}: {}", land.number);
        }
        let (lo, hi) = solids(&g, "pin_1")[0].bounds();
        assert!(lo[2] < -3.0 && hi[0] - lo[0] > 1.0);
        let (lo, hi) = solids(&g, "pin1_mark")[0].bounds();
        let front = resin.bounds().0[1];
        assert!(
            hi[1] <= front + 1e-9 && lo[1] > front - 0.1,
            "{lo:?} {hi:?}"
        );
    }
}

/// FP-FAM-7.13: every power inductor stands on two terminals and has nothing under the board; the
/// four forms differ in what is around the core.
#[test]
fn inductors_have_their_forms() {
    let mut count = 0;
    for o in jedec::outlines() {
        let id = o.id.as_str();
        let Some(rest) = id.strip_prefix("INDUCTOR-") else {
            continue;
        };
        count += 1;
        let g = outline(id);
        assert_eq!(g.footprint.lands.len(), 2, "{id}");
        assert!(g.model.bounds().0[2].abs() < 0.03, "{id}");
        let high = o.table().get("A").expect("a height").nominal();
        let top = g.package.body.z1;
        assert!((top - high).abs() < 1e-6, "{id}: {top} {high}");
        let has = |name: &str| !solids(&g, name).is_empty();
        let form = rest.split('-').next().expect("a form");
        let shown = [has("shield"), has("foot_1"), has("wire_1"), has("joint_1")];
        let expected = match form {
            "MOLDED" => [false; 4],
            "SHIELDED" => [true, true, false, false],
            "TOWER" => [false, false, true, false],
            "CORNER" => [true, false, false, false],
            "BASE" => [true, false, false, true],
            other => panic!("{other}"),
        };
        assert_eq!(shown, expected, "{id}");
        // All ferrite has one color.
        let ferrite = ["body", "core", "shield"]
            .iter()
            .flat_map(|n| solids(&g, n));
        let colors: BTreeSet<_> = ferrite.map(|s| s.color.map(f32::to_bits)).collect();
        assert_eq!(colors.len(), 1, "{id}");
        for wire in solids(&g, "wire_1").into_iter().chain(solids(&g, "wire_2")) {
            // Both leave the core on one side, and end at the height of the terminals.
            let (lo, hi) = wire.bounds();
            assert!(hi[1] < 0.0 && lo[2] < 0.2, "{id}: {lo:?} {hi:?}");
        }
        assert!(g.model.solids.iter().all(Solid::is_closed), "{id}");
    }
    assert!(count >= 25, "{count}");
}

/// FP-ART-1.1, FP-ART-1.2: the silkscreen of an inductor follows the corners of its body.
#[test]
fn the_silkscreen_has_the_corners_of_an_inductor() {
    for id in [
        "MOLDED-0630",
        "SHIELDED-1260",
        "TOWER-6045",
        "CORNER-8D43",
        "BASE-7045",
    ] {
        let g = outline(&format!("INDUCTOR-{id}"));
        let lines: Vec<_> = (g.footprint.draws.iter())
            .filter_map(|d| match d {
                Draw::Line {
                    layer: Layer::Silk,
                    a,
                    b,
                    ..
                } => Some((*a, *b)),
                _ => None,
            })
            .collect();
        let slanted = |(a, b): &&([f64; 2], [f64; 2])| {
            (a[0] - b[0]).abs() > 1e-6 && (a[1] - b[1]).abs() > 1e-6
        };
        assert!(lines.iter().filter(slanted).count() >= 4, "{id}");
        // Nothing is drawn in the corners of the rectangle around the body.
        let [x, y] = [g.package.body.x, g.package.body.y].map(|v| v / 2.0 - 0.02);
        let cornered = |p: &[f64; 2]| p[0].abs() > x && p[1].abs() > y;
        assert!(
            !lines.iter().any(|(a, b)| cornered(a) || cornered(b)),
            "{id}"
        );
    }
}

/// FP-FAM-7.13: the terminals over the top of the corner form are within its height.
#[test]
fn a_corner_inductor_is_as_high_as_it_says() {
    let g = outline("INDUCTOR-CORNER-8D43");
    let top = |s: &Solid| s.bounds().1[2];
    let highest = g.model.solids.iter().map(top).fold(0.0, f64::max);
    assert!((highest - g.package.body.z1).abs() < 0.02, "{highest}");
    let shield = solids(&g, "shield")
        .first()
        .map(|s| top(s))
        .expect("a shield");
    assert!(shield < highest - 0.05, "{shield}");
}

/// FP-FAM-7.13: the core of a tower is 80% of its width, and the solder of a base is two boxes.
#[test]
fn a_tower_has_a_thick_core_and_a_base_square_joints() {
    let g = outline("INDUCTOR-TOWER-6045");
    let core = *solids(&g, "core").first().expect("a core");
    let (lo, hi) = core.bounds();
    let middle = f64::midpoint(lo[2], hi[2]);
    // The width of the core over the height, and how far it reaches at a corner of the flanges.
    let far = |keep: &dyn Fn(f64) -> bool| {
        (core.vertices.iter())
            .filter(|p| keep(p[2]))
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max)
    };
    let near = (core.vertices.iter())
        .map(|p| (p[2] - middle).abs())
        .fold(f64::INFINITY, f64::min);
    let round = far(&|z| (z - middle).abs() < near + 1e-6);
    assert!(
        (2.0 * round / g.package.body.y - 0.8).abs() < 1e-6,
        "{round}"
    );
    // It widens to the corners of the square flanges, and is smooth all the way.
    let flange = solids(&g, "body")
        .first()
        .map(|s| s.bounds())
        .expect("a flange");
    let square = |p: &[f64; 3]| p[0] > 0.8 * flange.1[0] && p[1] > 0.8 * flange.1[1];
    for end in [lo[2], hi[2]] {
        let mut corners = core.vertices.iter().filter(|p| (p[2] - end).abs() < 1e-6);
        assert!(corners.any(square), "{end}");
    }
    let sides =
        (0..core.faces.len()).filter(|i| core.face_normal(&core.faces[*i])[2].abs() < 0.999);
    for i in sides {
        let normal = core.shading(i);
        let flat = core.face_normal(&core.faces[i]);
        let bent = |k: &u32| {
            let n = normal(core.vertices[*k as usize]);
            (0..3).any(|j| (n[j] - flat[j]).abs() > 1e-6)
        };
        assert!(core.faces[i].iter().any(bent), "facet {i}");
    }
    assert!(core.is_closed() && core.volume() > 0.0);
    let g = outline("INDUCTOR-BASE-7045");
    for name in ["joint_1", "joint_2"] {
        let joint = solids(&g, name).first().copied().expect("a joint");
        assert!(joint.curves.is_empty(), "{name}");
        let (lo, hi) = joint.bounds();
        assert!((hi[0] - lo[0] - hi[1] + lo[1]).abs() < 1e-9, "{name}");
    }
}

/// FP-BODY-2.8: a square pin is smooth where it bends.
#[test]
fn the_bends_of_pins_are_smooth() {
    let g = make(
        "family = { type = 'header', prefix = 'HDRRA', rows = 1, pins = 3 }\ndims = { e = 2.54, A = 8.5 }",
    );
    let pin = solids(&g, "pin_1")[0];
    let round = (0..pin.faces.len()).filter(|i| pin.face_curve(*i).is_some());
    assert!(round.count() >= 6);
}

/// FP-FAM-8.7: spacers of a header are counted from none to eight, and lengthen nothing by themselves.
#[test]
fn headers_stand_on_spacers_too() {
    for prefix in ["HDRV", "HDRSV"] {
        let make = |n: usize| {
            make(&format!(
                "family = {{ type = 'header', prefix = '{prefix}', rows = 1, pins = 4 }}\n\
                 dims = {{ e = 2.54, A = 8.5 }}\nbody.spacers = {n}"
            ))
        };
        let plain = make(0);
        for n in 1..=8 {
            let g = make(n);
            let count = (g.model.solids.iter())
                .filter(|s| s.name.starts_with("spacer_"))
                .count();
            assert_eq!(count, n, "{prefix}");
            assert!(
                g.footprint.height > plain.footprint.height + 1.0,
                "{prefix} {n}"
            );
            assert_eq!(g.footprint.lands, plain.footprint.lands, "{prefix} {n}");
        }
    }
}
