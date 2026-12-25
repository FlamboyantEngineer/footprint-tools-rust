//! Crystals and oscillators: the quartz in its hollow case and what holds it, and the chip of an
//! oscillator.

use super::{Area, DIE, INSULATOR, MOUNT, QUARTZ, WALL, thickness, unfit};
use crate::Error;
use crate::boolean::cut;
use crate::family::bar;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Lead, Package, Part, PlateAxis, Section, Shape};
use crate::solid::{Material, Solid, Tip};
use crate::spec::{Family, Inside};

/// Thickness of a quartz plate, mm, and the most of it as a share of the room over it.
const PLATE: f64 = 0.1;
/// Share of the hollow that the usual quartz covers each way.
const ON_SHELF: [f64; 2] = [0.84, 0.72];
/// Share of a ceramic body under the hollow, and under and up to the shelf around the chip.
const FLOOR: f64 = 0.35;
const PIT: [f64; 2] = [0.2, 0.45];
/// Share of the hollow that the usual chip covers each way.
const CHIP: f64 = 0.32;
/// Thickness of the sheet that a can is drawn from, mm.
const SHEET: f64 = 0.3;
/// Diameter of the glass around a pin, as a share of that of the pin.
const BEAD: f64 = 2.6;
/// Height of a can over its base, mm, from which its quartz stands.
const TALL: f64 = 6.0;
/// The board in a can: how far over the base, and how thick, mm.
const BOARD: [f64; 2] = [0.8, 0.8];

/// How a package holds its quartz.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Holder {
    /// A hollow in ceramic, under a lid.
    Ceramic,
    /// Clips on two pins, in a can.
    Clips,
    /// A board in a can.
    Board,
}

/// How a crystal or an oscillator is made, when it is one that has a drawing here.
pub(super) fn holder(family: &Family, body: &Body) -> Option<Holder> {
    let name = family
        .prefix()
        .filter(|p| p.starts_with("XTAL") || p.starts_with("OSC"))?;
    let of = |name: &str| body.parts.iter().find(|p| p.name == name);
    let own = of("body")?;
    match (own.material, &own.shape) {
        (Material::Body, Shape::Prism { .. }) if of("lid").is_some() => Some(Holder::Ceramic),
        (Material::Metal, Shape::Can { .. }) if of("plate").is_some() => {
            let board = name.starts_with("OSC");
            Some(if board { Holder::Board } else { Holder::Clips })
        }
        _ => None,
    }
}

/// Whether the working part of the family is its quartz alone.
pub(super) fn is_quartz(family: &Family) -> bool {
    family.prefix().is_some_and(|p| p.starts_with("XTAL"))
}

/// What a part covers, its ends, and its plan.
type Plan<'a> = (Area, [f64; 2], &'a [[f64; 2]]);

fn plan(part: &Part) -> Option<Plan<'_>> {
    let (ring, z) = match &part.shape {
        Shape::Prism { ring, z0, z1 } => (ring, [*z0, *z1]),
        Shape::Can { ring, z, .. } => (ring, *z),
        _ => return None,
    };
    let area = ring.iter().map(|p| Area { lo: *p, hi: *p });
    Some((area.reduce(Area::with)?, z, ring))
}

/// A round plate as wide as asked each way, with flat sides where the axes cross it.
fn disc(area: Area) -> Vec<[f64; 2]> {
    const SIDES: u32 = 24;
    let step = std::f64::consts::TAU / f64::from(SIDES);
    let ([x, y], [w, l]) = (area.center(), area.size());
    let out = 0.5 / (step / 2.0).cos();
    let at = |i: u32| {
        let (s, c) = ((f64::from(i) + 0.5) * step).sin_cos();
        [x + out * w * c, y + out * l * s]
    };
    (0..SIDES).map(at).collect()
}

/// Takes spaces from the solids with some names.
fn hollow(all: &mut [Solid], names: &[&str], spaces: &[Solid]) {
    let spaces: Vec<&Solid> = spaces.iter().collect();
    for s in all.iter_mut().filter(|s| names.contains(&s.name.as_str())) {
        if let Some(left) = cut(s, &spaces) {
            *s = left;
        }
    }
}

fn space(area: Area, z: [f64; 2]) -> Solid {
    area.solid("", colors::CERAMIC, Material::Body, z)
}

