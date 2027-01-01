//! Rules of the pin map, the pads and the exports that a spec author relies on.

use std::collections::BTreeMap;

use crate::common::{extra_pad, refused, try_make};
use crate::outlines;
use ecad_model::board::PadShape;
use footprint_tools::package::{Land, LandShape, Lead, Side};
use footprint_tools::spec::{Corners, Naming};
use footprint_tools::{
    Generated, Pick, Settings, Spec, codes, ecad, export, generate, generate_with,
};

const CUSTOM: &str = "family = { type = \"custom\" }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n";

/// FP-VAL-3.3, FP-FAM-1.8 and FP-EXP-2.1: the body defines a mechanical footprint.
#[test]
fn mechanical_parts_keep_the_body_without_inventing_a_contact() {
    use footprint_tools::explicit::{self, Population};

    let spec = Spec::from_toml(CUSTOM).expect("a spec");
    let made = try_make(&spec.to_toml().expect("a TOML spec")).expect("a mechanical body");
    assert_eq!(made.package.pins.len(), 0);
    assert_eq!(made.footprint.lands.len(), 0);
    assert!(!made.polarized);
    assert!(made.model.solids.iter().any(|s| s.name == "body"));
    assert!(!made.model.solids.iter().any(|s| s.name == "pin1_mark"));
    let board = ecad::library_board(&made);
    assert_eq!(board.pads.len(), 0);
    assert_ne!(board.graphics.len(), 0);
    assert_eq!(board.components[0].models.len(), 1);
    let mounted = ecad::mounted(board, 1.0);
    assert_eq!(mounted.outlines.len(), 1);
    let explicit = explicit::from_generated(&made).expect("a recommendation");
    assert_eq!(explicit.contacts.len(), 0);
    assert_eq!(explicit.first_contact, "");
    for population in [Population::Populated, Population::DoNotPopulate] {
        let board = explicit::build(&explicit, population).expect("artwork without lands");
        assert_eq!(board.pads.len(), 0);
        assert_eq!(board.graphics.len(), 3);
        explicit::verify(&explicit, &board, population).expect("unchanged board");
    }
    // A family with a specified electrical layout still needs a pad.
    assert!(refused("jedec = '0805'\npins = { missing = ['1','2'] }").contains("no pads"));
}

#[test]
fn mechanical_mounting_holes_stay_unplated() {
    let hole = "[footprint]\nholes = [{ at = [0.0, 0.0], diameter = 1.5 }]";
    let made = try_make(&format!("{CUSTOM}{hole}")).expect("a drilled mechanical part");
    assert_eq!(made.package.pins.len(), 0);
    assert_eq!(made.footprint.holes.len(), 1);
    let board = ecad::library_board(&made);
    assert_eq!(board.pads.len(), 1);
    assert_eq!(board.pads[0].kind, ecad_model::board::PadKind::NonPlated);
    assert_eq!(board.pads[0].number, "");
}

#[test]
fn a_stated_corner_radius_reaches_the_board() {
    let radius = |text: &str, number: &str| {
        let g = try_make(text).expect("generates");
        let land = g.footprint.lands.iter().find(|l| l.number == number);
        match ecad::pads(land.expect("the land"))[0].shape {
            PadShape::RoundRect { corner_radius } => corner_radius,
            ref s => panic!("{s:?}"),
        }
    };
    let qfn = "jedec = \"QFN-32-5x5-0.5\"\n";
    assert_eq!(
        radius(&format!("{qfn}[pins.exposed]\nradius = 0.4"), "33"),
        400_000
    );
    let two =
        |more: &str| format!("{CUSTOM}[[pins.extra]]\nnumber = \"1\"\nsize = [2.0, 2.0]\n{more}");
    assert_eq!(radius(&two("radius = 0.4"), "1"), 400_000);
    // Nothing stated: a quarter of the shorter side, 0.25 mm at most.
    assert_eq!(radius(&two(""), "1"), 250_000);
    assert_eq!(radius(&two("shape = \"roundrect\""), "1"), 250_000);
    assert_eq!(radius(qfn, "33"), 250_000);
    let wide = "jedec = \"MS-012-AA\"\n[pins.overrides]\n1 = { size = [2.0, 2.0] }";
    assert_eq!(radius(wide, "1"), 250_000);
    let g = try_make(&format!("{qfn}[pins.exposed]\npaste_grid = [1, 1]")).expect("generates");
    let ep = g.footprint.lands.last().expect("the pad");
    let window = ep.opening(&ep.paste.as_ref().expect("a window")[0]);
    assert!(
        matches!(window.shape, LandShape::RoundRect(k) if (k * window.size[0] - 0.25).abs() < 1e-9),
        "{window:?}"
    );
}

