//! What of a model can be seen, for the formats that only draw it: the faces that lie inside
//! other solids, such as the ends of leads in a body, are left out or cut back to the surface.

use std::collections::BTreeMap;

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::OutlineStyle;

use crate::inside::{INSULATOR, is_core};
use crate::model::Model;
use crate::solid::{Material, Solid, add, cross, dot, plane_axes, scale, signed_area};

type P2 = [f64; 2];
type P3 = [f64; 3];
/// Outlines with their holes.
type Shapes = Vec<Vec<Vec<P2>>>;

/// How far over a face something must be to cover it: a face against another solid is covered.
const OVER: f64 = 1.3e-4;
/// How far a face that is cut back still reaches into what covers it, so that no gap shows.
const OVERLAP: f64 = 0.003;
/// Slivers up to this many square millimetres are nothing to see.
const SLIVER: f64 = 1e-5;
/// A face that more solids than this may touch stays whole: it is the side of a body that all
/// leads go through, which takes more triangles with a hole for each. It bounds the time, too.
const MOST: usize = 16;

/// The solids of a model without the faces, or the parts of them, that are inside other solids.
/// They are no longer closed. Clear solids and ink cover nothing.
pub(crate) fn visible(model: &Model) -> Vec<Solid> {
    let boxes: Vec<(P3, P3)> = model.solids.iter().map(Solid::bounds).collect();
    let covers: Vec<bool> = (model.solids.iter())
        .map(|s| s.color[3] >= 1.0 && !s.sheet && s.is_closed())
        .collect();
    let mut all = Vec::with_capacity(model.solids.len());
    for (i, s) in model.solids.iter().enumerate() {
        let near: Vec<&Solid> = (0..model.solids.len())
            .filter(|&k| k != i && covers[k] && touch(boxes[i], boxes[k]))
            .map(|k| &model.solids[k])
            .collect();
        let s = if near.is_empty() {
            s.clone()
        } else {
            uncovered(s, &near)
        };
        if !s.faces.is_empty() {
            all.push(s);
        }
    }
    all
}

/// The solids of a model, but for the walls of what is hollow in its bodies: seen through a body, a wall
/// and the metal against it would be two surfaces in one place.
pub(crate) fn without_walls(model: &Model) -> Vec<Solid> {
    let boxes: Vec<(P3, P3)> = model.solids.iter().map(Solid::bounds).collect();
    let bodies = model.solids.iter().map(|s| {
        if s.sheet
            || is_core(s)
            || s.name == INSULATOR
            || !matches!(s.material, Material::Body | Material::Substrate)
        {
            return s.clone();
        }
        let others: Vec<(&Solid, (P3, P3))> = (model.solids.iter().zip(boxes.iter().copied()))
            .filter(|(o, _)| o.material == Material::Metal || is_core(o))
            .collect();
        let mut out = s.clone();
        out.faces.clear();
        out.holes.clear();
        for (f, face) in s.faces.iter().enumerate() {
            let around = bounds(face.iter().map(|&k| s.vertices[k as usize]));
            let near: Vec<_> = (others.iter())
                .filter(|(_, own)| touch(around, *own))
                .collect();
            let plane = Plane::of(s, face);
            // The balls under a substrate do not cover it, and with a thousand of them the exact
            // answer takes seconds.
            let most: f64 = near.iter().map(|(_, own)| plane.shadow(*own)).sum();
            let holes: f64 = s.face_holes(f).iter().map(|h| s.face_area(h)).sum();
            if most < 0.99 * (s.face_area(face) - holes)
                || !plane.is_covered(s, f, near.iter().map(|(o, _)| *o))
            {
                push(&mut out, face.clone(), s.face_holes(f).to_vec());
            }
        }
        if out.faces.len() < s.faces.len() {
            out.exact = None;
            out.drop_unused();
        }
        out
    });
    bodies.filter(|s| !s.faces.is_empty()).collect()
}

fn touch((a0, a1): (P3, P3), (b0, b1): (P3, P3)) -> bool {
    (0..3).all(|k| a0[k] <= b1[k] + OVER && b0[k] <= a1[k] + OVER)
}

