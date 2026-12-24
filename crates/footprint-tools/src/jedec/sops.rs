//! Two-row packages with gull wings: the registrations besides the common ones, by body.

mod known;

use super::leaded::{TSSOP, inch};
use super::{Outline, Rows, THIN_EXIT, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

/// One registration: what its variations share.
struct Group {
    /// `MO-223`, for the ids.
    id: &'static str,
    standard: &'static str,
    /// What packages of its kind are called, the usual name first.
    kinds: &'static [&'static str],
    rows: Rows,
    /// Where the leads leave the body, when it is not the usual share of its height.
    exit: Option<f64>,
    /// Rows that the standard leaves open.
    typical: &'static [&'static str],
}

/// One variation: its letters, lead positions, pitch, lead width, body length and what differs from
/// the group.
struct Size<'a>(&'a str, usize, f64, Dim, Dim, Rows);

impl Group {
    fn outline(&self, Size(v, pins, e, b, d, own): Size<'_>) -> Outline {
        let mut rows = own;
        rows.extend([("e", bsc(e)), ("b", b), ("D", d)]);
        for (symbol, dim) in &self.rows {
            if rows.iter().all(|(s, _)| s != symbol) {
                rows.push((symbol, *dim));
            }
        }
        let of = |s: &str| rows.iter().find(|(k, _)| *k == s).map(|(_, v)| v.nominal());
        let width = of("E1").unwrap_or_default();
        let metal = match (of("E2"), of("E3")) {
            (Some(_), _) => ", metal below",
            (None, Some(_)) => ", metal on top",
            (None, None) => "",
        };
        let kind = self.kinds.first().copied().unwrap_or("SOP");
        let mut made = outline(
            format!("{}-{v}", self.id),
            self.standard,
            format!("{kind}-{pins}, {width} mm body, {e} mm pitch{metal}"),
            Family::GullWingDual { pins },
            rows,
        )
        .classes(self.kinds)
        .typical(self.typical);
        made.lead_exit = self.exit;
        made
    }

    fn outlines(&self, sizes: Vec<Size<'static>>) -> impl Iterator<Item = Outline> {
        sizes.into_iter().map(|s| self.outline(s))
    }
}

/// Takes away the leads at some positions, which keep their numbers.
fn without(mut o: Outline, gone: &[usize]) -> Outline {
    const NUMBERS: [&str; 54] = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
        "32", "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46",
        "47", "48", "49", "50", "51", "52", "53", "54",
    ];
    let positions = o.family.positions();
    o.numbers = (NUMBERS.iter().take(positions).enumerate())
        .map(|(i, n)| if gone.contains(&(i + 1)) { "" } else { *n })
        .collect();
    let (from, to) = (format!("-{positions}, "), positions - gone.len());
    o.description = (o.description).replacen(&from, &format!("-{to}, {positions} positions, "), 1);
    o
}

pub(super) fn all() -> Vec<Outline> {
    let mut out = small();
    out.extend(soic());
    out.extend(tsop());
    out.extend(shrink());
    out.extend(large());
    out.extend(thick());
    out.extend(slugs());
    out.extend(known::all());
    out
}

/// Bodies up to 3 mm wide.
fn small() -> Vec<Outline> {
    let mut out = Vec::new();
    let g = Group {
        id: "MO-223",
        standard: "JEDEC MO-223",
        kinds: &["SOT", "TSSOP"],
        rows: vec![
            ("A", max(1.10)),
            ("A1", r(0.00, 0.10)),
            ("A2", n(0.80, 0.90, 1.00)),
            ("c", r(0.08, 0.25)),
            ("E", bsc(2.10)),
            ("E1", bsc(1.25)),
            ("L", n(0.15, 0.30, 0.45)),
        ],
        exit: Some(0.62),
        typical: &[],
    };
    out.extend(g.outlines(vec![
        Size("AA", 6, 0.65, r(0.15, 0.30), bsc(2.00), vec![]),
        Size("BA", 8, 0.5, r(0.17, 0.27), bsc(2.00), vec![]),
    ]));
    let five = g.outline(Size("AB", 6, 0.65, r(0.15, 0.30), bsc(2.00), vec![]));
    let mut five = without(five, &[5]);
    // The pin across from pin 1 is 5.
    five.numbers = vec!["1", "2", "3", "4", "", "5"];
    out.push(five);
    let g = Group {
        id: "MO-345",
        standard: "JEDEC MO-345",
        kinds: &["VSSOP", "SOP", "TSSOP"],
        rows: vec![
            ("A", max(1.10)),
            ("A1", r(0.00, 0.10)),
            ("A2", n(0.70, 0.90, 1.00)),
            ("c", r(0.08, 0.20)),
            ("E", bsc(3.26)),
            ("E1", bsc(2.00)),
            ("L", n(0.33, 0.45, 0.63)),
        ],
        exit: Some(0.35),
        typical: &[],
    };
    out.extend(g.outlines(vec![
        Size("AA", 16, 0.5, r(0.11, 0.31), bsc(4.20), vec![]),
        Size("AB", 14, 0.5, r(0.11, 0.31), bsc(4.20), vec![]),
    ]));
    let g = Group {
        id: "MO-370",
        standard: "JEDEC MO-370",
        kinds: &["SOT-23", "SOT", "HSOT-23", "HSOT"],
        rows: vec![
            ("A", r(0.90, 1.25)),
            ("A1", r(0.00, 0.13)),
            ("A2", r(0.90, 1.12)),
            ("c", r(0.08, 0.22)),
            ("D2", r(1.55, 1.75)),
            ("E", bsc(2.85)),
            ("E1", bsc(1.60)),
            ("E2", r(0.70, 0.90)),
            ("L", r(0.30, 0.56)),
        ],
        exit: None,
        typical: &[],
    };
    out.push(g.outline(Size("B", 6, 0.95, r(0.30, 0.50), bsc(2.90), vec![])));
    out
}

