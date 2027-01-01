//! The lead frame of a DIP: a pad in the middle on two bars that go to the ends of the body, and leads
//! that go in, turn, and run along the body to it.
//!
//! The leads next to the ends of the body end over and under the pad, those in the middle beside it.

use super::{
    Area, DIE, Entry, Frame, GAP, LEAST_FINGER, MOST_GAP, WALL, die_in, entry, hollow, spacing,
    thickness, wide,
};
use crate::Error;
use crate::model::colors;
use crate::package::{Body, BodyKind, Lead, Package, Section, Shape, Side};
use crate::solid::{Material, Solid};
use crate::spec::{Family, Inside};

/// Shares of the body's shorter side that the usual die covers each way, and that the pad under it is
/// wider on each side.
const DIE_SHARE: f64 = 0.35;
const PAD_RIM: f64 = 0.08;
/// Share of the room for a strip of the frame that is metal.
const METAL: f64 = 0.6;
/// Share of a ceramic body over the pad that is hollow, where no lid is closer.
const CAVITY: f64 = 0.7;
/// Nearer to a side of the hollow than this, mm, that of a lead would be in one plane with it.
const FLUSH: f64 = 0.005;
/// Widest part of a lead inside, as a share of the pitch.
const ARM: f64 = 0.5;
/// Pitch of a DIP whose leads are formed to gull wings, mm, and the least height of its body, which
/// tells it from a small outline package.
const PITCH: [f64; 2] = [2.4, 2.7];
const LEAST_HEIGHT: f64 = 3.0;

/// Whether the package has the frame of a DIP.
pub(super) fn is_dip(family: &Family, pkg: &Package) -> bool {
    match family {
        Family::DualInLine { .. } => true,
        Family::GullWingDual { .. } => {
            let first = |side: Side| {
                let own = pkg.leads().filter_map(move |(_, lead)| match lead {
                    Lead::GullWing { side: s, along, .. } if *s == side => Some(*along),
                    _ => None,
                });
                own.collect::<Vec<f64>>()
            };
            let pitch = spacing(first(Side::Left));
            let high = pkg.body.z1 - pkg.body.z0;
            high > LEAST_HEIGHT && pitch.is_some_and(|e| PITCH[0] < e && e < PITCH[1])
        }
        _ => false,
    }
}

/// Where the metal in a side-brazed body meets a lead, which lies flat against its side.
fn brazed<'a>(number: &'a str, lead: &Lead, body: &Body) -> Option<Entry<'a>> {
    let Lead::Formed { shapes, .. } = lead else {
        return None;
    };
    shapes.iter().find_map(|s| {
        let Shape::Rod {
            path,
            section: Section::Flat { width, thickness },
            ..
        } = s
        else {
            return None;
        };
        let top = path.iter().max_by(|p, q| p[2].total_cmp(&q[2]))?;
        let left = top[0] < body.at[0];
        let side = if left { Side::Left } else { Side::Right };
        let end = side.out()[0] * body.at[0] + body.x / 2.0;
        Some(Entry {
            number,
            side,
            along: top[1] * side.along()[1],
            width: *width,
            z: [top[2] - 2.0 * thickness, top[2] - thickness],
            end,
        })
    })
}

/// Least share of its thickness that a lead has under the body, to go on up in it.
const LEAST_UNDER: f64 = 0.25;
/// How high leads go into the body, as a share of its height: that of leads out of its sides.
const LEVEL: f64 = 0.45;

