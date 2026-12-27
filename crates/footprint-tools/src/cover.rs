//! The solids of a metal cover over the die of a grid array: a plate, stamped up in the middle where it
//! is raised, and the laminate under it.

use crate::boolean::join;
use crate::model::colors;
use crate::package::{Cover, Raised};
use crate::solid::{Material, P3, Rgba, Solid};

/// Thickness of the solder mask on both sides of the laminate, mm.
const MASK: f64 = 0.02;
/// Edges in a quarter of a circle, in plan, and in a bend of the slope.
const QUARTER: usize = 4;
const BEND: usize = 2;
/// Radius of the corners of the cover, as a share of its shorter side, and of the raised flat.
const CORNER: f64 = 0.03;
const TOP_CORNER: f64 = 0.05;
/// Radius of the bends at both ends of the slope, as a share of its height.
const BENDS: f64 = 0.5;
/// Width of the foot of a flat cover, on every side, as a share of its shorter side, and the thickness
/// of its roof as a share of its height.
const FOOT: f64 = 0.12;
const ROOF: f64 = 0.5;

/// The name of the solid of a cover.
pub(crate) const COVER: &str = "cover";

/// A rectangle with round corners about the origin, counter-clockwise, and the way out at each point.
fn rounded(size: [f64; 2], radius: f64) -> Vec<([f64; 2], [f64; 2])> {
    let [x, y] = size.map(|v| v / 2.0 - radius);
    let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
    let mut out = Vec::with_capacity(4 * (QUARTER + 1));
    for (k, c) in corners.into_iter().enumerate() {
        for j in 0..=QUARTER {
            let turn = 2.0 + k as f64 + j as f64 / QUARTER as f64;
            let (s, c0) = (turn * std::f64::consts::FRAC_PI_2).sin_cos();
            out.push(([c[0] + radius * c0, c[1] + radius * s], [c0, s]));
        }
    }
    out
}

fn ring(size: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    rounded(size, radius).into_iter().map(|(p, _)| p).collect()
}

/// A height of the slope: how far out from the flat of the top, and the angle of the surface there.
struct Step {
    out: f64,
    z: f64,
    angle: f64,
}

/// The slope from the brim, which is so wide, up to the top, with a bend at each end.
fn steps(slope: f64, brim: f64, [low, high]: [f64; 2]) -> Vec<Step> {
    let rise = high - low;
    let angle = rise.atan2(slope);
    // Neither bend takes more than a third of the slope, or more than half of the brim.
    let most = (slope / 3.0).min(brim / 2.0);
    let reach = (BENDS * rise * (angle / 2.0).tan()).min(most);
    let radius = reach / (angle / 2.0).tan();
    let part = |k: usize| angle * k as f64 / BEND as f64;
    let foot = (0..=BEND).map(|k| {
        let a = part(k);
        Step {
            out: slope + reach - radius * a.sin(),
            z: low + radius * (1.0 - a.cos()),
            angle: a,
        }
    });
    let head = (0..=BEND).rev().map(|k| {
        let a = part(k);
        Step {
            out: radius * a.sin() - reach,
            z: high - radius * (1.0 - a.cos()),
            angle: a,
        }
    });
    foot.chain(head).collect()
}

impl Raised {
    /// The radius of the corners of the flat of its top.
    fn corner(&self) -> f64 {
        TOP_CORNER * self.top[0].min(self.top[1])
    }

