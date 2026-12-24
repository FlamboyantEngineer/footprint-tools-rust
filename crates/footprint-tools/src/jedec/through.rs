//! Outlines of through-hole packages.

use super::{Names, Outline, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = dual_in_line();
    out.extend(in_line());
    out.extend(axial());
    out.extend(radial());
    out
}

/// A row in thousandths of an inch, to the hundredth of a millimetre.
fn mil(min: f64, nom: f64, max: f64) -> Dim {
    let mm = |v: f64| (v * 2.54).round() / 100.0;
    n(mm(min), mm(nom), mm(max))
}

/// The same without a nominal.
fn mils(min: f64, max: f64) -> Dim {
    Dim {
        nom: None,
        ..mil(min, min, max)
    }
}

/// What the sizes of one registration of dual-in-line packages share.
struct Dual {
    prefix: &'static str,
    /// What they are called before the pin count, in their titles and by others.
    title: &'static str,
    kinds: &'static [&'static str],
    /// Between the rows, and between the leads of one.
    row: f64,
    pitch: f64,
    /// All rows but the length and those two.
    rows: Vec<(&'static str, Dim)>,
    /// Width of the leads at the ends of those sizes that have half ones there.
    half: Dim,
}

/// The leads at the ends of a size: like the others, or cut to the half that is inwards.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    Full,
    Half,
}

impl Dual {
    fn size(
        &self,
        id: &str,
        pins: usize,
        standard: &'static str,
        long: Dim,
        ends: Ends,
    ) -> Outline {
        let mut rows = self.rows.clone();
        rows.extend([("D", long), ("e", bsc(self.pitch)), ("eA", bsc(self.row))]);
        if ends == Ends::Half {
            rows.push(("b3", self.half));
        }
        let pitch = if self.pitch < 2.5 {
            format!("{} mm pitch, ", self.pitch)
        } else {
            String::new()
        };
        let family = Family::DualInLine {
            prefix: self.prefix.into(),
            pins,
        };
        let what = format!("{}-{pins}, {pitch}rows {} mm apart", self.title, self.row);
        outline(id, standard, what, family, rows).classes(self.kinds)
    }
}

/// MS-001, MS-010, MS-011 and others of plastic, and MS-030 to MS-032 of ceramic.
fn dual_in_line() -> Vec<Outline> {
    let mut out = plastic();
    out.extend(ceramic());
    out.extend(oscillators());
    out
}

const DIP: &[&str] = &["DIP", "PDIP", "DIL"];
const CDIP: &[&str] = &["CDIP", "CERDIP"];

