//! Reads the dimension tables of two generated datasheet-style PDFs (see
//! `tests/data/make_pdfs.py`): one millimetre table with dashes for blank cells, and one table
//! with millimetre and inch groups and unprinted blank cells.

#![cfg(feature = "pdf")]

use std::collections::BTreeMap;

use footprint_tools::dim::{Qualifier, Unit};
use footprint_tools::spec::Family;
use footprint_tools::{Pick, generate, pdf, table};

fn read(name: &str) -> table::Extracted {
    let bytes = std::fs::read(format!("tests/data/{name}")).unwrap();
    let pages = pdf::pages(bytes).unwrap();
    table::extract(&pages).unwrap()
}

#[test]
fn soic_table_on_the_second_page() {
    let found = read("soic8-microchip-style.pdf");
    assert_eq!(found.page, 2);
    assert_eq!(found.unit, Unit::Mm);
    assert_eq!(found.pins_hint, Some(8));
    let t = found.table();
    assert_eq!(t.get("A").unwrap().max, Some(1.75));
    assert_eq!(t.get("E1").unwrap().qualifier, Qualifier::Basic);
    assert_eq!(t.get("b").unwrap().min, Some(0.31));
    let (spec, _) = table::draft_spec(&found, "soic8.pdf");
    assert_eq!(spec.family, Some(Family::GullWingDual { pins: 8 }));
    for pick in Pick::ALL {
        let g = generate(&spec, pick, &BTreeMap::new()).unwrap();
        assert_eq!(g.footprint.lands.len(), 8);
    }
}

#[test]
fn qfn_dual_unit_table() {
    let found = read("qfn32-dual-unit.pdf");
    assert_eq!(found.unit, Unit::Mm);
    let t = found.table();
    let a = t.get("A").unwrap();
    assert_eq!((a.min, a.nom, a.max), (Some(0.80), Some(0.90), Some(1.00)));
    let k = t.get("K").unwrap();
    assert_eq!((k.min, k.nom, k.max), (Some(0.20), None, None));
    assert_eq!(t.get("e").unwrap().nom, Some(0.5));
    let (spec, _) = table::draft_spec(&found, "qfn.pdf");
    assert_eq!(
        spec.family,
        Some(Family::NoLeadQuad {
            pins_x: 8,
            pins_y: 8
        })
    );
}
