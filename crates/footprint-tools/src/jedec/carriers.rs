//! Outlines with J-leads, and carriers of ceramic.

use super::{Outline, Rows, bsc, inch, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = soj();
    out.extend(plcc());
    out.extend(leadless());
    out.extend(glass_sealed());
    out
}

/// A row in inches.
fn inches(a: f64, b: f64) -> Dim {
    r(inch(a), inch(b))
}

/// A row in inches with its nominal.
fn about(v: f64, t: f64) -> Dim {
    Dim::new(inch(v - t), inch(v), inch(v + t))
}

/// The numbers of two rows of leads, without those in the middle of each: from the first of `gap`
/// to its last on the left.
fn numbers(pins: usize, gap: [usize; 2]) -> Vec<&'static str> {
    const NAMES: [&str; 44] = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
        "32", "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44",
    ];
    let gone = |k: usize| (gap[0]..=gap[1]).contains(&k);
    (NAMES.iter().enumerate().take(pins))
        .map(|(i, name)| {
            // The rows run around, so that what is across counts from the other end.
            if gone(i + 1) || gone(pins - i) {
                ""
            } else {
                *name
            }
        })
        .collect()
}

/// SOJ by MS-023 and MS-027.
fn soj() -> Vec<Outline> {
    // Variation, positions, body length in inches and positions left out on the left.
    type Row = (&'static str, usize, f64, Option<[usize; 2]>);
    let narrow: [Row; 5] = [
        ("AA", 24, 0.625, None),
        ("AB", 26, 0.675, Some([6, 8])),
        ("AC", 26, 0.675, Some([7, 7])),
        ("AD", 28, 0.725, None),
        ("AE", 32, 0.825, None),
    ];
    let wide: [Row; 8] = [
        ("AA", 28, 0.725, None),
        ("AB", 28, 0.725, Some([7, 8])),
        ("AC", 32, 0.825, None),
        ("AD", 34, 0.875, None),
        ("AE", 36, 0.925, None),
        ("AF", 40, 1.025, None),
        ("AG", 42, 1.075, None),
        ("AH", 44, 1.125, None),
    ];
    let common = || -> Rows {
        vec![
            ("A", about(0.138, 0.010)),
            ("A1", bsc(inch(0.082))),
            ("A3", r(0.64, 1.00)),
            ("b2", Dim::new(inch(0.026), inch(0.028), inch(0.032))),
            ("e", bsc(1.27)),
        ]
    };
    let mut small = common();
    small.extend([
        ("b", inches(0.016, 0.020)),
        ("c", inches(0.007, 0.010)),
        ("E", bsc(inch(0.335))),
        ("E1", about(0.300, 0.005)),
        ("E2", bsc(inch(0.267))),
    ]);
    let mut large = common();
    large.extend([
        ("b", inches(0.015, 0.020)),
        ("c", inches(0.007, 0.013)),
        ("E", about(0.440, 0.005)),
        ("E1", about(0.400, 0.005)),
        ("E2", bsc(inch(0.370))),
    ]);
    let mut out = Vec::new();
    for (standard, group, body, rows) in [
        ("JEDEC MS-023", &narrow[..], 7.62, small),
        ("JEDEC MS-027", &wide[..], 10.16, large),
    ] {
        for (v, pins, long, gap) in group {
            let mut rows = rows.clone();
            rows.push(("D", about(*long, 0.005)));
            let leads = gap.map_or(*pins, |[a, b]| pins - 2 * (b - a + 1));
            let what = if gap.is_some() {
                format!("SOJ-{leads} in {pins} positions")
            } else {
                format!("SOJ-{leads}")
            };
            let mut o = outline(
                format!("{}-{v}", standard.trim_start_matches("JEDEC ")),
                standard,
                format!("{what}, {body} mm body, 1.27 mm pitch"),
                Family::SmallOutline {
                    prefix: "SOJ".into(),
                    pins: *pins,
                },
                rows,
            )
            .classes(&["SOJ"])
            .typical(&["A3"]);
            if let Some(gap) = gap {
                o.numbers = numbers(*pins, *gap);
            }
            out.push(o);
        }
    }
    out
}

/// PLCC by MS-018 and MS-016.
fn plcc() -> Vec<Outline> {
    // Overall and body size, each from least to largest, and half the contact span, in inches.
    type Side = [[f64; 2]; 3];
    let square = |over: f64, body: f64, t: f64| -> Side {
        let half = (over - 0.080) / 2.0;
        [
            [over - 0.005, over + 0.005],
            [body - t, body + t],
            [half - 0.014, half + 0.014],
        ]
    };
    let mut all: Vec<(&str, &'static str, [usize; 2], [Side; 2])> = Vec::new();
    for (v, side, over, body, t) in [
        ("AA", 5, 0.390, 0.353, 0.003),
        ("AB", 7, 0.490, 0.453, 0.003),
        ("AC", 11, 0.690, 0.653, 0.003),
        ("AD", 13, 0.790, 0.753, 0.003),
        ("AE", 17, 0.990, 0.954, 0.004),
        ("AF", 21, 1.190, 1.154, 0.004),
        ("AG", 25, 1.390, 1.354, 0.004),
    ] {
        let s = square(over, body, t);
        all.push((v, "JEDEC MS-018", [side; 2], [s, s]));
    }
    let short: Side = [[0.320, 0.335], [0.287, 0.293], [0.104, 0.140]];
    let long: Side = [[0.520, 0.535], [0.487, 0.493], [0.204, 0.240]];
    let far: Side = [[0.585, 0.595], [0.547, 0.553], [0.238, 0.273]];
    all.extend([
        (
            "AA",
            "JEDEC MS-016",
            [4, 5],
            [
                [[0.317, 0.327], [0.282, 0.288], [0.104, 0.140]],
                [[0.457, 0.467], [0.422, 0.428], [0.174, 0.210]],
            ],
        ),
        ("AB", "JEDEC MS-016", [4, 5], [short, long]),
        ("AC", "JEDEC MS-016", [4, 7], [short, long]),
        (
            "AD",
            "JEDEC MS-016",
            [5, 9],
            [[[0.385, 0.395], [0.347, 0.353], [0.138, 0.173]], far],
        ),
        (
            "AE",
            "JEDEC MS-016",
            [7, 9],
            [[[0.485, 0.495], [0.447, 0.453], [0.188, 0.223]], far],
        ),
    ]);
    let mut out = Vec::new();
    for (v, standard, [x, y], [across, along]) in all {
        let pins = 2 * (x + y);
        let row = |[a, b]: [f64; 2]| inches(a, b);
        let span = |[a, b]: [f64; 2]| inches(2.0 * a, 2.0 * b);
        let mut rows = vec![
            ("b", inches(0.013, 0.021)),
            ("b1", inches(0.026, 0.032)),
            ("c", inches(0.0075, 0.0125)),
            ("D", row(along[0])),
            ("D1", row(along[1])),
            ("D2", span(along[2])),
            ("E", row(across[0])),
            ("E1", row(across[1])),
            ("E2", span(across[2])),
            ("e", bsc(1.27)),
        ];
        let square = standard.ends_with("18");
        if square {
            let deep = if pins < 84 {
                (0.062, 0.083)
            } else {
                (0.059, 0.080)
            };
            rows.extend([
                ("A", Dim::new(inch(0.165), inch(0.172), inch(0.180))),
                ("A1", about(0.105, 0.015)),
                ("A2", inches(deep.0, deep.1)),
            ]);
        } else {
            rows.extend([
                ("A", inches(0.125, 0.140)),
                ("A1", inches(0.060, 0.095)),
                ("A3", r(0.51, 0.90)),
            ]);
        }
        let size = [across, along].map(|s| f64::midpoint(s[1][0], s[1][1]) * 25.4);
        let title = if square || v == "AE" {
            format!("PLCC-{pins}, 1.27 mm pitch")
        } else {
            format!(
                "PLCC-{pins}, {:.1} x {:.1} mm body, 1.27 mm pitch",
                size[0], size[1]
            )
        };
        let o = outline(
            format!("{}-{v}", standard.trim_start_matches("JEDEC ")),
            standard,
            title,
            Family::ChipCarrier {
                prefix: "PLCC".into(),
                pins_x: y,
                pins_y: x,
            },
            rows,
        )
        .classes(&["PLCC"]);
        out.push(if square { o } else { o.typical(&["A3"]) });
    }
    out
}

/// Ceramic carriers without leads by MS-004.
fn leadless() -> Vec<Outline> {
    let (low, high, top) = (r(1.63, 2.54), r(1.76, 3.04), r(2.09, 3.04));
    [
        (16, 7.62, 0.20, low, &["MS-004-CA"]),
        (20, 8.89, 0.20, low, &["MS-004-CB"]),
        (24, 10.225, 0.185, low, &["MS-004-CH"]),
        (28, 11.43, 0.20, low, &["MS-004-CC"]),
        (44, 16.51, 0.25, high, &["MS-004-CD"]),
        (52, 19.05, 0.27, top, &["MS-004-CE"]),
        (68, 24.13, 0.30, top, &["MS-004-CF"]),
        (84, 29.21, 0.38, top, &["MS-004-CG"]),
    ]
    .into_iter()
    .map(|(pins, body, t, a, names)| {
        outline(
            format!("LCC-{pins}"),
            "JEDEC MS-004",
            format!("LCC-{pins}, {body} mm ceramic body, 1.27 mm pitch"),
            Family::ChipCarrier {
                prefix: "LCC".into(),
                pins_x: pins / 4,
                pins_y: pins / 4,
            },
            vec![
                ("A", a),
                ("b", r(0.559, 0.711)),
                ("D", tol(body, t)),
                ("E", tol(body, t)),
                ("e", bsc(1.27)),
                ("h", bsc(1.02)),
                ("h1", r(0.26, 0.50)),
                ("L", n(1.14, 1.27, 1.40)),
                ("L1", n(1.96, 2.16, 2.36)),
                ("R", r(0.178, 0.279)),
            ],
        )
        .names(names)
        .classes(&["LCC", "CLCC"])
    })
    .collect()
}

/// Ceramic quad flat packs between two slabs, sealed with glass, by MO-082, MO-084 and MO-114.
fn glass_sealed() -> Vec<Outline> {
    let quad = |side: usize| Family::ChipCarrier {
        prefix: "CQFP".into(),
        pins_x: side,
        pins_y: side,
    };
    let mut out = Vec::new();
    // Leads on a side at 0.635 and at 1.27 mm, least overall and largest body size in inches.
    for (v, fine, coarse, over, body) in [
        ("AA", 17, 9, 0.675, 0.500),
        ("AB", 21, 11, 0.775, 0.600),
        ("AC", 25, 13, 0.875, 0.700),
        ("AD", 33, 17, 1.075, 0.900),
        ("AE", 41, 21, 1.275, 1.100),
        ("AF", 49, 25, 1.475, 1.300),
    ] {
        for (standard, side, e) in [("MO-082", fine, 0.635), ("MO-084", coarse, 1.27)] {
            let (overall, own) = (inches(over, over + 0.010), inches(body - 0.040, body));
            let pins = 4 * side;
            out.push(
                outline(
                    format!("{standard}-{v}"),
                    if e < 1.0 {
                        "JEDEC MO-082"
                    } else {
                        "JEDEC MO-084"
                    },
                    format!(
                        "CQFP-{pins}, {:.1} mm square body, {e} mm pitch",
                        own.nominal()
                    ),
                    quad(side),
                    vec![
                        ("A", inches(0.154, 0.194)),
                        ("A1", inches(0.020, 0.040)),
                        ("b", inches(0.008, 0.013)),
                        ("c", inches(0.0045, 0.008)),
                        ("D", overall),
                        ("D1", own),
                        ("E", overall),
                        ("E1", own),
                        ("e", bsc(e)),
                        ("L", inches(0.020, 0.030)),
                    ],
                )
                .classes(&["CQFP"])
                .lead_exit(SEAL),
            );
        }
    }
    for (v, side, over, body, e) in [
        ("AA", 30, 31.2, 27.0, 0.8),
        ("AB", 32, 31.2, 27.0, 0.8),
        ("BA", 36, 31.2, 27.0, 0.65),
        ("BB", 40, 31.2, 27.0, 0.65),
        ("BC", 28, 23.2, 19.0, 0.65),
        ("BD", 46, 35.2, 31.0, 0.65),
        ("CA", 52, 30.6, 27.0, 0.5),
        ("CB", 36, 22.6, 19.0, 0.5),
    ] {
        let own = n(body - 0.5, body, body + 0.6);
        let (b, c) = match e {
            0.8 => (n(0.30, 0.35, 0.45), r(0.11, 0.23)),
            0.65 => (n(0.22, 0.30, 0.38), r(0.11, 0.23)),
            _ => (n(0.17, 0.20, 0.30), r(0.09, 0.20)),
        };
        let foot = if e < 0.6 {
            n(0.45, 0.60, 0.75)
        } else {
            n(0.73, 0.88, 1.03)
        };
        out.push(
            outline(
                format!("MO-114-{v}"),
                "JEDEC MO-114",
                format!("CQFP-{}, {body} mm square body, {e} mm pitch", 4 * side),
                quad(side),
                vec![
                    ("A", r(3.35, 4.30)),
                    ("A1", r(0.25, 0.40)),
                    ("A2", r(3.10, 3.90)),
                    ("b", b),
                    ("c", c),
                    ("D", bsc(over)),
                    ("D1", own),
                    ("E", bsc(over)),
                    ("E1", own),
                    ("e", bsc(e)),
                    ("L", foot),
                ],
            )
            .classes(&["CQFP"])
            .lead_exit(SEAL),
        );
    }
    out
}

/// Where the glass between the slabs of a ceramic flat pack is, in its height.
const SEAL: f64 = 0.5;
