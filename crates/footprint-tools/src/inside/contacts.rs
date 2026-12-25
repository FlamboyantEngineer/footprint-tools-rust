//! The contacts of a socket for a pin header: a fork on the end of each pin, whose two tines hold the
//! pin of the header, and a cavity in the housing around it.

use crate::model::colors;
use crate::package::{Body, Lead, Mating, Package, Shape};
use crate::solid::{Material, P3, Solid};
use crate::spec::Inside;

/// Side of a cavity along the row, in pitches, and the least gap from there to a tine.
const CAVITY: f64 = 0.72;
const CLEAR: f64 = 0.03;
/// Least plastic around a cavity, in pitches.
const WALL: f64 = 0.05;
/// Depths from the face of the housing, as shares of its height: the end of the cavity, the root of
/// the slot between the tines, and the end of the fork, which is held in the plastic.
const FLOOR: f64 = 0.8;
const ROOT: f64 = 0.77;
const END: f64 = 0.88;
/// Between the narrow part of an opening and the tips of the tines, as a share of the height.
const BEHIND: f64 = 0.03;
/// Where the tines touch the pin, as a share of their length from the tips.
const TOUCH: f64 = 0.28;

// The others are in sides of the pin that goes in.
/// How long an opening stays narrow after its funnel, and how wide it is at least.
const NECK: f64 = 0.3;
const PASS: f64 = 1.2;
/// Width of a tine in its sheet, and the thickness of that.
const TINE: f64 = 0.3;
const SHEET: f64 = 0.65;
/// Length of the flat that touches the pin.
const FLAT: f64 = 0.5;
/// How far a tine stands off the pin at its tip, and at most between the flat and the root.
const FLARE: f64 = 0.25;
const BOW: f64 = 0.4;
/// Shortest tine.
const LEAST: f64 = 2.5;

/// Straight pieces of each curve of a tine.
const STEPS: usize = 6;

/// The housing of a socket whose contacts are known.
struct Housing<'a> {
    /// The name of its solid.
    name: &'a str,
    min: P3,
    max: P3,
    front: Option<f64>,
    openings: &'a [[f64; 2]],
    wide: [f64; 2],
    funnel: f64,
    mating: Mating,
}

fn housing(body: &Body) -> Option<Housing<'_>> {
    body.parts.iter().find_map(|p| match &p.shape {
        Shape::Socket {
            min,
            max,
            front,
            openings,
            wide,
            deep,
            mating: Some(mating),
        } => Some(Housing {
            name: p.name,
            min: *min,
            max: *max,
            front: *front,
            openings,
            wide: *wide,
            funnel: deep[0],
            mating: *mating,
        }),
        _ => None,
    })
}

/// Whether a body is a socket for a pin header.
pub(super) fn is_socket(body: &Body) -> bool {
    housing(body).is_some()
}

/// Whether [`build`] has made the forks of a socket: its metal goes on past the ends of the pins.
pub(crate) fn drawn(pkg: &Package, all: &[Solid]) -> bool {
    let Some(h) = housing(&pkg.body) else {
        return false;
    };
    let tip = |s: &Solid| {
        let (lo, hi) = s.bounds();
        h.depth(if h.front.is_some_and(|k| k < 0.0) {
            lo
        } else {
            hi
        })
    };
    pkg.leads().any(|(n, lead)| {
        let name = format!("pin_{n}");
        h.end(lead).is_some_and(|e| {
            let mut own = all.iter().filter(|s| s.name == name);
            own.any(|s| tip(s) < h.depth(e) - 0.01)
        })
    })
}

/// How far the tines are from the middle of the pin at the depths of their inner sides, from the tips to
/// the root.
struct Tine {
    line: Vec<[f64; 2]>,
    /// Its width.
    wide: f64,
}

/// A curve from one point to another that is level at both ends: distances from the middle over depths.
fn eased([d0, x0]: [f64; 2], [d1, x1]: [f64; 2]) -> impl Iterator<Item = [f64; 2]> {
    (0..=STEPS).map(move |i| {
        let t = i as f64 / STEPS as f64;
        [d0 + t * (d1 - d0), x0 + t * t * (3.0 - 2.0 * t) * (x1 - x0)]
    })
}

