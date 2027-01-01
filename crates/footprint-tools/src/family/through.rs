//! Through-hole families.

use ecad_model::Diagnostic;

use super::forms::{PARTS, bar, bent, block, body, part, rod, tipped};
use super::lamps;
use super::rounds::{self, Axis, Foot};
use super::{
    Dims, Options, Raw, Slot, along_positions, corners, even_pins, hundredths, land_shape,
};
use crate::Error;
use crate::codes;
use crate::dim::{Dim, Pick};
use crate::ipc::{self, Density};
use crate::model::colors;
use crate::package::{
    Body, HoleSlot, Land, LandShape, Lead, Outline, Part, PlateAxis, Seat, Section, Shape,
};
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Material, Rgba, Tip};
use crate::spec::{Face, Finish, Form, MountingHole, Solder};

/// Copper around a hole that still makes a joint where the pitch leaves no more.
const LEAST_RING: f64 = 0.15;
/// Diodes thinner than this are in glass unless the spec says otherwise (DO-34, DO-35, SOD-80).
pub(super) const GLASS_BELOW: f64 = 2.1;
/// Grid of the holes for leads that are bent to them.
const BEND_GRID: f64 = 2.54;

/// The cross section of a lead where it goes through the board.
#[derive(Clone, Copy)]
pub(super) enum Pin {
    Round(Dim),
    Square(Dim),
    Flat(Dim, Dim),
}

impl Pin {
    /// Round, or flat when the drawing gives a thickness.
    fn of(b: Dim, c: Option<Dim>) -> Self {
        c.map_or(Pin::Round(b), |c| Pin::Flat(b, c))
    }

    /// How much wider than thick it is, when it is flat.
    fn flatness(self) -> f64 {
        match self {
            Pin::Round(_) | Pin::Square(_) => 0.0,
            Pin::Flat(b, c) => (b.maximum() - c.maximum()).max(0.0),
        }
    }

    /// The largest measure across it.
    fn across(self) -> f64 {
        match self {
            Pin::Round(b) => b.maximum(),
            Pin::Square(b) => b.maximum() * std::f64::consts::SQRT_2,
            Pin::Flat(b, c) => b.maximum().hypot(c.maximum()),
        }
    }

    pub(super) fn section(self, pick: Pick) -> Section {
        match self {
            Pin::Round(b) => Section::Round(b.pick(pick)),
            Pin::Square(b) => Section::Flat {
                width: b.pick(pick),
                thickness: b.pick(pick),
            },
            Pin::Flat(b, c) => Section::Flat {
                width: b.pick(pick),
                thickness: c.pick(pick),
            },
        }
    }

    /// Its lead at `at`, whose wide side lies along X, or along Y when `turned`.
    pub(super) fn lead(self, at: [f64; 2], pick: Pick, turned: bool, shapes: Vec<Shape>) -> Lead {
        let (w, t, round) = match self.section(pick) {
            Section::Round(d) => (d, d, true),
            Section::Flat { width, thickness } => (width, thickness, false),
        };
        Lead::Formed {
            side: None,
            seat: Seat {
                center: at,
                size: if turned { [t, w] } else { [w, t] },
                round,
            },
            shapes,
        }
    }
}

/// A plated hole with its pad.
#[derive(Clone, Copy)]
pub(super) struct Plated {
    drill: f64,
    slot: Option<HoleSlot>,
    size: [f64; 2],
}

/// The hole and pad for a lead whose neighbours are `pitch` away along X and along Y; infinite
/// for none. Where the pitch leaves no ring around the usual hole, that for a fixed amount of
/// solder is used.
pub(super) fn plated(
    o: &Options,
    pin: Pin,
    pitch: [f64; 2],
    notes: &mut Vec<Diagnostic>,
) -> Plated {
    plated_within(o, (pin, 0), pitch, f64::INFINITY, notes)
}

/// The same with a hole of `most` at the usual, for a pin that goes through one, and with the axis,
/// 0 for X, that the wide side of the pin lies along.
pub(super) fn plated_within(
    o: &Options,
    (pin, axis): (Pin, usize),
    pitch: [f64; 2],
    most: f64,
    notes: &mut Vec<Diagnostic>,
) -> Plated {
    let flat = matches!(pin, Pin::Flat(..));
    let t = o.through;
    // A slot is the hole for a square pin as thick as the flat one, drawn out by what the flat
    // one is wider.
    let longer = if t.slots { pin.flatness() } else { 0.0 };
    let across = match pin {
        Pin::Flat(_, c) if longer > 0.0 => c.maximum() * std::f64::consts::SQRT_2,
        Pin::Round(_) | Pin::Square(_) | Pin::Flat(..) => pin.across(),
    };
    let drills = o.settings.drill_step();
    let step = |v: f64| (v / drills - 1e-6).ceil() * drills;
    let room = pitch.map(|p| p - o.settings.wide_gap());
    // How much longer than wide the hole is along X and along Y, for a drill.
    let length = |drill: f64| match t.slot_length {
        Some(l) => Some(l),
        None if longer > 0.0 => Some(step(drill + longer)),
        None => None,
    };
    let more = |drill: f64| {
        let extra = length(drill).map_or(0.0, |l| (l - drill).max(0.0));
        [0, 1].map(|k| if k == axis { extra } else { 0.0 })
    };
    let paste = step(ipc::hole_for_paste(across, flat));
    let paste = if across < most {
        paste.min(most)
    } else {
        paste
    };
    let flow = step(ipc::hole_for_lead(across, flat) + t.board.map_or(0.0, ipc::hole_for_board));
    let flow = if across < most { flow.min(most) } else { flow };
    let narrow = (room.iter().zip(more(flow))).any(|(r, m)| *r < flow + m + 2.0 * LEAST_RING);
    let tight = t.solder == Solder::Flow && t.hole.is_none() && narrow;
    let drill = t.hole.unwrap_or(if tight || t.solder == Solder::Paste {
        paste
    } else {
        flow
    });
    let note = "the pitch leaves no room for the usual holes: they are those for a fixed amount of \
                solder";
    if tight && !notes.iter().any(|n| n.message == note) {
        notes.push(Diagnostic::warning(codes::HOLES_TIGHT, note));
    }
    let pad = t.pad.unwrap_or_else(|| ipc::pad_for_hole(drill));
    let more = more(drill);
    let size = if t.pad.is_some() {
        more.map(|m| pad + m)
    } else {
        [0, 1].map(|k| (pad + more[k]).min(room[k]).max(drill + more[k] + 0.1))
    };
    let slot = length(drill).map(|length| HoleSlot {
        length,
        rotation: if axis == 0 { 0.0 } else { 90.0 },
    });
    Plated { drill, slot, size }
}

impl Plated {
    /// The pad at `center`. The `first` one of a part with a polarity is square.
    pub(super) fn land(
        self,
        id: impl Into<String>,
        center: [f64; 2],
        first: bool,
        o: &Options,
    ) -> Land {
        let shape = if o.shape.is_some() {
            land_shape(o).round_as(self.size)
        } else if first && o.polarized {
            corners(o.settings.pads)
        } else if (self.size[0] - self.size[1]).abs() < 1e-6 {
            LandShape::Circle
        } else {
            LandShape::Oval
        };
        Land {
            drill: Some(self.drill),
            slot: self.slot,
            paste: Some(Vec::new()),
            ..Land::new(id, center, self.size, shape)
        }
    }
}

/// The courtyard excess of parts for which IPC-7352 has no table: that of most others.
pub(super) fn courtyard(o: &Options) -> f64 {
    let usual = match o.ipc.density.unwrap_or_default() {
        Density::A => 0.50,
        Density::B => 0.25,
        Density::C => 0.10,
    };
    o.ipc.courtyard.unwrap_or(usual)
}

pub(super) fn invalid<T>(text: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(text.into()))
}

/// Refuses the row that the table calls by this symbol or its alias.
pub(super) fn refuse<T>(d: &Dims, symbol: &str, message: String) -> Result<T, Error> {
    Err(Error::field(format!("dims.{}", d.key(symbol)), message))
}

/// The usual length of leads below the board's surface, mm.
const BELOW: f64 = 3.3;

/// Length of the leads below the board's surface.
pub(super) fn below(d: &Dims, pick: Pick) -> f64 {
    d.or("L", Dim::basic(BELOW)).pick(pick)
}

/// The same where `L` is the length of the body.
fn tails(d: &Dims, pick: Pick) -> f64 {
    d.or("L2", Dim::basic(BELOW)).pick(pick)
}

/// Slots for two leads on the X axis.
fn two(
    o: &Options,
    pin: Pin,
    spacing: f64,
    leads: [Lead; 2],
    notes: &mut Vec<Diagnostic>,
) -> Vec<Slot> {
    let hole = plated(o, pin, [spacing, f64::INFINITY], notes);
    let at = [-spacing / 2.0, spacing / 2.0];
    (leads.into_iter().zip(at).enumerate())
        .map(|(i, (lead, x))| {
            let id = (i + 1).to_string();
            Slot::new(hole.land(id, [x, 0.0], i == 0, o), lead)
        })
        .collect()
}

