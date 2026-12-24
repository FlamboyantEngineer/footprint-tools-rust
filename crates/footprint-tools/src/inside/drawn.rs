//! Parts whose metal and die the shown model has already, seen through a clear body: lamps and glass
//! diodes. Their pieces are put together by what they are, and what is not drawn is added.

use super::{Area, DIE, DIE_THICKNESS, LEAST_FINGER, fit};
use crate::boolean::{cut, touch};
use crate::family::bar;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Package};
use crate::solid::{Material, Solid};
use crate::spec::{Family, Inside};

/// Thickness of the metal under the die of a surface-mount lamp, mm.
const SHEET: f64 = 0.12;

impl Family {
    /// Whether the die of the part has the size and the place of its drawing, not those of
    /// [`Spec::inside`](crate::spec::Spec::inside): a lamp, or a diode that is round.
    pub fn has_drawn_die(&self) -> bool {
        match self {
            Family::Axial { prefix, .. } | Family::Melf { prefix } => prefix.starts_with("DIO"),
            Family::Chip { prefix }
            | Family::ChipArray { prefix, .. }
            | Family::MoldedFlat { prefix }
            | Family::SmallOutline { prefix, .. }
            | Family::ChipCarrier { prefix, .. }
            | Family::Dfn { prefix, .. }
            | Family::Radial { prefix, .. } => prefix.starts_with("LED"),
            _ => false,
        }
    }
}

/// Whether the body is one that [`fit`] takes apart: an opaque lamp has no die that shows.
pub(super) fn has_die(family: &Family, body: &Body) -> bool {
    let parts = &body.parts;
    matches!(family, Family::Axial { .. } | Family::Melf { .. })
        || parts
            .iter()
            .any(|p| is_chip(p.name) || p.name.starts_with("frame"))
}

fn is_chip(name: &str) -> bool {
    name == "chip" || name.starts_with("chip_")
}

fn plan(s: &Solid) -> Area {
    let (lo, hi) = s.bounds();
    Area {
        lo: [lo[0], lo[1]],
        hi: [hi[0], hi[1]],
    }
}

/// Puts the solids of such a part together. The text is a note for the author of the spec.
pub(super) fn sort(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> Option<String> {
    // Paint on the side of the cathode.
    all.retain(|s| s.name != "cathode_mark");
    let mut inner = Vec::new();
    let mut frame = Vec::new();
    for mut s in std::mem::take(all) {
        if is_chip(&s.name) {
            s.name = DIE.into();
            inner.push(s);
        } else if s.name.starts_with("frame_") || s.name.starts_with("stud_") {
            frame.push(s);
        } else {
            all.push(s);
        }
    }
    if inner.is_empty() {
        if matches!(family, Family::Radial { .. }) {
            inner.extend(on_common(&frame));
        } else {
            between_leads(family, all, &mut frame, &mut inner);
        }
    }
    if let (Family::SmallOutline { .. } | Family::MoldedFlat { .. }, true) =
        (family, asked.leadframe)
    {
        let plates = under_dies(pkg, all, &inner);
        for die in &mut inner {
            if let Some(over) = cut(die, &plates.iter().collect::<Vec<_>>()) {
                *die = over;
            }
        }
        frame.extend(plates);
    }
    // Each piece of metal is of the lead that it is on.
    for mut s in frame {
        let leads = || all.iter().filter(|p| p.name.starts_with("pin_"));
        if let Some(lead) = leads().find(|p| touch(p, &s)) {
            s.name.clone_from(&lead.name);
        } else if let Some(step) = step(leads(), &s) {
            s.name.clone_from(&step.name);
            inner.push(step);
        }
        inner.push(s);
    }
    let note = fit(all, inner, asked.leadframe);
    apart(all);
    let given = asked.die.is_some() || asked.die_at.is_some() || asked.die_thickness.is_some();
    note.or_else(|| {
        given.then(|| {
            "inside: the die of this part has the size and the place of its drawing".into()
        })
    })
}

/// What joins a piece of metal to the nearest lead, where that ends beside it, as high as both are.
fn step<'a>(leads: impl Iterator<Item = &'a Solid>, s: &Solid) -> Option<Solid> {
    let (lo, hi) = s.bounds();
    // A lead over or under the piece is the nearest, and nothing joins it to one farther away.
    let away = |lead: &&Solid| {
        let (from, to) = lead.bounds();
        let level = |k: usize| from[k].max(lo[k]) < to[k].min(hi[k]);
        (level(1) && level(2)).then(|| (lo[0] - to[0]).max(from[0] - hi[0]))
    };
    let near = leads.filter_map(|lead| Some((lead, away(&lead)?)));
    let (lead, _) = near.min_by(|p, q| p.1.total_cmp(&q.1))?;
    let (from, to) = lead.bounds();
    let z = [from[2].max(lo[2]), to[2].min(hi[2])];
    let y = [from[1].max(lo[1]), to[1].min(hi[1])];
    let x = if to[0] < lo[0] {
        [to[0], lo[0]]
    } else {
        [hi[0], from[0]]
    };
    let area = Area {
        lo: [x[0], y[0]],
        hi: [x[1], y[1]],
    };
    (x[0] < x[1]).then(|| area.solid(&lead.name, colors::LEADFRAME, Material::Metal, z))
}