/// Checks that something fits.
fn held(what: &str, own: Area, room: Area) -> Result<Area, Error> {
    let real = own.size().iter().all(|v| *v > 0.0);
    if real && room.holds(own) {
        Ok(own)
    } else {
        Err(unfit(what, own, room))
    }
}

/// A pin of a can where it goes into the base.
struct Pin {
    name: String,
    at: [f64; 2],
    wide: f64,
    from: f64,
}

/// The pin that a lead goes on as: straight up, or from the inner end of one that lies on the board.
fn pin(number: &str, lead: &Lead) -> Option<Pin> {
    let Lead::Formed { shapes, .. } = lead else {
        return None;
    };
    let Shape::Rod { path, section, .. } = shapes.last()? else {
        return None;
    };
    let name = format!("pin_{number}");
    let made = |at, wide, from| Pin {
        name,
        at,
        wide,
        from,
    };
    match section {
        Section::Round(d) => {
            let [x, y, z] = *path.last()?;
            Some(made([x, y], *d, z))
        }
        Section::Flat { width, thickness } => {
            let [x, y, z] = *path.first()?;
            let wide = 0.7 * width;
            let out = wide * path.last().map_or(0.0, |p| (p[0] - x).signum());
            Some(made([x + out, y], wide, z + thickness / 2.0))
        }
    }
}

/// Whether the corners of an area are in a ring, counter-clockwise, that is bent out all around.
fn within(area: Area, ring: &[[f64; 2]]) -> bool {
    let next = ring.iter().skip(1).chain(ring.first());
    let sides: Vec<_> = ring.iter().zip(next).collect();
    let left = |[x, y]: [f64; 2]| {
        let on = |(p, q): &(&[f64; 2], &[f64; 2])| {
            (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]) > 0.0
        };
        sides.iter().all(on)
    };
    area.ring().into_iter().all(left)
}

