//! The planes of faces, and the outlines that solids have in them.

use std::collections::BTreeMap;

use crate::solid::{P3, Solid, add, dot, plane_axes, scale};

pub(crate) type P2 = [f64; 2];
/// An outline and its holes, or outlines and holes of several shapes.
pub(crate) type Rings = Vec<Vec<P2>>;
/// Outlines, each with its holes.
pub(crate) type Shapes = Vec<Rings>;

/// The plane of a face, with axes in it such that the face is counter-clockwise.
#[derive(Clone, Copy)]
pub(crate) struct Plane {
    u: P3,
    v: P3,
    pub normal: P3,
    /// Its distance from the origin along the normal.
    pub at: f64,
}

impl Plane {
    pub fn new(normal: P3, at: f64) -> Self {
        let (u, v) = plane_axes(normal);
        Self { u, v, normal, at }
    }

    pub fn of(s: &Solid, face: &[u32]) -> Self {
        let normal = s.face_normal(face);
        let heights = face.iter().map(|k| dot(s.vertices[*k as usize], normal));
        Self::new(normal, heights.sum::<f64>() / face.len() as f64)
    }

    pub fn flat(&self, p: P3) -> P2 {
        [dot(p, self.u), dot(p, self.v)]
    }

    pub fn lift(&self, [a, b]: P2) -> P3 {
        let across = add(scale(self.u, a), scale(self.v, b));
        add(across, scale(self.normal, self.at))
    }

    /// The outline of face `i`, which is in the plane, and its holes.
    pub fn rings(&self, s: &Solid, i: usize) -> Rings {
        let flat = |ring: &Vec<u32>| {
            let points = ring.iter().map(|k| self.flat(s.vertices[*k as usize]));
            points.collect()
        };
        let rings = std::iter::once(&s.faces[i]).chain(s.face_holes(i));
        rings.map(flat).collect()
    }

    /// Whether a box is on one side of the plane, more than `by` away from it.
    pub fn passes(&self, (lo, hi): (P3, P3), by: f64) -> bool {
        let [mut least, mut most] = [-self.at; 2];
        for k in 0..3 {
            let (a, b) = (self.normal[k] * lo[k], self.normal[k] * hi[k]);
            least += a.min(b);
            most += a.max(b);
        }
        least > by || most < -by
    }
}

/// An edge by its two corners, the lower index first.
pub(crate) type Edge = (u32, u32);

/// The edges of face `i` with one corner over a cut and one under it.
pub(crate) fn crossing(s: &Solid, i: usize, over: impl Fn(u32) -> bool) -> Vec<Edge> {
    let mut edges = Vec::new();
    for ring in std::iter::once(&s.faces[i]).chain(s.face_holes(i)) {
        // Nearly every ring is on one side.
        let first = ring.first().map(|k| over(*k));
        if ring.iter().all(|k| Some(over(*k)) == first) {
            continue;
        }
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            if over(a) != over(b) {
                edges.push((a.min(b), a.max(b)));
            }
        }
    }
    edges
}

/// The outlines around a cut through a solid. `next` leads from each edge that is cut to the one at the
/// other end of a face, and `point` says where an edge is cut.
pub(crate) fn outlines(mut next: BTreeMap<Edge, Edge>, point: impl Fn(Edge) -> P2) -> Rings {
    let mut rings = Vec::new();
    while let Some(&start) = next.keys().next() {
        let mut ring = Vec::new();
        let mut now = start;
        while let Some(then) = next.remove(&now) {
            ring.push(point(now));
            now = then;
        }
        // A way that does not come back is no outline.
        if now == start && ring.len() > 2 {
            rings.push(ring);
        }
    }
    rings
}

/// Whether two boxes are no more than `by` apart.
pub(crate) fn meet((a0, a1): (P3, P3), (b0, b1): (P3, P3), by: f64) -> bool {
    (0..3).all(|k| a0[k] <= b1[k] + by && b0[k] <= a1[k] + by)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::Material;

    #[test]
    fn a_face_is_counter_clockwise_in_its_plane_and_lifts_back() {
        let block = Solid::cuboid("block", [0.5; 4], Material::Body, [1.0; 3], [2.0, 3.0, 4.0]);
        for (i, face) in block.faces.iter().enumerate() {
            let plane = Plane::of(&block, face);
            let rings = plane.rings(&block, i);
            assert!(crate::solid::signed_area(&rings[0]) > 0.0);
            for (p, k) in rings[0].iter().zip(face) {
                let (p, q) = (plane.lift(*p), block.vertices[*k as usize]);
                assert!((0..3).all(|k| (p[k] - q[k]).abs() < 1e-12), "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn a_plane_passes_a_box_that_is_all_on_one_side() {
        let plane = Plane::new([0.6, 0.8, 0.0], 1.0);
        let around = |x: f64| ([x, 0.0, 0.0], [x + 1.0; 3]);
        assert!(!plane.passes(around(0.0), 0.1));
        assert!(plane.passes(([0.0; 3], [0.5; 3]), 0.1));
        assert!(plane.passes(around(3.0), 0.1));
        assert!(!plane.passes(around(3.0), 1.0));
    }

    #[test]
    fn boxes_meet_within_a_distance() {
        let (a, b) = (([0.0; 3], [1.0; 3]), ([1.5, 0.0, 0.0], [2.0; 3]));
        assert!(meet(a, b, 0.5) && meet(b, a, 0.5));
        assert!(!meet(a, b, 0.4) && !meet(b, a, 0.4));
    }

    #[test]
    fn only_ways_that_come_back_are_outlines() {
        let edges = [(0, 1), (1, 2), (2, 3), (5, 6), (6, 7)];
        let [a, b, c, d, e] = edges;
        let next = BTreeMap::from([(a, b), (b, c), (c, a), (d, e)]);
        let made = outlines(next, |(i, _)| [f64::from(i), 0.0]);
        assert_eq!(made, [[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]]);
    }
}
