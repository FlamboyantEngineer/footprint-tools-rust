//! Bodies that are more than a molded box: bodies of revolution, lamps, headers, metal cans and
//! heat sinks, with their parts, colours and options (FP-FAM-7.6, FP-FAM-8, FP-BODY-6, FP-BODY-7).

use std::collections::BTreeMap;

use crate::common::{make, refused, solid};
use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::BodyKind;
use footprint_tools::solid::Solid;
use footprint_tools::spec::Silkscreen;
use footprint_tools::{Generated, Pick, Settings, Spec, generate, lookup};

fn has(g: &Generated, name: &str) -> bool {
    g.model.solids.iter().any(|s| s.name == name)
}

/// The colours of the bands, by their nearest names.
fn bands(g: &Generated) -> Vec<&'static str> {
    const NAMES: [&str; 12] = [
        "black", "brown", "red", "orange", "yellow", "green", "blue", "violet", "grey", "white",
        "gold", "silver",
    ];
    let named = |n: &str| footprint_tools::spec::Color::Hex(n.into()).rgba();
    (g.model.solids.iter())
        .filter(|s| s.name.starts_with("band_"))
        .map(|s| {
            let name = NAMES.iter().find(|n| named(n) == Some(s.color));
            *name.unwrap_or_else(|| panic!("{:?}", s.color))
        })
        .collect()
}

/// Specs of every form and option that the built-in outlines do not have.
const VARIANTS: [&str; 29] = [
    "jedec = 'DIN0207'\nbody.form = 'cylinder'",
    "jedec = 'DIN0922'",
    "jedec = 'DIN0207'\nbody.bands = []",
    "jedec = 'DO-41'\nbody.form = 'glass'",
    "jedec = 'DO-35'\nbody.form = 'cylinder'",
    "jedec = 'DO-213AB'\nbody.form = 'glass'",
    "family = { type = 'axial', prefix = 'CAPPAD' }\ndims = { b = 0.8, L = 18, D = 8 }",
    "family = { type = 'axial', prefix = 'CAPPAD', vertical = true }\ndims = { b = 0.8, L = 18, D = 8 }",
    "family = { type = 'axial', prefix = 'RESAD', vertical = true }\ndims = { b = 0.6, L = 6.3, D = 2.5 }",
    "family = { type = 'axial', prefix = 'DIOAD', vertical = true }\ndims = { b = 0.5, L = 3.9, D = 1.8 }",
    // Too short for a waist.
    "family = { type = 'axial', prefix = 'RESAD' }\ndims = { b = 0.6, L = 2.6, D = 2.5 }",
    "family = { type = 'axial', prefix = 'INDAD' }\ndims = { b = 0.6, L = 9, D = 4 }",
    "jedec = 'LED-5MM'\nbody.finish = 'clear'\nbody.form = 'flat_top'",
    "jedec = 'LED-RECT-5X2'\nbody.form = 'side_view'",
    // A flange as wide as the lens, and a lens lower than half a ball.
    "jedec = 'LED-5MM'\ndims = { D1 = 5.0, A = 4.0 }",
    "family = { type = 'radial', prefix = 'CAPRD' }\ndims = { b = 0.5, e = 2.5, D = 5, A = 7 }",
    // A can too low for its groove.
    "family = { type = 'radial', prefix = 'CAPPRD' }\ndims = { b = 0.5, e = 2.5, D = 10, A = 4 }",
    "family = { type = 'header', prefix = 'HDRSV', rows = 2, pins = 13 }\ndims = { e = 2.54, b = 0.64, A = 8.5 }\nbody.spacers = 2",
    "family = { type = 'header', prefix = 'HDRSV', rows = 1, pins = 1 }\ndims = { e = 1.27, b = 0.4, A = 4.3 }",
    "family = { type = 'header', prefix = 'HDRSRA', rows = 2, pins = 5 }\ndims = { e = 2, b = 0.5, A = 4 }",
    "jedec = 'TO-39-3'\nbody.form = 'window'",
    "jedec = 'TO-46-2'\nbody.form = 'lens'",
    "jedec = 'TO-220-3'\nbody.form = 'full_pack'",
    "jedec = 'TO-247-3-FACE-DOWN'\nbody.form = 'open_tab'",
    "jedec = 'LED-5050-6'\nbody.cut_corner = 2",
    "family = { type = 'header', prefix = 'HDRBV', rows = 2, pins = 13 }\ndims = { e = 1.27, A = 5.4 }",
    "family = { type = 'header', prefix = 'SMHDRBV', rows = 2, pins = 5 }\ndims = { e = 2, A = 6.8 }",
    "family = { type = 'header', prefix = 'SMHDRSVR', rows = 1, pins = 6 }\ndims = { e = 2.54, A = 9.2 }",
    "family = { type = 'gull_wing_dual', pins = 8 }\n\
     dims = { A = 1.7, A1 = 0.1, b = 0.4, D = 4.9, E = 6, E1 = 3.9, e = 1.27, L = 0.8, D3 = 2, E3 = 2 }",
];

