//! Quad flat packs with thick bodies, and those with metal for the board to cool.

use super::{Outline, Rows, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

/// How high the body stands: `Low` and `High` are the two forms that most of these have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stand {
    Low,
    High,
}
use Stand::{High, Low};

/// Variation, leads on the left and at the bottom, body along X and Y, pitch, thickness of the body,
/// standoff.
type Size = (&'static str, [usize; 2], [f64; 2], f64, f64, Stand);

pub(super) fn all() -> Vec<Outline> {
    let mut out = metric();
    out.extend(fine());
    out.extend(metric_registered());
    out.extend(long_leads());
    out.extend(short_leads());
    out.extend(cooled());
    out.push(quad(
        "MO-212-AA",
        "JEDEC MO-212",
        "TQFP",
        [30, 20],
        [14.0, 20.0],
        0.65,
        "1 mm thick, long leads",
        vec![
            ("A", max(1.20)),
            ("A1", r(0.05, 0.15)),
            ("A2", n(0.95, 1.00, 1.05)),
            ("b", r(0.22, 0.40)),
            ("c", r(0.11, 0.23)),
            ("D", bsc(23.20)),
            ("D1", bsc(20.00)),
            ("E", bsc(17.20)),
            ("E1", bsc(14.00)),
            ("L", r(0.73, 1.03)),
        ],
    ));
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "each is a different column of the tables"
)]
fn quad(
    id: &str,
    standard: &'static str,
    kind: &'static str,
    [x, y]: [usize; 2],
    [bx, by]: [f64; 2],
    e: f64,
    more: &str,
    mut rows: Rows,
) -> Outline {
    rows.push(("e", bsc(e)));
    let pins = 2 * (x + y);
    outline(
        id,
        standard,
        format!("{kind}-{pins}, {bx} x {by} mm body, {e} mm pitch, {more}"),
        Family::GullWingQuad {
            pins_x: x,
            pins_y: y,
        },
        rows,
    )
    .classes(match kind {
        "TQFP" => &["TQFP", "QFP"],
        "HQFP" => &["HQFP", "QFP", "PQFP"],
        _ => &["PQFP", "QFP", "MQFP"],
    })
}

/// The rows that the thick bodies share, by how far their leads reach on both sides together.
struct Common {
    standard: &'static str,
    id: &'static str,
    reach: f64,
    c: Dim,
    foot: Dim,
    /// Lead width by pitch.
    lead: fn(f64) -> Dim,
    /// Total height, standoff and thickness by thickness and standoff.
    high: fn(f64, Stand) -> [Dim; 3],
}

impl Common {
    fn outline(&self, (v, pins, body, e, thick, stand): &Size) -> Outline {
        let [a, a1, a2] = (self.high)(*thick, *stand);
        let [bx, by] = *body;
        let how = match stand {
            Low => "low",
            High => "high",
        };
        quad(
            &format!("{}-{v}", self.id),
            self.standard,
            "PQFP",
            *pins,
            *body,
            *e,
            &format!("{thick} mm thick, {how} standoff"),
            vec![
                ("A", a),
                ("A1", a1),
                ("A2", a2),
                ("b", (self.lead)(*e)),
                ("c", self.c),
                ("D", bsc(by + self.reach)),
                ("D1", bsc(by)),
                ("E", bsc(bx + self.reach)),
                ("E1", bsc(bx)),
                ("L", self.foot),
            ],
        )
    }
}

/// Lead widths of the metric flat packs.
fn metric_lead(e: f64) -> Dim {
    match e {
        1.0 => r(0.34, 0.50),
        0.8 => r(0.29, 0.45),
        _ => r(0.22, 0.40),
    }
}

/// Heights of MS-022, MS-029 and MO-108: 0.05 mm of room over the body and the standoff.
fn heights(thick: f64, stand: Stand, low: Dim) -> [Dim; 3] {
    let a1 = if stand == Low { low } else { r(0.25, 0.50) };
    let a2 = tol(thick, if thick > 3.7 { 0.25 } else { 0.20 });
    let a = a1.maximum() + a2.maximum();
    [max((a * 1000.0).round() / 1000.0), a1, a2]
}