fn plastic() -> Vec<Outline> {
    use Ends::{Full, Half};
    let dual = |row, rows, half| Dual {
        prefix: "DIP",
        title: "DIP",
        kinds: DIP,
        row,
        pitch: 2.54,
        rows,
        half,
    };
    let ms001 = dual(
        7.62,
        vec![
            ("A", max(5.33)),
            ("A1", r(0.38, 0.76)),
            ("A2", mil(115.0, 130.0, 195.0)),
            ("b", mil(14.0, 18.0, 22.0)),
            ("b1", mil(45.0, 60.0, 70.0)),
            ("c", mil(8.0, 10.0, 14.0)),
            ("E1", mil(240.0, 250.0, 280.0)),
            ("L", mil(115.0, 130.0, 150.0)),
        ],
        mil(30.0, 39.0, 45.0),
    );
    let mo001 = dual(
        7.62,
        vec![
            ("A", r(2.92, 5.46)),
            ("A1", r(0.38, 1.75)),
            ("b", r(0.38, 0.53)),
            ("b1", r(1.02, 1.78)),
            ("c", r(0.20, 0.30)),
            ("E1", r(5.71, 7.11)),
            ("L", r(2.54, 3.81)),
        ],
        ms001.half,
    );
    let mo095 = dual(
        7.62,
        vec![
            ("A", max(4.57)),
            ("A1", r(0.38, 0.76)),
            ("A2", n(3.05, 3.43, 3.81)),
            ("b", n(0.36, 0.46, 0.56)),
            ("b1", n(1.14, 1.27, 1.52)),
            ("c", n(0.20, 0.25, 0.38)),
            ("E1", n(6.99, 7.24, 7.49)),
            ("L", n(2.79, 3.30, 3.81)),
        ],
        n(0.76, 1.02, 1.14),
    );
    let ms010 = dual(
        10.16,
        vec![
            ("A", max(5.33)),
            ("A1", r(0.38, 0.76)),
            ("A2", mil(125.0, 140.0, 195.0)),
            ("b", mil(14.0, 18.0, 22.0)),
            ("b1", mil(45.0, 60.0, 65.0)),
            ("c", mils(9.0, 15.0)),
            ("E1", mil(330.0, 360.0, 390.0)),
            ("L", mil(115.0, 130.0, 160.0)),
        ],
        ms001.half,
    );
    let ms011 = dual(
        15.24,
        vec![
            ("A", max(6.35)),
            ("A1", r(0.38, 0.76)),
            ("A2", mils(125.0, 195.0)),
            ("b", mils(14.0, 22.0)),
            ("b1", mils(30.0, 70.0)),
            ("c", mils(8.0, 15.0)),
            ("E1", mils(485.0, 580.0)),
            ("L", mils(115.0, 200.0)),
        ],
        ms001.half,
    );
    let mo015 = dual(
        15.24,
        vec![
            ("A", mils(170.0, 200.0)),
            ("A1", mils(15.0, 50.0)),
            ("b", mils(16.0, 22.0)),
            ("b1", mils(45.0, 67.0)),
            ("c", mils(9.0, 15.0)),
            ("E1", mils(530.0, 560.0)),
            ("L", mils(120.0, 150.0)),
        ],
        ms001.half,
    );
    let mo016 = dual(
        22.86,
        vec![
            ("A", max(5.59)),
            ("A1", r(0.38, 0.76)),
            ("A2", n(3.81, 4.32, 4.83)),
            ("b", n(0.36, 0.46, 0.56)),
            ("b1", n(1.27, 1.52, 1.78)),
            ("c", n(0.20, 0.25, 0.38)),
            ("E1", n(20.07, 20.32, 21.34)),
            ("L", n(2.79, 3.30, 3.81)),
        ],
        ms001.half,
    );
    let common = "Common use (typical)";
    vec![
        ms001
            .size("DIP-4", 4, common, r(4.70, 5.16), Full)
            .typical(&["*"]),
        mo001.size("DIP-6", 6, "JEDEC MO-001-AM", r(8.13, 9.39), Full),
        ms001.size(
            "DIP-8",
            8,
            "JEDEC MS-001-BA",
            mil(355.0, 365.0, 400.0),
            Half,
        ),
        ms001.size(
            "DIP-14",
            14,
            "JEDEC MS-001-AA",
            mil(735.0, 750.0, 775.0),
            Full,
        ),
        ms001.size(
            "DIP-16",
            16,
            "JEDEC MS-001-BB",
            mil(735.0, 755.0, 775.0),
            Half,
        ),
        ms001.size(
            "DIP-18",
            18,
            "JEDEC MS-001-AC",
            mil(880.0, 900.0, 920.0),
            Full,
        ),
        ms001.size(
            "DIP-20",
            20,
            "JEDEC MS-001-AD",
            mil(980.0, 1030.0, 1060.0),
            Full,
        ),
        ms001.size(
            "DIP-22",
            22,
            "JEDEC MS-001-AE",
            mil(1145.0, 1155.0, 1165.0),
            Full,
        ),
        ms001.size(
            "DIP-24",
            24,
            "JEDEC MS-001-AF",
            mil(1230.0, 1250.0, 1280.0),
            Full,
        ),
        mo095.size(
            "DIP-28",
            28,
            "JEDEC MO-095-AH",
            n(34.16, 34.67, 35.18),
            Half,
        ),
        ms010.size(
            "DIP-22-10.16",
            22,
            "JEDEC MS-010-AA",
            mil(1065.0, 1085.0, 1120.0),
            Full,
        ),
        ms010.size(
            "DIP-24-10.16",
            24,
            "JEDEC MS-010-AB",
            mil(1165.0, 1185.0, 1220.0),
            Full,
        ),
        ms011.size(
            "DIP-24-15.24",
            24,
            "JEDEC MS-011-AA",
            mils(1150.0, 1290.0),
            Full,
        ),
        ms011.size(
            "DIP-28-15.24",
            28,
            "JEDEC MS-011-AB",
            mils(1380.0, 1565.0),
            Full,
        ),
        mo015.size("DIP-32", 32, "JEDEC MO-015-AP", mils(1600.0, 1670.0), Full),
        ms011.size("DIP-40", 40, "JEDEC MS-011-AC", mils(1980.0, 2095.0), Full),
        ms011.size("DIP-48", 48, "JEDEC MS-011-AD", mils(2385.0, 2480.0), Full),
        mo016.size(
            "DIP-64",
            64,
            "JEDEC MO-016-AD",
            n(81.28, 81.53, 81.79),
            Full,
        ),
    ]
}