/// The straight part of a lead beside its body, and the inner radius of its bend, by its
/// diameter (J-STD-001).
fn bend(wire: f64) -> [f64; 2] {
    let radius = match wire {
        w if w < 0.80 => 1.0,
        w if w <= 1.20 => 1.5,
        _ => 2.0,
    };
    [wire.max(0.80), radius * wire]
}

pub(super) fn axial(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    vertical: bool,
) -> Result<Raw, Error> {
    let b = d.need("b")?;
    let pin = Pin::Round(b);
    let wire = b.pick(pick);
    // `L` is the body of all but a jumper.
    let jumper = prefix.starts_with("JUMP");
    let down = if jumper {
        -below(d, pick)
    } else {
        -tails(d, pick)
    };
    let round = Section::Round(wire);
    let (width, code) = (hundredths(b.nominal()), |v: Dim| hundredths(v.nominal()));
    let mut notes = Vec::new();
    if jumper {
        let s = d.need("e")?.nominal();
        let z = 0.5 + wire / 2.0;
        let legs = [-1.0, 1.0].map(|k| {
            let x = k * s / 2.0;
            pin.lead(
                [x, 0.0],
                pick,
                false,
                vec![bar([x, 0.0, down], [x, 0.0, 0.0], wire)],
            )
        });
        let line = bent(
            &[[-s / 2.0, 0.0], [-s / 2.0, z], [s / 2.0, z], [s / 2.0, 0.0]],
            1.5 * wire,
        );
        let mut parts = body(rod([0.0; 2], [1.0, 0.0], &line, round));
        parts[0].color = Some(colors::TIN);
        parts[0].material = Material::Metal;
        let body = Body {
            parts,
            panels: Some(Vec::new()),
            sides: Some([12, 12]),
            ..Body::new([s, wire], 0.0, z + wire / 2.0, PARTS)
        };
        let stem = format!("{prefix}{}W{width}{{f}}", hundredths(s));
        let slots = two(o, pin, s, legs, &mut notes);
        return Ok(Raw {
            notes,
            ..Raw::new(slots, body, courtyard(o), stem)
        });
    }
    let l = d.need("L")?;
    // A round body, or its width and height.
    let (w, t) = match d.get("D") {
        Some(dia) => (dia, dia),
        None => (d.need("W")?, d.need("T")?),
    };
    let is_round = d.get("D").is_some();
    for (symbol, v) in if is_round {
        vec![("D", w)]
    } else {
        vec![("W", w), ("T", t)]
    } {
        if v.nominal() < b.nominal() - 1e-6 {
            let message = format!(
                "the body, {} {:.3} mm, is thinner than its leads of {:.3} mm ({})",
                d.key(symbol),
                v.nominal(),
                b.nominal(),
                d.key("b")
            );
            return refuse(d, symbol, message);
        }
    }
    let [straight, radius] = bend(b.maximum());
    let needed = if vertical {
        w.maximum() / 2.0 + 1.5 * b.maximum() + 0.2
    } else {
        l.maximum() + 2.0 * (straight + radius) + b.maximum()
    };
    let s = match d.get("e") {
        Some(e) => e.nominal(),
        None => (needed / BEND_GRID - 1e-6).ceil() * BEND_GRID,
    };
    let (lp, wp, tp) = (l.pick(pick), w.pick(pick), t.pick(pick));
    let z0 = d
        .or("A1", Dim::basic(if vertical { 1.0 } else { 0.0 }))
        .pick(pick);
    let polar = prefix.starts_with("DIO");
    let color = o.color().or(match (prefix, o.bands.len()) {
        (p, _) if p.starts_with("DIO") || p.starts_with("CAPP") => None,
        (p, _) if p.starts_with("IND") => Some([0.30, 0.45, 0.28, 1.0]),
        (_, 0) => Some(colors::LACQUER),
        (_, 1..=4) => Some(colors::CARBON_FILM),
        _ => Some(colors::METAL_FILM),
    });
    let form = o.form.unwrap_or(match prefix {
        p if p.starts_with("DIO") && w.nominal() < GLASS_BELOW => Form::Glass,
        p if p.starts_with("CAPP") => Form::Can,
        p if p.starts_with("RES") || p.starts_with("IND") => Form::DogBone,
        _ => Form::Cylinder,
    });
    let (print, radius) = rounds::printable(form, polar, [lp, wp]);
    let round_body = |on: Axis| rounds::axial(form, color, o.bands, polar, [lp, wp], on);
    let half = s / 2.0;
    // The leads end in the studs of a glass body, and just inside another.
    let into = if is_round && form == Form::Glass {
        rounds::stud_from(lp)
    } else {
        lp / 2.0 - 0.05
    };
    let (mut body, leads) = if vertical {
        if s <= wp / 2.0 {
            return invalid(format!(
                "leads {s} mm apart do not clear a body {wp} mm wide that stands on one"
            ));
        }
        let top = z0 + lp;
        let over = top + (1.2 * wire).max(0.8);
        let one = vec![bar(
            [-half, 0.0, down],
            [-half, 0.0, z0 + lp / 2.0 - into],
            wire,
        )];
        let line = bent(
            &[
                [-half, z0 + lp / 2.0 + into],
                [-half, over],
                [half, over],
                [half, down],
            ],
            1.5 * wire,
        );
        let two = vec![rod([0.0; 2], [1.0, 0.0], &line, round)];
        let parts = if is_round {
            round_body(Axis::standing([-half, 0.0], z0))
        } else {
            body(block(
                [-half - tp / 2.0, -wp / 2.0, z0],
                [-half + tp / 2.0, wp / 2.0, top],
            ))
        };
        let size = if is_round { [wp, wp] } else { [tp, wp] };
        let at = [-half, 0.0];
        let panels = if is_round {
            Panel::around(at, radius, print.map(|z| z0 + z))
        } else {
            Panel::sides(at, size, [z0, top])
        };
        let body = Body {
            panels: Some(panels.to_vec()),
            at: [-half, 0.0],
            parts,
            outline: if is_round {
                Outline::Circle
            } else {
                Outline::Rect
            },
            reach: Some([
                [-half - wire / 2.0, -wire / 2.0],
                [half + wire / 2.0, wire / 2.0],
            ]),
            ..Body::new(size, z0, over + wire / 2.0, PARTS)
        };
        let leads = [
            pin.lead([-half, 0.0], pick, false, one),
            pin.lead([half, 0.0], pick, false, two),
        ];
        (body, leads)
    } else {
        if s <= lp {
            return invalid(format!(
                "holes {s} mm apart are under the body, {lp} mm long"
            ));
        }
        let z = z0 + tp / 2.0;
        let turn = (radius + wire / 2.0)
            .min(0.9 * (half - lp / 2.0))
            .min(0.9 * z.max(0.1));
        // Far enough in for the bend to go around the wire.
        let into = into.min(half - 0.6 * wire);
        let leads = [-1.0, 1.0].map(|k| {
            let line = bent(&[[into, z], [half, z], [half, down]], turn);
            let shape = rod([0.0; 2], [k, 0.0], &line, round);
            pin.lead([k * half, 0.0], pick, false, vec![shape])
        });
        let parts = if is_round {
            round_body(Axis::lying(lp, z))
        } else {
            body(block(
                [-lp / 2.0, -wp / 2.0, z0],
                [lp / 2.0, wp / 2.0, z0 + tp],
            ))
        };
        let panels =
            is_round.then(|| Panel::along(radius, z, print.map(|x| x - lp / 2.0)).to_vec());
        let body = Body {
            parts,
            panels: panels.or_else(|| Some(boxed(lp, wp, z0, z0 + tp).panels_first(Face::Top))),
            cathode: rounds::cathode(form, polar && is_round, lp),
            ..Body::new([lp, wp], z0, z0 + tp, PARTS)
        };
        (body, leads)
    };
    body.sides = Some([12, 12]);
    if let Some(p) = body.parts.first_mut().filter(|_| !is_round) {
        p.color = color.or(Some(colors::MOLD));
    }
    let stand = if vertical { "V" } else { "" };
    let size = if is_round {
        format!("D{}", code(w))
    } else {
        format!("T{}H{}", code(w), code(t))
    };
    let stem = format!(
        "{prefix}{stand}{}W{width}L{}{size}{{f}}",
        hundredths(s),
        code(l)
    );
    let slots = two(o, pin, s, leads, &mut notes);
    Ok(Raw {
        notes,
        ..Raw::new(slots, body, courtyard(o), stem)
    })
}

