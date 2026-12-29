//! Standoffs and spacers that are soldered to a ring around a hole, and blocks with a level thread.
//!
//! The metal is one piece and one pad. It may go into or through the board, where the hole is not
//! plated. The stencil is open over the ring in parts, so that the paste has bars to lie between and
//! its gas a way out.

use super::through::{courtyard, invalid};
use super::{Dims, Options, Raw, Slot, hundredths, land_shape};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::ipc::Density;
use crate::package::{
    Aperture, Body, BodyKind, Bore, Land, LandShape, Lead, Outline, PlateAxis, Seat, Shape, Thread,
};
use crate::solid::Turn;
use crate::spec::MountingHole;
use crate::thread;

/// Coarse pitches of ISO 261 by the diameter of the thread.
const COARSE: [(f64, f64); 11] = [
    (1.0, 0.25),
    (1.2, 0.25),
    (1.4, 0.3),
    (1.6, 0.35),
    (2.0, 0.4),
    (2.5, 0.45),
    (3.0, 0.5),
    (3.5, 0.6),
    (4.0, 0.7),
    (5.0, 0.8),
    (6.0, 1.0),
];

/// Room around the peg in its hole, across.
const PEG_ROOM: f64 = 0.2;
/// The paste is drawn in from the edge of the ring by this much across, and keeps this much from the hole.
const PASTE_IN: f64 = 0.13;
const PASTE_HOLE: f64 = 0.08;
/// Bars between the parts of the stencil, as a share of the outer diameter of the ring.
const BAR: f64 = 0.11;
/// The same, and the clearance to the hole, for a pin so thin that two parts are enough.
const PIN_BAR: f64 = 0.14;
const PIN_CLEAR: f64 = 0.2;
/// A peg up to this share of the body is such a pin.
const PIN: f64 = 0.3;
/// Opening in the middle of a stencil without a hole, as a share of the diameter.
const MIDDLE: f64 = 0.15;
/// Chamfer at the mouth of a plain bore.
const CHAMFER: f64 = 0.2;
/// Least wall between a bore and the outside.
const WALL: f64 = 0.05;
/// Edges of a quarter of the arcs of a paste opening.
const ARC: usize = 10;

/// Which part a prefix names.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Internal,
    External,
    Plain,
}

/// The form of a prefix, and whether its bore lies along the board.
fn form(prefix: &str) -> (Form, bool) {
    let (own, level) = match prefix.strip_suffix("RA") {
        Some(own) => (own, true),
        None => (prefix, false),
    };
    let form = match own {
        "SPC" => Form::Plain,
        "STDE" => Form::External,
        _ => Form::Internal,
    };
    (form, level)
}

pub(super) fn standoff(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    match form(prefix) {
        (Form::External, true) => invalid("a standoff at a right angle has a hole, not a stud"),
        (form, true) => level(d, pick, o, prefix, form),
        (form, false) => upright(d, pick, o, prefix, form),
    }
}

/// The usual margin of a land around the metal, by the density level.
fn toe(o: &Options, [a, b, c]: [f64; 3]) -> f64 {
    match o.ipc.density.unwrap_or_default() {
        Density::A => a,
        Density::B => b,
        Density::C => c,
    }
}

/// The diameter that a name has, and the hole or the screw at its nominal size, from `ends[0]` up.
fn bore(d: &Dims, form: Form, ends: [f64; 2]) -> Result<(Dim, Bore), Error> {
    let across = d.need(if form == Form::Plain { "P" } else { "M" })?;
    let size = across.nominal();
    let pitch = match (form, d.get("e")) {
        (Form::Plain, _) => None,
        (_, Some(e)) => Some(e.nominal()),
        _ => {
            let usual = COARSE.iter().find(|(m, _)| (m - size).abs() < 1e-6);
            let Some((_, pitch)) = usual else {
                return invalid(format!(
                    "a thread of {size} mm has no usual pitch: give it as e"
                ));
            };
            Some(*pitch)
        }
    };
    if size.is_nan() || size <= 0.0 {
        return invalid(format!("a hole or a thread of {size} mm has no size"));
    }
    if let Some(pitch) = pitch.filter(|p| !(*p >= 0.05 && *p <= 0.4 * size)) {
        return invalid(format!(
            "a pitch (e) of {pitch} mm does not suit a thread of {size} mm"
        ));
    }
    let long = ends[1] - ends[0];
    if pitch.is_some_and(|p| long > 200.0 * p) {
        return invalid(format!("a thread {long} mm long has too many turns"));
    }
    let made = Bore {
        base: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
        internal: form != Form::External,
        radius: size / 2.0,
        thread: pitch.map(|pitch| Thread { pitch, depth: None }),
        ends,
        mouths: [None; 2],
        relief: None,
        drawn: false,
    };
    Ok((across, made))
}

