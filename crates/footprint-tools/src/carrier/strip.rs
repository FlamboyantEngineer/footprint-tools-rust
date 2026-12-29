//! The strip of tape: a web with open holes and embossed pockets, and its bend onto the roll.

use std::f64::consts::FRAC_PI_3;

use ecad_model::geometry::{Coord, Point, to_mm as mm};

use super::surface::{Surface, Xy};
use super::{Colors, FILM, Feed, Film, Sample, TAPE, Tape};
use crate::component::{Error, NamedMesh, Rule, Subject};
use crate::plan::circle;
use crate::solid::P3;

/// Hard limits, whatever the caller allows.
const MOST_POCKETS: u32 = 512;
const MOST_HOLES: u32 = 1024;
/// Facets of a sprocket hole, and of the bend.
const HOLE: usize = 32;
const BEND: usize = 16;

/// Where everything on the strip goes, in nanometres.
pub(super) struct Layout {
    pub(super) start: Coord,
    pub(super) end: Coord,
    pub(super) centers: Vec<Point>,
    /// Centres of the sprocket holes along X.
    holes: Vec<Coord>,
}

pub(super) fn layout(tape: &Tape, sample: &Sample) -> Result<Layout, Error> {
    let fail = |detail| Err(Error::new(Rule::Count, Subject::Tape, detail));
    let most = sample.max_pockets.min(MOST_POCKETS);
    if !(1..=most).contains(&sample.pockets) {
        return fail(format!(
            "{} pockets to draw, not 1 to {most}",
            sample.pockets
        ));
    }
    let pitch = tape.pocket_pitch;
    let first = tape.first_pocket;
    let along = |i: u32| first.x + tape.feed.sign() * Coord::from(i) * pitch;
    let centers: Vec<Point> = (0..sample.pockets)
        .map(|i| Point::new(along(i), first.y))
        .collect();
    let ends = [first.x, along(sample.pockets - 1)];
    // Half a pitch past the pockets at both ends, then to the middle between two holes.
    let step = tape.holes.pitch;
    let nearest = |x2: Coord| {
        // `x2` is twice the place, so that half a pitch stays whole. Halves round up.
        (x2 - 2 * tape.holes.first + step).div_euclid(2 * step)
    };
    let low = nearest(2 * ends[0].min(ends[1]) - pitch);
    let high = nearest(2 * ends[0].max(ends[1]) + pitch);
    let most = sample.max_holes.min(MOST_HOLES);
    let count = high - low + 1;
    if count > Coord::from(most) {
        return fail(format!("{count} sprocket holes to draw, more than {most}"));
    }
    let holes: Vec<Coord> = (low..=high).map(|i| tape.holes.first + i * step).collect();
    let start = holes[0] - step / 2;
    let end = holes[holes.len() - 1] + step / 2;
    Ok(Layout {
        start,
        end,
        centers,
        holes,
    })
}

fn rect(x: [f64; 2], y: [f64; 2]) -> Vec<Xy> {
    vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
}