#[test]
fn every_form_is_closed_at_every_pick() {
    for text in VARIANTS {
        let spec = Spec::from_toml(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g =
                generate(&spec, pick, &BTreeMap::new()).unwrap_or_else(|e| panic!("{text}: {e}"));
            for s in &g.model.solids {
                assert!(s.sheet || s.is_closed(), "{text} {pick:?}: {}", s.name);
                assert!(s.sheet || s.volume() > 0.0, "{text} {pick:?}: {}", s.name);
            }
            let ([x0, y0, _], [x1, y1, top]) = g.model.bounds();
            assert!(top < g.package.body.z1 + 0.3, "{text}: {top}");
            assert!([x0, y0, x1, y1].iter().all(|v| v.is_finite()), "{text}");
        }
    }
}

/// STEP has the true surfaces: read back, each solid has its size and its volume.
#[cfg(feature = "step")]
#[test]
fn round_bodies_read_back_from_step() {
    let built_in = [
        "DIN0207",
        "DO-35",
        "LED-5MM",
        "LED-2MM-TOWER",
        "LED-SIDE-4.5X1.6",
        "CAP-RADIAL-10x12.5",
        "CAPAE-6.3x5.8",
    ];
    let built_in = built_in.map(|id| format!("jedec = '{id}'"));
    let texts = built_in.iter().map(String::as_str).chain(VARIANTS);
    for text in texts.filter(|t| !t.contains("CAPAE") || crate::common::try_make(t).is_ok()) {
        let g = make(text);
        for s in g
            .model
            .solids
            .iter()
            .filter(|s| !s.name.starts_with("pin_"))
        {
            let (lo, hi) = s.bounds();
            let mut volume = 0.0;
            for triangle in crate::solid_step::read_step(text, s) {
                volume += crate::common::determinant(triangle) / 6.0;
                for p in triangle {
                    // They may close the small flat of a domed end with the rest of its ball.
                    for k in 0..3 {
                        let inside = p[k] > lo[k] - 0.12 && p[k] < hi[k] + 0.12;
                        assert!(inside, "{text}, {}: {p:?} outside {lo:?} {hi:?}", s.name);
                    }
                }
            }
            // The reader makes coarser facets of its own; thin ink is lost in them.
            if s.volume() > 0.5 {
                let ratio = volume / s.volume();
                assert!((ratio - 1.0).abs() < 0.13, "{text}, {}: {ratio}", s.name);
            }
        }
    }
}

/// FP-BODY-6.1: the ends are thicker than the waist by what the caps add.
#[test]
fn resistors_have_a_waist() {
    for (id, d, waist) in [
        ("DIN0204", 1.6, 1.28),
        ("DIN0207", 2.5, 2.0),
        ("DIN0414", 4.5, 4.0),
        ("DIN0617", 6.0, 5.5),
    ] {
        let g = make(&format!("jedec = '{id}'"));
        let body = solid(&g, "body");
        let ([x0, y0, z0], [x1, y1, z1]) = body.bounds();
        let axis = f64::midpoint(z0, z1);
        let middle = f64::midpoint(x0, x1);
        assert!((y1 - y0 - d).abs() < 0.01, "{id}: {}", y1 - y0);
        // The vertices nearest to the middle are those where the waist begins.
        let near = |v: &&[f64; 3]| (v[0] - middle).abs() < 0.21 * (x1 - x0);
        let thick = (body.vertices.iter().filter(near))
            .map(|v| 2.0 * v[1].hypot(v[2] - axis))
            .fold(0.0, f64::max);
        assert!((thick - waist).abs() < 0.01, "{id}: {thick}");
    }
}

/// FP-BODY-6.2
#[test]
fn bands_follow_the_values() {
    let of = |values: &str| bands(&make(&format!("jedec = 'DIN0207'\n[values]\n{values}")));
    assert_eq!(of(""), Vec::<&str>::new());
    assert_eq!(
        of("resistance = '10k'"),
        ["brown", "black", "black", "red", "brown"]
    );
    assert_eq!(
        of("resistance = '4k7'\ntolerance = '5'"),
        ["yellow", "violet", "red", "gold"]
    );
    assert_eq!(
        of("resistance = '4.99k'\ntolerance = '0.1'\ntempco = '25'"),
        ["yellow", "white", "white", "brown", "violet", "yellow"]
    );
    assert_eq!(of("resistance = '0'"), ["black"]);
    assert_eq!(of("resistance = ''"), Vec::<&str>::new());
    let own = make("jedec = 'MMA0204'\nbody.bands = ['red', '#ffffff', 'gold']");
    assert_eq!(
        own.model
            .solids
            .iter()
            .filter(|s| s.name.starts_with("band_"))
            .count(),
        3
    );
    assert_eq!(
        bands(&make("jedec = 'DIN0207'\nbody.bands = []")),
        Vec::<&str>::new()
    );
    // The tolerance shows with its usual text, for a form.
    let g = make("jedec = 'DIN0207'\nvalues = { resistance = '10k' }");
    assert_eq!(g.values["tolerance"], "1");
    // No other axial part has bands.
    assert_eq!(
        bands(&make("jedec = 'DO-41'\nvalues = { resistance = '10k' }")),
        Vec::<&str>::new()
    );

    for (values, says) in [
        ("resistance = '12345'", "no color bands"),
        ("resistance = '1k'\ntolerance = '3'", "no color bands"),
        ("resistance = '1k'\ntolerance = 'x'", "not a tolerance"),
        ("resistance = 'x'", "not a resistance"),
        ("resistance = '1k'\ntempco = 'x'", "temperature coefficient"),
        ("resistance = '1k'\ntempco = '30'", "no color bands"),
    ] {
        let m = refused(&format!("jedec = 'DIN0207'\n[values]\n{values}"));
        assert!(m.contains(says), "{values}: {m}");
    }
    let many = "'red', ".repeat(7);
    let m = refused(&format!("jedec = 'DIN0207'\nbody.bands = [{many}]"));
    assert!(m.contains("up to 6"), "{m}");
    refused("jedec = 'DIN0207'\nbody.bands = ['mauve']");
}

