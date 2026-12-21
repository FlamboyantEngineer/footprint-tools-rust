//! House style settings, and the TI VMA0023A example with free-form pads.

use std::collections::BTreeMap;

use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::LandShape;
use footprint_tools::spec::{Corners, Naming};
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
        exposed_pin1_corner: true,
        silk_pin1_corner: false,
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
    let text = include_str!("../../../examples/specs/ti-vma0023a.toml");
    let s = spec(text);
    let g = make(&s, Settings::default());
    assert_eq!(g.footprint.name, "QFN50P600X500X150-24N");
    let land = |n: &str| {
        g.footprint
            .lands
            .iter()
            .find(|l| l.number == n)
            .expect("land")
    };
    // The comb's mask opening is the drawing's outline; the copper reaches 0.05 mm further.
    let comb = land("7");
    assert_eq!(comb.mask_margin, Some(-0.05));
    let b = comb.bounds();
    for (got, want) in b.iter().flatten().zip([-1.75, -2.75, -0.1, -1.9]) {
        assert!((got - want).abs() < 1e-9, "{b:?}");
    }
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
            |d| matches!(d, Draw::Polygon { layer: Layer::Fab, points, .. } if points.len() == 4)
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
    assert_eq!(mark("0603", "").as_deref(), Some("01C"));
    assert_eq!(mark("0805", "").as_deref(), Some("1002"));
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
