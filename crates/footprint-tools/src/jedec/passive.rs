//! Outlines of chips, molded capacitors, MELF parts, electrolytic capacitors, chip arrays and
//! feedthrough capacitors.

use super::{Outline, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

pub(super) fn all() -> Vec<Outline> {
    let mut out = chips();
    out.extend(tantalum());
    out.extend(melf());
    out.extend(electrolytic());
    out.extend(arrays());
    out.extend(feedthrough());
    out
}

/// The EIA sizes besides the most common ones: length, width, terminal length.
fn chips() -> Vec<Outline> {
    [
        (
            "008004", "0201", 0.25, 0.013, 0.125, 0.013, 0.06, 0.02, 0.125,
        ),
        ("0204", "0510", 0.50, 0.05, 1.00, 0.05, 0.17, 0.07, 0.35),
        ("0306", "0816", 0.80, 0.10, 1.60, 0.10, 0.20, 0.10, 0.45),
        ("0504", "1310", 1.17, 0.15, 1.02, 0.25, 0.25, 0.12, 0.70),
        ("0508", "1220", 1.25, 0.15, 2.00, 0.15, 0.35, 0.20, 0.50),
        ("0612", "1632", 1.60, 0.20, 3.20, 0.20, 0.40, 0.15, 0.55),
        ("0815", "2038", 2.00, 0.20, 3.75, 0.30, 0.40, 0.20, 0.55),
        ("1008", "2520", 2.50, 0.20, 2.00, 0.20, 0.50, 0.25, 1.00),
        ("1020", "2550", 2.50, 0.20, 5.00, 0.20, 0.55, 0.15, 0.60),
        ("1218", "3246", 3.20, 0.15, 4.60, 0.15, 0.45, 0.20, 0.55),
        ("1225", "3264", 3.10, 0.15, 6.30, 0.15, 0.75, 0.15, 0.55),
        ("1806", "4516", 4.50, 0.30, 1.60, 0.30, 0.55, 0.25, 1.60),
        ("1808", "4520", 4.50, 0.40, 2.00, 0.25, 0.60, 0.40, 1.60),
        ("1812", "4532", 4.50, 0.30, 3.20, 0.20, 0.60, 0.35, 0.60),
        ("1825", "4564", 4.50, 0.30, 6.40, 0.40, 0.60, 0.35, 1.70),
        ("2010", "5025", 5.00, 0.15, 2.50, 0.15, 0.60, 0.25, 0.55),
        ("2220", "5750", 5.70, 0.50, 5.00, 0.40, 0.85, 0.35, 1.80),
        ("2225", "5664", 5.72, 0.25, 6.35, 0.25, 0.85, 0.35, 1.80),
        ("2816", "7142", 7.10, 0.25, 4.20, 0.25, 1.50, 0.25, 0.65),
        ("2920", "7451", 7.40, 0.30, 5.10, 0.30, 0.80, 0.40, 1.20),
        ("3640", "9110", 9.14, 0.25, 10.20, 0.25, 1.14, 0.38, 2.50),
    ]
    .into_iter()
    .map(|(imp, met, l, dl, w, dw, t, dt, height)| {
        outline(
            imp,
            "EIA-198 / IEC 60115-8",
            format!("Chip {imp} ({met} metric), typical height"),
            Family::Chip {
                prefix: "RESC".into(),
            },
            vec![
                ("L", tol(l, dl)),
                ("W", tol(w, dw)),
                ("T", tol(height, (0.1 * height).min(0.15))),
                ("t", tol(t, dt)),
            ],
        )
        .typical(&["T"])
    })
    .collect()
}

/// Molded tantalum capacitors by EIA-535BAAC and the sizes makers added.
fn tantalum() -> Vec<Outline> {
    type Size = (&'static str, f64, f64, f64, f64, &'static [&'static str]);
    let sizes: [Size; 21] = [
        ("1608-10", 1.60, 0.85, 0.50, 0.60, &["CASE-L"]),
        ("2012-12", 2.00, 1.25, 0.50, 0.90, &["CASE-R"]),
        ("2012-15", 2.00, 1.25, 0.50, 0.90, &["CASE-P"]),
        ("3216-10", 3.20, 1.60, 0.80, 1.20, &["CASE-I"]),
        ("3216-12", 3.20, 1.60, 0.80, 1.20, &["CASE-S"]),
        ("3216-18", 3.20, 1.60, 0.80, 1.20, &["CASE-A", "TANTALUM-A"]),
        ("3528-12", 3.50, 2.80, 0.80, 2.20, &["CASE-T"]),
        ("3528-21", 3.50, 2.80, 0.80, 2.20, &["CASE-B", "TANTALUM-B"]),
        ("6032-15", 6.00, 3.20, 1.30, 2.20, &["CASE-U"]),
        ("6032-20", 6.00, 3.20, 1.30, 2.20, &["CASE-F"]),
        ("6032-28", 6.00, 3.20, 1.30, 2.20, &["CASE-C", "TANTALUM-C"]),
        ("7343-15", 7.30, 4.30, 1.30, 2.40, &["CASE-W"]),
        ("7343-20", 7.30, 4.30, 1.30, 2.40, &["CASE-V20"]),
        ("7343-30", 7.30, 4.30, 1.30, 2.40, &["CASE-N"]),
        ("7343-31", 7.30, 4.30, 1.30, 2.40, &["CASE-D", "TANTALUM-D"]),
        ("7343-40", 7.30, 4.30, 1.30, 2.40, &["CASE-Y"]),
        (
            "7343-43",
            7.30,
            4.30,
            1.30,
            2.40,
            &["CASE-E", "CASE-X", "TANTALUM-E"],
        ),
        ("7360-38", 7.30, 6.00, 1.30, 4.10, &["CASE-E60"]),
        ("7361-38", 7.30, 6.10, 1.30, 3.10, &["CASE-V", "TANTALUM-V"]),
        ("7132-28", 7.10, 3.20, 1.30, 2.20, &["CASE-C71"]),
        ("7260-38", 7.20, 6.00, 1.30, 4.10, &["CASE-R72"]),
    ];
    sizes
        .into_iter()
        .map(|(id, l, w, s, f, names)| {
            let height = id.rsplit('-').next().and_then(|h| h.parse::<f64>().ok());
            let height = height.unwrap_or(18.0) / 10.0;
            let by = if l < 5.0 { 0.20 } else { 0.30 };
            outline(
                format!("EIA-{id}"),
                "EIA-535BAAC",
                format!("Molded capacitor {id}, {l} x {w} mm"),
                Family::MoldedFlat {
                    prefix: "CAPMP".into(),
                },
                vec![
                    ("A", tol(height - 0.1, 0.10)),
                    ("A1", r(0.00, 0.10)),
                    ("b", tol(f, 0.10)),
                    ("c", r(0.10, 0.15)),
                    ("D", tol(l - 0.3, by)),
                    ("E", tol(w, by.min(0.1 * w + 0.05))),
                    ("L", tol(l, by)),
                    ("Lp", tol(s, if l < 5.0 { 0.20 } else { 0.30 })),
                ],
            )
            .names(names)
            .typical(&["A1", "c", "D"])
        })
        .collect()
}

/// Cylindrical resistors by EN 140401-803 and diodes by DO-213.
fn melf() -> Vec<Outline> {
    let mut out = Vec::new();
    for (id, prefix, standard, names, l, d, t) in [
        (
            "MMU0102",
            "RESMELF",
            "EN 140401-803",
            &["MELF-0102", "MELF_MMU-0102", "MICROMELF-0102"] as &[&str],
            n(2.10, 2.20, 2.20),
            n(1.00, 1.10, 1.10),
            n(0.35, 0.40, 0.50),
        ),
        (
            "MMA0204",
            "RESMELF",
            "EN 140401-803",
            &["MELF-0204", "MELF_MMA-0204", "MINIMELF-0204"],
            n(3.40, 3.60, 3.60),
            n(1.30, 1.40, 1.40),
            tol(0.75, 0.10),
        ),
        (
            "MMB0207",
            "RESMELF",
            "EN 140401-803",
            &["MELF-0207", "MELF_MMB-0207"],
            n(5.65, 5.80, 5.80),
            n(2.00, 2.20, 2.20),
            tol(1.15, 0.10),
        ),
        (
            "DO-213AA",
            "DIOMELF",
            "JEDEC DO-213-AA",
            &["DO-213-AA"],
            r(3.30, 3.70),
            r(1.60, 1.70),
            r(0.41, 0.55),
        ),
        (
            "DO-213AC",
            "DIOMELF",
            "JEDEC DO-213-AC",
            &[
                "DO-213-AC",
                "MINIMELF",
                "SOD-80",
                "SOD-80C",
                "LL-34",
                "LL34",
            ],
            r(3.30, 3.60),
            r(1.30, 1.50),
            r(0.35, 0.50),
        ),
        (
            "DO-213AB",
            "DIOMELF",
            "JEDEC DO-213-AB",
            &["DO-213-AB", "MELF", "LL-41", "LL41"],
            r(4.80, 5.20),
            r(2.39, 2.66),
            r(0.41, 0.55),
        ),
        (
            "MICROMELF",
            "DIOMELF",
            "Common use (typical)",
            &["MICRO-MELF"],
            r(1.80, 2.00),
            r(1.10, 1.25),
            r(0.20, 0.35),
        ),
    ] {
        let what = if prefix.starts_with("RES") {
            "resistor"
        } else {
            "diode"
        };
        out.push(
            outline(
                id,
                standard,
                format!("Cylindrical {what} {id}"),
                Family::Melf {
                    prefix: prefix.into(),
                },
                vec![("L", l), ("D", d), ("t", t)],
            )
            .names(names)
            .typical(if id == "MICROMELF" { &["*"] } else { &[] }),
        );
    }
    out
}

/// Aluminium electrolytic capacitors: can diameter, base, greatest lead span, gap between the
/// leads, lead width and the heights that are made.
fn electrolytic() -> Vec<Outline> {
    type Size = (f64, f64, f64, f64, f64, &'static [f64]);
    const SIZES: [Size; 10] = [
        (3.0, 3.3, 4.5, 0.8, 0.45, &[5.4]),
        (4.0, 4.3, 5.5, 1.0, 0.65, &[5.4, 5.8]),
        (5.0, 5.3, 6.5, 1.5, 0.65, &[5.4, 5.8]),
        (6.3, 6.6, 7.8, 1.8, 0.65, &[5.4, 5.8, 7.7]),
        (8.0, 8.3, 10.0, 2.2, 0.65, &[6.2]),
        (8.0, 8.3, 10.0, 3.1, 0.90, &[10.0, 10.2]),
        (10.0, 10.3, 12.0, 4.6, 0.90, &[10.0, 10.2]),
        (12.5, 13.5, 15.0, 4.4, 0.90, &[13.5, 16.0]),
        (16.0, 17.0, 19.0, 6.7, 1.20, &[16.5, 21.5]),
        (18.0, 19.0, 21.0, 6.7, 1.20, &[16.5, 21.5]),
    ];
    let mut out = Vec::new();
    for (d, base, most, gap, b, heights) in SIZES {
        for h in heights {
            let span = most - 0.4;
            out.push(
                outline(
                    format!("CAPAE-{d}x{h}"),
                    "Common use (typical)",
                    format!("Aluminium electrolytic capacitor, {d} mm can, {h} mm high"),
                    Family::Can {
                        prefix: "CAPAE".into(),
                    },
                    vec![
                        ("A", tol(*h, 0.30)),
                        ("D", tol(base, 0.20)),
                        ("E", tol(base, 0.20)),
                        ("D1", tol(d, 0.50)),
                        ("L", tol(span, 0.40)),
                        ("Lp", tol((span - gap) / 2.0, 0.20)),
                        ("b", tol(b, if b < 0.8 { 0.10 } else { 0.20 })),
                    ],
                )
                .classes(&["CP_ELEC", "ELEC"])
                .typical(&["*"]),
            );
        }
    }
    out
}

/// Chip arrays, how many parts of which chip size stand beside each other, with recesses between their terminals or half holes in them.
fn arrays() -> Vec<Outline> {
    type Size = (&'static str, usize, [f64; 6], &'static [&'static str]);
    // Across the rows, along them, pitch, terminal width and length, height.
    let sizes: [Size; 11] = [
        (
            "2X0402-CONVEX",
            4,
            [1.00, 1.00, 0.50, 0.30, 0.20, 0.35],
            &["2X0402", "ARRAY-2X0402", "R_ARRAY_CONVEX_2X0402"],
        ),
        (
            "4X0402-CONVEX",
            8,
            [1.00, 2.00, 0.50, 0.30, 0.20, 0.45],
            &["4X0402", "ARRAY-4X0402", "R_ARRAY_CONVEX_4X0402"],
        ),
        (
            "8X0402-CONVEX",
            16,
            [1.60, 4.00, 0.50, 0.30, 0.30, 0.45],
            &["8X0402", "ARRAY-8X0402", "R_ARRAY_CONVEX_8X0402"],
        ),
        (
            "2X0603-CONVEX",
            4,
            [1.60, 1.60, 0.80, 0.50, 0.30, 0.50],
            &["2X0603", "ARRAY-2X0603", "R_ARRAY_CONVEX_2X0603"],
        ),
        (
            "4X0603-CONVEX",
            8,
            [1.60, 3.20, 0.80, 0.50, 0.30, 0.50],
            &["4X0603", "ARRAY-4X0603", "R_ARRAY_CONVEX_4X0603"],
        ),
        (
            "4X0805-CONVEX",
            8,
            [2.00, 5.08, 1.27, 0.80, 0.40, 0.55],
            &["4X0805", "ARRAY-4X0805", "R_ARRAY_CONVEX_4X0805"],
        ),
        (
            "4X1206-CONVEX",
            8,
            [3.20, 5.08, 1.27, 0.80, 0.50, 0.55],
            &["4X1206", "ARRAY-4X1206", "R_ARRAY_CONVEX_4X1206"],
        ),
        (
            "2X0402-CONCAVE",
            4,
            [1.00, 1.00, 0.50, 0.30, 0.20, 0.35],
            &["R_ARRAY_CONCAVE_2X0402"],
        ),
        (
            "4X0402-CONCAVE",
            8,
            [1.00, 2.00, 0.50, 0.30, 0.20, 0.45],
            &["R_ARRAY_CONCAVE_4X0402"],
        ),
        (
            "2X0603-CONCAVE",
            4,
            [1.60, 1.60, 0.80, 0.50, 0.30, 0.50],
            &["R_ARRAY_CONCAVE_2X0603"],
        ),
        (
            "4X0603-CONCAVE",
            8,
            [1.60, 3.20, 0.80, 0.50, 0.30, 0.50],
            &["R_ARRAY_CONCAVE_4X0603"],
        ),
    ];
    (sizes.into_iter())
        .map(|(id, pins, [x, y, e, b, l, height], names)| {
            let (size, kind) = id.split_once('-').unwrap_or((id, "CONVEX"));
            let prefix = match (kind, size) {
                ("CONCAVE", _) => "RESCAV",
                // Its corner terminals are wider.
                (_, "4X0603") => "RESCAXS",
                _ => "RESCAXE",
            };
            let mut rows = vec![
                ("A", max(height)),
                ("D", tol(y, 0.10)),
                ("E", tol(x, 0.10)),
                ("L", tol(l, 0.10)),
                ("b", tol(b, 0.10)),
                ("e", super::bsc(e)),
            ];
            if prefix == "RESCAXS" {
                rows.push(("b1", tol(0.65, 0.10)));
            }
            outline(
                id,
                "Common use (typical)",
                format!(
                    "Resistor array {}, {}, {x} x {y} mm",
                    size.to_lowercase(),
                    kind.to_lowercase()
                ),
                Family::ChipArray {
                    prefix: prefix.into(),
                    pins,
                },
                rows,
            )
            .names(names)
            .typical(&["*"])
        })
        .collect()
}

/// Feedthrough capacitors with three terminals: length, width, height, length of the end terminals,
/// width of those on the sides and how far these reach over the chip. The last one is the width of end
/// terminals that are narrower than the chip.
fn feedthrough() -> Vec<Outline> {
    type Size = (&'static str, [Dim; 6], Option<Dim>, &'static [&'static str]);
    let sizes: [Size; 8] = [
        (
            "0402",
            [
                tol(1.00, 0.05),
                tol(0.55, 0.05),
                tol(0.30, 0.05),
                tol(0.15, 0.06),
                tol(0.30, 0.10),
                tol(0.15, 0.10),
            ],
            None,
            &["C_FEEDTHROUGH_0402"],
        ),
        (
            "0603",
            [
                tol(1.60, 0.10),
                tol(0.80, 0.10),
                tol(0.60, 0.10),
                tol(0.25, 0.10),
                tol(0.40, 0.10),
                tol(0.20, 0.10),
            ],
            None,
            &["C_FEEDTHROUGH_0603"],
        ),
        (
            "0603-WIDE",
            [
                tol(1.60, 0.10),
                tol(0.80, 0.10),
                tol(0.60, 0.10),
                tol(0.15, 0.10),
                n(0.70, 0.80, 1.00),
                tol(0.15, 0.10),
            ],
            Some(tol(0.40, 0.10)),
            &["C_FEEDTHROUGH_0603-WIDE"],
        ),
        (
            "0805",
            [
                tol(2.00, 0.20),
                tol(1.25, 0.10),
                tol(0.85, 0.10),
                tol(0.30, 0.20),
                tol(0.60, 0.20),
                tol(0.25, 0.20),
            ],
            None,
            &["C_FEEDTHROUGH_0805"],
        ),
        (
            "1205",
            [
                tol(3.20, 0.20),
                tol(1.25, 0.20),
                tol(0.70, 0.20),
                tol(0.30, 0.20),
                tol(1.10, 0.30),
                tol(0.25, 0.20),
            ],
            None,
            &["C_FEEDTHROUGH_1205"],
        ),
        (
            "1206",
            [
                tol(3.20, 0.20),
                tol(1.60, 0.20),
                tol(1.30, 0.20),
                tol(0.40, 0.30),
                tol(1.10, 0.30),
                tol(0.30, 0.20),
            ],
            None,
            &["C_FEEDTHROUGH_1206"],
        ),
        (
            "1806",
            [
                tol(4.50, 0.30),
                tol(1.60, 0.30),
                tol(1.00, 0.20),
                tol(0.40, 0.30),
                tol(1.50, 0.30),
                n(0.10, 0.30, 0.60),
            ],
            None,
            &["C_FEEDTHROUGH_1806"],
        ),
        (
            "2220",
            [
                tol(5.70, 0.30),
                tol(5.00, 0.30),
                tol(2.20, 0.30),
                tol(0.30, 0.20),
                n(1.50, 1.70, 2.00),
                tol(0.30, 0.20),
            ],
            Some(n(4.40, 4.70, 5.20)),
            &["C_FEEDTHROUGH_2220"],
        ),
    ];
    (sizes.into_iter())
        .map(|(size, [l, w, t, end, middle, over], narrow, names)| {
            let (code, wide) = size.split_once('-').unwrap_or((size, ""));
            let form = if wide.is_empty() {
                ""
            } else {
                ", wide side terminals"
            };
            let mut rows = vec![
                ("L", l),
                ("W", w),
                ("T", t),
                ("t", end),
                ("b1", middle),
                ("t1", over),
            ];
            rows.extend(narrow.map(|b| ("b", b)));
            outline(
                format!("FEEDTHROUGH-{size}"),
                "Common use (typical)",
                format!(
                    "Feedthrough capacitor {code}, three terminals{form}, {} x {} mm",
                    l.nominal(),
                    w.nominal()
                ),
                Family::ChipFeedthrough {
                    prefix: "CAPFT".into(),
                },
                rows,
            )
            .names(names)
            .typical(&["*"])
        })
        .collect()
}
