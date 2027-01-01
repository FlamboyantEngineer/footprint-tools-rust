//! Tables whose terminals would touch: a slip in a row, such as a width over the pitch, makes no
//! part. The nominal values count. A standard does not mean its largest rows to meet.

use super::Dims;
use crate::Error;
use crate::spec::Family;
use crate::validate::MIN_LENGTH;

/// A difference that is the noise of a calculation, mm.
pub(super) const NOISE: f64 = 1e-6;

/// Checks the rows of a family.
///
/// # Errors
/// [`Error::Field`] with the row that is too large.
pub(super) fn check(family: &Family, d: &Dims) -> Result<(), Error> {
    let row = |count: usize| Row { d, count };
    let value = |symbol: &str| d.get(symbol).map(|v| v.nominal());
    metal_in_top(family, d)?;
    match family {
        Family::Chip { .. } => ends(d, ["t", "t"], "L"),
        Family::MoldedFlat { prefix } => {
            // Only a flat first lead has a length of its own.
            ends(d, first_and_other(d, "Lp", prefix.starts_with("SO")), "L")
        }
        Family::GullWingDual { pins }
        | Family::NoLeadDual { pins }
        | Family::ChipArray { pins, .. } => {
            row(pins / 2).neighbours("b", value("e"))?;
            ends(d, ["L"; 2], "E")
        }
        Family::GullWingQuad { pins_x, pins_y } | Family::NoLeadQuad { pins_x, pins_y } => {
            row(*pins_x.max(pins_y)).neighbours("b", value("e"))?;
            ends(d, ["L"; 2], "E")?;
            ends(d, ["L"; 2], "D")
        }
        Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. } => {
            let [x, y] = ["eE", "eD"].map(|own| value(own).or(value("e")));
            if family.is_staggered() {
                let diagonal = x.zip(y).map(|(x, y)| x.hypot(y));
                return row(*rows.min(cols)).neighbours("b", diagonal);
            }
            row(*cols).neighbours("b", x)?;
            row(*rows).neighbours("b", y)
        }
        Family::CornerConcave { .. } => {
            ends(d, ["L"; 2], "E")?;
            ends(d, ["b"; 2], "D")
        }
        Family::SmallOutline { prefix, pins } => {
            row(pins / 2).neighbours("b", value("e"))?;
            if prefix.ends_with('J') || prefix.starts_with("DIPB") {
                return Ok(());
            }
            ends(d, first_and_other(d, "L", !prefix.starts_with("CFP")), "E")
        }
        Family::ChipCarrier {
            prefix,
            pins_x,
            pins_y,
        } => {
            row(*pins_x.max(pins_y)).neighbours("b", value("e"))?;
            if prefix.starts_with("PLCC") {
                return Ok(());
            }
            ends(d, ["L"; 2], "E")?;
            ends(d, ["L"; 2], "D")?;
            if prefix.starts_with("LCC") {
                corners(d, [*pins_x, *pins_y])?;
            }
            Ok(())
        }
        Family::Tab { pins, .. } | Family::Radial { pins, .. } => {
            row(*pins).neighbours("b", value("e"))
        }
        Family::DualInLine { pins, .. } => row(pins / 2).neighbours("b", value("e")),
        Family::SingleInLine { pins, .. }
        | Family::Flange { pins, .. }
        | Family::Header { pins, .. } => {
            // Pins that are set back in turn stand apart in the other direction too.
            let staggered = !matches!(family, Family::Header { .. })
                && ["e1", "e2"].iter().any(|s| value(s) > Some(0.0));
            if staggered {
                return Ok(());
            }
            row(*pins).neighbours("b", value("e"))
        }
        // These check their own, or have no row of terminals.
        Family::Melf { .. }
        | Family::Can { .. }
        | Family::Dfn { .. }
        | Family::ChipFeedthrough { .. }
        | Family::Axial { .. }
        | Family::RoundCan { .. }
        | Family::TestPoint { .. }
        | Family::Standoff { .. }
        | Family::Custom { .. } => Ok(()),
    }
}

/// Metal in the top of a molded body, for a heat sink, is not larger than that.
fn metal_in_top(family: &Family, d: &Dims) -> Result<(), Error> {
    let across = match family {
        Family::GullWingDual { .. } | Family::GullWingQuad { .. } => "E1",
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => "E",
        _ => return Ok(()),
    };
    for (metal, body) in [("D3", "D"), ("E3", across)] {
        let (Some(size), Some(room)) = (d.get(metal), d.get(body)) else {
            continue;
        };
        let (size, room) = (size.nominal(), room.nominal());
        if size > room + NOISE {
            let (name, side) = (d.key(metal), d.key(body));
            let text = format!(
                "the metal in the top, {size:.3} mm ({name}), is larger than the body, {room:.3} mm \
                 ({side})"
            );
            return too_large(d, metal, text);
        }
    }
    Ok(())
}