/// The limits of a row in inches.
fn inches(low: f64, high: f64) -> Dim {
    r(inch(low), inch(high))
}

/// The three values of a row in inches.
fn inches3(low: f64, nom: f64, high: f64) -> Dim {
    n(inch(low), inch(nom), inch(high))
}

/// Bodies with a pitch of 1.27 mm.
fn soic() -> Vec<Outline> {
    let mut out = Vec::new();
    let g = Group {
        id: "MO-046",
        standard: "JEDEC MO-046",
        kinds: &["SOP", "SO", "SOIC"],
        rows: vec![
            ("A", r(1.40, 1.80)),
            ("A1", r(0.00, 0.20)),
            ("c", r(0.10, 0.20)),
            ("E", r(7.40, 8.20)),
            ("E1", r(5.10, 5.50)),
            ("L", r(0.25, 0.75)),
        ],
        exit: None,
        typical: &[],
    };
    let b = r(0.38, 0.48);
    out.extend(g.outlines(vec![
        Size("AA", 14, 1.27, b, r(10.10, 10.50), vec![]),
        Size("AB", 16, 1.27, b, r(10.10, 10.50), vec![]),
        Size("AC", 20, 1.27, b, r(12.60, 13.00), vec![]),
    ]));
    let g = Group {
        id: "MO-059",
        standard: "JEDEC MO-059",
        rows: vec![
            ("A1", r(0.05, 0.35)),
            ("c", r(0.14, 0.32)),
            ("E", r(11.50, 12.70)),
            ("E1", r(8.23, 8.90)),
            ("L", r(0.40, 1.27)),
        ],
        ..g
    };
    let (b, low, high) = (r(0.35, 0.50), r(2.04, 2.54), r(2.55, 3.05));
    let (short, long) = (r(15.20, 16.10), r(17.70, 18.50));
    out.extend(g.outlines(vec![
        Size("AA", 24, 1.27, b, short, vec![("A", low)]),
        Size("AB", 24, 1.27, b, short, vec![("A", high)]),
        Size("AC", 28, 1.27, b, long, vec![("A", low)]),
        Size("AD", 28, 1.27, b, long, vec![("A", high)]),
    ]));
    let g = Group {
        id: "MO-099",
        standard: "JEDEC MO-099",
        rows: vec![
            ("A", inches(0.100, 0.120)),
            ("A1", inches(0.004, 0.014)),
            ("c", inches(0.006, 0.0126)),
            ("E", inches(0.530, 0.580)),
            ("E1", inches(0.437, 0.445)),
            ("L", inches(0.016, 0.050)),
        ],
        ..g
    };
    let b = inches(0.014, 0.020);
    out.extend(g.outlines(vec![
        Size("AA", 28, 1.27, b, inches(0.701, 0.717), vec![]),
        Size("AB", 32, 1.27, b, inches(0.799, 0.815), vec![]),
    ]));
    // The same leads on two widths of the body.
    for (id, standard, span, width, own) in [
        (
            "MO-119",
            "JEDEC MO-119",
            inches3(0.405, 0.412, 0.419),
            inches3(0.292, 0.296, 0.299),
            false,
        ),
        (
            "MO-120",
            "JEDEC MO-120",
            inches3(0.465, 0.472, 0.479),
            inches3(0.345, 0.350, 0.355),
            true,
        ),
    ] {
        let g = Group {
            id,
            standard,
            kinds: if own {
                &["SOP", "SO", "SOIC"]
            } else {
                &["SOIC", "SO", "SOP", "SOIC-W", "SOICW"]
            },
            rows: vec![
                ("A", max(inch(0.104))),
                ("A1", r(0.10, 0.30)),
                ("A2", inches3(0.082, 0.088, 0.094)),
                ("c", inches(0.007, 0.0125)),
                ("E", span),
                ("E1", width),
                ("L", inches3(0.021, 0.031, 0.041)),
            ],
            exit: None,
            typical: &[],
        };
        for (v, pins, long) in [
            ("AA", 24, 0.618),
            ("AB", 28, 0.718),
            ("AC", 32, 0.818),
            ("AD", 36, 0.918),
        ] {
            // MO-119-AC is with the common outlines.
            if own || v != "AC" {
                let d = inches3(long - 0.006, long, long + 0.006);
                let b = inches3(0.014, 0.016, 0.020);
                out.push(g.outline(Size(v, pins, 1.27, b, d, vec![])));
            }
        }
    }
    out
}

