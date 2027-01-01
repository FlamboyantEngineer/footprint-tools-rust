//! What is inside a molded package: the lead frame and the die. Parts without a die are in `passive`.
//!
//! Outline drawings do not show it, so all of it is an estimate from the package around it, but for
//! the size and the place of the die that a spec gives.

use std::collections::BTreeSet;

use ecad_model::Diagnostic;

use crate::area::Area;
use crate::boolean::{cut, join, touch};
use crate::model::{colors, lead_start, shape_solid};
use crate::package::{Body, BodyKind, Lead, Package, Section, Shape, Side};
use crate::solid::{Material, P3, Solid};
use crate::spec::{Contact, Family, Inside};
use crate::{Error, codes};

mod can;
mod carrier;
mod clips;
mod contacts;
mod crystal;
mod drawn;
mod dual;
mod flange;
mod hollow;
mod passive;
mod threads;

/// The solids of [`build`] that belong to no pin.
pub(crate) const NAMES: [&str; 8] = [
    PADDLE, TIE_BAR, DIE, RESISTIVE, PELLET, INSULATOR, QUARTZ, MOUNT,
];
const PADDLE: &str = "paddle";
const TIE_BAR: &str = "tie_bar";
pub(crate) const DIE: &str = "die";
/// The film of a chip resistor.
pub(crate) const RESISTIVE: &str = "resistive";

/// A ring of ceramic around a lead in the wall of a metal case.
pub(crate) const INSULATOR: &str = "insulator";

/// The plate of a crystal or an oscillator, and what it lies on.
pub(crate) const QUARTZ: &str = "quartz";
const MOUNT: &str = "mount";

/// What a socket has inside. Its solids have the names of their pins.
const CONTACT: &str = "contact";

/// What a standoff has drawn in detail. Its solid has the name of its pin.
const THREAD: &str = "thread";

/// The block of a tantalum capacitor.
pub(crate) const PELLET: &str = "pellet";

/// Whether a solid is the working part of the package, which its body is hollow for.
pub(crate) fn is_core(s: &Solid) -> bool {
    [DIE, RESISTIVE, PELLET, QUARTZ].contains(&s.name.as_str())
}

/// Share of an exposed pad, or of a lead that carries the die, that the usual die covers each way.
const ON_PAD: f64 = 0.7;
/// Share of the body that the usual die covers each way without such a pad.
const IN_BODY: f64 = 0.45;
/// Share of the body, each way, that a contact under it covers at least to carry the die.
const LEAST_PAD: f64 = 0.2;
/// Thickness of a die, ground to the usual one, mm.
const DIE_THICKNESS: f64 = 0.25;
/// Least mold compound around the die, mm.
const WALL: f64 = 0.1;
/// Between a paddle and the lead fingers over it, mm.
const DOWNSET: f64 = 0.02;
/// Between the metal under the die and the fingers, as a share of the shorter side of the body, and
/// the most of it, mm: the bond wires go over it.
const GAP: f64 = 0.05;
const MOST_GAP: f64 = 1.0;
/// Least share of its thickness that a flat lead reaches into the body to go on there as it is.
const LEAST_INTO: f64 = 0.25;
/// Shortest finger that is drawn, mm.
const LEAST_FINGER: f64 = 0.05;

/// Whether a model has more than its outside: a [core](is_core), the contacts of a socket, or the turns of
/// a thread.
pub(crate) fn is_drawn(pkg: &Package, all: &[Solid]) -> bool {
    all.iter().any(is_core) || contacts::drawn(pkg, all) || threads::drawn(pkg, all)
}

/// Whether a body is plastic with its die on the metal that it shows.
pub(crate) fn on_flange(body: &Body) -> bool {
    flange::plate(body).is_some()
}

impl Family {
    /// The name of the solids in a model of this family that its body is hollow for: `die`, or
    /// `resistive` for the element of a chip resistor, `pellet` for that of a tantalum capacitor, or
    /// `quartz` for that of a crystal. A socket for a pin header has none, and gives `contact`, and so has a
    /// standoff, which gives `thread`.
    pub fn core_name(&self) -> &'static str {
        if self.resistive() {
            RESISTIVE
        } else if self.has_pellet() {
            PELLET
        } else if crystal::is_quartz(self) {
            QUARTZ
        } else if matches!(self, Family::Header { .. }) {
            CONTACT
        } else if matches!(self, Family::Standoff { .. }) {
            THREAD
        } else {
            DIE
        }
    }

    /// Whether [`Spec::inside`](crate::spec::Spec::inside) draws something in a `body` of this family:
    /// one of mold compound over a lead frame or a substrate, or a [resistor chip](Self::resistive),
    /// or a socket for a pin header.
    pub fn takes_inside(&self, body: &Body) -> bool {
        if crystal::holder(self, body).is_some() {
            return true;
        }
        match self {
            Family::Flange { prefix, pins, .. } if prefix.starts_with("BR") => {
                return *pins == 4 && clips::bridge_body(body);
            }
            Family::Flange { .. } => {
                return on_flange(body)
                    || hollow::is_case(body)
                    || flange::full_pack(body).is_some();
            }
            Family::SingleInLine { .. } => return !self.passive(),
            Family::RoundCan { .. } => return can::is_can(body),
            Family::Header { .. } => return contacts::is_socket(body),
            Family::Standoff { prefix } => return !prefix.starts_with("SPC"),
            Family::ChipCarrier { .. } if carrier::is_lidded(body) => return true,
            Family::Bga { .. } | Family::GridArray { .. }
                if matches!(
                    body.kind,
                    BodyKind::Ceramic { .. } | BodyKind::Covered { .. }
                ) =>
            {
                return true;
            }
            _ if self.passive() => return self.resistive() || self.has_pellet(),
            _ if self.has_drawn_die() => return drawn::has_die(self, body),
            _ => {}
        }
        // The case of these is ceramic, and an open frame or a can is no case around a die.
        if let Family::DualInLine { prefix, .. } = self {
            let is = |names: &[&str]| names.iter().any(|p| prefix.starts_with(p));
            if is(&["CDIP", "DIPC"]) || is(&["DIPS", "OSC"]) {
                return is(&["CDIP", "DIPC"]);
            }
        }
        let molded = match body.kind {
            BodyKind::Molded { .. } | BodyKind::Capped { .. } | BodyKind::Bga { .. } => true,
            BodyKind::Chip { .. }
            | BodyKind::Ceramic { .. }
            | BodyKind::Covered { .. }
            | BodyKind::Parts => false,
        };
        let framed = match self {
            // Flat packs and oscillators are cases of ceramic or metal.
            Family::SmallOutline { prefix, .. }
            | Family::ChipCarrier { prefix, .. }
            | Family::MoldedFlat { prefix }
            | Family::Dfn { prefix, .. } => {
                let others = ["CFP", "OSC", "XTAL"];
                !others.iter().any(|p| prefix.starts_with(p))
            }
            // Its leads are not known, but the pads of one without leads are.
            Family::Custom { prefix } => ["QFN", "SON", "DFN"].iter().any(|p| prefix.contains(p)),
            Family::GullWingDual { .. }
            | Family::GullWingQuad { .. }
            | Family::NoLeadDual { .. }
            | Family::NoLeadQuad { .. }
            | Family::DualInLine { .. }
            | Family::Tab { .. }
            | Family::GridArray { .. }
            | Family::Bga { .. } => true,
            _ => false,
        };
        molded && framed
    }
}

