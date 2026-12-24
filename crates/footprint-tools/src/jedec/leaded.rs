//! Outlines of surface-mount packages with leads: gull wings, J-leads, flat leads and tabs.

use super::{Names, Outline, Rows, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::{Family, PadOverride};

pub(super) fn all() -> Vec<Outline> {
    let mut out = tssop();
    out.extend(tssop_fine());
    out.extend(ssop());
    out.extend(tsop());
    out.extend(soic());
    out.extend(transistors());
    out.extend(diodes());
    out.extend(quad_flat());
    out.extend(j_leads());
    out.extend(tabs());
    out
}

/// A length in inches, as many of these drawings have them.
fn inch(v: f64) -> f64 {
    (v * 25.4 * 1000.0).round() / 1000.0
}

/// The variations of MO-153 besides those of 4.4 mm with a pitch of 0.65 mm.
fn tssop() -> Vec<Outline> {
    // Variation, pins and body length, by body width and pitch.
    type Group = (f64, f64, &'static [(&'static str, usize, f64)]);
    const GROUPS: [Group; 8] = [
        (
            4.4,
            0.5,
            &[
                ("BA", 20, 5.0),
                ("BB", 24, 6.5),
                ("BC", 28, 7.8),
                ("BC-1", 30, 7.8),
                ("BD", 36, 9.7),
                ("BD-1", 38, 9.7),
                ("BE", 44, 11.0),
                ("BF", 50, 12.5),
            ],
        ),
        (
            4.4,
            0.4,
            &[
                ("CA", 24, 5.0),
                ("CB", 32, 6.5),
                ("CC", 36, 7.8),
                ("CD", 48, 9.7),
            ],
        ),
        (
            6.1,
            0.65,
            &[
                ("DA", 24, 7.8),
                ("DB", 28, 9.7),
                ("DB-1", 30, 9.7),
                ("DC", 32, 11.0),
                ("DD", 36, 12.5),
                ("DD-1", 38, 12.5),
                ("DE", 40, 14.0),
            ],
        ),
        (
            6.1,
            0.5,
            &[
                ("EA", 28, 7.8),
                ("EB", 36, 9.7),
                ("EC", 40, 11.0),
                ("EC-1", 44, 11.0),
                ("ED", 48, 12.5),
                ("EE", 56, 14.0),
                ("EF", 64, 17.0),
            ],
        ),
        (
            6.1,
            0.4,
            &[
                ("FA", 36, 7.8),
                ("FB", 48, 9.7),
                ("FC", 52, 11.0),
                ("FD", 56, 12.5),
                ("FE", 64, 14.0),
                ("FF", 80, 17.0),
            ],
        ),
        (
            8.0,
            0.65,
            &[
                ("GA", 28, 9.7),
                ("GB", 32, 11.0),
                ("GC", 36, 12.5),
                ("GD", 40, 14.0),
            ],
        ),
        (
            8.0,
            0.5,
            &[
                ("HA", 36, 9.7),
                ("HB", 40, 11.0),
                ("HC", 48, 12.5),
                ("HD", 56, 14.0),
            ],
        ),
        (
            8.0,
            0.4,
            &[
                ("JA", 48, 9.7),
                ("JB", 52, 11.0),
                ("JC", 56, 12.5),
                ("JC-1", 60, 12.5),
                ("JD", 64, 14.0),
                ("JD-1", 68, 14.0),
            ],
        ),
    ];
    let mut out = Vec::new();
    for (width, e, variations) in GROUPS {
        let b = match e {
            0.65 => r(0.19, 0.30),
            0.5 => r(0.17, 0.27),
            _ => r(0.13, 0.23),
        };
        for (v, pins, long) in variations {
            out.push(
                outline(
                    format!("MO-153-{v}"),
                    "JEDEC MO-153",
                    format!("TSSOP-{pins}, {width} mm body, {e} mm pitch"),
                    Family::GullWingDual { pins: *pins },
                    vec![
                        ("A", max(1.20)),
                        ("A1", r(0.05, 0.15)),
                        ("A2", n(0.80, 1.00, 1.05)),
                        ("b", b),
                        ("c", r(0.09, 0.20)),
                        ("D", tol(*long, 0.10)),
                        ("E", tol(width + 2.0, 0.20)),
                        ("E1", tol(width, 0.10)),
                        ("e", bsc(e)),
                        ("L", n(0.45, 0.60, 0.75)),
                    ],
                )
                .classes(&["TSSOP", "HTSSOP"]),
            );
        }
    }
    out
}

/// The variations of MO-194: more leads on the bodies of MO-153, at a pitch of 0.4 mm.
fn tssop_fine() -> Vec<Outline> {
    [
        ("AA", 14, 4.4, 3.6),
        ("AB", 16, 4.4, 3.6),
        ("AC", 20, 4.4, 5.0),
        ("AF", 56, 4.4, 11.3),
        ("BB", 100, 6.1, 20.8),
    ]
    .into_iter()
    .map(|(v, pins, width, long)| {
        outline(
            format!("MO-194-{v}"),
            "JEDEC MO-194",
            format!("TSSOP-{pins}, {width} mm body, 0.4 mm pitch"),
            Family::GullWingDual { pins },
            vec![
                ("A", max(1.20)),
                ("A1", r(0.05, 0.15)),
                ("A2", n(0.80, 1.00, 1.05)),
                ("b", r(0.13, 0.23)),
                ("c", r(0.09, 0.20)),
                ("D", tol(long, 0.10)),
                ("E", tol(width + 2.0, 0.20)),
                ("E1", tol(width, 0.10)),
                ("e", bsc(0.4)),
                ("L", n(0.45, 0.60, 0.75)),
            ],
        )
        .classes(&["TSSOP", "TVSOP"])
    })
    .collect()
}

