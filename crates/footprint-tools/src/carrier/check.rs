//! Whether the reel, the tape and the package suit each other, before anything is drawn.

use std::f64::consts::PI;

use ecad_model::geometry::{Coord, to_mm as mm};

use super::{Molding, Package, Reel, Row, Tape, Winding};
use crate::component::{Error, MAX_COORDINATE, Rule, Subject};
use crate::supplied::Turn;

/// Float noise in the bounds of a supplied model, millimetres.
const NOISE: f64 = 1e-6;
/// Rounding of a turn, millimetres: far below the nanometre that decides.
const ROUNDING: f64 = 1e-9;

/// Refuses lengths that are not between `least` and 1 m.
fn within(subject: &Subject, least: Coord, lengths: &[(&str, Coord)]) -> Result<(), Error> {
    match lengths
        .iter()
        .find(|(_, v)| !(least..=MAX_COORDINATE).contains(v))
    {
        None => Ok(()),
        Some((what, v)) => {
            let detail = format!("the {what} is {v} nm, not between {least} nm and 1 m");
            Err(Error::new(Rule::Range, subject.clone(), detail))
        }
    }
}

pub(super) fn reel(reel: &Reel, m: &Molding) -> Result<(), Error> {
    let subject = Subject::Reel;
    let layout = |detail: &str| Err(Error::new(Rule::Layout, Subject::Reel, detail));
    let lengths = [
        ("flange diameter", reel.flange),
        ("spindle bore", m.bore),
        ("clearance", m.clearance),
        ("flange thickness", m.thickness),
        ("rim height", m.rim),
        ("rib height", m.rib),
    ];
    within(&subject, 1_000, &lengths)?;
    within(&subject, 2_000_000, &[("hub diameter", reel.hub)])?;
    within(
        &subject,
        0,
        &[("leader", reel.leader), ("trailer", reel.trailer)],
    )?;
    if reel.quantity == 0 {
        return Err(Error::new(
            Rule::Count,
            subject,
            "there are no parts on the reel",
        ));
    }
    if reel.flange <= reel.hub {
        return layout("the flanges are not larger than the hub");
    }
    // The keyways reach a third further than the bore, and the hub's face starts at 0.44.
    if mm(m.bore) * super::spool::KEY >= mm(reel.hub) * super::spool::BOSS {
        return layout("the spindle bore is too large for the hub");
    }
    if m.keys > 6 || m.windows > 8 {
        return Err(Error::new(
            Rule::Count,
            subject,
            "at most 6 keyways and 8 windows",
        ));
    }
    // Room for the ribs beside each window, and for its rounded corners.
    let most = 0.93 * 360.0 / f64::from(m.windows.max(1));
    if m.windows > 0 && !(20.0..=most.min(170.0)).contains(&m.window) {
        return layout("the windows are narrower than 20° or leave no spokes");
    }
    if !super::spool::spokes(reel, m) {
        return layout("the spokes between the windows are too narrow for the ribs beside them");
    }
    Ok(())
}

pub(super) fn tape(t: &Tape) -> Result<(), Error> {
    let subject = Subject::Tape;
    let layout = |detail: &str| Err(Error::new(Rule::Layout, Subject::Tape, detail));
    let [a, b, depth] = t.cavity;
    let lengths = [
        ("width", t.width),
        ("gauge", t.gauge),
        ("pocket pitch", t.pocket_pitch),
        ("cavity length", a),
        ("cavity width", b),
        ("cavity depth", depth),
        ("sprocket pitch", t.holes.pitch),
        ("hole diameter", t.holes.diameter),
        ("distance of the holes from the edge", t.holes.edge),
    ];
    within(&subject, 1_000, &lengths)?;
    let tolerances = t.cavity_tolerance.map(|v| ("cavity tolerance", v));
    within(&subject, 0, &tolerances)?;
    let places = [t.first_pocket.x, t.first_pocket.y, t.holes.first];
    if places
        .iter()
        .any(|v| !(-MAX_COORDINATE..=MAX_COORDINATE).contains(v))
    {
        let detail = "a pocket or hole is further than 1 m from the origin";
        return Err(Error::new(Rule::Range, subject, detail));
    }
    if (0..3).any(|k| t.cavity[k] <= t.cavity_tolerance[k]) {
        return layout("the cavity tolerance is as large as the cavity");
    }
    let row = t.row();
    // Twice every distance from here on, so that halves stay whole.
    if 2 * row <= t.holes.diameter || 2 * (t.width - row) <= t.holes.diameter {
        return layout("the sprocket holes are not inside the tape");
    }
    if t.holes.pitch <= t.holes.diameter {
        return layout("the sprocket holes overlap");
    }
    let [a, b] = [a + t.cavity_tolerance[0], b + t.cavity_tolerance[1]];
    if t.pocket_pitch <= a {
        return layout("the pockets overlap");
    }
    let y = t.first_pocket.y;
    if 2 * y <= b || 2 * (t.width - y) <= b {
        return layout("the pockets are not inside the tape");
    }
    if 2 * (row - y).abs() <= b + t.holes.diameter {
        return layout("the pockets run into the sprocket holes");
    }
    if let Some(film) = t.film {
        let lengths = [
            ("film width", film.width),
            ("film thickness", film.thickness),
        ];
        within(&subject, 1_000, &lengths)?;
        if film.width <= b {
            return layout("the cover film does not cover the pockets");
        }
        if film.width > 2 * y.min(t.width - y)
            || 2 * (row - y).abs() < film.width + t.holes.diameter
        {
            return layout("the cover film reaches past the tape or over the holes");
        }
    }
    Ok(())
}