/// FP-BODY-6.3
#[test]
fn thin_diodes_are_in_glass() {
    for (id, glass) in [
        ("DO-34", true),
        ("DO-35", true),
        ("DO-41", false),
        ("DO-15", false),
    ] {
        let g = make(&format!("jedec = '{id}'"));
        assert_eq!(has(&g, "stud_1") && has(&g, "chip"), glass, "{id}");
        assert_eq!(solid(&g, "body").color[3] < 1.0, glass, "{id}");
        assert!(has(&g, "polarity_band"), "{id}");
    }
    let g = make("jedec = 'DO-41'\nbody.form = 'glass'");
    assert!(has(&g, "stud_2"));
}

/// FP-BODY-6.4
#[test]
fn lamps_have_their_colour_and_finish() {
    let alpha = |more: &str| solid(&make(&format!("jedec = 'LED-5MM'\n{more}")), "body").color[3];
    assert!(alpha("body.finish = 'clear'") < alpha(""));
    assert!(alpha("") < 1.0);
    assert!((alpha("body.finish = 'opaque'\nbody.color = 'blue'") - 1.0).abs() < 1e-6);
    assert!((alpha("body.color = [1.0, 0.0, 0.0, 0.6]") - 0.6).abs() < 1e-6);
    let g = make("jedec = 'LED-5MM'\nbody.color = 'blue'");
    let [body, flange] = ["body", "flange"].map(|n| solid(&g, n).color);
    assert_eq!(body, flange);
    assert!(body[2] > body[0]);
    for (id, pins) in [("LED-5MM", 2), ("LED-5MM-3", 3), ("LED-5MM-4", 4)] {
        let g = make(&format!("jedec = '{id}'"));
        assert_eq!(g.package.pins.len(), pins, "{id}");
        assert!(has(&g, &format!("frame_{pins}")), "{id}");
    }
    assert!(!has(
        &make("jedec = 'LED-5MM'\nbody.finish = 'opaque'\nbody.color = 'red'"),
        "frame_1"
    ));
    let bad = "family = { type = 'radial', prefix = 'LEDRD', pins = 5 }\ndims = { b = 0.5, e = 1, D = 5, A = 9 }";
    assert!(refused(bad).contains("2 to 4 leads"));
}

#[test]
fn a_form_of_another_family_is_refused() {
    for text in [
        "jedec = 'DIN0207'\nbody.form = 'dome'",
        "jedec = 'LED-5MM'\nbody.form = 'dog_bone'",
        "jedec = 'SOT-23'\nbody.form = 'glass'",
        "jedec = 'LED-5MM'\nbody.form = 'side_view'",
    ] {
        assert!(refused(text).contains("body.form"), "{text}");
    }
}

/// FP-FAM-8.7
#[test]
fn sockets_stand_on_spacers() {
    let socket = |more: &str| {
        make(&format!(
            "family = {{ type = 'header', prefix = 'HDRSV', rows = 2, pins = 13 }}\n\
             dims = {{ e = 2.54, b = 0.64, A = 8.5, L = 11 }}{more}"
        ))
    };
    let g = socket("\nbody.spacers = 2");
    assert_eq!(g.package.pins.len(), 26);
    let ([_, _, low], [_, _, high]) = solid(&g, "body").bounds();
    assert!(
        (low - 5.08).abs() < 1e-6 && (high - 13.58).abs() < 1e-6,
        "{low} {high}"
    );
    assert!(has(&g, "spacer_2") && !has(&g, "spacer_3"));
    assert!((g.model.bounds().0[2] + 11.0).abs() < 1e-6);
    // One opening for each contact.
    let holes: usize = solid(&g, "body").holes.iter().map(Vec::len).sum();
    assert_eq!(holes, 26);
    // Numbered from the top right.
    let at = |n: usize| g.footprint.lands[n].center;
    assert!(at(0)[0] > 0.0 && at(1)[0] < 0.0 && at(0)[1] > at(2)[1]);
    let plain = socket("");
    assert!(!has(&plain, "spacer_1"));
    assert!(solid(&plain, "body").bounds().0[2].abs() < 1e-9);
    assert_eq!(plain.footprint.lands.len(), g.footprint.lands.len());
    let m = refused(
        "family = { type = 'header', prefix = 'HDRSV', rows = 1, pins = 4 }\n\
         dims = { e = 2.54, b = 0.64, A = 8.5 }\nbody.spacers = 9",
    );
    assert!(m.contains("spacers"), "{m}");
}