/// The radius of the mouth of a hole: a little more than the thread, or than a plain hole.
fn mouth(b: &Bore, most: f64) -> Option<f64> {
    let wide = b.radius + b.thread.map_or(CHAMFER, |t| 0.1 * t.pitch);
    let wide = wide.min(most - WALL);
    // It also has to end before the other end of the hole.
    let least = thread::minor(b);
    (wide > least + 0.02 && wide - least < 0.45 * (b.ends[1] - b.ends[0])).then_some(wide)
}

fn upright(d: &Dims, pick: Pick, o: &Options, prefix: &str, form: Form) -> Result<Raw, Error> {
    let (dia, high) = (d.need("D")?, d.need("A")?);
    let (across, top) = (dia.pick(pick), high.pick(pick));
    // What goes down into the board: a peg, a barrel or a thin pin.
    let peg = match (d.get("D1"), d.get("L")) {
        (Some(peg), Some(long)) if long.nominal() > 0.0 => Some((peg, long)),
        (None, Some(long)) if long.nominal() > 0.0 => {
            return invalid("the row L is the length of a peg, whose diameter D1 is missing");
        }
        _ => None,
    };
    let below = peg.map_or([0.0; 2], |(peg, long)| [peg.pick(pick), long.pick(pick)]);
    if peg.is_some() && !(below[0] > 0.0 && below[0] < across) {
        return invalid(format!(
            "the peg (D1 {} mm) is not thinner than the body (D {dia} mm)",
            below[0]
        ));
    }
    if !(across > 0.0 && top > 0.0) {
        return invalid("the body has no size (D, A)");
    }

    let stud = (form == Form::External)
        .then(|| d.need("L1"))
        .transpose()?
        .map_or(0.0, |v| v.pick(pick));
    let blind = d.get("L2").filter(|_| form == Form::Internal);
    let ends = match (form, blind) {
        (Form::External, _) => [top, top + stud],
        (_, None) => [-below[1], top],
        // The drill goes deeper than the thread, as far as the metal under it allows.
        (_, Some(depth)) => [0.0, depth.nominal()],
    };
    let (size, mut hole) = bore(d, form, ends)?;
    match (form, blind) {
        (Form::External, _) => {
            if stud < size.nominal() / 4.0 || hole.radius > across / 2.0 - WALL {
                return invalid(format!(
                    "a stud of {size} mm, {stud} mm long, does not stand on a body of {dia} mm"
                ));
            }
            let core = thread::minor(&hole);
            hole.mouths[1] = Some(0.95 * core);
            // A groove as wide as that for a short run-out.
            let groove = hole.thread.map_or(0.0, |t| 2.0 * t.pitch);
            hole.relief = (stud > 3.0 * groove).then_some([0.95 * core, groove]);
        }
        (_, None) => {
            let least = if peg.is_some() {
                below[0].min(across)
            } else {
                across
            };
            fits(&hole, least)?;
            hole.mouths[1] = mouth(&hole, across / 2.0);
        }
        (_, Some(depth)) => {
            fits(&hole, across)?;
            let depth = depth.nominal();
            let beyond = hole.thread.map_or(0.0, |t| 0.4 * t.pitch);
            let floor = (top - depth - beyond).max(0.0);
            if depth.is_nan() || depth <= 0.0 || top - depth < 2.0 * WALL {
                return invalid(format!(
                    "a thread {depth} mm deep (L2) goes through a body of {high} mm: leave L2 out"
                ));
            }
            hole.ends = [floor.max(WALL), top];
            hole.thread = hole.thread.map(|t| Thread {
                depth: Some(depth),
                ..t
            });
            hole.mouths[1] = mouth(&hole, across / 2.0);
        }
    }

    // The outside, from the end of the peg up.
    let corner = |z: f64, across: f64| Turn::Line([z, across / 2.0]);
    let mut outline = Vec::new();
    if peg.is_some() {
        outline.extend([corner(-below[1], below[0]), corner(0.0, below[0])]);
    }
    outline.extend([
        corner(0.0, across),
        corner(top, across),
        Turn::Line([top, 0.0]),
    ]);
    let blank = Shape::Turned {
        base: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
        from: [-below[1], 0.0],
        outline,
        skin: None,
        on: None,
    };
    let lead = Lead::Formed {
        side: None,
        seat: Seat {
            center: [0.0; 2],
            size: [across; 2],
            round: true,
        },
        shapes: vec![Shape::Bored {
            blank: Box::new(blank),
            bore: hole,
        }],
    };
    let ring = Ring::of(d, o, dia.nominal(), peg.map(|p| p.0.nominal()))?;
    let slot = Slot {
        id: "1".into(),
        land: ring.land(o),
        lead: Some(lead),
    };
    let body = Body {
        outline: Outline::Circle,
        panels: Some(Vec::new()),
        ..Body::new([across; 2], 0.0, top + stud, BodyKind::Parts)
    };
    let mut stem = format!(
        "{prefix}{}{}D{}H{}",
        if form == Form::Plain { 'P' } else { 'M' },
        hundredths(size.nominal()),
        hundredths(dia.nominal()),
        hundredths(high.nominal()),
    );
    let more = [
        ('L', peg.map(|p| p.1)),
        ('T', blind),
        ('S', d.get("L1").filter(|_| stud > 0.0)),
    ];
    for (letter, row) in more {
        if let Some(row) = row {
            stem.push(letter);
            stem += &hundredths(row.nominal());
        }
    }
    let holes = ring.hole.map(|diameter| MountingHole {
        at: [0.0; 2],
        diameter,
        slot_length: None,
        slot_rotation: 0.0,
    });
    Ok(Raw {
        holes: holes.into_iter().collect(),
        ..Raw::new(vec![slot], body, courtyard(o), stem + "{s}")
    })
}

