//! Outlines with J-leads, and carriers of ceramic.

use super::{Names, Outline, Rows, bsc, inch, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = soj();
    out.extend(soj_wide());
    out.extend(soj_metric());
    out.extend(soj_low());
    out.extend(plcc());
    out.extend(ceramic_plcc());
    out.extend(leadless());
    out.extend(leadless_rectangular());
    out.extend(leadless_fine());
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

/// SOJ by MS-023, which took over MO-077 but for its longest one, and MS-027.
fn soj() -> Vec<Outline> {
    // Variation, positions, body length in inches and positions left out on the left.
    type Row = (&'static str, usize, f64, Option<[usize; 2]>);
    let narrow: [Row; 6] = [
        ("AA", 24, 0.625, None),
        ("AB", 26, 0.675, Some([6, 8])),
        ("AC", 26, 0.675, Some([7, 7])),
        ("AD", 28, 0.725, None),
        ("AE", 32, 0.825, None),
        // By MO-077-AF.
        ("AF", 42, 1.075, None),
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
            let (standard, names): (_, Names) = match (standard, *v) {
                ("JEDEC MS-023", "AA") => (standard, &["MO-077-AD"]),
                ("JEDEC MS-023", "AB") => (standard, &["MO-077-AA"]),
                ("JEDEC MS-023", "AC") => (standard, &["MO-077-AE"]),
                ("JEDEC MS-023", "AD") => (standard, &["MO-077-AB"]),
                ("JEDEC MS-023", "AE") => (standard, &["MO-077-AC"]),
                ("JEDEC MS-023", "AF") => ("JEDEC MO-077", &[]),
                _ => (standard, &[]),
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
            .names(names)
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

/// The height of the leads where they leave the body, and the standoff that is usual with it.
fn high(a1: f64) -> [(&'static str, Dim); 2] {
    [("A1", bsc(a1)), ("A3", r(0.64, 1.00))]
}

/// One SOJ of a group: rows of the group, those of its own, and positions left out on the left.
fn j_outline(
    [registration, v]: [&'static str; 2],
    pins: usize,
    [body, e]: [f64; 2],
    rows: Rows,
    gap: Option<[usize; 2]>,
) -> Outline {
    let leads = gap.map_or(pins, |[a, b]| pins - 2 * (b - a + 1));
    let what = if gap.is_some() {
        format!("SOJ-{leads} in {pins} positions")
    } else {
        format!("SOJ-{leads}")
    };
    let mut o = outline(
        format!("{}-{v}", registration.trim_start_matches("JEDEC ")),
        registration,
        format!("{what}, {body} mm body, {e} mm pitch"),
        Family::SmallOutline {
            prefix: "SOJ".into(),
            pins,
        },
        rows,
    )
    .classes(&["SOJ"]);
    if let Some(gap) = gap {
        o.numbers = numbers(pins, gap);
    }
    o
}

/// SOJ with other bodies: MO-088, MO-091 and MO-121.
fn soj_wide() -> Vec<Outline> {
    let mut out = Vec::new();
    for (v, pins, from, to) in [
        ("AA", 14, 0.346, 0.362),
        ("AB", 16, 0.398, 0.413),
        ("AC", 18, 0.447, 0.462),
        ("AD", 20, 0.496, 0.512),
        ("AE", 24, 0.598, 0.614),
        ("AF", 28, 0.697, 0.712),
    ] {
        let rows = vec![
            ("A", inches(0.120, 0.140)),
            ("b", inches(0.014, 0.020)),
            ("c", inches(0.008, 0.013)),
            ("D", inches(from, to)),
            ("E", inches(0.335, 0.347)),
            ("E1", inches(0.292, 0.300)),
            ("E2", inches(0.262, 0.272)),
            ("e", bsc(1.27)),
        ];
        out.push(j_outline(
            ["JEDEC MO-088", v],
            pins,
            [7.5, 1.27],
            rows,
            None,
        ));
    }

    let wide = Dim::new(inch(0.026), inch(0.028), inch(0.032));
    for (v, pins, long, gap) in [("AA", 26, 0.675, Some([6, 8])), ("BA", 28, 0.725, None)] {
        let mut rows = vec![
            ("A", about(0.138, 0.010)),
            ("b", inches(0.016, 0.020)),
            ("b2", wide),
            ("c", inches(0.007, 0.010)),
            ("D", about(long, 0.005)),
            ("E", about(0.385, 0.005)),
            ("E1", about(0.350, 0.005)),
            ("E2", inches(0.310, 0.330)),
            ("e", bsc(1.27)),
        ];
        rows.extend(high(inch(0.082)));
        let o = j_outline(["JEDEC MO-091", v], pins, [8.89, 1.27], rows, gap);
        let o = o.typical(&["A3", "b", "b2", "c"]);
        out.push(if v == "AA" {
            o.names(&["MO-063-AA"])
        } else {
            o
        });
    }

    for (v, pins, long) in [
        ("AA", 24, 0.618),
        ("AB", 28, 0.718),
        ("AC", 32, 0.818),
        ("AD", 36, 0.918),
    ] {
        let rows = vec![
            ("A", inches(0.117, 0.133)),
            ("A1", inches(0.035, 0.039)),
            ("A2", about(0.088, 0.006)),
            ("b", Dim::new(inch(0.014), inch(0.016), inch(0.020))),
            ("b2", wide),
            ("c", Dim::new(inch(0.007), inch(0.008), inch(0.0125))),
            ("D", about(long, 0.006)),
            ("E", about(0.368, 0.005)),
            ("E1", Dim::new(inch(0.326), inch(0.330), inch(0.333))),
            ("E2", about(0.298, 0.010)),
            ("e", bsc(1.27)),
        ];
        out.push(j_outline(
            ["JEDEC MO-121", v],
            pins,
            [8.38, 1.27],
            rows,
            None,
        ));
    }

    out
}

/// SOJ of metric registrations: MO-123, MO-124, MO-165 and MO-181.
fn soj_metric() -> Vec<Outline> {
    // Registration, variation, positions, body width, pitch and length.
    type Row = (&'static str, &'static str, usize, f64, f64, f64);
    let all: [Row; 10] = [
        ("JEDEC MO-123", "AA", 64, 12.0, 0.8, 26.30),
        ("JEDEC MO-124", "AA", 32, 12.7, 1.27, 21.00),
        ("JEDEC MO-124", "AB", 34, 12.7, 1.27, 22.25),
        ("JEDEC MO-124", "AC", 36, 12.7, 1.27, 23.50),
        ("JEDEC MO-124", "AD", 40, 12.7, 1.27, 26.00),
        ("JEDEC MO-124", "BA", 70, 12.7, 0.8, 28.60),
        ("JEDEC MO-165", "AA", 70, 10.15, 0.8, 28.60),
        ("JEDEC MO-165", "BA", 50, 10.15, 0.8, 20.95),
        ("JEDEC MO-165", "CA", 44, 10.15, 0.8, 18.40),
        ("JEDEC MO-181", "AA", 40, 16.0, 1.25, 25.75),
    ];
    let mut out = Vec::new();
    for (registration, v, pins, body, e, long) in all {
        let mut rows: Rows = vec![("e", bsc(e))];
        if body > 15.0 {
            rows.extend([
                ("A", n(3.25, 3.50, 3.75)),
                ("b", r(0.35, 0.50)),
                ("b2", n(0.65, 0.70, 0.80)),
                ("c", r(0.18, 0.27)),
                ("D", bsc(long)),
                ("E", bsc(17.00)),
                ("E1", bsc(16.00)),
                ("E2", bsc(15.20)),
            ]);
            rows.extend(high(2.00));
        } else if body > 12.5 {
            rows.extend([
                ("A", n(3.25, 3.51, 3.76)),
                ("D", tol(long, 0.13)),
                ("E", n(13.59, 13.72, 13.84)),
                ("E1", tol(12.70, 0.13)),
                ("E2", bsc(11.94)),
            ]);
            rows.extend(if e > 1.0 {
                [
                    ("b", r(0.38, 0.51)),
                    ("b2", n(0.66, 0.71, 0.81)),
                    ("c", r(0.19, 0.26)),
                ]
            } else {
                [
                    ("b", r(0.25, 0.40)),
                    ("b2", n(0.43, 0.47, 0.51)),
                    ("c", r(0.15, 0.25)),
                ]
            });
            rows.extend(high(2.08));
        } else if body > 11.0 {
            rows.extend([
                ("A", r(3.22, 3.56)),
                ("b", r(0.30, 0.45)),
                ("c", r(0.19, 0.26)),
                ("D", tol(long, 0.13)),
                ("E", tol(13.00, 0.13)),
                ("E1", tol(12.00, 0.10)),
                ("E2", tol(11.20, 0.25)),
            ]);
            rows.extend(high(2.08));
        } else {
            rows.extend([
                ("A", tol(3.50, 0.25)),
                ("b", r(0.25, 0.40)),
                ("b2", n(0.43, 0.47, 0.51)),
                ("c", r(0.15, 0.25)),
                ("D", tol(long, 0.15)),
                ("E", n(11.05, 11.20, 11.30)),
                ("E1", tol(10.15, 0.15)),
                ("E2", bsc(9.40)),
            ]);
            rows.extend(high(2.05));
        }
        out.push(j_outline([registration, v], pins, [body, e], rows, None).typical(&["A3"]));
    }
    out
}

/// Low SOJ by MO-105 and MO-199.
fn soj_low() -> Vec<Outline> {
    let thin = vec![
        ("A", about(0.070, 0.004)),
        ("A1", about(0.047, 0.003)),
        ("A3", r(0.20, 0.30)),
        ("b", inches(0.016, 0.020)),
        ("b2", inches(0.026, 0.032)),
        ("c", inches(0.0055, 0.008)),
        ("D", inches(0.645, 0.680)),
        ("E", about(0.335, 0.005)),
        ("E1", about(0.295, 0.005)),
        ("E2", inches(0.290, 0.305)),
        ("e", bsc(1.27)),
    ];
    let mut out = vec![
        j_outline(["JEDEC MO-105", "AA"], 26, [7.49, 1.27], thin, Some([6, 8]))
            .classes(&["SOJ", "TSOJ"])
            .typical(&["A3"]),
    ];
    for (v, pins, e, long) in [
        ("AA", 28, 1.27, 18.40),
        ("AB", 32, 1.27, 20.95),
        ("AC", 36, 1.27, 23.50),
        ("AD", 40, 1.27, 26.05),
        ("AE", 42, 1.27, 27.30),
        ("AF", 44, 1.27, 28.60),
        ("AG", 44, 0.8, 18.40),
        ("AH", 50, 0.8, 20.95),
        ("AI", 54, 0.8, 22.25),
        ("AJ", 70, 0.8, 28.60),
        ("AK", 66, 0.65, 22.25),
    ] {
        let (b, b2) = if e > 1.0 {
            (r(0.36, 0.52), Some(n(0.62, 0.66, 0.79)))
        } else if e > 0.7 {
            (r(0.26, 0.40), Some(n(0.46, 0.50, 0.63)))
        } else {
            // As wide at the body as below.
            (r(0.26, 0.40), None)
        };
        let mut rows = vec![
            ("A", r(1.55, 2.05)),
            ("A1", n(0.60, 0.80, 1.00)),
            ("A2", tol(1.00, 0.05)),
            ("b", b),
            ("c", r(0.12, 0.21)),
            ("D", bsc(long)),
            ("E", tol(11.15, 0.15)),
            ("E1", bsc(10.15)),
            ("E2", bsc(9.90)),
            ("e", bsc(e)),
        ];
        rows.extend(b2.map(|b2| ("b2", b2)));
        out.push(
            j_outline(["JEDEC MO-199", v], pins, [10.15, e], rows, None)
                .classes(&["SOJ", "LSOJ"])
                .typical(&["A1"])
                .lead_exit(0.75),
        );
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
    // The largest square one has only its registration.
    let largest: Side = [[1.685, 1.695], [1.650, 1.658], [0.795, 0.815]];
    all.push(("AH", "JEDEC MO-047", [31; 2], [largest; 2]));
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
        if standard.ends_with("47") {
            rows.extend([
                ("A", inches(0.165, 0.200)),
                ("A1", inches(0.090, 0.130)),
                ("A3", r(0.51, 0.90)),
            ]);
        } else if square {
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
        let title = if square || matches!(v, "AE" | "AH") {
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
        let names: Names = match (square, v) {
            (true, "AA") => &["MO-047-AA"],
            (true, "AB") => &["MO-047-AB"],
            (true, "AC") => &["MO-047-AC"],
            (true, "AD") => &["MO-047-AD"],
            (true, "AE") => &["MO-047-AE"],
            (true, "AF") => &["MO-047-AF"],
            (true, "AG") => &["MO-047-AG"],
            _ => &[],
        };
        let o = o.names(names);
        out.push(if square { o } else { o.typical(&["A3"]) });
    }
    out
}

/// Ceramic carriers with J-leads that are sealed with glass, by MO-087.
fn ceramic_plcc() -> Vec<Outline> {
    [
        ("AA", 7, 0.490, 0.205),
        ("AB", 11, 0.690, 0.305),
        ("AC", 13, 0.790, 0.355),
        ("AD", 17, 0.990, 0.455),
        ("AE", 21, 1.190, 0.555),
    ]
    .into_iter()
    .map(|(v, side, over, half)| {
        let body = Dim::new(inch(over - 0.060), inch(over - 0.040), inch(over - 0.025));
        let span = about(2.0 * half, 0.030);
        outline(
            format!("MO-087-{v}"),
            "JEDEC MO-087",
            format!(
                "Ceramic PLCC-{}, {:.1} mm square body, 1.27 mm pitch",
                4 * side,
                body.nominal()
            ),
            Family::ChipCarrier {
                prefix: "PLCC".into(),
                pins_x: side,
                pins_y: side,
            },
            vec![
                ("A", Dim::new(inch(0.155), inch(0.172), inch(0.190))),
                ("A1", Dim::new(inch(0.090), inch(0.100), inch(0.120))),
                ("A3", inches(0.025, 0.055)),
                ("b", about(0.019, 0.002)),
                ("b1", about(0.029, 0.003)),
                ("c", Dim::new(inch(0.006), inch(0.007), inch(0.010))),
                ("D", about(over, 0.005)),
                ("D1", body),
                ("D2", span),
                ("E", about(over, 0.005)),
                ("E1", body),
                ("E2", span),
                ("e", bsc(1.27)),
            ],
        )
        .classes(&["PLCC", "JLCC"])
        .typical(&["A3"])
        .color("#403B38")
    })
    .collect()
}

/// Rectangular ceramic carriers without leads by MO-041.
fn leadless_rectangular() -> Vec<Outline> {
    // Terminals on the long and the short side, body along each in inches.
    type Row = (&'static str, [usize; 2], [[f64; 2]; 2], Names);
    let short = [0.280, 0.305];
    let all: [Row; 6] = [
        ("AA", [9, 5], [[0.540, 0.560], [0.342, 0.358]], &[]),
        ("AB", [9, 7], [[0.540, 0.560], [0.442, 0.458]], &["LCC-32"]),
        ("AC", [5, 4], [[0.417, 0.440], short], &["LCC-18"]),
        ("AD", [6, 4], [[0.417, 0.440], short], &[]),
        ("AE", [7, 4], [[0.480, 0.500], short], &["LCC-22"]),
        ("AF", [7, 5], [[0.480, 0.506], short], &[]),
    ];
    all.into_iter()
        .map(|(v, [x, y], [long, wide], names)| {
            let least = if y == 4 || v == "AF" {
                [0.022, 0.045]
            } else {
                [0.020, 0.040]
            };
            let [d, e] = [long, wide].map(|[a, b]| inches(a, b));
            outline(
                format!("MO-041-{v}"),
                "JEDEC MO-041",
                format!(
                    "LCC-{}, {:.1} x {:.1} mm ceramic body, 1.27 mm pitch",
                    2 * (x + y),
                    e.nominal(),
                    d.nominal()
                ),
                Family::ChipCarrier {
                    prefix: "LCC".into(),
                    pins_x: x,
                    pins_y: y,
                },
                vec![
                    ("A", inches(0.060, 0.120)),
                    ("b", inches(least[0], 0.028)),
                    ("D", d),
                    ("E", e),
                    ("e", bsc(1.27)),
                    ("h", inches(0.035, 0.045)),
                    ("h1", inches(0.010, 0.025)),
                    ("L", inches(least[1], 0.055)),
                    ("L1", inches(least[1], 0.095)),
                    ("R", inches(0.003, 0.011)),
                ],
            )
            .names(names)
            .classes(&["LCC", "CLCC"])
        })
        .collect()
}

/// Ceramic carriers without leads at 1.02 mm by MS-014.
fn leadless_fine() -> Vec<Outline> {
    [
        ("AA", 16, [5.85, 6.22], 1.90),
        ("AB", 20, [8.26, 8.63], 1.90),
        ("AC", 24, [8.77, 9.14], 1.90),
        ("AD", 32, [10.55, 10.92], 1.90),
        ("AE", 40, [12.07, 12.49], 1.90),
        ("AF", 48, [14.08, 14.52], 2.03),
        ("AG", 64, [18.09, 18.61], 2.03),
        ("AH", 84, [23.14, 23.77], 2.03),
        ("AJ", 96, [26.19, 26.79], 2.28),
    ]
    .into_iter()
    .map(|(v, pins, [from, to], high)| {
        let body = r(from, to);
        outline(
            format!("MS-014-{v}"),
            "JEDEC MS-014",
            format!(
                "LCC-{pins}, {:.1} mm ceramic body, 1.02 mm pitch",
                body.nominal()
            ),
            Family::ChipCarrier {
                prefix: "LCC".into(),
                pins_x: pins / 4,
                pins_y: pins / 4,
            },
            vec![
                ("A", r(1.27, high)),
                ("b", r(0.432, 0.584)),
                ("D", body),
                ("E", body),
                ("e", bsc(1.016)),
                ("h", bsc(0.19)),
                ("h1", bsc(0.711)),
                ("L", r(0.84, 1.19)),
                ("L1", r(1.96, 2.36)),
                ("R", bsc(0.19)),
            ],
        )
        .classes(&["LCC", "CLCC"])
    })
    .collect()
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
