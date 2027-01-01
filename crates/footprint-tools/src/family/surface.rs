//! Surface-mount families other than chips, gull wings, no-lead packages and balls.

use super::apart::{NOISE, Row, not_zero, too_large};
use super::castellated::{self, Bite};
use super::forms::{PARTS, Place, bar, block, part, two_ends};
use super::lamps;
use super::rounds::{self, Axis};
use super::through::GLASS_BELOW;
use super::{
    Dims, Options, Raw, Slot, along_positions, clear_corners, even_pins, four_sides, free_land,
    hundredths, land_shape, molded_body, shorter, two_rows,
};
use ecad_model::Diagnostic;

use crate::Error;
use crate::codes;
use crate::dim::{Dim, Pick};
use crate::ipc::{Ipc, LeadFamily};
use crate::model::colors;
use crate::package::{Body, BodyKind, Land, Lead, Part, Seat, Shape, Side};
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Material, Rgba};
use crate::spec::{Face, Form};

/// Tenths of a millimetre, as in the names of chips.
fn tenths(v: f64) -> String {
    format!("{:02}", (v * 10.0).round() as i64)
}

/// The two rows of a dual package in order: left from the top down, right from the bottom up.
fn dual(pins: usize, pitch: f64) -> Vec<(Side, f64)> {
    [Side::Left, Side::Right]
        .into_iter()
        .flat_map(|side| along_positions(pins / 2, pitch).map(move |along| (side, along)))
        .collect()
}

/// Two terminals of the length `each` at the ends of `whole` leave something between them.
pub(super) fn keep_apart(whole: &Dim, each: &Dim, pick: Pick) -> Result<(), Error> {
    for (whole, each) in [
        (whole.nominal(), each.nominal()),
        (whole.pick(pick), each.pick(pick)),
    ] {
        if 2.0 * each > whole - 1e-6 {
            return Err(Error::Invalid(format!(
                "two terminals of {each} mm meet in a length of {whole} mm"
            )));
        }
    }
    Ok(())
}

pub(super) fn melf(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let (l, dia, t) = (d.need("L")?, d.need("D")?, d.need("t")?);
    keep_apart(&l, &t, pick)?;
    let diameter = dia.nominal();
    let ipc = Ipc::new(LeadFamily::Melf { diameter }, o.ipc);
    let pair = o.lands(&ipc, &l, &t, &dia, false);
    let (lp, dp, tp) = (l.pick(pick), dia.pick(pick), t.pick(pick));
    let axis = dp / 2.0;
    let slots = two_ends(dp, pair, o, |place| {
        let s = place.side.out()[0];
        let cap = bar(
            [s * (lp / 2.0 - tp), 0.0, axis],
            [s * lp / 2.0, 0.0, axis],
            dp,
        );
        place.lead(lp / 2.0 - tp, lp / 2.0, vec![cap])
    });
    let long = lp - 2.0 * tp;
    let on = Axis::lying(long, axis);
    let polar = prefix.starts_with("DIO");
    let form = o.form.unwrap_or(if polar && diameter < GLASS_BELOW {
        Form::Glass
    } else {
        Form::Cylinder
    });
    let thick = 0.94 * dp;
    let parts = if form == Form::Glass {
        rounds::glass(o.color(), [long, thick], on, 0.9 * long)
    } else {
        let color = o.color().or(match (polar, o.bands.len()) {
            (true, _) => Some(colors::MOLD),
            (_, 0) => Some(colors::LACQUER),
            (_, 1..=4) => Some(colors::CARBON_FILM),
            _ => Some(colors::METAL_FILM),
        });
        rounds::axial(form, color, o.bands, polar, [long, thick], on)
    };
    let (print, radius) = rounds::printable(form, polar, [long, thick]);
    let body = Body {
        parts,
        panels: Some(Panel::along(radius, axis, print.map(|x| x - long / 2.0)).to_vec()),
        ..Body::new([lp, dp], 0.0, dp, PARTS)
    };
    let stem = format!("{prefix}{}{}{{s}}", tenths(l.nominal()), tenths(diameter));
    Ok(Raw::new(slots, body, pair.courtyard, stem))
}

/// The size of a body, `E`, `D` and `A`, that stands on two terminals: their span `L`, their length `Lp`
/// and their width `b`.
pub(super) fn on_two_feet(d: &Dims, pick: Pick) -> Result<([Dim; 3], [Dim; 3]), Error> {
    let body = [d.need("E")?, d.need("D")?, d.need("A")?];
    let [l, foot, b] = [d.need("L")?, d.need("Lp")?, d.need("b")?];
    keep_apart(&l, &foot, pick)?;
    Ok((body, [l, foot, b]))
}

pub(super) fn can(d: &Dims, pick: Pick, o: &Options, prefix: &str) -> Result<Raw, Error> {
    let ([bx, by, a], [l, foot, b]) = on_two_feet(d, pick)?;
    let height = a.nominal();
    let ipc = Ipc::new(LeadFamily::Can { height }, o.ipc);
    let pair = o.lands(&ipc, &l, &foot, &b, false);
    let (x, y, top) = (bx.pick(pick), by.pick(pick), a.pick(pick));
    let crystal = prefix.starts_with("XTAL");
    let gap = l.nominal() - 2.0 * foot.nominal();
    if gap > bx.nominal() - NOISE {
        return too_large(
            d,
            "L",
            format!(
                "the terminals begin {gap:.3} mm apart, outside a base of {:.3} mm (E)",
                bx.nominal()
            ),
        );
    }
    let least = bx.nominal().min(by.nominal());
    let round = d.get("D1").filter(|_| !crystal);
    if let Some(round) = round.filter(|v| v.nominal() > least + NOISE) {
        let text = format!(
            "a can of {:.3} mm is wider than its base, {least:.3} mm",
            round.nominal()
        );
        return too_large(d, "D1", text);
    }
    let c = d.or("c", Dim::range(0.1, 0.2)).pick(pick);
    let z0 = d.or("A1", Dim::basic(0.0)).pick(pick).max(c / 2.0);
    let base = z0 + (0.12 * (top - z0)).clamp(0.1, 1.0).min(0.5 * (top - z0));
    let slots = two_ends(b.pick(pick), pair, o, |place| {
        let tip = l.pick(pick) / 2.0;
        let inner = tip - foot.pick(pick);
        let mut line = vec![[inner, c / 2.0], [tip, c / 2.0]];
        if z0 >= c {
            // The base stands higher: the inner end goes up into it.
            let at = (inner + c / 2.0).min((x - c) / 2.0).min(tip - c / 2.0);
            line[0][0] = at;
            line.insert(0, [at, z0 + 0.5 * (base - z0)]);
        }
        place.lead(inner, tip, vec![place.strip(&line, c)])
    });
    let (hx, hy) = (x / 2.0, y / 2.0);
    let mut parts = Vec::new();
    let panels;
    if crystal {
        panels = crystal_panels([0.96 * x, 0.96 * y], [base, top]);
        parts.extend(posts(
            [hx, hy],
            0.96 * hy,
            [base, base + 0.12 * (top - base)],
        ));
        parts.push(part(
            "base",
            Some(colors::MOLD),
            Material::Body,
            block([-hx, -hy, z0], [hx, hy, base]),
        ));
        parts.extend(crystal_can([0.96 * x, 0.96 * y], [base, top], colors::CAN));
    } else {
        // The corners of the positive end are cut.
        let cut = 0.18 * x.min(y);
        let ring = vec![
            [-hx + cut, -hy],
            [hx, -hy],
            [hx, hy],
            [-hx + cut, hy],
            [-hx, hy - cut],
            [-hx, -hy + cut],
        ];
        parts.push(part(
            "base",
            Some(colors::MOLD),
            Material::Body,
            Shape::Prism { ring, z0, z1: base },
        ));
        let around = round.map_or(0.96 * x.min(y), |v| v.pick(pick).min(x.min(y)));
        // The base holds the can between its corners, which stand higher.
        let rim = base + (0.08 * (top - z0)).min(0.6);
        let near = 0.72 * around;
        for (name, signs) in [
            ("corner_1", [-1.0, 1.0]),
            ("corner_2", [-1.0, -1.0]),
            ("corner_3", [1.0, -1.0]),
            ("corner_4", [1.0, 1.0]),
        ] {
            let cut = if signs[0] < 0.0 { cut } else { 0.0 };
            let mut ring = vec![[hx, near - hx], [hx, hy - cut], [hx - cut, hy]];
            if cut <= 0.0 {
                ring.pop();
            }
            ring.push([near - hy, hy]);
            if near - hx >= hy - cut {
                continue;
            }
            let shape = Shape::Prism {
                ring: plan::mirrored(ring, signs),
                z0: base,
                z1: rim,
            };
            parts.push(part(name, Some(colors::MOLD), Material::Body, shape));
        }
        parts.push(part(
            "body",
            Some(colors::CAN),
            Material::Metal,
            rounds::bare_can([0.0; 2], [base, top], around),
        ));
        // The black half moon on the negative side of the top.
        let r = 0.41 * around;
        let center = [-0.09 * r, 0.0, top];
        let mut all = vec![Panel::flat(Face::Top, center, [1.35 * r, 1.3 * r])];
        let straight = rounds::sleeve(top - base, around).map(|z| base + z);
        all.extend(Panel::around([0.0; 2], around / 2.0, straight));
        panels = all;
        let half = (0..=12)
            .map(|k| (f64::from(k) / 12.0 * 100.0 - 50.0).to_radians().sin_cos())
            .map(|(s, c)| [r * c, r * s])
            .collect();
        parts.push(part(
            "polarity_mark",
            Some(colors::MOLD),
            Material::Marking,
            Shape::Prism {
                ring: half,
                z0: top,
                z1: top + 0.01,
            },
        ));
    }
    let body = Body {
        parts,
        panels: Some(panels),
        ..Body::new([x, y], z0, top, PARTS)
    };
    let size = if crystal || (bx.nominal() - by.nominal()).abs() > 0.05 {
        format!("{}X{}", hundredths(bx.nominal()), hundredths(by.nominal()))
    } else {
        hundredths(bx.nominal())
    };
    let stem = format!("{prefix}{size}X{}{{s}}", hundredths(a.maximum()));
    Ok(Raw::new(slots, body, pair.courtyard, stem))
}

