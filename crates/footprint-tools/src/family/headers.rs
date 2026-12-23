//! Pin headers, box headers and sockets, through the board or on it.
//!
//! No standard gives their sizes. The usual ones are those that several makers share.

use super::forms::{PARTS, Place, bent, block, body, part, rod, tipped};
use super::surface::land_of;
use super::through::{Pin, boxed, courtyard, invalid, plated_within};
use super::{Dims, Options, Raw, Slot, along_positions, hundredths};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::ipc::{Ipc, LeadFamily};
use crate::package::{Body, Part, PlateAxis, Shape, Side};
use crate::panel::Panel;
use crate::solid::Material;
use crate::spec::Face;

/// The usual hole of a header, which its usual pin of 0.64 mm goes through, mm. Thinner pins get
/// no larger one.
const DRILL: f64 = 1.0;

/// What the prefix of a header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is an independent part of the prefix"
)]
pub(crate) struct Kind {
    /// Soldered on the board, not through it.
    pub on_board: bool,
    /// Takes pins instead of having them.
    pub socket: bool,
    /// Has a wall around its pins.
    pub shrouded: bool,
    /// Its pins are parallel to the board.
    pub right_angle: bool,
    /// The first pin of a single row on the board points to the right.
    pub from_right: bool,
}

impl Kind {
    pub fn of(prefix: &str) -> Self {
        let plain = prefix.strip_prefix("SM");
        let rest = plain.unwrap_or(prefix);
        let rest = rest.strip_prefix("HDR").unwrap_or(rest);
        Kind {
            on_board: plain.is_some(),
            socket: rest.starts_with('S'),
            shrouded: rest.starts_with('B'),
            right_angle: rest.trim_start_matches(['S', 'B']).starts_with("RA"),
            from_right: rest.ends_with("VR"),
        }
    }
}

/// Usual sizes of a header at one pitch. Pairs are for a single row and for more.
struct Usual {
    pitch: f64,
    pin: f64,
    /// Width of the housing beyond the distance between its outer rows.
    width: [f64; 2],
    socket_width: [f64; 2],
    /// Height of the housing, and of the pins over it.
    base: f64,
    above: f64,
    /// Length of the pins under the board's surface.
    tail: f64,
    /// Depth of the housing of a right-angle header, from the last row to it, and the length of
    /// the pins past it.
    depth: [f64; 2],
    offset: f64,
    mating: f64,
    /// From the row of pins to the end of a lead on the board, and how high that holds the housing.
    reach: [f64; 2],
    raise: f64,
}

const USUAL: [Usual; 4] = [
    Usual {
        pitch: 2.54,
        pin: 0.64,
        width: [2.54, 2.54],
        socket_width: [2.54, 2.54],
        base: 2.54,
        above: 6.0,
        tail: 3.3,
        depth: [2.54, 2.54],
        offset: 1.5,
        mating: 6.0,
        reach: [2.82, 2.82],
        raise: 0.76,
    },
    Usual {
        pitch: 2.0,
        pin: 0.5,
        width: [2.0, 2.0],
        socket_width: [2.0, 2.0],
        base: 2.0,
        above: 4.0,
        tail: 2.8,
        depth: [1.5, 2.0],
        offset: 1.5,
        mating: 4.2,
        reach: [2.35, 2.35],
        raise: 0.55,
    },
    Usual {
        pitch: 1.27,
        pin: 0.4,
        width: [2.1, 2.13],
        socket_width: [1.8, 1.8],
        base: 1.0,
        above: 3.0,
        tail: 2.3,
        depth: [1.0, 1.0],
        offset: 0.8,
        mating: 4.0,
        reach: [2.65, 2.35],
        raise: 0.45,
    },
    Usual {
        pitch: 1.0,
        pin: 0.3,
        width: [1.27, 1.3],
        socket_width: [1.5, 1.5],
        base: 1.0,
        above: 3.8,
        tail: 3.0,
        depth: [1.0, 1.0],
        offset: 0.7,
        mating: 2.0,
        reach: [1.6, 1.9],
        raise: 0.35,
    },
];

