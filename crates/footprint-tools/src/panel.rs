//! The places on a body that take printed markings: flat faces, and the sides of round bodies,
//! around which the ink is wrapped.

use ecad_model::plane2d::ring_contains;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

#[cfg(feature = "serde")]
use serde::Serialize;

use crate::model::{MARK_LIFT, colors};
use crate::plan;
use crate::solid::{Material, Rgba, Solid};
use crate::spec::Face;

/// A place for markings.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Panel {
    /// The side of the body it is on.
    pub face: Face,
    /// Its middle, on the surface.
    pub center: [f64; 3],
    /// Its size: seen from outside, across and up. On the top, along X and along Y.
    pub size: [f64; 2],
    /// Where the body is round.
    pub round: Option<Round>,
    /// How text is turned unless the spec says otherwise, degrees counter-clockwise.
    pub turn: f64,
}

/// The curve of a round body.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Round {
    /// Its radius.
    pub radius: f64,
    /// Whether it lies along X, rather than stands.
    pub lying: bool,
}

impl Face {
    /// Unit vectors across and up the face as it is seen from outside.
    fn frame(self) -> [[f64; 3]; 2] {
        const UP: [f64; 3] = [0.0, 0.0, 1.0];
        match self {
            Face::Top => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            Face::Front => [[1.0, 0.0, 0.0], UP],
            Face::Back => [[-1.0, 0.0, 0.0], UP],
            Face::Left => [[0.0, -1.0, 0.0], UP],
            Face::Right => [[0.0, 1.0, 0.0], UP],
        }
    }

    /// Unit vector out of the face.
    fn out(self) -> [f64; 3] {
        match self {
            Face::Top => [0.0, 0.0, 1.0],
            Face::Front => [0.0, -1.0, 0.0],
            Face::Back => [0.0, 1.0, 0.0],
            Face::Left => [-1.0, 0.0, 0.0],
            Face::Right => [1.0, 0.0, 0.0],
        }
    }

    /// Its name in a spec.
    pub fn name(self) -> &'static str {
        match self {
            Face::Top => "top",
            Face::Front => "front",
            Face::Back => "back",
            Face::Left => "left",
            Face::Right => "right",
        }
    }
}

/// How much of the half circle seen from one side is used, as a multiple of the radius.
const SEEN: f64 = 1.7;

impl Panel {
    /// A flat place.
    pub fn flat(face: Face, center: [f64; 3], size: [f64; 2]) -> Self {
        Panel {
            face,
            center,
            size,
            round: None,
            turn: 0.0,
        }
    }

    /// The same place, for text that is turned by `turn` degrees.
    #[must_use]
    pub fn turned(self, turn: f64) -> Self {
        Panel { turn, ..self }
    }

    /// The sides of a box, `size` in plan about `at`, between two heights.
    pub fn sides(at: [f64; 2], [x, y]: [f64; 2], [z0, z1]: [f64; 2]) -> [Self; 4] {
        [Face::Front, Face::Right, Face::Back, Face::Left].map(|face| {
            let out = face.out();
            let center = [
                at[0] + out[0] * x / 2.0,
                at[1] + out[1] * y / 2.0,
                f64::midpoint(z0, z1),
            ];
            let wide = if out[0] == 0.0 { x } else { y };
            Panel::flat(face, center, [wide, z1 - z0])
        })
    }

    /// The side of a standing round body between two heights, from all four directions.
    pub fn around(at: [f64; 2], radius: f64, z: [f64; 2]) -> [Self; 4] {
        Panel::sides(at, [2.0 * radius; 2], z).map(|p| Panel {
            size: [SEEN * radius, p.size[1]],
            round: Some(Round {
                radius,
                lying: false,
            }),
            ..p
        })
    }

    /// A round body that lies along X with its axis at the height `z`, between two places along
    /// it: from above, from the front and from behind.
    pub fn along(radius: f64, z: f64, [from, to]: [f64; 2]) -> [Self; 3] {
        let middle = f64::midpoint(from, to);
        [Face::Top, Face::Front, Face::Back].map(|face| {
            let out = face.out();
            Panel {
                round: Some(Round {
                    radius,
                    lying: true,
                }),
                ..Panel::flat(
                    face,
                    [middle, out[1] * radius, z + out[2] * radius],
                    [to - from, SEEN * radius],
                )
            }
        })
    }

