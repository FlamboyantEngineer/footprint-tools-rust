//! Bodies of revolution: resistors with thicker ends, glass diodes, wound capacitors and lamps.
//!
//! No standard gives these shapes. Their proportions are measured on photographs and drawings of
//! common parts.

use super::forms::{bent, block, part, rod};
use crate::model::colors;
use crate::package::{Part, PlateAxis, Section, Shape, Skin};
use crate::solid::{Material, Rgba, Turn};
use crate::spec::Form;

/// How far bands and stripes stand out of what they are printed on.
const INK: f64 = 0.01;

/// The outline of a solid of revolution.
#[derive(Clone)]
struct Profile {
    from: [f64; 2],
    line: Vec<Turn>,
}

impl Profile {
    fn new(from: [f64; 2]) -> Self {
        Profile {
            from,
            line: Vec::new(),
        }
    }

    fn at(&self) -> [f64; 2] {
        self.line.last().map_or(self.from, |t| t.end())
    }

    fn to(mut self, along: f64, radius: f64) -> Self {
        self.line.push(Turn::Line([along, radius]));
        self
    }

    fn arc(mut self, end: [f64; 2], center: [f64; 2]) -> Self {
        self.line.push(Turn::Arc(end, center));
        self
    }

    /// Two equal arcs, tangent to the axis at both ends, to a radius that is `down` smaller
    /// (larger when negative) and `run` further on.
    fn step(self, down: f64, run: f64) -> Self {
        let [s, r] = self.at();
        let bend = (run * run + down * down) / (4.0 * down.abs());
        let k = down.signum();
        self.arc([s + run / 2.0, r - down / 2.0], [s, r - k * bend])
            .arc([s + run, r - down], [s + run, r - down + k * bend])
    }

    /// Follows the outline so far back again, as the other half of a body `length` long.
    fn mirrored(mut self, length: f64) -> Self {
        let turn = |p: [f64; 2]| [length - p[0], p[1]];
        let ends: Vec<[f64; 2]> = std::iter::once(self.from)
            .chain(self.line.iter().map(|t| t.end()))
            .collect();
        let half = self.line.clone();
        self.line.push(Turn::Line(turn(self.at())));
        for (i, t) in half.iter().enumerate().rev() {
            self.line.push(match *t {
                Turn::Line(_) => Turn::Line(turn(ends[i])),
                Turn::Arc(_, c) => Turn::Arc(turn(ends[i]), turn(c)),
            });
        }
        self
    }

    fn shape(self, on: Axis) -> Shape {
        Shape::Turned {
            base: on.base,
            axis: on.along,
            from: self.from,
            outline: self.line,
            skin: None,
            on: None,
        }
    }
}

/// Where a body of revolution begins and which way it goes.
#[derive(Clone, Copy)]
pub(super) struct Axis {
    pub base: [f64; 3],
    pub along: [f64; 3],
}

impl Axis {
    /// Lying along X about the origin, `length` long at the height `z`.
    pub fn lying(length: f64, z: f64) -> Self {
        Axis {
            base: [-length / 2.0, 0.0, z],
            along: [1.0, 0.0, 0.0],
        }
    }

    pub fn standing(at: [f64; 2], z: f64) -> Self {
        Axis {
            base: [at[0], at[1], z],
            along: [0.0, 0.0, 1.0],
        }
    }
}

/// A cylinder with its edges rounded to `radius`.
fn rounded(length: f64, diameter: f64, radius: f64) -> Profile {
    let r = diameter / 2.0;
    let k = radius.min(0.45 * r).min(0.45 * length);
    Profile::new([0.0, r - k])
        .arc([k, r], [k, r - k])
        .mirrored(length)
}

/// A band of ink where a body of the diameter `body` is `diameter` across.
fn band(
    name: &'static str,
    color: Rgba,
    axis: Axis,
    [from, to]: [f64; 2],
    [diameter, body]: [f64; 2],
) -> Part {
    let r = diameter / 2.0 + INK;
    let mut shape = Profile::new([from, r]).to(to, r).shape(axis);
    if let Shape::Turned { on, .. } = &mut shape {
        *on = Some(body);
    }
    part(name, Some(color), Material::Marking, shape)
}