impl Area {
    /// Size of the usual die at a place of this area: as much of `most` as fits around it, in steps
    /// of 10 um.
    fn usual(self, at: [f64; 2], most: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|k| {
            let half = (at[k] - self.lo[k]).min(self.hi[k] - at[k]).max(0.0);
            let most = most[k].min(2.0 * half);
            ((most * 100.0).floor() / 100.0).max(most.min(0.01))
        })
    }

    /// Whether a rectangle that is turned lies over part of it: no line along a side of either
    /// has them apart.
    fn crossed_by(self, ring: &[[f64; 2]; 4]) -> bool {
        let own = self.ring();
        let [p, q, r, _] = *ring;
        let ways = [
            [1.0, 0.0],
            [0.0, 1.0],
            [q[0] - p[0], q[1] - p[1]],
            [r[0] - q[0], r[1] - q[1]],
        ];
        let span = |points: &[[f64; 2]], way: [f64; 2]| {
            let on = points.iter().map(|p| p[0] * way[0] + p[1] * way[1]);
            on.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], v| {
                [lo.min(v), hi.max(v)]
            })
        };
        ways.into_iter().all(|way| {
            let ([a, b], [c, d]) = (span(&own, way), span(ring, way));
            a < d && c < b
        })
    }

    /// How far it reaches out to a side from the origin.
    fn reach(self, side: Side) -> f64 {
        match side {
            Side::Left => -self.lo[0],
            Side::Bottom => -self.lo[1],
            Side::Right => self.hi[0],
            Side::Top => self.hi[1],
        }
    }

    /// Its extent along a side.
    fn along(self, side: Side) -> [f64; 2] {
        let a = side.along();
        let ends = [self.lo, self.hi].map(|p| p[0] * a[0] + p[1] * a[1]);
        [ends[0].min(ends[1]), ends[0].max(ends[1])]
    }

    fn solid(
        self,
        name: &str,
        color: crate::solid::Rgba,
        material: Material,
        z: [f64; 2],
    ) -> Solid {
        let at = |p: [f64; 2], z: f64| -> P3 { [p[0], p[1], z] };
        Solid::cuboid(name, color, material, at(self.lo, z[0]), at(self.hi, z[1]))
    }
}

/// Where a lead goes on inside the body.
#[derive(Debug, Clone, Copy)]
struct Entry<'a> {
    number: &'a str,
    side: Side,
    along: f64,
    width: f64,
    /// Bottom and top.
    z: [f64; 2],
    /// Distance from the origin to where the metal of the lead ends.
    end: f64,
}

/// Where a lead goes on inside the body; `None` for a contact under it.
fn entry<'a>(number: &'a str, lead: &Lead, body: Area, own: &Body) -> Option<Entry<'a>> {
    let made = |side, along, width, z: f64, thickness: f64, end| Entry {
        number,
        side,
        along,
        width,
        z: [
            (z - thickness / 2.0).max(own.z0 + 0.01),
            z + thickness / 2.0,
        ],
        end,
    };
    match lead {
        Lead::GullWing {
            side,
            along,
            width,
            thickness,
            exit_z,
            edge,
            ..
        } => Some(made(
            *side,
            *along,
            *width,
            *exit_z,
            *thickness,
            lead_start(*edge),
        )),
        Lead::Flat {
            side,
            along,
            width,
            tip,
            foot,
            thickness,
            edge,
            ..
        } => {
            let end = own.flat_end(*edge, *tip, *foot);
            if let Some([end, low]) = own.flat_post(lead) {
                let z = low + thickness / 2.0;
                return Some(made(*side, *along, *width, z, *thickness, end));
            }
            let z = thickness / 2.0;
            Some(made(*side, *along, *width, z, *thickness, end))
        }
        Lead::Formed { shapes, .. } => shapes.iter().find_map(|s| {
            let Shape::Rod {
                path,
                section: Section::Flat { width, thickness },
                ..
            } = s
            else {
                return None;
            };
            // The level end of its line that is inside the body.
            let ends = [
                path.first().zip(path.get(1)),
                path.last().zip(path.iter().rev().nth(1)),
            ];
            ends.into_iter().flatten().find_map(|(p, next)| {
                let out = [next[0] - p[0], next[1] - p[1]];
                let side = [Side::Left, Side::Bottom, Side::Right, Side::Top]
                    .into_iter()
                    .find(|s| {
                        let o = s.out();
                        out[0] * o[0] + out[1] * o[1] > 1e-6
                    })?;
                let at = Area::under(*p, *p);
                if (next[2] - p[2]).abs() > 1e-6 || !body.holds(at) {
                    return None;
                }
                let (o, a) = (side.out(), side.along());
                let along = p[0] * a[0] + p[1] * a[1];
                let end = p[0] * o[0] + p[1] * o[1];
                Some(made(side, along, *width, p[2], *thickness, end))
            })
        }),
        Lead::EndCap { .. }
        | Lead::NoLead { .. }
        | Lead::Ball { .. }
        | Lead::Box { .. }
        | Lead::Prism { .. } => None,
    }
}

impl Body {
    /// Where a flat lead that reaches hardly above the underside of the body goes up into it: the
    /// distance of its inner face from the origin, and the height from which it goes on inwards.
    fn flat_post(&self, lead: &Lead) -> Option<[f64; 2]> {
        let Lead::Flat {
            tip,
            foot,
            thickness,
            edge,
            ..
        } = lead
        else {
            return None;
        };
        if thickness - self.z0 >= LEAST_INTO * thickness {
            return None;
        }
        let end = if self.z0 > *thickness {
            // In the part of the lead that goes up to a body over it.
            (tip.min(edge - self.inset_below()) - thickness).max(0.0)
        } else {
            self.flat_end(*edge, *tip, *foot)
        };
        Some([end, self.z0 + 0.01])
    }
}

