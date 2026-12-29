//! House style settings, and the LQFN example with free-form pads.

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::footprint::Footprint;
use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::LandShape;
use footprint_tools::spec::{Corners, Family, MarkingDirection, Naming, Silkscreen, Vias};
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with};

fn spec(text: &str) -> Spec {
    Spec::from_toml(text).expect("spec")
}

fn make(spec: &Spec, s: Settings) -> Generated {
    generate_with(spec, Pick::Nom, &BTreeMap::new(), &s).expect("generates")
}

/// Whether the silkscreen has a 45 degree line.
fn angled(g: &Generated) -> bool {
    g.footprint.draws.iter().any(|d| {
        matches!(d, Draw::Line { layer: Layer::Silk, a, b, .. }
            if ((a[0] - b[0]).abs() - (a[1] - b[1]).abs()).abs() < 1e-9 && (a[0] - b[0]).abs() > 1e-9)
    })
}

#[test]
fn defaults_and_their_opposites() {
    let qfn = spec("jedec = \"QFN-32-5x5-0.5\"");
    let g = make(&qfn, Settings::default());
    let shapes = |g: &Generated| {
        let l = &g.footprint.lands;
        (l[0].shape.clone(), l[l.len() - 1].shape.clone())
    };
    let (pad, exposed) = shapes(&g);
    assert!(matches!(pad, LandShape::RoundRect(_)), "{pad:?}");
    assert!(matches!(exposed, LandShape::RoundRect(_)), "{exposed:?}");
    assert!(g.footprint.name.starts_with("QFN50P500X500X"));
    assert!(angled(&g));

    let other = Settings {
        naming: Naming::Kicad,
        pads: Corners::Square,
        exposed_pads: Corners::Square,
        paste: Corners::Square,
        exposed_pin1_corner: true,
        silk_pin1_corner: false,
        ..Settings::default()
    };
    let g = make(&qfn, other);
    let (pad, exposed) = shapes(&g);
    assert_eq!(pad, LandShape::Rect);
    assert!(
        matches!(exposed, LandShape::Chamfered { radius, .. } if radius == 0.0),
        "{exposed:?}"
    );
    assert!(!angled(&g));
    assert!(
        g.footprint.name.starts_with("QFN-32-1EP_5x5mm_P0.5mm_EP"),
        "{}",
        g.footprint.name
    );
}

#[test]
fn kicad_names() {
    let s = Settings {
        naming: Naming::Kicad,
        ..Settings::default()
    };
    for (jedec, name) in [
        ("MS-012-AA", "SOIC-8_3.9x4.9mm_P1.27mm"),
        ("LQFP-64-10x10-0.5", "LQFP-64_10x10mm_P0.5mm"),
        ("0603", "R_0603_1608Metric"),
        ("SOT-23", "SOT-23"),
    ] {
        let g = make(&spec(&format!("jedec = \"{jedec}\"")), s);
        assert_eq!(g.footprint.name, name);
    }
}

#[test]
fn free_form_pads_of_the_ti_example() {
    let text = include_str!("../../../../examples/specs/lqfn-clip.toml");
    let s = spec(text);
    let g = make(&s, Settings::default());
    assert_eq!(g.footprint.name, "QFN50P600X500X150-24T340X235N");
    let land = |n: &str| {
        g.footprint
            .lands
            .iter()
            .find(|l| l.number == n)
            .expect("land")
    };
    // The comb is a mask opening over one plate of metal that reaches 0.05 mm further.
    let comb = land("7");
    let b = comb.bounds();
    for (got, want) in b.iter().flatten().zip([-1.75, -2.75, -0.1, -1.9]) {
        assert!((got - want).abs() < 1e-9, "{b:?}");
    }
    let LandShape::Polygon(metal) = &comb.shape else {
        panic!("{:?}", comb.shape);
    };
    // Four round corners: a plate, not the teeth.
    assert_eq!(metal.len(), 4 * 5);
    let open = comb.opening(comb.mask.as_ref().expect("mask opening"));
    let b = open.bounds();
    for (got, want) in b.iter().flatten().zip([-1.7, -2.7, -0.15, -1.95]) {
        assert!((got - want).abs() < 1e-9, "{b:?}");
    }
    // Mask and paste share the opening, so the library gets the plate and one more pad.
    let pads = footprint_tools::ecad::pads(comb);
    assert_eq!(pads.len(), 2);
    assert_eq!((pads[0].mask[0], pads[0].paste[0]), (false, false));
    assert_eq!((pads[1].mask[0], pads[1].paste[0]), (true, true));
    assert!(pads[1].copper.is_none());
    assert_eq!(land("6").mask_margin, None);
    // Terminals follow the pick: pin 1 is 0.35, 0.45 and 0.55 long, on a body 5.9 to 6.1 wide.
    for (pick, inner) in [
        (Pick::Min, 2.95 - 0.35),
        (Pick::Nom, 3.0 - 0.45),
        (Pick::Max, 3.05 - 0.55),
    ] {
        let g = generate_with(&s, pick, &BTreeMap::new(), &Settings::default()).expect("ok");
        let pin = g
            .model
            .solids
            .iter()
            .find(|x| x.name == "pin_1")
            .expect("pin 1");
        assert!((pin.bounds().1[0] + inner).abs() < 1e-6);
        for x in g.model.solids.iter().filter(|x| !x.sheet) {
            assert!(x.is_closed() && x.volume() > 0.0, "{}", x.name);
        }
    }
}