    /// Where a place given in a spec is measured from: the footprint's origin on the top, and the
    /// middle of the place on the other sides.
    pub fn origin(&self) -> [f64; 2] {
        if self.face == Face::Top {
            [self.center[0], self.center[1]]
        } else {
            [0.0; 2]
        }
    }

    /// Ink on the surface, from its outlines about [`Self::origin`].
    pub fn ink(&self, name: &str, color: Rgba, outlines: &[Vec<Vec<[f64; 2]>>]) -> Option<Solid> {
        let sheet = |shapes: &[Vec<Vec<[f64; 2]>>]| {
            Solid::region_face(name, color, Material::Marking, shapes, 0.0)
        };
        let mut made = match self.round {
            None => sheet(outlines),
            Some(round) => self.wrapped(round, outlines, sheet),
        };
        if self.round.is_none() {
            let origin = self.origin();
            for v in &mut made.vertices {
                *v = self.place([v[0] - origin[0], v[1] - origin[1]], MARK_LIFT);
            }
        }
        (!made.faces.is_empty()).then_some(made)
    }

    /// The color of what is under its middle.
    fn color_under(&self, solids: &[Solid]) -> Option<Rgba> {
        // The surface may be a facet, or stand a little out of the one under it.
        const NEAR: f64 = 0.05;
        let ([u, v], n) = (self.face.frame(), self.face.out());
        let along = |p: &[f64; 3], axis: [f64; 3]| -> f64 {
            (0..3).map(|k| (p[k] - self.center[k]) * axis[k]).sum()
        };
        let mut top: Option<(f64, Rgba)> = None;
        for s in solids {
            for f in &s.faces {
                let corners = || f.iter().map(|&i| &s.vertices[i as usize]);
                let high = corners().fold(f64::NEG_INFINITY, |m, p| m.max(along(p, n)));
                if high.abs() > NEAR || top.is_some_and(|(least, _)| high < least) {
                    continue;
                }
                let ring: Vec<_> = corners().map(|p| [along(p, u), along(p, v)]).collect();
                // Just beside the middle, where two facets of a round body can meet.
                if s.face_normal(f)[0..3]
                    .iter()
                    .zip(n)
                    .map(|(a, b)| a * b)
                    .sum::<f64>()
                    > 0.9
                    && ring_contains(&ring, [1e-4, 1e-4])
                {
                    top = Some((high, s.color));
                }
            }
        }
        top.map(|(_, color)| color)
    }

    /// The color of ink that shows here: `usual`, or black where the surface is about as light.
    pub fn ink_color(&self, usual: Rgba, solids: &[Solid]) -> Rgba {
        let light = |c: Rgba| 0.21 * c[0] + 0.72 * c[1] + 0.07 * c[2];
        match self.color_under(solids) {
            Some(under) if (light(usual) - light(under)).abs() < 0.3 => colors::PRINT,
            _ => usual,
        }
    }

    /// The point `[across, up]` from the middle, `lift` over the flat surface.
    fn place(&self, [a, b]: [f64; 2], lift: f64) -> [f64; 3] {
        let ([u, v], n) = (self.face.frame(), self.face.out());
        [0, 1, 2].map(|k| self.center[k] + a * u[k] + b * v[k] + lift * n[k])
    }

