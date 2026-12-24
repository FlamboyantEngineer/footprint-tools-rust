//! Outlines of packages with terminals or balls under the body.

use super::{BGA, DFN, Outline, QFN, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = qfn();
    out.extend(dfn());
    out.extend(small());
    out.extend(grids());
    out
}

fn terminal(e: f64) -> Dim {
    match e {
        e if e > 1.0 => n(0.35, 0.40, 0.48),
        0.95 => n(0.35, 0.40, 0.45),
        0.8 | 0.65 => n(0.25, 0.30, 0.35),
        0.5 => n(0.18, 0.25, 0.30),
        _ => n(0.15, 0.20, 0.25),
    }
}

/// Pin numbers of the packages with the most pins that are not numbered from the top left.
const NUMBERS: [&str; 20] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20",
];

/// Whole numbers without decimals.
fn mm(v: f64) -> String {
    format!("{v}")
}

/// MO-220, MO-241 and MO-248, with typical exposed pads.
fn qfn() -> Vec<Outline> {
    let mut out = Vec::new();
    // Terminals on the left and at the bottom, body, pitch and pad along X and Y.
    for (x, y, bx, by, e, px, py) in [
        (3, 3, 3.0, 3.0, 0.5, 1.45, 1.45),
        (5, 5, 3.0, 3.0, 0.4, 1.65, 1.65),
        (4, 4, 4.0, 4.0, 0.65, 2.10, 2.10),
        (7, 7, 4.0, 4.0, 0.4, 2.60, 2.60),
        (8, 8, 4.0, 4.0, 0.4, 2.70, 2.70),
        (5, 5, 5.0, 5.0, 0.65, 3.15, 3.15),
        (7, 7, 5.0, 5.0, 0.5, 3.15, 3.15),
        (10, 10, 5.0, 5.0, 0.4, 3.60, 3.60),
        (7, 7, 6.0, 6.0, 0.65, 4.25, 4.25),
        (12, 12, 6.0, 6.0, 0.4, 4.40, 4.40),
        (8, 8, 7.0, 7.0, 0.65, 4.70, 4.70),
        (14, 14, 7.0, 7.0, 0.4, 5.60, 5.60),
        (11, 11, 8.0, 8.0, 0.65, 6.45, 6.45),
        (14, 14, 8.0, 8.0, 0.5, 6.20, 6.20),
        (17, 17, 8.0, 8.0, 0.4, 6.30, 6.30),
        (18, 18, 10.0, 10.0, 0.5, 7.70, 7.70),
        (22, 22, 10.0, 10.0, 0.4, 8.10, 8.10),
        (25, 25, 12.0, 12.0, 0.4, 10.00, 10.00),
        (7, 5, 4.0, 5.0, 0.5, 2.65, 3.65),
        (8, 6, 4.0, 5.0, 0.5, 2.65, 3.65),
        (12, 7, 5.0, 7.0, 0.5, 3.15, 5.15),
    ] {
        let pins = 2 * (x + y);
        let id = format!("QFN-{pins}-{}x{}-{e}", mm(bx), mm(by));
        out.push(
            outline(
                id,
                // MO-220 has 28 terminals at most on 4 x 4 mm.
                if (pins, bx) == (32, 4.0) {
                    "Common use (typical)"
                } else {
                    "JEDEC MO-220 (exposed pad typical)"
                },
                format!("QFN-{pins}, {bx:.0} x {by:.0} mm body, {e} mm pitch"),
                Family::NoLeadQuad {
                    pins_x: x,
                    pins_y: y,
                },
                rows(n(0.80, 0.90, 1.00), bx, by, e, 0.40, px, py),
            )
            .classes(QFN)
            .typical(&["D2", "E2"]),
        );
    }
    for (v, x, y, by, py) in [
        ("AA", 5, 2, 3.0, 1.50),
        ("AB", 6, 2, 3.5, 2.00),
        ("AC", 8, 2, 4.5, 3.00),
    ] {
        let pins = 2 * (x + y);
        let mut o = outline(
            format!("MO-241-{v}"),
            "JEDEC MO-241 (exposed pad typical)",
            format!("DHVQFN-{pins}, 2.5 x {by} mm body, 0.5 mm pitch"),
            Family::NoLeadQuad {
                pins_x: x,
                pins_y: y,
            },
            rows(n(0.80, 0.90, 1.00), 2.5, by, 0.5, 0.40, 1.0, py),
        )
        .classes(&["DHVQFN", "QFN", "VQFN", "DHWQFN"])
        .typical(&["D2", "E2"]);
        // Numbered as two rows whose ends turn the corners: 1 and the last are at the top.
        o.numbers = NUMBERS
            .iter()
            .copied()
            .take(pins)
            .skip(1)
            .chain(["1"])
            .collect();
        out.push(o);
    }
    out
}

