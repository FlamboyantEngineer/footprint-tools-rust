//! Axial and radial parts as they are drawn: how many sides, smooth bends, bands, feet and what the
//! silkscreen shows of their polarity (specs FP-FAM-8, FP-BODY-1, FP-ART-1).

use std::collections::BTreeMap;

use footprint_tools::footprint::{Draw, Layer};
use footprint_tools::solid::Solid;
use footprint_tools::spec::{Settings, SilkPolarity, Silkscreen};
use footprint_tools::{Generated, Pick, Spec, generate_with};

fn make_with(text: &str, settings: &Settings) -> Generated {
    let spec = Spec::from_toml(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), settings);
    made.unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn make(text: &str) -> Generated {
    make_with(text, &Settings::default())
}

fn solid<'a>(g: &'a Generated, name: &str) -> &'a Solid {
    let found = g.model.solids.iter().find(|s| s.name == name);
    found.unwrap_or_else(|| panic!("no {name}"))
}

/// How many corners the largest flat end of a round solid has.
fn sides(s: &Solid) -> usize {
    s.faces.iter().map(Vec::len).max().unwrap_or(0)
}

/// The silkscreen lines: both ends and the width.
fn silk(g: &Generated) -> Vec<([f64; 2], [f64; 2], f64)> {
    (g.footprint.draws.iter())
        .filter_map(|d| match d {
            Draw::Line {
                layer: Layer::Silk,
                a,
                b,
                width,
            } => Some((*a, *b, *width)),
            _ => None,
        })
        .collect()
}

fn has_dot(g: &Generated) -> bool {
    let dot = |d: &Draw| {
        matches!(
            d,
            Draw::Circle {
                layer: Layer::Silk,
                filled: true,
                ..
            }
        )
    };
    g.footprint.draws.iter().any(dot)
}

const INDUCTOR: &str = "family = { type = 'axial', prefix = 'INDAD' }\n\
                        dims = { b = 0.6, L = 9, D = 3.5 }\n";

/// FP-FAM-8.1 and 8.2: 12 sides for the leads and for axial bodies, 24 for radial ones.
#[test]
fn round_parts_have_their_count_of_sides() {
    for (id, body) in [("DIN0207", 12), ("DO-41", 12), ("CAP-RADIAL-10x12.5", 24)] {
        let g = make(&format!("jedec = '{id}'"));
        assert_eq!(sides(solid(&g, "pin_1")), 12, "{id}");
        assert_eq!(sides(solid(&g, "body")), body, "{id}");
    }
}

/// FP-BODY-2.2: every face of a bent lead but its two ends belongs to a round surface.
#[test]
fn bent_leads_are_smooth() {
    for id in ["DIN0207", "DO-201AD", "DO-35", "P600"] {
        let g = make(&format!("jedec = '{id}'"));
        for pin in ["pin_1", "pin_2"] {
            let s = solid(&g, pin);
            let flat = (0..s.faces.len()).filter(|i| s.face_curve(*i).is_none());
            assert_eq!(flat.count(), 2, "{id} {pin}");
        }
    }
}

/// FP-BODY-1.1: a band is a ring around the body, without ends.
#[test]
fn bands_are_rings() {
    let of = |text: &str, names: &[&str]| {
        let g = make(text);
        for name in names {
            let band = solid(&g, name);
            assert!(band.sheet, "{text}: {name}");
            assert_eq!(band.faces.len(), 12, "{text}: {name}");
            let round = (0..12).all(|i| band.face_curve(i).is_some());
            assert!(round, "{text}: {name}");
        }
    };
    of(
        "jedec = 'DIN0207'\nvalues = { resistance = '10k' }",
        &["band_1", "band_5"],
    );
    of("jedec = 'DO-41'", &["polarity_band"]);
    of("jedec = 'DO-35'", &["polarity_band"]);
}

/// FP-BODY-6.2: an inductor has bands only where the spec lists them.
#[test]
fn an_inductor_can_have_bands() {
    let count = |g: &Generated| {
        let bands = g
            .model
            .solids
            .iter()
            .filter(|s| s.name.starts_with("band_"));
        bands.count()
    };
    assert_eq!(count(&make(INDUCTOR)), 0);
    let text = format!("{INDUCTOR}body.bands = ['yellow', 'violet', 'black', 'silver']");
    assert_eq!(count(&make(&text)), 4);
}

