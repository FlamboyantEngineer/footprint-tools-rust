//! Polyhedral solids: closed shells of planar polygon faces, in millimetres, Z up from the
//! board surface.
//!
//! Every model part is built from a few primitives (a loft between parallel polygons, a
//! profile swept along a straight line, a faceted sphere) so each solid is a closed,
//! consistently oriented shell: STEP writes it as a B-rep with exact planar faces, mesh
//! formats triangulate the faces.

use std::collections::{HashMap, HashSet};

use ecad_model::geometry::Color;
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::plan::{arcs, circle};

/// A point or vector in millimetres.
pub type P3 = [f64; 3];

/// sRGB colour with alpha, components in `[0, 1]`.
pub type Rgba = [f32; 4];

/// The colour as `#rrggbb`, without its alpha.
///
/// ```
/// assert_eq!(footprint_tools::solid::hex([1.0, 0.5, 0.0, 1.0]), "#ff8000");
/// ```
pub fn hex([r, g, b, _]: Rgba) -> String {
    let [r, g, b] = [r, g, b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color::rgb(r, g, b).hex()
}

/// A closed polyhedral solid.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Name, written to the STEP solid and mesh node (`body`, `pin_1`, `marking_date_code`).
    pub name: String,
    /// Colour.
    pub color: Rgba,
    /// What the solid is, for materials (metal leads shine, the body does not).
    pub material: Material,
    /// The plating of metal that is not as shiny as the usual one. Its colour is [`Self::color`].
    pub plating: Option<Plating>,
    /// Shared vertices.
    pub vertices: Vec<P3>,
    /// Faces as vertex indices, counter-clockwise seen from outside.
    pub faces: Vec<Vec<u32>>,
    /// Inner loops (holes) of the faces, by face index, clockwise seen from outside. Shorter
    /// than `faces` when the last faces have none; most solids have none at all.
    pub holes: Vec<Vec<Vec<u32>>>,
    /// A one-sided surface (marking ink) rather than a closed solid: its faces face up and
    /// enclose nothing. STEP writes it as a surface model, not a solid.
    pub sheet: bool,
    /// The exact surface the facets approximate, for exporters that can write it (STEP).
    pub exact: Option<Exact>,
    /// The curved surfaces some faces are facets of; [`Self::face_curve`] tells which.
    pub curves: Vec<Curve>,
    /// Points where facets meet on a surface that no [`Curve`] describes, each with the surface's
    /// normal there. Meshes shade smoothly over them, and STEP keeps the facets.
    pub blends: Vec<[P3; 2]>,
}

/// A curved surface that a run of facets stands for. Meshes take their normals from it, so
/// they shade smoothly, and STEP writes the facets as one exact face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    /// Shape.
    pub shape: CurveShape,
    /// A point on the axis, or the sphere's centre.
    pub center: P3,
    /// Radius.
    pub radius: f64,
    /// The solid lies on the outside of the surface (the inside of a bend).
    pub concave: bool,
}

/// Kind of curved surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    /// A cylinder about this unit axis.
    Cylinder(P3),
    /// A sphere.
    Sphere,
    /// A torus: a circle of the curve's radius that runs around an axis through its centre.
    Torus {
        /// Unit axis.
        axis: P3,
        /// From the axis to the middle of the circle.
        major: f64,
    },
    /// A strip that winds around an axis through the curve's centre, to the right as a screw does: a
    /// flank, a crest or a root of a thread. The curve's radius is that at the middle of the strip. No
    /// exporter has an exact form for it.
    Thread {
        /// Unit axis.
        axis: P3,
        /// Unit vector square to the axis, that angles count from.
        zero: P3,
        /// How far the strip rises in a turn.
        pitch: f64,
        /// Height of the middle of the strip along the axis, at the angle 0.
        height: f64,
        /// By how much the radius grows along the axis.
        slope: f64,
    },
}

/// The next piece of the outline of [`Solid::turned`]: distance along the axis and from it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Turn {
    /// Straight to here, along the axis or square to it.
    Line([f64; 2]),
    /// Around the second point to the first, less than half a turn.
    Arc([f64; 2], [f64; 2]),
}

impl Turn {
    /// Where it ends.
    pub fn end(self) -> [f64; 2] {
        match self {
            Turn::Line(p) | Turn::Arc(p, _) => p,
        }
    }
}

/// How far the edge of a rounded rectangle, a size and a corner radius, is from its middle in the
/// direction of a unit vector.
fn reach((size, corner): ([f64; 2], f64), way: [f64; 2]) -> f64 {
    let [x, y] = size.map(|v| v / 2.0);
    let way = way.map(f64::abs);
    let to = |half: f64, w: f64| if w > 1e-12 { half / w } else { f64::INFINITY };
    let straight = to(x, way[0]).min(to(y, way[1]));
    let middle = [x - corner, y - corner];
    if straight * way[0] <= middle[0] || straight * way[1] <= middle[1] {
        return straight;
    }
    // On the arc of the corner.
    let along = middle[0] * way[0] + middle[1] * way[1];
    let aside = middle[0] * way[1] - middle[1] * way[0];
    along + (corner * corner - aside * aside).max(0.0).sqrt()
}

/// Cosine of the most that the normal of a facet leans from its surface's at a corner, 23 degrees: half
/// a side of eight. A flat cut on a round part, whose corners are on the surface too, leans more.
const FACET: f64 = 0.92;

/// The same for a facet of a sphere, 37 degrees: it leans both ways.
const SPHERE_FACET: f64 = 0.8;

/// The same for a facet of a [`Solid::blends`] surface, 45 degrees: these bend more in a facet.
const BLENDED: f64 = 0.7;

/// How far the facets of a thread are inside of its surface, as a share of its radius.
const CHORD: f64 = 0.03;

/// How finely [`Solid::turned`] divides an arc of its outline.
const ARC_STEP: f64 = std::f64::consts::PI / 9.0;

/// Two unit vectors square to `axis` and to each other, that turn to the left about it.
pub(crate) fn around_axis(axis: P3) -> [P3; 2] {
    let u = if axis[2].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let v = normalize(cross(axis, u));
    [cross(v, axis), v]
}

/// The outline of a solid of revolution as points, and the surfaces that its pieces give.
fn turned_line(
    base: P3,
    axis: P3,
    from: [f64; 2],
    outline: &[Turn],
) -> (Vec<[f64; 2]>, Vec<Curve>) {
    let mut line = vec![from];
    let mut curves: Vec<Curve> = Vec::new();
    let mut at = from;
    let place = |along: f64| add(base, scale(axis, along));
    let mut uneven = 0;
    for t in outline {
        let end = t.end();
        if (end[0] - at[0]).hypot(end[1] - at[1]) < 1e-9 {
            continue;
        }
        match *t {
            Turn::Line(_) => {
                uneven = 0;
                if (end[1] - at[1]).abs() < 1e-9 {
                    curves.push(Curve {
                        shape: CurveShape::Cylinder(axis),
                        center: base,
                        radius: at[1],
                        concave: end[0] < at[0],
                    });
                }
            }
            Turn::Arc(_, c) => {
                let (a, b) = ([at[0] - c[0], at[1] - c[1]], [end[0] - c[0], end[1] - c[1]]);
                let sweep = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
                // Two like arcs in a row get unlike facets, or those where they meet would be in one
                // line, which the triangulation of a flat side leaves out.
                let steps = ((sweep.abs() / ARC_STEP).ceil() as usize).max(2) + uneven;
                uneven = 1 - uneven;
                for k in 1..steps {
                    let (sin, cos) = (sweep * k as f64 / steps as f64).sin_cos();
                    line.push([
                        c[0] + a[0] * cos - a[1] * sin,
                        c[1] + a[0] * sin + a[1] * cos,
                    ]);
                }
                curves.push(Curve {
                    shape: if c[1].abs() < 1e-9 {
                        CurveShape::Sphere
                    } else {
                        CurveShape::Torus { axis, major: c[1] }
                    },
                    center: place(c[0]),
                    radius: a[0].hypot(a[1]),
                    concave: sweep > 0.0,
                });
            }
        }
        line.push(end);
        at = end;
    }
    (line, curves)
}

/// A bend of the line of a [`Solid::tube`]: an arc from one of its points to another.
struct Bend {
    first: usize,
    last: usize,
    center: P3,
    radius: f64,
    /// 1 when it turns towards the upper side of the section, else -1.
    turn: f64,
}

/// Least radius of the inner side of a bend, mm: with a smaller one its points would be in one place.
const LEAST_INNER: f64 = 1e-3;

/// The corner that a bend rounds off, or both of one that turns back.
fn corners(line: &[P3], runs: &[P3], bend: &Bend) -> Vec<P3> {
    let (from, to) = (line[bend.first], line[bend.last]);
    let (along, back) = (runs[bend.first - 1], runs[bend.last]);
    let (chord, both) = (sub(to, from), add(along, back));
    let size = |v: P3| dot(v, v).sqrt();
    if size(both) < 1e-3 {
        return vec![
            add(from, scale(along, bend.radius)),
            sub(to, scale(back, bend.radius)),
        ];
    }
    vec![add(from, scale(along, size(chord) / size(both)))]
}