/// An oblong of two half circles about `at`, `x` long and `y` wide, or the other way round.
pub(super) fn stadium(at: [f64; 2], x: f64, y: f64) -> Vec<[f64; 2]> {
    let r = x.min(y) / 2.0;
    let square = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];
    let mut ring: Vec<[f64; 2]> = Vec::new();
    for (q, c) in square.iter().enumerate() {
        for k in 0..=3 {
            let (s, o) = ((q as f64 + f64::from(k) / 3.0) * std::f64::consts::FRAC_PI_2).sin_cos();
            let p = [
                at[0] + c[0] * (x / 2.0 - r) + r * o,
                at[1] + c[1] * (y / 2.0 - r) + r * s,
            ];
            let apart = |v: &[f64; 2]| (v[0] - p[0]).hypot(v[1] - p[1]) > 1e-9;
            if ring.last().is_none_or(apart) && ring.first().is_none_or(apart) {
                ring.push(p);
            }
        }
    }
    ring
}

/// The can of a crystal, oblong and with a rounded edge, over the flange that seals it at its foot:
/// the rim of the can on that of the plate under it.
pub(super) fn crystal_can([x, y]: [f64; 2], [z0, z1]: [f64; 2], color: Rgba) -> [Part; 3] {
    let edge = crystal_edge([x, y]);
    let foot = z0 + (0.12 * (z1 - z0)).min(0.45);
    let middle = f64::midpoint(z0, foot);
    let metal = |name, [x, y]: [f64; 2], z: [f64; 2], radius: f64| {
        let ring = stadium([0.0; 2], x, y);
        let shape = Shape::Can { ring, z, radius };
        part(name, Some(color), Material::Metal, shape)
    };
    let rim = 0.3 * edge;
    [
        metal(
            "body",
            [x - 2.0 * edge, y - 2.0 * edge],
            [foot, z1],
            crystal_round([x, y], [foot, z1]),
        ),
        metal(
            "flange",
            [x - rim, y - rim],
            [middle, foot],
            0.5 * (foot - middle),
        ),
        metal("plate", [x, y], [z0, middle], 0.5 * (middle - z0)),
    ]
}

/// Radius of the edge around the top of a crystal's can.
fn crystal_round([x, y]: [f64; 2], [foot, top]: [f64; 2]) -> f64 {
    (0.16 * x.min(y)).min(0.4 * (top - foot))
}

/// How far the can of a crystal is within its flange.
fn crystal_edge([x, y]: [f64; 2]) -> f64 {
    (0.09 * x.min(y)).min(0.45)
}

/// Where the can of a crystal takes markings: its top, and its flat sides.
pub(super) fn crystal_panels([x, y]: [f64; 2], [z0, z1]: [f64; 2]) -> Vec<Panel> {
    let edge = crystal_edge([x, y]);
    let (long, deep) = (x - 2.0 * edge, y - 2.0 * edge);
    let foot = z0 + (0.12 * (z1 - z0)).min(0.45);
    let round = crystal_round([x, y], [foot, z1]);
    let flat = [long - 0.3 * deep - 2.0 * round, deep - 2.0 * round];
    let top = Panel::flat(Face::Top, [0.0, 0.0, z1], flat);
    let sides = Panel::sides([0.0; 2], [long, deep], [foot, z1 - round]);
    let flat = (sides.into_iter())
        .filter(|p| matches!(p.face, Face::Front | Face::Back) && long > deep + 0.5)
        .map(|p| Panel {
            size: [long - deep, p.size[1]],
            ..p
        });
    std::iter::once(top).chain(flat).collect()
}

/// The raised corners of the base that hold the flange of a crystal, whose round ends have the
/// radius `r`.
fn posts([hx, hy]: [f64; 2], r: f64, [z0, z1]: [f64; 2]) -> Vec<Part> {
    // The ends of the flange are about a point at 0.96 of the half length less its radius.
    let middle = 0.96 * hx - r;
    let names = ["corner_1", "corner_2", "corner_3", "corner_4"];
    let turns = [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0]];
    (names.into_iter().zip(turns))
        .map(|(name, signs)| {
            // Along the flange, a little off it, from its end to its side.
            let mut ring: Vec<[f64; 2]> = (1..=4)
                .map(|k| {
                    let (s, c) = (f64::from(k) * 0.3).sin_cos();
                    [middle + 1.03 * r * c, 1.03 * r * s]
                })
                .filter(|p| p[0] < hx && p[1] < hy)
                .collect();
            if let (Some(first), Some(last)) = (ring.first().copied(), ring.last().copied()) {
                ring.extend([[last[0], hy], [hx, hy], [hx, first[1]]]);
            }
            // Those points run clockwise.
            ring.reverse();
            let ring = plan::mirrored(ring, signs);
            part(
                name,
                Some(colors::MOLD),
                Material::Body,
                Shape::Prism { ring, z0, z1 },
            )
        })
        .collect()
}

/// Moves the facing edges of the lands of a small body apart to `least`: of two lands that face each
/// other across the middle, each gives half of what lacks. Says whether that changed any.
pub(super) fn part_terminals(slots: &mut [Slot], least: f64) -> bool {
    let mut changed = false;
    for k in 0..2 {
        // From one land to the other in the direction `k`.
        let gap = |a: &Land, b: &Land, k: usize| {
            (a.center[k] - b.center[k]).abs() - f64::midpoint(a.size[k], b.size[k])
        };
        let less: Vec<f64> = (slots.iter())
            .map(|Slot { land: a, .. }| {
                (slots.iter().map(|s| &s.land))
                    .filter(|b| a.center[k].min(b.center[k]) < -1e-6)
                    .filter(|b| a.center[k].max(b.center[k]) > 1e-6)
                    .filter(|b| gap(a, b, 1 - k) < least - 1e-6)
                    .map(|b| (least - gap(a, b, k)) / 2.0)
                    .fold(0.0, f64::max)
            })
            .collect();
        for (land, less) in slots.iter_mut().map(|s| &mut s.land).zip(less) {
            if less > 1e-6 {
                land.size[k] -= less;
                land.center[k] += land.center[k].signum() * less / 2.0;
                changed = true;
            }
        }
    }
    changed
}

/// Whether a leadless body of this kind is ceramic under a metal lid, with gold terminals.
pub(crate) fn has_lid(prefix: &str) -> bool {
    ["XTAL", "OSC", "LCC"].iter().any(|p| prefix.starts_with(p))
}

/// How the ceramic of a crystal is cut: on its edges, and how far up from the board metal lines its corners.
#[derive(Default)]
struct Cut {
    /// Round notches in the corners that are lined with metal.
    lined: bool,
    /// The recesses of terminals in its sides.
    recesses: Vec<Bite>,
}

/// Shares of the smaller side of a body under a ceramic lid: how far in from the edge the lid is, the
/// radius of its corners, that of the bare notches in the corners of the base, and the depth of the
/// recesses in its ends.
const LID_INSET: f64 = 0.06;
const LID_CORNER: f64 = 0.1;
const BARE_NOTCH: f64 = 0.06;
const RECESS: f64 = 0.035;
/// Shares of the height of that body where its base and the glass on it end.
const GLASS: [f64; 2] = [0.54, 0.63];