/// The colour of a lamp: what the spec says, and how clear it is.
fn lamp_color(o: &Options) -> Rgba {
    let alpha = match o.body.finish {
        Some(Finish::Clear) => 0.45,
        Some(Finish::Diffused) | None => colors::LENS[3],
        Some(Finish::Opaque) => return o.color().unwrap_or(colors::LENS),
    };
    match (o.color(), o.body.finish) {
        (Some(c), _) => rounds::see_through(c, alpha),
        (None, Some(Finish::Clear)) => colors::CLEAR,
        (None, _) => colors::LENS,
    }
}

/// What a round lamp stands on when the drawing does not say: a flange as wide as is usual.
fn lamp_foot(d: &Dims, pick: Pick, dia: f64) -> Foot {
    let pick = |v: Dim| v.pick(pick);
    match (d.get("L"), d.get("W"), d.get("D1")) {
        (Some(l), Some(w), _) => Foot::Block([pick(l), pick(w)]),
        (_, _, Some(f)) => Foot::Flange(pick(f).max(dia)),
        _ => Foot::Flange(dia + 0.7 + 0.04 * dia),
    }
}

/// A lamp that leaves less height than this for the metal inside of it is drawn without, mm.
const LEAST_FRAME: f64 = 0.2;

/// How high the stops on the leads of a lamp are.
const STOP: f64 = 0.5;

pub(super) fn radial(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if !(2..=4).contains(&pins) {
        return invalid(format!("a radial part has 2 to 4 leads, not {pins}"));
    }
    let mut notes = Vec::new();
    let (b, e, a) = (d.need("b")?, d.need("e")?, d.need("A")?);
    let s = e.nominal();
    let pin = Pin::of(b, d.get("c"));
    let top = a.pick(pick);
    let down = -tails(d, pick);
    let disc = prefix.ends_with("RB");
    let z0 = d
        .or("A1", Dim::basic(if disc { 1.0 } else { 0.0 }))
        .pick(pick)
        .max(0.0);
    let round = d.get("D").filter(|_| !disc);
    let (l, w) = match (round, d.get("D")) {
        (Some(dia), _) => (dia, dia),
        (None, Some(dia)) => (dia, d.need("W")?),
        // A round lamp can be a block instead.
        _ if prefix.ends_with("RD") && !prefix.starts_with("LED") => (d.need("D")?, d.need("D")?),
        _ => (d.need("L")?, d.need("W")?),
    };
    let (lp, wp) = (l.pick(pick), w.pick(pick));
    if top <= z0 {
        return invalid("the height A is not above the standoff A1");
    }
    let mut size = [lp, wp];
    let mut enter = z0 + 0.05;
    let mut look = Outline::Rect;
    let mut reach = None;
    // Where the middle of its bounds is along X.
    let mut middle = 0.0;
    // The leads leave the body where they go through the board, unless it is too narrow there.
    let mut within = f64::INFINITY;
    // Four leads can stand in a square, two on either side.
    let across = d.get("e1").filter(|_| pins == 4).map(|v| v.nominal());
    let places: Vec<f64> = if across.is_some() {
        vec![-s / 2.0, -s / 2.0, s / 2.0, s / 2.0]
    } else {
        (0..pins)
            .map(|k| (k as f64 - (pins as f64 - 1.0) / 2.0) * s)
            .collect()
    };
    let rows = across.map_or([0.0; 4], |a| [a, -a, -a, a].map(|v| v / 2.0));
    let lamp = prefix.starts_with("LED");
    let color = o.color();
    let section = pin.section(pick);
    let thick = match section {
        Section::Round(d) => d,
        Section::Flat { width, .. } => width,
    };
    let mut parts;
    let mut panels = Vec::new();
    let flat_top = |d: f64, z: f64| Panel::flat(Face::Top, [0.0, 0.0, z], [0.75 * d, 0.5 * d]);
    if disc {
        // A coated disc on edge, as high as it is long or as the height leaves room for.
        let dia = lp.min(top - z0);
        let z = top - dia / 2.0;
        enter = z;
        let color = color.or(Some(if prefix.starts_with("VAR") {
            colors::VARISTOR
        } else if prefix.starts_with("THRM") {
            colors::MOLD
        } else if prefix.starts_with("FUS") {
            colors::POLYFUSE
        } else {
            colors::CERAMIC
        }));
        parts = body(rounds::disc(z, dia, wp));
        // The coating runs down the leads.
        for (name, x) in ["coating_1", "coating_2", "coating_3", "coating_4"]
            .into_iter()
            .zip(&places)
        {
            let shape = bar([*x, 0.0, z0], [*x, 0.0, z], (1.7 * thick).min(0.95 * wp));
            parts.push(part(name, color, Material::Body, shape));
        }
        parts[0].color = color;
        let flat = (0.68 * dia).min(0.72 * (dia - 0.84 * wp)).max(0.1);
        let sides = Panel::sides([0.0; 2], [dia, wp], [z - flat / 2.0, z + flat / 2.0]);
        let faces = sides
            .into_iter()
            .filter(|p| matches!(p.face, Face::Front | Face::Back));
        panels.extend(faces.map(|p| Panel {
            size: [flat; 2],
            ..p
        }));
    } else if round.is_some() && lamp {
        let shade = lamp_color(o);
        let foot = lamp_foot(d, pick, lp);
        let high = top - z0;
        let low = match (d.get("A2"), foot) {
            (_, Foot::Flange(wide)) if wide <= lp + 1e-6 => 0.0,
            (Some(v), _) => v.pick(pick),
            (None, Foot::Flange(_)) => (0.2 * lp).max(1.0),
            (None, Foot::Block(_)) => 0.5 * high,
        }
        .min(0.6 * high);
        let form = o.form.unwrap_or(Form::Dome);
        parts = rounds::lamp(form, shade, [z0, top], lp, foot, low);
        if let (Some(_), Foot::Block(size)) = (across, foot) {
            let ring = lamps::square_foot(size);
            let foot = Shape::Prism {
                ring,
                z0,
                z1: z0 + low,
            };
            parts.retain(|p| p.name != "flange");
            parts.push(part("flange", Some(shade), Material::Body, foot));
        }
        within = match foot {
            Foot::Flange(wide) => {
                size = [wide.max(lp); 2];
                if wide > lp + 0.05 {
                    // The bounds end at the flat, so their middle is beside that of the lens.
                    let flat = lp / 2.0 + rounds::BESIDE;
                    let mut ring = rounds::flange(wide, flat);
                    let cut = (wide / 2.0 - flat).max(0.0);
                    middle = cut / 2.0;
                    size[0] -= cut;
                    for p in &mut ring {
                        p[0] -= middle;
                    }
                    look = Outline::Ring(ring);
                } else {
                    look = Outline::Circle;
                }
                0.48 * wide
            }
            Foot::Block([x, y]) => {
                size = [x.max(lp), y.max(lp)];
                0.48 * x
            }
        } - thick / 2.0;
        if pins > 2 && matches!(foot, Foot::Flange(_)) {
            // They go on up beside the cup, in the lens.
            within = within.min(0.42 * lp - thick / 2.0);
        }
        if shade[3] < 1.0 {
            // The metal starts in the foot, and ends under the top of the lens or the block.
            let block = matches!(foot, Foot::Block(_));
            let room = if block {
                within
            } else {
                0.42 * lp - thick / 2.0
            };
            let k = (room / places[pins - 1]).min(1.0);
            let at: Vec<f64> = places.iter().map(|x| x * k).collect();
            let under = if form == Form::Dome {
                lp / 2.0
            } else {
                0.3 * high
            };
            let up = if block {
                z0 + 0.85 * low
            } else {
                (top - under).max(z0 + 0.5 * high)
            };
            enter = z0 + (0.5 * low).max(0.05);
            let from = z0 + (0.25 * low).max(0.05);
            if let Some(a) = across {
                parts.extend(lamps::square_frame([s, a], [enter, enter + 0.4]));
            } else if up - from > LEAST_FRAME {
                parts.extend(rounds::lead_frame(&at, thick, [from, up], 0.5 * lp));
            } else {
                let text = "the lamp is too low for the metal inside of it, which is left out";
                notes.push(Diagnostic::warning(codes::NO_ROOM_INSIDE, text));
            }
        }
    } else if round.is_some() {
        look = Outline::Circle;
        if prefix.starts_with("CAPP") {
            parts = rounds::wound(color, [z0, top], lp);
            // Not over the stripe at the negative lead.
            let print = rounds::sleeve(top - z0, lp).map(|z| z0 + z);
            let sides = Panel::around([0.0; 2], lp / 2.0, print);
            let sides = sides.into_iter().filter(|p| p.face != Face::Right);
            // Read from the side, up the can.
            panels.extend(sides.map(|p| p.turned(90.0)));
            let lid = top - 0.5 * rounds::lip(top - z0, lp);
            panels.push(flat_top(0.8 * lp, lid));
        } else if prefix.starts_with("IND") {
            let (shape, waist, radius) = rounds::drum([z0, top], lp);
            parts = body(shape);
            panels.push(flat_top(lp, top));
            panels.extend(Panel::around([0.0; 2], radius, waist));
        } else {
            parts = body(rounds::standing_round([z0, top], lp));
            let edge = (0.1 * lp).min(0.2 * (top - z0));
            panels.extend(Panel::around([0.0; 2], lp / 2.0, [z0 + edge, top - edge]));
            panels.push(flat_top(lp, top));
        }
    } else if prefix.starts_with("XTAL") {
        let color = color.unwrap_or(colors::CAN);
        parts = super::surface::crystal_can([lp, wp], [z0, top], color).into();
        panels = super::surface::crystal_panels([lp, wp], [z0, top]);
    } else {
        parts = body(rounds::rounded_box(size, [z0, top], 0.08 * wp));
        if lamp {
            let shade = lamp_color(o);
            parts[0].color = Some(shade);
            let mut front = None;
            if o.form == Some(Form::SideView) {
                let across = (0.75 * lp).min(0.75 * (top - z0));
                let z = top - 0.55 * across.max(0.5 * (top - z0));
                let (lens, out) = rounds::side_lens(shade, -wp / 2.0, z, across);
                parts.push(lens);
                front = Some(z);
                reach = Some([[-across / 2.0, -wp / 2.0 - out], [across / 2.0, wp / 2.0]]);
            }
            within = 0.45 * lp - thick / 2.0;
            if shade[3] < 1.0 {
                let high = z0 + 0.6 * (top - z0);
                let reach = 0.5 * lp.min(top - z0);
                let frame = if let Some(z) = front {
                    rounds::front_frame(&places, thick, [enter, z], [reach, wp / 2.0])
                } else {
                    // The cup is not wider than the lamp is deep.
                    let reach = reach.min(1.25 * wp);
                    rounds::lead_frame(&places, thick, [enter, high], reach)
                };
                parts.extend(frame);
            }
        } else {
            panels = boxed(lp, wp, z0, top).panels_first(Face::Front);
            if prefix.starts_with("CAP") {
                let color = color.or(Some(colors::FILM));
                if o.body.feet == Some(false) {
                    parts[0].color = color;
                } else {
                    parts = rounds::cased(color, size, [z0, top]);
                    // Up to the case, over the gap that the feet leave.
                    enter += rounds::film_foot([z0, top]);
                }
            }
        }
    }
    let k = match places[pins - 1] {
        far if z0 >= 1.0 && far > within + 0.1 => within / far,
        _ => 1.0,
    };
    let hole = plated(o, pin, [s, across.unwrap_or(f64::INFINITY)], &mut notes);
    // Where the leads were cut from their frame they are wider, and stop above the board.
    let stop = d
        .get("b1")
        .map(|v| v.pick(pick))
        .filter(|w| *w > thick && z0 > STOP);
    let slots = (places.iter().zip(rows).enumerate())
        .map(|(i, (x, y))| {
            let id = (i + 1).to_string();
            let mut shapes = vec![rounds::drawn_in([*x, y], k * x, [down, z0, enter], section)];
            if let (Some(wide), Section::Flat { thickness, .. }) = (stop, section) {
                let (w, t) = (wide / 2.0, thickness / 2.0);
                shapes.push(block([x - w, y - t, 0.0], [x + w, y + t, STOP]));
            }
            Slot::new(
                hole.land(id, [*x, y], i == 0, o),
                pin.lead([*x, y], pick, false, shapes),
            )
        })
        .collect();
    let mut body = Body {
        parts,
        panels: Some(panels),
        outline: look,
        at: [middle, 0.0],
        reach,
        sides: (!lamp).then_some([12, 24]),
        ..Body::new(size, z0, top, PARTS)
    };
    if let Some(wide) = stop {
        let far = [s.max(2.0 * places[pins - 1]) / 2.0 + wide / 2.0, 0.0];
        body.reach_to([far.map(|v| -v), far]);
    }
    let size = if round.is_some() {
        format!("D{}", hundredths(l.nominal()))
    } else {
        format!("L{}T{}", hundredths(l.nominal()), hundredths(w.nominal()))
    };
    let count = if pins > 2 { "-{n}" } else { "" };
    let stem = format!(
        "{prefix}{}W{}{size}H{}{count}{{f}}",
        hundredths(s),
        hundredths(b.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        notes,
        ..Raw::new(slots, body, courtyard(o), stem)
    })
}