    /// The raised part of a cover over its brim.
    fn solid(&self, brim: f64, color: Rgba, z: [f64; 2]) -> Solid {
        let steps = steps(self.slope, brim, z);
        // The bend at the top is drawn in, and keeps some of the corner.
        let inward = steps.last().map_or(0.0, |s| -s.out);
        let corner = self.corner().max(inward + 0.02);
        let rings: Vec<_> = (steps.iter())
            .map(|s| rounded(self.top.map(|v| v + 2.0 * s.out), corner + s.out))
            .collect();
        let plans: Vec<Vec<[f64; 2]>> = (rings.iter())
            .map(|r| r.iter().map(|(p, _)| *p).collect())
            .collect();
        let sections: Vec<(&[[f64; 2]], f64)> = (plans.iter().zip(&steps))
            .map(|(p, s)| (p.as_slice(), s.z))
            .collect();
        let mut solid = Solid::loft(COVER, color, Material::Metal, &sections);
        for (ring, s) in rings.iter().zip(&steps) {
            let (sin, cos) = s.angle.sin_cos();
            let normal = |[x, y]: [f64; 2]| -> P3 { [x * sin, y * sin, cos] };
            let smooth = ring
                .iter()
                .map(|(p, way)| [[p[0], p[1], s.z], normal(*way)]);
            solid.blends.extend(smooth);
        }
        solid
    }
}

impl Cover {
    /// Width of the brim beside the slope, where it is least; 0 for a flat cover.
    pub fn brim_width(&self) -> f64 {
        let beside = |r: &Raised| [0, 1].map(|k| (self.size[k] - r.top[k]) / 2.0 - r.slope);
        self.raised.as_ref().map_or(0.0, |r| {
            let [x, y] = beside(r);
            x.min(y)
        })
    }

    /// The space under it from the height `under`, where the laminate ends, and the size of its
    /// level ceiling with the height of that. A stamped cover is as thick everywhere as its brim, and
    /// a flat one stands on a wide foot. `None` where there is no space.
    pub(crate) fn hollow(&self, [under, z1]: [f64; 2]) -> Option<(Solid, [f64; 2], f64)> {
        let air = |sections: &[(&[[f64; 2]], f64)]| {
            Solid::loft("", colors::CERAMIC, Material::Body, sections)
        };
        let Some(raised) = &self.raised else {
            let foot = FOOT * self.size[0].min(self.size[1]);
            let size = self.size.map(|v| v - 2.0 * foot);
            let ceiling = z1 - ROOF * (z1 - under);
            let plan = ring(size, CORNER * size[0].min(size[1]));
            return Some((air(&[(&plan, under), (&plan, ceiling)]), size, ceiling));
        };
        let angle = (z1 - under - self.brim).atan2(raised.slope);
        // As far inside of the outer surface all the way, over the bends too.
        let inward = self.brim * (angle / 2.0).tan();
        let ceiling = z1 - self.brim;
        let size = raised.top.map(|v| v - 2.0 * inward);
        let corner = raised.corner().max(inward + 0.02) - inward;
        if ceiling <= under || size.iter().any(|v| *v <= 2.0 * corner) {
            return None;
        }
        let low = ring(size.map(|v| v + 2.0 * raised.slope), corner + raised.slope);
        let high = ring(size, corner);
        Some((air(&[(&low, under), (&high, ceiling)]), size, ceiling))
    }

    /// The laminate between the first two heights, with its solder mask, and the cover on it up to the
    /// third.
    pub(crate) fn solids(
        &self,
        outline: &[[f64; 2]],
        [z0, under, z1]: [f64; 3],
        color: Rgba,
    ) -> Vec<Solid> {
        let mask = MASK.min(0.1 * (under - z0));
        let layer = |name: &str, color, z: [f64; 2]| {
            Solid::prism(name, color, Material::Substrate, outline, z[0], z[1])
        };
        let mut solids = vec![
            layer("substrate", colors::CORE, [z0 + mask, under - mask]),
            layer("mask_1", colors::SOLDER_MASK, [z0, z0 + mask]),
            layer("mask_2", colors::SOLDER_MASK, [under - mask, under]),
        ];
        let top = under + self.brim;
        let corner = CORNER * self.size[0].min(self.size[1]);
        let plate = ring(self.size, corner);
        let plate = Solid::prism(COVER, color, Material::Metal, &plate, under, top);
        match &self.raised {
            Some(raised) => {
                let up = raised.solid(self.brim_width(), color, [top, z1]);
                match join(&[&plate, &up]) {
                    Some(whole) => solids.push(whole),
                    None => solids.extend([plate, up]),
                }
            }
            None => solids.push(plate),
        }
        solids
    }
}