/// Thin bodies for memories, with leads along the long sides or at the ends.
fn tsop() -> Vec<Outline> {
    const NAMES: [(&str, &[&str]); 3] = [
        ("MS-025-AA", &["MO-132-AA"]),
        ("MS-025-AB", &["MO-132-AB"]),
        ("MS-025-AC", &["MO-132-AC"]),
    ];
    let mut out = Vec::new();
    let thin = |c, span, width| {
        vec![
            ("A", max(1.20)),
            ("A1", r(0.05, 0.15)),
            ("A2", n(0.95, 1.00, 1.05)),
            ("c", c),
            ("E", bsc(span)),
            ("E1", bsc(width)),
            ("L", n(0.40, 0.50, 0.60)),
        ]
    };
    let g = Group {
        id: "MO-249",
        standard: "JEDEC MO-249",
        kinds: &["TSOP-II", "TSOP"],
        rows: thin(r(0.105, 0.20), 10.49, 8.89),
        exit: Some(THIN_EXIT),
        typical: &[],
    };
    out.extend(g.outlines(vec![
        Size("AA", 32, 0.65, r(0.22, 0.38), bsc(10.79), vec![]),
        Size("AB", 52, 0.4, r(0.13, 0.23), bsc(10.79), vec![]),
        Size("BA", 28, 0.8, r(0.30, 0.45), bsc(11.43), vec![]),
        Size("BB", 44, 0.5, r(0.17, 0.27), bsc(11.43), vec![]),
        Size("BC", 56, 0.4, r(0.13, 0.23), bsc(11.43), vec![]),
        Size("CA", 36, 0.65, r(0.22, 0.38), bsc(12.06), vec![]),
        Size("DA", 32, 0.8, r(0.30, 0.45), bsc(13.33), vec![]),
        Size("DB", 40, 0.65, r(0.22, 0.38), bsc(13.33), vec![]),
        Size("DC", 52, 0.5, r(0.17, 0.27), bsc(13.33), vec![]),
        Size("DD", 64, 0.4, r(0.13, 0.23), bsc(13.33), vec![]),
        Size("EA", 68, 0.4, r(0.13, 0.23), bsc(13.97), vec![]),
    ]));
    let g = Group {
        id: "MS-025",
        standard: "JEDEC MS-025",
        rows: thin(r(0.12, 0.21), 9.22, 7.62),
        ..g
    };
    let wide = r(0.30, 0.52);
    let long = |v| g.outline(Size(v, 26, 1.27, wide, bsc(17.14), vec![]));
    out.push(without(long("AA"), &[6, 7, 8, 19, 20, 21]));
    out.push(without(long("AB"), &[7, 20]));
    out.push(long("AC"));
    out.push(g.outline(Size("BA", 28, 1.27, wide, bsc(18.14), vec![])));
    out.push(g.outline(Size("BB", 44, 0.8, wide, bsc(18.41), vec![])));
    // The registration that became this standard has the same first three.
    for (id, names) in NAMES {
        if let Some(o) = out.iter_mut().find(|o| o.id == id) {
            o.names = names;
        }
    }
    let g = Group {
        id: "MO-135",
        standard: "JEDEC MO-135",
        rows: {
            let mut rows = thin(r(0.12, 0.21), 14.30, 12.70);
            rows.retain(|(s, _)| !s.starts_with('E'));
            rows.extend([("E", tol(14.30, 0.20)), ("E1", tol(12.70, 0.13))]);
            rows
        },
        ..g
    };
    let middle = r(0.30, 0.45);
    out.extend(g.outlines(vec![
        Size("AA", 32, 1.27, wide, tol(21.00, 0.13), vec![]),
        Size("AB", 34, 1.27, wide, tol(22.25, 0.13), vec![]),
        Size("AC", 36, 1.27, wide, tol(23.49, 0.13), vec![]),
        Size("AD", 40, 1.27, wide, tol(26.03, 0.13), vec![]),
        Size("BA", 50, 0.8, middle, tol(21.00, 0.13), vec![]),
        Size("BB", 54, 0.8, middle, tol(22.25, 0.13), vec![]),
        Size("BC", 70, 0.8, middle, tol(28.57, 0.10), vec![]),
        Size("CA", 62, 0.65, r(0.22, 0.38), tol(21.00, 0.13), vec![]),
    ]));
    let g = Group {
        id: "MO-182",
        standard: "JEDEC MO-182",
        rows: vec![
            ("A", max(1.20)),
            ("A1", r(0.05, 0.15)),
            ("A2", n(0.95, 1.00, 1.05)),
            ("c", r(0.09, 0.20)),
            ("E", bsc(18.00)),
            ("E1", bsc(16.00)),
            ("L", n(0.45, 0.60, 0.75)),
        ],
        ..g
    };
    out.extend(g.outlines(vec![
        Size("AA", 40, 1.25, r(0.35, 0.50), bsc(25.75), vec![]),
        Size("AB", 62, 0.8, r(0.25, 0.40), bsc(25.75), vec![]),
        Size("AC", 100, 0.5, r(0.17, 0.30), bsc(25.75), vec![]),
        Size("BA", 88, 0.65, r(0.25, 0.40), bsc(29.50), vec![]),
    ]));
    let g = Group {
        id: "MO-183",
        standard: "JEDEC MO-183",
        kinds: &["TSOP-I", "TSOP"],
        rows: vec![
            ("A", max(1.20)),
            ("A1", r(0.05, 0.15)),
            ("A2", n(0.90, 1.00, 1.05)),
            ("c", r(0.10, 0.21)),
            ("E", bsc(13.40)),
            ("E1", bsc(11.80)),
            ("L", n(0.50, 0.60, 0.70)),
        ],
        ..g
    };
    out.push(g.outline(Size("AA", 28, 0.55, n(0.17, 0.22, 0.27), bsc(8.00), vec![])));
    let g = Group {
        id: "MO-259",
        standard: "JEDEC MO-259",
        kinds: &["WSOP-I", "WSOP"],
        rows: vec![
            ("A", max(0.70)),
            ("A1", r(0.00, 0.10)),
            ("A2", n(0.54, 0.58, 0.62)),
            ("c", r(0.09, 0.18)),
            ("E", bsc(17.00)),
            ("E1", bsc(15.40)),
            ("L", n(0.40, 0.50, 0.60)),
        ],
        ..g
    };
    out.push(g.outline(Size("AA", 48, 0.5, r(0.15, 0.30), bsc(12.00), vec![])));
    out
}