#[test]
fn the_exposed_pad_of_a_custom_package_follows_its_pads() {
    let numbers = |pads: &[&str], more: &str| -> Vec<String> {
        let pads: String = pads
            .iter()
            .map(|n| extra_pad(n, "at = [2.0, 0.0]"))
            .collect();
        let text =
            format!("{CUSTOM}{more}\n{pads}").replace("E = 5.0", "E = 5.0, D2 = 2.0, E2 = 2.0");
        let g = try_make(&text).expect("generates");
        g.footprint.lands.iter().map(|l| l.number.clone()).collect()
    };
    assert_eq!(numbers(&["1", "2"], ""), ["1", "2", "3"]);
    assert_eq!(numbers(&["1", "7"], ""), ["1", "7", "8"]);
    assert_eq!(numbers(&["A", "K"], ""), ["A", "K", "3"]);
    assert_eq!(numbers(&["1"], "pins.exposed.number = \"EP\""), ["1", "EP"]);
}

#[test]
fn a_position_is_missing_or_merged_only_where_it_is() {
    let soic = "jedec = \"MS-012-AA\"\n[pins]\n";
    assert!(refused(&format!("{soic}missing = [\"9\"]")).contains("\"9\""));
    let twice = "merge = [{ pins = [\"5\", \"6\"] }, { pins = [\"6\", \"7\"] }]";
    assert!(refused(&format!("{soic}{twice}")).contains("\"6\""));
    let bga = "jedec = \"BGA-64-5x5-0.5\"\n[pins]\n";
    assert!(try_make(&format!("{bga}missing = [\"C3:F6\", \"A1\"]")).is_ok());
    assert!(refused(&format!("{bga}missing = [\"W30:Y31\"]")).contains("W30:Y31"));
}

#[test]
fn a_merge_uses_the_first_listed_position_still_present() {
    let text = "jedec = 'MS-012-AA'\n[pins]\n\
        numbers = ['1', '2', '3', '4', 'A', 'B', 'C', '8']\n\
        missing = ['7']\nmerge = [{ pins = ['7', '6', '5'], pad = 'separate' }]\n";
    let made = try_make(text).expect("two joined positions");
    let pin = &made.package.pins[4];
    assert_eq!(pin.id, "6");
    assert_eq!(pin.lands.len(), 2);
    assert!(pin.lands.iter().all(|l| l.number == "B"));
    assert_eq!(pin.leads.len(), 2);

    let edits = "rename = { 5 = 'ignored', 6 = 'OUT' }\n\
        overrides = { 6 = { size = [1.5, 0.5] } }\nno_lead = ['6']";
    let edited = try_make(&format!("{text}{edits}")).expect("edits of the merged pin");
    let pin = &edited.package.pins[4];
    assert!(pin.leads.is_empty(), "{:?}", pin.leads);
    assert_eq!(pin.lands.len(), 2);
    for land in &pin.lands {
        assert_eq!(land.number, "OUT");
        assert_eq!(land.size, [1.5, 0.5]);
    }
}

#[test]
fn units_are_for_the_dimension_table_only() {
    let mil =
        "units = \"mil\"\nfamily = { type = \"custom\" }\ndims = { A = 40, D = 200, E = 200 }\n";
    let g = try_make(&format!("{mil}{}", extra_pad("1", "at = [2.0, 0.0]"))).expect("generates");
    assert!((g.package.body.x - 5.08).abs() < 1e-9);
    let l = &g.footprint.lands[0];
    assert_eq!((l.center, l.size), ([2.0, 0.0], [1.0, 1.0]));
}

#[test]
fn the_height_is_that_of_the_highest_part_at_its_maximum() {
    for (text, height) in [
        ("jedec = \"0603\"", 0.55),
        ("jedec = \"MS-012-AA\"", 1.75),
        ("jedec = \"QFN-32-5x5-0.5\"", 1.0),
    ] {
        for pick in Pick::ALL {
            let spec = Spec::from_toml(text).expect("a spec");
            let g = generate(&spec, pick, &BTreeMap::new()).expect("generates");
            assert!(
                (g.footprint.height - height).abs() < 1e-9,
                "{text}: {}",
                g.footprint.height
            );
        }
    }
}