fn square(n: usize) -> [usize; 2] {
    [n / 4; 2]
}

/// MS-022, but for the sizes that are known by their size.
fn metric() -> Vec<Outline> {
    let common = Common {
        standard: "JEDEC MS-022",
        id: "MS-022",
        reach: 3.2,
        c: r(0.11, 0.23),
        foot: n(0.73, 0.88, 1.03),
        lead: metric_lead,
        high: |thick, stand| {
            let [mut a, a1, a2] = heights(thick, stand, r(0.00, 0.25));
            if thick > 3.7 {
                a = max(4.50);
            }
            [a, a1, a2]
        },
    };
    let sizes: [Size; 24] = [
        ("AA", square(36), [10.0; 2], 1.0, 2.0, Low),
        ("BA", square(52), [14.0; 2], 1.0, 2.0, Low),
        ("BB", square(64), [14.0; 2], 0.8, 2.0, Low),
        ("BD", square(52), [14.0; 2], 1.0, 2.7, Low),
        ("BE", square(64), [14.0; 2], 0.8, 2.7, Low),
        ("BF", square(80), [14.0; 2], 0.65, 2.7, Low),
        ("CA-1", square(76), [20.0; 2], 1.0, 2.7, High),
        ("CA-2", square(76), [20.0; 2], 1.0, 2.7, Low),
        ("CB-1", square(88), [20.0; 2], 0.8, 2.7, High),
        ("CB-2", square(88), [20.0; 2], 0.8, 2.7, Low),
        ("CC-1", square(112), [20.0; 2], 0.65, 2.7, High),
        ("CC-2", square(112), [20.0; 2], 0.65, 2.7, Low),
        ("DA-1", square(120), [28.0; 2], 0.8, 3.4, High),
        ("DA-2", square(120), [28.0; 2], 0.8, 3.4, Low),
        ("DB-1", square(128), [28.0; 2], 0.8, 3.4, High),
        ("DC-1", square(144), [28.0; 2], 0.65, 3.4, High),
        ("DC-2", square(144), [28.0; 2], 0.65, 3.4, Low),
        ("DD-1", square(160), [28.0; 2], 0.65, 3.4, High),
        ("EA", square(184), [32.0; 2], 0.65, 3.4, High),
        ("FA", square(232), [40.0; 2], 0.65, 3.8, High),
        ("GA-1", [19, 13], [14.0, 20.0], 1.0, 2.7, High),
        ("GA-2", [19, 13], [14.0, 20.0], 1.0, 2.7, Low),
        ("GB-1", [24, 16], [14.0, 20.0], 0.8, 2.7, High),
        ("GC-1", [30, 20], [14.0, 20.0], 0.65, 2.7, High),
    ];
    sizes.iter().map(|s| common.outline(s)).collect()
}

