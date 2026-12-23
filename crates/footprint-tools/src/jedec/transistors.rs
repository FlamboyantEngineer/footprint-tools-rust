//! Transistors through the board: with a flange, half round and in cans, and bridges of the same
//! forms.

use super::{Names, Outline, bsc, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::{Family, Form};

pub(super) fn all() -> Vec<Outline> {
    let mut out = half_round();
    for f in flanged() {
        out.extend(f.outlines());
    }
    out.extend(cans());
    out.push(to3());
    out
}

/// Id, description, names, leads, the body, and pitch in the board and at the body, offset of the
/// middle pin and standoff.
type Half = (&'static str, &'static str, Names, usize, [Dim; 3], [f64; 4]);

/// TO-92 and its variants, by the pitch and offset of the holes and the standoff that takes.
fn half_round() -> Vec<Outline> {
    // Width, depth and height of the body.
    let usual = [
        n(4.44, 4.80, 5.21),
        n(3.18, 3.70, 4.19),
        n(4.32, 4.80, 5.33),
    ];
    let long = [
        n(4.70, 4.90, 5.10),
        n(3.70, 3.90, 4.10),
        n(7.80, 8.00, 8.20),
    ];
    let wide: Names = &["TO-92_INLINE_WIDE"];
    // Pitch in the board and at the body, offset of the middle pin, standoff.
    let all: [Half; 10] = [
        (
            "TO-92",
            "TO-92, leads as they come, 1.27 mm apart",
            &[
                "TO-92-3",
                "TO-92_INLINE",
                "TO-226",
                "TO-226AA",
                "TO-226-AA",
                "SOT-54",
                "SC-43",
            ],
            3,
            usual,
            [1.27, 1.27, 0.0, 2.0],
        ),
        (
            "TO-92-WIDE",
            "TO-92 with its leads spread to 2.54 mm",
            wide,
            3,
            usual,
            [2.54, 1.27, 0.0, 4.0],
        ),
        (
            "TO-92-TRIANGLE",
            "TO-92 with its middle lead bent forward",
            &["TO-92_HANDSOLDER", "TO-92_STAGGERED"],
            3,
            usual,
            [1.27, 1.27, 1.27, 4.0],
        ),
        (
            "TO-92-WIDE-TRIANGLE",
            "TO-92 with its leads spread to a triangle",
            &["TO-92_WIDE"],
            3,
            usual,
            [2.54, 1.27, 2.54, 5.0],
        ),
        (
            "TO-92-2",
            "TO-92 with two leads",
            &["TO-92-2L"],
            2,
            usual,
            [2.54, 2.54, 0.0, 2.0],
        ),
        (
            "TO-92-2-WIDE",
            "TO-92 with two leads, spread to 5.08 mm",
            &["TO-92-2_WIDE"],
            2,
            usual,
            [5.08, 2.54, 0.0, 4.0],
        ),
        (
            "TO-92L",
            "Long TO-92, 1.27 mm pitch",
            &["TO-92L_INLINE", "TO-92MOD"],
            3,
            long,
            [1.27, 1.27, 0.0, 2.0],
        ),
        (
            "TO-92L-WIDE",
            "Long TO-92 with its leads spread to 2.54 mm",
            &["TO-92L_INLINE_WIDE"],
            3,
            long,
            [2.54, 1.27, 0.0, 4.0],
        ),
        (
            "TO-92S",
            "Flat TO-92 of sensors",
            &["TO-92FLAT", "SOT-33"],
            3,
            [
                n(3.90, 4.00, 4.10),
                n(1.42, 1.52, 1.62),
                n(3.00, 3.15, 3.30),
            ],
            [1.27, 1.27, 0.0, 2.0],
        ),
        (
            "TO-92-MINI",
            "Small TO-92 with two leads, of sensors",
            &["TO-92MINI-2", "SOD-70"],
            2,
            [
                n(3.80, 4.00, 4.20),
                n(2.10, 2.30, 2.50),
                n(3.00, 3.20, 3.40),
            ],
            [2.54, 1.27, 0.0, 3.0],
        ),
    ];
    all.into_iter()
        .map(|(id, what, names, pins, [d, e1, high], [e, own, off, z])| {
            let up = |v: f64| v + z;
            let mut rows = vec![
                (
                    "A",
                    n(up(high.minimum()), up(high.nominal()), up(high.maximum())),
                ),
                ("A1", tol(z, 0.20)),
                ("b", n(0.36, 0.46, 0.56)),
                ("c", n(0.30, 0.40, 0.52)),
                ("D", d),
                ("E1", e1),
                ("e", bsc(e)),
                ("L", tol(3.30, 0.30)),
            ];
            if off > 0.0 {
                rows.push(("e1", bsc(off)));
            }
            if own < e {
                rows.push(("e2", bsc(own)));
            }
            let family = Family::SingleInLine {
                prefix: "TO".into(),
                pins,
            };
            let standard = match id {
                "TO-92" | "TO-92-WIDE" => "JEDEC TO-226-AA",
                "TO-92S" | "TO-92-MINI" | "TO-92-2" => "Common use (typical)",
                _ => "JEDEC TO-226 (typical)",
            };
            outline(id, standard, what, family, rows)
                .names(names)
                .typical(if standard.starts_with("JEDEC TO-226-AA") {
                    &["A1", "L"]
                } else {
                    &["*"]
                })
        })
        .collect()
}

/// One flange-mounted outline.
#[derive(Clone, Copy)]
struct Flanged {
    id: &'static str,
    standard: &'static str,
    names: Names,
    pins: usize,
    /// Pin numbers by position, where some are left out.
    numbers: &'static [&'static str],
    e: f64,
    /// Lead width and thickness, and the width next to the body.
    lead: [Dim; 2],
    shoulder: Dim,
    /// Width there of the middle one of three.
    middle: Option<Dim>,
    /// Width, thickness, length of the body with its flange, and of the bare flange.
    body: [Dim; 3],
    bare: f64,
    /// Thickness of the flange, and cut of its corners.
    metal: Option<Dim>,
    cut: Option<f64>,
    /// Hole in the flange and its distance from the end.
    hole: Option<[f64; 2]>,
    /// Back of the flange to the leads.
    back: Dim,
    /// Length of the leads from the body to the board.
    wide: f64,
    /// How far the first, third, ... pin is set forward.
    stagger: f64,
    form: Option<Form>,
}