#[test]
fn names_of_sockets_are_read_and_written() {
    let settings = Settings {
        naming: footprint_tools::spec::Naming::Kicad,
        ..Settings::default()
    };
    for name in [
        "PinSocket_1x06_P2.54mm_Vertical",
        "PinSocket_2x20_P2.00mm_Vertical",
        "PinSocket_2x05_P1.27mm_Horizontal",
        "PinHeader_1x06_P2.54mm_Vertical",
    ] {
        let found = lookup::find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let spec = &found[0].spec;
        let make = |s: &Settings| {
            footprint_tools::generate_with(spec, Pick::Nom, &BTreeMap::new(), s)
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        assert_eq!(make(&settings).footprint.name, name);
        let own = make(&Settings::default());
        let ipc = &own.package.ipc_name;
        let again = lookup::find(ipc).unwrap_or_else(|e| panic!("{ipc}: {e}"));
        assert_eq!(
            again[0].spec.resolved().unwrap().0,
            spec.resolved().unwrap().0
        );
    }
}

/// FP-FAM-8.7: the openings of a right-angle socket face away from its leads.
#[test]
fn right_angle_sockets_open_outward() {
    let g = make(
        "family = { type = 'header', prefix = 'HDRSRA', rows = 2, pins = 5 }\n\
         dims = { e = 2.54, b = 0.64, A = 5.08 }",
    );
    let body = solid(&g, "body");
    let leads = g.footprint.lands.iter().map(|l| l.center[0]);
    let nearest = leads.fold(f64::INFINITY, f64::min);
    assert!(body.bounds().1[0] < nearest);
    let open = (0..body.faces.len()).find(|i| body.holes.get(*i).is_some_and(|h| !h.is_empty()));
    let normal = body.face_normal(&body.faces[open.expect("a face with openings")]);
    assert!(normal[0] < -0.99, "{normal:?}");
    let [lo, hi] = g.footprint.courtyard;
    assert!(lo[0] < body.bounds().0[0] && hi[0] > g.footprint.lands[0].center[0]);
}

/// FP-FAM-8.7: pins are 0.64 mm square, gold and chamfered at their free ends, unless told
/// otherwise.
#[test]
fn header_pins_have_usual_sizes_and_tips() {
    for prefix in ["HDRV", "HDRRA", "HDRSV", "HDRSRA"] {
        let of = |more: &str| {
            make(&format!(
                "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 3 }}\n{more}"
            ))
        };
        let g = of("dims = { e = 2.54, A = 8.5 }");
        let given = of("dims = { e = 2.54, b = 0.64, A = 8.5 }");
        assert_eq!(g.footprint.lands, given.footprint.lands);
        let pin = solid(&g, "pin_1");
        assert_eq!(pin.color, footprint_tools::model::colors::GOLD);
        assert!(pin.is_closed() && pin.volume() > 0.0, "{prefix}");
        // Width and depth of the pin in the plane at its lower end, and a little higher.
        let ([x0, y0, low], [_, y1, _]) = pin.bounds();
        assert!((y1 - y0 - 0.64).abs() < 1e-9, "{prefix} {x0} {y0} {y1}");
        let wide = |z: f64| {
            let at = pin.vertices.iter().filter(|v| (v[2] - z).abs() < 1e-6);
            let (lo, hi) = at.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v[1]), hi.max(v[1]))
            });
            hi - lo
        };
        // The tail of a socket is a strip 0.42 mm thick: it narrows more, and along the row only.
        let socket = prefix.starts_with("HDRS");
        let (end, high) = if socket {
            (0.3328, 0.378)
        } else {
            (0.384, 0.192)
        };
        assert!((wide(low) - end).abs() < 1e-6, "{prefix} {}", wide(low));
        assert!((wide(low + high) - 0.64).abs() < 1e-6, "{prefix}");
        // Both ends of a pin are free, but only one of a contact of a socket.
        let tips = if socket { 1 } else { 2 };
        let straight = pin.faces.len() - 4 * tips - 2;
        assert_eq!(straight % 4, 0, "{prefix}");
        let across = if socket { 0.42 } else { end };
        let small = pin.faces.iter().filter(|f| {
            let p = |k: usize| pin.vertices[f[k] as usize];
            let side = |a: [f64; 3], b: [f64; 3]| {
                (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
            };
            let mut sides: Vec<f64> = (0..f.len())
                .map(|k| side(p(k), p((k + 1) % f.len())))
                .collect();
            sides.sort_by(f64::total_cmp);
            let own = [end, end, across, across];
            sides.len() == 4 && sides.iter().zip(own).all(|(a, b)| (a - b).abs() < 1e-6)
        });
        assert_eq!(small.count(), tips, "{prefix}");
        let own = of("dims = { e = 2.54, b = 0.5, A = 8.5 }\nbody.lead_color = '#c0c0c0'");
        let pin = solid(&own, "pin_1");
        assert!(pin.color != footprint_tools::model::colors::GOLD);
        assert!((pin.bounds().1[1] - pin.bounds().0[1] - 0.5).abs() < 1e-9);
    }
    // Finer pitches have finer pins.
    let g = make(
        "family = { type = 'header', prefix = 'HDRV', rows = 1, pins = 3 }\n\
         dims = { e = 2, A = 6 }",
    );
    let (lo, hi) = solid(&g, "pin_1").bounds();
    assert!((hi[1] - lo[1] - 0.5).abs() < 1e-9);
}

