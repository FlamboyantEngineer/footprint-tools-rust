//! Outlines of through-hole packages.

use super::{Outline, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::{Family, Form};

type Names = &'static [&'static str];

pub(super) fn all() -> Vec<Outline> {
    let mut out = dual_in_line();
    out.extend(in_line());
    out.extend(flanged());
    out.extend(cans());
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

/// Resistor networks and TO-92.
fn in_line() -> Vec<Outline> {
    let mut out = Vec::new();
    for pins in 4..=14 {
        out.push(
            outline(
                format!("SIP-{pins}"),
                "Common use (typical)",
                format!("SIP-{pins} resistor network, 2.54 mm pitch"),
                Family::SingleInLine {
                    prefix: "SIP".into(),
                    pins,
                },
                vec![
                    ("A", max(5.08)),
                    ("A1", r(0.40, 0.90)),
                    ("b", tol(0.50, 0.05)),
                    ("c", tol(0.25, 0.05)),
                    ("D", tol(pins as f64 * 2.54, 0.25)),
                    ("E1", tol(2.30, 0.20)),
                    ("e", bsc(2.54)),
                    ("L", tol(3.40, 0.30)),
                ],
            )
            .classes(&["SIP", "SIL", "R_ARRAY_SIP"])
            .typical(&["*"]),
        );
    }
    let to92 = |e: f64, standoff: f64| {
        vec![
            ("A", n(standoff + 4.32, standoff + 4.80, standoff + 5.33)),
            ("A1", tol(standoff, 0.20)),
            ("b", r(0.41, 0.53)),
            ("c", r(0.36, 0.44)),
            ("D", n(4.44, 4.80, 5.21)),
            ("E1", n(3.18, 3.70, 4.19)),
            ("e", bsc(e)),
            ("L", tol(3.30, 0.30)),
        ]
    };
    let half = || Family::SingleInLine {
        prefix: "TO".into(),
        pins: 3,
    };
    out.push(
        outline(
            "TO-92",
            "JEDEC TO-226-AA",
            "TO-92, leads as they come, 1.27 mm apart",
            half(),
            to92(1.27, 2.0),
        )
        .names(&[
            "TO-92-3",
            "TO-92_INLINE",
            "TO-226",
            "TO-226AA",
            "TO-226-AA",
            "SOT-54",
            "SC-43",
        ]),
    );
    out.push(
        outline(
            "TO-92-WIDE",
            "JEDEC TO-226-AA",
            "TO-92 with its leads spread to 2.54 mm",
            half(),
            to92(2.54, 4.0),
        )
        .names(&["TO-92_INLINE_WIDE", "TO-92L-WIDE"]),
    );
    out
}

/// One flange-mounted outline: standard, leads, pitch, dimensions.
struct Flanged {
    id: &'static str,
    standard: &'static str,
    names: Names,
    pins: usize,
    e: f64,
    /// Lead width and thickness.
    lead: [Dim; 2],
    /// Width, thickness, length of the body with its flange, and of the bare flange.
    body: [Dim; 3],
    bare: f64,
    /// Hole in the flange and its distance from the end.
    hole: Option<[f64; 2]>,
    /// Back of the flange to the leads.
    back: Dim,
    /// Length of the wide part of the leads.
    wide: f64,
}

fn flanged() -> Vec<Outline> {
    let to220 = [tol(10.10, 0.40), tol(4.50, 0.25), n(14.70, 15.65, 16.00)];
    let to247 = [
        n(15.49, 15.87, 16.26),
        n(4.70, 5.00, 5.31),
        n(20.80, 21.00, 21.46),
    ];
    let thin = [n(0.64, 0.80, 0.96), n(0.36, 0.50, 0.61)];
    let thick = [n(1.00, 1.20, 1.40), n(0.40, 0.60, 0.80)];
    let mut out = Vec::new();
    for f in [
        Flanged {
            id: "TO-220-3",
            standard: "JEDEC TO-220-AB",
            names: &["TO-220", "TO-220AB", "TO-220-AB", "SC-46"],
            pins: 3,
            e: 2.54,
            lead: thin,
            body: to220,
            bare: 6.40,
            hole: Some([3.70, 2.80]),
            back: r(2.20, 2.92),
            wide: 3.80,
        },
        Flanged {
            id: "TO-220-2",
            standard: "JEDEC TO-220-AC",
            names: &["TO-220AC", "TO-220-AC"],
            pins: 2,
            e: 5.08,
            lead: thin,
            body: to220,
            bare: 6.40,
            hole: Some([3.70, 2.80]),
            back: r(2.20, 2.92),
            wide: 3.80,
        },
        Flanged {
            id: "TO-220-5",
            standard: "JEDEC TO-220-BA",
            names: &["PENTAWATT", "TO-220-BA"],
            pins: 5,
            e: 1.70,
            lead: thin,
            body: to220,
            bare: 6.40,
            hole: Some([3.70, 2.80]),
            back: r(2.20, 2.92),
            wide: 3.80,
        },
        Flanged {
            id: "TO-247-3",
            standard: "JEDEC TO-247-AC",
            names: &["TO-247", "TO-247AC", "TO-247-AC", "TO-247AD", "SOT-429"],
            pins: 3,
            e: 5.45,
            lead: thick,
            body: to247,
            bare: 0.0,
            hole: Some([3.60, 6.17]),
            back: r(2.20, 2.60),
            wide: 4.20,
        },
        Flanged {
            id: "TO-247-2",
            standard: "JEDEC TO-247",
            names: &["TO-247-2L"],
            pins: 2,
            e: 10.90,
            lead: thick,
            body: to247,
            bare: 0.0,
            hole: Some([3.60, 6.17]),
            back: r(2.20, 2.60),
            wide: 4.20,
        },
        Flanged {
            id: "TO-264-3",
            standard: "JEDEC TO-264-AA",
            names: &["TO-264", "TO-264AA", "TO-264-AA"],
            pins: 3,
            e: 5.45,
            lead: thick,
            body: [tol(19.90, 0.30), tol(5.00, 0.20), tol(26.00, 0.30)],
            bare: 0.0,
            hole: Some([3.30, 6.00]),
            back: r(2.60, 3.00),
            wide: 3.00,
        },
        Flanged {
            id: "TO-218-3",
            standard: "JEDEC TO-218-AC",
            names: &["TO-218", "TO-218AC", "TO-218-AC", "SOT-93"],
            pins: 3,
            e: 5.475,
            lead: thick,
            body: [tol(15.20, 0.50), tol(4.80, 0.20), tol(20.35, 0.50)],
            bare: 7.80,
            hole: Some([4.10, 4.20]),
            back: r(2.60, 3.00),
            wide: 3.50,
        },
        Flanged {
            id: "TO-3P-3",
            standard: "JEITA SC-65",
            names: &["TO-3P", "SC-65"],
            pins: 3,
            e: 5.45,
            lead: thick,
            body: [tol(15.60, 0.30), tol(4.80, 0.20), tol(19.90, 0.30)],
            bare: 0.0,
            hole: Some([3.20, 5.00]),
            back: r(1.20, 1.80),
            wide: 3.50,
        },
        Flanged {
            id: "TO-126-3",
            standard: "JEDEC TO-225-AA",
            names: &["TO-126", "TO-225", "TO-225AA", "TO-225-AA", "SOT-32"],
            pins: 3,
            e: 2.29,
            lead: [n(0.61, 0.75, 0.88), n(0.39, 0.50, 0.63)],
            body: [
                n(7.40, 7.60, 8.00),
                n(2.40, 2.70, 3.25),
                n(10.60, 10.90, 11.10),
            ],
            bare: 0.0,
            hole: Some([3.10, 3.80]),
            back: r(0.90, 1.30),
            wide: 2.00,
        },
        Flanged {
            id: "TO-251-3",
            standard: "JEDEC TO-251-AA",
            names: &["TO-251", "TO-251AA", "TO-251-AA", "IPAK"],
            pins: 3,
            e: 2.286,
            lead: [r(0.64, 0.89), r(0.46, 0.61)],
            body: [r(6.35, 6.73), r(2.18, 2.39), r(6.90, 7.40)],
            bare: 1.05,
            hole: None,
            back: r(0.89, 1.14),
            wide: 2.00,
        },
        Flanged {
            id: "TO-262-3",
            standard: "JEDEC TO-262-AA",
            names: &["TO-262", "TO-262AA", "TO-262-AA", "I2PAK"],
            pins: 3,
            e: 2.54,
            lead: thin,
            body: [r(9.65, 10.67), r(4.06, 4.83), r(9.70, 11.20)],
            bare: 1.35,
            hole: None,
            back: r(2.20, 2.92),
            wide: 3.60,
        },
    ] {
        for lying in [false, true] {
            // A lying part turns its leads around, and keeps its names behind the standing one.
            let id = if lying {
                format!("{}-LYING", f.id)
            } else {
                f.id.to_owned()
            };
            let mut rows = vec![
                ("A", f.body[1]),
                ("b", f.lead[0]),
                ("c", f.lead[1]),
                ("D", f.body[0]),
                ("e", bsc(f.e)),
                ("H", f.body[2]),
                ("L1", bsc(if lying { f.wide.max(3.0) } else { f.wide })),
                ("L", tol(3.30, 0.30)),
                ("Q", f.back),
            ];
            if f.bare > 0.0 {
                rows.push(("H1", bsc(f.bare)));
            }
            if let Some([p, q]) = f.hole {
                rows.extend([("P", bsc(p)), ("Q1", bsc(q))]);
            }
            let mut o = outline(
                id,
                f.standard,
                format!(
                    "{}, {}, {} mm pitch",
                    f.id,
                    if lying {
                        "lying on its flange"
                    } else {
                        "standing"
                    },
                    f.e
                ),
                Family::Flange {
                    prefix: "TO".into(),
                    pins: f.pins,
                    lying,
                },
                rows,
            )
            .names(f.names)
            .typical(&["L", "L1"]);
            o.other = lying.then_some(f.id);
            o.pin1_mark = false;
            out.push(o);
        }
    }
    out
}

/// Round metal cans, and the TO-3.
fn cans() -> Vec<Outline> {
    type Can = (
        &'static str,
        &'static str,
        Names,
        usize,
        &'static [&'static str],
        [Dim; 4],
        f64,
    );
    let (small, big) = (n(0.41, 0.46, 0.53), n(0.41, 0.46, 0.53));
    let to18 = [
        n(5.31, 5.50, 5.84),
        n(4.52, 4.70, 4.95),
        n(4.32, 4.80, 5.33),
        small,
    ];
    let to46 = [
        n(5.31, 5.50, 5.84),
        n(4.52, 4.70, 4.95),
        n(1.65, 1.90, 2.16),
        small,
    ];
    let to5 = [
        n(8.89, 9.10, 9.40),
        n(8.00, 8.30, 8.51),
        n(6.10, 6.35, 6.60),
        big,
    ];
    let to99 = [
        n(8.51, 9.10, 9.40),
        n(7.75, 8.20, 8.51),
        n(4.19, 4.45, 4.70),
        big,
    ];
    let all: [Can; 9] = [
        (
            "TO-18-3",
            "JEDEC TO-206-AA",
            &["TO-18", "TO-206AA", "TO-206-AA", "SOT-18"],
            4,
            &["1", "2", "3", ""],
            to18,
            2.54,
        ),
        (
            "TO-46-3",
            "JEDEC TO-206-AB",
            &["TO-46", "TO-206AB", "TO-206-AB"],
            4,
            &["1", "2", "3", ""],
            to46,
            2.54,
        ),
        (
            "TO-72-4",
            "JEDEC TO-206-AF",
            &["TO-72", "TO-206AF", "TO-206-AF"],
            4,
            &[],
            to18,
            2.54,
        ),
        (
            "TO-5-3",
            "JEDEC TO-205-AA",
            &["TO-5", "TO-205AA", "TO-205-AA"],
            4,
            &["1", "2", "3", ""],
            to5,
            5.08,
        ),
        (
            "TO-39-3",
            "JEDEC TO-205-AD",
            &["TO-39", "TO-205AD", "TO-205-AD", "TO-205AF"],
            4,
            &["1", "2", "3", ""],
            to5,
            5.08,
        ),
        (
            "TO-99-8",
            "JEDEC MO-002-AK",
            &["TO-99", "TO-5-8", "MO-002-AK"],
            8,
            &[],
            to99,
            5.08,
        ),
        (
            "TO-78-8",
            "JEDEC MO-002-AL",
            &["TO-78", "MO-002-AL"],
            8,
            &[],
            to99,
            5.08,
        ),
        (
            "TO-100-10",
            "JEDEC MO-006-AF",
            &["TO-100", "TO-5-10", "MO-006-AF"],
            10,
            &[],
            to99,
            5.84,
        ),
        (
            "TO-8-3",
            "JEDEC TO-233-AA",
            &["TO-8", "TO-233AA", "TO-233-AA"],
            4,
            &["1", "2", "3", ""],
            [
                tol(14.40, 0.40),
                tol(13.20, 0.30),
                tol(7.50, 0.60),
                n(0.66, 0.76, 0.86),
            ],
            7.10,
        ),
    ];
    all.into_iter()
        .map(
            |(id, standard, names, pins, numbers, [d, d1, a, b], circle)| {
                let family = Family::RoundCan {
                    prefix: "TO".into(),
                    pins,
                };
                let rows = vec![
                    ("A", a),
                    ("A1", bsc(0.40)),
                    ("b", b),
                    ("D", d),
                    ("D1", d1),
                    ("e", bsc(circle)),
                    ("L", tol(3.50, 0.50)),
                ];
                let mut o = outline(id, standard, format!("{id} metal can"), family, rows)
                    .names(names)
                    .typical(&["A1", "L"]);
                o.numbers = numbers.to_vec();
                o
            },
        )
        .chain([to3()])
        .collect()
}