/// A solid without what the others cover of it.
fn uncovered(s: &Solid, others: &[&Solid]) -> Solid {
    let boxes: Vec<(P3, P3)> = others.iter().map(|o| o.bounds()).collect();
    let mut out = s.clone();
    out.faces.clear();
    out.holes.clear();
    let mut changed = false;
    for (i, face) in s.faces.iter().enumerate() {
        let plane = Plane::of(s, face);
        let around = bounds(face.iter().map(|&k| s.vertices[k as usize]));
        let mut near = Vec::new();
        for (o, own) in others.iter().zip(&boxes) {
            if touch(around, *own) {
                near.push(*o);
            }
        }
        let covered: Vec<Vec<Vec<P2>>> = if near.len() > MOST {
            Vec::new()
        } else {
            let sections = near.iter().map(|o| plane.section(o));
            sections.filter(|rings| !rings.is_empty()).collect()
        };
        let kept = if covered.is_empty() {
            None
        } else {
            plane.kept(s, i, &covered)
        };
        match kept {
            None => push(&mut out, face.clone(), s.face_holes(i).to_vec()),
            Some(shapes) => {
                changed = true;
                for shape in shapes {
                    let mut loops = shape.into_iter().map(|ring| {
                        let base = out.vertices.len() as u32;
                        out.vertices.extend(ring.iter().map(|p| plane.lift(*p)));
                        (base..base + ring.len() as u32).collect::<Vec<u32>>()
                    });
                    if let Some(outline) = loops.next() {
                        let holes = loops.collect();
                        push(&mut out, outline, holes);
                    }
                }
            }
        }
    }
    if changed {
        out.exact = None;
        out.drop_unused();
    }
    out
}

fn push(s: &mut Solid, outline: Vec<u32>, holes: Vec<Vec<u32>>) {
    if !holes.is_empty() {
        s.holes.resize(s.faces.len(), Vec::new());
        s.holes.push(holes);
    }
    s.faces.push(outline);
}

fn bounds(points: impl Iterator<Item = P3>) -> (P3, P3) {
    points.fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                [0, 1, 2].map(|k| lo[k].min(p[k])),
                [0, 1, 2].map(|k| hi[k].max(p[k])),
            )
        },
    )
}

/// The plane of a face, with axes in it such that the face is counter-clockwise.
struct Plane {
    u: P3,
    v: P3,
    normal: P3,
    /// Its distance from the origin along the normal.
    at: f64,
}

impl Plane {
    fn of(s: &Solid, face: &[u32]) -> Self {
        let normal = s.face_normal(face);
        let (u, v) = plane_axes(normal);
        let sum: f64 = (face.iter())
            .map(|&k| dot(s.vertices[k as usize], normal))
            .sum();
        Plane {
            u,
            v,
            normal,
            at: sum / face.len() as f64,
        }
    }

    /// The area of a box seen along the normal: no solid in it covers more of the plane.
    fn shadow(&self, (lo, hi): (P3, P3)) -> f64 {
        let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
        (0..3)
            .map(|k| self.normal[k].abs() * size[(k + 1) % 3] * size[(k + 2) % 3])
            .sum()
    }

    fn flat(&self, p: P3) -> P2 {
        [dot(p, self.u), dot(p, self.v)]
    }

    fn lift(&self, [a, b]: P2) -> P3 {
        add(
            add(scale(self.u, a), scale(self.v, b)),
            scale(self.normal, self.at),
        )
    }

    /// The outlines of a closed solid just over the plane, counter-clockwise, and clockwise around
    /// what is hollow.
    fn section(&self, s: &Solid) -> Vec<Vec<P2>> {
        let level = self.at + OVER;
        let height: Vec<f64> = (s.vertices.iter())
            .map(|p| dot(*p, self.normal) - level)
            .collect();
        if height.iter().all(|h| *h >= 0.0) || height.iter().all(|h| *h < 0.0) {
            return Vec::new();
        }
        // Each edge through the plane is that of two faces: the way over one of them ends in it and
        // the way over the other starts there.
        let mut next: BTreeMap<(u32, u32), (u32, u32)> = BTreeMap::new();
        let point = |(a, b): (u32, u32)| {
            let (h, k) = (height[a as usize], height[b as usize]);
            let share = h / (h - k);
            let [p, q] = [a, b].map(|i| s.vertices[i as usize]);
            self.flat([0, 1, 2].map(|k| p[k] + share * (q[k] - p[k])))
        };
        for (i, face) in s.faces.iter().enumerate() {
            let mut through: Vec<(u32, u32)> = Vec::new();
            for ring in std::iter::once(face).chain(s.face_holes(i)) {
                for (k, &a) in ring.iter().enumerate() {
                    let b = ring[(k + 1) % ring.len()];
                    if (height[a as usize] < 0.0) != (height[b as usize] < 0.0) {
                        through.push((a.min(b), a.max(b)));
                    }
                }
            }
            if through.is_empty() {
                continue;
            }
            // With the solid on the left.
            let way = self.flat(cross(self.normal, s.face_normal(face)));
            let along = |e: &(u32, u32)| {
                let p = point(*e);
                p[0] * way[0] + p[1] * way[1]
            };
            through.sort_by(|a, b| along(a).total_cmp(&along(b)));
            next.extend(through.as_chunks::<2>().0.iter().map(|[a, b]| (*a, *b)));
        }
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

    /// Whether some solids together lie against all of face `i`.
    fn is_covered<'a>(&self, s: &Solid, i: usize, by: impl Iterator<Item = &'a Solid>) -> bool {
        let flat = |ring: &Vec<u32>| -> Vec<P2> {
            let points = ring.iter().map(|&k| self.flat(s.vertices[k as usize]));
            points.collect()
        };
        let rings = std::iter::once(&s.faces[i]).chain(s.face_holes(i));
        let mut left: Shapes = vec![rings.map(flat).collect()];
        for other in by {
            let rings = self.section(other);
            if !rings.is_empty() {
                left = left.overlay(&rings, OverlayRule::Difference, FillRule::NonZero);
                left.retain(|shape| shape.iter().map(|r| signed_area(r)).sum::<f64>() > SLIVER);
            }
            if left.is_empty() {
                return true;
            }
        }
        false
    }