/// The body of an axial part, with the colour bands of a resistor or the cathode band.
pub(super) fn axial(
    form: Form,
    color: Option<Rgba>,
    bands: &[Rgba],
    polar: bool,
    [l, d]: [f64; 2],
    on: Axis,
) -> Vec<Part> {
    match form {
        Form::DogBone => dog_bone(color, bands, [l, d], on),
        Form::Glass => glass(color, [l, d], on, l),
        Form::Can => {
            let sleeve = can(l, d, 0.0).shape(on);
            // The metal shows inside the edge of the sleeve.
            let r = 0.40 * d;
            let lid = Profile::new([l - 0.01, r]).to(l + 0.005, r).shape(on);
            vec![
                part(
                    "body",
                    color.or(Some(colors::SLEEVE)),
                    Material::Body,
                    sleeve,
                ),
                part("top", Some(colors::CAN), Material::Metal, lid),
            ]
        }
        _ => {
            let shape = rounded(l, d, 0.1 * d).shape(on);
            let mut parts = vec![part("body", color, Material::Body, shape)];
            if polar {
                let place = CATHODE.map(|k| k * l);
                parts.push(band("polarity_band", colors::MARK, on, place, [d, d]));
            }
            let place = |k: usize| {
                let pitch = 0.8 * l / bands.len() as f64;
                let middle = 0.1 * l + (k as f64 + 0.5) * pitch;
                [middle - 0.3 * pitch, middle + 0.3 * pitch]
            };
            for (k, c) in bands.iter().enumerate() {
                parts.push(band(BANDS[k], *c, on, place(k), [d, d]));
            }
            parts
        }
    }
}

/// Where the band of a cathode begins and ends, as shares of the length of the body.
const CATHODE: [f64; 2] = [0.10, 0.24];
const GLASS_CATHODE: [f64; 2] = [0.10, 0.28];

/// The same along X, on a body `l` long about the origin that has one.
pub(super) fn cathode(form: Form, polar: bool, l: f64) -> Option<[f64; 2]> {
    let ends = match form {
        Form::Glass => GLASS_CATHODE,
        Form::DogBone | Form::Can => return None,
        _ if polar => CATHODE,
        _ => return None,
    };
    Some(ends.map(|k| (k - 0.5) * l))
}

/// Names of the colour bands, in reading order.
pub(crate) const BANDS: [&str; 6] = ["band_1", "band_2", "band_3", "band_4", "band_5", "band_6"];

/// A resistor whose lacquer follows the metal caps pressed on the ends of its rod: ends domed,
/// thicker over 30 % of the length each. The caps add a quarter of a millimetre all around, less
/// on the smallest sizes, so that the waist is 80 % as thick as the ends of a body of 2.5 mm and
/// 89 % of one of 4.5 mm.
fn dog_bone(color: Option<Rgba>, bands: &[Rgba], [l, d]: [f64; 2], on: Axis) -> Vec<Part> {
    let r = d / 2.0;
    let bone = Bone::of([l, d]);
    let inner = bone.inner(l);
    let Bone {
        flat,
        ball,
        edge,
        middle,
        back,
        crown,
        shoulder,
        run,
        down,
        waisted,
    } = bone;
    let k = ball / (ball - edge);
    let start = Profile::new([0.0, flat])
        .arc([middle - k * back, k * (r - edge)], [middle, 0.0])
        .arc([crown, r], [crown, r - edge]);
    let half = if waisted {
        start.to(shoulder, r).step(down, run)
    } else {
        start
    };
    let shape = half.mirrored(l).shape(on);
    let mut parts = vec![part("body", color, Material::Body, shape)];
    let n = bands.len();
    let last = n.saturating_sub(1);
    for (i, c) in bands.iter().enumerate() {
        // The first and the last lie on the thick ends, the others between them.
        let end = waisted && n > 1 && (i == 0 || i == last);
        let (room, at, thick) = if end {
            let at = f64::midpoint(crown, shoulder);
            let at = if i == 0 { at } else { l - at };
            (shoulder - crown, at, d)
        } else {
            let (count, k) = if waisted && n > 1 {
                (n - 2, i - 1)
            } else {
                (n, i)
            };
            let pitch = (inner[1] - inner[0]) / count as f64;
            let at = inner[0] + (k as f64 + 0.5) * pitch;
            (pitch, at, if waisted { d - 2.0 * down } else { d })
        };
        let half = (0.035 * l).min(if end { 0.5 } else { 0.32 } * room);
        parts.push(band(BANDS[i], *c, on, [at - half, at + half], [thick, d]));
    }
    parts
}

