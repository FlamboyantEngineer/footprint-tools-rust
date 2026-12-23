//! Outlines of chips that are more than a block with two end caps, or made in fewer sizes than
//! resistors: diodes, bridge rectifiers, LEDs, fuses and tantalum capacitors.

use super::{Names, Outline, bsc, outline, tol};
use crate::spec::Family;

const COMMON: &str = "Common use (typical)";

pub(super) fn all() -> Vec<Outline> {
    let mut out = diodes();
    out.extend(bridges());
    out.extend(leds());
    out.extend(leds_of_four());
    out.extend(fuses());
    out.extend(tantalum());
    out
}

/// A family of chips with terminals of their own on the sides.
fn array(prefix: &str, pins: usize) -> Family {
    Family::ChipArray {
        prefix: prefix.into(),
        pins,
    }
}

/// Rectifiers on a small board: length, width and height, length and width of the terminals, radius
/// of the half holes.
fn diodes() -> Vec<Outline> {
    type Size = (&'static str, [(f64, f64); 5], f64, Names);
    let sizes: [Size; 8] = [
        (
            "DIODE-0603",
            [(1.6, 0.1), (0.9, 0.1), (0.6, 0.1), (0.35, 0.05), (0.7, 0.1)],
            0.20,
            &["D_0603_CHIP"],
        ),
        (
            "DIODE-1206",
            [(3.4, 0.2), (1.9, 0.2), (1.01, 0.15), (0.7, 0.2), (1.6, 0.2)],
            0.40,
            &["D_1206_CHIP"],
        ),
        (
            "DIODE-1408",
            [(3.4, 0.2), (1.9, 0.2), (1.15, 0.2), (0.7, 0.2), (1.6, 0.2)],
            0.40,
            &[],
        ),
        (
            "DIODE-SOD-123",
            [(3.4, 0.2), (1.9, 0.2), (0.96, 0.15), (0.7, 0.2), (1.6, 0.2)],
            0.43,
            &[],
        ),
        (
            "DIODE-2010",
            [(4.5, 0.1), (2.2, 0.1), (1.05, 0.2), (0.95, 0.2), (1.9, 0.2)],
            0.50,
            &[],
        ),
        (
            "DIODE-SMA",
            [
                (4.5, 0.1),
                (2.2, 0.1),
                (0.96, 0.15),
                (0.95, 0.2),
                (1.9, 0.2),
            ],
            0.50,
            &[],
        ),
        (
            "DIODE-SMB",
            [(5.2, 0.1), (3.6, 0.1), (1.2, 0.15), (1.15, 0.1), (3.0, 0.1)],
            0.70,
            &[],
        ),
        (
            "DIODE-SMC",
            [(8.0, 0.1), (5.0, 0.1), (1.1, 0.15), (1.95, 0.1), (3.9, 0.1)],
            0.80,
            &[],
        ),
    ];
    (sizes.into_iter())
        .map(|(id, [l, w, a, t, b], hole, names)| {
            let size = id.trim_start_matches("DIODE-");
            outline(
                id,
                COMMON,
                format!("Chip diode of size {size}, {} x {} mm", l.0, w.0),
                array("DIOSC", 2),
                vec![
                    ("E", tol(l.0, l.1)),
                    ("D", tol(w.0, w.1)),
                    ("A", tol(a.0, a.1)),
                    ("L", tol(t.0, t.1)),
                    ("b", tol(b.0, b.1)),
                    ("R", bsc(hole)),
                ],
            )
            .names(names)
            .typical(&["*"])
        })
        .collect()
}

/// Rectifier bridges on a small board, with two terminals on each side.
fn bridges() -> Vec<Outline> {
    [
        ("BRIDGE-5.8X5.3", "DIOCAV", [5.8, 5.3, 1.01, 4.2, 1.1, 0.9]),
        (
            "BRIDGE-6.2X4.8",
            "DIOCAV",
            [6.15, 4.75, 1.07, 2.54, 1.4, 1.0],
        ),
        ("BRIDGE-3.8X3.5", "DIOCAF", [3.8, 3.5, 1.15, 2.54, 0.8, 0.7]),
    ]
    .into_iter()
    .map(|(id, prefix, [x, y, a, e, l, b])| {
        outline(
            id,
            COMMON,
            format!("Chip bridge rectifier, {x} x {y} mm, {e} mm pitch"),
            array(prefix, 4),
            vec![
                ("E", tol(x, 0.15)),
                ("D", tol(y, 0.15)),
                ("A", tol(a, 0.15)),
                ("L", tol(l, 0.15)),
                ("b", tol(b, 0.10)),
                ("e", bsc(e)),
            ],
        )
        .typical(&["*"])
    })
    .collect()
}

/// Chip LEDs with one light: length, width, height and terminal length.
fn leds() -> Vec<Outline> {
    [
        ("0201", "0603", [0.65, 0.35, 0.20, 0.15]),
        ("0402", "1005", [1.0, 0.5, 0.40, 0.25]),
        ("0603", "1608", [1.6, 0.8, 0.60, 0.30]),
        ("0805", "2012", [2.0, 1.25, 0.80, 0.40]),
        ("1206", "3216", [3.2, 1.6, 1.10, 0.50]),
    ]
    .into_iter()
    .map(|(size, metric, [l, w, high, t])| {
        let near = if l < 1.0 { 0.05 } else { 0.10 };
        outline(
            format!("LED-{size}"),
            COMMON,
            format!("Chip LED {size} ({metric} metric)"),
            Family::Chip {
                prefix: "LEDC".into(),
            },
            vec![
                ("L", tol(l, near)),
                ("W", tol(w, near)),
                ("T", tol(high, 0.5 * near + 0.02)),
                ("t", tol(t, 0.05)),
            ],
        )
        .typical(&["*"])
    })
    .collect()
}

/// Chip LEDs of two or three colors, with four terminals: length, width, height, distance between
/// the terminals of a side, their length and width.
fn leds_of_four() -> Vec<Outline> {
    [
        ("0404", [1.0, 1.0, 0.25, 0.55, 0.30, 0.35]),
        ("0603", [1.6, 0.8, 0.70, 0.50, 0.35, 0.30]),
        ("0606", [1.6, 1.6, 0.70, 0.90, 0.40, 0.60]),
        ("0805", [2.0, 1.25, 0.80, 0.75, 0.45, 0.50]),
        ("1210", [3.2, 2.7, 0.70, 1.50, 0.60, 1.00]),
    ]
    .into_iter()
    .map(|(size, [l, w, high, e, t, b])| {
        outline(
            format!("LED-{size}-4"),
            COMMON,
            format!("Chip LED {size} of several colors, four terminals, {l} x {w} mm"),
            array("LEDCAV", 4),
            vec![
                ("E", tol(l, 0.10)),
                ("D", tol(w, 0.10)),
                ("A", tol(high, 0.05)),
                ("L", tol(t, 0.05)),
                ("b", tol(b, 0.05)),
                ("e", bsc(e)),
            ],
        )
        .typical(&["*"])
    })
    .collect()
}

/// Chip fuses, by what carries the wire or the film that melts.
fn fuses() -> Vec<Outline> {
    // The colors of a black cover, of laminate and of ceramic.
    const FILM: &str = "#26262a";
    const LAMINATE: &str = "#8f5f45";
    const CERAMIC: &str = "#f0eee7";
    let blocks = [
        (
            "FUSE-0402-FILM",
            "thin film on ceramic",
            FILM,
            [1.0, 0.5, 0.35, 0.25],
        ),
        (
            "FUSE-0603-FILM",
            "thin film on ceramic",
            FILM,
            [1.6, 0.8, 0.45, 0.35],
        ),
        (
            "FUSE-1206-FILM",
            "thin film on ceramic",
            FILM,
            [3.1, 1.55, 0.6, 0.5],
        ),
        (
            "FUSE-0402-LAMINATE",
            "thin film on laminate",
            LAMINATE,
            [1.0, 0.51, 0.33, 0.3],
        ),
        (
            "FUSE-0603-LAMINATE",
            "thin film on laminate",
            LAMINATE,
            [1.6, 0.81, 0.36, 0.36],
        ),
        (
            "FUSE-0402-CERAMIC",
            "ceramic layers",
            CERAMIC,
            [1.0, 0.51, 0.51, 0.25],
        ),
        (
            "FUSE-0603-CERAMIC",
            "ceramic layers",
            CERAMIC,
            [1.6, 0.8, 0.8, 0.36],
        ),
        (
            "FUSE-1206-CERAMIC",
            "ceramic layers",
            CERAMIC,
            [3.2, 1.6, 0.97, 0.51],
        ),
        (
            "FUSE-2410-TUBE",
            "wire in a ceramic tube",
            CERAMIC,
            [6.1, 2.6, 2.6, 1.45],
        ),
        (
            "FUSE-2923",
            "wire in a ceramic block",
            CERAMIC,
            [7.3, 5.8, 4.1, 1.3],
        ),
        (
            "FUSE-3812-TUBE",
            "wire in a ceramic tube",
            CERAMIC,
            [10.1, 3.1, 3.1, 1.75],
        ),
    ];
    let mut out: Vec<Outline> = (blocks.into_iter())
        .map(|(id, what, color, [l, w, high, t])| {
            let near = if l < 1.2 { 0.05 } else { 0.15 };
            outline(
                id,
                COMMON,
                format!("Chip fuse, {what}, {l} x {w} mm"),
                Family::Chip {
                    prefix: "FUSC".into(),
                },
                vec![
                    ("L", tol(l, near)),
                    ("W", tol(w, near)),
                    ("T", tol(high, near.min(0.15 * high))),
                    ("t", tol(t, (0.2 * t).min(0.2))),
                ],
            )
            .color(color)
            .typical(&["*"])
        })
        .collect();
    out.extend(
        [
            ("FUSE-1206-LAMINATE", [3.2, 1.6, 1.08, 0.85]),
            ("FUSE-2410-LAMINATE", [6.1, 2.49, 2.16, 1.35]),
        ]
        .into_iter()
        .map(|(id, [l, w, high, t])| {
            outline(
                id,
                COMMON,
                format!("Chip fuse, wire in laminate, {l} x {w} mm"),
                array("FUSSC", 2),
                vec![
                    ("E", tol(l, 0.15)),
                    ("D", tol(w, 0.15)),
                    ("A", tol(high, 0.15)),
                    ("L", tol(t, 0.20)),
                    ("b", tol(w, 0.15)),
                    ("R", bsc(0.25 * w)),
                ],
            )
            .color(LAMINATE)
            .typical(&["*"])
        }),
    );
    out
}

/// Tantalum capacitors in the sizes of chips: length, width, height, terminal length.
fn tantalum() -> Vec<Outline> {
    [
        ("0201", "0603", [0.6, 0.3, 0.3, 0.15]),
        ("0402", "1005", [1.0, 0.5, 0.5, 0.25]),
        ("0603", "1608", [1.6, 0.85, 0.85, 0.45]),
        ("0805", "2012", [2.0, 1.35, 1.35, 0.55]),
        ("1206", "3216", [3.2, 1.6, 1.6, 0.60]),
        ("1210", "3528", [3.5, 2.8, 1.5, 0.65]),
    ]
    .into_iter()
    .map(|(size, metric, [l, w, high, t])| {
        let near = if l < 1.2 { 0.05 } else { 0.15 };
        outline(
            format!("TANTALUM-{size}"),
            COMMON,
            format!("Tantalum chip capacitor {size} ({metric} metric)"),
            Family::Chip {
                prefix: "CAPPC".into(),
            },
            vec![
                ("L", tol(l, near)),
                ("W", tol(w, near)),
                ("T", tol(high, near)),
                ("t", tol(t, (0.2 * t).min(0.1))),
            ],
        )
        .typical(&["*"])
    })
    .collect()
}
