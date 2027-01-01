//! The inside of a flange-mounted part: the die on the metal that its flange is, and the leads that
//! end beside it in pads for the bond wires.
//!
//! Full packs have that metal inside the plastic, and single in-line parts an upright lead frame.
//!
//! The plane is that of the flange: across the part, and along it from its leads to its other end.

use super::{
    Area, DIE, LEAST_FINGER, PADDLE, TIE_BAR, WALL, die_in, hollow_out, spacing, thickness,
};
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

/// The metal inside a full pack.
pub(super) struct Pack {
    pub(super) plate: Shape,
    /// Where the plastic over it gets thinner, along the part.
    pub(super) end: f64,
}

/// Plastic behind the metal of a full pack, as a share of its thickness.
const BEHIND: f64 = 0.12;

/// The metal that a body has inside which is plastic on all sides; `None` for any other body.
pub(super) fn full_pack(body: &Body) -> Option<Pack> {
    if body.parts.iter().any(|p| p.material != Material::Body) {
        return None;
    }
    let named = |name: &str| body.parts.iter().find(|p| p.name == name);
    let face = named("body")?;
    let Shape::Plate {
        ring,
        holes,
        from,
        to,
        facing,
    } = &named("back").unwrap_or(face).shape
    else {
        return None;
    };
    let mut space = Space {
        facing: *facing,
        face: *from,
        up: 1.0,
    };
    let (all, [near, far]) = space.plastic(body)?;
    let whole = far - near;
    // The leads stand in front of the metal, and so does the thicker plastic.
    if *facing == PlateAxis::Front || far - to < from - near {
        (space.face, space.up) = (*to, -1.0);
    }
    let bounds = shape_solid("", colors::LEADFRAME, Material::Body, &face.shape, None).bounds();
    let along = space.axes().0;
    let end = bounds.1[along].min(all.hi[1]);
    let [wide, long] = all.size();
    let edge = 0.08 * wide;
    let cut = 0.06 * wide;
    let [x0, x1] = [all.lo[0] + edge, all.hi[0] - edge];
    let [s0, s1] = [all.lo[1] + 0.18 * long, all.hi[1] - 0.06 * long];
    if ring.len() < 3 {
        return None;
    }
    let depth = [BEHIND * whole, (BEHIND + METAL) * whole].map(|d| space.face + space.up * d);
    Some(Pack {
        plate: Shape::Plate {
            ring: vec![
                [x0, s0],
                [x1, s0],
                [x1, s1 - cut],
                [x1 - cut, s1],
                [x0 + cut, s1],
                [x0, s1 - cut],
            ],
            holes: holes.iter().map(|(at, d)| (*at, d + edge)).collect(),
            from: depth[0].min(depth[1]),
            to: depth[0].max(depth[1]),
            facing: *facing,
        },
        end,
    })
}

/// A lead where it enters the plastic.
pub(super) struct End<'a> {
    pub(super) number: &'a str,
    pub(super) across: f64,
    pub(super) width: f64,
    /// Where it ends in the plastic.
    pub(super) inner: f64,
    /// Its two faces, as depths over the metal.
    pub(super) depth: [f64; 2],
}

impl End<'_> {
    /// Width of the pad at its end, where the leads are `pitch` apart.
    fn bond_pad(&self, pitch: f64) -> f64 {
        (BOND_PAD * self.width).min(0.75 * pitch).max(self.width)
    }
}

/// The space of the part over its metal.
pub(super) struct Space {
    pub(super) facing: PlateAxis,
    /// Where the face of the metal is, along the way it faces, and which way the plastic is.
    pub(super) face: f64,
    pub(super) up: f64,
}

impl Space {
    /// The space in front of an upright lead frame, the leads in their order across, and the thickness of the
    /// frame: that of flat leads, but no more than `most`, as wires are thicker. `None` without leads.
    pub(super) fn upright(pkg: &Package, most: f64) -> Option<(Self, Vec<End<'_>>, f64)> {
        let level = Space {
            facing: PlateAxis::Front,
            face: 0.0,
            up: -1.0,
        };
        let mut ends: Vec<End> = (pkg.leads()).filter_map(|(n, l)| level.end(n, l)).collect();
        ends.sort_by(|p, q| p.across.total_cmp(&q.across));
        let [back, front] = ends.first()?.depth;
        let sheet = (front - back).min(most);
        let face = -(f64::midpoint(back, front) + sheet / 2.0);
        Some((Space { face, ..level }, ends, sheet))
    }

