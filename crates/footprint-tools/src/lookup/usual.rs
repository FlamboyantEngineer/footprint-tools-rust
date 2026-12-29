//! Usual dimensions of the families that came after those of [`super::assume`].

use super::Named;
use super::assume::lead_width;
use crate::dim::{Dim, Table};
use crate::family::usual_header;
use crate::spec::Family;

/// A value without the noise of its calculation.
fn neat(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn tol(v: f64, t: f64) -> Dim {
    Dim::new(neat(v - t), neat(v), neat(v + t))
}

/// Fills a table for one name.
struct Filler<'a> {
    n: &'a Named,
    t: &'a mut Table,
}

impl Filler<'_> {
    fn get(&self, s: &str) -> Option<f64> {
        self.t.get(s).map(Dim::nominal)
    }

    /// The row of a name with a tolerance.
    fn spread(&mut self, s: &str, by: f64) {
        if let Some(v) = self.n.get(s) {
            self.t.set(s, tol(v, by));
        }
    }

    fn put(&mut self, s: &str, d: Dim) {
        if self.t.get(s).is_none() {
            self.t.set(s, d);
        }
    }
}

/// Fills the rows that `family` needs and the table lacks.
pub(super) fn fill(n: &Named, family: &Family, t: &mut Table) {
    let mut f = Filler { n, t };
    match family {
        Family::Melf { .. } | Family::Can { .. } => two_pin(&mut f, family),
        Family::Dfn { pins, .. } => dfn(&mut f, *pins),
        Family::ChipArray { .. } | Family::CornerConcave { .. } => ceramic(&mut f, family),
        Family::ChipFeedthrough { .. } => feedthrough(&mut f),
        Family::SmallOutline { prefix, pins } => small_outline(&mut f, prefix, *pins),
        Family::ChipCarrier { prefix, .. } => carrier(&mut f, prefix),
        Family::Tab { pins, .. } => tab(&mut f, *pins),
        Family::Standoff { prefix } => standoff(&mut f, prefix),
        Family::GridArray { prefix, .. } => grid(&mut f, prefix),
        _ => through(&mut f, family),
    }
}

/// The names of standoffs have all but the peg and the height of a level bore.
fn standoff(f: &mut Filler, prefix: &str) {
    let across = f.get("D").unwrap_or(6.0);
    let screw = f.get("M").or(f.get("P")).unwrap_or(3.0);
    f.spread("D", 0.1);
    let high = f.get("A").unwrap_or(5.0);
    if prefix.ends_with("RA") {
        f.spread("E", 0.1);
        f.put("E", tol(7.0, 0.1));
        f.put("Q", tol(0.6 * high, 0.1));
        return;
    }
    if prefix == "STDE" {
        f.put("L1", tol(2.0 * screw, 0.1));
    }
    let long = f.get("L").unwrap_or(0.0);
    if long > 0.0 {
        // A stud, or a thread that ends in the body, has a pin to place it.
        let solid = prefix == "STDE" || f.get("L2").is_some() && long < 1.0;
        let peg = if solid {
            0.8
        } else {
            f64::midpoint(screw, across) - 0.3
        };
        f.put("D1", tol(peg, 0.05));
    }
}

