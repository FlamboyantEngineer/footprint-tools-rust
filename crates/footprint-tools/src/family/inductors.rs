//! Surface-mount power inductors: a wound core with a magnetic shield, or molded in metal powder.

use super::forms::{PARTS, Place, bent, foot_end, part, rod, two_ends};
use super::rounds;
use super::surface::on_two_feet;
use super::{Dims, Ipc, LeadFamily, Options, Raw, hundredths};
use crate::Error;
use crate::codes;
use crate::dim::{Dim, Pick};
use crate::model::{self, colors};
use crate::package::{Body, BodyKind, Lead, Outline, Part, Section, Shape};
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Material, counter_clockwise, signed_area};
use crate::spec::{Face, Form};
use ecad_model::Diagnostic;

/// How far the ends of a tower's flanges reach across, as a part of its width.
const STEP: f64 = 0.88;

/// How far the core of a tower widens into its flanges, as a part of their size.
const EVEN: f64 = 0.97;

/// The room between the core and the shield around it, as a part of the core's diameter.
const GAP: f64 = 0.10;

/// The most of the smaller side that the core can take with that room and a wall of the shield around it.
const MOST_CORE: f64 = 0.96 / (1.0 + GAP);

/// The radius of the corners of a square shield or a molded body, as a part of its smaller side.
const CORNER: f64 = 0.14;

/// The same of the plate under a round shield.
const BASE_CORNER: f64 = 0.1;

/// The sizes that the forms are drawn from.
struct Sizes {
    x: f64,
    y: f64,
    /// Where the body starts, and its top.
    low: f64,
    top: f64,
    /// The diameter of the core.
    core: f64,
    /// Width of the terminals.
    width: f64,
    /// Thickness of their metal.
    metal: f64,
}

pub(super) fn shielded(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let ([bx, by, a], [l, foot, b]) = on_two_feet(d, pick)?;
    let form = o.form.unwrap_or(Form::Shielded);
    let height = a.nominal();
    let ipc = Ipc::new(LeadFamily::InwardL { height }, o.ipc);
    let pair = o.lands(&ipc, &l, &foot, &b, false);
    let (x, y, top) = (bx.pick(pick), by.pick(pick), a.pick(pick));
    let small = x.min(y);
    // Thin enough to go around the body, and for the body to be between the two terminals.
    let metal = (d.or("c", Dim::range(0.1, 0.2)).pick(pick))
        .min(0.1 * top)
        .min(0.1 * x);
    let share = match form {
        Form::Tower => 0.8,
        Form::Corner => 0.68,
        Form::Base => 0.7,
        _ => 0.76,
    };
    // The terminals of the corner form are bent over its top.
    let over = if form == Form::Corner { metal } else { 0.0 };
    let most = if form == Form::Tower { 0.95 } else { MOST_CORE } * small;
    let core = d.get("D1").map_or(share * small, |v| v.pick(pick));
    let s = Sizes {
        x,
        y,
        low: d.or("A1", Dim::basic(0.0)).pick(pick).max(metal + 0.02),
        top: top - over,
        core: core.min(most),
        width: b.pick(pick),
        metal,
    };
    let parts = match form {
        Form::Tower => tower(&s),
        Form::Corner => corner(&s),
        Form::Base => base(&s),
        _ => square(&s),
    };
    let tip = l.pick(pick) / 2.0;
    let slots = two_ends(s.width, pair, o, |place| {
        terminal(form, &s, place, tip, foot.pick(pick))
    });
    let flat = if form == Form::Tower {
        0.8 * small
    } else {
        0.72 * s.core
    };
    let body = Body {
        parts,
        panels: Some(vec![Panel::flat(Face::Top, [0.0, 0.0, s.top], [flat; 2])]),
        outline: around(form, &s),
        ..Body::new([x, y], s.low.min(metal), top, PARTS)
    };
    let (x, y) = (hundredths(bx.nominal()), hundredths(by.nominal()));
    let stem = format!("{prefix}{x}X{y}X{}{{s}}", hundredths(a.maximum()));
    let held = (core > most).then(|| {
        let text = format!(
            "the core (D1) is drawn {most:.2} mm wide instead of {core:.2} mm, to fit in the body"
        );
        Diagnostic::warning(codes::BODY_HELD, text).about("D1")
    });
    Ok(Raw {
        notes: held.into_iter().collect(),
        ..Raw::new(slots, body, pair.courtyard, stem)
    })
}

