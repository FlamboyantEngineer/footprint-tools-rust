//! Small transistors and diodes as the standards draw them.

use std::collections::BTreeMap;

use footprint_tools::package::Land;
use footprint_tools::solid::Solid;
use footprint_tools::{Generated, Pick, Spec, generate};

fn picked(spec: &str, pick: Pick) -> Generated {
    let spec = Spec::from_toml(spec).expect("a spec");
    generate(&spec, pick, &BTreeMap::new()).expect("a package")
}

fn built_in(id: &str) -> Generated {
    picked(&format!("jedec = \"{id}\""), Pick::Nom)
}

fn solids<'a>(g: &'a Generated, name: &str) -> Vec<&'a Solid> {
    let all: Vec<&Solid> = (g.model.solids.iter()).filter(|s| s.name == name).collect();
    assert!(!all.is_empty(), "no {name}");
    all
}

/// Size of all the solids of that name.
fn size(g: &Generated, name: &str) -> [f64; 3] {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for (a, b) in solids(g, name).iter().map(|s| s.bounds()) {
        for k in 0..3 {
            lo[k] = lo[k].min(a[k]);
            hi[k] = hi[k].max(b[k]);
        }
    }
    [0, 1, 2].map(|k| hi[k] - lo[k])
}

fn land<'a>(g: &'a Generated, number: &str) -> &'a Land {
    let lands = g.package.pins.iter().flat_map(|p| &p.lands);
    (lands.into_iter().find(|l| l.number == number)).expect("a land")
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

/// FP-FAM-3.1: a flat lead 1 has a length and a width of its own, and its land follows both.
#[test]
fn a_flat_cathode_has_its_own_size() {
    let g = built_in("MICROSMP");
    let ([x1, y1, _], [x2, y2, _]) = (size(&g, "pin_1"), size(&g, "pin_2"));
    close(x1, 1.30);
    close(y1, 0.82);
    close(x2, 0.65);
    close(y2, 0.60);
    let [a, b] = ["1", "2"].map(|n| land(&g, n).size);
    close(a[0] - b[0], 0.65);
    close(a[1] - b[1], 0.82 - 0.60);
}

/// FP-FAM-3.1: the plate of an SMP is as wide as its body, behind a neck, and the body is off
/// centre.
#[test]
fn a_flat_cathode_can_be_a_plate() {
    for pick in [Pick::Min, Pick::Nom, Pick::Max] {
        let g = picked("jedec = \"SMP\"", pick);
        let body = &g.package.body;
        close(size(&g, "pin_1")[1], body.y);
        let lead = solids(&g, "pin_1")[0];
        let tip = lead.bounds().0[0];
        let at_tip = lead.vertices.iter().filter(|v| (v[0] - tip).abs() < 1e-9);
        let half = at_tip.fold(0.0, |most: f64, v| most.max(v[1]));
        assert!(half < 0.375 * body.y, "{pick:?}: {half}");
    }
    let g = built_in("SMP");
    close(g.package.body.at[0], 0.15 - 3.85 / 2.0 + 3.40 / 2.0);
    // Lands do not meet, whatever the plate asks for.
    let inner = land(&g, "1").center[0] + land(&g, "1").size[0] / 2.0;
    assert!(land(&g, "2").center[0] - land(&g, "2").size[0] / 2.0 - inner > 0.199);
}

/// FP-FAM-3.1: a first lead that reaches the second one is refused.
#[test]
fn a_plate_that_reaches_the_other_lead_is_refused() {
    let spec = |dims: &str| {
        Spec::from_toml(&format!("jedec = \"SMP\"\ndims = {{ {dims} }}")).expect("a spec")
    };
    for dims in ["L1 = 3.4", "L2 = -1", "L3 = -0.1", "b1 = 0", "E2 = 0"] {
        let made = generate(&spec(dims), Pick::Nom, &BTreeMap::new());
        assert!(made.is_err(), "{dims}");
    }
    assert!(generate(&spec("L2 = 9"), Pick::Nom, &BTreeMap::new()).is_ok());
}

/// FP-FAM-3.1: `D2` is the length of the base between folded leads.
#[test]
fn a_folded_package_stands_on_its_base() {
    for (id, long) in [("SMA", 1.65), ("SMB", 1.90), ("SMC", 4.55)] {
        let g = built_in(id);
        close(size(&g, "base")[0], long);
        let low = solids(&g, "base")[0].bounds().0[2];
        close(low, 0.15);
    }
}