/// Takes from each body the space of those before it.
fn apart(all: &mut [Solid]) {
    let body = |s: &Solid| s.material == Material::Body && !s.sheet && s.name != DIE;
    for i in 1..all.len() {
        let (before, rest) = all.split_at_mut(i);
        let Some(s) = rest.first_mut().filter(|s| body(s)) else {
            continue;
        };
        let before: Vec<&Solid> = before.iter().filter(|b| body(b)).collect();
        if let Some(left) = cut(s, &before) {
            *s = left;
        }
    }
}

/// The dies of a lamp with a lead for each colour, on the longest or the middle one, that they have in
/// common.
fn on_common(frame: &[Solid]) -> Vec<Solid> {
    let Some(common) = frame.get(frame.len() / 2) else {
        return Vec::new();
    };
    let (lo, hi) = common.bounds();
    let half = 0.3 * (hi[0] - lo[0]).min(hi[1] - lo[1]);
    let at = [0, 1].map(|k| f64::midpoint(lo[k], hi[k]));
    let area = Area::about(at, [2.0 * half; 2]);
    let z = [hi[2], hi[2] + half];
    vec![area.solid(DIE, colors::SILICON, Material::Body, z)]
}

/// The die of a round diode between two studs on its leads or caps.
fn between_leads(family: &Family, all: &[Solid], frame: &mut Vec<Solid>, inner: &mut Vec<Solid>) {
    let Some(body) = all.iter().find(|s| s.name == "body") else {
        return;
    };
    let (lo, hi) = body.bounds();
    let upright = matches!(family, Family::Axial { vertical: true, .. });
    let way = if upright { 2 } else { 0 };
    let across = hi[1] - lo[1];
    let middle = [0, 1, 2].map(|k| f64::midpoint(lo[k], hi[k]));
    // The wire of an axial part ends just inside.
    let start = if matches!(family, Family::Axial { .. }) {
        0.03
    } else {
        0.0
    };
    let long = hi[way] - lo[way];
    let half = 0.5 * DIE_THICKNESS.min(0.1 * long);
    let on = |s: f64| {
        let mut p = middle;
        p[way] = s;
        p
    };
    let mut round = |name: &str, from: f64, to: f64, wide: f64| {
        let shape = bar(on(from), on(to), wide);
        if name == DIE {
            let of = Material::Body;
            inner.push(shape_solid(DIE, colors::SILICON, of, &shape, None));
        } else {
            let of = Material::Metal;
            frame.push(shape_solid(name, colors::LEADFRAME, of, &shape, None));
        }
    };
    let m = middle[way];
    round("stud_1", lo[way] + start, m - half, 0.5 * across);
    round("stud_2", m + half, hi[way] - start, 0.5 * across);
    round(DIE, m - half, m + half, 0.4 * across);
}

