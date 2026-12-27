//! What a spec has to satisfy before anything is generated from it, and what is generated
//! before it is drawn. The generators divide by pitches, clamp to heights and hand outlines to a
//! polygon library that panics on non-finite input, so nothing impossible may reach them.

mod numbers;

use crate::Error;
use crate::dim::{Dim, Pick, Table};
use crate::family::Dims;
use crate::package::{Body, BodyKind, LandShape, Pin};
use crate::spec::{Family, Pin1Mark, PinMap, Spec};

/// Most lead positions of a leaded or no-lead package: many times the largest one made.
pub(crate) const MAX_PINS: usize = 4096;
/// Most rows, and most columns, of a grid: the largest ones made have about 80.
pub(crate) const MAX_ROWS: usize = 128;
/// Most paste windows, and most vias, in one pad: a 32 x 32 grid.
pub(crate) const MAX_PER_PAD: usize = 1024;
/// Largest length, and largest angle in degrees, of a spec: 1 m is far beyond any package and
/// keeps every coordinate exact.
pub(crate) const MAX_VALUE: f64 = 1000.0;
/// Smallest length that has to be there, 1 um: thinner than any metal in a package, and still a
/// thousand steps of the nanometre grid.
const MIN_LENGTH: f64 = 0.001;

/// Family symbols of lengths that no package has at zero.
const POSITIVE: [&str; 41] = [
    "A", "A2", "A3", "A4", "D", "D1", "D2", "D3", "D4", "D5", "E", "E1", "E2", "E3", "E4", "H",
    "L", "Lp", "N", "P", "S", "T", "W", "b", "b1", "b2", "c", "e", "eA", "eD", "eE", "t", "A1",
    "b3", "F1", "j", "k", "b4", "b5", "L4", "c2",
];
/// Family symbols of distances and lengths that may be zero.
const NOT_NEGATIVE: [&str; 12] = [
    "F", "H1", "L1", "L3", "Q", "Q1", "Q2", "R", "R1", "e1", "e2", "L2",
];

fn invalid<T>(message: String) -> Result<T, Error> {
    Err(Error::Invalid(message))
}