/// MO-150, MO-137, MO-118 and the eight-pin body of MO-187 with leads under it.
fn ssop() -> Vec<Outline> {
    let mut out = Vec::new();
    for (v, pins, long) in [
        ("AA", 8, 3.0),
        ("AB", 14, 6.2),
        ("AC", 16, 6.2),
        ("AE", 20, 7.2),
        ("AG", 24, 8.2),
        ("AH", 28, 10.2),
    ] {
        out.push(
            outline(
                format!("MO-150-{v}"),
                "JEDEC MO-150",
                format!("SSOP-{pins}, 5.3 mm body, 0.65 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", max(2.00)),
                    ("A1", r(0.05, 0.15)),
                    ("A2", n(1.65, 1.75, 1.85)),
                    ("b", r(0.22, 0.38)),
                    ("c", r(0.09, 0.25)),
                    ("D", tol(long, 0.30)),
                    ("E", tol(7.80, 0.40)),
                    ("E1", tol(5.30, 0.30)),
                    ("e", bsc(0.65)),
                    ("L", n(0.55, 0.75, 0.95)),
                ],
            )
            .classes(&["SSOP"]),
        );
    }
    for (v, pins, long) in [
        ("AB", 16, 4.90),
        ("AD", 20, 8.66),
        ("AE", 24, 8.66),
        ("AF", 28, 9.90),
    ] {
        out.push(
            outline(
                format!("MO-137-{v}"),
                "JEDEC MO-137",
                format!("QSOP-{pins}, 3.9 mm body, 0.635 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", r(1.35, 1.75)),
                    ("A1", r(0.10, 0.25)),
                    ("b", r(0.20, 0.30)),
                    ("c", r(0.18, 0.25)),
                    ("D", tol(long, 0.10)),
                    ("E", n(5.79, 6.00, 6.20)),
                    ("E1", n(3.81, 3.90, 3.99)),
                    ("e", bsc(0.635)),
                    ("L", r(0.41, 1.27)),
                ],
            )
            .classes(&["QSOP", "SSOP"]),
        );
    }
    for (v, pins, long) in [("AA", 48, 15.875), ("AB", 56, 18.415)] {
        out.push(
            outline(
                format!("MO-118-{v}"),
                "JEDEC MO-118",
                format!("SSOP-{pins}, 7.5 mm body, 0.635 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", n(2.41, 2.59, 2.79)),
                    ("A1", r(0.20, 0.41)),
                    ("b", r(0.20, 0.34)),
                    ("c", r(0.13, 0.25)),
                    ("D", tol(long, 0.127)),
                    ("E", r(10.03, 10.67)),
                    ("E1", n(7.39, 7.50, 7.59)),
                    ("e", bsc(0.635)),
                    ("L", r(0.51, 1.02)),
                ],
            )
            .classes(&["SSOP"]),
        );
    }
    out
}

/// MO-142 with leads at the short ends and MS-024 with leads along the long sides.
fn tsop() -> Vec<Outline> {
    let mut out = Vec::new();
    for (letter, pins, wide) in [
        ('A', 24, 6.0),
        ('B', 32, 8.0),
        ('C', 40, 10.0),
        ('D', 48, 12.0),
        ('E', 56, 14.0),
    ] {
        // The 14 mm wide bodies begin with the second length.
        let lengths = [14.0, 16.0, 18.0, 20.0];
        for (k, span) in lengths[usize::from(letter == 'E')..].iter().enumerate() {
            let second = ['A', 'B', 'C', 'D'][k];
            out.push(
                outline(
                    format!("MO-142-{letter}{second}"),
                    "JEDEC MO-142",
                    format!("TSOP-I-{pins}, {span} x {wide} mm, 0.5 mm pitch"),
                    Family::GullWingDual { pins },
                    vec![
                        ("A", max(1.20)),
                        ("A1", r(0.05, 0.15)),
                        ("A2", n(0.95, 1.00, 1.05)),
                        ("b", n(0.17, 0.22, 0.27)),
                        ("c", r(0.10, 0.21)),
                        ("D", tol(wide, 0.10)),
                        ("E", tol(*span, 0.25)),
                        ("E1", tol(span - 1.6, 0.10)),
                        ("e", bsc(0.5)),
                        ("L", n(0.50, 0.60, 0.70)),
                    ],
                )
                .classes(&["TSOP-I", "TSOP"]),
            );
        }
    }
    for (pins, long, e, b) in [
        (28, 18.41, 1.27, r(0.30, 0.52)),
        (32, 20.95, 1.27, r(0.30, 0.52)),
        (44, 18.41, 0.8, r(0.30, 0.45)),
        (50, 20.95, 0.8, r(0.30, 0.45)),
        (54, 22.22, 0.8, r(0.30, 0.45)),
        (66, 22.22, 0.65, r(0.22, 0.38)),
        (86, 22.22, 0.5, r(0.17, 0.27)),
    ] {
        out.push(
            outline(
                format!("TSOP-II-{pins}"),
                "JEDEC MS-024",
                format!("TSOP-II-{pins}, 10.16 mm body, {e} mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", max(1.20)),
                    ("A1", r(0.05, 0.15)),
                    ("A2", n(0.95, 1.00, 1.05)),
                    ("b", b),
                    ("c", r(0.12, 0.21)),
                    ("D", tol(long, 0.13)),
                    ("E", tol(11.76, 0.20)),
                    ("E1", tol(10.16, 0.13)),
                    ("e", bsc(e)),
                    ("L", n(0.40, 0.50, 0.60)),
                ],
            )
            .classes(&["TSOP-II", "TSOP"]),
        );
    }
    out
}

