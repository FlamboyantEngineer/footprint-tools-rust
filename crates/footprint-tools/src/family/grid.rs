//! Contacts on a grid: balls, columns, pillars, lands and pins.

use super::forms::{bar, block};
use super::through::{Pin, courtyard, plated};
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
    /// A full grid of balls, the family of its own: its table has `A1`, and its body the proportions
    /// of a usual BGA.
    pub plain: bool,
}

/// Whether a ball has kept its shape: it holds the body as high as it is wide.
fn keeps_shape(ball: &Dim, stand: &Dim) -> bool {
    stand.nominal() >= 0.95 * ball.nominal()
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
        plain,
    } = g;
    if rows == 0 || cols == 0 {
        let what = if plain { "BGA" } else { "grid array" };
        return Err(Error::Invalid(format!("a {what} needs rows and columns")));
    }
    let e = d.get("e");
    let missing = || Error::MissingDimension("e".into());
    let px = d.get("eE").or(e).ok_or_else(missing)?.nominal();
    let py = d.get("eD").or(e).ok_or_else(missing)?.nominal();
    if plain {
        // The first of these that is missing is the one to name.
        for row in ["b", "A", "A1"] {
            d.need(row)?;
        }
    }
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
    let stand = a1.pick(pick);
    let z0 = if plain { stand } else { stand.max(0.02) };
    let z1 = a.pick(pick).max(z0 + 0.2);
    let below = d.or("L", Dim::basic(3.0)).pick(pick);
    let ball = Ipc::new(LeadFamily::NoLead { wall: 0.0 }, o.ipc);
    let (size, courtyard) = if lands {
        let ipc = Ipc::new(LeadFamily::Underbody, o.ipc);
        (ipc.around(b.maximum()), ipc.goals.courtyard)
    } else {
        let own = crate::ipc::IpcOverrides {
            non_collapsible_balls: !balls || o.ipc.non_collapsible_balls || keeps_shape(&b, &a1),
            ..*o.ipc
        };
        let courtyard = if pins {
            courtyard(o)
        } else {
            o.ipc.courtyard.unwrap_or(match ball.density {
                Density::A => 2.0,
                Density::B => 1.0,
                Density::C => 0.5,
            })
        };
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
            let land = if let Some(hole) = hole {
                hole.land(id, [x, y], slots.is_empty(), o)
            } else {
                let shape = if square {
                    super::land_shape(o)
                } else {
                    LandShape::Circle
                };
                let margin = if plain { 0.0 } else { o.paste_margin };
                Land {
                    paste_margin: margin,
                    ..Land::new(id, [x, y], [size; 2], shape)
                }
            };
            slots.push(Slot::new(land, lead));
        }
    }
    let plan = [bx.pick(pick), by.pick(pick)];
    let kind = if ceramic {
        ceramic_kind(plan, z1 - z0)
    } else {
        // Large packages are molded one by one, smaller ones are sawn from a molded panel.
        let small = plan[0].min(plan[1]);
        let molded = plain && small >= 18.5;
        BodyKind::Bga {
            substrate: (0.35 * (z1 - z0)).min(if plain { 0.36 } else { 0.6 }),
            ledge: if molded { 0.05 * small } else { 0.0 },
        }
    };
    let covered = super::cover::body(d, pick, o, plan, [z0, z1])?;
    let body = Body {
        pin1_chamfer: o.body.pin1_chamfer.unwrap_or(0.0),
        ..covered.unwrap_or_else(|| Body::new(plan, z0, z1, kind))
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
