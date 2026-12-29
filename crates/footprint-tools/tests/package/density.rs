//! IPC-7352 density levels, lands taken from a drawing, and pin 1 marks.

use std::collections::BTreeMap;

use crate::outlines;
use footprint_tools::ipc::{Density, Heels};
use footprint_tools::package::{Land, LandShape};
use footprint_tools::spec::Family;
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with};

fn at(spec: &Spec, density: Density) -> Generated {
    let settings = Settings {
        density,
        ..Settings::default()
    };
    generate_with(spec, Pick::Nom, &BTreeMap::new(), &settings).expect("generates")
}

fn spec(text: &str) -> Spec {
    Spec::from_toml(text).expect("a spec")
}

fn area(l: &Land) -> f64 {
    l.size[0] * l.size[1]
}

/// Clearance between two lands: circles, and the bounds of the others.
fn clearance(a: &Land, b: &Land) -> f64 {
    // A circle is its middle with a margin around it.
    let part = |l: &Land| match l.shape {
        LandShape::Circle => ([l.center; 2], l.size[0] / 2.0),
        _ => (l.bounds(), 0.0),
    };
    let ((p, m), (q, n)) = (part(a), part(b));
    let gap = |k: usize| (p[0][k] - q[1][k]).max(q[0][k] - p[1][k]);
    let between = match [gap(0), gap(1)] {
        // Past each other at a corner.
        [x, y] if x > 0.0 && y > 0.0 => x.hypot(y),
        [x, y] => x.max(y),
    };
    between - m - n
}

#[test]
fn every_outline_has_three_levels() {
    outlines::each_outline(|o| {
        let s = spec(&format!("jedec = \"{}\"", o.id));
        let [a, b, c] = Density::ALL.map(|d| at(&s, d));
        // Larger lands and courtyards from least to most material, one name each. The lands of
        // low chips and of terminals under the body are the same at the nominal and least levels.
        for (more, less) in [(&a, &b), (&b, &c)] {
            let (x, y) = (&more.footprint, &less.footprint);
            if matches!(o.family(), Family::Custom { .. }) {
                // The pads of a custom outline are its own, and the levels do not change them.
                assert_eq!((&x.lands, x.courtyard), (&y.lands, y.courtyard), "{}", o.id);
                continue;
            }
            let (large, small) = (area(&x.lands[0]), area(&y.lands[0]));
            let same = matches!(
                o.family(),
                Family::Chip { .. }
                    | Family::Dfn { .. }
                    | Family::ChipArray { .. }
                    | Family::ChipFeedthrough { .. }
            );
            // No-lead terminals that are pulled back from the edge are under the body too.
            let pulled_back = matches!(
                o.family(),
                Family::NoLeadDual { .. } | Family::NoLeadQuad { .. }
            ) && o.table().0.contains_key("L1");
            let same = (same || pulled_back) && std::ptr::eq(less, &raw const c);
            // IPC-7352 has one table of holes and pads for all levels.
            let same = same || x.lands[0].drill.is_some();
            assert!(
                large > small || (same && (large - small).abs() < 1e-9),
                "{}",
                o.id
            );
            let width = |c: [[f64; 2]; 2]| c[1][0] - c[0][0];
            assert!(width(x.courtyard) > width(y.courtyard), "{}", o.id);
            assert_eq!(x.lands.len(), y.lands.len());
        }
        // Through-hole names have the letter of the level itself.
        let through = a.footprint.lands.iter().all(|l| l.drill.is_some());
        let ends = if through {
            ['A', 'B', 'C']
        } else if matches!(o.family(), Family::Custom { .. }) {
            ['N'; 3]
        } else {
            ['M', 'N', 'L']
        };
        for (g, suffix) in [&a, &b, &c].into_iter().zip(ends) {
            assert!(g.footprint.name.ends_with(suffix), "{}", g.footprint.name);
            let lands = &g.footprint.lands;
            for (i, x) in lands.iter().enumerate() {
                for y in &lands[..i] {
                    let least = if o.id.starts_with("QFN") && (x.side.is_none() || y.side.is_none())
                    {
                        0.2
                    } else {
                        0.125
                    };
                    let d = clearance(x, y);
                    assert!(
                        d > least - 1e-6,
                        "{}: {} to {} {d}",
                        g.footprint.name,
                        x.number,
                        y.number
                    );
                }
            }
        }
        // The part itself is the same.
        assert_eq!(a.package.body, c.package.body);
    });
}