impl Housing<'_> {
    /// The end of a pin in the housing: that of its line which is nearer to the openings.
    fn end(&self, lead: &Lead) -> Option<P3> {
        let Lead::Formed { shapes, .. } = lead else {
            return None;
        };
        shapes.iter().find_map(|s| match s {
            Shape::Rod { path, .. } => {
                let ends = path.first().into_iter().chain(path.last()).copied();
                ends.min_by(|a, b| self.depth(*a).total_cmp(&self.depth(*b)))
            }
            _ => None,
        })
    }

    /// How deep a point is behind the face with the openings.
    fn depth(&self, p: P3) -> f64 {
        match self.front {
            Some(k) if k < 0.0 => p[0] - self.min[0],
            Some(_) => self.max[0] - p[0],
            None => self.max[2] - p[2],
        }
    }

    /// Its height, or its depth when it is open to the front.
    fn height(&self) -> f64 {
        let along = if self.front.is_some() { 0 } else { 2 };
        self.max[along] - self.min[along]
    }

    /// Sides of the narrow part of an opening.
    fn neck(&self) -> f64 {
        self.wide[1].max(PASS * self.mating.pin)
    }

    /// Where the cavities begin behind the face.
    fn shoulder(&self) -> f64 {
        self.funnel + NECK * self.mating.pin
    }

    /// Sides of a cavity along and across the row.
    fn cavity(&self) -> [f64; 2] {
        // Wider than the opening both ways: a step without width would leave its sides without area.
        let least = self.neck() + 2.0 * CLEAR * self.mating.pitch;
        [(CAVITY * self.mating.pitch).max(least), least]
    }

    /// Whether the cavities leave a wall around each.
    fn has_room(&self) -> bool {
        // Of an opening the row is along Y: its second number, or its first in the front.
        let row = usize::from(self.front.is_none());
        let sides = if self.front.is_some() {
            [[self.min[1], self.max[1]], [self.min[2], self.max[2]]]
        } else {
            [[self.min[0], self.max[0]], [self.min[1], self.max[1]]]
        };
        let [along, across] = self.cavity();
        let size = [0, 1].map(|k| if k == row { along } else { across });
        let wall = WALL * self.mating.pitch;
        let clear = |at: &[f64; 2]| {
            (0..2).all(|k| {
                let [lo, hi] = sides[k];
                at[k] - size[k] / 2.0 - wall > lo && at[k] + size[k] / 2.0 + wall < hi
            })
        };
        let apart = |(i, a): (usize, &[f64; 2])| {
            let mut others = self.openings.iter().skip(i + 1);
            others.all(|b| (0..2).any(|k| (a[k] - b[k]).abs() > size[k] + wall))
        };
        self.openings.iter().all(clear) && self.openings.iter().enumerate().all(apart)
    }

    /// The tines, when the housing is high enough for them.
    fn tine(&self) -> Option<Tine> {
        let Mating { pin, pitch } = self.mating;
        let (tip, root) = (
            self.shoulder() + BEHIND * self.height(),
            ROOT * self.height(),
        );
        let long = root - tip;
        let touch = tip + TOUCH * long;
        let flat = [touch - FLAT * pin / 2.0, touch + FLAT * pin / 2.0];
        let (near, wide) = (pin / 2.0, TINE * pin);
        let most = CAVITY * pitch / 2.0 - CLEAR * pitch - wide - near;
        if long < LEAST * pin || flat[0] <= tip || most <= 0.0 {
            return None;
        }
        let flare = near + most.min(FLARE * pin);
        let bow = near + most.min(BOW * pin);
        let mut line: Vec<[f64; 2]> = eased([tip, flare], [flat[0], near]).collect();
        line.extend(eased(
            [flat[1], near],
            [flat[1] + 0.5 * (root - flat[1]), bow],
        ));
        // The root of the slot is round.
        let round = bow.min(0.25 * (root - flat[1]));
        line.extend((0..=STEPS).map(|i| {
            let turn = std::f64::consts::FRAC_PI_2 * i as f64 / STEPS as f64;
            [root - round + round * turn.sin(), bow * turn.cos()]
        }));
        Some(Tine { line, wide })
    }

    /// The fork of the pin that ends at a point.
    fn fork(&self, name: &str, tine: &Tine, end: P3) -> Solid {
        let last = END * self.height();
        // The outer side goes straight down from where it is widest.
        let mut outer: Vec<[f64; 2]> = Vec::new();
        let mut most = 0.0_f64;
        let flat = tine.line.len() - STEPS - 1;
        for (i, [d, x]) in tine.line.iter().enumerate().take(flat) {
            most = if i == 0 { *x } else { most.max(*x) };
            outer.push([*d, x + tine.wide]);
        }
        let base = outer.last().map_or(most, |p| p[1]);
        outer.push([last, base]);
        // One half, from the end of the fork up its outer side and down the inner one, and the other.
        let half: Vec<[f64; 2]> = outer.iter().rev().chain(&tine.line).copied().collect();
        let other = half.iter().rev().skip(1).map(|[d, x]| [-x, -d]);
        let ring: Vec<[f64; 2]> = half.iter().map(|[d, x]| [*x, -d]).chain(other).collect();

        let sheet = SHEET * self.mating.pin;
        let along: P3 = [0.0, 1.0, 0.0];
        // Along the row, and out of the opening; the sheet is as thick as the sweep across both.
        let (out, origin): (P3, P3) = match self.front {
            Some(k) if k < 0.0 => (
                [-1.0, 0.0, 0.0],
                [self.min[0], end[1], end[2] - sheet / 2.0],
            ),
            Some(_) => ([1.0, 0.0, 0.0], [self.max[0], end[1], end[2] + sheet / 2.0]),
            None => ([0.0, 0.0, 1.0], [end[0] - sheet / 2.0, end[1], self.max[2]]),
        };
        let metal = Material::Metal;
        Solid::sweep(
            name,
            colors::LEADFRAME,
            metal,
            &ring,
            origin,
            along,
            out,
            sheet,
        )
    }
}

