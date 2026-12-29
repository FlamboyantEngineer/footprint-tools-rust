//! Screw threads and plain bores in solids of planar faces, by the ISO metric profile (ISO 68-1).
//!
//! The surface around the axis is a radius over the angle and the height. In each of the sectors around
//! the axis it is made of pieces on which the radius is a linear function: the strips of the profile,
//! cut by the cones of chamfers, reliefs and the end of the thread. The pieces share their edges, so
//! that the solid closes.

use std::collections::{BTreeMap, HashMap};

use crate::package::{Bore, Thread};
use crate::solid::{Curve, CurveShape, P3, Solid, add, around_axis, dot, scale, sub};

/// Facets around a thread.
const AROUND: usize = 16;

/// Height of the profile of an internal thread, in pitches: 5/8 of the sharp one's.
const INTERNAL: f64 = 0.541_266;
/// The same for the root of a screw.
const EXTERNAL: f64 = 0.613_434;
/// How far along the axis a flank leans for each length away from it: half of 60 degrees.
const LEAN: f64 = 0.577_350;

/// Where the profile starts, in pitches: no edge of it begins in a corner of the end faces at the round
/// heights that parts have.
const PHASE: f64 = 0.137;

/// Lengths up to this, mm, are nothing.
const NOTHING: f64 = 1e-9;
/// Points this close, mm, are one.
const SAME: f64 = 2e-6;

/// The smallest radius of an internal thread, or that of the root of a screw.
pub(crate) fn minor(bore: &Bore) -> f64 {
    let deep = if bore.internal { INTERNAL } else { EXTERNAL };
    bore.radius - bore.thread.map_or(0.0, |t| deep * t.pitch)
}

/// A place in a sector: the share of the way to its other side, and the height.
type P2 = [f64; 2];

/// A radius, or another length, that is linear over a sector: at its start, along it and by height.
#[derive(Debug, Clone, Copy)]
struct Linear {
    at: f64,
    along: f64,
    up: f64,
}

impl Linear {
    fn of(self, [t, z]: P2) -> f64 {
        self.at + self.along * t + self.up * z
    }

    fn less(self, o: Self) -> Self {
        Self {
            at: self.at - o.at,
            along: self.along - o.along,
            up: self.up - o.up,
        }
    }
}

/// A cone that the surface does not pass.
#[derive(Debug, Clone, Copy)]
enum Limit {
    /// The surface is no further from the axis.
    Most(Linear),
    /// Nor nearer to it.
    Least(Linear),
}

/// The parts of a convex outline where `f` is negative and where it is positive.
fn split(outline: &[P2], f: Linear) -> [Vec<P2>; 2] {
    let value = |p: &P2| {
        let v = f.of(*p);
        if v.abs() < NOTHING { 0.0 } else { v }
    };
    let mut parts = [Vec::new(), Vec::new()];
    for (p, q) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let (a, b) = (value(p), value(q));
        if a <= 0.0 {
            parts[0].push(*p);
        }
        if a >= 0.0 {
            parts[1].push(*p);
        }
        if a * b < 0.0 {
            let k = a / (a - b);
            let mut on = [p[0] + k * (q[0] - p[0]), p[1] + k * (q[1] - p[1])];
            // A side of the sector or of the end stays one.
            for i in 0..2 {
                if (p[i] - q[i]).abs() < NOTHING {
                    on[i] = p[i];
                }
            }
            for part in &mut parts {
                part.push(on);
            }
        }
    }
    for (part, sign) in parts.iter_mut().zip([-1.0, 1.0]) {
        // What only touches the line is no part.
        if !part.iter().any(|p| sign * value(p) > 0.0) {
            part.clear();
        }
    }
    if parts.iter().all(Vec::is_empty) {
        parts[0] = outline.to_vec();
    }
    parts
}

fn area(outline: &[P2]) -> f64 {
    crate::solid::signed_area(outline)
}

/// The strips of the profile over one pitch: heights and radii at both ends of each.
fn strips(bore: &Bore, pitch: f64) -> [[f64; 4]; 4] {
    let (major, minor) = (bore.radius, minor(bore));
    let flat = pitch / 16.0;
    let flank = flat + (major - minor) * LEAN;
    let next = pitch - flank;
    [
        [-flat, major, flat, major],
        [flat, major, flank, minor],
        [flank, minor, next, minor],
        [next, minor, pitch - flat, major],
    ]
}