#[test]
fn exports_of_holes_and_of_nothing() {
    let holes = "[footprint]\nholes = [{ at = [1.5, 2.0], diameter = 0.94 }]";
    let g = try_make(&format!("{CUSTOM}{holes}\n{}", extra_pad("1", ""))).expect("generates");
    let svg = export::svg::write(&g.footprint);
    assert!(
        svg.contains("cx=\"1.5000\" cy=\"-2.0000\" r=\"0.4700\""),
        "{svg}"
    );

    let glb = export::glb::write(&footprint_tools::Model::default(), "empty");
    let length = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + length]).expect("JSON");
    // glTF forbids empty arrays and an empty buffer.
    for key in ["meshes", "materials", "accessors", "bufferViews", "buffers"] {
        assert!(doc.get(key).is_none(), "{key}: {doc}");
    }
    assert!(doc["nodes"][0].get("children").is_none(), "{doc}");
    assert_eq!(glb.len(), 20 + length);
}

/// Clearance between the bounds of two lands.
fn clearance(a: &Land, b: &Land) -> f64 {
    let (p, q) = (a.bounds(), b.bounds());
    let gap = |k: usize| (p[0][k] - q[1][k]).max(q[0][k] - p[1][k]);
    gap(0).max(gap(1))
}

/// FP-LAND-4.1
#[test]
fn an_exposed_pad_keeps_clear_of_gull_wing_leads() {
    let lqfp = |more: &str| {
        try_make(&format!("jedec = \"LQFP-48-7x7-0.5\"\n{more}"))
            .expect("generates")
            .footprint
            .lands
    };
    let soic = |more: &str| {
        try_make(&format!("jedec = \"MS-012-AA\"\n{more}"))
            .expect("generates")
            .footprint
            .lands
    };
    // A pad that only one axis is wide on, and one that is moved to the side.
    for (lands, plain, short) in [
        (
            lqfp("dims = { D2 = 7.0, E2 = 7.0 }"),
            lqfp(""),
            [true, true],
        ),
        (
            lqfp("dims = { D2 = 3.0, E2 = 7.0 }"),
            lqfp(""),
            [true, false],
        ),
        (
            soic("dims = { D2 = 3.0, E2 = 3.4 }"),
            soic(""),
            [true, true],
        ),
        (
            soic("dims = { D2 = 3.0, E2 = 2.4 }\npins.exposed.at = [0.5, 0.0]"),
            soic(""),
            [true, true],
        ),
        (
            soic("dims = { D2 = 3.0, E2 = 2.0 }"),
            soic(""),
            [false, false],
        ),
    ] {
        let (pad, leads) = lands.split_last().expect("lands");
        for (l, p) in leads.iter().zip(&plain) {
            assert!(clearance(l, pad) > 0.2 - 1e-9, "{l:?} {pad:?}");
            let k = usize::from(matches!(l.side, Some(Side::Top | Side::Bottom)));
            assert_eq!(l.size[k] < p.size[k] - 1e-9, short[k], "{l:?} was {p:?}");
            // Only the inner end moves.
            let far = |l: &Land| l.bounds().iter().map(|c| c[k].abs()).fold(0.0, f64::max);
            assert!((far(l) - far(p)).abs() < 1e-9);
            assert!((l.size[1 - k] - p.size[1 - k]).abs() < 1e-9);
        }
    }
    // Lands as drawn stay, and a pad that leaves nothing of the leads is refused.
    let drawn = "footprint.drawn = { outer = 7.0, inner = 3.0, width = 0.6 }\n";
    let lands = soic(&format!("{drawn}dims = {{ D2 = 3.0, E2 = 3.4 }}"));
    assert!((lands[0].size[0] - 2.0).abs() < 1e-9);
    assert!(refused("jedec = \"MS-012-AA\"\ndims = { D2 = 3.0, E2 = 8.0 }").contains("no size"));
}