/// MS-029, but for the two sizes that are known by their size.
fn fine() -> Vec<Outline> {
    let common = Common {
        standard: "JEDEC MS-029",
        id: "MS-029",
        reach: 2.6,
        c: r(0.09, 0.20),
        foot: n(0.45, 0.60, 0.75),
        lead: |e| {
            if e > 0.45 {
                r(0.17, 0.27)
            } else {
                r(0.13, 0.23)
            }
        },
        high: |thick, stand| {
            let [mut a, a1, a2] = heights(thick, stand, r(0.05, 0.25));
            if thick > 3.7 {
                a = max(4.50);
            }
            [a, a1, a2]
        },
    };
    let sizes: [Size; 28] = [
        ("AA", square(64), [10.0; 2], 0.5, 2.0, Low),
        ("AB", square(80), [10.0; 2], 0.4, 2.0, Low),
        ("BA", square(80), [12.0; 2], 0.5, 2.0, Low),
        ("BB", square(80), [12.0; 2], 0.5, 2.7, Low),
        ("BC", square(100), [12.0; 2], 0.4, 2.0, Low),
        ("CA", square(100), [14.0; 2], 0.5, 2.0, Low),
        ("CB", square(100), [14.0; 2], 0.5, 2.7, Low),
        ("CC", square(120), [14.0; 2], 0.4, 2.0, Low),
        ("CD", square(120), [14.0; 2], 0.4, 2.7, Low),
        ("DA-1", square(144), [20.0; 2], 0.5, 2.0, High),
        ("DA-2", square(144), [20.0; 2], 0.5, 2.0, Low),
        ("DB-1", square(144), [20.0; 2], 0.5, 2.7, High),
        ("DB-2", square(144), [20.0; 2], 0.5, 2.7, Low),
        ("DC-1", square(176), [20.0; 2], 0.4, 2.0, High),
        ("DC-2", square(176), [20.0; 2], 0.4, 2.0, Low),
        ("DD-1", square(176), [20.0; 2], 0.4, 2.7, High),
        ("DD-2", square(176), [20.0; 2], 0.4, 2.7, Low),
        ("EA", square(176), [24.0; 2], 0.5, 3.4, High),
        ("EB", square(216), [24.0; 2], 0.4, 3.4, High),
        ("FA-2", square(208), [28.0; 2], 0.5, 3.4, Low),
        ("FB-1", square(256), [28.0; 2], 0.4, 3.4, High),
        ("FB-2", square(256), [28.0; 2], 0.4, 3.4, Low),
        ("GB", square(296), [32.0; 2], 0.4, 3.4, High),
        ("HA", square(272), [36.0; 2], 0.5, 3.8, High),
        ("HB", square(336), [36.0; 2], 0.4, 3.8, High),
        ("JA", square(304), [40.0; 2], 0.5, 3.8, High),
        ("JB", square(376), [40.0; 2], 0.4, 3.8, High),
        ("KA", [38, 26], [14.0, 20.0], 0.5, 2.7, Low),
    ];
    sizes.iter().map(|s| common.outline(s)).collect()
}

/// MO-108: what MS-022 did not take over.
fn metric_registered() -> Vec<Outline> {
    let common = Common {
        standard: "JEDEC MO-108",
        id: "MO-108",
        reach: 3.2,
        c: r(0.11, 0.23),
        foot: n(0.73, 0.88, 1.03),
        lead: metric_lead,
        high: |thick, stand| {
            if thick > 3.7 {
                [max(4.40), r(0.00, 0.35), tol(3.80, 0.25)]
            } else {
                heights(thick, stand, r(0.00, 0.25))
            }
        },
    };
    let sizes: [Size; 17] = [
        ("AA-1", square(44), [10.0; 2], 0.8, 2.0, High),
        ("AB-1", square(44), [10.0; 2], 0.8, 2.7, High),
        ("AB-2", square(44), [10.0; 2], 0.8, 2.7, Low),
        ("AC-1", square(52), [10.0; 2], 0.65, 2.0, High),
        ("AD-1", square(52), [10.0; 2], 0.65, 2.7, High),
        ("AD-2", square(52), [10.0; 2], 0.65, 2.7, Low),
        ("BA-1", square(52), [14.0; 2], 1.0, 2.0, High),
        ("BB-1", square(52), [14.0; 2], 1.0, 2.7, High),
        ("BC-1", square(64), [14.0; 2], 0.8, 2.0, High),
        ("BD-1", square(64), [14.0; 2], 0.8, 2.7, High),
        ("BE-1", square(80), [14.0; 2], 0.65, 2.0, High),
        ("BF-1", square(80), [14.0; 2], 0.65, 2.7, High),
        ("GA-1", square(88), [16.0; 2], 0.65, 2.0, High),
        ("GB-1", square(88), [16.0; 2], 0.65, 2.7, High),
        ("JA-1", square(136), [24.0; 2], 0.65, 3.3, High),
        ("EA-2", square(184), [32.0; 2], 0.65, 3.4, Low),
        ("FA-2", square(232), [40.0; 2], 0.65, 3.8, Low),
    ];
    sizes.iter().map(|s| common.outline(s)).collect()
}

