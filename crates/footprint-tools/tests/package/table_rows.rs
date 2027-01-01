//! What the families do with the rows of a dimension table: they read the ones that they list, and
//! nothing else.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use footprint_tools::jedec::catalog::{self, Source};
use footprint_tools::spec::{BodyOptions, Family, Form, Row};
use footprint_tools::{Dim, Error, Generated, Pick, Spec, codes, generate, jedec, lookup};

/// Every symbol that some family or form reads.
const SYMBOLS: [&str; 66] = [
    "A", "A1", "A2", "A3", "A4", "D", "D1", "D2", "D3", "D4", "D5", "Dh", "E", "E1", "E2", "E3",
    "E4", "F", "F1", "G", "Gp", "H", "H1", "L", "L1", "L2", "L3", "L4", "Lp", "M", "N", "P", "Q",
    "Q1", "Q2", "R", "R1", "S", "T", "W", "Z", "Zp", "b", "b1", "b2", "b3", "b4", "b5", "c", "c2",
    "e", "e1", "e2", "eA", "eD", "eE", "g", "h", "h1", "j", "k", "t", "t1", "ccc", "aaa", "X",
];

fn named(family: &Family, prefix: &str) -> Option<Family> {
    let mut value = serde_json::to_value(family).expect("a family");
    value["prefix"] = prefix.into();
    serde_json::from_value(value).ok()
}

/// One package of every family with each prefix that it knows, each form, and the counts that change
/// what it reads: whole tables of their own, without a built-in outline behind them.
fn packages() -> Vec<(String, Spec)> {
    let mut specs: Vec<Spec> = (jedec::outlines().iter().map(|o| Spec {
        jedec: Some(o.id.clone()),
        ..Spec::default()
    }))
    .collect();
    for entry in (catalog::groups().iter().flat_map(|g| &g.types)).flat_map(|t| &t.packages) {
        specs.extend(match &entry.source {
            Source::Name(name) => Some(lookup::find(name).expect("a name").swap_remove(0).spec),
            Source::Toml(text) => Some(Spec::from_toml(text).expect("a spec")),
            _ => None,
        });
    }
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for spec in specs {
        let (family, dims, pins) = spec.resolved().expect("resolves");
        let form = spec.form();
        let mut families = vec![family.clone()];
        if let Some(own) = family.prefix() {
            let array = matches!(family, Family::ChipArray { .. });
            let known = family.prefixes().iter();
            families.extend(known.filter_map(|p| {
                let prefix = if array {
                    format!("{}{p}", &own[..3])
                } else {
                    (*p).to_owned()
                };
                named(&family, &prefix)
            }));
        }
        for family in families {
            let count = family.positions().min(5);
            let kind = std::mem::discriminant(&family);
            let prefix = family.prefix().unwrap_or_default().to_owned();
            let key = format!("{kind:?} {prefix} {count} {form:?}");
            if seen.contains(&key) {
                continue;
            }
            let own = Spec {
                family: Some(family),
                dims: dims.clone(),
                pins: pins.clone(),
                body: BodyOptions {
                    form,
                    ..spec.body.clone()
                },
                ..Spec::default()
            };
            let whole = rows(&own).all(|r| !r.required || own.dims.get(r.symbol).is_some());
            if whole && made(&own, Pick::Nom).is_ok() {
                seen.insert(key);
                let of = own.family.as_ref().map(Family::label).unwrap_or_default();
                found.push((format!("{of} {prefix} {count} {form:?}"), own));
            }
        }
    }
    found
}

fn made(spec: &Spec, pick: Pick) -> Result<Generated, Error> {
    generate(spec, pick, &BTreeMap::new())
}

/// The rows that the family and the form of a spec list.
fn rows(spec: &Spec) -> impl Iterator<Item = &'static Row> {
    let family = spec.family.as_ref().expect("a family");
    family
        .rows()
        .iter()
        .chain(spec.body.form.map_or(&[][..], Form::rows))
}