#[test]
fn parts_without_polarity_have_no_marks() {
    let dot = |g: &Generated| {
        g.footprint
            .draws
            .iter()
            .any(|d| matches!(d, Draw::Circle { .. }))
    };
    let s = Settings::default();
    for prefix in ["RESC", "CAPC", "INDC"] {
        let text =
            format!("jedec = \"0805\"\nfamily = {{ type = \"chip\", prefix = \"{prefix}\" }}");
        let g = make(&spec(&text), s);
        assert!(!dot(&g) && !angled(&g), "{prefix}");
        assert!(!g.model.solids.iter().any(|x| x.name.contains("pin1")));
        // Symmetric courtyard and fabrication outline.
        let c = g.footprint.courtyard;
        assert!((c[0][0] + c[1][0]).abs() < 1e-9 && (c[0][1] + c[1][1]).abs() < 1e-9);
        assert!(g.footprint.draws.iter().any(
            |d| matches!(d, Draw::Polygon { layer: Layer::Fab, points, .. } if points.len() == 4 && points[0][0] > 1.05)
        ));
    }
    let led = "jedec = \"0805\"\nfamily = { type = \"chip\", prefix = \"LEDC\" }";
    assert!(dot(&make(&spec(led), s)));
    assert!(dot(&make(&spec("jedec = \"0805\"\npolarized = true"), s)));
}

#[test]
fn resistors_carry_their_resistance() {
    let mark = |jedec: &str, extra: &str| {
        let g = make(
            &spec(&format!("jedec = \"{jedec}\"\n{extra}")),
            Settings::default(),
        );
        g.model.markings.first().map(|m| m.text.clone())
    };
    let ohms = |r: &str, t: &str| format!("[values]\nresistance = \"{r}\"\ntolerance = \"{t}\"");
    assert_eq!(mark("0402", ""), None);
    assert_eq!(mark("0603", &ohms("10k", "1")).as_deref(), Some("01C"));
    let usual = "values = { resistance = \"10k\" }";
    assert_eq!(mark("0805", usual).as_deref(), Some("1002"));
    // Its value is not known.
    assert_eq!(mark("0805", ""), None);
    assert_eq!(mark("1206", &ohms("4k7", "5%")).as_deref(), Some("472"));
    assert_eq!(mark("2512", &ohms("5m", "1")).as_deref(), Some("R005"));
    assert_eq!(mark("0805", &ohms("", "1")), None);
    let cap = "family = { type = \"chip\", prefix = \"CAPC\" }";
    assert_eq!(mark("0805", cap), None);
    let bad = spec(&format!("jedec = \"0805\"\n{}", ohms("lots", "1")));
    assert!(generate_with(&bad, Pick::Nom, &BTreeMap::new(), &Settings::default()).is_err());
}

#[test]
fn turned_markings_fit_the_body() {
    for rotation in [0, 270] {
        let text = format!(
            "jedec = \"MS-012-AA\"\n[[markings]]\nname = \"a\"\ntext = \"2451 A7K\"\nrotation = {rotation}"
        );
        let g = make(&spec(&text), Settings::default());
        let ink = g
            .model
            .solids
            .iter()
            .find(|x| x.name == "marking_a")
            .expect("ink");
        let (lo, hi) = ink.bounds();
        let body = &g.package.body;
        assert!(hi[0] - lo[0] < 0.9 * body.x && hi[1] - lo[1] < 0.9 * body.y);
    }
}