    /// What is left of face `i` without the covered areas: nothing, or less of it in no more
    /// triangles. `None` when the face is to stay as it is.
    fn kept(&self, s: &Solid, i: usize, covered: &[Vec<Vec<P2>>]) -> Option<Shapes> {
        let flat = |ring: &Vec<u32>| -> Vec<P2> {
            let points = ring.iter().map(|&k| self.flat(s.vertices[k as usize]));
            points.collect()
        };
        let whole: Vec<Vec<P2>> = std::iter::once(&s.faces[i])
            .chain(s.face_holes(i))
            .map(flat)
            .collect();
        let area =
            |shapes: &Shapes| -> f64 { shapes.iter().flatten().map(|r| signed_area(r)).sum() };
        // One after the other: many outlines that nearly coincide take very long together.
        let mut left: Shapes = vec![whole.clone()];
        for rings in covered {
            left = left.overlay(rings, OverlayRule::Difference, FillRule::NonZero);
            left.retain(|shape| shape.iter().map(|r| signed_area(r)).sum::<f64>() > SLIVER);
            if left.is_empty() {
                break;
            }
        }
        if left.is_empty() {
            return Some(left);
        }
        let full: f64 = whole.iter().map(|r| signed_area(r)).sum();
        if full - area(&left) < SLIVER {
            return None;
        }
        let grown = left.outline(&OutlineStyle::new(OVERLAP));
        let left: Shapes = grown.overlay(&whole, OverlayRule::Intersect, FillRule::NonZero);
        let triangles = |rings: &[Vec<P2>]| {
            let corners: usize = rings.iter().map(Vec::len).sum();
            corners + 2 * rings.len() - 4
        };
        let count: usize = left.iter().map(|shape| triangles(shape)).sum();
        if count > triangles(&whole) {
            return None;
        }
        if s.is_blended(i) {
            return None;
        }
        // A facet whose new corners leave its curve would lose its smooth shading.
        if let Some(c) = s.face_curve(i) {
            let on_it = |p: &P2| {
                let d = s.curves[c].radial(self.lift(*p));
                (dot(d, d).sqrt() - s.curves[c].radius).abs() < 1e-6
            };
            if !left.iter().flatten().flatten().all(on_it) {
                return None;
            }
        }
        Some(left)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::inside::DIE;
    use crate::solid::{normalize, sub};
    use crate::{Pick, Spec, generate, jedec};

    fn block(name: &str, alpha: f32, lo: P3, hi: P3) -> Solid {
        Solid::cuboid(name, [0.5, 0.5, 0.5, alpha], Material::Body, lo, hi)
    }

    fn seen(solids: Vec<Solid>) -> Vec<Solid> {
        visible(&Model {
            solids,
            markings: Vec::new(),
        })
    }

    fn area(s: &Solid) -> f64 {
        s.faces.iter().map(|f| s.face_area(f)).sum()
    }

    /// A lead of 1 x 1 that ends 2 inside a body of 10.
    fn lead_and_body(alpha: f32) -> Vec<Solid> {
        vec![
            block("lead", 1.0, [3.0, -0.5, 0.0], [8.0, 0.5, 1.0]),
            block("body", alpha, [-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
        ]
    }

    #[test]
    fn a_lead_ends_where_it_goes_into_the_body() {
        let made = seen(lead_and_body(1.0));
        assert_eq!(made[0].faces.len(), 5);
        let least = made[0].bounds().0[0];
        assert!((least - (5.0 - OVERLAP)).abs() < 1e-6, "{least}");
        assert!((area(&made[0]) - (4.0 * (3.0 + OVERLAP) + 1.0)).abs() < 1e-5);
        // A hole in its side would take more triangles than it saves.
        assert_eq!(made[1].faces.len(), 6);
    }

    /// FP-COMP-7.3
    #[test]
    fn a_body_has_no_wall_where_the_die_is() {
        let body = block("body", 1.0, [0.0; 3], [4.0; 3]);
        let die = block(DIE, 1.0, [1.0; 3], [2.0; 3]);
        let hollow = crate::boolean::cut(&body, &[&die]).expect("closed");
        assert_eq!(hollow.faces.len(), 12);
        let model = Model {
            solids: vec![hollow, die.clone()],
            markings: Vec::new(),
        };
        let made = without_walls(&model);
        assert_eq!((made[0].faces.len(), &made[1]), (6, &die));
        assert_eq!(made[0].bounds(), body.bounds());
    }

    #[test]
    fn clear_bodies_hide_nothing() {
        assert_eq!(seen(lead_and_body(0.4)), lead_and_body(0.4));
    }

    #[test]
    fn faces_against_each_other_and_parts_inside_are_gone() {
        let made = seen(vec![
            block("left", 1.0, [0.0; 3], [1.0; 3]),
            block("right", 1.0, [1.0, 0.0, 0.0], [2.0, 1.0, 1.0]),
            block("inner", 1.0, [0.2; 3], [0.8; 3]),
        ]);
        let names: Vec<&str> = made.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["left", "right"]);
        assert!(made.iter().all(|s| s.faces.len() == 5));
    }

    fn triangles(solids: &[Solid]) -> usize {
        let of = |s: &Solid| {
            (0..s.faces.len())
                .map(|i| s.face_triangles(i).len())
                .sum::<usize>()
        };
        solids.iter().map(of).sum()
    }

    /// How far a ray goes before it meets one of the triangles, 1e9 where it meets none.
    fn reach(all: &[[P3; 3]], from: P3, way: P3) -> f64 {
        let mut least = 1e9;
        for [a, b, c] in all {
            let (e, f) = (sub(*b, *a), sub(*c, *a));
            let p = cross(way, f);
            let det = dot(e, p);
            if det.abs() < 1e-12 {
                continue;
            }
            let t = sub(from, *a);
            let u = dot(t, p) / det;
            let q = cross(t, e);
            let v = dot(way, q) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                least = f64::min(least, dot(f, q) / det);
            }
        }
        least
    }

    /// FP-FILE-1.8: no outline takes more triangles than its closed solids.
    #[test]
    fn no_outline_grows() {
        let (mut before, mut after) = (0, 0);
        for o in jedec::outlines() {
            let spec = Spec::from_toml(&format!("jedec = \"{}\"", o.id)).expect("a spec");
            let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a model");
            let [whole, left] = [
                triangles(&made.model.solids),
                triangles(&visible(&made.model)),
            ];
            assert!(left <= whole, "{}: {whole} {left}", o.id);
            before += whole;
            after += left;
        }
        assert!(after < before, "{after} of {before}");
    }

    /// FP-FILE-1.8: from outside the model looks as it did.
    #[test]
    fn it_looks_the_same_from_outside() {
        for id in [
            "MS-012-AA",
            "0603",
            "TO-220-3",
            "CAPAE-6.3x5.8",
            "HC-49-U",
            "LED-3528-2",
        ] {
            let spec = Spec::from_toml(&format!("jedec = \"{id}\"")).expect("a spec");
            let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a model");
            let corners = |solids: &[Solid]| -> Vec<[P3; 3]> {
                let of = |s: &Solid| -> Vec<[P3; 3]> {
                    let all = (0..s.faces.len()).flat_map(|i| s.face_triangles(i));
                    all.map(|t| t.map(|k| s.vertices[k as usize])).collect()
                };
                solids.iter().flat_map(of).collect()
            };
            let whole = corners(&made.model.solids);
            let left = corners(&visible(&made.model));
            let (lo, hi) = made.model.bounds();
            let middle = [0, 1, 2].map(|k| f64::midpoint(lo[k], hi[k]));
            let far = 2.0 * (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max);
            for way in [
                [0.31, 0.52, -0.79],
                [-0.62, 0.23, 0.74],
                [0.93, -0.33, 0.12],
                [-0.21, -0.94, -0.27],
            ] {
                let way = normalize(way);
                let (u, v) = plane_axes(way);
                for k in 0..900 {
                    let at = |n: i32| (f64::from(n) + 0.137) / 30.0 - 0.5;
                    let from = add(
                        add(middle, scale(way, -far)),
                        add(scale(u, at(k % 30) * far), scale(v, at(k / 30) * far)),
                    );
                    let [a, b] = [&whole, &left].map(|all| reach(all, from, way));
                    assert!((a - b).abs() < 1e-6, "{id}: {a} {b}");
                }
            }
        }
    }
}
