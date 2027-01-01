//! Names of one package however its spec is written, and spec files that say a thing twice.

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::spec::Naming;
use footprint_tools::{Error, Pick, Settings, Spec, generate_with, lookup};

fn name(text: &str, naming: Naming) -> String {
    let settings = Settings {
        naming,
        ..Settings::default()
    };
    let spec = Spec::from_toml(text).unwrap();
    let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings);
    made.unwrap_or_else(|e| panic!("{text}: {e}"))
        .footprint
        .name
}

#[test]
fn library_names_of_the_built_in_outlines() {
    for (id, expected) in [
        ("01005", "R_01005_0402Metric"),
        ("0201", "R_0201_0603Metric"),
        ("0402", "R_0402_1005Metric"),
        ("0603", "R_0603_1608Metric"),
        ("1608M", "R_0603_1608Metric"),
        ("0805", "R_0805_2012Metric"),
        ("1206", "R_1206_3216Metric"),
        ("1210", "R_1210_3225Metric"),
        ("2512", "R_2512_6332Metric"),
        ("sot-23", "SOT-23"),
        ("sc-70", "SC-70"),
        ("EIA-3216-18", "CP_EIA-3216-18"),
        ("SMA", "D_SMA"),
        ("FUSE-1206-LAMINATE", "Fuse_1206-LAMINATE"),
    ] {
        assert_eq!(name(&format!("jedec = '{id}'"), Naming::Kicad), expected);
    }
    // Near the code or near the size that it stands for.
    for (size, expected) in [
        ("L = 2.0, W = 1.2", "R_0805_2012Metric"),
        ("L = 2.0, W = 1.3", "R_0805_2012Metric"),
        ("L = 6.3, W = 3.2", "R_2512_6332Metric"),
        ("L = 2.0, W = 1.35", "R_2014Metric"),
    ] {
        let text = format!("jedec = '0805'\ndims = {{ {size} }}");
        assert_eq!(name(&text, Naming::Kicad), expected);
    }
    // Between the sizes a chip has its own code only.
    let own = "jedec = '0805'\ndims = { L = 2.2, W = 1.4 }";
    assert_eq!(name(own, Naming::Kicad), "R_2214Metric");
    let spec = Spec::from_toml("jedec = 'sot-23'").unwrap();
    let made = footprint_tools::generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
    assert_eq!(made.footprint.tags, ["SOT-23"]);
}

/// FP-ART-2.5: a kind without a letter of its own is not a diode.
#[test]
fn the_class_of_a_part_is_that_of_its_prefix() {
    for (prefix, class) in [
        ("RESC", "R"),
        ("CAPPC", "CP"),
        ("VARC", "RV"),
        ("THRMC", "TH"),
        ("BEADC", "L"),
        ("DIOC", "D"),
        ("HALLC", "HALLC"),
    ] {
        let text = format!(
            "family = {{ type = 'chip', prefix = '{prefix}' }}\n\
             dims = {{ L = 1.6, W = 0.8, T = 0.5, t = 0.3 }}"
        );
        assert_eq!(
            name(&text, Naming::Kicad),
            format!("{class}_0603_1608Metric")
        );
    }
    outlines::each_outline(|o| {
        let name = name(&format!("jedec = '{}'", o.id), Naming::Kicad);
        let family = o.family();
        let diode = family
            .prefix()
            .is_none_or(|p| p.starts_with("DIO") || p.starts_with("SOD"));
        assert!(diode || !name.starts_with("D_"), "{}: {name}", o.id);
    });
}

/// The names of both styles are read back as the outline they were made from.
#[test]
fn names_of_the_built_in_outlines_are_read_back() {
    outlines::each_outline(|o| {
        for naming in [Naming::Ipc, Naming::Kicad] {
            let name = name(&format!("jedec = '{}'", o.id), naming);
            let found = lookup::find(&name).unwrap_or_else(|e| panic!("{}: {name}: {e}", o.id));
            assert!(
                found.iter().any(|c| c.name == o.id),
                "{}: {name}: {:?}",
                o.id,
                found.iter().map(|c| &c.name).collect::<Vec<_>>()
            );
        }
    });
}

#[test]
fn a_bga_name_has_its_pitches() {
    let of = |pitch: &str| {
        name(
            &format!(
                "family = {{ type = 'bga', rows = 4, cols = 4 }}\n\
                 dims = {{ A = 1.0, A1 = 0.2, b = 0.3, D = 3.0, E = 3.0, {pitch} }}"
            ),
            Naming::Kicad,
        )
    };
    assert_eq!(of("e = 0.5"), "BGA-16_3.0x3.0mm_Layout4x4_P0.5mm");
    assert_eq!(
        of("eD = 0.5, eE = 0.5"),
        "BGA-16_3.0x3.0mm_Layout4x4_P0.5mm"
    );
    assert_eq!(
        of("eD = 0.5, eE = 0.65"),
        "BGA-16_3.0x3.0mm_Layout4x4_P0.65x0.5mm"
    );
}