/// FP-PIN-5.1
#[test]
fn vias_need_a_pitch_or_positions() {
    let qfn = |vias: &str| {
        format!(
            "jedec = \"QFN-32-5x5-0.5\"\npins.exposed.vias = {{ drill = 0.3, diameter = 0.6{vias} }}"
        )
    };
    for vias in ["", ", pitch = 0.0", ", pitch = -1.0"] {
        assert!(refused(&qfn(vias)).contains("pitch"), "{vias}");
    }
    let count = |vias: &str| {
        let g = try_make(&qfn(vias)).expect("generates");
        g.footprint.lands.len() - 33
    };
    assert_eq!(count(", positions = [[0.0, 0.0]]"), 1);
    assert_eq!(count(", pitch = 1.1"), 9);
}

/// FP-ART-1.10
#[test]
fn the_silkscreen_stays_inside_the_courtyard() {
    use footprint_tools::footprint::{Draw, Layer};
    use footprint_tools::package::Land;
    let a_dfn = |text: &str| {
        [
            "DFN", "XTAL-", "OSC-", "MO-196", "MO-197", "MO-209", "MO-232", "MO-236", "MO-240",
            "MO-245", "MO-252", "MO-287", "MO-340", "MO-343", "SC-102", "SC-103",
        ]
        .iter()
        .any(|p| text.contains(p))
    };
    // Whether a line is one of those around the upper left corner of a land.
    let marks = |l: &Land, dfn: bool, points: &[[f64; 2]]| {
        let [lo, hi] = l.bounds();
        dfn && (points.iter()).all(|p| p[0] < hi[0] && p[1] > lo[1] && p[0] > lo[0] - 0.5)
    };
    let inside = |text: &str, what: &str| {
        let f = try_make(text)
            .unwrap_or_else(|e| panic!("{what}: {e}"))
            .footprint;
        let [lo, hi] = f.courtyard;
        let mut lines = 0;
        for d in &f.draws {
            let (points, reach) = match d {
                Draw::Line {
                    layer: Layer::Silk,
                    a,
                    b,
                    width,
                } => (vec![*a, *b], width / 2.0),
                _ => continue,
            };
            // The marks of pin 1 can be outside: the dot, the lines at the land of a DFN, and the plus
            // sign of a capacitor.
            let long = (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]);
            let plus = text.contains("CAP-RADIAL")
                && (long - 1.0).abs() < 1e-9
                && points.iter().all(|p| p[0] < 0.0 && p[1] > 0.0);
            if plus {
                continue;
            }
            if f.lands
                .first()
                .is_some_and(|l| marks(l, a_dfn(text), &points))
            {
                continue;
            }
            lines += 1;
            for p in points {
                assert!(
                    (0..2).all(|k| p[k] - reach > lo[k] - 1e-9 && p[k] + reach < hi[k] + 1e-9),
                    "{what}: {d:?} outside {:?}",
                    f.courtyard
                );
            }
        }
        lines
    };
    outlines::each_outline(|o| {
        for density in ["A", "B", "C"] {
            let text = format!(
                "jedec = \"{}\"\nfootprint.ipc.density = \"{density}\"",
                o.id
            );
            inside(&text, &format!("{} {density}", o.id));
        }
    });
    // The outline of an SOIC is still there at level C, and a wide pen stays inside too.
    let soic = "jedec = \"MS-012-AA\"\nfootprint.ipc.density = \"C\"";
    assert!(inside(soic, "SOIC") >= 2);
    inside(&format!("{soic}\nfootprint.silk_width = 0.3"), "wide pen");
    inside(&format!("{soic}\nfootprint.ipc.courtyard = 0.0"), "none");
}

