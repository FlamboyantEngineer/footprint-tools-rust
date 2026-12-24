//! Outlines with terminals that a family does not place: a second row inside the first, corners,
//! and large terminals of a shape of their own.

use super::{Outline, bsc, inch, n, outline, r, tol};
use crate::dim::Dim;
use crate::package::Side;
use crate::spec::{CustomPad, Family, Terminal};

pub(super) fn all() -> Vec<Outline> {
    let mut out = two_rows();
    out.push(five());
    out.extend(joined());
    out.extend(ceramic());
    out
}

/// What the variations of one pitch have in common.
struct Rows {
    /// Pitch, and distance between the two rows.
    pitch: [f64; 2],
    /// Width and length of a terminal, both within 0.05 mm.
    size: [f64; 2],
}

impl Rows {
    /// The outer end of the terminals of the first row stays this far from the edge.
    const BACK: f64 = 0.10;

    /// A terminal of the second row or of a corner, `deep` from the edge to its outer end.
    fn pad(&self, number: String, edge: Side, at: f64, deep: f64, half: f64) -> CustomPad {
        let [wide, long] = self.size;
        let out = half - deep - long / 2.0;
        let (at_xy, size) = match edge {
            Side::Left => ([-out, at], [long, wide]),
            Side::Right => ([out, at], [long, wide]),
            Side::Bottom => ([at, -out], [wide, long]),
            Side::Top => ([at, out], [wide, long]),
        };
        CustomPad {
            number,
            at: at_xy,
            size,
            terminals: vec![Terminal {
                edge,
                at,
                width: tol(wide, 0.05),
                length: tol(deep + long, 0.05),
                setback: deep,
                radius: 0.0,
            }],
            ..CustomPad::default()
        }
    }

    /// The second row, `B1` on, around from the top left as the first.
    fn second(&self, side: usize, half: f64) -> Vec<CustomPad> {
        let [pitch, apart] = self.pitch;
        let along = |i: usize| (i as f64 - (side as f64 - 1.0) / 2.0) * pitch;
        let edges = [
            (Side::Left, -1.0),
            (Side::Bottom, 1.0),
            (Side::Right, 1.0),
            (Side::Top, -1.0),
        ];
        (edges.iter().enumerate())
            .flat_map(|(k, (edge, way))| {
                (0..side).map(move |i| (k * side + i + 1, *edge, way * along(i)))
            })
            .map(|(number, edge, at)| {
                self.pad(format!("B{number}"), edge, at, Self::BACK + apart, half)
            })
            .collect()
    }

    /// Square terminals in the corners of the row that is `deep` from the edge, numbered from
    /// `first`.
    fn corners(&self, first: usize, deep: f64, half: f64) -> Vec<CustomPad> {
        let square = Rows {
            size: [self.size[1]; 2],
            ..*self
        };
        let at = half - deep - self.size[1] / 2.0;
        [
            (Side::Left, at),
            (Side::Left, -at),
            (Side::Right, -at),
            (Side::Right, at),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (edge, at))| square.pad(format!("D{}", first + i), edge, at, deep, half))
        .collect()
    }
}

/// Two rows on every side by MO-247 and MO-257.
fn two_rows() -> Vec<Outline> {
    let coarse = Rows {
        pitch: [0.65, 0.65],
        size: [0.40, 0.40],
    };
    let usual = Rows {
        pitch: [0.50, 0.50],
        size: [0.30, 0.30],
    };
    let fine = Rows {
        pitch: [0.40, 0.50],
        size: [0.20, 0.25],
    };
    let sawn = Rows {
        pitch: [0.50, 0.75],
        size: [0.25, 0.30],
    };
    let sizes = ["LL", "MM", "NN", "PP", "QQ", "RR", "SS", "TT", "UU"];
    let mut out = Vec::new();
    for (rows, end, outer, less) in [
        (&coarse, 'A', [9, 10, 12, 13, 15, 16, 18, 19, 21], 2.8),
        (&usual, 'B', [12, 14, 16, 18, 20, 22, 24, 26, 28], 2.3),
        (&fine, 'C', [15, 17, 20, 22, 25, 27, 30, 32, 35], 2.2),
    ] {
        for (i, (v, first)) in sizes.iter().zip(outer).enumerate() {
            let body = 7.0 + i as f64;
            let half = body / 2.0;
            let mut extra = rows.second(first - 3, half);
            extra.extend(rows.corners(1, Rows::BACK, half));
            extra.extend(rows.corners(5, Rows::BACK + rows.pitch[1], half));
            out.push(double(
                (format!("MO-247-AV{v}{end}"), "JEDEC MO-247"),
                rows,
                first,
                body,
                (n(0.80, 0.90, 1.00), 0.13),
                tol(tenths(body - less), 0.05),
                extra,
            ));
        }
    }
    for (v, body, first) in [
        ("JJ", 5.0, 7),
        ("KK", 6.0, 9),
        ("LL", 7.0, 11),
        ("MM", 8.0, 13),
        ("NN", 9.0, 15),
        ("PP", 10.0, 17),
        ("RR", 12.0, 21),
    ] {
        let half = body / 2.0;
        let mut extra = sawn.second(first - 3, half);
        extra.extend(sawn.corners(1, Rows::BACK, half));
        out.push(double(
            (format!("MO-257-V{v}B"), "JEDEC MO-257"),
            &sawn,
            first,
            body,
            (n(0.80, 0.85, 0.90), 0.05),
            tol(tenths(body - 3.2), 0.15),
            extra,
        ));
    }
    out
}