#[test]
fn a_package_has_one_name_in_every_unit() {
    let mils = [
        ("A", 75.0),
        ("A1", 5.0),
        ("b", 16.0),
        ("E", 175.0),
        ("E1", 100.0),
        ("D", 190.0),
        ("e", 50.0),
        ("L", 30.0),
    ];
    let of = |unit: &str, k: f64| {
        let rows: Vec<String> = (mils.iter())
            .map(|(s, v)| format!("{s} = {:.6}", v * k))
            .collect();
        let rows = rows.join("\n");
        let family = "family = { type = 'gull_wing_dual', pins = 8 }";
        name(
            &format!("units = '{unit}'\n{family}\n[dims]\n{rows}"),
            Naming::Ipc,
        )
    };
    let mm = of("mm", 0.0254);
    assert_eq!((of("mil", 1.0), of("in", 0.001)), (mm.clone(), mm));
}

#[test]
fn every_pad_counts_in_a_name() {
    let of = |last: &str| {
        let pad = |number: &str, x: f64| {
            format!("[[pins.extra]]\nnumber = '{number}'\nat = [{x}, 0]\nsize = [1, 1]\n")
        };
        name(
            &format!(
                "family = {{ type = 'custom' }}\ndims = {{ A = 1.0, D = 5.0, E = 5.0 }}\n{}{}{}",
                pad("1", -2.0),
                pad("2", 2.0),
                pad(last, 0.0)
            ),
            Naming::Ipc,
        )
    };
    assert_eq!(of("EP"), of("3"));
    assert!(of("EP").ends_with("-3N"), "{}", of("EP"));
}

#[test]
fn json_with_a_repeated_or_an_unknown_key_is_refused() {
    for (text, key) in [
        (r#"{"dims":{"b":[0.3,0.4],"b":[0.5,0.6]}}"#, "b"),
        (r#"{"dims":{"b":{"min":0.3,"min":0.4}}}"#, "min"),
        (r#"{"pins":{"rename":{"1":"A","1":"B"}}}"#, "1"),
        (r#"{"pins":{"overrides":{"1":{},"1":{}}}}"#, "1"),
        (r#"{"values":{"part":"A","part":"B"}}"#, "part"),
        (r#"{"aliases":{"L":"A","L":"B"}}"#, "L"),
        (
            r##"{"model":{"colors":{"a":"#000000","a":"#ffffff"}}}"##,
            "a",
        ),
        (r#"{"pin1":{"kind":"none","diametr":1}}"#, "diametr"),
        (r#"{"pin1":{"kind":"dot","diametr":1}}"#, "diametr"),
    ] {
        match Spec::from_json(text) {
            Err(Error::Parse(m)) => assert!(m.contains(key), "{text}: {m}"),
            other => panic!("{text}: {other:?}"),
        }
    }
    for text in [
        "pin1 = { kind = 'none' }",
        "pin1 = { kind = 'dot', diameter = 0.5 }",
    ] {
        let spec = Spec::from_toml(text).unwrap();
        assert_eq!(Spec::from_toml(&spec.to_toml().unwrap()).unwrap(), spec);
        let json = serde_json::to_string(&spec).unwrap();
        assert_eq!(Spec::from_json(&json).unwrap(), spec);
    }
}

#[test]
fn an_infinite_value_is_refused_and_an_empty_row_is_missing() {
    let spec = |a: &str| Spec::from_toml(&format!("jedec = 'MS-012-AA'\ndims = {{ A = {a} }}"));
    assert!(matches!(spec("[1.35, 1.6, inf]"), Err(Error::Parse(_))));
    assert!(matches!(spec("[-inf, 1.6]"), Err(Error::Parse(_))));
    let made = |text: &str| {
        let spec = Spec::from_toml(text).unwrap();
        footprint_tools::generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap()
    };
    assert_eq!(
        made("jedec = 'MS-012-AA'\ndims = { A = [nan, nan, nan] }"),
        made("jedec = 'MS-012-AA'")
    );
}

/// FP-FAM-8.6: a square bridge rectifier is called by its side.
#[test]
fn a_square_bridge_has_its_side_in_its_library_name() {
    for side in [15, 25] {
        let text = format!(
            "family = {{ type = 'round_can', prefix = 'BR', pins = 4 }}\n\
             dims = {{ E = {side}, A = 8, b = 1, e = 12 }}"
        );
        assert_eq!(name(&text, Naming::Kicad), format!("BR-4_{side}mm"));
    }
}
