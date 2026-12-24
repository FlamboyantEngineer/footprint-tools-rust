//! More power packages with a tab, by their registrations. The usual ones are with the other leaded and
//! small packages.

use super::leaded::{d2pak, tabbed};
use super::{Names, Outline, Rows, bsc, max, n, r};
use crate::dim::Dim;
use crate::spec::PadOverride;

/// Id, standard, what it is, other names, places for leads, their numbers with that of the tab, rows,
/// and where the leads leave the body.
type Tab = (
    &'static str,
    &'static str,
    &'static str,
    Names,
    usize,
    &'static [&'static str],
    Rows,
    Option<f64>,
);

const CUT: &[&str] = &["1", "", "3", "2"];
const THREE: &[&str] = &["1", "2", "3", "4"];
const SEVEN: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8"];

pub(super) fn all() -> Vec<Outline> {
    let all = [header(), flat(), many(), thin(), japanese()];
    (all.into_iter().flatten())
        .map(|(id, standard, what, names, pins, numbers, rows, exit)| {
            let mut o = tabbed(id, standard, what, pins, numbers, rows).names(names);
            if let Some(exit) = exit {
                o = o.lead_exit(exit);
            }
            o.overrides = moved(id);
            o.typical(match id {
                "MO-235-AB" | "MO-235-AC" => &["D2", "E2"],
                "MO-319" => &["A", "L"],
                "MO-327-BA" | "MO-327-BB" => &["A"],
                "SC-97" => &["E", "E1", "L3"],
                "TO-263-AA" | "TO-263-AC" | "TO-263-CB" => &["D2", "E2", "b3"],
                _ if id.starts_with("TO-278") => &["L3"],
                _ => &["D2", "E2"],
            })
        })
        .collect()
}

/// Leads that are not on the pitch, or wider than the others.
fn moved(id: &str) -> Vec<(&'static str, PadOverride)> {
    let shift = |by, wide| PadOverride {
        lead_offset: Some(by),
        lead_width: wide,
        ..PadOverride::default()
    };
    match id {
        "MO-319" => vec![
            ("1", shift(0.15, None)),
            ("2", shift(0.15, None)),
            ("3", shift(0.15, None)),
            ("4", shift(0.15, None)),
            ("5", shift(-0.15, None)),
        ],
        "SC-97" => vec![
            ("1", shift(0.75, None)),
            ("2", shift(1.50, None)),
            ("3", shift(0.75, Some(3.60))),
        ],
        _ => Vec::new(),
    }
}

