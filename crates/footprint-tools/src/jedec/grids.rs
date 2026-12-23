//! Outlines of packages whose contacts stand on a grid: balls, columns, lands and pins.

use super::{BGA, Outline, bsc, max, n, outline};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    usual()
}

/// A length as an id has it: whole numbers without decimals.
fn mm(v: f64) -> String {
    format!("{v}")
}

/// The usual ball of a pitch, and how high it holds the body.
struct Ball {
    e: f64,
    b: Dim,
    a1: Dim,
}

/// Common full grids. The body and the grid are those of a variation; `A`, `A1` and `b` are usual
/// values.
fn usual() -> Vec<Outline> {
    let of = |e, b, a1| Ball { e, b, a1 };
    let b127 = of(1.27, n(0.60, 0.75, 0.90), n(0.50, 0.60, 0.70));
    let b100 = of(1.0, n(0.50, 0.60, 0.70), n(0.40, 0.50, 0.60));
    let small100 = of(1.0, n(0.45, 0.50, 0.55), n(0.30, 0.40, 0.50));
    let b080 = of(0.8, n(0.40, 0.45, 0.50), n(0.27, 0.32, 0.37));
    let b075 = of(0.75, n(0.40, 0.45, 0.50), n(0.25, 0.30, 0.35));
    let b065 = of(0.65, n(0.27, 0.32, 0.37), n(0.16, 0.21, 0.26));
    let small065 = of(0.65, n(0.25, 0.30, 0.35), n(0.16, 0.21, 0.26));
    let b050 = of(0.5, n(0.25, 0.30, 0.35), n(0.15, 0.20, 0.25));
    let b040 = of(0.4, n(0.20, 0.25, 0.30), n(0.13, 0.18, 0.23));
    [
        (
            16,
            16,
            17.0,
            17.0,
            &small100,
            1.70,
            "JEDEC MO-192 (typical)",
        ),
        (11, 11, 8.0, 8.0, &small065, 1.20, "JEDEC MO-275 (typical)"),
        (8, 8, 5.0, 5.0, &b050, 1.00, "JEDEC MO-225 (typical)"),
        (7, 17, 14.0, 22.0, &b127, 2.40, "JEDEC MS-028 (typical)"),
        (6, 8, 6.0, 8.0, &b075, 1.20, "JEDEC MO-207 (typical)"),
        (7, 7, 5.0, 5.0, &b065, 1.00, "Common use (typical)"),
        (10, 10, 9.0, 9.0, &b080, 1.20, "JEDEC MO-275 (typical)"),
        (12, 12, 7.0, 7.0, &b050, 1.00, "JEDEC MO-195 (typical)"),
        (12, 12, 13.0, 13.0, &b100, 1.40, "JEDEC MO-192 (typical)"),
        (14, 14, 12.0, 12.0, &b080, 1.20, "JEDEC MO-275 (typical)"),
        (18, 18, 19.0, 19.0, &b100, 2.20, "JEDEC MO-318 (typical)"),
        (22, 22, 23.0, 23.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (26, 26, 27.0, 27.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (30, 30, 31.0, 31.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (20, 20, 27.0, 27.0, &b127, 2.60, "JEDEC MS-034 (typical)"),
        (6, 6, 2.6, 2.6, &b040, 0.60, "Common use (typical)"),
    ]
    .into_iter()
    .map(|(cols, rows, bx, by, ball, a, standard)| {
        let Ball { e, b, a1 } = *ball;
        outline(
            format!("BGA-{}-{}x{}-{e:?}", rows * cols, mm(bx), mm(by)),
            standard,
            format!("BGA, {cols} x {rows} balls, {bx} x {by} mm body, {e} mm pitch"),
            Family::Bga { rows, cols },
            vec![
                ("A", max(a)),
                ("A1", a1),
                ("b", b),
                ("D", bsc(by)),
                ("E", bsc(bx)),
                ("e", bsc(e)),
            ],
        )
        .classes(BGA)
        .typical(&["A", "A1", "b"])
    })
    .collect()
}