/// The metal under the dies of a lamp in a housing: a plate on the first lead, and an end of each
/// other lead beside it, level with the floor of the opening.
fn under_dies(pkg: &Package, all: &[Solid], dies: &[Solid]) -> Vec<Solid> {
    let floor = all
        .iter()
        .find(|s| s.name == "body")
        .map(|s| s.bounds().1[2]);
    let around = dies.iter().map(plan).reduce(Area::with);
    let (Some(floor), Some(around)) = (floor, around) else {
        return Vec::new();
    };
    let z = [floor - SHEET.min(0.3 * (floor - pkg.body.z0)), floor];
    let mut leads: Vec<(&str, Vec<&Solid>)> = Vec::new();
    for s in all.iter().filter(|s| s.name.starts_with("pin_")) {
        match leads.iter_mut().find(|(name, _)| *name == s.name) {
            Some((_, pieces)) => pieces.push(s),
            None => leads.push((&s.name, vec![s])),
        }
    }
    let whole = |pieces: &[&Solid]| pieces.iter().map(|s| plan(s)).reduce(Area::with);
    let Some(own) = leads.first().and_then(|(_, pieces)| whole(pieces)) else {
        return Vec::new();
    };
    let middle = pkg.body.at[0];
    let gap = 0.05 * pkg.body.x.min(pkg.body.y);
    let mut plate = around.grown(gap);
    let y = own.center()[1];
    plate.lo[1] = plate.lo[1].min(y);
    plate.hi[1] = plate.hi[1].max(y);
    let metal = |name: &str, area: Area, z| area.solid(name, colors::LEADFRAME, Material::Metal, z);
    let mut made = vec![metal("frame_1", plate, z)];
    for (i, (_, pieces)) in leads.iter().enumerate() {
        let Some(lead) = whole(pieces) else {
            continue;
        };
        let left = lead.center()[0] < middle;
        let out = if left { -1.0 } else { 1.0 };
        let edge = if left { plate.lo[0] } else { plate.hi[0] };
        let to = if i == 0 { edge } else { edge + out * gap };
        // How far it comes in: one that is as high as the floor at that height, else under the body.
        let corners = || pieces.iter().flat_map(|s| &s.vertices);
        let level = corners().filter(|p| p[2] > z[0]).map(|p| p[0] * out);
        let level = level.reduce(f64::min);
        let end = level.unwrap_or(if left { -lead.hi[0] } else { lead.lo[0] });
        let end = out * end.max(out * to);
        let area = |from: f64, to: f64| Area {
            lo: [from.min(to), lead.lo[1]],
            hi: [from.max(to), lead.hi[1]],
        };
        let own = format!("frame_{}", i + 1);
        let from = end + out * (z[1] - z[0]);
        if (from - to) * out > LEAST_FINGER / 2.0 {
            made.push(metal(&own, area(from, to), z));
        }
        if let Some(level) = level {
            // A lead that comes in over the metal: up to its underside.
            let end_of = corners().filter(|p| p[2] > z[0] && p[0] * out < level + LEAST_FINGER);
            let under = end_of.map(|p| p[2]).fold(f64::MAX, f64::min);
            if under > z[1] {
                made.push(metal(&own, area(from, end), [z[0], under]));
            }
        } else {
            let top = corners().map(|p| p[2]).fold(0.0, f64::max);
            made.push(metal(&own, area(from, end), [0.5 * top, z[1]]));
        }
    }
    joined(made)
}

/// The pieces with one name as one solid.
fn joined(pieces: Vec<Solid>) -> Vec<Solid> {
    let mut made: Vec<Solid> = Vec::new();
    for s in pieces {
        match made.iter_mut().find(|m| m.name == s.name) {
            Some(m) => {
                if let Some(one) = crate::boolean::join(&[m, &s]) {
                    *m = one;
                }
            }
            None => made.push(s),
        }
    }
    made
}
