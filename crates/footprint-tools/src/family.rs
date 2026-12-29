//! Family generators: from a dimension table to lead positions with their lands and leads.
//!
//! Lands come from the toleranced table through IPC-7352 ([`crate::ipc`]), or as a
//! datasheet draws them, and do not depend on the pick. Leads and the body use the picked values,
//! so the min, nominal and max models share one footprint.

mod castellated;
mod cover;
mod feedthrough;
mod flanges;
mod forms;
pub(crate) use forms::bar;
mod grid;
mod headers;
mod inductors;
mod lamps;
mod prefixes;
mod rounds;
mod slug;
mod standoff;
mod surface;
mod through;

pub(crate) use headers::{Kind as HeaderKind, MOST_SPACERS, usual as usual_header};

use ecad_model::Diagnostic;

use crate::Error;
use crate::codes;
use crate::dim::{Dim, Pick, Table};
use crate::ipc::{Ipc, IpcOverrides, LandPair, LeadFamily};
use crate::package::{Aperture, Body, BodyKind, Land, LandShape, Lead, Side};
use crate::panel::Panel;
use crate::pinmap::grid_in;
use crate::solid::{Material, Rgba};
use crate::spec::{
    BodyOptions, Corners, DrawnLands, Face, Family, Form, LandShapeSpec, MountingHole, Settings,
    Through,
};
use crate::validate::MAX_PER_PAD;

/// A lead position before the pin map.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// Default number, the position id.
    pub id: String,
    /// Land.
    pub land: Land,
    /// Lead.
    pub lead: Option<Lead>,
}

/// A note that lands are smaller than usual.
fn shorter(message: impl Into<String>) -> Diagnostic {
    Diagnostic::warning(codes::LANDS_SHORTENED, message)
}

/// What a family produces.
#[derive(Debug, Clone, PartialEq)]
pub struct Raw {
    /// Lead positions in default pad order.
    pub slots: Vec<Slot>,
    /// Body.
    pub body: Body,
    /// Exposed pad land and its solid, when the table has `D2`/`E2`.
    pub exposed: Option<(Land, Lead)>,
    /// Courtyard excess.
    pub courtyard: f64,
    /// IPC name without the pin count and density suffix (`SOIC127P600X175`). In a name with
    /// another end, `{n}` stands for the pin count, `{s}` for the density suffix and `{f}` for the
    /// density level's own letter.
    pub ipc_stem: String,
    /// Two-row package (text reads down Y).
    pub reads_down: bool,
    /// Pitch.
    pub pitch: Option<f64>,
    /// Nominal width of the leads in a row.
    pub lead_width: Option<f64>,
    /// Whether the lead lands were shortened to keep clear of the exposed pad.
    pub shortened: bool,
    /// Unplated holes that belong to the package, such as that for the screw of a tab.
    pub holes: Vec<MountingHole>,
    /// What the author of the spec should know.
    pub notes: Vec<Diagnostic>,
}

impl Raw {
    /// Positions around a body, without an exposed pad.
    fn new(slots: Vec<Slot>, body: Body, courtyard: f64, ipc_stem: String) -> Self {
        Raw {
            slots,
            body,
            exposed: None,
            courtyard,
            ipc_stem,
            reads_down: false,
            pitch: None,
            lead_width: None,
            shortened: false,
            holes: Vec::new(),
            notes: Vec::new(),
        }
    }
}

/// Reads table symbols through the spec's aliases.
pub struct Dims<'a> {
    /// The table.
    pub table: &'a Table,
    /// Family symbol to datasheet symbol.
    pub aliases: &'a std::collections::BTreeMap<String, String>,
}

impl Dims<'_> {
    fn key<'s>(&'s self, s: &'s str) -> &'s str {
        self.aliases.get(s).map_or(s, String::as_str)
    }
    /// The row a family symbol reads.
    pub fn get(&self, s: &str) -> Option<Dim> {
        self.table.get(self.key(s)).copied()
    }
    fn need(&self, s: &str) -> Result<Dim, Error> {
        self.get(s)
            .ok_or_else(|| Error::MissingDimension(self.key(s).to_owned()))
    }
    fn or(&self, s: &str, d: Dim) -> Dim {
        self.get(s).unwrap_or(d)
    }
}

/// Options the generators need from the spec.
pub struct Options<'a> {
    /// IPC overrides.
    pub ipc: &'a IpcOverrides,
    /// Body look.
    pub body: &'a BodyOptions,
    /// Land shape for leads.
    pub shape: Option<LandShapeSpec>,
    /// Paste margin for lead lands.
    pub paste_margin: f64,
    /// Lands a datasheet draws, instead of the IPC calculation.
    pub drawn: Option<&'a DrawnLands>,
    /// Exposed pad options.
    pub exposed: &'a crate::spec::ExposedPad,
    /// Colour bands of an axial or MELF resistor.
    pub bands: &'a [Rgba],
    /// Form of the body of a round part, when it is not the usual one.
    pub form: Option<Form>,
    /// House style.
    pub settings: &'a Settings,
    /// Holes of a through-hole family.
    pub through: &'a Through,
    /// Whether pin 1 is marked, with a square pad on a through-hole part.
    pub polarized: bool,
}

/// The most colour bands a resistor has.
pub(crate) const MAX_BANDS: usize = rounds::BANDS.len();

impl Options<'_> {
    /// The body's colour, when the spec has one.
    fn color(&self) -> Option<Rgba> {
        self.body.color.as_ref().and_then(crate::spec::Color::rgba)
    }

    /// The lands across a lead span, on the left and right or (`vertical`) at the top and
    /// bottom.
    fn lands(&self, ipc: &Ipc, span: &Dim, term: &Dim, width: &Dim, vertical: bool) -> LandPair {
        let Some(d) = self.drawn else {
            return ipc.pair(span, term, width);
        };
        let [z, g] = if vertical {
            [d.outer_y.unwrap_or(d.outer), d.inner_y.unwrap_or(d.inner)]
        } else {
            [d.outer, d.inner]
        };
        LandPair {
            z,
            g,
            x: d.width,
            courtyard: ipc.goals.courtyard,
        }
    }
}

/// Generates the positions of a family.
///
/// # Errors
/// When the table lacks a symbol the family needs, or the counts do not make sense.
pub fn generate(family: &Family, d: &Dims, pick: Pick, o: &Options) -> Result<Raw, Error> {
    let mut raw = lay_out(family, d, pick, o)?;
    if o.drawn.is_none() {
        part_neighbours(&mut raw, o.settings.least_gap());
    }
    Ok(raw)
}