/// The rows that the ceramic ones have besides the height, the width and the length.
fn sealed(high: f64, width: Dim) -> Vec<(&'static str, Dim)> {
    vec![
        ("A", max(high)),
        ("A1", r(0.38, 0.76)),
        ("A2", mils(140.0, 175.0)),
        ("b", mils(15.0, 23.0)),
        ("b1", mils(45.0, 65.0)),
        ("c", mils(8.0, 14.0)),
        ("E1", width),
        ("L", mils(125.0, 200.0)),
    ]
}

fn ceramic() -> Vec<Outline> {
    use Ends::{Full, Half};
    let dual = |row, rows| Dual {
        prefix: "CDIP",
        title: "Ceramic DIP",
        kinds: CDIP,
        row,
        pitch: 2.54,
        rows,
        half: mils(23.0, 45.0),
    };
    let ms030 = dual(7.62, sealed(5.08, mil(280.0, 288.0, 296.0)));
    let ms032 = dual(15.24, sealed(5.72, mil(512.0, 520.0, 528.0)));
    vec![
        ms030.size(
            "CDIP-8",
            8,
            "JEDEC MO-036-AA",
            mil(372.0, 380.0, 388.0),
            Half,
        ),
        ms030.size(
            "CDIP-14",
            14,
            "JEDEC MS-030-AB",
            mil(752.0, 760.0, 780.0),
            Full,
        ),
        ms030.size(
            "CDIP-16",
            16,
            "JEDEC MS-030-AC",
            mil(752.0, 760.0, 780.0),
            Half,
        ),
        ms030.size(
            "CDIP-18",
            18,
            "JEDEC MS-030-AD",
            mil(882.0, 890.0, 910.0),
            Full,
        ),
        ms030.size(
            "CDIP-20",
            20,
            "JEDEC MS-030-AE",
            mil(942.0, 950.0, 970.0),
            Half,
        ),
        ms032.size(
            "CDIP-24",
            24,
            "JEDEC MS-032-AA",
            mil(1242.0, 1250.0, 1270.0),
            Full,
        ),
        ms032.size(
            "CDIP-28",
            28,
            "JEDEC MS-032-AB",
            mil(1442.0, 1450.0, 1470.0),
            Full,
        ),
        ms032.size(
            "CDIP-40",
            40,
            "JEDEC MS-032-AD",
            mil(2042.0, 2050.0, 2070.0),
            Full,
        ),
    ]
}

/// Oscillators in a metal can on the pins of a DIP.
fn oscillators() -> Vec<Outline> {
    let mut out = Vec::new();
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
            r(2.65, 3.55),
            r(0.69, 0.89),
        ),
        (
            "DO-201AD",
            "JEDEC DO-201-AD",
            // DO-27 is what the parts are called; the AA of DO-201 that it was has thinner leads.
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
            r(4.78, 5.33),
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
