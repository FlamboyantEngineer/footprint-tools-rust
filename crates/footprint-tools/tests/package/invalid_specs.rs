//! Specs with impossible, non-finite or huge values are refused with a message, never a panic.

use std::collections::BTreeMap;

use crate::common::{self, extra_pad, try_make};
use footprint_tools::dim::Dim;
use footprint_tools::{Error, Pick, Spec, codes, ecad, export, generate, jedec};
use serde_json::{Value, json};

/// The message of a spec that does not read or makes no package.
fn refused(text: &str) -> String {
    match try_make(text) {
        Err(Error::Parse(m)) => m,
        _ => common::refused(text),
    }
}

const CUSTOM: &str = "family = { type = \"custom\" }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n";

#[test]
fn impossible_dimensions_are_refused_by_name() {
    for (jedec, dims, name) in [
        ("MS-012-AA", "A = 0.05", "A1"),
        ("MS-012-AA", "A = 0.0", "dims.A "),
        ("MS-012-AA", "A = nan", "finite"),
        ("MS-012-AA", "E = inf", "finite"),
        ("MS-012-AA", "E = { nom = nan }", "finite"),
        ("MS-012-AA", "E = 1e300", "dims.E"),
        ("MS-012-AA", "e = 0.0", "dims.e"),
        ("MS-012-AA", "D = -5.0", "dims.D"),
        ("MS-012-AA", "b = [0.5, 0.3]", "dims.b"),
        ("MS-012-AA", "b = [0.3, 0.6, 0.5]", "dims.b"),
        ("QFN-32-5x5-0.5", "A = 0.0", "dims.A "),
        ("BGA-64-5x5-0.5", "b = 0.0", "dims.b"),
        ("BGA-64-5x5-0.5", "b = -0.3", "dims.b"),
        ("BGA-64-5x5-0.5", "A1 = -0.1", "dims.A1"),
        ("BGA-64-5x5-0.5", "A1 = 0.0", "dims.A1"),
        ("0603", "L = 0.0\nW = 0.0\nT = 0.0\nt = 0.0", "dims."),
    ] {
        let m = refused(&format!("jedec = \"{jedec}\"\n[dims]\n{dims}"));
        assert!(m.contains(name), "{jedec} {dims}: {m}");
    }
    // A symbol the datasheet names otherwise is checked under that name.
    let m = refused("jedec = \"MS-012-AA\"\naliases = { L = \"Lp\" }\n[dims]\nLp = 0.0");
    assert!(m.contains("dims.Lp"), "{m}");
}

/// FP-VAL-1.3: a form shows the message beside the field.
#[test]
fn an_error_says_where_it_is() {
    let soic = |more: &str| format!("jedec = 'MS-012-AA'\n{more}");
    let custom = |more: &str| format!("{CUSTOM}{more}");
    for (text, at) in [
        (soic("dims = { E = 1e300 }"), "dims.E"),
        (soic("dims = { b = [0.5, 0.3] }"), "dims.b"),
        (
            soic("aliases = { L = 'Lp' }\ndims = { Lp = 0.0 }"),
            "dims.Lp",
        ),
        (
            soic("[[markings]]\ntext = 'A'\ncolor = 'mauve-ish'"),
            "markings[0].color",
        ),
        (
            custom(&(extra_pad("1", "") + &extra_pad("2", "drill = -2.0"))),
            "pins.extra[1].drill",
        ),
        (
            "jedec = '0805'\nvalues = { resistance = 'lots' }".into(),
            "values.resistance",
        ),
        ("family = { type = 'chip' }".into(), "dims.L"),
        ("jedec = 'nothing'".into(), "jedec"),
        ("name = 'x'".into(), "family"),
    ] {
        let e = try_make(&text).expect_err(&text);
        assert_eq!(e.at().as_deref(), Some(at), "{text}: {e}");
    }
    let mut spec = Spec::from_toml(&soic("")).expect("a spec");
    spec.dims.0.insert(
        "b".into(),
        Dim {
            nom: Some(f64::NAN),
            ..Dim::default()
        },
    );
    let e = generate(&spec, Pick::Nom, &BTreeMap::new()).expect_err("not a number");
    let at = e.at().expect("a place").into_owned();
    assert!(at.starts_with("dims.b"), "{at}: {e}");
}