/// Builds the inside, and makes the case hollow. The text is a note for the author of the spec.
///
/// # Errors
/// When the quartz or the chip does not fit into the case.
pub(super) fn build(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
    all: &mut [Solid],
) -> Result<(Vec<Solid>, Option<String>), Error> {
    let part = |name: &str| {
        pkg.body
            .parts
            .iter()
            .find(|p| p.name == name)
            .and_then(plan)
    };
    let (Some(kind), Some((outline, [low, high], ring))) =
        (holder(family, &pkg.body), part("body"))
    else {
        return Ok((Vec::new(), None));
    };
    if kind == Holder::Ceramic {
        let Some((lid, [under, _], _)) = part("lid") else {
            return Ok((Vec::new(), None));
        };
        let quartz = is_quartz(family);
        return Ok((ceramic(asked, quartz, [low, high, under], lid, all)?, None));
    }
    let base = part("plate").map_or(low, |(_, z, _)| z[0]);
    let sheet = SHEET.min(0.1 * outline.size()[1]);
    let inner = outline.grown(-sheet);
    let share = [0, 1].map(|k| inner.size()[k] / outline.size()[k]);
    let middle = outline.center();
    let ring: Vec<[f64; 2]> = (ring.iter())
        .map(|p| [0, 1].map(|k| middle[k] + share[k] * (p[k] - middle[k])))
        .collect();
    let top = high - sheet;
    let air = Solid::prism("", colors::CERAMIC, Material::Body, &ring, low, top);
    hollow(all, &["body"], &[air]);

    // The pins go through the base in glass.
    let pins: Vec<Pin> = (pkg.leads())
        .filter(|_| asked.leadframe)
        .filter_map(|(n, lead)| pin(n, lead))
        .collect();
    let bead = |p: &Pin| {
        let [x, y] = p.at;
        let shape = bar([x, y, base], [x, y, low], BEAD * p.wide);
        shape_solid(INSULATOR, colors::GLAZE, Material::Body, &shape, None)
    };
    let mut solids: Vec<Solid> = pins.iter().map(bead).collect();
    hollow(all, &["plate", "flange"], &solids);
    let sides = pkg.body.sides.map(|s| s[0]);
    let rod = |p: &Pin, to: f64| {
        let [x, y] = p.at;
        let shape = Shape::Rod {
            path: vec![[x, y, p.from], [x, y, to]],
            across: [0.0, -1.0],
            section: Section::Round(p.wide),
            tips: [Tip::Blunt; 2],
        };
        shape_solid(&p.name, colors::LEADFRAME, Material::Metal, &shape, sides)
    };
    let room = inner.grown(-WALL);
    if kind == Holder::Board {
        solids.extend(pins.iter().map(|p| rod(p, low + BOARD[0] + BOARD[1] + 0.3)));
        solids.extend(on_board(asked, room, [low, top])?);
        return Ok((solids, None));
    }

    let note = (asked.die_at.is_some())
        .then(|| "inside: the quartz of this part has its place between its clips".into());
    let upright = top - low > TALL;
    let (clip, foot) = (0.3, low + 0.3);
    // An upright quartz is in the plane of the pins, and its second axis is that of height.
    let space = if upright {
        Area {
            lo: [room.lo[0] + clip, foot + 2.0 * clip],
            hi: [room.hi[0] - clip, top - WALL],
        }
    } else {
        room
    };
    let [wide, long] = space.size();
    let size = asked.die.unwrap_or(if upright {
        [0.95 * wide.min(long); 2]
    } else {
        [0.8 * wide, 0.5 * long]
    });
    let plate = held(QUARTZ, Area::about(space.center(), size), space)?;
    let level = low + 0.45 * (top - low);
    let most = if upright {
        0.5 * room.size()[1]
    } else {
        0.5 * (top - level)
    };
    let thick = thickness(&thin(asked, PLATE), most)?;
    for p in &pins {
        let left = p.at[0] < middle[0];
        let reach = [p.at[0] - p.wide / 2.0, p.at[0] + p.wide / 2.0];
        let strip = |x: [f64; 2], half: f64, z| {
            let area = Area {
                lo: [x[0], p.at[1] - half],
                hi: [x[1], p.at[1] + half],
            };
            area.solid(&p.name, colors::LEADFRAME, Material::Metal, z)
        };
        if upright {
            let edge = if left {
                [plate.lo[0] - clip, plate.lo[0]]
            } else {
                [plate.hi[0], plate.hi[0] + clip]
            };
            let along = [edge[0].min(reach[0]), edge[1].max(reach[1])];
            solids.push(rod(p, foot));
            solids.push(strip(along, clip, [foot, foot + clip]));
            // Up to the flat side of the disc.
            let to = plate.center()[1] + 0.05 * size[1];
            solids.push(strip(edge, clip, [foot + clip, to]));
        } else {
            let end = if left {
                [plate.lo[0], (plate.lo[0] + 0.2 * size[0]).max(reach[1])]
            } else {
                [(plate.hi[0] - 0.2 * size[0]).min(reach[0]), plate.hi[0]]
            };
            let half = (0.35 * size[1]).max(p.wide / 2.0);
            solids.push(rod(p, level - 0.2));
            let along = [end[0].min(reach[0]), end[1].max(reach[1])];
            solids.push(strip(along, half, [level - 0.2, level]));
        }
    }
    let quartz = |shape: &Shape| shape_solid(QUARTZ, colors::QUARTZ, Material::Body, shape, None);
    solids.push(if upright {
        quartz(&Shape::Plate {
            ring: disc(plate),
            holes: Vec::new(),
            from: middle[1] - thick / 2.0,
            to: middle[1] + thick / 2.0,
            facing: PlateAxis::Front,
        })
    } else {
        if !within(plate, &ring) {
            return Err(unfit(QUARTZ, plate, space));
        }
        quartz(&Shape::Prism {
            ring: plate.ring(),
            z0: level,
            z1: level + thick,
        })
    });
    Ok((solids, note))
}

/// What is asked for, with the usual thickness where it says none.
fn thin(asked: &Inside, usual: f64) -> Inside {
    Inside {
        die_thickness: asked.die_thickness.or(Some(usual)),
        ..asked.clone()
    }
}

