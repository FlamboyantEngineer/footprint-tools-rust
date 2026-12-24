//! More variations of the registrations whose usual sizes are built in elsewhere: those with metal
//! for the board to cool, thinner bodies and more sizes.

use super::super::leaded::TSSOP;
use super::super::{Outline, Rows, THIN_EXIT, bsc, max, n, r, tol};
use super::{Group, Size, inches3, without};

/// The standards give the least size of a pad, or leave a wide range.
const PAD: &[&str] = &["D2", "E2"];

pub(super) fn all() -> Vec<Outline> {
    let mut out = soic();
    out.extend(ssop());
    out.extend(msop());
    out.extend(tsop());
    out.extend(tssop());
    out
}

fn pad(along: f64, across: f64) -> Rows {
    vec![("D2", bsc(along)), ("E2", bsc(across))]
}

/// Height, standoff and body thickness, of which the standard gives the highest and the least.
fn low(high: f64, standoff: f64, least: f64) -> Rows {
    vec![
        ("A", max(high)),
        ("A1", r(0.00, standoff)),
        ("A2", r(least, high)),
    ]
}

/// MS-012 and MS-013.
fn soic() -> Vec<Outline> {
    let b = r(0.31, 0.51);
    let g = Group {
        id: "MS-012",
        standard: "JEDEC MS-012",
        kinds: &["SOIC", "SO", "SOP", "SOIC-N", "SOICN"],
        rows: vec![
            ("c", r(0.10, 0.25)),
            ("E", n(5.80, 6.00, 6.20)),
            ("E1", n(3.80, 3.90, 4.00)),
            ("L", r(0.40, 1.27)),
        ],
        exit: None,
        typical: &[],
    };
    let mut out = Vec::new();
    out.extend(g.outlines(vec![
        Size("CA", 8, 1.27, b, tol(5.00, 0.10), low(1.66, 0.10, 1.46)),
        Size("CC", 16, 1.27, b, tol(9.90, 0.10), low(1.66, 0.10, 1.46)),
    ]));
    let cooled = |high, least, along, across| {
        let mut rows = low(high, 0.15, least);
        rows.extend(pad(along, across));
        rows
    };
    // MS-012-BA is with the packages for a heat sink.
    let g = Group {
        kinds: &["HSOP", "SOIC", "SOP", "SO", "PSOP"],
        typical: PAD,
        ..g
    };
    out.extend(g.outlines(vec![
        Size(
            "BB",
            14,
            1.27,
            b,
            tol(8.65, 0.10),
            cooled(1.70, 1.25, 1.50, 1.00),
        ),
        Size(
            "BC",
            16,
            1.27,
            b,
            tol(9.90, 0.10),
            cooled(1.70, 1.25, 1.50, 1.00),
        ),
    ]));
    let g = Group {
        id: "MS-013",
        standard: "JEDEC MS-013",
        kinds: &["SOIC", "SO", "SOP", "SOIC-W", "SOICW"],
        rows: vec![
            ("c", r(0.10, 0.33)),
            ("E", n(10.00, 10.30, 10.65)),
            ("E1", tol(7.50, 0.10)),
            ("L", r(0.40, 1.27)),
        ],
        exit: None,
        typical: &[],
    };
    let high = vec![
        ("A", r(2.35, 2.65)),
        ("A1", r(0.10, 0.30)),
        ("A2", r(2.05, 2.55)),
    ];
    out.extend(g.outlines(vec![
        Size("AG", 8, 1.27, b, tol(5.85, 0.20), high),
        Size("CA", 16, 1.27, b, tol(10.20, 0.20), low(1.66, 0.10, 1.46)),
        Size("CG", 8, 1.27, b, tol(5.00, 0.20), low(1.66, 0.10, 1.46)),
    ]));
    let g = Group {
        kinds: &["HSOP", "SOIC", "SOP", "SO", "PSOP"],
        typical: PAD,
        ..g
    };
    for (v, pins, long) in [
        ("BA", 16, 10.30),
        ("BB", 18, 11.55),
        ("BC", 20, 12.80),
        ("BD", 24, 15.40),
        ("BE", 28, 17.90),
        ("BF", 14, 9.00),
    ] {
        let rows = cooled(2.50, 2.05, 3.00, 2.00);
        out.push(g.outline(Size(v, pins, 1.27, b, tol(long, 0.20), rows)));
    }
    out
}