/// The outline of a rounded body for the drawings, with finer corners than the body itself.
fn drawn([x, y]: [f64; 2], radius: f64) -> Outline {
    let ring = plan::rect([-x / 2.0, -y / 2.0, x / 2.0, y / 2.0]);
    Outline::Ring(plan::round_in(&ring, &[radius; 4], 8))
}

/// The outline of a form in plan, terminals included.
fn around(form: Form, s: &Sizes) -> Outline {
    let (size, small) = ([s.x, s.y], s.x.min(s.y));
    match form {
        Form::Tower => Outline::Ring(flanges(s)),
        Form::Corner => Outline::Ring(eight_sided(s)),
        Form::Base => drawn(size, BASE_CORNER * small),
        _ => drawn(size, CORNER * small),
    }
}

/// The metal of a terminal: under the body, and up its side where it shows.
fn terminal(form: Form, s: &Sizes, place: Place, tip: f64, foot: f64) -> Lead {
    let t = s.metal;
    let (inner, line) = (foot_end(tip, foot, t), tip - t / 2.0);
    let end = s.x / 2.0;
    let up = match form {
        // Where it reaches past the lower flange it stays on the board, and goes up at the end of that.
        Form::Tower if tip > end + 1e-6 => {
            let wall = end - t / 2.0;
            let level = place.strip(&[[inner.min(end - t), t / 2.0], [tip, t / 2.0]], t);
            let upright = place.strip(&[[wall, t], [wall, flange(s)[0]]], t);
            return place.lead(tip - foot, tip, vec![level, upright]);
        }
        // On the ends of the lower flange.
        Form::Tower => vec![[line, flange(s)[0]]],
        // A clip that holds the top of the shield.
        Form::Corner => {
            let over = s.top + t / 2.0;
            let rim = (s.core * (1.0 + GAP) / 2.0 + 0.03 * s.x).min(line - 2.0 * t);
            vec![[line, over], [rim, over]]
        }
        // Over the edge of the base.
        Form::Base => {
            let over = plate(s) + t / 2.0;
            // As far as the plate, which the metal at its ends covers.
            let rim = (line - (0.06 * s.x).max(1.5 * t)).min(end - 2.0 * t);
            vec![[line, over], [rim, over]]
        }
        // A block in a recess of the shield.
        _ => {
            let high = recess(s);
            let inner = tip - foot;
            let strip = place.strip(&[[inner, high / 2.0], [tip, high / 2.0]], high);
            return place.lead(inner, tip, vec![strip]);
        }
    };
    let mut path = vec![[inner, t / 2.0], [line, t / 2.0]];
    path.extend(up);
    place.lead(tip - foot, tip, vec![place.strip(&bent(&path, t), t)])
}

fn ferrite(name: &'static str, shape: Shape) -> Part {
    part(name, None, Material::Body, shape)
}

fn rounded([x, y]: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    let ring = plan::rect([-x / 2.0, -y / 2.0, x / 2.0, y / 2.0]);
    plan::round(&ring, &[radius; 4])
}

/// The core inside of a shield, from `floor` up: its top, and the wire around it.
fn wound(s: &Sizes, floor: f64) -> [Part; 2] {
    let high = s.top - floor;
    let disc = |z: [f64; 2], d| rounds::bare_disc([0.0; 2], z, d);
    let wire = disc(
        [floor - 0.01, s.top - 0.45 * high],
        s.core * (1.0 + 0.6 * GAP),
    );
    [
        ferrite("core", disc([floor - 0.01, s.top], s.core)),
        part("winding", Some(colors::COPPER), Material::Metal, wire),
    ]
}

/// Heights in a tower: the top of its lower flange, and the bottom of its upper one.
fn flange(s: &Sizes) -> [f64; 2] {
    let high = s.top - s.low;
    [s.low + 0.2 * high, s.top - 0.2 * high]
}

/// The outline of the flanges of a tower: narrower at the ends, by as much as the wire takes.
fn flanges(s: &Sizes) -> Vec<[f64; 2]> {
    let (hx, hy) = (s.x / 2.0, s.y / 2.0);
    let (wide, step) = (0.74 * hx, STEP * hy);
    let corner = 0.12 * hx;
    let ring = [
        [-wide, -hy],
        [wide, -hy],
        [wide + 0.04 * hx, -step],
        [hx, -step],
        [hx, step],
        [wide + 0.04 * hx, step],
        [wide, hy],
        [-wide, hy],
        [-wide - 0.04 * hx, step],
        [-hx, step],
        [-hx, -step],
        [-wide - 0.04 * hx, -step],
    ];
    let radii: Vec<f64> = (ring.iter())
        .map(|p| if p[0].abs() >= hx { corner } else { 0.0 })
        .collect();
    plan::round(&ring, &radii)
}