/// The cones at the ends.
fn limits(bore: &Bore) -> Vec<Limit> {
    let flat = |at: f64| Linear {
        at,
        along: 0.0,
        up: 0.0,
    };
    let cone = |radius: f64, z: f64, up: f64| Linear {
        at: radius - up * z,
        along: 0.0,
        up,
    };
    let [from, to] = bore.ends;
    let mut all = Vec::new();
    if bore.internal {
        // The thread ends in the drilled hole.
        if let Some(depth) = bore.thread.and_then(|t| t.depth) {
            all.push(Limit::Most(cone(minor(bore), to - depth, 1.0)));
            all.push(Limit::Least(flat(minor(bore))));
        }
        for (radius, z, up) in [(bore.mouths[0], from, -1.0), (bore.mouths[1], to, 1.0)] {
            all.extend(radius.map(|r| Limit::Least(cone(r, z, up))));
        }
    } else {
        if let Some([radius, long]) = bore.relief {
            all.push(Limit::Most(cone(radius, from + long, 1.0)));
            all.push(Limit::Least(flat(radius)));
        }
        for (radius, z, up) in [(bore.mouths[0], from, 1.0), (bore.mouths[1], to, -1.0)] {
            all.extend(radius.map(|r| Limit::Most(cone(r, z, up))));
        }
    }
    all
}

/// A piece of the surface in a sector.
struct Piece {
    outline: Vec<P2>,
    radius: Linear,
}

/// The pieces of sector `k` of `around`.
fn pieces(bore: &Bore, limits: &[Limit], k: usize, around: usize) -> Vec<Piece> {
    let [from, to] = bore.ends;
    let whole = vec![[0.0, from], [1.0, from], [1.0, to], [0.0, to]];
    let mut out = Vec::new();
    match bore.thread.filter(|_| bore.drawn) {
        Some(Thread { pitch, .. }) => {
            // The height in the profile, which rises by a pitch in a turn.
            let rise = pitch / around as f64;
            let height = Linear {
                at: -rise * k as f64 - from - PHASE * pitch,
                along: -rise,
                up: 1.0,
            };
            let turns = ((to - from) / pitch).ceil() as i64;
            for turn in -2..=turns {
                for [a, ra, b, rb] in strips(bore, pitch) {
                    let start = turn as f64 * pitch;
                    let past = |edge: f64| Linear {
                        at: height.at - start - edge,
                        ..height
                    };
                    let [_, above] = split(&whole, past(a));
                    if above.is_empty() {
                        continue;
                    }
                    let [outline, _] = split(&above, past(b));
                    let slope = (rb - ra) / (b - a);
                    let own = past(a);
                    out.push(Piece {
                        outline,
                        radius: Linear {
                            at: ra + slope * own.at,
                            along: slope * own.along,
                            up: slope,
                        },
                    });
                }
            }
        }
        None => out.push(Piece {
            outline: whole,
            radius: Linear {
                at: if bore.internal {
                    minor(bore)
                } else {
                    bore.radius
                },
                along: 0.0,
                up: 0.0,
            },
        }),
    }
    for limit in limits {
        let mut left = Vec::with_capacity(out.len());
        for p in out {
            let (of, below) = match limit {
                Limit::Most(l) => (*l, true),
                Limit::Least(l) => (*l, false),
            };
            let [under, over] = split(&p.outline, p.radius.less(of));
            let (own, cut) = if below { (under, over) } else { (over, under) };
            left.push(Piece {
                outline: own,
                radius: p.radius,
            });
            left.push(Piece {
                outline: cut,
                radius: of,
            });
        }
        out = left;
    }
    out.retain(|p| p.outline.len() > 2 && area(&p.outline) > 0.0);
    out
}

/// Points by their place, each once.
#[derive(Default)]
struct Points {
    near: HashMap<[i64; 3], Vec<u32>>,
    all: Vec<P3>,
}

