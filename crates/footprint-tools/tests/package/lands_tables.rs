//! Dimension tables with the captions, footnotes and page words that datasheets print.

use std::collections::BTreeMap;

use footprint_tools::dim::Unit;
use footprint_tools::spec::Family;
use footprint_tools::table::{Extracted, Page, draft_spec, extract};
use footprint_tools::{Dim, Pick, generate};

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
        let (spec, _) = draft_spec(&found, "x");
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
    let noted = |f: &Extracted| f.notes.iter().any(|n| n.message.contains("check the unit"));
    assert!(noted(&read(&format!("(INCHES)\n{TABLE}"))));
    assert!(!noted(&read(&format!("(MM)\n{TABLE}"))));
}

#[test]
fn footnotes_tolerances_and_unreadable_cells_keep_the_rest_of_a_row() {
    let row = |cells: &str| {
        let found = read(&format!("QFN-32 mm\n{TABLE} b    {cells}\n"));
        let b = found.table().get("b").copied();
        let notes: Vec<String> = (found.notes.into_iter())
            .map(|n| n.message)
            .filter(|n| n.starts_with("row b"))
            .collect();
        (b, notes)
    };
    let all = Some(Dim::new(0.18, 0.25, 0.30));
    for cells in [
        "0.18  0.25  0.30",
        "0.18  0.25⁴ 0.30",
        "0.18  0.25* 0.30",
        "0.18 0.25(4) 0.30",
        "0.18  0.25  0.30   see note 3",
        "0.18  0.25  0.30 mm",
    ] {
        assert_eq!(row(cells), (all, vec![]), "{cells}");
    }
    let (b, notes) = row("0.18  N/A   0.30");
    assert_eq!((b, notes), (Some(Dim::range(0.18, 0.30)), vec![]));
    for cells in ["0.18  0.2S  0.30", "0.18  TBD   0.30"] {
        let (b, notes) = row(cells);
        assert_eq!(b, Some(Dim::range(0.18, 0.30)), "{cells}");
        assert_eq!(notes.len(), 1, "{cells}: {notes:?}");
    }
    // The first cell, or the only one, is the unreadable one.
    let (b, notes) = row("0.1B  0.25  0.30");
    assert_eq!((b.unwrap().nom, b.unwrap().max), (Some(0.25), Some(0.30)));
    assert_eq!(notes, ["row b: could not read \"0.1B\""]);
    let (b, notes) = row("      0.2S");
    assert_eq!(b, None);
    assert_eq!(notes, ["row b: could not read \"0.2S\""]);
    for cells in [
        "      0.25  ±0.05",
        "      0.25±0.05",
        "      0.25 ± 0.05",
        "      0.25 +/- 0.05",
    ] {
        let (b, notes) = row(cells);
        let b = b.unwrap();
        let near = |a: Option<f64>, v: f64| (a.unwrap() - v).abs() < 1e-9;
        assert!(
            near(b.min, 0.20) && near(b.nom, 0.25) && near(b.max, 0.30),
            "{cells}: {b}"
        );
        assert_eq!(notes, Vec::<String>::new(), "{cells}");
    }
}

#[test]
fn tolerances_read_without_a_header() {
    let found = read(
        "SOIC-8 millimeters\nA 0.90 ±0.10\nE 6.00 ±0.20\ne 1.27 BSC\nL 0.40 0.60 1.00\nb 0.31 0.51\n",
    );
    let t = found.table();
    assert!((t.get("A").unwrap().maximum() - 1.0).abs() < 1e-9);
    assert!((t.get("E").unwrap().minimum() - 5.8).abs() < 1e-9);
    assert_eq!(t.get("e"), Some(&Dim::basic(1.27)));
    assert_eq!(t.get("L"), Some(&Dim::new(0.40, 0.60, 1.00)));
    assert_eq!(t.get("b"), Some(&Dim::range(0.31, 0.51)));
}

#[test]
fn text_of_two_units_or_with_a_decimal_comma_is_refused() {
    for text in [
        "0.069 MAX 1.75",
        "0.069 MAX 1.75 MAX",
        "0.020 BSC 0.50",
        "0.020 BSC 0.50 BSC",
        "1,27 BSC",
        "1,75 MAX",
        "0,8 0,9 1,0",
        "0.90 ±0.10mm",
        "0.90 ±",
        "0.90 ± 0.10 0.2",
        "0.80 0.90 ±0.10",
        "0.90 ±-0.10",
        "0.80 0.90 1.00 1.10",
        "0.031 0.035 0.039 0.80 0.90 1.00",
        "1.00 MAX 0.80 MIN",
    ] {
        assert_eq!(Dim::parse(text), None, "{text}");
    }
    for (text, dim) in [
        ("0.80 MIN 1.00 MAX", Dim::range(0.8, 1.0)),
        ("0.80 MIN 0.90 NOM 1.00 MAX", Dim::new(0.8, 0.9, 1.0)),
        ("0.8,0.9,1.0", Dim::new(0.8, 0.9, 1.0)),
        ("0.8, 0.9, 1", Dim::new(0.8, 0.9, 1.0)),
        ("8, 10", Dim::range(8.0, 10.0)),
        ("- - 1.75 MAX", Dim::max_only(1.75)),
        ("0.90 TYP", Dim::basic(0.9)),
    ] {
        assert_eq!(Dim::parse(text), Some(dim), "{text}");
    }
}

const SMALL: &str = " MM  MIN   NOM   MAX
 A   0.80  0.90  1.00
 b   0.18  0.25  0.30
 D   1.90  2.00  2.10
 E   2.00  2.10  2.20
 E1  1.20  1.25  1.30
 e         0.65
 L   0.30  0.40  0.50
";

#[test]
fn a_family_keyword_is_a_word_of_its_own() {
    let dual = Some(Family::GullWingDual { pins: 8 });
    let son = Some(Family::NoLeadDual { pins: 8 });
    for (title, family) in [
        ("Comparison of the 8-lead TSSOP", &dual),
        ("Johnson 8-lead TSSOP", &dual),
        ("MASON 8-lead TSSOP", &dual),
        ("REASON: 8-lead HTSSOP", &dual),
        ("8-lead tssop", &dual),
        ("8-lead WSON", &son),
        ("8-lead X2SON", &son),
        ("SON-8", &son),
        ("Comparison of 8-lead parts", &None),
    ] {
        let found = read(&format!("{title}\n{SMALL}"));
        let (spec, notes) = draft_spec(&found, "x");
        assert_eq!(&spec.family, family, "{title}: {notes:?}");
        if let Some(k) = &found.family_hint {
            assert!(
                notes.iter().any(|n| n.message.contains(k.as_str())),
                "{notes:?}"
            );
        }
    }
}

#[test]
fn drafts_with_an_odd_pin_count() {
    for (title, outline) in [
        ("SC-70 3-LEAD", Some("SC-70")),
        ("SC-70 5-LEAD", Some("SC-70-5")),
        ("SOT-23 5-LEAD", Some("SOT-23-5")),
        ("TSSOP 7-LEAD", None),
        ("DFN 5-LEAD", None),
    ] {
        let (spec, notes) = draft_spec(&read(&format!("{title}\n{SMALL}")), "x");
        assert_eq!(
            (spec.jedec.as_deref(), &spec.family),
            (outline, &None),
            "{title}"
        );
        if outline.is_some() {
            generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        } else {
            assert!(
                notes
                    .iter()
                    .any(|n| n.message.contains("family not decided")),
                "{notes:?}"
            );
        }
    }
}