#[test]
fn impossible_pads_and_markings_are_refused() {
    let terminal = |t: &str| {
        extra_pad(
            "1",
            &format!("terminals = [{{ edge = \"left\", at = 0.0, {t} }}]"),
        )
    };
    for text in [
        extra_pad("1", "drill = -2.0"),
        extra_pad("1", "drill = 0.0"),
        extra_pad("1", "boxes = [[0.0, 0.0, nan, 1.0]]"),
        extra_pad("1", "boxes = [[0.0, 0.0, 1.0, 1.0], [0.0, 0.0, inf, 2.0]]"),
        extra_pad("1", "radius = -0.1"),
        extra_pad("1", "rotation = nan"),
        extra_pad("1", "lead_height = 0.0"),
        terminal("width = 0.3, length = -1.0"),
        terminal("width = 0.0, length = 1.0"),
        terminal("width = [0.4, 0.2], length = 1.0"),
        extra_pad("1", "") + "[[markings]]\ntext = \"A\"\nheight = nan",
        extra_pad("1", "") + "[[markings]]\ntext = \"A\"\nheight = 0.0",
        extra_pad("1", "") + "[footprint.ipc]\ntoe = nan",
        extra_pad("1", "") + "[pin1]\nkind = \"dot\"\ndiameter = 0.0",
        extra_pad("1", "") + "[body]\ndraft = 4.0",
    ] {
        refused(&format!("{CUSTOM}{text}"));
    }
    // Overrides that leave no land.
    refused("jedec = \"MS-012-AA\"\n[footprint.ipc]\nround_off = 0.0");
    refused("jedec = \"MS-012-AA\"\n[footprint.drawn]\nouter = 4.0\ninner = 5.0\nwidth = 0.6");
    refused("jedec = \"MS-012-AA\"\n[pins.overrides]\n2 = { lead_width = -3.0 }");
}

#[test]
fn free_form_copper_and_openings_need_an_outline_after_rounding() {
    let tiny = "[[0.0, 0.0, 0.00001, 0.00001]]";
    let full = "[[-0.5, -0.5, 0.5, 0.5]]";
    for (boxes, metal) in [(tiny, full), (full, tiny)] {
        let text =
            format!("{CUSTOM}[[pins.extra]]\nnumber = '1'\nboxes = {boxes}\nmetal = {metal}");
        let message = refused(&text);
        assert!(message.contains("pad 1 leave no area"), "{message}");
    }
}

#[test]
fn lands_and_openings_must_survive_rounding_to_board_units() {
    let extra = |width: &str, more: &str| {
        format!("{CUSTOM}[[pins.extra]]\nnumber = '1'\nsize = [{width}, 1.0]\n{more}")
    };
    assert!(refused(&extra("0.0000004", "")).contains("no size"));
    let mask = "mask_defined = 0.1000006\nno_paste = true";
    assert!(refused(&extra("0.0000006", mask)).contains("mask opening"));

    // The remaining width would round to 1 nm if the margin were applied before conversion.
    let soic = |margin: &str| {
        format!(
            "jedec = 'MS-012-AA'\npins.overrides.1.size = [1.0, 0.2]\n\
            footprint.paste_margin = {margin}"
        )
    };
    assert!(refused(&soic("-0.0999996")).contains("paste_margin"));
    let made = try_make(&soic("-0.0999994")).expect("2 nm of paste left");
    let pad = &ecad::pads(&made.footprint.lands[0])[0];
    assert_eq!(
        pad.size.height + 2 * pad.paste_margin.unwrap_or_default(),
        2
    );
}