impl Points {
    fn id(&mut self, p: P3) -> u32 {
        // The cell of a point, and the ones that reach to within the same place.
        let cell = |v: f64| (v / SAME).floor() as i64;
        let low = p.map(|v| cell(v - SAME));
        let high = p.map(|v| cell(v + SAME));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    let found = self.near.get(&[x, y, z]).into_iter().flatten();
                    for &i in found {
                        let d = sub(self.all[i as usize], p);
                        if dot(d, d) < SAME * SAME {
                            return i;
                        }
                    }
                }
            }
        }
        let i = self.all.len() as u32;
        self.all.push(p);
        self.near.entry(p.map(cell)).or_default().push(i);
        i
    }
}

/// Triangles of a convex outline, which may have corners in line with others.
fn triangles(mut outline: Vec<(u32, P2)>) -> Vec<Vec<u32>> {
    let mut out = Vec::new();
    while outline.len() > 3 {
        let n = outline.len();
        let size = |points: &[(u32, P2)]| area(&points.iter().map(|p| p.1).collect::<Vec<_>>());
        let ear = |i: usize| {
            let three = [outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]];
            let mut rest = outline.clone();
            rest.remove(i);
            (size(&three).min(size(&rest)), i)
        };
        let Some((_, i)) = (0..n).map(ear).max_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        out.push(vec![
            outline[(i + n - 1) % n].0,
            outline[i].0,
            outline[(i + 1) % n].0,
        ]);
        outline.remove(i);
    }
    out.push(outline.into_iter().map(|p| p.0).collect());
    out
}

/// A piece with its points.
struct Face {
    outline: Vec<(u32, P2)>,
    /// All of it is in one plane.
    flat: bool,
}

/// The faces around the axis of `bore` with their points, and the rings at both ends, to the left
/// about the axis.
fn surface(bore: &Bore, around: usize) -> (Vec<P3>, Vec<Vec<u32>>, [Vec<u32>; 2]) {
    let [u, v] = around_axis(bore.axis);
    let ways: Vec<P3> = (0..=around)
        .map(|k| {
            let turn = std::f64::consts::TAU * (k % around) as f64 / around as f64;
            add(scale(u, turn.cos()), scale(v, turn.sin()))
        })
        .collect();
    let limits = limits(bore);
    let mut points = Points::default();
    let mut faces: Vec<(usize, Face)> = Vec::new();
    // What is on each side of a sector, by height: the pieces beside it may have more points there.
    let mut sides: Vec<BTreeMap<i64, u32>> = vec![BTreeMap::new(); around];
    let level = |z: f64| (z * 1e6).round() as i64;
    let mut ends = [Vec::new(), Vec::new()];
    for k in 0..around {
        let mut ring: [Vec<(f64, u32)>; 2] = [Vec::new(), Vec::new()];
        for piece in pieces(bore, &limits, k, around) {
            let mut outline: Vec<(u32, P2)> = Vec::with_capacity(piece.outline.len());
            for p in &piece.outline {
                let [t, z] = *p;
                let out = add(scale(ways[k], 1.0 - t), scale(ways[k + 1], t));
                let at = add(scale(bore.axis, z), scale(out, piece.radius.of(*p)));
                let id = points.id(add(bore.base, at));
                if t < NOTHING || t > 1.0 - NOTHING {
                    let side = if t < 0.5 { k } else { (k + 1) % around };
                    sides[side].insert(level(z), id);
                }
                for (end, ring) in bore.ends.iter().zip(&mut ring) {
                    if (z - end).abs() < NOTHING && t < 1.0 - NOTHING {
                        ring.push((t, id));
                    }
                }
                if outline.last().is_none_or(|o| o.0 != id) {
                    outline.push((id, *p));
                }
            }
            while outline.len() > 1 && outline.first().map(|o| o.0) == outline.last().map(|o| o.0) {
                outline.pop();
            }
            if outline.len() > 2 {
                let flat = piece.radius.along == 0.0;
                faces.push((k, Face { outline, flat }));
            }
        }
        for (ring, end) in ring.iter_mut().zip(&mut ends) {
            ring.sort_by(|a, b| a.0.total_cmp(&b.0));
            end.extend(ring.iter().map(|r| r.1));
        }
    }
    for end in &mut ends {
        end.dedup();
    }
    let mut out = Vec::new();
    for (k, face) in faces {
        let mut whole: Vec<(u32, P2)> = Vec::with_capacity(face.outline.len());
        let next = face.outline.iter().cycle().skip(1);
        for (a, b) in face.outline.iter().zip(next) {
            whole.push(*a);
            let ([t, z0], [s, z1]) = (a.1, b.1);
            if (t - s).abs() > NOTHING || (t > NOTHING && t < 1.0 - NOTHING) {
                continue;
            }
            let side = &sides[if t < 0.5 { k } else { (k + 1) % around }];
            let (low, high) = (level(z0.min(z1)), level(z0.max(z1)));
            let mut between: Vec<(u32, P2)> = side
                .range(low..=high)
                .filter(|(_, id)| **id != a.0 && **id != b.0)
                .map(|(z, id)| (*id, [t, *z as f64 / 1e6]))
                .collect();
            if z1 < z0 {
                between.reverse();
            }
            whole.extend(between);
        }
        whole.dedup_by_key(|p| p.0);
        if face.flat {
            out.push(whole.into_iter().map(|p| p.0).collect());
        } else {
            out.extend(triangles(whole));
        }
    }
    (points.all, out, ends)
}