/// FP-FAM-8: a longer body does not lengthen the leads under the board.
#[test]
fn leads_of_axial_parts_do_not_follow_the_body() {
    for vertical in [false, true] {
        let ends = [6.3, 18.0].map(|l| {
            let g = make(&format!(
                "family = {{ type = 'axial', prefix = 'RESAD', vertical = {vertical} }}\n\
                 dims = {{ b = 0.6, L = {l}, D = 2.5 }}"
            ));
            let points = solid(&g, "pin_1").vertices.iter();
            points.map(|p| p[2]).fold(f64::INFINITY, f64::min)
        });
        assert!((ends[0] - ends[1]).abs() < 1e-9, "{ends:?}");
        assert!((ends[0] + 3.3).abs() < 1e-6, "{ends:?}");
    }
}

/// FP-BODY-2.8: leads end as far below the board as the table says.
#[test]
fn leads_end_at_their_length_below_the_board() {
    for (family, dims) in [
        ("type = 'axial', prefix = 'RESAD'", "L = 6.3, D = 2.5"),
        (
            "type = 'axial', prefix = 'DIOAD', vertical = true",
            "L = 6.3, D = 2.5",
        ),
        ("type = 'radial', prefix = 'CAPRD'", "e = 2.5, D = 5, A = 8"),
    ] {
        let g = make(&format!(
            "family = {{ {family} }}\ndims = {{ b = 0.6, L2 = 3, {dims} }}"
        ));
        for name in ["pin_1", "pin_2"] {
            assert!(
                (solid(&g, name).bounds().0[2] + 3.0).abs() < 1e-6,
                "{family}"
            );
        }
    }
    let g =
        make("family = { type = 'axial', prefix = 'JUMP' }\ndims = { b = 0.6, e = 7.62, L = 3 }");
    assert!((solid(&g, "pin_1").bounds().0[2] + 3.0).abs() < 1e-6);
}

/// The middle and the size of a box around a solid.
fn placed(s: &Solid) -> ([f64; 3], [f64; 3]) {
    let (lo, hi) = s.bounds();
    let both = |f: fn(f64, f64) -> f64| [0, 1, 2].map(|k| f(lo[k], hi[k]));
    (both(f64::midpoint), both(|a, b| b - a))
}

/// FP-FAM-8.9: a box header has a wall around its pins, open where the key of the plug goes.
#[test]
fn box_headers_have_a_wall() {
    for prefix in ["HDRBV", "SMHDRBV", "HDRBRA"] {
        let g = make(&format!(
            "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 5 }}\n\
             dims = {{ e = 2.54, A = 8.8 }}"
        ));
        let (_, wall) = placed(solid(&g, "body"));
        assert!((wall[1] - (4.0 * 2.54 + 10.16)).abs() < 1e-6, "{wall:?}");
        // The pins do not reach out of it.
        let (body, pin) = (solid(&g, "body").bounds(), solid(&g, "pin_1").bounds());
        if prefix == "HDRBRA" {
            assert!(pin.1[0] < body.1[0] && pin.1[0] > body.0[0]);
        } else {
            assert!(pin.1[2] < body.1[2] && pin.1[2] > body.0[2]);
        }
        let holes = g
            .footprint
            .lands
            .iter()
            .filter(|l| l.drill.is_some())
            .count();
        assert_eq!(holes, if prefix.starts_with("SM") { 0 } else { 10 });
    }
}

/// FP-FAM-8.9: the wall is 0.85 mm thick at every usual pitch unless the spec says otherwise.
#[test]
fn box_headers_have_a_usual_wall() {
    for prefix in ["HDRBV", "SMHDRBV", "HDRBRA"] {
        for (e, high) in [(2.54, 8.8), (2.0, 6.8), (1.27, 5.8)] {
            let of = |wall: &str| {
                make(&format!(
                    "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 5 }}\n\
                     dims = {{ e = {e}, A = {high}{wall} }}"
                ))
            };
            let usual = of("");
            assert_eq!(usual.model, of(", T = 0.85").model, "{prefix} {e}");
            assert_ne!(usual.model, of(", T = 0.9").model, "{prefix} {e}");
        }
    }
}