/// Bodies with a pitch of 1 mm and less.
fn shrink() -> Vec<Outline> {
    let mut out = Vec::new();
    let g = Group {
        id: "MO-117",
        standard: "JEDEC MO-117",
        kinds: &["SSOP", "SOP"],
        rows: vec![
            ("A", r(1.92, 2.38)),
            ("A1", r(0.05, 0.25)),
            ("A2", n(1.87, 2.00, 2.13)),
            ("c", r(0.14, 0.21)),
            ("E", tol(14.25, 0.25)),
            ("E1", tol(12.00, 0.10)),
            ("L", tol(0.50, 0.10)),
        ],
        exit: Some(0.6),
        typical: &[],
    };
    out.push(g.outline(Size("AA", 64, 0.8, r(0.30, 0.45), tol(26.30, 0.13), vec![])));
    let g = Group {
        id: "MO-286",
        standard: "JEDEC MO-286",
        kinds: &["SSOP", "SOIC-W", "HSSOP"],
        rows: vec![
            ("A", max(2.65)),
            ("A1", r(0.00, 0.15)),
            ("A2", r(2.20, 2.50)),
            ("c", r(0.15, 0.32)),
            ("E", bsc(10.30)),
            ("E1", tol(7.50, 0.10)),
            ("L", r(0.50, 0.90)),
        ],
        exit: None,
        typical: &["D2", "E2", "D3", "E3"],
    };
    let b = r(0.22, 0.41);
    let [short, middle, long] = [11.00, 12.80, 17.90].map(|d| tol(d, 0.20));
    let pad = |x, y| vec![(x, tol(4.70, 0.20)), (y, tol(4.70, 0.20))];
    let plain = |a, a1| vec![("A", max(a)), ("A1", r(0.10, a1))];
    let mut lower = pad("D2", "E2");
    lower.extend([("A", max(2.55)), ("A1", r(0.00, 0.10))]);
    out.extend(g.outlines(vec![
        Size("AA", 32, 0.65, b, short, plain(2.80, 0.30)),
        Size("AB", 54, 0.65, b, long, plain(2.80, 0.30)),
        Size("AC", 36, 0.65, b, middle, plain(2.65, 0.20)),
        Size("AD", 52, 0.65, b, long, plain(2.65, 0.20)),
        Size("BA", 32, 0.65, b, short, pad("D2", "E2")),
        Size("BB", 54, 0.65, b, long, pad("D2", "E2")),
        Size("BC", 36, 0.65, b, middle, lower),
        Size("CA", 32, 0.65, b, short, pad("D3", "E3")),
        Size("CB", 54, 0.65, b, long, pad("D3", "E3")),
    ]));
    let g = Group {
        id: "MO-271",
        standard: "JEDEC MO-271",
        kinds: &["HSSOP", "SSOP", "PowerSSO"],
        rows: vec![
            ("A", max(2.45)),
            ("A1", r(0.00, 0.10)),
            ("A2", r(2.15, 2.40)),
            ("c", r(0.20, 0.33)),
            ("E", bsc(10.40)),
            ("E1", bsc(7.60)),
            ("L", n(0.55, 0.70, 0.85)),
            ("E2", r(4.00, 5.00)),
        ],
        exit: None,
        typical: &["D2", "E2"],
    };
    // Two lengths of the pad.
    for (letter, along) in [("A", r(6.50, 7.50)), ("B", r(4.50, 5.50))] {
        for (v, pins, e, b) in [
            (["AA", "AB"], 20, 1.0, r(0.31, 0.51)),
            (["BA", "BB"], 24, 0.8, r(0.30, 0.50)),
            (["CA", "CB"], 28, 0.65, r(0.25, 0.40)),
            (["DA", "DB"], 36, 0.5, r(0.20, 0.30)),
        ] {
            let v = v[usize::from(letter == "B")];
            out.push(g.outline(Size(v, pins, e, b, bsc(10.30), vec![("D2", along)])));
        }
    }
    let g = Group {
        id: "MO-272",
        standard: "JEDEC MO-272",
        rows: vec![
            ("A", max(1.70)),
            ("A1", r(0.00, 0.10)),
            ("A2", r(1.10, 1.65)),
            ("c", r(0.17, 0.25)),
            ("E", bsc(6.00)),
            ("E1", bsc(3.90)),
            ("L", n(0.40, 0.60, 0.85)),
            ("D2", r(3.00, 4.00)),
            ("E2", r(2.00, 3.00)),
        ],
        ..g
    };
    out.extend(g.outlines(vec![
        Size("AA", 10, 1.0, r(0.31, 0.51), bsc(4.90), vec![]),
        Size("BA", 12, 0.8, r(0.30, 0.50), bsc(4.90), vec![]),
        Size("CA", 14, 0.65, r(0.25, 0.40), bsc(4.90), vec![]),
        Size("DA", 16, 0.5, r(0.20, 0.30), bsc(4.90), vec![]),
    ]));
    let g = Group {
        id: "MO-194",
        standard: "JEDEC MO-194",
        kinds: &["HTSSOP", "TSSOP", "TVSOP"],
        rows: vec![
            ("A", max(1.20)),
            ("A1", r(0.00, 0.15)),
            ("A2", n(0.80, 1.00, 1.05)),
            ("c", r(0.09, 0.20)),
            ("E", bsc(6.40)),
            ("E1", tol(4.40, 0.10)),
            ("L", n(0.45, 0.60, 0.75)),
        ],
        exit: Some(THIN_EXIT),
        ..g
    };
    let b = r(0.13, 0.23);
    // The standard gives the least size of the pad.
    let pad = |along: f64, across: f64| vec![("D2", bsc(along)), ("E2", bsc(across))];
    let mut wide = pad(7.20, 2.10);
    wide.extend([("E", bsc(8.10)), ("E1", tol(6.10, 0.10))]);
    out.extend(g.outlines(vec![
        Size("AAT", 14, 0.4, b, tol(3.60, 0.10), pad(1.20, 1.50)),
        Size("ABT", 16, 0.4, b, tol(3.60, 0.10), pad(1.20, 1.50)),
        Size("ACT", 20, 0.4, b, tol(5.00, 0.10), pad(1.70, 1.50)),
        Size("AFT", 56, 0.4, b, tol(11.30, 0.10), pad(3.90, 1.50)),
        Size("BBT", 100, 0.4, b, tol(20.80, 0.10), wide),
    ]));
    out
}

