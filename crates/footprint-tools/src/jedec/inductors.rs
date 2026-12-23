//! Outlines of power inductors on the board: molded ones, and wound ones with a shield.

use super::{Outline, outline, tol};
use crate::spec::{Family, Form};

const COMMON: &str = "Common use (typical)";

/// A size: its name; the body along the terminals and across them, and the height; the span over
/// the terminals, their length on the board and their width.
type Size = (&'static str, [f64; 3], [f64; 3]);

pub(super) fn all() -> Vec<Outline> {
    let mut out = molded();
    out.extend(shielded());
    out
}

fn molded() -> Vec<Outline> {
    let sizes: [Size; 6] = [
        ("0420", [4.06, 4.06, 2.0], [4.45, 0.80, 1.90]),
        ("0530", [5.18, 5.18, 3.0], [5.49, 1.10, 2.40]),
        ("0630", [6.47, 6.47, 3.0], [6.86, 1.27, 3.18]),
        ("1040", [10.16, 10.16, 4.0], [10.80, 2.13, 3.00]),
        ("1250", [12.5, 12.5, 5.0], [13.50, 2.30, 4.70]),
        ("1770", [16.6, 17.15, 7.0], [17.15, 2.50, 9.00]),
    ];
    (sizes.into_iter())
        .map(|(size, [x, y, high], [l, foot, b])| {
            outline(
                format!("INDUCTOR-MOLDED-{size}"),
                COMMON,
                format!("Molded power inductor, {x} x {y} mm, {high} mm high"),
                Family::MoldedFlat {
                    prefix: "INDM".into(),
                },
                vec![
                    ("D", tol(x, 0.25)),
                    ("E", tol(y, 0.25)),
                    ("A", tol(high - 0.1, 0.10)),
                    ("A1", tol(0.05, 0.05)),
                    ("L", tol(l, 0.30)),
                    ("Lp", tol(foot, 0.30)),
                    ("b", tol(b, 0.20)),
                    ("c", tol(0.15, 0.05)),
                ],
            )
            .typical(&["*"])
        })
        .collect()
}

fn shielded() -> Vec<Outline> {
    let square: &[Size] = &[
        ("6033", [5.9, 6.2, 3.3], [5.9, 1.55, 1.5]),
        ("7345", [7.3, 7.3, 4.5], [7.3, 1.50, 2.0]),
        ("1045", [10.0, 10.0, 4.5], [10.0, 2.00, 3.0]),
        ("1260", [12.5, 12.5, 6.0], [12.5, 2.75, 5.0]),
        ("1280", [12.5, 12.5, 8.0], [12.5, 2.75, 5.0]),
    ];
    let tower: &[Size] = &[
        ("3015", [3.0, 3.0, 1.5], [3.0, 0.90, 2.7]),
        ("4018", [4.0, 4.0, 1.8], [4.0, 1.10, 3.6]),
        ("5040", [5.0, 5.0, 4.0], [5.0, 1.20, 4.5]),
        ("6028", [6.0, 6.0, 2.8], [6.0, 1.35, 5.4]),
        ("6045", [6.0, 6.0, 4.5], [6.0, 1.35, 5.4]),
        ("8040", [8.0, 8.0, 4.2], [8.0, 1.60, 7.2]),
    ];
    let corner: &[Size] = &[
        ("5D28", [5.7, 5.7, 3.0], [6.0, 1.10, 1.8]),
        ("6D38", [6.7, 6.7, 4.0], [7.0, 1.20, 2.0]),
        ("8D43", [8.0, 8.0, 4.5], [8.3, 1.30, 2.4]),
        ("1040", [10.0, 10.2, 4.0], [10.3, 1.50, 3.0]),
        ("1050", [10.0, 10.2, 5.0], [10.3, 1.50, 3.0]),
    ];
    let base: &[Size] = &[
        ("6028", [6.0, 6.0, 2.8], [6.0, 0.90, 2.0]),
        ("7045", [7.0, 7.0, 4.5], [7.0, 0.90, 2.0]),
        ("1045", [10.1, 10.1, 4.5], [10.1, 2.00, 3.0]),
        ("1275", [12.5, 12.5, 7.5], [12.5, 1.95, 3.0]),
    ];
    let forms = [
        ("SHIELDED", Form::Shielded, "in a square shield", square),
        ("TOWER", Form::Tower, "between two flanges", tower),
        ("CORNER", Form::Corner, "in an eight-sided shield", corner),
        ("BASE", Form::Base, "in a round shield on a base", base),
    ];
    let mut out = Vec::new();
    for (name, form, what, sizes) in forms {
        for (size, [x, y, high], [l, foot, b]) in sizes {
            let near = if *x < 5.0 { 0.10 } else { 0.20 };
            out.push(
                outline(
                    format!("INDUCTOR-{name}-{size}"),
                    COMMON,
                    format!("Power inductor {what}, {x} x {y} mm, {high} mm high"),
                    Family::Can {
                        prefix: "INDS".into(),
                    },
                    vec![
                        ("E", tol(*x, near)),
                        ("D", tol(*y, near)),
                        ("A", tol(high - 0.1, 0.10)),
                        ("L", tol(*l, near)),
                        ("Lp", tol(*foot, 0.15)),
                        ("b", tol(*b, 0.10)),
                    ],
                )
                .form(form)
                .typical(&["*"]),
            );
        }
    }
    out
}
