//! Crystals of black ceramic under a ceramic lid that glass seals (spec FP-FAM-7.17).

use std::collections::BTreeMap;

use footprint_tools::solid::{Material, Solid};
use footprint_tools::spec::{Form, Naming};
use footprint_tools::{Error, Generated, Pick, Settings, Spec, generate, lookup};

const DRAWING: &str = include_str!("../../../../examples/specs/crystal-ceramic-lid.toml");
const OUTLINES: [&str; 3] = ["XTAL-5032-2", "XTAL-6035-2", "XTAL-8045-2"];

fn tried(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

fn made(text: &str) -> Generated {
    tried(text, Pick::Nom).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn solid<'a>(g: &'a Generated, name: &str) -> &'a Solid {
    let found = g.model.solids.iter().find(|s| s.name == name);
    found.unwrap_or_else(|| panic!("no {name}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The lands and the sizes are those of the drawing.
#[test]
fn a_crystal_is_as_its_datasheet_draws_it() {
    let g = made(DRAWING);
    let lands: Vec<_> = (g.footprint.lands.iter())
        .map(|l| (l.number.as_str(), l.center, l.size))
        .collect();
    assert_eq!(lands.len(), 2);
    for ((number, center, size), (id, x)) in lands.into_iter().zip([("1", -1.85), ("2", 1.85)]) {
        assert_eq!(number, id);
        assert!(near(center[0], x) && near(center[1], 0.0), "{center:?}");
        assert!(near(size[0], 1.7) && near(size[1], 2.4), "{size:?}");
    }
    let (lo, hi) = solid(&g, "body").bounds();
    assert!(near(hi[0] - lo[0], 5.0) && near(hi[1] - lo[1], 3.2));
    assert!(near(solid(&g, "lid").bounds().1[2], 1.2));

    // Metal 1.3 mm long and 2 mm wide under it, and 0.5 mm up its end, 1 mm wide.
    let pin: Vec<&Solid> = (g.model.solids.iter())
        .filter(|s| s.name == "pin_1")
        .collect();
    let [plate, lining] = pin[..] else {
        panic!("{} pieces", pin.len());
    };
    let (lo, hi) = plate.bounds();
    assert!(near(lo[0], -2.5) && near(hi[0], -1.2), "{lo:?} {hi:?}");
    assert!(near(hi[1] - lo[1], 2.0));
    let (lo, hi) = lining.bounds();
    assert!(
        near(hi[2], 0.5) && near(hi[1] - lo[1], 1.0),
        "{lo:?} {hi:?}"
    );
}

/// The lid is ceramic of the colour of the base, smaller than it, on glass of another colour.
#[test]
fn the_lid_is_ceramic_on_glass() {
    for id in OUTLINES {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = tried(&format!("jedec = \"{id}\""), pick).expect(id);
            let [body, seam, lid] = ["body", "seam", "lid"].map(|name| solid(&g, name));
            assert!(
                [body, seam, lid]
                    .iter()
                    .all(|s| s.material == Material::Body)
            );
            assert_eq!(body.color, lid.color, "{id}");
            assert_ne!(seam.color, lid.color, "{id}");
            for k in 0..2 {
                assert!(lid.bounds().1[k] < seam.bounds().1[k], "{id}");
                assert!(seam.bounds().1[k] < body.bounds().1[k], "{id}");
            }
            // One on another.
            assert!(near(body.bounds().1[2], seam.bounds().0[2]), "{id}");
            assert!(near(seam.bounds().1[2], lid.bounds().0[2]), "{id}");
        }
    }
    let red = made("jedec = \"XTAL-5032-2\"\n[body]\ncolor = \"#ff0000\"");
    for name in ["body", "lid"] {
        assert_eq!(solid(&red, name).color, [1.0, 0.0, 0.0, 1.0], "{name}");
    }
}

/// With four terminals, and as an oscillator, the lid is ceramic too, and the corners stay gold.
#[test]
fn four_terminals_have_the_lid_too() {
    for id in ["XTAL-5032-4", "OSC-7050-4"] {
        let g = made(&format!("jedec = \"{id}\"\n[body]\nform = \"ceramic_lid\""));
        assert_eq!(g.footprint.lands.len(), 4, "{id}");
        assert_eq!(solid(&g, "lid").material, Material::Body, "{id}");
        assert_eq!(solid(&g, "corner_1").material, Material::Metal, "{id}");
        let usual = made(&format!("jedec = \"{id}\""));
        assert_eq!(solid(&usual, "lid").material, Material::Metal, "{id}");
    }
}

/// FP-BODY-7.21: the quartz is in the hollow under the lid.
#[test]
fn the_quartz_is_under_the_lid() {
    for id in OUTLINES {
        let g = made(&format!("jedec = \"{id}\"\n[inside]"));
        let (quartz, lid) = (solid(&g, "quartz").bounds(), solid(&g, "lid").bounds());
        assert!(quartz.1[2] < lid.0[2], "{id}");
        assert!((0..2).all(|k| quartz.1[k] < lid.1[k]), "{id}");
    }
}

/// Metal that does not fit on the ends, and the form on another part, are refused.
#[test]
fn what_does_not_fit_is_refused() {
    let with = |rows: &str| format!("jedec = \"XTAL-5032-2\"\n[dims]\n{rows}");
    for (rows, says) in [("b3 = 2.2", "b3"), ("T = 0.9", "T 0.90")] {
        let error = tried(&with(rows), Pick::Nom).expect_err(rows).to_string();
        assert!(error.contains(says), "{error}");
    }
    let text = "jedec = \"2X0603\"\n[body]\nform = \"ceramic_lid\"";
    let error = tried(text, Pick::Nom).expect_err("an array").to_string();
    assert!(error.contains("body.form"), "{error}");
    let rows: Vec<&str> = Form::CeramicLid.rows().iter().map(|r| r.symbol).collect();
    assert_eq!(rows, ["b3", "T"]);
}

/// KiCad's names of these packages are those that the lookup finds them by.
#[test]
fn names_find_them() {
    let settings = Settings {
        naming: Naming::Kicad,
        ..Settings::default()
    };
    for (id, name) in [
        ("XTAL-5032-2", "Crystal_SMD_5032-2Pin_5.0x3.2mm"),
        ("XTAL-6035-2", "Crystal_SMD_6035-2Pin_6.0x3.5mm"),
        ("XTAL-8045-2", "Crystal_SMD_8045-2Pin_8.0x4.5mm"),
    ] {
        let spec = Spec::from_toml(&format!("jedec = \"{id}\"")).expect(id);
        let g = footprint_tools::generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings);
        assert_eq!(g.expect(id).footprint.name, name);
        let found = lookup::find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let first = found.first().and_then(|c| c.spec.jedec.as_deref());
        assert_eq!(first, Some(id));
    }
}
