//! Chip arrays, chips on a board of their own, dipped arrays, power inductors, and the bends and
//! spacers of headers (specs FP-FAM-7, FP-FAM-8 and FP-BODY-2).

use std::collections::BTreeMap;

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
        let convex = outline(id);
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

/// FP-FAM-7.4: chip diodes are black with a light band at the cathode, bridges have pin 1 marked.
#[test]
fn chip_diodes_show_their_cathode() {
    for o in jedec::all() {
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
    for o in jedec::all() {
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
        assert!(g.model.solids.iter().all(Solid::is_closed), "{id}");
    }
    assert!(count >= 25, "{count}");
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
