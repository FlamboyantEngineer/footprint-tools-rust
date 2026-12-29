//! The forms of leads and bodies that are neither gull wings, flat terminals nor balls.

use super::{Options, free_land, land_shape};
use crate::ipc::LandPair;
use crate::package::{BodyKind, Land, Lead, Part, Seat, Section, Shape, Side};
use crate::plan;
use crate::solid::{Material, Rgba, Tip, signed_area};

/// A box as a shape.
pub(super) fn block(min: [f64; 3], max: [f64; 3]) -> Shape {
    Shape::Prism {
        ring: plan::rect([min[0], min[1], max[0], max[1]]),
        z0: min[2],
        z1: max[2],
    }
}

/// A flat lead on the board that changes its width: its inner end, where it changes and its outer
/// end, out along the side of its place, and half its width before and after that.
pub(super) fn stepped(place: Place, ends: [f64; 3], halves: [f64; 2], thickness: f64) -> Shape {
    let [inner, shoulder, outer] = ends;
    let [near, far] = halves;
    let (o, a) = (place.side.out(), place.side.along());
    let line = [
        (inner, -near),
        (shoulder, -near),
        (shoulder, -far),
        (outer, -far),
        (outer, far),
        (shoulder, far),
        (shoulder, near),
        (inner, near),
    ];
    let at = |(s, w): (f64, f64)| {
        let w = w + place.along;
        [o[0] * s + a[0] * w, o[1] * s + a[1] * w]
    };
    let mut ring: Vec<[f64; 2]> = line.into_iter().map(at).collect();
    if o[0] * a[1] - o[1] * a[0] < 0.0 {
        ring.reverse();
    }
    ring.dedup();
    Shape::Prism {
        ring,
        z0: 0.0,
        z1: thickness,
    }
}

/// A straight round bar.
pub(crate) fn bar(from: [f64; 3], to: [f64; 3], diameter: f64) -> Shape {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let l = dx.hypot(dy);
    Shape::Rod {
        path: vec![from, to],
        across: if l > 1e-9 {
            [-dy / l, dx / l]
        } else {
            [1.0, 0.0]
        },
        section: Section::Round(diameter),
        tips: [Tip::Blunt; 2],
    }
}

/// A piece of a body. Without a colour it has the body's.
pub(super) fn part(
    name: &'static str,
    color: Option<Rgba>,
    material: Material,
    shape: Shape,
) -> Part {
    Part {
        name,
        color,
        material,
        shape,
    }
}

/// The plain body of a part.
pub(super) fn body(shape: Shape) -> Vec<Part> {
    vec![part("body", None, Material::Body, shape)]
}

/// The kind of a body made of parts.
pub(super) const PARTS: BodyKind = BodyKind::Parts;

/// A line with its corners rounded to `radius`, or as much as fits.
pub(super) fn bent(line: &[[f64; 2]], radius: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for (i, p) in line.iter().enumerate() {
        if i == 0 || i == line.len() - 1 {
            out.push(*p);
        } else {
            plan::corner(&mut out, line[i - 1], *p, line[i + 1], radius);
        }
    }
    out
}

/// A line in the upright plane through `origin` that `out` points along: distance along `out`,
/// height.
pub(super) fn rod(origin: [f64; 2], out: [f64; 2], line: &[[f64; 2]], section: Section) -> Shape {
    Shape::Rod {
        path: (line.iter())
            .map(|p| [origin[0] + out[0] * p[0], origin[1] + out[1] * p[0], p[1]])
            .collect(),
        across: [-out[1], out[0]],
        section,
        tips: [Tip::Blunt; 2],
    }
}

/// The same line with other tips, at its start and at its end.
pub(super) fn tipped(mut shape: Shape, at: [Tip; 2]) -> Shape {
    if let Shape::Rod { tips, .. } = &mut shape {
        *tips = at;
    }
    shape
}

/// Least height of the narrow part of a J-lead above the board, mm.
const NARROW: f64 = 1.0;

/// A place in a row of leads.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub side: Side,
    /// Centre along the side.
    pub along: f64,
    pub width: f64,
}

impl Place {
    /// The point `s` out from the package centre.
    pub fn at(self, s: f64) -> [f64; 2] {
        let (o, a) = (self.side.out(), self.side.along());
        [o[0] * s + a[0] * self.along, o[1] * s + a[1] * self.along]
    }

