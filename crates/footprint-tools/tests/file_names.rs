//! The name of a footprint is also the name of its file in a KiCad library.

use std::collections::BTreeMap;

use footprint_tools::{Pick, Settings, Spec, ecad, generate_with, ipc::Density};

/// FP-ART-2.1
#[test]
fn a_name_cannot_lead_out_of_the_library() {
    let made = |name: &str, density| {
        let spec = Spec {
            name: name.to_owned(),
            jedec: Some("MS-012-AA".to_owned()),
            ..Spec::default()
        };
        let settings = Settings {
            density,
            ..Settings::default()
        };
        generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings).expect("generates")
    };
    for (given, name) in [
        ("SOIC-8/N", "SOIC-8_N"),
        ("../../x", ".._.._x"),
        ("C:\\x", "C__x"),
        (" LM358_SOIC+EP.1 ", "LM358_SOIC+EP.1"),
        ("  ", "SOIC127P600X175-8N"),
    ] {
        let g = made(given, Density::B);
        assert_eq!(g.footprint.name, name);
        assert_eq!(ecad::library_board(&g).components[0].footprint, name);
    }
    assert_eq!(made("A/B", Density::A).footprint.name, "A_B_DensityA");
    // What is printed on the part is no file name.
    assert_eq!(made("A/B", Density::B).values["part"], "A/B");
}