/// The metal that goes up in the body from a lead that stands under it, and where that meets the frame.
/// `None` for a lead beside the body.
fn risen<'a>(
    number: &'a str,
    lead: &Lead,
    body: &Body,
) -> Option<Result<(Entry<'a>, Solid), Error>> {
    let Lead::Formed { shapes, .. } = lead else {
        return None;
    };
    shapes.iter().find_map(|s| {
        let Shape::Rod {
            path,
            section: Section::Flat { width, thickness },
            ..
        } = s
        else {
            return None;
        };
        let top = path.iter().max_by(|p, q| p[2].total_cmp(&q[2]))?;
        let side = if top[0] < body.at[0] {
            Side::Left
        } else {
            Side::Right
        };
        let from = side.out()[0] * (top[0] - body.at[0]);
        let half = body.x / 2.0;
        if from > half + thickness / 4.0 {
            return None;
        }
        // From its inner face to its outer one, or to the side of the body.
        let under = half - (from - thickness / 2.0);
        if under < LEAST_UNDER * thickness {
            return Some(Err(Error::Invalid(format!(
                "lead {number} has only {under:.3} mm under the body, and nothing of it goes up in there"
            ))));
        }
        let outer = (from + thickness / 2.0).min(half - WALL.min(under / 4.0));
        let inner = (from - thickness / 2.0).min(outer - thickness);
        let middle = body.z0 + LEVEL * (body.z1 - body.z0);
        let z = [middle - thickness / 2.0, middle + thickness / 2.0];
        let along = top[1] * side.along()[1];
        let origin = side.out()[0] * body.at[0];
        let [near, far] = [inner, outer].map(|s| origin + s);
        let plan = Area::between(
            side.at(near, along - width / 2.0),
            side.at(far, along + width / 2.0),
        );
        let entry = Entry {
            number,
            side,
            along,
            width: *width,
            z,
            end: near,
        };
        let metal = plan.solid(&pin(&entry), colors::LEADFRAME, Material::Metal, [top[2], z[1]]);
        Some(Ok((entry, metal)))
    })
}

/// How high the die may go: up to the wall over it, or under a lid.
fn ceiling(body: &Body, wall: f64) -> f64 {
    let lid = body.parts.iter().find(|p| p.name == "lid");
    let under = lid.and_then(|p| match &p.shape {
        Shape::Can { z, .. } => Some(z[0]),
        Shape::Prism { z0, .. } => Some(*z0),
        _ => None,
    });
    under.unwrap_or(body.z1) - wall
}

/// Builds the lead frame and the die.
///
/// # Errors
/// When the die does not fit into the body.
pub(super) fn build(asked: &Inside, pkg: &Package, all: &mut [Solid]) -> Result<Vec<Solid>, Error> {
    let b = &pkg.body;
    let outline = Area::about(b.at, [b.x, b.y]);
    let short = b.x.min(b.y);
    let wall = WALL.min(0.05 * short).min(0.1 * (b.z1 - b.z0));
    let gap = (GAP * short).min(MOST_GAP);
    let room = outline.grown(-wall - b.inset());
    let mut entries: Vec<Entry> = Vec::new();
    let mut posts = Vec::new();
    for (n, lead) in pkg.leads() {
        if let Some(own) = entry(n, lead, outline, b) {
            entries.push(own);
        } else if let Some(own) = risen(n, lead, b) {
            let (own, post) = own?;
            entries.push(own);
            posts.push(post);
        } else {
            entries.extend(brazed(n, lead, b));
        }
    }

    let die = die_in(room, asked, b.at, [DIE_SHARE * short; 2])?;
    let pad = die.grown(PAD_RIM * short).within(room);
    let mut frame = Frame {
        solids: Vec::new(),
        entries: &entries,
        outline,
        gap,
        wall,
    };
    let support = frame.on_paddle(b, die, pad, pkg);
    let most = if let BodyKind::Parts = b.kind {
        (CAVITY * (b.z1 - support.top)).min(ceiling(b, 0.0) - support.top) - 0.02
    } else {
        ceiling(b, wall) - support.top
    };
    let thick = thickness(asked, most)?;
    let mut solids = Vec::new();
    if asked.leadframe {
        for side in [Side::Left, Side::Right] {
            frame.along_body(side, pad);
        }
        solids = frame.solids;
        solids.extend(posts);
    }
    if let BodyKind::Parts = b.kind {
        // The case of ceramic is hollow over the pad and the ends of the leads.
        let mut area = pad.grown(gap + PAD_RIM * short).within(room);
        let is_flush = |area: Area| {
            let mut corners = solids.iter().flat_map(|s| &s.vertices);
            corners.any(|p| {
                (0..2).any(|k| {
                    [area.lo[k], area.hi[k]]
                        .iter()
                        .any(|v| (p[k] - v).abs() < FLUSH)
                })
            })
        };
        // A side that a lead ends at, or runs along, is a little further out.
        for _ in 0..4 {
            if is_flush(area) {
                area = area.grown(2.0 * FLUSH).within(room);
            }
        }
        let high = CAVITY * (b.z1 - support.top);
        hollow::cavity(
            all,
            area,
            [support.top, ceiling(b, 0.0).min(support.top + high)],
        );
    }
    let z = [support.top, support.top + thick];
    solids.push(die.solid(DIE, colors::SILICON, Material::Body, z));
    Ok(solids)
}