/// The bends of a line in the plane square to `across`: three or more runs of one length that turn by
/// one angle, between two that they are tangent to.
fn bends(line: &[P3], runs: &[P3], across: P3) -> Vec<Bend> {
    let length = |i: usize| {
        let d = sub(line[i + 1], line[i]);
        dot(d, d).sqrt()
    };
    // The turn at the point between run `i` and the next.
    let turn = |i: usize| {
        let (a, b) = (runs[i], runs[i + 1]);
        dot(cross(a, across), b).atan2(dot(a, b))
    };
    let mut out = Vec::new();
    let mut i = 1;
    while i + 1 < runs.len() {
        let step = turn(i);
        let same =
            |k: usize| (turn(k) - step).abs() < 1e-4 && (length(k + 1) - length(i)).abs() < 1e-6;
        let mut last = i;
        while last + 1 < runs.len() && same(last) {
            last += 1;
        }
        let tangent = |k: usize| (2.0 * turn(k) - step).abs() < 1e-4;
        let round = last > i + 1 && step.abs() > 1e-3 && step.abs() < 0.6;
        if round && last < runs.len() - 1 && tangent(i - 1) && tangent(last) {
            let radius = length(i) / 2.0 / (step.abs() / 2.0).sin();
            let to = scale(cross(runs[i - 1], across), step.signum());
            out.push(Bend {
                first: i,
                last: last + 1,
                center: add(line[i], scale(to, radius)),
                radius,
                turn: step.signum(),
            });
            i = last + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// An outline moved away from the axis by `by`, square to itself. Its arcs keep their centres.
fn moved(from: [f64; 2], outline: &[Turn], by: f64) -> ([f64; 2], Vec<Turn>) {
    let mut at = from;
    let mut start = None;
    let mut out = Vec::with_capacity(outline.len());
    for t in outline {
        let end = t.end();
        let (first, turn) = match *t {
            Turn::Line(_) => ([at[0], at[1] + by], Turn::Line([end[0], end[1] + by])),
            Turn::Arc(_, c) => {
                let (a, b) = ([at[0] - c[0], at[1] - c[1]], [end[0] - c[0], end[1] - c[1]]);
                let r = a[0].hypot(a[1]);
                let outside = a[0] * b[1] - a[1] * b[0] < 0.0;
                let k = (r + if outside { by } else { -by }) / r;
                let to = |v: [f64; 2]| [c[0] + k * v[0], c[1] + k * v[1]];
                (to(a), Turn::Arc(to(b), c))
            }
        };
        start.get_or_insert(first);
        out.push(turn);
        at = end;
    }
    (start.unwrap_or(from), out)
}

impl Curve {
    /// From the axis or centre to `p`; on a torus from the middle of its circle. On a thread it is square
    /// to the surface, and as long as the radius where `p` is on it.
    pub fn radial(&self, p: P3) -> P3 {
        let d = sub(p, self.center);
        match self.shape {
            CurveShape::Torus { axis, major } => {
                let out = sub(d, scale(axis, dot(d, axis)));
                sub(d, scale(normalize(out), major))
            }
            CurveShape::Cylinder(axis) => sub(d, scale(axis, dot(d, axis))),
            CurveShape::Sphere => d,
            CurveShape::Thread {
                axis,
                zero,
                pitch,
                height,
                slope,
            } => {
                let up = dot(d, axis);
                let out = sub(d, scale(axis, up));
                let (away, ahead) = (dot(out, out).sqrt(), normalize(cross(axis, out)));
                let turn =
                    dot(out, cross(axis, zero)).atan2(dot(out, zero)) / std::f64::consts::TAU;
                // How far it is above the middle of the strip nearest to it.
                let over = (up - height) / pitch - turn;
                let over = (over - over.round()) * pitch;
                let off = away - self.radius - slope * over;
                let ahead = scale(ahead, slope * pitch / (std::f64::consts::TAU * away));
                let square = add(sub(normalize(out), scale(axis, slope)), ahead);
                scale(normalize(square), self.radius + off)
            }
        }
    }

    /// The outward unit normal of the solid at `p`.
    fn normal(&self, p: P3) -> P3 {
        scale(
            normalize(self.radial(p)),
            if self.concave { -1.0 } else { 1.0 },
        )
    }
}

/// Exact geometry of a curved solid; its `faces` are the tessellation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Exact {
    /// A full sphere.
    Sphere {
        /// Centre.
        center: P3,
        /// Radius.
        radius: f64,
    },
    /// A sphere cut flat at two heights (a solder ball between the board and the substrate).
    TruncatedSphere {
        /// Sphere centre.
        center: P3,
        /// Radius.
        radius: f64,
        /// Lower cut.
        z0: f64,
        /// Upper cut.
        z1: f64,
    },
    /// A vertical cylinder.
    Cylinder {
        /// Centre of the base.
        center: P3,
        /// Radius.
        radius: f64,
        /// Height.
        height: f64,
    },
}

/// The shape of an end of a lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Tip {
    /// Cut off square.
    #[default]
    Blunt,
    /// A slight chamfer all around.
    Chamfer,
    /// Narrower along its width only, as a contact stamped from sheet.
    Wedge,
}

/// Surface kind of a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Material {
    /// Plastic or ceramic body.
    #[default]
    Body,
    /// Metal leads, terminals and balls.
    Metal,
    /// Marking ink or laser mark on the body.
    Marking,
    /// Substrate (BGA laminate).
    Substrate,
}

/// A material of the library that supplied models get theirs from (`refine::FINISHES` of
/// `pcb-scene3d`), for metal that does not shine as the usual one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plating {
    /// Its name in the library, which STEP and VRML files carry.
    pub id: &'static str,
    /// Colour.
    pub color: Rgba,
    /// How much it is a metal, from 0 to 1.
    pub metallic: f32,
    /// How matt it is, from 0 to 1.
    pub roughness: f32,
}

impl Plating {
    /// Electroplated tin that was not melted.
    pub const MATTE_TIN: Self = Self {
        id: "matte-tin",
        color: [198.0 / 255.0, 197.0 / 255.0, 192.0 / 255.0, 1.0],
        metallic: 0.7,
        roughness: 0.85,
    };
}

/// A triangle mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,
    /// Vertex normals; vertices are not shared between faces.
    pub normals: Vec<[f32; 3]>,
    /// Triangles.
    pub indices: Vec<u32>,
}

impl Mesh {
    /// Where a ray first meets a triangle, from either side: how many times `direction` it is from
    /// `origin`.
    pub fn hit(&self, origin: P3, direction: P3) -> Option<f64> {
        let at = |i: u32| Some(self.positions.get(i as usize)?.map(f64::from));
        let (triangles, _) = self.indices.as_chunks::<3>();
        let hits = triangles.iter().filter_map(|&[a, b, c]| {
            let (a, b, c) = (at(a)?, at(b)?, at(c)?);
            // Moeller and Trumbore: the place in the triangle's own coordinates.
            let (ab, ac) = (sub(b, a), sub(c, a));
            let p = cross(direction, ac);
            let det = dot(ab, p);
            if det == 0.0 {
                return None;
            }
            let from = sub(origin, a);
            let u = dot(from, p) / det;
            let q = cross(from, ab);
            let v = dot(direction, q) / det;
            let far = dot(ac, q) / det;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far >= 0.0).then_some(far)
        });
        hits.min_by(f64::total_cmp)
    }
}

impl Solid {
    fn new(name: &str, color: Rgba, material: Material) -> Self {
        Solid {
            name: name.to_owned(),
            color,
            material,
            plating: None,
            vertices: Vec::new(),
            faces: Vec::new(),
            holes: Vec::new(),
            sheet: false,
            exact: None,
            curves: Vec::new(),
            blends: Vec::new(),
        }
    }