/// Narrows the lands of a row whose fillets leave less than `least` between neighbours, which
/// happens at pitches of 0.4 mm.
fn part_neighbours(raw: &mut Raw, least: f64) {
    let mut noted = false;
    for side in [Side::Left, Side::Bottom, Side::Right, Side::Top] {
        let k = usize::from(side.out()[0] != 0.0);
        let row: Vec<usize> = (0..raw.slots.len())
            .filter(|i| raw.slots[*i].land.side == Some(side))
            .collect();
        let gap = |w: &[usize]| {
            let (a, b) = (&raw.slots[w[0]].land, &raw.slots[w[1]].land);
            (a.center[k] - b.center[k]).abs() - f64::midpoint(a.size[k], b.size[k])
        };
        let gap = row.windows(2).map(gap).fold(f64::INFINITY, f64::min);
        let less = least - gap;
        if less > 1e-6 {
            for i in row {
                let width = &mut raw.slots[i].land.size[k];
                *width = (*width - less).max(0.5 * *width);
            }
            noted = true;
        }
    }
    if noted {
        raw.notes.push(shorter(format!(
            "the lands are narrower than their fillets ask for, to keep {least} mm between neighbours"
        )));
    }
}

fn lay_out(family: &Family, d: &Dims, pick: Pick, o: &Options) -> Result<Raw, Error> {
    match family {
        Family::Chip { prefix } => chip(d, pick, o, prefix),
        Family::MoldedFlat { prefix } => molded_flat(d, pick, o, prefix),
        Family::GullWingDual { pins } => {
            if *pins == 0 || pins % 2 != 0 {
                return Err(Error::Invalid(format!(
                    "a two-row package needs an even number of positions, not {pins}"
                )));
            }
            gull_wing(
                d,
                pick,
                o,
                &[(Side::Left, pins / 2), (Side::Right, pins / 2)],
            )
        }
        Family::GullWingQuad { pins_x, pins_y } => gull_wing(
            d,
            pick,
            o,
            &[
                (Side::Left, *pins_x),
                (Side::Bottom, *pins_y),
                (Side::Right, *pins_x),
                (Side::Top, *pins_y),
            ],
        ),
        Family::NoLeadDual { pins } => {
            if *pins == 0 || pins % 2 != 0 {
                return Err(Error::Invalid(format!(
                    "a two-row package needs an even number of positions, not {pins}"
                )));
            }
            no_lead(
                d,
                pick,
                o,
                &[(Side::Left, pins / 2), (Side::Right, pins / 2)],
            )
        }
        Family::NoLeadQuad { pins_x, pins_y } => no_lead(
            d,
            pick,
            o,
            &[
                (Side::Left, *pins_x),
                (Side::Bottom, *pins_y),
                (Side::Right, *pins_x),
                (Side::Top, *pins_y),
            ],
        ),
        Family::Bga { rows, cols } => bga(d, pick, o, *rows, *cols),
        Family::Melf { prefix } => surface::melf(d, pick, o, prefix),
        Family::Can { prefix } if prefix.starts_with("IND") => {
            inductors::shielded(d, pick, o, prefix)
        }
        Family::Can { prefix } => surface::can(d, pick, o, prefix),
        Family::Dfn { prefix, pins } => surface::dfn(d, pick, o, prefix, *pins),
        Family::ChipArray { prefix, pins } => surface::chip_array(d, pick, o, prefix, *pins),
        Family::ChipFeedthrough { prefix } => feedthrough::chip(d, pick, o, prefix),
        Family::CornerConcave { prefix } => surface::corner_concave(d, pick, o, prefix),
        Family::SmallOutline { prefix, pins } => surface::small_outline(d, pick, o, prefix, *pins),
        Family::ChipCarrier {
            prefix,
            pins_x,
            pins_y,
        } => surface::chip_carrier(d, pick, o, prefix, [*pins_x, *pins_y]),
        Family::Tab { prefix, pins } => surface::tab(d, pick, o, prefix, *pins),
        Family::GridArray {
            prefix,
            rows,
            cols,
            square,
            ..
        } => {
            let grid = grid::Grid {
                prefix,
                rows: *rows,
                cols: *cols,
                staggered: family.is_staggered(),
                square: *square,
                ceramic: is_ceramic_grid(family, o.form),
            };
            grid::grid_array(d, pick, o, grid)
        }
        Family::Axial { prefix, vertical } => through::axial(d, pick, o, prefix, *vertical),
        Family::Radial { prefix, pins } => through::radial(d, pick, o, prefix, *pins),
        Family::DualInLine { prefix, pins } => through::dual_in_line(d, pick, o, prefix, *pins),
        Family::SingleInLine { prefix, pins } => through::single_in_line(d, pick, o, prefix, *pins),
        Family::Flange {
            prefix,
            pins,
            lying,
            face_down,
        } => {
            let mount = if *lying {
                flanges::Mount::Lying {
                    face_down: *face_down,
                }
            } else {
                flanges::Mount::Standing
            };
            flanges::flange(d, pick, o, prefix, *pins, mount)
        }
        Family::RoundCan { prefix, pins } => through::round_can(d, pick, o, prefix, *pins),
        Family::Header { prefix, rows, pins } => {
            headers::header(d, pick, o, prefix, [*rows, *pins])
        }
        Family::TestPoint { prefix } => through::test_point(d, pick, o, prefix),
        Family::Standoff { prefix } => standoff::standoff(d, pick, o, prefix),
        Family::Custom { prefix } => custom(d, pick, o, prefix),
    }
}

pub(crate) fn hundredths(v: f64) -> String {
    format!("{}", (v * 100.0).round() as i64)
}

fn land_shape(o: &Options) -> LandShape {
    o.shape.map_or_else(|| corners(o.settings.pads), shape_of)
}

/// The rectangle a corner setting asks for.
pub fn corners(c: Corners) -> LandShape {
    match c {
        Corners::Rounded => LandShape::RoundRect(0.25),
        Corners::Square => LandShape::Rect,
    }
}

/// The land shape for a spec shape.
pub fn shape_of(s: LandShapeSpec) -> LandShape {
    match s {
        LandShapeSpec::Rect => LandShape::Rect,
        LandShapeSpec::Roundrect => LandShape::RoundRect(0.25),
        LandShapeSpec::Oval => LandShape::Oval,
        LandShapeSpec::Circle => LandShape::Circle,
    }
}

/// Positions along a side, first to last in counter-clockwise order.
fn along_positions(n: usize, pitch: f64) -> impl Iterator<Item = f64> {
    let first = -(n as f64 - 1.0) / 2.0 * pitch;
    (0..n).map(move |k| first + k as f64 * pitch)
}

#[expect(
    clippy::too_many_arguments,
    reason = "one land is placed from eight independent values"
)]
fn row_land(
    number: String,
    side: Side,
    along: f64,
    center_dist: f64,
    len: f64,
    width: f64,
    shape: LandShape,
    paste_margin: f64,
) -> Land {
    let (o, a) = (side.out(), side.along());
    let center = [
        o[0] * center_dist + a[0] * along,
        o[1] * center_dist + a[1] * along,
    ];
    let size = if o[0] == 0.0 {
        [width, len]
    } else {
        [len, width]
    };
    Land {
        number,
        center,
        size,
        rotation: 0.0,
        shape,
        drill: None,
        slot: None,
        paste: None,
        paste_margin,
        mask: None,
        mask_margin: None,
        side: Some(side),
    }
}