/// FP-ART-1.14: the silkscreen of a diode is filled where its band is.
#[test]
fn a_diode_has_its_band_on_the_silkscreen() {
    for id in ["DO-41", "DO-35", "DO-201AD"] {
        let g = make(&format!("jedec = '{id}'"));
        assert!(!has_dot(&g), "{id}");
        let lines = silk(&g);
        let straight = |(a, b, _): &([f64; 2], [f64; 2], f64)| {
            (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9
        };
        assert!(lines.iter().all(straight), "{id}: an angled corner");
        let [from, to] = g.largest.cathode.expect("a band");
        let inside = |x: f64| x > from && x < to;
        let across = lines
            .iter()
            .filter(|(a, b, _)| inside(a[0]) && inside(b[0]));
        let mut at: Vec<f64> = Vec::new();
        for (a, b, w) in across {
            assert!((a[1] - b[1]).abs() > g.largest.y - 2.0 * w, "{id}");
            at.push(a[0]);
        }
        at.sort_by(f64::total_cmp);
        // Side by side without gaps, from one end of the band to the other.
        assert!(at.windows(2).all(|w| w[1] - w[0] < 0.12), "{id}: {at:?}");
        let ends = [at[0] - 0.06 - from, to - 0.06 - at[at.len() - 1]];
        assert!(ends.iter().all(|d| d.abs() < 1e-6), "{id}: {ends:?}");
        let drawn = g.model.solids.iter().find(|s| s.name == "polarity_band");
        let (lo, hi) = drawn.expect("a band").bounds();
        assert!((hi[0] - lo[0] - (to - from)).abs() < 0.2, "{id}");
    }
}

/// FP-ART-1.15: a plus sign clear of the can and the pads, or the negative half filled.
#[test]
fn a_radial_capacitor_shows_its_polarity() {
    for id in ["CAP-RADIAL-4x7", "CAP-RADIAL-10x12.5", "CAP-RADIAL-22x40"] {
        let text = format!("jedec = '{id}'");
        for silkscreen in [Silkscreen::Edge, Silkscreen::Under, Silkscreen::Outer] {
            let settings = Settings {
                silkscreen,
                ..Settings::default()
            };
            let g = make_with(&text, &settings);
            assert!(!has_dot(&g), "{id}");
            let arms: Vec<_> = (silk(&g).into_iter())
                .filter(|(a, b, _)| {
                    let [u, v] = [b[0] - a[0], b[1] - a[1]];
                    (u.hypot(v) - 1.0).abs() < 1e-9 && (u.abs() < 1e-9 || v.abs() < 1e-9)
                })
                .collect();
            assert_eq!(arms.len(), 2, "{id} {silkscreen:?}");
            for (a, b, w) in &arms {
                for p in [a, b] {
                    let far = p[0].hypot(p[1]) - w / 2.0;
                    assert!(far > g.largest.x / 2.0 + 0.1, "{id} {silkscreen:?}");
                    assert!(p[0] < 0.0, "{id}: beside the positive lead");
                }
            }
        }
        let half = Settings {
            silk_polarity: SilkPolarity::Half,
            ..Settings::default()
        };
        let g = make_with(&text, &half);
        let r = g.largest.x / 2.0;
        let filled: f64 = (silk(&g).iter())
            .filter(|(a, b, _)| (a[0] - b[0]).abs() < 1e-9 && a[0] > 0.0)
            .filter(|(a, b, _)| a[0].hypot(a[1]).max(b[0].hypot(b[1])) < r)
            .map(|(a, b, w)| (a[1] - b[1]).abs() * 0.8 * w)
            .sum();
        // Half the circle but for the negative pad.
        let whole = std::f64::consts::PI * r * r / 2.0;
        assert!(
            filled > 0.35 * whole && filled < whole,
            "{id}: {filled} of {whole}"
        );
    }
}

/// FP-FAM-8.2: the leads of a film capacitor reach its case, on feet or flat on the board.
#[test]
fn a_film_capacitor_can_do_without_feet() {
    let text = "jedec = 'CAP-FILM-18x5x11'\n";
    for (more, feet) in [("", true), ("body.feet = false", false)] {
        let g = make(&format!("{text}{more}"));
        let has = g.model.solids.iter().any(|s| s.name.starts_with("foot_"));
        assert_eq!(has, feet);
        let under = solid(&g, "body").bounds().0[2];
        assert_eq!(under > 0.1, feet, "{under}");
        assert!(solid(&g, "pin_1").bounds().1[2] > under, "a gap");
    }
    let other = Spec::from_toml("jedec = 'CAP-RADIAL-10x12.5'\nbody.feet = false")
        .and_then(|s| generate_with(&s, Pick::Nom, &BTreeMap::new(), &Settings::default()));
    let e = other.expect_err("only for a box").to_string();
    assert!(e.contains("body.feet"), "{e}");
}