/// A diode in clear glass: two studs that hold the chip between them, and a black band around the
/// cathode's end. `inside` is the length that the studs have between the leads or caps.
pub(super) fn glass(tint: Option<Rgba>, [l, d]: [f64; 2], on: Axis, inside: f64) -> Vec<Part> {
    let shape = if inside < l - 1e-9 {
        rounded(l, d, 0.0)
    } else {
        rounded(l, d, 0.3 * d)
    };
    let color = tint.map_or(colors::GLASS, |c| see_through(c, colors::GLASS[3]));
    let mut parts = vec![part("body", Some(color), Material::Body, shape.shape(on))];
    // Those between two caps are nearly as thick as the glass.
    let wide = if inside < l - 1e-9 { 0.8 } else { 0.7 };
    let bar = |from: f64, to: f64, thick: f64| {
        let r = thick / 2.0;
        Profile::new([from, r]).to(to, r).shape(on)
    };
    let (edge, gap) = (0.12 * l, 0.025 * l);
    let half = l / 2.0;
    let stud = |name, from, to| {
        let shape = bar(from, to, wide * d);
        part(name, Some(colors::STUD), Material::Metal, shape)
    };
    parts.push(stud("stud_1", edge, half - gap));
    parts.push(stud("stud_2", half + gap, l - edge));
    let chip = bar(half - gap, half + gap, 0.36 * d);
    parts.push(part("chip", Some(colors::MOLD), Material::Body, chip));
    let place = GLASS_CATHODE.map(|k| k * l);
    parts.push(band("polarity_band", colors::MOLD, on, place, [d, d]));
    parts
}

/// How far the leads or caps of a glass diode reach into it.
pub(super) fn stud_from(length: f64) -> f64 {
    0.5 * length - 0.13 * length
}

/// The colour with this alpha, unless it has one of its own.
pub(super) fn see_through(c: Rgba, alpha: f32) -> Rgba {
    [c[0], c[1], c[2], if c[3] < 1.0 { c[3] } else { alpha }]
}

/// The outline of a wound capacitor: its can is rolled in around the seal, near the leads, and
/// the edge of the sleeve stands `lip` above the metal of the other end.
fn can(height: f64, diameter: f64, lip: f64) -> Profile {
    let r = diameter / 2.0;
    let (foot, crown) = (0.05 * diameter, 0.13 * diameter);
    let (down, run) = (0.045 * diameter, 0.126 * diameter);
    let mut p = Profile::new([0.0, r - foot]).arc([foot, r], [foot, r - foot]);
    if crown + 2.0 * run < 0.6 * height {
        p = p.to(crown, r).step(down, run).step(-down, run);
    }
    let edge = (0.08 * diameter).min(0.2 * height);
    p = p
        .to(height - edge, r)
        .arc([height, r - edge], [height - edge, r - edge]);
    if lip > 0.0 {
        p = p
            .to(height, 0.4 * diameter)
            .to(height - lip, 0.4 * diameter);
    }
    p
}

/// The straight part of the side of a wound capacitor, from its seal.
pub(super) fn sleeve(height: f64, diameter: f64) -> [f64; 2] {
    let rolled = 0.382 * diameter;
    let from = if rolled < 0.6 * height {
        rolled
    } else {
        0.05 * diameter
    };
    [from, height - (0.08 * diameter).min(0.2 * height)]
}

/// The part of the body of an axial part, `l` long, that takes markings, and its radius there: past
/// the band of a cathode, and in the waist of one that has it.
pub(super) fn printable(form: Form, polar: bool, [l, d]: [f64; 2]) -> ([f64; 2], f64) {
    let r = d / 2.0;
    match form {
        Form::DogBone => {
            let bone = Bone::of([l, d]);
            let down = if bone.waisted { bone.down } else { 0.0 };
            (bone.inner(l), r - down)
        }
        Form::Can => (sleeve(l, d), r),
        _ if polar => ([0.31 * l, 0.9 * l], r),
        _ => ([0.12 * l, 0.88 * l], r),
    }
}

/// The sizes of a dog bone. Its end is a flat around the lead, a large ball and a rounded edge.
struct Bone {
    flat: f64,
    ball: f64,
    edge: f64,
    /// Where the middles of the ball and of the edge are along it.
    middle: f64,
    back: f64,
    crown: f64,
    /// Where the slope to the waist begins, how long and how deep it is.
    shoulder: f64,
    run: f64,
    down: f64,
    /// A body too short for a waist has none.
    waisted: bool,
}