/// FP-FAM-2.3: the body is widest at the top of leads that lie on the board.
#[test]
fn a_body_on_flat_leads_has_one_slope() {
    for (id, thick) in [
        ("SMF", 0.175),
        ("SMP", 0.2),
        ("SOD-523", 0.135),
        ("SOT-89", 0.395),
    ] {
        let g = built_in(id);
        let body = solids(&g, "body")[0];
        let widest = body.bounds().1[1];
        for v in body
            .vertices
            .iter()
            .filter(|v| (v[1] - widest).abs() < 1e-6)
        {
            assert!(
                (v[2] - thick - g.package.body.z0).abs() < 1e-6,
                "{id}: {v:?}"
            );
        }
    }
    let g = picked("jedec = \"SMF\"\n[body]\nlead_exit = 0.5", Pick::Nom);
    let body = solids(&g, "body")[0];
    let widest = body.bounds().1[1];
    let at = body.vertices.iter().find(|v| (v[1] - widest).abs() < 1e-6);
    assert!(at.expect("a widest place")[2] > 0.4);
}

/// FP-FAM-7.6: the tab of an SOT-89-5 goes through to the middle lead that it faces.
#[test]
fn the_plate_of_an_sot_89_5_meets_the_middle_lead() {
    let g = built_in("SOT-89-5");
    let reach = |name: &str| {
        let bounds = solids(&g, name)
            .iter()
            .map(|s| s.bounds())
            .collect::<Vec<_>>();
        [
            bounds.iter().map(|b| b.0[0]).fold(f64::MAX, f64::min),
            bounds.iter().map(|b| b.1[0]).fold(f64::MIN, f64::max),
        ]
    };
    let gap = reach("pin_6")[0] - reach("pin_2")[1];
    assert!(gap > 0.0 && gap < 0.03, "{gap}");
    close(size(&g, "pin_6")[1], 1.725);
    let [a, b] = ["2", "6"].map(|n| land(&g, n));
    assert!(b.center[0] - b.size[0] / 2.0 - a.center[0] - a.size[0] / 2.0 > 0.199);
}

/// FP-OUT-2.2: sizes that a standard fixes are those of the standard.
#[test]
fn names_lead_to_the_outline_of_their_standard() {
    for (name, id) in [
        ("SC-59", "SOT-346"),
        ("SC-74", "SOT-26-SC-74"),
        ("SOD-80", "DO-213AC"),
        ("DO-221-AD", "SOD-128"),
        ("TO-261-AB", "SOT-223-5"),
    ] {
        let found = footprint_tools::lookup::find(name).expect("an outline");
        assert_eq!(found[0].name, id, "{name}");
    }
    for (id, high) in [("SOT-223", 1.66), ("SC-70", 0.95)] {
        close(built_in(id).package.body.z1, high);
    }
}

/// FP-OUT-2.4: the wide lead 1 of an SC-61A faces lead 2, that of an SOT-143 is beside it.
#[test]
fn a_wide_lead_1_is_beside_or_across_from_lead_2() {
    for (id, across) in [
        ("SC-61A", true),
        ("SC-82AA", true),
        ("SC-82AB", true),
        ("SOT-143", false),
    ] {
        let g = built_in(id);
        let [a, b] = ["1", "2"].map(|n| land(&g, n));
        assert!(a.size[1] > b.size[1] + 0.05, "{id}");
        assert_eq!(a.center[0] * b.center[0] < 0.0, across, "{id}");
        // It is wider towards the middle of the row only.
        assert!(a.center[1].abs() < b.center[1].abs(), "{id}");
    }
}

/// FP-FAM-3.1: every plate and base fits its package at every pick.
#[test]
fn small_packages_hold_together_at_the_limits() {
    for id in [
        "DO-214BA",
        "DO-221BA",
        "DO-221BB",
        "DO-221BC",
        "SC-90A",
        "HSOT-23-6",
        "TO-243-AB",
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = picked(&format!("jedec = \"{id}\""), pick);
            let [a, b] = ["pin_1", "pin_2"].map(|n| solids(&g, n)[0].bounds());
            let apart = (0..2).any(|k| a.1[k] < b.0[k] || b.1[k] < a.0[k]);
            assert!(apart, "{id} {pick:?}");
        }
    }
}
