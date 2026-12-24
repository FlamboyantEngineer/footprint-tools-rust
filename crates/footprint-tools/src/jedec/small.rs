//! More small outlines on the board: transistors with flat leads and with wide tabs, bridges and
//! optocouplers.

use super::leaded::d2pak;
use super::{Names, Outline, Rows, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::{Family, PadOverride};

/// Pin numbers by position; an empty one is a place without a lead.
type Numbers = Names;

pub(super) fn all() -> Vec<Outline> {
    let mut out = flat_leads();
    out.extend(gull_wings());
    out.extend(wide_tabs());
    out.extend(formed_dips());
    out
}

/// The rows of a body with leads on two sides: height and standoff, lead width and thickness,
/// length, span and width, pitch, foot.
fn two_sides(
    [a, a1]: [Dim; 2],
    [b, c]: [Dim; 2],
    [d, e, e1]: [Dim; 3],
    pitch: f64,
    l: Dim,
) -> Rows {
    vec![
        ("A", a),
        ("A1", a1),
        ("b", b),
        ("c", c),
        ("D", d),
        ("E", e),
        ("E1", e1),
        ("e", bsc(pitch)),
        ("L", l),
    ]
}

/// Three single leads, of which one faces the other two, on the places of six; five, and six.
const THREE: Numbers = &["1", "", "2", "", "3", ""];
const FIVE: Numbers = &["1", "2", "3", "4", "", "5"];
const SIX: Numbers = &[];

/// Transistors whose leads run straight out of the body on the board.
fn flat_leads() -> Vec<Outline> {
    let on = r(0.00, 0.05);
    let sot563 = || {
        two_sides(
            [r(0.50, 0.60), n(0.00, 0.02, 0.05)],
            [n(0.15, 0.22, 0.31), r(0.08, 0.20)],
            [tol(1.60, 0.10), tol(1.60, 0.10), tol(1.20, 0.10)],
            0.50,
            n(0.20, 0.30, 0.46),
        )
    };
    let all: [(&str, &str, Names, Numbers, Rows); 6] = [
        (
            "SOT-563",
            "JEDEC MO-293-UAAD",
            &["SOT-6L-FLAT", "SC-107C", "MO-293-UAAD"],
            SIX,
            sot563(),
        ),
        (
            "SOT-553",
            "JEDEC MO-293-UAAD-1",
            &["SC-107BB", "MO-293-UAAD-1"],
            FIVE,
            sot563(),
        ),
        ("SOT-666", "Common use", &["SOT666"], SIX, sot563()),
        ("SOT-665", "Common use", &["SOT665"], FIVE, sot563()),
        (
            "SOT-723",
            "JEITA SC-105AA",
            &["SC-105AA", "VMT3"],
            THREE,
            two_sides(
                [r(0.45, 0.55), r(0.00, 0.10)],
                [r(0.15, 0.30), r(0.08, 0.20)],
                [tol(1.20, 0.10), tol(1.20, 0.10), tol(0.80, 0.10)],
                0.40,
                r(0.20, 0.42),
            ),
        ),
        (
            "SOT-963",
            "Common use",
            &["SOT963"],
            SIX,
            two_sides(
                [r(0.34, 0.40), on],
                [r(0.10, 0.20), r(0.07, 0.17)],
                [tol(1.00, 0.05), tol(1.00, 0.05), tol(0.80, 0.05)],
                0.35,
                n(0.12, 0.15, 0.17),
            ),
        ),
    ];
    (all.into_iter())
        .map(|(id, standard, names, numbers, rows)| {
            let family = Family::SmallOutline {
                prefix: "SOTFL".into(),
                pins: 6,
            };
            let leads = 6 - numbers.iter().filter(|n| n.is_empty()).count();
            let what = format!("{id}, {leads} flat leads, {} mm pitch", rows[7].1.nominal());
            let mut o = outline(id, standard, what, family, rows).names(names);
            o.numbers = numbers.to_vec();
            o.pin1_mark = numbers != THREE;
            if id == "SOT-723" {
                o.overrides = vec![("5", wide(0.32, 0.0))];
            }
            o
        })
        .collect()
}

/// A lead of another width, that far from its place in the row.
fn wide(width: f64, by: f64) -> PadOverride {
    PadOverride {
        lead_width: Some(width),
        lead_offset: (by != 0.0).then_some(by),
        ..PadOverride::default()
    }
}

/// Id, standard, description, names, places of leads, numbers and sizes.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    Names,
    usize,
    Numbers,
    Rows,
);