/// FP-ART-1.16: the silkscreen of a box header shows the opening for the key, and no angled corner.
#[test]
fn box_headers_show_their_key_on_the_silkscreen() {
    let lines = |g: &Generated| -> Vec<([f64; 2], [f64; 2])> {
        (g.footprint.draws.iter())
            .filter_map(|d| match d {
                Draw::Line {
                    layer: Layer::Silk,
                    a,
                    b,
                    ..
                } => Some((*a, *b)),
                _ => None,
            })
            .collect()
    };
    for (prefix, e, high, out) in [
        ("HDRBV", 2.54, 8.8, -1.0),
        ("HDRBV", 1.27, 5.4, -1.0),
        ("SMHDRBV", 1.27, 5.8, -1.0),
        ("HDRBRA", 2.54, 8.8, 1.0),
    ] {
        for silk in [Silkscreen::Edge, Silkscreen::Under, Silkscreen::Outer] {
            let what = format!("{prefix} {e} {silk:?}");
            let spec = Spec::from_toml(&format!(
                "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 5 }}\n\
                 dims = {{ e = {e}, A = {high} }}"
            ))
            .expect("a spec");
            let settings = Settings {
                silkscreen: silk,
                ..Settings::default()
            };
            let g = footprint_tools::generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings)
                .expect("a header");
            let drawn = lines(&g);
            let straight = |(a, b): &([f64; 2], [f64; 2])| {
                (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9
            };
            assert!(drawn.iter().all(straight), "{what}: {drawn:?}");
            // The end of the opening: a line as long as it is wide, within the body, on the side of
            // the key.
            let body = &g.package.body;
            let key = body.key.expect("a key");
            assert_eq!(key.side.out()[0], out, "{what}");
            let end = drawn.iter().find(|(a, b)| {
                let inside = out * (a[0] - body.at[0]);
                (a[0] - b[0]).abs() < 1e-9
                    && ((a[1] - b[1]).abs() - key.width).abs() < 0.2
                    && (a[1] + b[1]).abs() < 1e-6
                    && inside < body.x / 2.0 - 0.3
            });
            let (end, _) = end.unwrap_or_else(|| panic!("{what}: {drawn:?}"));
            // Nothing closes the opening.
            let closed = drawn.iter().any(|(a, b)| {
                (a[0] - b[0]).abs() < 1e-9
                    && out * (a[0] - end[0]) > 0.3
                    && a[1].min(b[1]) < -0.1
                    && a[1].max(b[1]) > 0.1
            });
            assert!(!closed, "{what}: {drawn:?}");
        }
    }
}

/// FP-FAM-8.9: a single row on the board has its leads on alternating sides, the first on the left
/// unless the prefix ends in `VR`.
#[test]
fn single_rows_on_the_board_alternate() {
    for (end, first) in [("V", -1.0), ("VR", 1.0)] {
        for kind in ["", "S"] {
            let g = make(&format!(
                "family = {{ type = 'header', prefix = 'SMHDR{kind}{end}', rows = 1, pins = 4 }}\n\
                 dims = {{ e = 1.27, A = 5 }}"
            ));
            let sides = g
                .footprint
                .lands
                .iter()
                .map(|l| l.center[0].signum() * first);
            assert_eq!(sides.collect::<Vec<_>>(), [1.0, -1.0, 1.0, -1.0]);
        }
    }
    let three = "family = { type = 'header', prefix = 'SMHDRV', rows = 3, pins = 4 }\n\
                 dims = { e = 1.27, A = 5 }";
    assert!(refused(three).contains("1 or 2 rows"));
    let right = "family = { type = 'header', prefix = 'SMHDRRA', rows = 1, pins = 4 }\n\
                 dims = { e = 1.27, A = 5 }";
    assert!(refused(right).contains("upright"));
}

/// FP-FAM-8.5: the forms of a flange-mounted body, and the way it lies.
#[test]
fn flanges_show_their_metal() {
    let tab = make("jedec = 'TO-220-3'");
    let top = solid(&tab, "flange").bounds().1[2];
    assert!(top > solid(&tab, "body").bounds().1[2] + 3.0);
    // The metal of a TO-247 is in its back, and a TO-220F shows none.
    let back = make("jedec = 'TO-247-3'");
    let (plastic, metal) = (
        solid(&back, "body").bounds(),
        solid(&back, "flange").bounds(),
    );
    assert!(metal.1[2] < plastic.1[2] + 0.01);
    assert!(!has(&make("jedec = 'TO-220F-3'"), "flange"));
    // Lying, the metal is on the board, or up in the air with the face down.
    let down = placed(solid(&make("jedec = 'TO-220-3-LYING'"), "flange")).0[2];
    let up = placed(solid(&make("jedec = 'TO-220-3-FACE-DOWN'"), "flange")).0[2];
    assert!(down < 1.0 && up > 3.0, "{down} {up}");
}