/// Other forms of the DPAK and the D2PAK.
fn header() -> Vec<Tab> {
    let mut d2pak_3 = d2pak(2.54, r(0.51, 0.99));
    d2pak_3.extend([("b2", r(1.14, 1.78)), ("L2", max(1.78))]);
    vec![
        (
            "TO-252-AB",
            "JEDEC TO-252-AB",
            "DPAK with a short body and a long tab, middle lead cut off",
            &[],
            3,
            CUT,
            vec![
                ("A", r(2.18, 2.39)),
                ("A1", r(0.00, 0.13)),
                ("b", r(0.64, 0.89)),
                ("c", r(0.46, 0.61)),
                ("c2", r(0.46, 0.89)),
                ("D", r(6.35, 6.73)),
                ("D2", r(4.95, 5.46)),
                ("E", r(9.40, 10.41)),
                ("E1", n(5.33, 5.46, 5.59)),
                ("E2", r(6.00, 6.40)),
                ("e", bsc(2.286)),
                ("L", n(1.40, 1.52, 1.78)),
                ("L3", r(1.52, 2.03)),
                ("L4", max(1.02)),
            ],
            None,
        ),
        (
            "TO-252-AC",
            "JEDEC TO-252-AC",
            "thin DPAK, 1.9 mm high, middle lead cut off",
            &[],
            3,
            CUT,
            vec![
                ("A", r(1.78, 2.03)),
                ("A1", n(0.00, 0.05, 0.13)),
                ("b", r(0.64, 0.89)),
                ("b3", n(5.54, 5.66, 5.79)),
                ("c", r(0.18, 0.38)),
                ("D", r(5.92, 6.17)),
                ("D2", r(4.32, 5.21)),
                ("E", r(9.40, 9.91)),
                ("E1", n(6.02, 6.15, 6.27)),
                ("E2", r(5.00, 5.40)),
                ("e", bsc(2.286)),
                ("L", n(0.94, 1.07, 1.19)),
                ("L3", r(0.76, 1.27)),
                ("L4", max(1.02)),
            ],
            None,
        ),
        (
            "TO-252-AE",
            "JEDEC TO-252-AE",
            "thin DPAK, 1.3 mm high, middle lead cut off",
            &[],
            3,
            CUT,
            vec![
                ("A", r(1.20, 1.40)),
                ("A1", r(0.00, 0.20)),
                ("b", r(0.69, 0.91)),
                ("b3", r(5.30, 5.70)),
                ("c", r(0.25, 0.41)),
                ("D", r(6.08, 6.32)),
                ("D2", r(5.10, 5.70)),
                ("E", r(8.60, 9.40)),
                ("E1", n(6.48, 6.60, 6.72)),
                ("E2", bsc(5.70)),
                ("e", bsc(2.29)),
                ("L", r(1.00, 1.40)),
                ("L3", r(0.30, 0.70)),
                ("L4", max(0.76)),
            ],
            None,
        ),
        (
            "TS-003-AA",
            "JEDEC TS-003-AA",
            "DPAK by the inch, 2.29 mm pitch, middle lead cut off",
            &["TS-003"],
            3,
            CUT,
            vec![
                ("A", n(2.18, 2.29, 2.39)),
                ("A1", n(0.03, 0.10, 0.25)),
                ("b", r(0.64, 0.91)),
                ("c", r(0.46, 0.61)),
                ("c2", n(0.46, 0.89, 1.02)),
                ("D", n(6.35, 6.55, 6.73)),
                ("D2", n(4.45, 4.70, 5.46)),
                ("E", n(9.32, 9.73, 10.41)),
                ("E1", n(5.97, 6.10, 6.35)),
                ("E2", bsc(5.84)),
                ("e", bsc(2.286)),
                ("L", r(0.51, 1.78)),
                ("L3", n(0.76, 1.02, 1.27)),
                ("L4", max(1.52)),
            ],
            Some(0.54),
        ),
        (
            "TO-263-AA",
            "JEDEC TO-263-AA",
            "D2PAK with three leads, 2.54 mm pitch",
            &["D2PAK-3L"],
            3,
            THREE,
            d2pak_3,
            None,
        ),
        (
            "TO-263-AC",
            "JEDEC TO-263-AC",
            "thin D2PAK, 1.65 mm high, middle lead cut off",
            &[],
            3,
            CUT,
            vec![
                ("A", r(1.27, 2.03)),
                ("A1", r(0.00, 0.25)),
                ("b", r(1.14, 1.63)),
                ("b3", r(8.00, 8.90)),
                ("c", r(0.28, 0.64)),
                ("D", r(9.53, 10.54)),
                ("D2", r(8.00, 8.40)),
                ("E", r(11.94, 13.21)),
                ("E1", r(8.13, 9.40)),
                ("E2", r(7.20, 7.80)),
                ("e", bsc(2.54)),
                ("L", r(1.02, 2.03)),
                ("L3", max(1.27)),
                ("L4", max(1.02)),
            ],
            None,
        ),
        (
            "TO-263-CB",
            "JEDEC TO-263-CB",
            "D2PAK with six leads on seven places, 1.27 mm pitch",
            &[],
            7,
            &["1", "2", "3", "4", "5", "", "7", "8"],
            d2pak(1.27, r(0.51, 0.91)),
            None,
        ),
        (
            "TS-005-AA",
            "JEDEC TS-005-AA",
            "D2PAK by the inch, 2.54 mm pitch, middle lead cut off",
            &["TS-005"],
            3,
            CUT,
            vec![
                ("A", n(4.06, 4.45, 4.83)),
                ("A1", n(0.03, 0.10, 0.25)),
                ("b", r(0.51, 0.91)),
                ("b2", n(1.14, 1.27, 1.40)),
                ("b3", n(9.65, 10.03, 10.29)),
                ("c", r(0.46, 0.64)),
                ("c2", n(1.14, 1.27, 1.40)),
                ("D", n(9.65, 10.03, 10.29)),
                ("D2", r(6.22, 8.00)),
                ("E", n(14.61, 15.24, 15.88)),
                ("E1", n(8.64, 9.14, 9.65)),
                ("E2", r(8.10, 8.70)),
                ("e", bsc(2.54)),
                ("L", n(2.29, 2.54, 2.79)),
                ("L2", max(1.78)),
                ("L3", r(1.27, 1.40)),
                ("L4", max(1.78)),
            ],
            Some(0.60),
        ),
        (
            "MO-306-AA",
            "JEDEC MO-306-AA",
            "DPAK with seven leads, 0.85 mm pitch",
            &["DPAK-7", "MO-306"],
            7,
            SEVEN,
            vec![
                ("A", r(2.20, 2.40)),
                ("A1", r(0.00, 0.10)),
                ("b", r(0.25, 0.45)),
                ("b3", r(4.35, 5.35)),
                ("c", r(0.50, 0.53)),
                ("c2", r(0.80, 0.83)),
                ("D", r(6.30, 6.65)),
                ("D2", r(4.70, 5.70)),
                ("E", r(9.55, 9.85)),
                ("E1", r(6.00, 6.20)),
                ("E2", r(5.90, 6.30)),
                ("e", bsc(0.85)),
                ("L", n(1.10, 1.25, 1.40)),
                ("L3", r(0.60, 1.00)),
            ],
            Some(0.54),
        ),
    ]
}