impl Body {
    /// The top and the sides of a box, `first` among them first.
    pub(super) fn panels_first(&self, first: Face) -> Vec<Panel> {
        let top = Panel::flat(
            Face::Top,
            [self.at[0], self.at[1], self.z1],
            [self.x, self.y],
        );
        let sides = Panel::sides(self.at, [self.x, self.y], [self.z0, self.z1]);
        let mut all: Vec<Panel> = std::iter::once(top).chain(sides).collect();
        all.sort_by_key(|p| p.face != first);
        all
    }
}

/// The middle of a pin 1 mark in a corner of a box: left of its middle, and `up` or down of it.
fn in_corner(at: [f64; 2], [x, y]: [f64; 2], up: f64) -> [f64; 2] {
    let inset = (0.16 * x.min(y)).max(0.25).min(0.5 * x.min(y));
    [at[0] - x / 2.0 + inset, at[1] + up * (y / 2.0 - inset)]
}

/// A plain box of a body, dark unless the spec says otherwise.
pub(super) fn boxed(x: f64, y: f64, z0: f64, z1: f64) -> Body {
    Body {
        parts: body(block([-x / 2.0, -y / 2.0, z0], [x / 2.0, y / 2.0, z1])),
        ..Body::new([x, y], z0, z1, PARTS)
    }
}

/// Makes the body of a socket for a dual-in-line package its open frame: a rail with contacts under
/// each row of `count`, and bars between the two.
fn open_frame(body: &mut Body, [row, e]: [f64; 2], count: usize) {
    let (hx, hy) = (body.x / 2.0, body.y / 2.0);
    let last = (count as f64 - 1.0) / 2.0 * e;
    // A rail reaches as far inside its row as outside it.
    let inner = row - hx;
    let deep = 0.7 * (body.z1 - body.z0);
    if hx <= row / 2.0 + 0.3 || inner < 0.5 {
        return;
    }
    // The openings leave a wall on all sides.
    let room = 1.8 * (hx - row / 2.0).min(hy - last);
    if room <= 0.0 {
        return;
    }
    let mut parts = Vec::new();
    for (name, k) in [("body", -1.0), ("rail_2", 1.0)] {
        let sides = [k * inner, k * hx];
        let shape = Shape::Socket {
            min: [sides[0].min(sides[1]), -hy, body.z0],
            max: [sides[0].max(sides[1]), hy, body.z1],
            front: None,
            // In the order of the pins, which run down the left rail and up the other.
            openings: along_positions(count, e)
                .map(|y| [k * row / 2.0, k * y])
                .collect(),
            wide: [0.6 * e, 0.3 * e].map(|w| w.min(room)),
            deep: [0.2 * e, deep],
            mating: None,
        };
        parts.push(part(name, None, Material::Body, shape));
    }
    let low = body.z1 - 0.35 * (body.z1 - body.z0);
    let bar = (0.8 * e).min(0.3 * hy);
    let middle = if count > 6 {
        &[1.0, -1.0, 0.0][..]
    } else {
        &[1.0, -1.0]
    };
    for (name, k) in ["bar_1", "bar_2", "bar_3"].into_iter().zip(middle) {
        let y = k * (hy - bar / 2.0);
        let shape = block(
            [-inner, y - bar / 2.0, body.z0],
            [inner, y + bar / 2.0, low],
        );
        parts.push(part(name, None, Material::Body, shape));
    }
    body.parts = parts;
    let sides = body.panels_first(Face::Right).into_iter();
    body.panels = Some(sides.filter(|p| p.face != Face::Top).collect());
    // On the rail, between its end and the first opening.
    body.mark = Some([-(row / 2.0 + inner) / 2.0, hy - (0.2 * e).max(0.5)]);
}

/// Makes a box the metal case of an oscillator: a can with rounded edges on a plate that stands out
/// around it. Its corners are round but for that at pin 1.
fn metal_case(b: &mut Body, o: &Options) {
    let color = o.body.color.is_none().then_some(colors::CAN);
    let small = b.x.min(b.y);
    let (rim, high) = (0.045 * small, b.z1 - b.z0);
    let plate = b.z0 + 0.12 * high;
    let ring = |inset: f64| {
        let (hx, hy) = (b.x / 2.0 - inset, b.y / 2.0 - inset);
        let r = 0.12 * small - inset;
        plan::round_in(&plan::rect([-hx, -hy, hx, hy]), &[r, r, r, 0.45 * r], 3)
    };
    // No more than the sharper corner has.
    let radius = 0.45 * (0.12 * small - rim);
    let metal = |name, ring, z, radius| {
        let shape = Shape::Can { ring, z, radius };
        part(name, color, Material::Metal, shape)
    };
    let parts = vec![
        metal("body", ring(rim), [plate, b.z1], radius),
        metal("plate", ring(0.0), [b.z0, plate], 0.4 * (plate - b.z0)),
    ];
    b.parts = parts;
    let flat = [b.x, b.y].map(|v| v - 2.0 * (rim + radius));
    b.panels = Some(vec![Panel::flat(Face::Top, [0.0, 0.0, b.z1], flat)]);
}

