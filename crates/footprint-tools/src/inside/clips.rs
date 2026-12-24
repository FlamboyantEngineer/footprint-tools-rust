//! Parts whose lead frame reaches over what is on it: a diode with a clip from its other lead, the
//! pellet of a tantalum capacitor, and the four dies of an in-line bridge rectifier.

use super::flange::Space;
use super::{Area, DIE, DIE_THICKNESS, Entry, GAP, LEAST_FINGER, PELLET, WALL, unfit};
use crate::Error;
use crate::boolean::cut;
use crate::family::bar;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Package, PlateAxis, Shape};
use crate::solid::{Material, Solid};
use crate::spec::Inside;

/// Thickness of a clip, mm, and the most share of the room over the die that it takes.
const CLIP: f64 = 0.2;
const MOST_CLIP: f64 = 0.5;
/// Share of the die that the clip covers along its row.
const OVER: f64 = 0.6;

fn metal(name: &str, area: Area, z: [f64; 2]) -> Solid {
    area.solid(name, colors::LEADFRAME, Material::Metal, z)
}

/// The clip from a lead over the die: up from the lead at the distance `inner`, and over to the die,
/// whose top is at `top`. Empty where there is no room for it.
pub(super) fn over_die(
    lead: Entry<'_>,
    die: Area,
    inner: f64,
    [top, ceiling]: [f64; 2],
    side_wall: f64,
) -> Vec<Solid> {
    let thick = CLIP.min(MOST_CLIP * (ceiling - top));
    let (out, along) = (lead.side.out(), lead.side.along());
    let post = inner.max(die.reach(lead.side) + LEAST_FINGER);
    let end = (post + thick.max(lead.end - inner + 0.02)).min(side_wall);
    if thick < 0.02 || end - post < 0.02 {
        return Vec::new();
    }
    let [low, high] = die.along(lead.side);
    let (from, to) = (lead.along - lead.width / 2.0, lead.along + lead.width / 2.0);
    let middle = f64::midpoint(low, high);
    let half = (OVER * (high - low)).min(lead.width) / 2.0;
    let at = middle.clamp(from + half, to - half);
    // Past the middle of the die by a quarter of it.
    let reach = die.reach(lead.side);
    let long = [0, 1].map(|k| (out[k] * die.size()[k]).abs());
    let far = reach - 0.75 * (long[0] + long[1]);
    let area = |s: [f64; 2]| {
        let corner = |s: f64, t: f64| [0, 1].map(|k| out[k] * s + along[k] * t);
        let (p, q) = (corner(s[0], at - half), corner(s[1], at + half));
        Area { lo: p, hi: p }.with(Area { lo: q, hi: q })
    };
    let name = format!("pin_{}", lead.number);
    vec![
        metal(&name, area([far, end]), [top, top + thick]),
        metal(&name, area([post, end]), [lead.z[0], top + thick]),
    ]
}