/// Where the band of the cathode, or of the positive end of a capacitor, lies on a body `x` long
/// whose top is `draft` further in.
fn polarity_band(x: f64, draft: f64, from_edge: bool) -> [f64; 2] {
    let edge = draft - x / 2.0;
    [
        if from_edge { edge } else { edge + 0.07 * x },
        edge + 0.18 * x,
    ]
}

/// How far metal in a face of a body, or something else of another colour, stands out of it: in one
/// plane a viewer could not tell which of the two is in front, and they would flicker.
const SHOWN: f64 = 0.005;
/// The least gap between the terminals of a no-lead package, and to its exposed pad, in the model.
const LEAST_METAL_GAP: f64 = 0.1;
/// Highest that the underside of an exposed pad is above the board, so that solder reaches it: the
/// pad stands out of a body that is higher.
const HIGHEST_PAD: f64 = 0.095;

pub(crate) use surface::has_lid;
pub(crate) use through::OPENING;

/// Closes the openings of a socket for the pins that its pin map leaves out.
pub(crate) fn block_openings(raw: &mut Raw, map: &crate::spec::PinMap) {
    let kept: Vec<usize> = crate::pinmap::present(raw, map).map(|(i, _)| i).collect();
    // An opening for each pin, in the order of their numbers.
    let mut i = 0;
    for part in &mut raw.body.parts {
        if let crate::package::Shape::Socket { openings, .. } = &mut part.shape {
            openings.retain(|_| {
                i += 1;
                kept.contains(&(i - 1))
            });
        }
    }
}

/// Leaves the stubs of the leads of a package with a tab that its pin map cuts off.
pub(crate) fn cut_leads(raw: &mut Raw, map: &crate::spec::PinMap, d: &Dims, pick: Pick) {
    let kept: Vec<usize> = crate::pinmap::present(raw, map).map(|(i, _)| i).collect();
    let absent: Vec<&Slot> = (raw.slots.iter().enumerate())
        .filter(|(i, _)| !kept.contains(i))
        .map(|(_, slot)| slot)
        .collect();
    surface::cut_leads(&mut raw.body, &absent, [d.get("b5"), d.get("L4")], pick);
}

/// The default draft: sides that lean 9 degrees over the higher of the two halves of a body.
fn slant([x, y]: [f64; 2], [z0, parting, top]: [f64; 3]) -> f64 {
    let high = (top - parting).max(parting - z0).max(0.0);
    (0.16 * high).min(0.08 * x.min(y))
}

/// Where leads leave a molded body, as a share of its height.
const LEAD_EXIT: f64 = 0.4;
/// The same on four sides, where both halves of the body lean alike.
const LEAD_EXIT_QUAD: f64 = 0.5;
/// How far the sides of a quad flat pack lean in for each millimetre up or down: 12 degrees.
const QUAD_LEAN: f64 = 0.2126;

/// The parting line and the draft of a quad flat pack, unless the spec has its own.
fn quad_sides(body: &mut Body, o: &Options) {
    if let BodyKind::Molded { parting, draft } = &mut body.kind {
        if o.body.parting.is_none() && o.body.lead_exit.is_none() {
            *parting = body.z0 + LEAD_EXIT_QUAD * (body.z1 - body.z0);
        }
        if o.body.draft.is_none() {
            let high = (body.z1 - *parting).max(*parting - body.z0).max(0.0);
            *draft = (QUAD_LEAN * high).min(0.08 * body.x.min(body.y));
        }
    }
}

fn molded_body(d: &Dims, pick: Pick, o: &Options, x: f64, y: f64, z0: f64) -> Body {
    let top = match (d.get("A2"), d.get("A")) {
        (Some(a2), a) => {
            let v = z0 + a2.pick(pick);
            a.map_or(v, |a| v.max(a.min.unwrap_or(v)).min(a.maximum()))
        }
        (None, Some(a)) => a.pick(pick),
        (None, None) => z0 + 1.0,
    };
    // Not `clamp`, which panics on a body without height, refused later with a message.
    let parting = (o
        .body
        .parting
        .unwrap_or(z0 + (top - z0) * o.body.lead_exit.unwrap_or(LEAD_EXIT)))
    .min(top)
    .max(z0);
    let draft = (o.body.draft).unwrap_or_else(|| slant([x, y], [z0, parting, top]));
    // Metal that shows in the top, for a heat sink.
    let metal = d.get("D3").zip(d.get("E3")).map(|(along, across)| {
        let (hx, hy) = (across.pick(pick) / 2.0, along.pick(pick) / 2.0);
        let shape = forms::block(
            [-hx, -hy, top - (0.1 * (top - z0)).min(0.1)],
            [hx, hy, top + SHOWN],
        );
        forms::part(
            "heatsink",
            Some(crate::model::colors::TIN),
            Material::Metal,
            shape,
        )
    });
    Body {
        pin1_chamfer: o.body.pin1_chamfer.unwrap_or(0.0),
        parts: metal.into_iter().collect(),
        ..Body::new([x, y], z0, top, BodyKind::Molded { parting, draft })
    }
}

/// Puts the widest part of a body whose leads lie on the board at their top, unless the spec says
/// where it is.
fn split_at_leads(body: &mut Body, thick: f64, o: &Options) {
    if o.body.parting.is_some() || o.body.lead_exit.is_some() {
        return;
    }
    if let BodyKind::Molded { parting, draft } = &mut body.kind {
        *parting = (body.z0 + thick).min(body.z1);
        *draft =
            (o.body.draft).unwrap_or_else(|| slant([body.x, body.y], [body.z0, *parting, body.z1]));
    }
}

