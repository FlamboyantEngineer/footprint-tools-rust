//! Text on every body that can carry it, on each of its sides, and headers without some of their
//! pins (specs FP-BODY-4 and FP-PIN-1.4).

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::package::Shape;
use footprint_tools::spec::{Face, Marking};
use footprint_tools::{Error, Generated, Pick, Spec, generate, lookup};

fn make(spec: &Spec) -> Result<Generated, Error> {
    generate(spec, Pick::Nom, &BTreeMap::new())
}

fn package(name: &str) -> Spec {
    let found = lookup::find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
    found.into_iter().next().expect(name).spec
}

fn marked(mut spec: Spec, faces: &[Option<Face>]) -> Spec {
    spec.markings = (faces.iter().enumerate())
        .map(|(k, face)| Marking {
            name: format!("line_{k}"),
            text: "AB12".into(),
            face: *face,
            ..Marking::default()
        })
        .collect();
    spec
}

/// The bounds of all that is not text, and of the text.
fn extents(g: &Generated) -> [[[f64; 3]; 2]; 2] {
    let mut all = [[[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]]; 2];
    for s in &g.model.solids {
        let (lo, hi) = s.bounds();
        let one = &mut all[usize::from(s.name.starts_with("marking_"))];
        for k in 0..3 {
            one[0][k] = one[0][k].min(lo[k]);
            one[1][k] = one[1][k].max(hi[k]);
        }
    }
    all
}

/// FP-BODY-4.8, 4.9 and 4.12: every outline takes text on each side it offers, and on no other.
/// The text stays on the part. Only lamps and standoffs take none.
#[test]
fn every_outline_can_be_marked() {
    outlines::each_outline(|outline| {
        let name = outline.id.as_str();
        let spec = Spec::from_toml(&format!("jedec = \"{name}\"")).expect(name);
        let plain = make(&spec).unwrap_or_else(|e| panic!("{name}: {e}"));
        let faces: Vec<Face> = (plain.package.body.panels().iter())
            .map(|p| p.face)
            .collect();
        if faces.is_empty() {
            let bare = ["LED", "STANDOFF", "SPACER"];
            assert!(
                bare.iter().any(|b| name.starts_with(b)),
                "{name} takes no text"
            );
            let refused = make(&marked(spec, &[None])).expect_err(name);
            assert!(refused.to_string().contains("no surface"), "{refused}");
            return;
        }
        let sides: Vec<Option<Face>> = faces.iter().map(|f| Some(*f)).collect();
        let mut spec = marked(spec, &sides);
        // Text is at least 0.1 mm high: one letter is all that the smallest chips have room for.
        let panels = plain.package.body.panels();
        for (line, _) in (spec.markings.iter_mut().zip(panels)).filter(|(_, p)| p.size[0] < 0.5) {
            line.text = "1".into();
        }
        let g = make(&spec).unwrap_or_else(|e| panic!("{name}: {e}"));
        let texts = (g.model.solids.iter()).filter(|s| s.name.starts_with("marking_"));
        assert_eq!(texts.count(), sides.len(), "{name}");
        let [part, text] = extents(&g);
        for k in 0..3 {
            assert!(
                text[0][k] > part[0][k] - 0.03 && text[1][k] < part[1][k] + 0.03,
                "{name}: {part:?} {text:?}"
            );
        }
        let usual = make(&marked(spec.clone(), &[None])).expect(name);
        assert_eq!(usual.model.markings[0].face, faces[0], "{name}");
        let all = [Face::Top, Face::Front, Face::Back, Face::Left, Face::Right];
        if let Some(other) = all.into_iter().find(|f| !faces.contains(f)) {
            let refused = make(&marked(spec, &[Some(other)])).expect_err(name);
            assert!(refused.to_string().contains(faces[0].name()), "{refused}");
        }
    });
}

/// FP-BODY-4.9: where text is without a side of its own.
#[test]
fn text_is_where_such_parts_have_it() {
    for (name, face) in [
        ("SOIC-8", Face::Top),
        ("DIN0207", Face::Top),
        ("DO-213AB", Face::Top),
        ("RESADV300W55L640D240B", Face::Front),
        ("CAPAE-6.3x5.8", Face::Top),
        ("CAP-RADIAL-10x12.5", Face::Front),
        ("CAP-FILM-18x8.5x14.5", Face::Front),
        ("CAPRB500W50L620T300H900B", Face::Front),
        ("INDRD500W60D800H1000B", Face::Top),
        ("TO-92", Face::Front),
        ("TO-220-3", Face::Front),
        ("TO-220-3-LYING", Face::Top),
        ("TO-39-3", Face::Top),
        ("RESISTOR-SIP-8", Face::Front),
        ("INDUCTOR-TOWER-6045", Face::Top),
    ] {
        let g = make(&marked(package(name), &[None])).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(g.model.markings[0].face, face, "{name}");
    }
}

/// FP-BODY-4.10: text on a round side keeps its distance from the axis.
#[test]
fn text_is_wrapped_around_a_can() {
    let sides = [Face::Front, Face::Back, Face::Left, Face::Right].map(Some);
    let g = make(&marked(package("CAPAE-6.3x5.8"), &sides)).expect("a can");
    let radius = g.package.body.panels()[1]
        .round
        .expect("a round side")
        .radius;
    for s in (g.model.solids.iter()).filter(|s| s.name.starts_with("marking_")) {
        for v in &s.vertices {
            let far = v[0].hypot(v[1]);
            assert!((far - radius).abs() < 0.05, "{}: {far} {radius}", s.name);
        }
    }
}