/// Checks a spec whose family, table (in millimetres) and pin map are resolved.
pub(crate) fn spec(
    spec: &Spec,
    family: &Family,
    table: &Table,
    pins: &PinMap,
) -> Result<(), Error> {
    counts(family, pins)?;
    // Every number of the spec, whatever field it is in.
    let resolved = Spec {
        dims: table.clone(),
        pins: pins.clone(),
        ..spec.clone()
    };
    numbers::check(&resolved)?;
    let dims = Dims {
        table,
        aliases: &spec.aliases,
    };
    for symbol in POSITIVE {
        // Only a BGA stands on its `A1`; other bodies may touch the board.
        let least = if symbol == "A1" && !matches!(family, Family::Bga { .. }) {
            0.0
        } else {
            MIN_LENGTH
        };
        if let Some(d) = dims.get(symbol) {
            let name = spec.aliases.get(symbol).map_or(symbol, String::as_str);
            row(&format!("dims.{name}"), &d, least)?;
        }
    }
    for symbol in NOT_NEGATIVE {
        if let Some(d) = dims.get(symbol) {
            let name = spec.aliases.get(symbol).map_or(symbol, String::as_str);
            row(&format!("dims.{name}"), &d, 0.0)?;
        }
    }
    let least = |name: &str, v: Option<f64>, least: f64| match v {
        Some(v) if v < least => invalid(format!("{name} is {v}, less than {least}")),
        _ => Ok(()),
    };
    let ep = &pins.exposed;
    least("pins.exposed.radius", ep.radius, 0.0)?;
    least("pins.exposed.chamfer", ep.chamfer, 0.0)?;
    // The cut leaves something of the shorter side, of the land and of the metal at every pick.
    let sides = (ep.size.into_iter().flatten()).chain(
        ["D2", "E2"]
            .iter()
            .filter_map(|s| Some(dims.get(s)?.pick(Pick::Min))),
    );
    if let (Some(chamfer), Some(short)) = (ep.chamfer, sides.reduce(f64::min))
        && !ep.omit
        && chamfer > short - MIN_LENGTH
    {
        return invalid(format!(
            "pins.exposed.chamfer of {chamfer} mm cuts the whole side of a pad {short} mm wide"
        ));
    }
    for size in ep.paste_size.iter().chain(&ep.paste_pitch) {
        let short = size[0].min(size[1]);
        least(
            "pins.exposed.paste_size or paste_pitch",
            Some(short),
            MIN_LENGTH,
        )?;
    }
    for (id, o) in &pins.overrides {
        least(
            &format!("pins.overrides.{id}.lead_width"),
            o.lead_width,
            MIN_LENGTH,
        )?;
    }
    for c in &pins.extra {
        let name = |field: &str| format!("{field} of pad {}", c.number);
        least(&name("drill"), c.drill, MIN_LENGTH)?;
        least(&name("slot_length"), c.slot_length, MIN_LENGTH)?;
        least(&name("lead_height"), c.lead_height, MIN_LENGTH)?;
        least(&name("radius"), c.radius, 0.0)?;
        least(&name("mask_defined"), c.mask_defined, 0.0)?;
        for r in &c.corner_radii {
            least(&name("corner_radii"), Some(r[2]), 0.0)?;
        }
        for t in &c.terminals {
            row(&name("terminal width"), &t.width, MIN_LENGTH)?;
            row(&name("terminal length"), &t.length, MIN_LENGTH)?;
            least(&name("terminal radius"), Some(t.radius), 0.0)?;
            least(&name("terminal setback"), Some(t.setback), 0.0)?;
            // The outer end is outside the inner one at every pick.
            least(
                &name("terminal length less its setback"),
                Some(t.length.pick(Pick::Min) - t.setback),
                MIN_LENGTH,
            )?;
        }
    }
    let f = &spec.footprint;
    least("footprint.silk_width", f.silk_width, 0.0)?;
    least("footprint.silk_clearance", f.silk_clearance, 0.0)?;
    least("footprint.ipc.round_off", f.ipc.round_off, 1e-6)?;
    let t = &f.through;
    least("footprint.through.hole", t.hole, 0.01)?;
    least("footprint.through.slot_length", t.slot_length, 0.01)?;
    least("footprint.through.board", t.board, 0.0)?;
    if let (Some(hole), Some(pad)) = (t.hole, t.pad)
        && pad <= hole
    {
        return invalid(format!(
            "footprint.through.pad of {pad} mm is no larger than its hole of {hole} mm"
        ));
    }
    least("footprint.through.pad", t.pad, 0.02)?;
    least("footprint.ipc.courtyard", f.ipc.courtyard, 0.0)?;
    least("body.draft", spec.body.draft, 0.0)?;
    least("body.lead_exit", spec.body.lead_exit, 0.0)?;
    if let Some(share) = spec.body.lead_exit
        && share > 1.0
    {
        return invalid(format!("body.lead_exit is at most 1, not {share}"));
    }
    least("body.pin1_chamfer", spec.body.pin1_chamfer, 0.0)?;
    if let Some(corner) = spec.body.cut_corner
        && !(1..=4).contains(&corner)
    {
        return Err(Error::Invalid(format!(
            "body.cut_corner is 1 to 4, not {corner}"
        )));
    }
    if let Some(count) = spec.body.spacers
        && usize::from(count) > crate::family::MOST_SPACERS
    {
        return Err(Error::Invalid(format!(
            "body.spacers is at most {}, not {count}",
            crate::family::MOST_SPACERS
        )));
    }
    if let Some(inside) = &spec.inside {
        let short = inside.die.map(|[x, y]| x.min(y));
        least("inside.die", short, MIN_LENGTH)?;
        least("inside.die_thickness", inside.die_thickness, MIN_LENGTH)?;
    }
    if let Some(Pin1Mark::Dot { diameter, .. }) = &spec.pin1 {
        least("pin1.diameter", *diameter, MIN_LENGTH)?;
    }
    for m in &spec.markings {
        least("the height of a marking", m.height, MIN_LENGTH)?;
    }
    let body = [
        ("body.color", &spec.body.color),
        ("body.lead_color", &spec.body.lead_color),
        ("body.marking_color", &spec.body.marking_color),
    ];
    if let Some(form) = spec.body.form
        && !crate::spec::Form::of(family).contains(&form)
    {
        return invalid("body.form is not one that a body of this family can have".into());
    }
    let on_feet = matches!(family, Family::Radial { prefix, .. } if prefix == "CAPRR");
    if spec.body.feet.is_some() && !on_feet {
        return invalid("body.feet is for film capacitors in a box (CAPRR)".into());
    }
    let bands = spec.body.bands.as_deref().unwrap_or_default();
    if bands.len() > crate::family::MAX_BANDS || bands.iter().any(|c| c.rgba().is_none()) {
        return invalid(format!(
            "body.bands takes up to {} colors: names, #rrggbb, or 3 or 4 components from 0 to 1",
            crate::family::MAX_BANDS
        ));
    }
    let ink = (spec.markings.iter()).map(|m| ("the color of a line of markings", &m.color));
    for (name, color) in body.into_iter().chain(ink) {
        if color.as_ref().is_some_and(|c| c.rgba().is_none()) {
            return invalid(format!(
                "{name} is not a color name, #rrggbb, or 3 or 4 components from 0 to 1"
            ));
        }
    }
    Ok(())
}

