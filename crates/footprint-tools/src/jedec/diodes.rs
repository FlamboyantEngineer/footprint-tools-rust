//! Outlines of diodes on the board: gull wings, leads bent under the body, and flat leads.

use super::{Names, Outline, Rows, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = gull_wings();
    out.extend(folded());
    out.extend(flat());
    out
}

/// Id, standard and other names.
type Name = (&'static str, &'static str, Names);

/// Height and standoff; lead width, thickness and foot; body width, span and body length.
type Gull = (Name, [Dim; 2], [Dim; 3], [Dim; 3]);

fn gull_wings() -> Vec<Outline> {
    let all: [Gull; 2] = [
        (
            ("SOD-123", "JEDEC DO-215-AD", &["SOD123", "DO-215AD"]),
            [n(1.05, 1.20, 1.35), n(0.05, 0.10, 0.15)],
            [
                n(0.45, 0.55, 0.70),
                n(0.10, 0.12, 0.20),
                n(0.20, 0.25, 0.30),
            ],
            [tol(1.55, 0.15), tol(3.70, 0.15), tol(2.70, 0.15)],
        ),
        (
            ("SOD-323", "JEITA SC-76A", &["SC-76", "SC-76A", "SOD323"]),
            [r(0.80, 1.15), n(0.00, 0.05, 0.10)],
            [r(0.25, 0.40), r(0.10, 0.25), r(0.15, 0.45)],
            [tol(1.30, 0.15), tol(2.50, 0.20), tol(1.70, 0.10)],
        ),
    ];
    (all.into_iter())
        .map(|((id, standard, names), [a, a1], [b, c, l], [d, e, e1])| {
            outline(
                id,
                standard,
                format!("{id} diode with two gull-wing leads"),
                Family::GullWingDual { pins: 2 },
                vec![
                    ("A", a),
                    ("A1", a1),
                    ("b", b),
                    ("c", c),
                    ("D", d),
                    ("E", e),
                    ("E1", e1),
                    ("L", l),
                ],
            )
            .names(names)
            .lead_exit(0.62)
        })
        .collect()
}

/// Height; lead width; body length, width and span; length of the base between the leads.
type Folded = (Name, Dim, Dim, [Dim; 3], Dim);

fn folded() -> Vec<Outline> {
    let all: [Folded; 3] = [
        (
            ("SMA", "JEDEC DO-214-AC", &["DO-214AC", "DO-214-AC"]),
            n(1.95, 2.40, 2.90),
            n(1.25, 1.40, 1.65),
            [n(3.95, 4.30, 4.60), tol(2.60, 0.35), tol(5.20, 0.40)],
            tol(1.65, 0.25),
        ),
        (
            ("SMB", "JEDEC DO-214-AA", &["DO-214AA", "DO-214-AA"]),
            tol(2.30, 0.35),
            n(1.95, 2.05, 2.20),
            [
                n(4.05, 4.30, 4.60),
                n(3.30, 3.60, 3.95),
                n(5.10, 5.40, 5.60),
            ],
            tol(1.90, 0.25),
        ),
        (
            ("SMC", "JEDEC DO-214-AB", &["DO-214AB", "DO-214-AB"]),
            tol(2.30, 0.35),
            n(2.90, 3.00, 3.20),
            [n(6.60, 6.85, 7.15), tol(5.90, 0.35), n(7.75, 7.95, 8.15)],
            tol(4.55, 0.15),
        ),
    ];
    (all.into_iter())
        .map(|((id, standard, names), a, b, [d, e, l], base)| {
            outline(
                id,
                standard,
                format!("{id} diode with leads folded under the body"),
                Family::MoldedFlat {
                    prefix: "DIOM".into(),
                },
                vec![
                    ("A", a),
                    ("A1", n(0.05, 0.15, 0.20)),
                    ("b", b),
                    ("c", n(0.15, 0.23, 0.41)),
                    ("D", d),
                    ("D2", base),
                    ("E", e),
                    ("L", l),
                    ("Lp", n(0.75, 1.15, 1.60)),
                ],
            )
            .names(names)
        })
        .collect()
}

/// Height and standoff; lead width, thickness and foot; body length, width and span; more rows,
/// of a lead 1 that is not as the other.
type Flat = (Name, [Dim; 2], [Dim; 3], [Dim; 3], Rows);