#[test]
fn counts_are_bounded() {
    let dims = "dims = { A = 1.0, A1 = 0.1, b = 0.3, e = 0.5, D = 5.0, E = 5.0, E1 = 4.0, D1 = 4.0, L = 0.4 }\n";
    for family in [
        "{ type = \"gull_wing_dual\", pins = 4000000000 }",
        "{ type = \"gull_wing_dual\", pins = 9223372036854775806 }",
        "{ type = \"no_lead_dual\", pins = 5000 }",
        "{ type = \"gull_wing_quad\", pins_x = 9223372036854775807, pins_y = 1 }",
        "{ type = \"no_lead_quad\", pins_x = 1, pins_y = 2000000 }",
        "{ type = \"bga\", rows = 3000000, cols = 1 }",
        "{ type = \"bga\", rows = 1, cols = 129 }",
    ] {
        refused(&format!("{dims}family = {family}"));
    }
    for exposed in [
        "paste_grid = [1000000, 1000000]",
        "paste_grid = [9223372036854775807, 9223372036854775807]",
        "paste_grid = [0, 1]",
        "vias = { drill = 0.2, diameter = 0.4, pitch = 1e-9 }",
        "vias = { drill = nan, diameter = 0.4, pitch = 1.0 }",
        "vias = { drill = 1e-10, diameter = 0.4, pitch = 1.0 }",
        "vias = { drill = 0.2, diameter = 0.2000001, pitch = 1.0 }",
    ] {
        refused(&format!(
            "jedec = \"QFN-32-5x5-0.5\"\n[pins.exposed]\n{exposed}"
        ));
    }
}