impl Flanged {
    fn outlines(self) -> Vec<Outline> {
        // A slab of plastic stands. The others lie too, on their back and on their face, and keep
        // their names behind the standing one.
        let mounts: &[(bool, bool)] = match (self.form, self.hole) {
            (Some(Form::FullPack), _) if self.bare < 1e-6 => &[(false, false)],
            (_, None) => &[(false, false), (true, false)],
            _ => &[(false, false), (true, false), (true, true)],
        };
        (mounts.iter())
            .map(|&(lying, face_down)| self.outline(lying, face_down))
            .collect()
    }

    fn outline(self, lying: bool, face_down: bool) -> Outline {
        let (suffix, how) = match (lying, face_down) {
            (false, _) => ("", "standing"),
            (_, false) => ("-LYING", "lying on its flange"),
            _ => ("-FACE-DOWN", "lying on its face"),
        };
        let mut rows = vec![
            ("A", self.body[1]),
            ("b", self.lead[0]),
            ("b1", self.shoulder),
            ("c", self.lead[1]),
            ("D", self.body[0]),
            ("e", bsc(self.e)),
            ("H", self.body[2]),
            (
                "L1",
                bsc(if lying { self.wide.max(3.8) } else { self.wide }),
            ),
            ("L", tol(3.30, 0.30)),
            ("Q", self.back),
        ];
        rows.extend(self.middle.map(|v| ("b2", v)));
        rows.extend(self.metal.map(|v| ("A2", v)));
        rows.extend(self.cut.map(|v| ("S", bsc(v))));
        if self.bare > 0.0 {
            rows.push(("H1", bsc(self.bare)));
        }
        if let Some([p, q]) = self.hole {
            rows.extend([("P", bsc(p)), ("Q1", bsc(q))]);
        }
        if self.stagger > 0.0 {
            rows.push(("e2", bsc(self.stagger)));
        }
        let family = Family::Flange {
            prefix: if self.id.starts_with("TO") {
                "TO"
            } else {
                "BR"
            }
            .into(),
            pins: self.pins,
            lying,
            face_down,
        };
        let what = format!("{}, {how}, {} mm pitch", self.id, self.e);
        let mut o = outline(
            format!("{}{suffix}", self.id),
            self.standard,
            what,
            family,
            rows,
        )
        .names(self.names)
        .typical(if self.standard.contains("typical") {
            &["*"]
        } else {
            &["L", "L1", "b1", "b2", "A2", "S"]
        });
        o.numbers = self.numbers.to_vec();
        o.other = lying.then_some(self.id);
        o.pin1_mark = false;
        o.form = self.form;
        // The corner over the positive lead of a bridge is cut.
        o.chamfer = (!self.id.starts_with("TO")).then_some(3.2);
        o
    }
}