/// FP-BODY-4.11: black on bare metal, light on black, and as asked.
#[test]
fn text_shows_on_its_surface() {
    let ink = |spec: &Spec| {
        let g = make(spec).expect("a model");
        let s = g.model.solids.iter().find(|s| s.name == "marking_line_0");
        s.expect("text").color
    };
    let can = marked(package("CAPAE-6.3x5.8"), &[None]);
    assert!(ink(&can)[0] < 0.2);
    assert!(ink(&marked(package("SOIC-8"), &[None]))[0] > 0.7);
    let mut red = can;
    red.body.marking_color = Some(footprint_tools::spec::Color::Hex("#ff0000".into()));
    assert!(ink(&red)[0] > 0.9);
    let mut green = red;
    green.markings[0].color = Some(footprint_tools::spec::Color::Hex("#00ff00".into()));
    assert!(ink(&green)[1] > 0.9);
}

/// How many openings the sockets of a body have, and where.
fn openings(g: &Generated) -> Vec<[f64; 2]> {
    let mut all = Vec::new();
    for p in &g.package.body.parts {
        if let Shape::Socket { openings, .. } = &p.shape {
            all.extend(openings.iter().copied());
        }
    }
    all
}

/// FP-PIN-1.4: any pin of a header is removed with its land, and on a socket its opening.
#[test]
fn any_pin_of_a_header_can_be_removed() {
    for name in [
        "PinHeader_1x06_P2.54mm_Vertical",
        "PinHeader_2x05_P2.54mm_Horizontal",
        "PinHeader_2x05_P2.54mm_Vertical_SMD",
        "IDC-Header_2x05_P2.54mm_Vertical",
        "PinSocket_1x06_P2.54mm_Vertical",
        "PinSocket_2x05_P2.54mm_Vertical",
        "PinSocket_2x05_P2.54mm_Horizontal",
        "PinSocket_2x05_P2.54mm_Vertical_SMD",
        "DIPS762W48P254L1100H500Q8B",
    ] {
        let spec = package(name);
        let whole = make(&spec).expect(name);
        let count = whole.footprint.lands.len();
        let holes = openings(&whole);
        assert!(holes.is_empty() || holes.len() == count, "{name}");
        for n in 1..=count {
            let mut less = spec.clone();
            less.pins.missing = vec![n.to_string()];
            let g = make(&less).unwrap_or_else(|e| panic!("{name} {n}: {e}"));
            let number = n.to_string();
            assert_eq!(g.footprint.lands.len(), count - 1, "{name} {n}");
            assert!(g.footprint.lands.iter().all(|l| l.number != number));
            let pin = format!("pin_{n}");
            assert!(g.model.solids.iter().all(|s| s.name != pin), "{name} {n}");
            let left = openings(&g);
            let gone: Vec<_> = holes.iter().filter(|h| !left.contains(h)).collect();
            assert_eq!(gone.len(), usize::from(!holes.is_empty()), "{name} {n}");
            // Over the land, along the row.
            let land = whole.footprint.lands.iter().find(|l| l.number == number);
            if let Some(gone) = gone.first() {
                let at = land.expect("a land").center;
                assert!(
                    (gone[1] - at[1]).abs() < 1e-6 || name.contains("Horiz"),
                    "{name} {n}"
                );
            }
        }
    }
}

/// FP-ART-1.4: a header has no dot, on the board or on its body, and its body takes no text. An angled
/// corner of its outline is the sign of pin 1, on the side of that pin also when it is removed.
#[test]
fn the_corner_of_a_header_shows_pin_1() {
    for name in [
        "PinHeader_2x05_P2.54mm_Vertical",
        "PinSocket_2x05_P2.54mm_Vertical",
        "PinSocket_1x06_P2.54mm_Vertical",
    ] {
        let mut spec = package(name);
        let whole = make(&spec).expect(name);
        spec.pins.missing = vec!["1".into()];
        let less = make(&spec).expect(name);
        for g in [&whole, &less] {
            let dots = (g.footprint.draws.iter())
                .filter(|d| {
                    matches!(
                        d,
                        Draw::Circle {
                            layer: Layer::Silk,
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(dots, 0, "{name}");
            assert!(g.model.solids.iter().all(|s| s.name != "pin1_mark"));
        }
        // The land that is gone leaves room for a larger one.
        let [a, b] = [corner(&whole), corner(&less)];
        assert!(
            a[0] * b[0] > 0.0 && a[1] * b[1] > 0.0,
            "{name}: {a:?} {b:?}"
        );
        let first = whole.footprint.lands.iter().find(|l| l.number == "1");
        let first = first.expect("pin 1").center;
        assert!(a[1] * first[1] > 0.0, "{name}: {a:?} {first:?}");
        let refused = make(&marked(package(name), &[None])).expect_err(name);
        assert!(refused.to_string().contains("no surface"), "{refused}");
    }
}

/// The middle of the slanted silkscreen line.
fn corner(g: &Generated) -> [f64; 2] {
    let slanted = g.footprint.draws.iter().find_map(|d| match d {
        Draw::Line {
            layer: Layer::Silk,
            a,
            b,
            ..
        } if (a[0] - b[0]).abs() > 0.05 && (a[1] - b[1]).abs() > 0.05 => {
            Some([f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])])
        }
        _ => None,
    });
    slanted.expect("a slanted line")
}
