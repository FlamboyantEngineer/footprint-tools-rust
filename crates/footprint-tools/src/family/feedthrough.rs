//! Chips with a terminal at each end and one more around the middle of each long side: feedthrough
//! capacitors with three terminals.

use super::castellated::{Bite, METAL, metal};
use super::forms::{PARTS, Place, block, body};
use super::surface::{keep_apart, part_terminals};
use super::{Dims, Options, Raw, Slot, hundredths, shorter};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::ipc::Ipc;
use crate::package::{Body, Lead, Shape, Side};
use crate::panel::Panel;
use crate::spec::Face;

/// The terminals from the left end on, counter-clockwise. The two on the long sides are one in the
/// circuit, but a pad each: a contact has a number of its own unless the pin map renames it.
const TERMINALS: [(&str, Side); 4] = [
    ("1", Side::Left),
    ("2", Side::Bottom),
    ("3", Side::Right),
    ("4", Side::Top),
];

/// The greatest radius of the edges of an end cap, so that the ceramic, which lies the thickness of
/// the metal further in, does not come out at them.
const EDGE: f64 = 0.06;

pub(super) fn chip(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let (l, w, t) = (d.need("L")?, d.need("W")?, d.need("T")?);
    // The ends: how long, and how wide where they are narrower than the chip.
    let (end, narrow) = (d.need("t")?, d.get("b"));
    // Those on the long sides: how wide along the chip, and how far they reach over it.
    let (middle, over) = (d.need("b1")?, d.need("t1")?);
    keep_apart(&l, &end, pick)?;
    keep_apart(&w, &over, pick)?;
    free_ends(&l, &end, &middle, pick)?;
    let across = narrow.unwrap_or(w);
    if across.nominal() > w.nominal() + 1e-9 {
        return Err(Error::Invalid(format!(
            "the end terminals (b {} mm) are wider than the chip (W {} mm)",
            across.nominal(),
            w.nominal()
        )));
    }

    // One solder joint for the whole part: the width of the chip picks the table.
    let ipc = Ipc::chip(&w, &t, o.ipc);
    let ends = ipc.pair(&l, &end, &across);
    let sides = ipc.pair(&w, &over, &middle);

    let [lp, wp, tp] = [l, w, t].map(|v| v.pick(pick));
    let (long, deep) = (end.pick(pick), over.pick(pick));
    let radius = (0.12 * wp.min(tp)).min(EDGE).min(long / 2.0);
    let mut slots: Vec<Slot> = (TERMINALS.into_iter())
        .map(|(id, side)| {
            let lies = side.out()[0] != 0.0;
            let (pair, width) = if lies {
                (ends, across)
            } else {
                (sides, middle)
            };
            let place = Place {
                side,
                along: 0.0,
                width: width.pick(pick).min(if lies { wp } else { lp }),
            };
            let lead = match (lies, narrow) {
                (true, None) => {
                    let s = side.out()[0];
                    let (a, b) = (s * lp / 2.0, s * (lp / 2.0 - long));
                    Lead::EndCap {
                        side,
                        radius,
                        min: [a.min(b), -wp / 2.0, 0.0],
                        max: [a.max(b), wp / 2.0, tp],
                    }
                }
                (true, Some(_)) => around(place, [lp / 2.0, long], tp),
                (false, _) => around(place, [wp / 2.0, deep], tp),
            };
            Slot::new(place.land(id, pair, o), lead)
        })
        .collect();
    let (least, between) = (o.settings.least_gap(), o.settings.wide_gap());
    let parted = part_terminals(&mut slots, least);
    let cleared = clear_ends(&mut slots, between);

    // The metal stands out from the ceramic. Caps over all of the ends have none of it inside.
    let inset = if narrow.is_some() { METAL } else { long };
    let (x, y) = (lp / 2.0 - inset, wp / 2.0 - METAL);
    let thin = metal(tp);
    let ceramic = block([-x, -y, thin], [x, y, tp - thin]);
    let free = [lp - 2.0 * long, wp - 2.0 * deep];
    let top = [0.0, 0.0, tp - thin];
    let body = Body {
        parts: body(ceramic),
        panels: Some(vec![Panel::flat(Face::Top, top, free)]),
        ..Body::new([lp, wp], 0.0, tp, PARTS)
    };
    let stem = format!(
        "{prefix}{}X{}X{}{{s}}",
        hundredths(l.nominal()),
        hundredths(w.nominal()),
        hundredths(t.maximum())
    );
    let notes = [
        parted.then(|| {
            shorter(format!(
                "the lands end {least} mm apart under the body, not where their fillets ask for"
            ))
        }),
        cleared.then(|| {
            shorter(format!(
                "the lands are smaller than their fillets ask for, to keep {between} mm between \
                 those of the ends and of the sides"
            ))
        }),
    ];
    Ok(Raw {
        notes: notes.into_iter().flatten().collect(),
        ..Raw::new(slots, body, ipc.goals.courtyard, stem)
    })
}

/// The terminals on the long sides, `middle` wide, do not touch those of the length `end` at the ends.
fn free_ends(l: &Dim, end: &Dim, middle: &Dim, pick: Pick) -> Result<(), Error> {
    let free = |of: fn(&Dim, Pick) -> f64| of(l, pick) - 2.0 * of(end, pick) - of(middle, pick);
    if free(|v, _| v.nominal()) < 1e-6 || free(Dim::pick) < 1e-6 {
        return Err(Error::Invalid(format!(
            "the terminals on the sides (b1 {} mm) meet those at the ends (t {} mm) of a \
             chip of {} mm",
            middle.nominal(),
            end.nominal(),
            l.nominal()
        )));
    }
    Ok(())
}

/// Metal over the side of a chip `high` high, `edge` from its middle, that reaches `deep` over its top
/// and its underside with round corners.
fn around(place: Place, [edge, deep]: [f64; 2], high: f64) -> Lead {
    let half = place.width / 2.0;
    let plate = Bite {
        side: place.side,
        along: place.along,
        half,
        deep,
    };
    let plate = place.ring(edge, plate.line(0.0));
    let wall = place.ring(
        edge,
        vec![[0.0, -half], [METAL, -half], [METAL, half], [0.0, half]],
    );
    let prism = |ring: &[[f64; 2]], z0: f64, z1: f64| Shape::Prism {
        ring: ring.to_vec(),
        z0,
        z1,
    };
    let thin = metal(high);
    let shapes = vec![
        prism(&plate, 0.0, thin),
        prism(&wall, thin, high - thin),
        prism(&plate, high - thin, high),
    ];
    place.lead(edge - deep, edge, shapes)
}

/// Keeps `least` between the lands at the ends and those on the sides, which are of different nets:
/// each gives half of what lacks. Says whether that changed any.
fn clear_ends(slots: &mut [Slot], least: f64) -> bool {
    let lies = |s: &Slot| s.land.center[0].abs() > 1e-6;
    let (Some(end), Some(side)) = (
        slots.iter().find(|s| lies(s)),
        slots.iter().find(|s| !lies(s)),
    ) else {
        return false;
    };
    let gap = [0, 1].map(|k| {
        let apart = (end.land.center[k] - side.land.center[k]).abs();
        apart - f64::midpoint(end.land.size[k], side.land.size[k])
    });
    let less = least - gap[0];
    if gap[1] >= least - 1e-6 || less <= 1e-6 {
        return false;
    }
    for s in slots {
        let own = lies(s);
        let land = &mut s.land;
        if own {
            land.size[0] -= less / 2.0;
            land.center[0] += land.center[0].signum() * less / 4.0;
        } else {
            land.size[0] -= less;
        }
    }
    true
}