/// The rows of the lengths of the first terminal, which can have its own, and of the `other` one.
fn first_and_other<'a>(d: &Dims, other: &'a str, own: bool) -> [&'a str; 2] {
    let first = if own && d.get("L1").is_some() {
        "L1"
    } else {
        other
    };
    [first, other]
}

/// The error of a row that is too large, by its path in the spec.
pub(super) fn too_large<T>(d: &Dims, symbol: &str, message: String) -> Result<T, Error> {
    Err(Error::field(format!("dims.{}", d.key(symbol)), message))
}

/// A length that other families may lack is more than 0 at every pick.
pub(super) fn not_zero(d: &Dims, symbol: &str) -> Result<(), Error> {
    match d.get(symbol) {
        Some(v) if v.minimum() < MIN_LENGTH => {
            let name = d.key(symbol);
            let text = format!("{name} is {}, less than {MIN_LENGTH}", v.minimum());
            Err(Error::field(format!("dims.{name}"), text))
        }
        _ => Ok(()),
    }
}

/// A row of `count` terminals.
pub(super) struct Row<'a> {
    pub d: &'a Dims<'a>,
    pub count: usize,
}

impl Row<'_> {
    /// Terminals as wide as the row `symbol` says leave something between them at this pitch.
    pub(super) fn neighbours(&self, symbol: &str, pitch: Option<f64>) -> Result<(), Error> {
        let wide = self.d.get(symbol).map(|v| v.nominal());
        let (Some(wide), Some(pitch)) = (wide, pitch) else {
            return Ok(());
        };
        if self.count < 2 || wide < pitch - NOISE {
            return Ok(());
        }
        let name = self.d.key(symbol);
        too_large(
            self.d,
            symbol,
            format!("terminals {wide:.3} mm wide ({name}) touch at a pitch of {pitch:.3} mm"),
        )
    }
}

/// Two terminals of these lengths leave something between them in a length of `span`.
fn ends(d: &Dims, lengths: [&str; 2], span: &str) -> Result<(), Error> {
    let value = |symbol: &str| d.get(symbol).map(|v| v.nominal());
    let (Some(first), Some(other), Some(whole)) =
        (value(lengths[0]), value(lengths[1]), value(span))
    else {
        return Ok(());
    };
    if first + other < whole - NOISE {
        return Ok(());
    }
    let longer = usize::from(other > first);
    let (name, span) = (d.key(lengths[longer]), d.key(span));
    too_large(
        d,
        lengths[longer],
        format!(
            "terminals {first:.3} and {other:.3} mm long ({name}) meet in a length of {whole:.3} mm \
             ({span})"
        ),
    )
}

/// The castellations of a carrier end before the corners of its body, and those next to a corner do
/// not meet under it.
fn corners(d: &Dims, [pins_x, pins_y]: [usize; 2]) -> Result<(), Error> {
    let value = |symbol: &str| d.get(symbol).map(|v| v.nominal());
    let (Some(e), Some(b), Some(long)) = (value("e"), value("b"), value("L")) else {
        return Ok(());
    };
    let (Some(x), Some(y)) = (value("E"), value("D")) else {
        return Ok(());
    };
    // Along X the ends of the rows at the top and bottom, along Y those at the left and right.
    let reach = [pins_y, pins_x].map(|n| (n as f64 - 1.0) / 2.0 * e + b / 2.0);
    let half = [x / 2.0, y / 2.0];
    for ((reach, half), side) in reach.into_iter().zip(half).zip(["E", "D"]) {
        if reach > half + NOISE {
            return too_large(
                d,
                side,
                format!(
                    "the terminals reach {reach:.3} mm from the middle, past the corner of a body of \
                     {:.3} mm ({})",
                    2.0 * half,
                    d.key(side)
                ),
            );
        }
    }
    if (0..2).all(|k| reach[k] > half[k] - long + NOISE) {
        return too_large(
            d,
            "L",
            format!(
                "terminals {long:.3} mm long ({}) meet at the corners of the package",
                d.key("L")
            ),
        );
    }
    Ok(())
}
