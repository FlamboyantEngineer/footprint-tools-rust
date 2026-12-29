//! Corner cases of the STEP and SVG writers (FP-FILE-1.2, FP-FILE-2.4).

use std::collections::BTreeMap;

use footprint_tools::export::step::{self, StepInfo};
use footprint_tools::export::svg;
use footprint_tools::{Generated, Model, Pick, Spec, generate};

fn make(text: &str) -> Generated {
    generate(
        &Spec::from_toml(text).expect("spec"),
        Pick::Nom,
        &BTreeMap::new(),
    )
    .expect("generates")
}

fn step_of(m: &Model) -> String {
    step::write(m, &StepInfo::default())
}

#[test]
fn a_transparent_colour_is_transparent_in_step() {
    let clear = step_of(&make("jedec = 'MS-012-AA'\nbody.color = [0.1, 0.1, 0.1, 0.25]").model);
    assert_eq!(clear.matches("SURFACE_STYLE_TRANSPARENT(0.75)").count(), 1);
    assert_eq!(
        clear
            .matches("SURFACE_STYLE_RENDERING_WITH_PROPERTIES(.NORMAL_SHADING.,#")
            .count(),
        1
    );
    let opaque = step_of(&make("jedec = 'MS-012-AA'").model);
    assert!(!opaque.contains("TRANSPARENT"));
}

#[test]
fn an_empty_model_has_no_empty_presentation() {
    let s = step_of(&Model::default());
    assert!(!s.contains("PRESENTATION_REPRESENTATION"), "{s}");
    assert!(s.ends_with("END-ISO-10303-21;\n"));
    let s = step_of(&make("jedec = '0603'").model);
    assert_eq!(s.matches("PRESENTATION_REPRESENTATION('',(#").count(), 1);
}

#[test]
fn characters_xml_forbids_are_replaced_in_the_drawing() {
    let mut g = make("jedec = '0603'");
    g.footprint.name = "a\u{1}b\tc<\u{ffff}".into();
    g.footprint.lands[0].number = "1\u{1f}".into();
    let s = svg::write(&g.footprint);
    assert!(s.contains("a\u{fffd}b\tc&lt;\u{fffd}"), "{s}");
    assert!(s.contains(">1\u{fffd}<"), "{s}");
    assert!(
        s.chars()
            .all(|c| c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}') || "\t\n\r".contains(c)),
        "{s}"
    );
}
