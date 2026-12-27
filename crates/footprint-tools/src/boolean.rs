//! Solids subtracted from each other and joined.
//!
//! Every face is cut in its own plane by the outlines that the other solids have just above and just
//! below it. What is left of the faces closes again, because the same edges come out of both of the
//! faces at them.

use std::collections::{BTreeMap, BTreeSet};

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

use crate::solid::{Curve, P3, Solid, add, cross, dot, plane_axes, scale, signed_area, sub};

type P2 = [f64; 2];
type Rings = Vec<Vec<P2>>;
/// Outlines with their holes.
type Shapes = Vec<Rings>;

/// Points this close, mm, are one, and one this close to a plane or an edge is on it.
const SAME: f64 = 2e-6;

/// `solid` without the space of the tools, which may touch but not overlap each other. `None` when
/// what is left has no closed surface.
pub(crate) fn cut(solid: &Solid, tools: &[&Solid]) -> Option<Solid> {
    let around = solid.bounds();
    let near: Vec<Boxed> = (tools.iter())
        .map(|t| (*t, t.bounds()))
        .filter(|(_, (lo, hi))| {
            // One that is only against it takes nothing away.
            (0..3).all(|k| lo[k] < around.1[k] - SAME && hi[k] > around.0[k] + SAME)
        })
        .collect();
    if near.is_empty() {
        return Some(solid.clone());
    }
    let mut made = Patches::default();
    let solid = &made.placed(solid);
    let near: Vec<(Solid, _)> = (near.iter().map(|(t, own)| (made.placed(t), *own))).collect();
    let near: Vec<Boxed> = near.iter().map(|(t, own)| (t, *own)).collect();
    for i in 0..solid.faces.len() {
        let face = Face::of(solid, i);
        let within: Rings = near
            .iter()
            .flat_map(|t| face.section(t, Beside::Under))
            .collect();
        made.add(&face, face.without(&within), false);
    }
    for (k, (tool, own)) in near.iter().enumerate() {
        let beside = near.iter().enumerate();
        let beside: Vec<&Boxed> = beside
            .filter(|(o, (_, other))| *o != k && meet(*own, *other))
            .map(|(_, other)| other)
            .collect();
        for i in 0..tool.faces.len() {
            let face = Face::of(tool, i);
            if !meet(face.bounds, around) {
                continue;
            }
            // Where the solid is on both sides, and no other tool goes on.
            let mut left = vec![face.rings.clone()];
            for side in [Beside::Over, Beside::Under] {
                left = overlay(
                    &left,
                    &face.section(&(solid, around), side),
                    OverlayRule::Intersect,
                );
            }
            let others = beside.iter().flat_map(|o| face.section(o, Beside::Over));
            let others: Rings = others.collect();
            if !others.is_empty() {
                left = overlay(&left, &others, OverlayRule::Difference);
            }
            made.add(&face, left, true);
        }
    }
    made.solid(solid, near.iter().map(|(t, _)| *t), true)
}

/// One solid of all of the space of some, with the look of the first. `None` when it has no closed
/// surface.
pub(crate) fn join(parts: &[&Solid]) -> Option<Solid> {
    let mut made = Patches::default();
    let parts: Vec<Solid> = parts.iter().map(|p| made.placed(p)).collect();
    let (first, others) = parts.split_first()?;
    let parts: Vec<Boxed> = parts.iter().map(|p| (p, p.bounds())).collect();
    for (k, (part, _)) in parts.iter().enumerate() {
        for i in 0..part.faces.len() {
            let face = Face::of(part, i);
            let mut within: Rings = Vec::new();
            for (o, other) in parts.iter().enumerate().filter(|(o, _)| *o != k) {
                within.extend(face.section(other, Beside::Over));
                // A surface that two have in common is that of the first.
                if o < k {
                    within.extend(face.section(other, Beside::Under));
                }
            }
            made.add(&face, face.without(&within), false);
        }
    }
    made.solid(first, others.iter(), false)
}