/// MO-112: leads that reach 3.9 mm beyond the body, both sides together.
fn long_leads() -> Vec<Outline> {
    let common = Common {
        standard: "JEDEC MO-112",
        id: "MO-112",
        reach: 3.9,
        c: r(0.11, 0.23),
        foot: n(0.73, 0.88, 1.03),
        lead: |e| match e {
            1.0 => r(0.35, 0.50),
            0.8 => r(0.30, 0.45),
            _ => r(0.22, 0.38),
        },
        high: |thick, stand| {
            let (a2, [low, high]) = match thick {
                2.0 => (n(1.95, 2.00, 2.10), [2.35, 2.45]),
                2.8 => (tol(2.80, 0.25), [3.30, 3.40]),
                3.42 => (tol(3.42, 0.25), [3.92, 4.07]),
                _ => (tol(3.80, 0.25), [4.40, 4.50]),
            };
            // The high form has only a least standoff.
            let least = if thick > 3.7 { 0.35 } else { 0.25 };
            match stand {
                Low => [max(low), r(0.00, least), a2],
                High => [max(high), bsc(least), a2],
            }
        },
    };
    let sizes: [Size; 19] = [
        ("AA", square(44), [10.0; 2], 0.8, 2.0, Low),
        ("AB", square(44), [10.0; 2], 0.8, 2.8, Low),
        ("AC", square(52), [10.0; 2], 0.65, 2.0, Low),
        ("AD", square(52), [10.0; 2], 0.65, 2.8, Low),
        ("BA", square(52), [14.0; 2], 1.0, 2.0, Low),
        ("BB", square(52), [14.0; 2], 1.0, 2.8, Low),
        ("BC", square(64), [14.0; 2], 0.8, 2.0, Low),
        ("BD", square(64), [14.0; 2], 0.8, 2.8, Low),
        ("BE", square(80), [14.0; 2], 0.65, 2.0, Low),
        ("BF", square(80), [14.0; 2], 0.65, 2.8, Low),
        ("CA", [19, 13], [14.0, 20.0], 1.0, 2.8, Low),
        ("CB", [24, 16], [14.0, 20.0], 0.8, 2.8, Low),
        ("CC", [30, 20], [14.0, 20.0], 0.65, 2.8, Low),
        ("DA", square(120), [28.0; 2], 0.8, 3.42, Low),
        ("DB", square(128), [28.0; 2], 0.8, 3.42, Low),
        ("DC", square(144), [28.0; 2], 0.65, 3.42, Low),
        ("DD", square(160), [28.0; 2], 0.65, 3.42, Low),
        ("EA", square(184), [32.0; 2], 0.65, 3.42, Low),
        ("FA", square(232), [40.0; 2], 0.65, 3.8, Low),
    ];
    // Every size comes in both heights.
    (sizes.iter())
        .flat_map(|s| {
            [("1", High), ("2", Low)].map(|(k, stand)| {
                let mut o = common.outline(&(s.0, s.1, s.2, s.3, s.4, stand));
                o.id = format!("{}-{k}", o.id);
                o
            })
        })
        .collect()
}