/// The quartz on two mounts in ceramic, and the chip in a pit under it. `z` is where the ceramic starts
/// and ends, and the underside of the lid.
fn ceramic(
    asked: &Inside,
    quartz: bool,
    [low, high, under]: [f64; 3],
    lid: Area,
    all: &mut [Solid],
) -> Result<Vec<Solid>, Error> {
    let short = lid.size()[0].min(lid.size()[1]);
    let area = lid.grown(-0.05 * short);
    let room = area.grown(-0.03 * short);
    let share = if quartz { FLOOR } else { PIT[1] };
    let floor = low + share * (high - low);
    let free = under - floor;
    let usual = [0, 1].map(|k| ON_SHELF[k] * room.size()[k]);
    let (size, at) = if quartz {
        (
            asked.die.unwrap_or(usual),
            asked.die_at.unwrap_or(room.center()),
        )
    } else {
        (usual, room.center())
    };
    let plate = held(QUARTZ, Area::about(at, size), room)?;
    let over = floor + 0.3 * free;
    let usual = PLATE.min(0.2 * free);
    let thick = if quartz {
        thickness(&thin(asked, usual), under - over - 0.02)?
    } else {
        usual
    };
    let mut solids = Vec::new();
    let mount = [0.14 * size[0], 0.28 * size[1]];
    let inner = plate.lo[0] + mount[0];
    if asked.leadframe {
        for y in [
            [plate.lo[1], plate.lo[1] + mount[1]],
            [plate.hi[1] - mount[1], plate.hi[1]],
        ] {
            let own = Area {
                lo: [plate.lo[0], y[0]],
                hi: [inner, y[1]],
            };
            solids.push(own.solid(MOUNT, colors::SOLDER, Material::Metal, [floor, over]));
        }
    }
    let mut spaces = vec![space(area, [floor, under])];
    if !quartz {
        let rim = 0.06 * short;
        let pit = low + PIT[0] * (high - low);
        let mut free = room.grown(-rim);
        free.lo[0] = free.lo[0].max(inner + 2.0 * rim);
        let usual = room.size().map(|v| CHIP * v);
        let at = asked.die_at.unwrap_or(room.center());
        let die = Area::about(at, asked.die.unwrap_or(usual));
        let die = held(DIE, die, free)?;
        let thick = thickness(asked, over - pit - 0.02)?;
        // Joined to the hollow over it, not only against it.
        spaces = vec![
            space(area, [floor, under]),
            space(die.grown(rim), [pit, floor]),
        ];
        solids.push(die.solid(DIE, colors::SILICON, Material::Body, [pit, pit + thick]));
    }
    for one in spaces {
        hollow(all, &["body", "seam"], &[one]);
    }
    let z = [over, over + thick];
    solids.push(plate.solid(QUARTZ, colors::QUARTZ, Material::Body, z));
    Ok(solids)
}

/// The board in a can, with a round quartz on posts at one end and the chip at the other.
fn on_board(asked: &Inside, room: Area, [low, top]: [f64; 2]) -> Result<Vec<Solid>, Error> {
    let area = room.grown(-0.5);
    let ([wide, long], [x, y]) = (area.size(), area.center());
    let face = low + BOARD[0] + BOARD[1];
    let board = area.solid(
        "substrate",
        colors::WHITE,
        Material::Substrate,
        [low + BOARD[0], face],
    );
    let across = (0.55 * wide).min(0.4 * long);
    let plate = Area::about([x, y + 0.18 * long], [across; 2]);
    let over = face + 0.6;
    let usual = [0.2 * wide.min(long); 2];
    let at = asked.die_at.unwrap_or([x, y - 0.28 * long]);
    let mut free = area;
    free.hi[1] = plate.lo[1] - 0.2;
    let die = held(DIE, Area::about(at, asked.die.unwrap_or(usual)), free)?;
    let thick = thickness(asked, top - face - WALL)?;
    let mut solids = vec![board];
    if asked.leadframe {
        for side in [-1.0, 1.0] {
            let post = [x + side * 0.4 * across, plate.center()[1]];
            let post = Area::about(post, [0.12 * across; 2]);
            solids.push(post.solid(MOUNT, colors::SOLDER, Material::Metal, [face, over]));
        }
    }
    let shape = Shape::Prism {
        ring: disc(plate),
        z0: over,
        z1: over + PLATE,
    };
    solids.push(shape_solid(
        QUARTZ,
        colors::QUARTZ,
        Material::Body,
        &shape,
        None,
    ));
    solids.push(die.solid(DIE, colors::SILICON, Material::Body, [face, face + thick]));
    Ok(solids)
}