/// Makes a plain body the ceramic one of a crystal, with a lid on it: a rounded one of metal, or with
/// [`Form::CeramicLid`] one of the same ceramic on a line of glass.
fn lidded(body: &mut Body, o: &Options, cut: &Cut) {
    let (hx, hy) = (body.x / 2.0, body.y / 2.0);
    let small = body.x.min(body.y);
    let high = body.z1 - body.z0;
    let at = |share: f64| body.z0 + share * high;
    let glass = o.form == Some(Form::CeramicLid);
    let own = |color| o.body.color.is_none().then_some(color);
    let notch = if glass && !cut.lined {
        BARE_NOTCH * small
    } else {
        0.09 * small
    };
    let round = |inset: f64, radius: f64| {
        let ring = plan::rect([inset - hx, inset - hy, hx - inset, hy - inset]);
        plan::round_in(&ring, &[radius; 4], 3)
    };
    let inset = LID_INSET * small;
    // The top of the ceramic, the closure on it, and how far in the flat of the lid is.
    let (edge, ceramic, closure, flat) = if glass {
        let (edge, top) = (at(GLASS[0]), body.z1);
        let seam = at(GLASS[1]);
        let radius = 0.2 * (top - seam);
        let color = own(colors::BLACK_CERAMIC);
        let corner = LID_CORNER * small;
        // The glass is pressed out a little under the lid.
        let line = Shape::Prism {
            ring: round(0.85 * inset, corner),
            z0: edge,
            z1: seam,
        };
        let lid = Shape::Can {
            ring: round(inset, corner),
            z: [seam, top],
            radius,
        };
        let closure = [
            part("seam", Some(colors::SEAL_GLASS), Material::Body, line),
            part("lid", color, Material::Body, lid),
        ];
        (edge, color, closure, inset + radius)
    } else {
        let (edge, seam) = (at(0.7), at(0.82));
        let top = body.z1 - seam;
        let radius = (0.7 * top).min(inset);
        let line = Shape::Can {
            ring: round(0.8 * inset, 1.6 * inset),
            z: [edge, seam],
            radius: 0.6 * (seam - edge),
        };
        let lid = Shape::Can {
            ring: round(2.2 * inset, 1.2 * inset),
            z: [seam, body.z1],
            radius,
        };
        let closure = [
            part("seam", Some(colors::GOLD), Material::Metal, line),
            part("lid", Some(colors::CAN), Material::Metal, lid),
        ];
        (
            edge,
            own(colors::DARK_CERAMIC),
            closure,
            2.2 * inset + radius,
        )
    };
    let corner = if cut.lined || glass { notch } else { 0.0 };
    let base = Shape::Prism {
        ring: castellated::notched([hx, hy], corner, &cut.recesses),
        z0: body.z0,
        z1: edge,
    };
    body.parts = vec![part("body", ceramic, Material::Body, base)];
    body.parts.extend(closure);
    if cut.lined {
        let up = body.z0 + 0.6 * (edge - body.z0);
        let names = ["corner_1", "corner_2", "corner_3", "corner_4"];
        let linings = castellated::corners([hx, hy], notch);
        for (name, ring) in names.into_iter().zip(linings) {
            let shape = Shape::Prism {
                ring,
                z0: body.z0,
                z1: up,
            };
            body.parts
                .push(part(name, Some(colors::GOLD), Material::Metal, shape));
        }
    }
    body.kind = PARTS;
    // The dot is on the flat of the lid.
    let dot = flat + 0.6 * (0.12 * small).clamp(0.25, 1.0);
    body.mark = Some([dot - hx, hy - dot]);
    let size = [body.x, body.y].map(|v| v - 2.0 * flat);
    let middle = [0.0, 0.0, body.z1];
    body.panels = Some(vec![Panel::flat(Face::Top, middle, size)]);
}

/// The terminals at the ends of a ceramic body under a ceramic lid: the recess in each end, and how
/// high its metal goes.
fn end_recesses(
    d: &Dims,
    pick: Pick,
    body: &Body,
    [long, wide]: [f64; 2],
    places: &[Place],
) -> Result<(Vec<Bite>, f64), Error> {
    let across = d.get("b3").map_or(0.5 * wide, |v| v.pick(pick));
    let base = body.z0 + GLASS[0] * (body.z1 - body.z0);
    let high = d.get("T").map_or(0.75 * base, |v| v.pick(pick));
    if across > wide + 1e-9 {
        return Err(Error::Invalid(format!(
            "the metal on the ends (b3 {across:.2} mm) is wider than the terminals (b {wide:.2} mm)"
        )));
    }
    if high > base {
        return Err(Error::Invalid(format!(
            "the metal on the ends (T {high:.2} mm) is higher than the ceramic under the lid, \
             {base:.2} mm"
        )));
    }
    let deep = (RECESS * body.x.min(body.y))
        .min(0.5 * long)
        .min(across / 2.0)
        .max(2.0 * castellated::METAL);
    let bites = places.iter().map(|p| Bite {
        side: p.side,
        along: p.along,
        half: across / 2.0,
        deep,
    });
    Ok((bites.collect(), high))
}

/// The nominal terminals of a small no-lead package, at these places with their lengths and widths,
/// do not touch each other and lie under the body.
fn under_body(d: &Dims, places: &[([f64; 2], (Dim, Dim))]) -> Result<(), Error> {
    let half = [d.need("E")?, d.need("D")?].map(|v| v.nominal() / 2.0);
    let size = |(l, b): &(Dim, Dim)| [l.nominal(), b.nominal()];
    for (k, row) in ["L", "b"].into_iter().enumerate() {
        for (at, terminal) in places {
            let reach = at[k].abs() + size(terminal)[k] / 2.0;
            if reach > half[k] + LEAST_SIDE {
                let text = format!(
                    "a terminal reaches {reach:.3} mm from the middle, past the side of the body at \
                     {:.3} mm",
                    half[k]
                );
                return too_large(d, row, text);
            }
        }
    }
    let pitch = d.get("e1").map(|v| v.nominal());
    let count = places.len().div_ceil(2);
    Row { d, count }.neighbours("b", pitch)?;
    for (i, (p, a)) in places.iter().enumerate() {
        for (q, b) in &places[..i] {
            let [x, y] =
                [0, 1].map(|k| (p[k] - q[k]).abs() - f64::midpoint(size(a)[k], size(b)[k]));
            if x.max(y) < NOISE {
                return too_large(
                    d,
                    "L",
                    format!(
                        "terminals {:.3} and {:.3} mm long meet under the body",
                        size(b)[0],
                        size(a)[0]
                    ),
                );
            }
        }
    }
    Ok(())
}

/// How far drawings round the terminals of such a package past its sides, mm.
const LEAST_SIDE: f64 = 0.01;

/// How far the metal up the ends of a small no-lead package goes into them and stands out, mm.
const FLANK: f64 = 0.01;