#[test]
fn paste_corners_are_their_own_setting() {
    let shapes = |pads, paste| {
        let s = Settings {
            pads,
            paste,
            ..Settings::default()
        };
        let g = make(
            &spec("jedec = \"QFN-32-5x5-0.5\"\n[pins.exposed]\npaste_grid = [3, 3]"),
            s,
        );
        let l = &g.footprint.lands;
        let own = l[0].paste.as_ref().map(|p| p[0].clone());
        let window = l[l.len() - 1].paste.as_ref().expect("windows")[0].clone();
        (own, window.shape, l[0].size)
    };
    let round = |s: &LandShape| matches!(s, LandShape::RoundRect(_));
    // Pads and paste alike: the pad's own opening is used.
    let (own, window, _) = shapes(Corners::Rounded, Corners::Rounded);
    assert!(own.is_none() && round(&window));
    let (own, window, _) = shapes(Corners::Square, Corners::Square);
    assert!(own.is_none() && window == LandShape::Rect);
    // Otherwise the pad gets an opening of its size with the other corners.
    let (own, window, size) = shapes(Corners::Square, Corners::Rounded);
    let own = own.expect("opening");
    assert!(round(&own.shape) && (own.size[0] - size[0]).abs() < 1e-9 && round(&window));
    let (own, window, _) = shapes(Corners::Rounded, Corners::Square);
    assert!(own.expect("opening").shape == LandShape::Rect && window == LandShape::Rect);

    // A free-form, mask-defined pad: the square opening is the drawing's outline.
    let s = Settings {
        paste: Corners::Square,
        ..Settings::default()
    };
    let g = make(
        &spec(include_str!("../../../../examples/specs/lqfn-clip.toml")),
        s,
    );
    let comb = g.footprint.lands.iter().find(|l| l.number == "7");
    let comb = comb.expect("comb");
    let open = comb.opening(&comb.paste.as_ref().expect("opening")[0]);
    assert!(matches!(&open.shape, LandShape::Polygon(p) if p.len() == 16));
    assert!((open.bounds()[0][0] + 1.7).abs() < 1e-9);
}

#[test]
fn marking_direction_by_setting_and_by_package() {
    let rotation = |jedec: &str, own: &str, markings| {
        let text = format!("jedec = \"{jedec}\"\n{own}\n[[markings]]\ntext = \"AB1234\"");
        let s = Settings {
            markings,
            ..Settings::default()
        };
        make(&spec(&text), s).model.markings[0].rotation.round() as i32
    };
    let (along, across) = (MarkingDirection::Along, MarkingDirection::Across);
    assert_eq!(rotation("MS-012-AA", "", along), 270);
    assert_eq!(rotation("MS-012-AA", "", across), 0);
    // The package's own direction wins; square packages have only one.
    let own = "[body]\nmarking_direction = \"across\"";
    assert_eq!(rotation("MS-012-AA", own, along), 0);
    assert_eq!(rotation("QFN-32-5x5-0.5", "", along), 0);
}

#[test]
fn vias_are_optional_and_resizable() {
    let vias = |text: &str, s: Settings| -> Vec<(f64, f64)> {
        let g = make(&spec(text), s);
        let lands = g.footprint.lands.iter();
        lands
            .filter_map(|l| l.drill.map(|d| (d, l.size[0])))
            .collect()
    };
    let ti = include_str!("../../../../examples/specs/lqfn-clip.toml");
    let plain = "jedec = \"QFN-32-5x5-0.5\"";
    let with = |vias, via_drill, via_diameter| Settings {
        vias,
        via_drill,
        via_diameter,
        ..Settings::default()
    };
    let near = |v: &[(f64, f64)], n: usize, want: (f64, f64)| {
        v.len() == n
            && v.iter()
                .all(|v| (v.0 - want.0).abs() < 1e-9 && (v.1 - want.1).abs() < 1e-9)
    };
    assert!(near(&vias(ti, Settings::default()), 12, (0.2, 0.4)));
    assert_eq!(vias(ti, with(Vias::Never, None, None)), []);
    assert!(near(
        &vias(ti, with(Vias::Package, Some(0.3), None)),
        12,
        (0.3, 0.5)
    ));
    assert!(near(
        &vias(ti, with(Vias::Package, Some(0.25), Some(0.6))),
        12,
        (0.25, 0.6)
    ));
    assert_eq!(vias(plain, Settings::default()), []);
    assert!(near(
        &vias(plain, with(Vias::Always, None, None)),
        9,
        (0.3, 0.6)
    ));
    for (drill, diameter) in [(0.5, 0.4), (0.2, 0.200_000_1), (1e-10, 0.3), (0.2, 1e20)] {
        let bad = with(Vias::Package, Some(drill), Some(diameter));
        assert!(generate_with(&spec(ti), Pick::Nom, &BTreeMap::new(), &bad).is_err());
    }
}

