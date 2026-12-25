//! The contacts of a socket for a pin header: each pin is a flat strip that ends in a fork, whose two tines hold the
//! pin of the header, and a cavity in the housing around it. The proportions are those of a maker's drawing
//! of a 2.54 mm socket 8.5 mm high.

use crate::model::shape_solid;
use crate::package::{Body, Lead, Mating, Package, Shape};
use crate::solid::{P3, Solid};
use crate::spec::{Contact, Inside};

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
// In sides of the pin that goes in.
/// How long an opening stays narrow after its funnel, and how wide it is at least.
const NECK: f64 = 0.3;
const PASS: f64 = 1.2;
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
        h.end(lead).is_some_and(|(_, end)| {
            let mut own = all.iter().filter(|s| s.name == name);
            own.any(|s| tip(s) < h.depth(end) - 0.01)
        })
    })
}

impl Housing<'_> {
    /// The shape of a pin and its end in the housing: that of its line which is nearer to the openings.
    fn end<'a>(&self, lead: &'a Lead) -> Option<(&'a Shape, P3)> {
        let Lead::Formed { shapes, .. } = lead else {
            return None;
        };
        shapes.iter().find_map(|s| match s {
            Shape::Rod { path, .. } => {
                let ends = path.first().into_iter().chain(path.last()).copied();
                let end = ends.min_by(|a, b| self.depth(*a).total_cmp(&self.depth(*b)))?;
                Some((s, end))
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

    /// The axis that the openings are along.
    fn axis(&self) -> usize {
        if self.front.is_some() { 0 } else { 2 }
    }

    /// Its height, or its depth when it is open to the front.
    fn height(&self) -> f64 {
        self.max[self.axis()] - self.min[self.axis()]
    }

    /// The point `depth` behind the face with the openings, `row` along it and else where `p` is.
    fn behind(&self, p: P3, depth: f64, row: f64) -> P3 {
        match self.front {
            Some(k) if k < 0.0 => [self.min[0] + depth, row, p[2]],
            Some(_) => [self.max[0] - depth, row, p[2]],
            None => [p[0], row, self.max[2] - depth],
        }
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

    /// Half of the outline of the fork, as distances from the middle over depths: from where it is as wide
    /// as it gets up its outer side, around the tip of its tine and down to the middle of the root. Its
    /// curves have few pieces, as a board can have hundreds of these. A simplified one has straight tines,
    /// which touch the pin all along, and a square slot. `None` when the housing is too low for it.
    fn tine(&self, contact: Contact) -> Option<Vec<[f64; 2]>> {
        let Mating { pin, pitch, .. } = self.mating;
        let high = self.height();
        let tip = (TIP * high).max(self.shoulder() + BEHIND * high);
        let root = ROOT * high;
        let (near, half) = (pin / 2.0, FORK * pitch);
        let head = half - near;
        if root - tip < LEAST * pin || head <= 0.0 {
            return None;
        }
        if contact == Contact::Simplified {
            return Some(vec![
                [SHOULDER * high, half],
                [tip, half],
                [tip, near],
                [root, near],
            ]);
        }
        let round = ROUND * head;
        let flare = near + FLARE * head;
        let flat = tip + LEAD * pin;
        // The root of the slot is round.
        let radius = half - STRONG * head;
        let turn = std::f64::consts::FRAC_1_SQRT_2 * radius;
        Some(vec![
            [SHOULDER * high, half],
            [tip + round, half],
            [tip, half - round],
            [tip, flare + round],
            [tip + round, flare],
            [flat, near],
            [flat + FLAT * pin, near],
            [flat + (FLAT + BACK) * pin, half - SLENDER * head],
            [root - radius, radius],
            [root - radius + turn, turn],
            [root, 0.0],
        ])
    }

    /// Makes a fork of the end of a pin, whose flat sides go on around it: one solid without a joint.
    fn forked(&self, pin: &mut Solid, tine: &[[f64; 2]]) {
        let least = |f: &[u32]| {
            let depths = f.iter().filter_map(|i| pin.vertices.get(*i as usize));
            let depths = depths.map(|p| self.depth(*p));
            depths.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], d| {
                [lo.min(d), hi.max(d)]
            })
        };
        let ends = pin.faces.iter().map(|f| least(f)[1]);
        let Some((cap, _)) = ends.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return;
        };
        let cap = pin.faces.remove(cap);
        for i in &cap {
            let v = &mut pin.vertices[*i as usize];
            *v = self.behind(*v, NARROW * self.height(), v[1]);
        }
        let middle = cap
            .iter()
            .map(|i| pin.vertices[*i as usize][1])
            .sum::<f64>()
            / cap.len() as f64;
        // The two edges of the end that run along the row, each the end of a flat side.
        let mut rims: Vec<Vec<u32>> = Vec::with_capacity(2);
        for k in 0..cap.len() {
            // A side has the edge the other way round than the end.
            let (to, from) = (cap[k], cap[(k + 1) % cap.len()]);
            let (a, b) = (pin.vertices[from as usize], pin.vertices[to as usize]);
            if (a[1] - b[1]).abs() < 1e-9 {
                continue;
            }
            let way = (a[1] - middle).signum();
            // A point in the middle is there once.
            let back = tine.iter().rev().filter(|[_, x]| *x > 0.0);
            let back = back.map(|[d, x]| [*d, -x]);
            let mut rim = vec![from];
            for [depth, x] in tine.iter().copied().chain(back) {
                rim.push(pin.vertices.len() as u32);
                pin.vertices.push(self.behind(a, depth, middle + way * x));
            }
            rim.push(to);
            for f in &mut pin.faces {
                let n = f.len();
                let edge = (0..n).find(|i| f[*i] == from && f[(i + 1) % n] == to);
                if let Some(i) = edge {
                    let rest = f.split_off(i + 1);
                    f.extend(&rim[1..rim.len() - 1]);
                    f.extend(rest);
                }
            }
            rims.push(rim);
        }
        let [one, other] = rims.as_slice() else {
            return;
        };
        // The edges of the sheet all around the fork.
        let other: Vec<u32> = other.iter().rev().copied().collect();
        for (p, q) in one.windows(2).zip(other.windows(2)) {
            if let ([a, b], [c, d]) = (p, q) {
                pin.faces.push(vec![*b, *a, *c, *d]);
            }
        }
    }
}

/// The pins of a socket with a fork each, taken out of `all`, where the housing gets a cavity for each. The
/// text is a note for the author of the spec.
pub(super) fn build(
    asked: &Inside,
    pkg: &Package,
    all: &mut Vec<Solid>,
) -> (Vec<Solid>, Option<String>) {
    let note = |text: &str| Some(format!("inside: {text}"));
    let Some(h) = housing(&pkg.body) else {
        return (Vec::new(), None);
    };
    if !asked.leadframe {
        let text = "a socket has only its contacts, which leadframe = false leaves out";
        return (Vec::new(), note(text));
    }
    let tine = h.tine(asked.contact).filter(|_| h.has_room());
    let own = all.iter_mut().find(|s| s.name == h.name);
    let (Some(tine), Some(own)) = (tine, own) else {
        let text = "the housing of this socket has no room for its contacts, which are left out";
        return (Vec::new(), note(text));
    };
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
    let forks = pkg.leads().filter_map(|(n, lead)| {
        let (shape, _) = h.end(lead)?;
        let name = format!("pin_{n}");
        let own = all.iter().find(|s| s.name == name)?;
        let mut pin = shape_solid(&name, own.color, own.material, shape, None);
        h.forked(&mut pin, &tine);
        Some(pin)
    });
    let forks: Vec<Solid> = forks.collect();
    all.retain(|s| forks.iter().all(|f| f.name != s.name));
    let unused = asked.die.is_some() || asked.die_at.is_some() || asked.die_thickness.is_some();
    let text = "a socket has contacts and no die";
    (forks, unused.then(|| note(text)).flatten())
}
