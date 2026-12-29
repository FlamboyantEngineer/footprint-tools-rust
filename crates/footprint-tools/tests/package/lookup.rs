//! Package names to specs.

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::lookup::{Candidate, Note, Origin, PartKind, find};
use footprint_tools::spec::{Family, Naming};
use footprint_tools::{Error, Pick, Settings, Spec, generate, generate_with};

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
    let wrong = std::sync::Mutex::new(Vec::new());
    let fails = |e: String| wrong.lock().unwrap().push(e);
    outlines::each_outline(|o| {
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
                    fails(format!("{} by {name}: {e}", o.id));
                    continue;
                }
            };
            let Some(c) = found.iter().find(|c| c.name == o.id) else {
                let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
                fails(format!("{} by {name}: only {names:?}", o.id));
                continue;
            };
            for row in c.spec.family.as_ref().unwrap().rows() {
                let there = c.spec.dims.get(row.symbol).is_some();
                assert!(there || !row.required, "{name} has no {}", row.symbol);
            }
            assert!(c.origins.keys().eq(c.spec.dims.0.keys()), "{name}");
            let again = generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
            if again.footprint.lands != made.footprint.lands && name != &kicad.footprint.name {
                fails(format!("{} by {name}: other lands", o.id));
            }
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-NAME-2.2: IPC names of packages that are not built in give themselves back.
#[test]
fn ipc_names_of_other_packages_come_back() {
    for name in [
        "SOIC127P600X175-10N",
        "SOP65P830X130-20N",
        "SOP50P840X130-48N",
        "QFP40P1650X1650X160-128N",
        "QFP65P1750X2350X340-100M",
        "QFN50P450X450X90-29T330N",
        "QFN40P400X600X80-49T250X450L",
        "SON50P210X310X80-9T90X160N",
        "PSON50P210X310X80-9T90X160N",
        "PQFN50P450X450X90-29T330N",
        "CQFP65P2000X2000X300-80N",
        "BGA100C80P10X10_1000X1000X150N",
        "BGA60C100X80P6X10_800X1100X120N",
        "RESC4710X90-2N",
        "INDC2822X120-2N",
        "CAPPM3728X210-2N",
        "SODFL4220X110-2N",
        "RESMELF4520N",
        "CAPAE700X650N",
        "XTAL900X450X430N",
        "XTALDFN280X210X80N",
        "OSCDFN300P600X400X130-4N",
        "DIODFN140X90X50-2N",
        "TRXDFN120X80X50-3N",
        "INDDFN1814X60N",
        "OSCCC600X400X130N",
        "RESCAV70P180X280X60-8N",
        "RESCAXE70P180X280X60-8N",
        "CAPCAF70P180X280X60-8N",
        "LEDSC180X120X60-2N",
        "FUSSC4520X60N",
        "OSCJ508P900X1400X470-4N",
        "SOJ127P900X380-26N",
        "SOL127P900X380-26N",
        "SOTFL65P250X60-6N",
        "CFP127P1000X240-14N",
        "DIPB254P900X500-8N",
        "PLCC127P1500X1500X440-36N",
        "PLCCS127P1700X1700X440-36N",
        "LCC127P1200X1200X220-24N",
        "LCCS65P820X820X220-40N",
        "TO240P1050X240-3N",
        "CGA64C127P8X8_1100X1100X500N",
        "LGA64S80P8X8_700X700X90N",
        "BGAS50C80P10X10_900X900X120N",
        "PGA100P254C10R10L2700X2700H450B",
        "JUMP762W60B",
        "RESAD900W55L640D240B",
        "CAPPAD1500W70L1000D450B",
        "DIOADV300W55L640D240B",
        "RESAR900W55L640T240H240B",
        "CAPPRD250W50D650H1200C",
        "CAPRR500W50L900T300H700A",
        "CAPRB500W50L620T300H900B",
        "XTALR500W43L1200T500H1300B",
        "DIP1000W48P254L1100H500Q8B",
        "DIPS762W48P254L1100H500Q8B",
        "OSC762W45P254L2100H560Q4B",
        "SIP300W48P254L2100H900Q8B",
        "HDRV10W64P254_2X5_1270X508X838B",
        "HDRV6W50P200_1X6_1200X200X600B",
        "TPCW60D250H500B",
        "TPRW60L250H500B",
    ] {
        let c = first(name);
        assert_eq!(c.name, *name);
        let mut spec = c.spec;
        // The density is the one of the name.
        let given = name.chars().last().unwrap();
        let density = spec.footprint.ipc.density.unwrap();
        assert!(
            [density.suffix(), density.letter()].contains(&given),
            "{name}"
        );
        spec.name.clear();
        let made = ipc_name(&spec);
        // Our names of molded parts are in hundredths, and count the pins.
        if !matches!(spec.family, Some(Family::MoldedFlat { .. })) {
            assert_eq!(made, name, "{:?}", spec.family);
        }
        for (symbol, origin) in &c.origins {
            // What every one of these forms has in its name.
            let known = name.starts_with(['Q', 'B']) || name.starts_with("SOP");
            let known = known && matches!(symbol.as_str(), "e" | "E" | "eE" | "eD");
            assert!(!known || *origin == Origin::Name, "{name} {symbol}");
        }
        // The names of through-hole parts can hold every row.
        if density.suffix() == given {
            assert!(c.origins.values().any(|o| *o == Origin::Assumed), "{name}");
        }
        assert!(!c.notes.is_empty(), "{name}");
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
    let c = first("BGA91C80P9X15_800X1300X120N");
    assert!(
        c.notes.iter().any(|n| n.to_string().contains("44 of 135")),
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
        ("D_SMA", "SMA"),
        ("D_DO-35_SOD27_P7.62mm_Horizontal", "DO-35"),
        (
            "R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal",
            "DIN0207",
        ),
        ("R_MELF_MMB-0207", "MMB0207"),
        ("CP_EIA-3216-18_Kemet-A", "EIA-3216-18"),
        ("CP_Elec_6.3x5.8", "CAPAE-6.3x5.8"),
        ("CP_Radial_D5.0mm_P2.00mm", "CAP-RADIAL-5x11"),
        ("C_Rect_L7.2mm_W2.5mm_P5.00mm", "CAP-FILM-7.2x2.5x6.5"),
        ("Crystal_SMD_3225-4Pin_3.2x2.5mm", "XTAL-3225-4"),
        ("DIP-24_W15.24mm", "DIP-24-15.24"),
        ("DIP-24_W7.62mm", "DIP-24"),
        ("PLCC-44_16.6x16.6mm_P1.27mm", "MS-018-AC"),
        ("PLCC44", "MS-018-AC"),
        ("TO-220-3_Vertical", "TO-220-3"),
        ("TO-220-3_Horizontal_TabDown", "TO-220-3-LYING"),
        ("TO-252-2", "TO-252-3"),
        ("D2PAK", "TO-263-3"),
        ("LED_D5.0mm", "LED-5MM"),
        ("SIP-9", "SIP-9"),
        ("SOIC-16W_7.5x10.3mm_P1.27mm", "MS-013-AA"),
        ("TSOT-23", "TSOT-23-3"),
        ("D_SMP_DO-220AA", "SMP"),
        ("TO-220-3_Horizontal_TabUp", "TO-220-3-FACE-DOWN"),
        ("TO-92_Inline_Wide", "TO-92-WIDE"),
        ("TO-247-4_Vertical", "TO-247-4"),
        ("TO-5-3_Window", "TO-5-3"),
        ("LED_PLCC-2_3.4x3.0mm_AK", "LED-3528-2"),
        ("LED_WS2812B_PLCC4_5.0x5.0mm_P3.2mm", "LED-5050-4"),
        ("GBU-4", "GBU"),
        ("D_DO-201AE_P12.70mm_Horizontal", "DO-201AE"),
        ("SMDIP-6_W9.53mm", "SMDIP-6"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
    let c = first("VQFN-32-1EP_5x5mm_P0.5mm_EP3.1x3.1mm");
    assert_eq!(c.spec.dims.get("E2").unwrap().nominal(), 3.1);
    assert_eq!(c.origins["E2"], Origin::Name);
    let c = first("R_Axial_DIN0207_L6.3mm_D2.5mm_P15.24mm_Horizontal");
    assert_eq!(c.spec.dims.get("e").unwrap().nominal(), 15.24);
    assert_eq!(c.origins["e"], Origin::Name);
    // Parts that are named by their size only.
    for name in [
        "PinHeader_2x05_P2.54mm_Vertical",
        "PinHeader_1x04_P2.00mm_Horizontal",
        "C_Rect_L9.0mm_W3.0mm_P5.00mm",
        "C_Disc_D5.0mm_W2.5mm_P5.00mm",
        "CP_Radial_D7.0mm_P2.50mm",
        "L_Axial_L5.3mm_D2.2mm_P10.16mm_Horizontal",
        "TestPoint_THTPad_D2.5mm",
        "CP_Elec_7x7",
        "DIP-10_W7.62mm",
        "Crystal_SMD_9.0x4.5mm",
        "R_Array_Convex-8_2.4x4.0mm_P1.0mm",
        "C_Array_Flat-8_1.8x2.8mm_P0.7mm",
        "Crystal_SMD_2012-2Pin_2.0x1.2mm",
        "Oscillator_SMD_2520-4Pin_2.5x2.0mm",
        "SOJ-26_7.62x17.1mm_P1.27mm",
        "IDC-Header_2x05_P2.54mm_Vertical",
        "IDC-Header_2x05_P2.54mm_Horizontal",
        "PinHeader_2x05_P1.27mm_Vertical_SMD",
        "PinSocket_1x05_P2.00mm_Vertical_SMD_Pin1Right",
    ] {
        let c = first(name);
        assert_eq!(c.name, name);
        generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    // The stagger of the leads is in the name.
    let c = first("TO-220-5_P3.4x3.7mm_StaggerOdd_Lead3.8mm_Vertical");
    for (row, v) in [("e", 1.7), ("e2", 3.7), ("e1", 0.0), ("L1", 3.8)] {
        assert_eq!(c.spec.dims.get(row).unwrap().nominal(), v, "{row}");
        assert_eq!(c.origins[row], Origin::Name);
    }
    let c = first("TO-18-3_Window");
    assert_eq!(c.spec.body.form, Some(footprint_tools::spec::Form::Window));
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
        "DIP",
        "W",
        "Q",
        "RESAD",
        "TO-",
        "PLCC",
        "PinHeader_",
        "CP_Radial_D",
        "PGA",
        "HDRV",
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
        for c in find(&name).into_iter().flatten().take(1) {
            let _ = generate(&c.spec, Pick::Nom, &BTreeMap::new());
        }
    }
}

/// FP-NAME-1.6: rows are fit to be shown in a form as they are.
#[test]
fn rows_have_no_float_noise() {
    let mut names: Vec<String> = footprint_tools::jedec::outlines()
        .iter()
        .map(|o| o.id.clone())
        .collect();
    names.extend(
        [
            "C0603",
            "SOIC127P600X175-8N",
            "RESMELF4520N",
            "LQFP48 7x7 0.5",
        ]
        .map(str::to_owned),
    );
    outlines::each(&names, |name| {
        for c in find(name).unwrap() {
            for (symbol, d) in &c.spec.dims.0 {
                for v in Pick::ALL.map(|p| d.pick(p)) {
                    assert!(v.to_string().len() < 11, "{name} {symbol}: {v}");
                }
            }
        }
    });
}

fn nominal(c: &Candidate, row: &str) -> Option<f64> {
    c.spec.dims.get(row).map(footprint_tools::Dim::nominal)
}

/// FP-NAME-3.5: the sizes may stand long side first.
#[test]
fn sizes_the_other_way_round_are_turned() {
    let c = first("WSON-12-1EP_3x2mm_P0.5mm_EP1x2.65mm");
    let rows = ["D", "E", "D2", "E2"].map(|r| nominal(&c, r));
    assert_eq!(rows, [3.0, 2.0, 2.65, 1.0].map(Some));
    let turned = c.notes.iter().any(
        |n| matches!(n, Note::Turned { across, along, .. } if (*across, *along) == (2.0, 3.0)),
    );
    assert!(turned, "{:?}", c.notes);
    // The pad is turned with the body where it does not fit otherwise.
    let c = first("WSON-12-1EP_3x2mm_P0.5mm_EP2.65x1mm");
    assert_eq!(["D2", "E2"].map(|r| nominal(&c, r)), [2.65, 1.0].map(Some));
    let id = &first("TSOP-II-54_22.2x10.16mm_P0.8mm").name;
    assert!(id.starts_with("TSOP-II-54"), "{id}");
    for name in [
        "USON-10_2.5x1.0mm_P0.5mm",
        "VSON-14_4x3mm_P0.5mm",
        "SON50P250X100X60-10N",
    ] {
        let c = first(name);
        assert!(nominal(&c, "D") > nominal(&c, "E"), "{name}");
        assert!(
            c.notes.iter().any(|n| matches!(n, Note::Turned { .. })),
            "{name}"
        );
        generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
    }
    for name in [
        "QFN-32_3x3mm_P0.5mm",
        "QFN-48_4x4mm_P0.5mm",
        "QFN50P400X400X90-48N",
    ] {
        let e = find(name).unwrap_err().to_string();
        assert!(e.contains("contacts at 0.5 mm take"), "{name}: {e}");
    }
}

/// FP-NAME-3.6: names of the KiCad libraries mention every exposed pad.
#[test]
fn an_exposed_pad_is_there_when_the_name_has_it() {
    for (name, pads, assumed) in [
        ("UQFN-12_2x2mm_P0.4mm", 12, false),
        ("UQFN-12-1EP_2x2mm_P0.4mm_EP1x1mm", 13, false),
        ("DFN-8_2x1mm_P0.5mm", 8, false),
        ("QFN-32 5x5", 33, true),
        ("QFN-32", 33, true),
        ("QFN-33", 33, false),
    ] {
        let c = first(name);
        let made = generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
        assert_eq!(made.footprint.lands.len(), pads, "{name}");
        assert_eq!(
            c.notes.contains(&Note::PadAssumed),
            assumed,
            "{name}: {:?}",
            c.notes
        );
    }
}

/// FP-NAME-3.3: what a chip candidate is, and lands for hand soldering.
#[test]
fn a_chip_says_what_it_is() {
    let found = find("0402").unwrap();
    let is = |c: &Candidate| c.spec.family.as_ref().and_then(Family::part);
    for (c, part, text) in [
        (
            &found[0],
            PartKind::Resistor,
            "Chip resistor 0402 (1005 metric), thick-film resistor height",
        ),
        (
            &found[1],
            PartKind::Capacitor,
            "Chip capacitor 0402 (1005 metric)",
        ),
        (
            &found[2],
            PartKind::Inductor,
            "Chip inductor 0402 (1005 metric)",
        ),
    ] {
        assert_eq!((is(c), c.description.as_str()), (Some(part), text));
    }
    assert_eq!(is(&first("SOIC-8")), None);
    for (name, part) in [
        (
            "R_0603_1608Metric_Pad0.98x0.95mm_HandSolder",
            PartKind::Resistor,
        ),
        (
            "C_0603_1608Metric_Pad1.08x0.95mm_HandSolder",
            PartKind::Capacitor,
        ),
    ] {
        let c = first(name);
        assert_eq!((c.name.as_str(), is(&c)), ("0603", Some(part)));
        assert!(c.notes.contains(&Note::HandSoldering), "{name}");
    }
    assert!(find("R_0603_1608Metric_Nonsense").is_err());
}

/// FP-NAME-3.7: words that are not understood are said, and a part of another kind is none.
#[test]
fn words_that_are_not_read_are_noted() {
    let unread = |name: &str| {
        let mut notes = first(name).notes.into_iter();
        notes.find_map(|n| match n {
            Note::NotRead { words } => Some(words),
            _ => None,
        })
    };
    for (name, words) in [
        ("DIP-8_W7.62mm_LongPads", Some("LongPads")),
        ("DIP-10_W7.62mm_Socket", Some("Socket")),
        ("SOIC-8_3.9x4.9mm_P1.27mm", None),
        ("TO-220-3_Vertical", None),
        ("QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm_ThermalVias", None),
    ] {
        assert_eq!(unread(name), words.map(|w| vec![w.to_owned()]), "{name}");
    }
    let e = find("DIP-16_W7.62mm_SMDSocket_SmallPads").unwrap_err();
    assert!(e.to_string().contains("another part"), "{e}");
}

/// FP-NAME-3.8: names of datasheets and distributors.
#[test]
fn names_of_makers_and_distributors() {
    for (name, id) in [
        ("8-SOIC (0.154\", 3.90mm Width)", "MS-012-AA"),
        ("16-SOIC (0.295\", 7.50mm Width)", "MS-013-AA"),
        ("SOT-23-3 (TO-236)", "SOT-23"),
        ("Small signal (TO-236)", "SOT-23"),
        ("TDSON-8", "MO-240-AA"),
        ("PG-TDSON-8", "MO-240-AA"),
        ("SOD-106", "SMA"),
    ] {
        assert_eq!(first(name).name, id, "{name}");
    }
    assert!(ids("MO-187").contains(&"MSOP-8".to_owned()));
    for (name, pads, body) in [
        ("UFBGA-144_7x7mm_Layout12x12_P0.5mm", 144, ["E", "D"]),
        ("ST_WLCSP-49_3.3x3.4mm_Layout7x7_P0.4mm", 49, ["E", "D"]),
        ("UFQFPN48 7x7 0.5", 49, ["E", "D"]),
        ("VFQFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm", 33, ["E", "D"]),
        ("X2SON-8_1.4x1mm_P0.35mm", 8, ["E", "D"]),
        ("LGA-14_3x2.5mm_P0.5mm_LayoutBorder3x4Y", 14, ["E", "D"]),
        ("Bosch_LGA-64_8x8mm_Layout8x8_P0.8mm", 64, ["E", "D"]),
    ] {
        let c = first(name);
        let made = generate(&c.spec, Pick::Nom, &BTreeMap::new()).unwrap();
        assert_eq!(made.footprint.lands.len(), pads, "{name}");
        for row in body {
            assert_eq!(c.origins[row], Origin::Name, "{name} {row}");
        }
    }
    for (name, why) in [
        ("SOT-583-8", "SOT-583 is not built in"),
        ("LGA-16_3x3mm_P0.5mm", "the layout of its lands"),
    ] {
        let e = find(name).unwrap_err().to_string();
        assert!(e.contains(why), "{name}: {e}");
    }
}

/// FP-NAME-1.7: a candidate and its notes are data.
#[test]
fn a_candidate_is_read_back() {
    let c = first("BGA91C80P9X15_800X1300X120N");
    assert!(
        c.notes.contains(&Note::LeftOut { count: 44, of: 135 }),
        "{:?}",
        c.notes
    );
    let text = serde_json::to_string(&c).unwrap();
    assert!(
        text.contains(r#"{"kind":"left_out","count":44,"of":135}"#),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<Candidate>(&text).unwrap(), c);
    let note = Note::LeftOut { count: 3, of: 64 };
    assert_eq!(
        note.to_string(),
        "3 of 64 contacts are left out: list them in pins.missing"
    );
}

/// FP-OUT-1.6
#[test]
fn an_outline_is_data() {
    let all: &'static [footprint_tools::jedec::Outline] = footprint_tools::jedec::outlines();
    let o = all.iter().find(|o| o.id == "SOT-23").unwrap();
    let v = serde_json::to_value(o).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    let mut want = [
        "jedec",
        "standard",
        "description",
        "aliases",
        "family",
        "dims",
    ];
    want.sort_unstable();
    assert_eq!(keys, want);
    assert_eq!(
        (&v["jedec"], &v["aliases"][0]),
        (&"SOT-23".into(), &"SOT-23-3".into())
    );
    let spec: Spec = serde_json::from_value(serde_json::json!({"dims": v["dims"]})).unwrap();
    assert_eq!(spec.dims.get("e").unwrap().nominal(), 0.95);
}
