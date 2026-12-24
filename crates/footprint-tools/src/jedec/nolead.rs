//! Outlines of no-lead packages by their registrations.

use super::{Outline, bsc, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    flanked()
}

/// Two and three terminals with metal up the ends of the body, by MO-343 and MO-340.
fn flanked() -> Vec<Outline> {
    // The names of the variations, body along X and Y, length and width of terminal 1 and of the
    // other, distances of their centres from the middle.
    type Two = (
        [(&'static str, &'static [&'static str]); 2],
        [f64; 2],
        [Dim; 2],
        Dim,
        [f64; 2],
    );
    // Body along X and Y, pitch, distance of the centres and of the large terminal from the middle,
    // and its size.
    type Three = (
        &'static str,
        &'static [&'static str],
        [f64; 2],
        [f64; 3],
        Dim,
        [Dim; 2],
    );
    let flank = [("b3", bsc(0.20)), ("T", r(0.10, 0.16))];
    let mut out = Vec::new();
    let short = n(0.22, 0.25, 0.30);
    let two: [Two; 2] = [
        (
            [("AA", &["SOD-882D"]), ("BA", &[])],
            [1.0, 0.6],
            [short; 2],
            tol(0.50, 0.05),
            [0.325, 0.325],
        ),
        (
            [("CA", &["DFN1608-2"]), ("DA", &[])],
            [1.6, 0.8],
            [n(0.72, 0.75, 0.80), n(0.32, 0.35, 0.40)],
            n(0.67, 0.70, 0.75),
            [0.37, 0.57],
        ),
    ];
    for (variations, [x, y], [first, other], b, [left, right]) in two {
        for ((v, names), a) in variations.into_iter().zip([0.48, 0.38]) {
            let mut rows = vec![
                ("A", tol(a, 0.05)),
                ("A1", n(0.00, 0.02, 0.04)),
                ("b", b),
                ("D", bsc(y)),
                ("E", bsc(x)),
                ("e", bsc(left + right)),
                ("e2", bsc(right)),
                ("L", other),
                ("L1", first),
            ];
            rows.extend(flank);
            out.push(
                outline(
                    format!("MO-343-{v}"),
                    "JEDEC MO-343",
                    format!(
                        "Diode, {x} x {y} mm, {a} mm high, two terminals with metal on the ends"
                    ),
                    Family::Dfn {
                        prefix: "DIODFN".into(),
                        pins: 2,
                    },
                    rows,
                )
                .names(names),
            );
        }
    }
    let small = n(0.20, 0.23, 0.27);
    let three: [Three; 4] = [
        (
            "AA",
            &["DFN1010-3"],
            [1.0, 1.0],
            [0.50, 0.58, 0.19],
            small,
            [n(0.40, 0.43, 0.48), n(0.77, 0.80, 0.85)],
        ),
        (
            "AB",
            &[],
            [1.0, 1.0],
            [0.50, 0.58, 0.17],
            n(0.16, 0.19, 0.24),
            [n(0.45, 0.48, 0.53), n(0.87, 0.90, 0.95)],
        ),
        (
            "BA",
            &["DFN1110-3"],
            [1.0, 1.1],
            [0.65, 0.58, 0.19],
            small,
            [n(0.40, 0.43, 0.48), n(0.87, 0.90, 0.95)],
        ),
        (
            "CA",
            &["DFN1412-3"],
            [1.2, 1.4],
            [0.80, 0.71, 0.26],
            n(0.27, 0.30, 0.35),
            [n(0.47, 0.50, 0.55), n(1.17, 1.20, 1.25)],
        ),
    ];
    for (v, names, [x, y], [pitch, e, right], l, [long, wide]) in three {
        let mut rows = vec![
            ("A", tol(0.48, 0.05)),
            ("A1", n(0.005, 0.02, 0.04)),
            ("b", n(0.22, 0.25, 0.30)),
            ("b1", wide),
            ("D", bsc(y)),
            ("E", bsc(x)),
            ("e", bsc(e)),
            ("e1", bsc(pitch)),
            ("e2", bsc(right)),
            ("L", l),
            ("L1", long),
        ];
        rows.extend(flank);
        out.push(
            outline(
                format!("MO-340-{v}"),
                "JEDEC MO-340",
                format!("Transistor, {y} x {x} mm, three terminals with metal on the ends"),
                Family::Dfn {
                    prefix: "TRXDFN".into(),
                    pins: 3,
                },
                rows,
            )
            .names(names),
        );
    }
    out
}
