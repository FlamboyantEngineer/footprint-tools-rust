//! The contacts of a generated package: where its leads stand on their lands, or go through
//! them, in whole nanometres.

use ecad_model::geometry::{Coord, Point, Size};
use ecad_model::plane2d::ring_contains;

use crate::Generated;
use crate::area::{Area, bounds};
use crate::explicit::{Contact, Envelope, Mounting};
use crate::package::{Land, LandShape, Lead};

/// Millimetres to nanometres, even, so that the centre of the length lies on the grid.
pub(crate) fn even(v: f64) -> Coord {
    2 * (v * 5e5).round() as Coord
}

/// Millimetres to nanometres.
pub(crate) fn nm(v: f64) -> Coord {
    ecad_model::geometry::mm(v)
}

/// Where a contact stands in plan, and whether it is round.
#[derive(Clone, Copy)]
struct Foot {
    area: Area,
    round: bool,
}

impl Foot {
    fn about(center: [f64; 2], size: [f64; 2], round: bool) -> Self {
        let area = Area::about(center, size);
        Foot { area, round }
    }

    fn square(area: Area) -> Self {
        Foot { area, round: false }
    }

    fn with(self, o: Foot) -> Foot {
        Foot::square(self.area.with(o.area))
    }

    fn within(self, o: Area) -> Foot {
        Foot {
            area: self.area.within(o),
            round: self.round,
        }
    }

    fn is_empty(self) -> bool {
        self.area.size().iter().any(|v| *v < 0.001)
    }
}

impl Lead {
    /// Where the lead stands on the board, or goes through it.
    fn seat(&self) -> Foot {
        let row = |side: crate::package::Side, along: f64, width: f64, from: f64, to: f64| {
            let center = side.at(f64::midpoint(from, to), along);
            let size = side.size(to - from, width);
            Foot::about(center, size, false)
        };
        match self {
            Lead::GullWing {
                side,
                along,
                width,
                tip,
                foot,
                ..
            }
            | Lead::Flat {
                side,
                along,
                width,
                tip,
                foot,
                ..
            } => row(*side, *along, *width, tip - foot, *tip),
            Lead::NoLead {
                side,
                along,
                width,
                length,
                edge,
                ..
            } => row(*side, *along, *width, edge - length, *edge),
            Lead::Ball { at, diameter, .. } => Foot::about(*at, [*diameter; 2], true),
            Lead::Box { min, max } | Lead::EndCap { min, max, .. } => {
                Foot::square(Area::under(*min, *max))
            }
            Lead::Formed { seat, .. } => Foot::about(seat.center, seat.size, seat.round),
            Lead::Prism { ring, .. } => {
                let [lo, hi] = bounds(ring);
                Foot::square(Area { lo, hi })
            }
        }
    }
}

/// The part of `seat` that the land covers. A round contact keeps its centre and shrinks. A
/// corner of a contact that a rounded corner of the land leaves out draws the contact in.
fn covered(seat: Foot, l: &Land) -> Foot {
    let [lo, hi] = l.bounds();
    let whole = Area { lo, hi };
    let quarter = (l.rotation / 90.0 - (l.rotation / 90.0).round()).abs() < 1e-9;
    let short = l.size[0].min(l.size[1]);
    let (area, radius) = match &l.shape {
        LandShape::Polygon(ring) => (Area::about(l.center, copper_box(ring, l.size)), 0.0),
        LandShape::Rect => (whole, 0.0),
        LandShape::RoundRect(k) => (whole, k * short),
        LandShape::Oval | LandShape::Circle | LandShape::Ring(_) => (whole, short / 2.0),
        LandShape::Chamfered {
            chamfer, radius, ..
        } => (whole, radius.max(*chamfer * 2.0)),
    };
    if !quarter {
        // A box about the centre that every turn of the land covers.
        let side = short / std::f64::consts::SQRT_2 * 0.99;
        return seat.within(Area::about(l.center, [side; 2]));
    }
    // Curves are flattened when the fit is checked: stay clear of the edges of a land with any.
    let edge = if radius > 0.0 { 0.002 } else { 0.0 };
    // So does what solder mask covers.
    let edge = edge + l.mask_margin.map_or(0.0, |m| (-m).max(0.0));
    let area = area.grown(-edge);
    if seat.round {
        let c = seat.area.center();
        let room = (0..2)
            .map(|k| (c[k] - area.lo[k]).min(area.hi[k] - c[k]))
            .fold(seat.area.size()[0] / 2.0, f64::min);
        return Foot::about(c, [2.0 * room; 2], true);
    }
    let seat = seat.within(area);
    // How far the corner of the contact is from the centre of the land's corner.
    let outside = radius > 0.0
        && [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .any(|(right, top)| {
                let past = |k: usize, high: bool| {
                    if high {
                        seat.area.hi[k] - (area.hi[k] - radius)
                    } else {
                        area.lo[k] + radius - seat.area.lo[k]
                    }
                };
                let (x, y) = (past(0, right), past(1, top));
                x > 0.0 && y > 0.0 && x.hypot(y) > radius - 0.002
            });
    if !outside {
        return seat;
    }
    // Inside this much, no corner reaches past a rounded one; the rest is for flattened arcs.
    let inset = radius * (1.0 - std::f64::consts::FRAC_1_SQRT_2) + 0.002;
    seat.within(area.grown(-inset))
}

/// The box about the centre of a free-form land that is all copper: the land's `size`, drawn in
/// from rounded corners.
fn copper_box(ring: &[[f64; 2]], size: [f64; 2]) -> [f64; 2] {
    // Steps of 2 %, each a little further in than what is tested.
    (0..45)
        .map(|k| 1.0 - 0.02 * f64::from(k))
        .map(|k| [size[0] * k, size[1] * k])
        .find(|s| {
            [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)]
                .into_iter()
                .all(|(x, y)| ring_contains(ring, [s[0] * x, s[1] * y]))
        })
        .map_or([0.0; 2], |s| s.map(|v| v - 0.004))
}