/// The curved surfaces that the facets stand for.
fn curves(bore: &Bore) -> Vec<Curve> {
    let of = |shape: CurveShape, radius: f64| Curve {
        shape,
        center: bore.base,
        radius,
        concave: bore.internal,
    };
    let Some(Thread { pitch, .. }) = bore.thread.filter(|_| bore.drawn) else {
        let own = if bore.internal {
            minor(bore)
        } else {
            bore.radius
        };
        let relief = bore.relief.map(|r| r[0]);
        let cylinder = |r| of(CurveShape::Cylinder(bore.axis), r);
        return std::iter::once(own).chain(relief).map(cylinder).collect();
    };
    let [zero, _] = around_axis(bore.axis);
    (strips(bore, pitch).into_iter())
        .map(|[a, ra, b, rb]| {
            let shape = CurveShape::Thread {
                axis: bore.axis,
                zero,
                pitch,
                height: bore.ends[0] + PHASE * pitch + f64::midpoint(a, b),
                slope: (rb - ra) / (b - a),
            };
            of(shape, f64::midpoint(ra, rb))
        })
        .collect()
}

/// `blank` with `bore` in it, or on it for a screw. The blank has a flat face around the axis where the
/// surface begins, and where it ends when that is open too. `None` when the two make no closed solid.
pub(crate) fn cut(blank: &Solid, bore: &Bore, sides: usize) -> Option<Solid> {
    let drawn = bore.drawn && bore.thread.is_some();
    let (points, faces, rings) = surface(bore, if drawn { AROUND } else { sides });
    let mut made = blank.clone();
    made.exact = None;
    made.holes.resize(made.faces.len(), Vec::new());
    let first = made.vertices.len() as u32;
    made.vertices.extend(points);
    let moved = |ring: Vec<u32>| ring.into_iter().map(|i| i + first).collect::<Vec<u32>>();
    let back = |mut ring: Vec<u32>| {
        ring.reverse();
        ring
    };
    let mut closed = Vec::new();
    // Which way the end faces of the blank look, along the axis: those of a bore both out of it.
    let looks = [if bore.internal { -1.0 } else { 1.0 }, 1.0];
    for ((ring, end), look) in rings.into_iter().zip(bore.ends).zip(looks) {
        let ring = moved(ring);
        match face_at(blank, bore, end, look) {
            Some(face) => made.holes[face].push(if look > 0.0 { back(ring) } else { ring }),
            None => closed.push(ring),
        }
    }
    // The pieces look away from the axis as they are.
    for face in faces {
        let face = moved(face);
        made.faces
            .push(if bore.internal { back(face) } else { face });
    }
    made.faces.extend(closed);
    made.curves.extend(curves(bore));
    made.is_closed().then_some(made)
}

