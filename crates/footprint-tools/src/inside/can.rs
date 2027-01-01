//! Metal cans, round ones and those with two screws: a hollow cap over a header, whose leads go through
//! it in glass, and the die on the header.

use super::{Area, DIE, INSULATOR, WALL, die_in, hollow_out, thickness};
use crate::Error;
use crate::boolean::join;
use crate::family::bar;
use crate::model::{colors, shape_solid};
use crate::package::{Body, Lead, Package, Section, Shape};
use crate::solid::{Material, Solid};
use crate::spec::Inside;

/// Thickness of the sheet that a cap is drawn from, mm, and the most of it as a share of its radius.
const SHEET: f64 = 0.25;
const MOST_SHEET: f64 = 0.08;
/// How high a round header is over the flange, as a share of the cap, and the most of it, mm.
const HEADER: f64 = 0.4;
const MOST_HEADER: f64 = 1.8;
/// Diameter of the glass around a lead as a share of that of the lead, and the most of it as a share of
/// the room between two leads.
const BEAD: f64 = 2.6;
const MOST_BEAD: f64 = 0.85;
/// The least diameter of that glass, as a share of that of the lead: less keeps no lead from the metal.
const LEAST_BEAD: f64 = 1.2;
/// How far the leads stand out of the header, as a share of the room over it, and the most of it, mm.
const POST: f64 = 0.25;
const MOST_POST: f64 = 1.0;
/// Share of the room between the leads that the usual die covers each way.
const ON_HEADER: f64 = 0.75;

/// What the drawing of a can says.
struct Can {
    /// Where the flange starts, and where the cap starts and ends.
    z: [f64; 3],
    /// Radius of the cap.
    cap: f64,
    /// Whether the header is a cup of sheet that glass fills, not a thick plate.
    filled: bool,
    /// Radius of the glass in the top.
    window: Option<f64>,
}

/// The ends and the radius of a round block that stands in the middle.
fn standing(shape: &Shape) -> Option<([f64; 2], f64)> {
    match shape {
        Shape::Rod {
            path,
            section: Section::Round(d),
            ..
        } => Some(([path.first()?[2], path.last()?[2]], d / 2.0)),
        _ => None,
    }
}

fn read(body: &Body) -> Option<Can> {
    let metal = |name: &str| {
        let found = body.parts.iter().find(|p| p.name == name)?;
        (found.material == Material::Metal).then_some(&found.shape)
    };
    let ([low, high], cap) = standing(metal("body")?)?;
    let (from, filled) = match metal("flange")? {
        Shape::Plate { from, .. } => (*from, false),
        round => (standing(round)?.0[0], true),
    };
    let glass = body.parts.iter().find(|p| p.name == "window");
    Some(Can {
        z: [from, low, high],
        cap,
        filled,
        window: glass.map(|_| crate::family::OPENING * cap),
    })
}

/// Whether a body is a metal can on a header.
pub(super) fn is_can(body: &Body) -> bool {
    read(body).is_some()
}

/// The middle and the diameter of a lead where it goes into the header.
fn wire(lead: &Lead) -> Option<([f64; 2], f64)> {
    let Lead::Formed { shapes, .. } = lead else {
        return None;
    };
    match shapes.last()? {
        Shape::Rod {
            path,
            section: Section::Round(d),
            ..
        } => path.last().map(|p| ([p[0], p[1]], *d)),
        _ => None,
    }
}