/// The parts of the surface of `solid` that none of the others covers or holds, as a sheet with a face for
/// each part.
pub(crate) fn uncovered(solid: &Solid, others: &[&Solid]) -> Solid {
    let around = solid.bounds();
    let near: Vec<Boxed> = (others.iter())
        .map(|o| (*o, o.bounds()))
        .filter(|(_, own)| meet(around, *own))
        .collect();
    let mut sheet = Solid {
        vertices: Vec::new(),
        faces: Vec::new(),
        holes: Vec::new(),
        exact: None,
        sheet: true,
        ..solid.clone()
    };
    for i in 0..solid.faces.len() {
        let face = Face::of(solid, i);
        let within = near.iter().flat_map(|o| face.section(o, Beside::Over));
        let within: Rings = within.collect();
        for shape in face.without(&within) {
            let mut rings = shape.into_iter().map(|ring| {
                let first = sheet.vertices.len() as u32;
                sheet
                    .vertices
                    .extend(ring.into_iter().map(|p| face.lift(p)));
                (first..sheet.vertices.len() as u32).collect::<Vec<u32>>()
            });
            if let Some(outline) = rings.next() {
                let holes = rings.collect();
                sheet.faces.push(outline);
                sheet.holes.push(holes);
            }
        }
    }
    sheet
}

/// The area that two outlines have in common.
pub(crate) fn common_area(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let common = overlay(
        &vec![vec![a.to_vec()]],
        &vec![b.to_vec()],
        OverlayRule::Intersect,
    );
    common.iter().flatten().map(|ring| signed_area(ring)).sum()
}

/// Square millimetres of a common surface that are more than an edge.
const LEAST: f64 = 1e-7;

/// Whether a part of the surface of `a` has `b` on one side of it.
fn runs_through(a: &Solid, b: &Solid, side: Beside) -> bool {
    let around = (b, b.bounds());
    (0..a.faces.len()).any(|i| {
        let face = Face::of(a, i);
        let section = face.section(&around, side);
        if section.is_empty() {
            return false;
        }
        let common = overlay(&vec![face.rings], &section, OverlayRule::Intersect);
        let area: f64 = common.iter().flatten().map(|r| signed_area(r)).sum();
        area > LEAST
    })
}

/// Whether two solids share space or a part of their surface.
pub(crate) fn touch(a: &Solid, b: &Solid) -> bool {
    let through = |a, b| runs_through(a, b, Beside::Over);
    meet(a.bounds(), b.bounds()) && (through(a, b) || through(b, a))
}

/// Whether a solid reaches into another, and does not only lie against it.
pub(crate) fn reaches_into(a: &Solid, b: &Solid) -> bool {
    let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
    (0..3).all(|k| a0[k] < b1[k] - SAME && b0[k] < a1[k] - SAME)
        && runs_through(a, b, Beside::Under)
}

/// Whether two boxes touch.
pub(crate) fn meet((a0, a1): (P3, P3), (b0, b1): (P3, P3)) -> bool {
    (0..3).all(|k| a0[k] <= b1[k] + SAME && b0[k] <= a1[k] + SAME)
}

fn overlay(a: &Shapes, b: &Rings, rule: OverlayRule) -> Shapes {
    if a.is_empty() {
        return Vec::new();
    }
    a.overlay(b, rule, FillRule::NonZero)
}

/// A solid and its bounds.
type Boxed<'a> = (&'a Solid, (P3, P3));

/// The side of a face that is looked at: out of its solid, or into it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beside {
    Over,
    Under,
}

/// A face in its plane, counter-clockwise.
struct Face {
    u: P3,
    v: P3,
    normal: P3,
    /// Distance of the plane from the origin along the normal.
    at: f64,
    rings: Rings,
    bounds: (P3, P3),
    /// It stands for a part of a curved surface, or blends into one.
    curved: bool,
}