    /// A sphere of `radius` about `center` cut by the planes `z0 < z1`, faceted with
    /// `segments` around and `rings` bands; the exact shape is kept for STEP.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the sphere, its cut planes and facets"
    )]
    pub fn truncated_sphere(
        name: &str,
        color: Rgba,
        material: Material,
        center: P3,
        radius: f64,
        z: (f64, f64),
        segments: usize,
        rings: usize,
    ) -> Self {
        // Not `clamp`, which panics when a tiny radius turns the bounds around.
        let within = |v: f64, least: f64| v.min(radius * 0.999).max(least);
        let lo = within(z.0 - center[2], -radius * 0.999);
        let hi = within(z.1 - center[2], lo + 1e-6);
        let (a0, a1) = ((lo / radius).asin(), (hi / radius).asin());
        let mut sections: Vec<(Vec<[f64; 2]>, f64)> = Vec::new();
        for k in 0..=rings {
            let a = a0 + (a1 - a0) * k as f64 / rings as f64;
            let (r, h) = (radius * a.cos(), radius * a.sin());
            let ring = circle([center[0], center[1]], r, segments);
            sections.push((ring, center[2] + h));
        }
        let refs: Vec<(&[[f64; 2]], f64)> =
            sections.iter().map(|(r, z)| (r.as_slice(), *z)).collect();
        let mut s = Self::loft(name, color, material, &refs);
        s.curves.push(Curve {
            shape: CurveShape::Sphere,
            center,
            radius,
            concave: false,
        });
        s.exact = (!s.faces.is_empty()).then_some(Exact::TruncatedSphere {
            center,
            radius,
            z0: center[2] + lo,
            z1: center[2] + hi,
        });
        s
    }

    /// A full sphere, faceted with `segments` around and `rings` from pole to pole, that shades
    /// smoothly; the exact shape is kept for STEP.
    pub fn sphere(
        name: &str,
        color: Rgba,
        material: Material,
        center: P3,
        radius: f64,
        segments: usize,
        rings: usize,
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        if segments < 3 || rings < 2 {
            return s;
        }
        s.vertices.push([center[0], center[1], center[2] - radius]);
        for r in 1..rings {
            let up = std::f64::consts::PI * r as f64 / rings as f64 - std::f64::consts::FRAC_PI_2;
            let (z, reach) = (radius * up.sin(), radius * up.cos());
            let ring = circle([center[0], center[1]], reach, segments);
            (s.vertices).extend(ring.into_iter().map(|[x, y]| [x, y, center[2] + z]));
        }
        s.vertices.push([center[0], center[1], center[2] + radius]);
        let top = (s.vertices.len() - 1) as u32;
        let ring = |r: usize, i: usize| (1 + (r - 1) * segments + i % segments) as u32;
        for i in 0..segments {
            s.faces.push(vec![0, ring(1, i + 1), ring(1, i)]);
        }
        for r in 1..rings - 1 {
            for i in 0..segments {
                s.faces.push(vec![
                    ring(r, i),
                    ring(r, i + 1),
                    ring(r + 1, i + 1),
                    ring(r + 1, i),
                ]);
            }
        }
        for i in 0..segments {
            s.faces
                .push(vec![ring(rings - 1, i), ring(rings - 1, i + 1), top]);
        }
        s.exact = Some(Exact::Sphere { center, radius });
        s.curves.push(Curve {
            shape: CurveShape::Sphere,
            center,
            radius,
            concave: false,
        });
        s
    }

    /// A vertical cylinder, faceted with `segments`; the exact shape is kept for STEP. With
    /// fewer than three segments the solid is empty.
    pub fn cylinder(
        name: &str,
        color: Rgba,
        material: Material,
        center: P3,
        radius: f64,
        height: f64,
        segments: usize,
    ) -> Self {
        let ring = circle([center[0], center[1]], radius, segments);
        let mut s = Self::prism(name, color, material, &ring, center[2], center[2] + height);
        s.exact = (!s.faces.is_empty()).then_some(Exact::Cylinder {
            center,
            radius,
            height,
        });
        s
    }

    /// A box between two corners.
    pub fn cuboid(name: &str, color: Rgba, material: Material, min: P3, max: P3) -> Self {
        let ring = [
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ];
        Self::loft(name, color, material, &[(&ring, min[2]), (&ring, max[2])])
    }

    /// A solid lofted through parallel horizontal sections of the same polygon count, bottom
    /// first. Each section is a polygon (counter-clockwise from above) at a height; the
    /// sections must be similar so each side face is planar (an inset or a scaled copy of
    /// the same convex polygon, or the same polygon). Without sections, or with rings of
    /// different counts, the solid is empty.
    pub fn loft(
        name: &str,
        color: Rgba,
        material: Material,
        sections: &[(&[[f64; 2]], f64)],
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        let n = sections.first().map_or(0, |(ring, _)| ring.len());
        if n < 3 || sections.iter().any(|(ring, _)| ring.len() != n) {
            return s;
        }
        for (ring, z) in sections {
            for p in *ring {
                s.vertices.push([p[0], p[1], *z]);
            }
        }
        s.stack(n, sections.len());
        s.drop_degenerate();
        s
    }

    /// Adds the faces between rings of `n` vertices each, all of the vertices there are: the first ring, whose
    /// face is turned around, the sides from each to the next, and the last ring.
    fn stack(&mut self, n: usize, rings: usize) {
        let at = |k: usize, i: usize| (k * n + i % n) as u32;
        self.faces.push((0..n).rev().map(|i| at(0, i)).collect());
        for k in 1..rings {
            let side = |i| vec![at(k - 1, i), at(k - 1, i + 1), at(k, i + 1), at(k, i)];
            self.faces.extend((0..n).map(side));
        }
        self.faces.push((0..n).map(|i| at(rings - 1, i)).collect());
    }

    /// An upright round core of `radius` about `at`, between two heights, that widens over the height
    /// `rise` at both ends into rounded rectangles, each a size and a corner radius. It leaves the core
    /// upright and runs out flat, so the rectangles blend into plates that it stands between.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the place, the core and its ends"
    )]
    pub fn waist(
        name: &str,
        color: Rgba,
        material: Material,
        at: [f64; 2],
        z: [f64; 2],
        radius: f64,
        rise: f64,
        ends: [([f64; 2], f64); 2],
    ) -> Self {
        /// Facets between the middle of a side and a corner, and over the height of an end.
        const FACETS: [usize; 2] = [4, 5];
        let mut s = Solid::new(name, color, material);
        if !(radius > 0.0 && rise > 0.0 && 2.0 * rise < z[1] - z[0]) {
            return s;
        }
        // The same directions at both ends, with one through each corner of the first.
        let [x, y] = ends[0].0;
        let corner = y.atan2(x);
        let square = std::f64::consts::FRAC_PI_2;
        let quarter: Vec<f64> = (0..FACETS[0])
            .map(|k| corner * k as f64 / FACETS[0] as f64)
            .chain((0..FACETS[0]).map(|k| corner + (square - corner) * k as f64 / FACETS[0] as f64))
            .collect();
        let half: Vec<f64> = (quarter.iter().copied())
            .chain(std::iter::once(square))
            .chain(quarter.iter().skip(1).rev().map(|a| 2.0 * square - a))
            .collect();
        let ways: Vec<[f64; 2]> = (half.iter().copied())
            .chain(half.iter().map(|a| a + 2.0 * square))
            .map(|a| [a.cos(), a.sin()])
            .collect();
        // Rows of points from the bottom up, each with how far it is out of the core.
        let steps = FACETS[1];
        let mut rows: Vec<(usize, f64, f64)> = Vec::new();
        for k in 0..=steps {
            let (sin, cos) = (square * k as f64 / steps as f64).sin_cos();
            rows.push((0, z[0] + rise * (1.0 - cos), 1.0 - sin));
        }
        for k in 0..=steps {
            let (sin, cos) = (square * k as f64 / steps as f64).sin_cos();
            rows.push((1, z[1] - rise * (1.0 - sin), 1.0 - cos));
        }
        let points: Vec<Vec<P3>> = (rows.iter())
            .map(|&(end, z, out)| {
                (ways.iter())
                    .map(|way| {
                        let far = reach(ends[end], *way).max(radius);
                        let r = radius + (far - radius) * out;
                        [at[0] + r * way[0], at[1] + r * way[1], z]
                    })
                    .collect()
            })
            .collect();
        let n = ways.len();
        for (k, row) in points.iter().enumerate() {
            for (i, p) in row.iter().enumerate() {
                let normal = if k == 0 {
                    [0.0, 0.0, 1.0]
                } else if k + 1 == points.len() {
                    [0.0, 0.0, -1.0]
                } else if k == steps || k == steps + 1 {
                    [ways[i][0], ways[i][1], 0.0]
                } else {
                    let along = sub(row[(i + 1) % n], row[(i + n - 1) % n]);
                    normalize(cross(along, sub(points[k + 1][i], points[k - 1][i])))
                };
                s.vertices.push(*p);
                s.blends.push([*p, normal]);
            }
        }
        let index = |k: usize, i: usize| (k * n + i % n) as u32;
        s.faces.push((0..n).rev().map(|i| index(0, i)).collect());
        for k in 0..points.len() - 1 {
            for i in 0..n {
                let [a, b] = [index(k, i), index(k, i + 1)];
                let [d, c] = [index(k + 1, i), index(k + 1, i + 1)];
                let long = |p: u32, q: u32| {
                    let v = sub(s.vertices[p as usize], s.vertices[q as usize]);
                    dot(v, v)
                };
                // Only the facets of the round part are flat.
                if k == steps {
                    s.faces.push(vec![a, b, c, d]);
                } else if long(a, c) < long(b, d) {
                    s.faces.extend([vec![a, b, c], vec![a, c, d]]);
                } else {
                    s.faces.extend([vec![a, b, d], vec![b, c, d]]);
                }
            }
        }
        s.faces
            .push((0..n).map(|i| index(points.len() - 1, i)).collect());
        s.drop_degenerate();
        s
    }

    /// An outline, counter-clockwise, between two heights, its edges rounded to `radius` all around
    /// at both, or only at the top as those of a drawn `can`. A corner of the outline that is an arc
    /// has to be of that radius or more.
    pub fn cushion(
        name: &str,
        color: Rgba,
        material: Material,
        ring: &[[f64; 2]],
        [z0, z1]: [f64; 2],
        radius: f64,
        can: bool,
    ) -> Self {
        const UP: P3 = [0.0, 0.0, 1.0];
        const STEPS: usize = 3;
        let r = radius.min((z1 - z0) / if can { 1.0 } else { 2.0 });
        let arcs = arcs(ring);
        // The points of an arc move along its radius, to stay on the surface.
        let mitred = crate::plan::grow(ring, -1.0);
        let on_arc = |p: &[f64; 2]| {
            arcs.iter().find(|a| {
                let far = (p[0] - a.center[0]).hypot(p[1] - a.center[1]);
                (far - a.radius).abs() < 1e-6
            })
        };
        let at = |inset: f64| -> Vec<[f64; 2]> {
            (ring.iter().zip(&mitred))
                .map(|(p, q)| match on_arc(p) {
                    Some(a) => {
                        let by = if a.concave { inset } else { -inset } / a.radius;
                        // Where they meet in the centre, they are the same to the last bit.
                        let k = if 1.0 + by < 1e-6 { 0.0 } else { 1.0 + by };
                        [0, 1].map(|i| a.center[i] + (p[i] - a.center[i]) * k)
                    }
                    None => [0, 1].map(|i| p[i] + (q[i] - p[i]) * inset),
                })
                .collect()
        };
        let quarter: Vec<(Vec<[f64; 2]>, f64)> = (0..=STEPS)
            .map(|k| {
                let a = k as f64 / STEPS as f64 * std::f64::consts::FRAC_PI_2;
                (at(r * (1.0 - a.sin())), r * (1.0 - a.cos()))
            })
            .collect();
        let mut sections: Vec<(&[[f64; 2]], f64)> = if can {
            vec![(ring, z0)]
        } else {
            let low = quarter.iter();
            low.map(|(s, up)| (s.as_slice(), z0 + up)).collect()
        };
        sections.extend((quarter.iter().rev()).map(|(s, up)| (s.as_slice(), z1 - up)));
        let mut s = Self::loft(name, color, material, &sections);
        let mut curve = |shape, center, radius, concave| {
            s.curves.push(Curve {
                shape,
                center,
                radius,
                concave,
            });
        };
        let inner = at(r);
        let rounded = [z0 + r, z1 - r];
        for z in rounded.into_iter().skip(usize::from(can)) {
            for a in &arcs {
                let center = [a.center[0], a.center[1], z];
                let major = if a.concave {
                    a.radius + r
                } else {
                    a.radius - r
                };
                let shape = if major < 1e-6 {
                    CurveShape::Sphere
                } else {
                    CurveShape::Torus { axis: UP, major }
                };
                curve(shape, center, r, false);
            }
            for (i, p) in inner.iter().enumerate() {
                let q = inner[(i + 1) % inner.len()];
                let long = (q[0] - p[0]).hypot(q[1] - p[1]);
                if long > 1e-6 {
                    let axis = [(q[0] - p[0]) / long, (q[1] - p[1]) / long, 0.0];
                    curve(CurveShape::Cylinder(axis), [p[0], p[1], z], r, false);
                }
            }
        }
        for a in &arcs {
            let center = [a.center[0], a.center[1], z0];
            curve(CurveShape::Cylinder(UP), center, a.radius, a.concave);
        }
        s
    }

    /// A box whose edges along X are rounded to `radius`, and at the ends asked for (`-x`,
    /// `+x`) its outer edges and corners too, as facets of a 12-sided circle. The radius is at
    /// most half the width and height, and what the length leaves for the rounded ends.
    pub fn rounded_bar(
        name: &str,
        color: Rgba,
        material: Material,
        min: P3,
        max: P3,
        radius: f64,
        ends: [bool; 2],
    ) -> Self {
        const STEPS: usize = 3;
        let quarter = |k: usize| k as f64 / STEPS as f64 * std::f64::consts::FRAC_PI_2;
        let (hy, hz) = ((max[1] - min[1]) / 2.0, (max[2] - min[2]) / 2.0);
        let length = max[0] - min[0];
        let along = if ends[0] && ends[1] {
            length / 2.0
        } else if ends[0] || ends[1] {
            length
        } else {
            f64::INFINITY
        };
        let r = radius.min(hy).min(hz).min(along);
        if r < 1e-6 {
            return Solid::cuboid(name, color, material, min, max);
        }
        // Where the corners share a centre their points meet: they have to be equal to the last
        // bit to weld. So the quarters are turns of one, and a flat that is no more than
        // rounding is none.
        let flat = |h: f64| if h - r < 1e-6 { 0.0 } else { h - r };
        let (fy, fz) = (flat(hy), flat(hz));
        // The section with corners of radius `rk` about fixed centres, in the Y-Z plane.
        let section = |rk: f64| -> Vec<[f64; 2]> {
            [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]
                .iter()
                .enumerate()
                .flat_map(|(q, c)| {
                    (0..=STEPS).map(move |k| {
                        // Exactly 0 and 1 at both ends of the quarter.
                        let (o, s) = match k {
                            0 => (1.0, 0.0),
                            STEPS => (0.0, 1.0),
                            _ => (quarter(k).cos(), quarter(k).sin()),
                        };
                        let (o, s) = match q {
                            0 => (o, s),
                            1 => (-s, o),
                            2 => (-o, -s),
                            _ => (s, -o),
                        };
                        // Adding 0.0 makes -0.0 positive.
                        [c[0] * fy + rk * o + 0.0, c[1] * fz + rk * s + 0.0]
                    })
                })
                .collect()
        };
        // From a flat end face out to the full section.
        let cap: Vec<(Vec<[f64; 2]>, f64)> = (0..=STEPS)
            .map(|k| {
                let rk = if k == 0 { 0.0 } else { r * quarter(k).sin() };
                (section(rk), r * (1.0 - quarter(k).cos()))
            })
            .collect();
        let mut sections = Vec::new();
        if ends[0] {
            sections.extend(cap.iter().map(|(s, x)| (s.clone(), min[0] + x)));
        } else {
            sections.push((section(r), min[0]));
        }
        // Nothing straight between the ends: they share their full section.
        let used = if ends[0] { r } else { 0.0 } + if ends[1] { r } else { 0.0 };
        if length - used < 1e-6 {
            sections.pop();
        }
        if ends[1] {
            sections.extend(cap.iter().rev().map(|(s, x)| (s.clone(), max[0] - x)));
        } else {
            sections.push((section(r), max[0]));
        }
        let views: Vec<(&[[f64; 2]], f64)> =
            sections.iter().map(|(s, x)| (s.as_slice(), *x)).collect();
        let mut s = Solid::loft(name, color, material, &views);
        // Lofted upwards: turn it so that up becomes +X, keeping its handedness.
        let mid = [f64::midpoint(min[1], max[1]), f64::midpoint(min[2], max[2])];
        for v in &mut s.vertices {
            *v = [v[2], v[0] + mid[0], v[1] + mid[1]];
        }
        // The rounded edges along X, then at each rounded end its corners and edges.
        let mut curve = |shape, center| {
            let c = Curve {
                shape,
                center,
                radius: r,
                concave: false,
            };
            // Edges that share an axis are one surface.
            if !s.curves.contains(&c) {
                s.curves.push(c);
            }
        };
        let (ys, zs) = ([mid[0] - fy, mid[0] + fy], [mid[1] - fz, mid[1] + fz]);
        for (y, z) in ys.into_iter().flat_map(|y| zs.map(|z| (y, z))) {
            curve(CurveShape::Cylinder([1.0, 0.0, 0.0]), [min[0], y, z]);
        }
        for x in [ends[0].then_some(min[0] + r), ends[1].then_some(max[0] - r)]
            .into_iter()
            .flatten()
        {
            for y in ys {
                curve(CurveShape::Cylinder([0.0, 0.0, 1.0]), [x, y, min[2]]);
                for z in zs {
                    curve(CurveShape::Sphere, [x, y, z]);
                }
            }
            for z in zs {
                curve(CurveShape::Cylinder([0.0, 1.0, 0.0]), [x, min[1], z]);
            }
        }
        s
    }

    /// A section that follows a line in an upright plane, with mitred joints. `across` is the
    /// level unit vector square to that plane; the section is a convex polygon,
    /// counter-clockwise, its first axis along `across`. A `round` one of this radius shades
    /// smoothly, and so do the bends of either. A bend too tight for the thickness of a flat one is a
    /// plain corner. Points on the same place count once; a line without length gives no faces.
    pub fn tube(
        name: &str,
        color: Rgba,
        material: Material,
        path: &[P3],
        across: P3,
        section: &[[f64; 2]],
        round: Option<f64>,
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        let mut line: Vec<P3> = Vec::with_capacity(path.len());
        for p in path {
            let apart = |q: &P3| dot(sub(*p, *q), sub(*p, *q)).sqrt() > 1e-6;
            if line.last().is_none_or(apart) {
                line.push(*p);
            }
        }
        if line.len() < 2 || section.len() < 3 {
            return s;
        }
        let half = section.iter().fold(0.0_f64, |m, q| m.max(q[1].abs()));
        let directions = |line: &[P3]| -> Vec<P3> {
            (line.windows(2))
                .map(|w| normalize(sub(w[1], w[0])))
                .collect()
        };
        let mut runs = directions(&line);
        let up = |run: P3| cross(run, across);
        let mut bends = bends(&line, &runs, across);
        if round.is_none() && bends.iter().any(|b| b.radius < half + LEAST_INNER) {
            for bend in bends.iter().rev() {
                if bend.radius < half + LEAST_INNER {
                    let corner = corners(&line, &runs, bend);
                    line.splice(bend.first..=bend.last, corner);
                }
            }
            runs = directions(&line);
            bends = self::bends(&line, &runs, across);
        }
        // A round section does not turn about a line that it reaches over.
        bends.retain(|bend| round.is_none_or(|r| bend.radius > 1.01 * r));
        for (i, p) in line.iter().enumerate() {
            let (a, b) = (
                up(runs[i.saturating_sub(1)]),
                up(runs[i.min(runs.len() - 1)]),
            );
            // Square to a bend the sides are arcs too; elsewhere the joints are mitred.
            let v = match bends
                .iter()
                .find(|bend| (bend.first..=bend.last).contains(&i))
            {
                Some(bend) => scale(sub(bend.center, *p), bend.turn / bend.radius),
                None => scale(add(a, b), 1.0 / (1.0 + dot(a, b))),
            };
            for q in section {
                s.vertices
                    .push(add(*p, add(scale(across, q[0]), scale(v, q[1]))));
            }
        }
        s.stack(section.len(), line.len());
        if let Some(radius) = round {
            let straight = |k: &usize| !bends.iter().any(|b| (b.first..b.last).contains(k));
            s.curves = (0..runs.len())
                .filter(straight)
                .map(|k| Curve {
                    shape: CurveShape::Cylinder(runs[k]),
                    center: line[k],
                    radius,
                    concave: false,
                })
                .collect();
            s.curves.extend(bends.iter().map(|bend| Curve {
                shape: CurveShape::Torus {
                    axis: across,
                    major: bend.radius,
                },
                center: bend.center,
                radius,
                concave: false,
            }));
            return s;
        }
        for bend in &bends {
            for (radius, concave) in [(bend.radius + half, false), (bend.radius - half, true)] {
                if radius > 1e-3 {
                    s.curves.push(Curve {
                        shape: CurveShape::Cylinder(across),
                        center: bend.center,
                        radius,
                        concave,
                    });
                }
            }
        }
        s
    }

    /// A [`Solid::tube`] whose section has `n` points, with its start and its end shaped as `tips` says.
    /// `wide` is the unit vector that a [`Tip::Wedge`] narrows along.
    #[must_use]
    pub fn tipped(mut self, tips: [Tip; 2], wide: P3, n: usize) -> Self {
        if n < 3 || self.vertices.len() < 2 * n {
            return self;
        }
        for (tip, last) in tips.into_iter().zip([false, true]) {
            // Width and height of the chamfer, as a share of the section's smaller size.
            let [narrower, high] = match tip {
                Tip::Blunt => continue,
                Tip::Chamfer => [0.2, 0.3],
                Tip::Wedge => [0.24, 0.9],
            };
            let count = self.vertices.len();
            // The caps are the first and the last face of a tube.
            let cap = if last { self.faces.len() - 1 } else { 0 };
            let ring = self.faces[cap].clone();
            let ends: Vec<P3> = ring.iter().map(|i| self.vertices[*i as usize]).collect();
            let middle = scale(
                ends.iter().fold([0.0; 3], |sum, p| add(sum, *p)),
                1.0 / n as f64,
            );
            let half = (0..n)
                .map(|i| scale(add(ends[i], ends[(i + 1) % n]), 0.5))
                .map(|p| dot(sub(p, middle), sub(p, middle)).sqrt())
                .fold(f64::INFINITY, f64::min);
            // The next ring is one section further on.
            let next = if last { -(n as i64) } else { n as i64 };
            let run = sub(self.vertices[(i64::from(ring[0]) + next) as usize], ends[0]);
            let long = dot(run, run).sqrt();
            let back = scale(normalize(run), (2.0 * half * high).min(0.5 * long));
            for (i, p) in ring.iter().zip(&ends) {
                self.vertices[*i as usize] = add(*p, back);
                let inward = sub(middle, *p);
                let inward = if tip == Tip::Wedge {
                    scale(wide, dot(inward, wide))
                } else {
                    inward
                };
                let inward = scale(inward, 2.0 * narrower);
                self.vertices.push(add(*p, inward));
            }
            let new = |k: usize| (count + k % n) as u32;
            self.faces[cap] = (0..n).map(new).collect();
            let sides: Vec<Vec<u32>> = (0..n)
                .map(|k| vec![ring[k], ring[(k + 1) % n], new(k + 1), new(k)])
                .collect();
            // Before the last cap, which stays the last face.
            let at = self.faces.len() - 1;
            self.faces.splice(at..at, sides);
        }
        self
    }

    /// A solid of revolution about the line from `base` along the unit vector `axis`. Its outline
    /// starts at `from`, runs with the material on its right (away from the axis on the left as
    /// it goes along it) and has both ends on the axis or at a flat end. `sides` facets go around.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the frame and the outline"
    )]
    pub fn turned(
        name: &str,
        color: Rgba,
        material: Material,
        base: P3,
        axis: P3,
        from: [f64; 2],
        outline: &[Turn],
        sides: usize,
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        let (line, curves) = turned_line(base, axis, from, outline);
        s.curves = curves;
        let [u, v] = around_axis(axis);
        let rings: Vec<Vec<u32>> = (line.iter())
            .map(|p| {
                let start = s.vertices.len() as u32;
                let middle = add(base, scale(axis, p[0]));
                if p[1] < 1e-9 {
                    s.vertices.push(middle);
                    return vec![start; sides];
                }
                for i in 0..sides {
                    let (sin, cos) = (std::f64::consts::TAU * i as f64 / sides as f64).sin_cos();
                    let out = add(scale(u, cos), scale(v, sin));
                    s.vertices.push(add(middle, scale(out, p[1])));
                }
                (start..start + sides as u32).collect()
            })
            .collect();
        let back = |ring: &[u32]| ring.iter().rev().copied().collect::<Vec<u32>>();
        let hole = |s: &mut Solid, outer: Vec<u32>, inner: Vec<u32>| {
            s.faces.push(outer);
            s.holes.resize(s.faces.len() - 1, Vec::new());
            s.holes.push(vec![inner]);
        };
        if line.first().is_some_and(|p| p[1] >= 1e-9) {
            s.faces.push(back(&rings[0]));
        }
        for (k, w) in line.windows(2).enumerate() {
            let (a, b) = (&rings[k], &rings[k + 1]);
            if (w[0][0] - w[1][0]).abs() < 1e-9 {
                // A flat ring, or a disc where it reaches the axis.
                match (w[0][1] < 1e-9, w[1][1] < 1e-9) {
                    (true, _) => s.faces.push(back(b)),
                    (_, true) => s.faces.push(a.clone()),
                    _ if w[0][1] > w[1][1] => hole(&mut s, a.clone(), back(b)),
                    _ => hole(&mut s, back(b), a.clone()),
                }
                continue;
            }
            for i in 0..sides {
                let j = (i + 1) % sides;
                let mut face = vec![a[i], a[j], b[j], b[i]];
                face.dedup();
                s.faces.push(face);
            }
        }
        if line.last().is_some_and(|p| p[1] >= 1e-9) {
            s.faces.push(rings[rings.len() - 1].clone());
        }
        // The poles of flat ends belong to no face.
        s.drop_unused();
        s
    }

    /// A skin over part of a solid of revolution: between its outline moved out by `out` and in by
    /// `depth`, from one angle to another (radians, from the direction of `zero` about `axis`), with as
    /// many facets as one all around has `sides`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the frame, the outline and the piece of it"
    )]
    pub fn turned_skin(
        name: &str,
        color: Rgba,
        material: Material,
        base: P3,
        axis: P3,
        zero: P3,
        from: [f64; 2],
        outline: &[Turn],
        [out, depth]: [f64; 2],
        [start, end]: [f64; 2],
        sides: usize,
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        let v = cross(axis, zero);
        let step = std::f64::consts::TAU / sides as f64;
        let steps = (((end - start).abs() / step - 1e-6).ceil() as usize).max(2);
        let mut layer = |by: f64| -> Vec<Vec<u32>> {
            let (from, outline) = moved(from, outline, by);
            let (line, curves) = turned_line(base, axis, from, &outline);
            s.curves.extend(curves.into_iter().map(|c| Curve {
                concave: c.concave != (by < 0.0),
                ..c
            }));
            (line.iter())
                .map(|p| {
                    let first = s.vertices.len() as u32;
                    for i in 0..=steps {
                        let turn = start + (end - start) * i as f64 / steps as f64;
                        let to = add(scale(zero, turn.cos()), scale(v, turn.sin()));
                        s.vertices
                            .push(add(add(base, scale(axis, p[0])), scale(to, p[1])));
                    }
                    (first..=first + steps as u32).collect()
                })
                .collect()
        };
        let (outer, inner) = (layer(out), layer(-depth));
        let last = outer.len() - 1;
        for k in 0..last {
            for i in 0..steps {
                let (a, b) = (&outer[k], &outer[k + 1]);
                s.faces.push(vec![a[i], a[i + 1], b[i + 1], b[i]]);
                let (a, b) = (&inner[k], &inner[k + 1]);
                s.faces.push(vec![a[i + 1], a[i], b[i], b[i + 1]]);
            }
        }
        let column = |l: &[Vec<u32>], i: usize| l.iter().map(|r| r[i]).collect::<Vec<u32>>();
        let ring = |mut a: Vec<u32>, b: Vec<u32>| {
            a.extend(b.into_iter().rev());
            a
        };
        s.faces.push(ring(column(&outer, 0), column(&inner, 0)));
        s.faces
            .push(ring(column(&inner, steps), column(&outer, steps)));
        s.faces.push(ring(inner[0].clone(), outer[0].clone()));
        s.faces.push(ring(outer[last].clone(), inner[last].clone()));
        s
    }

    /// A box with square openings in one of its faces, each `wide[0]` at the face, narrowing to
    /// `wide[1]` at the depth `deep[0]` and straight from there to `deep[1]`. The openings are in the
    /// top, at places in plan, or with `front` in the face towards +X or, when negative, -X, at places
    /// in Y and Z.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the box and its openings"
    )]
    pub fn socket(
        name: &str,
        color: Rgba,
        material: Material,
        min: P3,
        max: P3,
        front: Option<f64>,
        openings: &[[f64; 2]],
        wide: [f64; 2],
        deep: [f64; 2],
    ) -> Self {
        let levels = [
            ([wide[0]; 2], 0.0),
            ([wide[1]; 2], deep[0]),
            ([wide[1]; 2], deep[1]),
        ];
        Self::openings(name, color, material, min, max, front, openings, &levels)
    }

    /// The same with openings of any sections: sides and depths from the face to the end, where two at
    /// one depth are a step. The sides are in the order of the numbers of a place.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the box and its openings"
    )]
    pub(crate) fn openings(
        name: &str,
        color: Rgba,
        material: Material,
        min: P3,
        max: P3,
        front: Option<f64>,
        openings: &[[f64; 2]],
        levels: &[([f64; 2], f64)],
    ) -> Self {
        // Built with the openings on top; turning the axes round keeps the faces outward.
        let turn = front.map(f64::signum);
        let (lo, hi) = match turn {
            Some(k) => {
                let (a, b) = ([k * min[0], k * min[1]], [k * max[0], k * max[1]]);
                (
                    [a[1].min(b[1]), min[2], a[0].min(b[0])],
                    [a[1].max(b[1]), max[2], a[0].max(b[0])],
                )
            }
            None => (min, max),
        };
        let mut s = Solid::cuboid(name, color, material, lo, hi);
        let top = hi[2];
        let mut holes = Vec::with_capacity(openings.len());
        for at in openings {
            let start = s.vertices.len() as u32;
            for (size, z) in levels {
                let [h, k] = size.map(|v| v / 2.0);
                for [x, y] in [[-h, -k], [h, -k], [h, k], [-h, k]] {
                    let along = turn.unwrap_or(1.0) * at[0];
                    s.vertices.push([along + x, at[1] + y, top - z]);
                }
            }
            holes.push((0..4).rev().map(|i| start + i).collect());
            let last = 4 * (levels.len() as u32).saturating_sub(1);
            for k in (start..start + last).step_by(4) {
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    // Seen from inside the opening.
                    s.faces.push(vec![k + i, k + j, k + 4 + j, k + 4 + i]);
                }
            }
            s.faces.push((0..4).map(|i| start + last + i).collect());
        }
        let lid = (0..s.faces.len()).find(|&i| s.face_normal(&s.faces[i])[2] > 0.5);
        if let Some(i) = lid {
            s.holes.resize(i + 1, Vec::new());
            s.holes[i] = holes;
        }
        if let Some(k) = turn {
            for v in &mut s.vertices {
                *v = [k * v[2], k * v[0], v[1]];
            }
        }
        s
    }

    /// Leaves out the vertices of no face.
    pub(crate) fn drop_unused(&mut self) {
        let mut to: HashMap<u32, u32> = HashMap::new();
        let mut kept = Vec::new();
        for l in (self.faces.iter_mut()).chain(self.holes.iter_mut().flatten()) {
            for i in l {
                *i = *to.entry(*i).or_insert_with(|| {
                    kept.push(self.vertices[*i as usize]);
                    kept.len() as u32 - 1
                });
            }
        }
        self.vertices = kept;
    }

    /// A planar profile swept along a straight line. The profile is a simple polygon in the
    /// plane spanned by `u` and `v` (unit vectors, `u × v` pointing along the sweep), placed
    /// at `origin`; the sweep runs `length` along `u × v`. A profile without area gives an empty
    /// solid.
    #[expect(
        clippy::too_many_arguments,
        reason = "the look, the profile frame and the sweep"
    )]
    pub fn sweep(
        name: &str,
        color: Rgba,
        material: Material,
        profile: &[[f64; 2]],
        origin: P3,
        u: P3,
        v: P3,
        length: f64,
    ) -> Self {
        let mut ring = profile.to_vec();
        ring.dedup();
        while ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        let area = signed_area(&ring);
        if area < 0.0 {
            ring.reverse();
        }
        let w = cross(u, v);
        let n = ring.len();
        let mut s = Solid::new(name, color, material);
        if n < 3 || area.abs() < 1e-12 {
            return s;
        }
        for k in 0..2 {
            let off = length * f64::from(k);
            for p in &ring {
                s.vertices.push(add(
                    origin,
                    add(scale(u, p[0]), add(scale(v, p[1]), scale(w, off))),
                ));
            }
        }
        // The profile is counter-clockwise about +w: the first cap faces -w.
        s.stack(n, 2);
        s.drop_degenerate();
        s.curves = arcs(&ring)
            .into_iter()
            .map(|a| Curve {
                shape: CurveShape::Cylinder(w),
                center: add(origin, add(scale(u, a.center[0]), scale(v, a.center[1]))),
                radius: a.radius,
                concave: a.concave,
            })
            .collect();
        s
    }

    /// The lead made by [`Self::sweep`] with its level end wider by `by` to each side, as far as
    /// `reach[1]` along `out`, or to where its bend begins if that is nearer. A bend that begins
    /// before `reach[0]` leaves the lead as it is. `out` and `along` are unit vectors.
    #[must_use]
    pub(crate) fn widened(mut self, out: P3, along: P3, by: f64, reach: [f64; 2]) -> Self {
        let least = (self.vertices.iter()).fold(f64::INFINITY, |m, v| m.min(dot(*v, out)));
        let at_end = |v: &P3| dot(*v, out) < least + 1e-9;
        // The flat of the end, and its edges that run out along the level part.
        let ends: Vec<usize> = (0..self.vertices.len())
            .filter(|i| at_end(&self.vertices[*i]))
            .collect();
        let bend = (self.vertices.iter())
            .map(|v| dot(*v, out))
            .filter(|x| *x > least + 1e-9)
            .fold(f64::INFINITY, f64::min);
        let to = reach[1].min(bend - 0.01);
        if ends.len() != 4 || to <= reach[0] {
            return self;
        }
        let mid = ends
            .iter()
            .map(|i| dot(self.vertices[*i], along))
            .sum::<f64>()
            / 4.0;
        // For each corner of the end: the narrow lead's corner at the step, and the wide part's
        // at the step and at the end. The corner of the end itself moves to the step.
        let mut corner = HashMap::new();
        for i in &ends {
            let end = self.vertices[*i];
            let away = scale(along, by * (dot(end, along) - mid).signum());
            let step = add(end, scale(out, to - least));
            let wide = self.vertices.len() as u32;
            self.vertices.extend([add(step, away), add(end, away)]);
            self.vertices[*i] = step;
            corner.insert(*i as u32, [wide, wide + 1]);
        }
        let Some(cap) = (self.faces.iter()).position(|f| f.iter().all(|i| corner.contains_key(i)))
        else {
            return self;
        };
        let ring = self.faces.remove(cap);
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let ([a1, a2], [b1, b2]) = (corner[&a], corner[&b]);
            let (p, q) = (self.vertices[a as usize], self.vertices[b as usize]);
            if (dot(p, along) - dot(q, along)).abs() > 1e-9 {
                // Over or under the lead: the wide part's face meets the narrow one's.
                self.faces.push(vec![b2, a2, a1, a, b, b1]);
            } else {
                // Beside it: the wide part's side, and the step.
                self.faces.push(vec![b2, a2, a1, b1]);
                self.faces.push(vec![b1, a1, a, b]);
            }
        }
        self.faces.push(ring.iter().map(|i| corner[i][1]).collect());
        self
    }

    /// A vertical prism of a convex or simple polygon (counter-clockwise from above).
    pub fn prism(
        name: &str,
        color: Rgba,
        material: Material,
        ring: &[[f64; 2]],
        z0: f64,
        z1: f64,
    ) -> Self {
        let r = counter_clockwise(ring.to_vec());
        let mut s = Self::loft(name, color, material, &[(&r, z0), (&r, z1)]);
        s.curves = upright_arcs(&r, z0).collect();
        s
    }

    /// A vertical prism with holes through it (counter-clockwise from above).
    pub fn plate(
        name: &str,
        color: Rgba,
        material: Material,
        ring: &[[f64; 2]],
        holes: &[Vec<[f64; 2]>],
        z0: f64,
        z1: f64,
    ) -> Self {
        let mut s = Self::prism(name, color, material, ring, z0, z1);
        let level = |s: &Solid, z: f64| {
            let on = |i: &u32| (s.vertices[*i as usize][2] - z).abs() < 1e-9;
            s.faces.iter().position(|f| f.iter().all(on))
        };
        let (Some(bottom), Some(top)) = (level(&s, z0), level(&s, z1)) else {
            return s;
        };
        s.holes.resize(s.faces.len(), Vec::new());
        for hole in holes {
            let n = hole.len() as u32;
            let base = s.vertices.len() as u32;
            s.vertices.extend(hole.iter().map(|p| [p[0], p[1], z0]));
            s.vertices.extend(hole.iter().map(|p| [p[0], p[1], z1]));
            s.holes[bottom].push((base..base + n).collect());
            s.holes[top].push((base + n..base + 2 * n).rev().collect());
            for k in 0..n {
                let next = (k + 1) % n;
                s.faces
                    .push(vec![base + k, base + n + k, base + n + next, base + next]);
            }
            let walls = upright_arcs(hole, z0);
            s.curves.extend(walls.map(|c| Curve { concave: true, ..c }));
        }
        s
    }

    /// One solid of all of the space that `parts` take, with the name and the look of the first. Parts may overlap,
    /// or touch with their faces. `None` when what they make has no closed surface, as parts that meet in an edge only.
    ///
    /// ```
    /// use footprint_tools::model::colors::FERRITE;
    /// use footprint_tools::solid::{Material, Solid};
    ///
    /// let block = |min, max| Solid::cuboid("core", FERRITE, Material::Body, min, max);
    /// let plate = block([0.0; 3], [9.0, 3.0, 1.0]);
    /// let leg = block([0.0, 0.0, 1.0], [2.0, 3.0, 4.0]);
    /// let core = Solid::joined(&[&plate, &leg]).unwrap();
    /// assert!(core.is_closed());
    /// // The side of the leg goes on in that of the plate.
    /// assert_eq!(core.faces.len(), 8);
    /// ```
    pub fn joined(parts: &[&Self]) -> Option<Self> {
        crate::boolean::join(parts)
    }

    /// The solid tilted up by a quarter turn: its Y becomes Z, and its Z points along -Y.
    #[must_use]
    pub fn upright(self) -> Self {
        self.turned_by(|p| [p[0], -p[2], p[1]])
    }

    /// The solid stood on its side: its X becomes Y, its Y becomes Z, and its Z points along X.
    #[must_use]
    pub fn sideways(self) -> Self {
        self.turned_by(|p| [p[2], p[0], p[1]])
    }

    fn turned_by(mut self, turn: impl Fn(P3) -> P3) -> Self {
        for v in &mut self.vertices {
            *v = turn(*v);
        }
        self.exact = self.exact.and_then(|exact| match exact {
            Exact::Sphere { center, radius } => Some(Exact::Sphere {
                center: turn(center),
                radius,
            }),
            // These stand upright, whatever way the solid is turned: its curves tell the rest.
            Exact::TruncatedSphere { .. } | Exact::Cylinder { .. } => None,
        });
        for c in &mut self.curves {
            c.center = turn(c.center);
            match &mut c.shape {
                CurveShape::Cylinder(axis) | CurveShape::Torus { axis, .. } => *axis = turn(*axis),
                CurveShape::Thread { axis, zero, .. } => {
                    (*axis, *zero) = (turn(*axis), turn(*zero));
                }
                CurveShape::Sphere => {}
            }
        }
        for v in self.blends.iter_mut().flatten() {
            *v = turn(*v);
        }
        self
    }

    /// The solid moved by this much, with the surfaces that its facets stand for.
    #[must_use]
    pub fn moved(mut self, by: P3) -> Self {
        for v in &mut self.vertices {
            *v = add(*v, by);
        }
        match &mut self.exact {
            Some(Exact::Sphere { center, .. } | Exact::Cylinder { center, .. }) => {
                *center = add(*center, by);
            }
            Some(Exact::TruncatedSphere { center, z0, z1, .. }) => {
                *center = add(*center, by);
                *z0 += by[2];
                *z1 += by[2];
            }
            None => {}
        }
        for c in &mut self.curves {
            c.center = add(c.center, by);
        }
        // The other point of each is a direction.
        for [at, _] in &mut self.blends {
            *at = add(*at, by);
        }
        self
    }

    /// A flat horizontal surface at height `z` covering a region: polygons, each an outline
    /// with any number of holes (any winding). Each polygon is one upward face with inner
    /// loops, so a letter is a single clean face rather than a stack of pieces.
    pub fn region_face(
        name: &str,
        color: Rgba,
        material: Material,
        polygons: &[Vec<Vec<[f64; 2]>>],
        z: f64,
    ) -> Self {
        let mut s = Solid::new(name, color, material);
        s.sheet = true;
        for polygon in polygons {
            let mut loops = Vec::new();
            for (k, ring) in polygon.iter().enumerate() {
                if ring.len() < 3 {
                    continue;
                }
                let mut r = ring.clone();
                // Outline counter-clockwise from above, holes clockwise.
                if (signed_area(&r) < 0.0) == (k == 0) {
                    r.reverse();
                }
                let base = s.vertices.len() as u32;
                s.vertices.extend(r.iter().map(|p| [p[0], p[1], z]));
                loops.push((base..base + r.len() as u32).collect::<Vec<_>>());
            }
            let mut it = loops.into_iter();
            let Some(outline) = it.next() else { continue };
            s.holes.resize(s.faces.len(), Vec::new());
            s.faces.push(outline);
            s.holes.push(it.collect());
        }
        s
    }

    /// The inner loops of face `i`.
    pub fn face_holes(&self, i: usize) -> &[Vec<u32>] {
        self.holes.get(i).map_or(&[], Vec::as_slice)
    }

    /// Every loop of every face: outlines and holes.
    pub fn loops(&self) -> impl Iterator<Item = &Vec<u32>> {
        self.faces.iter().chain(self.holes.iter().flatten())
    }

    /// Keeps the faces (and their holes) for which `keep` is true.
    pub(crate) fn retain_faces(&mut self, keep: impl Fn(&[u32]) -> bool) {
        let mut holes = std::mem::take(&mut self.holes);
        holes.resize(self.faces.len(), Vec::new());
        let (faces, holes): (Vec<_>, Vec<_>) = std::mem::take(&mut self.faces)
            .into_iter()
            .zip(holes)
            .filter(|(f, _)| keep(f))
            .unzip();
        self.faces = faces;
        self.holes = if holes.iter().all(Vec::is_empty) {
            Vec::new()
        } else {
            holes
        };
    }

    /// Removes repeated vertices inside faces (a zero inset makes two sections coincide).
    pub(crate) fn drop_degenerate(&mut self) {
        let verts = &self.vertices;
        for f in &mut self.faces {
            // Exact equality: the vertices are copies of one computed point.
            let same = |a: u32, b: u32| {
                verts[a as usize].map(f64::to_bits) == verts[b as usize].map(f64::to_bits)
            };
            f.dedup_by(|a, b| same(*a, *b));
            while let (Some(&first), Some(&last)) = (f.first(), f.last()) {
                if f.len() > 1 && same(first, last) {
                    f.pop();
                } else {
                    break;
                }
            }
        }
        let verts = std::mem::take(&mut self.vertices);
        self.retain_faces(|f| f.len() >= 3 && polygon_area3(&verts, f) > 1e-12);
        self.vertices = verts;
        self.merge_vertices();
    }

    /// Welds vertices at the same position so every edge is shared by exactly two faces.
    pub fn merge_vertices(&mut self) {
        let key = |p: &P3| [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
        // The first vertex at the position of each. Sorting is faster here than a hash map.
        let mut sorted: Vec<([u64; 3], usize)> = self.vertices.iter().map(key).zip(0..).collect();
        sorted.sort_unstable();
        let mut first = vec![0; self.vertices.len()];
        for same in sorted.chunk_by(|a, b| a.0 == b.0) {
            for (_, i) in same {
                first[*i] = same[0].1;
            }
        }
        let mut remap: Vec<u32> = Vec::with_capacity(self.vertices.len());
        let mut out = Vec::new();
        for (i, p) in self.vertices.iter().enumerate() {
            if first[i] == i {
                remap.push(out.len() as u32);
                out.push(*p);
            } else {
                remap.push(remap[first[i]]);
            }
        }
        for f in self.faces.iter_mut().chain(self.holes.iter_mut().flatten()) {
            for i in f.iter_mut() {
                *i = remap[*i as usize];
            }
            f.dedup();
            if f.len() > 1 && f.first() == f.last() {
                f.pop();
            }
        }
        for h in &mut self.holes {
            h.retain(|l| l.len() >= 3);
        }
        self.retain_faces(|f| f.len() >= 3);
        self.vertices = out;
    }

    /// Face normal (unit, outward).
    pub fn face_normal(&self, face: &[u32]) -> P3 {
        normalize(newell(&self.vertices, face))
    }

    /// The area of a face.
    pub fn face_area(&self, face: &[u32]) -> f64 {
        polygon_area3(&self.vertices, face)
    }

    /// The curve that face `i` is a facet of, as an index into `curves`: all its corners lie
    /// on the surface and it faces the same way.
    pub fn face_curve(&self, i: usize) -> Option<usize> {
        self.curve_of(i, self.face_normal(&self.faces[i]))
    }

    /// [`Self::face_curve`] for a face with the normal `n`.
    fn curve_of(&self, i: usize, n: P3) -> Option<usize> {
        let f = &self.faces[i];
        self.curves.iter().position(|c| {
            // The flat end that a torus runs into has its corners on it, and its normal there.
            if let CurveShape::Torus { axis, .. } = c.shape
                && dot(axis, n).abs() > 1.0 - 1e-9
            {
                return false;
            }
            let least = if matches!(c.shape, CurveShape::Sphere) {
                SPHERE_FACET
            } else {
                FACET
            };
            // A thread that a cone cuts has points on the facets, not on the surface.
            let off = if matches!(c.shape, CurveShape::Thread { .. }) {
                CHORD * c.radius
            } else {
                1e-6
            };
            f.iter().all(|&k| {
                let p = self.vertices[k as usize];
                let d = c.radial(p);
                (dot(d, d).sqrt() - c.radius).abs() < off && dot(c.normal(p), n) > least
            })
        })
    }

    /// The normal of a smooth surface at `p` for a facet with the normal `flat`.
    fn blend(&self, p: P3, flat: P3) -> Option<P3> {
        let near = |q: P3| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-9);
        (self.blends.iter())
            .find(|[at, normal]| near(*at) && dot(*normal, flat) > BLENDED)
            .map(|[_, normal]| *normal)
    }

    /// Whether face `i`, with the normal `flat`, is a facet of a surface that [`Self::blends`] describes.
    pub(crate) fn is_blended(&self, i: usize, flat: P3) -> bool {
        let smooth = |k: &u32| self.blend(self.vertices[*k as usize], flat).is_some();
        !self.blends.is_empty() && self.faces[i].iter().all(smooth)
    }

    /// Whether face `i`, with the normal `flat`, stands for a part of a curved surface, or blends into one.
    pub(crate) fn is_curved(&self, i: usize, flat: P3) -> bool {
        self.curve_of(i, flat).is_some() || self.is_blended(i, flat)
    }

    /// The normal of face `i` at a point on it: the curve's for a facet of one, or that of the smooth
    /// surface it is part of.
    pub fn shading(&self, i: usize) -> impl Fn(P3) -> P3 + '_ {
        self.shading_of(i, self.face_normal(&self.faces[i]))
    }

    /// [`Self::shading`] of a face with the normal `flat`.
    fn shading_of(&self, i: usize, flat: P3) -> impl Fn(P3) -> P3 + '_ {
        let curve = self.curve_of(i, flat).map(|c| self.curves[c]);
        let blended = curve.is_none() && self.is_blended(i, flat);
        move |p| match curve {
            Some(c) => c.normal(p),
            None if blended => self.blend(p, flat).unwrap_or(flat),
            None => flat,
        }
    }

    /// Bounding box.
    pub fn bounds(&self) -> (P3, P3) {
        crate::area::bounds(&self.vertices).into()
    }

    /// Enclosed volume (divergence theorem), positive for an outward-oriented shell.
    pub fn volume(&self) -> f64 {
        self.volume_in(self.loops())
    }

    /// The volume that some of its loops enclose.
    pub(crate) fn volume_in<'a>(&self, loops: impl Iterator<Item = &'a Vec<u32>>) -> f64 {
        let mut v = 0.0;
        for f in loops.filter(|f| f.len() >= 3) {
            let a = self.vertices[f[0] as usize];
            for i in 1..f.len() - 1 {
                let b = self.vertices[f[i] as usize];
                let c = self.vertices[f[i + 1] as usize];
                v += dot(a, cross(b, c)) / 6.0;
            }
        }
        v
    }

    /// Whether every edge is used once in each direction (a closed, oriented 2-manifold).
    pub fn is_closed(&self) -> bool {
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for f in self.loops() {
            edges.extend((0..f.len()).map(|i| (f[i], f[(i + 1) % f.len()])));
        }
        edges.sort_unstable();
        edges.windows(2).all(|w| w[0] != w[1])
            && (edges.iter()).all(|&(a, b)| edges.binary_search(&(b, a)).is_ok())
    }

    /// The faces triangulated: flat faces with their own normal, facets of a curve with the
    /// curve's, so that light runs smoothly over them and into the flat faces beside them.
    pub fn mesh(&self) -> Mesh {
        let mut m = Mesh::default();
        let mut earcut = earcut::Earcut::new();
        for (fi, face) in self.faces.iter().enumerate() {
            let flat = self.face_normal(face);
            let normal = self.shading_of(fi, flat);
            let base = m.positions.len() as u32;
            let corners = self.face_corners(fi);
            for &i in &corners {
                let p = self.vertices[i as usize];
                m.positions.push([p[0] as f32, p[1] as f32, p[2] as f32]);
                m.normals.push(normal(p).map(|v| v as f32));
            }
            for t in self.triangles_of(fi, &corners, flat, &mut earcut) {
                m.indices.extend(t.iter().map(|&k| base + k));
            }
        }
        m
    }

    /// The corners of face `i`: its outline, then each hole.
    fn face_corners(&self, i: usize) -> Vec<u32> {
        let mut c = self.faces[i].clone();
        for h in self.face_holes(i) {
            c.extend(h);
        }
        c
    }

    /// Triangles of face `i` with the normal `n`, as positions in its [corners](Self::face_corners).
    fn triangles_of(
        &self,
        i: usize,
        corners: &[u32],
        n: P3,
        earcut: &mut earcut::Earcut<f64>,
    ) -> Vec<[u32; 3]> {
        let holes = self.face_holes(i);
        let (u, w) = plane_axes(n);
        let data = corners.iter().map(|&k| {
            let p = self.vertices[k as usize];
            [dot(p, u), dot(p, w)]
        });
        let mut starts = Vec::with_capacity(holes.len());
        let mut at = self.faces[i].len() as u32;
        for h in holes {
            starts.push(at);
            at += h.len() as u32;
        }
        let mut tris: Vec<u32> = Vec::new();
        earcut.earcut(data, &starts, &mut tris);
        let mut out: Vec<[u32; 3]> = tris.as_chunks::<3>().0.to_vec();
        // Those whose corners are all in line are nothing.
        let area = |t: &[u32; 3]| {
            let [p, q, r] = t.map(|k| self.vertices[corners[k as usize] as usize]);
            let (a, b) = (sub(q, p), sub(r, p));
            let turn = cross(a, b);
            (dot(turn, turn), dot(a, a).max(dot(b, b)))
        };
        out.retain(|t| matches!(area(t), (turn, long) if turn > 1e-12 * long));
        // Earcut winds as it likes: make each triangle counter-clockwise about `n`.
        let pos = |k: u32| self.vertices[corners[k as usize] as usize];
        for t in &mut out {
            if dot(
                cross(sub(pos(t[1]), pos(t[0])), sub(pos(t[2]), pos(t[0]))),
                n,
            ) < 0.0
            {
                t.swap(1, 2);
            }
        }
        if out.len() + 2 < corners.len() + 2 * holes.len() {
            self.split_at_skipped(i, corners, &mut out);
        }
        out
    }

    /// Earcut leaves out corners that are in line with others. The triangles beside them, of corners of
    /// face `i`, are split there, so that every edge of the face is one of a triangle.
    fn split_at_skipped(&self, i: usize, corners: &[u32], triangles: &mut Vec<[u32; 3]>) {
        let sides = |l: &[u32]| -> Vec<(u32, u32)> {
            let next = l.iter().cycle().skip(1);
            l.iter().copied().zip(next.copied()).collect()
        };
        let rings = std::iter::once(&self.faces[i]).chain(self.face_holes(i));
        let border: HashSet<(u32, u32)> = rings.flat_map(|r| sides(r)).collect();
        let vertex = |k: u32| corners[k as usize];
        let of = |t: &[u32; 3]| sides(&t.map(vertex));
        let mut edges: HashSet<(u32, u32)> = triangles.iter().flat_map(of).collect();
        // Every split adds a triangle, and there are no more of them than corners.
        let mut at = 0;
        while let Some(&t) = triangles
            .get(at)
            .filter(|_| triangles.len() < 3 * corners.len())
        {
            let turned = [t, [t[1], t[2], t[0]], [t[2], t[0], t[1]]];
            let split = turned.into_iter().find_map(|[a, b, c]| {
                let edge = (vertex(a), vertex(b));
                if border.contains(&edge) || edges.contains(&(edge.1, edge.0)) {
                    return None;
                }
                let [p, q] = [edge.0, edge.1].map(|k| self.vertices[k as usize]);
                let way = sub(q, p);
                let between = (0..).zip(corners).filter_map(|(m, k)| {
                    let to = sub(self.vertices[*k as usize], p);
                    let share = dot(to, way) / dot(way, way);
                    let off = sub(to, scale(way, share));
                    let on = *k != edge.0 && *k != edge.1 && dot(off, off) < 1e-11;
                    (on && share > 0.0 && share < 1.0).then_some((share, m))
                });
                let (_, m) = between.min_by(|a, b| a.0.total_cmp(&b.0))?;
                Some([[a, m, c], [m, b, c]])
            });
            let Some([one, other]) = split else {
                at += 1;
                continue;
            };
            for edge in of(&t) {
                edges.remove(&edge);
            }
            edges.extend([one, other].iter().flat_map(of));
            triangles[at] = one;
            triangles.push(other);
        }
    }

    /// Triangles of face `i` as vertex indices (faces with holes need them in formats that
    /// cannot hold inner loops).
    pub fn face_triangles(&self, i: usize) -> Vec<[u32; 3]> {
        let corners = self.face_corners(i);
        let normal = self.face_normal(&self.faces[i]);
        self.triangles_of(i, &corners, normal, &mut earcut::Earcut::new())
            .into_iter()
            .map(|t| t.map(|k| corners[k as usize]))
            .collect()
    }
}

