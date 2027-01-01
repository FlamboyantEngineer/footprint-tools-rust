//! Plan-view polygons: unions of boxes, growing and corner rounding, for free-form pads and
//! terminals.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;

use crate::area::Area;

/// A closed ring of points.
pub type Ring = Vec<[f64; 2]>;

/// Segments of a quarter circle in rounded corners.
const QUARTER: usize = 4;

/// The box between two corners given in any order, counter-clockwise.
pub fn rect(b: [f64; 4]) -> Ring {
    Area::between([b[0], b[1]], [b[2], b[3]]).ring()
}

/// The corners of a polygon with `n` sides in a circle, counter-clockwise, the first one along X.
pub(crate) fn circle(center: [f64; 2], radius: f64, n: usize) -> Ring {
    let at = |i| {
        let turn = std::f64::consts::TAU * i as f64 / n as f64;
        [
            center[0] + radius * turn.cos(),
            center[1] + radius * turn.sin(),
        ]
    };
    (0..n).map(at).collect()
}

/// A ring with its coordinates multiplied by `signs`, 1 or -1 each, that runs the way it did.
pub(crate) fn mirrored(mut ring: Ring, signs: [f64; 2]) -> Ring {
    for p in &mut ring {
        *p = [p[0] * signs[0], p[1] * signs[1]];
    }
    // One reflection turns the ring around.
    if signs[0] * signs[1] < 0.0 {
        ring.reverse();
    }
    ring
}

/// The union of counter-clockwise rings: outlines counter-clockwise, holes clockwise.
pub fn union(rings: &[Ring]) -> Vec<Vec<Ring>> {
    // The overlay works on an integer grid: put the result back on a nanometre one, so
    // corners that were equal stay equal.
    let snap = |v: f64| (v * 1e6).round() / 1e6;
    rings
        .to_vec()
        .simplify_shape(FillRule::NonZero)
        .into_iter()
        .map(|shape| {
            shape
                .into_iter()
                .map(|ring| {
                    let ring: Ring = ring.into_iter().map(|p| p.map(snap)).collect();
                    drop_straight(&ring)
                })
                .collect()
        })
        .collect()
}

/// What two counter-clockwise rings have in common, as the outline of each piece.
pub(crate) fn common(a: &Ring, b: &Ring) -> Vec<Ring> {
    let whole =
        vec![a.clone()].overlay(&vec![b.clone()], OverlayRule::Intersect, FillRule::NonZero);
    (whole.into_iter())
        .filter_map(|shape| shape.into_iter().next())
        .collect()
}

/// What is left of a counter-clockwise ring without the area of another: each piece as its outline, with
/// the hole after it where it goes around the other.
pub(crate) fn without(a: &Ring, b: &Ring) -> Vec<Vec<Ring>> {
    vec![a.clone()].overlay(&vec![b.clone()], OverlayRule::Difference, FillRule::NonZero)
}

/// Whether a counter-clockwise ring has no corner that turns inward.
pub(crate) fn is_convex(ring: &[[f64; 2]]) -> bool {
    let next = |i: usize| ring[(i + 1) % ring.len()];
    (0..ring.len()).all(|i| {
        let (a, b, c) = (ring[i], next(i), next(i + 1));
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) > -1e-9
    })
}

/// Removes corners that lie on the line between their neighbours.
fn drop_straight(ring: &[[f64; 2]]) -> Ring {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            cross.abs() > 1e-9
        })
        .map(|i| ring[i])
        .collect()
}

/// Moves every edge of a counter-clockwise ring outward by `d` (inward when negative),
/// keeping corners sharp.
pub fn grow(ring: &[[f64; 2]], d: f64) -> Ring {
    if d == 0.0 {
        return ring.to_vec();
    }
    let n = ring.len();
    let line = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        let out = [dy / l, -dx / l];
        ([a[0] + out[0] * d, a[1] + out[1] * d], [dx, dy])
    };
    (0..n)
        .map(|i| {
            let (p, r) = line((i + n - 1) % n);
            let (q, s) = line(i);
            let den = r[0] * s[1] - r[1] * s[0];
            if den.abs() < 1e-12 {
                return q;
            }
            let t = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / den;
            [p[0] + r[0] * t, p[1] + r[1] * t]
        })
        .collect()
}

/// Rounds every corner, inner corners too, to its radius in `radii` or as much as half its
/// shorter edge allows.
pub fn round(ring: &[[f64; 2]], radii: &[f64]) -> Ring {
    round_in(ring, radii, QUARTER)
}

/// The same with `quarter` edges in a quarter of a circle.
pub(crate) fn round_in(ring: &[[f64; 2]], radii: &[f64], quarter: usize) -> Ring {
    let n = ring.len();
    let mut out = Vec::with_capacity(n * (quarter + 1));
    for i in 0..n {
        corner_in(
            &mut out,
            ring[(i + n - 1) % n],
            ring[i],
            ring[(i + 1) % n],
            radii[i],
            quarter,
        );
    }
    out
}

/// A circular arc in an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    /// Centre.
    pub center: [f64; 2],
    /// Radius.
    pub radius: f64,
    /// Bends inwards, in a counter-clockwise outline.
    pub concave: bool,
}