/// A hole leaves a wall in metal of this diameter.
fn fits(hole: &Bore, across: f64) -> Result<(), Error> {
    if hole.radius > across / 2.0 - WALL {
        return invalid(format!(
            "a hole of {} mm leaves no wall in metal of {across} mm",
            2.0 * hole.radius
        ));
    }
    Ok(())
}

/// The land and the stencil around a hole.
struct Ring {
    /// Diameters of the copper, the inner one absent without a hole.
    outer: f64,
    inner: Option<f64>,
    hole: Option<f64>,
    /// Diameters of the paste, and the width of the bars that part it.
    paste: [f64; 2],
    bar: f64,
    /// Whether it is in two halves rather than four quarters.
    halves: bool,
}

impl Ring {
    fn of(d: &Dims, o: &Options, across: f64, peg: Option<f64>) -> Result<Self, Error> {
        let get = |s: &str| d.get(s).map(|v| v.nominal());
        // The rows are those of a drawing, which are for the density level B.
        let outer = get("Z").map_or_else(
            || across + 2.0 * toe(o, [0.7, 0.5, 0.35]),
            |z| z + 2.0 * toe(o, [0.15, 0.0, -0.15]),
        );
        let hole = peg.map(|peg| get("Dh").unwrap_or(peg + PEG_ROOM));
        let inner = hole.map(|hole| get("G").unwrap_or(hole));
        let halves = peg.is_some_and(|peg| peg < PIN * across);
        let grown = get("Z").map_or(0.0, |z| outer - z);
        let margin = 2.0 * o.paste_margin;
        let paste = [
            get("Gp").unwrap_or(match inner {
                Some(inner) if halves => inner + PIN_CLEAR,
                Some(inner) => inner + PASTE_HOLE,
                None => MIDDLE * outer,
            }) - margin,
            get("Zp").map_or(outer - PASTE_IN, |zp| zp + grown) + margin,
        ];
        let share = if halves { PIN_BAR } else { BAR };
        let bar = get("g").unwrap_or_else(|| (share * outer * 100.0).round() / 100.0);
        let made = Self {
            outer,
            inner,
            hole,
            paste,
            bar,
            halves,
        };
        made.check(peg)?;
        Ok(made)
    }

