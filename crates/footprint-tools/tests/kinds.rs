//! The list of the kinds of packages, for forms.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::discriminant;

use footprint_tools::kinds::{self, Positions};
use footprint_tools::spec::Family;
use footprint_tools::{Error, Pick, Spec, generate, jedec};

/// FP-NAME-4.2: the ids are unique, groups stay together, and each kind says what to ask for.
#[test]
fn every_kind_is_a_package_that_a_form_can_ask_for() {
    let mut ids = BTreeSet::new();
    let mut groups: Vec<&str> = Vec::new();
    for kind in kinds::all() {
        assert!(ids.insert(kind.id), "{} is there twice", kind.id);
        assert_ne!(kind.name, "");
        if groups.last() != Some(&kind.group) {
            assert!(
                !groups.contains(&kind.group),
                "{} is in two places",
                kind.group
            );
            groups.push(kind.group);
        }
        assert_eq!(kinds::find(kind.id).map(|k| k.name), Some(kind.name));
        let family = kind.family(Positions {
            rows: 2,
            ..Positions::default()
        });
        assert!(family.rows().iter().any(|r| r.required), "{}", kind.id);
        // Everything that it lacks is a dimension: the kind itself is one that the generator makes.
        let spec = Spec {
            family: Some(family),
            ..Spec::default()
        };
        let made = generate(&spec, Pick::Nom, &BTreeMap::new());
        assert!(
            matches!(made, Err(Error::MissingDimension(_))),
            "{}: {:?}",
            kind.id,
            made.err()
        );
    }
}

/// FP-NAME-4.2
#[test]
fn a_kind_serializes_by_id_name_and_group() {
    let first = serde_json::to_value(kinds::all()[0]).expect("serializes");
    let expected = serde_json::json!({
        "id": "chip_resistor",
        "name": "Chip resistor with two end terminals",
        "group": "Resistors",
    });
    assert_eq!(first, expected);
}

/// FP-NAME-4.2: every family of the built-in outlines is of a listed one, and has a label.
#[test]
fn the_list_has_every_family() {
    let at = Positions::default();
    let listed: Vec<Family> = kinds::all().iter().map(|k| k.family(at)).collect();
    for o in jedec::outlines() {
        let family = o.family();
        let same = |f: &Family| discriminant(f) == discriminant(&family);
        assert!(listed.iter().any(same), "{}", o.id);
        assert_ne!(family.label(), "");
    }
    let labels: BTreeSet<&str> = listed.iter().map(Family::label).collect();
    for label in ["Pin socket", "Pin grid", "J-leads, two sides", "Test point"] {
        assert!(labels.contains(label), "{label}");
    }
}

/// FP-NAME-4.3: `D2` and `E2` are an exposed pad in some families only.
#[test]
fn an_exposed_pad_is_told_from_a_tab() {
    let at = Positions::default();
    for kind in kinds::all() {
        let family = kind.family(at);
        let row = family.rows().iter().find(|r| r.symbol == "D2");
        let named = row.is_some_and(|r| r.label.starts_with("Exposed pad"));
        assert_eq!(family.takes_exposed_pad(), named, "{}", kind.id);
    }
}