/// A strip that goes in along `from`, turns at `column`, and goes on to `to`: all of them distances, out
/// from the origin and along the side, with the half widths of the three pieces.
struct Turn {
    /// Where the lead ends, and its middle along the side.
    from: [f64; 2],
    column: f64,
    /// Where the strip ends: at the column, or farther in where `inner` is given.
    to: f64,
    inner: Option<f64>,
    half: [f64; 3],
}

impl Turn {
    /// Its plan where the end of the side that it turns away from is up. What sticks out at a turn is
    /// cut off.
    fn ring(&self) -> Vec<[f64; 2]> {
        let ([out, high], c, [arm, wc, end]) = (self.from, self.column, self.half);
        let turn = arm.min(wc);
        let Some(inner) = self.inner else {
            return vec![
                [out, high + arm],
                [c - wc + turn, high + arm],
                [c - wc, high + arm - turn],
                [c - wc, self.to],
                [c + wc, self.to],
                [c + wc, high - arm],
                [out, high - arm],
            ];
        };
        let first = turn.min((high + arm - self.to - end).max(0.0) / 2.0);
        let last = end.min(wc).min((high - arm - self.to + end).max(0.0) / 2.0);
        let mut ring = vec![
            [out, high + arm],
            [c - wc + first, high + arm],
            [c - wc, high + arm - first],
            [c - wc, self.to + end],
            [inner, self.to + end],
            [inner, self.to - end],
            [c + wc - last, self.to - end],
            [c + wc, self.to - end + last],
            [c + wc, high - arm],
            [out, high - arm],
        ];
        ring.dedup_by(|p, q| (0..2).all(|k| (p[k] - q[k]).abs() < 1e-6));
        ring
    }
}

