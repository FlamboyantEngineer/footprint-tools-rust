//! Ceramic chip carriers and quad flat packs: a stepped hollow under the lid. The die is on the metal of
//! its floor, and on the shelf around that each lead has the finger that a bond wire would go to.

use super::{Area, DIE, PADDLE, WALL, entry, hollow, thickness, unfit};
use crate::Error;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Lead, Package, Shape, Side};
use crate::solid::{Material, Solid, signed_area};
use crate::spec::Inside;

/// How far the lid lies on the ceramic around the opening, as a share of the shorter side of the body.
const UNDER_LID: f64 = 0.03;
/// Width of the shelf, as a share of half the opening, and the most of it, mm.
const SHELF: f64 = 0.2;
const MOST_SHELF: f64 = 1.5;
/// Height of the shelf where the leads do not say it, as a share of the ceramic, and how far the floor
/// is under it, as a share of the ceramic under the shelf, and the most of that, mm.
const LEVEL: f64 = 0.6;
const DROP: f64 = 0.42;
const MOST_DROP: f64 = 0.4;
/// Thickness of metal that is printed on ceramic, mm.
const SHEET: f64 = 0.04;
/// Share of the floor that the usual die covers each way.
const ON_FLOOR: f64 = 0.62;
/// Width of a finger, as a share of the pitch on the shelf.
const FINGER: f64 = 0.5;

/// Whether a body is ceramic with a lid on it.
pub(super) fn is_lidded(body: &Body) -> bool {
    let of = |name: &str| body.parts.iter().find(|p| p.name == name);
    of("body").is_some_and(|p| p.material == Material::Body) && of("lid").is_some()
}

/// Metal that a lead has at the wall of the body.
struct Start<'a> {
    number: &'a str,
    side: Side,
    along: f64,
    width: f64,
    /// Where the finger starts: how far from the middle of the body, and along the side, in the order
    /// of the latter.
    from: Vec<[f64; 2]>,
    /// Bottom and top of the metal, when they are those of the finger.
    z: Option<[f64; 2]>,
    /// How high the metal goes.
    top: f64,
}

/// The metal of a lead: the end of a gull wing in the seal, or the lining of a half hole.
fn start<'a>(number: &'a str, lead: &Lead, outline: Area, body: &Body) -> Option<Start<'a>> {
    if let Some(e) = entry(number, lead, outline, body) {
        let half = e.width / 2.0;
        let s = e.end + 0.05;
        return Some(Start {
            number,
            side: e.side,
            along: e.along,
            width: e.width,
            from: vec![[s, e.along - half], [s, e.along + half]],
            z: Some(e.z),
            top: e.z[1],
        });
    }
    let Lead::Formed {
        side: Some(side),
        shapes,
        ..
    } = lead
    else {
        return None;
    };
    let Shape::Prism { ring, z1, .. } = shapes.get(1)? else {
        return None;
    };
    let ([ox, oy], [ax, ay]) = (side.out(), side.along());
    let own = ring
        .iter()
        .map(|p| [p[0] * ox + p[1] * oy, p[0] * ax + p[1] * ay]);
    let own: Vec<[f64; 2]> = own.collect();
    // The lining is as a strip whose ends are at the side: its middle line, where that is deep enough.
    let half = own.len() / 2;
    let middle = own.iter().zip(own.iter().rev()).take(half);
    let mut line: Vec<[f64; 2]> = middle
        .map(|(p, q)| [0, 1].map(|k| f64::midpoint(p[k], q[k])))
        .collect();
    line.sort_by(|p, q| p[1].total_cmp(&q[1]));
    let far = line.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let near = line.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    line.retain(|p| far - p[0] > 0.4 * (far - near));
    let (first, last) = (line.first()?[1], line.last()?[1]);
    Some(Start {
        number,
        side: *side,
        along: f64::midpoint(first, last),
        width: last - first,
        from: line,
        z: None,
        top: *z1,
    })
}