/// Small transistors, relays, optocouplers and bridges with gull wings.
#[expect(clippy::too_many_lines, reason = "one table of outlines")]
fn gull_wings() -> Vec<Outline> {
    let on = r(0.00, 0.10);
    let sot223 = |b, pitch| {
        let mut rows = two_sides(
            [max(1.80), r(0.02, 0.10)],
            [b, n(0.23, 0.30, 0.35)],
            [tol(6.50, 0.20), tol(7.00, 0.30), tol(3.50, 0.20)],
            pitch,
            r(0.75, 1.10),
        );
        rows.push(("A2", tol(1.60, 0.10)));
        rows
    };
    let common = "Common use (typical)";
    let four: Numbers = &[];
    let all: [Row; 18] = [
        (
            "TSOT-23-3",
            "Common use",
            "1.6 mm body, 1.9 mm between the two",
            &["TSOT-23", "TSOT-3", "TSOP-3"],
            6,
            THREE,
            two_sides(
                [r(0.70, 0.90), on],
                [r(0.30, 0.50), r(0.08, 0.20)],
                [r(2.80, 3.00), r(2.60, 3.00), r(1.50, 1.70)],
                0.95,
                r(0.30, 0.60),
            ),
        ),
        (
            "SOT-416",
            "JEITA SC-75",
            "three leads, 1 mm between the two",
            &["SC-75", "EMT3"],
            6,
            THREE,
            two_sides(
                [r(0.60, 0.95), on],
                [n(0.15, 0.20, 0.30), r(0.10, 0.25)],
                [tol(1.60, 0.20), tol(1.60, 0.20), tol(0.80, 0.10)],
                0.50,
                r(0.15, 0.45),
            ),
        ),
        (
            "SOT-523",
            "Common use",
            "three leads, 1 mm between the two",
            &["SOT523"],
            6,
            THREE,
            two_sides(
                [r(0.60, 0.90), on],
                [r(0.15, 0.30), r(0.10, 0.20)],
                [r(1.50, 1.70), r(1.45, 1.75), r(0.75, 0.85)],
                0.50,
                r(0.10, 0.30),
            ),
        ),
        (
            "SC-82AA",
            "JEITA SC-82AA",
            "four leads with a wide pin 1, 1.3 mm pitch",
            &[],
            4,
            four,
            two_sides(
                [r(0.80, 1.10), on],
                [n(0.15, 0.20, 0.30), r(0.10, 0.26)],
                [tol(2.00, 0.20), tol(2.10, 0.30), tol(1.25, 0.10)],
                1.30,
                r(0.15, 0.45),
            ),
        ),
        (
            "SOT-223-5",
            "JEDEC TO-261-AB",
            "four leads, 1.5 mm pitch, and a wide tab",
            &["SOT-223-5L", "TO-261AB", "TO-261-AB"],
            8,
            &["1", "2", "3", "4", "", "5", "", ""],
            sot223(n(0.66, 0.76, 0.84), 1.50),
        ),
        (
            "SOT-223-6",
            common,
            "five leads, 1.27 mm pitch, and a wide tab",
            &["SOT-223-6L"],
            10,
            &["1", "2", "3", "4", "5", "", "", "6", "", ""],
            sot223(r(0.41, 0.51), 1.27),
        ),
        (
            "SOT-223-8",
            common,
            "eight leads, 1.53 mm pitch",
            &["SM8"],
            8,
            &[],
            sot223(r(0.60, 0.80), 1.53),
        ),
        (
            "SOT-89-5",
            common,
            "SOT-89 with five leads, the middle one through to a wide tab",
            &["SC-62-5"],
            6,
            &["1", "2", "3", "4", "6", "5"],
            [
                two_sides(
                    [r(1.40, 1.60), r(0.00, 0.05)],
                    [r(0.36, 0.53), r(0.35, 0.44)],
                    [tol(4.50, 0.10), tol(4.35, 0.20), tol(2.50, 0.10)],
                    1.50,
                    r(0.60, 0.90),
                ),
                vec![("D2", r(1.62, 1.83)), ("E2", r(2.60, 2.90))],
            ]
            .concat(),
        ),
        (
            "TO-269AA",
            "JEDEC TO-269-AA",
            "bridge rectifier, 2.54 mm pitch",
            &["TO-269-AA", "MBS", "MB-S", "SOIC-4-BRIDGE"],
            4,
            four,
            two_sides(
                [tol(2.65, 0.25), n(0.05, 0.15, 0.20)],
                [n(0.43, 0.56, 0.74), n(0.15, 0.23, 0.41)],
                [n(4.55, 4.85, 4.95), tol(6.65, 0.25), n(3.65, 3.95, 4.10)],
                2.54,
                tol(0.72, 0.24),
            ),
        ),
        (
            "ABS",
            common,
            "flat bridge rectifier, 4 mm pitch",
            &["MBLS", "MBF", "TSSOP-4_4.4X5MM_P4MM"],
            4,
            four,
            two_sides(
                [r(1.35, 1.55), r(0.00, 0.10)],
                [r(0.60, 0.80), r(0.15, 0.25)],
                [tol(5.00, 0.20), tol(6.40, 0.20), tol(4.40, 0.10)],
                4.00,
                r(0.40, 0.80),
            ),
        ),
        (
            "DFS",
            common,
            "bridge rectifier in a DIP body with gull wings, 5.1 mm pitch",
            &["DB-S", "SDIP-4"],
            4,
            four,
            two_sides(
                [r(3.12, 3.63), r(0.08, 0.33)],
                [r(1.02, 1.20), r(0.24, 0.33)],
                [r(8.13, 8.51), r(9.80, 10.30), r(6.20, 6.50)],
                5.10,
                r(1.02, 1.52),
            ),
        ),
        (
            "SOP-4",
            common,
            "optocoupler, 4.4 mm body, 2.54 mm pitch",
            &["MFSOP-4", "SOP-4_4.4X4.1MM_P2.54MM"],
            4,
            four,
            two_sides(
                [r(1.90, 2.30), r(0.00, 0.20)],
                [r(0.30, 0.50), r(0.15, 0.25)],
                [tol(4.10, 0.20), tol(7.00, 0.30), tol(4.40, 0.20)],
                2.54,
                r(0.40, 0.80),
            ),
        ),
        (
            "SOP-4-1.27",
            common,
            "optocoupler, 4.4 mm body, 1.27 mm pitch",
            &[
                "SSOP-4",
                "SOP-4_4.4X2.6MM_P1.27MM",
                "SSOP-4_4.4X2.6MM_P1.27MM",
            ],
            4,
            four,
            two_sides(
                [r(1.90, 2.30), r(0.00, 0.20)],
                [r(0.30, 0.50), r(0.15, 0.25)],
                [tol(2.60, 0.20), tol(7.00, 0.30), tol(4.40, 0.20)],
                1.27,
                r(0.40, 0.80),
            ),
        ),
        (
            "SOP-4-3.8",
            common,
            "solid-state relay, 3.8 mm body, 2.54 mm pitch",
            &["SOP-4_3.8X4.1MM_P2.54MM"],
            4,
            four,
            two_sides(
                [r(1.90, 2.20), r(0.02, 0.15)],
                [r(0.35, 0.45), r(0.15, 0.25)],
                [tol(4.09, 0.10), tol(6.10, 0.20), tol(3.81, 0.10)],
                2.54,
                r(0.40, 0.80),
            ),
        ),
        (
            "LSOP-4",
            common,
            "optocoupler with a long creepage path, 7.5 mm body, 2.54 mm pitch",
            &["SOP-4L", "SOP-4_7.5X4.1MM_P2.54MM"],
            4,
            four,
            two_sides(
                [r(2.00, 2.30), r(0.05, 0.25)],
                [r(0.35, 0.50), r(0.15, 0.25)],
                [tol(4.10, 0.30), tol(10.20, 0.30), tol(7.50, 0.20)],
                2.54,
                r(0.50, 1.00),
            ),
        ),
        (
            "SOT-26-SC-74",
            "JEITA SC-74",
            "six leads, 1.5 mm body, 0.95 mm pitch",
            &["SC-74", "SC-74-6", "SOT-457", "SM6"],
            6,
            SIX,
            two_sides(
                [r(0.90, 1.45), r(0.00, 0.15)],
                [r(0.20, 0.50), r(0.09, 0.26)],
                [r(2.70, 3.10), n(2.20, 2.80, 3.20), n(1.30, 1.50, 1.80)],
                0.95,
                r(0.20, 0.60),
            ),
        ),
        (
            "SOT-346",
            "JEITA SC-59A",
            "three leads, 1.6 mm body, 1.9 mm between the two",
            &["SC-59", "SC-59A", "SMT3", "TO-236-WIDE"],
            6,
            THREE,
            two_sides(
                [r(0.90, 1.45), r(0.00, 0.15)],
                [r(0.30, 0.50), r(0.10, 0.26)],
                [r(2.70, 3.10), n(2.20, 2.80, 3.00), n(1.30, 1.60, 1.75)],
                0.95,
                r(0.20, 0.60),
            ),
        ),
        (
            "SOT-23W",
            common,
            "SOT-23 with a wide body, three leads",
            &["SOT-23-3W"],
            6,
            THREE,
            two_sides(
                [r(0.95, 1.10), on],
                [r(0.30, 0.50), r(0.08, 0.20)],
                [tol(2.98, 0.10), tol(2.90, 0.20), tol(1.91, 0.10)],
                0.95,
                r(0.25, 0.55),
            ),
        ),
    ];
    (all.into_iter())
        .map(|(id, standard, what, names, pins, numbers, rows)| {
            // The leads of an SOT-89 lie flat.
            let family = if id == "SOT-89-5" {
                Family::SmallOutline {
                    prefix: "SOTFL".into(),
                    pins,
                }
            } else {
                Family::GullWingDual { pins }
            };
            let mut o = outline(id, standard, format!("{id}, {what}"), family, rows)
                .names(names)
                .typical(if standard.contains("typical") {
                    &["*"]
                } else {
                    &[]
                });
            o.numbers = numbers.to_vec();
            o.pin1_mark = numbers != THREE && !id.starts_with("SOT-223-") && id != "SOT-89-5";
            // The tab, or a lead that is wider than the others.
            o.overrides = match id {
                "SOT-223-5" => vec![("6", wide(3.0, 0.75))],
                "SOT-223-6" => vec![("8", wide(3.0, 0.0))],
                "SC-82AA" => vec![("1", wide(0.30, -0.05))],
                _ => Vec::new(),
            };
            o.lead_exit = match id {
                "SOT-416" | "SOT-523" | "SC-82AA" => Some(0.62),
                "TSOT-23-3" | "TO-269AA" | "SOT-26-SC-74" | "SOT-346" | "SOT-23W" => Some(0.5),
                _ => None,
            };
            o
        })
        .collect()
}

