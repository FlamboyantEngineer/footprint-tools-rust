//! Surface-mount power packages against the sizes of their registrations.

use std::collections::BTreeMap;

use footprint_tools::solid::Solid;
use footprint_tools::{Pick, Spec, generate};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

fn solids(toml: &str, pick: Pick) -> Vec<Solid> {
    let spec = Spec::from_toml(toml).expect("the spec reads");
    let made = generate(&spec, pick, &BTreeMap::new()).expect("the package is made");
    made.model.solids
}

fn outline(id: &str, pick: Pick) -> Vec<Solid> {
    solids(&format!("jedec = '{id}'"), pick)
}

/// Lowest and highest corner of the solid called `name`.
fn bounds(solids: &[Solid], name: &str) -> [[f64; 3]; 2] {
    let s = solids.iter().find(|s| s.name == name);
    let points = &s.expect("a solid of that name").vertices;
    let end = |f: fn(f64, f64) -> f64, from: f64| {
        [0, 1, 2].map(|k| points.iter().fold(from, |m, p| f(m, p[k])))
    };
    [
        end(f64::min, f64::INFINITY),
        end(f64::max, f64::NEG_INFINITY),
    ]
}

fn size(solids: &[Solid], name: &str) -> [f64; 3] {
    let [lo, hi] = bounds(solids, name);
    [0, 1, 2].map(|k| hi[k] - lo[k])
}

fn near(value: f64, wanted: f64) {
    assert!((value - wanted).abs() < 0.011, "{value} is not {wanted}");
}

/// FP-FAM-7.9: a tab has its own thickness, and is level with the bottom of the body.
#[test]
fn tabs_are_as_thick_as_registered() {
    for (id, tab, thick) in [
        ("TO-252-3", "pin_2", [0.46, 0.675, 0.89]),
        ("TO-263-3", "pin_2", [1.14, 1.395, 1.65]),
        ("TO-263-7", "pin_8", [1.14, 1.395, 1.65]),
        ("TO-268-3", "pin_2", [1.45, 1.50, 1.60]),
        ("LFPAK-56", "pin_5", [0.24, 0.27, 0.30]),
        ("LFPAK-88", "pin_5", [0.45, 0.50, 0.55]),
        ("TOLL", "pin_9", [0.40, 0.50, 0.60]),
    ] {
        for (pick, wanted) in PICKS.into_iter().zip(thick) {
            let made = outline(id, pick);
            near(size(&made, tab)[2], wanted);
            let under = bounds(&made, "body")[0][2] - bounds(&made, tab)[0][2];
            assert!((0.0..0.17).contains(&under), "{id}: {under}");
        }
    }
}

/// FP-FAM-7.9: leads leave the body where the standards have their undersides.
#[test]
fn leads_leave_tabbed_bodies_high() {
    for (id, [least, most]) in [
        ("TO-252-3", [0.86, 1.14]),
        ("TO-263-3", [2.03, 2.79]),
        ("TO-268-3", [2.70, 2.90]),
    ] {
        let made = outline(id, Pick::Nom);
        let under = bounds(&made, "stub")[0][2];
        assert!((least..=most).contains(&under), "{id}: {under}");
    }
}

/// FP-FAM-7.9: the terminals of a TOLL lie flat under it, and its slug is wider outside the body.
#[test]
fn toll_has_flat_terminals() {
    for (pick, long) in PICKS.into_iter().zip([1.60, 1.90, 2.10]) {
        let made = outline("TOLL", pick);
        let [x, _, z] = size(&made, "pin_1");
        near(x, long);
        assert!(z <= 0.60 + 1e-9, "{z}");
        near(bounds(&made, "pin_9")[0][2], 0.0);
    }
    let made = outline("TOLL", Pick::Nom);
    near(size(&made, "pin_9")[1], 9.80);
    near(size(&made, "pin_9")[0], 6.66);
}

/// FP-FAM-7.9: a TO-277A shows its slug at both sides and narrower at the end.
#[test]
fn to_277_has_wings() {
    let made = outline("TO-277A", Pick::Nom);
    let tab = made.iter().find(|s| s.name == "pin_3").expect("a tab");
    near(size(&made, "pin_3")[1], 4.60);
    let tip = bounds(&made, "pin_3")[1][0];
    let end = (tab.vertices.iter()).filter(|p| tip - p[0] < 1e-6);
    near(2.0 * end.fold(0.0, |m: f64, p| m.max(p[1])), 2.05);
}

/// FP-FAM-7.9 and FP-BODY-2.1: the wide part of a lead and the stub of a cut one have the widths
/// of the rows, and a lead stays one closed solid.
#[test]
fn leads_have_shoulders() {
    for (pick, wide) in PICKS.into_iter().zip([1.14, 1.46, 1.78]) {
        let made = outline("TO-263-3", pick);
        near(size(&made, "pin_1")[1], wide);
        near(size(&made, "stub")[1], wide);
        let lead = made.iter().find(|s| s.name == "pin_1").expect("a lead");
        assert!(lead.is_closed(), "the edges of its faces do not meet");
    }
    let made = outline("TO-268-3", Pick::Nom);
    near(size(&made, "pin_1")[1], 1.30);
    near(size(&made, "stub")[1], 2.00);
}