/// The strip and the bend. `fill` is the radius of the roll and `axle` its axis.
pub(super) fn tape(
    t: &Tape,
    layout: &Layout,
    fill: f64,
    axle: P3,
    colors: Colors,
) -> Result<Vec<NamedMesh>, Error> {
    let [a, b, depth] = t.cavity.map(mm);
    let (width, gauge) = (mm(t.width), mm(t.gauge));
    let (row, r) = (mm(t.row()), mm(t.holes.diameter) / 2.0);
    let y = mm(t.first_pocket.y);
    let (start, end) = (mm(layout.start), mm(layout.end));
    // The drawing gives the inside of the pockets: the outside of their walls is as thick as
    // the web, or what fits beside the next pocket, the holes and the edges.
    let last = layout.centers.len() - 1;
    let ends = [layout.centers[0].x, layout.centers[last].x].map(mm);
    let beside = (ends[0].min(ends[1]) - start).min(end - ends[0].max(ends[1])) - a / 2.0;
    let across = y.min(width - y).min((row - y).abs() - r) - b / 2.0;
    let wall = gauge
        .min(0.4 * (mm(t.pocket_pitch) - a))
        .min(0.8 * across)
        .min(0.8 * beside);
    if wall < 0.001 {
        let detail = "there is no room for the walls of the pockets";
        return Err(Error::new(Rule::Layout, Subject::Tape, detail));
    }

    let mut web = Surface::default();
    let mut holes = Surface::default();
    let mut inside = Surface::default();
    let mut outside = Surface::default();
    let mut top = vec![rect([start, end], [0.0, width])];
    web.wall(&top[0], -gauge, 0.0, true, false);
    for x in &layout.holes {
        let ring = circle([mm(*x), row], r, HOLE);
        holes.wall(&ring, -gauge, 0.0, false, true);
        top.push(ring);
    }
    let mut bottom = top.clone();
    for center in &layout.centers {
        let x = mm(center.x);
        let cavity = |grow: f64| {
            let (u, v) = (a / 2.0 + grow, b / 2.0 + grow);
            rect([x - u, x + u], [y - v, y + v])
        };
        let (inner, outer) = (cavity(0.0), cavity(wall));
        inside.wall(&inner, -depth, 0.0, false, false);
        inside.flat(std::slice::from_ref(&inner), -depth, true);
        outside.wall(&outer, -depth - gauge, -gauge, true, false);
        outside.flat(std::slice::from_ref(&outer), -depth - gauge, false);
        top.push(inner);
        bottom.push(outer);
    }
    web.flat(&top, 0.0, true);
    web.flat(&bottom, -gauge, false);
    let finish = colors.finish(TAPE);
    let still = |p| p;
    Ok(vec![
        web.finish("tape-web", finish, still, [0.0; 3]),
        holes.finish("tape-sprockets", finish, still, [0.0; 3]),
        inside.finish("tape-cavities", finish, still, [0.0; 3]),
        outside.finish("tape-embossing", finish, still, [0.0; 3]),
        bend(t, fill).finish("tape-return", finish, super::spool::upright, axle),
    ])
}

/// The web beyond the strip, from flat on top of the roll down onto it, in the reel's frame.
fn bend(t: &Tape, fill: f64) -> Surface {
    let sign = match t.feed {
        Feed::PositiveX => 1.0,
        Feed::NegativeX => -1.0,
    };
    let (gauge, depth, half) = (mm(t.gauge), mm(t.cavity[2]), mm(t.width) / 2.0);
    let at = |i: usize, offset: f64| {
        let u = i as f64 / BEND as f64;
        let angle = u * FRAC_PI_3;
        let r = fill + depth * (1.0 - u * u * (3.0 - 2.0 * u)) + offset;
        [sign * r * angle.sin(), r * angle.cos()]
    };
    let mut section: Vec<Xy> = (0..=BEND).map(|i| at(i, gauge)).collect();
    section.extend((0..=BEND).rev().map(|i| at(i, 0.0)));
    let mut s = Surface::default();
    s.wall(&section, -half, half, true, false);
    let section = [section];
    s.flat(&section, half, true);
    s.flat(&section, -half, false);
    s
}

/// The cover film on top of the strip.
pub(super) fn film(t: &Tape, film: Film, layout: &Layout, colors: Colors) -> Vec<NamedMesh> {
    let (y, half) = (mm(t.first_pocket.y), mm(film.width) / 2.0);
    let ring = [rect(
        [mm(layout.start), mm(layout.end)],
        [y - half, y + half],
    )];
    let mut s = Surface::default();
    let top = mm(film.thickness);
    s.wall(&ring[0], 0.0, top, true, false);
    s.flat(&ring, top, true);
    s.flat(&ring, 0.0, false);
    vec![s.finish("film", colors.finish(FILM), |p| p, [0.0; 3])]
}
