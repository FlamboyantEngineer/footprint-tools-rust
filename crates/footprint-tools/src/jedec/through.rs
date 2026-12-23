//! Outlines of through-hole packages.

use super::{Names, Outline, bsc, max, n, outline, r, tol};
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = dual_in_line();
    out.extend(in_line());
    out.extend(axial());
    out.extend(radial());
    out
}

/// MS-001, MS-010 and MS-011 of plastic, and MS-030 and MS-031 of ceramic.
fn dual_in_line() -> Vec<Outline> {
    let mut out = Vec::new();
    for (pins, row, long, standard) in [
        (4, 7.62, r(4.70, 5.16), "JEDEC MS-001"),
        (6, 7.62, r(6.86, 7.62), "JEDEC MS-001"),
        (8, 7.62, n(9.02, 9.27, 10.16), "JEDEC MS-001-BA"),
        (14, 7.62, n(18.67, 19.05, 19.69), "JEDEC MS-001-AA"),
        (16, 7.62, n(18.67, 19.18, 19.69), "JEDEC MS-001-BB"),
        (18, 7.62, n(22.35, 22.86, 23.37), "JEDEC MS-001-AC"),
        (20, 7.62, n(24.89, 26.16, 26.92), "JEDEC MS-001-AD"),
        (22, 7.62, n(27.43, 27.94, 28.45), "JEDEC MS-001"),
        (24, 7.62, n(31.24, 31.75, 32.51), "JEDEC MS-001-AF"),
        (28, 7.62, n(34.29, 35.56, 36.32), "JEDEC MO-095"),
        (22, 10.16, n(26.67, 27.94, 28.45), "JEDEC MS-010"),
        (24, 10.16, n(29.97, 31.75, 32.26), "JEDEC MS-010"),
        (24, 15.24, n(29.34, 31.75, 32.77), "JEDEC MS-011-AA"),
        (28, 15.24, n(35.05, 36.83, 39.75), "JEDEC MS-011-AB"),
        (32, 15.24, n(41.02, 41.91, 42.67), "JEDEC MS-011"),
        (40, 15.24, n(50.29, 51.69, 53.21), "JEDEC MS-011-AC"),
        (48, 15.24, n(60.71, 61.47, 63.12), "JEDEC MS-011-AD"),
        (64, 22.86, n(79.25, 81.28, 83.31), "Common use (typical)"),
    ] {
        let narrow = row < 8.0;
        let body = match row {
            7.62 => n(6.10, 6.35, 7.11),
            10.16 => n(8.38, 8.89, 9.40),
            15.24 => n(12.32, 13.72, 14.73),
            _ => n(20.07, 20.57, 21.08),
        };
        out.push(
            outline(
                if narrow || (pins > 28 && row < 16.0) || row > 16.0 {
                    format!("DIP-{pins}")
                } else {
                    format!("DIP-{pins}-{row}")
                },
                standard,
                format!("DIP-{pins}, rows {row} mm apart"),
                Family::DualInLine {
                    prefix: "DIP".into(),
                    pins,
                },
                vec![
                    ("A", max(if narrow { 5.33 } else { 6.35 })),
                    ("A1", r(0.38, 0.76)),
                    ("A2", n(2.92, 3.30, 4.95)),
                    ("b", n(0.36, 0.46, 0.56)),
                    ("b1", n(1.14, 1.52, 1.78)),
                    ("c", n(0.20, 0.25, 0.36)),
                    ("D", long),
                    ("E1", body),
                    ("e", bsc(2.54)),
                    ("eA", bsc(row)),
                    ("L", n(2.92, 3.30, 3.81)),
                ],
            )
            .classes(&["DIP", "PDIP", "DIL"]),
        );
    }
    for (pins, long) in [
        (8, 9.91),
        (14, 19.43),
        (16, 19.43),
        (18, 22.86),
        (20, 24.26),
        (24, 32.00),
        (28, 36.83),
        (40, 52.07),
    ] {
        let row = if pins > 20 { 15.24 } else { 7.62 };
        out.push(
            outline(
                format!("CDIP-{pins}"),
                "MIL-STD-1835 (typical)",
                format!("Ceramic DIP-{pins}, rows {row} mm apart"),
                Family::DualInLine {
                    prefix: "CDIP".into(),
                    pins,
                },
                vec![
                    ("A", max(if pins > 20 { 5.72 } else { 5.08 })),
                    ("A1", r(0.38, 1.52)),
                    ("b", n(0.36, 0.46, 0.58)),
                    ("b1", n(1.14, 1.52, 1.65)),
                    ("c", n(0.20, 0.25, 0.38)),
                    ("D", tol(long, 0.40)),
                    ("E1", tol(if pins > 20 { 13.97 } else { 7.24 }, 0.35)),
                    ("e", bsc(2.54)),
                    ("eA", bsc(row)),
                    ("L", r(3.18, 5.08)),
                ],
            )
            .classes(&["CDIP", "CERDIP"])
            .typical(&["*"]),
        );
    }
    for (pins, row, long) in [(14, 7.62, 20.32), (8, 7.62, 12.70)] {
        out.push(
            outline(
                format!("OSC-DIP-{pins}"),
                "Common use (typical)",
                format!("Oscillator can with the pins of a DIP-{pins}"),
                Family::DualInLine {
                    prefix: "OSC".into(),
                    pins,
                },
                vec![
                    ("A", max(5.50)),
                    ("b", tol(0.46, 0.05)),
                    ("D", tol(long, 0.20)),
                    ("E1", tol(12.70, 0.20)),
                    ("e", bsc(2.54)),
                    ("eA", bsc(row)),
                    ("L", tol(6.0, 0.50)),
                ],
            )
            .names(if pins == 14 {
                &["OSCILLATOR_DIP-14"]
            } else {
                &["OSCILLATOR_DIP-8"]
            })
            .typical(&["*"]),
        );
        // Only the corner pins are there.
        if let Some(o) = out.last_mut() {
            o.numbers = if pins == 14 {
                vec!["1", "", "", "", "", "", "7", "8", "", "", "", "", "", "14"]
            } else {
                vec!["1", "", "", "4", "5", "", "", "8"]
            };
        }
    }
    out
}

