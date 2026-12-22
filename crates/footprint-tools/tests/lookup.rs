//! Package names to specs.

use std::collections::BTreeMap;

use footprint_tools::lookup::{Candidate, Origin, find};
use footprint_tools::spec::{Family, Naming};
use footprint_tools::{Error, Pick, Settings, Spec, generate, generate_with, jedec};

fn first(name: &str) -> Candidate {
    match find(name) {
        Ok(mut found) => found.remove(0),
        Err(e) => panic!("{name}: {e}"),
    }
}

fn ids(name: &str) -> Vec<String> {
    let found = find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
    found.into_iter().map(|c| c.name).collect()
}

fn ipc_name(spec: &Spec) -> String {
    let made = generate(spec, Pick::Nom, &BTreeMap::new()).unwrap();
    made.package.ipc_name
}

/// FP-NAME-1.1, 2.1: the names this library writes lead back to their outline, with every row the
/// form needs, and generate the same footprint.
#[test]
fn every_outline_is_found_by_its_names() {
    let mut wrong = Vec::new();
    for o in jedec::all() {
        let spec = Spec {
            jedec: Some(o.id.clone()),
            ..Spec::default()
        };
        let made = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        let settings = Settings {
            naming: Naming::Kicad,
            ..Settings::default()
        };
        let kicad = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings).unwrap();
        for name in [&o.id, &made.footprint.name, &kicad.footprint.name] {
            let found = match find(name) {
                Ok(found) => found,
                Err(e) => {
                    wrong.push(format!("{} by {name}: {e}", o.id));
                    continue;
                }
            };
            let Some(c) = found.iter().find(|c| c.name == o.id) else {
                let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
                wrong.push(format!("{} by {name}: only {names:?}", o.id));
                continue;
            };
            for row in c.spec.family.as_ref().unwrap().rows() {
                let there = c.spec.dims.get(row.symbol).is_some();
                assert!(there || !row.required, "{name} has no {}", row.symbol);
            }
            assert!(c.origins.keys().eq(c.spec.dims.0.keys()), "{name}");
            let again = generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
            if again.footprint.lands != made.footprint.lands && name != &kicad.footprint.name {
                wrong.push(format!("{} by {name}: other lands", o.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-NAME-2.2: IPC names of packages that are not built in give themselves back.
#[test]
fn ipc_names_of_other_packages_come_back() {
    for name in [
        "SOIC127P600X175-10N",
        "SOP65P810X120-20N",
        "SOP50P810X120-48N",
        "QFP40P1600X1600X160-128N",
        "QFP65P1720X2320X340-100M",
        "QFN50P450X450X90-29T330N",
        "QFN40P400X600X80-49T250X450L",
        "SON50P200X300X80-9T90X160N",
        "BGA100C80P10X10_900X900X150N",
        "BGA60C100X80P6X10_800X1100X120N",
        "RESC4516X90-2N",
        "INDC2520X120-2N",
        "CAPPM3528X210-2N",
        "SODFL3718X110-2N",
    ] {
        let c = first(name);
        assert_eq!(c.name, *name);
        let mut spec = c.spec;
        // The density is the one of the name.
        let given = name.chars().last().unwrap();
        assert_eq!(spec.footprint.ipc.density.unwrap().suffix(), given);
        spec.name.clear();
        let made = ipc_name(&spec);
        // Our names of molded parts are in hundredths, and count the pins.
        if !matches!(spec.family, Some(Family::MoldedFlat { .. })) {
            assert_eq!(made, name);
        }
        for (symbol, origin) in &c.origins {
            let known = matches!(symbol.as_str(), "e" | "E" | "eE" | "eD");
            assert!(
                !known || *origin == Origin::Name || name.starts_with("SOD"),
                "{name} {symbol}"
            );
        }
        assert!(c.origins.values().any(|o| *o == Origin::Assumed), "{name}");
        assert!(c.notes.len() >= 2, "{name}");
    }
}

/// FP-NAME-2.3: the forms IPC-7352 prints.
#[test]
fn other_ipc_forms() {
    let c = first("TI-QFN50P350X350X100-19_15T205X205");
    assert_eq!(c.spec.dims.get("D2").unwrap().nominal(), 2.05);
    assert_eq!(
        first("SOP65P490X110-8L60X24N")
            .spec
            .dims
            .get("b")
            .unwrap()
            .nominal(),
        0.24
    );
    let c = first("CAPC3225X280L45N");
    assert_eq!(c.spec.dims.get("t").unwrap().nominal(), 0.45);
    assert_eq!(c.spec.dims.get("T").unwrap().maximum(), 2.8);
    let c = first("BGA100C80P10X10_900X900X150D43N");
    assert_eq!(c.spec.dims.get("b").unwrap().nominal(), 0.43);
    let c = first("BGA90C80P9X15_800X1300X120N");
    assert!(
        c.notes.iter().any(|n| n.contains("45 of 135")),
        "{:?}",
        c.notes
    );
    // 33 pins on four sides: the last one is the exposed pad.
    let c = first("QFN50P500X500X90-33N");
    assert_eq!(c.name, "QFN-32-5x5-0.5");
    assert_eq!(c.origins["D2"], Origin::Assumed);
    assert_eq!(c.origins["A"], Origin::Name);
    let c = first("QFN50P500X500X90-32N");
    assert!(c.spec.dims.get("D2").is_none());
    let made = generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
    assert_eq!(made.footprint.lands.len(), 32);
}

/// FP-NAME-3.1, 3.2: names as people write them.
#[test]
fn common_names() {
    for (name, id) in [
        ("SOIC-8", "MS-012-AA"),
        ("so8", "MS-012-AA"),
        ("ms012aa", "MS-012-AA"),
        ("SOT23-5", "SOT-23-5"),
        ("SOT-363", "SC-70-6"),
        ("SOT-23_Handsoldering", "SOT-23"),
        ("LQFP48 7x7 0.5", "LQFP-48-7x7-0.5"),
        ("TQFP-144_20x20mm_P0.5mm", "TQFP-144-20x20-0.5"),
        (
            "VQFN-32-1EP_5x5mm_P0.5mm_EP3.1x3.1mm_ThermalVias",
            "QFN-32-5x5-0.5",
        ),
        ("QFN-33", "QFN-32-5x5-0.5"),
        ("0603", "0603"),
        ("R_0603_1608Metric", "0603"),
        ("C0402", "0402"),
        ("1608M", "0603"),
        ("L_01005_0402Metric", "01005"),
        ("BGA-256", "BGA-256-17x17-1.0"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
    let c = first("VQFN-32-1EP_5x5mm_P0.5mm_EP3.1x3.1mm");
    assert_eq!(c.spec.dims.get("E2").unwrap().nominal(), 3.1);
    assert_eq!(c.origins["E2"], Origin::Name);
    // A capacitor of the same size is higher than a resistor.
    let c = first("C_0805_2012Metric");
    assert_eq!(c.origins["T"], Origin::Assumed);
    assert!(c.spec.dims.get("T").unwrap().nominal() > 1.0);
}

/// FP-NAME-1.2: a name that fits several packages gives them all.
#[test]
fn an_open_name_has_several_candidates() {
    assert!(ids("SOIC-16").len() >= 2);
    let found = find("0603").unwrap();
    let kinds: Vec<&str> = (found.iter())
        .map(|c| match &c.spec.family {
            Some(Family::Chip { prefix }) => prefix.as_str(),
            _ => "",
        })
        .collect();
    assert_eq!(kinds[..3], ["RESC", "CAPC", "INDC"]);
    assert!(found[3..].iter().all(|c| c.name == "0201"));
}

/// FP-NAME-1.3: what is no name says why, and nothing panics.
#[test]
fn unknown_names_say_why() {
    for (name, why) in [
        ("", "empty"),
        ("FOO-8", "not a kind of package"),
        ("SOIC", "pin count"),
        ("SOIC-9", "even number"),
        ("SOIC-10", "add the body size"),
        ("SOIC127P600X175", "'-'"),
        ("SOIC127P600X175-8Q", "means nothing"),
        ("QFN50P500X500X90-31N", "two equal sides"),
        ("RESC16X55N", "length and a width"),
        ("BGA200C80P10X10_900X900X150N", "do not fit"),
        ("BGA-255", "square grid"),
        ("9999", "no chip size"),
        ("QFN-32-5x", "not a size"),
        ("BÜX-8", "letters and digits"),
    ] {
        match find(name) {
            Err(Error::UnknownName(e)) => assert!(e.contains(why), "{name:?}: {e}"),
            other => panic!("{name:?}: {other:?}"),
        }
    }
    let pieces = [
        "SOIC",
        "BGA",
        "QFN",
        "P",
        "X",
        "-",
        "_",
        "0",
        "127",
        "99999999999999999999",
        "T",
        "L",
        "N",
        ".",
        "EP",
        "C",
        "mm",
    ];
    let mut state = 1_u64;
    for _ in 0..20_000 {
        let mut name = String::new();
        for _ in 0..8 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            name.push_str(pieces[(state >> 33) as usize % pieces.len()]);
        }
        let _ = find(&name);
    }
}