/// The largest face of a blank square to the axis at a height, that looks along it or against it.
fn face_at(blank: &Solid, bore: &Bore, height: f64, look: f64) -> Option<usize> {
    let on = |k: &u32| {
        let d = sub(blank.vertices[*k as usize], bore.base);
        (dot(d, bore.axis) - height).abs() < SAME
    };
    let fits = |f: &Vec<u32>| f.iter().all(on) && dot(blank.face_normal(f), bore.axis) * look > 0.9;
    let faces = blank.faces.iter().enumerate().filter(|(_, f)| fits(f));
    faces
        .map(|(i, f)| (blank.face_area(f), i))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::Material;

    fn bore(internal: bool, drawn: bool) -> Bore {
        Bore {
            base: [0.0; 3],
            axis: [0.0, 0.0, 1.0],
            internal,
            radius: 1.5,
            thread: Some(Thread {
                pitch: 0.5,
                depth: None,
            }),
            ends: [0.0, 5.0],
            mouths: [None, Some(if internal { 1.55 } else { 1.1 })],
            relief: None,
            drawn,
        }
    }

    fn block(height: f64) -> Solid {
        let color = [0.5, 0.5, 0.5, 1.0];
        let (low, high) = ([-3.0, -3.0, height - 5.0], [3.0, 3.0, height]);
        Solid::cuboid("block", color, Material::Metal, low, high)
    }

    /// FP-BODY-8.2: a thread is a closed surface between the two diameters of the profile.
    #[test]
    fn a_thread_closes() {
        for (internal, height) in [(true, 5.0), (false, 0.0)] {
            let bore = bore(internal, true);
            let s = cut(&block(height), &bore, 32);
            let s = s.unwrap_or_else(|| panic!("internal: {internal}"));
            let added = s.volume() - block(height).volume();
            let of = |r: f64| std::f64::consts::PI * r * r * 5.0;
            let (least, most) = (of(minor(&bore)), of(bore.radius));
            assert!(
                added.abs() > 0.95 * least && added.abs() < most,
                "{added}, {least}, {most}"
            );
            assert_eq!(added < 0.0, internal);
        }
    }

    /// The thread is a right-hand one: along the axis it turns to the left.
    #[test]
    fn a_thread_is_right_handed() {
        let bore = bore(false, true);
        let (points, ..) = surface(&bore, AROUND);
        let crest = |quarter: P3| {
            let at = points.iter().filter(|p| dot(**p, quarter) > 1.5 - 1e-6);
            let heights = at.map(|p| p[2]).filter(|z| *z > 2.0 && *z < 2.6);
            heights.fold(f64::INFINITY, f64::min)
        };
        let (first, second) = (crest([1.0, 0.0, 0.0]), crest([0.0, 1.0, 0.0]));
        let rise = (second - first).rem_euclid(0.5);
        assert!((rise - 0.125).abs() < 1e-6, "{rise}");
    }

    /// Any pitch, length and end closes.
    #[test]
    fn threads_of_any_size_close() {
        for (i, pitch) in [0.35, 0.4, 0.45, 0.5, 0.7, 0.8, 1.0]
            .into_iter()
            .enumerate()
        {
            for step in 1..24 {
                let long = 0.25 * f64::from(step);
                for internal in [true, false] {
                    let mut b = bore(internal, true);
                    b.radius = 0.8 + 0.4 * i as f64;
                    b.ends = [0.0, long];
                    b.thread = Some(Thread { pitch, depth: None });
                    b.mouths[1] = Some(if internal {
                        b.radius + 0.1 * pitch
                    } else {
                        minor(&b) - 0.05
                    });
                    if internal && step % 3 == 0 {
                        b.thread = Some(Thread {
                            pitch,
                            depth: Some(0.7 * long),
                        });
                    }
                    if !internal && step % 2 == 0 {
                        b.relief = Some([minor(&b) - 0.05, 0.4 * long]);
                    }
                    let blank = if internal && step % 3 == 0 {
                        let color = [0.5, 0.5, 0.5, 1.0];
                        let low = [-6.0, -6.0, -1.0];
                        Solid::cuboid("block", color, Material::Metal, low, [6.0, 6.0, long])
                    } else {
                        let color = [0.5, 0.5, 0.5, 1.0];
                        let z = if internal { [0.0, long] } else { [-1.0, 0.0] };
                        let (low, high) = ([-6.0, -6.0, z[0]], [6.0, 6.0, z[1]]);
                        Solid::cuboid("block", color, Material::Metal, low, high)
                    };
                    assert!(
                        cut(&blank, &b, 32).is_some(),
                        "{pitch} x {long}, internal: {internal}"
                    );
                }
            }
        }
    }
}