/// The silkscreen lines of a footprint.
fn silk(f: &Footprint) -> Vec<[[f64; 2]; 2]> {
    let lines = f.draws.iter().filter_map(|d| match d {
        Draw::Line {
            layer: Layer::Silk,
            a,
            b,
            ..
        } => Some([*a, *b]),
        _ => None,
    });
    lines.collect()
}

/// FP-ART-1.11 to 1.13: for every outline the box is closed, around all pads and in the courtyard;
/// the other two keep their distance from the pads, inside and outside of the body.
#[test]
fn the_silkscreen_has_three_places() {
    let pen = 0.12;
    outlines::each_outline(|o| {
        let s = spec(&format!("jedec = \"{}\"", o.id));
        let [outer, edge, under] =
            [Silkscreen::Outer, Silkscreen::Edge, Silkscreen::Under].map(|silkscreen| {
                let settings = Settings {
                    silkscreen,
                    ..Settings::default()
                };
                make(&s, settings)
            });
        let name = &o.id;
        assert_eq!(edge, make(&s, Settings::default()), "{name}");

        // Not the marks of the polarity: a filled band under a diode, a plus sign beside a can.
        let polarity = match (&outer.largest.cathode, &o.family()) {
            (Some(_), _) => {
                |[a, b]: &[[f64; 2]; 2], half: f64| a[1].abs() < half && b[1].abs() < half
            }
            (None, Family::Radial { prefix, .. }) if prefix == "CAPPRD" => {
                |[a, b]: &[[f64; 2]; 2], _: f64| {
                    ((a[0] - b[0]).hypot(a[1] - b[1]) - 1.0).abs() < 1e-9
                }
            }
            _ => |_: &[[f64; 2]; 2], _: f64| false,
        };
        let mut lines = silk(&outer.footprint);
        lines.retain(|l| !polarity(l, outer.largest.y / 2.0));
        assert!(lines.len() == 4 || lines.len() == 5, "{name}: {lines:?}");
        let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9;
        for l in &lines {
            for end in l {
                let met = lines.iter().flatten().filter(|p| same(**p, *end)).count();
                assert_eq!(met, 2, "{name}: {end:?} is open");
            }
        }
        let ends = || lines.iter().flatten();
        let [low, high] = outer.footprint.courtyard;
        for k in 0..2 {
            let lo = ends().map(|p| p[k]).fold(f64::MAX, f64::min);
            let hi = ends().map(|p| p[k]).fold(f64::MIN, f64::max);
            assert!(lo > low[k] - 1e-9 && hi < high[k] + 1e-9, "{name}");
            for l in &outer.footprint.lands {
                let [a, b] = l.bounds();
                let far = 0.2 + pen / 2.0 - 1e-9;
                assert!(a[k] - lo > far && hi - b[k] > far, "{name} {}", l.number);
            }
        }

        let body = &under.package.body;
        let half = [body.x / 2.0, body.y / 2.0];
        let [first, _] = under.footprint.lands[0].bounds();
        let corner = matches!(o.family(), Family::Dfn { .. } | Family::NoLeadDual { .. });
        // The lines at the land of pin 1 of a DFN are a mark, which stays in sight.
        let marks = |[a, b]: &[[f64; 2]; 2]| corner && a[0].min(b[0]) < first[0];
        let lines = silk(&under.footprint);
        for p in lines
            .iter()
            .filter(|l| !marks(l) && !polarity(l, half[1]))
            .flatten()
        {
            for k in 0..2 {
                let out = (p[k] - body.at[k]).abs() + pen / 2.0;
                assert!(out < half[k] + 1e-9, "{name}: {p:?} is in sight");
            }
        }
    });
}

