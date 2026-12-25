//! The contacts of a socket for a pin header: a flat fork on the end of each pin, whose two tines hold the
//! pin of the header, and a cavity in the housing around it. The proportions are those of a maker's drawing
//! of a 2.54 mm socket 8.5 mm high.

use crate::model::colors;
use crate::package::{Body, Lead, Mating, Package, Section, Shape};
use crate::solid::{Material, P3, Solid};
use crate::spec::Inside;

// Along the row, in pitches.
/// Half of a cavity, and half of a fork.
const CAVITY: f64 = 0.375;
const FORK: f64 = 0.355;
/// Between a cavity and what is across the row, and the least plastic around it.
const CLEAR: f64 = 0.03;
const WALL: f64 = 0.05;

// Depths from the face of the housing, as shares of its height.
/// The tips of the tines, and the least from the narrow part of an opening to them.
const TIP: f64 = 0.16;
const BEHIND: f64 = 0.03;
/// The root of the slot between the tines: behind the end of a header's pin.
const ROOT: f64 = 0.73;
/// Where the fork begins to neck down to the tail, and is as narrow as that.
const SHOULDER: f64 = 0.8;
const NARROW: f64 = 0.92;
/// The end of the cavity.
const FLOOR: f64 = 0.93;
/// How long the tail takes to get as thin as the sheet of the fork.
const THINNED: f64 = 0.035;

// In sides of the pin that goes in.
/// How long an opening stays narrow after its funnel, and how wide it is at least.
const NECK: f64 = 0.3;
const PASS: f64 = 1.2;
/// Thickness of the sheet that the fork is cut from.
const SHEET: f64 = 0.65;
/// Lengths of the head of a tine: from its tip to the flat that touches the pin, that, and from there to
/// where the tine is slender.
const LEAD: f64 = 0.95;
const FLAT: f64 = 0.5;
const BACK: f64 = 0.55;
/// Shortest slot.
const LEAST: f64 = 3.5;

// In widths of the head.
/// How far the tip stands off the pin, and the radius of its corners.
const FLARE: f64 = 0.37;
const ROUND: f64 = 0.25;
/// Width of a tine behind its head, and at the root.
const SLENDER: f64 = 0.62;
const STRONG: f64 = 0.75;

/// Straight pieces of each curve of a tine.
const STEPS: usize = 6;