/// MO-071: thin leads close to the body.
fn short_leads() -> Vec<Outline> {
    // Variation, pins, pitch, height, standoff, span, body, foot.
    type Row = (
        &'static str,
        usize,
        f64,
        [f64; 2],
        [f64; 2],
        [f64; 2],
        [f64; 2],
        [f64; 2],
    );
    const ROWS: [Row; 8] = [
        (
            "AA",
            40,
            0.508,
            [1.675, 2.286],
            [0.102, 0.203],
            [9.040, 9.238],
            [7.212, 7.313],
            [0.407, 0.711],
        ),
        (
            "AB",
            52,
            0.508,
            [2.056, 2.286],
            [0.102, 0.203],
            [10.558, 10.761],
            [8.735, 8.837],
            [0.407, 0.711],
        ),
        (
            "AC",
            68,
            0.508,
            [2.056, 2.286],
            [0.102, 0.203],
            [12.589, 12.792],
            [10.767, 10.868],
            [0.407, 0.711],
        ),
        (
            "AD",
            84,
            0.508,
            [2.056, 2.286],
            [0.102, 0.203],
            [14.619, 14.822],
            [12.773, 12.875],
            [0.407, 0.711],
        ),
        (
            "AE",
            132,
            0.508,
            [2.337, 2.489],
            [0.330, 0.431],
            [22.758, 23.063],
            [20.396, 20.498],
            [0.685, 0.989],
        ),
        (
            "AF",
            220,
            0.508,
            [2.337, 2.489],
            [0.330, 0.431],
            [32.664, 32.868],
            [30.556, 30.658],
            [0.685, 0.989],
        ),
        (
            "BA",
            180,
            0.381,
            [2.337, 2.489],
            [0.330, 0.431],
            [22.758, 23.063],
            [20.396, 20.498],
            [0.685, 0.989],
        ),
        (
            "BB",
            284,
            0.381,
            [2.337, 2.489],
            [0.330, 0.431],
            [32.664, 32.868],
            [30.556, 30.658],
            [0.685, 0.989],
        ),
    ];
    let row = |[low, high]: [f64; 2]| r(low, high);
    (ROWS.iter())
        .map(|(v, pins, e, a, a1, span, body, foot)| {
            let side = (row(*body).nominal() * 100.0).round() / 100.0;
            quad(
                &format!("MO-071-{v}"),
                "JEDEC MO-071",
                "PQFP",
                square(*pins),
                [side; 2],
                *e,
                "thin leads",
                vec![
                    ("A", row(*a)),
                    ("A1", row(*a1)),
                    ("b", r(0.204, 0.304)),
                    ("c", max(0.127)),
                    ("D", row(*span)),
                    ("D1", row(*body)),
                    ("E", row(*span)),
                    ("E1", row(*body)),
                    ("L", row(*foot)),
                ],
            )
        })
        .collect()
}

/// MO-189: small bodies of 2 mm with metal below.
fn cooled() -> Vec<Outline> {
    [
        ("AA", 32, 5.0, 0.5, r(0.17, 0.27), r(0.13, 0.23), 2.00),
        ("BA", 32, 7.0, 0.8, r(0.30, 0.45), r(0.18, 0.28), 4.00),
        ("BB", 40, 7.0, 0.65, r(0.22, 0.38), r(0.13, 0.23), 4.00),
        ("BC", 48, 7.0, 0.5, r(0.17, 0.27), r(0.13, 0.23), 4.00),
    ]
    .into_iter()
    .map(|(v, pins, body, e, b, c, pad)| {
        quad(
            &format!("MO-189-{v}"),
            "JEDEC MO-189",
            "HQFP",
            square(pins),
            [body; 2],
            e,
            "2 mm thick, metal below",
            vec![
                ("A", max(2.35)),
                ("A1", n(0.00, 0.13, 0.25)),
                ("A2", n(1.95, 2.00, 2.10)),
                ("b", b),
                ("c", c),
                ("D", bsc(body + 2.0)),
                ("D1", bsc(body)),
                ("D2", bsc(pad)),
                ("E", bsc(body + 2.0)),
                ("E1", bsc(body)),
                ("E2", bsc(pad)),
                ("L", n(0.45, 0.60, 0.75)),
            ],
        )
        // The standard gives the least size of the pad.
        .typical(&["D2", "E2"])
    })
    .collect()
}