impl Bone {
    fn of([l, d]: [f64; 2]) -> Self {
        let (flat, ball, edge) = (0.12 * d, 0.6 * d, 0.24 * d);
        let middle = (ball * ball - flat * flat).sqrt();
        let back = ((ball - edge).powi(2) - (d / 2.0 - edge).powi(2)).sqrt();
        let crown = middle - back;
        let run = (0.2 * d).min(0.1 * l);
        let shoulder = (0.3 * l - run).max(crown);
        Bone {
            flat,
            ball,
            edge,
            middle,
            back,
            crown,
            shoulder,
            run,
            down: (0.1 * d).min(0.25),
            waisted: shoulder + run < 0.42 * l,
        }
    }

    /// Its straight part between the slopes or the ends.
    fn inner(&self, l: f64) -> [f64; 2] {
        let from = if self.waisted {
            self.shoulder + self.run
        } else {
            self.crown
        };
        [from, l - from]
    }
}

/// The can of a surface-mount capacitor, bare metal.
pub(super) fn bare_can(at: [f64; 2], [z0, z1]: [f64; 2], diameter: f64) -> Shape {
    can(z1 - z0, diameter, 0.0).shape(Axis::standing(at, z0))
}

/// A plain round block that stands about `at`.
pub(super) fn bare_disc(at: [f64; 2], [z0, z1]: [f64; 2], diameter: f64) -> Shape {
    Shape::Turned {
        base: [at[0], at[1], z0],
        axis: [0.0, 0.0, 1.0],
        from: [0.0, 0.0],
        outline: vec![
            Turn::Line([0.0, diameter / 2.0]),
            Turn::Line([z1 - z0, diameter / 2.0]),
            Turn::Line([z1 - z0, 0.0]),
        ],
        skin: None,
        on: None,
    }
}

/// How far the edge of the sleeve of a standing capacitor is over its metal top.
pub(super) fn lip(height: f64, diameter: f64) -> f64 {
    (0.02 * diameter).min(0.2 * height)
}

/// A standing capacitor: the sleeve, the metal top with the score lines of its vent, and the
/// stripe with minus signs along the side of the negative lead.
pub(super) fn wound(color: Option<Rgba>, [z0, z1]: [f64; 2], d: f64) -> Vec<Part> {
    let on = Axis::standing([0.0; 2], z0);
    let (h, r) = (z1 - z0, d / 2.0);
    let lip = lip(h, d);
    let sleeve = can(h, d, lip);
    let mut parts = vec![part(
        "body",
        color.or(Some(colors::SLEEVE)),
        Material::Body,
        sleeve.clone().shape(on),
    )];
    let top = h - 0.5 * lip;
    let lid = Profile::new([h - lip, 0.4 * d]).to(top, 0.4 * d);
    parts.push(part(
        "top",
        Some(colors::CAN),
        Material::Metal,
        lid.shape(on),
    ));
    if d > 6.0 {
        let vent = Shape::Prism {
            ring: star(0.33 * d, 0.025 * d),
            z0: z0 + top,
            z1: z0 + top + 0.005,
        };
        parts.push(part("vent", Some(colors::SCORE), Material::Metal, vent));
    }
    let skin = |from: [f64; 2], outline: Vec<Turn>, half: f64, layer: [f64; 2]| Shape::Turned {
        base: on.base,
        axis: on.along,
        from,
        outline,
        on: None,
        skin: Some(Skin {
            zero: [1.0, 0.0, 0.0],
            angles: [-half, half],
            layer,
        }),
    };
    // From the first rounding to the last.
    let [first, middle @ .., _, _, _] = &sleeve.line[..] else {
        return parts;
    };
    let side = skin(first.end(), middle.to_vec(), STRIPE, [INK, 0.05]);
    let ink = Some(colors::STRIPE);
    parts.push(part("polarity_stripe", ink, Material::Marking, side));
    let straight = [
        middle
            .iter()
            .rev()
            .nth(1)
            .map_or(first.end()[0], |t| t.end()[0]),
        middle.last().map_or(h, |t| t.end()[0]),
    ];
    let count = (((straight[1] - straight[0]) / (0.36 * d)) as usize).clamp(1, MINUS.len());
    let pitch = (straight[1] - straight[0]) / count as f64;
    for (k, name) in MINUS.iter().enumerate().take(count) {
        let at = straight[0] + (k as f64 + 0.5) * pitch;
        let half = (0.1 * d).min(0.3 * pitch);
        let line = vec![Turn::Line([at + half, r])];
        let shape = skin([at - half, r], line, 0.07, [2.0 * INK, 0.5 * INK]);
        let ink = Some(colors::SLEEVE);
        parts.push(part(name, ink, Material::Marking, shape));
    }
    parts
}

