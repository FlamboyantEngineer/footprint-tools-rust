//! Dimension tables with the captions, footnotes and page words that datasheets print.

use std::collections::BTreeMap;

use footprint_tools::dim::Unit;
use footprint_tools::table::{Extracted, Page, extract};
use footprint_tools::{Pick, generate};

const TABLE: &str = " DIM  MIN   NOM   MAX
 A    0.80  0.90  1.00
 D    4.90  5.00  5.10
 E    4.90  5.00  5.10
 e          0.50
 L    0.30  0.40  0.50
";

fn read(text: &str) -> Extracted {
    extract(&[Page::from_text(1, text)]).expect("a table")
}

#[test]
fn captions_name_millimetres() {
    for caption in [
        "DIMENSIONS IN MILLIMETERS",
        "Dimensions in mm",
        "All dimensions in millimeters",
        "Dimensions are in millimeters.",
        "(in millimeters)",
    ] {
        let found = read(&format!(
            "QFN-32\n{caption}\n{TABLE} b    0.18  0.25  0.30\n"
        ));
        assert_eq!(found.unit, Unit::Mm, "{caption}: {:?}", found.notes);
        assert_eq!(found.table().get("e").unwrap().nominal(), 0.5, "{caption}");
        let (spec, _) = footprint_tools::table::draft_spec(&found, "x");
        let made = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        assert_eq!(made.footprint.name, "QFN50P500X500X100-32N", "{caption}");
    }
    // On the header line itself.
    let found = read(&format!("QFN-32\nDIMENSIONS IN MILLIMETERS{TABLE}"));
    assert_eq!(found.unit, Unit::Mm);
}

#[test]
fn a_column_or_a_bracket_names_inches() {
    let rows = " DIM  MIN    NOM    MAX
 A    0.031  0.035  0.039
 E    0.193  0.197  0.201
 e           0.020
";
    for caption in [
        "            IN",
        "(in)",
        "Units: in",
        "UNITS IN",
        "DIMENSIONS IN INCHES",
    ] {
        let found = read(&format!("{caption}\n{rows}"));
        assert_eq!(found.unit, Unit::In, "{caption}: {:?}", found.notes);
    }
}

#[test]
fn two_columns_of_units_keep_their_own() {
    let found = read(
        "              IN          |          MM
 DIM   MIN    NOM    MAX  |  MIN   NOM   MAX
 A     0.031  0.035  0.039   0.80  0.90  1.00
 E     0.193  0.197  0.201   4.90  5.00  5.10
 e            0.020                0.50
",
    );
    assert_eq!(found.unit, Unit::Mm);
    assert_eq!(found.table().get("A").unwrap().max, Some(1.00));
    // The left group alone, with the unit over it.
    let found = read(
        "              MM          |          IN
 DIM   MIN    NOM    MAX  |  MIN   NOM   MAX
 A     0.80   0.90   1.00    0.031 0.035 0.039
 E     4.90   5.00   5.10    0.193 0.197 0.201
",
    );
    assert_eq!(found.unit, Unit::Mm);
    assert_eq!(found.table().get("A").unwrap().max, Some(1.00));
}

#[test]
fn an_unlikely_pitch_is_noted() {
    let noted = |f: &Extracted| f.notes.iter().any(|n| n.contains("check the unit"));
    assert!(noted(&read(&format!("(INCHES)\n{TABLE}"))));
    assert!(!noted(&read(&format!("(MM)\n{TABLE}"))));
}