/// FP-FAM-8.4, FP-FAM-8.5: leads bent into two rows.
#[test]
fn staggered_leads_reach_their_holes() {
    for id in ["TO-220-5", "TO-220-15", "TO-92-TRIANGLE"] {
        let g = make(&format!("jedec = '{id}'\ndims = {{ e1 = 3.7 }}"));
        for l in &g.footprint.lands {
            let pin = solid(&g, &format!("pin_{}", l.number));
            let low = pin.bounds().0[2];
            let end = pin.vertices.iter().filter(|v| v[2] < low + 0.01);
            for v in end {
                let off = (v[0] - l.center[0]).hypot(v[1] - l.center[1]);
                assert!(off < 0.8, "{id} {}: {off}", l.number);
            }
        }
        let mut rows: Vec<i64> = (g.footprint.lands.iter())
            .map(|l| (l.center[1] * 100.0).round() as i64)
            .collect();
        rows.sort_unstable();
        rows.dedup();
        assert!(rows.len() == 2, "{id} {rows:?}");
    }
}

/// FP-FAM-8.6: glass in the top of a can.
#[test]
fn cans_have_windows_and_lenses() {
    let top = |g: &Generated, name: &str| solid(g, name).bounds().1[2];
    let window = make("jedec = 'TO-18-3'\nbody.form = 'window'");
    assert!((top(&window, "window") - top(&window, "body")).abs() < 0.05);
    let lens = make("jedec = 'TO-18-3'\nbody.form = 'lens'");
    assert!(top(&lens, "window") > top(&lens, "body") + 0.3);
    assert!(refused("jedec = 'SIP-4'\nbody.form = 'window'").contains("form"));
}

/// FP-FAM-2.9: metal in the top of a molded body lies in its surface.
#[test]
fn heat_sinks_are_in_the_top() {
    for (id, up) in [("HSOP-20", false), ("HSOP-20-UP", true)] {
        let g = make(&format!("jedec = '{id}'"));
        assert_eq!(has(&g, "heatsink"), up, "{id}");
        let pads = g.footprint.lands.len();
        assert_eq!(pads, if up { 20 } else { 21 }, "{id}");
        if up {
            let (sink, body) = (solid(&g, "heatsink"), solid(&g, "body"));
            assert!((sink.bounds().1[2] - body.bounds().1[2]).abs() < 0.03);
        }
    }
}

/// FP-FAM-8.2: four leads in a square, numbered around, and the stops on the leads of a lamp.
#[test]
fn radial_parts_can_have_four_leads_in_a_square() {
    let film = make("jedec = 'CAP-FILM-41.5x20x39.5-4'");
    let at: Vec<[f64; 2]> = film.footprint.lands.iter().map(|l| l.center).collect();
    let [x, y] = [at[2][0], at[2][1].abs()];
    assert_eq!(at, [[-x, y], [-x, -y], [x, -y], [x, y]]);
    let lamp = make("jedec = 'LED-SUPERFLUX-5MM'");
    assert_eq!(lamp.footprint.lands.len(), 4);
    let ([_, _, low], [_, _, wide]) = (
        solid(&lamp, "body").bounds().0,
        placed(solid(&lamp, "body")).1,
    );
    assert!(low > 0.5 && wide > 1.0);
}

/// FP-FAM-7.12: an LED on the board has a white housing with a cut corner at the pin that has it.
#[test]
fn leds_on_the_board_have_a_white_housing() {
    let cut = |more: &str| {
        let g = make(&format!("jedec = 'LED-5050-6'\n{more}"));
        let body = solid(&g, "body");
        assert!(body.color[..3].iter().all(|v| *v > 0.7), "{:?}", body.color);
        assert!(has(&g, "chip_3"));
        // The corner that no vertex is in.
        let (lo, hi) = body.bounds();
        let corners = [
            [lo[0], hi[1]],
            [lo[0], lo[1]],
            [hi[0], lo[1]],
            [hi[0], hi[1]],
        ];
        let free = corners
            .iter()
            .position(|c| !(body.vertices.iter()).any(|v| (v[0] - c[0]).hypot(v[1] - c[1]) < 0.1));
        free.map(|k| k + 1)
    };
    assert_eq!(cut(""), Some(1));
    for corner in 1..=4 {
        assert_eq!(cut(&format!("body.cut_corner = {corner}")), Some(corner));
    }
    assert!(refused("jedec = 'LED-5050-6'\nbody.cut_corner = 5").contains("cut_corner"));
}

/// FP-FAM-3.1: a flat lead under the chip reaches further than the other one.
#[test]
fn a_cut_lead_leaves_its_stub() {
    assert!(has(&make("jedec = 'TO-252-3'"), "stub"));
    assert!(has(&make("jedec = 'TO-263-6'"), "stub"));
    assert!(!has(&make("jedec = 'TO-263-5'"), "stub"));
}