#[expect(clippy::too_many_lines, reason = "one table of outlines")]
fn flanged() -> Vec<Flanged> {
    let to220 = Flanged {
        id: "TO-220-3",
        standard: "JEDEC TO-220-AB",
        names: &["TO-220", "TO-220AB", "TO-220-AB", "SC-46"],
        pins: 3,
        numbers: &[],
        e: 2.54,
        lead: [n(0.61, 0.75, 0.88), n(0.36, 0.50, 0.61)],
        shoulder: n(1.14, 1.27, 1.55),
        middle: None,
        body: [
            n(10.00, 10.20, 10.40),
            n(4.40, 4.50, 4.60),
            n(14.70, 15.65, 16.00),
        ],
        bare: 6.40,
        metal: Some(n(1.22, 1.27, 1.32)),
        cut: None,
        hole: Some([3.70, 2.80]),
        back: r(2.20, 2.92),
        wide: 3.80,
        stagger: 0.0,
        form: None,
    };
    let fine = Flanged {
        lead: [n(0.60, 0.70, 0.80), n(0.35, 0.45, 0.55)],
        shoulder: n(0.60, 0.70, 0.80),
        stagger: 5.08,
        wide: 7.0,
        standard: "Common use (typical)",
        ..to220
    };
    let multiwatt = Flanged {
        body: [
            n(19.60, 20.00, 20.20),
            n(4.80, 5.00, 5.00),
            n(17.40, 17.50, 17.60),
        ],
        bare: 6.80,
        metal: Some(tol(1.60, 0.05)),
        cut: Some(2.20),
        hole: Some([3.75, 2.80]),
        back: n(2.55, 2.65, 2.75),
        ..fine
    };
    let full = Flanged {
        id: "TO-220F-3",
        standard: "JEITA SC-67",
        names: &[
            "TO-220F",
            "TO-220FP",
            "TO-220FP-3",
            "TO-220FPAB",
            "TO-220-3_FULLPACK",
            "SC-67",
            "ITO-220AB",
        ],
        lead: [n(0.61, 0.75, 1.00), n(0.45, 0.55, 0.70)],
        shoulder: n(1.15, 1.35, 1.70),
        body: [
            n(10.00, 10.20, 10.40),
            n(4.40, 4.60, 4.75),
            n(15.70, 15.90, 16.40),
        ],
        bare: 6.80,
        metal: Some(n(2.50, 2.60, 2.70)),
        cut: Some(0.5),
        hole: Some([3.20, 3.30]),
        back: n(2.50, 2.70, 2.76),
        wide: 3.50,
        form: Some(Form::FullPack),
        ..to220
    };
    let full_fine = Flanged {
        lead: fine.lead,
        shoulder: fine.shoulder,
        stagger: 3.70,
        wide: 6.0,
        standard: "Common use (typical)",
        ..full
    };
    let to247 = Flanged {
        id: "TO-247-3",
        standard: "JEDEC TO-247-AC",
        names: &["TO-247", "TO-247AC", "TO-247-AC", "TO-247AD", "SOT-429"],
        e: 5.45,
        lead: [n(1.00, 1.20, 1.40), n(0.40, 0.60, 0.80)],
        shoulder: n(2.00, 2.20, 2.40),
        middle: Some(n(3.00, 3.20, 3.40)),
        body: [
            n(15.49, 15.87, 16.26),
            n(4.70, 5.00, 5.31),
            n(20.80, 21.00, 21.46),
        ],
        bare: 0.0,
        metal: None,
        cut: None,
        hole: Some([3.60, 6.17]),
        back: r(2.20, 2.60),
        wide: 4.20,
        ..to220
    };
    let to264 = Flanged {
        id: "TO-264-3",
        standard: "JEDEC TO-264-AA",
        names: &["TO-264", "TO-264AA", "TO-264-AA"],
        shoulder: tol(2.50, 0.20),
        middle: Some(tol(3.00, 0.20)),
        body: [tol(19.90, 0.30), tol(5.00, 0.20), tol(26.00, 0.30)],
        hole: Some([3.30, 6.00]),
        back: r(2.60, 3.00),
        wide: 3.00,
        ..to247
    };
    let to218 = Flanged {
        id: "TO-218-3",
        standard: "JEDEC TO-218-AC",
        names: &["TO-218", "TO-218AC", "TO-218-AC", "SOT-93"],
        e: 5.475,
        lead: to247.lead,
        shoulder: tol(1.80, 0.20),
        body: [tol(15.20, 0.50), tol(4.80, 0.20), tol(20.35, 0.50)],
        bare: 7.80,
        metal: Some(tol(1.40, 0.10)),
        cut: Some(1.50),
        hole: Some([4.10, 4.20]),
        back: r(2.60, 3.00),
        wide: 3.50,
        ..to220
    };
    let to3p = Flanged {
        id: "TO-3P-3",
        standard: "JEITA SC-65",
        names: &["TO-3P", "SC-65"],
        e: 5.45,
        shoulder: tol(2.00, 0.20),
        middle: Some(tol(3.00, 0.20)),
        body: [tol(15.60, 0.30), tol(4.80, 0.20), tol(19.90, 0.30)],
        bare: 0.60,
        metal: Some(tol(1.50, 0.15)),
        cut: Some(2.00),
        hole: Some([3.20, 5.00]),
        back: r(1.20, 1.80),
        ..to218
    };
    let to126 = Flanged {
        id: "TO-126-3",
        standard: "JEDEC TO-225-AA",
        names: &["TO-126", "TO-225", "TO-225AA", "TO-225-AA", "SOT-32"],
        e: 2.29,
        lead: [n(0.61, 0.75, 0.88), n(0.39, 0.50, 0.63)],
        shoulder: n(0.61, 0.75, 0.88),
        body: [
            n(7.40, 7.60, 8.00),
            n(2.40, 2.70, 3.25),
            n(10.60, 10.90, 11.10),
        ],
        bare: 0.0,
        metal: None,
        hole: Some([3.10, 3.80]),
        back: r(0.90, 1.30),
        wide: 2.00,
        ..to220
    };
    let to251 = Flanged {
        id: "TO-251-3",
        standard: "JEDEC TO-251-AA",
        names: &["TO-251", "TO-251AA", "TO-251-AA", "IPAK", "SIPAK"],
        e: 2.286,
        lead: [r(0.64, 0.89), r(0.46, 0.61)],
        shoulder: r(0.76, 1.14),
        body: [r(6.35, 6.73), r(2.18, 2.39), r(6.90, 7.40)],
        bare: 1.05,
        metal: Some(r(0.46, 0.61)),
        hole: None,
        back: r(0.89, 1.14),
        wide: 2.00,
        ..to220
    };
    let to262 = Flanged {
        id: "TO-262-3",
        standard: "JEDEC TO-262-AA",
        names: &["TO-262", "TO-262AA", "TO-262-AA", "I2PAK"],
        body: [r(9.65, 10.67), r(4.06, 4.83), r(9.70, 11.20)],
        bare: 1.35,
        hole: None,
        wide: 3.60,
        ..to220
    };
    // A bridge rectifier: a slab with a screw hole, or without one.
    let gbu = Flanged {
        id: "GBU",
        standard: "Common use (typical)",
        names: &["DIODE_BRIDGE_VISHAY_GBU", "GBU-4", "RS-6"],
        pins: 4,
        e: 5.08,
        lead: [r(1.02, 1.27), r(0.51, 0.66)],
        shoulder: r(2.16, 2.54),
        body: [r(21.80, 22.30), r(3.30, 3.56), r(18.30, 18.80)],
        bare: 0.0,
        metal: None,
        hole: Some([3.80, 7.65]),
        back: r(1.30, 1.60),
        wide: 1.80,
        form: Some(Form::FullPack),
        ..to220
    };
    vec![
        to220,
        Flanged {
            id: "TO-220-2",
            standard: "JEDEC TO-220-AC",
            names: &["TO-220AC", "TO-220-AC"],
            pins: 2,
            e: 5.08,
            ..to220
        },
        Flanged {
            id: "TO-220-4",
            standard: "Common use (typical)",
            names: &["TO-220-4L"],
            pins: 4,
            ..to220
        },
        Flanged {
            id: "TO-220-5",
            standard: "JEDEC TO-220-BA",
            names: &["PENTAWATT", "TO-220-BA"],
            pins: 5,
            e: 1.70,
            shoulder: n(0.61, 0.75, 0.88),
            ..to220
        },
        Flanged {
            id: "TO-220-7",
            names: &["HEPTAWATT"],
            pins: 7,
            e: 1.27,
            ..fine
        },
        Flanged {
            id: "TO-220-9",
            names: &["TO-220-9L"],
            pins: 9,
            e: 0.965,
            lead: [tol(0.508, 0.05), tol(0.381, 0.05)],
            shoulder: tol(0.508, 0.05),
            ..fine
        },
        Flanged {
            id: "TO-220-11",
            names: &["MULTIWATT-11", "MULTIWATT11"],
            pins: 11,
            e: 1.70,
            lead: [n(0.80, 0.90, 0.95), n(0.49, 0.52, 0.55)],
            shoulder: n(0.80, 0.90, 0.95),
            ..multiwatt
        },
        Flanged {
            id: "TO-220-15",
            names: &["MULTIWATT-15", "MULTIWATT15"],
            pins: 15,
            e: 1.27,
            lead: [n(0.66, 0.70, 0.75), n(0.49, 0.52, 0.55)],
            shoulder: n(0.66, 0.70, 0.75),
            ..multiwatt
        },
        Flanged {
            id: "TO-220-8",
            names: &["TO-220-8L"],
            pins: 8,
            e: 1.27,
            stagger: 0.0,
            wide: 3.80,
            lead: [tol(0.60, 0.05), tol(0.45, 0.05)],
            shoulder: tol(0.60, 0.05),
            ..fine
        },
        full,
        Flanged {
            id: "TO-220F-2",
            names: &["TO-220FP-2", "TO-220FPAC", "ITO-220AC"],
            pins: 2,
            e: 5.08,
            ..full
        },
        Flanged {
            id: "TO-220F-4",
            standard: "Common use (typical)",
            names: &["TO-220FP-4"],
            pins: 4,
            ..full
        },
        Flanged {
            id: "TO-220F-5",
            standard: "Common use (typical)",
            names: &["TO-220FP-5", "PENTAWATTF"],
            pins: 5,
            e: 1.70,
            shoulder: full.lead[0],
            ..full
        },
        Flanged {
            id: "TO-220F-7",
            names: &["TO-220FP-7"],
            pins: 7,
            e: 1.27,
            ..full_fine
        },
        Flanged {
            id: "TO-220F-9",
            names: &["TO-220FP-9"],
            pins: 9,
            e: 0.90,
            lead: [tol(0.50, 0.05), tol(0.38, 0.05)],
            shoulder: tol(0.50, 0.05),
            ..full_fine
        },
        to247,
        Flanged {
            id: "TO-247-2",
            standard: "JEDEC TO-247",
            names: &["TO-247-2L"],
            pins: 2,
            e: 10.90,
            ..to247
        },
        Flanged {
            id: "TO-247-4",
            standard: "Common use (typical)",
            names: &["TO-247-4L", "TO-247-4LD", "HIP247-4"],
            pins: 5,
            numbers: &["1", "", "2", "3", "4"],
            e: 2.54,
            lead: [r(1.16, 1.29), r(0.59, 0.66)],
            shoulder: n(1.35, 1.45, 1.55),
            ..to247
        },
        Flanged {
            id: "TO-247-5",
            standard: "Common use (typical)",
            names: &["TO-247-5L"],
            pins: 5,
            e: 2.54,
            shoulder: to247.lead[0],
            ..to247
        },
        to264,
        Flanged {
            id: "TO-264-2",
            names: &["TO-264-2L"],
            pins: 2,
            e: 10.90,
            ..to264
        },
        Flanged {
            id: "TO-264-5",
            standard: "Common use (typical)",
            names: &["TO-264-5L"],
            pins: 5,
            e: 3.81,
            shoulder: tol(1.80, 0.15),
            ..to264
        },
        to218,
        Flanged {
            id: "TO-218-2",
            names: &["TO-218AB", "TO-218-2L"],
            pins: 2,
            e: 10.95,
            ..to218
        },
        to3p,
        Flanged {
            id: "TO-3PB-3",
            standard: "Common use (typical)",
            names: &["TO-3PB"],
            bare: 1.50,
            metal: Some(tol(2.00, 0.15)),
            cut: Some(2.30),
            back: tol(3.10, 0.20),
            ..to3p
        },
        to126,
        Flanged {
            id: "TO-126-2",
            standard: "Common use (typical)",
            names: &["TO-225-2"],
            pins: 2,
            e: 5.08,
            ..to126
        },
        to251,
        Flanged {
            id: "TO-251-2",
            standard: "Common use (typical)",
            names: &["TO-251-2L", "IPAK-2"],
            pins: 2,
            e: 4.572,
            ..to251
        },
        to262,
        Flanged {
            id: "TO-262-5",
            standard: "Common use (typical)",
            names: &["TO-262-5L"],
            pins: 5,
            e: 1.70,
            shoulder: to220.lead[0],
            ..to262
        },
        gbu,
        Flanged {
            id: "GBL",
            names: &["DIODE_BRIDGE_VISHAY_GBL", "GBL-4"],
            lead: [r(0.90, 1.10), r(0.41, 0.51)],
            shoulder: r(1.50, 2.00),
            body: [r(20.00, 20.80), r(3.20, 3.60), r(10.60, 11.40)],
            hole: None,
            ..gbu
        },
        Flanged {
            id: "KBP",
            names: &["DIODE_BRIDGE_VISHAY_KBPM", "KBPM", "KBP-4"],
            e: 3.81,
            lead: [r(0.76, 0.86), r(0.56, 0.71)],
            shoulder: r(1.22, 1.42),
            body: [r(14.22, 15.24), r(3.35, 3.65), r(10.60, 11.68)],
            hole: None,
            wide: 1.50,
            ..gbu
        },
        Flanged {
            id: "KBL",
            names: &["DIODE_BRIDGE_VISHAY_KBL"],
            lead: [r(1.20, 1.30), r(1.20, 1.30)],
            shoulder: r(1.20, 1.30),
            body: [r(18.50, 19.50), r(5.60, 6.50), r(13.70, 14.70)],
            hole: None,
            back: r(2.80, 3.20),
            ..gbu
        },
        Flanged {
            id: "KBU",
            names: &["DIODE_BRIDGE_VISHAY_KBU", "RS-8"],
            lead: [r(1.20, 1.30), r(1.20, 1.30)],
            shoulder: r(1.20, 1.30),
            body: [r(22.70, 23.70), r(6.60, 7.10), r(18.80, 19.30)],
            hole: Some([4.00, 7.50]),
            back: r(3.20, 3.60),
            ..gbu
        },
    ]
}