/// A length without the noise of a subtraction.
fn tenths(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn double(
    (id, standard): (String, &'static str),
    rows: &Rows,
    side: usize,
    body: f64,
    (high, stand): (Dim, f64),
    pad: Dim,
    extra: Vec<CustomPad>,
) -> Outline {
    let [e, _] = rows.pitch;
    let [b, l] = rows.size;
    let pins = 4 * side + extra.len();
    let mut o = outline(
        id,
        standard,
        format!("QFN-{pins} with two rows, {body} x {body} mm body, {e} mm pitch"),
        Family::NoLeadQuad {
            pins_x: side,
            pins_y: side,
        },
        vec![
            ("A", high),
            ("A1", r(0.00, stand)),
            ("A3", bsc(0.15)),
            ("b", tol(b, 0.05)),
            ("D", bsc(body)),
            ("E", bsc(body)),
            ("D2", pad),
            ("E2", pad),
            ("e", bsc(e)),
            ("L", tol(Rows::BACK + l, 0.05)),
            // Its tolerance and that of the length are not both spent on the gap between the rows.
            ("L1", bsc(Rows::BACK)),
        ],
    )
    .classes(super::QFN)
    .typical(&["A3"]);
    o.letter = Some('A');
    o.extra = extra;
    o
}

/// Four corners and one in the middle by MO-340.
fn five() -> Outline {
    let mut o = outline(
        "MO-340-DA",
        "JEDEC MO-340",
        "Transistor, 1.1 x 0.85 mm, five terminals with metal on the ends",
        Family::Dfn {
            prefix: "TRXDFN".into(),
            pins: 4,
        },
        vec![
            ("A", tol(0.47, 0.03)),
            ("A1", n(0.005, 0.02, 0.04)),
            ("b", n(0.20, 0.23, 0.28)),
            ("b3", bsc(0.20)),
            ("D", bsc(1.10)),
            ("E", bsc(0.85)),
            ("e", bsc(0.60)),
            ("e1", bsc(0.75)),
            ("L", n(0.22, 0.25, 0.30)),
            ("T", r(0.10, 0.16)),
        ],
    );
    o.extra = vec![CustomPad {
        number: "5".into(),
        size: [0.30, 0.30],
        rotation: 45.0,
        lead_height: Some(0.07),
        ..CustomPad::default()
    }];
    o
}

fn terminal(edge: Side, at: f64, width: Dim, length: Dim, setback: f64) -> Terminal {
    Terminal {
        edge,
        at,
        width,
        length,
        setback,
        radius: 0.0,
    }
}

/// The pads of a package drawn with pin 1 at the bottom left, turned so that it is at the top left.
fn turned(mut pads: Vec<CustomPad>) -> Vec<CustomPad> {
    for pad in &mut pads {
        pad.at = [pad.at[1], -pad.at[0]];
        pad.size.reverse();
        for b in &mut pad.boxes {
            let [x0, y0, x1, y1] = *b;
            *b = [y0, -x1, y1, -x0];
        }
        for t in &mut pad.terminals {
            (t.edge, t.at) = match t.edge {
                Side::Left => (Side::Top, t.at),
                Side::Right => (Side::Bottom, t.at),
                Side::Bottom => (Side::Left, -t.at),
                Side::Top => (Side::Right, -t.at),
            };
        }
    }
    pads
}

/// Transistors with a joined source, a gate and a drain that is the pad, by MO-364.
fn joined() -> Vec<Outline> {
    // Pins on a side, body along X, width of the pad and of the joined terminal, its middle.
    [("A", 4, 5.0, 4.35, 2.98), ("B", 6, 8.0, 7.35, 5.52)]
        .into_iter()
        .map(|(v, side, x, wide, source)| {
            let at = |i: usize| (i as f64 - (side as f64 - 1.0) / 2.0) * 1.27;
            let b = tol(0.44, 0.10);
            let half = b.nominal() / 2.0;
            let first = at(0) - half;
            // The joined terminal: a bar with a finger to the edge for every pin.
            let middle = first + source / 2.0;
            let mut source_boxes = vec![[first, -2.75, first + source, -2.30]];
            let mut source_metal = vec![terminal(
                Side::Bottom,
                middle,
                tol(source, 0.10),
                tol(0.70, 0.10),
                0.25,
            )];
            // The pad: a plate with a finger for every pin on its side, and a tab to either end.
            let mut drain_boxes = vec![[-wide / 2.0, -1.10, wide / 2.0, 2.47]];
            let mut drain_metal = vec![
                terminal(Side::Top, 0.0, tol(wide, 0.10), tol(4.10, 0.10), 0.53),
                terminal(Side::Left, -0.80, bsc(0.30), bsc(0.60), 0.0),
                terminal(Side::Right, -0.80, bsc(0.30), bsc(0.60), 0.0),
            ];
            for i in 0..side {
                let [a, z] = [at(i) - half, at(i) + half];
                drain_boxes.push([a, 2.0, z, 3.0]);
                drain_metal.push(terminal(Side::Top, at(i), b, bsc(0.60), 0.0));
                if i + 1 < side {
                    source_boxes.push([a, -3.0, z, -2.5]);
                    source_metal.push(terminal(Side::Bottom, at(i), b, bsc(0.35), 0.0));
                }
            }
            let joined =
                |number: String, boxes: Vec<[f64; 4]>, terminals: Vec<Terminal>| CustomPad {
                    number,
                    boxes,
                    terminals,
                    ..CustomPad::default()
                };
            let last = at(side - 1);
            let mut o = outline(
                format!("MO-364-{v}"),
                "JEDEC MO-364",
                format!(
                    "DFN-{}, 6 x {x} mm body, 1.27 mm pitch, joined terminals",
                    2 * side
                ),
                Family::Custom {
                    prefix: "TRXDFN".into(),
                },
                vec![
                    ("A", tol(1.0, 0.10)),
                    ("A1", r(0.00, 0.05)),
                    ("A3", bsc(0.20)),
                    ("D", bsc(x)),
                    ("E", bsc(6.0)),
                ],
            );
            o.extra = turned(vec![
                joined("1".into(), source_boxes, source_metal),
                CustomPad {
                    number: side.to_string(),
                    at: [last, -2.65],
                    size: [0.44, 0.70],
                    terminals: vec![terminal(Side::Bottom, last, b, tol(0.70, 0.10), 0.0)],
                    ..CustomPad::default()
                },
                joined((side + 1).to_string(), drain_boxes, drain_metal),
            ]);
            o
        })
        .collect()
}

/// Ceramic bodies with three metal plates under them by TO-276.
fn ceramic() -> Vec<Outline> {
    let within = |v: f64, t: f64| Dim::new(inch(v - t), inch(v), inch(v + t));
    // All in inches: height, body along X and Y, the large plate, the small ones and their
    // distance from the middle.
    [
        (
            "AA",
            "SMD-0.5",
            0.118,
            [0.296, 0.400],
            [0.286, 0.225],
            [0.095, 0.120],
            0.075,
        ),
        (
            "AB",
            "SMD-1",
            0.136,
            [0.450, 0.625],
            [0.375, 0.415],
            [0.140, 0.157],
            0.105,
        ),
        (
            "AC",
            "SMD-2",
            0.136,
            [0.525, 0.690],
            [0.440, 0.475],
            [0.140, 0.157],
            0.120,
        ),
    ]
    .into_iter()
    .map(|(v, name, a, [x, y], large, small, e)| {
        // What the plates and the least gap of 0.030 inch leave is at both ends.
        let gap = if v == "AC" { 0.035 } else { 0.030 };
        let margin = inch((y - large[1] - small[1] - gap) / 2.0).max(0.0);
        let half = inch(y) / 2.0;
        let plate = |number: &str, edge: Side, at: f64, [wide, long]: [f64; 2]| {
            let far = half - margin - inch(long) / 2.0;
            let y = if edge == Side::Top { far } else { -far };
            CustomPad {
                number: number.into(),
                at: [inch(at), y],
                size: [inch(wide), inch(long)],
                terminals: vec![terminal(
                    edge,
                    inch(at),
                    within(wide, 0.005),
                    tol(margin + inch(long), 0.127),
                    margin,
                )],
                ..CustomPad::default()
            }
        };
        let mut o = outline(
            format!("TO-276-{v}"),
            "JEDEC TO-276",
            format!(
                "{name}, ceramic, {:.1} x {:.1} mm, three plates",
                inch(y),
                inch(x)
            ),
            Family::Custom {
                prefix: "TRXLCC".into(),
            },
            vec![
                ("A", within(a, 0.006)),
                ("A1", within(0.015, 0.005)),
                ("A3", bsc(0.55)),
                ("D", within(x, 0.005)),
                ("E", within(y, 0.005)),
            ],
        )
        .names(match v {
            "AA" => &["SMD-0.5"],
            "AB" => &["SMD-1"],
            _ => &["SMD-2"],
        })
        .typical(&["A3"])
        .color("#403B38");
        o.extra = turned(vec![
            plate("1", Side::Bottom, -e, small),
            plate("2", Side::Bottom, e, small),
            plate("3", Side::Top, 0.0, large),
        ]);
        o
    })
    .collect()
}