/// FP-ART-2.5
#[test]
fn kicad_names_count_the_pins_of_the_package() {
    let name = |text: &str| {
        let settings = Settings {
            naming: Naming::Kicad,
            ..Settings::default()
        };
        let spec = Spec::from_toml(text).expect("a spec");
        let g = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings);
        g.expect("generates").footprint.name
    };
    let soic = "jedec = \"MS-012-AA\"\n[pins]\n";
    for (pins, start) in [
        (
            "merge = [{ pins = [\"5\", \"6\", \"7\", \"8\"], leads = \"fused\" }]",
            "SOIC-8_",
        ),
        (
            "merge = [{ pins = [\"5\", \"6\"], pad = \"separate\" }]",
            "SOIC-8_",
        ),
        // A pin that is not there is not counted, in a group or outside one.
        ("missing = [\"3\"]", "SOIC-7_"),
        (
            "missing = [\"6\"]\nmerge = [{ pins = [\"5\", \"6\"] }]",
            "SOIC-7_",
        ),
        (
            "numbers = [\"1\", \"-\", \"2\", \"3\", \"4\", \"5\", \"6\", \"7\"]",
            "SOIC-7_",
        ),
    ] {
        let made = name(&format!("{soic}{pins}"));
        assert!(made.starts_with(start), "{pins}: {made}");
    }
    let qfn = include_str!("../../../../examples/specs/qfn-odd.toml");
    let made = name(qfn);
    assert!(made.starts_with("QFN-30-1EP_"), "{made}");
    // The IPC name counts the pads.
    let g = try_make(include_str!(
        "../../../../examples/specs/power-so8-fused.toml"
    ));
    let made = g.expect("generates").footprint.name;
    assert!(made.ends_with("-5N"), "{made}");
}

/// FP-FILE-2.3
#[test]
fn the_drawing_rounds_the_other_corners_of_an_angled_land() {
    let drawing = |settings: Settings| {
        let spec = Spec::from_toml("jedec = \"QFN-32-5x5-0.5\"").expect("a spec");
        let g = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings).expect("generates");
        let svg = export::svg::write(&g.footprint);
        let start = svg.find("<g fill=\"#c83434\">").expect("the copper");
        let copper = &svg[start..start + svg[start..].find("</g>").expect("its end")];
        let points = copper.split("<polygon points=\"").nth(1).expect("the land");
        let points: Vec<[f64; 2]> = (points.split('"').next().expect("points").split(' '))
            .map(|p| {
                let (x, y) = p.split_once(',').expect("a point");
                [x, y].map(|v| v.parse().expect("a number"))
            })
            .collect();
        (points, g.footprint.lands[32].bounds())
    };
    let angled = Settings {
        exposed_pin1_corner: true,
        ..Settings::default()
    };
    let (points, [lo, hi]) = drawing(angled);
    // Two points at the angled corner, an arc at the others.
    assert_eq!(points.len(), 2 + 3 * 5, "{points:?}");
    let at = |x: f64, y: f64| {
        (points.iter()).any(|p| (p[0] - x).abs() < 1e-3 && (p[1] - y).abs() < 1e-3)
    };
    // Y is down in the drawing: the top left corner is at the lowest X and Y.
    assert!(at(lo[0], lo[1] + 0.5) && at(lo[0] + 0.5, lo[1]));
    assert!(!at(hi[0], hi[1]) && !at(hi[0], lo[1]) && !at(lo[0], hi[1]));
    assert!(at(hi[0], hi[1] - 0.25) && at(hi[0] - 0.25, hi[1]));
    let (points, _) = drawing(Settings {
        exposed_pads: Corners::Square,
        ..angled
    });
    assert_eq!(points.len(), 5, "{points:?}");
}