/// Resistor networks.
fn in_line() -> Vec<Outline> {
    let mut out = Vec::new();
    for pins in 4..=14 {
        // Molded ones, and ones dipped in resin.
        for (id, prefix, what, high, stands, deep) in [
            ("SIP", "SIP", "resistor network", 5.08, r(0.40, 0.90), 2.30),
            (
                "RESISTOR-SIP",
                "RESSIP",
                "dipped resistor network",
                5.08,
                tol(0.60, 0.20),
                2.20,
            ),
        ] {
            let long = pins as f64 * 2.54;
            let dipped = prefix == "RESSIP";
            let long = if dipped { long - 0.10 } else { long };
            let mut rows = vec![
                ("A", max(high)),
                ("A1", stands),
                ("b", tol(0.50, 0.05)),
                ("c", tol(0.25, 0.05)),
                ("D", tol(long, 0.25)),
                ("E1", tol(deep, 0.20)),
                ("e", bsc(2.54)),
                ("L", tol(3.40, 0.30)),
            ];
            if dipped {
                rows.push(("b1", tol(1.10, 0.10)));
            }
            let classes: &[&str] = if dipped {
                &["RESISTOR-SIP", "R_ARRAY_SIP"]
            } else {
                &["SIP", "SIL"]
            };
            out.push(
                outline(
                    format!("{id}-{pins}"),
                    "Common use (typical)",
                    format!("SIP-{pins} {what}, 2.54 mm pitch"),
                    Family::SingleInLine {
                        prefix: prefix.into(),
                        pins,
                    },
                    rows,
                )
                .classes(classes)
                .typical(&["*"]),
            );
        }
    }
    out
}

