//! More small-signal transistor outlines of JEDEC and JEITA: gull wings, flat leads and terminals
//! under the body.

use super::small::{FIVE, Numbers, SIX, THREE, two_sides, wide};
use super::{Names, Outline, Rows, bsc, n, outline, r, tol};
use crate::spec::Family;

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

/// The numbers of four leads whose first faces the second, a wide lead 1 at the lower left.
const FACING: Numbers = &["4", "1", "2", "3"];

pub(super) fn all() -> Vec<Outline> {
    let mut out = gull_wings();
    out.extend(flat_leads());
    out.extend(no_leads());
    out
}

#[expect(clippy::too_many_lines, reason = "one table of outlines")]
fn gull_wings() -> Vec<Outline> {
    let sc82 = |b| {
        two_sides(
            [r(0.80, 1.10), r(0.00, 0.10)],
            [b, r(0.10, 0.26)],
            [tol(2.00, 0.20), tol(2.10, 0.30), tol(1.25, 0.10)],
            1.30,
            r(0.15, 0.45),
        )
    };
    let sc95 = || {
        let mut rows = two_sides(
            [r(0.80, 1.10), r(0.00, 0.15)],
            [r(0.25, 0.50), r(0.10, 0.26)],
            [tol(2.90, 0.20), tol(2.80, 0.20), r(1.35, 1.75)],
            0.95,
            r(0.20, 0.60),
        );
        rows.push(("A2", tol(0.90, 0.10)));
        rows
    };
    let all: Vec<Row> = vec![
        (
            "TO-236-AA",
            "JEDEC TO-236-AA",
            "three leads, 1.3 mm body, higher above the board than a SOT-23",
            &["TO-236AA"],
            6,
            THREE,
            [
                two_sides(
                    [r(0.75, 1.17), r(0.05, 0.15)],
                    [r(0.30, 0.50), r(0.08, 0.20)],
                    [n(2.80, 2.90, 3.04), n(2.10, 2.37, 2.64), tol(1.30, 0.10)],
                    0.95,
                    tol(0.50, 0.10),
                ),
                vec![("A2", n(0.70, 0.85, 1.02))],
            ]
            .concat(),
        ),
        (
            "SC-59B",
            "JEITA SC-59B",
            "three leads, 1.6 mm body, higher above the board",
            &[],
            6,
            THREE,
            two_sides(
                [r(0.90, 1.60), r(0.10, 0.25)],
                [r(0.30, 0.50), r(0.10, 0.26)],
                [r(2.70, 3.10), n(2.20, 2.80, 3.00), n(1.30, 1.60, 1.75)],
                0.95,
                r(0.20, 0.60),
            ),
        ),
        (
            "SC-61A",
            "JEITA SC-61A",
            "four leads, 1.9 mm pitch, a wide pin 1 that faces pin 2",
            &["SC-61", "SC-61AA", "SC-61AB"],
            4,
            FACING,
            two_sides(
                [r(0.90, 1.55), r(0.00, 0.15)],
                [r(0.35, 0.50), r(0.10, 0.26)],
                [n(2.70, 2.90, 3.30), n(2.20, 2.80, 3.30), r(1.30, 1.75)],
                1.90,
                r(0.20, 0.60),
            ),
        ),
        (
            "SC-75A",
            "JEITA SC-75A",
            "three leads, 1 mm between the two, a wide pin 3",
            &[],
            6,
            THREE,
            two_sides(
                [r(0.60, 0.95), r(0.00, 0.10)],
                [n(0.15, 0.20, 0.30), r(0.08, 0.25)],
                [tol(1.60, 0.20), tol(1.60, 0.20), tol(0.80, 0.10)],
                0.50,
                r(0.15, 0.40),
            ),
        ),
        (
            "SC-82",
            "JEITA SC-82",
            "four equal leads, 1.3 mm pitch",
            &["SC-82-4", "SC-70-4L"],
            4,
            SIX,
            sc82(n(0.15, 0.20, 0.30)),
        ),
        (
            "SC-82AA",
            "JEITA SC-82AA",
            "four leads, 1.3 mm pitch, a wide pin 1 that faces pin 2",
            &[],
            4,
            FACING,
            sc82(n(0.15, 0.20, 0.30)),
        ),
        (
            "SC-82AB",
            "JEITA SC-82AB",
            "four wide leads, 1.3 mm pitch, a wider pin 1 that faces pin 2",
            &[],
            4,
            FACING,
            sc82(n(0.25, 0.30, 0.40)),
        ),
        (
            "SC-95",
            "JEITA SC-95",
            "six leads, 1.55 mm body, 0.95 mm pitch, 1.1 mm high",
            &[],
            6,
            SIX,
            sc95(),
        ),
        (
            "SC-96",
            "JEITA SC-96",
            "three leads, 1.55 mm body, 1.1 mm high",
            &[],
            6,
            THREE,
            sc95(),
        ),
        (
            "HSOT-23-6",
            "JEDEC MO-370-B",
            "six leads, 1.6 mm body, 0.95 mm pitch, and a pad",
            &["MO-370-B", "MO-370", "SOT-23-6-EP"],
            6,
            SIX,
            [
                two_sides(
                    [r(0.90, 1.25), r(0.00, 0.13)],
                    [r(0.30, 0.50), n(0.08, 0.13, 0.22)],
                    [tol(2.90, 0.15), tol(2.85, 0.20), tol(1.60, 0.15)],
                    0.95,
                    r(0.30, 0.56),
                ),
                vec![("D2", r(1.55, 1.75)), ("E2", r(0.70, 0.90))],
            ]
            .concat(),
        ),
    ];
    (all.into_iter())
        .map(|(id, standard, what, names, pins, numbers, rows)| {
            let family = Family::GullWingDual { pins };
            let mut o = outline(id, standard, format!("{id}, {what}"), family, rows).names(names);
            o.numbers = numbers.to_vec();
            o.pin1_mark = numbers == SIX;
            o.overrides = match id {
                "SC-61A" => vec![("2", wide(0.625, 0.10))],
                "SC-75A" => vec![("5", wide(0.30, 0.0))],
                "SC-82AA" => vec![("2", wide(0.30, 0.05))],
                "SC-82AB" => vec![("2", wide(0.40, 0.05))],
                _ => Vec::new(),
            };
            o.lead_exit = match id {
                "HSOT-23-6" => None,
                _ if id.starts_with("SC-8") || id == "SC-75A" => Some(0.62),
                "SC-95" | "SC-96" => Some(0.65),
                _ => Some(0.5),
            };
            o
        })
        .collect()
}

