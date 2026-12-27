//! Gull-wing outlines against the registered dimensions: `specs/FAMILIES.md` section 2,
//! `specs/MODELS.md` section 2 and `specs/OUTLINES.md`.

use std::collections::BTreeMap;

use footprint_tools::spec::Family;
use footprint_tools::{Generated, Pick, Spec, generate, jedec};

fn at(text: &str, pick: Pick) -> Generated {
    let spec = Spec::from_toml(text).expect("spec");
    generate(&spec, pick, &BTreeMap::new()).expect("package")
}

fn outline(id: &str, pick: Pick) -> Generated {
    at(&format!("jedec = \"{id}\"\n"), pick)
}

/// The lowest and the highest corner of the solids named `name`.
fn bounds(g: &Generated, name: &str) -> [[f64; 3]; 2] {
    let mut b = [[f64::MAX; 3], [f64::MIN; 3]];
    for v in (g.model.solids.iter().filter(|s| s.name == name)).flat_map(|s| &s.vertices) {
        for k in 0..3 {
            b[0][k] = b[0][k].min(v[k]);
            b[1][k] = b[1][k].max(v[k]);
        }
    }
    b
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.006
}

/// FP-FAM-2.10: the slug is flush with the ends of the body and shows in notches there.
#[test]
fn a_heat_slug_reaches_the_ends_of_the_body() {
    for (id, name) in [("HSOP-20", "pin_21"), ("HSOP-36-UP", "heatsink")] {
        for pick in Pick::ALL {
            let g = outline(id, pick);
            let (body, slug) = (bounds(&g, "body"), bounds(&g, name));
            assert!(near(slug[1][1], body[1][1]), "{id}: {slug:?} in {body:?}");
            let thick = slug[1][2] - slug[0][2];
            assert!((0.79..1.21).contains(&thick), "{id}: {thick} mm thick");
            let solid = g.model.solids.iter().find(|s| s.name == "body");
            let notch = (solid.expect("a body").vertices.iter())
                .filter(|v| near(v[0].abs(), 1.45) && near(v[1].abs(), body[1][1] - 1.1));
            assert_eq!(notch.count(), 12, "{id}: the corners of two notches");
        }
    }
}

/// FP-FAM-2.10: ends that no slug can have are refused.
#[test]
fn impossible_ends_of_a_slug_are_errors() {
    for rows in ["E4 = 7.0", "D4 = 3.2", "E4 = 0.0", "D4 = 0.0", "A4 = 0.0"] {
        let text = format!("jedec = \"HSOP-20\"\n\n[dims]\n{rows}\n");
        let spec = Spec::from_toml(&text).expect("spec");
        assert!(
            generate(&spec, Pick::Nom, &BTreeMap::new()).is_err(),
            "{rows}"
        );
    }
    let alone = "jedec = \"MS-012-AA\"\n\n[dims]\nE4 = 1.0\n";
    let spec = Spec::from_toml(alone).expect("spec");
    assert!(generate(&spec, Pick::Nom, &BTreeMap::new()).is_err());
}

/// FP-FAM-2.3: both halves of a quad flat pack lean 12 degrees, and leads leave at half its height.
#[test]
fn quad_bodies_lean_as_registered() {
    let g = outline("LQFP-48-7x7-0.5", Pick::Nom);
    let solid = g.model.solids.iter().find(|s| s.name == "body");
    let body = &solid.expect("a body").vertices;
    let edge = |z: f64| (body.iter().filter(|v| near(v[2], z))).fold(0.0, |m: f64, v| m.max(v[0]));
    let lean = |z: f64| ((edge(0.8) - edge(z)) / 0.7).atan().to_degrees();
    assert!((lean(1.5) - 12.0).abs() < 0.1 && (lean(0.1) - 12.0).abs() < 0.1);
    let lead = bounds(&g, "pin_1");
    assert!(near(lead[1][2], 0.8 + 0.145 / 2.0), "{lead:?}");
}

/// FP-OUT-2.4: pins 1 and 2 of the five-lead package are the pair, and 5 is across from 1.
#[test]
fn five_leads_are_numbered_from_the_pair() {
    let g = outline("MO-155-AA", Pick::Nom);
    let place = |n: &str| {
        let land = g.footprint.lands.iter().find(|l| l.number == n);
        land.expect("a land").center
    };
    assert!(place("1")[0] < 0.0 && place("2")[0] < 0.0 && place("4")[0] > 0.0);
    assert!(near(place("1")[1], 1.27) && near(place("5")[1], 1.27) && place("5")[0] > 0.0);
}