#[test]
fn a_wide_tab_follows_the_level() {
    let s = spec("jedec = \"SOT-223\"");
    let [a, b, c] = Density::ALL.map(|d| at(&s, d).footprint.lands[3].size[1]);
    // A 3.0 mm tab, 3.08 mm at the most, with side fillets of 0.05, 0.03 and 0.00.
    for (got, want) in [(a, 0.10), (b, 0.06), (c, 0.00)] {
        let want = 3.08 + want;
        assert!((got - want).abs() < 1e-6, "{got} is not {want}");
    }
}

#[test]
fn inner_edges_by_goals_or_by_the_equation() {
    let make = |text: &str, heels| {
        let settings = Settings {
            heels,
            ..Settings::default()
        };
        generate_with(&spec(text), Pick::Nom, &BTreeMap::new(), &settings).expect("generates")
    };
    // Lengths of the lands; the outer edges and the widths stay where they are.
    for (id, goals, equation) in [
        ("0603", 0.655, 0.40),
        ("MS-012-AA", 1.76, 1.115),
        ("QFN-32-5x5-0.5", 0.695, 0.55),
    ] {
        let text = format!("jedec = \"{id}\"");
        let (a, b) = (make(&text, Heels::Goals), make(&text, Heels::Equation));
        let (x, y) = (&a.footprint.lands[0], &b.footprint.lands[0]);
        for (got, want) in [(x.size[0], goals), (y.size[0], equation)] {
            assert!((got - want).abs() < 1e-6, "{id}: {got} is not {want}");
        }
        assert!((x.size[1] - y.size[1]).abs() < 1e-9);
        assert!((x.bounds()[0][0] - y.bounds()[0][0]).abs() < 1e-9);
        assert!(b.footprint.description.contains("equation 3-6"));
    }
    // A spec's own choice wins, and drawn lands stay as drawn.
    let own = "jedec = \"0603\"\n[footprint.ipc]\nheels = \"goals\"\n";
    assert_eq!(
        make(own, Heels::Equation).footprint,
        make(own, Heels::Goals).footprint
    );
    let drawn = include_str!("../../../../examples/specs/lqfn-clip.toml");
    assert_eq!(
        make(drawn, Heels::Equation).footprint,
        make(drawn, Heels::Goals).footprint
    );
}

#[test]
fn narrow_chips_take_their_toes_from_the_height() {
    // 0201: the whole, half and a quarter of its height beyond each end, and no side fillet.
    let s = spec("jedec = \"0201\"");
    let [a, b, c] = Density::ALL.map(|d| {
        let g = at(&s, d).footprint;
        let l = &g.lands[1];
        (l.bounds()[1][0] * 2.0, l.size[1])
    });
    assert!((a.0 - b.0 - 0.23).abs() < 0.011, "{a:?} {b:?}");
    assert!((b.0 - c.0 - 0.11).abs() < 0.021, "{b:?} {c:?}");
    assert!((a.1 - c.1).abs() < 1e-9);
}

#[test]
fn paste_covers_an_exposed_pad_unless_the_spec_divides_it() {
    let paste = |extra: &str| {
        let s = spec(&format!("jedec = \"QFN-16-3x3-0.5\"\n{extra}"));
        let g = at(&s, Density::B);
        assert_eq!(g.footprint.name, "QFN50P300X300X100-17T170N");
        let lands = &g.footprint.lands;
        lands[lands.len() - 1].paste.as_ref().map(Vec::len)
    };
    assert_eq!(paste(""), None);
    assert_eq!(paste("[pins.exposed]\npaste_grid = [2, 2]\n"), Some(4));
    assert_eq!(paste("[pins.exposed]\npaste_coverage = 0.6\n"), Some(1));
}

