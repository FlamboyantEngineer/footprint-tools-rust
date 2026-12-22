//! Rules of the pin map, the pads and the exports that a spec author relies on.

use std::collections::BTreeMap;

use ecad_model::board::PadShape;
use footprint_tools::package::LandShape;
use footprint_tools::{Error, Generated, Pick, Spec, ecad, export, generate};

fn make(text: &str) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, Pick::Nom, &BTreeMap::new())
}

/// The message of a spec that must not generate.
fn refused(text: &str) -> String {
    match make(text) {
        Err(Error::Invalid(m) | Error::Parse(m)) => m,
        Err(e) => panic!("{text}: {e}"),
        Ok(g) => panic!("{text}: made {}", g.footprint.name),
    }
}

const CUSTOM: &str = "family = { type = \"custom\" }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n";

fn pad(number: &str, more: &str) -> String {
    format!("[[pins.extra]]\nnumber = \"{number}\"\nsize = [1.0, 1.0]\n{more}\n")
}

#[test]
fn a_stated_corner_radius_reaches_the_board() {
    let radius = |text: &str, number: &str| {
        let g = make(text).expect("generates");
        let land = g.footprint.lands.iter().find(|l| l.number == number);
        match ecad::pads(land.expect("the land"))[0].shape {
            PadShape::RoundRect { corner_radius } => corner_radius,
            ref s => panic!("{s:?}"),
        }
    };
    let qfn = "jedec = \"QFN-32-5x5-0.5\"\n";
    assert_eq!(
        radius(&format!("{qfn}[pins.exposed]\nradius = 0.4"), "33"),
        400_000
    );
    let two =
        |more: &str| format!("{CUSTOM}[[pins.extra]]\nnumber = \"1\"\nsize = [2.0, 2.0]\n{more}");
    assert_eq!(radius(&two("radius = 0.4"), "1"), 400_000);
    // Nothing stated: a quarter of the shorter side, 0.25 mm at most.
    assert_eq!(radius(&two(""), "1"), 250_000);
    assert_eq!(radius(&two("shape = \"roundrect\""), "1"), 250_000);
    assert_eq!(radius(qfn, "33"), 250_000);
    let wide = "jedec = \"MS-012-AA\"\n[pins.overrides]\n1 = { size = [2.0, 2.0] }";
    assert_eq!(radius(wide, "1"), 250_000);
    let g = make(&format!("{qfn}[pins.exposed]\npaste_grid = [1, 1]")).expect("generates");
    let ep = g.footprint.lands.last().expect("the pad");
    let window = ep.opening(&ep.paste.as_ref().expect("a window")[0]);
    assert!(
        matches!(window.shape, LandShape::RoundRect(k) if (k * window.size[0] - 0.25).abs() < 1e-9),
        "{window:?}"
    );
}

#[test]
fn the_exposed_pad_of_a_custom_package_follows_its_pads() {
    let numbers = |pads: &[&str], more: &str| -> Vec<String> {
        let pads: String = pads.iter().map(|n| pad(n, "at = [2.0, 0.0]")).collect();
        let text =
            format!("{CUSTOM}{more}\n{pads}").replace("E = 5.0", "E = 5.0, D2 = 2.0, E2 = 2.0");
        let g = make(&text).expect("generates");
        g.footprint.lands.iter().map(|l| l.number.clone()).collect()
    };
    assert_eq!(numbers(&["1", "2"], ""), ["1", "2", "3"]);
    assert_eq!(numbers(&["1", "7"], ""), ["1", "7", "8"]);
    assert_eq!(numbers(&["A", "K"], ""), ["A", "K", "3"]);
    assert_eq!(numbers(&["1"], "pins.exposed.number = \"EP\""), ["1", "EP"]);
}

#[test]
fn a_position_is_missing_or_merged_only_where_it_is() {
    let soic = "jedec = \"MS-012-AA\"\n[pins]\n";
    assert!(refused(&format!("{soic}missing = [\"9\"]")).contains("\"9\""));
    let twice = "merge = [{ pins = [\"5\", \"6\"] }, { pins = [\"6\", \"7\"] }]";
    assert!(refused(&format!("{soic}{twice}")).contains("\"6\""));
    let bga = "jedec = \"BGA-64-5x5-0.5\"\n[pins]\n";
    assert!(make(&format!("{bga}missing = [\"C3:F6\", \"A1\"]")).is_ok());
    assert!(refused(&format!("{bga}missing = [\"W30:Y31\"]")).contains("W30:Y31"));
}

#[test]
fn units_are_for_the_dimension_table_only() {
    let mil =
        "units = \"mil\"\nfamily = { type = \"custom\" }\ndims = { A = 40, D = 200, E = 200 }\n";
    let g = make(&format!("{mil}{}", pad("1", "at = [2.0, 0.0]"))).expect("generates");
    assert!((g.package.body.x - 5.08).abs() < 1e-9);
    let l = &g.footprint.lands[0];
    assert_eq!((l.center, l.size), ([2.0, 0.0], [1.0, 1.0]));
}

#[test]
fn the_height_is_that_of_the_highest_part_at_its_maximum() {
    for (text, height) in [
        ("jedec = \"0603\"", 0.55),
        ("jedec = \"MS-012-AA\"", 1.75),
        ("jedec = \"QFN-32-5x5-0.5\"", 1.0),
    ] {
        for pick in Pick::ALL {
            let spec = Spec::from_toml(text).expect("a spec");
            let g = generate(&spec, pick, &BTreeMap::new()).expect("generates");
            assert!(
                (g.footprint.height - height).abs() < 1e-9,
                "{text}: {}",
                g.footprint.height
            );
        }
    }
}

#[test]
fn exports_of_holes_and_of_nothing() {
    let holes = "[footprint]\nholes = [{ at = [1.5, 2.0], diameter = 0.94 }]";
    let g = make(&format!("{CUSTOM}{holes}\n{}", pad("1", ""))).expect("generates");
    let svg = export::svg::write(&g.footprint);
    assert!(
        svg.contains("cx=\"1.5000\" cy=\"-2.0000\" r=\"0.4700\""),
        "{svg}"
    );

    let glb = export::glb::write(&footprint_tools::Model::default(), "empty");
    let length = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + length]).expect("JSON");
    // glTF forbids empty arrays and an empty buffer.
    for key in ["meshes", "materials", "accessors", "bufferViews", "buffers"] {
        assert!(doc.get(key).is_none(), "{key}: {doc}");
    }
    assert!(doc["nodes"][0].get("children").is_none(), "{doc}");
    assert_eq!(glb.len(), 20 + length);
}