/// Half the angle of the stripe, on corners of the facets of the sleeve under it.
const STRIPE: f64 = std::f64::consts::FRAC_PI_6;

const MINUS: [&str; 6] = [
    "minus_1", "minus_2", "minus_3", "minus_4", "minus_5", "minus_6",
];

/// Three arms from the origin, `long` and `wide`.
fn star(long: f64, wide: f64) -> Vec<[f64; 2]> {
    let mut ring = Vec::with_capacity(9);
    let polar = |r: f64, a: f64| [r * a.cos(), r * a.sin()];
    for k in 0..3 {
        let a = std::f64::consts::TAU * f64::from(k) / 3.0;
        let [x, y] = polar(long, a);
        let [u, v] = polar(wide / 2.0, a + std::f64::consts::FRAC_PI_2);
        ring.push([x - u, y - v]);
        ring.push([x + u, y + v]);
        ring.push(polar(wide / 3f64.sqrt(), a + std::f64::consts::FRAC_PI_3));
    }
    ring
}

/// A round body on its foot with a rounded top.
pub(super) fn standing_round([z0, z1]: [f64; 2], d: f64) -> Shape {
    rounded(z1 - z0, d, 0.06 * d).shape(Axis::standing([0.0; 2], z0))
}

/// The drum core of a radial choke in its sleeve: two flanges with a waist between them. Also the
/// heights and the radius of the waist.
pub(super) fn drum([z0, z1]: [f64; 2], d: f64) -> (Shape, [f64; 2], f64) {
    let (high, r, edge) = (z1 - z0, d / 2.0, 0.04 * d);
    let run = (0.12 * d).min(0.12 * high);
    let flange = (0.16 * high).max(edge);
    let shape = Profile::new([0.0, r - edge])
        .arc([edge, r], [edge, r - edge])
        .to(flange, r)
        .step(0.07 * d, run)
        .mirrored(high)
        .shape(Axis::standing([0.0; 2], z0));
    let from = flange + run;
    (shape, [z0 + from, z1 - from], r - 0.07 * d)
}

/// The part of a ball that stands `rise` high on a circle of radius `r` at `z`.
pub(super) fn cap_of_ball(z: f64, rise: f64, r: f64) -> Shape {
    let ball = (r * r + rise * rise) / (2.0 * rise);
    Profile::new([0.0, r])
        .arc([rise, 0.0], [rise - ball, 0.0])
        .shape(Axis::standing([0.0; 2], z))
}

/// A coated disc on edge, facing along Y, and its coating down to where the leads leave it.
pub(super) fn disc(z: f64, d: f64, thick: f64) -> Shape {
    rounded(thick, d, 0.42 * thick).shape(Axis {
        base: [0.0, -thick / 2.0, z],
        along: [0.0, 1.0, 0.0],
    })
}

/// How high the feet of the case of a film capacitor are.
pub(super) fn film_foot([z0, z1]: [f64; 2]) -> f64 {
    (0.05 * (z1 - z0)).min(0.5)
}

/// The case of a film capacitor: a box that stands on a foot in each corner.
pub(super) fn cased(color: Option<Rgba>, [x, y]: [f64; 2], [z0, z1]: [f64; 2]) -> Vec<Part> {
    let foot = film_foot([z0, z1]);
    let side = (0.16 * x.min(y)).min(1.0);
    let shell = rounded_box([x, y], [z0 + foot, z1], (0.06 * y).min(0.6));
    let mut parts = vec![part("body", color, Material::Body, shell)];
    let inset = 0.1 * side;
    let (far_x, far_y) = (x / 2.0 - inset, y / 2.0 - inset);
    for (name, sx, sy) in [
        ("foot_1", -1.0, 1.0),
        ("foot_2", -1.0, -1.0),
        ("foot_3", 1.0, -1.0),
        ("foot_4", 1.0, 1.0),
    ] {
        let (a, b) = (
            [sx * far_x, sy * far_y],
            [sx * (far_x - side), sy * (far_y - side)],
        );
        let shape = block(
            [a[0].min(b[0]), a[1].min(b[1]), z0],
            [a[0].max(b[0]), a[1].max(b[1]), z0 + foot + 0.01],
        );
        parts.push(part(name, color, Material::Body, shape));
    }
    parts
}