fn gull_wing(d: &Dims, pick: Pick, o: &Options, sides: &[(Side, usize)]) -> Result<Raw, Error> {
    let quad = sides.len() == 4;
    // One lead on each side is a diode, without a pitch.
    let diode = sides.iter().map(|s| s.1).sum::<usize>() == 2;
    let e = if diode {
        d.or("e", Dim::basic(1.27))
    } else {
        d.need("e")?
    };
    let pitch = e.nominal();
    let b = d.need("b")?;
    let l = d.need("L")?;
    let c = d.or("c", Dim::range(0.15, 0.25));
    let a1 = d.or("A1", Dim::range(0.0, 0.1));
    let span_x = d.need("E")?;
    let body_x = d.need("E1")?;
    let (span_y, body_y) = if quad {
        (d.need("D")?, d.need("D1")?)
    } else {
        (Dim::default(), d.need("D")?)
    };
    let ipc = Ipc::gull_wing(&span_x, &l, &body_x, pitch, o.ipc);
    let mut pair_x = o.lands(&ipc, &span_x, &l, &b, false);
    let mut pair_y = if quad {
        let ipc = Ipc::gull_wing(&span_y, &l, &body_y, pitch, o.ipc);
        o.lands(&ipc, &span_y, &l, &b, true)
    } else {
        pair_x
    };
    let shortened = clear_exposed_pad(d, o, quad, &mut pair_x, &mut pair_y)?;
    let mut body = molded_body(
        d,
        pick,
        o,
        body_x.pick(pick),
        body_y.pick(pick),
        if exposed_size(d, o)?.is_some() {
            a1.pick(pick).max(SHOWN)
        } else {
            a1.pick(pick)
        },
    );
    if quad {
        quad_sides(&mut body, o);
    }
    slug::ends(d, pick, &mut body)?;
    if let (true, BodyKind::Molded { draft, .. }) = (diode && o.polarized, body.kind) {
        body.band = Some(polarity_band(body.x, draft, false));
    }
    let exit_z = match body.kind {
        BodyKind::Molded { parting, .. } => parting,
        _ => body.z0,
    }
    .max(c.pick(pick) / 2.0 + 0.01);
    let shape = land_shape(o);
    let mut slots = Vec::new();
    let mut n = 0;
    for &(side, count) in sides {
        let horizontal = matches!(side, Side::Left | Side::Right);
        let (pair, span, bodyw) = if horizontal {
            (pair_x, span_x, body.x)
        } else {
            (pair_y, span_y, body.y)
        };
        for along in along_positions(count, pitch) {
            n += 1;
            let id = n.to_string();
            let land = row_land(
                id.clone(),
                side,
                along,
                pair.pitch() / 2.0,
                pair.length(),
                pair.x,
                shape.clone(),
                o.paste_margin,
            );
            let lead = Lead::GullWing {
                side,
                along,
                width: b.pick(pick),
                tip: span.pick(pick) / 2.0,
                foot: l.pick(pick),
                thickness: c.pick(pick),
                exit_z,
                edge: bodyw / 2.0,
                shoulder: None,
            };
            slots.push(Slot {
                id,
                land,
                lead: Some(lead),
            });
        }
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let stem = if quad {
        format!(
            "QFP{}P{}X{}X{}",
            hundredths(pitch),
            hundredths(span_x.nominal()),
            hundredths(span_y.nominal()),
            hundredths(height)
        )
    } else if diode {
        format!(
            "SOD{}{}X{}{{s}}",
            hundredths(span_x.nominal()),
            hundredths(body_y.nominal()),
            hundredths(height)
        )
    } else {
        // Small-outline transistors: narrow bodies, and the SOT-223 with few, widely spaced leads.
        let few = sides.iter().map(|s| s.1).sum::<usize>() <= 6;
        let prefix = if body_x.nominal() < 2.0 || (few && pitch > 1.5) {
            "SOT"
        } else if pitch >= 1.27 {
            "SOIC"
        } else {
            "SOP"
        };
        format!(
            "{prefix}{}P{}X{}",
            hundredths(pitch),
            hundredths(span_x.nominal()),
            hundredths(height)
        )
    };
    let exposed = exposed_pad(d, pick, o, &body, n, false)?;
    if let Some((_, metal)) = &exposed {
        body.reach = slug::reach(metal, &body);
    }
    Ok(Raw {
        slots,
        body,
        exposed,
        courtyard: pair_x.courtyard,
        ipc_stem: stem,
        reads_down: !quad && !diode,
        pitch: (!diode).then_some(pitch),
        lead_width: Some(b.nominal()),
        shortened,
        holes: Vec::new(),
        notes: Vec::new(),
    })
}

fn no_lead(d: &Dims, pick: Pick, o: &Options, sides: &[(Side, usize)]) -> Result<Raw, Error> {
    let quad = sides.len() == 4;
    let e = d.need("e")?;
    let pitch = e.nominal();
    let b = d.need("b")?;
    let l = d.need("L")?;
    let a3 = d.or("A3", Dim::basic(0.2));
    let a1 = d.or("A1", Dim::new(0.0, 0.02, 0.05));
    let ex = d.need("E")?;
    let dy = d.need("D")?;
    let wall = a3.nominal();
    // Terminals pulled back from the edge of the body have no side wall.
    let back = d.get("L1").filter(|p| p.maximum() > 0.0);
    let ipc = Ipc::new(
        if back.is_some() {
            LeadFamily::Underbody
        } else {
            LeadFamily::NoLead { wall }
        },
        o.ipc,
    );
    // `L` runs from the edge of the body, so that it contains the pullback.
    let l = back.map_or(l, |p| {
        let less = |v: f64| (v - p.nominal()).max(0.0);
        Dim::new(less(l.minimum()), less(l.nominal()), less(l.maximum()))
    });
    if l.minimum() <= 0.0 {
        return Err(Error::Invalid(
            "the pullback (L1) leaves nothing of the terminals (L, from the edge of the body)"
                .into(),
        ));
    }
    let span = |v: Dim| match back {
        Some(p) => Dim::new(
            v.minimum() - 2.0 * p.nominal(),
            v.nominal() - 2.0 * p.nominal(),
            v.maximum() - 2.0 * p.nominal(),
        ),
        None => v,
    };
    let inset = back.map_or(0.0, |p| p.pick(pick) + 0.005);
    let mut pair_x = o.lands(&ipc, &span(ex), &l, &b, false);
    let mut pair_y = o.lands(&ipc, &span(dy), &l, &b, true);
    let shortened = clear_exposed_pad(d, o, quad, &mut pair_x, &mut pair_y)?;
    let mut notes = Vec::new();
    let least = o.settings.least_gap();
    if let (true, None, [(_, left), (_, top), ..]) = (quad, &o.drawn, sides) {
        let reach = |n: usize| (n as f64 - 1.0) / 2.0 * pitch;
        if clear_corners([reach(*top), reach(*left)], least, &mut pair_x, &mut pair_y) {
            notes.push(shorter(format!(
                "the lands at the corners meet at less than {least} mm: all are shortened under the \
                 package to keep it"
            )));
        }
    }
    let small = [(&mut pair_x, true), (&mut pair_y, quad)];
    for (pair, _) in small.into_iter().filter(|(_, used)| *used) {
        if o.drawn.is_none() && pair.g < least - 1e-9 {
            pair.g = least;
            notes.push(shorter(format!(
                "the lands across the package are shortened under it, to keep {least} mm between them"
            )));
        }
    }
    let mut body = molded_body(
        d,
        pick,
        o,
        ex.pick(pick),
        dy.pick(pick),
        a1.pick(pick).max(0.005),
    );
    // Sawn QFN bodies have straight sides.
    body.kind = BodyKind::Molded {
        parting: body.z0,
        draft: 0.0,
    };
    let thickness = a3.pick(pick).min(body.z1 * 0.9);
    if let Some(cap) = d.get("E1").zip(d.get("D1")) {
        let size = [cap.0.pick(pick), cap.1.pick(pick)];
        body.kind = mold_cap(&body, size, thickness - SHOWN, o)?;
        let ([x, y], inset) = ([body.x, body.y], 2.0 * body.inset());
        let flat = [x - inset, y - inset];
        body.panels = Some(vec![Panel::flat(Face::Top, [0.0, 0.0, body.z1], flat)]);
    }
    // `inset` has a hair for the edge to be seen, which is not the terminal's.
    let hair = if back.is_some() { 0.005 } else { 0.0 };
    let length = (l.pick(pick) - hair).min(room_for_terminals(
        d,
        pick,
        o,
        sides,
        &body,
        [inset, pitch, b.pick(pick)],
    )?);
    let shape = land_shape(o);
    let mut slots = Vec::new();
    let mut n = 0;
    for &(side, count) in sides {
        let horizontal = matches!(side, Side::Left | Side::Right);
        let (pair, edge) = if horizontal {
            (pair_x, body.x / 2.0 - inset)
        } else {
            (pair_y, body.y / 2.0 - inset)
        };
        for along in along_positions(count, pitch) {
            n += 1;
            let id = n.to_string();
            let land = row_land(
                id.clone(),
                side,
                along,
                pair.pitch() / 2.0,
                pair.length(),
                pair.x,
                shape.clone(),
                o.paste_margin,
            );
            let lead = Lead::NoLead {
                side,
                along,
                width: b.pick(pick),
                length,
                thickness,
                edge,
            };
            slots.push(Slot {
                id,
                land,
                lead: Some(lead),
            });
        }
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let prefix = match (quad, back.is_some()) {
        (true, false) => "QFN",
        (true, true) => "PQFN",
        (false, false) => "SON",
        (false, true) => "PSON",
    };
    let stem = format!(
        "{prefix}{}P{}X{}X{}",
        hundredths(pitch),
        hundredths(ex.nominal()),
        hundredths(dy.nominal()),
        hundredths(height)
    );
    let exposed = exposed_pad(d, pick, o, &body, n, true)?;
    let reads_down = !quad && dy.nominal() > ex.nominal();
    Ok(Raw {
        slots,
        body,
        exposed,
        courtyard: pair_x.courtyard,
        ipc_stem: stem,
        reads_down,
        pitch: Some(pitch),
        lead_width: Some(b.nominal()),
        shortened,
        holes: Vec::new(),
        notes,
    })
}

/// The body of a no-lead package whose mold `cap` stands on a larger frame, `high` high.
fn mold_cap(body: &Body, cap: [f64; 2], high: f64, o: &Options) -> Result<BodyKind, Error> {
    let ledge = [(body.x - cap[0]) / 2.0, (body.y - cap[1]) / 2.0];
    let frame = high.max(body.z0 + 0.01);
    if ledge.iter().any(|v| *v < 0.0) || cap.iter().any(|v| *v <= 0.0) || frame >= body.z1 {
        return Err(Error::Invalid(format!(
            "the mold cap (E1 {:.2} by D1 {:.2} mm) does not fit on the frame (E {:.2} by D {:.2} mm, \
             A3 {high:.2} mm)",
            cap[0], cap[1], body.x, body.y
        )));
    }
    let draft = (o.body.draft).unwrap_or_else(|| slant(cap, [frame, frame, body.z1]));
    if 2.0 * draft >= cap[0].min(cap[1]) {
        return Err(Error::Invalid(format!(
            "body.draft of {draft} mm leaves no top face"
        )));
    }
    Ok(BodyKind::Capped {
        frame,
        ledge,
        draft,
    })
}

/// The longest that terminals can be so that at every pick those next to a corner, and the exposed
/// pad, stay [`LEAST_METAL_GAP`] away: a standard does not mean its largest rows to meet.
fn room_for_terminals(
    d: &Dims,
    pick: Pick,
    o: &Options,
    sides: &[(Side, usize)],
    body: &Body,
    [inset, pitch, width]: [f64; 3],
) -> Result<f64, Error> {
    let half = [body.x / 2.0 - inset, body.y / 2.0 - inset];
    let mut most = f64::INFINITY;
    if let Some((_, e2, d2)) = exposed_size(d, o)? {
        let at = o.exposed.at.unwrap_or([0.0; 2]);
        for (k, pad) in [e2, d2].into_iter().enumerate().take(sides.len() / 2) {
            let gap = half[k] - pad.pick(pick) / 2.0 - at[k].abs() - LEAST_METAL_GAP;
            // Metal that reaches the terminals on purpose is one piece with them.
            if gap > 0.0 {
                most = most.min(gap);
            }
        }
    }
    if let [(_, left), (_, bottom), ..] = sides
        && sides.len() == 4
    {
        let end = |n: usize| (n as f64 - 1.0) / 2.0 * pitch + width / 2.0;
        // From the inner ends to the sides of the last terminals around the corner.
        let [x, y] = [half[0] - end(*bottom), half[1] - end(*left)];
        let diagonal = LEAST_METAL_GAP / std::f64::consts::SQRT_2;
        let apart = (x.max(y) - LEAST_METAL_GAP).max(x.min(y) - diagonal);
        if apart > 0.0 {
            most = most.min(apart);
        }
    }
    Ok(most)
}

/// Pulls the inner ends of the lands of a four-sided package back until those next to a corner
/// are `least` apart. `reach` is how far the last leads are from the middle along
/// X, at the top and bottom, and along Y, on the left and right. Says whether that moved any.
fn clear_corners(reach: [f64; 2], least: f64, x: &mut LandPair, y: &mut LandPair) -> bool {
    let step = 0.01;
    let mut moved = false;
    loop {
        let dx = (x.g / 2.0 - reach[0] - y.x / 2.0).max(0.0);
        let dy = (y.g / 2.0 - reach[1] - x.x / 2.0).max(0.0);
        let short = x.length().min(y.length()) < 0.15;
        if dx.hypot(dy) >= least - 1e-9 || short {
            return moved;
        }
        x.g += step;
        y.g += step;
        moved = true;
    }
}

/// The exposed pad: its land's size, and the rows `E2` and `D2` of its metal. `None` when the
/// table has neither row and the spec says nothing about the pad.
fn exposed_size(d: &Dims, o: &Options) -> Result<Option<([f64; 2], Dim, Dim)>, Error> {
    let asked = *o.exposed != crate::spec::ExposedPad::default();
    if o.exposed.omit || !asked && d.get("D2").is_none() && d.get("E2").is_none() {
        return Ok(None);
    }
    let (d2, e2) = (d.need("D2")?, d.need("E2")?);
    let size = o.exposed.size.unwrap_or([e2.nominal(), d2.nominal()]);
    Ok(Some((size, e2, d2)))
}

/// Pulls the inner ends of calculated lead lands back from the exposed pad's land, on the left
/// and right and, of a `quad` package, at the top and bottom. Says whether that moved any.
fn clear_exposed_pad(
    d: &Dims,
    o: &Options,
    quad: bool,
    x: &mut LandPair,
    y: &mut LandPair,
) -> Result<bool, Error> {
    let (None, Some((size, ..))) = (o.drawn, exposed_size(d, o)?) else {
        return Ok(false);
    };
    let at = o.exposed.at.unwrap_or([0.0, 0.0]);
    let mut moved = false;
    for (k, pair) in [x, y]
        .into_iter()
        .take(if quad { 2 } else { 1 })
        .enumerate()
    {
        let inner = pair.g;
        pair.keep_heels_from(size[k] / 2.0 + at[k].abs(), o.settings.exposed_clearance());
        moved |= pair.g > inner;
    }
    Ok(moved)
}

fn exposed_pad(
    d: &Dims,
    pick: Pick,
    o: &Options,
    body: &Body,
    pins: usize,
    no_lead: bool,
) -> Result<Option<(Land, Lead)>, Error> {
    let opt = o.exposed;
    let Some((size, e2, d2)) = exposed_size(d, o)? else {
        return Ok(None);
    };
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return Err(Error::Invalid("exposed pad size must be positive".into()));
    }
    let chamfer = opt.chamfer.unwrap_or(0.0);
    let number = crate::pinmap::given(opt.number.as_deref())
        .map_or_else(|| (pins + 1).to_string(), str::to_owned);
    // IPC-7352 §5.3: the artwork starts with paste on the whole land, and the assembler divides
    // and reduces it. Windows are for a spec that asks for them.
    let windows = opt.paste_grid.is_some()
        || opt.paste_size.is_some()
        || opt.paste_pitch.is_some()
        || opt.paste_coverage.is_some_and(|c| c < 1.0);
    let coverage = opt.paste_coverage.unwrap_or(0.5).clamp(0.05, 1.0);
    let k = coverage.sqrt();
    let window = |pitch: [f64; 2]| opt.paste_size.unwrap_or(pitch.map(|p| p * k));
    let grid = match (opt.paste_grid, opt.paste_pitch) {
        (Some(grid), _) => grid,
        // As many windows as the land has room for.
        (None, Some(pitch)) => grid_in(size, window(pitch), pitch).ok_or_else(|| {
            Error::Invalid(format!(
                "pins.exposed.paste_pitch of {} x {} mm gives more than {MAX_PER_PAD} windows",
                pitch[0], pitch[1]
            ))
        })?,
        (None, None) => size.map(|w| ((w / 1.25).round() as usize).clamp(1, 32)),
    };
    let [cw, ch] = opt
        .paste_pitch
        .unwrap_or([size[0] / grid[0] as f64, size[1] / grid[1] as f64]);
    let [ww, wh] = window([cw, ch]);
    if windows {
        crate::validate::windows(size, grid, [cw, ch], [ww, wh])?;
    }
    let mut paste = Vec::new();
    for j in 0..grid[1] {
        for i in 0..grid[0] {
            let cx = cw * (i as f64 - (grid[0] as f64 - 1.0) / 2.0);
            let cy = ch * (j as f64 - (grid[1] as f64 - 1.0) / 2.0);
            paste.push(Aperture {
                center: [cx, cy],
                size: [ww, wh],
                shape: match (o.settings.paste, opt.radius) {
                    (Corners::Rounded, Some(r)) => LandShape::RoundRect((r / ww.min(wh)).min(0.5)),
                    (c, _) => corners(c).usual([ww, wh]),
                },
            });
        }
    }
    let center = opt.at.or(o.body.at).unwrap_or([0.0, 0.0]);
    let short = size[0].min(size[1]);
    let radius = match o.settings.exposed_pads {
        Corners::Rounded => opt.radius.unwrap_or((0.25 * short).min(0.25)),
        Corners::Square => 0.0,
    };
    let shape = if o.settings.exposed_pin1_corner {
        LandShape::Chamfered {
            chamfer: if chamfer > 0.0 {
                chamfer
            } else {
                (0.2 * short).min(0.5)
            },
            corners: [true, false, false, false],
            radius,
        }
    } else if radius > 0.0 {
        LandShape::RoundRect((radius / short).min(0.5))
    } else {
        LandShape::Rect
    };
    let land = Land {
        number,
        center,
        size,
        rotation: 0.0,
        shape,
        drill: None,
        slot: None,
        paste: windows.then_some(paste),
        paste_margin: 0.0,
        mask: None,
        mask_margin: None,
        side: None,
    };
    let (px, py) = (e2.pick(pick) / 2.0, d2.pick(pick) / 2.0);
    // Under a leaded body the metal is flush with the plastic, and stands out just enough to show.
    let (z0, z1) = if no_lead {
        (
            0.0,
            d.or("A3", Dim::basic(0.2)).pick(pick).min(body.z1 * 0.9),
        )
    } else {
        (
            (body.z0 - SHOWN).clamp(0.0, HIGHEST_PAD),
            body.z0 + (0.1 * (body.z1 - body.z0)).min(0.1),
        )
    };
    let tongues = if no_lead {
        None
    } else {
        slug::Tongues::of(d, pick, body)?
    };
    // One that stands out of the ends of a leaded body shows its thickness there.
    let z1 = if !no_lead && tongues.is_none() && py + center[1].abs() > body.y / 2.0 {
        slug::top(d, pick, body).max(z1)
    } else {
        z1
    };
    let lead = if let Some(t) = tongues {
        Lead::Prism {
            ring: t.ring([px, py], center, chamfer),
            z0,
            z1: t.top(body, z1),
        }
    } else if chamfer > 0.0 {
        Lead::Prism {
            ring: [
                [-px, -py],
                [px, -py],
                [px, py],
                [-px + chamfer, py],
                [-px, py - chamfer],
            ]
            .map(|p| [p[0] + center[0], p[1] + center[1]])
            .to_vec(),
            z0,
            z1,
        }
    } else {
        Lead::Box {
            min: [center[0] - px, center[1] - py, z0],
            max: [center[0] + px, center[1] + py, z1],
        }
    };
    Ok(Some((land, lead)))
}

/// Whether the body of a grid of contacts is ceramic: when asked, and that of columns and pillars.
pub(crate) fn is_ceramic_grid(family: &Family, form: Option<Form>) -> bool {
    let columns = |prefix: &str| !["PGA", "LGA", "BGA"].iter().any(|p| prefix.starts_with(p));
    match family {
        Family::Bga { .. } => form == Some(Form::Ceramic),
        Family::GridArray { prefix, .. } => {
            form == Some(Form::Ceramic) || columns(prefix) && !form.is_some_and(Form::is_cover)
        }
        _ => false,
    }
}

/// Whether a ball has kept its shape: it holds the body as high as it is wide.
fn keeps_shape(ball: &Dim, stand: &Dim) -> bool {
    stand.nominal() >= 0.95 * ball.nominal()
}

/// BGA row letters: A … Y without I, O, Q, S, X, Z, then AA, AB, …
pub fn bga_row_name(mut r: usize) -> String {
    const L: &[u8] = b"ABCDEFGHJKLMNPRTUVWY";
    let mut s = Vec::new();
    loop {
        s.push(L[r % L.len()]);
        if r < L.len() {
            break;
        }
        r = r / L.len() - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// Index of a BGA row name; `None` for a name that is not one, or too long to count.
pub fn bga_row_index(name: &str) -> Option<usize> {
    const L: &[u8] = b"ABCDEFGHJKLMNPRTUVWY";
    let mut v = 0usize;
    for (i, c) in name.bytes().enumerate() {
        let k = L.iter().position(|&x| x == c.to_ascii_uppercase())?;
        v = if i == 0 {
            k
        } else {
            (v.checked_add(1)?.checked_mul(L.len())?).checked_add(k)?
        };
    }
    (!name.is_empty()).then_some(v)
}

fn bga(d: &Dims, pick: Pick, o: &Options, rows: usize, cols: usize) -> Result<Raw, Error> {
    if rows == 0 || cols == 0 {
        return Err(Error::Invalid("a BGA needs rows and columns".into()));
    }
    let e = d.get("e");
    let ex = d
        .get("eE")
        .or(e)
        .ok_or_else(|| Error::MissingDimension("e".into()))?;
    let ey = d
        .get("eD")
        .or(e)
        .ok_or_else(|| Error::MissingDimension("e".into()))?;
    let ball = d.need("b")?;
    let a = d.need("A")?;
    let a1 = d.need("A1")?;
    let bx = d.need("E")?;
    let by = d.need("D")?;
    let ipc = Ipc::new(LeadFamily::NoLead { wall: 0.0 }, o.ipc);
    let own = IpcOverrides {
        non_collapsible_balls: o.ipc.non_collapsible_balls || keeps_shape(&ball, &a1),
        ..*o.ipc
    };
    let land_d = ipc.ball_land(&ball, &own);
    let courtyard = o.ipc.courtyard.unwrap_or(match ipc.density {
        crate::ipc::Density::A => 2.0,
        crate::ipc::Density::B => 1.0,
        crate::ipc::Density::C => 0.5,
    });
    let (px, py) = (ex.nominal(), ey.nominal());
    let mut slots = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let x = (c as f64 - (cols as f64 - 1.0) / 2.0) * px;
            let y = ((rows as f64 - 1.0) / 2.0 - r as f64) * py;
            let id = format!("{}{}", bga_row_name(r), c + 1);
            slots.push(Slot {
                id: id.clone(),
                land: Land {
                    number: id,
                    center: [x, y],
                    size: [land_d, land_d],
                    rotation: 0.0,
                    shape: LandShape::Circle,
                    drill: None,
                    slot: None,
                    paste: None,
                    paste_margin: 0.0,
                    mask: None,
                    mask_margin: None,
                    side: None,
                },
                lead: Some(Lead::Ball {
                    at: [x, y],
                    diameter: ball.pick(pick),
                    height: a1.pick(pick),
                }),
            });
        }
    }
    let z0 = a1.pick(pick);
    let z1 = a.pick(pick).max(z0 + 0.2);
    let substrate = (0.35 * (z1 - z0)).min(0.36);
    // Large packages are molded one by one, smaller ones are sawn from a molded panel.
    let [x, y] = [bx.pick(pick), by.pick(pick)];
    let small = x.min(y);
    let ledge = if small < 18.5 { 0.0 } else { 0.05 * small };
    let kind = if o.form == Some(Form::Ceramic) {
        grid::ceramic_kind([x, y], z1 - z0)
    } else {
        BodyKind::Bga { substrate, ledge }
    };
    let covered = cover::body(d, pick, o, [x, y], [z0, z1])?;
    let body = Body {
        pin1_chamfer: o.body.pin1_chamfer.unwrap_or(0.0),
        ..covered.unwrap_or_else(|| Body::new([x, y], z0, z1, kind))
    };
    let stem = format!(
        "BGA{{n}}C{}P{}X{}_{}X{}X{}",
        if (px - py).abs() < 0.005 {
            hundredths(px)
        } else {
            format!("{}X{}", hundredths(px), hundredths(py))
        },
        cols,
        rows,
        hundredths(bx.nominal()),
        hundredths(by.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        slots,
        body,
        exposed: None,
        courtyard,
        ipc_stem: stem,
        reads_down: false,
        pitch: Some(px),
        lead_width: None,
        shortened: false,
        holes: Vec::new(),
        notes: Vec::new(),
    })
}

fn chip(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let l = d.need("L")?;
    let w = d.need("W")?;
    let t = d.need("T")?;
    let band = d.need("t")?;
    // Terminals that are narrower than the chip where they lie on it.
    let narrow = d.get("b");
    let across = narrow.unwrap_or(w);
    let ipc = Ipc::chip(&across, &t, o.ipc);
    let mut pair = o.lands(&ipc, &l, &band, &across, false);
    let mut notes = Vec::new();
    let least = o.settings.least_gap();
    if o.drawn.is_none() && pair.g < least {
        pair.g = least;
        notes.push(shorter(format!(
            "the lands are shorter than their fillets ask for, to keep {least} mm between them"
        )));
    }
    let shape = land_shape(o);
    let (lp, wp, tp, bp) = (l.pick(pick), w.pick(pick), t.pick(pick), band.pick(pick));
    let lamp = prefix.starts_with("LED");
    // The ceramic between them always shows.
    let bp = if lamp { bp } else { bp.min(0.45 * lp) };
    // The barrel-finished edges of a chip, seen as slightly rounded.
    let radius = if lamp {
        0.0
    } else {
        (0.12 * wp.min(tp)).min(0.1).min(bp / 2.0)
    };
    let mut slots = Vec::new();
    for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        let id = (i + 1).to_string();
        let s = side.out()[0];
        let (x0, x1) = if s < 0.0 {
            (-lp / 2.0, -lp / 2.0 + bp)
        } else {
            (lp / 2.0 - bp, lp / 2.0)
        };
        slots.push(Slot {
            id: id.clone(),
            land: row_land(
                id,
                side,
                0.0,
                pair.pitch() / 2.0,
                pair.length(),
                pair.x,
                shape.clone(),
                o.paste_margin,
            ),
            lead: Some(match narrow {
                Some(b) => {
                    castellated::plated_end(side, [lp / 2.0, bp], [b.pick(pick).min(wp), wp], tp)
                }
                None => Lead::EndCap {
                    side,
                    radius,
                    min: [x0, -wp / 2.0, 0.0],
                    max: [x1, wp / 2.0, if lamp { lamps::chip_base(tp) } else { tp }],
                },
            }),
        });
    }
    let body = if lamp {
        lamps::chip([lp, wp, tp], bp, o)
    } else if narrow.is_some() {
        castellated::plated([lp, wp, tp], bp, o.polarized)
    } else {
        // The plating has no thickness: body and terminals are one bar, cut in three.
        let mut body = Body::new(
            [lp - 2.0 * bp, wp],
            0.0,
            tp,
            BodyKind::Chip { radius, cap: bp },
        );
        if o.polarized {
            body.band = Some(polarity_band(body.x, radius, false));
        }
        body
    };
    let stem = format!(
        "{prefix}{:02}{:02}X{}",
        (l.nominal() * 10.0).round() as i64,
        (w.nominal() * 10.0).round() as i64,
        hundredths(t.maximum())
    );
    Ok(Raw {
        slots,
        body,
        exposed: None,
        courtyard: pair.courtyard,
        ipc_stem: stem,
        reads_down: false,
        pitch: None,
        lead_width: None,
        shortened: false,
        holes: Vec::new(),
        notes,
    })
}