impl Face {
    fn of(s: &Solid, i: usize) -> Self {
        let outline = s.faces.get(i).map_or(&[][..], Vec::as_slice);
        let normal = s.face_normal(outline);
        let (u, v) = plane_axes(normal);
        let point = |k: &u32| s.vertices[*k as usize];
        let sum: f64 = outline.iter().map(|k| dot(point(k), normal)).sum();
        let flat = |ring: &[u32]| -> Vec<P2> {
            let points = ring.iter().map(point);
            points.map(|p| [dot(p, u), dot(p, v)]).collect()
        };
        let holes = s.face_holes(i).iter().map(|h| flat(h));
        let bounds = outline.iter().map(point).fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), p| {
                let k = [0, 1, 2];
                (k.map(|k| lo[k].min(p[k])), k.map(|k| hi[k].max(p[k])))
            },
        );
        Self {
            u,
            v,
            normal,
            at: sum / outline.len().max(1) as f64,
            rings: std::iter::once(flat(outline)).chain(holes).collect(),
            bounds,
            curved: s.face_curve(i).is_some() || s.is_blended(i),
        }
    }

    fn flat(&self, p: P3) -> P2 {
        [dot(p, self.u), dot(p, self.v)]
    }

    fn lift(&self, [a, b]: P2) -> P3 {
        let across = add(scale(self.u, a), scale(self.v, b));
        add(across, scale(self.normal, self.at))
    }

    /// What is left of it outside of some outlines.
    fn without(&self, within: &Rings) -> Shapes {
        let whole = vec![self.rings.clone()];
        if within.is_empty() {
            return whole;
        }
        overlay(&whole, within, OverlayRule::Difference)
    }

    /// The outlines of a closed solid on one side of the plane, as close to it as can be:
    /// counter-clockwise, and clockwise around what is hollow.
    fn section(&self, (s, around): &Boxed, side: Beside) -> Rings {
        if !meet(self.bounds, *around) {
            return Vec::new();
        }
        // What is on the plane is on the other side of the cut.
        let height = s.vertices.iter().map(|p| dot(*p, self.normal) - self.at);
        let (height, over): (Vec<f64>, Vec<bool>) = height
            .map(|h| {
                let on = h.abs() <= SAME;
                let over = if on { side == Beside::Under } else { h > 0.0 };
                (if on { 0.0 } else { h }, over)
            })
            .unzip();
        if over.iter().all(|o| *o) || !over.iter().any(|o| *o) {
            return Vec::new();
        }
        let cut = |(a, b): (u32, u32)| {
            let (h, k) = (height[a as usize], height[b as usize]);
            let [p, q] = [a, b].map(|i| s.vertices[i as usize]);
            // How far it moves for each millimetre that the plane does.
            let slope = scale(sub(q, p), 1.0 / (k - h));
            (add(p, scale(slope, -h)), slope)
        };
        let step = if side == Beside::Over { SAME } else { -SAME };
        // Each edge through the plane is that of two faces: the way over one of them ends in it and
        // the way over the other starts there.
        let mut next: BTreeMap<(u32, u32), (u32, u32)> = BTreeMap::new();
        for (i, face) in s.faces.iter().enumerate() {
            let mut through: Vec<(f64, (u32, u32))> = Vec::new();
            // With the solid on the left.
            let way = cross(self.normal, s.face_normal(face));
            for ring in std::iter::once(face).chain(s.face_holes(i)) {
                for (k, &a) in ring.iter().enumerate() {
                    let b = ring[(k + 1) % ring.len()];
                    if over[a as usize] != over[b as usize] {
                        let edge = (a.min(b), a.max(b));
                        let (p, slope) = cut(edge);
                        // Edges that meet on the plane are in the order that they have beside it.
                        through.push((dot(way, p) + step * dot(way, slope), edge));
                    }
                }
            }
            through.sort_by(|a, b| a.0.total_cmp(&b.0));
            next.extend(through.as_chunks::<2>().0.iter().map(|[a, b]| (a.1, b.1)));
        }
        let mut rings = Vec::new();
        while let Some(&start) = next.keys().next() {
            let mut ring = Vec::new();
            let mut now = start;
            while let Some(then) = next.remove(&now) {
                ring.push(self.flat(cut(now).0));
                now = then;
            }
            // A way that does not come back is no outline.
            if now == start && ring.len() > 2 {
                rings.push(ring);
            }
        }
        rings
    }
}

/// The parts of faces that make up a new solid.
#[derive(Default)]
struct Patches {
    /// By their plane, so that those that go on in each other become one.
    planes: Vec<Plane>,
    /// Indices of the planes by their distance from the origin.
    by_distance: BTreeMap<i64, Vec<usize>>,
    points: Points,
    /// The rings of the new faces, the outline first, and their normals.
    faces: Vec<(Vec<Vec<u32>>, P3)>,
}

struct Plane {
    face: Face,
    shapes: Vec<Shapes>,
}

