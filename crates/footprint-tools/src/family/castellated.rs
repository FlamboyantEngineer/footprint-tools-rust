//! Chips whose terminals run through half holes in their sides, and ceramic with recesses between
//! its terminals.

use super::forms::{PARTS, Place, block, body};
use crate::package::{Body, Lead, Shape, Side};
use crate::panel::Panel;
use crate::solid::signed_area;
use crate::spec::Face;

/// Thickness of the metal of a terminal, mm.
pub(super) const METAL: f64 = 0.02;

/// Edges in a quarter of a circle.
const QUARTER: usize = 4;

/// A recess in the left or the right side of a body: a half hole when it is as deep as half its
/// width, and otherwise a slot with round corners.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bite {
    pub side: Side,
    /// Its middle, along the side.
    pub along: f64,
    /// Half its width.
    pub half: f64,
    pub deep: f64,
}

impl Bite {
    /// A half hole for the terminal at `place`.
    pub fn hole(place: Place, radius: f64) -> Self {
        Bite {
            side: place.side,
            along: place.along,
            half: radius,
            deep: radius,
        }
    }

    /// Its line, `inset` from it towards the open: how far in from the edge and along the side from
    /// its middle, from one end to the other.
    fn line(&self, inset: f64) -> Vec<[f64; 2]> {
        let (half, deep) = (self.half - inset, self.deep - inset);
        let r = half.min(deep);
        let quarter = |k: usize| {
            let a = k as f64 / QUARTER as f64 * std::f64::consts::FRAC_PI_2;
            [r * a.sin(), r * a.cos()]
        };
        let one = (0..=QUARTER).map(|k| {
            let [s, c] = quarter(k);
            [deep - r + s, c - r + half]
        });
        let first: Vec<[f64; 2]> = one.collect();
        let mut line: Vec<[f64; 2]> = first.iter().map(|p| [p[0], -p[1]]).collect();
        line.extend(first.into_iter().rev());
        if deep - r > 1e-6 {
            line.insert(0, [0.0, -half]);
            line.push([0.0, half]);
        }
        line.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6);
        line
    }
}

/// The outline of a body, `x` by `y`, with recesses in its left and right sides.
pub(super) fn outline([x, y]: [f64; 2], bites: &[Bite]) -> Vec<[f64; 2]> {
    let (hx, hy) = (x / 2.0, y / 2.0);
    let mut ring = Vec::new();
    // Up the right side and down the left one, which is the right one turned by half a turn.
    for (side, turn) in [(Side::Right, 1.0), (Side::Left, -1.0)] {
        let mut own: Vec<(f64, &Bite)> = (bites.iter())
            .filter(|b| b.side == side)
            .map(|b| (turn * b.along * side.along()[1], b))
            .collect();
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        ring.push([turn * hx, -turn * hy]);
        for (middle, b) in own {
            let line = b.line(0.0).into_iter();
            ring.extend(line.map(|[deep, v]| [turn * (hx - deep), turn * (middle + v)]));
        }
        ring.push([turn * hx, turn * hy]);
    }
    ring
}

/// The corners of a body from its first, counter-clockwise from the lower left.
const CORNERS: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

/// A quarter of a circle about a corner, on the body's side, clockwise.
fn quarter(
    [hx, hy]: [f64; 2],
    corner: usize,
    radius: f64,
) -> impl DoubleEndedIterator<Item = [f64; 2]> {
    let [sx, sy] = CORNERS[corner % 4];
    let first = (corner as f64 + 1.0) * std::f64::consts::FRAC_PI_2;
    (0..=QUARTER).map(move |k| {
        let (s, c) = (first - k as f64 / QUARTER as f64 * std::f64::consts::FRAC_PI_2).sin_cos();
        [sx * hx + radius * c, sy * hy + radius * s]
    })
}

/// The outline of a body with a round notch in every corner.
pub(super) fn notched(half: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    (0..4).flat_map(|c| quarter(half, c, radius)).collect()
}

/// The metal that lines those notches, in the order of the pins: from the top left.
pub(super) fn corners(half: [f64; 2], radius: f64) -> [Vec<[f64; 2]>; 4] {
    [3, 0, 1, 2].map(|c| {
        let mut ring: Vec<[f64; 2]> = quarter(half, c, radius - METAL).collect();
        ring.extend(quarter(half, c, radius).rev());
        ring
    })
}

/// The terminal of a chip `high` high whose edge is `edge` from its middle: metal `length` long under
/// it and on top of it, joined by the lining of its half hole.
pub(super) fn terminal(place: Place, [edge, length]: [f64; 2], radius: f64, high: f64) -> Lead {
    let bite = Bite::hole(place, radius);
    let half = place.width / 2.0;
    // From how far in and how far along the side to a place in plan.
    let (out, along) = (place.side.out(), place.side.along());
    let at = |[deep, v]: [f64; 2]| {
        let (s, w) = (edge - deep, place.along + v);
        [out[0] * s + along[0] * w, out[1] * s + along[1] * w]
    };
    let ring = |points: Vec<[f64; 2]>| {
        let mut ring: Vec<[f64; 2]> = points.into_iter().map(at).collect();
        if signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        ring
    };
    let mut plate = vec![[length, -half], [0.0, -half]];
    plate.extend(bite.line(METAL));
    plate.extend([[0.0, half], [length, half]]);
    let plate = ring(plate);
    let mut lining = bite.line(0.0);
    lining.extend(bite.line(METAL).into_iter().rev());
    let level = |z0: f64| Shape::Prism {
        ring: plate.clone(),
        z0,
        z1: z0 + METAL,
    };
    let lining = Shape::Prism {
        ring: ring(lining),
        z0: METAL,
        z1: high - METAL,
    };
    let shapes = vec![level(0.0), lining, level(high - METAL)];
    place.lead(edge - length, edge, shapes)
}

/// The terminal at an end of a chip: metal over all of the end, `edge` from its middle and `wide[1]`
/// wide, and on `length` of the top and the underside, there only `wide[0]` wide.
pub(super) fn plated_end(side: Side, [edge, length]: [f64; 2], wide: [f64; 2], high: f64) -> Lead {
    let place = Place {
        side,
        along: 0.0,
        width: wide[0],
    };
    let out = side.out()[0];
    let [flat, all] = wide.map(|w| w / 2.0);
    let slab = |from: f64, half: f64, z: [f64; 2]| {
        let (a, b) = (out * from, out * edge);
        block([a.min(b), -half, z[0]], [a.max(b), half, z[1]])
    };
    let shapes = vec![
        slab(edge - length, flat, [0.0, METAL]),
        slab(edge - METAL, all, [METAL, high - METAL]),
        slab(edge - length, flat, [high - METAL, high]),
    ];
    place.lead(edge - length, edge, shapes)
}

/// The body between two of those ends, whose terminals are `length` long.
pub(super) fn plated([l, w, high]: [f64; 3], length: f64, polarized: bool) -> Body {
    let (x, y, top) = (l / 2.0 - METAL, w / 2.0, high - METAL);
    let free = l - 2.0 * length;
    let mut b = Body {
        parts: body(block([-x, -y, METAL], [x, y, top])),
        ..Body::new([l, w], METAL, top, PARTS)
    };
    let mut from = -free / 2.0;
    if polarized {
        let band = [from + 0.05 * free, from + 0.2 * free];
        b.band = Some(band);
        from = band[1];
    }
    let middle = [f64::midpoint(from, free / 2.0), 0.0, top];
    let size = [free / 2.0 - from, w];
    b.panels = Some(vec![Panel::flat(Face::Top, middle, size)]);
    b
}
