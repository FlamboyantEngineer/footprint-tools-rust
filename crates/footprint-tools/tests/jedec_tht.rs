//! Through-hole packages against the measures of their registrations (FP-FAM-8.3 to FP-FAM-8.6).

use std::collections::BTreeMap;

use footprint_tools::{Generated, Pick, Spec, generate, jedec, spec::Family};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

fn make(text: &str, pick: Pick) -> Generated {
    Spec::from_toml(text)
        .and_then(|s| generate(&s, pick, &BTreeMap::new()))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn built_in(id: &str, pick: Pick) -> Generated {
    make(&format!("jedec = '{id}'"), pick)
}

/// The box around all solids of a name.
fn around(g: &Generated, name: &str) -> [[f64; 3]; 2] {
    let mut all = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for s in g.model.solids.iter().filter(|s| s.name == name) {
        let (low, high) = s.bounds();
        for k in 0..3 {
            all[0][k] = all[0][k].min(low[k]);
            all[1][k] = all[1][k].max(high[k]);
        }
    }
    assert!(all[0][0] < all[1][0], "no {name} in {}", g.package.ipc_name);
    all
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

const SIDE_BRAZED: &str = "family = { type = 'dual_in_line', prefix = 'DIPC', pins = 16 }
dims = { A = [2.16, 5.08], A1 = [0.64, 1.78], b = [0.38, 0.56], b1 = [1.14, 1.65], c = [0.23, 0.38], \
D = [19.81, 20.83], E1 = [7.11, 7.87], e = 2.54, eA = 7.62, L = [3.18, 5.08] }";

/// FP-FAM-8.3: leads leave the sides of the body at every pick, and stay outside of it.
#[test]
fn leads_of_a_dip_are_beside_its_body() {
    for id in ["DIP-8", "DIP-28", "CDIP-14", "CDIP-40", "DIP-64"] {
        for pick in PICKS {
            let g = built_in(id, pick);
            let (body, pin) = (around(&g, "body"), around(&g, "pin_1"));
            let row = if id == "DIP-64" { 22.86 } else { 7.62 };
            assert!(pin[1][2] > 1.5, "{id} {pick:?}: {pin:?}");
            assert!(pin[0][0] < body[0][0], "{id} {pick:?}");
            assert!(id == "CDIP-40" || pin[0][0] < -row / 2.0 - 0.09, "{id}");
        }
    }
}

/// FP-FAM-8.3: a half lead at the end is flush outwards and does not pass the end of the body.
#[test]
fn half_leads_stay_within_the_body() {
    for id in ["DIP-8", "DIP-16", "CDIP-16", "CDIP-20"] {
        for pick in PICKS {
            let g = built_in(id, pick);
            let (body, end, next) = (around(&g, "body"), around(&g, "pin_1"), around(&g, "pin_2"));
            assert!(end[1][1] < body[1][1] - 0.1, "{id} {pick:?}: {end:?}");
            assert!(end[1][1] - end[0][1] < next[1][1] - next[0][1], "{id}");
        }
    }
}

/// FP-FAM-8.3: leads of a side-brazed body are flat against it, up to near its top.
#[test]
fn brazed_leads_are_on_the_sides() {
    for pick in PICKS {
        let g = make(SIDE_BRAZED, pick);
        let (body, pin, lid) = (around(&g, "body"), around(&g, "pin_1"), around(&g, "lid"));
        assert!(pin[1][2] > f64::midpoint(body[0][2], body[1][2]), "{pin:?}");
        if pick != Pick::Min {
            let thick = if pick == Pick::Nom { 0.305 } else { 0.38 };
            assert!(near(body[0][0] - pin[0][0], thick), "{pick:?}");
        }
        assert!(near(lid[0][2], body[1][2]) && lid[1][2] <= 5.08 + 1e-6);
    }
}

/// FP-BODY-1.2: a ceramic DIP is two halves and a seam, within the height of the table.
#[test]
fn a_ceramic_dip_has_a_seam() {
    let g = built_in("CDIP-14", Pick::Max);
    let (base, seam, top) = (around(&g, "base"), around(&g, "seam"), around(&g, "body"));
    assert!(near(base[1][2], seam[0][2]) && near(seam[1][2], top[0][2]));
    assert!(top[1][2] - base[0][2] <= 4.45 && top[1][2] <= 5.08 + 1e-6);
}

/// FP-FAM-8.4: the rows of a ZIP are half of `e1` to either side, the odd pins at the front.
#[test]
fn a_zip_spreads_to_both_sides() {
    let zip = "family = { type = 'single_in_line', prefix = 'ZIP', pins = 16 }
dims = { A = 8.35, A1 = 1.5, b = 0.5, c = 0.25, D = 20.1, E1 = 2.8, e = 1.27, e1 = 2.54, L = 3.2 }";
    let g = make(zip, Pick::Nom);
    let body = around(&g, "body");
    assert!(near(body[0][1], -body[1][1]), "{body:?}");
    let y: Vec<f64> = g
        .footprint
        .lands
        .iter()
        .take(2)
        .map(|l| l.center[1])
        .collect();
    assert!(near(y[0], -1.27) && near(y[1], 1.27), "{y:?}");
}

/// FP-FAM-8.5: `Q` is from the back of the metal to the near side of the leads.
#[test]
fn flange_leads_are_at_the_distance_of_the_table() {
    for (id, metal, range) in [
        ("TO-247-3", "back", [2.21, 2.59]),
        ("TO-264-3", "back", [2.59, 3.00]),
        ("TO-251-3", "flange", [0.89, 1.14]),
    ] {
        let g = built_in(id, Pick::Nom);
        let back = around(&g, metal)[1][1];
        let gap = back - around(&g, "pin_1")[1][1];
        assert!((range[0]..=range[1]).contains(&gap), "{id}: {gap}");
    }
}

/// FP-FAM-8.5: metal narrower than the body has plastic beside it.
#[test]
fn a_narrow_tab_is_closed_at_its_sides() {
    let g = built_in("TO-251-3", Pick::Nom);
    let (tab, body) = (around(&g, "flange"), around(&g, "body"));
    let side = around(&g, "side_2");
    assert!(tab[1][0] < body[1][0] - 0.4);
    assert!(near(side[0][0], tab[1][0]) && near(side[1][0], body[1][0]));
}

/// FP-FAM-8.5: a second pair of notches, and none with a radius of 0.
#[test]
fn notches_follow_their_rows() {
    let faces = |more: &str| {
        let text = format!("jedec = 'TO-264-3'\n{more}");
        let g = make(&text, Pick::Nom);
        let body = g.model.solids.iter().find(|s| s.name == "body");
        body.map_or(0, |s| s.vertices.len())
    };
    let (both, one, none) = (
        faces(""),
        faces("dims = { R1 = 0 }"),
        faces("dims = { R = 0, R1 = 0 }"),
    );
    assert!(both > one && one > none, "{both} {one} {none}");
}

/// FP-FAM-8.6: the height of a can is measured from its flange, not from the board.
#[test]
fn cans_are_as_high_as_registered() {
    for (id, low, high) in [
        ("TO-39-3", 6.10, 6.60),
        ("TO-205-AF", 4.07, 4.57),
        ("TO-46-3", 1.66, 2.15),
        ("TO-99-8", 4.20, 4.69),
        ("TO-100-10", 4.19, 4.70),
    ] {
        for (pick, want) in [(Pick::Min, low), (Pick::Max, high)] {
            let g = built_in(id, pick);
            let can = around(&g, "body")[1][2] - around(&g, "flange")[0][2];
            assert!((can - want).abs() < 0.011, "{id} {pick:?}: {can}");
        }
    }
}

/// FP-FAM-8.6: the tab is 45 degrees from pin 1 with two leads too, and as wide as registered.
#[test]
fn two_leads_of_a_can_are_diagonal() {
    let g = built_in("TO-18-2", Pick::Nom);
    let at = |k: usize| g.footprint.lands[k].center;
    assert!(near(at(0)[0].abs(), at(0)[1].abs()) && near(at(0)[0], -at(1)[0]));
    let tab = around(&g, "tab");
    assert!(near(tab[1][0] - tab[0][0], 1.04), "{tab:?}");
}

/// FP-NAME-2.2: names lead to the outline that has the sizes of the variation.
#[test]
fn names_lead_to_the_registered_variation() {
    for (name, id) in [
        ("TO-218AB", "TO-218-3"),
        ("TO-205AF", "TO-205-AF"),
        ("TO-247AC", "TO-247-AC"),
        ("TO-247AD", "TO-247-3"),
        ("TO-226AC", "TO-92-2"),
    ] {
        let found = footprint_tools::lookup::find(name).expect("a known name");
        assert_eq!(found[0].name, id, "{name}");
        assert!(jedec::find(id).is_some());
    }
}

/// FP-OUT-2.5: the rows of an outline are in order, and its leads fit its body.
#[test]
fn leads_of_every_dual_in_line_outline_fit_its_body() {
    let mut seen = 0;
    for o in jedec::all() {
        let Family::DualInLine { pins, .. } = o.family() else {
            continue;
        };
        let t = o.table();
        let nom = |s: &str| t.get(s).map_or(0.0, |v| v.nominal());
        for s in ["A", "A1", "A2", "b", "b1", "c", "D", "E1", "L"] {
            if let Some(v) = t.get(s) {
                let ordered = v.minimum() <= v.nominal() && v.nominal() <= v.maximum();
                assert!(ordered && v.minimum() > 0.0, "{} {s}: {v:?}", o.id);
            }
        }
        // Half leads at the ends have nothing of their wide part outside.
        let end = if t.get("b3").is_some() { "b" } else { "b1" };
        let span = nom("e") * (pins as f64 / 2.0 - 1.0) + nom(end);
        assert!(span < nom("D"), "{}: {span} of {}", o.id, nom("D"));
        assert!(
            nom("E1") < nom("eA") + 5.1 && nom("b") < nom("e"),
            "{}",
            o.id
        );
        seen += 1;
    }
    assert!(seen > 90, "{seen}");
}

/// FP-NAME-2.2: a pin count finds the shrink and side-brazed ones, and a variation its outline.
#[test]
fn kinds_of_dual_in_line_packages_are_found() {
    for (name, id) in [
        ("SDIP-24", "MS-019-AF"),
        ("SDIP-64", "MS-021-AA"),
        ("SBDIP-16", "MS-015-AC"),
        ("DIP-16", "DIP-16"),
        ("CDIP-28", "CDIP-28"),
        ("MS-001-BA", "DIP-8"),
        ("MO-036-AA", "CDIP-8"),
    ] {
        let found = footprint_tools::lookup::find(name).expect("a known name");
        assert_eq!(found[0].name, id, "{name}");
    }
}

/// FP-OUT-2.4: a zig-zag package of 19 leads has 20 positions, without the tenth.
#[test]
fn a_zip_can_lack_a_lead() {
    let g = built_in("ZIP-19", Pick::Nom);
    let ids: Vec<&str> = g.footprint.lands.iter().map(|l| l.number.as_str()).collect();
    assert_eq!((ids.len(), ids[8], ids[9]), (19, "9", "11"));
    let at = |k: usize| g.footprint.lands[k].center;
    assert!(near(at(9)[0] - at(8)[0], 2.54) && near(at(9)[1], at(8)[1]));
}

/// FP-NAME-2.2: diodes and small transistors go by the names of both standards.
#[test]
fn names_of_two_standards_mean_one_outline() {
    for (name, id) in [
        ("DO-204AA", "DO-7"),
        ("SC-40", "DO-35"),
        ("SC-39", "DO-15"),
        ("SC-43A", "TO-92"),
        ("DO-201AC", "DO-39"),
        ("MO-072-AB", "ZIP-20"),
    ] {
        let found = footprint_tools::lookup::find(name).expect("a known name");
        assert_eq!(found[0].name, id, "{name}");
    }
}