/// Bodies of memories and other parts with many leads, thicker than a TSOP.
fn large() -> Vec<Outline> {
    let mut out = Vec::new();
    let g = Group {
        id: "MO-154",
        standard: "JEDEC MO-154",
        kinds: &["SSOP", "QSOP"],
        rows: vec![
            ("A", max(2.00)),
            ("A1", r(0.05, 0.25)),
            ("A2", n(1.45, 1.60, 1.75)),
            ("c", r(0.09, 0.20)),
            ("E", tol(6.00, 0.20)),
            ("E1", tol(3.90, 0.10)),
            ("L", n(0.50, 0.60, 0.75)),
        ],
        exit: None,
        typical: &[],
    };
    let (fine, half) = (r(0.13, 0.23), r(0.17, 0.27));
    let long = |d| tol(d, 0.10);
    out.extend(g.outlines(vec![
        Size("AA", 40, 0.4, fine, long(8.65), vec![]),
        Size("AB", 48, 0.4, fine, long(9.90), vec![]),
        Size("AC", 96, 0.4, fine, long(20.50), vec![]),
        Size("BA", 32, 0.5, half, long(8.65), vec![]),
        Size("BB", 40, 0.5, half, long(9.90), vec![]),
        Size("BC", 80, 0.5, half, long(20.50), vec![]),
    ]));
    let g = Group {
        id: "MO-164",
        standard: "JEDEC MO-164",
        kinds: &["SSOP", "SOP"],
        rows: vec![
            ("A", n(2.60, 2.80, 2.90)),
            ("A1", n(0.05, 0.20, 0.25)),
            ("A2", n(2.55, 2.60, 2.65)),
            ("c", r(0.12, 0.21)),
            ("E", tol(11.90, 0.20)),
            ("E1", tol(9.90, 0.10)),
            ("L", n(0.45, 0.55, 0.65)),
        ],
        ..g
    };
    let b = r(0.15, 0.27);
    out.extend(g.outlines(vec![
        Size("AA", 36, 1.0, b, long(18.50), vec![]),
        Size("AB", 70, 0.5, b, long(18.50), vec![]),
    ]));
    let g = Group {
        id: "MO-175",
        standard: "JEDEC MO-175",
        kinds: &["SOP", "SO", "SOIC", "SSOP"],
        rows: vec![
            ("A", max(3.10)),
            ("A1", r(0.05, 0.25)),
            ("A2", tol(2.70, 0.20)),
            ("c", r(0.09, 0.25)),
            ("E", bsc(16.05)),
            ("E1", tol(12.60, 0.20)),
            ("L", r(0.73, 1.03)),
        ],
        ..g
    };
    let b = r(0.25, 0.45);
    out.extend(g.outlines(vec![
        Size("AA", 44, 1.27, b, tol(28.20, 0.20), vec![]),
        Size("AB", 48, 1.27, b, tol(30.50, 0.20), vec![]),
    ]));
    let g = Group {
        id: "MO-174",
        standard: "JEDEC MO-174",
        rows: vec![
            ("A", max(3.15)),
            ("A1", n(0.05, 0.10, 0.25)),
            ("A2", r(2.50, 2.90)),
            ("c", r(0.14, 0.21)),
            ("E", tol(15.90, 0.20)),
            ("E1", tol(12.70, 0.13)),
            ("L", r(0.70, 1.00)),
        ],
        ..g
    };
    let d = tol(28.60, 0.15);
    let mut one = g.outline(Size("", 70, 0.8, r(0.24, 0.45), d, vec![]));
    // This registration has one size, without letters.
    g.id.clone_into(&mut one.id);
    out.push(one);
    let g = Group {
        id: "MO-180",
        standard: "JEDEC MO-180",
        kinds: &["SOP", "SSOP", "SOIC"],
        rows: vec![
            ("A1", r(0.45, 0.65)),
            ("A2", tol(1.25, 0.10)),
            ("c", r(0.10, 0.21)),
            ("E", tol(16.00, 0.30)),
            ("E1", tol(13.30, 0.20)),
            ("L", tol(0.80, 0.20)),
        ],
        ..g
    };
    let thick = vec![
        ("A", max(2.80)),
        ("A1", r(0.15, 0.35)),
        ("A2", tol(2.30, 0.15)),
    ];
    let short = tol(23.70, 0.30);
    out.extend(g.outlines(vec![
        Size("AA", 44, 1.27, r(0.35, 0.50), tol(28.30, 0.30), thick),
        Size("BA", 56, 0.8, r(0.30, 0.45), short, vec![("A", max(2.00))]),
        Size("CA", 90, 0.5, r(0.17, 0.27), short, vec![("A", max(1.90))]),
    ]));
    out
}

