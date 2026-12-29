//! The molded reel and the tape wound on it, about the Z axis of its own frame.

use std::f64::consts::{FRAC_PI_2, TAU};

use ecad_model::geometry::{Coord, to_mm as mm};

use super::surface::{AROUND, Surface, Xy, polar};
use super::{Colors, Molding, REEL, Reel, TAPE};
use crate::component::NamedMesh;
use crate::plan::circle;
use crate::solid::P3;

/// How far the keyways reach, in radii of the bore, and half their width.
pub(super) const KEY: f64 = 1.33;
const KEY_HALF: f64 = 0.23;
/// Radius of the boss around the bore, in radii of the hub.
pub(super) const BOSS: f64 = 0.44;
/// Width of the ribs around the windows, in gaps between the hub and the edge of the flange.
const RIB: f64 = 0.022;
/// Facets of the bore from one keyway to the next, and of an arc of a window.
const BORE: usize = 28;
const ARC: usize = 24;
const CORNER: usize = 4;

/// From the reel's frame, with the axle along Z, to one with the axle along Y: a quarter turn
/// about X.
pub(super) fn upright([x, y, z]: P3) -> P3 {
    [x, -z, y]
}

/// The spindle opening: a circle with equally spaced keyways.
fn spindle(r: f64, keys: u32) -> Vec<Xy> {
    if keys == 0 {
        return circle([0.0; 2], r, AROUND);
    }
    let step = TAU / f64::from(keys);
    let half = KEY_HALF.asin();
    let mut ring = Vec::new();
    for i in 0..keys {
        let axis = FRAC_PI_2 + step * f64::from(i);
        let [x, y] = polar(r, axis);
        for side in [-KEY_HALF, KEY_HALF] {
            ring.push([KEY * x - side * y, KEY * y + side * x]);
        }
        ring.extend((0..=BORE).map(|j| {
            let a = half + (step - 2.0 * half) * j as f64 / BORE as f64;
            polar(r, axis + a)
        }));
    }
    ring
}

/// A window between two radii, `half` an angle to both sides of `center`, with rounded corners.
fn window(center: f64, inner: f64, outer: f64, half: f64) -> Vec<Xy> {
    let arc = |r: f64, inset: f64, half: f64| -> Vec<Xy> {
        // In a narrow window the corners leave some of the edge between them.
        let sweep = (inset.abs() / r).min(0.14).min(0.8 * half);
        let corner = |i: usize| {
            let (s, c) = (FRAC_PI_2 * i as f64 / CORNER as f64).sin_cos();
            (r + inset * (1.0 - s), half - sweep * (1.0 - c))
        };
        let low = (0..=CORNER).map(|i| {
            let (r, a) = corner(i);
            polar(r, center - a)
        });
        let middle = (1..ARC).map(|i| {
            let along = i as f64 / (ARC / 2) as f64 - 1.0;
            polar(r, center + (half - sweep) * along)
        });
        let high = (0..=CORNER).rev().map(|i| {
            let (r, a) = corner(i);
            polar(r, center + a)
        });
        low.chain(middle).chain(high).collect()
    };
    let fillet = 0.15 * (outer - inner);
    let mut ring = arc(outer, -fillet, half);
    ring.extend(arc(inner, fillet, half - 0.07).into_iter().rev());
    ring
}

/// The window of a flange with these radii, `half` an angle to both sides of `center`.
fn opening(center: f64, hub: f64, outer: f64, half: f64) -> Vec<Xy> {
    let gap = outer - hub;
    window(center, hub + 0.13 * gap, outer - 0.16 * gap, half)
}

/// Whether the spokes between the windows are wide enough for the ribs on both sides of them.
pub(super) fn spokes(reel: &Reel, m: &Molding) -> bool {
    if m.windows < 2 {
        return true;
    }
    let (outer, hub) = (mm(reel.flange) / 2.0, mm(reel.hub) / 2.0);
    // A window centred on X, and the middle of the spoke beside it.
    let (s, c) = (TAU / f64::from(2 * m.windows)).sin_cos();
    (opening(0.0, hub, outer, m.window.to_radians() / 2.0).iter())
        .all(|[x, y]| s * x - c * y > RIB * (outer - hub))
}

/// A rib around a window: a flat top `height` above the flange face at `z`, then a chamfer.
/// Gives its foot, where the face goes on.
fn rib(s: &mut Surface, opening: &[Xy], width: f64, z: f64, height: f64) -> Vec<Xy> {
    let n = opening.len();
    let normal = |i: usize| {
        let (a, b) = (opening[i % n], opening[(i + 1) % n]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[1] - a[1]) / length, (a[0] - b[0]) / length]
    };
    // The points of the profile over a corner, moved along the bisector of its sides.
    let profile = |i: usize| -> [P3; 3] {
        let i = i % n;
        let ([x, y], [a, b], [c, d]) = (opening[i], normal(i + n - 1), normal(i));
        let k = width / (1.0 + a * c + b * d);
        let (dx, dy) = ((a + c) * k, (b + d) * k);
        [
            [x, y, z + height],
            [x + 0.6 * dx, y + 0.6 * dy, z + height],
            [x + dx, y + dy, z],
        ]
    };
    for i in 0..n {
        let (p, q) = (profile(i), profile(i + 1));
        for j in 0..2 {
            s.triangle([p[j], p[j + 1], q[j + 1]]);
            s.triangle([p[j], q[j + 1], q[j]]);
        }
    }
    (0..n).map(profile).map(|p| [p[2][0], p[2][1]]).collect()
}