impl Patches {
    /// A solid whose corners are exactly where those of others are that it meets there. Corners a
    /// rounding error apart would leave gaps.
    fn placed(&mut self, solid: &Solid) -> Solid {
        let vertices = solid.vertices.iter().map(|p| self.points.place(*p));
        Solid {
            vertices: vertices.collect(),
            ..solid.clone()
        }
    }

    /// Adds parts of a face, turned around for the wall of a hollow.
    fn add(&mut self, face: &Face, shapes: Shapes, turned: bool) {
        if shapes.is_empty() {
            return;
        }
        let points = &mut self.points;
        let lifted = shapes.into_iter().map(|shape| {
            let lift = |ring: Vec<P2>| -> Vec<P3> {
                let points = ring.into_iter().map(|p| points.place(face.lift(p)));
                if turned {
                    points.rev().collect()
                } else {
                    points.collect()
                }
            };
            shape.into_iter().map(lift).collect::<Vec<_>>()
        });
        let lifted: Vec<Vec<Vec<P3>>> = lifted.collect();
        let normal = scale(face.normal, if turned { -1.0 } else { 1.0 });
        let at = if turned { -face.at } else { face.at };
        let same = |p: &Plane| {
            let off = sub(p.face.normal, normal);
            p.face.curved == face.curved
                && (p.face.at - at).abs() < SAME / 2.0
                && dot(off, off) < 1e-14
        };
        let flat = |face: &Face| -> Shapes {
            let shapes = lifted.iter().map(|shape| {
                let rings = shape
                    .iter()
                    .map(|r| r.iter().map(|p| face.flat(*p)).collect());
                rings.collect()
            });
            shapes.collect()
        };
        // The planes at about this distance from the origin.
        let cell = (at / 1e-4).round() as i64;
        let near = (cell - 1..=cell + 1).filter_map(|c| self.by_distance.get(&c));
        let known = near
            .flatten()
            .copied()
            .find(|i| self.planes.get(*i).is_some_and(same));
        if let Some(plane) = known.and_then(|i| self.planes.get_mut(i)) {
            let shapes = flat(&plane.face);
            plane.shapes.push(shapes);
            return;
        }
        let (u, v) = plane_axes(normal);
        let face = Face {
            u,
            v,
            normal,
            at,
            rings: Vec::new(),
            bounds: face.bounds,
            curved: face.curved,
        };
        let shapes = vec![flat(&face)];
        self.by_distance
            .entry(cell)
            .or_default()
            .push(self.planes.len());
        self.planes.push(Plane { face, shapes });
    }

    fn push(&mut self, shape: Vec<Vec<P3>>, normal: P3) {
        let points = &mut self.points;
        let ring = |r: Vec<P3>| -> Vec<u32> { r.into_iter().map(|p| points.index(p)).collect() };
        let rings = shape.into_iter().map(ring).collect();
        self.faces.push((rings, normal));
    }

    /// The solid that they enclose, with the look of `like` and the curved surfaces of all its
    /// sources, seen from their other side where the others are `hollow` in it.
    fn solid<'a>(
        mut self,
        like: &Solid,
        others: impl Iterator<Item = &'a Solid>,
        hollow: bool,
    ) -> Option<Solid> {
        for plane in std::mem::take(&mut self.planes) {
            let mut shapes = plane.shapes;
            let all = if shapes.len() == 1 {
                shapes.pop().unwrap_or_default()
            } else {
                let rings: Rings = shapes.into_iter().flatten().flatten().collect();
                rings.overlay(&Rings::new(), OverlayRule::Subject, FillRule::NonZero)
            };
            for shape in all {
                let lift = |r: Vec<P2>| r.into_iter().map(|p| plane.face.lift(p)).collect();
                self.push(shape.into_iter().map(lift).collect(), plane.face.normal);
            }
        }
        let mut made = Solid {
            vertices: Vec::new(),
            faces: Vec::new(),
            holes: Vec::new(),
            exact: None,
            ..like.clone()
        };
        for other in others {
            made.curves.extend(other.curves.iter().map(|c| Curve {
                concave: c.concave != hollow,
                ..*c
            }));
            let turn = if hollow { -1.0 } else { 1.0 };
            let blends = other.blends.iter().map(|[p, n]| [*p, scale(*n, turn)]);
            made.blends.extend(blends);
        }
        let used = self
            .faces
            .iter()
            .flat_map(|(rings, _)| rings.iter().flatten());
        let lines = self.points.in_order(&used.copied().collect());
        for (rings, normal) in &self.faces {
            let rings = rings.iter().map(|r| self.points.whole(r, &lines));
            let rings: Vec<Vec<u32>> = rings.filter(|r| r.len() > 2).collect();
            for (outline, holes) in self.points.parted(rings, *normal) {
                made.faces.push(outline);
                made.holes.push(holes);
            }
        }
        if made.holes.iter().all(Vec::is_empty) {
            made.holes.clear();
        }
        made.vertices = self.points.all;
        while drop_straight(&mut made) {}
        made.drop_unused();
        (!made.faces.is_empty() && made.is_closed()).then_some(made)
    }
}