/// TO-278: two flat leads and a wide one, which can go on as a pad under the body.
fn flat() -> Vec<Tab> {
    let body = |d: Dim, e1: Dim, e: Dim, b: Dim, pitch: f64, l: Dim, l3: f64| -> Rows {
        vec![
            ("A", n(0.90, 1.00, 1.10)),
            ("A1", bsc(0.0)),
            ("b", b),
            ("c", r(0.15, 0.40)),
            ("D", d),
            ("E", e),
            ("E1", e1),
            ("e", bsc(pitch)),
            ("L", l),
            ("L3", bsc(l3)),
        ]
    };
    let foot = n(0.75, 1.00, 1.50);
    let foot_large = n(0.75, 1.15, 1.50);
    let mid = || {
        let (d, e1, e) = (
            n(3.30, 3.75, 3.95),
            n(4.05, 4.30, 4.60),
            n(5.10, 5.50, 5.60),
        );
        body(d, e1, e, r(0.35, 0.65), 1.60, foot, 0.55)
    };
    let large = || {
        let (d, e1, e) = (
            n(5.55, 5.65, 6.25),
            n(6.60, 6.70, 7.15),
            n(7.75, 7.90, 8.15),
        );
        body(d, e1, e, r(0.55, 0.85), 2.35, foot_large, 0.55)
    };
    let small = || {
        let (d, e1, e) = (
            n(2.25, 2.80, 2.95),
            n(3.95, 4.15, 4.60),
            n(4.80, 5.20, 5.60),
        );
        body(d, e1, e, r(0.25, 0.55), 1.15, foot, 0.50)
    };
    let with = |mut rows: Rows, more: &[(&'static str, Dim)]| -> Rows {
        rows.extend_from_slice(more);
        rows
    };
    let [wide_mid, wide_large, wide_small] = [
        n(1.95, 2.05, 2.20),
        n(2.90, 3.00, 3.20),
        n(1.25, 1.50, 1.65),
    ];
    let numbers: &[&str] = &["1", "2", "3"];
    let standard = [
        (
            "TO-278-AA",
            "JEDEC TO-278-AA",
            "three flat leads, 4.3 x 3.75 mm body",
            with(mid(), &[("D2", wide_mid), ("E2", foot)]),
        ),
        (
            "TO-278-AB",
            "JEDEC TO-278-AB",
            "three flat leads, 6.7 x 5.65 mm body",
            with(large(), &[("D2", wide_large), ("E2", foot_large)]),
        ),
        (
            "TO-278-AC",
            "JEDEC TO-278-AC",
            "three flat leads, 4.15 x 2.8 mm body",
            with(small(), &[("D2", wide_small), ("E2", foot)]),
        ),
        (
            "TO-278-BA",
            "JEDEC TO-278-BA",
            "three flat leads and a pad, 4.3 x 3.75 mm body",
            with(
                mid(),
                &[
                    ("D2", n(2.50, 2.85, 3.20)),
                    ("E2", n(3.00, 3.20, 3.40)),
                    ("b3", wide_mid),
                ],
            ),
        ),
        (
            "TO-278-BB",
            "JEDEC TO-278-BB",
            "three flat leads and a pad, 6.7 x 5.65 mm body",
            with(
                large(),
                &[
                    ("D2", n(4.15, 4.65, 5.15)),
                    ("E2", n(5.05, 5.55, 6.05)),
                    ("b3", wide_large),
                ],
            ),
        ),
        (
            "TO-278-BC",
            "JEDEC TO-278-BC",
            "three flat leads and a pad, 4.15 x 2.8 mm body",
            with(
                small(),
                &[
                    ("D2", n(1.55, 1.90, 2.25)),
                    ("E2", n(2.30, 2.70, 3.10)),
                    ("b3", wide_small),
                ],
            ),
        ),
    ];
    (standard.into_iter())
        .map(|(id, standard, what, rows)| {
            (id, standard, what, &[] as Names, 2, numbers, rows, None)
        })
        .collect()
}

/// MO-169: a tab as wide as the body, across from three to fifteen leads.
fn many() -> Vec<Tab> {
    let high = |b: Dim, pitch: f64| -> Rows {
        vec![
            ("A", n(4.32, 4.49, 4.65)),
            ("A1", r(0.00, 0.25)),
            ("b", b),
            ("b3", n(9.78, 10.08, 10.41)),
            ("c", n(0.36, 0.51, 0.66)),
            ("c2", n(1.14, 1.27, 1.40)),
            ("D", n(9.78, 10.08, 10.41)),
            ("D2", bsc(5.08)),
            ("E", n(13.95, 14.20, 14.45)),
            ("E1", n(8.38, 8.89, 9.40)),
            ("E2", bsc(6.35)),
            ("e", bsc(pitch)),
            ("L", n(1.72, 1.98, 2.24)),
            ("L3", n(1.07, 1.22, 1.40)),
        ]
    };
    let long = |b: Dim, pitch: f64| -> Rows {
        vec![
            ("A", n(4.32, 4.49, 4.65)),
            ("A1", r(0.00, 0.25)),
            ("b", b),
            ("b3", n(19.89, 20.01, 20.14)),
            ("c", n(0.36, 0.48, 0.61)),
            ("c2", n(1.47, 1.52, 1.60)),
            ("D", n(19.89, 20.01, 20.14)),
            ("D2", bsc(11.05)),
            ("E", n(15.75, 16.00, 16.25)),
            ("E1", n(10.57, 10.69, 10.82)),
            ("E2", bsc(10.79)),
            ("e", bsc(pitch)),
            ("L", n(1.72, 1.98, 2.24)),
            ("L3", n(1.40, 1.73, 2.03)),
        ]
    };
    let thin = |pitch: f64| -> Rows {
        vec![
            ("A", n(1.75, 1.90, 2.05)),
            ("A1", r(0.00, 0.15)),
            ("b", r(0.63, 0.89)),
            ("b3", n(9.25, 9.40, 9.55)),
            ("c", r(0.23, 0.38)),
            ("c2", n(0.23, 0.25, 0.38)),
            ("D", n(9.25, 9.40, 9.55)),
            ("D2", bsc(4.00)),
            ("E", n(10.40, 10.55, 10.70)),
            ("E1", n(7.85, 8.00, 8.15)),
            ("E2", bsc(6.00)),
            ("e", bsc(pitch)),
            ("L", n(0.75, 0.90, 1.05)),
            ("L3", n(0.75, 1.02, 1.30)),
        ]
    };
    let five: &[&str] = &["1", "2", "3", "4", "5", "6"];
    let exit = Some(0.51);
    let wide = n(0.66, 0.80, 0.94);
    vec![
        (
            "MO-169-AA",
            "JEDEC MO-169-AA",
            "three leads, 2.54 mm pitch, 10.1 mm wide",
            &[],
            3,
            THREE,
            high(wide, 2.54),
            exit,
        ),
        (
            "MO-169-AB",
            "JEDEC MO-169-AB",
            "five leads, 1.7 mm pitch, 10.1 mm wide",
            &[],
            5,
            five,
            high(wide, 1.70),
            exit,
        ),
        (
            "MO-169-AC",
            "JEDEC MO-169-AC",
            "seven leads, 1.27 mm pitch, 10.1 mm wide",
            &[],
            7,
            SEVEN,
            high(n(0.57, 0.72, 0.86), 1.27),
            exit,
        ),
        (
            "MO-169-AD",
            "JEDEC MO-169-AD",
            "eleven leads, 1.7 mm pitch, 20 mm wide",
            &[],
            11,
            &[
                "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
            ],
            long(n(0.91, 0.99, 1.07), 1.70),
            exit,
        ),
        (
            "MO-169-AE",
            "JEDEC MO-169-AE",
            "fifteen leads, 1.27 mm pitch, 20 mm wide",
            &[],
            15,
            &[
                "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15",
                "16",
            ],
            long(n(0.61, 0.71, 0.81), 1.27),
            exit,
        ),
        (
            "MO-169-BA",
            "JEDEC MO-169-BA",
            "three leads, 2.54 mm pitch, 9.4 mm wide, 1.9 mm high",
            &[],
            3,
            THREE,
            thin(2.54),
            exit,
        ),
        (
            "MO-169-BB",
            "JEDEC MO-169-BB",
            "five leads, 1.7 mm pitch, 9.4 mm wide, 1.9 mm high",
            &[],
            5,
            five,
            thin(1.70),
            exit,
        ),
        (
            "MO-169-BC",
            "JEDEC MO-169-BC",
            "seven leads, 1.27 mm pitch, 9.4 mm wide, 1.9 mm high",
            &[],
            7,
            SEVEN,
            thin(1.27),
            exit,
        ),
        (
            "MO-169-BD",
            "JEDEC MO-169-BD",
            "nine leads, 1.91 mm pitch, 19.55 mm wide, 1.9 mm high",
            &[],
            9,
            &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
            vec![
                ("A", n(1.75, 1.90, 2.05)),
                ("A1", r(0.00, 0.15)),
                ("b", r(0.63, 0.89)),
                ("b3", n(19.40, 19.55, 19.70)),
                ("c", r(0.23, 0.38)),
                ("c2", n(0.23, 0.25, 0.38)),
                ("D", n(19.40, 19.55, 19.70)),
                ("D2", bsc(3.00)),
                ("E", n(10.90, 11.18, 11.45)),
                ("E1", n(8.50, 8.65, 8.80)),
                ("E2", bsc(6.00)),
                ("e", bsc(1.91)),
                ("L", n(0.85, 1.00, 1.15)),
                ("L3", n(0.75, 1.02, 1.30)),
            ],
            exit,
        ),
    ]
}

/// Thin packages with leads under or beside the body, across from a slug.
fn thin() -> Vec<Tab> {
    let lfpak = |a: Dim, c: Dim, c2: Dim| -> Rows {
        vec![
            ("A", a),
            ("A1", r(0.00, 0.15)),
            ("b", n(0.35, 0.42, 0.50)),
            ("b3", r(3.62, 4.41)),
            ("c", c),
            ("c2", c2),
            ("D", r(4.80, 5.00)),
            ("D2", bsc(3.30)),
            ("E", r(5.80, 6.20)),
            ("E1", r(3.80, 4.10)),
            ("E2", r(3.90, 4.20)),
            ("e", bsc(1.27)),
            ("L", r(0.40, 1.00)),
            ("L3", r(0.80, 1.30)),
        ]
    };
    let tolg = || -> Rows {
        vec![
            ("A", max(2.40)),
            ("A1", r(0.00, 0.10)),
            ("b", n(0.60, 0.70, 0.80)),
            ("b3", n(9.65, 9.75, 9.85)),
            ("c", n(0.40, 0.50, 0.60)),
            ("D", n(9.70, 9.90, 10.10)),
            ("D2", n(7.23, 7.35, 7.47)),
            ("E", n(11.50, 11.70, 11.90)),
            ("E1", n(8.45, 8.55, 8.75)),
            ("E2", bsc(6.91)),
            ("e", bsc(1.20)),
            ("L", n(0.66, 0.76, 0.86)),
            ("L3", n(0.50, 0.70, 0.90)),
        ]
    };
    let mut cut = tolg();
    cut.push(("L4", n(0.95, 1.05, 1.15)));
    let four: &[&str] = &["1", "2", "3", "4", "5"];
    vec![
        (
            "MO-235-AB",
            "JEDEC MO-235-AB",
            "LFPAK56, 0.9 mm high, 1.27 mm pitch",
            &["SC-100A"],
            4,
            four,
            lfpak(
                n(0.81, 0.90, 1.00),
                n(0.17, 0.20, 0.23),
                n(0.19, 0.22, 0.25),
            ),
            Some(0.66),
        ),
        (
            "MO-235-AC",
            "JEDEC MO-235-AC",
            "LFPAK56, 0.7 mm high, 1.27 mm pitch",
            &["SC-100B"],
            4,
            four,
            lfpak(
                n(0.66, 0.70, 0.80),
                n(0.16, 0.19, 0.22),
                n(0.16, 0.19, 0.22),
            ),
            Some(0.66),
        ),
        (
            "MO-319",
            "JEDEC MO-319",
            "five flat leads, 1.3 mm pitch and 1.6 mm to the last, and a tab over the other side",
            &["MO-319-BA", "MO-319-BB"],
            5,
            &["1", "2", "3", "4", "5", "6"],
            vec![
                ("A", max(2.40)),
                ("A1", bsc(0.0)),
                ("b", n(0.70, 0.80, 0.90)),
                ("b3", n(6.80, 6.90, 7.00)),
                ("c", n(0.40, 0.50, 0.60)),
                ("D", n(6.90, 7.00, 7.10)),
                ("D2", n(4.40, 4.50, 4.60)),
                ("E", n(7.80, 8.00, 8.20)),
                ("E1", n(6.60, 6.70, 6.80)),
                ("E2", bsc(5.00)),
                ("e", bsc(1.30)),
                ("L", max(1.25)),
                ("L3", n(0.60, 0.70, 0.80)),
            ],
            None,
        ),
        (
            "MO-327-BA",
            "JEDEC MO-327-BA",
            "eight leads, 1.2 mm pitch, and a tab over the other side",
            &["TOLG", "TOLG-8", "MO-327"],
            8,
            &["1", "2", "3", "4", "5", "6", "7", "8", "9"],
            tolg(),
            Some(0.46),
        ),
        (
            "MO-327-BB",
            "JEDEC MO-327-BB",
            "seven leads on eight places, 1.2 mm pitch, and a tab over the other side",
            &[],
            8,
            &["1", "", "3", "4", "5", "6", "7", "8", "9"],
            cut,
            Some(0.46),
        ),
    ]
}

/// Packages of JEITA ED-7500A.
fn japanese() -> Vec<Tab> {
    let five = |e: f64| -> Rows {
        vec![
            ("A", r(1.80, 3.25)),
            ("A1", r(0.00, 0.45)),
            ("b", r(0.30, 0.80)),
            ("b3", r(4.70, 5.70)),
            ("c", r(0.35, 0.65)),
            ("c2", r(0.30, 0.70)),
            ("D", r(6.30, 6.70)),
            ("D2", r(4.90, 5.90)),
            ("E", r(8.90, 10.30)),
            ("E1", r(5.00, 6.00)),
            ("E2", r(5.60, 6.40)),
            ("e", bsc(e)),
            ("L", r(0.30, 1.50)),
            ("L3", r(1.30, 2.20)),
        ]
    };
    let cut = |e: f64| -> Rows {
        let mut rows = five(e);
        rows.extend([("L4", r(0.50, 1.10)), ("b5", r(0.40, 0.80))]);
        rows
    };
    let four: &[&str] = &["1", "2", "", "4", "5", "3"];
    let exit = Some(0.60);
    vec![
        (
            "SC-97",
            "JEITA SC-97",
            "two narrow flat leads and a wide one, and a tab, 9 x 9 mm",
            &[],
            3,
            THREE,
            vec![
                ("A", r(2.60, 3.00)),
                ("A1", bsc(0.0)),
                ("b", n(0.80, 1.00, 1.20)),
                ("c", n(0.30, 0.40, 0.50)),
                ("D", bsc(9.00)),
                ("D2", n(6.80, 7.00, 7.20)),
                ("E", bsc(10.00)),
                ("E1", bsc(9.00)),
                ("E2", n(5.65, 5.85, 6.05)),
                ("e", bsc(2.75)),
                ("L", n(2.00, 2.20, 2.40)),
                ("L3", bsc(0.50)),
            ],
            None,
        ),
        (
            "SC-98",
            "JEITA SC-98",
            "DPAK with five leads, 1.27 mm pitch",
            &[],
            5,
            &["1", "2", "3", "4", "5", "6"],
            five(1.27),
            exit,
        ),
        (
            "SC-98AA",
            "JEITA SC-98AA",
            "DPAK with five leads, 1.27 mm pitch, middle lead cut off",
            &[],
            5,
            four,
            cut(1.27),
            exit,
        ),
        (
            "SC-98AB",
            "JEITA SC-98AB",
            "DPAK with five leads, 1.3 mm pitch, middle lead cut off",
            &[],
            5,
            four,
            cut(1.30),
            exit,
        ),
    ]
}
