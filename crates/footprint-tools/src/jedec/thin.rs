//! Outlines of no-lead packages with two or four rows of terminals, by their registrations.

use super::{DFN, Names, Outline, bsc, max, n, outline, r, tol};
use crate::dim::{Dim, Qualifier};
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let four = [quad(), quad_punched(), quad_small(), quad_thick()]
        .into_iter()
        .flatten();
    let two = [dual(), dual_small(), dual_thick(), dual_wide()];
    four.chain(two.into_iter().flatten())
        .map(|o| match (o.classes, &o.family) {
            ([], Family::NoLeadQuad { .. }) => o.classes(super::QFN),
            ([], Family::NoLeadDual { .. }) => o.classes(DFN),
            _ => o,
        })
        .collect()
}

/// A row that the standards give for reference.
fn about(v: f64) -> Dim {
    Dim {
        qualifier: Qualifier::Reference,
        ..bsc(v)
    }
}

/// Whole numbers without decimals.
fn mm(v: f64) -> String {
    format!("{v}")
}

/// Height of the body and of its terminals.
#[derive(Clone, Copy)]
enum High {
    /// Up to 1.00 mm.
    V,
    /// Up to 0.80 mm.
    W,
    /// Up to 0.65 mm.
    U,
}

impl High {
    fn rows(self) -> [(&'static str, Dim); 3] {
        let a1 = ("A1", n(0.00, 0.02, 0.05));
        match self {
            High::V => [("A", n(0.80, 0.90, 1.00)), a1, ("A3", about(0.20))],
            High::W => [("A", n(0.70, 0.75, 0.80)), a1, ("A3", about(0.20))],
            High::U => [("A", n(0.50, 0.60, 0.65)), a1, ("A3", max(0.22))],
        }
    }
}

/// Width of the terminals by their pitch.
fn width(e: f64) -> Dim {
    if e > 0.9 {
        n(0.30, 0.40, 0.45)
    } else if e > 0.6 {
        n(0.25, 0.30, 0.35)
    } else if e > 0.45 {
        n(0.18, 0.25, 0.30)
    } else {
        n(0.15, 0.20, 0.25)
    }
}

/// Least, nominal and largest: a side of the exposed pad, or the length of a terminal.
type Span = [f64; 3];

fn dim([a, b, c]: Span) -> Dim {
    n(a, b, c)
}

const SHORT: Span = [0.35, 0.40, 0.45];
const USUAL: Span = [0.30, 0.40, 0.50];
const LONG: Span = [0.35, 0.55, 0.75];
const FIRM: Span = [0.45, 0.55, 0.65];

/// Four rows by MO-220 and MO-248, with the pads of the variations.
fn quad() -> Vec<Outline> {
    // Height, terminals on the left and at the bottom, body, pitch, pad along X and Y, length of
    // the terminals.
    type Row = (High, [usize; 2], [f64; 2], f64, [Span; 2], Span);
    let square =
        |high, side, body, e, pad: Span, l| -> Row { (high, [side; 2], [body; 2], e, [pad; 2], l) };
    let mut all: Vec<Row> = Vec::new();
    for (side, body, e, pad, l) in [
        (3, 4.0, 0.8, [0.75, 1.70, 2.25], LONG),
        (4, 5.0, 0.8, [1.25, 2.70, 3.25], LONG),
        (5, 6.0, 0.8, [1.75, 3.70, 4.25], LONG),
        (7, 7.0, 0.8, [2.25, 4.70, 5.25], LONG),
        (8, 8.0, 0.8, [2.75, 5.70, 6.25], LONG),
        (9, 9.0, 0.8, [6.90, 7.00, 7.10], LONG),
        (3, 3.0, 0.65, [1.50, 1.65, 1.80], SHORT),
        (3, 4.0, 0.65, [2.50, 2.65, 2.80], SHORT),
        (6, 5.0, 0.65, [3.50, 3.65, 3.80], SHORT),
        (6, 6.0, 0.65, [4.50, 4.65, 4.80], SHORT),
        (8, 6.0, 0.65, [4.50, 4.65, 4.80], SHORT),
        (9, 7.0, 0.65, [5.50, 5.65, 5.80], SHORT),
        (9, 8.0, 0.65, [6.50, 6.65, 6.80], SHORT),
        (10, 8.0, 0.65, [6.50, 6.65, 6.80], SHORT),
        (11, 9.0, 0.65, [7.20, 7.35, 7.50], USUAL),
        (12, 9.0, 0.65, [7.50, 7.65, 7.80], SHORT),
        (2, 2.0, 0.5, [0.25, 0.55, 0.80], USUAL),
        (5, 3.5, 0.5, [1.60, 1.70, 1.80], LONG),
        (4, 4.0, 0.5, [2.10, 2.20, 2.30], LONG),
        (8, 6.0, 0.5, [4.10, 4.20, 4.30], LONG),
        (9, 6.0, 0.5, [4.50, 4.65, 4.80], SHORT),
        (10, 7.0, 0.5, [5.50, 5.65, 5.80], SHORT),
        (11, 7.0, 0.5, [5.50, 5.65, 5.80], SHORT),
        (12, 8.0, 0.5, [6.50, 6.65, 6.80], SHORT),
        (13, 8.0, 0.5, [6.50, 6.65, 6.80], SHORT),
        (14, 9.0, 0.5, [7.50, 7.65, 7.80], SHORT),
        (15, 9.0, 0.5, [7.50, 7.65, 7.80], SHORT),
        (16, 10.0, 0.5, [3.75, 7.70, 8.25], FIRM),
        (17, 10.0, 0.5, [3.75, 7.70, 8.25], FIRM),
        (20, 12.0, 0.5, [4.75, 9.70, 10.25], FIRM),
        (4, 3.0, 0.4, [0.95, 1.10, 1.25], USUAL),
        (9, 5.0, 0.4, [2.95, 3.10, 3.25], USUAL),
        (16, 8.0, 0.4, [6.30, 6.45, 6.60], USUAL),
        (18, 9.0, 0.4, [6.95, 7.10, 7.25], USUAL),
        (19, 9.0, 0.4, [6.95, 7.10, 7.25], USUAL),
        (27, 12.0, 0.4, [9.95, 10.10, 10.25], USUAL),
    ] {
        all.push(square(High::V, side, body, e, pad, l));
    }
    for (sides, body, e, pads, l) in [
        (
            [8, 4],
            [3.5, 4.5],
            0.5,
            [[1.60, 1.70, 1.80], [2.60, 2.70, 2.80]],
            LONG,
        ),
        (
            [3, 5],
            [4.0, 3.0],
            0.5,
            [[0.75, 1.70, 2.25], [0.25, 0.70, 1.25]],
            LONG,
        ),
        (
            [10, 6],
            [4.5, 5.5],
            0.5,
            [[2.60, 2.70, 2.80], [3.60, 3.70, 3.80]],
            LONG,
        ),
        (
            [12, 6],
            [4.5, 6.5],
            0.5,
            [[2.60, 2.70, 2.80], [4.60, 4.70, 4.80]],
            LONG,
        ),
        (
            [9, 7],
            [5.0, 6.0],
            0.5,
            [[2.45, 3.20, 3.60], [3.40, 4.20, 4.60]],
            LONG,
        ),
        (
            [12, 8],
            [5.0, 7.0],
            0.5,
            [[3.10, 3.30, 3.50], [5.10, 5.30, 5.50]],
            USUAL,
        ),
        (
            [12, 8],
            [5.5, 6.5],
            0.5,
            [[3.60, 3.70, 3.80], [4.60, 4.70, 4.80]],
            LONG,
        ),
        (
            [9, 7],
            [4.0, 5.0],
            0.4,
            [[2.30, 2.50, 2.70], [3.30, 3.50, 3.70]],
            USUAL,
        ),
    ] {
        all.push((High::V, sides, body, e, pads, l));
    }
    for (side, body, e, pad, l) in [
        (4, 4.0, 0.65, [2.50, 2.65, 2.80], SHORT),
        (4, 3.0, 0.5, [1.50, 1.65, 1.80], SHORT),
        (5, 4.0, 0.5, [2.50, 2.65, 2.80], SHORT),
        (6, 4.0, 0.5, [2.50, 2.65, 2.80], SHORT),
        (7, 5.0, 0.5, [3.50, 3.65, 3.80], SHORT),
        (8, 5.0, 0.5, [3.50, 3.65, 3.80], SHORT),
        (10, 6.0, 0.5, [4.50, 4.65, 4.80], SHORT),
        (12, 7.0, 0.5, [5.50, 5.65, 5.80], SHORT),
        (5, 3.0, 0.4, [0.95, 1.10, 1.25], USUAL),
        (7, 4.0, 0.4, [1.95, 2.10, 2.25], USUAL),
        (10, 5.0, 0.4, [3.45, 3.60, 3.75], USUAL),
        (12, 6.0, 0.4, [4.45, 4.60, 4.75], USUAL),
    ] {
        all.push(square(High::W, side, body, e, pad, l));
    }
    for (side, body, e, pad) in [
        (4, 4.0, 0.65, [2.50, 2.65, 2.80]),
        (3, 3.0, 0.5, [1.50, 1.65, 1.80]),
        (4, 3.0, 0.5, [1.50, 1.65, 1.80]),
        (5, 4.0, 0.5, [2.50, 2.65, 2.80]),
        (6, 4.0, 0.5, [2.50, 2.65, 2.80]),
        (7, 5.0, 0.5, [3.50, 3.65, 3.80]),
        (8, 5.0, 0.5, [3.50, 3.65, 3.80]),
        (10, 6.0, 0.5, [4.50, 4.65, 4.80]),
        (12, 7.0, 0.5, [5.50, 5.65, 5.80]),
        (4, 3.0, 0.4, [0.95, 1.10, 1.25]),
        (5, 3.0, 0.4, [0.95, 1.10, 1.25]),
        (7, 4.0, 0.4, [1.95, 2.10, 2.25]),
        (10, 5.0, 0.4, [3.45, 3.60, 3.75]),
        (12, 6.0, 0.4, [4.45, 4.60, 4.75]),
        (14, 7.0, 0.4, [4.95, 5.10, 5.25]),
        (16, 8.0, 0.4, [5.95, 6.10, 6.25]),
    ] {
        all.push(square(High::U, side, body, e, pad, USUAL));
    }
    all.into_iter()
        .map(|(high, [x, y], [bx, by], e, [px, py], l)| {
            let pins = 2 * (x + y);
            let (kind, classes, standard): (_, Names, _) = match high {
                High::V => ("QFN", super::QFN, "JEDEC MO-220"),
                High::W => ("WQFN", &["WQFN", "QFN", "TQFN", "HWQFN"], "JEDEC MO-220"),
                High::U => ("UQFN", &["UQFN", "QFN", "HUQFN"], "JEDEC MO-248"),
            };
            let mut rows = high.rows().to_vec();
            rows.extend([
                ("b", width(e)),
                ("D", bsc(by)),
                ("E", bsc(bx)),
                ("D2", dim(py)),
                ("E2", dim(px)),
                ("e", bsc(e)),
                ("L", dim(l)),
            ]);
            outline(
                format!("{kind}-{pins}-{}x{}-{e}", mm(bx), mm(by)),
                standard,
                format!(
                    "{kind}-{pins}, {} x {} mm body, {e} mm pitch",
                    mm(bx),
                    mm(by)
                ),
                Family::NoLeadQuad {
                    pins_x: x,
                    pins_y: y,
                },
                rows,
            )
            .classes(classes)
        })
        .collect()
}

/// Bodies molded one by one on a frame that they leave free around them, by MO-263.
fn quad_punched() -> Vec<Outline> {
    let mut out = Vec::new();
    for (kind, a) in [("V", n(0.80, 0.85, 1.00)), ("W", n(0.70, 0.75, 0.80))] {
        for (v, side, body, e, l) in [
            ("BBD", 6, 4.0, 0.5, SHORT),
            ("DDD", 9, 6.0, 0.5, SHORT),
            ("DDD-1", 9, 6.0, 0.5, [0.50, 0.55, 0.60]),
            ("FFE", 16, 8.0, 0.4, SHORT),
            ("GGD", 15, 9.0, 0.5, SHORT),
        ] {
            let long = if v.ends_with("-1") {
                ", long terminals"
            } else {
                ""
            };
            out.push(outline(
                format!("MO-263-{kind}{v}"),
                "JEDEC MO-263",
                format!(
                    "Punched QFN-{}, {body} x {body} mm, {} mm high, {e} mm pitch{long}",
                    4 * side,
                    a.nominal()
                ),
                Family::NoLeadQuad {
                    pins_x: side,
                    pins_y: side,
                },
                vec![
                    ("A", a),
                    ("A1", n(0.00, 0.01, 0.05)),
                    ("A3", about(0.20)),
                    ("b", width(e)),
                    ("D", bsc(body)),
                    ("D1", bsc(body - 0.25)),
                    ("E", bsc(body)),
                    ("E1", bsc(body - 0.25)),
                    ("e", bsc(e)),
                    ("L", dim(l)),
                ],
            ));
        }
    }
    out
}

/// Small bodies with four rows and mostly no pad, by MO-288 and MO-255.
fn quad_small() -> Vec<Outline> {
    let mut out = Vec::new();
    for (name, x, y, bx, by) in [
        (&["MO-288-UDEE"] as Names, 2, 3, 1.4, 1.8),
        (&["MO-288-UDFE"], 5, 1, 1.4, 2.0),
        (&["MO-288-UDME"], 1, 3, 1.4, 1.2),
        (&["MO-288-UFEE"], 2, 4, 1.8, 1.8),
        (&["MO-288-UFHE"], 4, 4, 1.8, 2.6),
        (&["MO-288-UGFE"], 5, 2, 2.0, 2.0),
        (&["MO-288-UKHE"], 4, 5, 2.2, 2.6),
        (&["MO-288-UJKE"], 7, 3, 2.5, 3.0),
        (&["MO-288-UJLE"], 6, 6, 2.5, 3.4),
    ] {
        let pins = 2 * (x + y);
        out.push(
            outline(
                format!("UQFN-{pins}-{}x{}-0.4", mm(bx), mm(by)),
                "JEDEC MO-288",
                format!("UQFN-{pins}, {} x {} mm body, 0.4 mm pitch", mm(bx), mm(by)),
                Family::NoLeadQuad {
                    pins_x: x,
                    pins_y: y,
                },
                vec![
                    ("A", r(0.50, 0.65)),
                    ("A1", r(0.00, 0.05)),
                    ("A3", about(0.15)),
                    ("b", width(0.4)),
                    ("D", bsc(by)),
                    ("E", bsc(bx)),
                    ("e", bsc(0.4)),
                    ("L", dim(USUAL)),
                ],
            )
            .names(name)
            .classes(&["UQFN", "QFN", "XQFN"])
            .typical(&["A3"]),
        );
    }
    for (v, a, left, by) in [
        ("WAAD", r(0.65, 0.80), 3, 1.6),
        ("UAAD", r(0.50, 0.65), 3, 1.6),
        ("WABD", r(0.65, 0.80), 4, 2.1),
        ("UABD", r(0.50, 0.65), 4, 2.1),
    ] {
        let pins = 2 * (left + 1);
        out.push(
            outline(
                format!("MO-255-{v}"),
                "JEDEC MO-255",
                format!(
                    "QFN-{pins}, 1.6 x {by} mm body, {} mm high, 0.5 mm pitch",
                    a.maximum()
                ),
                Family::NoLeadQuad {
                    pins_x: left,
                    pins_y: 1,
                },
                vec![
                    ("A", a),
                    ("A1", r(0.00, 0.05)),
                    ("A3", about(0.15)),
                    ("b", n(0.15, 0.20, 0.25)),
                    ("D", bsc(by)),
                    ("E", bsc(1.6)),
                    ("e", bsc(0.5)),
                    ("L", n(0.25, 0.30, 0.42)),
                ],
            )
            .typical(&["A3"]),
        );
    }
    out
}

/// Four rows under thick bodies, by MO-251 and MO-254.
fn quad_thick() -> Vec<Outline> {
    let mut out = Vec::new();
    for (v, side, body, pad) in [
        ("AAAB", 3, 5.0, [1.70, 2.30]),
        ("ABBB", 4, 6.0, [2.70, 3.30]),
        ("ACCB", 5, 7.0, [3.50, 4.50]),
        ("ADDB", 7, 8.0, [4.50, 5.50]),
        ("AEEB", 8, 9.0, [5.50, 6.50]),
        ("AFFB", 9, 10.0, [6.50, 7.50]),
        ("AGGB", 12, 12.0, [8.50, 9.50]),
    ] {
        out.push(outline(
            format!("MO-251-{v}"),
            "JEDEC MO-251",
            format!(
                "QFN-{}, {body} x {body} mm body, 2.2 mm high, 0.8 mm pitch",
                4 * side
            ),
            Family::NoLeadQuad {
                pins_x: side,
                pins_y: side,
            },
            vec![
                ("A", n(2.00, 2.10, 2.20)),
                ("A1", n(0.00, 0.02, 0.05)),
                ("A3", about(0.50)),
                ("b", n(0.40, 0.50, 0.60)),
                ("D", bsc(body)),
                ("E", bsc(body)),
                ("D2", r(pad[0], pad[1])),
                ("E2", r(pad[0], pad[1])),
                ("e", bsc(0.8)),
                ("L", n(0.95, 1.05, 1.15)),
            ],
        ));
    }
    for (v, a, side, body) in [
        ("LGGC", r(1.20, 1.70), 4, 4.0),
        ("LJJC", r(1.20, 1.70), 5, 5.0),
        ("TGGC", r(1.00, 1.20), 4, 4.0),
        ("TJJC", r(1.00, 1.20), 5, 5.0),
    ] {
        out.push(
            outline(
                format!("MO-254-{v}"),
                "JEDEC MO-254",
                format!(
                    "QFN-{}, {body} x {body} mm body, {} mm high, 0.65 mm pitch",
                    4 * side,
                    a.maximum()
                ),
                Family::NoLeadQuad {
                    pins_x: side,
                    pins_y: side,
                },
                vec![
                    ("A", a),
                    ("A1", r(0.00, 0.05)),
                    ("A3", about(0.20)),
                    ("b", width(0.65)),
                    ("D", bsc(body)),
                    ("E", bsc(body)),
                    ("D2", tol(body - 1.6, 0.10)),
                    ("E2", tol(body - 1.6, 0.10)),
                    ("e", bsc(0.65)),
                    ("L", tol(0.50, 0.05)),
                ],
            )
            .typical(&["A3"]),
        );
    }
    out
}

/// Two rows by MO-229.
fn dual() -> Vec<Outline> {
    // Terminals, body along X and Y, pitch, pad along X and Y, length of the terminals.
    type Row = (usize, [f64; 2], f64, [Dim; 2], Dim);
    // The standard has the pads of these from nothing to a little over the nominal.
    let near = |x: f64, y: f64| [tol(x, 0.05), tol(y, 0.05)];
    let rows: [Row; 14] = [
        (
            6,
            [2.0, 2.0],
            0.5,
            [r(0.50, 0.80), r(1.30, 1.75)],
            dim(USUAL),
        ),
        (
            8,
            [3.0, 2.0],
            0.5,
            [r(1.20, 1.60), r(1.20, 1.60)],
            r(0.30, 0.45),
        ),
        (
            8,
            [3.0, 3.0],
            0.5,
            [r(1.40, 1.75), r(2.20, 2.70)],
            dim(USUAL),
        ),
        (10, [2.0, 3.0], 0.5, near(0.60, 2.20), n(0.20, 0.30, 0.45)),
        (10, [3.0, 4.0], 0.5, near(1.60, 3.20), dim(FIRM)),
        (10, [4.0, 4.0], 0.5, near(2.20, 3.00), dim(FIRM)),
        (12, [4.0, 4.0], 0.5, near(2.20, 3.00), dim(FIRM)),
        (14, [4.0, 4.0], 0.5, near(2.20, 3.00), dim(FIRM)),
        (16, [4.0, 5.0], 0.5, near(2.60, 4.20), dim(FIRM)),
        (18, [4.0, 5.0], 0.5, near(2.60, 4.20), dim(FIRM)),
        (8, [5.0, 5.0], 0.8, near(3.20, 4.00), n(0.40, 0.55, 0.65)),
        (16, [5.0, 5.0], 0.5, near(3.20, 4.00), dim(FIRM)),
        (
            16,
            [5.0, 6.0],
            0.5,
            [r(2.80, 3.40), r(3.80, 4.70)],
            dim(FIRM),
        ),
        (
            18,
            [5.0, 6.0],
            0.5,
            [r(2.80, 3.40), r(3.80, 4.70)],
            dim(FIRM),
        ),
    ];
    let mut out = Vec::new();
    for (pins, [bx, by], e, [px, py], l) in rows {
        let loose = px.maximum() - px.minimum() < 0.11;
        let made = outline(
            format!("DFN-{pins}-{}x{}-{e}", mm(bx), mm(by)),
            if loose {
                "JEDEC MO-229 (exposed pad typical)"
            } else {
                "JEDEC MO-229"
            },
            format!("DFN-{pins}, {bx} x {by} mm body, {e} mm pitch"),
            Family::NoLeadDual { pins },
            {
                let mut rows = High::W.rows().to_vec();
                rows.extend([
                    ("b", width(e)),
                    ("D", bsc(by)),
                    ("E", bsc(bx)),
                    ("D2", py),
                    ("E2", px),
                    ("e", bsc(e)),
                    ("L", l),
                ]);
                rows
            },
        )
        .classes(DFN);
        out.push(if loose {
            made.typical(&["D2", "E2"])
        } else {
            made
        });
    }
    out.push(
        outline(
            "UDFN-8-3x2-0.5",
            "JEDEC MO-229",
            "UDFN-8, 3 x 2 mm body, 0.5 mm pitch",
            Family::NoLeadDual { pins: 8 },
            vec![
                ("A", n(0.50, 0.55, 0.65)),
                ("A1", n(0.00, 0.02, 0.05)),
                ("A3", about(0.15)),
                ("b", width(0.5)),
                ("D", bsc(2.0)),
                ("E", bsc(3.0)),
                ("D2", r(1.20, 1.60)),
                ("E2", r(1.20, 1.60)),
                ("e", bsc(0.5)),
                ("L", r(0.30, 0.45)),
            ],
        )
        .names(&["MO-229-U2030D"])
        .classes(&["UDFN", "DFN", "USON"]),
    );
    out
}

/// Two rows under small bodies without a pad, by MO-252, MO-287 and MO-236.
fn dual_small() -> Vec<Outline> {
    let mut out = Vec::new();
    let mut add = |id: String,
                   standard: &'static str,
                   pins: usize,
                   [bx, by]: [f64; 2],
                   e: f64,
                   rows: [Dim; 3],
                   back: Option<f64>| {
        let [a, b, l] = rows;
        let mut table = vec![
            ("A", a),
            ("A1", r(0.00, 0.05)),
            ("A3", about(0.12)),
            ("b", b),
            ("D", bsc(by)),
            ("E", bsc(bx)),
            ("e", bsc(e)),
            ("L", l),
        ];
        table.extend(back.map(|v| ("L1", bsc(v))));
        let high = a.maximum();
        out.push(
            outline(
                id,
                standard,
                format!(
                    "SON-{pins}, {} x {} mm body, {high} mm high, {e} mm pitch",
                    mm(bx),
                    mm(by)
                ),
                Family::NoLeadDual { pins },
                table,
            )
            .typical(&["A3"]),
        );
    };
    let (w, u, x) = (r(0.65, 0.80), r(0.50, 0.65), r(0.40, 0.50));
    for (v, a, pins, bx, by, e) in [
        ("W1510D", w, 6, 1.0, 1.5, 0.5),
        ("U1510D", u, 6, 1.0, 1.5, 0.5),
        ("X1510D", x, 6, 1.0, 1.5, 0.5),
        ("X2010D", x, 8, 1.0, 2.0, 0.5),
        ("U2020D", u, 8, 2.0, 2.0, 0.5),
        ("X2030D", x, 8, 3.0, 2.0, 0.5),
        ("X2510D", x, 10, 1.0, 2.5, 0.5),
        ("U1010F", u, 6, 1.0, 1.0, 0.35),
        ("X1010F", x, 6, 1.0, 1.0, 0.35),
        ("U1410F", u, 8, 1.0, 1.4, 0.35),
        ("X1410F", x, 8, 1.0, 1.4, 0.35),
        ("X1710F", x, 10, 1.0, 1.7, 0.35),
    ] {
        let b = if e > 0.4 { 0.20 } else { 0.15 };
        add(
            format!("MO-252-{v}"),
            "JEDEC MO-252",
            pins,
            [bx, by],
            e,
            [a, tol(b, 0.05), n(0.25, 0.30, 0.45)],
            None,
        );
    }
    let slim = r(0.30, 0.40);
    for (v, pins, bx, by, e, b, l) in [
        ("AAF", 6, 1.0, 1.0, 0.35, tol(0.17, 0.03), tol(0.40, 0.05)),
        ("EAF", 8, 1.0, 1.4, 0.35, tol(0.17, 0.03), tol(0.30, 0.10)),
        ("FAD", 6, 1.0, 1.5, 0.5, tol(0.20, 0.05), tol(0.35, 0.10)),
        ("GCE", 8, 1.2, 1.6, 0.4, tol(0.20, 0.05), tol(0.40, 0.10)),
    ] {
        for (high, a) in [("U", u), ("X1", x), ("X2", slim)] {
            add(
                format!("MO-287-{high}{v}"),
                "JEDEC MO-287",
                pins,
                [bx, by],
                e,
                [a, b, l],
                None,
            );
        }
    }
    // Terminals that stop 0.05 mm from the edge; their length is measured from it here.
    for (v, bx, by, e, b, l) in [
        ("BA", 1.0, 0.6, 0.35, 0.15, 0.30),
        ("DA", 1.2, 0.8, 0.45, 0.25, 0.40),
    ] {
        add(
            format!("MO-236-{v}"),
            "JEDEC MO-236",
            4,
            [bx, by],
            e,
            [r(0.45, 0.60), tol(b, 0.05), tol(l, 0.05)],
            Some(0.05),
        );
    }
    let two = |v: &str, a: Dim, [first, other]: [f64; 2], [e, e2]: [f64; 2]| {
        outline(
            format!("MO-236-{v}"),
            "JEDEC MO-236",
            format!("Diode, 1 x 0.6 mm, {} mm high, two terminals", a.maximum()),
            Family::Dfn {
                prefix: "DIODFN".into(),
                pins: 2,
            },
            vec![
                ("A", a),
                ("A1", r(0.00, 0.05)),
                ("b", tol(0.50, 0.05)),
                ("D", bsc(0.6)),
                ("E", bsc(1.0)),
                ("e", bsc(e)),
                ("e2", bsc(e2)),
                ("L", tol(other, 0.05)),
                ("L1", tol(first, 0.05)),
            ],
        )
    };
    let usual = r(0.45, 0.60);
    out.extend([
        two("AC", usual, [0.25, 0.25], [0.65, 0.325]),
        two("EA", slim, [0.25, 0.25], [0.65, 0.325]),
        two("AD", usual, [0.20, 0.40], [0.60, 0.25]),
    ]);
    for (v, l, single, e, e2) in [
        ("AA", 0.25, 0.25, 0.65, 0.325),
        ("AB", 0.20, 0.40, 0.60, 0.25),
    ] {
        out.push(outline(
            format!("MO-236-{v}"),
            "JEDEC MO-236",
            if v == "AA" {
                "Transistor, 1 x 0.6 mm, three terminals"
            } else {
                "Transistor, 1 x 0.6 mm, three terminals, the single one large"
            },
            Family::Dfn {
                prefix: "TRXDFN".into(),
                pins: 3,
            },
            vec![
                ("A", usual),
                ("A1", r(0.00, 0.05)),
                ("b", tol(0.15, 0.05)),
                ("b1", tol(0.50, 0.05)),
                ("D", bsc(0.6)),
                ("E", bsc(1.0)),
                ("e", bsc(e)),
                ("e1", bsc(0.35)),
                ("e2", bsc(e2)),
                ("L", tol(l, 0.05)),
                ("L1", tol(single, 0.05)),
            ],
        ));
    }
    out
}

/// Two rows under thick bodies, by MO-245 and MO-232.
fn dual_thick() -> Vec<Outline> {
    let mut out = Vec::new();
    for (v, pins, bx, by, e, py, px, l) in [
        ("AAC", 6, 5.0, 5.0, 1.25, [3.00, 4.00], [2.00, 2.40], 0.60),
        ("BAC", 8, 5.0, 6.0, 1.25, [4.00, 5.00], [2.00, 2.40], 0.60),
        ("BBC", 8, 6.0, 6.0, 1.25, [4.00, 5.00], [3.00, 3.40], 0.60),
        ("CCC", 12, 9.0, 9.0, 1.25, [7.00, 8.00], [5.00, 6.00], 0.80),
        ("BBB", 10, 9.0, 9.0, 1.75, [7.00, 8.00], [5.00, 6.00], 0.80),
        (
            "DDC",
            16,
            10.5,
            10.5,
            1.25,
            [8.50, 9.50],
            [5.50, 6.50],
            1.00,
        ),
        (
            "DDB",
            12,
            10.5,
            10.5,
            1.75,
            [8.50, 9.50],
            [5.50, 6.50],
            1.00,
        ),
        ("DDA", 8, 10.5, 10.5, 2.5, [8.50, 9.50], [5.50, 6.50], 1.00),
    ] {
        let b = if e > 2.0 {
            n(0.50, 1.00, 2.00)
        } else if e > 1.5 {
            n(0.50, 0.80, 1.25)
        } else {
            n(0.40, 0.50, 0.60)
        };
        for (high, a, a3) in [("A", tol(2.10, 0.10), 0.50), ("B", tol(1.85, 0.10), 0.25)] {
            out.push(outline(
                format!("MO-245-{high}{v}"),
                "JEDEC MO-245",
                format!(
                    "DFN-{pins}, {} x {} mm body, {} mm high, {e} mm pitch",
                    mm(bx),
                    mm(by),
                    a.maximum()
                ),
                Family::NoLeadDual { pins },
                vec![
                    ("A", a),
                    ("A1", n(0.00, 0.02, 0.05)),
                    ("A3", about(a3)),
                    ("b", b),
                    ("D", bsc(by)),
                    ("E", bsc(bx)),
                    ("D2", r(py[0], py[1])),
                    ("E2", r(px[0], px[1])),
                    ("e", bsc(e)),
                    ("L", tol(l, 0.20)),
                ],
            ));
        }
    }
    out.push(outline(
        "MO-232-AA",
        "JEDEC MO-232",
        "DFN-8, 1.9 x 3.05 mm, 1.1 mm high, 0.65 mm pitch",
        Family::NoLeadDual { pins: 8 },
        vec![
            ("A", max(1.10)),
            ("A1", r(0.00, 0.05)),
            ("A3", tol(0.15, 0.05)),
            ("b", tol(0.30, 0.05)),
            ("D", bsc(3.05)),
            ("D1", bsc(3.05)),
            ("E", bsc(1.90)),
            ("E1", tol(1.65, 0.05)),
            ("e", bsc(0.65)),
            ("L", tol(0.35, 0.07)),
        ],
    ));
    out
}

/// Two long rows without a pad, by MO-196, MO-197 and MO-209.
fn dual_wide() -> Vec<Outline> {
    let mut out = Vec::new();
    let (coarse, fine) = (r(0.35, 0.50), r(0.25, 0.40));
    let (long, short) = (n(0.50, 0.75, 0.90), n(0.35, 0.50, 0.75));
    let thin = r(0.65, 0.90);
    let wide = n(0.25, 0.30, 0.35);
    let foot = tol(0.50, 0.10);
    for (id, standard, pins, bx, by, e, [a, b, l]) in [
        (
            "MO-196-FEC",
            "JEDEC MO-196",
            28,
            7.0,
            12.0,
            0.8,
            [thin, coarse, long],
        ),
        (
            "MO-196-FEE",
            "JEDEC MO-196",
            46,
            7.0,
            12.0,
            0.5,
            [thin, fine, short],
        ),
        (
            "MO-196-FHE",
            "JEDEC MO-196",
            46,
            10.0,
            12.0,
            0.5,
            [thin, fine, short],
        ),
        (
            "MO-196-HFE",
            "JEDEC MO-196",
            54,
            8.0,
            14.0,
            0.5,
            [thin, fine, short],
        ),
        (
            "MO-196-JHC",
            "JEDEC MO-196",
            36,
            10.0,
            15.0,
            0.8,
            [thin, coarse, long],
        ),
        (
            "MO-196-JHE",
            "JEDEC MO-196",
            58,
            10.0,
            15.0,
            0.5,
            [thin, fine, short],
        ),
        (
            "MO-197-AB",
            "JEDEC MO-197",
            40,
            10.1,
            10.75,
            0.5,
            [r(0.65, 0.80), tol(0.32, 0.05), n(0.40, 0.50, 0.70)],
        ),
        (
            "MO-197-AC",
            "JEDEC MO-197",
            28,
            7.2,
            13.6,
            0.8,
            [r(0.65, 0.95), r(0.25, 0.45), tol(0.70, 0.15)],
        ),
        (
            "MO-209-CBBC",
            "JEDEC MO-209",
            10,
            4.9,
            3.5,
            0.5,
            [max(1.20), wide, foot],
        ),
        (
            "MO-209-DCBD",
            "JEDEC MO-209",
            20,
            6.4,
            5.0,
            0.5,
            [max(1.20), wide, foot],
        ),
        (
            "MO-209-ECBE",
            "JEDEC MO-209",
            24,
            6.4,
            6.5,
            0.5,
            [max(1.20), wide, foot],
        ),
        (
            "MO-209-FCBF",
            "JEDEC MO-209",
            28,
            6.4,
            7.8,
            0.5,
            [max(1.20), wide, foot],
        ),
        (
            "MO-209-GCBG",
            "JEDEC MO-209",
            36,
            6.4,
            9.7,
            0.5,
            [max(1.20), wide, foot],
        ),
        (
            "MO-209-HDBH",
            "JEDEC MO-209",
            48,
            8.1,
            12.5,
            0.5,
            [max(1.20), wide, foot],
        ),
    ] {
        out.push(
            outline(
                id,
                standard,
                format!("SON-{pins}, {} x {} mm body, {e} mm pitch", mm(bx), mm(by)),
                Family::NoLeadDual { pins },
                vec![
                    ("A", a),
                    ("A1", r(0.00, 0.05)),
                    ("A3", about(0.15)),
                    ("b", b),
                    ("D", bsc(by)),
                    ("E", bsc(bx)),
                    ("e", bsc(e)),
                    ("L", l),
                ],
            )
            .typical(&["A3"]),
        );
    }
    out
}