/// The sizes of a round can: flange, can, height and pins.
type Can = [Dim; 4];

/// Id, standard, names, places of leads, their numbers, the case and its last size.
type Row = (
    &'static str,
    &'static str,
    Names,
    usize,
    &'static [&'static str],
    Can,
    f64,
);

/// Id, sizes of the body and names.
type Square = (&'static str, [f64; 4], Option<f64>, Names);

/// Round metal cans.
fn cans() -> Vec<Outline> {
    let pin = n(0.41, 0.46, 0.53);
    let to18: Can = [
        n(5.31, 5.50, 5.84),
        n(4.52, 4.70, 4.95),
        n(4.32, 4.80, 5.33),
        pin,
    ];
    let to46: Can = [to18[0], to18[1], n(1.65, 1.90, 2.16), pin];
    let to52: Can = [to18[0], to18[1], n(2.92, 3.40, 3.81), pin];
    let to5: Can = [
        n(8.89, 9.10, 9.40),
        n(8.00, 8.30, 8.51),
        n(6.10, 6.35, 6.60),
        pin,
    ];
    let to99: Can = [
        n(8.51, 9.10, 9.40),
        n(7.75, 8.20, 8.51),
        n(4.19, 4.45, 4.70),
        pin,
    ];
    let to8: Can = [
        tol(14.40, 0.40),
        tol(13.20, 0.30),
        tol(7.50, 0.60),
        n(0.66, 0.76, 0.86),
    ];
    let to17: Can = [tol(5.20, 0.20), tol(4.20, 0.20), tol(4.80, 0.40), pin];
    let to38: Can = [tol(17.30, 0.30), tol(12.30, 0.30), tol(8.00, 0.50), to8[3]];
    // Two leads opposite each other, three on the places of four, or six on those of eight.
    let three: &[&str] = &["1", "2", "3", ""];
    let six: &[&str] = &["1", "2", "3", "", "4", "5", "6", ""];
    let common = "Common use (typical)";
    let all: [Row; 34] = [
        (
            "TO-18-3",
            "JEDEC TO-206-AA",
            &["TO-18", "TO-206AA", "TO-206-AA", "SOT-18"],
            4,
            three,
            to18,
            2.54,
        ),
        ("TO-18-2", common, &[], 2, &[], to18, 2.54),
        ("TO-18-4", common, &[], 4, &[], to18, 2.54),
        (
            "TO-46-3",
            "JEDEC TO-206-AB",
            &["TO-46", "TO-206AB", "TO-206-AB"],
            4,
            three,
            to46,
            2.54,
        ),
        ("TO-46-2", common, &[], 2, &[], to46, 2.54),
        ("TO-46-4", common, &[], 4, &[], to46, 2.54),
        (
            "TO-52-3",
            "JEDEC TO-206-AC",
            &["TO-52", "TO-206AC", "TO-206-AC"],
            4,
            three,
            to52,
            2.54,
        ),
        ("TO-52-2", common, &[], 2, &[], to52, 2.54),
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
            three,
            to5,
            5.08,
        ),
        ("TO-5-2", common, &["TO-11-2"], 2, &[], to5, 5.08),
        ("TO-5-4", common, &["TO-12-4", "TO-33-4"], 4, &[], to5, 5.08),
        ("TO-5-6", common, &[], 8, six, to5, 5.08),
        ("TO-11-3", common, &["TO-11"], 4, three, to5, 5.08),
        (
            "TO-39-3",
            "JEDEC TO-205-AD",
            &["TO-39", "TO-205AD", "TO-205-AD", "TO-205AF"],
            4,
            three,
            to5,
            5.08,
        ),
        ("TO-39-2", common, &[], 2, &[], to5, 5.08),
        ("TO-39-4", common, &[], 4, &[], to5, 5.08),
        ("TO-39-6", common, &[], 8, six, to5, 5.08),
        ("TO-39-8", common, &[], 8, &[], to5, 5.08),
        ("TO-39-10", common, &[], 10, &[], to5, 5.84),
        (
            "TO-99-8",
            "JEDEC MO-002-AK",
            &["TO-99", "TO-5-8", "MO-002-AK"],
            8,
            &[],
            to99,
            5.08,
        ),
        ("TO-99-6", common, &[], 8, six, to99, 5.08),
        ("TO-75-6", common, &["TO-75"], 8, six, to99, 5.08),
        (
            "TO-78-8",
            "JEDEC MO-002-AL",
            &["TO-78", "MO-002-AL"],
            8,
            &[],
            to99,
            5.08,
        ),
        ("TO-78-6", common, &[], 8, six, to99, 5.08),
        ("TO-78-10", common, &[], 10, &[], to99, 5.84),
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
            three,
            to8,
            7.10,
        ),
        ("TO-8-2", common, &[], 2, &[], to8, 7.10),
        ("TO-17-4", common, &["TO-17"], 4, &[], to17, 2.54),
        ("TO-38-2", common, &[], 2, &[], to38, 9.00),
        ("TO-38-3", common, &["TO-38"], 4, three, to38, 9.00),
        // A bridge rectifier in a round case, whose pins go around from the positive one.
        (
            "WOB",
            common,
            &["WOG", "WOM", "DIODE_BRIDGE_ROUND_D8.9MM"],
            4,
            &[],
            [
                tol(8.90, 0.30),
                tol(8.90, 0.30),
                tol(5.60, 0.30),
                tol(0.76, 0.05),
            ],
            7.18,
        ),
        (
            "WOB-9.8",
            common,
            &["DIODE_BRIDGE_ROUND_D9.8MM", "RB-15"],
            4,
            &[],
            [
                tol(9.80, 0.30),
                tol(9.80, 0.30),
                tol(5.60, 0.30),
                tol(0.76, 0.05),
            ],
            7.18,
        ),
    ];
    let square: [Square; 5] = [
        (
            "KBPC1",
            [16.20, 10.50, 6.00, 0.80],
            Some(4.00),
            &["DIODE_BRIDGE_VISHAY_KBPC1"],
        ),
        (
            "KBPC6",
            [15.25, 10.40, 4.83, 1.00],
            Some(3.80),
            &["DIODE_BRIDGE_VISHAY_KBPC6", "KBPC8"],
        ),
        (
            "BR-15.2",
            [15.20, 10.90, 6.30, 1.00],
            Some(3.80),
            &["DIODE_BRIDGE_15.2X15.2X6.3MM"],
        ),
        (
            "BR-15.7",
            [15.70, 10.80, 6.30, 1.00],
            Some(3.80),
            &["DIODE_BRIDGE_15.7X15.7X6.3MM"],
        ),
        (
            "BR-19",
            [19.00, 12.70, 6.80, 1.00],
            None,
            &["DIODE_BRIDGE_19.0X19.0X6.8MM"],
        ),
    ];
    let square = square
        .into_iter()
        .map(|(id, [side, e, a, b], screw, names)| {
            let mut rows = vec![
                ("A", tol(a, 0.30)),
                ("A1", bsc(0.0)),
                ("b", tol(b, 0.05)),
                ("D", tol(side, 0.40)),
                ("E", tol(side, 0.40)),
                (
                    "e",
                    bsc((e * std::f64::consts::SQRT_2 * 100.0).round() / 100.0),
                ),
                ("L", tol(3.50, 0.50)),
            ];
            rows.extend(screw.map(|p| ("P", tol(p, 0.20))));
            let family = Family::RoundCan {
                prefix: "BR".into(),
                pins: 4,
            };
            let what = format!("{id} square bridge rectifier, {side} mm, {e} mm between its pins");
            outline(id, common, what, family, rows)
                .names(names)
                .typical(&["*"])
        });
    all.into_iter()
        .map(
            |(id, standard, names, pins, numbers, [d, d1, a, b], circle)| {
                let family = Family::RoundCan {
                    prefix: if id.starts_with("TO") { "TO" } else { "BR" }.into(),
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
                let what = if id.starts_with("TO") {
                    format!("{id} metal can")
                } else {
                    format!("{id} round bridge rectifier, {} mm", d.nominal())
                };
                let mut o = outline(id, standard, what, family, rows)
                    .names(names)
                    .typical(if standard == common {
                        &["*"]
                    } else {
                        &["A1", "L"]
                    });
                o.numbers = numbers.to_vec();
                o
            },
        )
        .chain(square)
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