    pub(super) fn depth(&self, at: f64) -> f64 {
        (at - self.face) * self.up
    }

    /// A plate between two depths.
    pub(super) fn solid(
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

    /// A place in the plane at a depth over the metal.
    pub(super) fn point(&self, [across, along]: [f64; 2], depth: f64) -> [f64; 3] {
        let out = self.face + self.up * depth;
        match self.facing {
            PlateAxis::Front => [across, out, along],
            PlateAxis::Up | PlateAxis::Side => [across, along, out],
        }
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

    pub(super) fn end<'a>(&self, number: &'a str, lead: &Lead) -> Option<End<'a>> {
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

/// The name of the metal under the die, that of the lead which is one piece with it.
fn metal_name(joined: Option<usize>, ends: &[End]) -> String {
    let lead = joined.and_then(|i| ends.get(i));
    lead.map_or_else(|| PADDLE.to_owned(), |e| format!("pin_{}", e.number))
}

/// Takes from the flange that shows, which the leads stand in front of, what is not of its metal: a
/// pocket around every lead that is as far back as its face, and the space of the one that is joined to
/// it. `inner` are the leads in the plastic.
pub(super) fn clear(pkg: &Package, inner: &[Solid], all: &mut [Solid]) {
    let Some(Shape::Plate {
        ring,
        from,
        to,
        facing,
        ..
    }) = plate(&pkg.body)
    else {
        return;
    };
    let mut space = Space {
        facing: *facing,
        face: *to,
        up: 1.0,
    };
    let (Some((_, [near, far])), Some(metal)) = (space.plastic(&pkg.body), Area::around(ring))
    else {
        return;
    };
    if from - near > far - to {
        (space.face, space.up) = (*from, -1.0);
    }
    let mut ends: Vec<End> = (pkg.leads()).filter_map(|(n, l)| space.end(n, l)).collect();
    ends.sort_by(|a, b| a.across.total_cmp(&b.across));
    let one = joined(ends.len());
    let mut spaces: Vec<Solid> = Vec::new();
    for (i, e) in ends.iter().enumerate() {
        if one == Some(i) {
            let name = format!("pin_{}", e.number);
            let own = all.iter().chain(inner).filter(|s| s.name == name);
            spaces.extend(own.cloned());
        } else if e.depth[0] < UNDER_LEADS / 2.0 && e.inner > metal.lo[1] - UNDER_LEADS {
            let half = e.width / 2.0 + UNDER_LEADS;
            let pocket = Area {
                lo: [e.across - half, metal.lo[1] - 1.0],
                hi: [e.across + half, e.inner + UNDER_LEADS],
            };
            let of = ("", colors::LEADFRAME, Material::Metal);
            let depth = [e.depth[0] - UNDER_LEADS, 1.0];
            spaces.push(space.solid(of, pocket.ring(), &[], depth));
        }
    }
    hollow_out(all, &["flange"], &spaces.iter().collect::<Vec<_>>());
}

/// Builds the leads and the die on the `flange` of a part. In a full pack that metal is inside, and
/// `pack` is where the plastic over it ends or gets thinner.
///
/// # Errors
/// When the die does not fit into the plastic over the metal.
pub(super) fn build(
    asked: &Inside,
    flange: &Shape,
    pack: Option<f64>,
    pkg: &Package,
) -> Result<Vec<Solid>, Error> {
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

    let metal = Area::around(ring).unwrap_or(plastic);
    // Where only the back of the metal shows, the rest of it is in the plastic.
    let shown = to - from;
    let least = under.unwrap_or(whole) - UNDER_LEADS;
    let hidden = (METAL * (whole + shown) - shown).min(least);
    let covered = pack.is_none() && plastic.holds(metal) && hidden > 0.0;
    let top = if covered { hidden } else { 0.0 };

    let long = plastic.size()[1];
    let start = plastic.lo[1];
    let gap = 0.03 * plastic.size()[0];
    let end = (start + LEAD * long).max(metal.lo[1] + BESIDE * long);
    let mut room = metal.within(plastic.grown(-WALL));
    room.lo[1] = room.lo[1].max(end + gap);
    if let Some(end) = pack {
        room.hi[1] = room.hi[1].min(end - gap);
    }
    for ([_, s], d) in holes {
        // The die is between the leads and the hole.
        if s - d / 2.0 < plastic.hi[1] {
            room.hi[1] = room.hi[1].min(s - d / 2.0 - gap);
        }
    }
    let die = die_in(
        room,
        asked,
        room.center(),
        room.size().map(|v| ON_PLATE * v),
    )?;
    let most = (1.0 - SLOPE) * (whole - top) - WALL;
    let thick = thickness(asked, most)?;

    let mut solids = Vec::new();
    if asked.leadframe {
        if covered {
            let of = (PADDLE, colors::LEADFRAME, Material::Metal);
            solids.push(space.solid(of, ring.clone(), holes, [0.0, top]));
        }
        let one = joined(ends.len());
        if pack.is_some() {
            // One piece of metal with that lead.
            let name = metal_name(one, &ends);
            let (color, metal) = (colors::LEADFRAME, Material::Metal);
            solids.push(shape_solid(&name, color, metal, flange, None));
        }
        let pitch = spacing(ends.iter().map(|e| e.across)).unwrap_or(f64::INFINITY);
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
            let width = if own { e.width } else { e.bond_pad(pitch) };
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

/// Share of an upright body, from its foot, that the leads take, and that the metal under the die is
/// wide.
const FOOT: f64 = 0.28;
const ACROSS: f64 = 0.62;
/// Share of the metal that the usual die covers each way.
const ON_PADDLE: f64 = 0.6;

/// Builds the upright lead frame of a single in-line part, with the die on its front. The middle lead of
/// a few goes to the metal under the die; that of many is held at its sides.
///
/// # Errors
/// When the die does not fit into the plastic in front of the metal.
pub(super) fn upright(asked: &Inside, pkg: &Package) -> Result<Vec<Solid>, Error> {
    let b = &pkg.body;
    let Some((space, ends, sheet)) = Space::upright(pkg, 0.4) else {
        return Ok(Vec::new());
    };
    let metal = [-sheet, 0.0];
    let wall = WALL.max(0.03 * b.x.min(b.z1 - b.z0));
    let plastic = Area {
        lo: [b.at[0] - b.x / 2.0, b.z0],
        hi: [b.at[0] + b.x / 2.0, b.z1],
    };
    let high = plastic.size()[1];
    let foot = plastic.lo[1] + FOOT * high;
    let top = plastic.hi[1] - wall.max(0.1 * high);
    let half = ACROSS * b.x / 2.0;
    let paddle = Area {
        lo: [b.at[0] - half, foot + 0.05 * high],
        hi: [b.at[0] + half, top],
    };
    let most = paddle.size().map(|v| ON_PADDLE * v);
    let die = die_in(paddle, asked, paddle.center(), most)?;
    let front = space.depth(b.at[1] - b.y / 2.0) - WALL;
    let thick = thickness(asked, front)?;
    let mut solids = Vec::new();
    if asked.leadframe {
        let one = joined(ends.len()).filter(|_| ends.len() < 8);
        let name = metal_name(one, &ends);
        let frame = |name: &str, area: Area| {
            let of = (name, colors::LEADFRAME, Material::Metal);
            space.solid(of, area.ring(), &[], metal)
        };
        solids.push(frame(&name, paddle));
        if one.is_none() {
            let z = [paddle.hi[1] - 0.2 * paddle.size()[1], paddle.hi[1]];
            let sides = [
                [plastic.lo[0] + wall, paddle.lo[0]],
                [paddle.hi[0], plastic.hi[0] - wall],
            ];
            for x in sides {
                let bar = Area {
                    lo: [x[0], z[0]],
                    hi: [x[1], z[1]],
                };
                solids.push(frame(TIE_BAR, bar));
            }
        }
        let pitch = spacing(ends.iter().map(|e| e.across)).unwrap_or(f64::INFINITY);
        for (i, e) in ends.iter().enumerate() {
            let own = one == Some(i);
            let wide = if own { e.width } else { e.bond_pad(pitch) };
            let most = plastic.grown(-wall);
            let pad = Area {
                lo: [(e.across - wide / 2.0).max(most.lo[0]), e.inner],
                hi: [
                    (e.across + wide / 2.0).min(most.hi[0]),
                    if own { paddle.lo[1] } else { foot },
                ],
            };
            solids.push(frame(&format!("pin_{}", e.number), pad));
        }
    }
    let of = (DIE, colors::SILICON, Material::Body);
    solids.push(space.solid(of, die.ring(), &[], [0.0, thick]));
    Ok(solids)
}