/// Usual sizes of a box header at one pitch.
struct UsualBox {
    pitch: f64,
    /// Its length and width beyond the distances between its outer pins.
    length: f64,
    width: f64,
    height: f64,
    floor: f64,
    wall: f64,
    notch: f64,
    /// From its back to the tips of the pins.
    tips: f64,
    tail: f64,
    offset: f64,
    /// From the outer row to the end of a lead on the board.
    reach: f64,
}

const USUAL_BOX: [UsualBox; 3] = [
    UsualBox {
        pitch: 2.54,
        length: 10.16,
        width: 6.3,
        height: 8.8,
        floor: 2.35,
        wall: 1.2,
        notch: 4.5,
        tips: 8.2,
        tail: 3.3,
        offset: 1.84,
        reach: 4.7,
    },
    UsualBox {
        pitch: 2.0,
        length: 4.65,
        width: 4.3,
        height: 6.4,
        floor: 1.7,
        wall: 0.9,
        notch: 2.6,
        tips: 5.6,
        tail: 2.8,
        offset: 1.5,
        reach: 3.4,
    },
    UsualBox {
        pitch: 1.27,
        length: 4.27,
        width: 4.08,
        height: 5.4,
        floor: 1.4,
        wall: 1.0,
        notch: 1.9,
        tips: 4.4,
        tail: 3.0,
        offset: 1.2,
        reach: 2.9,
    },
];

/// The entry whose pitch is nearest in proportion, and how much larger `e` is.
fn nearest<T>(all: &[T], pitch: impl Fn(&T) -> f64, e: f64) -> (&T, f64) {
    let far = |t: &T| (pitch(t) / e).ln().abs();
    let best = (all.iter())
        .reduce(|a, b| if far(b) < far(a) { b } else { a })
        .unwrap_or(&all[0]);
    let k = e / pitch(best);
    (best, if (k - 1.0).abs() < 0.03 { 1.0 } else { k })
}

/// Height of the housing of a socket, in pitches.
const SOCKET_HEIGHT: f64 = 3.35;
/// Pitch from which the pins are those of 3.96 mm headers, and their side.
const WIDE_PITCH: f64 = 3.9;
const WIDE_PIN: f64 = 1.14;

/// The usual side of the square pins of a header with the pitch `e`: 0.64 mm at 2.54 mm.
fn header_pin(e: f64) -> f64 {
    match nearest(&USUAL, |u| u.pitch, e) {
        _ if e >= WIDE_PITCH => WIDE_PIN,
        (u, _) if u.pitch > 2.5 && e > 2.5 => u.pin,
        (u, k) => (u.pin * k * 100.0).round() / 100.0,
    }
}

/// The usual size of a header behind one symbol of its table.
pub(crate) fn usual(prefix: &str, [rows, pins]: [usize; 2], [e, e1]: [f64; 2], s: &str) -> f64 {
    let kind = Kind::of(prefix);
    let many = usize::from(rows > 1);
    let between = (rows.max(1) - 1) as f64 * e1;
    let along = (pins.max(1) - 1) as f64 * e;
    let (u, k) = nearest(&USUAL, |u| u.pitch, e);
    if s == "b" {
        return header_pin(e);
    }
    if kind.shrouded {
        let (b, k) = nearest(&USUAL_BOX, |b| b.pitch, e);
        let width = between + k * b.width;
        return match s {
            "D" => along + k * b.length,
            "E" if kind.right_angle => k * b.height,
            "A" if kind.right_angle => width,
            "E" => width,
            "A" => k * b.height + usual(prefix, [rows, pins], [e, e1], "A1"),
            "A1" if kind.on_board => 0.4 * k,
            "A2" => k * b.floor,
            "A3" => k * b.tips,
            "T" => k * b.wall,
            "N" => k * b.notch,
            "F" => k * b.offset,
            "L" => k * b.tail,
            "S" => between + 2.0 * k * b.reach,
            "Lp" => k * b.reach - 1.4 * header_pin(e),
            _ => 0.0,
        };
    }
    let width = if kind.socket { u.socket_width } else { u.width }[many];
    match s {
        "D" => along + e,
        "E" if kind.right_angle && kind.socket => SOCKET_HEIGHT * e,
        "E" if kind.right_angle => k * u.depth[many],
        "A" if kind.right_angle => between + k * width,
        "E" => between + k * width,
        "A1" if kind.on_board => k * u.raise,
        "A2" if kind.socket => SOCKET_HEIGHT * e,
        "A2" => k * u.base,
        "A3" => e,
        "A" => {
            let raise = if kind.on_board { k * u.raise } else { 0.0 };
            raise
                + if kind.socket {
                    SOCKET_HEIGHT * e
                } else {
                    k * (u.base + u.above)
                }
        }
        "F" => k * u.offset,
        "L1" => k * u.mating,
        "L" => k * u.tail,
        "S" => between + 2.0 * k * u.reach[many],
        "Lp" => k * u.reach[many] - 1.4 * header_pin(e),
        _ => 0.0,
    }
}