/// MO-137 with metal below.
fn ssop() -> Vec<Outline> {
    let g = Group {
        id: "MO-137",
        standard: "JEDEC MO-137",
        kinds: &["QSOP", "SSOP", "HSSOP"],
        rows: vec![
            ("c", r(0.10, 0.25)),
            ("E", n(5.79, 6.00, 6.20)),
            ("E1", n(3.81, 3.90, 3.99)),
            ("L", r(0.41, 1.27)),
        ],
        exit: None,
        typical: PAD,
    };
    let b = r(0.20, 0.30);
    let rows = |along, across| {
        let mut rows = low(1.70, 0.10, 1.25);
        rows.extend([("D2", along), ("E2", across)]);
        rows
    };
    let square = || rows(inches3(0.076, 0.090, 0.104), inches3(0.082, 0.096, 0.110));
    let long = || rows(inches3(0.110, 0.130, 0.150), inches3(0.076, 0.090, 0.104));
    g.outlines(vec![
        Size("BA", 14, 0.635, b, tol(4.90, 0.10), square()),
        Size("BA-1", 14, 0.635, b, tol(4.90, 0.10), long()),
        Size("BB", 16, 0.635, b, tol(4.90, 0.10), square()),
        Size("BB-1", 16, 0.635, b, tol(4.90, 0.10), long()),
    ])
    .collect()
}

/// MO-187.
fn msop() -> Vec<Outline> {
    let g = Group {
        id: "MO-187",
        standard: "JEDEC MO-187",
        kinds: &["MSOP", "HMSOP", "VSSOP", "HVSSOP", "TSSOP"],
        rows: vec![
            ("A", max(1.10)),
            ("A1", r(0.00, 0.15)),
            ("A2", n(0.75, 0.85, 0.95)),
            ("c", r(0.08, 0.23)),
            ("E", tol(4.90, 0.15)),
            ("E1", tol(3.00, 0.10)),
            ("L", n(0.40, 0.60, 0.80)),
        ],
        exit: Some(THIN_EXIT),
        typical: PAD,
    };
    let d = tol(3.00, 0.10);
    let pad = || vec![("D2", r(0.75, 2.50)), ("E2", r(0.75, 2.50))];
    let mut out: Vec<_> = g
        .outlines(vec![
            Size("AA-T", 8, 0.65, r(0.22, 0.38), d, pad()),
            Size("BA-T", 10, 0.5, r(0.17, 0.33), d, pad()),
        ])
        .collect();
    let g = Group {
        kinds: &["VSSOP", "MSOP", "TSSOP", "SSOP"],
        typical: &[],
        ..g
    };
    let small = vec![
        ("A", max(1.00)),
        ("A2", n(0.60, 0.70, 0.85)),
        ("E", bsc(3.10)),
        ("E1", bsc(2.30)),
        ("L", n(0.15, 0.28, 0.40)),
    ];
    let thick = vec![
        ("A", max(1.35)),
        ("A2", n(1.00, 1.10, 1.20)),
        ("E", bsc(4.00)),
        ("E1", bsc(2.80)),
        ("L", n(0.20, 0.40, 0.60)),
    ];
    out.extend(g.outlines(vec![
        Size("CA", 8, 0.5, r(0.17, 0.33), bsc(2.00), small),
        Size("DA", 8, 0.65, r(0.15, 0.30), bsc(2.95), thick),
    ]));
    out
}