fn counts(family: &Family, pins: &PinMap) -> Result<(), Error> {
    if let Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. } = family
        && *rows.max(cols) > MAX_ROWS
    {
        return invalid(format!(
            "a grid of {rows} x {cols} contacts: at most {MAX_ROWS} each way"
        ));
    }
    let positions = match family {
        Family::Bga { .. } | Family::GridArray { .. } => 0,
        other => other.positions(),
    };
    if positions > MAX_PINS {
        return invalid(format!("{positions} pins: at most {MAX_PINS}"));
    }
    if let Some([x, y]) = pins.exposed.paste_grid
        && !(1..=MAX_PER_PAD).contains(&x.saturating_mul(y))
    {
        return invalid(format!(
            "pins.exposed.paste_grid of {x} x {y} windows: 1 to {MAX_PER_PAD}"
        ));
    }
    if let Some(vias) = &pins.exposed.vias
        && vias.positions.len() > MAX_PER_PAD
    {
        return invalid(format!(
            "pins.exposed.vias.positions has {} entries: at most {MAX_PER_PAD}",
            vias.positions.len()
        ));
    }
    Ok(())
}

/// Check the final drill and ring after the house style has changed their sizes.
pub(crate) fn thermal_via(drill: f64, diameter: f64) -> Result<(), Error> {
    use ecad_model::geometry::mm;

    if !(MIN_LENGTH..=MAX_VALUE).contains(&drill) {
        return invalid(format!(
            "a thermal via drill of {drill} mm must be between {MIN_LENGTH} and {MAX_VALUE} mm"
        ));
    }
    if !(MIN_LENGTH..=MAX_VALUE).contains(&diameter) {
        return invalid(format!(
            "a thermal via diameter of {diameter} mm must be between {MIN_LENGTH} and {MAX_VALUE} mm"
        ));
    }
    // A positive difference in millimetres may disappear on the board's nanometre grid.
    if mm(diameter) <= mm(drill) {
        return invalid(format!(
            "a via of {diameter} mm with a {drill} mm drill has no ring"
        ));
    }
    Ok(())
}

/// Every number of an edit is possible.
pub(crate) fn edit(edit: &crate::edit::FootprintEdit) -> Result<(), Error> {
    numbers::check(edit)
}

/// A row in ascending order, no value of it below `least`.
fn row(name: &str, d: &Dim, least: f64) -> Result<(), Error> {
    if !d.is_ascending() {
        return invalid(format!(
            "{name} is out of order: {d} (minimum, nominal, maximum)"
        ));
    }
    if d.pick(Pick::Min) < least {
        return invalid(format!(
            "{name} is {}, less than {least}",
            d.pick(Pick::Min)
        ));
    }
    Ok(())
}

/// The paste windows of an exposed pad lie on its land.
pub(crate) fn windows(
    land: [f64; 2],
    grid: [usize; 2],
    pitch: [f64; 2],
    window: [f64; 2],
) -> Result<(), Error> {
    for k in 0..2 {
        let reach = (grid[k].max(1) - 1) as f64 * pitch[k] + window[k];
        if reach > land[k] + 1e-6 {
            return invalid(format!(
                "the paste windows of the exposed pad reach over {reach:.3} mm of a land of {:.3} mm: \
                 pins.exposed.paste_grid, paste_pitch or paste_size",
                land[k]
            ));
        }
    }
    Ok(())
}