fn soic() -> Vec<Outline> {
    let wide = outline(
        "MS-013-AF",
        "JEDEC MS-013",
        "SOIC-14 wide, 7.5 mm body, 1.27 mm pitch",
        Family::GullWingDual { pins: 14 },
        vec![
            ("A", r(2.35, 2.65)),
            ("A1", r(0.10, 0.30)),
            ("A2", r(2.05, 2.55)),
            ("b", r(0.31, 0.51)),
            ("c", r(0.20, 0.33)),
            ("D", tol(9.00, 0.20)),
            ("E", n(10.00, 10.30, 10.65)),
            ("E1", tol(7.50, 0.10)),
            ("e", bsc(1.27)),
            ("L", r(0.40, 1.27)),
        ],
    )
    .classes(&["SOIC", "SO", "SOP", "SOIC-W", "SOICW"]);
    let long = outline(
        "MO-119-AC",
        "JEDEC MO-119",
        "SOIC-32, 7.5 mm body, 1.27 mm pitch",
        Family::GullWingDual { pins: 32 },
        vec![
            ("A", max(2.64)),
            ("A1", r(0.10, 0.30)),
            ("b", n(0.355, 0.406, 0.508)),
            ("c", r(0.15, 0.32)),
            ("D", n(20.625, 20.777, 20.930)),
            ("E", n(10.287, 10.465, 10.643)),
            ("E1", n(7.417, 7.518, 7.595)),
            ("e", bsc(1.27)),
            ("L", n(0.533, 0.787, 1.041)),
        ],
    )
    .classes(&["SOIC", "SO", "SOP", "SOIC-W", "SOICW"]);
    let mut five = outline(
        "MO-155-AA",
        "JEDEC MO-155",
        "SOP-5, 4.4 mm body, 1.27 mm pitch",
        Family::GullWingDual { pins: 6 },
        vec![
            ("A", r(2.25, 3.00)),
            ("A1", r(0.05, 0.20)),
            ("A2", n(2.20, 2.50, 2.80)),
            ("b", r(0.35, 0.50)),
            ("c", r(0.10, 0.30)),
            ("D", tol(3.60, 0.10)),
            ("E", tol(7.00, 0.20)),
            ("E1", tol(4.40, 0.10)),
            ("e", bsc(1.27)),
            ("L", n(0.50, 0.70, 0.90)),
        ],
    )
    .classes(&["SOP", "SOIC"])
    .names(&["SOP-5", "SO-5"]);
    five.numbers = vec!["1", "2", "3", "4", "", "5"];
    vec![wide, long, five]
}

/// Small transistor outlines besides the most common ones.
fn transistors() -> Vec<Outline> {
    let sot23 = |b: Dim, e: f64, a: Dim, a1: Dim, a2: Dim| -> Rows {
        vec![
            ("A", a),
            ("A1", a1),
            ("A2", a2),
            ("b", b),
            ("c", r(0.08, 0.22)),
            ("D", tol(2.90, 0.10)),
            ("E", tol(2.80, 0.20)),
            ("E1", tol(1.60, 0.10)),
            ("e", bsc(e)),
            ("L", n(0.30, 0.45, 0.60)),
        ]
    };
    let thick = |b, e| sot23(b, e, max(1.45), r(0.00, 0.15), n(0.90, 1.15, 1.30));
    let thin = |b, e| sot23(b, e, max(1.10), r(0.00, 0.10), n(0.70, 0.90, 1.00));
    let (wide, narrow) = (r(0.30, 0.50), r(0.22, 0.38));
    let mut out = Vec::new();
    for (id, standard, what, pins, rows, names) in [
        (
            "SOT-23-8",
            "JEDEC MO-178-BA",
            "SOT-23-8, 1.6 mm body, 0.65 mm pitch",
            8,
            thick(narrow, 0.65),
            &["MO-178-BA", "SOT-28"] as Names,
        ),
        (
            "TSOT-23-6",
            "JEDEC MO-193-AA",
            "TSOT-23-6, 1.6 mm body, 0.95 mm pitch",
            6,
            thin(wide, 0.95),
            &["MO-193-AA", "SOT-23-6-THIN", "TSOP-6"],
        ),
        (
            "TSOT-23-5",
            "JEDEC MO-193-AB",
            "TSOT-23-5, 1.6 mm body, 0.95 mm pitch",
            6,
            thin(wide, 0.95),
            &["MO-193-AB", "SOT-23-5-THIN", "TSOT-5", "TSOP-5"],
        ),
        (
            "TSOT-23-8",
            "JEDEC MO-193-BA",
            "TSOT-23-8, 1.6 mm body, 0.65 mm pitch",
            8,
            thin(narrow, 0.65),
            &["MO-193-BA"],
        ),
        (
            "SC-70-8",
            "JEDEC MO-203-BA",
            "SC-70-8, 1.25 mm body, 0.5 mm pitch",
            8,
            vec![
                ("A", r(0.80, 1.10)),
                ("A1", r(0.00, 0.10)),
                ("A2", r(0.70, 1.00)),
                ("b", r(0.15, 0.27)),
                ("c", r(0.08, 0.22)),
                ("D", tol(2.00, 0.15)),
                ("E", tol(2.10, 0.30)),
                ("E1", tol(1.25, 0.15)),
                ("e", bsc(0.5)),
                ("L", n(0.26, 0.36, 0.46)),
            ],
            &["MO-203-BA", "SC-8"],
        ),
    ] {
        let mut o = outline(id, standard, what, Family::GullWingDual { pins }, rows).names(names);
        if id == "TSOT-23-5" {
            o.numbers = vec!["1", "2", "3", "4", "", "5"];
        }
        out.push(o);
    }
    // Four leads, of which the first is wider and closer to the second.
    let mut four = |id: &str, standard, names, rows: Rows, wide: f64, inwards: f64| {
        let mut o = outline(
            id,
            standard,
            format!("{id}, four leads with a wide pin 1"),
            Family::GullWingDual { pins: 4 },
            rows,
        )
        .names(names);
        o.pin1_mark = false;
        o.overrides = vec![(
            "1",
            PadOverride {
                lead_width: Some(wide),
                lead_offset: Some(-inwards),
                ..PadOverride::default()
            },
        )];
        out.push(o);
    };
    four(
        "SOT-143",
        "JEDEC TO-253-AA",
        &["SOT-143B", "TO-253", "TO-253-AA", "TO-253AA", "SC-61"],
        vec![
            ("A", r(0.80, 1.22)),
            ("A1", r(0.02, 0.10)),
            ("b", r(0.30, 0.51)),
            ("c", r(0.08, 0.20)),
            ("D", n(2.80, 2.92, 3.04)),
            ("E", n(2.10, 2.37, 2.64)),
            ("E1", n(1.20, 1.30, 1.40)),
            ("e", bsc(1.92)),
            ("L", r(0.30, 0.60)),
        ],
        0.83,
        0.20,
    );
    four(
        "SOT-343",
        "JEITA SC-82 (typical)",
        &["SC-70-4", "SC-82", "SC-82AB", "SOT-343N"],
        vec![
            ("A", r(0.80, 1.10)),
            ("A1", r(0.00, 0.10)),
            ("b", r(0.25, 0.40)),
            ("c", r(0.10, 0.25)),
            ("D", tol(2.00, 0.20)),
            ("E", tol(2.10, 0.20)),
            ("E1", tol(1.25, 0.10)),
            ("e", bsc(1.30)),
            ("L", n(0.15, 0.30, 0.45)),
        ],
        0.60,
        0.15,
    );
    if let Some(o) = out.last_mut() {
        o.typical = &["b", "L"];
    }
    out
}