/// FP-OUT-1.3: bodies are as thick and stand as high as registered.
#[test]
fn registered_heights() {
    for (id, bottom, top) in [
        ("MO-119-AC", [0.10, 0.20, 0.30], [2.183, 2.435, 2.642]),
        (
            "PQFP-208-28x28-0.5",
            [0.25, 0.375, 0.5],
            [3.45, 3.775, 4.10],
        ),
        (
            "PQFP-240-32x32-0.5",
            [0.25, 0.375, 0.5],
            [3.45, 3.775, 4.10],
        ),
    ] {
        for (k, pick) in Pick::ALL.into_iter().enumerate() {
            let body = bounds(&outline(id, pick), "body");
            assert!(near(body[0][2], bottom[k]), "{id} {pick:?}: {body:?}");
            assert!(near(body[1][2], top[k]), "{id} {pick:?}: {body:?}");
        }
    }
}

/// FP-OUT-2.2: what no standard registers is called typical.
#[test]
fn unregistered_sizes_are_typical() {
    for (id, typical) in [
        ("HSOP-20", false),
        ("HSOP-20-UP", true),
        ("LQFP-128-14x14-0.4", true),
        ("LQFP-128-14x20-0.5", false),
        ("LQFP-208-28x28-0.5", false),
        ("TQFP-208-28x28-0.5", true),
    ] {
        let o = jedec::find(id).expect("an outline");
        assert_eq!(o.is_typical("D"), typical, "{id}");
        assert_eq!(o.standard.contains("typical"), typical, "{id}");
    }
}

/// FP-OUT-1.3: the rows of a two-row or four-sided package fit together, whatever they are read as.
#[test]
fn rows_of_leaded_outlines_fit_together() {
    let mut bad = Vec::new();
    for o in jedec::outlines() {
        let sides = match o.family() {
            Family::GullWingDual { pins } if pins > 2 => vec![(pins / 2, "D")],
            Family::GullWingQuad { pins_x, pins_y } => vec![(pins_x, "D1"), (pins_y, "E1")],
            _ => continue,
        };
        let table = o.table();
        let row = |s: &str| table.get(s).copied();
        for (n, body) in sides {
            let (Some(e), Some(b), Some(long)) = (row("e"), row("b"), row(body)) else {
                bad.push(format!("{}: a row is missing", o.id));
                continue;
            };
            if (n as f64 - 1.0) * e.nominal() + b.maximum() > long.maximum() + 0.001 {
                bad.push(format!("{}: the leads are wider than {body}", o.id));
            }
            if b.maximum() >= e.nominal() {
                bad.push(format!("{}: the leads touch", o.id));
            }
        }
        for (small, large) in [
            ("E1", "E"),
            ("D1", "D"),
            ("E2", "E1"),
            ("E3", "E1"),
            ("E4", "E2"),
        ] {
            let (Some(s), Some(l)) = (row(small), row(large)) else {
                continue;
            };
            if small != "E4" && s.maximum() >= l.minimum() || s.nominal() >= l.maximum() {
                bad.push(format!("{}: {small} is not less than {large}", o.id));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// FP-OUT-1.6: no two outlines with gull wings are the same package.
#[test]
fn no_leaded_outline_is_there_twice() {
    let gull = |o: &&jedec::Outline| {
        matches!(
            o.family(),
            Family::GullWingDual { .. } | Family::GullWingQuad { .. }
        )
    };
    let all: Vec<_> = jedec::outlines().iter().filter(gull).collect();
    let mut twice = Vec::new();
    for (k, o) in all.iter().enumerate() {
        for other in all.iter().skip(k + 1).filter(|x| o.is_same_package(x)) {
            twice.push(format!("{} and {}", o.id, other.id));
        }
    }
    assert!(twice.is_empty(), "{}", twice.join("\n"));
}

/// FP-FAM-2.10: a slug longer than the body stands out of its ends, as thick as registered.
#[test]
fn a_long_heat_slug_stands_out_of_the_body() {
    for (id, name, long, thick) in [
        ("MO-184-AA", "pin_11", 9.5, 1.3),
        ("MO-226-AA", "pin_13", 7.8, 0.8),
        ("MO-230-AA", "pin_21", 15.9, 1.3),
    ] {
        let g = outline(id, Pick::Nom);
        let (body, slug) = (bounds(&g, "body"), bounds(&g, name));
        assert!(near(slug[1][1] - slug[0][1], long), "{id}: {slug:?}");
        assert!(slug[1][1] > body[1][1] + 0.5, "{id}: {slug:?} in {body:?}");
        assert!(
            (slug[1][2] - slug[0][2] - thick).abs() < 0.03,
            "{id}: {slug:?}"
        );
    }
    let short = "jedec = \"MO-226-AA\"\n\n[dims]\nD5 = 6.0\n";
    let spec = Spec::from_toml(short).expect("spec");
    assert!(generate(&spec, Pick::Nom, &BTreeMap::new()).is_err());
}