/// The TO-3: a rhombic flange with two screws, which are the third contact.
fn to3() -> Outline {
    outline(
        "TO-3",
        "JEDEC TO-204-AA",
        "TO-3 power transistor with two pins and two screws",
        Family::RoundCan {
            prefix: "TO".into(),
            pins: 2,
        },
        vec![
            ("A", n(6.35, 8.00, 11.43)),
            ("A1", bsc(0.0)),
            ("b", n(0.97, 1.02, 1.09)),
            ("D", n(25.15, 25.80, 26.67)),
            ("D1", n(19.00, 20.00, 22.23)),
            ("E", n(37.80, 39.00, 40.13)),
            ("e", bsc(10.92)),
            ("F", bsc(1.68)),
            ("L", tol(9.00, 1.00)),
            ("P", n(3.84, 4.00, 4.20)),
            ("Q", bsc(30.15)),
        ],
    )
    .names(&["TO-3-2", "TO-204", "TO-204AA", "TO-204-AA"])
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
    out.extend(lamps());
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

/// Lamps with a round or a rectangular lens.
fn lamps() -> Vec<Outline> {
    let lamp = |id: &'static str, what: &str, round: bool, pins, rows: Vec<(&'static str, Dim)>| {
        let mut all = vec![
            ("A1", bsc(1.5)),
            ("b", tol(0.50, 0.05)),
            ("c", tol(0.50, 0.05)),
            ("e", bsc(2.54)),
        ];
        all.extend(rows);
        let prefix = if round { "LEDRD" } else { "LEDRR" }.into();
        let family = Family::Radial { prefix, pins };
        outline(id, "Common use (typical)", what, family, all).typical(&["*"])
    };
    // Lens and flange diameters, and the height above the leads' shoulders.
    let domed = |d: f64, flange: f64, high: f64| {
        vec![
            ("A", max(high + 1.5)),
            ("D", tol(d, 0.20)),
            ("D1", tol(flange, 0.20)),
        ]
    };
    let block = |d: f64, x: f64, y: f64, low: f64, high: f64| {
        vec![
            ("A", max(high + 1.5)),
            ("A2", tol(low, 0.20)),
            ("D", tol(d, 0.20)),
            ("L", tol(x, 0.20)),
            ("W", tol(y, 0.20)),
        ]
    };
    let boxed = |x: f64, y: f64, high: f64| {
        vec![
            ("A", max(high + 1.5)),
            ("L", tol(x, 0.20)),
            ("W", tol(y, 0.20)),
        ]
    };
    vec![
        lamp(
            "LED-1.8MM",
            "Round lamp, 1.8 mm, on a block",
            true,
            2,
            block(1.8, 3.3, 2.4, 1.6, 3.4),
        )
        .names(&["LED_D1.8MM", "LED_D1.8MM_W3.3MM_H2.4MM", "T-3/4"]),
        lamp(
            "LED-2MM-TOWER",
            "Tower lamp, 2 mm, flat on top",
            true,
            2,
            block(2.0, 4.0, 2.8, 1.6, 5.0),
        )
        .names(&["LED_D2.0MM_W4.0MM_H2.8MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp("LED-3MM", "Round lamp, 3 mm", true, 2, domed(3.0, 3.8, 5.3))
            .names(&["LED_D3.0MM", "T-1"]),
        lamp(
            "LED-3MM-FLAT",
            "Round lamp, 3 mm, flat on top",
            true,
            2,
            domed(3.0, 3.8, 4.8),
        )
        .names(&["LED_D3.0MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp(
            "LED-3MM-3",
            "Round lamp of two colors, 3 mm, three leads",
            true,
            3,
            domed(3.0, 3.8, 5.3),
        )
        .names(&["LED_D3.0MM-3"]),
        lamp("LED-5MM", "Round lamp, 5 mm", true, 2, domed(5.0, 5.8, 8.6))
            .names(&["LED_D5.0MM", "T-1-3/4"]),
        lamp(
            "LED-5MM-FLAT",
            "Round lamp, 5 mm, flat on top",
            true,
            2,
            domed(5.0, 5.8, 7.0),
        )
        .names(&["LED_D5.0MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp(
            "LED-5MM-3",
            "Round lamp of two colors, 5 mm, three leads",
            true,
            3,
            domed(5.0, 5.8, 8.6),
        )
        .names(&["LED_D5.0MM-3"]),
        lamp(
            "LED-5MM-4",
            "Round lamp of three colors, 5 mm, four leads",
            true,
            4,
            domed(5.0, 5.8, 8.6),
        )
        .names(&["LED_D5.0MM-4_RGB_WIDE_PINS", "LED_D5.0MM-4_RGB"]),
        lamp(
            "LED-8MM",
            "Round lamp, 8 mm",
            true,
            2,
            domed(8.0, 9.0, 11.0),
        )
        .names(&["LED_D8.0MM"]),
        lamp(
            "LED-10MM",
            "Round lamp, 10 mm",
            true,
            2,
            domed(10.0, 11.0, 13.5),
        )
        .names(&["LED_D10.0MM"]),
        lamp(
            "LED-RECT-5X2",
            "Rectangular lamp, 5 x 2 mm",
            false,
            2,
            boxed(5.0, 2.0, 7.1),
        )
        .names(&["LED_RECTANGULAR_W5.0MM_H2.0MM"]),
        lamp(
            "LED-SIDE-4.5X1.6",
            "Side-viewing lamp, 4.5 x 1.6 mm",
            false,
            2,
            boxed(4.5, 1.6, 5.7),
        )
        .names(&["LED_SIDEEMITTER_RECTANGULAR_W4.5MM_H1.6MM"])
        .form(Form::SideView),
    ]
}