fn two_pin(f: &mut Filler, family: &Family) {
    if matches!(family, Family::Melf { .. }) {
        let l = f.get("L").unwrap_or(3.5);
        f.spread("L", 0.1);
        f.spread("D", 0.05);
        f.put("t", tol((0.12 * l).clamp(0.2, 0.7), 0.1));
        return;
    }
    if family.prefix().is_some_and(|p| p.starts_with("IND")) {
        let (x, y) = (f.get("E").unwrap_or(7.0), f.get("D").unwrap_or(7.0));
        f.spread("E", 0.2);
        f.spread("D", 0.2);
        f.put("A", Dim::max_only(0.6 * x));
        f.put("L", tol(x, 0.2));
        f.put("Lp", tol(0.2 * x, 0.15));
        f.put("b", tol(0.4 * y, 0.15));
        return;
    }
    let crystal = family.prefix().is_some_and(|p| p.starts_with("XTAL"));
    // The base is a little wider than the can on it.
    let around = f.get("D1").map(|d| (d * 104.7).round() / 100.0);
    let base = f.get("E").or(around).unwrap_or(6.6);
    f.put("E", tol(base, 0.2));
    f.put("D", Dim::basic(base));
    f.spread("E", 0.2);
    let y = f.get("D").unwrap_or(base);
    f.t.set("D", tol(y, 0.2));
    let (span, gap) = if crystal {
        (base + 1.3, 0.38 * base)
    } else {
        (1.11 * base + 0.2, 0.29 * base)
    };
    f.put("L", tol(span, 0.3));
    f.put("Lp", tol((span - gap) / 2.0, 0.2));
    let lead = match base {
        _ if crystal => 0.6,
        b if b < 7.5 => 0.65,
        b if b < 9.5 => 0.9,
        _ => 1.1,
    };
    f.put("b", tol(lead, 0.1));
    f.put("A", Dim::max_only(if crystal { 4.3 } else { 0.9 * base }));
    if !crystal {
        f.put("D1", tol(0.955 * base, 0.3));
    }
}

fn dfn(f: &mut Filler, pins: usize) {
    let (x, y) = (f.get("E").unwrap_or(1.0), f.get("D").unwrap_or(0.6));
    f.spread("E", 0.05);
    f.spread("D", 0.05);
    f.put("A", Dim::max_only(0.5));
    let l = 0.25 * x;
    f.put("L", tol(l, 0.05));
    f.put("e", Dim::basic(((0.92 * x - l) * 100.0).round() / 100.0));
    match pins {
        2 => f.put("b", tol(0.8 * y, 0.05)),
        3 => {
            f.put("b", tol(0.28 * y, 0.05));
            f.put("e1", Dim::basic((0.58 * y * 100.0).round() / 100.0));
            f.put("b1", tol(0.8 * y, 0.05));
        }
        _ => {
            f.put("b", tol(0.33 * y, 0.05));
            f.put("e1", Dim::basic((0.55 * y * 100.0).round() / 100.0));
        }
    }
}

fn ceramic(f: &mut Filler, family: &Family) {
    let (x, y) = (f.get("E").unwrap_or(1.6), f.get("D").unwrap_or(3.2));
    f.spread("E", 0.15);
    f.spread("D", 0.15);
    f.put("A", Dim::max_only((0.35 * x).clamp(0.4, 1.8)));
    let width = match (family, f.get("e")) {
        (Family::ChipArray { .. }, Some(e)) => 0.55 * e,
        (Family::ChipArray { .. }, None) => 0.75 * y,
        _ => 0.32 * y,
    };
    let length = if matches!(family, Family::ChipArray { .. }) {
        (0.2 * x).clamp(0.2, 1.0)
    } else {
        0.3 * x
    };
    f.put("L", tol(length, 0.3 * length.min(0.5)));
    f.put("b", tol(width.min(2.5), (0.15 * width).min(0.15)));
}

/// The shares are those of the built-in outlines, 0402 to 2220.
fn feedthrough(f: &mut Filler) {
    let (l, w) = (f.get("L").unwrap_or(2.0), f.get("W").unwrap_or(1.25));
    let by = if l < 1.2 { 0.05 } else { 0.1 };
    f.spread("L", by);
    f.spread("W", by);
    f.put("t", tol((0.15 * l).min(0.4), by));
    f.put("b1", tol(0.3 * l, by));
    f.put("t1", tol((0.2 * w).min(0.3), by));
}