/// The finger of a lead from the wall to the shelf, whose edges are `shelf` from the middle: the outer and
/// the inner one. On the shelf the fingers are closer together by `scale`, each `width` wide.
fn finger(s: &Start, shelf: [f64; 2], scale: f64, width: f64) -> Vec<[f64; 2]> {
    let [outer, inner] = shelf;
    let (middle, half) = (s.along * scale, width / 2.0);
    let mut line = s.from.clone();
    line.extend([
        [outer, middle + half],
        [inner, middle + half],
        [inner, middle - half],
        [outer, middle - half],
    ]);
    let ([ox, oy], [ax, ay]) = (s.side.out(), s.side.along());
    let mut ring: Vec<[f64; 2]> = line
        .iter()
        .map(|[out, v]| [out * ox + v * ax, out * oy + v * ay])
        .collect();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// Builds the inside, and makes the ceramic hollow under the lid.
///
/// # Errors
/// When the die does not fit on the floor.
pub(super) fn build(asked: &Inside, pkg: &Package, all: &mut [Solid]) -> Result<Vec<Solid>, Error> {
    let body = &pkg.body;
    let bounds = |name: &str| {
        let part = body.parts.iter().find(|p| p.name == name)?;
        let solid = shape_solid(name, colors::CERAMIC, part.material, &part.shape, None);
        Some(solid.bounds())
    };
    let (Some((_, top)), Some((lid, lid_end))) = (bounds("body"), bounds("lid")) else {
        return Ok(Vec::new());
    };
    let outline = Area::about(body.at, [body.x, body.y]);
    let short = body.x.min(body.y);
    let cover = Area {
        lo: [lid[0], lid[1]],
        hi: [lid_end[0], lid_end[1]],
    };
    let opening = cover.grown(-UNDER_LID * short);
    let [wide, long] = opening.size();
    let shelf = (SHELF * wide.min(long) / 2.0).min(MOST_SHELF);
    let floor_area = opening.grown(-shelf);

    let starts: Vec<Start> = pkg
        .leads()
        .filter_map(|(n, lead)| start(n, lead, outline, body))
        .collect();
    let given = starts.iter().find_map(|s| s.z);
    let metal = starts.iter().map(|s| s.top).fold(f64::MAX, f64::min);
    let level = given.map_or(body.z0 + LEVEL * (top[2] - body.z0), |z| z[1]);
    let level = level.min(metal);
    let under = given.map_or(level - SHEET, |z| z[0]);
    let floor = level - (DROP * (level - body.z0)).min(MOST_DROP);

    let room = floor_area.grown(-WALL.min(0.02 * short));
    let at = asked.die_at.unwrap_or(body.at);
    let usual = || room.usual(at, floor_area.size().map(|v| ON_FLOOR * v));
    let size = asked.die.unwrap_or_else(usual);
    let die = Area::about(at, size);
    if !room.holds(die) || size.iter().any(|v| *v <= 0.0) {
        return Err(unfit(DIE, die, room));
    }
    let base = if asked.leadframe {
        floor + SHEET
    } else {
        floor
    };
    let thick = thickness(asked, lid[2] - WALL - base)?;

    hollow::cavity(all, floor_area, [floor, level]);
    hollow::cavity(all, opening, [level, lid[2]]);
    let mut solids = Vec::new();
    if asked.leadframe {
        let z = [floor, floor + SHEET];
        solids.push(floor_area.solid(PADDLE, colors::GOLD, Material::Metal, z));
        for side in [Side::Left, Side::Bottom, Side::Right, Side::Top] {
            let own: Vec<&Start> = starts.iter().filter(|s| s.side == side).collect();
            let mut places: Vec<f64> = own.iter().map(|s| s.along).collect();
            places.sort_by(f64::total_cmp);
            let pitch = places.iter().zip(places.iter().skip(1)).map(|(a, b)| b - a);
            let pitch = pitch.reduce(f64::min).unwrap_or(f64::INFINITY);
            let [low, high] = floor_area.along(side);
            // As far along the side as the floor goes, so that those of two sides stay apart.
            let most = 0.96 * high.min(-low);
            let far = own.iter().map(|s| s.along.abs() + s.width / 2.0);
            let scale = (most / far.fold(most, f64::max)).min(1.0);
            let ends = [opening.reach(side), floor_area.reach(side) + 0.1 * shelf];
            for s in own {
                let width = s.width.min(FINGER * pitch * scale);
                let ring = finger(s, ends, scale, width);
                let name = format!("pin_{}", s.number);
                let made = Solid::prism(&name, colors::GOLD, Material::Metal, &ring, under, level);
                solids.push(made);
            }
        }
    }
    let z = [base, base + thick];
    solids.push(die.solid(DIE, colors::SILICON, Material::Body, z));
    Ok(solids)
}
