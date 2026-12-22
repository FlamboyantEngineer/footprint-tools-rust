//! Colours of parts that do not read.

use std::collections::BTreeMap;

use footprint_tools::spec::Color;
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with, parts};

fn generate(text: &str) -> Generated {
    let spec = Spec::from_toml(text).expect("a spec");
    generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default()).expect("generates")
}

/// FP-SUP-3.5
#[test]
fn a_color_that_does_not_read_is_refused() {
    let mut model = generate("jedec = 'SOT-23'").model;
    let mut paint = |c: Color| {
        let colors = BTreeMap::from([("body".to_owned(), c)]);
        parts::color_model(&mut model, &colors)
    };
    for hex in [
        "#+f0000", "+f0000", "##ff0000", "#fff", "", "#", "reddish", "#ff00000",
    ] {
        paint(Color::Hex(hex.into())).expect_err(hex);
    }
    for c in [
        &[255.0, 0.0, 0.0][..],
        &[-1.0, 0.0, 0.0],
        &[0.1, 0.2, 0.3, 5.0],
        &[f32::NAN, 0.0, 0.0],
        &[0.0, 0.0],
    ] {
        paint(Color::Components(c.to_vec())).expect_err("no such colour");
    }
    for c in [
        Color::Hex("#ff0000".into()),
        Color::Hex("FF0000".into()),
        Color::Components(vec![1.0, 0.0, 0.0]),
        Color::Components(vec![1.0, 0.0, 0.0, 1.0]),
    ] {
        paint(c).expect("a colour");
    }
}