/// Power transistors with a wide tab.
fn wide_tabs() -> Vec<Outline> {
    type Tab = (
        &'static str,
        &'static str,
        &'static str,
        Names,
        usize,
        Numbers,
        Rows,
    );
    let common = "Common use (typical)";
    let all: [Tab; 5] = [
        (
            "TO-263-4",
            common,
            "D2PAK with four leads on five places, 1.7 mm pitch",
            &["D2PAK-4"],
            5,
            &["1", "2", "", "3", "4", "5"],
            d2pak(1.702, r(0.66, 0.91)),
        ),
        (
            "TO-263-9",
            common,
            "D2PAK with nine leads, 0.97 mm pitch",
            &["D2PAK-9", "TO-263-9L"],
            9,
            &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
            d2pak(0.97, r(0.40, 0.60)),
        ),
        (
            "TOLL",
            "JEDEC MO-299",
            "eight leads, 1.2 mm pitch, and a tab over the other side",
            &["HSOF-8", "PG-HSOF-8-1", "TO-LL", "MO-299"],
            8,
            &["1", "2", "3", "4", "5", "6", "7", "8", "9"],
            vec![
                ("A", r(2.20, 2.40)),
                ("b", r(0.70, 0.90)),
                ("c", r(0.40, 0.60)),
                ("D", r(9.70, 10.10)),
                ("D2", r(8.10, 9.70)),
                ("E", r(11.48, 11.88)),
                ("E1", r(10.28, 10.58)),
                ("E2", r(6.90, 7.90)),
                ("e", bsc(1.20)),
                ("L", r(1.40, 2.10)),
                ("L3", r(0.60, 0.80)),
            ],
        ),
        (
            "LFPAK-33",
            common,
            "four leads, 0.65 mm pitch",
            &["LFPAK33", "SOT-1210"],
            4,
            &["1", "2", "3", "4", "5"],
            vec![
                ("A", r(0.75, 0.90)),
                ("A1", r(0.00, 0.10)),
                ("b", r(0.25, 0.35)),
                ("c", r(0.10, 0.20)),
                ("D", r(3.20, 3.40)),
                ("D2", r(2.20, 2.40)),
                ("E", r(3.20, 3.40)),
                ("E1", r(2.55, 2.75)),
                ("E2", r(1.60, 1.90)),
                ("e", bsc(0.65)),
                ("L", r(0.25, 0.50)),
                ("L3", r(0.20, 0.35)),
            ],
        ),
        (
            "LFPAK-88",
            common,
            "four leads, 2 mm pitch",
            &["LFPAK88", "SOT-1235"],
            4,
            &["1", "2", "3", "4", "5"],
            vec![
                ("A", r(1.55, 1.70)),
                ("A1", r(0.00, 0.10)),
                ("b", r(0.90, 1.10)),
                ("c", r(0.45, 0.55)),
                ("D", r(7.90, 8.10)),
                ("D2", r(6.60, 7.00)),
                ("E", r(7.90, 8.10)),
                ("E1", r(6.50, 6.70)),
                ("E2", r(4.60, 5.00)),
                ("e", bsc(2.00)),
                ("L", r(0.60, 1.00)),
                ("L3", r(0.30, 0.60)),
            ],
        ),
    ];
    (all.into_iter())
        .map(|(id, standard, what, names, pins, numbers, rows)| {
            let family = Family::Tab {
                prefix: "TO".into(),
                pins,
            };
            let mut o = outline(id, standard, format!("{id}, {what}"), family, rows)
                .names(names)
                .typical(if standard == common {
                    &["*"]
                } else {
                    &["D2", "E2"]
                });
            o.numbers = numbers.to_vec();
            o.pin1_mark = false;
            o
        })
        .collect()
}