    fn check(&self, peg: Option<f64>) -> Result<(), Error> {
        if let (Some(peg), Some(hole)) = (peg, self.hole)
            && hole <= peg
        {
            return invalid(format!(
                "the hole (Dh {hole} mm) does not let the peg (D1 {peg} mm) in"
            ));
        }
        if let (Some(inner), Some(hole)) = (self.inner, self.hole)
            && (inner < hole - 1e-9 || inner > self.outer - 0.1)
        {
            return invalid(format!(
                "a ring from {inner} mm (G) to {} mm (Z) does not go around a hole of {hole} mm",
                self.outer
            ));
        }
        let [from, to] = self.paste;
        if !(from >= self.inner.unwrap_or(0.0) && to <= self.outer && to - from > 0.1) {
            return invalid(format!(
                "paste from {from:.3} mm (Gp) to {to:.3} mm (Zp) does not lie on a ring from {} mm to \
                 {} mm",
                self.inner.unwrap_or(0.0),
                self.outer
            ));
        }
        // The bars leave a part of the ring at its inner edge.
        if !(self.bar > 0.0 && self.bar < 0.45 * to) {
            return invalid(format!(
                "bars of {} mm (g) leave too little of the paste",
                self.bar
            ));
        }
        Ok(())
    }

    fn land(&self, o: &Options) -> Land {
        Land {
            number: "1".into(),
            center: [0.0; 2],
            size: [self.outer; 2],
            rotation: 0.0,
            shape: match self.inner {
                Some(inner) => LandShape::Ring(inner),
                None => LandShape::Circle,
            },
            drill: None,
            slot: None,
            paste: Some(self.openings()),
            paste_margin: o.paste_margin,
            mask: None,
            mask_margin: None,
            side: None,
        }
    }

    /// The parts of the stencil's ring between the bars.
    fn openings(&self) -> Vec<Aperture> {
        let [inner, outer] = self.paste.map(|v| v / 2.0);
        let bar = self.bar / 2.0;
        // The first one, about the X axis or in the first quarter.
        let arc = |r: f64, around: bool| -> Vec<[f64; 2]> {
            let least = (bar / r).min(1.0).asin();
            let (from, to) = if self.halves {
                (
                    least - std::f64::consts::FRAC_PI_2,
                    std::f64::consts::FRAC_PI_2 - least,
                )
            } else {
                (least, std::f64::consts::FRAC_PI_2 - least)
            };
            let steps = if self.halves { 2 * ARC } else { ARC };
            // Edges around an opening stay outside of its circle, and those in the circle inside.
            let half_step = (to - from) / (2 * steps) as f64;
            let r = if around { r / half_step.cos() } else { r };
            (0..=steps)
                .map(|k| {
                    let (sin, cos) = (from + (to - from) * k as f64 / steps as f64).sin_cos();
                    [r * cos, r * sin]
                })
                .collect()
        };
        let mut ring = arc(outer, false);
        // Bars that are wider than the opening in the middle meet there.
        let meet = if self.halves {
            inner <= bar
        } else {
            inner <= std::f64::consts::SQRT_2 * bar
        };
        match (meet, self.halves) {
            (true, false) => ring.push([bar; 2]),
            (true, true) => {}
            _ => ring.extend(arc(inner, true).into_iter().rev()),
        }
        let middle = f64::midpoint(inner.max(bar), outer);
        // Half of a square that is in the ring and clear of the bars.
        let (center, half) = if self.halves {
            ([middle, 0.0], 0.4 * (outer - inner.max(bar)))
        } else {
            let at = middle * std::f64::consts::FRAC_1_SQRT_2;
            let room = 0.28 * (outer - inner.max(bar));
            ([at; 2], room.min(0.9 * (at - bar)))
        };
        let turns = if self.halves { 2 } else { 4 };
        (0..turns)
            .map(|k| {
                let turned = |[x, y]: [f64; 2]| match k * 4 / turns {
                    0 => [x, y],
                    1 => [-y, x],
                    2 => [-x, -y],
                    _ => [y, -x],
                };
                let at = turned(center);
                let shape = ring.iter().map(|p| {
                    let p = turned(*p);
                    [p[0] - at[0], p[1] - at[1]]
                });
                Aperture {
                    center: at,
                    size: [2.0 * half; 2],
                    shape: LandShape::Polygon(shape.collect()),
                }
            })
            .collect()
    }
}