fn axial() -> Vec<Outline> {
    let mut out = Vec::new();
    for (id, standard, names, l, d, b) in [
        (
            "DO-34",
            "JEDEC DO-204-AG",
            &["DO-204AG", "SOD-68", "DO-34_SOD68"] as Names,
            r(2.16, 3.04),
            r(1.27, 1.90),
            r(0.46, 0.56),
        ),
        (
            "DO-35",
            "JEDEC DO-204-AH",
            &["DO-204AH", "SOD-27", "DO-35_SOD27"],
            n(3.05, 3.90, 4.25),
            r(1.53, 2.00),
            r(0.46, 0.56),
        ),
        (
            "DO-41",
            "JEDEC DO-204-AL",
            &["DO-204AL", "SOD-66", "DO-41_SOD81"],
            r(4.06, 5.21),
            r(2.04, 2.72),
            r(0.71, 0.86),
        ),
        (
            "DO-15",
            "JEDEC DO-204-AC",
            &["DO-204AC", "DO-204-AC"],
            r(5.80, 7.62),
            r(2.60, 3.60),
            r(0.69, 0.89),
        ),
        (
            "DO-201AD",
            "JEDEC DO-201-AD",
            &["DO-201", "DO-201-AD", "DO-27"],
            r(7.20, 9.53),
            r(4.80, 5.30),
            r(1.22, 1.32),
        ),
        (
            "A-405",
            "Common use",
            &["DO-41_A-405"],
            r(4.10, 5.20),
            r(2.00, 2.70),
            r(0.53, 0.64),
        ),
        (
            "DO-201AE",
            "JEDEC DO-201-AE",
            &["DO-201-AE"],
            r(7.50, 9.00),
            r(5.00, 5.60),
            r(0.94, 1.07),
        ),
        (
            "P600",
            "Common use",
            &["R-6", "P600_R-6"],
            r(8.60, 9.10),
            r(8.60, 9.10),
            r(1.20, 1.30),
        ),
    ] {
        out.push(
            outline(
                id,
                standard,
                format!("{id} axial diode"),
                Family::Axial {
                    prefix: "DIOAD".into(),
                    vertical: false,
                },
                vec![("L", l), ("D", d), ("b", b)],
            )
            .names(names),
        );
    }
    for (id, names, l, d, b) in [
        (
            "DIN0204",
            &["R_AXIAL_DIN0204", "AXIAL-0204"] as Names,
            3.6,
            1.6,
            0.5,
        ),
        ("DIN0207", &["R_AXIAL_DIN0207", "AXIAL-0207"], 6.3, 2.5, 0.6),
        ("DIN0309", &["R_AXIAL_DIN0309", "AXIAL-0309"], 9.0, 3.2, 0.6),
        ("DIN0411", &["R_AXIAL_DIN0411", "AXIAL-0411"], 9.9, 3.6, 0.7),
        (
            "DIN0414",
            &["R_AXIAL_DIN0414", "AXIAL-0414"],
            11.9,
            4.5,
            0.8,
        ),
        (
            "DIN0516",
            &["R_AXIAL_DIN0516", "AXIAL-0516"],
            15.5,
            5.0,
            0.8,
        ),
        (
            "DIN0614",
            &["R_AXIAL_DIN0614", "AXIAL-0614"],
            14.3,
            5.7,
            0.8,
        ),
        (
            "DIN0617",
            &["R_AXIAL_DIN0617", "AXIAL-0617"],
            17.0,
            6.0,
            0.8,
        ),
        (
            "DIN0918",
            &["R_AXIAL_DIN0918", "AXIAL-0918"],
            18.0,
            9.0,
            0.8,
        ),
        (
            "DIN0922",
            &["R_AXIAL_DIN0922", "AXIAL-0922"],
            20.0,
            9.0,
            0.8,
        ),
    ] {
        out.push(
            outline(
                id,
                "DIN 44061 and 44064 sizes (typical)",
                format!("{id} axial resistor, {l} x {d} mm"),
                Family::Axial {
                    prefix: "RESAD".into(),
                    vertical: false,
                },
                vec![
                    ("L", tol(l, 0.05 * l)),
                    ("D", tol(d, 0.08 * d)),
                    ("b", tol(b, 0.05)),
                ],
            )
            .names(names)
            .typical(&["*"]),
        );
    }
    out
}

/// Radial electrolytic capacitors, lamps and crystals.
fn radial() -> Vec<Outline> {
    let mut out = Vec::new();
    for (d, e, b, h) in [
        (4.0, 1.5, 0.45, 7.0),
        (5.0, 2.0, 0.50, 11.0),
        (6.3, 2.5, 0.50, 11.0),
        (8.0, 3.5, 0.60, 11.5),
        (10.0, 5.0, 0.60, 12.5),
        (12.5, 5.0, 0.60, 20.0),
        (16.0, 7.5, 0.80, 25.0),
        (18.0, 7.5, 0.80, 35.5),
        (22.0, 10.0, 0.80, 40.0),
    ] {
        out.push(
            outline(
                format!("CAP-RADIAL-{d}x{h}"),
                "Common use (typical)",
                format!("Radial electrolytic capacitor, {d} mm can, {e} mm lead spacing"),
                Family::Radial {
                    pins: 2,
                    prefix: "CAPPRD".into(),
                },
                vec![
                    ("A", max(h + 1.0)),
                    ("b", tol(b, 0.05)),
                    ("D", n(d - 0.3, d, d + 0.5)),
                    ("e", bsc(e)),
                ],
            )
            .typical(&["*"]),
        );
    }
    out.extend(film_capacitors());
    for (id, names, l, w, a) in [
        (
            "HC-49-U",
            &["HC-49/U", "CRYSTAL_HC49-U", "HC-49", "HC-18/U"] as Names,
            11.05,
            4.65,
            13.46,
        ),
        (
            "HC-49-US",
            &["HC-49/US", "HC-49S", "CRYSTAL_HC49-4H"],
            11.05,
            4.65,
            4.20,
        ),
    ] {
        out.push(
            outline(
                id,
                "IEC 60122-3 (typical)",
                format!("{id} crystal, {a} mm high"),
                Family::Radial {
                    pins: 2,
                    prefix: "XTALR".into(),
                },
                vec![
                    ("A", max(a)),
                    ("b", tol(0.43, 0.05)),
                    ("e", bsc(4.88)),
                    ("L", tol(l, 0.30)),
                    ("W", tol(w, 0.20)),
                ],
            )
            .names(names)
            .typical(&["*"]),
        );
    }
    out.push(
        outline(
            "HC-49-SMD",
            "Common use (typical)",
            "HC-49 crystal on a surface-mount base",
            Family::Can {
                prefix: "XTAL".into(),
            },
            vec![
                ("A", max(4.30)),
                ("D", tol(4.70, 0.20)),
                ("E", tol(11.40, 0.20)),
                ("L", tol(12.70, 0.30)),
                ("Lp", tol(4.10, 0.30)),
                ("b", tol(0.60, 0.10)),
            ],
        )
        .names(&["HC-49/US-SMD", "CRYSTAL_SMD_HC49-SD"])
        .typical(&["*"]),
    );
    out
}