impl Frame<'_> {
    /// The leads of one side go on to the pad.
    fn along_body(&mut self, side: Side, pad: Area) {
        let entries = self.entries;
        let mut row: Vec<Entry> = entries.iter().filter(|e| e.side == side).copied().collect();
        row.sort_by(|p, q| p.along.total_cmp(&q.along));
        let Some(end) = row.iter().map(|e| e.end).reduce(f64::min) else {
            return;
        };
        let widest = row.iter().map(|e| e.width).fold(0.0, f64::max);
        let pitch = spacing(row.iter().map(|e| e.along)).unwrap_or(2.0 * widest);
        let arm = |e: &Entry| e.width.min(ARM * pitch) / 2.0;
        let [low, high] = pad.along(side);
        let (middle, long) = (f64::midpoint(low, high), (high - low) / 2.0);
        let edge = pad.reach(side);
        // Beside the bar that holds the pad, and beside the pad.
        let bar = edge - pad.size()[0] / 2.0 + wide(self.outline) / 2.0 + self.gap / 2.0;
        let (over, beside) = ((edge - bar).max(0.0), (end - edge - self.gap).max(0.0));

        let mut rest = Vec::new();
        for up in [-1.0, 1.0] {
            // From the end of the body to the middle.
            let mut own: Vec<Entry> = row
                .iter()
                .filter(|e| up * (e.along - middle) > 1e-6)
                .copied()
                .collect();
            own.sort_by(|p, q| (up * q.along).total_cmp(&(up * p.along)));
            let past = |e: &&Entry| {
                up * (e.along - middle) - 2.0 * arm(e) > long + self.gap + LEAST_FINGER
            };
            let most = own.iter().filter(past).count();
            let share = over / (over + beside.min(long)).max(LEAST_FINGER);
            let count = (0..=own.len())
                .rev()
                .find(|n| *n as f64 <= share * own.len() as f64 + 0.5);
            let count = count.unwrap_or(0).min(most);
            let slot = over / count.max(1) as f64;
            for (i, e) in own.iter().take(count).enumerate() {
                let half = METAL * slot / 2.0;
                let turn = Turn {
                    from: [e.end, up * (e.along - middle)],
                    column: bar + slot * (i as f64 + 0.5),
                    to: long + self.gap,
                    inner: None,
                    half: [arm(e), half, half],
                };
                self.turned(e, &turn, [middle, up]);
            }
            rest.extend(own.iter().skip(count).copied());
        }
        rest.extend(row.iter().filter(|e| (e.along - middle).abs() <= 1e-6));
        rest.sort_by(|p, q| p.along.total_cmp(&q.along));
        if beside < LEAST_FINGER {
            return;
        }

        let inner = edge + self.gap;
        let straight = |e: &Entry| (e.along - middle).abs() <= long + 0.1 * pitch;
        if rest.iter().all(straight) {
            for e in &rest {
                let to = [e.along, 2.0 * arm(e)];
                self.strip(&pin(e), *e, [inner, 0.0], to, to);
            }
            return;
        }
        let slot = 2.0 * long / rest.len() as f64;
        let ends = |i: usize| low + slot * (i as f64 + 0.5);
        for up in [-1.0, 1.0] {
            let turns =
                |i: usize, e: &Entry| up * (ends(i) - middle) > 1e-6 && up * e.along > up * middle;
            let own = rest.iter().enumerate().filter(|(i, e)| turns(*i, e));
            let mut own: Vec<(usize, &Entry)> = own.collect();
            own.sort_by(|p, q| (up * q.1.along).total_cmp(&(up * p.1.along)));
            let wide = beside / own.len().max(1) as f64;
            for (k, (i, e)) in own.into_iter().enumerate() {
                let turn = Turn {
                    from: [e.end, up * (e.along - middle)],
                    column: inner + wide * (k as f64 + 0.5),
                    to: up * (ends(i) - middle),
                    inner: Some(inner),
                    half: [arm(e), METAL * wide / 2.0, METAL * slot / 2.0],
                };
                self.turned(e, &turn, [middle, up]);
            }
        }
        let center = rest.iter().find(|e| (e.along - middle).abs() <= 1e-6);
        if let Some(e) = center.filter(|_| rest.len() % 2 == 1) {
            let to = [e.along, (METAL * slot).min(2.0 * arm(e))];
            self.strip(&pin(e), *e, [inner, 0.0], to, to);
        }
    }

    /// Adds a strip that turns, `up` or down from the `middle` of the pad.
    fn turned(&mut self, lead: &Entry, turn: &Turn, [middle, up]: [f64; 2]) {
        if turn.half.iter().any(|w| 2.0 * w < LEAST_FINGER / 2.0) {
            return;
        }
        let there = turn.ring().into_iter().map(|[s, t]| [s, middle + up * t]);
        let ring = lead.side.ring(there);
        let [z0, z1] = lead.z;
        let metal = Material::Metal;
        let solid = Solid::prism(&pin(lead), colors::LEADFRAME, metal, &ring, z0, z1);
        self.solids.push(solid);
    }
}

fn pin(lead: &Entry) -> String {
    format!("pin_{}", lead.number)
}
