//! Which package a name means first, and what is said where it leaves a doubt.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::outlines;
use footprint_tools::jedec::{self, Outline};
use footprint_tools::lookup::{Candidate, Note, find};
use footprint_tools::spec::Family;
use footprint_tools::{Dim, Generated, Pick, generate};

fn all(name: &str) -> Vec<Candidate> {
    find(name).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn first(name: &str) -> Candidate {
    all(name).remove(0)
}

fn nominal(c: &Candidate, row: &str) -> Option<f64> {
    c.spec.dims.get(row).map(Dim::nominal)
}

fn made(c: &Candidate) -> Generated {
    generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap()
}

fn numbers(c: &Candidate) -> Vec<String> {
    let lands = made(c).footprint.lands;
    lands.into_iter().map(|l| l.number).collect()
}

fn unread(c: &Candidate) -> Vec<String> {
    let words = c.notes.iter().filter_map(|n| match n {
        Note::NotRead { words } => Some(words.clone()),
        _ => None,
    });
    words.flatten().collect()
}

/// FP-NAME-3.1: an id and another name give the outline that has exactly them.
#[test]
fn an_exact_name_gives_its_own_outline() {
    let has = |o: &Outline, name: &str| o.id == name || o.aliases().any(|a| a == name);
    let wrong = std::sync::Mutex::new(Vec::new());
    outlines::each_outline(|o| {
        let names = o.aliases().map(str::to_owned).chain([o.id.clone()]);
        for name in &names.collect::<Vec<_>>() {
            // Chip sizes are read as a kind of part, and a metric code can be another size.
            if name
                .trim_end_matches('M')
                .bytes()
                .all(|b| b.is_ascii_digit())
            {
                continue;
            }
            let found = all(name);
            let id = found[0].name.as_str();
            let same = jedec::find(id).is_some_and(|o| has(o, name));
            if !same || !found.iter().any(|c| c.name == o.id) {
                wrong
                    .lock()
                    .unwrap()
                    .push(format!("{name}: {id} for {}", o.id));
            }
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for (name, id) in [
        ("STANDOFF-M3-15", "STANDOFF-M3-15"),
        ("standoff m3 1.5", "STANDOFF-M3-1.5"),
        ("SPACER_3.3_15", "SPACER-3.3-15"),
        ("TO-5-2", "TO-5-2"),
        ("TO-52", "TO-52-3"),
        ("TO-92_Wide", "TO-92-WIDE-TRIANGLE"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
}

/// FP-NAME-3.7: the tab has the number that the name gives it.
#[test]
fn the_tab_has_the_number_of_the_name() {
    for (name, lands) in [
        ("SOT-223-3_TabPin2", "1 2 3 2"),
        ("SOT-223-6_TabPin3", "1 2 3 4 5 3"),
        ("TO-252-3_TabPin2", "1 3 2"),
        ("TO-263-5_TabPin3", "1 2 3 4 5 3"),
        ("TO-263-5_TabPin6", "1 2 3 4 5 6"),
        ("TO-263-7_TabPin4", "1 2 3 4 5 6 7 4"),
    ] {
        let c = first(name);
        assert_eq!(numbers(&c).join(" "), lands, "{name}");
        assert!(unread(&c).is_empty(), "{name}: {:?}", c.notes);
        assert!(!c.notes.contains(&Note::TabCounted), "{name}");
    }
    // The cut lead had the number of the tab, and is it still cut?
    let c = first("TO-252-3_TabPin4");
    assert_eq!(numbers(&c).join(" "), "1 3 4");
    assert!(c.notes.contains(&Note::TabCounted), "{:?}", c.notes);
    for (name, word) in [
        ("SOT-223_Foo2", "Foo2"),
        ("SOT-223_TabPin", "TabPin"),
        ("SOT-23_TabPin2", "TabPin2"),
        ("TO-220-3_TabPin2_Vertical", "TabPin2"),
    ] {
        assert_eq!(unread(&first(name)), [word], "{name}");
    }
    for name in [
        "D_DO-35_SOD27_P7.62mm_Horizontal",
        "LED_0603_1608Metric",
        "TO-220-5_P3.4x3.7mm_StaggerOdd_Lead3.8mm_Vertical",
    ] {
        assert!(unread(&first(name)).is_empty(), "{name}");
    }
}

/// FP-OUT-2.4, FP-NAME-3.1: the tab has the number of the lead that is cut off.
#[test]
fn a_tab_has_the_number_of_the_cut_lead() {
    assert_eq!(numbers(&first("TO-252-3")).join(" "), "1 3 2");
    assert_eq!(numbers(&first("SOT-426")).join(" "), "1 2 4 5 3");
}

fn sides(family: &Family) -> Option<[usize; 2]> {
    match family {
        Family::NoLeadQuad { pins_x, pins_y }
        | Family::GullWingQuad { pins_x, pins_y }
        | Family::ChipCarrier { pins_x, pins_y, .. } => Some([*pins_x, *pins_y]),
        _ => None,
    }
}

/// FP-NAME-3.5: a package with contacts on four sides is the built-in one, also long side first.
#[test]
fn four_sides_are_turned_to_the_built_in_outline() {
    let mut seen = 0;
    for o in jedec::outlines() {
        let (Some(_), Some(kind)) = (sides(&o.family()), o.kinds().first()) else {
            continue;
        };
        let t = o.table();
        let size = |s: &str| {
            let d = t.get(&format!("{s}1")).filter(|_| *kind != "LCC");
            d.or_else(|| t.get(s)).unwrap().nominal()
        };
        let (e, d, pitch) = (size("E"), size("D"), t.get("e").unwrap().nominal());
        if (e - d).abs() < 0.2 {
            continue;
        }
        let pins = o.pin_count();
        let name = |x: f64, y: f64| format!("{kind}-{pins}_{x}x{y}mm_P{pitch}mm");
        let [written, turned] = [all(&name(e, d)), all(&name(d, e))];
        assert!(written[0].standard.is_some(), "{}", name(e, d));
        if turned[0].name == written[0].name {
            let said = turned[0].notes.iter().any(
                |n| matches!(n, Note::Turned { across, along, .. } if (across < along) == (e < d)),
            );
            assert!(said, "{}: {:?}", name(d, e), turned[0].notes);
            assert_eq!(turned[0].spec.family, written[0].spec.family);
            assert_eq!(numbers(&turned[0]), numbers(&written[0]));
            // What the name says as it is written.
            let last = turned.last().unwrap();
            assert!(last.standard.is_none() && last.name == name(d, e));
            seen += 1;
        } else {
            // Both ways are built in.
            assert!(turned[0].standard.is_some(), "{}", name(d, e));
        }
    }
    assert!(seen > 20, "{seen}");
    for (name, id) in [
        ("LQFP-128_20x14mm_P0.5mm", "LQFP-128-14x20-0.5"),
        ("QFP50P2200X1600X160-128N", "LQFP-128-14x20-0.5"),
        ("PQFP-100_20x14mm_P0.65mm", "PQFP-100-14x20-0.65"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
    let c = first("QFN-38-1EP_7x5mm_P0.5mm_EP5.15x3.15mm");
    assert_eq!(c.name, "QFN-38-5x7-0.5");
    assert_eq!(["E2", "D2"].map(|r| nominal(&c, r)), [3.15, 5.15].map(Some));
    let turned = |row| Note::Turned {
        across: 3.0,
        along: 4.0,
        row,
    };
    assert!(turned(3.5).to_string().contains("does not fit"));
    assert!(!turned(2.5).to_string().contains("does not fit"));
}

/// FP-NAME-3.5: without an outline a note says that the split is a guess.
#[test]
fn a_guess_of_the_sides_is_said() {
    for (name, said) in [
        ("QFN-20-1EP_3x4mm_P0.5mm_EP1.65x2.65mm", Some((6, 4))),
        ("QFN-20-1EP_4x3mm_P0.5mm_EP2.65x1.65mm", Some((4, 6))),
        ("LQFP-36_7x7mm_P0.65mm", None),
        ("QFN-38-1EP_5x7mm_P0.5mm_EP3.15x5.15mm", None),
    ] {
        let notes = first(name).notes;
        let guess = notes.iter().find_map(|n| match n {
            Note::SidesGuessed {
                left_right,
                top_bottom,
            } => Some((*left_right, *top_bottom)),
            _ => None,
        });
        assert_eq!(guess, said, "{name}");
    }
}

/// FP-NAME-1.2, 3.2: the width that a short name asks for comes first.
#[test]
fn a_letter_asks_for_the_width_of_the_body() {
    for (name, id) in [
        ("SOIC-16", "MS-012-AC"),
        ("SOIC-16W", "MS-013-AA"),
        ("SO16W", "MS-013-AA"),
        ("SOIC-16 Wide", "MS-013-AA"),
        ("SOIC-8W", "MS-013-AG"),
        ("SOIC-16N", "MS-012-AC"),
        ("SO8N", "MS-012-AA"),
    ] {
        let c = first(name);
        assert_eq!(c.name, id, "{name}");
        assert!(unread(&c).is_empty(), "{name}");
    }
    assert_eq!(all("SOIC-16W").len(), all("SOIC-16").len());
    // There is only the other one.
    assert_eq!(unread(&first("SOIC-18N")), ["18N"]);
    assert_eq!(unread(&first("TSSOP-16W")), ["16W"]);
    assert!(find("SOIC-9N").is_err());
}

/// FP-NAME-3.6: the heat sink in the kind of a package is its exposed pad.
#[test]
fn a_heat_sink_is_a_pad() {
    let sinks = [
        "HTSSOP", "HVSSOP", "HMSOP", "HSOP", "HSSOP", "HTQFP", "HLQFP",
    ];
    let metal = |c: &Candidate| ["D2", "D3"].iter().any(|r| nominal(c, r).is_some());
    let mut seen = BTreeSet::new();
    for o in jedec::outlines() {
        for kind in o.kinds().iter().filter(|k| sinks.contains(k)) {
            let name = format!("{kind}-{}", o.pin_count());
            if !seen.insert(name.clone()) {
                continue;
            }
            let found = all(&name);
            let first = found.iter().position(|c| nominal(c, "D2").is_some());
            assert!(matches!(first, None | Some(0)), "{name}");
            for c in &found {
                let said = c.notes.contains(&Note::PadLeftOut);
                assert_eq!(said, !metal(c), "{name}: {}", c.name);
            }
        }
    }
    for (name, id) in [
        ("HTSSOP-16", "MO-153-ABT"),
        ("HTSSOP-16_4.4x5mm_P0.65mm", "MO-153-ABT"),
        ("TSSOP-16-1EP_4.4x5mm_P0.65mm", "MO-153-ABT"),
        ("HVSSOP-8", "MO-187-AA-T"),
        ("TSSOP-16", "TSSOP-16"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
}

/// FP-NAME-3.2: leads reach as far over a body that is not built in as over one that is.
#[test]
fn leads_reach_as_far_as_those_of_a_like_body() {
    for o in jedec::outlines() {
        let (Family::GullWingDual { .. }, Some(kind)) = (o.family(), o.kinds().first()) else {
            continue;
        };
        let t = o.table();
        let [e1, e, d, pitch] = ["E1", "E", "D", "e"].map(|s| t.get(s).unwrap().nominal());
        if (pitch - 1.27).abs() > 0.001 {
            continue;
        }
        let long = d + 0.77;
        let name = format!("{kind}-{}_{e1}x{long:.2}mm_P1.27mm", o.pin_count());
        let c = first(&name);
        if c.standard.is_none() {
            let off = (nominal(&c, "E").unwrap() - e).abs();
            assert!(off < 0.3, "{name} as {}: {off:.2} mm", o.id);
        }
    }
    for (name, span, height) in [
        ("SOIC-28W_7.5x18.7mm_P1.27mm", 10.3, 2.5),
        ("PQFP-132_24x24mm_P0.635mm", 27.2, 4.0),
        // No body is nearly as wide.
        ("SOP-8_6.62x9.15mm_P2.54mm", 9.42, 1.75),
    ] {
        let c = first(name);
        assert!(c.standard.is_none());
        assert_eq!(nominal(&c, "E"), Some(span), "{name}");
        assert_eq!(nominal(&c, "A"), Some(height), "{name}");
    }
}

/// FP-NAME-3.2, 3.8: `L` for leads, and the library that KiCad writes in front.
#[test]
fn leads_and_libraries_are_read() {
    for (name, id) in [
        ("SOT-23-3L", "SOT-23"),
        ("SOT23-5L", "SOT-23-5"),
        ("SOT-23-6L_HandSoldering", "SOT-23-6"),
        ("TSSOP-20L", "TSSOP-20"),
        ("Package_QFP:LQFP-48_7x7mm_P0.5mm", "LQFP-48-7x7-0.5"),
        ("Package_TO_SOT_SMD:SOT-23", "SOT-23"),
        ("Resistor_SMD:R_0603_1608Metric", "0603"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
    let name = "PinHeader_2x05_P2.54mm_Vertical";
    assert_eq!(
        first(&format!("Connector_PinHeader_2.54mm:{name}")).name,
        name
    );
    assert!(
        find("Package_SO:")
            .unwrap_err()
            .to_string()
            .contains("empty")
    );
}

fn text(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// FP-OUT-1.6: the documents have the count of the outlines.
#[test]
fn the_documents_count_the_outlines() {
    let count = jedec::outlines().len();
    let count = format!("{},{:03}", count / 1000, count % 1000);
    assert!(
        text("README.md").contains(&format!("[{count} JEDEC")),
        "{count}"
    );
    assert!(
        text("specs/OUTLINES.md").contains(&format!("There are {count}.")),
        "{count}"
    );
}

/// A test names one requirement: every id is defined once.
#[test]
fn every_requirement_has_an_id_of_its_own() {
    let mut seen = BTreeSet::new();
    let specs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs");
    for file in std::fs::read_dir(specs).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            if let Some((id, _)) = line
                .strip_prefix("- **FP-")
                .and_then(|l| l.split_once("**"))
            {
                assert!(
                    seen.insert(id.to_owned()),
                    "FP-{id} twice, in {}",
                    path.display()
                );
            }
        }
    }
    assert!(seen.len() > 100);
}
