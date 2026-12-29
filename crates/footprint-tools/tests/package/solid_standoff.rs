//! Leads reach a body that stands high over the board (FP-BODY-2.3, 2.4 and 2.7).

use std::collections::BTreeMap;

use crate::common::{make, make_at};
use crate::outlines;
use footprint_tools::package::{Land, LandShape, Lead};
use footprint_tools::spec::MountingHole;
use footprint_tools::{Generated, Pick};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

/// Whether a point is in a hole that a ring or a free-form land lies around, where there is one.
fn own_hole(g: &Generated) -> Option<impl Fn(&[f64; 3]) -> bool> {
    let hole = g.footprint.holes.first()?;
    let ring = |l: &Land| match &l.shape {
        LandShape::Ring(_) => true,
        LandShape::Polygon(ring) => [0, 1].into_iter().all(|k| {
            let at = hole.at[k] - l.center[k];
            ring.iter().any(|p| p[k] < at) && ring.iter().any(|p| p[k] > at)
        }),
        _ => false,
    };
    g.footprint
        .lands
        .iter()
        .any(ring)
        .then_some(|v: &[f64; 3]| {
            let within =
                |h: &MountingHole| (v[0] - h.at[0]).hypot(v[1] - h.at[1]) < h.diameter / 2.0;
            g.footprint.holes.iter().any(within)
        })
}

/// Every lead stands on the board, or goes through its hole, and ends in the body, at its bottom or
/// higher. A lead can be of several pieces.
fn touches(what: &str, g: &Generated) {
    let bottom = g.package.body.z0;
    let mut leads: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
    for s in g.model.solids.iter().filter(|s| s.name.starts_with("pin_")) {
        let (lo, hi) = s.bounds();
        let ends = leads.entry(&s.name).or_insert([f64::MAX, f64::MIN]);
        *ends = [ends[0].min(lo[2]), ends[1].max(hi[2])];
        assert!(s.is_closed() && s.volume() > 0.0, "{what}: {}", s.name);
    }
    // The exposed pad of a leaded package is flush with its body, up to 0.095 mm above the board.
    let is_pad = |number: &str| {
        (g.package.leads())
            .filter(|(n, _)| *n == number)
            .any(|(_, l)| !matches!(l, Lead::GullWing { .. } | Lead::Flat { .. }))
    };
    for (name, [lo, hi]) in leads {
        let number = name.trim_start_matches("pin_");
        let through = (g.footprint.lands.iter()).any(|l| l.number == number && l.drill.is_some());
        assert!(
            if through {
                lo < -0.1
            } else if let Some(in_hole) = own_hole(g) {
                // A standoff has a peg in its hole, under a body that stands on the ring.
                let pegs = g.model.solids.iter().flat_map(|s| &s.vertices);
                let mut pegs = pegs.filter(|v| v[2] < -1e-9);
                lo < -0.1 && pegs.all(in_hole)
            } else if is_pad(number) {
                (-1e-9..0.0951).contains(&lo)
            } else {
                lo.abs() < 1e-9
            },
            "{what}: {name} from {lo}"
        );
        assert!(
            hi > bottom - 1e-9,
            "{what}: {name} up to {hi}, body from {bottom}"
        );
    }
}

#[test]
fn leads_of_every_outline_touch_the_body() {
    outlines::each_outline(|o| {
        for pick in PICKS {
            let text = format!("jedec = \"{}\"", o.id);
            touches(&format!("{} {pick:?}", o.id), &make_at(&text, pick));
        }
    });
}

fn folded(prefix: &str, a1: f64, c: &str, draft: f64) -> String {
    format!(
        "[family]\ntype = 'molded_flat'\nprefix = '{prefix}'\n[dims]\nL = 5.0\nLp = 1.2\nb = 1.4\nD = 4.3\nE = 2.6\nA = 2.3\nA1 = {a1}\n{c}\n[body]\ndraft = {draft}"
    )
}

#[test]
fn folded_leads_go_up_to_a_high_body() {
    for prefix in ["DIOM", "SODFL"] {
        for a1 in [0.0, 0.15, 0.2, 0.4, 1.0] {
            for c in ["", "c = 0.2", "c = 1.5"] {
                for draft in [0.0, 0.08, 0.5] {
                    let what = format!("{prefix} A1 {a1} {c} draft {draft}");
                    let g = make(&folded(prefix, a1, c, draft));
                    touches(&what, &g);
                    let pin = (g.model.solids.iter())
                        .find(|s| s.name == "pin_2")
                        .expect("a lead");
                    let (lo, hi) = pin.bounds();
                    assert!((hi[0] - 2.5).abs() < 1e-9 && lo[0] > 0.0, "{what}");
                    // What goes into the body is under its bottom face, not beside it.
                    let bottom = g.package.body.z0;
                    let side = (g.model.solids.iter())
                        .filter(|s| s.name == "body")
                        .flat_map(|s| &s.vertices)
                        .filter(|v| (v[2] - bottom).abs() < 1e-9)
                        .fold(0.0, |most: f64, v| most.max(v[0]));
                    // The leads of a `DIOM` go up beside the body instead.
                    if prefix == "SODFL" && pin.vertices.len() > 8 {
                        for v in pin.vertices.iter().filter(|v| v[2] > bottom) {
                            assert!(v[0] < side + 1e-9, "{what}: {v:?}");
                        }
                    }
                }
            }
        }
    }
    // A lead that is thick enough stays a plain bar.
    let g = make(&folded("SODFL", 0.1, "c = 0.2", 0.08));
    let pin = g
        .model
        .solids
        .iter()
        .find(|s| s.name == "pin_1")
        .expect("a lead");
    assert_eq!(pin.faces.len(), 6);
    assert!((pin.bounds().1[2] - 0.2).abs() < 1e-9);
}

#[test]
fn balls_and_terminals_reach_a_high_body() {
    for (a1, wide) in [
        (0.001, 0.401),
        (0.2, 0.401),
        (0.38, 0.401),
        (0.39, 0.411),
        (0.4, 0.422),
        (0.7, 0.401),
    ] {
        let g = make(&format!(
            "[family]\ntype = 'bga'\nrows = 2\ncols = 2\n[dims]\nA = 1.5\nA1 = {a1}\nb = 0.4\nD = 3\nE = 3\ne = 0.8"
        ));
        touches(&format!("ball of {a1}"), &g);
        let ball = g
            .model
            .solids
            .iter()
            .find(|s| s.name == "pin_A1")
            .expect("a ball");
        let (lo, hi) = ball.bounds();
        assert!((hi[2] - a1).abs() < 1e-6, "{a1}: {hi:?}");
        assert!(hi[0] - lo[0] < wide, "{a1}: {}", hi[0] - lo[0]);
    }
    let g = make(
        "[family]\ntype = 'no_lead_dual'\npins = 4\n[dims]\ne = 0.5\nb = 0.2\nL = 0.3\nE = 2.0\nD = 1.0\nA = 0.8\nA1 = 0.3\nA3 = 0.1",
    );
    touches("no lead", &g);
}