/// The pellet of a molded tantalum capacitor, on whose top the frame of the cathode lies. A wire goes
/// from it to the frame of the anode, which is pin 1.
///
/// # Errors
/// When the pellet asked for does not fit.
pub(super) fn pellet(
    asked: &Inside,
    pkg: &Package,
    entries: &[Entry<'_>],
) -> Result<Vec<Solid>, Error> {
    let b = &pkg.body;
    let [anode, cathode] = entries else {
        return Ok(Vec::new());
    };
    let (long, wide, high) = (b.x, b.y, b.z1 - b.z0);
    let outline = Area::about(b.at, [long, wide]);
    let wall = (0.07 * high).max(0.03);
    let room = outline.grown(-wall - b.inset());
    // The pellet is closer to the cathode, whose frame goes up beside it.
    let toward = cathode.side.out()[0];
    let frame = (anode.z[1] - anode.z[0]).min(0.12 * high);
    let at = asked
        .die_at
        .unwrap_or([b.at[0] + toward * 0.05 * long, b.at[1]]);
    let size = (asked.die).unwrap_or_else(|| {
        let most = room.size();
        [
            (0.52 * long).min(0.8 * most[0]),
            (0.7 * wide).min(0.95 * most[1]),
        ]
    });
    let plan = Area::about(at, size);
    if !room.holds(plan) || size.iter().any(|v| *v <= 0.0) {
        return Err(unfit(PELLET, plan, room));
    }
    let top = b.z1 - wall - frame;
    let floor = b.z0 + wall;
    let thick = asked.die_thickness.unwrap_or(0.92 * (top - floor));
    if thick <= 0.0 || thick > top - floor {
        return Err(Error::Invalid(format!(
            "the pellet is {thick:.3} mm high, and the body has room for {:.3} mm",
            top - floor
        )));
    }
    let core = plan.solid(PELLET, colors::MOLD, Material::Body, [top - thick, top]);
    let mut solids = Vec::new();
    if asked.leadframe {
        // The lead ends in a tab, and the wire, as high as it, goes from there to the pellet.
        let (near, tab) = (plan.reach(anode.side), anode.end);
        if tab > near {
            let half = (0.12 * wide).min(anode.width / 2.0);
            let x = [-toward * near, -toward * (tab + 0.02)];
            let wire = Area {
                lo: [x[0].min(x[1]), b.at[1] - half],
                hi: [x[0].max(x[1]), b.at[1] + half],
            };
            let name = format!("pin_{}", anode.number);
            solids.push(metal(&name, wire, anode.z));
        }
        let post = plan.reach(cathode.side) + (GAP * wide).max(0.03);
        let end = (post + frame)
            .max(cathode.end + 0.02)
            .min(outline.reach(cathode.side) - wall);
        let half = (0.35 * wide).min(cathode.width / 2.0);
        let strip = |from: f64| {
            let x = [toward * from, toward * end];
            Area {
                lo: [x[0].min(x[1]), b.at[1] - half],
                hi: [x[0].max(x[1]), b.at[1] + half],
            }
        };
        if end - post > 0.01 {
            let name = format!("pin_{}", cathode.number);
            let over = plan.reach(cathode.side) - 0.4 * size[0];
            solids.push(metal(&name, strip(over), [top, top + frame]));
            solids.push(metal(&name, strip(post), [cathode.z[0], top + frame]));
        }
    }
    solids.push(core);
    Ok(solids)
}

/// Whether the body of a bridge is plastic in one piece.
pub(super) fn bridge_body(body: &Body) -> bool {
    matches!(body.parts.as_slice(), [p] if p.material == Material::Body)
}

/// The frame of an in-line bridge: a plate on each of its leads, plus, both of the alternating ones
/// and minus. The plus has two dies and the alternating ones have one each, and clips go from a die to
/// the next plate.
///
/// # Errors
/// When the dies do not fit on the plates.
pub(super) fn bridge(asked: &Inside, pkg: &Package) -> Result<Vec<Solid>, Error> {
    let b = &pkg.body;
    let level = Space {
        facing: PlateAxis::Front,
        face: 0.0,
        up: -1.0,
    };
    let mut ends: Vec<_> = (pkg.leads()).filter_map(|(n, l)| level.end(n, l)).collect();
    ends.sort_by(|p, q| p.across.total_cmp(&q.across));
    let [plus, one, two, minus] = ends.as_slice() else {
        return Ok(Vec::new());
    };
    let sheet = (plus.depth[1] - plus.depth[0]).min(0.5);
    let space = Space {
        face: -(f64::midpoint(plus.depth[0], plus.depth[1]) + sheet / 2.0),
        ..level
    };
    let under = [-sheet, 0.0];
    let wall = 0.05 * b.x.min(b.z1 - b.z0);
    let gap = 0.03 * b.x;
    let (low, high) = (b.z0 + 2.0 * wall, b.z1 - wall);
    let half = f64::midpoint(low, high);
    let (left, right) = (b.at[0] - b.x / 2.0 + wall, b.at[0] + b.x / 2.0 - wall);
    let first = f64::midpoint(plus.across, one.across);
    let last = f64::midpoint(two.across, minus.across);
    let area = |x: [f64; 2], s: [f64; 2]| Area {
        lo: [x[0], s[0]],
        hi: [x[1], s[1]],
    };
    let neck = two.width / 2.0;
    let on_plus = area([left, first - gap / 2.0], [low, high]);
    let on_one = area(
        [first + gap / 2.0, two.across - neck - gap],
        [low, half - gap / 2.0],
    );
    let on_two = area(
        [first + gap / 2.0, last - gap / 2.0],
        [half + gap / 2.0, high],
    );
    let on_minus = area([last + gap / 2.0, right], [low, high]);

    let row = [f64::midpoint(low, half), f64::midpoint(half, high)];
    // Beside a die is the end of a clip on the plate.
    let foot = 0.15 * on_one.size()[0];
    let most = (on_plus.size()[0] - gap)
        .min(on_one.size()[0] - foot - 2.0 * gap)
        .min(on_two.size()[1] - gap);
    let size = asked.die.unwrap_or([0.6 * most; 2]);
    let beside = |plate: Area| plate.hi[0] - gap / 2.0 - size[0] / 2.0;
    let dies = [
        ([on_plus.center()[0], row[1]], on_plus, on_two, two.number),
        ([on_plus.center()[0], row[0]], on_plus, on_one, one.number),
        ([beside(on_two), row[1]], on_two, on_minus, minus.number),
        ([beside(on_one), row[0]], on_one, on_minus, minus.number),
    ];
    if size.iter().any(|v| *v <= 0.0 || *v > most) {
        let room = Area::about(on_plus.center(), [most; 2]);
        return Err(unfit(DIE, Area::about(on_plus.center(), size), room));
    }
    let front = space.depth(b.at[1] - b.y / 2.0) - WALL;
    let thick = (asked.die_thickness).unwrap_or(DIE_THICKNESS.min(0.4 * front));
    if thick <= 0.0 || thick > 0.8 * front {
        return Err(Error::Invalid(format!(
            "the dies are {thick:.3} mm thick, and the body has room for {:.3} mm",
            0.8 * front
        )));
    }
    let clip = CLIP.min(MOST_CLIP * (front - thick));
    let mut solids = Vec::new();
    if asked.leadframe {
        let of = |n: &str, area: Area, depth: [f64; 2]| {
            let name = format!("pin_{n}");
            let name = (name.as_str(), colors::LEADFRAME, Material::Metal);
            space.solid(name, area.ring(), &[], depth)
        };
        let plates = [
            (plus, on_plus),
            (one, on_one),
            (two, on_two),
            (minus, on_minus),
        ];
        for (end, plate) in plates {
            let holes = hole(b, wall);
            let made = of(end.number, plate, under);
            let made = holes.iter().try_fold(made, |s, h| cut(&s, &[h]));
            solids.extend(made);
            let half = end.width / 2.0;
            let lead = area(
                [end.across - half, end.across + half],
                [end.inner, plate.lo[1]],
            );
            solids.push(of(end.number, lead, under));
        }
        for (at, _, to, number) in dies {
            let tall = 0.25 * size[1];
            let s = [at[1] - tall, at[1] + tall];
            let step = to.lo[0] + foot;
            let x = [at[0] - 0.3 * size[0], step];
            solids.push(of(number, area(x, s), [thick, thick + clip]));
            solids.push(of(number, area([to.lo[0], step], s), [0.0, thick + clip]));
        }
    }
    for (at, ..) in dies {
        let of = (DIE, colors::SILICON, Material::Body);
        solids.push(space.solid(of, Area::about(at, size).ring(), &[], [0.0, thick]));
    }
    Ok(solids)
}

/// What the metal keeps away from around the mounting hole.
fn hole(body: &Body, wall: f64) -> Vec<Solid> {
    let Some(Shape::Plate { holes, .. }) = body.parts.first().map(|p| &p.shape) else {
        return Vec::new();
    };
    let bore = |([x, s], d): &([f64; 2], f64)| {
        let y = [body.at[1] - body.y, body.at[1] + body.y];
        let shape = bar([*x, y[0], *s], [*x, y[1], *s], d + 2.0 * wall);
        shape_solid("hole", colors::LEADFRAME, Material::Metal, &shape, None)
    };
    holes.iter().map(bore).collect()
}