#[test]
fn notes_tell_what_the_spec_did_not_get() {
    let coded = |text: &str| {
        try_make(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .notes
    };
    let notes =
        |text: &str| -> Vec<String> { coded(text).into_iter().map(|n| n.message).collect() };
    outlines::each_outline(|o| {
        let own = notes(&format!("jedec = \"{}\"", o.id));
        // Only a pad that is wide for its package or a fine pitch takes something off the lands,
        // and a tight one off the holes.
        assert!(
            (own.iter()).all(|n| [
                "shortened",
                "narrower",
                "shorter",
                "smaller",
                "pitch leaves",
                "third contact",
                "apart under the body"
            ]
            .iter()
            .any(|k| n.contains(k))),
            "{}: {own:?}",
            o.id
        );
    });
    // FP-CONV-3.6: a code tells the kinds apart, and the items what a note is about.
    let codes = |text: &str| -> Vec<(String, Vec<String>)> {
        coded(text).into_iter().map(|n| (n.code, n.items)).collect()
    };
    let text = "jedec = \"LQFP-48-7x7-0.5\"\nfootprint.drawn = { outer = 9.0, inner = 6.0, width = 0.3 }\n\
        dims = { H = 1.0, J = 2.0 }";
    let unused = ["H", "J"].map(str::to_owned).to_vec();
    assert_eq!(codes(text), [(codes::UNUSED_ROW.to_owned(), unused)]);
    let text = "jedec = \"LQFP-48-7x7-0.5\"\ndims = { D2 = 7.0, E2 = 7.0 }";
    assert_eq!(codes(text), [(codes::LANDS_SHORTENED.to_owned(), vec![])]);
    let text = "jedec = \"0603\"\npins.exposed.number = \"3\"";
    let key = vec!["pins.exposed".to_owned()];
    assert_eq!(codes(text), [(codes::UNUSED_KEY.to_owned(), key)]);
    // FP-LAND-4.1
    let lqfp = notes("jedec = \"LQFP-48-7x7-0.5\"\ndims = { D2 = 7.0, E2 = 7.0 }");
    assert!(lqfp.len() == 1 && lqfp[0].contains("0.2 mm"), "{lqfp:?}");
    let small = notes("jedec = \"LQFP-48-7x7-0.5\"\ndims = { D2 = 4.0, E2 = 4.0 }");
    assert_eq!(small, [""; 0]);
    // FP-DIM-3.3: `A2` is the body of a molded package, and nothing to a BGA.
    let bga = "family = { type = \"bga\", rows = 4, cols = 4 }\n\
        dims = { A = 1.2, A1 = 0.3, A2 = 0.9, b = 0.4, D = 5.0, E = 5.0, e = 0.8 }\n";
    assert_eq!(notes(bga), ["rows not used by this family: A2"]);
    assert_eq!(notes("jedec = \"MS-012-AA\"\ndims = { A2 = 1.4 }"), [""; 0]);
    // Rows go by the datasheet's symbols.
    let renamed = "jedec = \"MS-012-AA\"\naliases = { L = \"L1\" }\ndims = { L = 1.0, L1 = 0.8 }";
    assert_eq!(notes(renamed), ["rows not used by this family: L"]);
    // FP-LAND-5.3
    let drawn = format!("{bga}footprint.drawn = {{ outer = 4.0, inner = 3.0, width = 0.3 }}");
    assert!(notes(&drawn)[1].contains("footprint.drawn"));
    // The thickness of the terminals of extra pads.
    let terminal = "[[pins.extra]]\nnumber = \"9\"\nat = [0.0, 0.0]\nsize = [1.0, 1.0]\n\
        terminals = [{ edge = \"left\", at = 0.0, width = 0.3, length = 0.5 }]\n";
    let soic = "jedec = \"MS-012-AA\"\ndims = { A3 = 0.2 }\n";
    assert_eq!(notes(&format!("{soic}{terminal}")), [""; 0]);
    assert_eq!(notes(soic), ["rows not used by this family: A3"]);
}

/// FP-PIN-2.2: joined pins that go through the board keep the hole that each lead needs.
#[test]
fn joined_pins_through_the_board_keep_their_holes() {
    let header = "family = { type = 'header', prefix = 'HDRV', rows = 2, pins = 5 }\ndims = { A = 11.5, e = 2.54 }\n";
    for part in ["jedec = 'DIP-8'\n", "jedec = 'TO-220-3'\n", header] {
        let apart = try_make(part).expect("generates");
        let merge = "[pins]\nmerge = [{ pins = ['1', '2'] }]";
        let made = try_make(&format!("{part}{merge}")).expect("generates");
        let holes = |g: &Generated| {
            g.footprint
                .lands
                .iter()
                .filter(|l| l.drill.is_some())
                .count()
        };
        assert_eq!(holes(&made), holes(&apart), "{part}");
        let joined = &made.package.pins[0];
        assert_eq!(joined.leads.len(), 2, "{part}");
        for lead in &joined.leads {
            let Lead::Formed { seat, .. } = lead else {
                panic!("{part}: {lead:?}");
            };
            let at = seat.center;
            let own = joined.lands.iter().filter(|l| l.number == "1");
            let holds = |l: &Land| {
                let off = (l.center[0] - at[0]).hypot(l.center[1] - at[1]);
                l.drill.is_some_and(|d| off < d / 4.0)
            };
            assert!(own.clone().any(holds), "{part}: no hole at {at:?}");
        }
        let note = made.notes.iter().find(|n| n.code == codes::JOINED_THROUGH);
        assert!(
            note.is_some_and(|n| n.message.contains("1, 2") && n.items == ["1", "2"]),
            "{:?}",
            made.notes
        );
    }
}

/// FP-LAND-4.4: lands that a spec puts over each other are kept, and a note names them.
#[test]
fn a_note_names_pads_that_overlap() {
    let overlap = |text: &str| {
        let made = try_make(text).expect("generates");
        let own = (made.notes.into_iter()).filter(|n| n.code == codes::PADS_OVERLAP);
        own.map(|n| n.message).collect::<Vec<_>>()
    };
    let soic = "jedec = 'MS-012-AA'\n[pins]\n";
    let over = overlap(&format!("{soic}merge = [{{ pins = ['1', '3'] }}]"));
    assert_eq!(over, ["pads overlap: 1 and 2"]);
    assert_eq!(overlap(soic), [""; 0]);
    // Pads of one number are one contact, and a pad without a number is no contact.
    let mut both = String::from(CUSTOM);
    both += &extra_pad("1", "");
    both += &extra_pad("1", "at = [0.5, 0.0]");
    both += &extra_pad("", "at = [0.0, 0.5]");
    assert_eq!(overlap(&both), [""; 0]);
    // The boxes around these two meet, and they do not.
    let mut round = String::from(CUSTOM);
    round += &extra_pad("1", "shape = 'circle'");
    round += &extra_pad("2", "shape = 'circle'\nat = [0.8, 0.8]");
    assert_eq!(overlap(&round), [""; 0]);
    let near = round.replace("0.8, 0.8", "0.6, 0.6");
    assert_eq!(overlap(&near), ["pads overlap: 1 and 2"]);
    let many: String = (0..20)
        .map(|k| extra_pad(&k.to_string(), "at = [0.0, 0.0]"))
        .collect();
    let many = overlap(&format!("{CUSTOM}{many}"));
    assert_eq!(many.len(), 1);
    assert!(many[0].ends_with("and 180 more"), "{many:?}");
}

/// FP-LAND-4.4: no built-in outline has lands over each other at any density level.
#[test]
fn no_built_in_outline_has_pads_that_overlap() {
    outlines::each_outline(|outline| {
        for density in footprint_tools::ipc::Density::ALL {
            let spec = Spec {
                jedec: Some(outline.id.clone()),
                ..Spec::default()
            };
            let settings = Settings {
                density,
                ..Settings::default()
            };
            let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings);
            let made = made.expect("generates");
            assert!(
                !made.notes.iter().any(|n| n.code == codes::PADS_OVERLAP),
                "{} {density:?}: {:?}",
                outline.id,
                made.notes
            );
        }
    });
}

