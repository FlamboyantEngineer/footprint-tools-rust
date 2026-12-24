//! Usual dimensions for what a name leaves out. They stand in until the datasheet's are known.

use super::Named;
use crate::dim::{Dim, Table};
use crate::spec::Family;

fn tol(v: f64, t: f64) -> Dim {
    Dim::new(v - t, v, v + t)
}

/// The height of a ceramic chip of this width: as high as wide, up to 1.6 mm.
pub(super) fn chip_height(width: f64) -> Dim {
    let h = width.min(1.6);
    tol(h, (0.1 * h).max(0.03))
}

/// The width of a gull-wing lead at a pitch.
pub(super) fn lead_width(pitch: f64) -> Dim {
    match pitch {
        p if p >= 1.2 => Dim::range(0.31, 0.51),
        p if p >= 0.95 => Dim::range(0.30, 0.50),
        p if p >= 0.75 => Dim::range(0.30, 0.45),
        p if p >= 0.6 => Dim::range(0.22, 0.38),
        p if p >= 0.45 => Dim::range(0.17, 0.27),
        p => tol(0.45 * p, 0.12 * p),
    }
}

/// The width of a terminal under a no-lead package at a pitch.
fn terminal_width(pitch: f64) -> Dim {
    match pitch {
        p if p >= 1.2 => tol(0.40, 0.08),
        p if p >= 0.75 => tol(0.33, 0.05),
        p if p >= 0.6 => tol(0.30, 0.05),
        p if p >= 0.45 => Dim::new(0.18, 0.25, 0.30),
        p => tol(0.5 * p, 0.12 * p),
    }
}

/// The ball at a pitch.
fn ball(pitch: f64) -> f64 {
    match pitch {
        p if p >= 1.2 => 0.75,
        p if p >= 0.95 => 0.60,
        p if p >= 0.75 => 0.45,
        p if p >= 0.6 => 0.35,
        p if p >= 0.45 => 0.30,
        p => 0.6 * p,
    }
}

/// A value without the noise of its calculation.
fn neat(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Fills the rows a family needs and `t` lacks, and gives tolerances to the nominal sizes a name
/// has.
pub(super) fn fill(n: &Named, t: &mut Table) {
    let get = |t: &Table, s: &str| t.get(s).map(Dim::nominal);
    let toleranced = |t: &mut Table, s: &str, by: f64| {
        if let Some(v) = n.get(s) {
            t.set(s, tol(v, by));
        }
    };
    let put = |t: &mut Table, s: &str, d: Dim| {
        if t.get(s).is_none() {
            t.set(s, d);
        }
    };
    match &n.family {
        Family::Chip { .. } => {
            let (l, w) = (get(t, "L").unwrap_or(1.0), get(t, "W").unwrap_or(0.5));
            toleranced(t, "L", neat((0.08 * l).clamp(0.02, 0.2)));
            toleranced(t, "W", neat((0.12 * w).clamp(0.02, 0.2)));
            put(t, "T", chip_height(w));
            put(t, "t", tol(neat(0.2 * l), neat((0.08 * l).min(0.2))));
        }
        Family::MoldedFlat { prefix } => {
            let (l, w) = (get(t, "L").unwrap_or(3.0), get(t, "E").unwrap_or(1.5));
            let flat = prefix.starts_with("SO");
            toleranced(t, "L", 0.2);
            toleranced(t, "E", 0.2);
            // Flat leads stick out; folded ones end at the body.
            put(
                t,
                "D",
                tol(neat(if flat { 0.75 * l } else { l - 0.1 }), 0.15),
            );
            put(t, "Lp", tol(neat((0.2 * l).clamp(0.3, 1.3)), 0.15));
            put(t, "b", tol(neat(0.65 * w), 0.1));
            put(t, "A", Dim::max_only(neat(0.7 * w)));
        }
        Family::GullWingDual { pins } => {
            let pitch = get(t, "e").unwrap_or(1.27);
            let span = get(t, "E")
                .or_else(|| get(t, "E1").map(|v| v + 2.0))
                .unwrap_or(6.0);
            toleranced(t, "E", 0.2);
            toleranced(t, "E1", 0.1);
            toleranced(t, "D", 0.1);
            put(t, "E", tol(neat(span), 0.2));
            put(
                t,
                "E1",
                tol(neat(span - (0.33 * span).clamp(0.85, 2.8)), 0.1),
            );
            let rows = (pins / 2).max(1) as f64 - 1.0;
            put(t, "D", tol(neat(rows * pitch + 1.05), 0.1));
            put(t, "b", lead_width(pitch));
            let foot = if span < 3.5 {
                Dim::range(0.3, 0.6)
            } else if pitch >= 1.2 {
                Dim::range(0.4, 1.27)
            } else {
                Dim::range(0.45, 0.75)
            };
            put(t, "L", foot);
            put(t, "A", Dim::max_only(if pitch >= 1.2 { 1.75 } else { 1.2 }));
        }
        Family::GullWingQuad { .. } => {
            let pitch = get(t, "e").unwrap_or(0.5);
            for (span, body) in [("E", "E1"), ("D", "D1")] {
                let v = get(t, span)
                    .or_else(|| get(t, body).map(|v| v + 2.0))
                    .unwrap_or(9.0);
                put(t, span, Dim::basic(neat(v)));
                put(t, body, Dim::basic(neat((v - 2.0).max(0.5 * v))));
                toleranced(t, span, 0.2);
                toleranced(t, body, 0.1);
            }
            put(t, "b", lead_width(pitch));
            put(t, "L", Dim::range(0.45, 0.75));
            put(t, "A", Dim::max_only(1.6));
        }
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => {
            let pitch = get(t, "e").unwrap_or(0.5);
            toleranced(t, "E", 0.1);
            toleranced(t, "D", 0.1);
            put(t, "b", terminal_width(pitch));
            put(t, "L", Dim::new(0.30, 0.40, 0.50));
            put(t, "A", Dim::max_only(1.0));
            put(t, "A3", Dim::basic(0.2));
            if n.set_in {
                put(t, "L1", Dim::basic(0.05));
            }
            if n.exposed {
                let quad = matches!(n.family, Family::NoLeadQuad { .. });
                let within = |v: f64| neat((v - 1.55).max(0.3 * v));
                let e = get(t, "E").unwrap_or(5.0);
                let d = get(t, "D").unwrap_or(5.0);
                put(t, "E2", tol(within(e), 0.1));
                put(
                    t,
                    "D2",
                    tol(if quad { within(d) } else { neat(0.8 * d) }, 0.1),
                );
            }
        }
        Family::Bga { .. } => {
            let across = get(t, "eE").unwrap_or(1.0).min(get(t, "eD").unwrap_or(1.0));
            let pitch = get(t, "e").unwrap_or(across);
            let b = get(t, "b").unwrap_or(ball(pitch));
            toleranced(t, "b", neat(0.15 * b));
            toleranced(t, "E", 0.1);
            toleranced(t, "D", 0.1);
            put(t, "b", tol(neat(b), neat(0.15 * b)));
            put(t, "A1", tol(neat(0.75 * b), neat(0.12 * b)));
            put(t, "A", Dim::max_only(neat(0.75 * b + 1.0)));
        }
        Family::Custom { .. } => {}
        other => super::usual::fill(n, other, t),
    }
    if n.exposed {
        toleranced(t, "D2", 0.1);
        toleranced(t, "E2", 0.1);
    }
}