/// The sizes of a header, usual where the table has none.
struct Sizes<'a> {
    d: &'a Dims<'a>,
    prefix: &'a str,
    count: [usize; 2],
    pitch: [f64; 2],
}

impl Sizes<'_> {
    fn get(&self, s: &str) -> Dim {
        let usual = || usual(self.prefix, self.count, self.pitch, s);
        self.d.get(s).unwrap_or_else(|| Dim::basic(usual()))
    }
}

pub(super) fn header(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    [rows, pins]: [usize; 2],
) -> Result<Raw, Error> {
    if !(1..=8).contains(&rows) || pins == 0 {
        return invalid(format!(
            "a header has 1 to 8 rows of pins, not {rows} rows of {pins}"
        ));
    }
    let kind = Kind::of(prefix);
    if kind.on_board && rows > 2 {
        return invalid(format!(
            "the leads of a header on the board come out of 1 or 2 rows, not {rows}"
        ));
    }
    if kind.on_board && kind.right_angle {
        return invalid("a header on the board has upright pins");
    }
    let (e, a) = (d.need("e")?.nominal(), d.need("A")?);
    let across = d.get("e1").map_or(e, |v| v.nominal());
    let sizes = Sizes {
        d,
        prefix,
        count: [rows, pins],
        pitch: [e, across],
    };
    let b = sizes.get("b");
    let (long, wide) = (sizes.get("D"), sizes.get("E"));
    let mut notes = Vec::new();
    let last = (rows as f64 - 1.0) / 2.0 * across;
    let top = a.pick(pick);
    let raise = if kind.on_board {
        sizes.get("A1").pick(pick)
    } else {
        0.0
    };
    let house = House {
        kind,
        sizes: &sizes,
        pick,
        size: [wide.pick(pick), long.pick(pick)],
        z: [raise, top],
        last,
        near: last + sizes.get("F").nominal(),
        way: if kind.socket { -1.0 } else { 1.0 },
    };
    if top <= raise {
        return invalid("the height A is not above the standoff A1");
    }
    let mut package = house.body()?;
    // Where the pins of a header begin and end, at each height or depth.
    let ends = house.ends();
    let (slots, excess) = if kind.on_board {
        let slots = house.on_board(o, b, ends[1]);
        let half = sizes.get("S").maximum() / 2.0;
        let side = (pins as f64 - 1.0) / 2.0 * e + b.maximum() / 2.0;
        package.reach = Some([[-half, -side], [half, side]]);
        slots
    } else {
        (house.through(o, b, ends[1], &mut notes), courtyard(o))
    };
    let pitch = if (across - e).abs() < 0.005 || rows == 1 {
        hundredths(e)
    } else {
        format!("{}X{}", hundredths(across), hundredths(e))
    };
    let stem = format!(
        "{prefix}{{n}}W{}P{pitch}_{rows}X{pins}_{}X{}X{}{{f}}",
        hundredths(b.nominal()),
        hundredths(long.nominal()),
        hundredths(wide.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw {
        pitch: Some(e),
        notes,
        ..Raw::new(slots, package, excess, stem)
    })
}

/// A header at one pick of its table.
struct House<'a> {
    kind: Kind,
    sizes: &'a Sizes<'a>,
    pick: Pick,
    /// Size of the housing along X and Y.
    size: [f64; 2],
    /// Its lowest and the highest point of the part.
    z: [f64; 2],
    /// From the middle to the outer rows, and to the housing of a right-angle one.
    last: f64,
    near: f64,
    /// The side that a right-angle one points to, and the first row is away from. A socket is
    /// numbered as the header that goes into it, seen from the other side.
    way: f64,
}