/// Leads that run straight out of the body on the board.
#[expect(clippy::too_many_lines, reason = "one table of outlines")]
fn flat_leads() -> Vec<Outline> {
    let on = r(0.00, 0.05);
    let half = |a, e1| {
        two_sides(
            [a, on],
            [tol(0.28, 0.05), tol(0.15, 0.05)],
            [tol(1.60, 0.10), tol(1.60, 0.10), e1],
            0.50,
            tol(0.50, 0.10),
        )
    };
    let sc105 = |heights, b, e, l| {
        let body = [tol(1.20, 0.10), e, tol(0.80, 0.10)];
        two_sides(heights, [b, r(0.08, 0.20)], body, 0.40, l)
    };
    let sc106 = |a, e, l| {
        let body = [tol(1.40, 0.10), e, tol(0.80, 0.10)];
        two_sides([a, on], [r(0.15, 0.30), r(0.10, 0.20)], body, 0.45, l)
    };
    let sc107 = |heights, pitch| {
        let body = [tol(1.60, 0.10), tol(1.60, 0.10), tol(1.20, 0.10)];
        let lead = [r(0.15, 0.30), r(0.07, 0.20)];
        two_sides(heights, lead, body, pitch, r(0.16, 0.40))
    };
    let mo293 = |a, b, body, pitch, l| {
        two_sides([a, n(0.00, 0.02, 0.05)], [b, r(0.08, 0.20)], body, pitch, l)
    };
    let tiny = || {
        mo293(
            r(0.40, 0.50),
            tol(0.15, 0.05),
            [tol(1.00, 0.05), tol(1.00, 0.05), tol(0.80, 0.05)],
            0.35,
            n(0.12, 0.15, 0.17),
        )
    };
    let flattest = || {
        mo293(
            r(0.30, 0.40),
            n(0.15, 0.23, 0.30),
            [tol(2.00, 0.10), tol(2.35, 0.10), tol(1.80, 0.10)],
            0.65,
            tol(0.40, 0.10),
        )
    };
    let all: Vec<(&str, &str, Names, usize, Numbers, Rows)> = vec![
        (
            "SOT-490",
            "JEITA SC-89",
            &["SC-89", "SOT-490F"],
            6,
            THREE,
            half(tol(0.70, 0.10), tol(0.85, 0.10)),
        ),
        (
            "SC-81",
            "JEITA SC-81",
            &[],
            6,
            THREE,
            half(tol(0.60, 0.10), tol(0.80, 0.10)),
        ),
        (
            "SOT-323F",
            "JEITA SC-85",
            &["SC-85", "SC-70F"],
            6,
            THREE,
            two_sides(
                [tol(0.90, 0.10), on],
                [tol(0.30, 0.10), n(0.08, 0.15, 0.20)],
                [tol(2.00, 0.20), tol(2.10, 0.10), tol(1.25, 0.10)],
                0.65,
                tol(0.525, 0.075),
            ),
        ),
        (
            "SC-105AB",
            "JEITA SC-105AB",
            &[],
            6,
            THREE,
            sc105(
                [r(0.26, 0.34), r(0.00, 0.02)],
                r(0.15, 0.30),
                tol(1.20, 0.10),
                r(0.20, 0.42),
            ),
        ),
        (
            "SC-105B",
            "JEITA SC-105B",
            &[],
            6,
            SIX,
            sc105(
                [r(0.45, 0.55), r(0.00, 0.03)],
                r(0.15, 0.25),
                tol(1.00, 0.10),
                r(0.10, 0.30),
            ),
        ),
        (
            "SC-106A",
            "JEITA SC-106A",
            &[],
            6,
            THREE,
            sc106(r(0.30, 0.40), tol(1.20, 0.10), r(0.10, 0.40)),
        ),
        (
            "SC-106B",
            "JEITA SC-106B",
            &[],
            6,
            THREE,
            sc106(r(0.40, 0.50), tol(1.20, 0.10), r(0.10, 0.40)),
        ),
        (
            "SC-106C",
            "JEITA SC-106C",
            &[],
            6,
            THREE,
            sc106(r(0.55, 0.65), tol(1.40, 0.10), r(0.20, 0.50)),
        ),
        (
            "SC-106D",
            "JEITA SC-106D",
            &[],
            6,
            THREE,
            sc106(r(0.55, 0.65), tol(1.20, 0.10), r(0.10, 0.40)),
        ),
        (
            "SC-107A",
            "JEITA SC-107A",
            &[],
            4,
            SIX,
            sc107([r(0.45, 0.65), r(0.00, 0.10)], 1.00),
        ),
        (
            "SC-107BA",
            "JEITA SC-107BA",
            &[],
            6,
            FIVE,
            sc107([r(0.35, 0.50), on], 0.50),
        ),
        ("MO-293-X1BBE", "JEDEC MO-293", &[], 6, SIX, tiny()),
        ("MO-293-X1BBE-1", "JEDEC MO-293", &[], 6, FIVE, tiny()),
        (
            "MO-293-UDAD",
            "JEDEC MO-293",
            &["SOT-8L-FLAT"],
            8,
            SIX,
            mo293(
                r(0.50, 0.60),
                n(0.15, 0.22, 0.31),
                [tol(2.10, 0.10), tol(1.60, 0.10), tol(1.20, 0.10)],
                0.50,
                n(0.20, 0.30, 0.46),
            ),
        ),
        ("MO-293-X2CDF", "JEDEC MO-293", &[], 6, SIX, flattest()),
        ("MO-293-X2CDF-1", "JEDEC MO-293", &[], 6, FIVE, flattest()),
    ];
    (all.into_iter())
        .map(|(id, standard, names, pins, numbers, rows)| {
            let family = Family::SmallOutline {
                prefix: "SOTFL".into(),
                pins,
            };
            let leads = pins - numbers.iter().filter(|n| n.is_empty()).count();
            let pitch = rows[7].1.nominal();
            let what = if id.starts_with("MO-") {
                format!("SOT, {leads} flat leads, {pitch} mm pitch")
            } else {
                format!("{id}, {leads} flat leads, {pitch} mm pitch")
            };
            // These give only what stands out of the body.
            let short = ["SOT-490", "SC-81", "SOT-323F"].contains(&id);
            let mut o = outline(id, standard, what, family, rows)
                .names(names)
                .typical(if short { &["L"] } else { &[] });
            o.numbers = numbers.to_vec();
            o.pin1_mark = numbers != THREE;
            o.overrides = match id {
                "SC-105AB" => vec![("5", wide(0.32, 0.0))],
                "SC-106A" | "SC-106B" | "SC-106C" => vec![("5", wide(0.275, 0.0))],
                _ => Vec::new(),
            };
            o
        })
        .collect()
}

/// Four terminals under the body.
fn no_leads() -> Vec<Outline> {
    [
        (
            "SC-102",
            "JEITA SC-102",
            0.60,
            [r(0.45, 0.60), tol(0.15, 0.05), tol(0.25, 0.05)],
            [0.65, 0.35],
        ),
        (
            "SC-103",
            "JEITA SC-103",
            0.80,
            [r(0.55, 0.65), tol(0.20, 0.05), tol(0.30, 0.05)],
            [0.60, 0.50],
        ),
    ]
    .into_iter()
    .map(|(id, standard, d, [a, b, l], [e, e1])| {
        outline(
            id,
            standard,
            format!("{id}, 1.0 x {d:.1} mm, four terminals"),
            Family::Dfn {
                prefix: "TRXDFN".into(),
                pins: 4,
            },
            vec![
                ("A", a),
                ("A1", r(0.00, 0.05)),
                ("b", b),
                ("D", bsc(d)),
                ("E", bsc(1.00)),
                ("e", bsc(e)),
                ("e1", bsc(e1)),
                ("L", l),
            ],
        )
    })
    .collect()
}