/// Two flanges on a core that widens into them, all of one ferrite. The wire is under the resin
/// around the core, and its ends come out on one side, down to the terminals.
fn tower(s: &Sizes) -> Vec<Part> {
    let (hx, step) = (s.x / 2.0, STEP * s.y / 2.0);
    let ring = flanges(s);
    let [low, high] = flange(s);
    let level = |z: [f64; 2], ring| Shape::Prism {
        ring,
        z0: z[0],
        z1: z[1],
    };
    let r = s.core / 2.0;
    // From round to the square of the flanges: as high as it is long at a corner, but some of the core
    // stays round.
    let square = |x: f64| ([2.0 * EVEN * x, 2.0 * EVEN * step], 0.14 * hx);
    let rise = (EVEN * hx.hypot(step) - r).min(0.4 * (high - low));
    let mut parts = vec![
        // The metal of the terminals covers its ends.
        ferrite("base", level([s.low, low], inside(&ring, s.metal))),
        ferrite(
            "core",
            Shape::Waist {
                at: [0.0; 2],
                z: [low, high],
                radius: r,
                rise,
                ends: [square(hx - s.metal), square(hx)],
            },
        ),
        ferrite("body", level([high, s.top], ring)),
    ];
    let wire = (0.045 * s.y).clamp(0.05, 0.4).min(0.5 * (high - low));
    for (name, side) in [("wire_1", -1.0), ("wire_2", 1.0)] {
        // From the core over the lower flange and down beside it to the end of the terminal.
        let (from, to) = (
            [side * 0.5 * r, -0.8 * r],
            [side * 0.88 * hx, -(step + 0.55 * wire)],
        );
        let run = [to[0] - from[0], to[1] - from[1]];
        let long = run[0].hypot(run[1]);
        let over = low + 0.55 * wire;
        let line = bent(&[[0.0, over], [long, over], [long, s.metal]], wire);
        let shape = rod(from, run.map(|v| v / long), &line, Section::Round(wire));
        parts.push(part(name, Some(colors::COPPER), Material::Metal, shape));
    }
    parts
}

/// An outline drawn in at both ends by the thickness of the metal there.
fn inside(ring: &[[f64; 2]], by: f64) -> Vec<[f64; 2]> {
    let most = ring.iter().fold(0.0_f64, |m, p| m.max(p[0].abs())) - by;
    (ring.iter())
        .map(|p| [p[0] - p[0].signum() * by.min(p[0].abs()), p[1]])
        .map(|p| [p[0].clamp(-most, most), p[1]])
        .collect()
}

/// A square of ferrite around the core, open in the corners for the wire.
fn square(s: &Sizes) -> Vec<Part> {
    let radius = CORNER * s.x.min(s.y);
    let ring = rounded([s.x, s.y], radius);
    let low = recess(s);
    let floor = low + 0.6 * (s.top - low);
    let hole = s.core * (1.0 + GAP);
    // Round places at the corners of the hole.
    let lobe = 0.11 * s.x.min(s.y);
    let mut open = vec![model::circle(hole)];
    for q in [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]] {
        let at = (hole / 2.0 + 0.2 * lobe) * std::f64::consts::FRAC_1_SQRT_2;
        let around = model::circle(lobe).into_iter();
        open.push(
            around
                .map(|p| [p[0] + q[0] * at, p[1] + q[1] * at])
                .collect(),
        );
    }
    let hole = (plan::union(&open).into_iter().next())
        .and_then(|rings| rings.into_iter().next())
        .unwrap_or_else(|| model::circle(hole));
    let mut parts = vec![
        ferrite(
            "body",
            Shape::Prism {
                ring: ring.clone(),
                z0: low,
                z1: floor,
            },
        ),
        shield(ring.clone(), hole, [floor, s.top]),
    ];
    parts.extend(wound(s, floor));
    // It stands on its corners, between which the terminals are.
    let (hx, hy) = (s.x / 2.0, s.y / 2.0);
    let long = (hy - 0.6 * s.width).min(0.32 * s.y);
    if long > 0.05 {
        for (name, [sx, sy]) in [
            ("foot_1", [-1.0, 1.0]),
            ("foot_2", [-1.0, -1.0]),
            ("foot_3", [1.0, -1.0]),
            ("foot_4", [1.0, 1.0]),
        ] {
            let mut foot = vec![
                [sx * (hx - long), sy * (hy - long)],
                [sx * hx, sy * (hy - long)],
                [sx * hx, sy * hy],
                [sx * (hx - long), sy * hy],
            ];
            let mut radii = [0.0, 0.0, radius, 0.0];
            if signed_area(&foot) < 0.0 {
                foot.reverse();
                radii.reverse();
            }
            if long < 2.0 * radius {
                // Too short for a corner as round as that of the shield: as far as that is over it.
                let under = plan::common(&ring, &foot).into_iter().next();
                let Some(under) = under.filter(|r| signed_area(r) > 0.1 * long * long) else {
                    continue;
                };
                foot = under;
            } else {
                foot = plan::round(&foot, &radii);
            }
            let shape = Shape::Prism {
                ring: foot,
                z0: 0.02,
                z1: low,
            };
            parts.push(ferrite(name, shape));
        }
    }
    parts
}

