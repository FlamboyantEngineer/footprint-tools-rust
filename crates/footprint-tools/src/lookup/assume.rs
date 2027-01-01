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

/// How far the leads on both sides of a body reach, tip to tip, when no outline says it: the long
/// leads of a wide body add more than those of a narrow one.
fn reach(body: f64, pitch: f64) -> f64 {
    match body {
        b if b < 2.7 => b + (0.5 * b).max(0.85),
        b if b > 4.5 && pitch >= 0.6 => b + (0.5 * b).min(2.8),
        b => b + 2.0,
    }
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
pub(super) fn neat(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Fills a table for one name.
pub(super) struct Filler<'a> {
    pub n: &'a Named,
    pub t: &'a mut Table,
    /// Makes a row of a nominal value and its tolerance.
    pub tol: fn(f64, f64) -> Dim,
}

impl Filler<'_> {
    pub fn get(&self, s: &str) -> Option<f64> {
        self.t.get(s).map(Dim::nominal)
    }

    /// The row of a name with a tolerance.
    pub fn spread(&mut self, s: &str, by: f64) {
        if let Some(v) = self.n.get(s) {
            self.t.set(s, (self.tol)(v, by));
        }
    }

    pub fn put(&mut self, s: &str, d: Dim) {
        if self.t.get(s).is_none() {
            self.t.set(s, d);
        }
    }
}

/// Fills the rows a family needs and `t` lacks, and gives tolerances to the nominal sizes a name
/// has.
pub(super) fn fill(n: &Named, t: &mut Table) {
    let mut f = Filler { n, t, tol };
    match &n.family {
        Family::Chip { .. } => {
            let (l, w) = (f.get("L").unwrap_or(1.0), f.get("W").unwrap_or(0.5));
            f.spread("L", neat((0.08 * l).clamp(0.02, 0.2)));
            f.spread("W", neat((0.12 * w).clamp(0.02, 0.2)));
            f.put("T", chip_height(w));
            f.put("t", tol(neat(0.2 * l), neat((0.08 * l).min(0.2))));
        }
        Family::MoldedFlat { prefix } => {
            let (l, w) = (f.get("L").unwrap_or(3.0), f.get("E").unwrap_or(1.5));
            let flat = prefix.starts_with("SO");
            f.spread("L", 0.2);
            f.spread("E", 0.2);
            // Flat leads stick out; folded ones end at the body.
            f.put("D", tol(neat(if flat { 0.75 * l } else { l - 0.1 }), 0.15));
            f.put("Lp", tol(neat((0.2 * l).clamp(0.3, 1.3)), 0.15));
            f.put("b", tol(neat(0.65 * w), 0.1));
            f.put("A", Dim::max_only(neat(0.7 * w)));
        }
        Family::GullWingDual { pins } => {
            let pitch = f.get("e").unwrap_or(1.27);
            let span = f
                .get("E")
                .or_else(|| f.get("E1").map(|v| reach(v, pitch)))
                .unwrap_or(6.0);
            f.spread("E", 0.2);
            f.spread("E1", 0.1);
            f.spread("D", 0.1);
            f.put("E", tol(neat(span), 0.2));
            f.put("E1", tol(neat(span - (0.33 * span).clamp(0.85, 2.8)), 0.1));
            let rows = (pins / 2).max(1) as f64 - 1.0;
            f.put("D", tol(neat(rows * pitch + 1.05), 0.1));
            f.put("b", lead_width(pitch));
            let foot = if span < 3.5 {
                Dim::range(0.3, 0.6)
            } else if pitch >= 1.2 {
                Dim::range(0.4, 1.27)
            } else {
                Dim::range(0.45, 0.75)
            };
            f.put("L", foot);
            f.put("A", Dim::max_only(if pitch >= 1.2 { 1.75 } else { 1.2 }));
        }
        Family::GullWingQuad { .. } => {
            let pitch = f.get("e").unwrap_or(0.5);
            for (span, body) in [("E", "E1"), ("D", "D1")] {
                let v = f
                    .get(span)
                    .or_else(|| f.get(body).map(|v| v + 2.0))
                    .unwrap_or(9.0);
                f.put(span, Dim::basic(neat(v)));
                f.put(body, Dim::basic(neat((v - 2.0).max(0.5 * v))));
                f.spread(span, 0.2);
                f.spread(body, 0.1);
            }
            f.put("b", lead_width(pitch));
            f.put("L", Dim::range(0.45, 0.75));
            f.put("A", Dim::max_only(1.6));
        }
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => {
            let pitch = f.get("e").unwrap_or(0.5);
            f.spread("E", 0.1);
            f.spread("D", 0.1);
            f.put("b", terminal_width(pitch));
            f.put("L", Dim::new(0.30, 0.40, 0.50));
            f.put("A", Dim::max_only(1.0));
            f.put("A3", Dim::basic(0.2));
            if n.set_in {
                f.put("L1", Dim::basic(0.05));
            }
            if n.exposed {
                let quad = matches!(n.family, Family::NoLeadQuad { .. });
                let within = |v: f64| neat((v - 1.55).max(0.3 * v));
                let e = f.get("E").unwrap_or(5.0);
                let d = f.get("D").unwrap_or(5.0);
                f.put("E2", tol(within(e), 0.1));
                f.put("D2", tol(if quad { within(d) } else { neat(0.8 * d) }, 0.1));
            }
        }
        Family::Bga { .. } => {
            let across = f.get("eE").unwrap_or(1.0).min(f.get("eD").unwrap_or(1.0));
            let pitch = f.get("e").unwrap_or(across);
            let b = f.get("b").unwrap_or(ball(pitch));
            f.spread("b", neat(0.15 * b));
            f.spread("E", 0.1);
            f.spread("D", 0.1);
            f.put("b", tol(neat(b), neat(0.15 * b)));
            f.put("A1", tol(neat(0.75 * b), neat(0.12 * b)));
            f.put("A", Dim::max_only(neat(0.75 * b + 1.0)));
        }
        Family::Custom { .. } => {}
        other => super::usual::fill(n, other, f.t),
    }
    if n.exposed {
        f.spread("D2", 0.1);
        f.spread("E2", 0.1);
    }
}
