//! Plan-view polygons: unions of boxes, growing and corner rounding, for free-form pads and
//! terminals.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::float::simplify::SimplifyShape;

/// A closed ring of points.
pub type Ring = Vec<[f64; 2]>;

/// Segments of a quarter circle in rounded corners.
const QUARTER: usize = 4;

/// The box between two corners given in any order, counter-clockwise.
pub fn rect(b: [f64; 4]) -> Ring {
    let (x0, x1) = (b[0].min(b[2]), b[0].max(b[2]));
    let (y0, y1) = (b[1].min(b[3]), b[1].max(b[3]));
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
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

/// Rounds every corner, inner corners too, to `radius` or as much as half its shorter edge
/// allows.
pub fn round(ring: &[[f64; 2]], radius: f64) -> Ring {
    if radius <= 0.0 {
        return ring.to_vec();
    }
    let n = ring.len();
    let mut out = Vec::with_capacity(n * (QUARTER + 1));
    for i in 0..n {
        corner(
            &mut out,
            ring[(i + n - 1) % n],
            ring[i],
            ring[(i + 1) % n],
            radius,
        );
    }
    out
}

/// Appends the corner `b` between `a` and `c`, rounded to `radius`.
pub fn corner(out: &mut Ring, a: [f64; 2], b: [f64; 2], c: [f64; 2], radius: f64) {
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
    for s in 1..QUARTER {
        let t = a0 + turn * s as f64 / QUARTER as f64;
        out.push([center[0] + r * t.cos(), center[1] + r * t.sin()]);
    }
    out.push(end);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::signed_area;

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
        let rounded = round(ring, 0.05);
        assert_eq!(rounded.len(), 50);
        // Outer corners lose what inner corners gain, four more outer than inner.
        assert!(signed_area(&rounded) < area);
        assert!(signed_area(&rounded) > area - 0.01);
    }
}