fn rows(a: Dim, x: f64, y: f64, e: f64, l: f64, px: f64, py: f64) -> Vec<(&'static str, Dim)> {
    vec![
        ("A", a),
        ("A1", n(0.00, 0.02, 0.05)),
        (
            "A3",
            Dim {
                qualifier: crate::dim::Qualifier::Reference,
                ..bsc(0.20)
            },
        ),
        ("b", terminal(e)),
        ("D", bsc(y)),
        ("E", bsc(x)),
        ("D2", tol(py, 0.05)),
        ("E2", tol(px, 0.05)),
        ("e", bsc(e)),
        ("L", tol(l, 0.10)),
    ]
}

/// MO-229 and MO-240, with typical exposed pads.
fn dfn() -> Vec<Outline> {
    let mut out = Vec::new();
    for (pins, bx, by, e, l, px, py) in [
        (8, 2.0, 2.0, 0.5, 0.30, 0.90, 1.60),
        (8, 2.0, 3.0, 0.5, 0.40, 0.60, 2.20),
        (6, 3.0, 3.0, 0.95, 0.40, 1.50, 2.30),
        (12, 3.0, 3.0, 0.45, 0.40, 1.65, 2.40),
        (8, 4.0, 4.0, 0.8, 0.50, 2.40, 3.40),
        (10, 4.0, 4.0, 0.65, 0.40, 2.60, 3.00),
        (12, 3.0, 4.0, 0.5, 0.40, 1.70, 3.30),
        (14, 3.0, 4.0, 0.5, 0.40, 1.70, 3.30),
        (16, 3.0, 5.0, 0.5, 0.40, 1.65, 4.40),
        (8, 6.0, 5.0, 1.27, 0.60, 3.40, 4.00),
    ] {
        let id = format!("DFN-{pins}-{}x{}-{e}", mm(bx), mm(by));
        out.push(
            outline(
                id,
                // MO-229 has no pitch of 0.45 or 1.27 mm.
                if [0.45, 1.27].contains(&e) {
                    "Common use (typical)"
                } else {
                    "JEDEC MO-229 (exposed pad typical)"
                },
                format!("DFN-{pins}, {bx:.0} x {by:.0} mm body, {e} mm pitch"),
                Family::NoLeadDual { pins },
                rows(n(0.70, 0.75, 0.80), bx, by, e, l, px, py),
            )
            .classes(DFN)
            .typical(&["D2", "E2"]),
        );
    }
    out.push(
        outline(
            "MO-240-AA",
            "JEDEC MO-240 (exposed pad typical)",
            "Power transistor with the outline of an SO-8, 5.15 x 6.15 mm, 1.27 mm pitch",
            Family::NoLeadDual { pins: 8 },
            vec![
                ("A", n(0.90, 1.05, 1.20)),
                ("A1", r(0.00, 0.05)),
                ("A3", n(0.23, 0.28, 0.33)),
                ("b", n(0.33, 0.41, 0.51)),
                ("D", bsc(5.15)),
                ("D1", n(4.50, 4.90, 5.10)),
                ("E", bsc(6.15)),
                ("E1", n(5.50, 5.80, 6.10)),
                ("D2", tol(4.00, 0.20)),
                ("E2", tol(3.60, 0.20)),
                ("e", bsc(1.27)),
                ("L", n(0.51, 0.61, 0.71)),
            ],
        )
        .names(&["PDFN-8", "PDFN56", "TDSON-8", "POWERPAK-SO-8", "SUPERSO8"])
        .classes(DFN)
        .typical(&["D2", "E2"]),
    );
    let small = |v: &str, title: &str, a: Dim, metal: Dim, pad: [Dim; 2]| {
        outline(
            format!("MO-240-{v}"),
            if v == "BA" {
                "JEDEC MO-240 (exposed pad typical)"
            } else {
                "JEDEC MO-240"
            },
            title,
            Family::NoLeadDual { pins: 8 },
            vec![
                ("A", a),
                ("A1", r(0.00, 0.05)),
                ("A3", metal),
                ("b", n(0.23, 0.30, 0.40)),
                ("D", bsc(3.30)),
                ("D1", n(2.70, 3.05, 3.20)),
                ("E", bsc(3.30)),
                ("E1", n(2.65, 2.90, 3.20)),
                ("D2", pad[1]),
                ("E2", pad[0]),
                ("e", bsc(0.65)),
                ("L", n(0.30, 0.43, 0.56)),
            ],
        )
        .classes(DFN)
    };
    let title = "Power transistor, 3.3 x 3.3 mm, 0.65 mm pitch";
    out.push(
        small(
            "BA",
            title,
            n(0.90, 1.05, 1.20),
            n(0.23, 0.28, 0.33),
            [tol(1.70, 0.20), tol(2.25, 0.20)],
        )
        .names(&["PDFN33", "TSDSON-8"])
        .typical(&["D2", "E2"]),
    );
    out.push(small(
        "CA",
        &format!("{title}, 0.75 mm high"),
        tol(0.75, 0.05),
        tol(0.20, 0.05),
        [tol(1.60, 0.20), tol(2.10, 0.20)],
    ));
    out.push(
        outline(
            "MO-240-DA",
            "JEDEC MO-240",
            "Power transistor, 5 x 6 mm, 1.27 mm pitch, 0.55 mm high",
            Family::NoLeadDual { pins: 8 },
            vec![
                ("A", n(0.45, 0.55, 0.65)),
                ("A1", r(0.00, 0.05)),
                ("A3", bsc(0.15)),
                ("b", n(0.35, 0.40, 0.48)),
                ("D", bsc(5.00)),
                ("E", bsc(6.00)),
                ("D2", tol(4.00, 0.20)),
                ("E2", tol(3.40, 0.20)),
                ("e", bsc(1.27)),
                ("L", n(0.50, 0.60, 0.75)),
            ],
        )
        .classes(DFN)
        .typical(&["A3"]),
    );
    out
}

