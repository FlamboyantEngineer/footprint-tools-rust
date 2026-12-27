//! Triangles of the packaging: faces, walls and turned profiles.

use std::f64::consts::TAU;

use super::Finish;
use crate::component::NamedMesh;
use crate::solid::{Material, Mesh, P3, cross, normalize, sub};

pub(super) type Xy = [f64; 2];

/// Facets around everything of the reel that is round.
pub(super) const AROUND: usize = 96;

pub(super) fn polar(r: f64, angle: f64) -> Xy {
    [r * angle.cos(), r * angle.sin()]
}

/// A circle about `center`, counter-clockwise.
pub(super) fn circle([x, y]: Xy, r: f64, segments: usize) -> Vec<Xy> {
    let at = |i| polar(r, TAU * i as f64 / segments as f64);
    (0..segments).map(at).map(|[u, v]| [x + u, y + v]).collect()
}

fn area(ring: &[Xy]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum()
}

pub(super) fn bounds(points: impl Iterator<Item = P3>) -> [P3; 2] {
    points.fold(
        [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]],
        |[lo, hi], p| {
            [
                [0, 1, 2].map(|k| lo[k].min(p[k])),
                [0, 1, 2].map(|k| hi[k].max(p[k])),
            ]
        },
    )
}

/// A surface under construction. Vertices are not shared between faces.
#[derive(Clone, Default)]
pub(super) struct Surface {
    positions: Vec<P3>,
    normals: Vec<P3>,
    indices: Vec<u32>,
}

impl Surface {
    /// A triangle, counter-clockwise seen from its front, with a normal at every corner.
    fn smooth(&mut self, p: [P3; 3], n: [P3; 3]) {
        let base = self.positions.len() as u32;
        self.positions.extend(p);
        self.normals.extend(n);
        self.indices.extend([base, base + 1, base + 2]);
    }

    pub(super) fn triangle(&mut self, p: [P3; 3]) {
        let n = normalize(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        self.smooth(p, [n; 3]);
    }

    /// A horizontal face: the outline, then its holes.
    pub(super) fn flat(&mut self, rings: &[Vec<Xy>], z: f64, up: bool) {
        let points: Vec<Xy> = rings.iter().flatten().copied().collect();
        let mut holes = Vec::with_capacity(rings.len());
        let mut at = 0;
        for ring in rings {
            holes.push(at as u32);
            at += ring.len();
        }
        let mut triangles: Vec<u32> = Vec::new();
        let starts = holes.get(1..).unwrap_or_default();
        earcut::Earcut::new().earcut(points.iter().copied(), starts, &mut triangles);
        let base = self.positions.len() as u32;
        self.positions
            .extend(points.iter().map(|p| [p[0], p[1], z]));
        let normal = [0.0, 0.0, if up { 1.0 } else { -1.0 }];
        self.normals.extend(points.iter().map(|_| normal));
        for t in triangles.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let left = area(&[a, b, c]) > 0.0;
            let [i, j, k] = t.map(|i| base + i);
            self.indices
                .extend(if left == up { [i, j, k] } else { [i, k, j] });
        }
    }

    /// A wall on a closed ring from `z0` up to `z1`, facing away from the ring's inside, or
    /// into it. A `round` one shades smoothly.
    pub(super) fn wall(&mut self, ring: &[Xy], z0: f64, z1: f64, outward: bool, round: bool) {
        let n = ring.len();
        let mut ring = ring.to_vec();
        if (area(&ring) > 0.0) != outward {
            ring.reverse();
        }
        // The solid is on the left, so every side faces right.
        let side = |i: usize| {
            let (a, b) = (ring[i % n], ring[(i + 1) % n]);
            normalize([b[1] - a[1], a[0] - b[0], 0.0])
        };
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let here = side(i);
            let mean = |other: P3| normalize([0, 1, 2].map(|k| here[k] + other[k]));
            let (na, nb) = if round {
                (mean(side(i + n - 1)), mean(side(i + 1)))
            } else {
                (here, here)
            };
            let at = |p: Xy, z| [p[0], p[1], z];
            self.smooth([at(a, z0), at(b, z0), at(b, z1)], [na, nb, nb]);
            self.smooth([at(a, z0), at(b, z1), at(a, z1)], [na, nb, na]);
        }
    }

    /// Turns the line from one (radius, height) to another about Z. Going outwards faces up;
    /// going down faces out.
    pub(super) fn turned(&mut self, (r, z): (f64, f64), (s, w): (f64, f64)) {
        let edge = |i: usize| {
            let [x, y] = polar(1.0, TAU * (i % AROUND) as f64 / AROUND as f64);
            let n = normalize([x * (z - w), y * (z - w), s - r]);
            ([x * r, y * r, z], [x * s, y * s, w], n)
        };
        for i in 0..AROUND {
            let (a, b, n) = edge(i);
            let (d, c, m) = edge(i + 1);
            self.smooth([a, b, c], [n, n, m]);
            self.smooth([a, c, d], [n, m, m]);
        }
    }

    /// The surface mirrored in Z = 0.
    pub(super) fn mirrored(mut self) -> Self {
        for v in self.positions.iter_mut().chain(&mut self.normals) {
            v[2] = -v[2];
        }
        for t in self.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        self
    }

    /// The mesh, moved by a map that keeps lengths and handedness and then an offset.
    pub(super) fn finish(
        &self,
        name: &str,
        finish: Finish,
        turn: impl Fn(P3) -> P3,
        offset: P3,
    ) -> NamedMesh {
        let place = |p: &P3| {
            let p = turn(*p);
            [0, 1, 2].map(|k| p[k] + offset[k])
        };
        let single = |p: P3| p.map(|v| v as f32);
        NamedMesh {
            name: name.to_owned(),
            role: None,
            contact: None,
            finish,
            material: Some(Material::Body),
            bounds: bounds(self.positions.iter().map(place)),
            mesh: Mesh {
                positions: self.positions.iter().map(|p| single(place(p))).collect(),
                normals: self.normals.iter().map(|n| single(turn(*n))).collect(),
                indices: self.indices.clone(),
            },
        }
    }
}
