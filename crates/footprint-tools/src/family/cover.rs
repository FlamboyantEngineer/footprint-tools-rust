//! Metal covers over the die of a grid of contacts on a laminate, stamped or flat.

use super::{Dims, Options};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::package::{Body, BodyKind, Cover, Raised};
use crate::panel::Panel;
use crate::spec::{Face, Form};

/// Shares of the height of the body: the laminate, and the brim of a stamped cover.
const SUBSTRATE: f64 = 0.33;
const BRIM: f64 = 0.25;
/// Laminate that is seen on every side of the cover, mm.
const LEDGE: f64 = 0.2;
/// Share of the body, each way, that the flat of the raised part has.
const TOP: f64 = 0.75;
/// Width of the slope around it for its height.
const SLOPE: f64 = 1.2;
/// Least thickness of the laminate and of the metal, and least width of the brim, mm.
const LEAST: f64 = 0.05;

/// The body of a grid of contacts under a metal cover; `None` when `form` is not one of those.
///
/// # Errors
/// When the pieces do not fit on each other. The message names the row.
pub(super) fn body(
    d: &Dims,
    pick: Pick,
    o: &Options,
    size: [f64; 2],
    [z0, z1]: [f64; 2],
) -> Result<Option<Body>, Error> {
    let raised = match o.form {
        Some(Form::RaisedCover) => true,
        Some(Form::FlatCover) => false,
        _ => return Ok(None),
    };
    let row = |symbol: &str| d.get(symbol).map(|v: Dim| v.pick(pick));
    let refuse = |symbol: &str, message: String| {
        Err(Error::field(format!("dims.{}", d.key(symbol)), message))
    };
    let high = z1 - z0;
    let substrate = row("c").unwrap_or(SUBSTRATE * high);
    let over = high - substrate;
    if over < 2.0 * LEAST {
        return refuse(
            "c",
            format!(
                "a substrate {substrate:.3} mm thick leaves no room for the cover in {high:.3} mm"
            ),
        );
    }
    let ledge = LEDGE.min(0.05 * size[0].min(size[1]));
    let mut cover = [0.0; 2];
    for (k, symbol) in ["E4", "D4"].into_iter().enumerate() {
        cover[k] = row(symbol).unwrap_or(size[k] - 2.0 * ledge);
        // A cover as large as the body follows its tolerance: a drawing gives one of the two.
        let nominal = |symbol: &str| d.get(symbol).map(|v: Dim| v.nominal());
        if let (Some(own), Some(body)) = (nominal(symbol), nominal(["E", "D"][k]))
            && own <= body + 1e-9
        {
            cover[k] = cover[k].min(size[k]);
        }
        if cover[k] > size[k] + 1e-9 {
            return refuse(
                symbol,
                format!(
                    "a cover of {:.3} mm is larger than the body, {:.3} mm",
                    cover[k], size[k]
                ),
            );
        }
    }
    let short = cover[0].min(cover[1]);
    let kind = |cover| BodyKind::Covered { substrate, cover };
    if !raised {
        let made = Cover {
            size: cover,
            brim: over,
            raised: None,
        };
        return Ok(Some(Body::new(size, z0, z1, kind(made))));
    }
    let brim = row("c2")
        .unwrap_or(BRIM * high)
        .min(if d.get("c2").is_some() {
            f64::INFINITY
        } else {
            0.5 * over
        });
    let rise = over - brim;
    if rise < LEAST {
        return refuse(
            "c2",
            format!(
                "a cover {brim:.3} mm thick is not raised over its brim: it has {over:.3} mm in all"
            ),
        );
    }
    let mut top = [0.0; 2];
    for (k, symbol) in ["E3", "D3"].into_iter().enumerate() {
        top[k] = row(symbol).unwrap_or(TOP * cover[k]);
        if top[k] > cover[k] - 4.0 * LEAST {
            return refuse(
                symbol,
                format!(
                    "a raised top of {:.3} mm leaves no brim on a cover of {:.3} mm",
                    top[k], cover[k]
                ),
            );
        }
    }
    let beside = [0, 1].map(|k| (cover[k] - top[k]) / 2.0);
    let room = beside[0].min(beside[1]);
    let slope = row("S").unwrap_or((SLOPE * rise).min(0.6 * room));
    if slope > room - LEAST {
        return refuse(
            "S",
            format!(
                "a slope {slope:.3} mm wide leaves no brim: there are {room:.3} mm beside the raised top"
            ),
        );
    }
    let made = Cover {
        size: cover,
        brim,
        raised: Some(Raised { top, slope }),
    };
    // The mark of ball A1 is in the corner of the brim, as far from its edges as from the slope.
    let free = beside.map(|b| b - slope);
    let mark = (free[0].min(free[1]) > 0.04 * short)
        .then(|| [-(cover[0] - free[0]) / 2.0, (cover[1] - free[1]) / 2.0]);
    Ok(Some(Body {
        mark,
        panels: Some(vec![Panel::flat(Face::Top, [0.0, 0.0, z1], top)]),
        ..Body::new(size, z0, z1, kind(made))
    }))
}