fn small_outline(f: &mut Filler, prefix: &str, pins: usize) {
    let e = f.get("e").unwrap_or(1.27);
    let span = f
        .get("E")
        .or_else(|| f.get("E1").map(|v| v + 1.0))
        .unwrap_or(8.5);
    f.put("E", tol(span, 0.15));
    f.spread("E", 0.15);
    let rows = (pins / 2).max(1) as f64;
    let lamp = prefix.starts_with("LED");
    let (body, more) = match prefix {
        _ if lamp => (span - 0.4, if pins == 2 { 0.8 * span } else { 1.4 }),
        p if p.ends_with('J') => (span - 0.9, 1.1),
        p if p.ends_with("FL") => (0.75 * span, 0.6),
        _ => (span - 0.6, 1.0),
    };
    f.put("E1", tol(body, 0.1));
    f.put("D", tol((rows - 1.0) * e + more, 0.1));
    f.spread("E1", 0.1);
    f.spread("D", 0.1);
    f.put(
        "b",
        if lamp {
            tol(if pins == 2 { 0.6 * span } else { 0.55 * e }, 0.1)
        } else {
            lead_width(e)
        },
    );
    let foot = match prefix.ends_with("FL") {
        true if lamp => 0.25 * span,
        true => 0.2,
        false => 0.8,
    };
    if !prefix.ends_with('J') && !prefix.starts_with("DIPB") {
        f.put("L", tol(foot, 0.1_f64.min(0.4 * foot)));
    }
    f.put(
        "A",
        Dim::max_only(match prefix.ends_with("FL") {
            true if lamp => 0.9,
            true => 0.6,
            false if lamp => 1.9,
            false => 3.6,
        }),
    );
}

fn carrier(f: &mut Filler, prefix: &str) {
    let e = f.get("e").unwrap_or(1.27);
    let coarse = e > 1.1;
    let leadless = prefix.starts_with("LCC");
    for (span, body) in [("E", "E1"), ("D", "D1")] {
        let v = f.get(span).or_else(|| f.get(body).map(|v| v + 0.97));
        let v = v.unwrap_or(12.45);
        f.spread(span, 0.15);
        f.put(span, tol(v, 0.15));
        if !leadless {
            let less = if prefix.starts_with("PLCC") {
                0.97
            } else {
                3.0
            };
            f.put(body, tol(v - less, 0.08));
            f.spread(body, 0.08);
        }
    }
    if leadless {
        f.put("L", tol(if coarse { 1.27 } else { 0.9 * e.max(0.6) }, 0.13));
        f.put("b", tol(0.5 * e, (0.06 * e).max(0.03)));
        f.put("A", Dim::max_only(2.2));
        return;
    }
    f.put(
        "b",
        if coarse {
            Dim::range(0.33, 0.53)
        } else {
            lead_width(e)
        },
    );
    if !prefix.starts_with("PLCC") {
        f.put("L", Dim::range(0.5, 0.9));
    }
    f.put("A", Dim::max_only(4.57));
}

fn tab(f: &mut Filler, pins: usize) {
    let span = f.get("E").unwrap_or(9.9);
    let e = f.get("e").unwrap_or(2.28);
    f.spread("E", 0.03 * span);
    let across = (0.66 * span).max((pins as f64 - 1.0) * e + 1.2);
    f.put("E", tol(span, 0.03 * span));
    f.put("E1", tol(0.61 * span, 0.12));
    f.put("D", tol(across, 0.15));
    f.put("L", tol(0.15 * span, 0.02 * span));
    f.put("b", tol(0.33 * e, 0.05 * e));
    f.put("E2", tol(0.55 * span, 0.15));
    f.put("D2", tol(0.78 * across, 0.15));
    f.put("L3", tol(0.1 * span, 0.02 * span));
    f.put("A", Dim::max_only(0.24 * span));
}

fn grid(f: &mut Filler, prefix: &str) {
    let x = f.get("eE").unwrap_or(1.0);
    let e = f.get("e").unwrap_or(x.min(f.get("eD").unwrap_or(1.0)));
    f.spread("E", 0.1);
    f.spread("D", 0.1);
    let (contact, stand, rest) = match prefix {
        p if p.starts_with("PGA") => (0.46, 1.27, 3.0),
        p if p.starts_with("LGA") => (0.6 * e, 0.05, 1.0),
        p if p.starts_with("BGA") => (0.6 * e, 0.45 * e, 1.0),
        _ => (0.5 * e, 2.2, 2.5),
    };
    f.spread("b", 0.05);
    f.put("b", tol(contact, 0.05));
    f.put("A1", tol(stand, 0.1 * stand));
    f.put("A", Dim::max_only(1.1 * stand + rest));
}