/// A box with its four upright edges rounded.
pub(super) fn rounded_box([x, y]: [f64; 2], z: [f64; 2], radius: f64) -> Shape {
    let mut ring = Vec::new();
    let r = radius.min(0.4 * x.min(y));
    for (q, c) in [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]
        .iter()
        .enumerate()
    {
        for k in 0..=4 {
            let a = (q as f64 + f64::from(k) / 4.0) * std::f64::consts::FRAC_PI_2;
            ring.push([
                c[0] * (x / 2.0 - r) + r * a.cos(),
                c[1] * (y / 2.0 - r) + r * a.sin(),
            ]);
        }
    }
    Shape::Prism {
        ring,
        z0: z[0],
        z1: z[1],
    }
}

/// What a lamp stands on, under its round lens.
#[derive(Clone, Copy)]
pub(super) enum Foot {
    /// A flange of this diameter with a flat beside pin 1.
    Flange(f64),
    /// A block.
    Block([f64; 2]),
}

/// How far the flat of a flange is from the lens: a lead under the edge of the lens stays inside.
pub(super) const BESIDE: f64 = 0.03;

/// The outline of a flange in plan: a circle cut off at `flat` on the left.
pub(super) fn flange(diameter: f64, flat: f64) -> Vec<[f64; 2]> {
    let r = diameter / 2.0;
    let open = (flat / r).clamp(-1.0, 1.0).acos();
    let start = std::f64::consts::PI + open;
    let turn = std::f64::consts::TAU - 2.0 * open;
    (0..=28)
        .map(|k| (start + turn * f64::from(k) / 28.0).sin_cos())
        .map(|(s, c)| [r * c, r * s])
        .collect()
}

/// A round lamp: its foot, `low` high, and the lens above it.
pub(super) fn lamp(
    form: Form,
    color: Rgba,
    [z0, z1]: [f64; 2],
    d: f64,
    foot: Foot,
    low: f64,
) -> Vec<Part> {
    let (h, r) = (z1 - z0, d / 2.0);
    let on = Axis::standing([0.0; 2], z0);
    let lens = Profile::new([low, r]);
    let lens = if form == Form::FlatTop {
        let k = 0.06 * d;
        lens.to(h - k, r).arc([h, r - k], [h - k, r - k])
    } else {
        // A dome that is a half ball, or flatter where the lens is low.
        let rise = r.min(0.9 * (h - low));
        let ball = (r * r + rise * rise) / (2.0 * rise);
        lens.to(h - rise, r).arc([h, 0.0], [h - ball, 0.0])
    };
    let ring = match foot {
        Foot::Flange(wide) => flange(wide, r + BESIDE),
        Foot::Block([x, y]) => crate::plan::rect([-x / 2.0, -y / 2.0, x / 2.0, y / 2.0]),
    };
    let color = Some(color);
    let mut parts = vec![part("body", color, Material::Body, lens.shape(on))];
    if low > 0.0 {
        let shape = Shape::Prism {
            ring,
            z0,
            z1: z0 + low,
        };
        parts.push(part("flange", color, Material::Body, shape));
    }
    parts
}

/// The lens on the front of a lamp that shines sideways, `d` across, on the face at `y`.
pub(super) fn side_lens(color: Rgba, y: f64, z: f64, d: f64) -> (Part, f64) {
    let (r, foot, rise) = (d / 2.0, 0.04 * d, 0.3 * d);
    let ball = (r * r + rise * rise) / (2.0 * rise);
    let on = Axis {
        base: [0.0, y, z],
        along: [0.0, -1.0, 0.0],
    };
    let shape = Profile::new([0.0, r])
        .to(foot, r)
        .arc([foot + rise, 0.0], [foot + rise - ball, 0.0])
        .shape(on);
    (
        part("lens", Some(color), Material::Body, shape),
        foot + rise,
    )
}