    /// Ink around a round body, cut into strips that are each flat, as its facets are.
    fn wrapped(
        &self,
        Round { radius, lying }: Round,
        outlines: &[Vec<Vec<[f64; 2]>>],
        sheet: impl Fn(&[Vec<Vec<[f64; 2]>>]) -> Solid,
    ) -> Solid {
        let origin = self.origin();
        // The coordinate that goes around.
        let bent = usize::from(lying);
        let mut made = sheet(&[]);
        let points = || outlines.iter().flatten().flatten();
        let reach = |k: usize| {
            points().fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
                [lo.min(p[k] - origin[k]), hi.max(p[k] - origin[k])]
            })
        };
        let ([low, high], [start, end]) = (reach(bent), reach(1 - bent));
        if low > high {
            return made;
        }
        // Strips as wide as the facets of the body or finer, so that their middles are at most
        // 0.01 mm within their edges.
        let mut step = std::f64::consts::TAU / crate::model::sides(2.0 * radius) as f64;
        while radius / (step / 2.0).cos() - radius > 0.01 {
            step /= 2.0;
        }
        // The edges lie as far out as the middles need to clear the body, which is truly round in
        // a STEP file.
        let over = radius / (step / 2.0).cos() + MARK_LIFT;
        // Text does not meet itself behind the body.
        let most = std::f64::consts::PI / step;
        let first = (low / radius / step).floor().max(-most) as i32;
        let last = (high / radius / step).ceil().min(most) as i32;
        for k in first..last {
            let turn = [k, k + 1].map(|k| f64::from(k) * step);
            let edge = turn.map(|t| t * radius);
            let strip = |[a, b]: [f64; 2], [c, d]: [f64; 2]| {
                if lying { [c, a, d, b] } else { [a, c, b, d] }
            };
            let [x0, y0, x1, y1] = strip(edge, [start - 1.0, end + 1.0]);
            let window = plan::rect([
                x0 + origin[0],
                y0 + origin[1],
                x1 + origin[0],
                y1 + origin[1],
            ]);
            let cut = outlines.overlay(&window, OverlayRule::Intersect, FillRule::NonZero);
            let mut piece = sheet(&cut);
            // A chord between the two edges of the strip.
            let ends = turn.map(|t| [over * t.sin(), over * t.cos() - radius]);
            for v in &mut piece.vertices {
                let p = [v[0] - origin[0], v[1] - origin[1]];
                let share = (p[bent] - edge[0]) / (edge[1] - edge[0]);
                let [round, out] = [0, 1].map(|i| ends[0][i] + share * (ends[1][i] - ends[0][i]));
                let flat = if lying { [p[0], round] } else { [round, p[1]] };
                *v = self.place(flat, out);
            }
            crate::model::append(&mut made, piece);
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(half: f64) -> Vec<Vec<Vec<[f64; 2]>>> {
        vec![vec![plan::rect([-half, -half, half, half])]]
    }

    #[test]
    fn ink_faces_outward_on_every_side() {
        for p in Panel::sides([1.0, 2.0], [4.0, 6.0], [1.0, 5.0]) {
            let ink = p.ink("m", [1.0; 4], &square(0.5)).expect("ink");
            let n = ink.face_normal(&ink.faces[0]);
            let out = p.face.out();
            assert!((0..3).all(|k| (n[k] - out[k]).abs() < 1e-9), "{p:?} {n:?}");
        }
    }

    #[test]
    fn ink_follows_a_round_body() {
        let standing = Panel::around([1.0, 0.0], 3.0, [0.0, 8.0]);
        let lying = Panel::along(3.0, 4.0, [-2.0, 6.0]);
        for p in standing.into_iter().chain(lying) {
            let at = p.origin();
            let mut outlines = square(2.0);
            for v in outlines.iter_mut().flatten().flatten() {
                *v = [v[0] + at[0], v[1] + at[1]];
            }
            let ink = p.ink("m", [1.0; 4], &outlines).expect("ink");
            let lying = p.round.is_some_and(|r| r.lying);
            let far = |v: &[f64; 3]| {
                if lying {
                    v[1].hypot(v[2] - 4.0)
                } else {
                    (v[0] - 1.0).hypot(v[1])
                }
            };
            assert!(ink.faces.len() > 5, "{p:?}");
            for v in &ink.vertices {
                assert!((3.0..3.05).contains(&far(v)), "{p:?} {v:?}");
            }
            let area: f64 = ink.faces.iter().map(|f| ink.face_area(f)).sum();
            assert!((area - 16.0).abs() < 0.3, "{p:?} {area}");
        }
    }
}