/// The end of a pin in the housing.
struct Tail {
    end: P3,
    /// Its size along the row, and across.
    width: f64,
    thickness: f64,
}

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
        h.tail(lead).is_some_and(|t| {
            let mut own = all.iter().filter(|s| s.name == name);
            own.any(|s| tip(s) < h.depth(t.end) - 0.01)
        })
    })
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
    fn tail(&self, lead: &Lead) -> Option<Tail> {
        let Lead::Formed { shapes, .. } = lead else {
            return None;
        };
        shapes.iter().find_map(|s| match s {
            Shape::Rod { path, section, .. } => {
                let ends = path.first().into_iter().chain(path.last()).copied();
                let end = ends.min_by(|a, b| self.depth(*a).total_cmp(&self.depth(*b)))?;
                let [width, thickness] = match section {
                    Section::Flat { width, thickness } => [*width, *thickness],
                    Section::Round(d) => [*d, *d],
                };
                Some(Tail {
                    end,
                    width,
                    thickness,
                })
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
        [(2.0 * CAVITY * self.mating.pitch).max(least), least]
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

    /// One tine, as distances from the middle over depths: from its outer
    /// side, around its tip and down to the root of the slot. `None` when
    /// the housing is too low for it.
    fn tine(&self) -> Option<Vec<[f64; 2]>> {
        let Mating { pin, pitch } = self.mating;
        let high = self.height();
        let tip = (TIP * high).max(self.shoulder() + BEHIND * high);
        let root = ROOT * high;
        let (near, half) = (pin / 2.0, FORK * pitch);
        let head = half - near;
        if root - tip < LEAST * pin || head <= 0.0 {
            return None;
        }
        let round = ROUND * head;
        let quarter = |i: usize| (std::f64::consts::FRAC_PI_2 * i as f64 / STEPS as f64).sin_cos();
        let mut line: Vec<[f64; 2]> = Vec::new();
        line.extend((0..=STEPS).map(|i| {
            let (sin, cos) = quarter(i);
            [tip + round * (1.0 - sin), half - round * (1.0 - cos)]
        }));
        let flare = near + FLARE * head;
        line.extend((0..STEPS).map(|i| {
            let (sin, cos) = quarter(i);
            [tip + round * (1.0 - cos), flare + round * (1.0 - sin)]
        }));
        let flat = [tip + LEAD * pin, tip + (LEAD + FLAT) * pin];
        line.extend(eased([tip + round, flare], [flat[0], near]));
        let slot = half - SLENDER * head;
        line.extend(eased([flat[1], near], [flat[1] + BACK * pin, slot]));
        // The root of the slot is round.
        let radius = half - STRONG * head;
        line.extend((0..=STEPS).map(|i| {
            let (sin, cos) = quarter(i);
            [root - radius * (1.0 - sin), radius * cos]
        }));
        Some(line)
    }

    /// The pieces of the fork of a pin: the flat tines, the ramp where they get as thick as the tail, and
    /// what of the taper is that thick.
    fn fork(&self, name: &str, tine: &[[f64; 2]], tail: &Tail) -> [Solid; 3] {
        let high = self.height();
        let end = self.depth(tail.end);
        let thin = end - THINNED * high;
        // The taper ends inside the tail, whose sides it goes into.
        let shoulder = [(SHOULDER * high).min(thin), FORK * self.mating.pitch];
        let foot = [(NARROW * high).max(end + THINNED * high), 0.45 * tail.width];
        let wide = |depth: f64| {
            let share = (depth - shoulder[0]) / (foot[0] - shoulder[0]);
            shoulder[1] + share * (foot[1] - shoulder[1])
        };
        let mirrored = |half: &[[f64; 2]], skip: usize| -> Vec<[f64; 2]> {
            let other = half.iter().rev().skip(skip).map(|[d, x]| [-x, -d]);
            half.iter().map(|[d, x]| [*x, -d]).chain(other).collect()
        };
        let mut half = vec![[thin, wide(thin)], shoulder];
        half.dedup();
        half.extend(tine);
        // The root of the slot is in the middle, and is there once.
        let tines = mirrored(&half, 1);
        let taper = mirrored(&[foot, [end, wide(end)]], 0);

        let (thick, flat) = (tail.thickness / 2.0, SHEET * self.mating.pin / 2.0);
        let ramp = [[-thick, -end], [thick, -end], [flat, -thin], [-flat, -thin]];

        let row: P3 = [0.0, 1.0, 0.0];
        // Out of the opening, and square to that and the row, from the point of the face over the pin.
        let [x, y, z] = tail.end;
        let (out, side, face): (P3, P3, P3) = if let Some(k) = self.front {
            let (k, x) = if k < 0.0 {
                (-1.0, self.min[0])
            } else {
                (1.0, self.max[0])
            };
            ([k, 0.0, 0.0], [0.0, 0.0, -k], [x, y, z])
        } else {
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [x, y, self.max[2]])
        };
        // The sweeps go to the side and, for the ramp, against the row.
        let from = |way: P3, by: f64| [0, 1, 2].map(|i| face[i] + way[i] * by);
        let (color, metal) = (colors::LEADFRAME, Material::Metal);
        let sheet = |ring: &[[f64; 2]], half: f64| {
            let origin = from(side, -half);
            Solid::sweep(name, color, metal, ring, origin, row, out, 2.0 * half)
        };
        let (origin, long) = (from(row, wide(end)), 2.0 * wide(end));
        let mut ramp = Solid::sweep(name, color, metal, &ramp, origin, side, out, long);
        // Its sides go on along those of the taper.
        for v in &mut ramp.vertices {
            let at = wide(self.depth(*v));
            v[1] = y + at.copysign(v[1] - y);
        }
        [sheet(&tines, flat), ramp, sheet(&taper, thick)]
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
        let tail = h.tail(lead)?;
        Some(h.fork(&format!("pin_{n}"), &tine, &tail))
    });
    let forks = forks.flatten().collect();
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