pub(super) fn dfn(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if !(2..=4).contains(&pins) {
        return Err(Error::Invalid(format!(
            "a DFN has 2, 3 or 4 terminals, not {pins}"
        )));
    }
    let (bx, by) = (d.need("E")?, d.need("D")?);
    let (l, b, e) = (d.need("L")?, d.need("b")?, d.need("e")?.nominal());
    let down = if pins > 2 {
        d.need("e1")?.nominal() / 2.0
    } else {
        0.0
    };
    let first = d.get("L1").filter(|_| pins == 2).unwrap_or(l);
    let single = if pins == 3 {
        (d.or("L1", l), d.need("b1")?)
    } else {
        (l, b)
    };
    let right = d.get("e2").map_or(e / 2.0, |v| v.nominal());
    if !(0.0..=e).contains(&right) {
        return Err(Error::Invalid(format!(
            "e2 is {right:.2} mm: the terminals on the right are 0 to e ({e:.2} mm) from the middle"
        )));
    }
    let left = right - e;
    let places: Vec<([f64; 2], (Dim, Dim))> = match pins {
        2 => vec![([left, 0.0], (first, b)), ([right, 0.0], (l, b))],
        3 => vec![
            ([left, down], (l, b)),
            ([left, -down], (l, b)),
            ([right, 0.0], single),
        ],
        _ => vec![
            ([left, down], (l, b)),
            ([left, -down], (l, b)),
            ([right, -down], (l, b)),
            ([right, down], (l, b)),
        ],
    };
    under_body(d, &places)?;
    let ipc = Ipc::new(LeadFamily::Underbody, o.ipc);
    let z = d.or("A1", Dim::new(0.0, 0.02, 0.05)).pick(pick).max(0.005);
    let end = bx.pick(pick) / 2.0;
    let flank = d.get("b3").zip(d.get("T"));
    let flank = flank.map(|(b3, t)| [b3.pick(pick), t.pick(pick)]);
    let top = d.get("A").map_or(1.0, |a| a.pick(pick));
    if let Some([_, high]) = flank.filter(|f| f[1] >= top) {
        return Err(Error::Invalid(format!(
            "the metal up the ends (T {high:.2} mm) is not lower than the body (A {top:.2} mm)"
        )));
    }
    let mut slots = Vec::new();
    for (i, (at, (l, b))) in places.into_iter().enumerate() {
        let id = (i + 1).to_string();
        let size = [ipc.around(&l), ipc.around(&b)];
        let (hx, hy) = (l.pick(pick) / 2.0, b.pick(pick) / 2.0);
        // The longest terminals beside metal on the ends stop at the end.
        let hx = match flank {
            Some(_) => hx.min((end - at[0].abs()).max(0.0)),
            None => hx,
        };
        // Metal that ends at a side of the body stands out of it.
        let out = |v: f64, half: f64| {
            if (v.abs() - half).abs() < super::SHOWN {
                (half + super::SHOWN).copysign(v)
            } else {
                v
            }
        };
        let deep = by.pick(pick) / 2.0;
        let min = [out(at[0] - hx, end), out(at[1] - hy, deep), 0.0];
        let max = [out(at[0] + hx, end), out(at[1] + hy, deep), z + 0.05];
        let lead = match flank {
            Some([wide, high]) => {
                // Metal on the end of the body, joined to the terminal by a neck as wide.
                let (half, out) = (wide.min(2.0 * hy) / 2.0, at[0].signum());
                let slab = |from: f64, to: f64, z: f64| {
                    block([from, at[1] - half, 0.0], [to, at[1] + half, z])
                };
                let mut shapes = vec![
                    block(min, max),
                    slab(out * (end - FLANK), out * (end + FLANK), high),
                ];
                if out * at[0] + hx < end - FLANK - 1e-6 {
                    shapes.push(slab(at[0] + out * hx, out * (end - FLANK), max[2]));
                }
                Lead::Formed {
                    side: None,
                    seat: Seat {
                        center: at,
                        size: [2.0 * hx, 2.0 * hy],
                        round: false,
                    },
                    shapes,
                }
            }
            None => Lead::Box { min, max },
        };
        slots.push(Slot::new(free_land(id, at, size, land_shape(o), o), lead));
    }
    let mut notes = Vec::new();
    let least = o.settings.least_gap();
    if o.drawn.is_none() && part_terminals(&mut slots, least) {
        notes.push(shorter(format!(
            "the lands are smaller than their fillets ask for, to keep {least} mm between them"
        )));
    }
    let mut body = molded_body(d, pick, o, bx.pick(pick), by.pick(pick), z);
    body.kind = BodyKind::Molded {
        parting: body.z0,
        draft: 0.0,
    };
    if has_lid(prefix) {
        lidded(
            &mut body,
            o,
            &Cut {
                lined: true,
                ..Cut::default()
            },
        );
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let (x, y) = (hundredths(bx.nominal()), hundredths(by.nominal()));
    let h = hundredths(height);
    let short = ["FUS", "IND", "LED", "CAP"]
        .iter()
        .any(|p| prefix.starts_with(p));
    let stem = if prefix.starts_with("OSC") {
        format!("{prefix}{}P{x}X{y}X{h}-{{n}}{{s}}", hundredths(e))
    } else if prefix.starts_with("XTAL") {
        format!("{prefix}{x}X{y}X{h}{{s}}")
    } else if short {
        let size = [bx, by].map(|v| tenths(v.nominal())).concat();
        format!("{prefix}{size}X{h}{{s}}")
    } else {
        format!("{prefix}{x}X{y}X{h}-{{n}}{{s}}")
    };
    Ok(Raw {
        pitch: Some(e),
        notes,
        ..Raw::new(slots, body, ipc.goals.courtyard, stem)
    })
}

/// Makes the body of a carrier its socket: a wall around the well that takes the carrier.
fn open_socket(body: &mut Body) {
    let [x, y] = [body.x, body.y];
    let wall = (0.12 * x.min(y)).min(2.2);
    let well = [x - 2.0 * wall, y - 2.0 * wall];
    let floor = body.z0 + 0.35 * (body.z1 - body.z0);
    let mut parts = vec![part(
        "body",
        None,
        Material::Body,
        block(
            [-well[0] / 2.0, -well[1] / 2.0, body.z0],
            [well[0] / 2.0, well[1] / 2.0, floor],
        ),
    )];
    let walls = lamps::around_opening([x, y], well, body.pin1_chamfer);
    for (name, ring) in ["wall_1", "wall_2"].into_iter().zip(walls) {
        let shape = Shape::Prism {
            ring,
            z0: body.z0,
            z1: body.z1,
        };
        parts.push(part(name, None, Material::Body, shape));
    }
    body.parts = parts;
    body.kind = PARTS;
    body.panels = Some(vec![Panel::flat(Face::Top, [0.0, 0.0, floor], well)]);
    body.mark = body.mark.map(|[x, _]| [x, (y - wall) / 2.0]);
}

/// The forms of the terminals on the sides of a ceramic body.
fn is_concave(prefix: &str) -> bool {
    !["CAF", "SF", "CAXE", "CAXS"]
        .iter()
        .any(|end| prefix.ends_with(end))
}

/// A ceramic body on its terminals.
fn ceramic_body(d: &Dims, pick: Pick, o: &Options, x: f64, y: f64) -> Body {
    let z = d.or("A1", Dim::basic(0.02)).pick(pick).max(0.02);
    let mut body = molded_body(d, pick, o, x, y, z);
    body.kind = BodyKind::Molded {
        parting: body.z0,
        draft: 0.0,
    };
    body
}

/// The length of the raised middle of a chip and the height of its ends, when it has one: between the
/// terminals of the length `l`, in an overall `size` along X.
fn raised(d: &Dims, [size, l, height]: [&Dim; 3]) -> Result<Option<(Dim, Dim)>, Error> {
    let Some(middle) = d.get("E1") else {
        return Ok(None);
    };
    let ends = d.or("A3", Dim::basic(0.45 * height.nominal()));
    let free = size.nominal() - 2.0 * l.nominal();
    if middle.nominal() > free + 1e-9 {
        return Err(Error::Invalid(format!(
            "the raised middle (E1 {:.2} mm) is longer than the {free:.2} mm between the terminals",
            middle.nominal()
        )));
    }
    if ends.nominal() >= height.nominal() {
        return Err(Error::Invalid(format!(
            "the ends (A3 {:.2} mm) are not lower than the middle (A {:.2} mm)",
            ends.nominal(),
            height.nominal()
        )));
    }
    Ok(Some((middle, ends)))
}

/// Thickness of the glaze over the resistors of an array, and of flat metal on its body, mm.
const GLAZE: f64 = 0.02;
const LAID: f64 = 0.01;

pub(super) fn chip_array(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    even_pins(pins)?;
    let (bx, by, a) = (d.need("E")?, d.need("D")?, d.need("A")?);
    let (l, b) = (d.need("L")?, d.need("b")?);
    let pitch = if pins > 2 {
        d.need("e")?.nominal()
    } else {
        0.0
    };
    let height = a.nominal();
    let concave = is_concave(prefix);
    let ipc = |w: &Dim| {
        if concave {
            Ipc::new(LeadFamily::Castellated { height }, o.ipc)
        } else {
            Ipc::chip(w, &a, o.ipc)
        }
    };
    let mut body = ceramic_body(d, pick, o, bx.pick(pick), by.pick(pick));
    let edge = body.x / 2.0;
    let lid = concave && has_lid(prefix);
    let lamp = prefix.starts_with("LED");
    let (long, wide) = (l.pick(pick), b.pick(pick));
    // The half hole of a terminal with a side of its own.
    let hole = (d.get("R"))
        .map_or_else(|| (0.3 * wide).min(0.6 * long), |r| r.pick(pick))
        .min(0.8 * long)
        .min(0.4 * wide)
        .max(2.0 * castellated::METAL);
    let through = concave && !lid;
    let last = pins / 2 - 1;
    // Each terminal with its width: one in a corner can be wider, and grows towards the end of the body.
    let places: Vec<(Place, Dim)> = (dual(pins, pitch).into_iter().enumerate())
        .map(|(i, (side, along))| {
            let k = i % (last + 1);
            let corner = pins > 2 && (k == 0 || k == last);
            let own = d.get("b1").filter(|_| corner).unwrap_or(b);
            let more = (own.nominal() - b.nominal()) / 2.0;
            let place = Place {
                side,
                along: along + more * along.signum(),
                width: own.pick(pick),
            };
            (place, own)
        })
        .collect();
    let recesses: Vec<Bite> = if through {
        (places.iter())
            .map(|(place, _)| Bite::hole(*place, hole))
            .collect()
    } else if prefix.contains("CAX") {
        // Between the terminals, which stand out.
        [Side::Left, Side::Right]
            .into_iter()
            .flat_map(|side| {
                let half = (pitch - wide) / 2.0;
                (along_positions((pins / 2).saturating_sub(1), pitch))
                    .filter(move |_| half > 0.02)
                    .map(move |along| Bite {
                        side,
                        along,
                        // The sides of the metal are in front of those of the recess.
                        half: half + super::SHOWN,
                        deep: 0.7 * long,
                    })
            })
            .collect()
    } else {
        Vec::new()
    };
    let thin = castellated::metal(body.z1);
    let size = [body.x, body.y];
    let glazed = prefix.starts_with("RES");
    let raised = raised(d, [&bx, &l, &a])?;
    // The top of the terminals, lower than that of a raised middle.
    let mut ends = body.z1;
    // The recesses under a ceramic lid, and how high their metal goes.
    let mut end_metal = None;
    if lid {
        let mut cut = Cut::default();
        if o.form == Some(Form::CeramicLid) {
            let places: Vec<Place> = places.iter().map(|p| p.0).collect();
            let (bites, high) = end_recesses(d, pick, &body, [long, wide], &places)?;
            cut.recesses.clone_from(&bites);
            end_metal = Some((bites, high));
        }
        lidded(&mut body, o, &cut);
    } else if lamp {
        let high = body.z1;
        body = lamps::array(size, high, long, pins, &recesses, o);
    } else {
        // Metal lies on it, and a glaze as high or a little higher.
        let metal = if through { thin } else { LAID };
        // Between the terminals, which reach over the top.
        let mut free = 2.0 * (edge - long);
        if glazed && raised.is_some() {
            body.z1 -= GLAZE;
        }
        if let Some((middle, high)) = raised {
            (ends, free) = (
                high.pick(pick).min(body.z1 - metal),
                middle.pick(pick).min(free),
            );
        } else {
            if glazed && !through {
                ends -= GLAZE - metal;
            }
            body.z1 = ends - metal;
        }
        let ring = castellated::outline(size, &recesses, [0.0; 4]);
        body.parts = super::forms::body(Shape::Prism {
            ring,
            z0: body.z0,
            z1: ends - metal,
        });
        if raised.is_some() {
            let (x, y) = (free / 2.0, body.y / 2.0);
            let shape = block([-x, -y, ends - metal], [x, y, body.z1]);
            (body.parts).push(part("middle", None, Material::Body, shape));
        }
        body.kind = PARTS;
        let top = body.z1;
        let small = body.x.min(body.y);
        body.mark = Some([
            (0.12 * small - free / 2.0).min(0.0),
            body.y / 2.0 - 0.14 * small,
        ]);
        let (mut from, to) = (-free / 2.0, free / 2.0);
        if pins == 2 && o.polarized {
            let band = [from + 0.02 * size[0], from + 0.09 * size[0]];
            body.band = Some(band);
            from = band[1];
        }
        let middle = [f64::midpoint(from, to), 0.0, top];
        body.panels = Some(vec![Panel::flat(Face::Top, middle, [to - from, body.y])]);
    }
    if glazed {
        // The glaze over the resistors, as far as the terminals.
        let half = edge - if through { long } else { 0.8 * long };
        if half > 0.0 {
            let top = [body.z1 - 0.01, body.z1 + GLAZE];
            let glaze = block(
                [-half, 0.02 - body.y / 2.0, top[0]],
                [half, body.y / 2.0 - 0.02, top[1]],
            );
            let color = Some(colors::RESISTOR);
            (body.parts).push(part("glaze", color, Material::Body, glaze));
            let on_it = [0.0, 0.0, body.z1 + GLAZE];
            // It reads along a long one.
            let turn = if body.y > body.x { 90.0 } else { 0.0 };
            let panel = Panel::flat(Face::Top, on_it, [2.0 * half, body.y]);
            body.panels = Some(vec![panel.turned(turn)]);
        }
    }
    let mut slots = Vec::new();
    let reach = (places.iter())
        .map(|(place, own)| place.along.abs() + own.nominal() / 2.0)
        .fold(0.0, f64::max);
    if reach > by.nominal() / 2.0 + 0.05 {
        return Err(Error::Invalid(format!(
            "the terminals reach {reach:.2} mm from the middle, past the end of the body (D {:.2} mm)",
            by.nominal()
        )));
    }
    let mut narrow = false;
    let (least, between) = (o.settings.least_gap(), o.settings.wide_gap());
    for (i, (place, w)) in places.into_iter().enumerate() {
        let id = (i + 1).to_string();
        let mut pair = o.lands(&ipc(&w), &bx, &l, &w, false);
        // The fillets at the sides leave room between the lands.
        let most = (pitch - between).max(b.nominal());
        if o.drawn.is_none() && pins > 2 && pair.x > most + (w.nominal() - b.nominal()) {
            pair.x = most + (w.nominal() - b.nominal());
            narrow = true;
        }
        let base = if lamp {
            lamps::chip_base(body.z1)
        } else if through {
            ends - thin
        } else {
            ends
        };
        let lead = if let Some((bites, high)) = &end_metal {
            let bite = bites.get(i).copied().unwrap_or(Bite::hole(place, hole));
            castellated::terminal(place, [edge, long], bite, *high, false)
        } else if lid {
            place.castellation(edge, long, 0.6 * body.z1)
        } else if through {
            let high = base + if lamp { 0.0 } else { thin };
            castellated::terminal(place, [edge, long], Bite::hole(place, hole), high, true)
        } else {
            // The metal at an end of the body stands out of it there too.
            let Place { side, along, width } = place;
            let more = if ((along.abs() + width / 2.0) - body.y / 2.0).abs() < super::SHOWN {
                super::SHOWN
            } else {
                0.0
            };
            Lead::NoLead {
                side,
                along: along + (more / 2.0).copysign(along),
                width: width + more,
                length: long,
                thickness: if lamp { base + LAID } else { ends },
                edge,
            }
        };
        slots.push(Slot::new(place.land(id, pair, o), lead));
    }
    let parted = o.drawn.is_none() && part_terminals(&mut slots, least);
    let (x, y) = (bx.nominal(), by.nominal());
    let h = hundredths(a.maximum());
    let long = format!("{}X{}X{h}", hundredths(x), hundredths(y));
    let stem = if prefix.starts_with("XTAL") {
        format!("{prefix}{long}{{s}}")
    } else if ["FUS", "INDSC", "RESSC"]
        .iter()
        .any(|p| prefix.starts_with(p))
    {
        format!("{prefix}{}{}X{h}{{s}}", tenths(x), tenths(y))
    } else if pins == 2 {
        format!("{prefix}{long}-{{n}}{{s}}")
    } else {
        format!("{prefix}{}P{long}-{{n}}{{s}}", hundredths(pitch))
    };
    Ok(Raw {
        pitch: (pins > 2).then_some(pitch),
        notes: [
            narrow.then(|| {
                shorter(format!(
                    "the lands are narrower than their fillets ask for, to keep {between} mm between them"
                ))
            }),
            parted.then(|| {
                shorter(format!(
                    "the lands end {least} mm apart under the body"
                ))
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
        ..Raw::new(slots, body, ipc(&b).goals.courtyard, stem)
    })
}

pub(super) fn corner_concave(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
) -> Result<Raw, Error> {
    let (bx, by, a) = (d.need("E")?, d.need("D")?, d.need("A")?);
    let (l, b) = (d.need("L")?, d.need("b")?);
    let ipc = Ipc::new(LeadFamily::CornerConcave, o.ipc);
    let across = ipc.pair(&bx, &l, &b);
    let down = ipc.pair(&by, &b, &l);
    let mut body = ceramic_body(d, pick, o, bx.pick(pick), by.pick(pick));
    let lid = has_lid(prefix);
    if lid {
        lidded(&mut body, o, &Cut::default());
    }
    let (lp, bp) = (l.pick(pick), b.pick(pick));
    let size = [across.length(), down.length()];
    let center = [across.pitch() / 2.0, down.pitch() / 2.0];
    let slots = [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0]]
        .into_iter()
        .enumerate()
        .map(|(i, [x, y])| {
            let id = (i + 1).to_string();
            let (ex, ey) = (body.x / 2.0 + 0.005, body.y / 2.0 + 0.005);
            let box_of = |deep: [f64; 2], z: f64| {
                let inner = [x * (ex - deep[0]), y * (ey - deep[1]), 0.0];
                block(inner, [x * ex, y * ey, z])
            };
            let up = if lid { 0.6 } else { 0.8 } * body.z1;
            let shapes = vec![box_of([lp, bp], 0.03), box_of([0.4 * lp.min(bp); 2], up)];
            Slot::new(
                free_land(id, [x * center[0], y * center[1]], size, land_shape(o), o),
                Lead::Formed {
                    side: None,
                    seat: Seat {
                        center: [x * (ex - lp / 2.0), y * (ey - bp / 2.0)],
                        size: [lp, bp],
                        round: false,
                    },
                    shapes,
                },
            )
        })
        .collect();
    let stem = format!(
        "{prefix}{}X{}X{}{{s}}",
        hundredths(bx.nominal()),
        hundredths(by.nominal()),
        hundredths(a.maximum())
    );
    Ok(Raw::new(slots, body, across.courtyard, stem))
}

/// How far a J-lead's outside is from where it touches the board, at both ends of the lead span
/// together, when the drawing does not give the contact span.
const J_CURL: [f64; 2] = [2.4, 1.65];

/// The standoff of a body with J-leads that its table lacks, mm.
const J_STANDOFF: f64 = 0.6;
/// The share of the overall height above which `A1` is the height of the leads.
const HIGH_EXIT: f64 = 0.45;

/// The span between the lines on which J-leads touch the board.
fn contact_span(d: &Dims, symbol: &str, outer: Dim) -> Dim {
    d.get(symbol).unwrap_or_else(|| {
        let least = 0.5 * outer.minimum();
        Dim::range(
            (outer.minimum() - J_CURL[0]).max(least),
            (outer.maximum() - J_CURL[1]).max(least),
        )
    })
}

/// The molded body of a package with J-leads, `x` by `y`, and the height of the middle of its leads,
/// `thick`, where they leave it at its parting line. Standards for these packages measure `A1` to
/// the top of the leads there: it is that when it is over [`HIGH_EXIT`] of `A`. The standoff is then
/// `A3`, or what `A2` leaves of `A1`.
fn j_body(d: &Dims, pick: Pick, o: &Options, [x, y]: [f64; 2], thick: f64) -> (Body, f64) {
    let (a, a1, a2) = (d.get("A"), d.get("A1"), d.get("A2"));
    let height = a1
        .zip(a)
        .filter(|(a1, a)| a1.nominal() > HIGH_EXIT * a.nominal());
    let (mut body, exit) = if let Some((a1, a)) = height {
        let up = a1.pick(pick);
        let under = a2.filter(|a2| a2.nominal() < a1.nominal());
        let z0 = match (d.get("A3"), under) {
            (Some(a3), _) => a3.pick(pick),
            (None, Some(a2)) => up - a2.pick(pick),
            (None, None) => J_STANDOFF,
        };
        let mut body = molded_body(d, pick, o, x, y, z0);
        body.z1 = a.pick(pick);
        (body, up - thick / 2.0)
    } else {
        let z0 = a1.unwrap_or(Dim::basic(J_STANDOFF)).pick(pick);
        let body = molded_body(d, pick, o, x, y, z0);
        let share = o.body.lead_exit.unwrap_or(0.5);
        let exit = body.z0 + share * (body.z1 - body.z0);
        (body, exit)
    };
    let exit = (o.body.parting.unwrap_or(exit))
        .min(body.z1)
        .max(body.z0)
        .max(thick);
    let slant = || super::slant([x, y], [body.z0, exit, body.z1]);
    body.kind = BodyKind::Molded {
        parting: exit.min(body.z1),
        draft: o.body.draft.unwrap_or_else(slant),
    };
    (body, exit)
}

/// The width of J-leads at the body, from the row `symbol`.
fn shoulder(
    d: &Dims,
    symbol: &str,
    pick: Pick,
    [b, pitch]: [f64; 2],
) -> Result<Option<f64>, Error> {
    let Some(wide) = d.get(symbol) else {
        return Ok(None);
    };
    if wide.nominal() < b - 1e-9 || wide.maximum() >= pitch {
        return Err(Error::Invalid(format!(
            "the leads are {:.2} mm wide at the body ({symbol}): from b ({b:.2} mm) to less than the \
             pitch ({pitch:.2} mm)",
            wide.nominal()
        )));
    }
    Ok(Some(wide.pick(pick)))
}

pub(super) fn small_outline(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    let sides = two_rows(pins)?;
    let kind = prefix;
    if kind.starts_with("CFP") {
        let mut raw = super::gull_wing(d, pick, o, &sides)?;
        let from = raw.ipc_stem.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        raw.ipc_stem = format!("{prefix}{}", &raw.ipc_stem[from..]);
        return Ok(raw);
    }
    let pitch = d.need("e")?.nominal();
    let (b, e) = (d.need("b")?, d.need("E")?);
    let (bx, by) = (d.need("E1")?, d.need("D")?);
    let c = d.or("c", Dim::range(0.10, 0.25));
    let j = kind.ends_with('J');
    let flat = kind.ends_with("FL");
    let standoff = if kind.starts_with("DIPB") { 0.6 } else { 0.05 };
    let (size, thick) = ([bx.pick(pick), by.pick(pick)], c.pick(pick));
    let (mut body, height_of_j) = if j {
        j_body(d, pick, o, size, thick)
    } else {
        let low = d.or("A1", Dim::basic(standoff)).pick(pick);
        let z0 = if flat { low.max(super::SHOWN) } else { low };
        let body = molded_body(d, pick, o, size[0], size[1], z0);
        let exit = f64::midpoint(body.z0, body.z1);
        (body, exit)
    };
    let wide = if j {
        shoulder(d, "b2", pick, [b.nominal(), pitch])?
    } else {
        None
    };
    if kind.starts_with("LED") {
        let heights = [body.z0.max(super::SHOWN), body.z1];
        body = lamps::housing(d, pick, o, [body.x, body.y], heights, pins);
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let inner = contact_span(d, "E2", e);
    let (ipc, pair) = if j {
        let ipc = Ipc::new(LeadFamily::JLead, o.ipc);
        let pair = if o.drawn.is_some() {
            o.lands(&ipc, &e, &inner, &b, false)
        } else {
            ipc.pair_within(&e, &inner, &b)
        };
        (ipc, pair)
    } else if kind.starts_with("DIPB") {
        let ipc = Ipc::new(LeadFamily::Butt, o.ipc);
        (ipc, o.lands(&ipc, &e, &c, &b, false))
    } else {
        let family = if flat {
            LeadFamily::Flat
        } else {
            let height = d.get("A").map_or(0.0, |a| a.nominal());
            LeadFamily::InwardL { height }
        };
        let ipc = Ipc::new(family, o.ipc);
        (ipc, o.lands(&ipc, &e, &d.need("L")?, &b, false))
    };
    let edge = body.x / 2.0;
    let (t, mut tip) = (c.pick(pick), e.pick(pick) / 2.0);
    // Leads that end at the sides of the body stand out of them.
    if (tip - edge).abs() < super::SHOWN {
        tip = edge + super::SHOWN;
    }
    if flat {
        super::split_at_leads(&mut body, t, o);
    }
    let exit = height_of_j.max(t);
    let foot = d.get("L").map_or(0.5, |v| v.pick(pick));
    // The leads of the first side can be longer than the others.
    let first = d.get("L1").filter(|_| !j && !kind.starts_with("DIPB"));
    let first = first.map(|l| (o.lands(&ipc, &e, &l, &b, false), l.pick(pick)));
    // The middle flat lead on the right can be a plate that goes through to the one it faces.
    let middle = pins / 2 + pins / 4;
    let through = (d.get("E2").zip(d.get("D2")))
        .filter(|_| flat && pins % 4 == 2 && !kind.starts_with("LED"));
    let mut slots = Vec::new();
    let mut notes = Vec::new();
    for (i, (side, along)) in dual(pins, pitch).into_iter().enumerate() {
        let id = (i + 1).to_string();
        if let Some((reach, wide)) = through.filter(|_| i == middle) {
            let mut own = o.lands(&ipc, &e, &reach, &wide, false);
            if o.drawn.is_none() {
                let clearance = o.settings.wide_gap();
                let least = 2.0 * clearance - pair.g;
                if own.g < least - NOISE {
                    own.g = least;
                    notes.push(shorter(format!(
                        "the land of the plate is shortened to end {clearance} mm from that of the lead \
                         across from it"
                    )));
                }
            }
            // A hair from the lead that it faces, so that each is a contact of its own.
            let facing = first.map_or(foot, |f| f.1);
            let far = 0.02 - body.flat_end(edge, tip, facing);
            let inner = tip - reach.pick(pick);
            if inner <= far {
                return Err(Error::Invalid(
                    "the plate (E2) reaches over the lead that it faces".into(),
                ));
            }
            let place = Place {
                side,
                along,
                width: wide.pick(pick),
            };
            let [half, neck] = [&wide, &b].map(|v| v.pick(pick) / 2.0);
            let shape = super::forms::stepped(place, [far, inner, tip], [neck, half], t);
            slots.push(Slot::new(
                place.land(id, own, o),
                place.lead(inner, tip, vec![shape]),
            ));
            continue;
        }
        let (pair, foot) = match (&first, side) {
            (Some((pair, foot)), Side::Left) => (*pair, *foot),
            _ => (pair, foot),
        };
        let place = Place {
            side,
            along,
            width: b.pick(pick),
        };
        let lead = if j {
            place.j_lead(edge, [tip, inner.pick(pick) / 2.0], exit, t, wide)
        } else if kind.starts_with("DIPB") {
            let line = tip - t / 2.0;
            let path = super::forms::bent(&[[edge - 0.2, exit], [line, exit], [line, 0.0]], t);
            place.lead(tip - t, tip, vec![place.strip(&path, t)])
        } else if flat {
            Lead::Flat {
                side,
                along,
                width: b.pick(pick),
                tip,
                foot,
                thickness: t,
                edge,
                body_bottom: body.z0,
            }
        } else {
            place.inward(edge, tip, foot, exit, t)
        };
        slots.push(Slot::new(place.land(id, pair, o), lead));
    }
    let (p, h) = (hundredths(pitch), hundredths(height));
    let stem = if kind.starts_with("OSC") {
        let body = [bx, by].map(|v| hundredths(v.nominal())).join("X");
        format!("{prefix}{p}P{body}X{h}-{{n}}{{s}}")
    } else {
        format!("{prefix}{p}P{}X{h}-{{n}}{{s}}", hundredths(e.nominal()))
    };
    Ok(Raw {
        reads_down: by.nominal() > bx.nominal(),
        pitch: Some(pitch),
        notes,
        ..Raw::new(slots, body, ipc.goals.courtyard, stem)
    })
}

/// Makes a molded body that of a ceramic package whose leads are sealed in glass between two slabs,
/// with a lid on the upper one.
///
/// The leads leave it at the height that is returned: where the body parts, or as near to that as both
/// slabs stay whole.
fn sealed(body: &mut Body, o: &Options) -> Option<f64> {
    let BodyKind::Molded { parting, .. } = body.kind else {
        return None;
    };
    let (hx, hy) = (body.x / 2.0, body.y / 2.0);
    let high = body.z1 - body.z0;
    let glass = (0.05 * high).min(0.15);
    let top = body.z1 - 0.12 * high;
    let ceramic = o.body.color.is_none().then_some(colors::DARK_CERAMIC);
    let slab = |inset: f64, z0: f64, z1: f64| {
        block([inset - hx, inset - hy, z0], [hx - inset, hy - inset, z1])
    };
    let lid = 0.22 * body.x.min(body.y);
    let own = std::mem::take(&mut body.parts);
    // The thinner slab is at least as thick as the glass.
    let parting = parting.min(top - 2.0 * glass).max(body.z0 + 2.0 * glass);
    let (low, up) = (parting - glass, parting + glass);
    body.parts = vec![
        part("base", ceramic, Material::Body, slab(0.0, body.z0, low)),
        part(
            "glaze",
            Some(colors::GLAZE),
            Material::Body,
            slab(0.05, low, up),
        ),
        part("body", ceramic, Material::Body, slab(0.0, up, top)),
        part(
            "lid",
            Some(colors::CAN),
            Material::Metal,
            slab(lid, top, body.z1),
        ),
    ];
    body.parts.extend(own);
    body.kind = PARTS;
    let dot = (0.1 * body.x.min(body.y)).min(1.0);
    body.mark = Some([dot + lid - hx, hy - lid - dot]);
    let flat = [body.x, body.y].map(|v| v - 2.0 * lid);
    body.panels = Some(vec![Panel::flat(Face::Top, [0.0, 0.0, body.z1], flat)]);
    Some(parting)
}

/// The leads of a four-sided carrier in order: around from the top left, or from the middle of
/// the top side.
fn around(pins_x: usize, pins_y: usize, pitch: f64, from_top: bool) -> Vec<(Side, f64)> {
    let row = |(side, n)| along_positions(n, pitch).map(move |along| (side, along));
    let mut all: Vec<(Side, f64)> = (four_sides(pins_x, pins_y).into_iter())
        .flat_map(row)
        .collect();
    if from_top {
        // The top row runs from right to left. Its middle, or what is left of it, comes first.
        all.rotate_right(pins_y.div_ceil(2));
    }
    all
}

/// What stays free between the curls of the J-leads on both sides of a corner, mm.
const CORNER_GAP: f64 = 0.05;

pub(super) fn chip_carrier(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    [pins_x, pins_y]: [usize; 2],
) -> Result<Raw, Error> {
    if pins_x == 0 || pins_y == 0 {
        return Err(Error::Invalid("a carrier has leads on every side".into()));
    }
    let leadless = prefix.starts_with("LCC");
    if !leadless && !prefix.starts_with("PLCC") {
        let mut raw = super::gull_wing(d, pick, o, &four_sides(pins_x, pins_y))?;
        raw.ipc_stem = raw.ipc_stem.replacen("QFP", prefix, 1);
        if prefix.starts_with('C') {
            let asked = match raw.body.kind {
                BodyKind::Molded { parting, .. } => parting,
                _ => 0.0,
            };
            if let Some(seam) = sealed(&mut raw.body, o).filter(|s| (s - asked).abs() > NOISE) {
                for lead in raw.slots.iter_mut().map(|s| &mut s.lead) {
                    if let Lead::GullWing {
                        exit_z, thickness, ..
                    } = lead
                    {
                        *exit_z = seam.max(*thickness / 2.0 + 0.01);
                    }
                }
                raw.notes.push(Diagnostic::warning(
                    codes::LEAD_EXIT,
                    format!(
                        "the leads leave the body at {seam:.2} mm, not at {asked:.2} mm: both slabs of \
                         ceramic need some height"
                    ),
                ));
            }
        }
        return Ok(raw);
    }
    let from_top = prefix != "LCCS";
    let pitch = d.need("e")?.nominal();
    let (b, ex, ey) = (d.need("b")?, d.need("E")?, d.need("D")?);
    let height = d.get("A").map_or(1.0, |a| a.nominal());
    let long = d.get("L1");
    let (ipc, spans, length) = if leadless {
        let ipc = Ipc::new(LeadFamily::Castellated { height }, o.ipc);
        (ipc, [ex, ey], Some(d.need("L")?))
    } else {
        let ipc = Ipc::new(LeadFamily::JLead, o.ipc);
        let spans = [contact_span(d, "E2", ex), contact_span(d, "D2", ey)];
        (ipc, spans, None)
    };
    if leadless {
        not_zero(d, "L1")?;
    }
    let pair = |outer: &Dim, inner: &Dim, length: Option<Dim>, vertical: bool| match length {
        Some(l) => o.lands(&ipc, outer, &l, &b, vertical),
        None if o.drawn.is_some() => o.lands(&ipc, outer, inner, &b, vertical),
        None => ipc.pair_within(outer, inner, &b),
    };
    let mut notes = Vec::new();
    let mut inner = [0.0; 2];
    if leadless && o.drawn.is_none() {
        let mut both = [0, 1].map(|k| pair(&[ex, ey][k], &spans[k], length, k == 1));
        let reach = [pins_y, pins_x].map(|n| (n as f64 - 1.0) / 2.0 * pitch);
        let [x, y] = &mut both;
        let least = o.settings.least_gap();
        if clear_corners(reach, least, x, y) {
            inner = both.map(|p| p.g);
            notes.push(shorter(format!(
                "the lands next to the corners are shortened under the package, to keep {least} mm \
                 between them"
            )));
        }
    }
    let c = d.or("c", Dim::range(0.18, 0.28)).pick(pick);
    let (mut body, exit) = if leadless {
        let body = ceramic_body(d, pick, o, ex.pick(pick), ey.pick(pick));
        (body, 0.0)
    } else {
        let size = [d.need("E1")?.pick(pick), d.need("D1")?.pick(pick)];
        j_body(d, pick, o, size, c)
    };
    let wide = if leadless {
        None
    } else {
        shoulder(d, "b1", pick, [b.nominal(), pitch])?
    };
    // Half holes that leave metal beside them and ceramic between them.
    let most = (0.45 * b.pick(pick)).min(0.4 * pitch);
    let hole = d
        .or("R", Dim::range(0.178, 0.279))
        .pick(pick)
        .min(most)
        .max(2.0 * castellated::METAL);
    let mut holes = Vec::new();
    let mut slots = Vec::new();
    for (i, (side, along)) in around(pins_x, pins_y, pitch, from_top)
        .into_iter()
        .enumerate()
    {
        let id = (i + 1).to_string();
        let vertical = matches!(side, Side::Top | Side::Bottom);
        let k = usize::from(vertical);
        let place = Place {
            side,
            along,
            width: b.pick(pick),
        };
        let own = if i == 0 && length.is_some() {
            long.or(length)
        } else {
            length
        };
        let mut pair = pair(&[ex, ey][k], &spans[k], own, vertical);
        // Only the last lead of a side is near another one's.
        let last = along.abs() > ([pins_x, pins_y][k] as f64 - 1.0) / 2.0 * pitch - 1e-6;
        if last {
            pair.g = pair.g.max(inner[k]);
        }
        let edge = [body.x, body.y][k] / 2.0;
        let lead = if let Some(l) = own {
            holes.push(Bite::hole(place, hole));
            castellated::terminal(
                place,
                [edge, l.pick(pick)],
                Bite::hole(place, hole),
                0.6 * body.z1,
                false,
            )
        } else {
            let [outer, contact] = [[ex, ey][k], spans[k]].map(|v| v.pick(pick) / 2.0);
            // The curl ends before the last lead of the side around the corner.
            let last = ([pins_y, pins_x][k] as f64 - 1.0) / 2.0 * pitch;
            let end = last + place.width / 2.0 + CORNER_GAP;
            let contact = contact.max((outer + end + c / 2.0) / 2.0).min(outer);
            place.j_lead(edge, [outer, contact], exit, c, wide)
        };
        slots.push(Slot::new(place.land(id, pair, o), lead));
    }
    if leadless {
        lidded(&mut body, o, &Cut::default());
        let size = [body.x, body.y];
        let room = [(pins_y, size[0]), (pins_x, size[1])].map(|(n, side)| {
            let last = (n as f64 - 1.0) / 2.0 * pitch + hole;
            (side / 2.0 - last - 0.05).max(0.0)
        });
        let least = room[0].min(room[1]);
        let cut = |row: &str, usual: Dim| d.or(row, usual).pick(pick).min(least);
        // Three corners are cut alike, and that at pin 1 less.
        let (other, first) = (
            cut("h", Dim::basic(1.02)),
            cut("h1", Dim::range(0.25, 0.51)),
        );
        let own = castellated::outline(size, &holes, [other, other, other, first]);
        if let Some(Shape::Prism { ring, .. }) = body.parts.first_mut().map(|p| &mut p.shape) {
            *ring = own;
        }
    }
    if from_top {
        let first = slots.first().map_or(0.0, |s| s.land.center[0]);
        let corner = body.mark.filter(|_| leadless).map(|m| m[1]);
        let usual = body.y / 2.0 - 0.14 * body.y.min(8.0);
        body.mark = Some([first, corner.unwrap_or(usual)]);
        if !leadless && o.body.pin1_chamfer.is_none() {
            body.pin1_chamfer = 1.14_f64.min(0.15 * body.x.min(body.y));
        }
        if !leadless && body.kind != PARTS && prefix != "PLCCS" {
            body.beveled = true;
            // The dot is on the flat of the top.
            let below = body.pin1_chamfer + body.inset();
            body.mark = body
                .mark
                .map(|[x, y]| [x, y.min(body.y / 2.0 - below - 0.7)]);
        }
        if prefix == "PLCCS" {
            open_socket(&mut body);
        }
    }
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let stem = format!(
        "{prefix}{}P{}X{}X{}-{{n}}{{s}}",
        hundredths(pitch),
        hundredths(ex.nominal()),
        hundredths(ey.nominal()),
        hundredths(height)
    );
    Ok(Raw {
        pitch: Some(pitch),
        notes,
        ..Raw::new(slots, body, ipc.goals.courtyard, stem)
    })
}

/// Leaves the stub of each lead that is cut off a package with a tab, one of `absent`: as wide and
/// long as the rows say, or else as the part of the other leads next to the body.
pub(super) fn cut_leads(
    body: &mut Body,
    absent: &[&Slot],
    [wide, long]: [Option<Dim>; 2],
    pick: Pick,
) {
    for lead in absent.iter().map(|s| &s.lead) {
        // Where the lead leaves the body, and how it is there.
        let (along, tip, edge, inner, shoulder, [low, high], width) = match *lead {
            Lead::GullWing {
                along,
                width,
                tip,
                thickness,
                exit_z,
                edge,
                shoulder,
                ..
            } => {
                let t = thickness / 2.0;
                let wide = shoulder.map_or(width, |s| s[0]);
                (
                    along,
                    tip,
                    edge,
                    edge - 0.3,
                    shoulder,
                    [exit_z - t, exit_z + t],
                    wide,
                )
            }
            Lead::Flat {
                along,
                width,
                tip,
                foot,
                thickness,
                edge,
                ..
            } => {
                let inner = body.flat_end(edge, tip, foot);
                // It has no land, and does not stand on the board as the other leads do.
                let low = body.z0.max(thickness / 3.0);
                (along, tip, edge, inner, None, [low, thickness], width)
            }
            _ => continue,
        };
        let w = wide.map_or(width, |v| v.pick(pick)) / 2.0;
        let reach = long.map(|v| v.pick(pick)).or(shoulder.map(|s| s[1]));
        let usual = (0.35 * (tip - edge)).min(1.0);
        let out = edge + reach.map_or(usual, |v| v.min(tip - edge));
        // The left side counts its leads downwards.
        let shape = block([-out, -along - w, low], [-inner, -along + w, high]);
        (body.parts).push(part("stub", Some(colors::TIN), Material::Metal, shape));
    }
}

/// The metal of a tab: `metal` long from its end at `tip`, `half` of its width to each side, and
/// `outer` from `step` on, where it is about to leave the body. `wings` is the reach and the
/// length of the parts that stand out of the sides of the body at its inner end.
fn tab_lead(
    [tip, metal, step]: [f64; 3],
    [half, outer]: [f64; 2],
    wings: Option<[f64; 2]>,
    [z0, z1]: [f64; 2],
) -> Lead {
    let inner = tip - metal;
    // A pad that ends in front of the body has the outer width all along.
    let half = if inner < step { half } else { outer };
    let mut side = Vec::new();
    if let Some([reach, long]) = wings {
        let end = (inner + long).min(step).max(inner);
        let reach = reach.max(half);
        side.extend([[inner, -reach], [end, -reach], [end, -half]]);
    } else {
        side.push([inner, -half]);
    }
    side.extend([
        [step.max(inner), -half],
        [step.max(inner), -outer],
        [tip, -outer],
    ]);
    side.dedup();
    if wings.is_none() && (half - outer).abs() < 1e-9 {
        return Lead::Box {
            min: [inner, -half, z0],
            max: [tip, half, z1],
        };
    }
    let mut ring = side.clone();
    ring.extend(side.iter().rev().map(|p| [p[0], -p[1]]));
    Lead::Prism { ring, z0, z1 }
}

pub(super) fn tab(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
) -> Result<Raw, Error> {
    if pins == 0 {
        return Err(Error::Invalid("a tabbed package has leads too".into()));
    }
    let (e, bx, by) = (d.need("E")?, d.need("E1")?, d.need("D")?);
    let (l, b) = (d.need("L")?, d.need("b")?);
    let pitch = if pins > 1 {
        d.need("e")?.nominal()
    } else {
        0.0
    };
    let (tx, ty) = (d.need("E2")?, d.need("D2")?);
    let out = d.or("L3", Dim::basic(0.0));
    if bx.nominal() + out.nominal() > e.nominal() + NOISE {
        let message = format!(
            "{} is {:.3} mm, less than the body with its tab, {:.3} mm long ({})",
            d.key("E"),
            e.nominal(),
            bx.nominal() + out.nominal(),
            d.key("E1")
        );
        return too_large(d, "E", message);
    }
    let c = d.or("c", Dim::range(0.4, 0.6));
    let gull = Ipc::new(LeadFamily::GullWing, o.ipc);
    // The tab: its solderable metal all around by the lug's margin.
    let lug = Ipc::new(LeadFamily::Lug, o.ipc);
    let outer = d.or("b3", ty);
    let across = d.or("D4", ty);
    let widest = [outer, across]
        .into_iter()
        .fold(ty, |a, b| if b.maximum() > a.maximum() { b } else { a });
    let size = [lug.around(&tx), lug.around(&widest)];
    let far = e.maximum() / 2.0 + lug.goals.toe + lug.extra(tx.tolerance()) / 2.0;
    let mut pair = gull.pair(&e, &l, &b);
    // The leads keep clear of it.
    let near = far - size[0];
    let clearance = o.settings.exposed_clearance();
    let least = 2.0 * (clearance - near);
    let mut notes = Vec::new();
    if pair.g < least - NOISE {
        pair.g = least;
        notes.push(shorter(format!(
            "the lead lands are shortened to end {clearance} mm from that of the tab: check the heel \
             joints"
        )));
    }
    if pair.length() < 0.1 {
        return Err(Error::Invalid(
            "the metal of the tab (E2) reaches the feet of the leads".into(),
        ));
    }
    let (tip, metal) = (e.pick(pick) / 2.0, tx.pick(pick));
    let z0 = d.or("A1", Dim::basic(0.02)).pick(pick).max(0.02);
    let mut body = molded_body(d, pick, o, bx.pick(pick), by.pick(pick), z0);
    body.at = [tip - out.pick(pick) - body.x / 2.0, 0.0];
    let t = c.pick(pick);
    let edge = body.x / 2.0 - body.at[0];
    // A body that stands on the board has its leads in one plane with the tab.
    let flat = d.get("A1").is_some_and(|v| v.maximum() <= 0.0);
    if flat {
        super::split_at_leads(&mut body, t, o);
    }
    let BodyKind::Molded { parting, .. } = body.kind else {
        return Err(Error::Invalid("a tabbed package is molded".into()));
    };
    let shoulder = (d.get("b2").zip(d.get("L2"))).map(|(w, l)| [w.pick(pick), l.pick(pick)]);
    let wide = shoulder.map_or(0.0, |[w, _]| w).max(b.pick(pick));
    let row = f64::midpoint((pins - 1) as f64 * pitch, wide);
    body.reach_to([[body.at[0], -row], [body.at[0], row]]);
    let mut slots = Vec::new();
    for along in along_positions(pins, pitch) {
        let id = (slots.len() + 1).to_string();
        let place = Place {
            side: Side::Left,
            along,
            width: b.pick(pick),
        };
        let lead = if flat {
            Lead::Flat {
                side: Side::Left,
                along,
                width: b.pick(pick),
                tip,
                foot: l.pick(pick),
                thickness: t,
                edge,
                body_bottom: body.z0,
            }
        } else {
            Lead::GullWing {
                side: Side::Left,
                along,
                width: b.pick(pick),
                tip,
                foot: l.pick(pick),
                thickness: t,
                exit_z: parting.max(t / 2.0 + 0.01),
                edge,
                shoulder,
            }
        };
        slots.push(Slot::new(place.land(id, pair, o), lead));
    }
    let id = (pins + 1).to_string();
    let slug = d.or("c2", c).pick(pick);
    if d.get("c2").is_some() && slug >= body.z1 {
        return Err(Error::Invalid(format!(
            "the tab (c2) is {slug} mm thick, not less than the height of the body"
        )));
    }
    // The tab is level with the bottom of the body, and low enough for solder to reach it.
    let low = if flat {
        0.0
    } else {
        (z0 - super::SHOWN).clamp(0.0, super::HIGHEST_PAD)
    };
    let step = tip - out.pick(pick) - body.inset() - 0.02;
    let wings = (d.get("D4").zip(d.get("b4"))).map(|(w, l)| [w.pick(pick) / 2.0, l.pick(pick)]);
    slots.push(Slot::new(
        Land {
            side: Some(Side::Right),
            ..free_land(id, [far - size[0] / 2.0, 0.0], size, land_shape(o), o)
        },
        tab_lead(
            [tip, metal, step],
            [ty, outer].map(|v| v.pick(pick) / 2.0),
            wings,
            [low, super::up_to(&body, low + slug)],
        ),
    ));
    let height = d.get("A").map_or(body.z1, |a| a.maximum());
    let stem = format!(
        "{prefix}{}P{}X{}-{{n}}{{s}}",
        hundredths(pitch),
        hundredths(e.nominal()),
        hundredths(height)
    );
    Ok(Raw {
        reads_down: true,
        pitch: (pins > 1).then_some(pitch),
        notes,
        ..Raw::new(slots, body, gull.goals.courtyard, stem)
    })
}