/// Makes a molded body a ceramic one: a base and a cap with the glass between them that the leads
/// go through, `band` thick about the height `exit`.
fn sealed(b: &mut Body, exit: f64, band: f64) {
    let (x, y) = (b.x / 2.0, b.y / 2.0);
    let (low, high) = (exit - band / 2.0, exit + band / 2.0);
    if low <= b.z0 || high >= b.z1 {
        return;
    }
    let inset = (0.02 * b.x.min(b.y)).min(0.1);
    let slab = |inset: f64, z0: f64, z1: f64| {
        block([inset - x, inset - y, z0], [x - inset, y - inset, z1])
    };
    ceramic(
        b,
        vec![
            part("body", None, Material::Body, slab(0.0, high, b.z1)),
            part("base", None, Material::Body, slab(0.0, b.z0, low)),
            part(
                "seam",
                Some(colors::GLAZE),
                Material::Body,
                slab(inset, low, high),
            ),
        ],
        [b.x, b.y],
    );
}

/// Makes a molded body a ceramic one with a metal lid, which is within its height.
fn lidded(b: &mut Body) {
    let (x, y, high) = (b.x, b.y, b.z1 - b.z0);
    let under = b.z1 - (0.1 * high).min(0.25);
    let size = [0.8 * x, (0.8 * y).min(1.6 * x)];
    let whole = [[-x / 2.0, -y / 2.0, b.z0], [x / 2.0, y / 2.0, under]];
    let lid = block(
        [-size[0] / 2.0, -size[1] / 2.0, under],
        [size[0] / 2.0, size[1] / 2.0, b.z1],
    );
    ceramic(
        b,
        vec![
            part("body", None, Material::Body, block(whole[0], whole[1])),
            part("lid", Some(colors::GOLD), Material::Metal, lid),
        ],
        size,
    );
}

/// Gives a body its parts, with its marks on the top, `flat` in size.
fn ceramic(b: &mut Body, parts: Vec<Part>, flat: [f64; 2]) {
    b.kind = PARTS;
    b.parts = parts;
    b.panels = Some(vec![Panel::flat(Face::Top, [0.0, 0.0, b.z1], flat)]);
    b.mark = Some(in_corner([0.0; 2], flat, 1.0));
}

/// How the leads of a dual-in-line package leave its body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Exit {
    /// Out of its sides, and bent down beside them.
    Bent,
    /// Flat against its sides.
    Brazed,
    /// Under it, with shoulders that it stands on.
    Shouldered,
    /// Under it.
    Plain,
}