/// Builds the inside of a can: the header, the leads in their glass, and the die in the middle.
///
/// # Errors
/// When the die does not fit between the leads, or a lead has no room for glass around it.
pub(super) fn build(
    asked: &Inside,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> Result<Vec<Solid>, Error> {
    let Some(can) = read(&pkg.body) else {
        return Ok(Vec::new());
    };
    let [under, rim, high] = can.z;
    let sheet = SHEET.min(MOST_SHEET * can.cap);
    let inner = can.cap - sheet;
    let ceiling = high - sheet;
    let top = if can.filled {
        rim + (HEADER * (high - rim)).min(MOST_HEADER)
    } else {
        rim
    };
    let drum = |z: [f64; 2], r: f64| bar([0.0, 0.0, z[0]], [0.0, 0.0, z[1]], 2.0 * r);
    let glass = |shape: &Shape| shape_solid(INSULATOR, colors::GLAZE, Material::Body, shape, None);

    let leads: Vec<(&str, [f64; 2], f64)> = (pkg.leads())
        .filter_map(|(n, lead)| wire(lead).map(|(at, d)| (n, at, d)))
        .collect();
    let far = leads.iter().map(|(_, [x, y], _)| x.hypot(*y));
    let far = far.fold(0.0, f64::max);
    let mut apart = f64::INFINITY;
    for (i, (_, p, _)) in leads.iter().enumerate() {
        for (_, q, _) in leads.iter().skip(i + 1) {
            apart = apart.min((p[0] - q[0]).hypot(p[1] - q[1]));
        }
    }
    // The metal under the cap goes around the glass.
    let filling = inner - sheet;
    let bead = |d: f64| (BEAD * d).min(MOST_BEAD * apart).min(2.0 * (filling - far));
    if let Some((n, _, d)) = leads.iter().find(|(_, _, d)| bead(*d) < LEAST_BEAD * d) {
        return Err(Error::Invalid(format!(
            "lead {n} of {d:.3} mm has no room for glass around it: the leads reach {far:.3} mm from \
             the middle and are {apart:.3} mm apart, in a header of {filling:.3} mm radius"
        )));
    }

    // A square between the glass of the leads.
    let edge = |(_, [x, y], d): &(&str, [f64; 2], f64)| x.abs().max(y.abs()) - bead(*d) / 2.0;
    let free = (leads.iter().map(edge)).fold(filling / std::f64::consts::SQRT_2, f64::min);
    let room = Area::about([0.0; 2], [2.0 * (free - 0.05); 2]);
    let die = die_in(room, asked, [0.0; 2], room.size().map(|v| ON_HEADER * v))?;
    let thick = thickness(asked, ceiling - WALL - top)?;

    // The header is one piece of metal with the flange.
    let mut fill = Vec::new();
    if asked.leadframe {
        let plate = if can.filled {
            top - sheet.min(0.3 * (top - under))
        } else {
            under
        };
        if can.filled {
            fill.push(glass(&drum([under, plate], filling)));
        }
        fill.extend(leads.iter().map(|(_, [x, y], d)| {
            let shape = bar([*x, *y, plate], [*x, *y, top], bead(*d));
            glass(&shape)
        }));
    }
    let holes: Vec<&Solid> = fill.iter().collect();
    if can.filled
        && let Some(flange) = all.iter_mut().find(|s| s.name == "flange")
    {
        let shape = drum([rim, top], inner);
        let block = shape_solid("flange", flange.color, Material::Metal, &shape, None);
        if let Some(one) = join(&[flange, &block]) {
            *flange = one;
        }
    }
    // So is its tab.
    if let Some(at) = all.iter().position(|s| s.name == "tab") {
        let tab = all.remove(at);
        let flange = all.iter_mut().find(|s| s.name == "flange");
        let one = flange.and_then(|f| join(&[f, &tab]).map(|one| (f, one)));
        if let Some((flange, one)) = one {
            *flange = one;
        } else {
            all.insert(at, tab);
        }
    }
    hollow_out(all, &["flange"], &holes);
    let mut air = vec![glass(&drum([rim, ceiling], inner))];
    if let Some(open) = can.window {
        let pane = glass(&drum([ceiling, high], open));
        if let Some(window) = all.iter_mut().find(|s| s.name == "window")
            && let Some(one) = join(&[window, &pane])
        {
            *window = one;
        }
        air.push(pane);
    }
    hollow_out(all, &["body"], &air.iter().collect::<Vec<_>>());

    // What fills a header is one piece of glass.
    let mut solids = match join(&holes) {
        Some(one) if can.filled => vec![one],
        _ => fill,
    };
    if asked.leadframe {
        let up = top + (POST * (ceiling - top)).min(MOST_POST);
        solids.extend(leads.iter().map(|(n, [x, y], d)| {
            let shape = bar([*x, *y, under], [*x, *y, up], *d);
            let name = format!("pin_{n}");
            shape_solid(&name, colors::LEADFRAME, Material::Metal, &shape, None)
        }));
    }
    let z = [top, top + thick];
    solids.push(die.solid(DIE, colors::SILICON, Material::Body, z));
    Ok(solids)
}