/// What goes up into the body from the flat leads that end at its underside.
fn posts(pkg: &Package) -> Vec<Solid> {
    let post = |(number, lead): (&str, &Lead)| {
        let Lead::Flat {
            side,
            along,
            width,
            thickness,
            ..
        } = lead
        else {
            return None;
        };
        let [end, low] = pkg.body.flat_post(lead)?;
        let area = Area::between(
            side.at(end, along - width / 2.0),
            side.at(end + thickness, along + width / 2.0),
        );
        let name = format!("pin_{number}");
        let z = [thickness / 2.0, low + thickness];
        Some(area.solid(&name, colors::LEADFRAME, Material::Metal, z))
    };
    pkg.leads().filter_map(post).collect()
}

/// The terminals of a no-lead package in plan, with their sides.
fn terminals(pkg: &Package) -> Vec<(Side, Area)> {
    let areas = pkg.leads().filter_map(|(_, lead)| match lead {
        Lead::NoLead {
            side,
            along,
            width,
            length,
            edge,
            ..
        } => {
            let at = side.at(edge - length / 2.0, *along);
            let size = side.size(length.abs(), width.abs());
            Some((*side, Area::about(at, size)))
        }
        _ => None,
    });
    areas.collect()
}

/// A contact that is a plate under the body.
struct Plate {
    /// Its plan, counter-clockwise, and what that covers.
    ring: Vec<[f64; 2]>,
    whole: Area,
    /// What it covers without a tongue at a side, such as that to the middle lead of a SOT-89.
    area: Area,
    top: f64,
}

/// The contact as a plate under the body, when it is one.
fn plate(lead: &Lead) -> Option<Plate> {
    let flat = |ring: &Vec<[f64; 2]>, top: f64| {
        let whole = Area::around(ring)?;
        // As long as its two sides along X.
        let sides = ring.iter().filter(|p| {
            let off = (p[1] - whole.lo[1]).min(whole.hi[1] - p[1]);
            off < 0.25 * whole.size()[1]
        });
        let area = Area::around(sides)?;
        Some(Plate {
            ring: ring.clone(),
            whole,
            area,
            top,
        })
    };
    match lead {
        Lead::Box { min, max } => {
            let area = Area::under(*min, *max);
            Some(Plate {
                ring: area.ring(),
                whole: area,
                area,
                top: max[2],
            })
        }
        Lead::Prism { ring, z1, .. } => flat(ring, *z1),
        Lead::Formed { shapes, .. } => match shapes.as_slice() {
            [Shape::Prism { ring, z1, .. }] => flat(ring, *z1),
            _ => None,
        },
        _ => None,
    }
}

/// The lead that the die sits on: the only one of its side, where the other side has more, as on a
/// SOT-23 or SOT-223, or the first of two.
fn carrier<'a>(entries: &[Entry<'a>]) -> Option<Entry<'a>> {
    let on = |side: Side| entries.iter().filter(|e| e.side == side).count();
    let quad = [Side::Bottom, Side::Top].iter().any(|s| on(*s) > 0);
    let single = entries.iter().find(|e| on(e.side) == 1)?;
    (!quad && entries.len() < 8).then_some(*single)
}

/// The terminal of a small no-lead package that carries the die, as far as it goes on in the body.
struct Ledge {
    /// The name of its solids.
    name: String,
    area: Area,
    z: [f64; 2],
}

/// The ledge from the terminal that is alone on its side, or else from the first, towards the others,
/// etched to half the thickness of the terminal from below.
fn ledge(pkg: &Package, room: Area, gap: f64) -> Option<Ledge> {
    let under = pkg.leads().filter_map(|(n, lead)| {
        let shown = match lead {
            Lead::Box { .. } => plate(lead)?,
            Lead::Formed { shapes, .. } => match shapes.first()? {
                Shape::Prism { ring, z0, z1 } => plate(&Lead::Prism {
                    ring: ring.clone(),
                    z0: *z0,
                    z1: *z1,
                })?,
                _ => return None,
            },
            _ => return None,
        };
        Some((n, shown))
    });
    let under: Vec<(&str, Plate)> = under.collect();
    let middle = pkg.body.at[0];
    let right = |p: &Plate| p.whole.center()[0] > middle;
    let on = |side: bool| under.iter().filter(|(_, p)| right(p) == side).count();
    let alone = under.iter().find(|(_, p)| on(right(p)) == 1);
    let (name, own) = alone.or(under.first())?;
    let side = right(own);
    let mut area = own.whole;
    // The others are on the far side, or beside it.
    let others = || under.iter().filter(|(_, p)| right(p) != side);
    if side {
        let far = others().map(|(_, p)| p.whole.hi[0]).reduce(f64::max)?;
        area.lo[0] = area.lo[0].min(far + gap);
    } else {
        let far = others().map(|(_, p)| p.whole.lo[0]).reduce(f64::min)?;
        area.hi[0] = area.hi[0].max(far - gap);
    }
    let bottom = pkg.body.z0;
    Some(Ledge {
        name: format!("pin_{name}"),
        area: area.within(room),
        z: [f64::midpoint(bottom, own.top), own.top],
    })
}

/// What the die lies on.
struct Support {
    /// The metal under it, or the die itself on a substrate.
    area: Area,
    /// Height that the die starts from.
    top: f64,
}