/// MO-152: the sizes of the TSSOP with a body of 1.6 mm.
fn thick() -> Vec<Outline> {
    // Bodies of MO-153 that this one does not have.
    const MISSING: [&str; 5] = ["BC-1", "BD-1", "BE", "BF", "DD-1"];
    let mut out = Vec::new();
    for (width, e, sizes) in TSSOP {
        let g = Group {
            id: "MO-152",
            standard: "JEDEC MO-152",
            kinds: &["SSOP"],
            rows: vec![
                ("A", max(2.00)),
                ("A1", r(0.05, 0.25)),
                ("A2", r(1.45, 1.75)),
                ("c", r(0.09, 0.20)),
                ("E", bsc(width + 2.0)),
                ("E1", tol(width, 0.10)),
                ("L", n(0.45, 0.60, 0.75)),
            ],
            exit: None,
            typical: &[],
        };
        let b = match e {
            0.65 => r(0.19, 0.30),
            0.5 => r(0.17, 0.27),
            _ => r(0.13, 0.23),
        };
        for (v, pins, long) in sizes.iter().filter(|s| !MISSING.contains(&s.0)) {
            out.push(g.outline(Size(v, *pins, e, b, tol(*long, 0.10), vec![])));
        }
    }
    out
}

/// Power packages with a heat slug.
fn slugs() -> Vec<Outline> {
    let mut out = Vec::new();
    // Ends of the slug stand out of the body.
    let g = Group {
        id: "MO-226",
        standard: "JEDEC MO-226",
        kinds: &["HSOP", "PSOP"],
        rows: vec![
            ("A", max(2.55)),
            ("A1", r(0.00, 0.10)),
            ("A2", n(2.25, 2.35, 2.45)),
            ("A4", n(0.70, 0.80, 0.90)),
            ("c", r(0.23, 0.32)),
            ("D2", r(4.80, 5.40)),
            ("D5", r(7.60, 8.00)),
            ("E", n(10.00, 10.30, 10.60)),
            ("E1", tol(7.50, 0.10)),
            ("E2", r(3.90, 4.50)),
            ("E4", tol(1.60, 0.10)),
            ("L", r(0.60, 1.00)),
        ],
        exit: None,
        typical: &[],
    };
    out.push(g.outline(Size("AA", 12, 1.0, r(0.37, 0.50), tol(6.40, 0.10), vec![])));
    // Slugs as wide all along that stand out at both ends.
    let g = Group {
        id: "MO-184",
        standard: "JEDEC MO-184",
        rows: vec![
            ("A", max(3.70)),
            ("A1", r(0.00, 0.10)),
            ("A2", r(3.40, 3.60)),
            ("A4", r(1.20, 1.40)),
            ("c", r(0.23, 0.32)),
            ("D2", r(9.30, 9.70)),
            ("E", bsc(14.10)),
            ("E1", bsc(9.40)),
            ("E2", n(5.90, 6.15, 7.40)),
        ],
        kinds: &["HSOP", "PSOP", "POWERSO"],
        ..g
    };
    for (letter, longer) in [("A", 0.0), ("B", 0.40)] {
        for (k, pins, e, b) in [
            ("A", 10, 1.27, r(0.40, 0.53)),
            ("B", 10, 1.27, r(0.40, 0.53)),
            ("C", 12, 1.0, r(0.40, 0.53)),
            ("D", 16, 0.8, r(0.35, 0.48)),
            ("E", 20, 0.65, r(0.25, 0.38)),
        ] {
            let own = if k == "B" {
                vec![("c", r(0.36, 0.55)), ("L", r(0.95, 1.25 + longer))]
            } else {
                vec![("L", r(0.80, 1.10 + longer))]
            };
            let v = format!("{letter}{k}");
            out.push(g.outline(Size(&v, pins, e, b, bsc(7.50), own)));
        }
    }
    let g = Group {
        id: "MO-230",
        standard: "JEDEC MO-230",
        rows: vec![
            ("A", max(3.60)),
            ("A1", r(0.01, 0.10)),
            ("A2", r(3.20, 3.50)),
            ("A4", r(1.20, 1.40)),
            ("c", r(0.28, 0.37)),
            ("D2", r(15.80, 16.00)),
            ("E", bsc(14.20)),
            ("E1", bsc(11.00)),
            ("E2", tol(7.00, 0.15)),
            ("L", r(0.80, 1.10)),
        ],
        ..g
    };
    out.extend(g.outlines(vec![
        Size("AA", 20, 1.27, r(0.40, 0.53), bsc(14.10), vec![]),
        Size("AB", 30, 0.8, r(0.30, 0.43), bsc(14.10), vec![]),
        Size("AC", 36, 0.65, r(0.25, 0.38), bsc(14.10), vec![]),
    ]));
    // Square bodies with leads on two sides.
    let g = Group {
        id: "MO-189",
        standard: "JEDEC MO-189",
        rows: vec![
            ("A", max(2.35)),
            ("A1", n(0.00, 0.13, 0.25)),
            ("A2", n(1.95, 2.00, 2.10)),
            ("c", r(0.13, 0.23)),
            ("D2", bsc(4.00)),
            ("E", bsc(9.00)),
            ("E1", tol(7.00, 0.10)),
            ("E2", bsc(4.00)),
            ("L", n(0.45, 0.60, 0.75)),
        ],
        // The standard gives the least size of the pad.
        typical: &["D2", "E2"],
        ..g
    };
    let small = vec![
        ("D2", bsc(2.00)),
        ("E", bsc(7.00)),
        ("E1", tol(5.00, 0.10)),
        ("E2", bsc(2.00)),
    ];
    let wide = vec![("c", r(0.18, 0.28))];
    let half = r(0.17, 0.27);
    out.extend(g.outlines(vec![
        Size("AA-1", 16, 0.5, half, bsc(5.00), small),
        Size("BA-1", 16, 0.8, r(0.30, 0.45), bsc(7.00), wide),
        Size("BB-1", 20, 0.65, r(0.22, 0.38), bsc(7.00), vec![]),
        Size("BC-1", 24, 0.5, half, bsc(7.00), vec![]),
    ]));
    // MO-166-AA is HSOP-20: this one has thicker leads.
    let g = Group {
        id: "MO-166",
        standard: "JEDEC MO-166",
        kinds: &["HSOP", "PSOP", "POWERSO"],
        rows: vec![
            ("A", r(3.10, 3.60)),
            ("A1", r(0.10, 0.30)),
            ("A4", n(0.80, 0.90, 1.00)),
            ("c", r(0.36, 0.50)),
            ("D2", tol(9.60, 0.20)),
            ("D4", max(1.10)),
            ("E", n(13.90, 14.20, 14.50)),
            ("E1", tol(11.00, 0.10)),
            ("E2", tol(6.00, 0.20)),
            ("E4", max(2.90)),
            ("L", r(0.95, 1.25)),
        ],
        exit: Some(THIN_EXIT),
        ..g
    };
    let mut thick = g.outline(Size(
        "AB",
        20,
        1.27,
        r(0.40, 0.53),
        tol(15.90, 0.10),
        vec![],
    ));
    thick.chamfer = Some(1.0);
    out.push(thick);
    let g = Group {
        id: "MO-359",
        standard: "JEDEC MO-359",
        kinds: &["HDSOP", "HSOP"],
        rows: vec![
            ("A", max(2.95)),
            ("A1", r(0.00, 0.13)),
            ("A2", r(2.40, 2.80)),
            ("c", r(0.22, 0.33)),
            ("E", bsc(12.00)),
            ("E1", bsc(9.40)),
            ("L", r(0.50, 1.00)),
        ],
        exit: None,
        typical: &["D2", "E2", "D3", "E3"],
    };
    let b = r(0.87, 1.13);
    let pad = |x, y| vec![(x, r(10.50, 10.75)), (y, r(5.10, 5.35))];
    let mut short = pad("D3", "E3");
    short.extend([("L", r(0.50, 0.80)), ("c", r(0.23, 0.33))]);
    out.extend(g.outlines(vec![
        Size("AA", 12, 2.0, b, bsc(12.00), short),
        Size("AB", 12, 2.0, b, bsc(12.00), pad("D3", "E3")),
        Size("BA", 12, 2.0, b, bsc(12.00), pad("D2", "E2")),
    ]));
    out
}