/// A contact with the land it belongs to.
pub(crate) struct Seated<'a> {
    /// The contact, about the package origin.
    pub contact: Contact,
    /// Its land.
    pub land: &'a Land,
}

/// The middle of the largest body with what sticks out of it: the origin of a recommendation and
/// of a component. A tab or a row of pins at one side leaves it off the footprint's origin.
pub(crate) fn origin(made: &Generated) -> [f64; 2] {
    let [lo, hi] = made.largest.envelope();
    [0, 1].map(|k| f64::midpoint(lo[k], hi[k]))
}

/// The contacts of every land in pad order, by pad number, about [`origin`].
///
/// A surface contact is the seated part of the lead at the picked dimensions, as far as its
/// land covers it: a land may be smaller than a ball. A pad without a lead is its own contact,
/// and thermal vias are part of theirs.
/// The tolerance is zero, as the lands already allow for that of the package.
pub(crate) fn contacts(made: &Generated) -> Vec<Seated<'_>> {
    let mut out = Vec::new();
    let origin = origin(made);
    for pin in &made.package.pins {
        let flat = pin.lands.first().is_some_and(|l| l.drill.is_none());
        for (i, land) in pin.lands.iter().enumerate() {
            if flat && land.drill.is_some() {
                continue;
            }
            let [lo, hi] = land.bounds();
            let own = Foot {
                area: Area { lo, hi },
                round: matches!(land.shape, LandShape::Circle | LandShape::Ring(_)),
            };
            // Lands that stay apart have a lead each, in the same order.
            let seat = if pin.lands.len() > 1 && pin.leads.len() == pin.lands.len() {
                pin.leads.get(i).map(Lead::seat)
            } else {
                pin.leads.iter().map(Lead::seat).reduce(Foot::with)
            };
            let mut foot = seat.unwrap_or(own);
            if land.drill.is_none() {
                foot = covered(foot, land);
                if foot.is_empty() {
                    foot = covered(own, land);
                }
            }
            let (c, s) = (foot.area.center(), foot.area.size());
            let size = Size::new(even(s[0]), even(s[1]));
            out.push(Seated {
                contact: Contact {
                    id: land.number.clone(),
                    center: Point::new(nm(c[0] - origin[0]), nm(c[1] - origin[1])),
                    size: if foot.round {
                        Size::new(size.width, size.width)
                    } else {
                        size
                    },
                    envelope: if foot.round {
                        Envelope::Circle
                    } else {
                        Envelope::Rect
                    },
                    tolerance: 0,
                },
                land,
            });
        }
    }
    out
}

/// Id of the contact that is taken for the first where nobody says which it is.
pub(crate) fn first_of(contacts: &[Contact]) -> String {
    let usual = |c: &&Contact| ["1", "A1"].contains(&c.id.as_str());
    let first = contacts.iter().find(usual).or(contacts.first());
    first.map(|c| c.id.clone()).unwrap_or_default()
}

/// How the contacts are mounted. Vias do not count.
pub(crate) fn mounting(made: &Generated) -> Mounting {
    let through = |p: &crate::package::Pin| p.lands.first().is_some_and(|l| l.drill.is_some());
    let pins = &made.package.pins;
    match (pins.iter().any(through), pins.iter().all(through)) {
        (false, _) => Mounting::Surface,
        (true, true) => Mounting::Through,
        (true, false) => Mounting::Mixed,
    }
}
