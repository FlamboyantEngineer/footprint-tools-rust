//! Outlines of packages whose contacts stand on a grid: balls, columns, lands and pins.

mod patterns;

use super::{BGA, Outline, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::family::bga_row_name;
use crate::spec::{Family, Form};
use patterns::{PATTERNS, Registration};

pub(super) fn all() -> Vec<Outline> {
    let mut out = usual();
    let mut add = |mut o: Outline, grid: [usize; 2]| {
        // Two grids of as many balls in one body: the later one names its own.
        if out.iter().any(|other| other.id == o.id) {
            let [cols, rows] = grid;
            o.id = format!("{}-{cols}x{rows}", o.id);
        }
        out.push(o);
    };
    for registration in PATTERNS {
        for (grid, bodies, missing) in registration.patterns {
            let one = registration.pattern(*grid);
            for body in *bodies {
                let missing = missing.split_whitespace().map(str::to_owned).collect();
                add(balls(&one, *body, missing), one.grid);
            }
        }
    }
    for p in SQUARE {
        let missing = Vec::new;
        for (m, side) in p.sizes {
            let one = p.pattern([*m, *m]);
            add(balls(&one, [*side, *side], missing()), one.grid);
        }
    }
    for p in FRAMES {
        for (m, side) in p.sizes {
            let one = p.pattern([*m, *m]);
            add(
                balls(&one, [*side, *side], vec![inside(one.grid, 2)]),
                one.grid,
            );
        }
    }
    let frame = Pattern {
        standard: "JEDEC MO-323 (height typical)",
        ..FRAMES[0].pattern([19, 21])
    };
    add(
        balls(&frame, [8.0, 9.5], vec![inside(frame.grid, 2)]),
        frame.grid,
    );
    out.extend(staggered());
    out.extend(ceramic());
    out.extend(covered());
    out.extend(columns());
    out.extend(pins());
    out
}

/// The positions within the outer `rings` of a grid.
fn inside([cols, rows]: [usize; 2], rings: usize) -> String {
    let last = bga_row_name(rows - 1 - rings);
    format!(
        "{}{}:{last}{}",
        bga_row_name(rings),
        rings + 1,
        cols - rings
    )
}

/// How high a ball of this diameter holds the body once it is soldered to it.
fn stand(b: f64) -> Dim {
    let share = if b < 0.55 { 0.7 } else { 0.8 };
    let nominal = (share * b * 100.0).round() / 100.0;
    tol(nominal, if b < 0.25 { 0.03 } else { 0.05 })
}

/// A pattern of balls.
struct Pattern {
    standard: &'static str,
    /// Columns and rows.
    grid: [usize; 2],
    /// Pitch between columns and between rows.
    pitch: [f64; 2],
    /// Diameter of a ball and its tolerance.
    ball: [f64; 2],
    /// Greatest height.
    high: f64,
}

impl Registration {
    fn pattern(&self, grid: [usize; 2]) -> Pattern {
        Pattern {
            standard: self.standard,
            grid,
            pitch: self.pitch,
            ball: self.ball,
            high: self.high,
        }
    }
}

/// A ball grid of a registration.
fn balls(p: &Pattern, [x, y]: [f64; 2], missing: Vec<String>) -> Outline {
    let [cols, rows] = p.grid;
    let [ex, ey] = p.pitch;
    let mut dims = vec![
        ("A", max(p.high)),
        ("A1", stand(p.ball[0])),
        ("b", tol(p.ball[0], p.ball[1])),
        ("D", bsc(y)),
        ("E", bsc(x)),
    ];
    let pitch = if ex.total_cmp(&ey).is_eq() {
        dims.push(("e", bsc(ex)));
        format!("{ex:?}")
    } else {
        dims.extend([("eE", bsc(ex)), ("eD", bsc(ey))]);
        format!("{}x{}", mm(ex), mm(ey))
    };
    let mut o = outline("", p.standard, "", Family::Bga { rows, cols }, dims)
        .classes(BGA)
        .typical(&["A", "A1"])
        .missing(missing);
    let count = o.pin_count();
    o.id = format!("BGA-{count}-{}x{}-{pitch}", mm(x), mm(y));
    let sizes = format!("{x} x {y} mm body, {} mm pitch", pitch.replace('x', " x "));
    o.description = if count == rows * cols {
        format!("BGA, {cols} x {rows} balls, {sizes}")
    } else {
        format!("BGA, {count} balls in {cols} x {rows}, {sizes}")
    };
    o
}

/// Square bodies with a square grid: one pitch and ball, and the balls on a side by body.
struct Series {
    standard: &'static str,
    pitch: f64,
    ball: [f64; 2],
    high: f64,
    sizes: &'static [(usize, f64)],
}

impl Series {
    fn pattern(&self, grid: [usize; 2]) -> Pattern {
        Pattern {
            standard: self.standard,
            grid,
            pitch: [self.pitch; 2],
            ball: self.ball,
            high: self.high,
        }
    }
}

/// Full grids.
const SQUARE: &[Series] = &[
    Series {
        standard: "JEDEC MO-211 (height typical)",
        pitch: 0.5,
        ball: [0.30, 0.05],
        high: 0.8,
        sizes: &[(2, 1.3), (3, 1.8), (4, 2.3), (5, 2.8), (6, 3.3)],
    },
    Series {
        standard: "JEDEC MO-298 (height typical)",
        pitch: 0.4,
        ball: [0.25, 0.05],
        high: 1.0,
        sizes: &[
            (5, 2.5),
            (6, 3.0),
            (7, 3.5),
            (8, 4.0),
            (10, 4.5),
            (11, 5.0),
            (12, 5.5),
            (13, 6.0),
            (15, 6.5),
            (16, 7.0),
            (17, 7.5),
            (18, 8.0),
            (21, 9.0),
            (23, 10.0),
        ],
    },
    Series {
        standard: "JEDEC MO-195 (height typical)",
        pitch: 0.5,
        ball: [0.30, 0.05],
        high: 1.2,
        sizes: &[
            (3, 2.0),
            (4, 2.5),
            (5, 3.0),
            (6, 3.5),
            (7, 4.0),
            (6, 4.0),
            (9, 5.0),
            (10, 6.0),
            (11, 6.0),
            (13, 7.0),
            (14, 8.0),
            (15, 8.0),
            (16, 9.0),
            (17, 9.0),
            (18, 10.0),
            (19, 10.0),
            (23, 12.0),
        ],
    },
    Series {
        standard: "JEDEC MO-275 (height typical)",
        pitch: 0.65,
        ball: [0.35, 0.05],
        high: 1.2,
        sizes: &[
            (7, 6.0),
            (8, 6.0),
            (9, 7.0),
            (10, 7.0),
            (10, 8.0),
            (12, 9.0),
            (13, 9.0),
            (14, 10.0),
            (15, 11.0),
            (16, 11.0),
            (17, 12.0),
            (18, 13.0),
            (20, 14.0),
        ],
    },
    Series {
        standard: "JEDEC MO-275 (height typical)",
        pitch: 0.8,
        ball: [0.45, 0.05],
        high: 1.7,
        sizes: &[
            (6, 6.0),
            (7, 6.0),
            (7, 7.0),
            (8, 7.0),
            (8, 8.0),
            (9, 8.0),
            (9, 9.0),
            (11, 10.0),
            (12, 10.0),
            (12, 11.0),
            (13, 11.0),
            (13, 12.0),
            (14, 13.0),
            (15, 13.0),
            (16, 14.0),
            (17, 14.0),
            (17, 15.0),
            (18, 15.0),
            (19, 16.0),
            (20, 17.0),
        ],
    },
    Series {
        standard: "JEDEC MO-308 (height typical)",
        pitch: 0.8,
        ball: [0.50, 0.05],
        high: 2.4,
        sizes: &[(23, 19.0), (25, 21.0), (28, 23.0)],
    },
    Series {
        standard: "JEDEC MO-192 (height typical)",
        pitch: 1.0,
        ball: [0.50, 0.05],
        high: 1.7,
        sizes: &[
            (6, 7.0),
            (7, 8.0),
            (8, 9.0),
            (9, 10.0),
            (10, 11.0),
            (11, 12.0),
            (13, 14.0),
            (14, 15.0),
            (15, 17.0),
            (17, 19.0),
        ],
    },
    Series {
        standard: "JEDEC MO-318 (height typical)",
        pitch: 1.0,
        ball: [0.60, 0.10],
        high: 2.6,
        sizes: &[(20, 21.0), (24, 25.0), (28, 29.0), (34, 35.0)],
    },
    Series {
        standard: "JEDEC MS-034 (height typical)",
        pitch: 1.27,
        ball: [0.75, 0.15],
        high: 2.6,
        sizes: &[
            (11, 15.0),
            (13, 17.0),
            (14, 19.0),
            (16, 21.0),
            (18, 23.0),
            (19, 25.0),
            (21, 27.0),
            (22, 29.0),
            (25, 33.0),
            (27, 35.0),
        ],
    },
    Series {
        standard: "JEDEC MS-034 (height typical)",
        pitch: 1.5,
        ball: [0.75, 0.15],
        high: 2.6,
        sizes: &[(15, 23.0), (18, 27.0), (20, 31.0)],
    },
];

/// The upper of two stacked packages: two outer rings of balls that stand around the lower one.
const FRAMES: &[Series] = &[
    Series {
        standard: "JEDEC MO-317 (height typical)",
        pitch: 0.4,
        ball: [0.25, 0.05],
        high: 0.8,
        sizes: &[
            (19, 8.0),
            (21, 9.0),
            (24, 10.0),
            (26, 11.0),
            (29, 12.0),
            (31, 13.0),
            (34, 14.0),
            (36, 15.0),
            (38, 16.0),
            (41, 17.0),
        ],
    },
    Series {
        standard: "JEDEC MO-321 (height typical)",
        pitch: 0.5,
        ball: [0.35, 0.05],
        high: 0.9,
        sizes: &[
            (15, 8.0),
            (17, 9.0),
            (19, 10.0),
            (21, 11.0),
            (23, 12.0),
            (25, 13.0),
            (27, 14.0),
            (29, 15.0),
            (31, 16.0),
            (33, 17.0),
        ],
    },
    Series {
        standard: "JEDEC MO-322 (height typical)",
        pitch: 0.65,
        ball: [0.45, 0.05],
        high: 1.0,
        sizes: &[
            (14, 10.0),
            (16, 11.0),
            (18, 12.0),
            (19, 13.0),
            (21, 14.0),
            (22, 15.0),
            (24, 16.0),
            (25, 17.0),
        ],
    },
];

/// Balls in two grids, one between the other's: 0.4 mm apart along the diagonals.
fn staggered() -> impl Iterator<Item = Outline> {
    [(25, 8.0), (29, 9.0), (33, 10.0)].into_iter().map(|(m, side): (usize, f64)| {
        let count = (m * m).div_ceil(2);
        outline(
            format!("BGA-{count}-{side}x{side}-0.4-STAGGERED"),
            "JEDEC MO-295 (height typical)",
            format!("Staggered BGA, {count} balls, {side} x {side} mm body, 0.4 mm along the diagonals"),
            Family::GridArray {
                prefix: "BGAS".into(),
                rows: m,
                cols: m,
                staggered: true,
                square: false,
            },
            vec![
                ("A", max(1.2)),
                ("A1", stand(0.25)),
                ("b", tol(0.25, 0.05)),
                ("D", bsc(side)),
                ("E", bsc(side)),
                ("e", bsc(0.2828)),
            ],
        )
        .classes(&["BGAS", "FBGA", "BGA"])
        .typical(&["A", "A1"])
    })
}

/// A grid of balls or columns that keep their shape, on a ceramic body.
struct Ceramic {
    standard: &'static str,
    grid: [usize; 2],
    body: [f64; 2],
    pitch: f64,
}

const fn of(standard: &'static str, grid: [usize; 2], body: [f64; 2], pitch: f64) -> Ceramic {
    Ceramic {
        standard,
        grid,
        body,
        pitch,
    }
}

impl Ceramic {
    fn name(&self, kind: &str) -> (String, String) {
        let ([cols, rows], [x, y], e) = (self.grid, self.body, self.pitch);
        let id = format!("{kind}-{}-{}x{}-{e:?}", cols * rows, mm(x), mm(y));
        (id, format!("{x} x {y} mm body, {e} mm pitch"))
    }
}

/// Ceramic packages on balls that do not melt.
fn ceramic() -> impl Iterator<Item = Outline> {
    const SQUARE: &str = "JEDEC MO-156 (height typical)";
    const LONG: &str = "JEDEC MO-157 (height typical)";
    [
        of(SQUARE, [16, 16], [21.0, 21.0], 1.27),
        of(SQUARE, [19, 19], [25.0, 25.0], 1.27),
        of(SQUARE, [25, 25], [32.5, 32.5], 1.27),
        of(LONG, [16, 19], [21.0, 25.0], 1.27),
        of(LONG, [19, 25], [25.0, 32.5], 1.27),
    ]
    .into_iter()
    .map(|c| {
        let ([cols, rows], [x, y]) = (c.grid, c.body);
        let (id, sizes) = c.name("CBGA");
        outline(
            id,
            c.standard,
            format!("Ceramic BGA, {cols} x {rows} balls, {sizes}"),
            Family::Bga { rows, cols },
            vec![
                ("A", n(2.70, 3.00, 3.30)),
                ("A1", n(0.80, 0.90, 1.00)),
                ("b", n(0.82, 0.89, 0.93)),
                ("D", bsc(y)),
                ("E", bsc(x)),
                ("e", bsc(c.pitch)),
            ],
        )
        .form(Form::Ceramic)
        .classes(&["CBGA", "BGA"])
        .typical(&["A"])
    })
}

/// Flip chips on a laminate under a metal cover: full grids of the usual bodies.
fn covered() -> impl Iterator<Item = Outline> {
    let fine = [
        (28, 23.0, n(2.37, 2.47, 2.57), 0.67, 0.58, 17.8),
        (29, 24.0, n(2.40, 2.60, 2.80), 0.78, 0.58, 18.0),
        (38, 31.0, n(3.02, 3.18, 3.34), 0.84, 1.10, 22.0),
    ];
    let raised = fine
        .into_iter()
        .map(|(m, side, high, laminate, brim, top)| {
            let mut o = flip_chip(m, side, 0.8, high, Form::RaisedCover);
            let own = [("c", laminate), ("c2", brim), ("E3", top), ("D3", top)];
            o.rows.extend(own.map(|(symbol, v)| (symbol, bsc(v))));
            o.typical(&["A", "A1", "b", "c", "c2", "E3", "D3"])
        });
    let flat = [(26, 27.0), (34, 35.0), (44, 45.0)];
    let flat = flat.into_iter().map(|(m, side)| {
        let mut o = flip_chip(m, side, 1.0, n(3.00, 3.25, 3.50), Form::FlatCover);
        o.rows.push(("c", bsc(1.10)));
        o.typical(&["A", "A1", "b", "c"])
    });
    raised.chain(flat)
}

fn flip_chip(m: usize, side: f64, e: f64, high: Dim, form: Form) -> Outline {
    let (b, a1) = if e < 0.9 {
        (n(0.45, 0.50, 0.55), n(0.30, 0.40, 0.50))
    } else {
        (n(0.50, 0.60, 0.70), n(0.40, 0.50, 0.60))
    };
    let look = if form == Form::FlatCover {
        "flat"
    } else {
        "raised"
    };
    outline(
        format!("FCBGA-{}-{side}x{side}-{e:?}", m * m),
        "Common use (typical)",
        format!(
            "BGA with a {look} metal cover, {m} x {m} balls, {side} x {side} mm body, {e} mm pitch"
        ),
        Family::Bga { rows: m, cols: m },
        vec![
            ("A", high),
            ("A1", a1),
            ("b", b),
            ("D", bsc(side)),
            ("E", bsc(side)),
            ("e", bsc(e)),
        ],
    )
    .form(form)
    .classes(&["FCBGA"])
}

/// Ceramic packages on columns of solder.
fn columns() -> impl Iterator<Item = Outline> {
    const SQUARE: &str = "JEDEC MO-158 (height typical)";
    const LONG: &str = "JEDEC MO-159 (height typical)";
    [
        of(SQUARE, [19, 19], [25.0, 25.0], 1.27),
        of(SQUARE, [21, 21], [27.0, 27.0], 1.27),
        of(SQUARE, [25, 25], [32.5, 32.5], 1.27),
        of(SQUARE, [26, 26], [27.0, 27.0], 1.0),
        of(SQUARE, [34, 34], [35.0, 35.0], 1.0),
        of(LONG, [19, 25], [25.0, 32.5], 1.27),
        of(LONG, [25, 33], [32.5, 42.5], 1.27),
        of(LONG, [24, 31], [25.0, 32.5], 1.0),
    ]
    .into_iter()
    .map(|c| {
        let ([cols, rows], [x, y]) = (c.grid, c.body);
        let (id, sizes) = c.name("CGA");
        let b = if c.pitch > 1.1 { 0.55 } else { 0.51 };
        outline(
            id,
            c.standard,
            format!("Ceramic column grid array, {cols} x {rows} columns, {sizes}"),
            Family::GridArray {
                prefix: "CGA".into(),
                rows,
                cols,
                staggered: false,
                square: false,
            },
            vec![
                ("A", n(4.50, 4.90, 5.30)),
                ("A1", n(2.00, 2.20, 2.40)),
                ("b", tol(b, 0.10)),
                ("D", bsc(y)),
                ("E", bsc(x)),
                ("e", bsc(c.pitch)),
            ],
        )
        .classes(&["CGA", "CCGA"])
        .typical(&["A"])
    })
}

/// Inches in millimetres.
fn inches(from: f64, to: f64) -> Dim {
    let mm = |v: f64| (v * 25.4 * 1000.0).round() / 1000.0;
    r(mm(from), mm(to))
}

/// Ceramic pin grid arrays on standoffs, 2.54 mm between pins, which stand in rings around the
/// cavity.
fn pins() -> impl Iterator<Item = Outline> {
    let names = [
        "AA", "AB", "AC", "AD", "AE", "AF", "AG", "AH", "AJ", "AK", "AL", "AM",
    ];
    names.into_iter().zip(10..).map(|(v, m): (&str, usize)| {
        let rings = match m {
            ..13 => 3,
            13..16 => 4,
            _ => 5,
        };
        let side = m as f64 / 10.0 + 0.060;
        let mut o = outline(
            format!("MS-017-{v}"),
            "JEDEC MS-017",
            "",
            Family::GridArray {
                prefix: "PGA".into(),
                rows: m,
                cols: m,
                staggered: false,
                square: false,
            },
            vec![
                // The standard has the height from the body's bottom.
                ("A", inches(0.100 + 0.045, 0.145 + 0.075)),
                ("A1", inches(0.045, 0.075)),
                ("b", inches(0.0165, 0.0215)),
                ("D", inches(side - 0.020, side + 0.020)),
                ("E", inches(side - 0.020, side + 0.020)),
                ("L", inches(0.090, 0.150)),
                ("e", bsc(2.54)),
            ],
        )
        .form(Form::Ceramic)
        .classes(&["PGA", "CPGA"])
        .missing(vec![inside([m, m], rings)]);
        o.description = format!(
            "PGA-{}, {m} x {m} grid, 2.54 mm pitch, ceramic",
            o.pin_count()
        );
        o
    })
}

/// A length as an id has it: whole numbers without decimals.
fn mm(v: f64) -> String {
    format!("{v}")
}

/// The usual ball of a pitch, and how high it holds the body.
struct Ball {
    e: f64,
    b: Dim,
    a1: Dim,
}

/// Common full grids. The body and the grid are those of a variation; `A`, `A1` and `b` are usual
/// values.
fn usual() -> Vec<Outline> {
    let of = |e, b, a1| Ball { e, b, a1 };
    let b127 = of(1.27, n(0.60, 0.75, 0.90), n(0.50, 0.60, 0.70));
    let b100 = of(1.0, n(0.50, 0.60, 0.70), n(0.40, 0.50, 0.60));
    let small100 = of(1.0, n(0.45, 0.50, 0.55), n(0.30, 0.40, 0.50));
    let b080 = of(0.8, n(0.40, 0.45, 0.50), n(0.27, 0.32, 0.37));
    let b075 = of(0.75, n(0.40, 0.45, 0.50), n(0.25, 0.30, 0.35));
    let b065 = of(0.65, n(0.27, 0.32, 0.37), n(0.16, 0.21, 0.26));
    let small065 = of(0.65, n(0.25, 0.30, 0.35), n(0.16, 0.21, 0.26));
    let b050 = of(0.5, n(0.25, 0.30, 0.35), n(0.15, 0.20, 0.25));
    let b040 = of(0.4, n(0.20, 0.25, 0.30), n(0.13, 0.18, 0.23));
    [
        (
            16,
            16,
            17.0,
            17.0,
            &small100,
            1.70,
            "JEDEC MO-192 (typical)",
        ),
        (11, 11, 8.0, 8.0, &small065, 1.20, "JEDEC MO-275 (typical)"),
        (8, 8, 5.0, 5.0, &b050, 1.00, "JEDEC MO-225 (typical)"),
        (7, 17, 14.0, 22.0, &b127, 2.40, "JEDEC MS-028 (typical)"),
        (6, 8, 6.0, 8.0, &b075, 1.20, "JEDEC MO-207 (typical)"),
        (7, 7, 5.0, 5.0, &b065, 1.00, "Common use (typical)"),
        (10, 10, 9.0, 9.0, &b080, 1.20, "JEDEC MO-275 (typical)"),
        (12, 12, 7.0, 7.0, &b050, 1.00, "JEDEC MO-195 (typical)"),
        (12, 12, 13.0, 13.0, &b100, 1.40, "JEDEC MO-192 (typical)"),
        (14, 14, 12.0, 12.0, &b080, 1.20, "JEDEC MO-275 (typical)"),
        (18, 18, 19.0, 19.0, &b100, 2.20, "JEDEC MO-318 (typical)"),
        (22, 22, 23.0, 23.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (26, 26, 27.0, 27.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (30, 30, 31.0, 31.0, &b100, 2.60, "JEDEC MO-318 (typical)"),
        (20, 20, 27.0, 27.0, &b127, 2.60, "JEDEC MS-034 (typical)"),
        (6, 6, 2.6, 2.6, &b040, 0.60, "Common use (typical)"),
    ]
    .into_iter()
    .map(|(cols, rows, bx, by, ball, a, standard)| {
        let Ball { e, b, a1 } = *ball;
        outline(
            format!("BGA-{}-{}x{}-{e:?}", rows * cols, mm(bx), mm(by)),
            standard,
            format!("BGA, {cols} x {rows} balls, {bx} x {by} mm body, {e} mm pitch"),
            Family::Bga { rows, cols },
            vec![
                ("A", max(a)),
                ("A1", a1),
                ("b", b),
                ("D", bsc(by)),
                ("E", bsc(bx)),
                ("e", bsc(e)),
            ],
        )
        .classes(BGA)
        .typical(&["A", "A1", "b"])
    })
    .collect()
}