/// The metal inside a clear lamp: a round reflecting cup in the middle, on the lead that the lights
/// have in common, a post on each other lead, and the chips in the middle of the cup. The common lead
/// is that of pin 1, or pin 2 of a lamp with more leads. `leads` are their places along X and `width`
/// their size; `reach` is how far the lens goes from its middle.
pub(super) fn lead_frame(
    leads: &[f64],
    width: f64,
    [low, high]: [f64; 2],
    reach: f64,
) -> Vec<Part> {
    let w = width / 2.0;
    let own = leads.len().saturating_sub(1) / 2;
    let gap = 0.06 * reach;
    // The posts at the ends can be thinner beside the cup, but not less than half as thick.
    let far = leads.iter().map(|x| x.abs()).fold(0.0, f64::max);
    let wide = (0.36 * reach).min(far - gap).max(0.12 * reach);
    let deep = (0.95 * wide).min(0.4 * (high - low));
    let bottom = high - deep;
    let base = 0.25 * deep;
    let into = bottom + base / 2.0;
    let mut parts = Vec::new();
    for ((i, &x), name) in leads.iter().enumerate().zip(FRAME) {
        // As if on the left: the ring is mirrored back for a lead on the right.
        let side = if x > 0.0 { -1.0 } else { 1.0 };
        let at = side * x;
        let beside = at + w / 2.0 < -wide;
        let clear = (at + w).min(-wide - gap);
        let ring = if i == own && at + w < -0.4 * wide {
            let mut ring = vec![
                [at - w, low],
                [at + w, low],
                [at + w, (bottom - 0.7 * wide).max(low)],
                [0.4 * wide, bottom - 0.05 * wide],
                [0.4 * wide, into],
            ];
            if beside {
                // The post goes on to the edge of the cup, and touches it there.
                let edge = (at + w).min(-0.92 * wide);
                ring.extend([[edge, into], [edge, high], [at - w, high]]);
            } else {
                ring.push([at - w, into]);
            }
            ring
        } else if i == own {
            crate::plan::rect([at - w, low, at + w, into])
        } else if clear < at + w - 1e-9 && clear > at - w / 2.0 {
            let under = bottom - gap;
            vec![
                [at - w, low],
                [at + w, low],
                [at + w, under],
                [clear, under],
                [clear, high],
                [at - w, high],
            ]
        } else if clear < at + w - 1e-9 {
            // No room beside the cup.
            crate::plan::rect([at - w, low, at + w, bottom - 0.8 * wide])
        } else {
            crate::plan::rect([at - w, low, at + w, high])
        };
        let mut ring: Vec<[f64; 2]> = ring.iter().map(|p| [side * p[0], p[1]]).collect();
        if side < 0.0 {
            ring.reverse();
        }
        let shape = Shape::Plate {
            ring,
            holes: Vec::new(),
            from: -w,
            to: w,
            facing: PlateAxis::Front,
        };
        parts.push(part(name, Some(colors::TIN), Material::Metal, shape));
    }
    let on = Axis::standing([0.0; 2], bottom);
    parts.push(cup(on, [base, deep], wide));
    parts.extend(
        lights(leads.len(), wide)
            .into_iter()
            .map(|(name, x, half)| {
                let z = bottom + base;
                let shape = block([x - half, -half, z], [x + half, half, z + half]);
                part(name, Some(colors::CHIP), Material::Body, shape)
            }),
    );
    parts
}

const FRAME: [&str; 4] = ["frame_1", "frame_2", "frame_3", "frame_4"];

/// A reflecting cup, `wide` in radius at its edge, whose floor is `base` over its bottom and its edge
/// `deep`.
pub(super) fn cup(on: Axis, [base, deep]: [f64; 2], wide: f64) -> Part {
    let shape = Profile::new([0.0, 0.68 * wide])
        .to(deep, wide)
        .to(deep, 0.86 * wide)
        .to(base, 0.5 * wide)
        .to(base, 0.0)
        .shape(on);
    part("cup", Some(colors::TIN), Material::Metal, shape)
}

/// The chips in a cup, one for each lead but the common one: name, place along X, and half the size.
fn lights(leads: usize, wide: f64) -> Vec<(&'static str, f64, f64)> {
    const CHIPS: [&str; 3] = ["chip_1", "chip_2", "chip_3"];
    let count = leads.saturating_sub(1).clamp(1, CHIPS.len());
    let half = if count == 1 { 0.2 } else { 0.12 } * wide;
    let place = |k: usize| (k as f64 - (count as f64 - 1.0) / 2.0) * 0.32 * wide;
    let made = CHIPS.into_iter().take(count).enumerate();
    made.map(|(k, name)| (name, place(k), half)).collect()
}

