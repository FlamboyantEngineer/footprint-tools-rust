//! Through-hole families.

use super::forms::{PARTS, bar, bent, block, body, part, rod, tipped};
use super::rounds::{self, Axis, Foot};
use super::surface::stadium;
use super::{Dims, Options, Raw, Slot, along_positions, corners, hundredths, land_shape};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::ipc::{self, Density};
use crate::model::colors;
use crate::package::{Body, Land, LandShape, Lead, Outline, Part, Seat, Section, Shape};
use crate::solid::{Material, Rgba};
use crate::spec::{Finish, Form, MountingHole, Solder};

/// Copper between two pads of a row at the least.
const PAD_GAP: f64 = 0.2;
/// Copper around a hole that still makes a joint where the pitch leaves no more.
const LEAST_RING: f64 = 0.15;
/// Step of the drills.
const DRILL_STEP: f64 = 0.05;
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

    /// The largest measure across it.
    fn across(self) -> f64 {
        match self {
            Pin::Round(b) => b.maximum(),
            Pin::Square(b) => b.maximum() * std::f64::consts::SQRT_2,
            Pin::Flat(b, c) => b.maximum().hypot(c.maximum()),
        }
    }

    fn section(self, pick: Pick) -> Section {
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
    fn lead(self, at: [f64; 2], pick: Pick, turned: bool, shapes: Vec<Shape>) -> Lead {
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
    size: [f64; 2],
}

/// The hole and pad for a lead whose neighbours are `pitch` away along X and along Y; infinite
/// for none. Where the pitch leaves no ring around the usual hole, that for a fixed amount of
/// solder is used.
pub(super) fn plated(o: &Options, pin: Pin, pitch: [f64; 2], notes: &mut Vec<String>) -> Plated {
    let flat = matches!(pin, Pin::Flat(..));
    let across = pin.across();
    let step = |v: f64| (v / DRILL_STEP - 1e-6).ceil() * DRILL_STEP;
    let t = o.through;
    let room = pitch.map(|p| p - PAD_GAP);
    let least = room[0].min(room[1]);
    let paste = step(ipc::hole_for_paste(across, flat));
    let flow = step(ipc::hole_for_lead(across, flat) + t.board.map_or(0.0, ipc::hole_for_board));
    let tight = t.solder == Solder::Flow && t.hole.is_none() && least < flow + 2.0 * LEAST_RING;
    let drill = t.hole.unwrap_or(if tight || t.solder == Solder::Paste {
        paste
    } else {
        flow
    });
    let note = "the pitch leaves no room for the usual holes: they are those for a fixed amount of \
                solder";
    if tight && !notes.iter().any(|n| n == note) {
        notes.push(note.into());
    }
    let pad = t.pad.unwrap_or_else(|| ipc::pad_for_hole(drill));
    let size = if t.pad.is_some() {
        [pad; 2]
    } else {
        room.map(|r| pad.min(r).max(drill + 0.1))
    };
    Plated { drill, size }
}

impl Plated {
    /// The pad at `center`. The `first` one of a part with a polarity is square.
    pub(super) fn land(self, id: &str, center: [f64; 2], first: bool, o: &Options) -> Land {
        let shape = if o.shape.is_some() {
            land_shape(o)
        } else if first && o.polarized {
            corners(o.settings.pads)
        } else if (self.size[0] - self.size[1]).abs() < 1e-6 {
            LandShape::Circle
        } else {
            LandShape::Oval
        };
        Land {
            number: id.to_owned(),
            center,
            size: self.size,
            rotation: 0.0,
            shape,
            drill: Some(self.drill),
            paste: Some(Vec::new()),
            paste_margin: 0.0,
            mask: None,
            mask_margin: None,
            side: None,
        }
    }
}

/// The courtyard excess of parts for which IPC-7352 has no table: that of most others.
fn courtyard(o: &Options) -> f64 {
    let usual = match o.ipc.density.unwrap_or_default() {
        Density::A => 0.50,
        Density::B => 0.25,
        Density::C => 0.10,
    };
    o.ipc.courtyard.unwrap_or(usual)
}

fn invalid<T>(text: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(text.into()))
}

/// The usual length of leads below the board's surface, mm.
const BELOW: f64 = 3.3;