pub(super) fn dual_in_line(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    even_pins(pins)?;
    let (e, row, b) = (
        d.need("e")?.nominal(),
        d.need("eA")?.nominal(),
        d.need("b")?,
    );
    let (bx, by, a) = (d.need("E1")?, d.need("D")?, d.need("A")?);
    let can = prefix.starts_with("OSC");
    let socket = prefix.starts_with("DIPS");
    let c = d
        .get("c")
        .or_else(|| (!can).then(|| Dim::range(0.20, 0.36)));
    let pin = Pin::of(b, c);
    let thick = c.map_or(b.pick(pick), |c| c.pick(pick));
    // Straight pins stand under the body.
    let covered = row + c.unwrap_or(b).nominal();
    if (can || socket) && bx.nominal() < covered - 1e-6 {
        let symbol = d.key("E1");
        return refuse(
            d,
            "E1",
            format!(
                "{symbol} is {:.3} mm, and the pins of {prefix} are under the body: with rows {row} mm \
                 apart (eA) it is at least {covered:.3} mm wide",
                bx.nominal()
            ),
        );
    }
    let z0 = d
        .or("A1", Dim::basic(if can { 0.0 } else { 0.51 }))
        .pick(pick);
    let down = -below(d, pick);
    let (x, y) = (bx.pick(pick), by.pick(pick));
    // The nominal width decides, so that every pick has the same leads.
    let exit = if can || socket {
        Exit::Plain
    } else if prefix.starts_with("DIPC") {
        Exit::Brazed
    } else if bx.nominal() / 2.0 >= row / 2.0 - 0.1 {
        Exit::Shouldered
    } else {
        Exit::Bent
    };
    let mut package = if can || socket {
        let mut b = boxed(x, y, z0, a.pick(pick));
        if can {
            metal_case(&mut b, o);
        }
        b.mark = Some(in_corner([0.0; 2], [x, y], 1.0));
        if socket {
            open_frame(&mut b, [row, e], pins / 2);
        }
        b
    } else {
        super::molded_body(d, pick, o, x, y, z0)
    };
    let high = package.z1 - z0;
    let leaves = z0 + 0.45 * high;
    if exit == Exit::Brazed && high > 0.0 {
        lidded(&mut package);
    } else if prefix.starts_with("CDIP") && high > 0.0 {
        sealed(&mut package, leaves, (1.6 * thick).min(0.3 * high));
    }
    let mut notes = Vec::new();
    // The leads of a row have their wide side along it.
    let hole = plated_within(o, (pin, 1), [row, e], f64::INFINITY, &mut notes);
    let wide = (d.get("b1").map_or(2.6 * b.pick(pick), |v| v.pick(pick)))
        .min(0.75 * e)
        .max(b.pick(pick));
    let end = d
        .get("b3")
        .map_or(wide, |v| v.pick(pick).clamp(b.pick(pick), wide));
    // Beside the body the leads keep clear of it, and under it they go in or out to their holes.
    let line = match exit {
        Exit::Bent => {
            let clear = x / 2.0 + thick / 2.0 + 0.02 - row / 2.0;
            row / 2.0 + clear.min(0.8 * z0).max(0.0)
        }
        Exit::Brazed => x / 2.0 + thick / 2.0,
        Exit::Shouldered | Exit::Plain => row / 2.0,
    };
    let aside = (line - row / 2.0).abs();
    let mut path = match exit {
        Exit::Bent => bent(
            &[[x / 2.0 - 0.2, leaves], [line, leaves], [line, 0.95 * z0]],
            1.2 * thick,
        ),
        Exit::Brazed => {
            let knee = (0.95 * z0).max(aside).min(z0 + 0.5 * high);
            vec![[line, z0 + 0.72 * high], [line, knee]]
        }
        Exit::Shouldered | Exit::Plain => vec![[line, z0 + 0.05]],
    };
    // Where the standoff is too low for the step, the shoulder stands on the board beside the hole.
    let low = exit == Exit::Bent && 0.95 * z0 < 1.1 * thick;
    let end_at = if low { line } else { row / 2.0 };
    let aside = if low { 0.0 } else { aside };
    // A bend that goes straight on says nothing.
    if aside < 1e-9 && path.len() > 1 {
        path.pop();
    }
    // A shoulder that steps in to its hole is upright again before the board, by as much as the
    // corner of its end would reach below it.
    if let Some([_, knee]) = path.last().copied().filter(|_| aside > 1e-3) {
        let half = thick / 2.0;
        let lean = aside.atan2((knee - half).max(0.0));
        let upright = (half * (lean / 2.0).tan()).min(0.5 * knee);
        if upright > 1e-3 {
            path.push([row / 2.0, upright]);
        }
    }
    path.push([end_at, 0.0]);
    let mut slots = Vec::new();
    for k in [-1.0, 1.0] {
        for (i, along) in along_positions(pins / 2, e).enumerate() {
            let id = (slots.len() + 1).to_string();
            let at = [k * row / 2.0, k * along];
            let section = pin.section(pick);
            let straight = |top: f64| {
                let line = [[0.0, down], [0.0, top]];
                tipped(
                    rod(at, [k, 0.0], &line, section),
                    [Tip::Chamfer, Tip::Blunt],
                )
            };
            let shapes = if exit == Exit::Plain {
                vec![straight(z0 + 0.05)]
            } else {
                // The leads at the ends have only the half of their shoulder that is inwards.
                let (width, off) = if i == 0 || i + 1 == pins / 2 {
                    (end, -(end - b.pick(pick)) / 2.0)
                } else {
                    (wide, 0.0)
                };
                let off = if width < wide {
                    off * at[1].signum()
                } else {
                    0.0
                };
                let shoulder = Section::Flat {
                    width,
                    thickness: thick,
                };
                vec![
                    rod([0.0, at[1] + off], [k, 0.0], &path, shoulder),
                    straight(0.0),
                ]
            };
            slots.push(Slot::new(
                hole.land(id, at, slots.is_empty(), o),
                pin.lead(at, pick, true, shapes),
            ));
        }
    }
    let ends = line.max(row / 2.0) + thick / 2.0;
    package.reach = matches!(exit, Exit::Bent | Exit::Brazed)
        .then_some([[-ends, -wide / 2.0], [ends, wide / 2.0]]);
    let stem = format!(
        "{prefix}{}W{}P{}L{}H{}Q{{n}}{{f}}",
        hundredths(row),
        hundredths(b.nominal()),
        hundredths(e),
        hundredths(by.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        reads_down: true,
        pitch: Some(e),
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// The pins of a single row along X. The first, third and so on are moved by the first of `stagger`
/// along Y, the others by the second.
pub(super) fn row_of_pins(
    o: &Options,
    pick: Pick,
    pin: Pin,
    (pins, pitch, stagger): (usize, f64, [f64; 2]),
    notes: &mut Vec<Diagnostic>,
    shapes: impl Fn(usize, [f64; 2]) -> Vec<Shape>,
) -> Vec<Slot> {
    // Staggered neighbours are further away.
    let between = (stagger[1] - stagger[0]).abs();
    let along = if between > 0.0 {
        pitch.max(between).min(2.0 * pitch)
    } else if pins > 1 {
        pitch
    } else {
        f64::INFINITY
    };
    let hole = plated(o, pin, [along, f64::INFINITY], notes);
    along_positions(pins, pitch)
        .enumerate()
        .map(|(i, x)| {
            let id = (i + 1).to_string();
            let at = [x, stagger[i % 2]];
            Slot::new(
                hole.land(id, at, i == 0, o),
                pin.lead(at, pick, false, shapes(i, at)),
            )
        })
        .collect()
}

pub(super) fn single_in_line(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if pins == 0 {
        return invalid("a package needs pins");
    }
    let (e, b) = (d.need("e")?.nominal(), d.need("b")?);
    let (bx, by, a) = (d.need("D")?, d.need("E1")?, d.need("A")?);
    let pin = Pin::of(b, d.get("c"));
    let half_round = prefix.starts_with("TO");
    let z0 = d
        .or("A1", Dim::basic(if half_round { 2.0 } else { 0.5 }))
        .pick(pick);
    let (x, y, top) = (bx.pick(pick), by.pick(pick), a.pick(pick));
    if top <= z0 {
        return invalid("the height A is not above the standoff A1");
    }
    let stagger = d.get("e1").map_or(0.0, |v| v.nominal());
    if stagger > 0.0 || d.get("e2").is_some() {
        // The pins need some height for their bends.
        super::apart::not_zero(d, "A1")?;
    }
    // From the flat front to the pins as they leave the body.
    let depth = by.nominal();
    // A flat one narrows to its front, where it is marked, and has its pins near its back.
    let thin = half_round && depth < 0.45 * bx.nominal();
    let front = d.get("Q").map_or(
        match (half_round, thin) {
            (true, true) => depth - 0.55,
            (true, false) => 0.36 * y,
            _ => depth / 2.0,
        },
        |q| q.nominal(),
    );
    let mut package = boxed(x, y, z0, top);
    package.at = [0.0, y / 2.0 - front];
    let dipped = prefix.starts_with("RES");
    if dipped {
        let (least, span) = (bx.minimum(), (pins - 1) as f64 * e);
        if least < span - 1e-6 {
            let symbol = d.key("D");
            return refuse(
                d,
                "D",
                format!(
                    "the outer pins are {span:.3} mm apart along {symbol}, and the body is only \
                     {least:.3} mm long there"
                ),
            );
        }
        dip(&mut package, pins, e);
    } else if half_round {
        let ring = if thin {
            let (hx, hy, cut) = (x / 2.0, y / 2.0, y / 2.0);
            vec![
                [cut - hx, -hy],
                [hx - cut, -hy],
                [hx, cut - hy],
                [hx, hy],
                [-hx, hy],
                [-hx, cut - hy],
            ]
        } else {
            half_disc(x, y)
        };
        package.parts = body(Shape::Prism {
            ring: ring.clone(),
            z0,
            z1: top,
        });
        // The flat of its front, as wide as its first two points or its ends are apart.
        let low = ring.iter().filter(|p| p[1] < 1e-6 - y / 2.0);
        let half = low.fold(0.0_f64, |m, p| m.max(p[0].abs()));
        let middle = f64::midpoint(z0, top);
        let front = [package.at[0], package.at[1] - y / 2.0, middle];
        package.panels = Some(vec![Panel::flat(
            Face::Front,
            front,
            [2.0 * half, top - z0],
        )]);
        package.outline = Outline::Ring(ring);
    } else {
        package.mark = Some(in_corner(package.at, [x, y], -1.0));
        package.panels = Some(package.panels_first(Face::Front));
    }
    let at = package.at;
    for p in &mut package.parts {
        p.shape.shift(at);
    }
    let down = -below(d, pick);
    let section = pin.section(pick);
    let mut notes = Vec::new();
    // The pins of a ZIP go out to both sides of the body, those of others all to the back.
    let sides = if prefix.starts_with("ZIP") {
        [-stagger / 2.0, stagger / 2.0]
    } else {
        [0.0, stagger]
    };
    let row = (pins, e, sides);
    // Where the pins leave the body, which can be closer together than the holes.
    let own = d.get("e2").map_or(1.0, |v| v.nominal() / e);
    let shoulder = (d.get("b1")).map_or((2.2 * b.pick(pick)).min(0.45 * e), |v| v.pick(pick));
    let slots = row_of_pins(o, pick, pin, row, &mut notes, |_, at| {
        if dipped {
            return vec![shouldered(at, pin, pick, shoulder, [down, z0 + 0.2])];
        }
        let to = [at[0] * (own - 1.0), -at[1]];
        let far = to[0].hypot(to[1]);
        if far < 1e-9 {
            return vec![rod(
                at,
                [0.0, 1.0],
                &[[0.0, down], [0.0, z0 + 0.05]],
                section,
            )];
        }
        // Bent out from the row of the body to its own hole.
        let half = match section {
            Section::Round(d) => d / 2.0,
            Section::Flat { thickness, .. } => thickness / 2.0,
        };
        let z = (0.3 * z0).max(half);
        let line = stepped_out([down, z, (z + far).min(0.8 * z0), z0], far, half);
        // The wide side of a flat pin lies along the row, whichever way it is bent.
        let section = match section {
            Section::Flat { width, thickness } if to[0].abs() > to[1].abs() => Section::Flat {
                width: thickness,
                thickness: width,
            },
            other => other,
        };
        vec![rod(at, [to[0] / far, to[1] / far], &line, section)]
    });
    let (p, w) = (hundredths(e), hundredths(b.nominal()));
    let (l, h) = (hundredths(bx.nominal()), hundredths(a.maximum()));
    let stem = if half_round {
        format!("{prefix}{p}P{l}X{}X{h}-{{n}}{{f}}", hundredths(depth))
    } else {
        format!("{prefix}{}W{w}P{p}L{l}H{h}Q{{n}}{{f}}", hundredths(depth))
    };
    Ok(Raw {
        pitch: Some(e),
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// The line of a pin from its tip up to the height `low`, out by `far` to the height `high`, and up into
/// its body, which begins at `start`. Where that is low, the bends still are as far over the board and
/// from the end as `half` the thickness of the pin needs.
pub(super) fn stepped_out(
    [down, low, high, start]: [f64; 4],
    far: f64,
    half: f64,
) -> [[f64; 2]; 4] {
    let low = low.max(half);
    let high = high.max(low + 0.1 * start);
    let bend = half * (far.atan2(high - low) / 2.0).tan();
    let top = (start + 0.05).max(high + 1.05 * bend);
    [[0.0, down], [0.0, low], [far, high], [far, top]]
}

/// Makes the body of a single in line package one dipped in resin, which runs down over the
/// shoulders of its pins.
fn dip(body: &mut Body, pins: usize, pitch: f64) {
    let (half, low, top) = (body.x / 2.0, body.z0, body.z1);
    let high = top - low;
    // Between the pins the resin ends higher.
    let up = low + (0.3 * pitch).min(0.2 * high);
    let (foot, wide) = (0.24 * pitch, 0.34 * pitch);
    // At both ends it slopes up to the sides.
    let side = up + 0.2 * high;
    let mut ring = vec![[-half, side]];
    for (i, at) in along_positions(pins, pitch).enumerate() {
        if i > 0 {
            ring.push([at - wide, up]);
        }
        ring.extend([[at - foot, low], [at + foot, low]]);
        if i + 1 < pins {
            ring.push([at + wide, up]);
        }
    }
    ring.push([half, side]);
    let bends = ring.len();
    ring.extend([[half, top], [-half, top]]);
    let radius = (0.35 * body.y).min(0.2 * pitch).min(0.2 * high);
    let radii: Vec<f64> = (0..ring.len())
        .map(|i| if i < bends { 0.0 } else { radius })
        .collect();
    let front = -body.y / 2.0;
    body.parts = super::forms::body(Shape::Cushion {
        ring: plan::round(&ring, &radii),
        y: [front, -front],
        radius,
    });
    // The first pin has a dot over it, and the text is beside that.
    let (first, dot) = (-(pins as f64 - 1.0) / 2.0 * pitch, 0.16 * high);
    let z = [up + 0.5 * radius, top - radius];
    let middle = f64::midpoint(z[0], z[1]);
    let from = first.max(radius + dot / 2.0 - half);
    body.front_mark = Some([from, middle, dot]);
    let text = [from + dot, half - radius];
    body.panels = Some(vec![Panel::flat(
        Face::Front,
        [
            body.at[0] + f64::midpoint(text[0], text[1]),
            body.at[1] + front,
            middle,
        ],
        [text[1] - text[0], z[1] - z[0]],
    )]);
}

/// A flat pin with a shoulder that stands on the board and reaches up to `to`.
fn shouldered(at: [f64; 2], pin: Pin, pick: Pick, wide: f64, [down, to]: [f64; 2]) -> Shape {
    let (half, thick) = match pin.section(pick) {
        Section::Flat { width, thickness } => (width / 2.0, thickness / 2.0),
        Section::Round(d) => (d / 2.0, d / 2.0),
    };
    let wide = (wide / 2.0).max(half + 0.01);
    let ring = [
        [-half, down],
        [half, down],
        [half, 0.0],
        [wide, 0.0],
        [wide, to],
        [-wide, to],
        [-wide, 0.0],
        [-half, 0.0],
    ];
    Shape::Plate {
        ring: ring.map(|p| [p[0] + at[0], p[1]]).to_vec(),
        holes: Vec::new(),
        from: at[1] - thick,
        to: at[1] + thick,
        facing: PlateAxis::Front,
    }
}

/// The half-round outline of a TO-92 about the middle of its bounds, flat side down.
fn half_disc(x: f64, y: f64) -> Vec<[f64; 2]> {
    let r = x / 2.0;
    // The circle ends at the back and is cut by the front.
    let mid = y / 2.0 - r;
    let cut = (-y / 2.0 - mid).clamp(-0.98 * r, 0.0);
    let from = (cut / r).asin();
    let span = std::f64::consts::PI - 2.0 * from;
    (0..=20)
        .map(|k| (from + span * f64::from(k) / 20.0).sin_cos())
        .map(|(s, c)| [r * c, mid + r * s])
        .collect()
}

/// The convex outline around circles, given as centres and radii.
fn around_circles(circles: &[([f64; 2], f64)]) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = (circles.iter())
        .flat_map(|(at, r)| {
            (0..48).map(move |k| {
                let (s, c) = (f64::from(k) / 48.0 * std::f64::consts::TAU).sin_cos();
                [at[0] + r * c, at[1] + r * s]
            })
        })
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    // The lower half from left to right, then the upper one back.
    let mut hull: Vec<[f64; 2]> = Vec::new();
    for upper in [false, true] {
        let start = hull.len();
        for p in &points {
            while let [.., a, b] = hull[start..] {
                let turn = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                if turn > 1e-9 {
                    break;
                }
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
        if !upper {
            points.reverse();
        }
    }
    hull
}

/// A can on a rhombic flange that two screws hold (TO-3): `E` its length, `Q` between the
/// screws, `P` their holes and `F` how far the pins are off the middle.
fn rhombic(d: &Dims, pick: Pick, o: &Options, prefix: &str, e: Dim) -> Result<Raw, Error> {
    let (dia, b, a) = (d.need("D")?, d.need("b")?, d.need("A")?);
    let (screws, hole) = (d.need("Q")?, d.need("P")?);
    let spacing = d.need("e")?.nominal();
    let off = d.or("F", Dim::basic(0.0)).nominal();
    let pin = Pin::Round(b);
    let case = "the case is the third contact, through its screws";
    let mut notes = vec![Diagnostic::info(codes::CONTACT, case)];
    let plated = plated(o, pin, [spacing; 2], &mut notes);
    let z0 = d.or("A1", Dim::basic(0.0)).pick(pick).max(0.0);
    let top = a.pick(pick);
    let down = -below(d, pick);
    let slots = [1.0, -1.0]
        .into_iter()
        .enumerate()
        .map(|(i, k)| {
            let id = (i + 1).to_string();
            let at = [-off, k * spacing / 2.0];
            let wire = bar(
                [at[0], at[1], down],
                [at[0], at[1], z0 + 0.05],
                b.pick(pick),
            );
            Slot::new(
                plated.land(id, at, i == 0, o),
                pin.lead(at, pick, false, vec![wire]),
            )
        })
        .collect();
    let (long, wide) = (e.pick(pick), dia.pick(pick));
    let half = screws.nominal() / 2.0;
    let end = long / 2.0 - half;
    if half <= 0.0 || end <= hole.maximum() / 2.0 || top <= z0 {
        return invalid("the flange E does not reach past the screws Q, or A is not above A1");
    }
    // It is narrower around the screws than in its middle.
    if dia.nominal() > e.nominal() + 1e-6 {
        let message = format!(
            "the flange is {:.3} mm wide ({}) and only {:.3} mm long ({})",
            dia.nominal(),
            d.key("D"),
            e.nominal(),
            d.key("E")
        );
        return refuse(d, "D", message);
    }
    let rounding = e.nominal() - screws.nominal();
    if rounding > dia.nominal() + 1e-6 {
        let message = format!(
            "the ends of the flange, {:.3} mm long ({}), are {rounding:.3} mm wide around screws \
             {:.3} mm apart ({}), and its middle is only {:.3} mm wide ({})",
            e.nominal(),
            d.key("E"),
            screws.nominal(),
            d.key("Q"),
            dia.nominal(),
            d.key("D")
        );
        return refuse(d, "Q", message);
    }
    let ring = around_circles(&[
        ([0.0; 2], wide / 2.0),
        ([half, 0.0], end),
        ([-half, 0.0], end),
    ]);
    let rim = z0 + (0.2 * (top - z0)).min(1.6);
    let can = d.or("D1", Dim::basic(0.78 * dia.nominal())).pick(pick);
    let at = |z: f64| [0.0, 0.0, z];
    let parts = vec![
        part(
            "flange",
            Some(colors::CAN),
            Material::Metal,
            Shape::Plate {
                ring: ring.clone(),
                holes: [half, -half].map(|x| ([x, 0.0], hole.pick(pick))).to_vec(),
                from: z0,
                to: rim,
                facing: PlateAxis::Up,
            },
        ),
        part(
            "body",
            Some(colors::CAN),
            Material::Metal,
            bar(at(rim), at(top), can.min(wide)),
        ),
    ];
    let can = can.min(wide);
    let mut panels = vec![Panel::flat(Face::Top, at(top), [0.75 * can, 0.5 * can])];
    panels.extend(Panel::around([0.0; 2], can / 2.0, [rim, top]));
    let broad = wide.max(2.0 * end);
    let package = Body {
        parts,
        panels: Some(panels),
        outline: Outline::Ring(ring),
        ..Body::new([long.max(wide), broad], z0, top, PARTS)
    };
    let stem = format!(
        "{prefix}{}P{}X{}X{}-{{n}}{{f}}",
        hundredths(spacing),
        hundredths(e.nominal()),
        hundredths(dia.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        pitch: Some(spacing),
        notes,
        holes: [half, -half]
            .map(|x| MountingHole {
                at: [x, 0.0],
                diameter: hole.nominal() + 0.2,
                ..MountingHole::default()
            })
            .to_vec(),
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// Radius of the opening in the top of a metal can, as a share of that of its cap.
pub(crate) const OPENING: f64 = 0.78;

/// The heights of the rim of a metal can, `flange` thick if it is given, and of the top of its side,
/// `cap` in radius.
fn can_side(form: Option<Form>, flange: Option<f64>, [z0, top]: [f64; 2], cap: f64) -> [f64; 2] {
    let usual = (0.08 * (top - z0)).min(0.6);
    let rim = z0 + flange.unwrap_or(usual).min(0.8 * (top - z0));
    // A lens is a part of a ball that rises out of the opening.
    let rise = match form {
        Some(Form::Lens) => (0.6 * OPENING * cap).min(0.4 * (top - rim)),
        _ => 0.0,
    };
    [rim, top - rise]
}

/// A metal can of the outer radii `r` of its flange and `cap` of its cap, with the tab that points
/// at the first pin, `tab` wide and long, and how far that reaches. The form gives it a glass window
/// or lens on top.
fn metal_can(
    form: Option<Form>,
    [z0, rim, shoulder, top]: [f64; 4],
    [r, cap]: [f64; 2],
    [wide, long]: [f64; 2],
) -> (Vec<Part>, [[f64; 2]; 2]) {
    let metal = |name, shape| part(name, Some(colors::CAN), Material::Metal, shape);
    let glass = |shape| part("window", Some(colors::GLASS), Material::Body, shape);
    let upright = |from: f64, to: f64, r: f64| bar([0.0, 0.0, from], [0.0, 0.0, to], 2.0 * r);
    let (open, rise) = (OPENING * cap, top - shoulder);
    let mut parts = vec![
        metal("flange", upright(z0, rim, r)),
        metal("body", upright(rim, shoulder, cap)),
    ];
    match form {
        Some(Form::Window) => parts.push(glass(upright(shoulder - 0.01, shoulder + 0.01, open))),
        Some(Form::Lens) => parts.push(glass(rounds::cap_of_ball(shoulder, rise, open))),
        _ => {}
    }
    let half = wide / 2.0;
    let tab = block([-half, 0.97 * r, z0], [half, r + long, rim]);
    parts.push(metal("tab", tab));
    (parts, [[-half, 0.0], [half, r + long]])
}

pub(super) fn round_can(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if !(2..=16).contains(&pins) {
        return invalid(format!("a round can has 2 to 16 positions, not {pins}"));
    }
    let metal = prefix.starts_with("TO");
    // The side of a square bridge rectifier.
    let square = d.get("E").filter(|_| !metal);
    if let (Some(d1), Some(dia)) = (d.get("D1").filter(|_| metal), d.get("D"))
        && (d1.nominal() > dia.nominal() + 1e-6 || d1.maximum() > dia.maximum() + 1e-6)
    {
        let message = format!(
            "the can {} is up to {:.3} mm wide, and its flange {} only {:.3} mm",
            d.key("D1"),
            d1.maximum(),
            d.key("D"),
            dia.maximum()
        );
        return refuse(d, "D1", message);
    }
    if let (Some(e), 2) = (d.get("E"), pins) {
        return rhombic(d, pick, o, prefix, e);
    }
    let dia = match square {
        Some(side) => side,
        None => d.need("D")?,
    };
    let (b, a) = (d.need("b")?, d.need("A")?);
    let circle = d.need("e")?.nominal();
    // Across the corners of a square body there is more room.
    let wide = if square.is_some() {
        dia.nominal() * std::f64::consts::SQRT_2
    } else {
        dia.nominal()
    };
    if circle + b.nominal() > wide + 1e-6 {
        let message = format!(
            "pins of {:.3} mm on a circle {} of {circle} mm are not under the body, which is \
             {wide:.3} mm wide there",
            b.nominal(),
            d.key("e")
        );
        return refuse(d, "e", message);
    }
    // A metal can of two or three pins has the places of four, two of them across from each other. The
    // built-in outlines give the circle that puts their pins where the drawing has them.
    let (places, apart_by) = match pins {
        2 if metal && !o.listed => (4, 2.0),
        3 if metal && !o.listed => (4, 1.0),
        _ => (pins, 1.0),
    };
    let upper = d.or("D1", Dim::basic(0.88 * dia.nominal()));
    let pin = Pin::Round(b);
    let step = std::f64::consts::TAU / places as f64;
    // The tab is at the top. With few pins it stands between two of them, with many over the last.
    let first = if places <= 4 { step / 2.0 } else { step };
    let apart = circle * (apart_by * step / 2.0).sin();
    let mut notes = Vec::new();
    // With many pins the corner of the square first pad points at its neighbours.
    let room = if places > 4 { 0.86 * apart } else { apart };
    let hole = plated(o, pin, [room; 2], &mut notes);
    let z0 = d.or("A1", Dim::basic(0.4)).pick(pick).max(0.0);
    let (r, top) = (dia.pick(pick) / 2.0, a.pick(pick));
    let down = -below(d, pick);
    let slots = (0..pins)
        .map(|k| {
            let id = (k + 1).to_string();
            let turn = std::f64::consts::FRAC_PI_2 + first + k as f64 * apart_by * step;
            let (s, c) = turn.sin_cos();
            let at = [circle / 2.0 * c, circle / 2.0 * s];
            let wire = bar(
                [at[0], at[1], down],
                [at[0], at[1], z0 + 0.05],
                b.pick(pick),
            );
            Slot::new(
                hole.land(id, at, k == 0, o),
                pin.lead(at, pick, false, vec![wire]),
            )
        })
        .collect();
    let mut holes = Vec::new();
    let mut package = Body::new([2.0 * r; 2], z0, top, PARTS);
    package.outline = Outline::Circle;
    let mut panels = Vec::new();
    if metal {
        let cap = upper.pick(pick) / 2.0;
        let flange = d.get("F1").map(|v| v.pick(pick));
        let [rim, shoulder] = can_side(o.form, flange, [z0, top], cap);
        let tab = [
            d.or("j", Dim::basic(0.8)).pick(pick).min(r),
            d.or("k", Dim::basic((0.18 * r).max(0.7))).pick(pick),
        ];
        let (parts, reach) = metal_can(o.form, [z0, rim, shoulder, top], [r, cap], tab);
        package.parts = parts;
        package.reach = Some(reach);
        let sides = Panel::around([0.0; 2], cap, [rim, shoulder]);
        // Glass in the top leaves the side.
        if o.form.is_none() {
            let size = [1.5 * cap, cap];
            panels.push(Panel::flat(Face::Top, [0.0, 0.0, top], size));
        }
        panels.extend(sides);
    } else if let Some(side) = square.map(|v| v.pick(pick)) {
        // A square bridge rectifier: the corner at the positive pin is cut, and a screw can hold
        // it down.
        let (x, cut) = (side / 2.0, 0.16 * side);
        package = Body::new([side; 2], z0, top, PARTS);
        package.pin1_chamfer = cut;
        package.mark = Some([-0.62 * x, 0.62 * x]);
        let screw = d.get("P");
        // Below the screw.
        let free = x - screw.map_or(-x, |p| p.pick(pick) / 2.0);
        panels = package.panels_first(Face::Top);
        panels[0].center[1] = free / 2.0 - x;
        panels[0].size[1] = free;
        package.parts = body(Shape::Plate {
            ring: vec![[-x, -x], [x, -x], [x, x], [cut - x, x], [-x, x - cut]],
            holes: screw
                .map(|p| ([0.0; 2], p.pick(pick)))
                .into_iter()
                .collect(),
            from: z0,
            to: top,
            facing: PlateAxis::Up,
        });
        holes.extend(screw.map(|p| MountingHole {
            at: [0.0; 2],
            diameter: p.nominal(),
            ..MountingHole::default()
        }));
    } else {
        // Moulded plastic, as round bridge rectifiers are.
        package.parts = body(rounds::standing_round([z0, top], 2.0 * r));
        package.mark = Some([-0.5 * r, 0.5 * r]);
        panels.push(Panel::flat(Face::Top, [0.0, 0.0, top], [1.4 * r, 0.8 * r]));
        let edge = (0.12 * r).min(0.2 * (top - z0));
        panels.extend(Panel::around([0.0; 2], r, [z0 + edge, top - edge]));
    }
    package.panels = Some(panels);
    let stem = format!(
        "{prefix}{}P{}X{}-{{n}}{{f}}",
        hundredths(circle),
        hundredths(dia.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        holes,
        pitch: Some(circle),
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

pub(super) fn test_point(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let (b, dia, a) = (d.need("b")?, d.need("D")?, d.need("A")?);
    let square = prefix.starts_with("TPR");
    let pin = Pin::of(b, d.get("c"));
    let (x, top) = (dia.pick(pick), a.pick(pick));
    let mut notes = Vec::new();
    let hole = plated(o, pin, [f64::INFINITY; 2], &mut notes);
    let line = [[0.0, -below(d, pick)], [0.0, 0.05]];
    let wire = rod([0.0; 2], [0.0, 1.0], &line, pin.section(pick));
    let slots = vec![Slot::new(
        hole.land("1", [0.0; 2], false, o),
        pin.lead([0.0; 2], pick, false, vec![wire]),
    )];
    let shape = if square {
        block([-x / 2.0, -x / 2.0, 0.0], [x / 2.0, x / 2.0, top])
    } else {
        bar([0.0; 3], [0.0, 0.0, top], x)
    };
    let package = Body {
        parts: body(shape),
        outline: if square {
            Outline::Rect
        } else {
            Outline::Circle
        },
        ..Body::new([x; 2], 0.0, top, PARTS)
    };
    let stem = format!(
        "{prefix}W{}{}{}H{}{{f}}",
        hundredths(b.nominal()),
        if square { 'L' } else { 'D' },
        hundredths(dia.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}