/// The metal inside a clear lamp that shines to the front: as [`lead_frame`], with the cup on its side
/// in front of the metal, behind the lens at the height `z`. `deep` is how far the front is.
pub(super) fn front_frame(
    leads: &[f64],
    width: f64,
    [low, z]: [f64; 2],
    [reach, front]: [f64; 2],
) -> Vec<Part> {
    let w = width / 2.0;
    let own = leads.len().saturating_sub(1) / 2;
    let far = leads.iter().map(|x| x.abs()).fold(0.0, f64::max);
    let wide = (0.36 * reach).min(far - 0.06 * reach).max(0.12 * reach);
    let mut parts = Vec::new();
    for ((i, &x), name) in leads.iter().enumerate().zip(FRAME) {
        let post = [x - w, x + w];
        let ring = if i == own {
            // A plate behind the cup, up to the lead on its side.
            let (lo, hi) = (z - 0.4 * wide, z + 0.4 * wide);
            let [a, b] = [post[0].min(-0.4 * wide), post[1].max(0.4 * wide)];
            vec![
                [post[0], low],
                [post[1], low],
                [post[1], lo],
                [b, lo],
                [b, hi],
                [a, hi],
                [a, lo],
                [post[0], lo],
            ]
        } else {
            let top = if x.abs() - w < wide {
                z - 1.2 * wide
            } else {
                z
            };
            crate::plan::rect([post[0], low, post[1], top])
        };
        let shape = Shape::Plate {
            ring: plain(ring),
            holes: Vec::new(),
            from: -w,
            to: w,
            facing: PlateAxis::Front,
        };
        parts.push(part(name, Some(colors::TIN), Material::Metal, shape));
    }
    // The cup starts in the metal, and its floor is just in front of that.
    let on = Axis {
        base: [0.0, -0.5 * w, z],
        along: [0.0, -1.0, 0.0],
    };
    let deep = (0.88 * front - 0.5 * w).min(0.95 * wide);
    let base = (0.5 * w + 0.03).min(0.8 * deep);
    parts.push(cup(on, [base, deep], wide));
    parts.extend(
        lights(leads.len(), wide)
            .into_iter()
            .map(|(name, x, half)| {
                let y = -0.5 * w - base;
                let shape = block([x - half, y - half, z - half], [x + half, y, z + half]);
                part(name, Some(colors::CHIP), Material::Body, shape)
            }),
    );
    parts
}

/// A ring of upright and level sides without points where it does not turn.
fn plain(ring: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in ring {
        if let [.., a, b] = out.as_slice()
            && (0..2).any(|k| same(a[k], b[k]) && same(b[k], p[k]))
        {
            out.pop();
        }
        out.push(p);
    }
    // The last point is in line with the first, too.
    if let ([first, ..], [.., a, b]) = (out.as_slice(), out.as_slice())
        && (0..2).any(|k| same(a[k], b[k]) && same(b[k], first[k]))
    {
        out.pop();
    }
    out
}

/// A lead straight up from the board at `at`, drawn in below a body whose lead leaves it at `to`.
pub(super) fn drawn_in([x, y]: [f64; 2], to: f64, z: [f64; 3], section: Section) -> Shape {
    let [down, body, enter] = z;
    let aside = x - to;
    let line = if aside.abs() < 1e-6 {
        vec![[0.0, down], [0.0, enter]]
    } else {
        let thick = match section {
            Section::Round(d) => d,
            Section::Flat { width, thickness } => width.max(thickness),
        };
        let up = aside.abs().min(0.7 * body);
        // The bends share the slope, and the lower one starts at the board: in its hole the lead is
        // straight. A bend tighter than the lead is thick is a corner.
        let half = (aside.abs().atan2(up) / 2.0).tan();
        let room = (aside.hypot(up) / 2.0)
            .min((enter - up) / 2.0)
            .min(body - up);
        let radius = (room / half).min(1.5 * thick);
        let first = (radius * half).max(0.05);
        let knees = [
            [0.0, down],
            [0.0, first],
            [aside, first + up],
            [aside, enter],
        ];
        if radius > 0.8 * thick {
            bent(&knees, radius)
        } else {
            knees.to_vec()
        }
    };
    rod([x, y], [-1.0, 0.0], &line, section)
}