/// Id, standard, other names, sizes, height above the board, prefix.
type Flat = (
    &'static str,
    &'static str,
    Names,
    [Dim; 6],
    Dim,
    &'static str,
);

/// Two-terminal diode outlines, with gull wings and with leads folded under the body.
fn diodes() -> Vec<Outline> {
    let mut out = Vec::new();
    for (id, names, a, b, d, e, e1, l) in [
        (
            "SOD-123",
            &["SOD123"] as Names,
            r(0.94, 1.35),
            r(0.45, 0.65),
            r(1.40, 1.80),
            r(3.55, 3.85),
            r(2.55, 2.85),
            r(0.25, 0.60),
        ),
        (
            "SOD-323",
            &["SC-76", "SOD323"],
            r(0.80, 1.10),
            r(0.25, 0.40),
            r(1.15, 1.35),
            r(2.30, 2.70),
            r(1.60, 1.80),
            r(0.15, 0.45),
        ),
    ] {
        out.push(
            outline(
                id,
                "JEITA and common use",
                format!("{id} diode with two gull-wing leads"),
                Family::GullWingDual { pins: 2 },
                vec![
                    ("A", a),
                    ("A1", r(0.00, 0.10)),
                    ("b", b),
                    ("c", r(0.08, 0.20)),
                    ("D", d),
                    ("E", e),
                    ("E1", e1),
                    ("L", l),
                ],
            )
            .names(names),
        );
    }
    // Body length and width, span, foot, lead width, height.
    let flat: [Flat; 13] = [
        (
            "SMA",
            "JEDEC DO-214-AC",
            &["DO-214AC", "DO-214-AC"],
            [
                r(3.99, 4.50),
                r(2.54, 2.79),
                r(4.93, 5.28),
                r(0.76, 1.52),
                r(1.25, 1.65),
                r(1.98, 2.29),
            ],
            r(0.152, 0.305),
            "DIOM",
        ),
        (
            "SMB",
            "JEDEC DO-214-AA",
            &["DO-214AA", "DO-214-AA"],
            [
                r(4.06, 4.57),
                r(3.30, 3.94),
                r(5.21, 5.59),
                r(0.76, 1.52),
                r(1.95, 2.20),
                r(2.13, 2.44),
            ],
            r(0.152, 0.305),
            "DIOM",
        ),
        (
            "SMC",
            "JEDEC DO-214-AB",
            &["DO-214AB", "DO-214-AB"],
            [
                r(6.60, 7.11),
                r(5.59, 6.22),
                r(7.75, 8.13),
                r(0.76, 1.52),
                r(2.90, 3.20),
                r(2.06, 2.62),
            ],
            r(0.152, 0.305),
            "DIOM",
        ),
        (
            "SOD-123F",
            "Common use",
            &["SOD123F"],
            [
                r(2.50, 2.70),
                r(1.50, 1.70),
                r(3.40, 3.60),
                r(0.30, 0.55),
                r(0.55, 0.70),
                r(1.00, 1.20),
            ],
            r(0.10, 0.25),
            "SODFL",
        ),
        (
            "SOD-123W",
            "Common use",
            &["SOD123W", "CFP3"],
            [
                r(2.40, 2.80),
                r(1.50, 1.90),
                r(3.30, 3.70),
                r(0.40, 0.80),
                r(0.80, 1.05),
                r(0.90, 1.10),
            ],
            r(0.10, 0.22),
            "SODFL",
        ),
        (
            "SOD-128",
            "Common use",
            &["SOD128", "CFP5", "SOD-128F"],
            [
                r(3.60, 4.00),
                r(2.30, 2.70),
                r(4.40, 5.00),
                r(0.40, 0.80),
                r(1.60, 1.90),
                r(0.90, 1.10),
            ],
            r(0.10, 0.22),
            "SODFL",
        ),
        (
            "SMP",
            "JEDEC DO-220-AA",
            &["DO-220AA", "DO-220-AA", "SMP_DO-220AA"],
            [
                r(3.19, 3.61),
                r(1.88, 2.18),
                r(3.70, 4.00),
                r(0.40, 0.80),
                r(0.61, 0.91),
                r(0.85, 1.15),
            ],
            r(0.10, 0.35),
            "SODFL",
        ),
        (
            "MICROSMP",
            "JEDEC DO-219-AD",
            &["DO-219AD", "DO-219-AD"],
            [
                r(2.10, 2.30),
                r(1.20, 1.40),
                r(2.40, 2.70),
                r(0.20, 0.45),
                r(0.70, 0.90),
                r(0.65, 0.75),
            ],
            r(0.10, 0.20),
            "SODFL",
        ),
        (
            "SMF",
            "JEDEC DO-219-AB",
            &["DO-219AB", "DO-219-AB", "SOD-123FL"],
            [
                r(2.70, 2.90),
                r(1.70, 1.90),
                r(3.50, 3.90),
                r(0.35, 0.85),
                r(0.80, 1.10),
                r(0.88, 1.08),
            ],
            r(0.10, 0.25),
            "SODFL",
        ),
        (
            "SOD-323F",
            "JEITA SC-90",
            &["SC-90", "SC-90A", "SOD323F"],
            [
                r(1.60, 1.80),
                r(1.15, 1.35),
                r(2.30, 2.70),
                r(0.20, 0.45),
                r(0.25, 0.40),
                r(0.65, 0.80),
            ],
            r(0.10, 0.25),
            "SODFL",
        ),
        (
            "SOD-523",
            "JEITA SC-79",
            &["SC-79", "SOD523"],
            [
                r(1.10, 1.30),
                r(0.75, 0.85),
                r(1.50, 1.70),
                r(0.15, 0.25),
                r(0.26, 0.34),
                r(0.58, 0.65),
            ],
            r(0.11, 0.17),
            "SODFL",
        ),
        (
            "SOD-723",
            "Common use",
            &["SOD723"],
            [
                r(0.95, 1.05),
                r(0.55, 0.65),
                r(1.35, 1.45),
                r(0.15, 0.25),
                r(0.25, 0.32),
                r(0.49, 0.55),
            ],
            r(0.08, 0.15),
            "SODFL",
        ),
        (
            "SOD-923",
            "Common use",
            &["SOD923"],
            [
                r(0.75, 0.85),
                r(0.55, 0.65),
                r(0.95, 1.05),
                r(0.05, 0.15),
                r(0.15, 0.25),
                r(0.34, 0.40),
            ],
            r(0.07, 0.17),
            "SODFL",
        ),
    ];
    for (id, standard, names, [d, e, l, lp, b, a], c, prefix) in flat {
        let mut o = outline(
            id,
            standard,
            format!("{id} diode with leads folded under the body"),
            Family::MoldedFlat {
                prefix: prefix.into(),
            },
            vec![
                ("A", a),
                ("A1", r(0.00, 0.10)),
                ("b", b),
                ("c", c),
                ("D", d),
                ("E", e),
                ("L", l),
                ("Lp", lp),
            ],
        )
        .names(names)
        .typical(if id.starts_with("SOD") { &["Lp"] } else { &[] });
        if id == "SMP" {
            // The chip sits on the cathode, which is wider and reaches over most of the body.
            o.rows.push(("L1", r(2.20, 2.60)));
            o.overrides = vec![(
                "1",
                PadOverride {
                    lead_width: Some(1.20),
                    ..PadOverride::default()
                },
            )];
        }
        out.push(o);
    }
    out
}