/// Takes out points in the middle of straight edges between two faces. They would keep the facets of a
/// curved surface from being known as such. Says whether there may be more.
fn drop_straight(s: &mut Solid) -> bool {
    // The points before and after each point, in every ring that has it.
    let mut beside: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for ring in s.loops() {
        let next = ring.iter().cycle().skip(1);
        for ((a, i), b) in ring.iter().zip(next.clone()).zip(next.skip(1)) {
            beside.entry(*i).or_default().push((*a, *b));
        }
    }
    let mut gone: BTreeSet<u32> = BTreeSet::new();
    for (&i, ways) in &beside {
        let [(a, b), (c, d)] = ways[..] else {
            continue;
        };
        let apart = (a, b) != (d, c) || a == b;
        if apart || gone.contains(&a) || gone.contains(&b) {
            continue;
        }
        let [p, q, r] = [a, i, b].map(|k| s.vertices[k as usize]);
        let (way, to) = (sub(r, p), sub(q, p));
        let off = sub(to, scale(way, dot(to, way) / dot(way, way)));
        if dot(off, off) <= SAME * SAME {
            gone.insert(i);
        }
    }
    for ring in s.faces.iter_mut().chain(s.holes.iter_mut().flatten()) {
        if ring.iter().filter(|i| !gone.contains(i)).count() > 2 {
            ring.retain(|i| !gone.contains(i));
        }
    }
    !gone.is_empty()
}

/// Points without two that are the same.
#[derive(Default)]
struct Points {
    all: Vec<P3>,
    /// By the cell of a grid that they are in.
    cells: BTreeMap<[i64; 3], Vec<u32>>,
}