/// FP-FAM-7.9: a tabbed body that stands on the board has flat leads.
#[test]
fn the_leads_of_a_sot_89_are_flat() {
    let high = |id: &str| placed(solid(&make(&format!("jedec = '{id}'")), "pin_1")).1[2];
    assert!(high("SOT-89") < 0.5);
    assert!(high("TO-252-3") > 0.8);
}

/// FP-FAM-2.6: the substrate of a large BGA is seen around the mold cap.
#[test]
fn a_large_bga_shows_its_substrate() {
    let wide = |name: &str| {
        let spec = lookup::find(name).unwrap().remove(0).spec;
        let g = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        ["substrate", "body"].map(|s| placed(solid(&g, s)).1[0])
    };
    let [below, cap] = wide("BGA484C100P22X22_2300X2300X230");
    assert!(below - cap > 2.0, "{below} {cap}");
    let [below, cap] = wide("BGA256C100P16X16_1700X1700X170");
    assert!((below - cap).abs() < 1e-6, "{below} {cap}");
}

/// FP-FAM-2.6: a staggered grid of balls is under the body of a full one, and lands and columns are not.
#[test]
fn a_staggered_bga_has_the_body_of_a_full_one() {
    let kind = |family: &str, [a, side]: [f64; 2]| {
        let of = format!("{{ {family}, rows = 8, cols = 8 }}");
        let rows = format!("{{ A = {a}, A1 = 0.4, b = 0.5, D = {side}, E = {side}, e = 1.0 }}");
        make(&format!("family = {of}\ndims = {rows}"))
            .package
            .body
            .kind
    };
    let grid =
        |prefix: &str, size| kind(&format!("type = 'grid_array', prefix = '{prefix}'"), size);
    for size in [[1.2, 10.0], [2.0, 10.0], [2.3, 23.0]] {
        assert_eq!(grid("BGAS", size), kind("type = 'bga'", size), "{size:?}");
    }
    let BodyKind::Bga { substrate, ledge } = grid("BGAS", [2.3, 23.0]) else {
        panic!("not the body of a BGA")
    };
    assert!((substrate - 0.36).abs() < 1e-9 && (ledge - 1.15).abs() < 1e-9);
    let of_lands = BodyKind::Bga {
        substrate: 0.6,
        ledge: 0.0,
    };
    assert_eq!(grid("LGA", [2.3, 23.0]), of_lands);
}

/// FP-FAM-7.4: the longer side of an array is the one with the terminals, whichever comes first
/// in its name, and terminals beyond the body are refused.
#[test]
fn the_terminals_of_an_array_are_on_its_body() {
    for name in ["CAPCAF80P320X160X90-8N", "CAPCAF80P160X320X90-8N"] {
        let spec = lookup::find(name).unwrap().remove(0).spec;
        let g = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        let [x, y] = [g.package.body.x, g.package.body.y];
        assert!((x - 1.6).abs() < 1e-6 && (y - 3.2).abs() < 1e-6, "{name}");
    }
    let m = refused("jedec = '4X0603'\n[dims]\nD = 1.6");
    assert!(m.contains("past the end of the body"), "{m}");
}

/// FP-FAM-8.3: a socket is an open frame with a contact for each pin.
#[test]
fn a_dip_socket_is_open_in_its_middle() {
    let spec = lookup::find("DIPS762W50P254L1778H500Q14")
        .unwrap()
        .remove(0)
        .spec;
    let g = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
    let (_, left) = solid(&g, "body").bounds();
    let (right, _) = solid(&g, "rail_2").bounds();
    assert!(right[0] - left[0] > 4.0);
    assert!(has(&g, "bar_1") && has(&g, "bar_2"));
}

/// FP-BODY-6.5: the coating of a disc tells what it is.
#[test]
fn discs_have_the_colour_of_their_kind() {
    let color = |prefix: &str| {
        let name = format!("{prefix}500W60L700T400H1000B");
        let spec = lookup::find(&name).unwrap().remove(0).spec;
        let g = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        solid(&g, "body").color
    };
    let [r, _, b, _] = color("VARRB");
    assert!(b > r, "a blue varistor");
    let [r, _, b, _] = color("FUSRB");
    assert!(r > 0.8 && b < 0.3, "a yellow fuse");
    assert!(color("THRMRB")[0] < 0.3, "a black thermistor");
}

#[test]
fn the_cathode_of_an_smp_is_longer() {
    let g = make("jedec = 'SMP'");
    let size = |name| placed(solid(&g, name)).1;
    assert!(size("pin_1")[0] > 2.0 && size("pin_2")[0] < 1.0);
    let lands = &g.footprint.lands;
    assert!(lands[0].size[0] > lands[1].size[0] + 1.5);
    let edge = |k: usize, to: f64| lands[k].center[0] + to * lands[k].size[0] / 2.0;
    let gap = edge(1, -1.0) - edge(0, 1.0);
    assert!(gap > 0.3, "{gap}");
}