/// The molded reel: bore, hub and two equal flanges.
pub(super) fn reel(
    reel: &Reel,
    m: &Molding,
    width: Coord,
    axle: P3,
    colors: Colors,
) -> Vec<NamedMesh> {
    let (outer, hub) = (mm(reel.flange) / 2.0, mm(reel.hub) / 2.0);
    let inside = mm(width) / 2.0 + mm(m.clearance);
    let face = inside + mm(m.thickness);
    let lip = face + mm(m.rim);
    let gap = outer - hub;
    let ring = |r| circle([0.0; 2], r, AROUND);

    let mut drum = Surface::default();
    let bore = spindle(mm(m.bore) / 2.0, m.keys);
    drum.wall(&bore, -lip, lip, false, false);
    drum.wall(&ring(hub), -inside, inside, true, true);

    // One flange towards +Z, mirrored for the other: from the bore over the boss and the rim
    // of the hub to the panel with its windows and the outer rim.
    let mut flange = Surface::default();
    let mut rims = Surface::default();
    let mut ribs = Surface::default();
    flange.flat(&[ring(BOSS * hub), bore], lip, true);
    let root = hub + 0.04 * gap;
    flange.turned((BOSS * hub, lip), (0.50 * hub, face));
    flange.turned((0.50 * hub, face), (0.90 * hub, face));
    rims.turned((0.90 * hub, face), (0.94 * hub, lip));
    rims.turned((0.94 * hub, lip), (hub, lip));
    rims.turned((hub, lip), (root, face));
    let edge = outer - 0.06 * gap;
    let mut panel = vec![ring(edge), ring(root)];
    let mut underside = vec![ring(outer), ring(hub)];
    for i in 0..m.windows {
        let angle = FRAC_PI_2 + TAU * (f64::from(i) + 0.5) / f64::from(m.windows);
        let half = m.window.to_radians() / 2.0;
        let opening = opening(angle, hub, outer, half);
        let height = mm(m.rib);
        flange.wall(&opening, inside, face + height, false, false);
        panel.push(rib(&mut ribs, &opening, RIB * gap, face, height));
        underside.push(opening);
    }
    flange.flat(&panel, face, true);
    flange.flat(&underside, inside, false);
    let crest = [outer - 0.045 * gap, outer - 0.02 * gap];
    rims.turned((edge, face), (crest[0], lip));
    rims.turned((crest[0], lip), (crest[1], lip));
    rims.turned((crest[1], lip), (outer, face));
    rims.turned((outer, face), (outer, inside));

    let parts = [("flange", flange), ("rim", rims), ("ribs", ribs)];
    let finish = colors.finish(REEL);
    let mut out = vec![drum.finish("reel-drum", finish, upright, axle)];
    out.extend(sides("reel", &parts, finish, axle));
    // Without windows there are no ribs.
    out.retain(|m| !m.mesh.indices.is_empty());
    out
}

/// Both sides of parts drawn towards +Z.
fn sides(
    prefix: &str,
    parts: &[(&str, Surface)],
    finish: super::Finish,
    axle: P3,
) -> Vec<NamedMesh> {
    (parts.iter())
        .flat_map(|(name, s)| {
            let back = s.clone().mirrored();
            [
                s.finish(&format!("{prefix}-{name}"), finish, upright, axle),
                back.finish(&format!("{prefix}-{name}-back"), finish, upright, axle),
            ]
        })
        .collect()
}

/// The wound tape as one ring up to radius `fill`, with a few grooves in its visible edges. Its
/// inner surface is against the drum and is left out.
pub(super) fn winding(
    hub: Coord,
    width: Coord,
    fill: f64,
    axle: P3,
    colors: Colors,
) -> Vec<NamedMesh> {
    const GROOVES: usize = 4;
    let (hub, half) = (mm(hub) / 2.0, mm(width) / 2.0);
    let mut roll = Surface::default();
    let outline = circle([0.0; 2], fill, AROUND);
    roll.wall(&outline, -half, half, true, true);
    let mut edges = Surface::default();
    let mut grooves = Surface::default();
    let depth = 0.12_f64.min(half * 0.1);
    let mut from = hub;
    for i in 1..=GROOVES {
        let to = if i == GROOVES {
            fill
        } else {
            hub + (fill - hub) * i as f64 / GROOVES as f64
        };
        let brink = to - 0.035 * (fill - hub);
        let low = (brink.midpoint(to), half - depth);
        edges.turned((from, half), (brink, half));
        grooves.turned((brink, half), low);
        grooves.turned(low, (to, half));
        from = to;
    }
    let finish = colors.finish(TAPE);
    let mut out = vec![roll.finish("winding-roll", finish, upright, axle)];
    out.extend(sides(
        "winding",
        &[("edge", edges), ("grooves", grooves)],
        finish,
        axle,
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often a closed outline crosses itself.
    fn crossings(ring: &[Xy]) -> usize {
        let n = ring.len();
        let side =
            |a: Xy, b: Xy, p: Xy| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let edge = |i: usize| (ring[i], ring[(i + 1) % n]);
        let cross = |i: usize, j: usize| {
            let ((a, b), (c, d)) = (edge(i), edge(j));
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        };
        (0..n)
            .flat_map(|i| (i + 2..n).map(move |j| (i, j)))
            .filter(|&(i, j)| cross(i, j))
            .count()
    }

    /// FP-CAR-4.2: from the narrowest window allowed to the widest.
    #[test]
    fn windows_do_not_cross_themselves() {
        for (flange, hub) in [(90.0, 30.0), (165.0, 30.0), (165.0, 50.0), (165.0, 10.0)] {
            for degrees in 20..=170 {
                let half = f64::from(degrees).to_radians() / 2.0;
                let ring = opening(FRAC_PI_2, hub, flange, half);
                assert_eq!(crossings(&ring), 0, "{flange}/{hub} mm, {degrees} degrees");
            }
        }
    }
}
