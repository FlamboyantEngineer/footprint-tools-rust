//! What a spec has to satisfy before anything is generated from it, and what is generated
//! before it is drawn. The generators divide by pitches, clamp to heights and hand outlines to a
//! polygon library that panics on non-finite input, so nothing impossible may reach them.

mod numbers;

use crate::Error;
use crate::dim::{Dim, Pick, Table};
use crate::family::{Dims, Slot};
use crate::package::{Body, BodyKind, LandShape, Pin};
use crate::spec::{Family, Pin1Mark, PinMap, Settings, Spec};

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
const NOT_NEGATIVE: [&str; 13] = [
    "F", "H1", "L1", "L3", "Q", "Q1", "Q2", "R", "R1", "e1", "e2", "L2", "t1",
];

fn invalid<T>(message: String) -> Result<T, Error> {
    Err(Error::Invalid(message))
}

/// The same about one field, by its path in the spec.
fn field<T>(at: impl Into<String>, message: String) -> Result<T, Error> {
    Err(Error::field(at, message))
}

/// Checks a spec whose family, table (in millimetres) and pin map are resolved.
pub(crate) fn spec(
    spec: &Spec,
    family: &Family,
    table: &Table,
    pins: &PinMap,
) -> Result<(), Error> {
    counts(family, pins)?;
    family.check_prefix()?;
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
            let at = format!("dims.{name}");
            row(&at, &at, &d, least)?;
        }
    }
    for symbol in NOT_NEGATIVE {
        if let Some(d) = dims.get(symbol) {
            let name = spec.aliases.get(symbol).map_or(symbol, String::as_str);
            let at = format!("dims.{name}");
            row(&at, &at, &d, 0.0)?;
        }
    }
    let named = |at: &str, name: &str, v: Option<f64>, least: f64| match v {
        Some(v) if v < least => field(at, format!("{name} is {v}, less than {least}")),
        _ => Ok(()),
    };
    let least = |at: &str, v: Option<f64>, least: f64| named(at, at, v, least);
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
        return field(
            "pins.exposed.chamfer",
            format!(
                "pins.exposed.chamfer of {chamfer} mm cuts the whole side of a pad {short} mm wide"
            ),
        );
    }
    for (at, size) in [
        ("pins.exposed.paste_size", ep.paste_size),
        ("pins.exposed.paste_pitch", ep.paste_pitch),
    ] {
        let short = size.map(|s| s[0].min(s[1]));
        let name = "pins.exposed.paste_size or paste_pitch";
        named(at, name, short, MIN_LENGTH)?;
    }
    for (id, o) in &pins.overrides {
        least(
            &format!("pins.overrides.{id}.lead_width"),
            o.lead_width,
            MIN_LENGTH,
        )?;
    }
    for (i, c) in pins.extra.iter().enumerate() {
        let name = |field: &str| format!("{field} of pad {}", c.number);
        let of_pad = |field: &str, v: Option<f64>, least: f64| {
            named(&format!("pins.extra[{i}].{field}"), &name(field), v, least)
        };
        of_pad("drill", c.drill, MIN_LENGTH)?;
        of_pad("slot_length", c.slot_length, MIN_LENGTH)?;
        of_pad("lead_height", c.lead_height, MIN_LENGTH)?;
        of_pad("radius", c.radius, 0.0)?;
        of_pad("mask_defined", c.mask_defined, 0.0)?;
        for r in &c.corner_radii {
            of_pad("corner_radii", Some(r[2]), 0.0)?;
        }
        for (k, t) in c.terminals.iter().enumerate() {
            let at = |field: &str| format!("pins.extra[{i}].terminals[{k}].{field}");
            let (width, length) = (at("width"), at("length"));
            row(&width, &name("terminal width"), &t.width, MIN_LENGTH)?;
            row(&length, &name("terminal length"), &t.length, MIN_LENGTH)?;
            let (radius, setback) = (at("radius"), at("setback"));
            named(&radius, &name("terminal radius"), Some(t.radius), 0.0)?;
            named(&setback, &name("terminal setback"), Some(t.setback), 0.0)?;
            // The outer end is outside the inner one at every pick.
            named(
                &setback,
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
        return field(
            "footprint.through.pad",
            format!("footprint.through.pad of {pad} mm is no larger than its hole of {hole} mm"),
        );
    }
    least("footprint.through.pad", t.pad, 0.02)?;
    least("footprint.ipc.courtyard", f.ipc.courtyard, 0.0)?;
    least("body.draft", spec.body.draft, 0.0)?;
    least("body.lead_exit", spec.body.lead_exit, 0.0)?;
    if let Some(share) = spec.body.lead_exit
        && share > 1.0
    {
        return field(
            "body.lead_exit",
            format!("body.lead_exit is at most 1, not {share}"),
        );
    }
    least("body.pin1_chamfer", spec.body.pin1_chamfer, 0.0)?;
    if let Some(corner) = spec.body.cut_corner
        && !(1..=4).contains(&corner)
    {
        return field(
            "body.cut_corner",
            format!("body.cut_corner is 1 to 4, not {corner}"),
        );
    }
    if let Some(count) = spec.body.spacers
        && usize::from(count) > crate::family::MOST_SPACERS
    {
        return field(
            "body.spacers",
            format!(
                "body.spacers is at most {}, not {count}",
                crate::family::MOST_SPACERS
            ),
        );
    }
    if let Some(inside) = &spec.inside {
        let short = inside.die.map(|[x, y]| x.min(y));
        least("inside.die", short, MIN_LENGTH)?;
        least("inside.die_thickness", inside.die_thickness, MIN_LENGTH)?;
    }
    if let Some(Pin1Mark::Dot { diameter, .. }) = &spec.pin1 {
        least("pin1.diameter", *diameter, MIN_LENGTH)?;
    }
    for (i, m) in spec.markings.iter().enumerate() {
        let at = format!("markings[{i}].height");
        named(&at, "the height of a marking", m.height, MIN_LENGTH)?;
    }
    let body = [
        ("body.color", &spec.body.color),
        ("body.lead_color", &spec.body.lead_color),
        ("body.marking_color", &spec.body.marking_color),
    ];
    if let Some(form) = spec.body.form
        && !crate::spec::Form::of(family).contains(&form)
    {
        return field(
            "body.form",
            "body.form is not one that a body of this family can have".into(),
        );
    }
    let on_feet = matches!(family, Family::Radial { prefix, .. } if prefix == "CAPRR");
    if spec.body.feet.is_some() && !on_feet {
        return field(
            "body.feet",
            "body.feet is for film capacitors in a box (CAPRR)".into(),
        );
    }
    let bands = spec.body.bands.as_deref().unwrap_or_default();
    if bands.len() > crate::family::MAX_BANDS || bands.iter().any(|c| c.rgba().is_none()) {
        return field(
            "body.bands",
            format!(
                "body.bands takes up to {} colors: names, #rrggbb, or 3 or 4 components from 0 to 1",
                crate::family::MAX_BANDS
            ),
        );
    }
    let body = body.map(|(at, color)| (at.to_owned(), at, color));
    let ink = (spec.markings.iter().enumerate()).map(|(i, m)| {
        let at = format!("markings[{i}].color");
        (at, "the color of a line of markings", &m.color)
    });
    for (at, name, color) in body.into_iter().chain(ink) {
        if color.as_ref().is_some_and(|c| c.rgba().is_none()) {
            return field(
                at,
                format!("{name} is not a color name, #rrggbb, or 3 or 4 components from 0 to 1"),
            );
        }
    }
    Ok(())
}

/// The lengths of a house style.
pub(crate) fn settings(house: &Settings) -> Result<(), Error> {
    for (name, value, least) in [
        ("silk_width", house.silk_width, MIN_LENGTH),
        ("fab_width", house.fab_width, MIN_LENGTH),
        ("courtyard_width", house.courtyard_width, MIN_LENGTH),
        ("text_height", house.text_height, MIN_LENGTH),
        ("least_gap", house.least_gap, 0.0),
        ("exposed_clearance", house.exposed_clearance, 0.0),
        ("drill_step", house.drill_step, MIN_LENGTH),
    ] {
        if let Some(v) = value
            && !(least..=MAX_VALUE).contains(&v)
        {
            let at = format!("settings.{name}");
            let message = format!("{at} is {v}: {least} to {MAX_VALUE} mm");
            return field(at, message);
        }
    }
    Ok(())
}

fn counts(family: &Family, pins: &PinMap) -> Result<(), Error> {
    if let Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. } = family
        && *rows.max(cols) > MAX_ROWS
    {
        return field(
            "family",
            format!("a grid of {rows} x {cols} contacts: at most {MAX_ROWS} each way"),
        );
    }
    let positions = match family {
        Family::Bga { .. } | Family::GridArray { .. } => 0,
        other => other.positions(),
    };
    if positions > MAX_PINS {
        return field("family", format!("{positions} pins: at most {MAX_PINS}"));
    }
    if let Some([x, y]) = pins.exposed.paste_grid
        && !(1..=MAX_PER_PAD).contains(&x.saturating_mul(y))
    {
        return field(
            "pins.exposed.paste_grid",
            format!("pins.exposed.paste_grid of {x} x {y} windows: 1 to {MAX_PER_PAD}"),
        );
    }
    if let Some(vias) = &pins.exposed.vias
        && vias.positions.len() > MAX_PER_PAD
    {
        return field(
            "pins.exposed.vias.positions",
            format!(
                "pins.exposed.vias.positions has {} entries: at most {MAX_PER_PAD}",
                vias.positions.len()
            ),
        );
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

/// A row in ascending order, no value of it below `least`: the one at the path `at`, called `name`.
fn row(at: &str, name: &str, d: &Dim, least: f64) -> Result<(), Error> {
    if !d.is_ascending() {
        return field(
            at,
            format!("{name} is out of order: {d} (minimum, nominal, maximum)"),
        );
    }
    if d.pick(Pick::Min) < least {
        return field(
            at,
            format!("{name} is {}, less than {least}", d.pick(Pick::Min)),
        );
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
            return field(
                "pins.exposed",
                format!(
                    "the paste windows of the exposed pad reach over {reach:.3} mm of a land of {:.3} mm: \
                 pins.exposed.paste_grid, paste_pitch or paste_size",
                    land[k]
                ),
            );
        }
    }
    Ok(())
}

/// The outer contacts of every row and grid that `slots` has are beside or under the body, not past its
/// corners: sizes that were taken the wrong way round do not make a part.
pub(crate) fn contacts_on_body<'a>(
    family: &Family,
    body: &Body,
    slots: impl Iterator<Item = &'a Slot>,
) -> Result<(), Error> {
    let grid = match family {
        Family::Bga { .. } | Family::GridArray { .. } => true,
        Family::GullWingDual { .. }
        | Family::GullWingQuad { .. }
        | Family::NoLeadDual { .. }
        | Family::NoLeadQuad { .. }
        | Family::SmallOutline { .. }
        | Family::ChipCarrier { .. }
        | Family::ChipArray { .. }
        | Family::DualInLine { .. }
        | Family::Tab { .. } => false,
        // One contact at each side, wires that may be bent apart, or a connector, whose contacts may
        // stand out of its housing.
        Family::Chip { .. }
        | Family::MoldedFlat { .. }
        | Family::Melf { .. }
        | Family::Can { .. }
        | Family::Dfn { .. }
        | Family::ChipFeedthrough { .. }
        | Family::CornerConcave { .. }
        | Family::Axial { .. }
        | Family::Radial { .. }
        | Family::SingleInLine { .. }
        | Family::Flange { .. }
        | Family::RoundCan { .. }
        | Family::Header { .. }
        | Family::TestPoint { .. }
        | Family::Standoff { .. }
        | Family::Custom { .. } => return Ok(()),
    };
    let half = [body.x / 2.0, body.y / 2.0];
    // The least and the greatest place along X and along Y.
    let mut reach = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for slot in slots {
        let along_y = (slot.land.side).is_none_or(|side| side.out()[0] != 0.0);
        for (k, [least, most]) in reach.iter_mut().enumerate() {
            if grid || along_y == (k == 1) {
                *least = least.min(slot.land.center[k]);
                *most = most.max(slot.land.center[k]);
            }
        }
    }
    for (k, [least, most]) in reach.into_iter().enumerate() {
        let past = (body.at[k] - half[k] - least).max(most - body.at[k] - half[k]);
        if past > 1e-6 {
            return invalid(format!(
                "the outer contacts are {} mm apart along {}, and the body is only {} mm long there: \
                 is its other size meant?",
                short(most - least),
                ["X", "Y"][k],
                short(2.0 * half[k])
            ));
        }
    }
    Ok(())
}