/// The through-hole families. Their names hold nearly all of the dimensions.
fn through(f: &mut Filler, family: &Family) {
    let usual = match family {
        Family::Header { prefix, .. } => {
            let e = f.get("e").unwrap_or(2.54);
            usual_header(prefix, [1, 1], [e, e], "b")
        }
        Family::TestPoint { .. } => 1.0,
        _ => 0.5,
    };
    let wire = f.get("b").unwrap_or(usual);
    f.spread("b", (0.08 * wire).max(0.02));
    f.put("b", tol(wire, (0.08 * wire).max(0.02)));
    for size in ["L", "D", "W", "T", "E1", "H", "E"] {
        // The leads and pitches of a name are basic; bodies vary by a few per cent.
        if let Some(v) = f.n.get(size) {
            f.t.set(size, tol(v, (0.03 * v).clamp(0.05, 0.4)));
        }
    }
    match family {
        Family::DualInLine { prefix, pins } => {
            let e = f.get("e").unwrap_or(2.54);
            f.put("e", Dim::basic(e));
            let row = f.get("eA").unwrap_or(if *pins > 22 { 15.24 } else { 7.62 });
            f.put("eA", Dim::basic(row));
            let wide = if prefix.starts_with("OSC") {
                row + 5.3
            } else if prefix.starts_with("DIPS") {
                row + 2.54
            } else {
                row - 1.27
            };
            f.put("E1", tol(wide, 0.25));
            let long = *pins as f64 / 2.0 * e + 1.0;
            f.put("D", tol(long, 0.3));
            f.put("A", Dim::max_only(5.08));
        }
        Family::SingleInLine { pins, .. } => {
            let e = f.get("e").unwrap_or(2.54);
            f.put("e", Dim::basic(e));
            f.put("D", tol(*pins as f64 * e, 0.3));
            f.put("E1", tol(2.8, 0.2));
            f.put("A", Dim::max_only(8.0));
        }
        Family::Flange { pins, .. } => {
            let e = f.get("e").unwrap_or(2.54);
            f.put("e", Dim::basic(e));
            f.put("D", tol((*pins as f64 * e + 2.6).max(10.0), 0.3));
            f.put("A", tol(4.5, 0.2));
            f.put("H", tol(15.5, 0.4));
        }
        Family::RoundCan { .. } => {
            let d = f.get("D").unwrap_or(9.1);
            f.put("D", tol(d, 0.2));
            f.put("e", Dim::basic(0.55 * d));
            f.put("A", Dim::max_only(0.7 * d));
        }
        Family::Header { prefix, rows, pins } => {
            let e = f.get("e").unwrap_or(2.54);
            f.put("e", Dim::basic(e));
            let across = f.get("e1").unwrap_or(e);
            for row in family.rows().iter().filter(|r| r.symbol != "e1") {
                let v = usual_header(prefix, [*rows, *pins], [e, across], row.symbol);
                f.put(
                    row.symbol,
                    if row.symbol == "A" {
                        Dim::max_only(neat(v))
                    } else {
                        Dim::basic(neat(v))
                    },
                );
            }
        }
        Family::Radial { .. } => {
            f.put("e", Dim::basic(5.0));
            let wide = f.get("D").or(f.get("L")).unwrap_or(5.0);
            if f.get("D").is_none() {
                f.put("L", tol(wide, 0.2));
                f.put("W", tol(0.5 * wide, 0.2));
            }
            f.put("A", Dim::max_only(1.4 * wide));
        }
        Family::Axial { prefix, .. } if !prefix.starts_with("JUMP") => {
            f.put("L", tol(6.3, 0.3));
            if f.get("W").is_none() {
                f.put("D", tol(2.5, 0.2));
            }
        }
        Family::Axial { .. } => f.put("e", Dim::basic(5.08)),
        Family::TestPoint { .. } => {
            f.put("D", tol(2.5, 0.1));
            f.put("A", Dim::max_only(5.8));
        }
        _ => {}
    }
}
