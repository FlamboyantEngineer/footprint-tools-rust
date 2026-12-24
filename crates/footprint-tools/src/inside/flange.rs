//! The inside of a flange-mounted part: the die on the metal that its flange is, and the leads that
//! end beside it in pads for the bond wires.
//!
//! The plane is that of the flange: across the part, and along it from its leads to its other end.

use super::{Area, DIE, LEAST_FINGER, PADDLE, WALL, thickness, unfit};
use crate::Error;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Lead, Package, PlateAxis, Section, Shape};
use crate::solid::{Material, Rgba, Solid};
use crate::spec::Inside;

/// Share of the plate under the plastic that the usual die covers each way.
const ON_PLATE: f64 = 0.6;
/// How far the leads go on inside, and at least beside the metal, as shares of the plastic along the
/// part.
const LEAD: f64 = 0.15;
const BESIDE: f64 = 0.06;
/// Width of the pad at the end of a lead, as a share of the lead's.
const BOND_PAD: f64 = 1.7;
/// Thickness of the metal behind a plastic body, whose flange shows only its back, as a share of the
/// body's.
const METAL: f64 = 0.28;
/// Least mold compound between the metal and the leads over it, mm.
const UNDER_LEADS: f64 = 0.1;
/// How much of its depth the plastic may lose at the end where its face slopes, as a share.
const SLOPE: f64 = 0.22;

/// The metal that shows, when the die in plastic lies on it.
pub(super) fn plate(body: &Body) -> Option<&Shape> {
    let plastic = |p: &&crate::package::Part| p.name == "body" && p.material == Material::Body;
    body.parts.iter().find(plastic)?;
    let flange = body.parts.iter().find(|p| p.name == "flange")?;
    matches!(flange.shape, Shape::Plate { .. }).then_some(&flange.shape)
}

/// A lead where it enters the plastic.
struct End<'a> {
    number: &'a str,
    across: f64,
    width: f64,
    /// Where it ends in the plastic.
    inner: f64,
    /// Its two faces, as depths over the metal.
    depth: [f64; 2],
}

/// The space of the part over its metal.
struct Space {
    facing: PlateAxis,
    /// Where the face of the metal is, along the way it faces, and which way the plastic is.
    face: f64,
    up: f64,
}

impl Space {
    fn depth(&self, at: f64) -> f64 {
        (at - self.face) * self.up
    }

    /// A plate between two depths.
    fn solid(
        &self,
        (name, color, material): (&str, Rgba, Material),
        ring: Vec<[f64; 2]>,
        holes: &[([f64; 2], f64)],
        depth: [f64; 2],
    ) -> Solid {
        let ends = depth.map(|d| self.face + self.up * d);
        let shape = Shape::Plate {
            ring,
            holes: holes.to_vec(),
            from: ends[0].min(ends[1]),
            to: ends[0].max(ends[1]),
            facing: self.facing,
        };
        shape_solid(name, color, material, &shape, None)
    }

    fn lead(&self, number: &str, area: Area, depth: [f64; 2]) -> Solid {
        let of = format!("pin_{number}");
        let of = (of.as_str(), colors::LEADFRAME, Material::Metal);
        self.solid(of, area.ring(), &[], depth)
    }

    /// Bounds of the plastic in the plane, and along the way the metal faces.
    fn plastic(&self, body: &Body) -> Option<(Area, [f64; 2])> {
        let parts = body.parts.iter().filter(|p| p.material == Material::Body);
        let bounds = parts.map(|p| {
            let s = shape_solid(p.name, colors::LEADFRAME, p.material, &p.shape, None);
            let (lo, hi) = s.bounds();
            let (along, out) = self.axes();
            let area = Area {
                lo: [lo[0], lo[along]],
                hi: [hi[0], hi[along]],
            };
            (area, [lo[out], hi[out]])
        });
        bounds.reduce(|(a, x), (b, y)| (a.with(b), [x[0].min(y[0]), x[1].max(y[1])]))
    }

    /// Which axes go along the part and out of its metal.
    fn axes(&self) -> (usize, usize) {
        if self.facing == PlateAxis::Front {
            (2, 1)
        } else {
            (1, 2)
        }
    }

    fn end<'a>(&self, number: &'a str, lead: &Lead) -> Option<End<'a>> {
        let Lead::Formed { shapes, .. } = lead else {
            return None;
        };
        let made = |across, width, inner, sides: [f64; 2]| {
            let [a, b] = sides.map(|at| self.depth(at));
            End {
                number,
                across,
                width,
                inner,
                depth: [a.min(b), a.max(b)],
            }
        };
        // The last piece is the one at the body.
        match shapes.last()? {
            Shape::Plate { ring, from, to, .. } => {
                let end = ring.iter().map(|p| p[1]).reduce(f64::max)?;
                let there = ring.iter().filter(|p| p[1] > end - 1e-9).map(|p| p[0]);
                let lo = there.clone().reduce(f64::min)?;
                let hi = there.reduce(f64::max)?;
                Some(made(f64::midpoint(lo, hi), hi - lo, end, [*from, *to]))
            }
            Shape::Rod { path, section, .. } => {
                let p = path.last()?;
                let (width, thick) = match section {
                    Section::Flat { width, thickness } => (*width, *thickness),
                    Section::Round(d) => (*d, *d),
                };
                let at = p[self.axes().1];
                Some(made(
                    p[0],
                    width,
                    p[self.axes().0],
                    [at - thick / 2.0, at + thick / 2.0],
                ))
            }
            _ => None,
        }
    }
}