/// The forks of a socket, and in `all` the housing with a cavity for each. The text is a note for the author
/// of the spec.
pub(super) fn build(
    asked: &Inside,
    pkg: &Package,
    all: &mut [Solid],
) -> (Vec<Solid>, Option<String>) {
    let note = |text: &str| Some(format!("inside: {text}"));
    let Some(h) = housing(&pkg.body) else {
        return (Vec::new(), None);
    };
    if !asked.leadframe {
        let text = "a socket has only its contacts, which leadframe = false leaves out";
        return (Vec::new(), note(text));
    }
    let tine = h.tine().filter(|_| h.has_room());
    let own = all.iter_mut().find(|s| s.name == h.name);
    let (Some(tine), Some(own)) = (tine, own) else {
        let text = "the housing of this socket has no room for its contacts, which are left out";
        return (Vec::new(), note(text));
    };
    let forks = pkg.leads().filter_map(|(n, lead)| {
        let end = h.end(lead)?;
        Some(h.fork(&format!("pin_{n}"), &tine, end))
    });
    let forks = forks.collect();
    let [along, across] = h.cavity();
    let cavity = if h.front.is_some() {
        [along, across]
    } else {
        [across, along]
    };
    let levels = [
        ([h.wide[0].max(h.neck()); 2], 0.0),
        ([h.neck(); 2], h.funnel),
        ([h.neck(); 2], h.shoulder()),
        (cavity, h.shoulder()),
        (cavity, FLOOR * h.height()),
    ];
    let (color, material) = (own.color, own.material);
    *own = Solid::openings(
        h.name, color, material, h.min, h.max, h.front, h.openings, &levels,
    );
    let unused = asked.die.is_some() || asked.die_at.is_some() || asked.die_thickness.is_some();
    let text = "a socket has contacts and no die";
    (forks, unused.then(|| note(text)).flatten())
}