/// Diodes, transistors and crystals with two to four terminals.
fn small() -> Vec<Outline> {
    let dfn = |prefix: &str, pins: usize| Family::Dfn {
        prefix: prefix.into(),
        pins,
    };
    let two = |x: f64, y: f64, a: Dim, l: f64, b: f64, e: f64| {
        vec![
            ("A", a),
            ("A1", n(0.00, 0.02, 0.05)),
            ("D", tol(y, 0.05)),
            ("E", tol(x, 0.05)),
            ("L", tol(l, 0.05)),
            ("b", tol(b, 0.05)),
            ("e", bsc(e)),
        ]
    };
    let mut out = vec![
        outline(
            "DFN1006-2",
            "Common use (typical)",
            "Diode, 1.0 x 0.6 mm, two terminals",
            dfn("DIODFN", 2),
            two(1.0, 0.6, n(0.40, 0.48, 0.50), 0.25, 0.50, 0.65),
        )
        .names(&["SOD-882", "X1-DFN1006-2"])
        .typical(&["*"]),
        outline(
            "DFN0603-2",
            "JEDEC MO-236",
            "Diode, 0.6 x 0.3 mm, two terminals",
            dfn("DIODFN", 2),
            vec![
                ("A", tol(0.30, 0.02)),
                ("A1", r(0.00, 0.05)),
                ("b", tol(0.25, 0.05)),
                ("D", bsc(0.30)),
                ("E", bsc(0.60)),
                ("e", bsc(0.35)),
                ("e2", bsc(0.172)),
                ("L", tol(0.19, 0.05)),
                ("L1", tol(0.18, 0.05)),
            ],
        )
        .names(&["SOD-962", "X3-DFN0603-2", "MO-236-AD-1"]),
    ];
    let mut three = two(1.0, 0.6, n(0.40, 0.48, 0.50), 0.25, 0.15, 0.65);
    three.extend([("e1", bsc(0.35)), ("b1", tol(0.50, 0.05))]);
    out.push(
        outline(
            "DFN1006-3",
            "Common use (typical)",
            "Transistor, 1.0 x 0.6 mm, three terminals",
            dfn("TRXDFN", 3),
            three,
        )
        .names(&["SOT-883", "SC-101", "X2-DFN1006-3"])
        .typical(&["*"]),
    );
    // Crystals and oscillators by their size in tenths.
    for (id, prefix, x, y, a, l, b, e, e1, names) in [
        (
            "XTAL-2016-4",
            "XTALDFN",
            2.0,
            1.6,
            0.55,
            0.65,
            0.55,
            1.30,
            1.00,
            &["CRYSTAL-2016-4PIN", "CRYSTAL_SMD_2016-4PIN"] as &[&str],
        ),
        (
            "XTAL-2520-4",
            "XTALDFN",
            2.5,
            2.0,
            0.60,
            0.80,
            0.65,
            1.65,
            1.25,
            &["CRYSTAL-2520-4PIN", "CRYSTAL_SMD_2520-4PIN"],
        ),
        (
            "XTAL-3225-4",
            "XTALDFN",
            3.2,
            2.5,
            0.80,
            0.90,
            0.80,
            2.20,
            1.65,
            &["CRYSTAL-3225-4PIN", "CRYSTAL_SMD_3225-4PIN"],
        ),
        (
            "XTAL-5032-4",
            "XTALDFN",
            5.0,
            3.2,
            1.10,
            1.20,
            0.95,
            3.70,
            2.20,
            &["CRYSTAL-5032-4PIN", "CRYSTAL_SMD_5032-4PIN"],
        ),
        (
            "OSC-3225-4",
            "OSCDFN",
            3.2,
            2.5,
            1.20,
            0.90,
            0.80,
            2.20,
            1.65,
            &["OSCILLATOR-3225-4PIN", "OSCILLATOR_SMD_3225-4PIN"],
        ),
        (
            "OSC-5032-4",
            "OSCDFN",
            5.0,
            3.2,
            1.20,
            1.20,
            1.00,
            3.60,
            2.20,
            &["OSCILLATOR-5032-4PIN", "OSCILLATOR_SMD_5032-4PIN"],
        ),
        (
            "OSC-7050-4",
            "OSCDFN",
            7.0,
            5.0,
            1.80,
            1.40,
            1.20,
            5.08,
            3.80,
            &["OSCILLATOR-7050-4PIN", "OSCILLATOR_SMD_7050-4PIN"],
        ),
    ] {
        let mut rows = two(x, y, max(a), l, b, e);
        rows.push(("e1", bsc(e1)));
        let what = if prefix.starts_with("XTAL") {
            "Crystal"
        } else {
            "Oscillator"
        };
        out.push(
            outline(
                id,
                "Common use (typical)",
                format!("{what}, {x} x {y} mm, four terminals"),
                dfn(prefix, 4),
                rows,
            )
            .names(names)
            .typical(&["*"]),
        );
    }
    out
}