/// MS-024: the bodies with leads left out, and the longer ones.
fn tsop() -> Vec<Outline> {
    let g = Group {
        id: "MS-024",
        standard: "JEDEC MS-024",
        kinds: &["TSOP-II", "TSOP"],
        rows: vec![
            ("A", max(1.20)),
            ("A1", r(0.05, 0.15)),
            ("A2", n(0.95, 1.00, 1.05)),
            ("c", r(0.10, 0.21)),
            ("E", tol(11.76, 0.20)),
            ("E1", tol(10.16, 0.13)),
            ("L", n(0.40, 0.50, 0.60)),
        ],
        exit: Some(THIN_EXIT),
        typical: &[],
    };
    let (wide, middle, narrow) = (r(0.30, 0.52), r(0.30, 0.45), r(0.22, 0.38));
    let size = |v, pins, e, b, long| g.outline(Size(v, pins, e, b, tol(long, 0.13), vec![]));
    vec![
        without(size("AB", 28, 1.27, wide, 18.41), &[7, 8, 21, 22]),
        without(size("AC", 44, 0.8, middle, 18.41), &[11, 12, 33, 34]),
        without(
            size("BB", 50, 0.8, middle, 20.95),
            &[12, 13, 14, 37, 38, 39],
        ),
        size("BD", 80, 0.5, r(0.17, 0.27), 20.95),
        size("CA", 36, 1.27, wide, 23.49),
        size("CB", 70, 0.65, narrow, 23.49),
        size("DA", 40, 1.27, wide, 26.03),
        size("EA", 70, 0.8, middle, 28.57),
        size("GA", 54, 0.4, r(0.13, 0.23), 11.20),
    ]
}

/// MO-153 with metal below, and its narrow body.
fn tssop() -> Vec<Outline> {
    let group = |width: f64, a1| Group {
        id: "MO-153",
        standard: "JEDEC MO-153",
        kinds: &["HTSSOP", "TSSOP"],
        rows: vec![
            ("A", max(1.20)),
            ("A1", a1),
            ("A2", n(0.80, 1.00, 1.05)),
            ("c", r(0.09, 0.20)),
            ("E", tol(width + 2.0, 0.20)),
            ("E1", tol(width, 0.10)),
            ("L", n(0.45, 0.60, 0.75)),
        ],
        exit: Some(THIN_EXIT),
        typical: PAD,
    };
    let mut out = Vec::new();
    for (width, e, sizes) in TSSOP {
        let (a1, b) = match e {
            0.65 => (r(0.00, 0.15), r(0.17, 0.30)),
            0.5 => (r(0.05, 0.15), r(0.17, 0.27)),
            _ => (r(0.05, 0.15), r(0.13, 0.23)),
        };
        let across = match width {
            4.4 => 1.50,
            6.1 => 2.10,
            _ => 2.80,
        };
        let g = group(width, a1);
        for (v, pins, long) in sizes {
            // The least length of the pad follows from that of the body, but for a few.
            let along = match (*v, *long) {
                ("HC" | "JC" | "JC-1", _) => 5.90,
                ("GB", _) => 4.90,
                (_, 3.0) => 1.00,
                (_, 5.0) => 1.70,
                (_, 6.5) => 2.20,
                (_, 7.8) => 2.70,
                (_, 9.7) => 3.30,
                (_, 11.0) => 3.80,
                (_, 12.5) => 4.30,
                (_, 14.0) => 4.90,
                _ => 5.90,
            };
            // `T` goes after the letters: DBT-1.
            let v = match v.split_once('-') {
                Some((letters, number)) => format!("{letters}T-{number}"),
                None => format!("{v}T"),
            };
            out.push(g.outline(Size(&v, *pins, e, b, tol(*long, 0.10), pad(along, across))));
        }
    }
    let half = r(0.17, 0.27);
    let narrow = Group {
        kinds: &["TSSOP"],
        typical: &[],
        ..group(2.8, r(0.00, 0.10))
    };
    let d = tol(4.40, 0.10);
    out.push(narrow.outline(Size("PDSO-G16", 16, 0.5, half, d, vec![])));
    let narrow = group(2.8, r(0.00, 0.10));
    out.push(narrow.outline(Size("H-PDSO-G16", 16, 0.5, half, d, pad(3.40, 1.57))));
    out
}
