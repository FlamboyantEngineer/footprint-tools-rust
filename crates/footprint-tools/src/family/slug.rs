//! Heat slugs that reach both ends of a two-row package and show in notches there.

use super::{Dims, SHOWN};
use crate::Error;
use crate::dim::Pick;
use crate::package::{Body, Lead, PlateAxis, Shape};

/// How far a slug goes through the body when no row gives its thickness, as a share of the height.
const THICK: f64 = 0.3;

/// How thick the slug of a table is.
fn thick(d: &Dims, pick: Pick, body: &Body) -> f64 {
    let high = body.z1 - body.z0;
    (d.get("A4").map_or(THICK * high, |v| v.pick(pick))).min(0.9 * high)
}

/// Where metal below the body ends in plan, when it stands out of the body.
pub(super) fn reach(metal: &Lead, body: &Body) -> Option<[[f64; 2]; 2]> {
    let corners = match metal {
        Lead::Box { min, max } => vec![[min[0], min[1]], [max[0], max[1]]],
        Lead::Prism { ring, .. } => ring.clone(),
        _ => return None,
    };
    let half = [body.x / 2.0, body.y / 2.0];
    let out = |p: &[f64; 2]| (0..2).any(|k| (p[k] - body.at[k]).abs() > half[k] + 1e-6);
    corners.iter().any(out).then(|| {
        let edge = |k: usize, pick: fn(f64, f64) -> f64, from: f64| {
            corners.iter().map(|p| p[k]).fold(from, pick)
        };
        [
            [0, 1].map(|k| edge(k, f64::min, f64::INFINITY)),
            [0, 1].map(|k| edge(k, f64::max, f64::NEG_INFINITY)),
        ]
    })
}

/// How high a slug under the body goes that stands out of its ends.
pub(super) fn top(d: &Dims, pick: Pick, body: &Body) -> f64 {
    body.z0 + thick(d, pick, body)
}

/// The narrower ends of a heat slug, flush with the ends of the body or, with `D5`, beyond them.
#[derive(Clone, Copy)]
pub(super) struct Tongues {
    /// Half their width.
    half: f64,
    /// Where they end, from the middle of the body.
    end: f64,
    /// How thick the slug is.
    thick: f64,
}

impl Tongues {
    /// Those of a table with `E4`, checked against the slug and the body.
    ///
    /// # Errors
    /// [`Error::Invalid`] when they are not narrower than the slug, or the notches reach it.
    pub(super) fn of(d: &Dims, pick: Pick, body: &Body) -> Result<Option<Self>, Error> {
        let Some(wide) = d.get("E4").map(|v| v.pick(pick)) else {
            return Ok(None);
        };
        let slug = [("E2", "D2"), ("E3", "D3")]
            .into_iter()
            .find_map(|(x, y)| Some([d.get(x)?.pick(pick), d.get(y)?.pick(pick)]));
        let Some([across, along]) = slug else {
            return Err(Error::Invalid(
                "dims.E4 is of a heat slug: it needs D2 and E2, or D3 and E3".into(),
            ));
        };
        let depth = d.get("D4").map_or(0.0, |v| v.pick(pick));
        if wide >= across || across >= body.x {
            return Err(Error::Invalid(format!(
                "a heat slug {across} mm wide in a body of {} mm cannot have ends {wide} mm wide (E4)",
                body.x
            )));
        }
        if along + 2.0 * depth >= body.y {
            return Err(Error::Invalid(format!(
                "notches {depth} mm deep (D4) reach a heat slug {along} mm long in a body of {} mm",
                body.y
            )));
        }
        let long = d.get("D5").map_or(body.y, |v| v.pick(pick));
        if long < body.y {
            return Err(Error::Invalid(format!(
                "a heat slug {long} mm long with its ends (D5) stays inside a body of {} mm",
                body.y
            )));
        }
        Ok(Some(Self {
            half: wide / 2.0,
            end: long / 2.0,
            thick: thick(d, pick, body),
        }))
    }

    /// The outline of a slug of `half` a size about `center`, its corner at pin 1 cut.
    pub(super) fn ring(&self, half: [f64; 2], center: [f64; 2], cut: f64) -> Vec<[f64; 2]> {
        let ([px, py], w, [cx, cy]) = (half, self.half, center);
        // The ends stay at those of the body when the slug is off its middle.
        let far = |k: f64| self.end.max(k * cy + py + 0.001) - k * cy;
        let (low, high) = (-far(-1.0), far(1.0));
        let mut ring = vec![[-px, -py], [-w, -py], [-w, low], [w, low], [w, -py]];
        ring.extend([
            [px, -py],
            [px, py],
            [w, py],
            [w, high],
            [-w, high],
            [-w, py],
        ]);
        let cut = cut.min(px - w - 0.001).min(py);
        if cut > 0.0 {
            ring.extend([[cut - px, py], [-px, py - cut]]);
        } else {
            ring.push([-px, py]);
        }
        ring.iter().map(|p| [p[0] + cx, p[1] + cy]).collect()
    }

    /// How high a slug under the body goes, at least up to `z`.
    pub(super) fn top(&self, body: &Body, z: f64) -> f64 {
        (body.z0 + self.thick).max(z)
    }
}

/// Cuts the notches of a table with `D4` and `E4` into the ends of the body, and gives a slug in its
/// top the narrower ends.
pub(super) fn ends(d: &Dims, pick: Pick, body: &mut Body) -> Result<(), Error> {
    let Some(t) = Tongues::of(d, pick, body)? else {
        return Ok(());
    };
    body.notches = d.get("D4").map(|depth| [2.0 * t.half, depth.pick(pick)]);
    if let (None, Some((along, across))) = (d.get("D2"), d.get("D3").zip(d.get("E3"))) {
        let half = [across, along].map(|v| v.pick(pick) / 2.0);
        let (from, to) = (body.z1 - t.thick, body.z1 + SHOWN);
        for metal in body.parts.iter_mut().filter(|p| p.name == "heatsink") {
            metal.shape = Shape::Plate {
                ring: t.ring(half, [0.0; 2], 0.0),
                holes: Vec::new(),
                from,
                to,
                facing: PlateAxis::Up,
            };
        }
    }
    Ok(())
}