/// DIP bodies whose leads are formed to gull wings, as optocouplers and relays have.
fn formed_dips() -> Vec<Outline> {
    let all: [(usize, Dim, Names); 5] = [
        (4, tol(4.60, 0.30), &["DIP-4-SMD", "SMDIP-4_W9.53MM"]),
        (6, tol(7.30, 0.40), &["DIP-6-SMD", "SMDIP-6_W9.53MM"]),
        (8, n(9.02, 9.50, 10.16), &["DIP-8-SMD", "SMDIP-8_W9.53MM"]),
        (
            14,
            n(18.67, 19.05, 19.69),
            &["DIP-14-SMD", "SMDIP-14_W9.53MM"],
        ),
        (
            16,
            n(18.67, 19.18, 19.69),
            &["DIP-16-SMD", "SMDIP-16_W9.53MM"],
        ),
    ];
    (all.into_iter())
        .map(|(pins, d, names)| {
            let rows = two_sides(
                [r(3.40, 4.10), r(0.05, 0.38)],
                [r(0.36, 0.56), r(0.20, 0.36)],
                [d, r(9.40, 10.16), r(6.10, 6.70)],
                2.54,
                r(0.60, 1.27),
            );
            outline(
                format!("SMDIP-{pins}"),
                "Common use (typical)",
                format!("DIP-{pins} with gull wings, 6.4 mm body, 2.54 mm pitch"),
                Family::GullWingDual { pins },
                rows,
            )
            .names(names)
            .classes(&["SMDIP"])
            .typical(&["*"])
        })
        .collect()
}
