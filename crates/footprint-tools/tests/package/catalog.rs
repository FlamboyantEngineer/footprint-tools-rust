//! The catalogue of package types.

use std::collections::{BTreeMap, BTreeSet};

use footprint_tools::jedec::catalog::{self, Entry, Mount, Source, mounted};
use footprint_tools::spec::Family;
use footprint_tools::{Error, Pick, Settings, Spec, generate_with, jedec, lookup};

fn entries() -> impl Iterator<Item = &'static Entry> {
    let types = catalog::groups().iter().flat_map(|g| &g.types);
    types.flat_map(|t| &t.packages)
}

fn spec(source: &Source) -> Result<Spec, Error> {
    match source {
        Source::Outline(o) => Ok(Spec {
            jedec: Some(o.id.clone()),
            ..Spec::default()
        }),
        Source::Name(name) => Ok(lookup::find(name)?.swap_remove(0).spec),
        Source::Toml(text) => Spec::from_toml(text),
        other => panic!("{other:?} is no known source"),
    }
}

/// FP-OUT-1.8: everything the generator can make is there, and is made.
#[test]
fn every_kind_is_listed() {
    let (mut names, mut families) = (Vec::new(), BTreeSet::new());
    let mut wrong = Vec::new();
    let kind = |family| {
        let v = Spec {
            family: Some(family),
            ..Spec::default()
        };
        let text = v.to_toml().expect("a family is written");
        let line = |start: &str| {
            text.lines()
                .find(|l| l.starts_with(start))
                .map(str::to_owned)
        };
        (line("type"), line("prefix"))
    };
    for entry in entries() {
        let made = spec(&entry.source).and_then(|s| {
            let family = s.resolved()?.0;
            let g = generate_with(&s, Pick::Nom, &BTreeMap::new(), &Settings::default());
            Ok((family, g?.package.ipc_name))
        });
        match made {
            Ok((family, name)) => {
                families.insert(kind(family));
                names.push(name);
            }
            Err(e) => wrong.push(format!("{}: {e}", entry.source.text())),
        }
    }
    // Other names of types that are there: beads and thermistors look like inductors and
    // resistors, parts with a polarity like those without, and diodes with end caps like
    // other chips.
    let same = [
        "BEADC", "THRMC", "THRMRB", "DIOC", "DIONC", "DIONM", "CAPPC",
    ];
    let lettered = ["TP", "STD", "SPC"];
    for group in lookup::prefixes() {
        let listed = |p: &&str| {
            // The sizes follow the prefix, those of test points and standoffs with a letter.
            let own = |n: &String| {
                let rest = n.strip_prefix(*p);
                rest.is_some_and(|r| {
                    !r.starts_with(char::is_alphabetic) || lettered.iter().any(|l| p.starts_with(l))
                })
            };
            same.contains(p) || names.iter().any(own)
        };
        if !group.iter().any(listed) {
            wrong.push(format!("none of {group:?}"));
        }
    }
    for o in jedec::outlines() {
        let k = kind(o.family());
        if !families.contains(&k) {
            wrong.push(format!("{}: {k:?}", o.id));
            families.insert(k);
        }
    }
    assert_eq!(wrong, [""; 0]);
}

/// FP-OUT-1.8: each outline is in one row, by itself or behind the one it is a copy or a
/// lying form of, and no two rows of a type read the same.
#[test]
fn every_outline_has_one_row() {
    let mut rows = BTreeMap::new();
    for group in catalog::groups() {
        for kind in &group.types {
            let place = format!("{}, {}", group.name, kind.name);
            assert!(!kind.packages.is_empty(), "{place} is empty");
            let titles: BTreeSet<_> = kind.packages.iter().map(|p| &p.title).collect();
            assert_eq!(titles.len(), kind.packages.len(), "{place}: {titles:?}");
            for o in kind.packages.iter().flat_map(Entry::outlines) {
                *rows.entry(&o.id).or_insert(0) += 1;
            }
        }
    }
    for o in jedec::outlines() {
        assert_eq!(rows.get(&o.id), Some(&1), "{}", o.id);
    }
}

/// FP-OUT-1.8: what the rows say.
#[test]
fn rows_read_as_sizes_and_names() {
    for (id, title) in [
        ("0603", "0603 (1608 metric)"),
        ("MS-012-AA", "SOIC-8, MS-012-AA"),
        ("INDUCTOR-SHIELDED-6033", "5.9 x 6.2 mm, 3.3 mm high"),
        ("CAPAE-6.3x5.8", "6.3 x 5.8 mm"),
        ("CAP-FILM-41.5x20x39.5-4", "41.5 x 20 x 39.5 mm, four leads"),
        ("LED-3528-4", "3528-4"),
        ("LED-5MM-FLAT", "5 mm, flat on top"),
        ("LED-RECT-5X2", "Rectangular, 5 x 2 mm"),
        ("RESISTOR-SIP-8", "SIP-8"),
        ("OSC-DIP-14", "DIP-14"),
        ("TO-39-3", "TO-5-3, TO-11-3, TO-39-3"),
        ("TO-220-3-FACE-DOWN", "TO-220-3"),
    ] {
        let row = entries().find(|p| p.outlines().any(|o| o.id == id));
        assert_eq!(row.expect("a row").title, title, "{id}");
    }
}

/// FP-OUT-1.8: memory and logic are not among the LEDs.
#[test]
fn no_lead_packages_of_two_rows_are_no_leds() {
    let group = |name: &str| catalog::groups().iter().find(|g| g.name == name);
    let of = |name: &str| {
        let types = &group(name).expect("a group").types;
        types.iter().flat_map(|t| &t.packages)
    };
    let two_rows = |e: &&Entry| {
        let mut own = e.outlines();
        own.any(|o| matches!(o.family(), Family::NoLeadDual { .. }) && !o.id.starts_with("LED"))
    };
    assert_eq!(of("LEDs").filter(two_rows).count(), 0);
    let ids: Vec<&str> = of("QFP, QFN and DFN").map(|e| e.source.text()).collect();
    assert!(ids.iter().any(|id| id.starts_with("MO-252-")), "{ids:?}");
}

/// FP-OUT-1.8: outlines are named by their id in the data.
#[test]
fn the_catalogue_is_data() {
    let all = serde_json::to_value(catalog::groups()).expect("writes");
    let chip = &all[0]["types"][0];
    assert_eq!(
        (&all[0]["name"], &chip["name"]),
        (&"Resistors".into(), &"Chip".into())
    );
    assert_eq!(chip["packages"][0]["source"]["outline"], "008004");
    let lying = serde_json::json!(["TO-220-3-LYING", "TO-220-3-FACE-DOWN"]);
    let row = entries()
        .find(|e| e.source.text() == "TO-220-3")
        .expect("a row");
    assert_eq!(serde_json::to_value(row).expect("writes")["also"], lying);
}

/// FP-OUT-1.8
#[test]
fn a_package_is_found_as_it_is_mounted() {
    let id = |id, mount| mounted(id, mount).map(|o| o.id.as_str());
    assert_eq!(id("TO-220-3", Mount::Lying), Some("TO-220-3-LYING"));
    assert_eq!(
        id("TO-220-3-LYING", Mount::FaceDown),
        Some("TO-220-3-FACE-DOWN")
    );
    assert_eq!(id("TO-220-3-FACE-DOWN", Mount::Upright), Some("TO-220-3"));
    assert_eq!(id("SOT-23", Mount::Lying), None);
}