fn molded_flat(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let span = d.need("L")?;
    let foot = d.need("Lp")?;
    let b = d.need("b")?;
    let c = d.or("c", Dim::range(0.1, 0.2));
    let bx = d.need("D")?;
    let by = d.need("E")?;
    // IPC names flat-lead diodes `SODFL`; the molded-body prefixes (`CAPM`, `DIOM`, `INDM`)
    // have their leads folded under.
    let fam = if prefix.starts_with("SO") {
        LeadFamily::Flat
    } else {
        let height = d.get("A").map_or(0.0, |a| a.nominal());
        LeadFamily::InwardL { height }
    };
    let ipc = Ipc::new(fam, o.ipc);
    let mut pair = o.lands(&ipc, &span, &foot, &b, false);
    let mut notes = Vec::new();
    let least = o.settings.wide_gap();
    if o.drawn.is_none() && pair.g < least {
        pair.g = least;
        notes.push(shorter(format!(
            "the lands are shorter than their fillets ask for, to keep {least} mm between them"
        )));
    }
    let shape = land_shape(o);
    let low = d.or("A1", Dim::basic(0.05)).pick(pick);
    let thick = c.pick(pick);
    let folded = fam != LeadFamily::Flat;
    // Leads folded under the body lie in recesses of it.
    let z0 = if folded {
        low.max(thick + 0.02)
    } else {
        low.max(SHOWN)
    };
    let mut body = molded_body(d, pick, o, bx.pick(pick), by.pick(pick), z0);
    let tip = span.pick(pick) / 2.0;
    // They leave it at its middle, where it is widest.
    let middle = f64::midpoint(low, body.z1);
    let lamp = prefix.starts_with("LED");
    if lamp {
        body = lamps::housing(d, pick, o, [body.x, body.y], [low.max(SHOWN), body.z1], 2);
    }
    let powder = prefix.starts_with("IND");
    if powder {
        body = inductors::molded([body.x, body.y], [z0, body.z1]);
    }
    let mut exit = middle;
    if folded && !lamp && !powder {
        let parting = o.body.parting.unwrap_or(middle).min(body.z1).max(z0);
        let draft = o.body.draft.unwrap_or(0.07 * (body.z1 - low));
        body.kind = BodyKind::Molded { parting, draft };
        exit = parting;
        let between = tip - foot.pick(pick);
        let half = d.get("D2").map_or(between - 0.2, |v| {
            (v.pick(pick) / 2.0).min(between).min(body.x / 2.0 - draft)
        });
        let deep = body.y / 2.0 - draft;
        if half > 0.1 && z0 - low > 0.01 {
            body.parts.push(forms::part(
                "base",
                None,
                Material::Body,
                forms::block([-half, -deep, low], [half, deep, z0]),
            ));
        }
    }
    if !folded && !lamp && !powder {
        split_at_leads(&mut body, thick, o);
    }
    if let (true, BodyKind::Molded { draft, .. }) = (o.polarized, body.kind) {
        body.band = Some(polarity_band(body.x, draft, prefix.starts_with("CAP")));
    }
    // A flat lead 1 can stand out less than the other, be of another width, and reach further
    // under the body, as a plate that is wider from a distance to its tip on.
    let of_first = |symbol: &str| d.get(symbol).filter(|_| !folded);
    if let Some(out) = of_first("L3") {
        body.at[0] = out.pick(pick) - tip + body.x / 2.0;
    }
    let long = of_first("L1").unwrap_or(foot);
    let neck = of_first("b1").unwrap_or(b);
    let plate = of_first("E2").map(|wide| (wide, of_first("L2").unwrap_or(Dim::basic(0.0))));
    if !folded && long.pick(pick) + foot.pick(pick) >= span.pick(pick) {
        return Err(Error::Invalid(
            "the first lead (L1) reaches the other one".into(),
        ));
    }
    let mut more = long.nominal() - foot.nominal();
    if o.drawn.is_none() {
        more = more.min(pair.g - least);
    }
    let wider = plate.map_or(neck, |(wide, _)| wide).nominal() - b.nominal();
    let mut slots = Vec::new();
    for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        let id = (i + 1).to_string();
        let edge = body.x / 2.0 + side.out()[0] * body.at[0];
        let (own, width, more, wider) = if i == 0 {
            (long.pick(pick), neck.pick(pick), more, wider)
        } else {
            (foot.pick(pick), b.pick(pick), 0.0, 0.0)
        };
        let place = |width| forms::Place {
            side,
            along: 0.0,
            width,
        };
        let lead = if folded {
            place(width).inward(edge, tip, own, exit, thick)
        } else if let Some((wide, from)) = plate.filter(|_| i == 0) {
            let wide = wide.pick(pick).min(body.y);
            let shoulder = tip - from.pick(pick).min(own);
            let ends = [tip - own, shoulder, tip];
            let shape = forms::stepped(place(width), ends, [wide / 2.0, width / 2.0], thick);
            place(wide).lead(tip - own, tip, vec![shape])
        } else {
            Lead::Flat {
                side,
                along: 0.0,
                width,
                tip,
                foot: own,
                thickness: thick,
                edge,
                body_bottom: body.z0,
            }
        };
        slots.push(Slot {
            land: row_land(
                id.clone(),
                side,
                0.0,
                (pair.pitch() - more) / 2.0,
                pair.length() + more,
                pair.x + wider,
                shape.clone(),
                o.paste_margin,
            ),
            lead: Some(lead),
            id,
        });
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let stem = format!(
        "{prefix}{}{}X{}",
        hundredths(span.nominal()),
        hundredths(by.nominal()),
        hundredths(height)
    );
    Ok(Raw {
        slots,
        body,
        exposed: None,
        courtyard: pair.courtyard,
        ipc_stem: stem,
        reads_down: false,
        pitch: None,
        lead_width: None,
        shortened: false,
        holes: Vec::new(),
        notes,
    })
}

