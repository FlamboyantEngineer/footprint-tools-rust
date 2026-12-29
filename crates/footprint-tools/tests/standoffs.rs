//! Standoffs and spacers that are soldered to a ring (spec FP-FAM-7.18 to 7.20, FP-LAND-7, FP-BODY-8).

use std::collections::BTreeMap;

use footprint_tools::package::LandShape;
use footprint_tools::solid::Solid;
use footprint_tools::{Error, Generated, Pick, Spec, ecad, generate, jedec};

const DRAWING: &str = include_str!("../../../examples/specs/standoff-m3.toml");

fn tried(text: &str) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, Pick::Nom, &BTreeMap::new())
}

fn made(text: &str) -> Generated {
    tried(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn outline(id: &str, more: &str) -> Generated {
    made(&format!("jedec = '{id}'\n{more}"))
}

fn refused(text: &str) -> String {
    tried(text).expect_err(text).to_string()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The one solid that a part is.
fn metal(g: &Generated) -> &Solid {
    let [solid] = g.model.solids.as_slice() else {
        panic!("{} solids", g.model.solids.len())
    };
    assert_eq!(solid.name, "pin_1");
    assert!(solid.is_closed());
    solid
}

/// The corners of every part of the paste, about the middle of the footprint.
fn paste(g: &Generated) -> Vec<Vec<[f64; 2]>> {
    let of = |land: &footprint_tools::package::Land| {
        let parts = land.paste.clone().expect("openings");
        let corners = parts.into_iter().map(|a| match a.shape {
            LandShape::Polygon(ring) => {
                let at = a.center;
                ring.iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect()
            }
            other => panic!("{other:?}"),
        });
        corners.collect::<Vec<_>>()
    };
    g.footprint.lands.iter().flat_map(of).collect()
}

/// How far a ring of corners is from the middle: the least and the most.
fn reach(ring: &[[f64; 2]]) -> [f64; 2] {
    let all = ring.iter().map(|p| p[0].hypot(p[1]));
    all.fold([f64::INFINITY, 0.0], |[a, b], r| [a.min(r), b.max(r)])
}

/// FP-FAM-7.18, FP-LAND-7.1 and 7.2: the ring, the hole and the four parts of the paste are those of the
/// drawing.
#[test]
fn a_standoff_is_as_its_drawing_has_it() {
    let g = made(DRAWING);
    let [land] = g.footprint.lands.as_slice() else {
        panic!("one land")
    };
    assert_eq!(land.number, "1");
    assert_eq!(land.shape, LandShape::Ring(4.4));
    assert!(near(land.size[0], 7.4) && near(land.size[1], 7.4) && land.drill.is_none());
    let [hole] = g.footprint.holes.as_slice() else {
        panic!("one hole")
    };
    assert!(near(hole.diameter, 4.4));
    assert!(near(hole.at[0], 0.0) && near(hole.at[1], 0.0));

    let paste = paste(&g);
    assert_eq!(paste.len(), 4);
    for (part, [sx, sy]) in paste
        .iter()
        .zip([[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]])
    {
        let [least, most] = reach(part);
        assert!((least - 2.24).abs() < 0.01 && near(most, 7.27 / 2.0));
        // Bars of 0.8 mm lie on both axes.
        for p in part {
            assert!(
                p[0] * sx > 0.4 - 1e-6 && p[1] * sy > 0.4 - 1e-6,
                "{p:?} is in a bar"
            );
        }
    }

    let (lo, hi) = metal(&g).bounds();
    assert!(near(lo[2], -1.4) && near(hi[2], 3.0));
    assert!((hi[0] - lo[0] - 6.0).abs() < 0.01);
    assert!(!g.polarized);
    assert_eq!(
        g.package.ipc_name.trim_end_matches('N'),
        "STDIM300D600H300L140"
    );
}

/// FP-LAND-7.2, 7.3 and 7.4: on every built-in ring the paste is in parts, on the copper and clear of the
/// hole.
#[test]
fn the_paste_of_every_ring_is_split_and_on_the_copper() {
    let mut rings = 0;
    for o in jedec::outlines() {
        if !o.id.starts_with("STANDOFF") && !o.id.starts_with("SPACER") {
            continue;
        }
        let g = outline(&o.id, "");
        if o.id.contains("RIGHT-ANGLE") {
            continue;
        }
        rings += 1;
        let land = &g.footprint.lands[0];
        let parts = paste(&g);
        let pin = o.id.ends_with("-PIN") || o.id.contains("-STUD-");
        assert_eq!(parts.len(), if pin { 2 } else { 4 }, "{}", o.id);
        let inner = match land.shape {
            LandShape::Ring(inner) => inner,
            _ => 0.0,
        };
        for part in &parts {
            let [least, most] = reach(part);
            assert!(2.0 * most <= land.size[0] + 1e-9, "{}", o.id);
            assert!(2.0 * least >= inner - 1e-9, "{}", o.id);
        }
        for hole in &g.footprint.holes {
            assert!(hole.diameter <= inner + 1e-9, "{}", o.id);
        }
    }
    assert_eq!(rings, 179);
}

/// FP-LAND-7.1 and 7.5: the lands grow at the level A and shrink at C, a calculated one from the body.
#[test]
fn lands_follow_the_density_level() {
    let size = |text: &str, level: &str| {
        let g = made(&format!("{text}\n[footprint.ipc]\ndensity = \"{level}\"\n"));
        g.footprint.lands[0].size[0]
    };
    let given = ["A", "B", "C"].map(|l| size("jedec = 'STANDOFF-M3-3'", l));
    assert!(near(given[0], 7.7) && near(given[1], 7.4) && near(given[2], 7.1));
    let own = "family = { type = 'standoff', prefix = 'SPC' }\n\
               dims = { P = 3.2, D = 6.0, A = 4.0 }";
    let own = ["A", "B", "C"].map(|l| size(own, l));
    assert!(near(own[0], 7.4) && near(own[1], 7.0) && near(own[2], 6.7));
}

/// FP-FAM-7.18: a stud, a flange with a long barrel, and a spacer without a peg.
#[test]
fn every_form_has_its_own_heights() {
    let heights = |g: &Generated| {
        let (lo, hi) = metal(g).bounds();
        [lo[2], hi[2]]
    };
    let [low, high] = heights(&outline("STANDOFF-STUD-M3-5", ""));
    assert!(near(low, -0.5) && near(high, 11.0));
    let [low, high] = heights(&outline("SPACER-REVERSE-3.2-5.1", ""));
    assert!(near(low, -5.1) && near(high, 1.0));
    let flat = made(
        "family = { type = 'standoff', prefix = 'SPC' }\n\
         dims = { P = 3.2, D = 6.0, A = 4.0 }",
    );
    let [low, high] = heights(&flat);
    assert!(near(low, 0.0) && near(high, 4.0));
    assert_eq!(flat.footprint.holes.len(), 0);
    assert_eq!(flat.footprint.lands[0].shape, LandShape::Circle);
}

/// FP-FAM-7.19 and FP-LAND-7.5: a block at a right angle stands on four lands of one pad.
#[test]
fn a_block_stands_on_four_lands() {
    let g = outline("STANDOFF-RIGHT-ANGLE-M3", "");
    let lands = &g.footprint.lands;
    assert_eq!(lands.len(), 4);
    assert!(lands.iter().all(|l| l.number == "1" && l.paste.is_none()));
    // 0.25 mm apart, and 0.075 mm over the foot, which is 6 mm long and 5 mm wide.
    let right = lands.iter().map(|l| l.center[0] + l.size[0] / 2.0);
    let inside = lands.iter().map(|l| l.center[0].abs() - l.size[0] / 2.0);
    assert!(near(right.fold(0.0, f64::max), 3.075));
    assert!(inside.into_iter().all(|x| near(x, 0.125)));
    let (lo, hi) = metal(&g).bounds();
    assert!(near(hi[0] - lo[0], 7.0) && near(hi[1] - lo[1], 5.0) && near(hi[2], 5.0));
}

/// FP-BODY-8.1 and 8.2: the thread is only in the model with an inside, has the profile of the standard
/// and is one closed solid.
#[test]
fn a_thread_is_drawn_for_analysis_only() {
    let plain = outline("STANDOFF-M3-6", "");
    let drawn = outline("STANDOFF-M3-6", "[inside]\n");
    let (smooth, thread) = (metal(&plain), metal(&drawn));
    assert!(smooth.faces.len() < 200, "{}", smooth.faces.len());
    assert!(thread.faces.len() > 8 * smooth.faces.len());

    // The turns, away from both mouths: an M3 has a minor diameter of 2.459 mm.
    let mesh = thread.mesh();
    let middle = (mesh.positions.iter())
        .map(|p| p.map(f64::from))
        .filter(|p| (0.0..4.5).contains(&p[2]))
        .map(|p| p[0].hypot(p[1]))
        .filter(|r| *r < 1.9);
    let [least, most] = middle.fold([f64::INFINITY, 0.0], |[a, b], r| [a.min(r), b.max(r)]);
    assert!((2.0 * least - 2.459).abs() < 0.005, "{}", 2.0 * least);
    assert!((2.0 * most - 3.0).abs() < 0.005, "{}", 2.0 * most);
    // The smooth hole is the drilled one, into which the turns are cut.
    let cut = smooth.volume() - thread.volume();
    assert!((3.0..12.0).contains(&cut), "{cut}");

    // Those of a stud end at 2.387 mm, and take metal away from it.
    let smooth = outline("STANDOFF-STUD-M3-5", "");
    let screw = outline("STANDOFF-STUD-M3-5", "[inside]\n");
    let cut = metal(&smooth).volume() - metal(&screw).volume();
    assert!((3.0..12.0).contains(&cut), "{cut}");
}

/// FP-BODY-8.1: the detailed model is one for analysis of a threaded part. A spacer says that it has no
/// thread.
#[test]
fn a_spacer_has_no_thread() {
    let of = |id: &str| {
        let spec = Spec::from_toml(&format!("jedec = '{id}'\n[inside]\n")).expect("a spec");
        let [shown, detailed] = [spec.for_rendering(), spec.for_analysis()]
            .map(|s| generate(&s, Pick::Nom, &BTreeMap::new()).expect("a part"));
        (shown, detailed)
    };
    let (shown, detailed) = of("STANDOFF-M2-3");
    assert!(metal(&shown).faces.len() < metal(&detailed).faces.len() / 4);
    assert!(ecad::analysis_model(&detailed).is_some());
    let (shown, detailed) = of("SPACER-3.3-3");
    assert_eq!(metal(&shown).faces.len(), metal(&detailed).faces.len());
    assert!(
        (detailed.notes.iter()).any(|n| n.message.contains("no thread")),
        "{:?}",
        detailed.notes
    );
}

/// FP-FAM-7.20: what cannot be made is refused with the row that is wrong.
#[test]
fn sizes_that_do_not_go_together_are_refused() {
    let of = |prefix: &str, dims: &str| {
        refused(&format!(
            "family = {{ type = 'standoff', prefix = '{prefix}' }}\ndims = {{ {dims} }}"
        ))
    };
    let said = |text: String, what: &str| assert!(text.contains(what), "{text}");
    said(of("STDI", "M = 6.0, D = 6.0, A = 3.0"), "no wall");
    said(of("STDI", "M = 2.9, D = 6.0, A = 3.0"), "give it as e");
    said(of("STDI", "M = 3.0, e = 2.0, D = 6.0, A = 3.0"), "(e)");
    said(of("STDI", "M = 3.0, D = 6.0, A = 3.0, L2 = 3.0"), "L2");
    said(of("SPC", "P = 3.2, D = 6.0, A = 3.0, L = 1.4"), "D1");
    said(
        of("SPC", "P = 3.2, D = 6.0, A = 3.0, D1 = 6.5, L = 1.4"),
        "D1",
    );
    let peg = "P = 3.2, D = 6.0, A = 3.0, D1 = 4.2, L = 1.4";
    said(of("SPC", &format!("{peg}, Dh = 4.1")), "Dh");
    said(of("SPC", &format!("{peg}, G = 7.5")), "(G)");
    said(of("SPC", &format!("{peg}, Zp = 9.0")), "(Zp)");
    said(of("SPC", &format!("{peg}, g = 5.0")), "(g)");
}