/// FP-ART-1.1, FP-ART-1.2, FP-ART-1.6 and FP-ART-1.7: the lines and texts of the house style.
#[test]
fn lines_and_texts_have_the_width_of_the_house_style() {
    let soic = spec("jedec = \"MS-012-AA\"");
    let widths = |g: &Generated| {
        [Layer::Silk, Layer::Fab, Layer::Courtyard].map(|on| {
            let of = |d: &Draw| match d {
                Draw::Line { layer, width, .. } | Draw::Polygon { layer, width, .. }
                    if *layer == on =>
                {
                    Some(*width)
                }
                _ => None,
            };
            g.footprint.draws.iter().find_map(of).expect("a line")
        })
    };
    let usual = make(&soic, Settings::default());
    assert_eq!(widths(&usual), [0.12, 0.1, 0.05]);
    let house = Settings {
        silk_width: Some(0.15),
        fab_width: Some(0.08),
        courtyard_width: Some(0.02),
        text_height: Some(0.8),
        ..Settings::default()
    };
    let g = make(&soic, house);
    assert_eq!(widths(&g), [0.15, 0.08, 0.02]);
    let texts = &g.footprint.fields;
    assert_eq!(
        texts[..2].iter().map(|t| t.height).collect::<Vec<_>>(),
        [0.8; 2]
    );
    // A spec that gives a width of its own keeps it.
    let own = spec("jedec = \"MS-012-AA\"\nfootprint.silk_width = 0.2");
    assert_eq!(widths(&make(&own, house))[0], 0.2);
    let bad = Settings {
        fab_width: Some(-1.0),
        ..Settings::default()
    };
    let e = generate_with(&soic, Pick::Nom, &BTreeMap::new(), &bad).expect_err("a width");
    assert_eq!(e.at().as_deref(), Some("settings.fab_width"), "{e}");
}

/// FP-LAND-4.5 and FP-LAND-6.9: the clearances and the drills of another board house.
#[test]
fn a_house_has_its_own_clearances_and_drills() {
    let qfp = spec("jedec = 'LQFP-48-7x7-0.5'");
    let gap = |s: Settings| {
        let made = make(&qfp, s);
        let row: Vec<_> = made.footprint.lands.iter().take(2).collect();
        (row[0].center[1] - row[1].center[1]).abs() - row[0].size[1]
    };
    assert!(gap(Settings::default()) < 0.2 - 1e-6);
    let wide = Settings {
        least_gap: Some(0.2),
        ..Settings::default()
    };
    assert!((gap(wide) - 0.2).abs() < 1e-9);

    let qfn = spec("jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\nsize = [3.8, 3.8]");
    let clearance = |s: Settings| {
        let made = make(&qfn, s);
        let lands = &made.footprint.lands;
        let (lead, pad) = (&lands[0], &lands[lands.len() - 1]);
        (lead.center[0].abs() - lead.size[0] / 2.0) - pad.size[0] / 2.0
    };
    assert!((clearance(Settings::default()) - 0.2).abs() < 1e-9);
    let far = Settings {
        exposed_clearance: Some(0.25),
        ..Settings::default()
    };
    assert!((clearance(far) - 0.25).abs() < 1e-9);

    let dip = spec("jedec = 'DIP-8'");
    let drill = |s: Settings| make(&dip, s).footprint.lands[0].drill.expect("a hole");
    assert!((drill(Settings::default()) - 1.05).abs() < 1e-9);
    let coarse = Settings {
        drill_step: Some(0.1),
        ..Settings::default()
    };
    assert!((drill(coarse) - 1.1).abs() < 1e-9);

    for (at, bad) in [
        (
            "settings.least_gap",
            Settings {
                least_gap: Some(-0.1),
                ..Settings::default()
            },
        ),
        (
            "settings.exposed_clearance",
            Settings {
                exposed_clearance: Some(f64::NAN),
                ..Settings::default()
            },
        ),
        (
            "settings.drill_step",
            Settings {
                drill_step: Some(0.0),
                ..Settings::default()
            },
        ),
    ] {
        let e = generate_with(&dip, Pick::Nom, &BTreeMap::new(), &bad).expect_err("a length");
        assert_eq!(e.at().as_deref(), Some(at), "{e}");
    }
}
