//! Outlines of standoffs and spacers that are soldered on, and of blocks with a level bore. The lands and
//! the stencils are those that go with the sizes.

use super::{Outline, bsc, outline, tol};
use crate::dim::Dim;
use crate::spec::Family;

/// What holds the screw.
#[derive(Clone, Copy)]
enum Bore {
    Thread(f64),
    Plain(Dim),
}

/// The part in the board: its diameter and its length.
type Peg = [f64; 2];

/// What goes with the diameter of a body: the outer and inner diameter of the land, the hole, the outer and
/// inner diameter of the paste, and the bars in it.
type Ring = [f64; 6];

/// The usual length of a peg, and that for a thin board.
const PEG: f64 = 1.4;
const SHORT_PEG: f64 = 0.7;

pub(super) fn all() -> Vec<Outline> {
    let mut out = upright();
    out.extend(short());
    out.extend(blind());
    out.extend(studs());
    out.extend(reverse());
    out.extend(right_angle());
    out
}

fn plain(d: f64) -> Bore {
    Bore::Plain(tol(d, 0.05))
}

/// The rows that all of them have but for the block.
fn rows(
    bore: Bore,
    [body, high]: [Dim; 2],
    peg: Option<Peg>,
    ring: Ring,
) -> Vec<(&'static str, Dim)> {
    let mut rows = vec![
        match bore {
            Bore::Thread(m) => ("M", bsc(m)),
            Bore::Plain(d) => ("P", d),
        },
        ("D", body),
        ("A", high),
    ];
    let [outer, inner, hole, paste_outer, paste_inner, bar] = ring.map(bsc);
    rows.push(("Z", outer));
    if let Some([across, long]) = peg {
        rows.extend([
            ("D1", tol(across, 0.05)),
            ("L", tol(long, 0.1)),
            ("G", inner),
            ("Dh", hole),
        ]);
    }
    rows.push(("Zp", paste_outer));
    if peg.is_some() {
        rows.push(("Gp", paste_inner));
    }
    rows.push(("g", bar));
    rows
}