/// FP-DIM-3.3: a whole datasheet table can be given.
#[test]
fn a_row_that_the_family_does_not_list_changes_nothing() {
    for (name, spec) in packages() {
        let read: BTreeSet<&str> = rows(&spec).map(|r| r.symbol).collect();
        let others: BTreeSet<&str> = (SYMBOLS.into_iter())
            .filter(|s| !read.contains(s))
            .collect();
        let plain = made(&spec, Pick::Nom).expect("made before");
        for value in [0.11, 0.9, 6.0, -1.0] {
            let mut more = spec.clone();
            for symbol in &others {
                more.dims.set(symbol, Dim::basic(value));
            }
            let m = made(&more, Pick::Nom).unwrap_or_else(|e| panic!("{name}, {value}: {e}"));
            assert_eq!(m.footprint, plain.footprint, "{name}, {value}");
            assert!(m.package == plain.package, "{name}, {value}: the package");
            assert!(m.model == plain.model, "{name}, {value}: the model");
            assert_eq!(m.largest, plain.largest, "{name}, {value}");
            let note = m.notes.iter().find(|n| n.code == codes::UNUSED_ROW);
            let said: BTreeSet<&str> = (note.expect("a note").message.split([' ', ',']))
                .filter(|word| others.contains(word))
                .collect();
            assert_eq!(said, others, "{name}");
        }
    }
}

/// FP-DIM-3.3: rows that the families have in common with others, and read.
#[test]
fn rows_that_change_the_package_are_listed() {
    let quad = "jedec = 'LQFP-32-7x7-0.8'\ndims.D2 = 4\ndims.E2 = 4\n";
    for (text, row) in [
        (quad, "E4 = 3"),
        ("jedec = 'TO-8-2'\n", "F1 = 0.9"),
        ("jedec = 'TO-8-2'\n", "k = 2"),
        ("jedec = 'SOD-123'\ndims.D2 = 0.5\n", "E2 = 0.6"),
    ] {
        let more = common::make(&format!("{text}dims.{row}\n"));
        assert!(
            !more.notes.iter().any(|n| n.code == codes::UNUSED_ROW),
            "{row}: {:?}",
            more.notes
        );
        let less = common::try_make(text);
        assert!(less.map_or(true, |m| m.model != more.model), "{row}");
    }
}

/// FP-VAL-2.2
#[test]
fn every_row_of_a_family_is_checked() {
    for (name, spec) in packages() {
        for Row { symbol, .. } in rows(&spec) {
            let v = spec.dims.get(symbol).map_or(1.0, Dim::nominal).max(0.1);
            for wrong in [Dim::range(1.5 * v, v), Dim::basic(-v), Dim::range(-v, v)] {
                let mut with = spec.clone();
                with.dims.set(symbol, wrong);
                let at = format!("dims.{symbol}");
                let error = made(&with, Pick::Nom).expect_err(&at);
                assert_eq!(
                    error.at().as_deref(),
                    Some(&*at),
                    "{name}: {wrong}: {error}"
                );
            }
        }
    }
    for (text, at) in [
        ("jedec = 'DO-41'\ndims.L2 = 0", "dims.L2"),
        ("jedec = 'CAP-RADIAL-5x11'\ndims.L2 = 0", "dims.L2"),
        (
            "family = { type = 'radial', prefix = 'CAPRD' }\ndims = { L = 5, W = 3, A = 9, b = 0.5, e = 5 }",
            "dims.D",
        ),
        (
            "family.type = 'standoff'\ndims = { M = 3, D = 6, A = 5, g = 0 }",
            "dims.g",
        ),
    ] {
        let spec = Spec::from_toml(text).expect("a spec");
        let error = made(&spec, Pick::Nom).expect_err(text);
        assert_eq!(error.at().as_deref(), Some(at), "{text}: {error}");
    }
}
