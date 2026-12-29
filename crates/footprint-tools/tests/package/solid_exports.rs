//! Corner cases of the STEP and SVG writers (FP-FILE-1.2, FP-FILE-2.4).

use crate::common::{make, outline_at};
use footprint_tools::export::step::{self, StepInfo};
use footprint_tools::export::svg;
use footprint_tools::solid::{Material, Plating, Solid};
use footprint_tools::{Model, Pick};

fn step_of(m: &Model) -> String {
    step::write(m, &StepInfo::default())
}

/// FP-FILE-1.9. Leads on opposite sides, balls, rectangular lands and end caps.
#[test]
fn repeated_pins_have_one_definition_and_keep_their_names() {
    for (id, count, extra) in [
        ("MS-012-AA", 8, 0),
        ("LQFP-48-7x7-0.5", 48, 0),
        ("BGA-64-5x5-0.5", 64, 0),
        ("QFN-32-5x5-0.5", 32, 1),
        ("SIP-9", 9, 0),
        ("0603", 2, 0),
    ] {
        for pick in Pick::ALL {
            let m = outline_at(id, pick).model;
            let step = step_of(&m);
            let flat = step::write_flat(&m, &StepInfo::default());
            let pins = |s: &str| s.matches("MANIFOLD_SOLID_BREP('pin_").count();
            assert_eq!(pins(&flat), count + extra, "{id} {pick:?}");
            assert_eq!(pins(&step), 1 + extra, "{id} {pick:?}");
            assert_eq!(
                step.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(),
                count + 1
            );
            for s in &m.solids {
                assert!(step.contains(&format!("'{}'", s.name)), "{id} {}", s.name);
            }
            assert!(step.len() < flat.len(), "{id} {pick:?}");
            assert_eq!(step, step_of(&m), "{id} {pick:?}");
        }
    }
}

/// FP-FILE-1.9. A common outline alone cannot identify a part or its finish.
#[test]
fn different_shapes_colors_and_platings_stay_distinct() {
    let pin = |n, x| {
        Solid::cuboid(
            &format!("pin_{n}"),
            [1.0; 4],
            Material::Metal,
            [x, 0.0, 0.0],
            [x + 1.0, 1.0, 1.0],
        )
    };
    let mut m = Model::default();
    m.solids.push(pin(1, 0.0));
    let mut tinted = pin(2, 2.0);
    tinted.color[3] = 0.5;
    m.solids.push(tinted);
    let mut plated = pin(3, 4.0);
    plated.plating = Some(Plating::MATTE_TIN);
    m.solids.push(plated);
    m.solids.push(Solid::cylinder(
        "pin_4",
        [1.0; 4],
        Material::Metal,
        [6.5, 0.5, 0.0],
        0.5,
        1.0,
        16,
    ));
    assert_eq!(step_of(&m), step::write_flat(&m, &StepInfo::default()));
    m.solids.push(pin(5, 8.0));
    let step = step_of(&m);
    assert_eq!(step.matches("MANIFOLD_SOLID_BREP(").count(), 4);
    assert!(step.contains("SURFACE_STYLE_TRANSPARENT(0.5)"));
    assert!(step.contains("COLOUR_RGB('matte-tin'"));
    assert!(step.contains("CYLINDRICAL_SURFACE("));
    assert!(step.contains("'pin_5'"));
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
