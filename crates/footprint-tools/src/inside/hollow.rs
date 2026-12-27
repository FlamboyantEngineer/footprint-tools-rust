//! Cases that are hollow around their die: a metal one with a flange, whose leads go through rings of
//! ceramic, and the ceramic of a grid array, which is a board with a frame and a lid on it.

use super::flange::{End, Space};
use super::{Area, DIE, IN_BODY, INSULATOR, WALL, thickness, unfit};
use crate::Error;
use crate::boolean::cut;
use crate::cover::COVER;
use crate::model::{colors, shape_solid};
use crate::package::{Body, BodyKind, Cover, Lead, Package, Part, Section, Shape};
use crate::solid::{Material, Solid, Tip};
use crate::spec::Inside;

/// Thickness of the walls of a metal case, as a share of its width, and of its lid, as a share of its
/// height over the flange.
const SIDE: f64 = 0.09;
const LID: f64 = 0.09;
/// How far the leads go into the hollow, as a share of its length.
const INTO: f64 = 0.12;
/// Diameter of a ceramic ring, as a share of that of its lead, and the most of the room between two.
const RING: f64 = 2.0;
const MOST_RING: f64 = 0.85;
/// Share of the metal that the usual die covers each way.
const ON_METAL: f64 = 0.6;
/// Thickness of the board in a ceramic grid array, as a share of the ceramic.
const BOARD: f64 = 0.5;

/// The metal case on a flange, and the flange.
fn metal(body: &Body) -> Option<(&Part, &Part)> {
    let plate = |name: &str| {
        let found = body.parts.iter().find(|p| p.name == name)?;
        let plate = matches!(found.shape, Shape::Plate { .. });
        (plate && found.material == Material::Metal).then_some(found)
    };
    plate("body").zip(plate("flange"))
}

/// Whether a body is a metal case on a flange.
pub(super) fn is_case(body: &Body) -> bool {
    metal(body).is_some()
}

/// Takes a space from the solids called `body` and, where a seal is between its halves, from that.
fn hollow(all: &mut [Solid], space: &[&Solid]) {
    for s in all.iter_mut() {
        if ["body", "base", "seam", "glaze"].contains(&s.name.as_str())
            && let Some(left) = cut(s, space)
        {
            *s = left;
        }
    }
}

/// Makes a level space of a ceramic body hollow.
pub(super) fn cavity(all: &mut [Solid], area: Area, z: [f64; 2]) {
    if z[0] < z[1] {
        hollow(all, &[&area.solid("", colors::CERAMIC, Material::Body, z)]);
    }
}

/// Builds the inside of a metal case: the die on the flange, and the leads, none of which touches the
/// metal.
///
/// # Errors
/// When the die does not fit into the case.
pub(super) fn case(asked: &Inside, pkg: &Package, all: &mut [Solid]) -> Result<Vec<Solid>, Error> {
    let Some((own, flange)) = metal(&pkg.body) else {
        return Ok(Vec::new());
    };
    let (
        Shape::Plate { ring, from, to, .. },
        Shape::Plate {
            from: under,
            to: top,
            facing,
            ..
        },
    ) = (&own.shape, &flange.shape)
    else {
        return Ok(Vec::new());
    };
    let space = if (from - top).abs() < (to - under).abs() {
        Space {
            facing: *facing,
            face: *top,
            up: 1.0,
        }
    } else {
        Space {
            facing: *facing,
            face: *under,
            up: -1.0,
        }
    };
    let high = to - from;
    let corners = ring.iter().map(|p| Area { lo: *p, hi: *p });
    let Some(outline) = corners.reduce(Area::with) else {
        return Ok(Vec::new());
    };
    let side = SIDE * outline.size()[0];
    let inner = outline.grown(-side);
    let ceiling = (1.0 - LID) * high;
    let end = inner.lo[1] + INTO * inner.size()[1];

    let gap = 0.05 * outline.size()[0];
    let mut room = inner.grown(-WALL);
    room.lo[1] = end + gap;
    let at = asked.die_at.unwrap_or(room.center());
    let usual = || room.usual(at, room.size().map(|v| ON_METAL * v));
    let size = asked.die.unwrap_or_else(usual);
    let die = Area::about(at, size);
    if !room.holds(die) || size.iter().any(|v| *v <= 0.0) {
        return Err(unfit(DIE, die, room));
    }
    let thick = thickness(asked, ceiling - WALL)?;

    let air = ("", colors::CERAMIC, Material::Body);
    let mut spaces = vec![space.solid(air, inner.ring(), &[], [0.0, ceiling])];
    let mut solids = Vec::new();
    if asked.leadframe {
        let leads: Vec<(&Lead, End)> = pkg
            .leads()
            .filter_map(|(n, lead)| Some((lead, space.end(n, lead)?)))
            .collect();
        let mut places: Vec<f64> = leads.iter().map(|(_, e)| e.across).collect();
        places.sort_by(f64::total_cmp);
        let pitch = places.iter().zip(places.iter().skip(1)).map(|(a, b)| b - a);
        let pitch = pitch.reduce(f64::min).unwrap_or(f64::INFINITY);
        for (lead, e) in &leads {
            let middle = f64::midpoint(e.depth[0], e.depth[1]);
            let most = (MOST_RING * pitch)
                .min(2.0 * MOST_RING * middle)
                .min(2.0 * MOST_RING * (ceiling - middle));
            let wide = (RING * e.width).min(most);
            let Some((across, section)) = last_rod(lead).filter(|_| wide > 1.2 * e.width) else {
                continue;
            };
            let on = |s: f64| space.point([e.across, s], middle);
            let rod = |ends: [f64; 2], section| Shape::Rod {
                path: ends.map(on).to_vec(),
                across,
                section,
                tips: [Tip::Blunt; 2],
            };
            let ring = rod([outline.lo[1], inner.lo[1]], Section::Round(wide));
            let ring = shape_solid(INSULATOR, colors::WHITE, Material::Body, &ring, None);
            spaces.push(ring.clone());
            solids.push(ring);
            let more = rod([e.inner, end], section);
            let (name, sides) = (format!("pin_{}", e.number), pkg.body.sides.map(|s| s[0]));
            let metal = Material::Metal;
            solids.push(shape_solid(&name, colors::LEADFRAME, metal, &more, sides));
        }
    }
    hollow(all, &spaces.iter().collect::<Vec<_>>());
    let of = (DIE, colors::SILICON, Material::Body);
    solids.push(space.solid(of, die.ring(), &[], [0.0, thick]));
    Ok(solids)
}