#[test]
fn explicit_vias_obey_the_same_limit_as_a_grid() {
    let positions = (0..1024)
        .map(|i| {
            format!(
                "[{},{}]",
                f64::from(i % 32 - 16) / 10.0,
                f64::from(i / 32 - 16) / 10.0
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let spec = |extra: &str| {
        format!(
            "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed.vias]\n\
         drill = 0.04\ndiameter = 0.08\npositions = [{positions}{extra}]"
        )
    };
    let made = try_make(&spec("")).unwrap();
    let holes = made.footprint.lands.iter().filter(|l| l.drill.is_some());
    assert_eq!(holes.count(), 1024);
    let message = refused(&spec(",[1.6,1.6]"));
    assert!(
        message.contains("positions") && message.contains("1024"),
        "{message}"
    );
}

/// Whatever one dimension or option is set to, the answer is a footprint or a message.
#[test]
fn no_value_panics() {
    let values = [
        "nan",
        "inf",
        "-inf",
        "0.0",
        "-0.0",
        "-1.0",
        "1e-12",
        "0.001",
        "0.01",
        "0.2",
        "3.0",
        "50.0",
        "1000.0",
        "1e9",
        "1e300",
        "[0.0, 1.0]",
        "[1.0, 0.0]",
        "[0.001, 1.0, 1000.0]",
        "[nan, nan, nan]",
        "\"1.75 MAX 0.069\"",
    ];
    let mut panics = Vec::new();
    let mut run = |text: String| {
        let made = std::panic::catch_unwind(|| {
            for pick in Pick::ALL {
                let Ok(spec) = Spec::from_toml(&text) else {
                    return;
                };
                if let Ok(g) = generate(&spec, pick, &BTreeMap::new()) {
                    for l in &g.footprint.lands {
                        let all = l.size.iter().chain(&l.center);
                        assert!(all.into_iter().all(|v| v.is_finite()), "{l:?}");
                        assert!(l.size.iter().all(|v| *v > 0.0), "{l:?}");
                    }
                    ecad::to_board(&g.footprint, Vec::new());
                    export::glb::write(&g.model, "x");
                }
            }
        });
        if made.is_err() {
            panics.push(text);
        }
    };
    for id in [
        "0603",
        "MS-012-AA",
        "SOT-223",
        "LQFP-32-7x7-0.8",
        "QFN-16-3x3-0.5",
        "BGA-64-5x5-0.5",
    ] {
        let table = jedec::find(id).expect("an outline").table();
        for symbol in table.0.keys().map(String::as_str).chain(["A3", "D2", "E2"]) {
            for v in values {
                run(format!("jedec = \"{id}\"\n[dims]\n{symbol} = {v}\n"));
            }
        }
    }
    for v in &values[..15] {
        for option in [
            "[pins.exposed]\nchamfer",
            "[pins.exposed]\nradius",
            "[pins.exposed]\npaste_coverage",
            "[pins.exposed]\nvias = { drill = 0.2, diameter = 0.4 }\nchamfer",
            "[body]\ndraft",
            "[body]\nparting",
            "[body]\npin1_chamfer",
            "[footprint]\nsilk_width",
            "[footprint]\nsilk_clearance",
            "[footprint]\npaste_margin",
            "[footprint.ipc]\ntoe",
            "[footprint.ipc]\nheel",
            "[footprint.ipc]\nside",
            "[footprint.ipc]\ncourtyard",
            "[footprint.ipc]\nfabrication",
            "[footprint.ipc]\nplacement",
            "[footprint.ipc]\nround_off",
            "[pin1]\nkind = \"dot\"\ndiameter",
            "[[markings]]\ntext = \"AB12\"\nheight",
            "[[markings]]\ntext = \"AB12\"\nrotation",
        ] {
            run(format!("jedec = \"QFN-16-3x3-0.5\"\n{option} = {v}\n"));
        }
        for option in ["radius", "rotation", "mask_defined", "lead_height", "drill"] {
            run(format!(
                "{CUSTOM}{}",
                extra_pad("1", &format!("{option} = {v}"))
            ));
            let boxes = "boxes = [[0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 0.5, 2.0]]";
            run(format!(
                "{CUSTOM}{}",
                extra_pad("1", &format!("{boxes}\n{option} = {v}"))
            ));
        }
        for t in ["width", "length", "setback", "radius"] {
            let rest = if t == "width" { "length" } else { "width" };
            let other = if matches!(t, "width" | "length") {
                ""
            } else {
                "length = 0.5, "
            };
            run(format!(
                "{CUSTOM}{}",
                extra_pad(
                    "1",
                    &format!(
                        "terminals = [{{ edge = \"top\", at = 0.0, {rest} = 0.4, {other}{t} = {v} }}]"
                    )
                )
            ));
        }
    }
    assert!(
        panics.is_empty(),
        "{}:\n{}",
        panics.len(),
        panics.join("---\n")
    );
}

/// FP-PIN-2.8: a plated hole leaves a ring of its pad.
#[test]
fn a_pad_no_larger_than_its_hole_is_refused() {
    let sized = |size: &str| {
        try_make(&format!(
            "jedec = 'DIP-8'\n[pins.overrides]\n1 = {{ size = {size} }}"
        ))
    };
    for size in ["[0.5, 0.5]", "[1.05, 2.0]"] {
        match sized(size) {
            Err(Error::Invalid(m)) => assert!(m.contains("pad 1") && m.contains("1.05"), "{m}"),
            Err(e) => panic!("{size}: {e}"),
            Ok(_) => panic!("{size}: made"),
        }
    }
    assert!(sized("[1.3, 1.3]").is_ok());
}

/// FP-FAM-1.9: in a staggered grid the nearest contact need not be a diagonal one.
#[test]
fn terminal_spacing_counts_populated_grid_positions_and_header_rows() {
    let grid = |prefix: &str, rows: usize, cols: usize, x: f64, y: f64| {
        format!(
            "family = {{ type = 'grid_array', prefix = '{prefix}', rows = {rows}, cols = {cols}, staggered = true }}\n\
             dims = {{ A = 1.6, A1 = 0.5, b = 0.6, D = 5.0, E = 5.0, eE = {x}, eD = {y} }}"
        )
    };
    for text in [
        grid("BGAS", 1, 3, 0.3, 1.0),
        grid("BGAS", 3, 2, 1.0, 0.3),
        grid("PCGA", 2, 2, 0.5, 0.5),
    ] {
        let error = try_make(&text).expect_err(&text);
        assert_eq!(error.at().as_deref(), Some("dims.b"), "{text}: {error}");
    }
    // Round contacts fit on the same diagonal. In a 2 by 2 grid there is no third column.
    for text in [grid("BGAS", 2, 2, 0.5, 0.5), grid("BGAS", 2, 2, 0.3, 1.0)] {
        try_make(&text).expect(&text);
    }
    let header = "family = { type = 'header', rows = 2, pins = 1 }\n\
                  dims = { e = 2.54, e1 = 0.64, A = 8.5 }";
    let error = try_make(header).expect_err(header);
    assert_eq!(error.at().as_deref(), Some("dims.e1"), "{error}");
}

/// FP-FAM-7.1 and FP-FAM-7.2: two terminals do not meet in the middle.
#[test]
fn terminals_that_meet_are_refused() {
    let melf =
        |t: f64| format!("family = {{ type = 'melf' }}\ndims = {{ L = 3.5, D = 1.5, t = {t} }}");
    let m = refused(&melf(1.9));
    assert!(m.contains("1.9") && m.contains("3.5"), "{m}");
    assert!(try_make(&melf(0.4)).is_ok());
    let can = |foot: f64| {
        format!(
            "family = {{ type = 'can' }}\ndims = {{ L = 6.0, Lp = {foot}, b = 0.8, D = 5.3, E = 5.3, A = 5.4 }}"
        )
    };
    let m = refused(&can(3.5));
    assert!(m.contains("3.5") && m.contains('6'), "{m}");
    assert!(try_make(&can(2.0)).is_ok());
}

/// FP-FAM-7.15: a prefix that would choose another form without a word is an error.
#[test]
fn a_prefix_that_chooses_no_form_is_refused() {
    let rows = |prefix: &str| {
        format!(
            "family = {{ type = 'small_outline', prefix = '{prefix}', pins = 8 }}\n\
             dims = {{ A = 1.6, b = 0.4, D = 4.9, E = 6.0, E1 = 3.9, e = 1.27, L = 0.6 }}"
        )
    };
    let m = refused(&rows("SOIC"));
    assert!(
        m.contains("\"SOIC\"") && m.contains("SOJ") && m.contains("SOTFL"),
        "{m}"
    );
    let m = refused(&rows("sotfl"));
    assert!(m.contains("\"SOTFL\""), "{m}");
    assert!(try_make(&rows("SOTFL")).is_ok());
    let grid = |prefix: &str| {
        format!(
            "family = {{ type = 'grid_array', prefix = '{prefix}', rows = 4, cols = 4 }}\n\
             dims = {{ A = 1.6, A1 = 0.3, b = 0.4, D = 5.0, E = 5.0, e = 1.0 }}"
        )
    };
    assert!(refused(&grid("bgas")).contains("\"BGAS\""));
    assert!(refused(&grid("XPGA")).contains("PGA"));
    let array = |prefix: &str| {
        format!(
            "family = {{ type = 'chip_array', prefix = '{prefix}', pins = 8 }}\n\
             dims = {{ A = 0.5, b = 0.3, D = 3.2, E = 1.6, e = 0.8, L = 0.3 }}"
        )
    };
    assert!(refused(&array("RESARRAY")).contains("CAV"));
    // What it is an array of is only a name.
    assert!(try_make(&array("VARCAF")).is_ok());
    // Where the prefix changes no more than the look, a note says that it is not known.
    let chip = |prefix: &str| {
        format!(
            "family = {{ type = 'chip', prefix = '{prefix}' }}\n\
             dims = {{ L = 2.0, W = 1.25, T = 0.5, t = 0.4 }}"
        )
    };
    let made = try_make(&chip("ANTC")).expect("generates");
    assert!(made.notes.iter().any(|n| n.code == codes::UNKNOWN_PREFIX
        && n.items == ["ANTC"]
        && n.message.contains("RESC")));
    assert!(refused(&chip("capc")).contains("\"CAPC\""));
    let made = try_make(&chip("CAPC")).expect("generates");
    assert_eq!(made.notes, []);
}

/// FP-VAL-4.9: a row or a grid of contacts is not longer than its side of the body.
#[test]
fn contacts_past_the_corner_of_the_body_are_refused() {
    let sized = |family: &str, dims: &str| {
        try_make(&format!("family = {{ {family} }}\ndims = {{ {dims} }}"))
    };
    let son = "type = 'no_lead_dual', pins = 12";
    let turned = "A = 0.8, D = 2.0, E = 3.0, b = 0.25, L = 0.4, e = 0.5";
    match sized(son, turned) {
        Err(Error::Invalid(m)) => {
            assert!(
                m.contains("2.5 mm apart along Y") && m.contains("2 mm long"),
                "{m}"
            );
        }
        other => panic!("{:?}", other.map(|g| g.footprint.name)),
    }
    assert!(sized(son, &turned.replace("2.0, E = 3.0", "3.0, E = 2.0")).is_ok());
    for (family, dims) in [
        (
            "type = 'no_lead_quad', pins_x = 4, pins_y = 12",
            "A = 0.8, D = 7.0, E = 4.0, b = 0.25, L = 0.4, e = 0.5",
        ),
        (
            "type = 'gull_wing_dual', pins = 28",
            "A = 1.2, D = 4.4, E = 11.4, E1 = 9.7, b = 0.25, L = 0.6, e = 0.65",
        ),
        (
            "type = 'bga', rows = 10, cols = 4",
            "A = 1.2, A1 = 0.3, b = 0.4, D = 4.0, E = 8.0, e = 0.8",
        ),
        (
            "type = 'grid_array', prefix = 'LGA', rows = 4, cols = 10",
            "A = 1.2, b = 0.4, D = 8.0, E = 4.0, e = 0.8",
        ),
    ] {
        match sized(family, dims) {
            Err(Error::Invalid(m)) => assert!(m.contains("the outer contacts"), "{m}"),
            other => panic!("{family}: {:?}", other.map(|g| g.footprint.name)),
        }
    }
    // The contacts that a package lacks do not count, and lands of a drawing stand as they are.
    let few = "[pins]\nmissing = ['1', '6', '7', '12']";
    assert!(
        try_make(&format!(
            "family = {{ {son} }}\ndims = {{ {turned} }}\n{few}"
        ))
        .is_ok()
    );
    let drawn = "footprint.drawn = { outer = 3.4, inner = 1.8, width = 0.3 }";
    assert!(
        try_make(&format!(
            "{drawn}\nfamily = {{ {son} }}\ndims = {{ {turned} }}"
        ))
        .is_ok()
    );
}

/// Every number of a schema with a least or a greatest value of its own, by its path: that value and
/// whether it is one that the number can have.
fn bounds(schema: &Value, path: &str, out: &mut Vec<(String, f64, bool)>) {
    for (key, of) in schema["properties"].as_object().into_iter().flatten() {
        let at = format!("{path}.{key}");
        bounds(of, &at, out);
        let pair = of["type"] == "array" && of["items"]["type"] == "number";
        let (at, of) = if pair {
            (format!("{at}[]"), &of["items"])
        } else {
            (at, of)
        };
        if of["type"] != "number" {
            continue;
        }
        for (limit, allowed) in [
            ("minimum", true),
            ("exclusiveMinimum", false),
            ("maximum", true),
        ] {
            if let Some(limit) = of[limit].as_f64() {
                out.push((at.clone(), limit, allowed));
            }
        }
    }
}

/// A spec with this number at a path of its schema, and what the objects around it need.
fn with_number(path: &str, v: f64) -> Value {
    let mut value = match path.strip_suffix("[]") {
        Some(_) => json!([v, v]),
        None => json!(v),
    };
    for key in path.trim_end_matches("[]").rsplit('.') {
        value = json!({ key: value });
        let needed: &[&str] = match key {
            "outer" | "inner" | "width" | "outer_y" | "inner_y" => &["outer", "inner", "width"],
            "drill" | "diameter" | "pitch" => &["drill", "diameter"],
            _ => &[],
        };
        for other in needed.iter().filter(|other| **other != key) {
            value[other] = json!(0.5);
        }
    }
    value["jedec"] = json!("QFN-32-5x5-0.5");
    value
}

/// FP-VAL-2.9: what the schema refuses is an error, and nothing is quietly made another number.
#[test]
fn numbers_outside_the_range_of_the_schema_are_refused() {
    let schema = footprint_tools::spec::schema();
    let mut all = Vec::new();
    for part in ["body", "footprint", "inside", "pins"] {
        let of = &schema["properties"][part];
        bounds(of, part, &mut all);
    }
    for at in [
        "pins.exposed.paste_coverage",
        "body.parting",
        "footprint.ipc.placement",
    ] {
        assert!(all.iter().any(|(path, ..)| path == at), "{at}");
    }
    let made = |v: &Value| {
        let spec = Spec::from_json(&v.to_string()).expect("reads");
        generate(&spec, Pick::Nom, &BTreeMap::new())
    };
    let mut taken = Vec::new();
    for (path, limit, allowed) in all {
        let step = if limit > 0.5 { 0.25 } else { -0.25 };
        let wrong = if allowed { limit + step } else { limit };
        let Err(error) = made(&with_number(&path, wrong)) else {
            taken.push(format!("{path} = {wrong} is accepted"));
            continue;
        };
        // What is wrong only with another number beside it has no path.
        if let Some(at) = error.at()
            && !at.starts_with(path.trim_end_matches("[]"))
        {
            taken.push(format!("{path} = {wrong}: {at}: {error}"));
        }
    }
    assert!(taken.is_empty(), "{taken:#?}");
    for (path, v) in [
        ("pins.exposed.paste_coverage", 1.0),
        ("pins.exposed.paste_coverage", 0.02),
        ("body.parting", 0.0),
        ("footprint.ipc.placement", 0.0),
        ("footprint.ipc.fabrication", 0.05),
    ] {
        if let Err(e) = made(&with_number(path, v)) {
            panic!("{path} = {v}: {e}");
        }
    }
}

/// FP-VAL-4.11, FP-VAL-2.9 and FP-BODY-5.1: the parting line is on the largest body, and a tolerance is
/// a number above 0.
#[test]
fn a_parting_line_over_the_body_and_an_impossible_tolerance_are_refused() {
    let at = |text: &str| {
        let error = try_make(text).expect_err(text);
        error.at().unwrap_or_default().into_owned()
    };
    let soic = |v: &str| format!("jedec = 'MS-012-AA'\nbody.parting = {v}");
    assert_eq!(at(&soic("50")), "body.parting");
    try_make(&soic("1.7")).expect("within the largest body");
    let resistor =
        |v: &str| format!("jedec = '0805'\nvalues = {{ resistance = '4k7', tolerance = '{v}' }}");
    for wrong in ["nan", "-5", "0", "inf", "some"] {
        assert_eq!(at(&resistor(wrong)), "values.tolerance", "{wrong}");
    }
    let code = |v: &str| {
        let made = try_make(&resistor(v)).expect("a resistor");
        made.model.markings[0].text.clone()
    };
    assert_eq!(code(" "), code("1"));
    assert_ne!(code("5 %"), code("1"));
}

/// FP-VAL-4.12, FP-FAM-2.3: the author did not give a draft, or the size of a land.
#[test]
fn an_error_names_what_the_spec_has() {
    for id in [
        "SMA",
        "SOD-123",
        "MS-012-AA",
        "LQFP-32-7x7-0.8",
        "TO-252-3",
        "SOT-89",
    ] {
        for height in [5.0, 23.0, 200.0] {
            let text = format!("jedec = '{id}'\ndims.A = {height}");
            if let Err(e) = try_make(&text) {
                assert!(!e.to_string().contains("draft"), "{text}: {e}");
            }
        }
    }
    for (more, at) in [
        ("dims = { D2 = 6.0, E2 = 3.0 }", "dims.D2"),
        ("dims = { D2 = 3.0, E2 = 6.0 }", "dims.E2"),
        (
            "aliases = { E2 = 'X' }\ndims = { D2 = 3.0, X = 6.0 }",
            "dims.X",
        ),
        ("pins.exposed.size = [6.0, 3.0]", "pins.exposed.size"),
    ] {
        let error = try_make(&format!("jedec = 'QFN-32-5x5-0.5'\n{more}")).expect_err(more);
        assert_eq!(error.at().as_deref(), Some(at), "{more}: {error}");
        assert!(error.to_string().contains(at), "{error}");
    }
    // A message has lengths, not rows of a table.
    let chip = "family.type = 'chip_feedthrough'\ndims = { L = 2, W = 1.25, T = 0.85, t = 0.3, t1 = 0.25, b1 = ";
    for text in [
        format!("{chip}1.5 }}"),
        format!("{chip}0.5, b = 1.5 }}"),
        "family = { type = 'standoff', prefix = 'STDE' }\ndims = { M = 3, D = 3, A = 5, L1 = 6 }"
            .into(),
    ] {
        let message = refused(&text);
        assert!(
            message.contains(" mm") && !message.contains("BSC"),
            "{message}"
        );
    }
}