/// FP-OUT-2.5: an outline with names for its pads gives way to the numbers of the spec.
#[test]
fn the_numbers_of_a_spec_hold_on_an_outline_with_two_rows() {
    let numbers = |more: &str| -> Vec<String> {
        let text = format!("jedec = 'MO-247-AVLLA'\n{more}");
        let made = try_make(&text).unwrap_or_else(|e| panic!("{more}: {e}"));
        let lands = made.footprint.lands.iter();
        lands.map(|l| l.number.clone()).collect()
    };
    let plain = numbers("");
    let outer = plain.iter().filter(|n| n.starts_with('A')).count();
    let own: Vec<String> = (1..=outer).map(|i| format!("N{i}")).collect();
    let list = format!("pins.numbers = {own:?}");
    let given = numbers(&list);
    assert_eq!(given[..outer], own);
    assert_eq!(given[outer..], plain[outer..]);

    let renamed = numbers(&format!("{list}\npins.rename = {{ 2 = 'VCC' }}"));
    assert_eq!(renamed[..3], ["N1", "VCC", "N3"]);

    let merge = "pins.merge = [{ pins = ['2', '1'], number = 'GND' }]";
    let joined = numbers(merge);
    assert!(joined.contains(&"GND".to_owned()), "{joined:?}");
    assert!(joined.contains(&"A3".to_owned()), "{joined:?}");
    let renamed = numbers(&format!("{merge}\npins.rename = {{ 2 = 'VCC' }}"));
    assert!(renamed.contains(&"VCC".to_owned()), "{renamed:?}");
    // Without a number of its own the joined pad has that of its first position.
    let unnamed = numbers("pins.merge = [{ pins = ['2', '1'] }]");
    assert!(unnamed.contains(&"A2".to_owned()) && !unnamed.contains(&"A1".to_owned()));
}