/// Quad flat packs: the other bodies and pitches of MS-026, and MS-022 and MS-029.
fn quad_flat() -> Vec<Outline> {
    let quad = |x: usize, y: usize| Family::GullWingQuad {
        pins_x: x,
        pins_y: y,
    };
    let lead = |e: f64| match e {
        0.8 | 1.0 => n(0.30, 0.37, 0.45),
        0.65 => n(0.22, 0.32, 0.38),
        0.5 => n(0.17, 0.22, 0.27),
        _ => n(0.13, 0.18, 0.23),
    };
    let mut out = Vec::new();
    // Pins on the left and at the bottom, body along X and Y, pitch.
    for (x, y, bx, by, e) in [
        (8, 8, 5.0, 5.0, 0.5),
        (10, 10, 5.0, 5.0, 0.4),
        (16, 16, 7.0, 7.0, 0.4),
        (13, 13, 10.0, 10.0, 0.65),
        (20, 20, 10.0, 10.0, 0.4),
        (13, 13, 14.0, 14.0, 1.0),
        (16, 16, 12.0, 12.0, 0.65),
        (20, 20, 12.0, 12.0, 0.5),
        (25, 25, 12.0, 12.0, 0.4),
        (16, 16, 14.0, 14.0, 0.8),
        (20, 20, 14.0, 14.0, 0.65),
        (32, 32, 14.0, 14.0, 0.4),
        (40, 40, 18.0, 18.0, 0.4),
        (28, 28, 20.0, 20.0, 0.65),
        (44, 44, 20.0, 20.0, 0.4),
        (40, 40, 24.0, 24.0, 0.5),
        (44, 44, 24.0, 24.0, 0.5),
        (54, 54, 24.0, 24.0, 0.4),
        (52, 52, 28.0, 28.0, 0.5),
        (64, 64, 28.0, 28.0, 0.4),
        (38, 26, 14.0, 20.0, 0.5),
        (30, 20, 14.0, 20.0, 0.65),
    ] {
        let pins = 2 * (x + y);
        for (kind, a, a2) in [
            ("LQFP", max(1.60), n(1.35, 1.40, 1.45)),
            ("TQFP", max(1.20), n(0.95, 1.00, 1.05)),
        ] {
            out.push(
                outline(
                    format!("{kind}-{pins}-{bx:.0}x{by:.0}-{e}"),
                    "JEDEC MS-026",
                    format!("{kind}-{pins}, {bx:.0} x {by:.0} mm body, {e} mm pitch"),
                    quad(x, y),
                    vec![
                        ("A", a),
                        ("A1", r(0.05, 0.15)),
                        ("A2", a2),
                        ("b", lead(e)),
                        ("c", r(0.09, 0.20)),
                        ("D", bsc(by + 2.0)),
                        ("D1", bsc(by)),
                        ("E", bsc(bx + 2.0)),
                        ("E1", bsc(bx)),
                        ("e", bsc(e)),
                        ("L", n(0.45, 0.60, 0.75)),
                    ],
                )
                .classes(if kind == "LQFP" {
                    &["LQFP", "QFP", "HLQFP"]
                } else {
                    &["TQFP", "QFP", "HTQFP"]
                }),
            );
        }
    }
    for (standard, x, y, bx, by, e, a, a2) in [
        ("JEDEC MS-022", 11, 11, 10.0, 10.0, 0.8, 2.45, 2.00),
        ("JEDEC MS-022", 13, 13, 10.0, 10.0, 0.65, 2.45, 2.00),
        ("JEDEC MS-022", 20, 20, 14.0, 14.0, 0.65, 2.45, 2.00),
        ("JEDEC MS-022", 24, 16, 14.0, 20.0, 0.8, 3.15, 2.70),
        ("JEDEC MS-022", 30, 20, 14.0, 20.0, 0.65, 3.15, 2.70),
        ("JEDEC MS-022", 32, 32, 28.0, 28.0, 0.8, 3.85, 3.40),
        ("JEDEC MS-022", 40, 40, 28.0, 28.0, 0.65, 3.85, 3.40),
        ("JEDEC MS-029", 52, 52, 28.0, 28.0, 0.5, 4.10, 3.40),
        ("JEDEC MS-029", 60, 60, 32.0, 32.0, 0.5, 4.10, 3.40),
    ] {
        let pins = 2 * (x + y);
        let long = standard.ends_with("22");
        let (more, foot) = if long {
            (3.2, n(0.73, 0.88, 1.03))
        } else {
            (2.6, n(0.45, 0.60, 0.75))
        };
        let b = match e {
            0.8 => r(0.29, 0.45),
            0.65 => r(0.22, 0.40),
            _ => r(0.17, 0.27),
        };
        out.push(
            outline(
                format!("PQFP-{pins}-{bx:.0}x{by:.0}-{e}"),
                standard,
                format!("PQFP-{pins}, {bx:.0} x {by:.0} mm body, {e} mm pitch"),
                quad(x, y),
                vec![
                    ("A", max(a)),
                    ("A1", r(0.00, 0.25)),
                    ("A2", tol(a2, 0.20)),
                    ("b", b),
                    ("c", r(0.11, 0.23)),
                    ("D", bsc(by + more)),
                    ("D1", bsc(by)),
                    ("E", bsc(bx + more)),
                    ("E1", bsc(bx)),
                    ("e", bsc(e)),
                    ("L", foot),
                ],
            )
            .classes(&["PQFP", "QFP", "MQFP"]),
        );
    }
    out
}