/// A block on its side, with the bore along X.
fn level(d: &Dims, pick: Pick, o: &Options, prefix: &str, form: Form) -> Result<Raw, Error> {
    let (long, wide, high) = (d.need("E")?, d.need("D")?, d.need("A")?);
    let [x, y, top] = [long, wide, high].map(|v| v.pick(pick));
    let axis = d.need("Q")?.nominal();
    // The ends are cut away under the block, so that solder does not climb to the bore.
    let step = [d.get("L3"), d.get("A1")].map(|v| v.map_or(0.0, |v| v.nominal()));
    let (size, mut hole) = bore(d, form, [-x / 2.0, x / 2.0])?;
    if step.iter().any(|v| *v < 0.0) || 2.0 * step[0] > x - 0.5 {
        return invalid("the steps under the ends (L3, A1) leave no foot");
    }
    let room = (top - axis).min(axis - step[1]).min(y / 2.0);
    fits(&hole, 2.0 * room)?;
    hole.base = [0.0, 0.0, axis];
    hole.axis = [1.0, 0.0, 0.0];
    hole.mouths = [mouth(&hole, room); 2];
    let (half, foot) = (x / 2.0, x / 2.0 - step[0]);
    let ring = if step.iter().all(|v| *v > 0.0) {
        vec![
            [-foot, 0.0],
            [foot, 0.0],
            [foot, step[1]],
            [half, step[1]],
            [half, top],
            [-half, top],
            [-half, step[1]],
            [-foot, step[1]],
        ]
    } else {
        crate::plan::rect([-half, 0.0, half, top])
    };
    let blank = Shape::Plate {
        ring,
        holes: Vec::new(),
        from: -y / 2.0,
        to: y / 2.0,
        facing: PlateAxis::Front,
    };
    let lead = Lead::Formed {
        side: None,
        seat: Seat {
            center: [0.0; 2],
            size: [2.0 * foot, y],
            round: false,
        },
        shapes: vec![Shape::Bored {
            blank: Box::new(blank),
            bore: hole,
        }],
    };
    // Four lands under it, which the gaps between them hold level.
    let gap = d.get("g").map_or(0.25, |g| g.nominal());
    let reach = 0.075 + toe(o, [0.1, 0.0, -0.05]);
    let outer = [2.0 * foot, wide.nominal()].map(|v| v + 2.0 * reach);
    let each = outer.map(|v| (v - gap) / 2.0);
    if !(gap > 0.0 && each[0] > 0.2 && each[1] > 0.2) {
        return invalid(format!(
            "a gap of {gap} mm (g) leaves no lands under the block"
        ));
    }
    let at = each.map(|v| f64::midpoint(v, gap));
    let mut lead = Some(lead);
    let slots = [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0]];
    let slots = (1..).zip(slots).map(|(i, [sx, sy])| Slot {
        id: i.to_string(),
        land: Land {
            number: "1".into(),
            center: [sx * at[0], sy * at[1]],
            size: each,
            rotation: 0.0,
            shape: land_shape(o),
            drill: None,
            slot: None,
            paste: None,
            paste_margin: o.paste_margin - LEVEL_PASTE,
            mask: None,
            mask_margin: None,
            side: None,
        },
        lead: lead.take(),
    });
    let body = Body {
        panels: Some(Vec::new()),
        ..Body::new([x, y], 0.0, top, BodyKind::Parts)
    };
    let stem = format!(
        "{prefix}{}{}X{}Y{}H{}{{s}}",
        if form == Form::Plain { 'P' } else { 'M' },
        hundredths(size.nominal()),
        hundredths(long.nominal()),
        hundredths(wide.nominal()),
        hundredths(high.nominal()),
    );
    Ok(Raw::new(slots.collect(), body, courtyard(o), stem))
}

/// How much smaller than its land the paste under a block is, at each side.
const LEVEL_PASTE: f64 = 0.1;