impl Tape {
    /// Y of the sprocket holes.
    pub(super) fn row(&self) -> Coord {
        match self.holes.row {
            Row::Lower => self.holes.edge,
            Row::Upper => self.width - self.holes.edge,
        }
    }
}

/// Radius of the wound tape, millimetres, with `unrolled` of it pulled out.
pub(super) fn winding(reel: &Reel, tape: &Tape, unrolled: Coord) -> Result<f64, Error> {
    let fail = |detail: &str| Err(Error::new(Rule::Layout, Subject::Reel, detail));
    let (hub, outer) = (mm(reel.hub) / 2.0, mm(reel.flange) / 2.0);
    let layer = mm(tape.cavity[2] + tape.gauge);
    let left = i128::from(reel.quantity) * i128::from(tape.pocket_pitch) + i128::from(reel.trailer)
        - i128::from(unrolled);
    if left <= 0 {
        return fail("nothing is left on the reel with this much tape pulled out");
    }
    if layer > hub {
        return fail("the tape is too deep to wind on this hub");
    }
    let radius = match reel.winding {
        Winding::Estimated => (hub * hub + left as f64 / 1e6 * layer / PI).sqrt(),
        Winding::Diameter(d) => mm(d) / 2.0,
    };
    if radius <= hub {
        return fail("the wound tape is not larger than the hub");
    }
    if radius + layer >= outer {
        return fail("the wound tape does not fit inside the flanges");
    }
    Ok(radius)
}

/// The largest package against the smallest cavity.
pub(super) fn clearance(package: &Package<'_>, tape: &Tape, turn: &Turn) -> Result<(), Error> {
    let fail = |rule, detail: String| Err(Error::new(rule, Subject::Package, detail));
    let [lo, hi] = package.envelope;
    let far = |v: &Coord| !(-MAX_COORDINATE..=MAX_COORDINATE).contains(v);
    if lo.iter().chain(&hi).any(far) || (0..3).any(|k| lo[k] >= hi[k]) {
        return fail(
            Rule::Range,
            "the largest envelope is not a box within 1 m".into(),
        );
    }
    let corners = [lo, hi].map(|p| p.map(mm));
    let [a, b] = package.component.bounds();
    if (0..3).any(|k| a[k] < corners[0][k] - NOISE || b[k] > corners[1][k] + NOISE) {
        return fail(
            Rule::Limits,
            "it is larger than its largest envelope".into(),
        );
    }
    let mut reach = [0.0_f64; 2];
    for c in 0..8 {
        let p = turn.apply([0, 1, 2].map(|k| corners[c >> k & 1][k]));
        reach = [0, 1].map(|k| reach[k].max(p[k].abs()));
    }
    let room = [0, 1, 2].map(|k| mm(tape.cavity[k] - tape.cavity_tolerance[k]));
    let need = [2.0 * reach[0], 2.0 * reach[1], mm(hi[2] - lo[2])];
    match (0..3).find(|k| need[*k] > room[*k] + ROUNDING) {
        None => Ok(()),
        Some(k) => {
            let axis = ["X", "Y", "Z"][k];
            let detail = format!(
                "it needs {:.3} mm along {axis}, the smallest cavity has {:.3} mm",
                need[k], room[k]
            );
            fail(Rule::Fit, detail)
        }
    }
}