/// What the prefix of a custom package without leads contains.
const NO_LEADS: [&str; 4] = ["QFN", "SON", "DFN", "LGA"];

fn custom(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let bx = d.need("E")?;
    let by = d.need("D")?;
    let z0 = d.or("A1", Dim::basic(0.0)).pick(pick).max(SHOWN);
    let mut body = molded_body(d, pick, o, bx.pick(pick), by.pick(pick), z0);
    if let Some(at) = o.body.at {
        body.at = at;
        for part in &mut body.parts {
            part.shape.shift(at);
        }
    }
    // The body of a package without leads has upright sides.
    let upright = NO_LEADS.iter().any(|p| prefix.contains(p));
    if let (true, None, BodyKind::Molded { draft, .. }) = (upright, o.body.draft, &mut body.kind) {
        *draft = 0.0;
    }
    let ipc = Ipc::new(LeadFamily::GullWing, o.ipc);
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let stem = format!(
        "{}{}X{}X{}",
        if prefix.is_empty() { "PKG" } else { prefix },
        hundredths(bx.nominal()),
        hundredths(by.nominal()),
        hundredths(height)
    );
    let exposed = exposed_pad(d, pick, o, &body, 0, true)?;
    Ok(Raw {
        slots: Vec::new(),
        body,
        exposed,
        courtyard: ipc.goals.courtyard,
        ipc_stem: stem,
        reads_down: false,
        pitch: None,
        lead_width: None,
        shortened: false,
        holes: Vec::new(),
        notes: Vec::new(),
    })
}