/// A length without the noise of its calculation.
fn short(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// The board stores a pad size and its margin as two independently rounded lengths.
fn positive_size(size: [f64; 2], margin: f64) -> bool {
    use ecad_model::geometry::mm;

    size.into_iter()
        .all(|v| v.is_finite() && v + 2.0 * margin > 0.0 && mm(v) > -2 * mm(margin))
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
        return field(
            "body.draft",
            format!("body.draft of {draft} mm leaves no top face"),
        );
    }
    if 2.0 * body.pin1_chamfer > body.x.min(body.y) {
        return field(
            "body.pin1_chamfer",
            format!(
                "body.pin1_chamfer of {} mm is more than half the body",
                body.pin1_chamfer
            ),
        );
    }
    for land in pins.iter().flat_map(|p| &p.lands) {
        if !positive_size(land.size, 0.0) || land.center.iter().any(|v| !v.is_finite()) {
            return invalid(format!("the land of pad {} has no size", land.number));
        }
        if let (Some(hole), None) = (land.drill, &land.side)
            && !(hole.is_finite() && hole > 0.0)
        {
            return invalid(format!("the hole of pad {} has no size", land.number));
        }
        // The hole of a free-form land was checked with it.
        if let (Some(hole), None) = (land.drill, land.slot)
            && !matches!(land.shape, LandShape::Polygon(_))
            && hole > land.size[0].min(land.size[1]) - 1e-6
        {
            let [hole, x, y] = [hole, land.size[0], land.size[1]].map(short);
            return invalid(format!(
                "the hole of pad {} ({hole} mm) leaves no copper of its {x} x {y} mm pad",
                land.number
            ));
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
        let free_form = matches!(land.shape, LandShape::Polygon(_));
        let paste = match &land.paste {
            Some(openings) => openings.iter().all(|a| positive_size(a.size, 0.0)),
            None => free_form || positive_size(land.size, land.paste_margin),
        };
        if !paste {
            return field(
                "footprint.paste_margin",
                format!(
                    "footprint.paste_margin of {} mm leaves no paste on pad {}",
                    land.paste_margin, land.number
                ),
            );
        }
        let mask = match &land.mask {
            Some(opening) => positive_size(opening.size, 0.0),
            None => free_form || positive_size(land.size, land.mask_margin.unwrap_or_default()),
        };
        if !mask {
            return invalid(format!(
                "the mask opening of pad {} has no size",
                land.number
            ));
        }
    }
    Ok(())
}
