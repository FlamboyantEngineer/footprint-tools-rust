//! Where the footprint's drawings go when the lands or the pen leave them little room.

use std::collections::BTreeMap;

use footprint_tools::footprint::{Draw, Footprint, Layer};
use footprint_tools::spec::Silkscreen;
use footprint_tools::{Pick, Settings, Spec, codes, explicit, generate, jedec};

use super::common::{make, try_make_with};

/// The lines on the silkscreen.
fn lines(fp: &Footprint) -> Vec<[[f64; 2]; 2]> {
    let lines = fp.draws.iter().filter_map(|d| match d {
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

/// FP-CONV-2.2, FP-ART-1.4: the middle of a body beside its row of pins moves with the pick, and the mark of pin 1
/// does not, on the board and on the part.
#[test]
fn every_outline_has_one_footprint_for_all_picks() {
    // The lands of a block at a right angle are tested with the standoffs.
    let all = jedec::outlines().iter();
    for outline in all.filter(|o| !o.id.contains("RIGHT-ANGLE")) {
        let spec = Spec {
            jedec: Some(outline.id.clone()),
            ..Spec::default()
        };
        let made = Pick::ALL.map(|p| generate(&spec, p, &BTreeMap::new()).expect(&outline.id));
        for g in &made {
            assert_eq!(
                g.footprint, made[1].footprint,
                "{} {:?}",
                outline.id, g.pick
            );
        }
        // The side of the part that its dot is on.
        let side = made.each_ref().map(|g| {
            let mark = g.model.solids.iter().find(|s| s.name == "pin1_mark")?;
            let (lo, hi) = mark.bounds();
            Some([0, 1].map(|k| (f64::midpoint(lo[k], hi[k]) - g.package.body.at[k]) > -1e-9))
        });
        assert_eq!([side[0], side[2]], [side[1]; 2], "{}", outline.id);
    }
}

/// FP-VAL-1.1, FP-ART-1.2: an outline that its own pen covers is left out.
#[test]
fn a_pen_wider_than_the_body_draws_no_outline() {
    // Each outline that is no rectangle, and some that are.
    let shaped = jedec::outlines().iter().filter(|o| {
        ["INDUCTOR-", "TO-92", "TO-3", "SOD-80", "SOT-23", "SIP-4"]
            .iter()
            .any(|id| o.id.starts_with(id))
    });
    let ids: Vec<&str> = shaped.map(|o| o.id.as_str()).collect();
    assert!(ids.len() > 10);
    for silk_width in [1.0, 5.0, 6.0, 1000.0] {
        for silkscreen in [Silkscreen::Edge, Silkscreen::Under, Silkscreen::Outer] {
            let wide = Settings {
                silk_width: Some(silk_width),
                silkscreen,
                ..Settings::default()
            };
            let usual = Settings {
                silkscreen,
                ..Settings::default()
            };
            for id in &ids {
                let text = format!("jedec = '{id}'");
                try_make_with(&text, &wide).expect(id);
                let text = format!("{text}\nfootprint.silk_width = {silk_width:?}");
                try_make_with(&text, &usual).expect(id);
            }
        }
    }
    let thick = make("jedec = 'TO-92'\nfootprint.silk_width = 5.0").footprint;
    assert_eq!(lines(&thick), [[[0.0; 2]; 2]; 0]);
}

const CAN: &str = "family = { type = 'radial', pins = 2, prefix = 'CAPPRD' }\n\
                   dims = { A = 11, D = 8, b = 0.6, e = 3.5 }\n";

/// FP-ART-1.15: the plus sign keeps the clearance from every land.
#[test]
fn the_plus_sign_makes_way_for_a_land() {
    let extra = |pads: &[([f64; 2], [f64; 2])]| {
        let pads = pads.iter().enumerate().map(|(i, (at, size))| {
            format!(
                "[[pins.extra]]\nnumber = '{}'\nat = {at:?}\nsize = {size:?}\n",
                i + 3
            )
        });
        format!("{CAN}{}", pads.collect::<String>())
    };
    let sign = |fp: &Footprint| -> Vec<[[f64; 2]; 2]> {
        let long = |[a, b]: &[[f64; 2]; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let lines = lines(fp).into_iter();
        lines.filter(|l| (long(l) - 1.0).abs() < 1e-9).collect()
    };
    let free = make(CAN);
    assert_eq!(sign(&free.footprint).len(), 2);
    let moved = make(&extra(&[([-3.4, 3.4], [2.0, 2.0])]));
    assert_eq!(moved.notes, []);
    let drawn = sign(&moved.footprint);
    assert_eq!(drawn.len(), 2);
    for [a, b] in drawn {
        // Still on the side of the first lead, and clear of all lands.
        assert!(f64::midpoint(a[0], b[0]) < 0.0);
        for land in &moved.footprint.lands {
            let [lo, hi] = land.bounds();
            let apart = [0, 1].map(|k| (lo[k] - a[k].max(b[k])).max(a[k].min(b[k]) - hi[k]));
            assert!(apart[0].max(apart[1]) >= 0.2 + 0.06 - 1e-6, "{apart:?}");
        }
    }
    // Lands all around that side leave no place.
    let around = [
        ([-5.5, 0.0], [5.0, 14.0]),
        ([0.0, 5.5], [5.0, 2.5]),
        ([0.0, -5.5], [5.0, 2.5]),
    ];
    let full = make(&extra(&around));
    assert_eq!(sign(&full.footprint), [[[0.0; 2]; 2]; 0]);
    assert!(
        full.notes
            .iter()
            .any(|n| n.code == codes::POLARITY_LEFT_OUT)
    );
}

/// FP-ART-1.6: a side of the courtyard is rounded away from the part, wherever the origin is.
#[test]
fn a_courtyard_is_rounded_outward_on_either_side_of_the_origin() {
    for sign in [1.0, -1.0] {
        let text = format!(
            "family = {{ type = 'custom' }}\ndims = {{ A = 1, E = 2.003, D = 2.003 }}\nbody.at = [{0}, {0}]\n\
             [[pins.extra]]\nnumber = '1'\nat = [{1}, {0}]\nsize = [0.4, 0.4]\n\
             [[pins.extra]]\nnumber = '2'\nat = [{2}, {0}]\nsize = [0.4, 0.4]\n",
            5.0 * sign,
            4.5 * sign,
            5.5 * sign
        );
        let made = make(&text);
        let excess = made.package.courtyard_excess;
        let half = 2.003 / 2.0 + excess;
        let [lo, hi] = made.footprint.courtyard;
        for k in 0..2 {
            let (low, high) = (5.0 * sign - half, 5.0 * sign + half);
            assert!(lo[k] <= low + 1e-9 && lo[k] > low - 0.01 - 1e-9, "{lo:?}");
            assert!(hi[k] >= high - 1e-9 && hi[k] < high + 0.01 + 1e-9, "{hi:?}");
        }
    }
}

/// FP-EXP-5.4
#[test]
fn a_recommendation_refuses_paste_beyond_the_land() {
    let of = |margin: &str| {
        let made = make(&format!(
            "jedec = '0603'\nfootprint.paste_margin = {margin}"
        ));
        explicit::from_generated(&made)
    };
    let e = of("0.05").expect_err("larger than the land");
    assert!(e.to_string().contains("paste"), "{e}");
    of("-0.05").expect("an inset");
    of("0.0").expect("as the land");
}