/// More grids of balls, and lands.
fn grids() -> Vec<Outline> {
    let ball = |e: f64| match e {
        1.27 => [n(0.60, 0.75, 0.90), n(0.50, 0.60, 0.70)],
        1.0 => [n(0.50, 0.60, 0.70), n(0.40, 0.50, 0.60)],
        0.8 => [n(0.40, 0.45, 0.50), n(0.27, 0.32, 0.37)],
        0.65 => [n(0.27, 0.32, 0.37), n(0.16, 0.21, 0.26)],
        0.5 => [n(0.25, 0.30, 0.35), n(0.15, 0.20, 0.25)],
        _ => [n(0.20, 0.25, 0.30), n(0.13, 0.18, 0.23)],
    };
    let mut out = Vec::new();
    for (cols, rows, bx, by, e, a, standard) in [
        (7, 17, 14.0, 22.0, 1.27, 2.40, "JEDEC MS-028 (typical)"),
        (6, 8, 6.0, 8.0, 0.75, 1.20, "JEDEC MO-207 (typical)"),
        (7, 7, 5.0, 5.0, 0.65, 1.00, "JEDEC MO-225 (typical)"),
        (10, 10, 9.0, 9.0, 0.8, 1.20, "JEDEC MO-205 (typical)"),
        (12, 12, 7.0, 7.0, 0.5, 1.00, "JEDEC MO-195 (typical)"),
        (12, 12, 13.0, 13.0, 1.0, 1.40, "JEDEC MO-192 (typical)"),
        (14, 14, 12.0, 12.0, 0.8, 1.20, "JEDEC MO-205 (typical)"),
        (18, 18, 19.0, 19.0, 1.0, 2.20, "JEDEC MS-034 (typical)"),
        (22, 22, 23.0, 23.0, 1.0, 2.60, "JEDEC MS-034 (typical)"),
        (26, 26, 27.0, 27.0, 1.0, 2.60, "JEDEC MS-034 (typical)"),
        (30, 30, 31.0, 31.0, 1.0, 2.60, "JEDEC MS-034 (typical)"),
        (20, 20, 27.0, 27.0, 1.27, 2.60, "JEDEC MS-034 (typical)"),
        (6, 6, 2.6, 2.6, 0.4, 0.60, "JEDEC MO-211 (typical)"),
    ] {
        let [b, a1] = ball(e);
        let count = rows * cols;
        out.push(
            outline(
                format!("BGA-{count}-{}x{}-{e:?}", mm(bx), mm(by)),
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
            .typical(&["A", "A1", "b"]),
        );
    }
    out
}