impl Points {
    fn index(&mut self, p: P3) -> u32 {
        const CELL: f64 = 8.0 * SAME;
        let cell = |by: f64| p.map(|v| ((v + by) / CELL).floor() as i64);
        let (lo, hi) = (cell(-SAME), cell(SAME));
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let there = self.cells.get(&[x, y, z]).into_iter().flatten();
                    for &i in there {
                        let d = sub(self.all[i as usize], p);
                        if dot(d, d) <= SAME * SAME {
                            return i;
                        }
                    }
                }
            }
        }
        let i = self.all.len() as u32;
        self.all.push(p);
        self.cells.entry(cell(0.0)).or_default().push(i);
        i
    }

    /// Where a point is, or the one that is the same.
    fn place(&mut self, p: P3) -> P3 {
        let i = self.index(p);
        self.all[i as usize]
    }

    /// Some of the points in the order of each coordinate.
    fn in_order(&self, used: &BTreeSet<u32>) -> [Vec<(f64, u32)>; 3] {
        [0, 1, 2].map(|k| {
            let mut line: Vec<(f64, u32)> = used
                .iter()
                .map(|i| (self.all[*i as usize][k], *i))
                .collect();
            line.sort_by(|a, b| a.0.total_cmp(&b.0));
            line
        })
    }

    /// A ring with every point that is on one of its edges, and without ways there and back.
    fn whole(&self, ring: &[u32], lines: &[Vec<(f64, u32)>; 3]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::with_capacity(ring.len());
        let mut go = |i: u32| {
            if out.last() == Some(&i) {
                return;
            }
            if out.len() > 1 && out.get(out.len() - 2) == Some(&i) {
                out.pop();
                return;
            }
            out.push(i);
        };
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            go(a);
            let (p, q) = (self.all[a as usize], self.all[b as usize]);
            let way = sub(q, p);
            let long = dot(way, way);
            // The fewest points are beside it where it goes the least way.
            let [x, y, z] = way.map(f64::abs);
            let least = if x <= y && x <= z {
                0
            } else if y <= z {
                1
            } else {
                2
            };
            let line = &lines[least];
            let (lo, hi) = (p[least].min(q[least]) - SAME, p[least].max(q[least]) + SAME);
            let from = line.partition_point(|(x, _)| *x < lo);
            let mut on: Vec<(f64, u32)> = Vec::new();
            for &(_, i) in line.iter().skip(from).take_while(|(x, _)| *x <= hi) {
                if i == a || i == b {
                    continue;
                }
                let to = sub(self.all[i as usize], p);
                let share = dot(to, way) / long;
                let off = sub(to, scale(way, share));
                if share > 0.0 && share < 1.0 && dot(off, off) <= SAME * SAME {
                    on.push((share, i));
                }
            }
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, i) in on {
                go(i);
            }
        }
        while out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        while out.len() > 2 && out.get(1) == out.last() {
            out.pop();
            out.remove(0);
        }
        out
    }

    /// The rings of a face, the outline first, as faces that use no edge both ways: what is only as
    /// wide as a rounding error is nothing.
    fn parted(&self, rings: Vec<Vec<u32>>, normal: P3) -> Vec<(Vec<u32>, Vec<Vec<u32>>)> {
        let edges = rings.iter().flat_map(|r| {
            let next = r.iter().cycle().skip(1);
            r.iter().copied().zip(next.copied())
        });
        let edges: BTreeSet<(u32, u32)> = edges.collect();
        let twice = |(a, b): &(u32, u32)| edges.contains(&(*b, *a));
        if !edges.iter().any(twice) {
            let mut rings = rings.into_iter();
            return rings
                .next()
                .map(|r| (r, rings.collect()))
                .into_iter()
                .collect();
        }
        let (u, v) = plane_axes(normal);
        let flat = |i: u32| {
            let p = self.all[i as usize];
            [dot(p, u), dot(p, v)]
        };
        let way = |a: u32, b: u32| {
            let (p, q) = (flat(a), flat(b));
            [q[0] - p[0], q[1] - p[1]]
        };
        let mut left: BTreeSet<(u32, u32)> = edges.iter().filter(|e| !twice(e)).copied().collect();
        let mut outlines: Vec<(Vec<u32>, Vec<Vec<u32>>)> = Vec::new();
        let mut holes = Vec::new();
        while let Some(start) = left.pop_first() {
            let mut ring = vec![start.0];
            let mut now = start;
            while now.1 != start.0 {
                ring.push(now.1);
                let from = way(now.0, now.1);
                // The sharpest turn to the left keeps to one part of the face.
                let turn = |to: &(u32, u32)| {
                    let to = way(to.0, to.1);
                    (from[0] * to[1] - from[1] * to[0]).atan2(from[0] * to[0] + from[1] * to[1])
                };
                let on = left.range((now.1, 0)..=(now.1, u32::MAX)).copied();
                let Some(next) = on.max_by(|a, b| turn(a).total_cmp(&turn(b))) else {
                    break;
                };
                left.remove(&next);
                now = next;
            }
            let area = signed_area(&ring.iter().map(|i| flat(*i)).collect::<Vec<_>>());
            if ring.len() > 2 && area > 0.0 {
                outlines.push((ring, Vec::new()));
            } else if ring.len() > 2 {
                holes.push(ring);
            }
        }
        for hole in holes {
            let within = |outline: &[u32]| {
                hole.iter().filter(|i| !outline.contains(i)).any(|i| {
                    let p = flat(*i);
                    let next = outline.iter().cycle().skip(1);
                    let crossed = outline.iter().zip(next).filter(|(a, b)| {
                        let (a, b) = (flat(**a), flat(**b));
                        (a[1] > p[1]) != (b[1] > p[1])
                            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
                    });
                    crossed.count() % 2 == 1
                })
            };
            if let Some((_, own)) = outlines.iter_mut().find(|(o, _)| within(o)) {
                own.push(hole);
            }
        }
        outlines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::Material;

    fn block(lo: P3, hi: P3) -> Solid {
        Solid::cuboid("block", [0.5; 4], Material::Body, lo, hi)
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_block_within_leaves_a_hollow() {
        let (body, die) = (block([0.0; 3], [4.0; 3]), block([1.0; 3], [2.0; 3]));
        let made = cut(&body, &[&die]).expect("closed");
        assert!(near(made.volume(), 63.0) && made.faces.len() == 12);
    }

    #[test]
    fn tools_against_each_other_and_flush_with_a_side_leave_no_wall() {
        let body = block([0.0; 3], [4.0; 3]);
        let pad = block([1.0, 1.0, 0.0], [3.0, 3.0, 1.0]);
        let die = block([1.0, 1.0, 1.0], [2.0, 2.0, 2.0]);
        let lead = block([-1.0, 1.5, 2.0], [1.5, 2.0, 2.5]);
        let made = cut(&body, &[&pad, &die, &lead]).expect("closed");
        let gone = 4.0 + 1.0 + 1.5 * 0.5 * 0.5;
        assert!(near(made.volume(), 64.0 - gone), "{}", made.volume());
        // The bottom has a hole, and no face is left between the pad and the die.
        let level = |z: f64| {
            let there = made.faces.iter().filter(|f| {
                let at = f.iter().map(|i| made.vertices[*i as usize][2]);
                at.into_iter().all(|v| near(v, z))
            });
            there.map(|f| made.face_normal(f)[2]).collect::<Vec<_>>()
        };
        assert_eq!(level(0.0), [-1.0]);
        assert_eq!(level(1.0), [-1.0]);
    }

    #[test]
    fn a_tool_that_only_touches_changes_nothing() {
        let body = block([0.0; 3], [4.0; 3]);
        let beside = block([4.0, 0.0, 0.0], [5.0; 3]);
        assert_eq!(cut(&body, &[&beside]), Some(body.clone()));
        assert!(touch(&body, &beside));
        assert!(!touch(&body, &block([4.0, 4.0, 0.0], [5.0; 3])), "an edge");
        assert!(!touch(&body, &block([4.1, 0.0, 0.0], [5.0; 3])));
        assert!(!reaches_into(&beside, &body));
        assert!(reaches_into(&block([3.5, 1.0, 1.0], [5.0; 3]), &body));
    }

    #[test]
    fn what_another_covers_is_no_surface_of_a_block() {
        let (body, pad) = (block([0.0; 3], [4.0; 3]), block([1.0; 3], [2.0, 2.0, 5.0]));
        let sheet = uncovered(&pad, &[&body]);
        let area = |i: usize| -> f64 {
            let triangles = sheet.face_triangles(i).into_iter();
            let area = triangles.map(|t| sheet.face_area(&t));
            area.sum()
        };
        // Its top, and the upper quarter of its four sides.
        assert_eq!(sheet.faces.len(), 5);
        assert!(near((0..5).map(area).sum(), 5.0));
        // The body has a hole where the pad comes out.
        let around = uncovered(&body, &[&pad]);
        assert_eq!(around.holes.iter().map(Vec::len).sum::<usize>(), 1);
    }

    #[test]
    fn blocks_that_go_on_in_each_other_become_one() {
        let one = block([0.0; 3], [1.0; 3]);
        let next = block([1.0, 0.0, 0.0], [3.0, 1.0, 1.0]);
        let long = join(&[&one, &next]).expect("closed");
        assert!(near(long.volume(), 3.0) && long.faces.len() == 6);
        assert_eq!(long.vertices.len(), 8);
        let over = block([0.5, 0.0, 0.0], [2.5, 1.0, 2.0]);
        let made = join(&[&one, &next, &over]).expect("closed");
        assert!(near(made.volume(), 5.0), "{}", made.volume());
    }

    #[test]
    fn a_cut_as_thin_as_a_rounding_error_is_none() {
        let body = block([0.0; 3], [4.0; 3]);
        let pad = block([1.0, 0.5, 0.0], [3.0, 3.5, 1.0]);
        let die = block([1.0 + 2e-9, 1.0, 1.0], [2.0, 3.0, 2.0]);
        let made = cut(&body, &[&pad, &die]).expect("closed");
        assert!(near(made.volume(), 64.0 - 8.0), "{}", made.volume());
    }
}