/// SOJ by MS-023 and MS-027 and PLCC by MS-018 and MS-016.
fn j_leads() -> Vec<Outline> {
    let mut out = Vec::new();
    for (standard, v, pins, wide, long) in [
        ("MS-023", "AA", 24, 7.62, 15.875),
        ("MS-023", "AD", 28, 7.62, 18.415),
        ("MS-023", "AE", 32, 7.62, 20.955),
        ("MS-027", "AA", 28, 10.16, 18.415),
        ("MS-027", "AC", 32, 10.16, 20.955),
        ("MS-027", "AE", 36, 10.16, 23.495),
        ("MS-027", "AH", 44, 10.16, 28.575),
    ] {
        let narrow = wide < 8.0;
        out.push(
            outline(
                format!("{standard}-{v}"),
                if narrow {
                    "JEDEC MS-023"
                } else {
                    "JEDEC MS-027"
                },
                format!("SOJ-{pins}, {wide} mm body, 1.27 mm pitch"),
                Family::SmallOutline {
                    prefix: "SOJ".into(),
                    pins,
                },
                vec![
                    ("A", r(3.251, 3.759)),
                    ("A1", r(0.60, 1.00)),
                    ("b", r(0.38, 0.51)),
                    ("c", r(0.18, 0.28)),
                    ("D", tol(long, 0.127)),
                    (
                        "E",
                        if narrow {
                            tol(8.509, 0.127)
                        } else {
                            tol(11.176, 0.127)
                        },
                    ),
                    ("E1", tol(wide, 0.127)),
                    (
                        "E2",
                        if narrow {
                            tol(6.731, 0.254)
                        } else {
                            tol(9.398, 0.254)
                        },
                    ),
                    ("e", bsc(1.27)),
                ],
            )
            .classes(&["SOJ"])
            .typical(&["A1", "c", "E2"]),
        );
    }
    // Overall and body size and contact span in inches, along X and Y.
    for (id, standard, x, y, over, body, contact) in [
        (
            "AA",
            "JEDEC MS-018",
            5,
            5,
            [0.390; 2],
            [0.353; 2],
            [0.310; 2],
        ),
        (
            "AB",
            "JEDEC MS-018",
            7,
            7,
            [0.490; 2],
            [0.453; 2],
            [0.410; 2],
        ),
        (
            "AC",
            "JEDEC MS-018",
            11,
            11,
            [0.690; 2],
            [0.653; 2],
            [0.610; 2],
        ),
        (
            "AD",
            "JEDEC MS-018",
            13,
            13,
            [0.790; 2],
            [0.753; 2],
            [0.710; 2],
        ),
        (
            "AE",
            "JEDEC MS-018",
            17,
            17,
            [0.990; 2],
            [0.954; 2],
            [0.910; 2],
        ),
        (
            "AF",
            "JEDEC MS-018",
            21,
            21,
            [1.190; 2],
            [1.154; 2],
            [1.110; 2],
        ),
        (
            "AE",
            "JEDEC MS-016",
            7,
            9,
            [0.490, 0.590],
            [0.450, 0.550],
            [0.410, 0.510],
        ),
    ] {
        let pins = 2 * (x + y);
        let low = pins < 32 || standard.ends_with("16");
        let [ex, ey] = over.map(|v| tol(inch(v), 0.127));
        let [bx, by] = body.map(|v| tol(inch(v), 0.076));
        let [cx, cy] = contact.map(|v| tol(inch(v), 0.508));
        out.push(
            outline(
                format!("{}-{id}", standard.trim_start_matches("JEDEC ")),
                standard,
                format!("PLCC-{pins}, 1.27 mm pitch"),
                Family::ChipCarrier {
                    prefix: "PLCC".into(),
                    pins_x: y,
                    pins_y: x,
                },
                vec![
                    ("A", if low { r(3.56, 4.57) } else { r(4.19, 4.57) }),
                    ("A1", r(0.51, 0.90)),
                    ("b", r(0.33, 0.53)),
                    ("c", r(0.18, 0.28)),
                    ("D", ey),
                    ("D1", by),
                    ("D2", cy),
                    ("E", ex),
                    ("E1", bx),
                    ("E2", cx),
                    ("e", bsc(1.27)),
                ],
            )
            .classes(&["PLCC"]),
        );
    }
    out
}