impl House<'_> {
    fn at(&self, s: &str) -> f64 {
        self.sizes.get(s).pick(self.pick)
    }

    /// The height of the housing itself. That of a socket is all of it, unless the table gives it a
    /// height of its own, on spacers.
    fn own(&self) -> f64 {
        let all = self.z[1] - self.z[0];
        let given = !self.kind.socket || self.sizes.d.get("A2").is_some();
        if given { self.at("A2").min(all) } else { all }
    }

    /// The height of each row of a right-angle header. The one next to the housing is the lowest.
    fn layer(&self, row: usize) -> f64 {
        let [rows, _] = self.sizes.count;
        self.z[1] / 2.0 + ((rows - 1) as f64 / 2.0 - row as f64) * self.sizes.pitch[1]
    }

    /// The top of the housing, and where the pins end over the board or away from the rows.
    fn ends(&self) -> [f64; 2] {
        let Kind {
            socket,
            shrouded,
            right_angle,
            ..
        } = self.kind;
        let [z0, top] = self.z;
        let own = self.own();
        let depth = self.sizes.get("E").nominal();
        match (socket, right_angle) {
            (true, true) => [top, self.near + 0.3 * depth],
            (true, false) => [top, top - 0.85 * own],
            (false, true) if shrouded => [top, self.near + self.at("A3")],
            (false, true) => [top, self.near + depth + self.sizes.get("L1").nominal()],
            (false, false) if shrouded => [top, z0 + self.at("A3")],
            (false, false) => [z0 + own, top],
        }
    }

    /// The rows of the pins and their places, in the order of their numbers.
    fn places(&self) -> impl Iterator<Item = (usize, [f64; 2])> {
        let [rows, pins] = self.sizes.count;
        let [e, across] = self.sizes.pitch;
        let (way, last) = (self.way, self.last);
        along_positions(pins, e)
            .flat_map(move |along| (0..rows).map(move |r| (r, along)))
            .map(move |(r, along)| (r, [way * (r as f64 * across - last), -along]))
    }

    fn through(&self, o: &Options, b: Dim, end: f64, notes: &mut Vec<String>) -> Vec<Slot> {
        let pick = self.pick;
        let pin = Pin::Square(b);
        let [rows, pins] = self.sizes.count;
        let [e, across] = self.sizes.pitch;
        let down = -self.at("L");
        let one = |n: usize, p: f64| if n > 1 { p } else { f64::INFINITY };
        let pitch = [one(rows, across), one(pins, e)];
        let hole = plated_within(o, pin, pitch, DRILL, notes);
        (self.places().enumerate())
            .map(|(i, (row, at))| {
                let id = (i + 1).to_string();
                let shape = if self.kind.right_angle {
                    let z = self.layer(row);
                    let line = [[0.0, down], [0.0, z], [end - self.way * at[0], z]];
                    let line = bent(&line, 0.8 * b.pick(pick));
                    rod(at, [self.way, 0.0], &line, pin.section(pick))
                } else {
                    let line = [[0.0, down], [0.0, end]];
                    rod(at, [1.0, 0.0], &line, pin.section(pick))
                };
                // The end in the housing of a socket cannot be seen.
                let shape = tipped(shape, [true, !self.kind.socket]);
                Slot {
                    land: hole.land(&id, at, i == 0, o),
                    lead: Some(pin.lead(at, pick, false, vec![shape])),
                    id,
                }
            })
            .collect()
    }

    /// The pins and lands of one that stands on the board, and its courtyard excess: a lead of
    /// each pin runs out on the board, to the side of its row, or by turns to both from a single one.
    fn on_board(&self, o: &Options, b: Dim, end: f64) -> (Vec<Slot>, f64) {
        let (span, foot) = (self.sizes.get("S"), self.sizes.get("Lp"));
        let ipc = Ipc::new(LeadFamily::GullWing, o.ipc);
        let pair = o.lands(&ipc, &span, &foot, &b, false);
        let single = self.sizes.count[0] == 1;
        let thick = b.pick(self.pick);
        let tip = span.pick(self.pick) / 2.0;
        let slots = (self.places().enumerate())
            .map(|(i, (_, at))| {
                let id = (i + 1).to_string();
                let left = if single {
                    i.is_multiple_of(2) != self.kind.from_right
                } else {
                    at[0] < 0.0
                };
                let side = if left { Side::Left } else { Side::Right };
                let along = at[1] * side.along()[1];
                let place = Place {
                    side,
                    along,
                    width: thick,
                };
                let from = at[0] * side.out()[0];
                let low = thick / 2.0;
                let line = bent(&[[from, end], [from, low], [tip, low]], 0.8 * thick);
                let shape = tipped(place.strip(&line, thick), [!self.kind.socket, false]);
                Slot {
                    land: land_of(&id, place, pair, o),
                    lead: Some(place.lead(tip - foot.pick(self.pick), tip, vec![shape])),
                    id,
                }
            })
            .collect();
        (slots, pair.courtyard)
    }

    fn body(&self) -> Result<Body, Error> {
        let [x, y] = self.size;
        let [z0, top] = self.z;
        let Kind {
            socket,
            shrouded,
            right_angle,
            on_board,
            ..
        } = self.kind;
        let mut package = boxed(x, y, z0, self.ends()[0]);
        if shrouded {
            self.shroud(&mut package)?;
        } else if socket {
            let own = self.own();
            let base = if right_angle || on_board {
                z0
            } else {
                top - own
            };
            package.parts = body(self.socket([base, top]));
            if !right_angle && !on_board {
                let more = spacers(self.sizes, self.size, base)?;
                package.parts.extend(more);
            }
        } else {
            package.parts = body(self.strip([z0, package.z1]));
        }
        package.panels = Some(self.panels(package.z1));
        if right_angle {
            let half_pin = self.sizes.get("b").maximum() / 2.0;
            package.at = [self.way * (self.near + x / 2.0), 0.0];
            let at = package.at;
            for p in &mut package.parts {
                p.shape.shift(at);
            }
            if let Some(m) = &mut package.mark {
                *m = [m[0] + at[0], m[1]];
            }
            for p in package.panels.iter_mut().flatten() {
                p.center[0] += at[0];
            }
            let half = (self.sizes.count[1] as f64 - 1.0) / 2.0 * self.sizes.pitch[0] + half_pin;
            let (start, far) = (-self.last - half_pin, self.ends()[1]);
            package.reach = Some(if socket {
                [[-far, -half], [-start, half]]
            } else {
                [[start, -half], [far, half]]
            });
        } else {
            package.z1 = top;
        }
        Ok(package)
    }

    /// Where the housing, which ends at `top`, takes markings: between its pins or beside them, and
    /// clear of the cuts of a strip and of the opening for a key.
    fn panels(&self, top: f64) -> Vec<Panel> {
        let [x, y] = self.size;
        let [z0, _] = self.z;
        let Kind {
            socket,
            shrouded,
            right_angle,
            on_board,
            ..
        } = self.kind;
        // Along the rows.
        let above = |middle: f64, size: [f64; 2]| {
            Panel::flat(Face::Top, [0.0, middle, top], size).turned(270.0)
        };
        let base = if socket && !right_angle && !on_board {
            top - self.own()
        } else {
            z0
        };
        let sides = |long: f64, middle: f64| {
            Panel::sides([0.0, middle], [x, long], [base, top])
                .into_iter()
                .filter(|p| matches!(p.face, Face::Left | Face::Right))
        };
        if socket {
            return if right_angle {
                vec![above(0.0, [x, y])]
            } else {
                sides(y, 0.0).collect()
            };
        }
        if shrouded {
            let free = (y - self.at("N")) / 2.0;
            return if right_angle {
                vec![above(-(y - free) / 2.0, [x, free])]
            } else {
                sides(y, 0.0).filter(|p| p.face == Face::Right).collect()
            };
        }
        // One pin of a strip, between two cuts.
        let ([rows, pins], [e, across]) = (self.sizes.count, self.sizes.pitch);
        let one = 0.76 * e;
        let middle = if pins.is_multiple_of(2) { e / 2.0 } else { 0.0 };
        if right_angle {
            return vec![above(middle, [x, one])];
        }
        let mut all: Vec<Panel> = sides(one, middle).collect();
        let between = across - 1.4 * self.at("b");
        if rows == 2 && between > 0.4 {
            all.insert(0, above(0.0, [between, y]));
        }
        all
    }

    /// The housing of a header between two heights: a strip with a cut between neighbouring pins on
    /// both sides, where it can be broken.
    fn strip(&self, [z0, z1]: [f64; 2]) -> Shape {
        let [x, y] = self.size;
        let [e, _] = self.sizes.pitch;
        let right = self.kind.right_angle;
        let hx = if right { (z1 - z0) / 2.0 } else { x / 2.0 };
        let hy = y / 2.0;
        let cut = (0.12 * e).min(0.4 * hx);
        // Only the outer ends when the housing is not as long as its pins need.
        let last = self.sizes.count[1] as f64 / 2.0 * e - e;
        let gaps = along_positions(self.sizes.count[1] - 1, e);
        let mut side = vec![[hx - cut, -hy], [hx, cut - hy]];
        for g in gaps.filter(|_| last < hy - cut) {
            side.extend([[hx, g - cut], [hx - cut, g], [hx, g + cut]]);
        }
        side.extend([[hx, hy - cut], [hx - cut, hy]]);
        let back: Vec<[f64; 2]> = side.iter().map(|p| [-p[0], -p[1]]).collect();
        let ring = side.into_iter().chain(back);
        if right {
            let middle = f64::midpoint(z0, z1);
            Shape::Plate {
                ring: ring.map(|p| [p[1], middle - p[0]]).collect(),
                holes: Vec::new(),
                from: -x / 2.0,
                to: x / 2.0,
                facing: PlateAxis::Side,
            }
        } else {
            let ring = ring.collect();
            Shape::Prism { ring, z0, z1 }
        }
    }

    /// The housing of a socket between two heights, with an opening for each pin.
    fn socket(&self, [base, top]: [f64; 2]) -> Shape {
        let [x, y] = self.size;
        let [e, across] = self.sizes.pitch;
        let right = self.kind.right_angle;
        let openings = (self.places())
            .map(
                |(row, at)| {
                    if right { [at[1], self.layer(row)] } else { at }
                },
            )
            .collect();
        let deep = if right { x } else { top - base };
        Shape::Socket {
            min: [-x / 2.0, -y / 2.0, base],
            max: [x / 2.0, y / 2.0, top],
            front: right.then_some(self.way),
            openings,
            wide: [0.6 * e.min(across), 1.35 * self.sizes.get("b").nominal()],
            deep: [0.2 * e, 0.8 * deep],
        }
    }

    /// The housing of a box header: a floor, and a wall around the pins that is open for the key of
    /// the plug beside the first row, or on top of one at a right angle.
    fn shroud(&self, package: &mut Body) -> Result<(), Error> {
        let [x, y] = self.size;
        let [z0, top] = self.z;
        let right = self.kind.right_angle;
        let (floor, wall, notch) = (self.at("A2"), self.at("T"), self.at("N"));
        let (wide, deep) = if right { (top - z0, x) } else { (x, top - z0) };
        if 2.0 * wall >= wide.min(y) || notch >= y - 2.0 * wall || floor >= deep {
            return invalid(
                "the walls T, the floor A2 and the opening N leave no room in the housing",
            );
        }
        let (hx, hy) = (wide / 2.0, y / 2.0);
        let (ix, iy, half) = (hx - wall, hy - wall, notch / 2.0);
        // Around from one side of the opening to the other, and back inside.
        let ring = [
            [-hx, -half],
            [-hx, -hy],
            [hx, -hy],
            [hx, hy],
            [-hx, hy],
            [-hx, half],
            [-ix, half],
            [-ix, iy],
            [ix, iy],
            [ix, -iy],
            [-ix, -iy],
            [-ix, -half],
        ];
        let base = if right {
            block([-x / 2.0, -hy, z0], [floor - x / 2.0, hy, top])
        } else {
            block([-hx, -hy, z0], [hx, hy, z0 + floor])
        };
        let shape = if right {
            let middle = f64::midpoint(z0, top);
            Shape::Plate {
                ring: ring.map(|p| [p[1], middle - p[0]]).to_vec(),
                holes: Vec::new(),
                from: floor - x / 2.0,
                to: x / 2.0,
                facing: PlateAxis::Side,
            }
        } else {
            Shape::Prism {
                ring: ring.to_vec(),
                z0: z0 + floor,
                z1: top,
            }
        };
        package.parts = body(shape);
        package
            .parts
            .push(part("floor", None, Material::Body, base));
        package.kind = PARTS;
        // On the wall beside the first pin.
        let first = (self.sizes.count[1] as f64 - 1.0) / 2.0 * self.sizes.pitch[0];
        package.mark = Some(if right {
            [-x / 2.0 + 0.5 * floor.max(wall), first]
        } else {
            [-hx + wall / 2.0, first.max(half + wall / 2.0)]
        });
        Ok(())
    }
}