/// How far the shield of the square form is off the board over its terminals.
fn recess(s: &Sizes) -> f64 {
    (0.12 * s.top).max(s.low)
}

/// The upper part of a shield, with the hole for the core.
fn shield(ring: Vec<[f64; 2]>, hole: Vec<[f64; 2]>, z: [f64; 2]) -> Part {
    let hole = counter_clockwise(hole);
    ferrite("shield", Shape::Frame { ring, hole, z })
}

/// The outline of a shield with its corners cut.
fn eight_sided(s: &Sizes) -> Vec<[f64; 2]> {
    let (hx, hy) = (s.x / 2.0, s.y / 2.0);
    let cut = 0.22 * s.x.min(s.y);
    vec![
        [cut - hx, -hy],
        [hx - cut, -hy],
        [hx, cut - hy],
        [hx, hy - cut],
        [hx - cut, hy],
        [cut - hx, hy],
        [-hx, hy - cut],
        [-hx, cut - hy],
    ]
}

/// An eight-sided shield, with clips over two of its sides.
fn corner(s: &Sizes) -> Vec<Part> {
    let ring = eight_sided(s);
    let floor = s.low + 0.5 * (s.top - s.low);
    let mut parts = vec![
        ferrite(
            "body",
            Shape::Prism {
                ring: ring.clone(),
                z0: s.low,
                z1: floor,
            },
        ),
        shield(ring, model::circle(s.core * (1.0 + GAP)), [floor, s.top]),
    ];
    parts.extend(wound(s, floor));
    parts
}

/// The top of the plate that the round form stands on.
fn plate(s: &Sizes) -> f64 {
    s.low + 0.16 * (s.top - s.low)
}

/// A round shield on a square base.
fn base(s: &Sizes) -> Vec<Part> {
    let small = s.x.min(s.y);
    let over = plate(s);
    let around = 0.96 * small;
    let core = s.core.min(0.8 * around);
    let s = Sizes { core, ..*s };
    let floor = over + 0.6 * (s.top - over);
    let rim = s.top - 0.03 * (s.top - over);
    let mut parts = vec![
        part(
            "base",
            Some(colors::MOLD),
            Material::Body,
            Shape::Prism {
                ring: rounded([s.x - 2.0 * s.metal, s.y], BASE_CORNER * small),
                z0: s.low,
                z1: over,
            },
        ),
        ferrite("body", rounds::bare_disc([0.0; 2], [over, floor], around)),
        shield(
            model::circle(around),
            model::circle(core * (1.0 + GAP)),
            [floor, rim],
        ),
    ];
    parts.extend(wound(&s, floor));
    // A block of solder on the wire at two corners, against the shield.
    let high = (0.1 * small).min(0.8 * (floor - over));
    let (near, far) = (0.335 * small, 0.45 * small);
    for (name, [x0, y0, x1, y1]) in [
        ("joint_1", [near, near, far, far]),
        ("joint_2", [-far, -far, -near, -near]),
    ] {
        let shape = Shape::Prism {
            ring: plan::rect([x0, y0, x1, y1]),
            z0: over,
            z1: over + high,
        };
        parts.push(part(name, Some(colors::TIN), Material::Metal, shape));
    }
    parts
}

/// The body of an inductor pressed from metal powder, between two heights: round at its corners.
pub(super) fn molded([x, y]: [f64; 2], [z0, z1]: [f64; 2]) -> Body {
    let ring = rounded([x, y], CORNER * x.min(y));
    Body {
        outline: drawn([x, y], CORNER * x.min(y)),
        parts: vec![ferrite("body", Shape::Prism { ring, z0, z1 })],
        panels: Some(vec![Panel::flat(
            Face::Top,
            [0.0, 0.0, z1],
            [0.9 * x, 0.9 * y],
        )]),
        ..Body::new([x, y], z0, z1, BodyKind::Parts)
    }
}