/// FP-OUT-2.4: seven formed leads and a tab, and the form with a cut middle lead.
#[test]
fn to_263_with_seven_leads() {
    let made = outline("TO-263-7", Pick::Nom);
    assert!(made.iter().any(|s| s.name == "pin_4") && made.iter().any(|s| s.name == "pin_8"));
    assert!(made.iter().all(|s| s.name != "stub"));
    assert!((outline("TO-263-6", Pick::Nom).iter()).any(|s| s.name == "stub"));
}

/// FP-FAM-2.9: metal in the top and the lead height of the packages cooled from above.
#[test]
fn top_metal_follows_the_registrations() {
    for (id, metal, top) in [
        ("HDSOP-10-UP", [10.60, 5.32], 1.50),
        ("HDSOP-22-UP", [9.33, 13.20], 1.50),
        ("HDSOP-16-UP", [5.67, 9.46], 1.62),
    ] {
        let made = outline(id, Pick::Nom);
        let [x, y, _] = size(&made, "heatsink");
        near(x, metal[0]);
        near(y, metal[1]);
        let high = bounds(&made, "pin_1")[1][2];
        assert!((high - top).abs() < 0.08, "{id}: {high}");
    }
}

/// FP-FAM-2.1: a body is no lower than the minimum of `A`, when there is one.
#[test]
fn bodies_keep_the_least_height() {
    let rows = |a: &str| {
        format!(
            "family = {{ type = 'gull_wing_dual', pins = 8 }}\n[dims]\ne = 1.27\nb = 0.4\nL = 0.6\n\
             E = 6\nE1 = 4\nD = 5\nA = {a}\nA1 = [0.1, 0.2]\nA2 = [1.2, 1.5]\n"
        )
    };
    near(
        bounds(&solids(&rows("[1.4, 1.7]"), Pick::Min), "body")[1][2],
        1.40,
    );
    near(
        bounds(&solids(&rows("'1.7 MAX'"), Pick::Min), "body")[1][2],
        1.30,
    );
}

/// FP-FAM-7.9: a tab as thick as the body, and rows below nothing, are errors.
#[test]
fn impossible_tabs_are_refused() {
    for row in ["c2 = 5", "b3 = 0", "L2 = -1", "b2 = 0", "D4 = 0", "b5 = -1"] {
        let spec = Spec::from_toml(&format!("jedec = 'TO-263-3'\n[dims]\n{row}\n"));
        let made = generate(&spec.expect("it reads"), Pick::Nom, &BTreeMap::new());
        assert!(made.is_err(), "{row}");
    }
}

/// FP-OUT-2.4: leads that are not on the pitch, or are wider than the others, stand where registered.
#[test]
fn uneven_leads_stand_where_registered() {
    let middle = |made: &[Solid], name: &str| {
        let [lo, hi] = bounds(made, name);
        f64::midpoint(lo[1], hi[1])
    };
    let made = outline("MO-319", Pick::Nom);
    for (name, y) in [
        ("pin_1", 2.75),
        ("pin_2", 1.45),
        ("pin_4", -1.15),
        ("pin_5", -2.75),
    ] {
        near(middle(&made, name), y);
    }
    let made = outline("SC-97", Pick::Nom);
    for (name, y, wide) in [
        ("pin_1", 3.5, 1.0),
        ("pin_2", 1.5, 1.0),
        ("pin_3", -2.0, 3.6),
    ] {
        near(middle(&made, name), y);
        near(size(&made, name)[1], wide);
    }
}

/// FP-OUT-2.4: the outlines by registration have its span, height, and number of leads.
#[test]
fn registered_power_packages_have_their_sizes() {
    for (id, leads, span, high) in [
        ("TO-252-AC", 2, 9.655, 1.905),
        ("TO-252-AE", 2, 9.0, 1.30),
        ("TO-263-AA", 3, 15.245, 4.445),
        ("TO-263-CB", 6, 15.245, 4.445),
        ("TO-278-AC", 2, 5.20, 1.00),
        ("TO-278-BB", 2, 7.90, 1.00),
        ("MO-169-AE", 15, 16.00, 4.49),
        ("MO-169-BD", 9, 11.18, 1.90),
        ("MO-235-AC", 4, 6.00, 0.70),
        ("MO-306-AA", 7, 9.70, 2.30),
        ("MO-327-BB", 7, 11.70, 2.40),
        ("SC-98AB", 4, 9.60, 2.525),
        ("HSSOP-10-UP", 10, 7.68, 1.35),
        ("HDSOP-22-AC-UP", 22, 20.96, 2.30),
    ] {
        let made = outline(id, Pick::Nom);
        let pins = made.iter().filter(|s| s.name.starts_with("pin_"));
        let tabs = usize::from(!id.starts_with('H'));
        assert_eq!(
            pins.clone().filter(|s| s.name != "pin_1_mark").count(),
            leads + tabs,
            "{id}"
        );
        let ends = pins.map(|s| bounds(&made, &s.name));
        let (lo, hi) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), b| {
            (lo.min(b[0][0]), hi.max(b[1][0]))
        });
        near(hi - lo, span);
        near(bounds(&made, "body")[1][2], high);
    }
}