    /// Its land, one of a pair at the ends of a lead.
    pub fn land(self, id: impl Into<String>, pair: LandPair, o: &Options) -> Land {
        let size = if self.side.out()[0] == 0.0 {
            [pair.x, pair.length()]
        } else {
            [pair.length(), pair.x]
        };
        Land {
            side: Some(self.side),
            ..free_land(id, self.at(pair.pitch() / 2.0), size, land_shape(o), o)
        }
    }

    /// An outline in plan, counter-clockwise, of points that say how far in they are from the side,
    /// `edge` from the package centre, and how far along it from the place.
    pub fn ring(self, edge: f64, points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
        let (out, along) = (self.side.out(), self.side.along());
        let at = |[deep, v]: [f64; 2]| {
            let (s, w) = (edge - deep, self.along + v);
            [out[0] * s + along[0] * w, out[1] * s + along[1] * w]
        };
        let mut ring: Vec<[f64; 2]> = points.into_iter().map(at).collect();
        if signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        ring
    }

    /// A strip as wide as the lead that follows a line of distances from the centre and heights.
    pub fn strip(self, line: &[[f64; 2]], thickness: f64) -> Shape {
        let section = Section::Flat {
            width: self.width,
            thickness,
        };
        rod(self.at(0.0), self.side.out(), line, section)
    }

    /// The lead that stands on the board from `inner` to `outer`.
    pub fn lead(self, inner: f64, outer: f64, shapes: Vec<Shape>) -> Lead {
        let deep = outer - inner;
        let size = if self.side.out()[0] == 0.0 {
            [self.width, deep]
        } else {
            [deep, self.width]
        };
        Lead::Formed {
            side: Some(self.side),
            seat: Seat {
                center: self.at(f64::midpoint(inner, outer)),
                size,
                round: false,
            },
            shapes,
        }
    }

    /// A J-lead: out of the body at the height `exit`, down at `outer`, and curled in under it to
    /// where it touches the board at `contact`. From the body down to the bend it can have another
    /// width, that of its `shoulder`.
    pub fn j_lead(
        self,
        edge: f64,
        [outer, contact]: [f64; 2],
        exit: f64,
        thickness: f64,
        shoulder: Option<f64>,
    ) -> Lead {
        let t = thickness;
        let line = outer - t / 2.0;
        let inner = (2.0 * contact - outer).min(line - 1.5 * t);
        let radius = ((line - inner) / 2.0).min(0.6 * exit - t).max(0.0);
        // The curl, and the narrow part of the lead, end here.
        let round = t / 2.0 + radius + 0.02;
        let bend = round.max(NARROW).min(0.7 * exit).max(round);
        // With ends so long that the curl is round, which are then cut.
        let far = bend + radius + t;
        let mut foot = bent(
            &[[line, far], [line, t / 2.0], [inner, t / 2.0], [inner, far]],
            radius,
        );
        if let [first, .., last] = &mut foot[..] {
            (first[1], last[1]) = (bend, round);
        }
        let top = bent(&[[edge - 0.2, exit], [line, exit], [line, bend]], 1.5 * t);
        let shapes = if let Some(width) = shoulder {
            let wide = Place { width, ..self };
            vec![self.strip(&foot, t), wide.strip(&top, t)]
        } else {
            let whole: Vec<[f64; 2]> = top.into_iter().chain(foot.into_iter().skip(1)).collect();
            vec![self.strip(&whole, t)]
        };
        let at = contact.min(outer - t);
        self.lead(at - t / 2.0, at + t / 2.0, shapes)
    }

    /// A lead that leaves the body at the height `exit`, runs down its side and in under it.
    pub fn inward(self, edge: f64, tip: f64, foot: f64, exit: f64, thickness: f64) -> Lead {
        let t = thickness;
        let line = tip - t / 2.0;
        let path = bent(
            &[
                [(edge - 0.2).min(line - t), exit],
                [line, exit],
                [line, t / 2.0],
                [tip - foot, t / 2.0],
            ],
            t,
        );
        self.lead(tip - foot, tip, vec![self.strip(&path, t)])
    }

    /// The metal of a castellation: under the body and up its side.
    pub fn castellation(self, edge: f64, length: f64, height: f64) -> Lead {
        let thin = 0.03;
        let path = [
            [edge - length, thin / 2.0],
            [edge, thin / 2.0],
            [edge, height],
        ];
        self.lead(edge - length, edge, vec![self.strip(&path, thin)])
    }
}