/// Length of the leads below the board's surface.
fn below(d: &Dims, pick: Pick) -> f64 {
    d.or("L", Dim::basic(BELOW)).pick(pick)
}

/// Slots for two leads on the X axis.
fn two(
    o: &Options,
    pin: Pin,
    spacing: f64,
    leads: [Lead; 2],
    notes: &mut Vec<String>,
) -> Vec<Slot> {
    let hole = plated(o, pin, [spacing, f64::INFINITY], notes);
    let at = [-spacing / 2.0, spacing / 2.0];
    (leads.into_iter().zip(at).enumerate())
        .map(|(i, (lead, x))| {
            let id = (i + 1).to_string();
            Slot {
                land: hole.land(&id, [x, 0.0], i == 0, o),
                lead: Some(lead),
                id,
            }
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
    let down = 0.2 - if jumper { below(d, pick) } else { BELOW };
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
        let body = Body {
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
        let body = Body {
            parts,
            ..Body::new([lp, wp], z0, z0 + tp, PARTS)
        };
        (body, leads)
    };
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
    let (b, e, a) = (d.need("b")?, d.need("e")?, d.need("A")?);
    let s = e.nominal();
    let pin = Pin::of(b, d.get("c"));
    let top = a.pick(pick);
    let down = -below(d, pick);
    let disc = prefix.ends_with("RB");
    let z0 = d
        .or("A1", Dim::basic(if disc { 1.0 } else { 0.0 }))
        .pick(pick)
        .max(0.0);
    let round = d.get("D").filter(|_| !disc);
    let (l, w) = match (round, d.get("D")) {
        (Some(dia), _) => (dia, dia),
        (None, Some(dia)) => (dia, d.need("W")?),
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
    // The leads leave the body where they go through the board, unless it is too narrow there.
    let mut within = f64::INFINITY;
    let places: Vec<f64> = (0..pins)
        .map(|k| (k as f64 - (pins as f64 - 1.0) / 2.0) * s)
        .collect();
    let lamp = prefix.starts_with("LED");
    let color = o.color();
    let section = pin.section(pick);
    let thick = match section {
        Section::Round(d) => d,
        Section::Flat { width, .. } => width,
    };
    let mut parts;
    if disc {
        // A coated disc on edge, as high as it is long or as the height leaves room for.
        let dia = lp.min(top - z0);
        let z = top - dia / 2.0;
        enter = z;
        let color = color.or(Some(colors::CERAMIC));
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
    } else if round.is_some() && lamp {
        let shade = lamp_color(o);
        let foot = lamp_foot(d, pick, lp);
        let high = top - z0;
        let low = match (d.get("A2"), foot) {
            (Some(v), _) => v.pick(pick),
            (None, Foot::Flange(wide)) if wide <= lp + 1e-6 => 0.0,
            (None, Foot::Flange(_)) => (0.2 * lp).max(1.0),
            (None, Foot::Block(_)) => 0.5 * high,
        }
        .min(0.6 * high);
        let form = o.form.unwrap_or(Form::Dome);
        parts = rounds::lamp(form, shade, [z0, top], lp, foot, low);
        within = match foot {
            Foot::Flange(wide) => {
                let ring = rounds::flange(wide, lp / 2.0 + 0.02);
                look = if wide > lp + 0.05 {
                    Outline::Ring(ring)
                } else {
                    Outline::Circle
                };
                size = [wide.max(lp); 2];
                0.48 * wide
            }
            Foot::Block([x, y]) => {
                size = [x.max(lp), y.max(lp)];
                0.48 * x
            }
        } - thick / 2.0;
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
            parts.extend(rounds::lead_frame(&at, thick, [from, up], 0.5 * lp));
        }
    } else if round.is_some() {
        look = Outline::Circle;
        if prefix.starts_with("CAPP") {
            parts = rounds::wound(color, [z0, top], lp);
        } else {
            parts = body(rounds::standing_round([z0, top], lp));
        }
    } else if prefix.starts_with("XTAL") {
        parts = body(Shape::Prism {
            ring: stadium([0.0; 2], lp, wp),
            z0,
            z1: top,
        });
        parts[0].color = color.or(Some(colors::CAN));
        parts[0].material = Material::Metal;
    } else {
        parts = body(rounds::rounded_box(size, [z0, top], 0.08 * wp));
        if lamp {
            let shade = lamp_color(o);
            parts[0].color = Some(shade);
            if o.form == Some(Form::SideView) {
                let across = (0.75 * lp).min(0.75 * (top - z0));
                let z = top - 0.55 * across.max(0.5 * (top - z0));
                let (lens, out) = rounds::side_lens(shade, -wp / 2.0, z, across);
                parts.push(lens);
                reach = Some([[-across / 2.0, -wp / 2.0 - out], [across / 2.0, wp / 2.0]]);
            }
            within = 0.45 * lp - thick / 2.0;
            if shade[3] < 1.0 {
                let high = z0 + 0.6 * (top - z0);
                let reach = 0.5 * lp.min(top - z0);
                parts.extend(rounds::lead_frame(&places, thick, [enter, high], reach));
            }
        } else if prefix.starts_with("CAP") {
            parts[0].color = color.or(Some(colors::FILM));
        }
    }
    let k = match places[pins - 1] {
        far if z0 >= 1.0 && far > within + 0.1 => within / far,
        _ => 1.0,
    };
    let mut notes = Vec::new();
    let hole = plated(o, pin, [s, f64::INFINITY], &mut notes);
    let slots = (places.iter().enumerate())
        .map(|(i, x)| {
            let id = (i + 1).to_string();
            let shape = rounds::drawn_in(*x, k * x, [down, z0, enter], section);
            Slot {
                land: hole.land(&id, [*x, 0.0], i == 0, o),
                lead: Some(pin.lead([*x, 0.0], pick, false, vec![shape])),
                id,
            }
        })
        .collect();
    let body = Body {
        parts,
        outline: look,
        reach,
        ..Body::new(size, z0, top, PARTS)
    };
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

/// The middle of a pin 1 mark in a corner of a box: left of its middle, and `up` or down of it.
fn in_corner(at: [f64; 2], [x, y]: [f64; 2], up: f64) -> [f64; 2] {
    let inset = (0.16 * x.min(y)).max(0.25).min(0.5 * x.min(y));
    [at[0] - x / 2.0 + inset, at[1] + up * (y / 2.0 - inset)]
}

/// A plain box of a body, dark unless the spec says otherwise.
fn boxed(x: f64, y: f64, z0: f64, z1: f64) -> Body {
    Body {
        parts: body(block([-x / 2.0, -y / 2.0, z0], [x / 2.0, y / 2.0, z1])),
        ..Body::new([x, y], z0, z1, PARTS)
    }
}

pub(super) fn dual_in_line(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if pins == 0 || !pins.is_multiple_of(2) {
        return invalid(format!(
            "a two-row package needs an even number of positions, not {pins}"
        ));
    }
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
    let z0 = d
        .or("A1", Dim::basic(if can { 0.0 } else { 0.51 }))
        .pick(pick);
    let down = -below(d, pick);
    let (x, y) = (bx.pick(pick), by.pick(pick));
    let mut package = if can || socket {
        let mut b = boxed(x, y, z0, a.pick(pick));
        if can && o.body.color.is_none() {
            b.parts[0].color = Some(colors::CAN);
            b.parts[0].material = Material::Metal;
        }
        b.mark = Some(in_corner([0.0; 2], [x, y], 1.0));
        b
    } else {
        let mut b = super::molded_body(d, pick, o, x, y, z0);
        if prefix.starts_with("CDIP") || prefix.starts_with("DIPC") {
            b.kind = crate::package::BodyKind::Molded {
                parting: b.z0,
                draft: 0.0,
            };
        }
        b
    };
    let exit = z0 + 0.45 * (package.z1 - z0);
    let mut notes = Vec::new();
    let hole = plated(o, pin, [row, e], &mut notes);
    let thick = c.map_or(b.pick(pick), |c| c.pick(pick));
    let wide = (d.get("b1").map_or(2.6 * b.pick(pick), |v| v.pick(pick)))
        .min(0.75 * e)
        .max(b.pick(pick));
    let under = can || socket || x / 2.0 >= row / 2.0 - 0.1;
    let mut slots = Vec::new();
    for k in [-1.0, 1.0] {
        for along in along_positions(pins / 2, e) {
            let id = (slots.len() + 1).to_string();
            let at = [k * row / 2.0, k * along];
            let section = pin.section(pick);
            let shoulder = Section::Flat {
                width: wide,
                thickness: thick,
            };
            let shapes = if under && !can && !socket {
                // Straight down from the body, which stands on the shoulders of its leads.
                vec![
                    rod(at, [k, 0.0], &[[0.0, 0.0], [0.0, z0 + 0.05]], shoulder),
                    rod(at, [k, 0.0], &[[0.0, down], [0.0, 0.0]], section),
                ]
            } else if under {
                vec![rod(at, [k, 0.0], &[[0.0, down], [0.0, z0 + 0.05]], section)]
            } else {
                let line = bent(
                    &[[x / 2.0 - 0.2, exit], [row / 2.0, exit], [row / 2.0, 0.0]],
                    1.2 * thick,
                );
                vec![
                    rod([0.0, at[1]], [k, 0.0], &line, shoulder),
                    rod(at, [k, 0.0], &[[0.0, down], [0.0, 0.0]], section),
                ]
            };
            slots.push(Slot {
                land: hole.land(&id, at, slots.is_empty(), o),
                lead: Some(pin.lead(at, pick, true, shapes)),
                id,
            });
        }
    }
    let ends = row / 2.0 + thick / 2.0;
    package.reach = (!under).then_some([[-ends, -wide / 2.0], [ends, wide / 2.0]]);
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

/// The pins of a single row along X. Every second one is moved by `stagger` along Y.
fn row_of_pins(
    o: &Options,
    pick: Pick,
    pin: Pin,
    (pins, pitch, stagger): (usize, f64, f64),
    notes: &mut Vec<String>,
    shapes: impl Fn([f64; 2]) -> Vec<Shape>,
) -> Vec<Slot> {
    // Staggered neighbours are further away.
    let along = if stagger.abs() > 0.0 {
        pitch.hypot(stagger).min(2.0 * pitch)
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
            let at = [x, if i % 2 == 1 { stagger } else { 0.0 }];
            Slot {
                land: hole.land(&id, at, i == 0, o),
                lead: Some(pin.lead(at, pick, false, shapes(at))),
                id,
            }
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
    // From the flat front to the pins as they leave the body.
    let depth = by.nominal();
    let front = d.get("Q").map_or(
        if half_round {
            0.36 * depth
        } else {
            depth / 2.0
        },
        |q| q.nominal(),
    );
    let mut package = boxed(x, y, z0, top);
    package.at = [0.0, y / 2.0 - front];
    if half_round {
        let ring = half_disc(x, y);
        package.parts = body(Shape::Prism {
            ring: ring.clone(),
            z0,
            z1: top,
        });
        package.outline = Outline::Ring(ring);
    } else {
        package.mark = Some(in_corner(package.at, [x, y], -1.0));
    }
    let at = package.at;
    for p in &mut package.parts {
        p.shape.shift(at);
    }
    let down = -below(d, pick);
    let section = pin.section(pick);
    let mut notes = Vec::new();
    let row = (pins, e, stagger);
    let slots = row_of_pins(o, pick, pin, row, &mut notes, |at| {
        let line = if at[1].abs() < 1e-9 {
            vec![[0.0, down], [0.0, z0 + 0.05]]
        } else {
            // Bent out from the row of the body to its own hole.
            let z = 0.35 * z0;
            vec![
                [0.0, down],
                [0.0, z],
                [-at[1], (z + at[1].abs()).min(0.9 * z0).max(z + 0.1 * z0)],
                [-at[1], z0 + 0.05],
            ]
        };
        vec![rod(at, [0.0, 1.0], &line, section)]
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

pub(super) fn flange(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
    lying: bool,
) -> Result<Raw, Error> {
    if pins == 0 {
        return invalid("a package needs pins");
    }
    let (e, b) = (d.need("e")?.nominal(), d.need("b")?);
    let (w, a, h) = (d.need("D")?, d.need("A")?, d.need("H")?);
    let c = d.or("c", Dim::range(0.4, 0.6));
    let pin = Pin::Flat(b, c);
    let back = d.or("Q", Dim::basic(0.55 * a.nominal()));
    let bare = d.or("H1", Dim::basic(0.0)).pick(pick);
    let hole = d.get("P");
    let from_end = d
        .get("Q1")
        .map_or(0.5 * d.or("H1", h).nominal(), |v| v.nominal());
    let lead = d.or("L1", Dim::basic(if lying { 3.8 } else { 2.5 }));
    let stagger = d.get("e1").map_or(0.0, |v| v.nominal());
    let (x, t, long) = (w.pick(pick), a.pick(pick), h.pick(pick));
    // The metal of the flange, which the plastic stands on.
    let metal = (0.28 * t).min(1.4);
    let down = -below(d, pick);
    let section = pin.section(pick);
    let mut notes = Vec::new();
    let mut holes = Vec::new();
    let row = (pins, e, -stagger);
    let plastic = long - bare;
    let has_metal = bare > 0.0;
    let (slots, package) = if lying {
        let near = lead.nominal();
        let slots = row_of_pins(o, pick, pin, row, &mut notes, |at| {
            let z = back.pick(pick);
            let line = bent(
                &[[near - at[1] + 0.2, z], [0.0, z], [0.0, down]],
                1.5 * c.pick(pick),
            );
            vec![rod(at, [0.0, 1.0], &line, section)]
        });
        let mut parts = body(plate(
            [-x / 2.0, near, x / 2.0, near + plastic],
            hole.filter(|_| !has_metal)
                .map(|p| ([0.0, near + long - from_end], p.pick(pick))),
            [if has_metal { metal } else { 0.0 }, t],
            false,
        ));
        if has_metal {
            parts.push(part(
                "flange",
                Some(colors::CAN),
                Material::Metal,
                plate(
                    [-x / 2.0, near, x / 2.0, near + long],
                    hole.map(|p| ([0.0, near + long - from_end], p.pick(pick))),
                    [0.0, metal],
                    false,
                ),
            ));
        }
        if let Some(p) = hole {
            holes.push(MountingHole {
                at: [0.0, near + h.nominal() - from_end],
                diameter: p.nominal(),
            });
        }
        let package = Body {
            at: [0.0, near + long / 2.0],
            parts,
            mark: Some([-x / 2.0 + 0.12 * x, near + 0.12 * plastic]),
            ..Body::new([x, long], 0.0, t, PARTS)
        };
        (slots, package)
    } else {
        let z0 = lead.pick(pick);
        // The leads stand `Q` in front of the back of the flange.
        let rear = back.nominal();
        let slots = row_of_pins(o, pick, pin, row, &mut notes, |at| {
            let line = if at[1].abs() < 1e-9 {
                vec![[0.0, down], [0.0, z0 + 0.05]]
            } else {
                let z = 0.4 * z0;
                vec![
                    [0.0, down],
                    [0.0, z],
                    [-at[1], 0.9 * z0],
                    [-at[1], z0 + 0.05],
                ]
            };
            vec![rod(at, [0.0, 1.0], &line, section)]
        });
        let through = hole.map(|p| ([0.0, z0 + long - from_end], p.pick(pick)));
        let mut parts = body(plate(
            [-x / 2.0, z0, x / 2.0, z0 + plastic],
            through.filter(|_| !has_metal),
            [rear - t, rear - if has_metal { metal } else { 0.0 }],
            true,
        ));
        if has_metal {
            parts.push(part(
                "flange",
                Some(colors::CAN),
                Material::Metal,
                plate(
                    [-x / 2.0, z0, x / 2.0, z0 + long],
                    through,
                    [rear - metal, rear],
                    true,
                ),
            ));
        }
        let package = Body {
            at: [0.0, rear - t / 2.0],
            parts,
            ..Body::new([x, t], z0, z0 + long, PARTS)
        };
        (slots, package)
    };
    let (length, high) = if lying {
        (lead.nominal() + h.nominal(), a.maximum())
    } else {
        (a.nominal(), lead.maximum() + h.maximum())
    };
    let [l, b] = if lying {
        [length, w.nominal()]
    } else {
        [w.nominal(), length]
    };
    let stem = format!(
        "{prefix}{}P{}X{}X{}-{{n}}{{f}}",
        hundredths(e),
        hundredths(l),
        hundredths(b),
        hundredths(high)
    );
    Ok(Raw {
        pitch: Some(e),
        holes,
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// A plate with a hole that lies wholly within it.
fn plate(
    [x0, y0, x1, y1]: [f64; 4],
    hole: Option<([f64; 2], f64)>,
    [from, to]: [f64; 2],
    standing: bool,
) -> Shape {
    let inside = |([x, y], d): &([f64; 2], f64)| {
        let r = d / 2.0 + 0.01;
        x - r > x0 && x + r < x1 && y - r > y0 && y + r < y1
    };
    Shape::Plate {
        ring: crate::plan::rect([x0, y0, x1, y1]),
        holes: hole.into_iter().filter(inside).collect(),
        from,
        to,
        standing,
    }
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
    let mut notes = vec!["the case is the third contact, through its screws".to_owned()];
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
            Slot {
                land: plated.land(&id, at, i == 0, o),
                lead: Some(pin.lead(at, pick, false, vec![wire])),
                id,
            }
        })
        .collect();
    let (long, wide) = (e.pick(pick), dia.pick(pick));
    let half = screws.nominal() / 2.0;
    let end = long / 2.0 - half;
    if half <= 0.0 || end <= hole.maximum() / 2.0 || top <= z0 {
        return invalid("the flange E does not reach past the screws Q, or A is not above A1");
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
                standing: false,
            },
        ),
        part(
            "body",
            Some(colors::CAN),
            Material::Metal,
            bar(at(rim), at(top), can.min(wide)),
        ),
    ];
    let package = Body {
        parts,
        outline: Outline::Ring(ring),
        ..Body::new([long, wide], z0, top, PARTS)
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
            })
            .to_vec(),
        ..Raw::new(slots, package, courtyard(o), stem)
    })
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
    if let (Some(e), 2) = (d.get("E"), pins) {
        return rhombic(d, pick, o, prefix, e);
    }
    let (dia, b, a) = (d.need("D")?, d.need("b")?, d.need("A")?);
    let circle = d.need("e")?.nominal();
    let upper = d.or("D1", Dim::basic(0.88 * dia.nominal()));
    let pin = Pin::Round(b);
    let step = std::f64::consts::TAU / pins as f64;
    // The tab is at the top. With few pins it stands between two of them, with many over the last.
    let first = if pins <= 4 { step / 2.0 } else { step };
    let apart = circle * (step / 2.0).sin();
    let mut notes = Vec::new();
    // With many pins the corner of the square first pad points at its neighbours.
    let room = if pins > 4 { 0.86 * apart } else { apart };
    let hole = plated(o, pin, [room; 2], &mut notes);
    let z0 = d.or("A1", Dim::basic(0.4)).pick(pick).max(0.0);
    let (r, top) = (dia.pick(pick) / 2.0, a.pick(pick));
    let down = -below(d, pick);
    let slots = (0..pins)
        .map(|k| {
            let id = (k + 1).to_string();
            let turn = std::f64::consts::FRAC_PI_2 + first + k as f64 * step;
            let (s, c) = turn.sin_cos();
            let at = [circle / 2.0 * c, circle / 2.0 * s];
            let wire = bar(
                [at[0], at[1], down],
                [at[0], at[1], z0 + 0.05],
                b.pick(pick),
            );
            Slot {
                land: hole.land(&id, at, k == 0, o),
                lead: Some(pin.lead(at, pick, false, vec![wire])),
                id,
            }
        })
        .collect();
    let rim = z0 + (0.08 * (top - z0)).min(0.6);
    let mut parts = vec![
        part(
            "flange",
            Some(colors::CAN),
            Material::Metal,
            bar([0.0, 0.0, z0], [0.0, 0.0, rim], 2.0 * r),
        ),
        part(
            "body",
            Some(colors::CAN),
            Material::Metal,
            bar([0.0, 0.0, rim], [0.0, 0.0, top], upper.pick(pick)),
        ),
    ];
    let long = (0.18 * r).max(0.7);
    let half = 0.4;
    parts.push(part(
        "tab",
        Some(colors::CAN),
        Material::Metal,
        block([-half, 0.97 * r, z0], [half, r + long, rim]),
    ));
    let package = Body {
        parts,
        outline: Outline::Circle,
        reach: Some([[-half, 0.0], [half, r + long]]),
        ..Body::new([2.0 * r; 2], z0, top, PARTS)
    };
    let stem = format!(
        "{prefix}{}P{}X{}-{{n}}{{f}}",
        hundredths(circle),
        hundredths(dia.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        pitch: Some(circle),
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

pub(super) fn header(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    [rows, pins]: [usize; 2],
) -> Result<Raw, Error> {
    if !(1..=8).contains(&rows) || pins == 0 {
        return invalid(format!(
            "a header has 1 to 8 rows of pins, not {rows} rows of {pins}"
        ));
    }
    let (e, a) = (d.need("e")?.nominal(), d.need("A")?);
    let b = d.or("b", Dim::basic(header_pin(e)));
    let across = d.get("e1").map_or(e, |v| v.nominal());
    let long = d.or("D", Dim::basic(pins as f64 * e));
    let socket = prefix.starts_with("HDRS");
    let right = prefix.starts_with("HDRRA") || prefix.starts_with("HDRSRA");
    let wide = d.or(
        "E",
        Dim::basic(match (right, socket) {
            (true, true) => SOCKET_HEIGHT * e,
            (true, false) => e,
            _ => rows as f64 * across,
        }),
    );
    let pin = Pin::Square(b);
    let down = -below(d, pick);
    let top = a.pick(pick);
    let (x, y) = (wide.pick(pick), long.pick(pick));
    let mut notes = Vec::new();
    let one = |n: usize, p: f64| if n > 1 { p } else { f64::INFINITY };
    let hole = plated(o, pin, [one(rows, across), one(pins, e)], &mut notes);
    let last = (rows as f64 - 1.0) / 2.0 * across;
    // A right-angle header has its housing beside the rows, with the ends of the pins past it.
    let near = last + d.or("F", Dim::basic(0.6 * e)).nominal();
    let far = if socket {
        near + 0.3 * wide.nominal()
    } else {
        near + wide.nominal() + d.or("L1", Dim::basic(6.0)).nominal()
    };
    // The housing of a socket is at the top, on spacers where the part is higher.
    let own = d.get("A2").map_or(top, |v| v.pick(pick)).min(top);
    let base = if socket && !right { top - own } else { 0.0 };
    let housing = if right || socket {
        top
    } else {
        (d.or("A2", Dim::basic(e)).pick(pick)).min(top)
    };
    let mut slots = Vec::new();
    // A socket is numbered as the header that goes into it, seen from the other side.
    let way = if socket { -1.0 } else { 1.0 };
    for along in along_positions(pins, e) {
        for r in 0..rows {
            let id = (slots.len() + 1).to_string();
            let from = r as f64 * across - last;
            let at = [way * from, -along];
            let shape = if right {
                // The row next to the housing has the lowest pins.
                let layer = (rows - 1 - r) as f64;
                let z = (housing / rows as f64) * (layer + 0.5);
                let line = bent(
                    &[[0.0, down], [0.0, z], [far - from, z]],
                    0.8 * b.pick(pick),
                );
                rod(at, [way, 0.0], &line, pin.section(pick))
            } else {
                rod(
                    at,
                    [1.0, 0.0],
                    &[
                        [0.0, down],
                        [0.0, if socket { base + 0.15 * own } else { top }],
                    ],
                    pin.section(pick),
                )
            };
            // The end in the housing of a socket cannot be seen.
            let shape = tipped(shape, [true, !socket]);
            slots.push(Slot {
                land: hole.land(&id, at, slots.is_empty(), o),
                lead: Some(pin.lead(at, pick, false, vec![shape])),
                id,
            });
        }
    }
    let mut package = boxed(x, y, base, housing);
    if socket {
        let (z0, z1) = (base, housing);
        let openings = if right {
            let layer = |r: usize| (housing / rows as f64) * (r as f64 + 0.5);
            along_positions(pins, e)
                .flat_map(|a| (0..rows).map(move |r| [-a, layer(r)]))
                .collect()
        } else {
            along_positions(pins, e)
                .flat_map(|a| (0..rows).map(move |r| [r as f64 * across - last, -a]))
                .collect()
        };
        let deep = if right { x } else { own };
        package.parts = body(Shape::Socket {
            min: [-x / 2.0, -y / 2.0, z0],
            max: [x / 2.0, y / 2.0, z1],
            front: right.then_some(way),
            openings,
            wide: [0.6 * e.min(across), 1.35 * b.nominal()],
            deep: [0.2 * e, 0.8 * deep],
        });
        package
            .parts
            .extend(spacers(d, [x, y], base, [rows, pins], [across, e])?);
        package.z0 = 0.0;
    }
    if right {
        package.at = [way * (near + x / 2.0), 0.0];
        let at = package.at;
        for p in &mut package.parts {
            p.shape.shift(at);
        }
        let half = (pins as f64 - 1.0) / 2.0 * e + b.maximum() / 2.0;
        let start = -last - b.maximum() / 2.0;
        package.reach = Some(if socket {
            [[-far, -half], [-start, half]]
        } else {
            [[start, -half], [far, half]]
        });
    } else {
        package.z1 = top;
    }
    let pitch = if (across - e).abs() < 0.005 || rows == 1 {
        hundredths(e)
    } else {
        format!("{}X{}", hundredths(across), hundredths(e))
    };
    let stem = format!(
        "{prefix}{{n}}W{}P{pitch}_{rows}X{pins}_{}X{}X{}{{f}}",
        hundredths(b.nominal()),
        hundredths(long.nominal()),
        hundredths(wide.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        pitch: Some(e),
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// The usual side of the square pins of a header with the pitch `e`: 0.64 mm at 2.54 mm.
pub(crate) fn header_pin(e: f64) -> f64 {
    if e > 2.5 {
        0.64
    } else {
        (25.0 * e).round() / 100.0
    }
}

/// Height of the housing of a socket, in pitches.
const SOCKET_HEIGHT: f64 = 3.35;

/// The spacers stacked under the housing of a socket, up to the height `under`: each as high as `A3`
/// or a pitch, with a notch between neighbouring pins on both long sides.
fn spacers(
    d: &Dims,
    [x, y]: [f64; 2],
    under: f64,
    [rows, pins]: [usize; 2],
    [across, e]: [f64; 2],
) -> Result<Vec<Part>, Error> {
    const NAMES: [&str; 8] = [
        "spacer_1", "spacer_2", "spacer_3", "spacer_4", "spacer_5", "spacer_6", "spacer_7",
        "spacer_8",
    ];
    if under < 0.05 {
        return Ok(Vec::new());
    }
    let each = d.or("A3", Dim::basic(e)).nominal();
    let count = (under / each).round().max(1.0);
    if count > NAMES.len() as f64 {
        return invalid(format!(
            "spacers of {each} mm under a housing {under:.2} mm high: at most {} fit",
            NAMES.len()
        ));
    }
    let (hx, hy) = (0.46 * x, 0.49 * y);
    let notch = (0.22 * across).min(0.5 * hx / rows as f64);
    let half = 0.2 * e;
    let gaps: Vec<f64> = (1..pins)
        .map(|k| (k as f64 - pins as f64 / 2.0) * e)
        .collect();
    let mut ring = vec![[-hx, -hy], [hx, -hy]];
    for g in &gaps {
        ring.extend([
            [hx, g - half],
            [hx - notch, g - half],
            [hx - notch, g + half],
            [hx, g + half],
        ]);
    }
    ring.extend([[hx, hy], [-hx, hy]]);
    for g in gaps.iter().rev() {
        ring.extend([
            [-hx, g + half],
            [-hx + notch, g + half],
            [-hx + notch, g - half],
            [-hx, g - half],
        ]);
    }
    let step = under / count;
    // A fine groove shows where one ends and the next begins.
    let seam = 0.05 * step;
    Ok((NAMES.iter().take(count as usize).enumerate())
        .map(|(k, name)| {
            let shape = Shape::Prism {
                ring: ring.clone(),
                z0: k as f64 * step,
                z1: (k + 1) as f64 * step - seam,
            };
            part(name, None, Material::Body, shape)
        })
        .collect())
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
    let slots = vec![Slot {
        id: "1".into(),
        land: hole.land("1", [0.0; 2], false, o),
        lead: Some(pin.lead([0.0; 2], pick, false, vec![wire])),
    }];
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
