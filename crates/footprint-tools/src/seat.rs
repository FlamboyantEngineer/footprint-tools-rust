//! The contacts of a generated package: where its leads stand on their lands, or go through
//! them, in whole nanometres.

use ecad_model::geometry::{Coord, Point, Size};

use crate::Generated;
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

/// A box in plan, millimetres, and whether the contact is round.
#[derive(Clone, Copy)]
struct Area {
    lo: [f64; 2],
    hi: [f64; 2],
    round: bool,
}

impl Area {
    fn about(center: [f64; 2], size: [f64; 2], round: bool) -> Self {
        Area {
            lo: [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0],
            hi: [center[0] + size[0] / 2.0, center[1] + size[1] / 2.0],
            round,
        }
    }

    fn center(self) -> [f64; 2] {
        [0, 1].map(|k| f64::midpoint(self.lo[k], self.hi[k]))
    }

    fn size(self) -> [f64; 2] {
        [0, 1].map(|k| self.hi[k] - self.lo[k])
    }

    fn with(self, o: Area) -> Area {
        Area {
            lo: [0, 1].map(|k| self.lo[k].min(o.lo[k])),
            hi: [0, 1].map(|k| self.hi[k].max(o.hi[k])),
            round: false,
        }
    }

    fn within(self, o: Area) -> Area {
        Area {
            lo: [0, 1].map(|k| self.lo[k].max(o.lo[k])),
            hi: [0, 1].map(|k| self.hi[k].min(o.hi[k])),
            round: self.round,
        }
    }

    fn is_empty(self) -> bool {
        (0..2).any(|k| self.hi[k] - self.lo[k] < 0.001)
    }
}

impl Lead {
    /// Where the lead stands on the board, or goes through it.
    fn seat(&self) -> Area {
        let row = |side: crate::package::Side, along: f64, width: f64, from: f64, to: f64| {
            let (o, a) = (side.out(), side.along());
            let mid = f64::midpoint(from, to);
            let size = if o[0] == 0.0 {
                [width, to - from]
            } else {
                [to - from, width]
            };
            let center = [o[0] * mid + a[0] * along, o[1] * mid + a[1] * along];
            Area::about(center, size, false)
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
            Lead::Ball { at, diameter, .. } => Area::about(*at, [*diameter; 2], true),
            Lead::Box { min, max } | Lead::EndCap { min, max, .. } => Area {
                lo: [min[0], min[1]],
                hi: [max[0], max[1]],
                round: false,
            },
            Lead::Formed { seat, .. } => Area::about(seat.center, seat.size, seat.round),
            Lead::Prism { ring, .. } => {
                let mut area = Area {
                    lo: [f64::INFINITY; 2],
                    hi: [f64::NEG_INFINITY; 2],
                    round: false,
                };
                for p in ring {
                    area = area.with(Area {
                        lo: *p,
                        hi: *p,
                        round: false,
                    });
                }
                area
            }
        }
    }
}

/// The part of `seat` that the land covers. A round contact keeps its centre and shrinks. A
/// corner of a contact that a rounded corner of the land leaves out draws the contact in.
fn covered(seat: Area, l: &Land) -> Area {
    let [lo, hi] = l.bounds();
    let quarter = (l.rotation / 90.0 - (l.rotation / 90.0).round()).abs() < 1e-9;
    let short = l.size[0].min(l.size[1]);
    let (area, radius) = match &l.shape {
        LandShape::Polygon(ring) => (Area::about(l.center, copper_box(ring, l.size), false), 0.0),
        LandShape::Rect => (
            Area {
                lo,
                hi,
                round: false,
            },
            0.0,
        ),
        LandShape::RoundRect(k) => (
            Area {
                lo,
                hi,
                round: false,
            },
            k * short,
        ),
        LandShape::Oval | LandShape::Circle | LandShape::Ring(_) => (
            Area {
                lo,
                hi,
                round: false,
            },
            short / 2.0,
        ),
        LandShape::Chamfered {
            chamfer, radius, ..
        } => (
            Area {
                lo,
                hi,
                round: false,
            },
            radius.max(*chamfer * 2.0),
        ),
    };
    if !quarter {
        // A box about the centre that every turn of the land covers.
        let side = short / std::f64::consts::SQRT_2 * 0.99;
        return seat.within(Area::about(l.center, [side; 2], false));
    }
    // Curves are flattened when the fit is checked: stay clear of the edges of a land with any.
    let edge = if radius > 0.0 { 0.002 } else { 0.0 };
    // So does what solder mask covers.
    let edge = edge + l.mask_margin.map_or(0.0, |m| (-m).max(0.0));
    let area = Area {
        lo: area.lo.map(|v| v + edge),
        hi: area.hi.map(|v| v - edge),
        round: false,
    };
    if seat.round {
        let c = seat.center();
        let room = (0..2)
            .map(|k| (c[k] - area.lo[k]).min(area.hi[k] - c[k]))
            .fold(seat.size()[0] / 2.0, f64::min);
        return Area::about(c, [2.0 * room; 2], true);
    }
    let seat = seat.within(area);
    // How far the corner of the contact is from the centre of the land's corner.
    let outside = radius > 0.0
        && [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .any(|(right, top)| {
                let past = |k: usize, high: bool| {
                    if high {
                        seat.hi[k] - (area.hi[k] - radius)
                    } else {
                        area.lo[k] + radius - seat.lo[k]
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
    seat.within(Area {
        lo: area.lo.map(|v| v + inset),
        hi: area.hi.map(|v| v - inset),
        round: false,
    })
}

/// The box about the centre of a free-form land that is all copper: the land's `size`, drawn in
/// from rounded corners.
fn copper_box(ring: &[[f64; 2]], size: [f64; 2]) -> [f64; 2] {
    let inside = |p: [f64; 2]| {
        let mut odd = false;
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let crosses = (a[1] > p[1]) != (b[1] > p[1]);
            if crosses && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                odd = !odd;
            }
        }
        odd
    };
    // Steps of 2 %, each a little further in than what is tested.
    (0..45)
        .map(|k| 1.0 - 0.02 * f64::from(k))
        .map(|k| [size[0] * k, size[1] * k])
        .find(|s| {
            [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)]
                .into_iter()
                .all(|(x, y)| inside([s[0] * x, s[1] * y]))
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
            let own = Area {
                lo,
                hi,
                round: matches!(land.shape, LandShape::Circle | LandShape::Ring(_)),
            };
            // Lands that stay apart have a lead each, in the same order.
            let seat = if pin.lands.len() > 1 && pin.leads.len() == pin.lands.len() {
                pin.leads.get(i).map(Lead::seat)
            } else {
                pin.leads.iter().map(Lead::seat).reduce(Area::with)
            };
            let mut area = seat.unwrap_or(own);
            if land.drill.is_none() {
                area = covered(area, land);
                if area.is_empty() {
                    area = covered(own, land);
                }
            }
            let (c, s) = (area.center(), area.size());
            let size = Size::new(even(s[0]), even(s[1]));
            out.push(Seated {
                contact: Contact {
                    id: land.number.clone(),
                    center: Point::new(nm(c[0] - origin[0]), nm(c[1] - origin[1])),
                    size: if area.round {
                        Size::new(size.width, size.width)
                    } else {
                        size
                    },
                    envelope: if area.round {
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