const SPACERS: [&str; 8] = [
    "spacer_1", "spacer_2", "spacer_3", "spacer_4", "spacer_5", "spacer_6", "spacer_7", "spacer_8",
];

/// The spacers stacked under the housing of a socket, up to the height `under`: each as high as `A3`
/// or a pitch, with a notch between neighbouring pins on both long sides.
fn spacers(sizes: &Sizes, [x, y]: [f64; 2], under: f64) -> Result<Vec<Part>, Error> {
    let ([rows, pins], [e, across]) = (sizes.count, sizes.pitch);
    if under < 0.05 {
        return Ok(Vec::new());
    }
    let each = sizes.get("A3").nominal();
    let count = (under / each).round().max(1.0);
    if count > SPACERS.len() as f64 {
        return invalid(format!(
            "spacers of {each} mm under a housing {under:.2} mm high: at most {} fit",
            SPACERS.len()
        ));
    }
    let (hx, hy) = (0.46 * x, 0.49 * y);
    let notch = (0.22 * across).min(0.5 * hx / rows as f64);
    let half = 0.2 * e;
    let gaps: Vec<f64> = (1..pins)
        .map(|k| (k as f64 - pins as f64 / 2.0) * e)
        .collect();
    let mut ring = vec![[-hx, -hy], [hx, -hy]];
    for g in &gaps {
        ring.extend([
            [hx, g - half],
            [hx - notch, g - half],
            [hx - notch, g + half],
            [hx, g + half],
        ]);
    }
    ring.extend([[hx, hy], [-hx, hy]]);
    for g in gaps.iter().rev() {
        ring.extend([
            [-hx, g + half],
            [-hx + notch, g + half],
            [-hx + notch, g - half],
            [-hx, g - half],
        ]);
    }
    let step = under / count;
    // A fine groove shows where one ends and the next begins.
    let seam = 0.05 * step;
    Ok((SPACERS.iter().take(count as usize).enumerate())
        .map(|(k, name)| {
            let shape = Shape::Prism {
                ring: ring.clone(),
                z0: k as f64 * step,
                z1: (k + 1) as f64 * step - seam,
            };
            part(name, None, Material::Body, shape)
        })
        .collect())
}