/// Film capacitors in a box, with two leads or with two on either side.
fn film_capacitors() -> Vec<Outline> {
    // Lead spacing and diameter, and length, width and height of the boxes that have it.
    type Boxes = (f64, f64, &'static [[f64; 3]]);
    let two: [Boxes; 7] = [
        (
            5.0,
            0.50,
            &[
                [7.2, 2.5, 6.5],
                [7.2, 3.5, 7.5],
                [7.2, 4.5, 9.5],
                [7.2, 6.0, 11.0],
            ],
        ),
        (7.5, 0.60, &[[10.0, 4.0, 9.0], [10.0, 5.0, 10.5]]),
        (
            10.0,
            0.60,
            &[[13.0, 4.0, 9.0], [13.0, 5.0, 11.0], [13.0, 6.0, 12.0]],
        ),
        (
            15.0,
            0.80,
            &[
                [18.0, 5.0, 11.0],
                [18.0, 6.0, 12.0],
                [18.0, 7.5, 13.5],
                [18.0, 8.5, 14.5],
                [18.0, 11.0, 18.5],
            ],
        ),
        (
            22.5,
            0.80,
            &[
                [26.5, 6.0, 15.0],
                [26.5, 7.0, 16.0],
                [26.5, 8.5, 16.5],
                [26.5, 10.5, 18.5],
            ],
        ),
        (
            27.5,
            0.80,
            &[
                [31.5, 11.0, 21.0],
                [31.5, 13.0, 25.0],
                [31.5, 15.0, 24.5],
                [31.5, 18.0, 33.0],
            ],
        ),
        (
            37.5,
            1.00,
            &[[41.5, 16.0, 28.5], [41.5, 20.0, 39.5], [41.5, 28.0, 42.5]],
        ),
    ];
    // The same with two leads on either side, and how far those are apart.
    let four: [(f64, f64, f64, [f64; 3]); 5] = [
        (37.5, 10.2, 1.00, [41.5, 20.0, 39.5]),
        (37.5, 10.2, 1.00, [41.5, 28.0, 42.5]),
        (37.5, 20.3, 1.00, [41.5, 30.0, 45.0]),
        (52.5, 20.3, 1.20, [57.5, 30.0, 45.0]),
        (52.5, 20.3, 1.20, [57.5, 35.0, 50.0]),
    ];
    let two = (two.into_iter())
        .flat_map(|(e, b, boxes)| boxes.iter().map(move |size| (e, None, b, *size)));
    let four = four
        .into_iter()
        .map(|(e, e1, b, size)| (e, Some(e1), b, size));
    two.chain(four)
        .map(|(e, e1, b, [l, w, h])| {
            let mut rows = vec![
                ("A", tol(h, 0.30)),
                ("b", tol(b, 0.05)),
                ("e", bsc(e)),
                ("L", tol(l, 0.30)),
                ("W", tol(w, 0.30)),
            ];
            rows.extend(e1.map(|v| ("e1", bsc(v))));
            let pins = if e1.is_some() { 4 } else { 2 };
            let more = if e1.is_some() { "-4" } else { "" };
            outline(
                format!("CAP-FILM-{l}x{w}x{h}{more}"),
                "Common use (typical)",
                if e1.is_some() {
                    format!("Film capacitor in a box, leads 1 and 2 on one side and 3 and 4 on the other, {e} mm apart")
                } else {
                    format!("Film capacitor in a box, {e} mm lead spacing")
                },
                Family::Radial {
                    pins,
                    prefix: "CAPRR".into(),
                },
                rows,
            )
            .typical(&["*"])
        })
        .collect()
}