/// The lead that is one piece with the metal: the middle one, or the first of two.
fn joined(count: usize) -> Option<usize> {
    match count {
        2 => Some(0),
        n if n % 2 == 1 => Some(n / 2),
        _ => None,
    }
}

/// Builds the leads and the die on the `flange` of a part.
///
/// # Errors
/// When the die does not fit into the plastic over the metal.
pub(super) fn build(asked: &Inside, flange: &Shape, pkg: &Package) -> Result<Vec<Solid>, Error> {
    let Shape::Plate {
        ring,
        holes,
        from,
        to,
        facing,
    } = flange
    else {
        return Ok(Vec::new());
    };
    let mut space = Space {
        facing: *facing,
        face: *to,
        up: 1.0,
    };
    let Some((plastic, [near, far])) = space.plastic(&pkg.body) else {
        return Ok(Vec::new());
    };
    if from - near > far - to {
        (space.face, space.up) = (*from, -1.0);
    }
    let whole = space.depth(if space.up > 0.0 { far } else { near });
    let mut ends: Vec<End> = (pkg.leads()).filter_map(|(n, l)| space.end(n, l)).collect();
    ends.sort_by(|a, b| a.across.total_cmp(&b.across));
    let under = ends.iter().map(|e| e.depth[0]).reduce(f64::min);

    let corners = ring.iter().map(|p| Area { lo: *p, hi: *p });
    let metal = corners.reduce(Area::with).unwrap_or(plastic);
    // Where only the back of the metal shows, the rest of it is in the plastic.
    let shown = to - from;
    let least = under.unwrap_or(whole) - UNDER_LEADS;
    let hidden = (METAL * (whole + shown) - shown).min(least);
    let covered = plastic.holds(metal) && hidden > 0.0;
    let top = if covered { hidden } else { 0.0 };

    let long = plastic.size()[1];
    let start = plastic.lo[1];
    let gap = 0.03 * plastic.size()[0];
    let end = (start + LEAD * long).max(metal.lo[1] + BESIDE * long);
    let mut room = metal.within(plastic.grown(-WALL));
    room.lo[1] = room.lo[1].max(end + gap);
    for ([_, s], d) in holes {
        // The die is between the leads and the hole.
        if s - d / 2.0 < plastic.hi[1] {
            room.hi[1] = room.hi[1].min(s - d / 2.0 - gap);
        }
    }
    let at = asked.die_at.unwrap_or(room.center());
    let size = asked
        .die
        .unwrap_or_else(|| room.usual(at, room.size().map(|v| ON_PLATE * v)));
    let die = Area::about(at, size);
    if !room.holds(die) || size.iter().any(|v| *v <= 0.0) {
        return Err(unfit(die, room));
    }
    let most = (1.0 - SLOPE) * (whole - top) - WALL;
    let thick = thickness(asked, most)?;

    let mut solids = Vec::new();
    if asked.leadframe {
        if covered {
            let of = (PADDLE, colors::LEADFRAME, Material::Metal);
            solids.push(space.solid(of, ring.clone(), holes, [0.0, top]));
        }
        let one = joined(ends.len());
        let pitch = ends.windows(2).filter_map(|w| match w {
            [a, b] => Some(b.across - a.across),
            _ => None,
        });
        let pitch = pitch.reduce(f64::min).unwrap_or(f64::INFINITY);
        let wall = plastic.grown(-WALL);
        for (i, e) in ends.iter().enumerate() {
            let middle = |width: f64, [lo, hi]: [f64; 2]| Area {
                lo: [e.across - width / 2.0, lo],
                hi: [e.across + width / 2.0, hi],
            };
            let own = one == Some(i);
            // Thin metal between them, as where the leads leave it at its own level.
            if !own && e.depth[0] < top + UNDER_LEADS / 2.0 {
                continue;
            }
            let neck = f64::midpoint(start, end).max(e.inner);
            let width = if own {
                e.width
            } else {
                (BOND_PAD * e.width).min(0.75 * pitch).max(e.width)
            };
            let pad = middle(width, [neck, end]);
            let pad = Area {
                lo: [pad.lo[0].max(wall.lo[0]), pad.lo[1]],
                hi: [pad.hi[0].min(wall.hi[0]), pad.hi[1]],
            };
            if pad.size()[0] < LEAST_FINGER {
                continue;
            }
            if neck > e.inner {
                solids.push(space.lead(e.number, middle(e.width, [e.inner, neck]), e.depth));
            }
            // The one that is the metal goes down to it.
            let depth = if own {
                [top.min(e.depth[0]), e.depth[1]]
            } else {
                e.depth
            };
            solids.push(space.lead(e.number, pad, depth));
        }
    }
    let of = (DIE, colors::SILICON, Material::Body);
    solids.push(space.solid(of, die.ring(), &[], [top, top + thick]));
    Ok(solids)
}