/// Signed area of a 2D ring, positive counter-clockwise.
pub fn signed_area(ring: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a / 2.0
}

/// A ring that runs counter-clockwise, whichever way it did.
pub(crate) fn counter_clockwise(mut ring: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// The walls that the arcs of an outline are between two heights, from `z0` up.
fn upright_arcs(ring: &[[f64; 2]], z0: f64) -> impl Iterator<Item = Curve> {
    arcs(ring).into_iter().map(move |a| Curve {
        shape: CurveShape::Cylinder([0.0, 0.0, 1.0]),
        center: [a.center[0], a.center[1], z0],
        radius: a.radius,
        concave: a.concave,
    })
}

fn polygon_area3(v: &[P3], f: &[u32]) -> f64 {
    let n = newell(v, f);
    dot(n, n).sqrt() / 2.0
}

fn newell(v: &[P3], f: &[u32]) -> P3 {
    let mut n = [0.0; 3];
    for i in 0..f.len() {
        let a = v[f[i] as usize];
        let b = v[f[(i + 1) % f.len()] as usize];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Two unit vectors spanning the plane normal to `n`, right-handed about `n`.
pub(crate) fn plane_axes(n: P3) -> (P3, P3) {
    let a = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize(cross(a, n));
    (u, cross(n, u))
}

/// `a + b`.
pub fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
/// `a - b`.
pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// `k a`.
pub fn scale(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
/// Dot product.
pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// Cross product.
pub fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// Unit vector (zero stays zero).
pub fn normalize(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_counter_clockwise_whichever_way_it_came() {
        let ring = vec![[0.0, 0.0], [2.0, 0.0], [0.0, 1.0]];
        assert_eq!(counter_clockwise(ring.clone()), ring);
        let turned = ring.iter().rev().copied().collect();
        assert_eq!(counter_clockwise(turned), ring);
    }

    const C: Rgba = [0.5, 0.5, 0.5, 1.0];

    #[test]
    fn welded_vertices_keep_the_order_of_the_first_of_each() {
        let mut s = Solid::cuboid("a", [0.5; 4], Material::Body, [0.0; 3], [1.0; 3]);
        assert!(s.is_closed());
        let (vertices, faces) = (s.vertices.clone(), s.faces.clone());
        // Each face with vertices of its own is open until they are welded.
        s.vertices = (faces.iter().flatten())
            .map(|k| vertices[*k as usize])
            .collect();
        s.faces = (0..6).map(|f| (4 * f..4 * f + 4).collect()).collect();
        assert!(!s.is_closed());
        let mut first: Vec<P3> = Vec::new();
        for p in &s.vertices {
            if !first.contains(p) {
                first.push(*p);
            }
        }
        s.merge_vertices();
        assert!(s.is_closed());
        assert_eq!(s.vertices, first);
        // An edge used twice in one direction is no closed surface.
        s.faces.push(s.faces[0].clone());
        assert!(!s.is_closed());
    }

    #[test]
    fn rounded_bar_is_closed_and_keeps_its_size() {
        let (min, max) = ([-1.0, -0.6, 0.0], [-0.6, 0.6, 0.5]);
        for ends in [[true, false], [false, true], [false, false], [true, true]] {
            let s = Solid::rounded_bar("c", [1.0; 4], Material::Metal, min, max, 0.06, ends);
            assert!(s.is_closed(), "{ends:?}");
            let (lo, hi) = s.bounds();
            for k in 0..3 {
                assert!((lo[k] - min[k]).abs() < 1e-9 && (hi[k] - max[k]).abs() < 1e-9);
            }
            // A little less than the box.
            assert!(s.volume() < 0.24 && s.volume() > 0.225, "{}", s.volume());
        }
    }

    #[test]
    fn primitives_are_closed_and_outward() {
        let b = Solid::cuboid("b", C, Material::Body, [0.0; 3], [1.0, 2.0, 3.0]);
        assert!(b.is_closed());
        assert!((b.volume() - 6.0).abs() < 1e-9);
        let t = Solid::truncated_sphere("t", C, Material::Metal, [0.0; 3], 1.0, (-0.8, 0.7), 16, 6);
        assert!(t.is_closed() && t.volume() > 0.0);
        let c = Solid::cylinder("c", C, Material::Marking, [0.0; 3], 1.0, 0.1, 24);
        assert!(c.is_closed() && (c.volume() - 0.1 * std::f64::consts::PI).abs() < 0.01);
        let l = Solid::sweep(
            "l",
            C,
            Material::Metal,
            &[
                [0.0, 0.0],
                [2.0, 0.0],
                [2.0, 1.0],
                [1.0, 1.0],
                [1.0, 2.0],
                [0.0, 2.0],
            ],
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            0.5,
        );
        assert!(l.is_closed());
        assert!((l.volume().abs() - 1.5).abs() < 1e-9);
        assert!(l.volume() > 0.0);
        let mesh = l.mesh();
        assert_eq!(mesh.indices.len() / 3, 2 * 4 + 6 * 2);
    }

    #[test]
    fn region_face_keeps_holes_in_one_face() {
        let outer = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let hole = vec![[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0]];
        let s = Solid::region_face("w", [1.0; 4], Material::Marking, &[vec![outer, hole]], 0.5);
        assert!(s.sheet);
        assert_eq!(s.faces.len(), 1);
        assert_eq!(s.loops().count(), 2);
        assert!(s.face_normal(&s.faces[0])[2] > 0.99);
        let m = s.mesh();
        let mut area = 0.0;
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|k| m.positions[k as usize].map(f64::from));
            let n = cross(sub(b, a), sub(c, a));
            assert!(n[2] > 0.0, "triangle faces down");
            area += n[2] / 2.0;
        }
        assert!((area - 12.0).abs() < 1e-6, "{area}");
    }

    #[test]
    fn loft_with_draft_is_closed() {
        let a = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let b = [[-0.9, -0.9], [0.9, -0.9], [0.9, 0.9], [-0.9, 0.9]];
        let s = Solid::loft("b", C, Material::Body, &[(&b, 0.0), (&a, 0.5), (&b, 1.0)]);
        assert!(s.is_closed());
        assert!(s.volume() > 0.0);
        // Nothing to loft, or rings that do not go together: nothing comes out.
        for sections in [&[][..], &[(&a[..], 0.0), (&b[..3], 1.0)]] {
            let s = Solid::loft("b", C, Material::Body, sections);
            assert!(s.vertices.is_empty() && s.faces.is_empty());
        }
    }

    #[test]
    fn curves_shade_smoothly_and_flats_stay_flat() {
        let look = ([0.8; 4], Material::Metal);
        let bar = Solid::rounded_bar(
            "cap",
            look.0,
            look.1,
            [0.0; 3],
            [1.0, 2.0, 1.0],
            0.1,
            [true, true],
        );
        let flats = (0..bar.faces.len())
            .filter(|i| bar.face_curve(*i).is_none())
            .count();
        assert_eq!(flats, 6);
        // Wherever faces meet, their normals agree: the bar has no hard edge left.
        let m = bar.mesh();
        let mut at: HashMap<[u32; 3], [f32; 3]> = HashMap::new();
        for (p, n) in m.positions.iter().zip(&m.normals) {
            let first = *at.entry(p.map(f32::to_bits)).or_insert(*n);
            let off = (0..3).map(|k| (first[k] - n[k]).abs()).fold(0.0, f32::max);
            assert!(off < 1e-4, "{p:?}: {first:?} and {n:?}");
        }
    }
}