/// The arcs a counter-clockwise outline approximates: runs of two or more edges of one length
/// that turn by one angle, at most that of a 12-sided circle.
pub fn arcs(ring: &[[f64; 2]]) -> Vec<Arc> {
    let n = ring.len();
    let edge = |i: usize| {
        let (a, b) = (ring[i % n], ring[(i + 1) % n]);
        [b[0] - a[0], b[1] - a[1]]
    };
    let length = |i: usize| edge(i)[0].hypot(edge(i)[1]);
    // The turn from edge `i` to the next, where they can belong to one arc.
    let turn = |i: usize| {
        let (a, b) = (edge(i), edge(i + 1));
        let t = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
        let same = (length(i) - length(i + 1)).abs() < 1e-6;
        (same && t.abs() > 1e-3 && t.abs() < std::f64::consts::TAU / 12.0 + 1e-3).then_some(t)
    };
    let turns: Vec<Option<f64>> = (0..n).map(turn).collect();
    (0..n)
        .filter_map(|i| {
            let t = turns[i]?;
            // Once per run: where it starts, or anywhere on a full circle.
            let runs_on = |a: Option<f64>| a.is_some_and(|a| (a - t).abs() < 1e-4);
            let full = i == 0 && turns.iter().all(|a| runs_on(*a));
            if runs_on(turns[(i + n - 1) % n]) && !full {
                return None;
            }
            let half = t / 2.0;
            let (a, d) = (ring[i], edge(i));
            // From the middle of the chord to the centre, to its left for a left turn.
            let k = 0.5 / half.tan();
            Some(Arc {
                center: [a[0] + d[0] / 2.0 - d[1] * k, a[1] + d[1] / 2.0 + d[0] * k],
                radius: length(i) / 2.0 / half.sin().abs(),
                concave: t < 0.0,
            })
        })
        .collect()
}

/// Appends the corner `b` between `a` and `c`, rounded to `radius`.
pub fn corner(out: &mut Ring, a: [f64; 2], b: [f64; 2], c: [f64; 2], radius: f64) {
    corner_in(out, a, b, c, radius, QUARTER);
}

fn corner_in(out: &mut Ring, a: [f64; 2], b: [f64; 2], c: [f64; 2], radius: f64, edges: usize) {
    let unit = |p: [f64; 2]| {
        let (dx, dy) = (p[0] - b[0], p[1] - b[1]);
        let l = dx.hypot(dy);
        ([dx / l, dy / l], l)
    };
    let ((u, lu), (v, lv)) = (unit(a), unit(c));
    let half = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0).acos() / 2.0;
    // Distance from the corner to the tangent points, and the radius that gives.
    let cut = (radius / half.tan()).min(lu / 2.0).min(lv / 2.0);
    let r = cut * half.tan();
    if r < 1e-9 {
        out.push(b);
        return;
    }
    let mid = [u[0] + v[0], u[1] + v[1]];
    let ml = mid[0].hypot(mid[1]);
    let k = r / half.sin() / ml;
    let center = [b[0] + mid[0] * k, b[1] + mid[1] * k];
    let start = [b[0] + u[0] * cut, b[1] + u[1] * cut];
    let end = [b[0] + v[0] * cut, b[1] + v[1] * cut];
    let a0 = (start[1] - center[1]).atan2(start[0] - center[0]);
    let mut turn = (end[1] - center[1]).atan2(end[0] - center[0]) - a0;
    if turn > std::f64::consts::PI {
        turn -= std::f64::consts::TAU;
    } else if turn < -std::f64::consts::PI {
        turn += std::f64::consts::TAU;
    }
    out.push(start);
    for s in 1..edges {
        let t = a0 + turn * s as f64 / edges as f64;
        out.push([center[0] + r * t.cos(), center[1] + r * t.sin()]);
    }
    out.push(end);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::signed_area;

    #[test]
    fn a_circle_starts_along_x_and_is_counter_clockwise() {
        let ring = circle([1.0, 2.0], 0.5, 4);
        assert_eq!((ring.len(), ring[0]), (4, [1.5, 2.0]));
        assert!((signed_area(&ring) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn a_mirrored_ring_runs_the_same_way() {
        let ring = vec![[1.0, 0.0], [3.0, 0.0], [3.0, 2.0]];
        for signs in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
            let turned = mirrored(ring.clone(), signs);
            assert_eq!(signed_area(&turned), signed_area(&ring), "{signs:?}");
            assert!(turned.contains(&[3.0 * signs[0], 2.0 * signs[1]]));
        }
    }

    #[test]
    fn comb_union_grows_and_rounds() {
        let comb = [
            rect([0.0, 0.0, 3.0, 0.3]),
            rect([0.0, 0.2, 0.25, 1.0]),
            rect([1.0, 0.2, 1.25, 1.0]),
        ];
        let shapes = union(&comb);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].len(), 1);
        let ring = &shapes[0][0];
        assert_eq!(ring.len(), 10, "{ring:?}");
        let area = signed_area(ring);
        assert!((area - (0.9 + 2.0 * 0.25 * 0.7)).abs() < 1e-9, "{area}");
        // Growing adds a band of the perimeter's length, plus the four net outer corners.
        let perimeter = 2.0 * 3.0 + 2.0 * 1.0 + 2.0 * 0.7;
        let grown = signed_area(&grow(ring, 0.05));
        assert!((grown - area - 0.05 * perimeter - 4.0 * 0.0025).abs() < 1e-9);
        let rounded = round(ring, &[0.05; 10]);
        assert_eq!(rounded.len(), 50);
        // Outer corners lose what inner corners gain, four more outer than inner.
        assert!(signed_area(&rounded) < area);
        assert!(signed_area(&rounded) > area - 0.01);
    }
}