#[test]
fn drawn_lands_stay_as_drawn() {
    let s =
        spec("jedec = \"MS-012-AA\"\n[footprint.drawn]\nouter = 7.0\ninner = 3.8\nwidth = 0.61\n");
    for d in Density::ALL {
        let g = at(&s, d);
        let l = &g.footprint.lands[0];
        assert!((l.size[0] - 1.6).abs() < 1e-9 && (l.size[1] - 0.61).abs() < 1e-9);
        assert!((l.center[0] + 2.7).abs() < 1e-9);
        assert!(g.footprint.name.ends_with('N'), "{}", g.footprint.name);
        assert!(g.footprint.description.contains("as drawn"));
    }
    let drawing = spec(include_str!("../../../../examples/specs/lqfn-clip.toml"));
    assert_eq!(
        at(&drawing, Density::A).footprint,
        at(&drawing, Density::C).footprint
    );
}

#[test]
fn molded_parts_differ_by_lead() {
    let dims = "[dims]\nD = 4.3\nE = 2.6\nA = 2.0\nL = 5.0\nLp = 1.0\nb = 1.5\n";
    let make = |prefix: &str| {
        let s = spec(&format!(
            "family = {{ type = \"molded_flat\", prefix = \"{prefix}\" }}\n{dims}"
        ));
        at(&s, Density::B).footprint.lands[0].size
    };
    // Leads folded under take a larger outer fillet than flat ones, a quarter of the 2.0 mm
    // height (at least 0.50) against 0.20, and 0.15 at the inner edge.
    let (flat, folded) = (make("SODFL"), make("DIOM"));
    assert!((flat[0] - 1.2).abs() < 1e-6 && (folded[0] - 1.65).abs() < 1e-6);
    assert!((flat[1] - 1.5).abs() < 1e-6 && (folded[1] - 1.5).abs() < 1e-6);
}

#[test]
fn ball_lands_follow_the_ball_type() {
    let make = |extra: &str| {
        let s = spec(&format!("jedec = \"BGA-256-17x17-1.0\"\n{extra}"));
        Density::ALL.map(|d| at(&s, d).footprint.lands[0].size[0])
    };
    let soft = make("");
    let hard = make("[footprint.ipc]\nnon_collapsible_balls = true\n");
    for (s, h, k) in [
        (soft[0], hard[0], 1.15 / 0.85),
        (soft[1], hard[1], 1.10 / 0.80),
        (soft[2], hard[2], 1.05 / 0.75),
    ] {
        assert!((h / s - k).abs() < 0.03, "{s} {h}");
    }
}

#[test]
fn only_symmetric_leads_need_a_dot() {
    let dot = |text: &str| {
        at(&spec(text), Density::B)
            .model
            .solids
            .iter()
            .any(|s| s.name == "pin1_mark")
    };
    // FP-BODY-3.2: cans, stripes, bands and square pads do without, too.
    let shaped = [
        "CAPAE-8x10",
        "CAP-RADIAL-8x11.5",
        "TO-99-8",
        "TO-92",
        "DO-41",
        "TO-220-3-LYING",
    ];
    for id in ["SOT-223", "SOT-23", "SC-70"].iter().chain(&shaped) {
        assert!(!dot(&format!("jedec = \"{id}\"")), "{id}");
    }
    let square = ["DIP-8", "OSC-DIP-8", "SIP-8", "XTAL-3225-4", "MS-018-AA"];
    for id in ["SOT-23-5", "SOT-23-6", "MS-012-AA", "QFN-16-3x3-0.5"]
        .iter()
        .chain(&square)
    {
        assert!(dot(&format!("jedec = \"{id}\"")), "{id}");
    }
    let g = at(&spec("jedec = \"SOT-223\""), Density::B);
    assert_eq!(g.footprint.name, "SOT230P700X180-4N");
    // A part that does have one says so.
    assert!(dot("jedec = \"SOT-223\"\npin1 = { kind = \"dot\" }"));
}