/// The rows of a D2PAK, by the pitch and the width of its leads. The stub of a cut lead is as long as
/// the standard allows.
pub(super) fn d2pak(e: f64, b: Dim) -> Rows {
    vec![
        ("A", r(4.06, 4.83)),
        ("A1", r(0.00, 0.25)),
        ("b", b),
        ("b3", r(9.65, 10.30)),
        ("c", r(0.38, 0.74)),
        ("c2", r(1.14, 1.65)),
        ("D", r(9.65, 10.67)),
        ("D2", r(6.23, 8.00)),
        ("E", r(14.61, 15.88)),
        ("E1", r(8.38, 9.65)),
        ("E2", r(8.10, 8.70)),
        ("e", bsc(e)),
        ("L", r(1.78, 2.79)),
        ("L3", r(1.02, 1.68)),
        ("L4", max(1.78)),
    ]
}

/// Packages with a wide tab: SOT-89, DPAK, D²PAK, D³PAK, TO-277 and the LFPAK.
fn tabs() -> Vec<Outline> {
    type Tab = (
        &'static str,
        &'static str,
        &'static str,
        Names,
        usize,
        &'static [&'static str],
        Rows,
    );
    let dpak = |e: f64, b: Dim| -> Rows {
        vec![
            ("A", r(2.18, 2.39)),
            ("A1", r(0.00, 0.13)),
            ("b", b),
            ("c", r(0.46, 0.61)),
            ("c2", r(0.46, 0.89)),
            ("D", r(6.35, 6.73)),
            ("D2", r(4.95, 5.46)),
            ("E", r(9.40, 10.41)),
            ("E1", r(5.97, 6.22)),
            ("E2", r(6.00, 6.40)),
            ("e", bsc(e)),
            ("L", r(1.40, 1.78)),
            ("L3", r(0.89, 1.27)),
            ("L4", max(1.02)),
        ]
    };
    let mut d2pak_3 = d2pak(2.54, r(0.51, 0.99));
    d2pak_3.extend([("b2", r(1.14, 1.78)), ("L2", max(1.78))]);
    let all: [Tab; 10] = [
        (
            "TO-252-3",
            "JEDEC TO-252-AA",
            "DPAK, 2.29 mm pitch, middle lead cut off",
            &[
                "DPAK",
                "DPAK-3",
                "TO-252",
                "TO-252AA",
                "TO-252-AA",
                "TO-252-2",
                "SOT-428",
                "SC-63",
            ],
            3,
            &["1", "", "3", "2"],
            dpak(2.286, r(0.64, 0.89)),
        ),
        (
            "TO-252-5",
            "JEDEC TO-252-AD",
            "DPAK with five leads, 1.14 mm pitch, middle lead cut off",
            &["DPAK-5", "TO-252-AD", "TO-252-4"],
            5,
            &["1", "2", "", "4", "5", "3"],
            dpak(1.143, r(0.51, 0.71)),
        ),
        (
            "TO-263-3",
            "JEDEC TO-263-AB",
            "D2PAK, 2.54 mm pitch, middle lead cut off",
            &[
                "D2PAK",
                "D2PAK-3",
                "TO-263",
                "TO-263AB",
                "TO-263-AB",
                "TO-263-2",
                "SOT-404",
                "DDPAK",
            ],
            3,
            &["1", "", "3", "2"],
            d2pak_3,
        ),
        (
            "TO-263-5",
            "JEDEC TO-263-BA",
            "D2PAK with five leads, 1.7 mm pitch",
            &["D2PAK-5", "TO-263-BA", "SOT-426", "DDPAK-5"],
            5,
            &["1", "2", "3", "4", "5", "6"],
            d2pak(1.702, r(0.51, 0.99)),
        ),
        (
            "TO-263-7",
            "JEDEC TO-263-CA",
            "D2PAK with seven leads, 1.27 mm pitch",
            &["D2PAK-7", "TO-263-CA"],
            7,
            &["1", "2", "3", "4", "5", "6", "7", "8"],
            d2pak(1.27, r(0.51, 0.91)),
        ),
        (
            "TO-263-6",
            "Common use (typical)",
            "D2PAK with seven leads, 1.27 mm pitch, middle lead cut off",
            &["D2PAK-6", "SOT-427"],
            7,
            &["1", "2", "3", "", "5", "6", "7", "4"],
            d2pak(1.27, r(0.51, 0.91)),
        ),
        (
            "TO-268-3",
            "JEDEC TO-268-AA",
            "D3PAK, 5.45 mm pitch, middle lead cut off",
            &["D3PAK", "TO-268", "TO-268AA", "TO-268-AA"],
            3,
            &["1", "", "3", "2"],
            vec![
                ("A", r(4.90, 5.10)),
                ("A1", n(0.02, 0.10, 0.25)),
                ("b", r(1.15, 1.45)),
                ("b3", r(15.70, 16.00)),
                ("b5", r(1.90, 2.10)),
                ("c", r(0.40, 0.65)),
                ("c2", n(1.45, 1.50, 1.60)),
                ("D", r(15.85, 16.05)),
                ("D2", r(13.30, 13.60)),
                ("E", r(18.70, 19.10)),
                ("E1", r(13.80, 14.00)),
                ("E2", r(12.40, 12.70)),
                ("e", bsc(5.45)),
                ("L", r(2.40, 2.70)),
                ("L3", n(1.00, 1.10, 1.15)),
                ("L4", r(1.20, 1.40)),
            ],
        ),
        (
            "SOT-89",
            "JEDEC TO-243-AA",
            "SOT-89, 1.5 mm pitch, tab on the middle lead",
            &["SOT-89-3", "TO-243", "TO-243AA", "TO-243-AA", "SC-62"],
            3,
            &["1", "2", "3", "4"],
            vec![
                ("A", r(1.40, 1.60)),
                ("A1", bsc(0.0)),
                ("b", r(0.36, 0.53)),
                ("c", r(0.23, 0.44)),
                ("D", r(4.40, 4.60)),
                ("D2", r(1.40, 1.80)),
                ("E", r(3.75, 4.25)),
                ("E1", r(2.40, 2.60)),
                ("E2", r(2.60, 2.90)),
                ("e", bsc(1.50)),
                ("L", r(0.80, 1.20)),
                ("L3", r(0.35, 0.50)),
            ],
        ),
        (
            "TO-277A",
            "JEDEC TO-277-A",
            "SMPC, two leads and a wide tab",
            &["TO-277", "TO-277-A", "SMPC"],
            2,
            &["1", "2", "3"],
            vec![
                ("A", r(1.00, 1.20)),
                ("A1", bsc(0.0)),
                ("b", r(1.00, 1.40)),
                ("b3", r(1.85, 2.25)),
                ("b4", n(0.25, 0.65, 1.00)),
                ("c", n(0.15, 0.25, 0.40)),
                ("D", r(4.25, 4.35)),
                ("D2", r(3.75, 4.15)),
                ("D4", r(4.45, 4.75)),
                ("E", r(6.35, 6.65)),
                ("E1", r(6.05, 6.15)),
                ("E2", r(4.40, 4.80)),
                ("e", bsc(2.10)),
                ("L", n(0.90, 1.10, 1.25)),
                ("L3", n(0.15, 0.20, 0.35)),
            ],
        ),
        (
            "LFPAK-56",
            "JEDEC MO-235-AA",
            "LFPAK56 power transistor, 1.27 mm pitch",
            &[
                "LFPAK56",
                "SOT-669",
                "POWER-SO8",
                "MO-235",
                "MO-235-AA",
                "SC-100",
            ],
            4,
            &["1", "2", "3", "4", "5"],
            vec![
                ("A", n(1.01, 1.05, 1.20)),
                ("A1", r(0.00, 0.15)),
                ("b", n(0.35, 0.42, 0.50)),
                ("b3", r(3.62, 4.41)),
                ("c", r(0.19, 0.25)),
                ("c2", r(0.24, 0.30)),
                ("D", r(4.80, 5.00)),
                ("D2", bsc(3.30)),
                ("E", r(5.80, 6.20)),
                ("E1", r(3.80, 4.10)),
                ("E2", r(3.90, 4.20)),
                ("e", bsc(1.27)),
                ("L", r(0.40, 1.00)),
                ("L3", r(0.80, 1.30)),
            ],
        ),
    ];
    (all.into_iter())
        .map(|(id, standard, what, names, pins, numbers, rows)| {
            let typical: &[&str] = match id {
                "TO-263-6" => &["*"],
                "TO-268-3" => &["b3"],
                "TO-277A" => &[],
                _ if id.starts_with("TO-263") => &["D2", "E2", "b3"],
                _ => &["D2", "E2"],
            };
            tabbed(id, standard, what, pins, numbers, rows)
                .names(names)
                .typical(typical)
        })
        .collect()
}

/// A package with a wide tab, with its leads where they leave the body of that kind.
pub(super) fn tabbed(
    id: &str,
    standard: &'static str,
    what: &str,
    pins: usize,
    numbers: &[&'static str],
    rows: Rows,
) -> Outline {
    let family = Family::Tab {
        prefix: "TO".into(),
        pins,
    };
    let mut o = outline(id, standard, format!("{id}, {what}"), family, rows);
    o.numbers = numbers.to_vec();
    o.pin1_mark = false;
    // From the lead heights of the standards over the face of the tab.
    let exit = match id {
        "LFPAK-56" => Some(0.66),
        "LFPAK-88" => Some(0.58),
        "LFPAK-33" => Some(0.60),
        _ if id.starts_with("TO-252") => Some(0.54),
        _ if id.starts_with("TO-263") || id.starts_with("TO-268") => Some(0.60),
        _ => None,
    };
    o.lead_exit = exit;
    o
}