/// Checks the body and the lands made for one pick.
pub(crate) fn made(body: &Body, pins: &[Pin]) -> Result<(), Error> {
    if body.z1 <= body.z0 {
        return invalid(format!(
            "the body has no height: it goes from {:.3} to {:.3} mm (A or A2 against A1, or T)",
            body.z0, body.z1
        ));
    }
    if let BodyKind::Molded { draft, .. } = body.kind
        && 2.0 * draft >= body.x.min(body.y)
    {
        return invalid(format!("body.draft of {draft} mm leaves no top face"));
    }
    if 2.0 * body.pin1_chamfer > body.x.min(body.y) {
        return invalid(format!(
            "body.pin1_chamfer of {} mm is more than half the body",
            body.pin1_chamfer
        ));
    }
    for land in pins.iter().flat_map(|p| &p.lands) {
        let sized = land.size.iter().all(|v| v.is_finite() && *v > 0.0);
        if !sized || land.center.iter().any(|v| !v.is_finite()) {
            return invalid(format!("the land of pad {} has no size", land.number));
        }
        if let (Some(hole), None) = (land.drill, &land.side)
            && !(hole.is_finite() && hole > 0.0)
        {
            return invalid(format!("the hole of pad {} has no size", land.number));
        }
        if let (Some(width), Some(slot)) = (land.drill, land.slot) {
            if !slot.length.is_finite() || slot.length <= width || !slot.rotation.is_finite() {
                return invalid(format!(
                    "the slot of pad {} is {} mm long and {width} mm wide: it has to be longer \
                     than wide",
                    land.number, slot.length
                ));
            }
            if land.ring().is_some_and(|ring| ring <= 5e-7) {
                return invalid(format!(
                    "the slot of {width} x {} mm of pad {} leaves no ring in a land of {:.3} x \
                     {:.3} mm",
                    slot.length, land.number, land.size[0], land.size[1]
                ));
            }
        }
        // Without windows of its own, the paste is the land less the margin. That of a free-form
        // land is its own mask opening, which was checked with it.
        let plain = land.paste.is_none() && !matches!(land.shape, LandShape::Polygon(_));
        let paste = land.paste.iter().flatten().map(|a| a.size);
        let shrunk = plain.then(|| land.size.map(|v| v + 2.0 * land.paste_margin));
        if (paste.chain(shrunk).flatten()).any(|v| !v.is_finite() || v <= 0.0) {
            return invalid(format!(
                "footprint.paste_margin of {} mm leaves no paste on pad {}",
                land.paste_margin, land.number
            ));
        }
        if let Some(mask) = &land.mask
            && mask.size.iter().any(|v| !v.is_finite() || *v <= 0.0)
        {
            return invalid(format!(
                "the mask opening of pad {} has no size",
                land.number
            ));
        }
    }
    Ok(())
}

/// The numbers of lines and shapes that a spec or an edit draws. Keep conversion from millimetres
/// after the range checks so NaN, infinity or saturation cannot move a connection.
pub(crate) mod shape {
    use super::invalid;
    use crate::Error;
    use ecad_model::geometry::{Coord, Point, mm};

    pub(crate) const MAX_SHAPES: usize = 1024;
    pub(crate) const MAX_POINTS: usize = 4096;
    pub(crate) const MAX_VERTICES: usize = 16_384;
    // Half of MAX_VALUE leaves room for a radius or pin length past its origin.
    pub(crate) const MAX_COORD: f64 = super::MAX_VALUE / 2.0;
    pub(crate) const MAX_WIDTH: f64 = 5.0;
    pub(crate) const MIN_SIZE: f64 = super::MIN_LENGTH;

    pub(crate) fn length(label: &str, n: f64, min: f64, max: f64) -> Result<Coord, Error> {
        if !(min..=max).contains(&n) {
            return invalid(format!("{label} must be between {min} and {max} mm"));
        }
        Ok(mm(n))
    }

    pub(crate) fn point([x, y]: [f64; 2]) -> Result<Point, Error> {
        Ok(Point::new(
            length("X", x, -MAX_COORD, MAX_COORD)?,
            length("Y", y, -MAX_COORD, MAX_COORD)?,
        ))
    }

    pub(crate) fn angles(start: f64, sweep: f64) -> Result<(), Error> {
        if !((-360.0..=360.0).contains(&start) && 0.0 < sweep.abs() && sweep.abs() < 360.0) {
            return invalid(
                "Use startAngle from -360 to 360 and a nonzero sweep under one turn".into(),
            );
        }
        Ok(())
    }

    pub(crate) fn points(polygon: bool, count: usize, remaining: &mut usize) -> Result<(), Error> {
        let min = if polygon { 3 } else { 2 };
        if !(min..=MAX_POINTS).contains(&count) || count > *remaining {
            return invalid(format!(
                "Give {min} to {MAX_POINTS} points per shape, up to {MAX_VERTICES} in total"
            ));
        }
        *remaining -= count;
        Ok(())
    }
}

/// The layout of a drawn symbol.
#[cfg(feature = "symbols")]
pub(crate) mod symbol {
    use super::shape::MAX_SHAPES;
    use super::{MAX_PINS, invalid};
    use crate::Error;
    use crate::symbol::Drawing;

    pub(crate) fn layout(
        spec: &schematic_tools::symbol::SymbolSpec,
        drawing: &Drawing,
    ) -> Result<(), Error> {
        if !spec.units.is_empty()
            || spec
                .pins
                .iter()
                .any(|p| p.side.is_some() || !p.group.is_empty())
        {
            return invalid("With symbol.drawing omit units and pin side and group".into());
        }
        if drawing.pins.len() > MAX_PINS || spec.pins.len() != drawing.pins.len() {
            return invalid(format!(
                "Give one drawing.pins placement per symbol.pins entry (0 to {MAX_PINS})"
            ));
        }
        if !(1..=MAX_SHAPES).contains(&drawing.shapes.len()) {
            return invalid(format!("Give 1 to {MAX_SHAPES} drawing shapes"));
        }
        Ok(())
    }
}