/// The section of a lead at the body, and the way its width goes.
fn last_rod(lead: &Lead) -> Option<([f64; 2], Section)> {
    let Lead::Formed { shapes, .. } = lead else {
        return None;
    };
    match shapes.last()? {
        Shape::Rod {
            across, section, ..
        } => Some((*across, *section)),
        _ => None,
    }
}

/// Makes a board of the lower half of a ceramic grid array, and a frame around the die of the rest, which
/// the lid closes.
///
/// # Errors
/// When the die does not fit under the lid.
pub(super) fn board(
    asked: &Inside,
    body: &Body,
    all: &mut Vec<Solid>,
) -> Result<Vec<Solid>, Error> {
    let BodyKind::Ceramic { lid, rim } = body.kind else {
        return Ok(Vec::new());
    };
    let under = body.z1 - lid;
    let top = body.z0 + BOARD * (under - body.z0);
    let cover = Area::about(body.at, [body.x, body.y].map(|v| v - 2.0 * rim));
    let short = body.x.min(body.y);
    let inner = cover.grown(-0.04 * short);
    let room = inner.grown(-WALL);
    let at = asked.die_at.unwrap_or(body.at);
    let usual = || room.usual(at, [body.x, body.y].map(|v| IN_BODY * v));
    let size = asked.die.unwrap_or_else(usual);
    let die = Area::about(at, size);
    if !room.holds(die) || size.iter().any(|v| *v <= 0.0) {
        return Err(unfit(DIE, die, room));
    }
    let thick = thickness(asked, under - top - 0.02)?;
    let around = Area::about(body.at, [body.x, body.y]).grown(1.0);
    let part = |z| around.solid("", colors::CERAMIC, Material::Body, z);
    let place = all.iter().position(|s| s.name == "body");
    let whole = place.and_then(|i| all.get(i).cloned().zip(Some(i)));
    if let Some((whole, i)) = whole
        && let Some(low) = cut(&whole, &[&part([top, body.z1 + 1.0])])
        && let Some(frame) = cut(&whole, &[&part([body.z0 - 1.0, top])])
        && let Some(own) = all.get_mut(i)
    {
        *own = frame;
        let name = "substrate".into();
        let material = Material::Substrate;
        all.insert(
            i,
            Solid {
                name,
                material,
                ..low
            },
        );
    }
    cavity(all, inner, [top, under]);
    let z = [top, top + thick];
    Ok(vec![die.solid(DIE, colors::SILICON, Material::Body, z)])
}

/// Puts the die on the laminate under a metal cover, which is hollow there. Unless its thickness is
/// given it reaches up to the cover, which takes the heat from it.
///
/// # Errors
/// When the die does not fit under the cover.
pub(super) fn under_cover(
    asked: &Inside,
    body: &Body,
    substrate: f64,
    cover: &Cover,
    all: &mut [Solid],
) -> Result<Vec<Solid>, Error> {
    let under = body.z0 + substrate;
    let Some((space, size, ceiling)) = cover.hollow([under, body.z1]) else {
        return Err(Error::Invalid(
            "the metal cover leaves no room for a die under it".into(),
        ));
    };
    let room = Area::about(body.at, size).grown(-WALL);
    let at = asked.die_at.unwrap_or(body.at);
    let usual = || room.usual(at, [body.x, body.y].map(|v| IN_BODY * v));
    let die = Area::about(at, asked.die.unwrap_or_else(usual));
    if !room.holds(die) || die.size().iter().any(|v| *v <= 0.0) {
        return Err(unfit(DIE, die, room));
    }
    let most = ceiling - under;
    let thick = match asked.die_thickness {
        Some(_) => thickness(asked, most)?,
        None => most,
    };
    for s in all.iter_mut().filter(|s| s.name == COVER) {
        if let Some(left) = cut(s, &[&space]) {
            *s = left;
        }
    }
    let z = [under, under + thick];
    Ok(vec![die.solid(DIE, colors::SILICON, Material::Body, z)])
}