/// The error of a die that does not fit.
fn unfit(what: &str, die: Area, room: Area) -> Error {
    let ([w, l], [cx, cy]) = (die.size(), die.center());
    let ([x, y], [mx, my]) = (room.size(), room.center());
    Error::Invalid(format!(
        "the {what} of {w:.3} x {l:.3} mm at {cx:.3}, {cy:.3} does not fit into the body, which has \
         room for {x:.3} x {y:.3} mm around {mx:.3}, {my:.3}"
    ))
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

/// The die as asked for. The usual one is at `at`, and as much of `most` as fits there.
fn die_in(room: Area, asked: &Inside, at: [f64; 2], most: [f64; 2]) -> Result<Area, Error> {
    let at = asked.die_at.unwrap_or(at);
    let size = asked.die.unwrap_or_else(|| room.usual(at, most));
    held(DIE, Area::about(at, size), room)
}

/// The least distance between places along a side.
fn spacing(places: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut sorted: Vec<f64> = places.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    let apart = sorted.iter().zip(sorted.iter().skip(1)).map(|(a, b)| b - a);
    apart.reduce(f64::min)
}

/// Takes spaces from the solids with some names.
fn hollow_out(all: &mut [Solid], names: &[&str], spaces: &[&Solid]) {
    for s in all.iter_mut().filter(|s| names.contains(&s.name.as_str())) {
        if let Some(left) = cut(s, spaces) {
            *s = left;
        }
    }
}

/// Thickness of the die, where there is room for `most`.
fn thickness(asked: &Inside, most: f64) -> Result<f64, Error> {
    let thick = asked.die_thickness.unwrap_or(DIE_THICKNESS.min(0.5 * most));
    if thick > most || thick <= 0.0 {
        return Err(Error::Invalid(format!(
            "the die is {thick:.3} mm thick, and the body has room for {:.3} mm over what it lies on",
            most.max(0.0)
        )));
    }
    Ok(thick)
}

/// Adds to the solids of a model what is inside the package, and makes room for it in the body. The
/// diagnostics are notes for the author of the spec.
///
/// # Errors
/// When a die, or what a passive part has instead, of which `asked` gives a size or the place does
/// not fit. One of the usual size is left out then.
pub(crate) fn add(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> Result<Vec<Diagnostic>, Error> {
    let note = |text: String| Diagnostic::warning(codes::INSIDE, text);
    // The usual sizes are an estimate, which does not fit into every package. That is no error of
    // the author, who gave none of them.
    let given = asked.die.is_some() || asked.die_at.is_some() || asked.die_thickness.is_some();
    let whole = (!given).then(|| all.clone());
    let mut notes = match (parts(asked, family, pkg, all), whole) {
        (Err(Error::Invalid(_)), Some(whole)) => {
            *all = whole;
            vec![Diagnostic::warning(
                codes::NO_ROOM_INSIDE,
                "inside: the package has no room for the usual die, so nothing is drawn in it",
            )]
        }
        (made, _) => made?.into_iter().map(note).collect(),
    };
    let socket = matches!(family, Family::Header { .. }) && contacts::is_socket(&pkg.body);
    if asked.contact != Contact::default() && !socket {
        let text = "inside: only a socket for a pin header has a contact to simplify";
        notes.push(note(text.into()));
    }
    Ok(notes)
}

/// Does what [`add`] says, each package in its own way.
///
/// # Errors
/// When the die, or what a passive part has instead, does not fit.
fn parts(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> Result<Vec<String>, Error> {
    if matches!(family, Family::Standoff { .. }) {
        return Ok(threads::draw(pkg, all).into_iter().collect());
    }
    if family.passive() && !family.has_pellet() {
        return Ok(passive::fit(asked, family, pkg, all)?.into_iter().collect());
    }
    if family.has_drawn_die() && family.takes_inside(&pkg.body) {
        return Ok(drawn::sort(asked, family, pkg, all).into_iter().collect());
    }
    if crystal::holder(family, &pkg.body).is_some() {
        let (solids, note) = crystal::build(asked, family, pkg, all)?;
        let failed = fit(all, solids, asked.leadframe);
        return Ok(note.into_iter().chain(failed).collect());
    }
    if matches!(family, Family::Header { .. }) && family.takes_inside(&pkg.body) {
        let (solids, note) = contacts::build(asked, pkg, all);
        let failed = fit(all, solids, asked.leadframe);
        return Ok(note.into_iter().chain(failed).collect());
    }
    let grid = matches!(family, Family::Bga { .. } | Family::GridArray { .. });
    let own = if family.takes_inside(&pkg.body) && hollow::is_case(&pkg.body) {
        Some(hollow::case(asked, pkg, all)?)
    } else if matches!(family, Family::RoundCan { .. }) && can::is_can(&pkg.body) {
        Some(can::build(asked, pkg, all)?)
    } else if matches!(family, Family::ChipCarrier { .. }) && carrier::is_lidded(&pkg.body) {
        Some(carrier::build(asked, pkg, all)?)
    } else if grid && matches!(pkg.body.kind, BodyKind::Ceramic { .. }) {
        Some(hollow::board(asked, &pkg.body, all)?)
    } else if grid && let BodyKind::Covered { substrate, cover } = pkg.body.kind {
        Some(hollow::under_cover(
            asked, &pkg.body, substrate, &cover, all,
        )?)
    } else if family.takes_inside(&pkg.body) && dual::is_dip(family, pkg) {
        Some(dual::build(asked, pkg, all)?)
    } else {
        None
    };
    if let Some(solids) = own {
        return Ok(fit(all, solids, asked.leadframe).into_iter().collect());
    }
    let (mut solids, note) = build(asked, family, pkg)?;
    if asked.leadframe && !solids.is_empty() {
        solids.extend(posts(pkg));
        if matches!(family, Family::Flange { .. }) {
            flange::clear(pkg, &solids, all);
        }
    }
    let failed = fit(all, solids, asked.leadframe);
    Ok(note.into_iter().chain(failed).collect())
}

/// Builds the lead frame and the die; the text is a note for the author of the spec.
///
/// # Errors
/// When the die does not fit into the body.
fn build(
    asked: &Inside,
    family: &Family,
    pkg: &Package,
) -> Result<(Vec<Solid>, Option<String>), Error> {
    let b = &pkg.body;
    if !family.takes_inside(b) {
        let note =
            "inside is not used by this family: it has no lead frame or die in mold compound";
        return Ok((Vec::new(), Some(note.into())));
    }
    match family {
        Family::Flange { prefix, .. } if prefix.starts_with("BR") => {
            let note = asked.die_at.is_some().then(|| {
                "inside: the four dies of a bridge have their places on its frame".to_owned()
            });
            return Ok((clips::bridge(asked, pkg)?, note));
        }
        Family::Flange { .. } => {
            if let Some(plate) = flange::plate(b) {
                return Ok((flange::build(asked, plate, None, pkg)?, None));
            }
            if let Some(pack) = flange::full_pack(b) {
                return Ok((
                    flange::build(asked, &pack.plate, Some(pack.end), pkg)?,
                    None,
                ));
            }
        }
        Family::SingleInLine { .. } => return Ok((flange::upright(asked, pkg)?, None)),
        _ => {}
    }
    let outline = Area::about(b.at, [b.x, b.y]);
    let short = b.x.min(b.y);
    let height = b.z1 - b.z0;
    // Small packages have thinner walls and finer frames.
    let wall = WALL.min(0.05 * short).min(0.1 * height);
    let gap = (GAP * short).min(MOST_GAP);
    let room = outline.grown(-wall - b.inset());

    let entries: Vec<Entry> = (pkg.leads())
        .filter_map(|(n, l)| entry(n, l, outline, b))
        .collect();
    if family.has_pellet() {
        return Ok((clips::pellet(asked, pkg, &entries)?, None));
    }
    let pad = (pkg.leads())
        .filter_map(|(_, l)| plate(l))
        .map(|p| Plate {
            area: p.area.within(outline),
            ..p
        })
        .filter(|p| {
            let size = p.area.within(room).size();
            size[0] > LEAST_PAD * b.x && size[1] > LEAST_PAD * b.y && p.top < b.z1
        })
        .max_by(|p, q| {
            let of = |p: &Plate| p.area.size()[0] * p.area.size()[1];
            of(p).total_cmp(&of(q))
        });
    let small = matches!(family, Family::Dfn { .. });
    let ledge = if small { ledge(pkg, room, gap) } else { None };
    let pad = pad.filter(|_| ledge.is_none());
    let carrier = if pad.is_some() || ledge.is_some() {
        None
    } else {
        carrier(&entries)
    };

    // The other lead of a flat diode reaches in below the die.
    let mut room = room;
    if let (Family::MoldedFlat { .. }, Some(own)) = (family, carrier) {
        for e in entries.iter().filter(|e| e.number != own.number) {
            let most = e.end - 1.5 * gap;
            if e.side.out()[0] > 0.0 {
                room.hi[0] = room.hi[0].min(most);
            } else {
                room.lo[0] = room.lo[0].max(-most);
            }
        }
    }
    // The usual die is in the middle, on whatever carries it.
    let at = (asked.die_at).unwrap_or_else(|| ledge.as_ref().map_or(b.at, |l| l.area.center()));
    let size = asked.die.unwrap_or_else(|| {
        let usual = match (&pad, &ledge) {
            (Some(p), _) => p.area.within(room).size().map(|v| ON_PAD * v),
            (None, Some(l)) => l.area.size().map(|v| ON_PAD * v),
            (None, None) => [b.x, b.y].map(|v| IN_BODY * v),
        };
        let middle = Area { lo: at, hi: at };
        let on = pad.as_ref().map(|p| p.area.within(room));
        let on = on.filter(|area| area.holds(middle)).unwrap_or(room);
        on.usual(at, usual)
    });
    let die = held(DIE, Area::about(at, size), room)?;

    let mut frame = Frame {
        solids: Vec::new(),
        entries: &entries,
        outline,
        gap,
        wall,
    };
    let around = die.grown(gap.min(0.15)).within(room);
    let support = if let BodyKind::Bga { substrate, .. } = b.kind {
        Support {
            area: die,
            top: b.z0 + substrate,
        }
    } else if let Some(ledge) = &ledge {
        frame.metal(&ledge.name, ledge.area, ledge.z);
        Support {
            area: ledge.area,
            top: ledge.z[1],
        }
    } else if let Some(pad) = &pad {
        frame.on_pad(pad, die, around, pkg)
    } else if let Some(carrier) = carrier {
        frame.on_lead(carrier, around)
    } else {
        frame.on_paddle(b, die, around, pkg)
    };
    let most = b.z1 - wall - support.top;
    let thick = thickness(asked, most)?;
    let mut solids = Vec::new();
    if asked.leadframe {
        frame.fingers(support.area, carrier.map(|c| c.number));
        solids = frame.solids;
    }
    let z = [support.top, support.top + thick];
    if let (true, Family::MoldedFlat { .. }) = (asked.leadframe, family) {
        // The other lead of a diode goes over the die.
        let other = entries
            .iter()
            .find(|e| Some(e.number) != carrier.map(|c| c.number));
        if let Some(other) = other {
            let inner = support.area.reach(other.side) + gap;
            let side = outline.reach(other.side) - wall - b.inset();
            let up = [z[1], b.z1 - wall];
            solids.extend(clips::over_die(*other, die, inner, up, side));
        }
    }
    solids.push(die.solid(DIE, colors::SILICON, Material::Body, z));
    Ok((solids, None))
}

/// Makes one solid of the pieces that a plastic body is drawn as.
fn one_body(all: &mut Vec<Solid>) {
    let piece = |s: &Solid| {
        let pieces = ["body", "base", "back", "side_1", "side_2"];
        s.material == Material::Body && !s.sheet && pieces.contains(&s.name.as_str())
    };
    // The halves of a ceramic body are apart, with the seal between them.
    let halves = |s: &Solid| s.name == "seam" || s.name == "lid";
    if all.iter().any(halves) {
        return;
    }
    // The board of a chip lamp is not of the resin over it.
    let mut colors = all.iter().filter(|s| piece(s)).map(|s| s.color);
    let color = colors.next();
    if colors.any(|c| Some(c) != color) {
        return;
    }
    let parts: Vec<&Solid> = all.iter().filter(|s| piece(s)).collect();
    if parts.len() < 2 {
        return;
    }
    let Some(first) = all.iter().position(piece) else {
        return;
    };
    if let Some(body) = join(&parts) {
        all.retain(|s| !piece(s));
        let name = "body".into();
        all.insert(first.min(all.len()), Solid { name, ..body });
    }
}

/// Puts what [`build`] made into the solids of a model, so that none is in the space of another: what
/// is one piece of metal becomes one solid, and the body is hollow where the die is and, with the
/// `leadframe`, where any metal is. The text is a note on what could not be done.
fn fit(all: &mut Vec<Solid>, inner: Vec<Solid>, leadframe: bool) -> Option<String> {
    if inner.is_empty() {
        return None;
    }
    one_body(all);
    let mut failed: Vec<String> = Vec::new();
    let (die, mut metal): (Vec<Solid>, Vec<Solid>) = inner.into_iter().partition(is_core);
    if leadframe {
        // The metal of the frame belongs to the pad or the flange that it is on.
        let fingers: BTreeSet<String> = (metal.iter())
            .filter(|s| s.name.starts_with("pin_"))
            .map(|s| s.name.clone())
            .collect();
        let one = |a: &Solid, b: &Solid| {
            let free = |s: &Solid| NAMES.contains(&s.name.as_str());
            let holds = |s: &Solid| {
                s.name == "flange" || s.name.starts_with("pin_") && !fingers.contains(&s.name)
            };
            a.name == b.name && (free(a) || a.name.starts_with("pin_"))
                || free(a) && (free(b) || holds(b))
                || free(b) && holds(a)
        };
        all.append(&mut metal);
        let mut pieces: Vec<Option<Solid>> = std::mem::take(all).into_iter().map(Some).collect();
        for i in 0..pieces.len() {
            let Some(first) = pieces[i].take() else {
                continue;
            };
            let mut group = vec![first];
            let mut next = 0;
            while let Some(from) = group.get(next).filter(|s| s.material == Material::Metal) {
                let more: Vec<usize> = (pieces.iter().enumerate())
                    .filter_map(|(k, p)| Some((k, p.as_ref()?)))
                    .filter(|(_, p)| {
                        p.material == Material::Metal && one(from, p) && touch(from, p)
                    })
                    .map(|(k, _)| k)
                    .collect();
                group.extend(more.into_iter().filter_map(|k| pieces[k].take()));
                next += 1;
            }
            let parts: Vec<&Solid> = group.iter().collect();
            if parts.len() < 2 {
                all.append(&mut group);
            } else if let Some(joined) = join(&parts) {
                all.push(joined);
            } else {
                failed.push(group[0].name.clone());
                all.append(&mut group);
            }
        }
    }
    let metal = all
        .iter()
        .filter(|s| leadframe && s.material == Material::Metal);
    let tools: Vec<&Solid> = metal.chain(&die).collect();
    let hollow = |s: &Solid| {
        let filled = matches!(s.material, Material::Body | Material::Substrate) && !s.sheet;
        filled.then(|| cut(s, &tools).ok_or_else(|| s.name.clone()))
    };
    let cuts: Vec<_> = all.iter().map(hollow).collect();
    for (s, made) in all.iter_mut().zip(cuts) {
        match made {
            Some(Ok(made)) => *s = made,
            Some(Err(name)) => failed.push(name),
            None => {}
        }
    }
    all.extend(die);
    let names = failed.join(", ");
    (!failed.is_empty())
        .then(|| format!("the solids of {names} still overlap with the inside of the package"))
}

/// Width of the bars that hold a paddle in a body.
fn wide(body: Area) -> f64 {
    let [x, y] = body.size();
    (0.08 * x.min(y)).clamp(0.05, 0.3)
}

/// The lead frame as it is made.
struct Frame<'a> {
    solids: Vec<Solid>,
    entries: &'a [Entry<'a>],
    outline: Area,
    gap: f64,
    wall: f64,
}

impl Frame<'_> {
    fn metal(&mut self, name: &str, area: Area, z: [f64; 2]) {
        let solid = area.solid(name, colors::LEADFRAME, Material::Metal, z);
        self.solids.push(solid);
    }

    /// The lowest underside of the leads in the body, and how thick they are.
    fn leads(&self) -> Option<(f64, f64)> {
        let low = self.entries.iter().map(|e| e.z[0]).reduce(f64::min)?;
        let thick = self.entries.iter().map(|e| e.z[1] - e.z[0]);
        Some((low, thick.reduce(f64::min)?))
    }

    /// The die on an exposed pad or a tab. One that is larger lies on a paddle over it, where the
    /// leads leave room for that.
    fn on_pad(&mut self, plate: &Plate, die: Area, around: Area, pkg: &Package) -> Support {
        let (pad, top) = (plate.area, plate.top);
        let whole = plate.whole.within(self.outline);
        if !pad.holds(die)
            && let Some((low, thick)) = self.leads()
        {
            let z = [top, (top + thick).min(low - DOWNSET)];
            if z[1] - z[0] > DOWNSET {
                self.metal(PADDLE, around, z);
                return Support {
                    area: around.with(whole),
                    top: z[1],
                };
            }
        }
        let terminals = terminals(pkg);
        if !terminals.is_empty() && self.outline.holds(pad) {
            self.over_pad(plate, [f64::midpoint(pkg.body.z0, top), top], &terminals);
        }
        Support {
            area: whole.with(die),
            top,
        }
    }

    /// The exposed pad of a no-lead package is wider at its top, which keeps it in the plastic, and
    /// bars go from there to the sides without terminals, or to the corners. All of that is etched
    /// from below.
    fn over_pad(&mut self, plate: &Plate, z: [f64; 2], terminals: &[(Side, Area)]) {
        if z[1] - z[0] < DOWNSET {
            return;
        }
        let free = |a: Area| {
            let near = |(_, t): &(Side, Area)| t.grown(self.gap / 2.0).meets(a);
            !terminals.iter().any(near)
        };
        let pad = plate.area;
        let rims = [1.0, 0.5].map(|share| pad.grown(share * self.gap));
        let inner = self.outline.grown(-self.wall);
        let rim = rims.into_iter().find(|r| inner.holds(*r) && free(*r));
        if let Some(rim) = rim {
            // Around the pad, whose top it is level with.
            let shape = Shape::Frame {
                ring: rim.ring(),
                hole: plate.ring.clone(),
                z,
            };
            let metal = Material::Metal;
            let solid = shape_solid(PADDLE, colors::LEADFRAME, metal, &shape, None);
            self.solids.push(solid);
        }
        self.tie_bars(rim.unwrap_or(pad), z, terminals);
    }

    /// The die on the end of a lead, which widens to a plate.
    fn on_lead(&mut self, lead: Entry<'_>, around: Area) -> Support {
        let name = format!("pin_{}", lead.number);
        self.metal(&name, around, lead.z);
        let inner = around.reach(lead.side);
        if lead.end - inner > 0.0 {
            let [low, high] = around.along(lead.side);
            // It meets the plate also where that is off to one side.
            let half = (lead.width).min(high - low) / 2.0;
            let to = lead.along.clamp(low + half, high - half);
            let from = [lead.along, lead.width];
            self.strip(&name, lead, [inner, f64::INFINITY], from, [to, 2.0 * half]);
        }
        Support {
            area: around,
            top: lead.z[1],
        }
    }

    /// The die on a paddle of its own: below the leads and held by bars where there is room for that,
    /// else level with them.
    fn on_paddle(&mut self, body: &Body, die: Area, around: Area, pkg: &Package) -> Support {
        let floor = body.z0 + 0.05_f64.min(self.wall);
        if let Some((low, thick)) = self.leads() {
            let top = low - DOWNSET;
            if top - floor > thick / 2.0 {
                let z = [(top - thick).max(floor), top];
                self.metal(PADDLE, around, z);
                self.tie_bars(around, z, &[]);
                return Support { area: around, top };
            }
            let level = self.entries.iter().map(|e| e.z[1]).fold(low, f64::max);
            self.metal(PADDLE, around, [low, level]);
            return Support {
                area: around,
                top: level,
            };
        }
        // Between the terminals of a no-lead package, etched to half their thickness from below.
        let terminals = terminals(pkg);
        let thick = pkg.leads().filter_map(|(_, l)| match l {
            Lead::NoLead { thickness, .. } => Some(*thickness),
            _ => None,
        });
        let top = thick.fold(body.z0, f64::max);
        let clear = terminals
            .iter()
            .all(|(_, t)| !t.grown(self.gap / 2.0).meets(around));
        if clear && top - body.z0 > DOWNSET {
            let z = [f64::midpoint(body.z0, top), top];
            self.metal(PADDLE, around, z);
            self.tie_bars(around, z, &terminals);
            return Support { area: around, top };
        }
        Support { area: die, top }
    }

    /// Bars from the paddle to the sides without leads, or else to the corners, where `terminals`
    /// leave room for them.
    fn tie_bars(&mut self, paddle: Area, z: [f64; 2], terminals: &[(Side, Area)]) {
        let wide = wide(self.outline);
        let sides = [Side::Left, Side::Bottom, Side::Right, Side::Top];
        let free = sides
            .into_iter()
            .filter(|s| self.entries.iter().all(|e| e.side != *s))
            .filter(|s| terminals.iter().all(|(side, _)| side != s));
        let free: Vec<Side> = free.collect();
        for side in &free {
            let [low, high] = paddle.along(*side);
            let middle = f64::midpoint(low, high);
            let half = wide.min(high - low) / 2.0;
            let [from, to] = [paddle.reach(*side), self.outline.reach(*side) - self.wall];
            if to - from < LEAST_FINGER {
                continue;
            }
            let ends = Area::between(side.at(from, middle - half), side.at(to, middle + half));
            self.metal(TIE_BAR, ends, z);
        }
        if !free.is_empty() {
            return;
        }
        for corner in [[0, 0], [1, 0], [1, 1], [0, 1]] {
            // Narrower between terminals that are close to the corner.
            let mut widths = [1.0, 0.7, 0.45].into_iter().map(|share| share * wide);
            let ring = widths.find_map(|w| {
                let ring = self.diagonal(paddle, corner, w)?;
                let near = |(_, t): &(Side, Area)| t.grown(LEAST_FINGER).crossed_by(&ring);
                (!terminals.iter().any(near)).then_some(ring)
            });
            let Some(ring) = ring else {
                continue;
            };
            let bar = Solid::prism(
                TIE_BAR,
                colors::LEADFRAME,
                Material::Metal,
                &ring,
                z[0],
                z[1],
            );
            self.solids.push(bar);
        }
    }

    /// The plan of a bar from a corner of the paddle to that of the body; `corner` says which.
    fn diagonal(&self, paddle: Area, corner: [usize; 2], wide: f64) -> Option<[[f64; 2]; 4]> {
        let [x, y] = corner;
        let inner = self.outline.grown(-self.wall - wide);
        let middle = paddle.center();
        let pick = |a: Area| Some([*[a.lo[0], a.hi[0]].get(x)?, *[a.lo[1], a.hi[1]].get(y)?]);
        let (from, to) = (pick(paddle.grown(-wide / 2.0))?, pick(inner)?);
        let along = [to[0] - from[0], to[1] - from[1]];
        let long = along[0].hypot(along[1]);
        // One that would turn back into the paddle holds nothing.
        let outward = (0..2).all(|k| along[k] * (from[k] - middle[k]) > 0.0);
        if long < LEAST_FINGER || !outward {
            return None;
        }
        let across = [-along[1] / long * wide / 2.0, along[0] / long * wide / 2.0];
        Some([
            [from[0] - across[0], from[1] - across[1]],
            [to[0] - across[0], to[1] - across[1]],
            [to[0] + across[0], to[1] + across[1]],
            [from[0] + across[0], from[1] + across[1]],
        ])
    }

    /// The leads go on to the metal under the die, closer together where that is shorter than their
    /// row. `carrier` is the pin that is that metal.
    fn fingers(&mut self, target: Area, carrier: Option<&str>) {
        let entries = self.entries;
        for side in [Side::Left, Side::Bottom, Side::Right, Side::Top] {
            let row = || {
                let own = entries.iter().filter(move |e| e.side == side);
                own.filter(|e| carrier != Some(e.number))
            };
            let first = row().map(|e| e.along - e.width / 2.0).reduce(f64::min);
            let last = row().map(|e| e.along + e.width / 2.0).reduce(f64::max);
            let Some((first, last)) = first.zip(last) else {
                continue;
            };
            let [low, high] = target.along(side);
            // On four sides the rows keep off the corners.
            let along_x = |s: Side| matches!(s, Side::Bottom | Side::Top);
            let turned = entries.iter().any(|e| along_x(e.side) != along_x(side));
            let trim = if turned { 0.05 * (high - low) } else { 0.0 };
            let (low, high) = (low + trim, high - trim);
            let fits = low <= first && last <= high;
            let scale = ((high - low) / (last - first)).min(1.0);
            let inner = target.reach(side) + self.gap;
            // The row around the corner starts there, and both move over before they meet.
            let [start, end] = self.outline.along(side);
            let corner = 0.5 * (first - start).min(end - last);
            let straight = if turned { corner } else { f64::INFINITY };
            for e in row() {
                if e.end - inner < LEAST_FINGER {
                    continue;
                }
                let to = if fits {
                    [e.along, e.width]
                } else {
                    let from_middle = e.along - f64::midpoint(first, last);
                    let at = f64::midpoint(low, high) + scale * from_middle;
                    [at, scale * e.width]
                };
                let name = format!("pin_{}", e.number);
                // The lead itself goes on straight from the side of the body to its end.
                let straight = straight - (self.outline.reach(side) - e.end);
                self.strip(
                    &name,
                    *e,
                    [inner, straight.max(0.0)],
                    [e.along, e.width],
                    to,
                );
            }
        }
    }

    /// A strip of the frame from the end of a lead in to the distance `inner`. It starts straight,
    /// for `most` at the longest, and ends so, and moves over in between; `from` and `to` are its
    /// middle along the side and its width. Strips that are apart at both ends are apart all along.
    fn strip(
        &mut self,
        name: &str,
        lead: Entry<'_>,
        [inner, most]: [f64; 2],
        from: [f64; 2],
        to: [f64; 2],
    ) {
        let outer = lead.end;
        let long = outer - inner;
        let line = [
            (inner, to),
            (inner + 0.25 * long, to),
            (outer - (0.15 * long).min(most), from),
            (outer, from),
        ];
        let at = |(s, [along, width]): (f64, [f64; 2]), edge: f64| {
            lead.side.at(s, along + edge * width / 2.0)
        };
        let straight = (0..2).all(|k| (from[k] - to[k]).abs() < 1e-9);
        let line: Vec<_> = if straight {
            vec![line[0], line[3]]
        } else if most <= 0.0 {
            vec![line[0], line[1], line[3]]
        } else {
            line.to_vec()
        };
        let there = line.iter().map(|p| at(*p, -1.0));
        let ring: Vec<[f64; 2]> = there
            .chain(line.iter().rev().map(|p| at(*p, 1.0)))
            .collect();
        let [z0, z1] = lead.z;
        let solid = Solid::prism(name, colors::LEADFRAME, Material::Metal, &ring, z0, z1);
        self.solids.push(solid);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::boolean::reaches_into;
    use crate::{Pick, Spec};

    #[test]
    fn the_spacing_of_places_is_the_least_in_any_order() {
        assert_eq!(spacing([4.0, 0.0, 1.5]), Some(1.5));
        assert_eq!(spacing([4.0]), None);
    }

    #[test]
    fn what_has_no_size_or_goes_over_the_room_does_not_fit() {
        let room = Area::about([0.0; 2], [2.0; 2]);
        let fits = |at: [f64; 2], size: [f64; 2]| held(DIE, Area::about(at, size), room).is_ok();
        assert!(fits([0.0; 2], [2.0; 2]) && fits([0.5; 2], [1.0; 2]));
        assert!(!fits([0.6; 2], [1.0; 2]) && !fits([0.0; 2], [1.0, 0.0]));
    }

    /// The pairs of solids that share more than rounding leaves, with how much, mm³.
    fn shared(text: &str, pick: Pick) -> Vec<(String, String, f64)> {
        let spec = Spec::from_toml(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let made = crate::generate(&spec, pick, &BTreeMap::new());
        let made = made.unwrap_or_else(|e| panic!("{text}: {e}"));
        // Without an inside the leads reach into the body.
        if !made.model.solids.iter().any(is_core) {
            return Vec::new();
        }
        let all = crate::elements::of(&made);
        let mut found = Vec::new();
        for (i, a) in all.iter().enumerate() {
            for b in all.iter().skip(i + 1) {
                if !reaches_into(&a.solid, &b.solid) && !reaches_into(&b.solid, &a.solid) {
                    continue;
                }
                let less = |a: &Solid, b: &Solid| Some(a.volume() - cut(a, &[b])?.volume());
                let both = less(&a.solid, &b.solid).or_else(|| less(&b.solid, &a.solid));
                // A body that is flush with a round pin all along can be too much for a second cut.
                let solid = |e: &crate::elements::Element| e.solid.material != Material::Body;
                let most = if solid(a) && solid(b) {
                    f64::INFINITY
                } else {
                    0.0
                };
                let both = both.unwrap_or(most);
                if both > 1e-4 {
                    found.push((a.id.clone(), b.id.clone(), both));
                }
            }
        }
        found
    }

    /// FP-ELEM-1.4, FP-BODY-7.3 and 7.9: no metal of a through-hole part is in other metal, or in anything else.
    #[test]
    fn no_elements_of_a_through_hole_outline_share_space() {
        let own = |f: &Family| {
            matches!(
                f,
                Family::RoundCan { .. }
                    | Family::Flange { .. }
                    | Family::Radial { .. }
                    | Family::SingleInLine { .. }
            )
        };
        let mut count = 0;
        for o in crate::jedec::outlines().iter().filter(|o| own(&o.family())) {
            for pick in [Pick::Min, Pick::Nom, Pick::Max] {
                let text = format!("jedec = \"{}\"\n[inside]\n", o.id);
                let found = shared(&text, pick);
                assert!(found.is_empty(), "{} {pick:?}: {found:?}", o.id);
                count += 1;
            }
        }
        assert!(count > 300, "only {count}");
    }

    /// The same for sizes that no outline has: three leads in a crystal, at two heights, leads folded
    /// at the very end of the body, and round pins under a low standoff.
    #[test]
    fn no_elements_of_other_sizes_share_space() {
        for (text, core) in [
            (
                "family = { type = 'radial', prefix = 'XTALR', pins = 3 }\n\
                 dims = { b = 0.43, e = 2.44, A = 13.5, L = 11, W = 4.7 }",
                QUARTZ,
            ),
            (
                "family = { type = 'radial', prefix = 'XTALR', pins = 3 }\n\
                 dims = { b = 0.43, e = 2.44, A = 4, L = 11, W = 4.7 }",
                QUARTZ,
            ),
            (
                "family = { type = 'molded_flat', prefix = 'CAPMP' }\n\
                 dims = { L = 7.3, Lp = 1.3, b = 2.4, D = 7.3, E = 4.3, A = 2.9 }",
                PELLET,
            ),
            (
                "family = { type = 'molded_flat', prefix = 'DIOM' }\n\
                 dims = { L = 5, Lp = 1.3, b = 1.4, D = 5, E = 2.6, A = 2.3 }",
                DIE,
            ),
            (
                "family = { type = 'single_in_line', prefix = 'ZIP', pins = 9 }\n\
                 dims = { e = 1.27, e1 = 2.54, b = 0.5, D = 13, E1 = 3, A = 9 }",
                DIE,
            ),
        ] {
            let text = format!("{text}\n[inside]\n");
            for pick in [Pick::Min, Pick::Nom, Pick::Max] {
                let spec = Spec::from_toml(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
                let made = crate::generate(&spec, pick, &BTreeMap::new());
                let made = made.unwrap_or_else(|e| panic!("{text}: {e}"));
                assert!(made.model.solids.iter().any(|s| s.name == core), "{text}");
                assert!(
                    made.notes.iter().all(|n| n.code != codes::INSIDE),
                    "{text}: {:?}",
                    made.notes
                );
                let found = shared(&text, pick);
                assert!(found.is_empty(), "{text} {pick:?}: {found:?}");
            }
        }
    }
}
