//! Contacts on a grid other than plain balls: staggered balls, columns, pillars, lands and pins.

use super::forms::{bar, block};
use super::through::{Pin, plated};
use super::{Dims, Options, Raw, Slot, bga_row_name, hundredths};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::ipc::{Density, Ipc, LeadFamily};
use crate::package::{Body, BodyKind, Land, LandShape, Lead, Seat};

/// The fields of the family.
#[derive(Clone, Copy)]
pub(super) struct Grid<'a> {
    pub prefix: &'a str,
    pub rows: usize,
    pub cols: usize,
    pub staggered: bool,
    pub square: bool,
    pub ceramic: bool,
}

/// The body of a ceramic grid array: its lid is a fifth of the height and leaves a fifth of the
/// shorter side free all around.
pub(super) fn ceramic_kind(size: [f64; 2], high: f64) -> BodyKind {
    BodyKind::Ceramic {
        lid: (0.2 * high).min(0.6),
        rim: 0.19 * size[0].min(size[1]),
    }
}

pub(super) fn grid_array(d: &Dims, pick: Pick, o: &Options, g: Grid) -> Result<Raw, Error> {
    let Grid {
        prefix,
        rows,
        cols,
        staggered,
        square,
        ceramic,
    } = g;
    if rows == 0 || cols == 0 {
        return Err(Error::Invalid("a grid array needs rows and columns".into()));
    }
    let e = d.get("e");
    let missing = || Error::MissingDimension("e".into());
    let px = d.get("eE").or(e).ok_or_else(missing)?.nominal();
    let py = d.get("eD").or(e).ok_or_else(missing)?.nominal();
    let (b, bx, by) = (d.need("b")?, d.need("E")?, d.need("D")?);
    let a = d.need("A")?;
    let pins = prefix.starts_with("PGA");
    let lands = prefix.starts_with("LGA");
    let balls = prefix.starts_with("BGA");
    let square = square || prefix.starts_with("PCGA");
    let a1 = d.or(
        "A1",
        if lands {
            Dim::basic(0.05)
        } else {
            Dim::basic(1.0)
        },
    );
    let z0 = a1.pick(pick).max(0.02);
    let z1 = a.pick(pick).max(z0 + 0.2);
    let below = d.or("L", Dim::basic(3.0)).pick(pick);
    let ball = Ipc::new(LeadFamily::NoLead { wall: 0.0 }, o.ipc);
    let (size, courtyard) = if lands {
        let ipc = Ipc::new(LeadFamily::Underbody, o.ipc);
        (ipc.around(b.maximum()), ipc.goals.courtyard)
    } else {
        let own = crate::ipc::IpcOverrides {
            non_collapsible_balls: !balls
                || o.ipc.non_collapsible_balls
                || super::keeps_shape(&b, &a1),
            ..*o.ipc
        };
        let courtyard = o.ipc.courtyard.unwrap_or(match (ball.density, pins) {
            (Density::A, false) => 2.0,
            (Density::B, false) => 1.0,
            (Density::A, true) | (Density::C, false) => 0.5,
            (Density::B, true) => 0.25,
            (Density::C, true) => 0.1,
        });
        (ball.ball_land(&b, &own), courtyard)
    };
    // Neighbours of a staggered grid stand diagonally.
    let room = if staggered {
        [px.hypot(py), px.hypot(py)]
    } else {
        [px, py]
    };
    let mut notes = Vec::new();
    let hole = pins.then(|| plated(o, Pin::Round(b), room, &mut notes));
    let bp = b.pick(pick);
    let mut slots = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            if staggered && (r + c) % 2 == 1 {
                continue;
            }
            let x = (c as f64 - (cols as f64 - 1.0) / 2.0) * px;
            let y = ((rows as f64 - 1.0) / 2.0 - r as f64) * py;
            let id = format!("{}{}", bga_row_name(r), c + 1);
            let round = |shape| Lead::Formed {
                side: None,
                seat: Seat {
                    center: [x, y],
                    size: [bp; 2],
                    round: !square,
                },
                shapes: vec![shape],
            };
            let h = bp / 2.0;
            let lead = if balls {
                Lead::Ball {
                    at: [x, y],
                    diameter: bp,
                    height: z0,
                }
            } else if pins {
                round(bar([x, y, -below], [x, y, z0], bp))
            } else if square {
                round(block([x - h, y - h, 0.0], [x + h, y + h, z0]))
            } else {
                round(bar([x, y, 0.0], [x, y, z0], bp))
            };
            let land = match hole {
                Some(hole) => hole.land(&id, [x, y], slots.is_empty(), o),
                None => Land {
                    number: id.clone(),
                    center: [x, y],
                    size: [size; 2],
                    rotation: 0.0,
                    shape: if square {
                        super::land_shape(o)
                    } else {
                        LandShape::Circle
                    },
                    drill: None,
                    slot: None,
                    paste: None,
                    paste_margin: o.paste_margin,
                    mask: None,
                    mask_margin: None,
                    side: None,
                },
            };
            slots.push(Slot {
                id,
                land,
                lead: Some(lead),
            });
        }
    }
    let body = Body {
        pin1_chamfer: o.body.pin1_chamfer.unwrap_or(0.0),
        ..Body::new(
            [bx.pick(pick), by.pick(pick)],
            z0,
            z1,
            if ceramic {
                ceramic_kind([bx.pick(pick), by.pick(pick)], z1 - z0)
            } else {
                BodyKind::Bga {
                    substrate: (0.35 * (z1 - z0)).min(0.6),
                    ledge: 0.0,
                }
            },
        )
    };
    let pitch = if (px - py).abs() < 0.005 {
        hundredths(px)
    } else {
        format!("{}X{}", hundredths(px), hundredths(py))
    };
    let (x, y, h) = (
        hundredths(bx.nominal()),
        hundredths(by.nominal()),
        hundredths(a.maximum()),
    );
    let stem = if pins {
        format!("{prefix}{{n}}P{pitch}C{cols}R{rows}L{x}X{y}H{h}{{f}}")
    } else {
        let form = if square { 'S' } else { 'C' };
        format!("{prefix}{{n}}{form}{pitch}P{cols}X{rows}_{x}X{y}X{h}{{s}}")
    };
    Ok(Raw {
        pitch: Some(px),
        notes,
        ..Raw::new(slots, body, courtyard, stem)
    })
}