/// The outline of a part that stands. `kind` is in its id, and `more` says how it differs.
fn standing(
    kind: &str,
    bore: Bore,
    size: f64,
    more: &str,
    prefix: &str,
    rows: Vec<(&'static str, Dim)>,
) -> Outline {
    let (part, name) = named(bore);
    outline(
        format!("{}-{kind}{name}-{size}", part.to_uppercase()),
        "Common use (typical)",
        format!("SMT {part}, {}, {size} mm {more}", described(bore)),
        Family::Standoff {
            prefix: prefix.into(),
        },
        rows,
    )
    .typical(&["*"])
}

/// What it is called, and the size in its id.
fn named(bore: Bore) -> (&'static str, String) {
    match bore {
        Bore::Thread(m) => ("standoff", format!("M{m}")),
        Bore::Plain(d) => ("spacer", d.nominal().to_string()),
    }
}

fn described(bore: Bore) -> String {
    match bore {
        Bore::Thread(m) => format!("M{m}"),
        Bore::Plain(d) => format!("{} mm bore", d.nominal()),
    }
}

fn upright() -> Vec<Outline> {
    /// Bores, body, peg, ring and heights.
    type Size = (Bore, f64, f64, Ring, &'static [f64]);
    const SMALL: Ring = [4.0, 2.1, 2.1, 3.8, 2.2, 0.4];
    const M2: Ring = [5.3, 3.0, 3.0, 5.12, 3.1, 0.6];
    const M2_5: Ring = [6.0, 3.7, 3.7, 5.84, 3.8, 0.65];
    const M3: Ring = [7.4, 4.4, 4.4, 7.27, 4.48, 0.8];
    const M4: Ring = [9.4, 5.4, 5.4, 9.3, 5.5, 0.8];
    let sizes: [Size; 9] = [
        (
            Bore::Thread(1.6),
            3.3,
            1.9,
            SMALL,
            &[0.5, 1.0, 1.5, 2.0, 2.5, 3.0],
        ),
        (
            Bore::Thread(2.0),
            4.35,
            2.8,
            M2,
            &[
                0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0, 7.0, 8.0,
            ],
        ),
        (
            Bore::Thread(2.5),
            5.1,
            3.5,
            M2_5,
            &[
                0.5, 1.0, 1.5, 2.0, 2.5, 2.7, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5,
                8.0, 8.5, 9.0, 9.5, 10.0,
            ],
        ),
        (
            Bore::Thread(3.0),
            6.0,
            4.2,
            M3,
            &[
                0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0,
                14.0, 15.0, 16.0,
            ],
        ),
        (
            Bore::Thread(4.0),
            8.2,
            5.2,
            M4,
            &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
        ),
        (
            plain(2.25),
            4.35,
            2.8,
            M2,
            &[1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0, 7.0, 8.0],
        ),
        (
            Bore::Plain(Dim::new(2.68, 2.7, 2.73)),
            5.1,
            3.5,
            M2_5,
            &[
                1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 5.5, 6.0, 6.5, 7.0, 8.0, 9.0, 10.0,
            ],
        ),
        (
            plain(3.3),
            6.0,
            4.2,
            M3,
            &[
                1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0,
                14.0, 15.0, 16.0,
            ],
        ),
        (
            plain(4.5),
            8.2,
            5.2,
            M4,
            &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
        ),
    ];
    let of = |(bore, body, peg, ring, heights): Size| {
        let prefix = match bore {
            Bore::Thread(_) => "STDI",
            Bore::Plain(_) => "SPC",
        };
        heights.iter().map(move |&high| {
            let size = [tol(body, 0.1), tol(high, 0.1)];
            let rows = rows(bore, size, Some([peg, PEG]), ring);
            standing("", bore, high, "high", prefix, rows)
        })
    };
    sizes.into_iter().flat_map(of).collect()
}

/// M1.6 threads with a peg that does not come out of a thin board.
fn short() -> Vec<Outline> {
    const RING: Ring = [4.0, 2.1, 2.1, 3.8, 2.2, 0.4];
    let bore = Bore::Thread(1.6);
    let of = |high: f64| {
        let size = [tol(3.3, 0.1), tol(high, 0.1)];
        let rows = rows(bore, size, Some([1.9, SHORT_PEG]), RING);
        let mut made = standing("", bore, high, "high, with a short peg", "STDI", rows);
        made.id += "-SHORT-PEG";
        made
    };
    [0.5, 1.0, 1.5, 2.0, 2.5, 3.0].map(of).into()
}

/// M1.6 threads that end in the body, which then needs no hole for the screw in the board: with a peg, with
/// a thin pin or with a flat underside.
fn blind() -> Vec<Outline> {
    const PEGGED: Ring = [4.0, 2.1, 2.1, 3.8, 2.2, 0.4];
    const PINNED: Ring = [4.0, 1.0, 1.0, 3.8, 1.2, 0.32];
    const FLAT: Ring = [4.0, 0.0, 0.0, 3.8, 0.6, 0.3];
    let bore = Bore::Thread(1.6);
    let mut out = Vec::new();
    for high in [2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0] {
        let deep = match high {
            h if h < 2.75 => 1.5,
            h if h < 3.25 => 1.8,
            _ => 2.0,
        };
        let forms: [(&str, &str, Option<Peg>, Ring); 3] = [
            ("", "high", None, FLAT),
            ("-PIN", "high, with a pin", Some([0.8, 0.5]), PINNED),
            ("-PEG", "high, with a peg", Some([1.9, PEG]), PEGGED),
        ];
        for (end, more, peg, ring) in forms {
            // The peg takes the place of the thin pin on the higher ones only.
            if end == "-PEG" && high < 3.25 {
                continue;
            }
            let mut rows = rows(bore, [tol(3.3, 0.1), tol(high, 0.1)], peg, ring);
            rows.push(("L2", tol(deep, 0.1)));
            let mut made = standing("BLIND-", bore, high, more, "STDI", rows);
            made.id += end;
            out.push(made);
        }
    }
    out
}

fn studs() -> Vec<Outline> {
    const RING: Ring = [7.4, 1.0, 1.0, 7.2, 1.2, 1.06];
    let bore = Bore::Thread(3.0);
    let of = |high: f64| {
        let size = [tol(6.0, 0.1), tol(high, 0.1)];
        let mut rows = rows(bore, size, Some([0.8, 0.5]), RING);
        rows.push(("L1", tol(6.0, 0.1)));
        standing("STUD-", bore, high, "high", "STDE", rows)
    };
    (5..=15).map(|high| of(f64::from(high))).collect()
}

/// A flange on the board, and a long barrel that goes down through it.
fn reverse() -> Vec<Outline> {
    const RING: Ring = [7.4, 4.5, 4.4, 7.27, 4.48, 0.8];
    let mut out = Vec::new();
    for (bore, prefix) in [(Bore::Thread(3.0), "STDI"), (plain(3.2), "SPC")] {
        for long in [
            2.6, 3.1, 3.6, 4.1, 4.6, 5.1, 5.6, 6.6, 7.6, 8.6, 9.6, 10.6, 11.6,
        ] {
            let size = [tol(6.0, 0.1), tol(1.0, 0.1)];
            let mut ring = RING;
            // The copper of the drawing begins a little further out than its paste.
            ring[4] = ring[4].max(ring[1] + 0.02);
            let rows = rows(bore, size, Some([4.2, long]), ring);
            out.push(standing("REVERSE-", bore, long, "below", prefix, rows));
        }
    }
    out
}

fn right_angle() -> Vec<Outline> {
    let of = |bore: Bore| {
        let (part, name) = named(bore);
        let (prefix, own) = match bore {
            Bore::Thread(m) => ("STDIRA", ("M", bsc(m))),
            Bore::Plain(d) => ("SPCRA", ("P", d)),
        };
        outline(
            format!("{}-RIGHT-ANGLE-{name}", part.to_uppercase()),
            "Common use (typical)",
            format!("SMT {part}, {}, 7 x 5 x 5 mm", described(bore)),
            Family::Standoff {
                prefix: prefix.into(),
            },
            vec![
                own,
                ("E", tol(7.0, 0.1)),
                ("D", tol(5.0, 0.1)),
                ("A", tol(5.0, 0.1)),
                ("Q", tol(3.0, 0.1)),
                ("L3", bsc(0.5)),
                ("A1", bsc(0.5)),
                ("g", bsc(0.25)),
            ],
        )
        .typical(&["*"])
    };
    let mut out: Vec<Outline> = [Bore::Thread(3.0), plain(3.3)].map(of).into();
    out.push(pinned());
    out
}

/// A block with round ends, the bore through its narrow side and two pins in the board.
fn pinned() -> Outline {
    outline(
        "SPACER-RIGHT-ANGLE-3.3-PIN",
        "Common use (typical)",
        "SMT spacer, 3.3 mm bore, 4.33 x 7 x 7 mm, with two pins",
        Family::Standoff {
            prefix: "SPCPRA".into(),
        },
        vec![
            ("P", tol(3.3, 0.05)),
            ("E", tol(4.33, 0.1)),
            ("D", tol(7.0, 0.1)),
            ("A", tol(7.0, 0.1)),
            ("Q", tol(3.5, 0.1)),
            ("L3", bsc(0.5)),
            ("A1", bsc(0.5)),
            ("D1", tol(0.84, 0.05)),
            ("L", tol(1.0, 0.1)),
            ("S", tol(5.54, 0.1)),
            ("Dh", bsc(0.97)),
            ("g", bsc(1.0)),
        ],
    )
    .typical(&["*"])
}