#[expect(clippy::too_many_lines, reason = "one table of outlines")]
fn flat() -> Vec<Outline> {
    let on = r(0.00, 0.10);
    let near = r(0.00, 0.05);
    let common = "Common use";
    let all: Vec<Flat> = vec![
        (
            ("SOD-123F", common, &["SOD123F"]),
            [r(1.00, 1.20), on],
            [r(0.55, 0.70), r(0.10, 0.25), r(0.30, 0.55)],
            [tol(2.60, 0.10), tol(1.60, 0.10), tol(3.50, 0.10)],
            vec![],
        ),
        (
            ("SOD-123W", common, &["SOD123W", "CFP3"]),
            [r(0.90, 1.10), on],
            [r(0.80, 1.05), r(0.10, 0.22), r(0.40, 0.80)],
            [tol(2.60, 0.20), tol(1.70, 0.20), tol(3.50, 0.20)],
            vec![],
        ),
        (
            (
                "SOD-128",
                "JEDEC DO-221-AD",
                &["SOD128", "CFP5", "SOD-128F", "DO-221AD", "DO-221-AD"],
            ),
            [tol(1.00, 0.10), on],
            [
                n(1.60, 1.75, 2.00),
                n(0.10, 0.15, 0.30),
                n(0.35, 0.60, 0.85),
            ],
            [tol(3.80, 0.20), tol(2.50, 0.20), tol(4.70, 0.30)],
            vec![],
        ),
        (
            (
                "SMP",
                "JEDEC DO-220-AA",
                &["DO-220AA", "DO-220-AA", "SMP_DO-220AA"],
            ),
            [tol(1.00, 0.15), on],
            [tol(0.76, 0.15), n(0.10, 0.20, 0.35), tol(0.60, 0.20)],
            [tol(3.40, 0.21), tol(2.03, 0.15), tol(3.85, 0.15)],
            // The plate is as wide as the body from 0.3 mm inside it on.
            vec![
                ("L1", tol(2.40, 0.20)),
                ("b1", tol(1.20, 0.15)),
                ("E2", tol(2.03, 0.15)),
                ("L2", tol(0.45, 0.15)),
                ("L3", tol(0.15, 0.15)),
            ],
        ),
        (
            ("MICROSMP", "JEDEC DO-219-AD", &["DO-219AD", "DO-219-AD"]),
            [tol(0.65, 0.10), on],
            [n(0.50, 0.60, 0.75), r(0.05, 0.30), tol(0.65, 0.15)],
            [tol(2.20, 0.10), tol(1.30, 0.10), tol(2.50, 0.20)],
            vec![("L1", tol(1.30, 0.20)), ("b1", n(0.72, 0.82, 0.98))],
        ),
        (
            (
                "SMF",
                "JEDEC DO-219-AB",
                &["DO-219AB", "DO-219-AB", "SOD-123FL"],
            ),
            [n(0.81, 0.98, 1.15), on],
            [n(0.80, 1.00, 1.35), r(0.10, 0.25), tol(0.60, 0.25)],
            [tol(2.80, 0.10), tol(1.80, 0.10), tol(3.70, 0.20)],
            vec![],
        ),
        (
            ("SOD-323F", "JEITA SC-90", &["SC-90", "SOD323F"]),
            [tol(0.75, 0.10), on],
            [r(0.25, 0.40), r(0.05, 0.26), tol(0.50, 0.10)],
            [tol(1.70, 0.10), tol(1.25, 0.10), tol(2.50, 0.20)],
            vec![],
        ),
        (
            ("SOD-523", "JEITA SC-79", &["SC-79", "SOD523"]),
            [tol(0.60, 0.10), near],
            [r(0.25, 0.35), r(0.07, 0.20), tol(0.30, 0.10)],
            [tol(1.20, 0.10), tol(0.80, 0.10), tol(1.60, 0.10)],
            vec![],
        ),
        (
            ("SOD-723", "JEITA SC-104A", &["SC-104", "SC-104A", "SOD723"]),
            [tol(0.50, 0.05), near],
            [r(0.24, 0.35), r(0.08, 0.18), r(0.18, 0.38)],
            [tol(1.00, 0.10), tol(0.60, 0.10), tol(1.40, 0.10)],
            vec![],
        ),
        (
            ("SOD-923", common, &["SOD923"]),
            [r(0.34, 0.40), near],
            [r(0.15, 0.25), r(0.07, 0.17), tol(0.19, 0.05)],
            [tol(0.80, 0.05), tol(0.60, 0.05), tol(1.00, 0.05)],
            vec![],
        ),
    ];
    (all.into_iter())
        .map(
            |((id, standard, names), [a, a1], [b, c, lp], [d, e, l], more)| {
                let mut rows = vec![
                    ("A", a),
                    ("A1", a1),
                    ("b", b),
                    ("c", c),
                    ("D", d),
                    ("E", e),
                    ("L", l),
                    ("Lp", lp),
                ];
                rows.extend(more);
                // Some standards give only the part of the foot outside the body.
                let typical: &[&str] = match standard {
                    "Common use" | "JEITA SC-79" | "JEITA SC-90" => &["Lp"],
                    _ => &[],
                };
                outline(
                    id,
                    standard,
                    format!("{id} diode with flat leads"),
                    Family::MoldedFlat {
                        prefix: "SODFL".into(),
                    },
                    rows,
                )
                .names(names)
                .typical(typical)
            },
        )
        .collect()
}
