//! The metal of the pins that solder can wet.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{Element, Kind};
use crate::area::Area;
use crate::boolean::{meet, uncovered};
use crate::model::shape_solid;
use crate::package::{BodyKind, Lead, Package, PlateAxis, Section, Shape, Side};
use crate::solid::{Material, Mesh, P3, Rgba, Solid, Tip, add, cross, dot, normalize, scale, sub};

/// Areas under this, mm², are what rounding leaves.
const LEAST: f64 = 1e-7;
/// How near a cut face is to the end that it is of, mm.
const AT_END: f64 = 0.01;
/// The thinnest sheet of a lead frame, mm.
const THINNEST: f64 = 0.05;
/// A contact that reaches further below the board's surface goes through it, mm.
const THROUGH: f64 = 0.1;
/// Cosine of the most that a cut face leans from its end.
const SQUARE: f64 = 0.99;

/// The way a surface faces: down to the board, or along the lead as it leaves the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    /// To the board.
    Down,
    /// Away from the body: the toe of a gull wing, the flank of a no-lead terminal.
    Out,
    /// To the middle of the body: the heel of a gull wing.
    In,
    /// To the leads beside it, or any way in plan for a contact that leaves no side of the body, such
    /// as a ball or a pin.
    Side,
    /// Away from the board.
    Up,
}

/// What a surface is covered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    /// The finish of the leads, which solder wets.
    Plated,
    /// Bare metal where the lead was cut from its frame after plating. It oxidizes, and solder may not
    /// wet it.
    Cut,
}

/// Whether the solder of the board gets to a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// A joint can cover it: the foot, the toe, the heel and what rises from them.
    Joint,
    /// It is too far up the lead: the shoulder of a gull wing, next to the body, or a pin over the board
    /// that it goes through.
    Beyond,
}

/// What a surface is to a joint, in one word: for a legend, and to draw each in a color of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceClass {
    /// Plated, in reach of a joint, and [`Facing::Down`].
    Down,
    /// The same that faces [`Facing::Out`].
    Out,
    /// The same that faces [`Facing::In`].
    In,
    /// The same that faces [`Facing::Side`].
    Side,
    /// The same that faces [`Facing::Up`].
    Up,
    /// In reach of a joint, but bare: [`Finish::Cut`].
    Cut,
    /// [`Reach::Beyond`], whatever is on it.
    Beyond,
}

impl SurfaceClass {
    /// All of them, in the order of a legend.
    pub const ALL: [Self; 7] = [
        Self::Down,
        Self::Out,
        Self::In,
        Self::Side,
        Self::Up,
        Self::Cut,
        Self::Beyond,
    ];

    /// What a legend calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Down => "Down, to the board",
            Self::Out => "Out, the toe",
            Self::In => "In, the heel",
            Self::Side => "Side",
            Self::Up => "Up",
            Self::Cut => "Bare cut metal",
            Self::Beyond => "Out of reach of solder",
        }
    }

    /// An sRGB color that tells it from the others.
    pub fn color(self) -> Rgba {
        let [r, g, b] = match self {
            Self::Down => [37, 99, 235],
            Self::Out => [22, 163, 74],
            Self::In => [245, 158, 11],
            Self::Side => [139, 92, 246],
            Self::Up => [6, 182, 212],
            Self::Cut => [239, 68, 68],
            Self::Beyond => [238, 238, 232],
        };
        [r, g, b, 255].map(|v: u8| f32::from(v) / 255.0)
    }
}

/// How the terminals at the sides of a no-lead package are finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flanks {
    /// Sawn or punched after plating.
    #[default]
    Cut,
    /// Plated, as those sold as wettable flanks.
    Wettable,
}

/// The surface of one element that faces one way, has one finish and is in reach of a joint or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// The number of the pin.
    pub pin: String,
    /// The [`id`](Element::id) of the element.
    pub element: String,
    /// Where it faces.
    pub facing: Facing,
    /// What is on it.
    pub finish: Finish,
    /// Whether solder gets there.
    pub reach: Reach,
    /// It, in millimetres, counter-clockwise seen from outside.
    pub triangles: Vec<[P3; 3]>,
}

/// Twice the area of a triangle, along its normal.
fn doubled([a, b, c]: [P3; 3]) -> P3 {
    cross(sub(b, a), sub(c, a))
}

fn area(triangle: [P3; 3]) -> f64 {
    let n = doubled(triangle);
    dot(n, n).sqrt() / 2.0
}

impl Surface {
    /// What it is to a joint.
    pub fn class(&self) -> SurfaceClass {
        match (self.reach, self.finish, self.facing) {
            (Reach::Beyond, _, _) => SurfaceClass::Beyond,
            (Reach::Joint, Finish::Cut, _) => SurfaceClass::Cut,
            (Reach::Joint, Finish::Plated, Facing::Down) => SurfaceClass::Down,
            (Reach::Joint, Finish::Plated, Facing::Out) => SurfaceClass::Out,
            (Reach::Joint, Finish::Plated, Facing::In) => SurfaceClass::In,
            (Reach::Joint, Finish::Plated, Facing::Side) => SurfaceClass::Side,
            (Reach::Joint, Finish::Plated, Facing::Up) => SurfaceClass::Up,
        }
    }

    /// Its area, mm².
    pub fn area(&self) -> f64 {
        self.triangles.iter().map(|t| area(*t)).sum()
    }

    /// The area of what is no higher than `z` over the board, mm²: what a joint of that height wets.
    pub fn area_up_to(&self, z: f64) -> f64 {
        self.triangles.iter().map(|t| area_under(*t, z)).sum()
    }

    /// The volume of a coat of plating, mm³, on what is no higher than `z` over the board: what melts
    /// into a joint of that height. There is none on a [`Finish::Cut`] surface, and none from one that is
    /// [`Reach::Beyond`]. `thickness` is in mm.
    pub fn plating_up_to(&self, z: f64, thickness: f64) -> f64 {
        match (self.finish, self.reach) {
            (Finish::Plated, Reach::Joint) => thickness * self.area_up_to(z),
            (Finish::Cut, _) | (_, Reach::Beyond) => 0.0,
        }
    }

    /// Its lowest and its highest point over the board, mm.
    pub fn heights(&self) -> [f64; 2] {
        let all = self.triangles.iter().flatten().map(|p| p[2]);
        all.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], z| {
            [lo.min(z), hi.max(z)]
        })
    }
}

/// The area of the part of a triangle that is no higher than `z`.
fn area_under(triangle: [P3; 3], z: f64) -> f64 {
    split(triangle, z)[0].iter().map(|t| area(*t)).sum()
}

/// The parts of a triangle that are no higher than `z`, and those that are.
fn split(triangle: [P3; 3], z: f64) -> [Vec<[P3; 3]>; 2] {
    let [a, b, c] = triangle;
    let mut parts: [Vec<P3>; 2] = [Vec::with_capacity(4), Vec::with_capacity(4)];
    let [under, over] = &mut parts;
    for (p, q) in [(a, b), (b, c), (c, a)] {
        if p[2] <= z {
            under.push(p);
        } else {
            over.push(p);
        }
        if (p[2] <= z) != (q[2] <= z) {
            let share = (z - p[2]) / (q[2] - p[2]);
            let cut = add(p, scale(sub(q, p), share));
            under.push(cut);
            over.push(cut);
        }
    }
    parts.map(|corners| {
        let Some((first, others)) = corners.split_first() else {
            return Vec::new();
        };
        let fan = others.windows(2).filter_map(|w| match w {
            [p, q] => Some([*first, *p, *q]),
            _ => None,
        });
        fan.filter(|t| area(*t) > 0.0).collect()
    })
}

/// The surfaces of the pins that nothing of the package covers, by element, way, finish and reach. Metal in the
/// hollow of a case is not among them.
///
/// The `package` that the elements were generated from tells where each lead goes and where it was cut.
/// Elements of any other model can do without: then a pin has only [`Facing::Down`], [`Facing::Up`] and
/// [`Facing::Side`], and all of it is [`Finish::Plated`] and in [`Reach::Joint`].
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::elements::{self, Facing, Finish, Flanks};
/// use footprint_tools::{Pick, Spec, generate};
///
/// let spec = Spec::from_toml("jedec = 'QFN-32-5x5-0.5'")?.for_analysis();
/// let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
/// let all = elements::of(&made);
/// let surfaces = elements::wettable(&all, Some(&made.package), Flanks::Cut);
/// let own = || surfaces.iter().filter(|s| s.pin == "1");
/// assert!(own().any(|s| s.facing == Facing::Out && s.finish == Finish::Cut));
/// // The tin of a coat of 10 um that a joint 0.1 mm high takes up, in cubic millimetres.
/// let tin: f64 = own().map(|s| s.plating_up_to(0.1, 0.01)).sum();
/// assert!((0.001..0.0013).contains(&tin));
/// # Ok::<(), footprint_tools::Error>(())
/// ```
pub fn wettable(elements: &[Element], package: Option<&Package>, flanks: Flanks) -> Vec<Surface> {
    // Only a case has a hollow, whose walls hide metal from outside.
    let walls: Option<Vec<Wall>> = (!package.is_some_and(is_plastic)).then(|| {
        let solids = elements.iter().map(|e| &e.solid);
        solids.map(|s| (s.bounds(), s.mesh())).collect()
    });
    // Once for all of them: a grid has thousands of pins.
    let boxes: Vec<(P3, P3)> = elements.iter().map(|e| e.solid.bounds()).collect();
    let mut leads_of: HashMap<&str, Vec<Placed>> = HashMap::new();
    for (n, lead) in package.into_iter().flat_map(Package::leads) {
        leads_of.entry(n).or_default().push(Placed::new(lead));
    }
    let mut surfaces: Vec<Surface> = Vec::new();
    for ((i, e), own) in elements.iter().enumerate().zip(&boxes) {
        let (Some(pin), Kind::Pad | Kind::Lead | Kind::Ball) = (&e.pin, e.kind) else {
            continue;
        };
        let others = elements.iter().zip(&boxes).enumerate();
        let others: Vec<&Solid> = others
            .filter(|(o, (_, other))| *o != i && meet(*own, **other))
            .map(|(_, (o, _))| &o.solid)
            .collect();
        let leads = leads_of.get(pin.as_str()).map_or(&[][..], Vec::as_slice);
        let through = own.0[2] < -THROUGH;
        let first = surfaces.len();
        for patch in patches(&e.solid, &others, walls.as_deref()) {
            let placed = nearest(leads, patch.middle);
            let lead = placed.map(|p| p.lead);
            let facing = facing(lead.and_then(side_of), patch.normal);
            let ends = package.zip(lead);
            let finish = if ends.is_some_and(|(p, l)| is_cut(p, l, flanks, &patch)) {
                Finish::Cut
            } else {
                Finish::Plated
            };
            let limit = placed.map_or(f64::INFINITY, |p| {
                highest_joint(p.lead, through || p.through)
            });
            let parts = patch.triangles.iter().map(|t| split(*t, limit));
            let mut reached = [Vec::new(), Vec::new()];
            for [under, over] in parts {
                reached[0].extend(under);
                reached[1].extend(over);
            }
            for (reach, triangles) in [Reach::Joint, Reach::Beyond].into_iter().zip(reached) {
                if triangles.iter().map(|t| area(*t)).sum::<f64>() < LEAST {
                    continue;
                }
                let own = surfaces.iter_mut().skip(first);
                let mut same =
                    own.filter(|s| (s.facing, s.finish, s.reach) == (facing, finish, reach));
                if let Some(s) = same.next() {
                    s.triangles.extend(triangles);
                } else {
                    surfaces.push(Surface {
                        pin: pin.clone(),
                        element: e.id.clone(),
                        facing,
                        finish,
                        reach,
                        triangles,
                    });
                }
            }
        }
        if let Some(own) = surfaces.get_mut(first..) {
            own.sort_by_key(|s| (s.facing, s.finish, s.reach));
        }
    }
    surfaces
}

/// A flat part of the surface.
struct Patch {
    normal: P3,
    /// The middle of its triangles.
    middle: P3,
    triangles: Vec<[P3; 3]>,
}

/// The bounds and the surface of a solid.
type Wall = ((P3, P3), Mesh);

/// What of a solid is outside of the package, whose `walls` are given where it may have a hollow.
fn patches(solid: &Solid, others: &[&Solid], walls: Option<&[Wall]>) -> Vec<Patch> {
    let sheet = uncovered(solid, others);
    let at = |i: u32| sheet.vertices.get(i as usize).copied();
    let parts = (0..sheet.faces.len()).filter_map(|i| {
        let corners = sheet.face_triangles(i).into_iter();
        let triangles = corners.filter_map(|[a, b, c]| Some([at(a)?, at(b)?, at(c)?]));
        let triangles: Vec<[P3; 3]> = triangles.collect();
        let whole: f64 = triangles.iter().map(|t| area(*t)).sum();
        if whole < LEAST {
            return None;
        }
        let sum = (triangles.iter()).fold([0.0; 3], |sum, t| add(sum, doubled(*t)));
        let middle = triangles.iter().fold([0.0; 3], |sum, t| {
            let [a, b, c] = *t;
            add(sum, scale(add(add(a, b), c), area(*t) / 3.0))
        });
        Some(Patch {
            normal: normalize(sum),
            middle: scale(middle, 1.0 / whole),
            triangles,
        })
    });
    let parts: Vec<Patch> = parts.collect();
    let Some(walls) = walls else {
        return parts;
    };
    let outside = |group: &Vec<Patch>| group.iter().any(|p| is_open(p, walls));
    together(parts)
        .into_iter()
        .filter(outside)
        .flatten()
        .collect()
}

/// Puts patches that share a corner into one group.
fn together(parts: Vec<Patch>) -> Vec<Vec<Patch>> {
    const SAME: f64 = 1e-5;
    let share = |a: &Patch, b: &Patch| {
        let near = |p: &P3, q: &P3| (0..3).all(|k| (p[k] - q[k]).abs() < SAME);
        let mut corners = a.triangles.iter().flatten();
        corners.any(|p| b.triangles.iter().flatten().any(|q| near(p, q)))
    };
    let mut groups: Vec<Vec<Patch>> = Vec::new();
    for part in parts {
        let (own, mut kept): (Vec<_>, Vec<_>) =
            (groups.into_iter()).partition(|g: &Vec<Patch>| g.iter().any(|p| share(p, &part)));
        let mut own: Vec<Patch> = own.into_iter().flatten().collect();
        own.push(part);
        kept.push(own);
        groups = kept;
    }
    groups
}

/// Whether there is a straight way from a patch out of the package.
fn is_open(patch: &Patch, walls: &[Wall]) -> bool {
    /// How far from the metal the way starts, mm.
    const OFF: f64 = 1e-4;
    let Some(largest) = (patch.triangles.iter()).max_by(|a, b| area(**a).total_cmp(&area(**b)))
    else {
        return false;
    };
    let [a, b, c] = *largest;
    let from = add(
        scale(add(add(a, b), c), 1.0 / 3.0),
        scale(patch.normal, OFF),
    );
    let steps = || [-1.0, 0.0, 1.0].into_iter();
    // Not quite along the axes, for no way to go along an edge.
    let ways = steps().flat_map(|x| steps().flat_map(move |y| steps().map(move |z| [x, y, z])));
    let ways = ways.map(|w| add(w, [0.0131, 0.0217, 0.0173]));
    ways.filter(|w| dot(*w, patch.normal) > 0.1)
        .any(|way| !walls.iter().any(|w| is_met(w, from, way)))
}

/// Whether a ray meets a solid.
fn is_met(((lo, hi), mesh): &Wall, from: P3, way: P3) -> bool {
    let (mut near, mut far) = (0.0_f64, f64::INFINITY);
    for k in 0..3 {
        let (a, b) = ((lo[k] - from[k]) / way[k], (hi[k] - from[k]) / way[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far && mesh.hit(from, way).is_some()
}

fn is_plastic(package: &Package) -> bool {
    match package.body.kind {
        BodyKind::Molded { .. }
        | BodyKind::Capped { .. }
        | BodyKind::Bga { .. }
        | BodyKind::Covered { .. } => true,
        BodyKind::Chip { .. } | BodyKind::Ceramic { .. } | BodyKind::Parts => false,
    }
}

fn side_of(lead: &Lead) -> Option<Side> {
    match lead {
        Lead::GullWing { side, .. }
        | Lead::Flat { side, .. }
        | Lead::EndCap { side, .. }
        | Lead::NoLead { side, .. } => Some(*side),
        Lead::Formed { side, .. } => *side,
        Lead::Ball { .. } | Lead::Box { .. } | Lead::Prism { .. } => None,
    }
}

fn along(plan: [f64; 2], p: P3) -> f64 {
    plan[0] * p[0] + plan[1] * p[1]
}

/// A lead and where it is.
struct Placed<'a> {
    lead: &'a Lead,
    /// What it covers in plan where it is soldered, or the side it is at, its middle and half its width along
    /// that, and where it starts out from the origin.
    place: Place,
    /// Whether it goes through the board.
    through: bool,
}

#[derive(Clone, Copy)]
enum Place {
    At(Area),
    Beside(Side, [f64; 2], f64),
}

impl<'a> Placed<'a> {
    fn new(lead: &'a Lead) -> Self {
        let through = match lead {
            Lead::Formed { shapes, .. } => shapes.iter().any(|s| {
                let solid = shape_solid("", [0.0; 4], Material::Metal, s, None);
                solid.bounds().0[2] < -THROUGH
            }),
            _ => false,
        };
        Self {
            lead,
            place: place(lead),
            through,
        }
    }

    /// How far a point is from it in plan.
    fn off(&self, p: P3) -> f64 {
        match self.place {
            Place::At(Area { lo, hi }) => {
                let out = |k: usize| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0);
                out(0).hypot(out(1))
            }
            Place::Beside(side, [at, half], start) => {
                let beside = ((along(side.along(), p) - at).abs() - half).max(0.0);
                beside + (start - along(side.out(), p)).max(0.0)
            }
        }
    }
}

fn place(lead: &Lead) -> Place {
    match lead {
        Lead::GullWing {
            side,
            along,
            width,
            edge,
            ..
        } => Place::Beside(*side, [*along, width / 2.0], *edge),
        Lead::Flat {
            side,
            along,
            width,
            tip,
            foot,
            edge,
            ..
        } => Place::Beside(*side, [*along, width / 2.0], edge.min(tip - foot)),
        Lead::NoLead {
            side,
            along,
            width,
            length,
            edge,
            ..
        } => Place::Beside(*side, [*along, width / 2.0], edge - length),
        Lead::EndCap { min, max, .. } | Lead::Box { min, max } => {
            Place::At(Area::under(*min, *max))
        }
        Lead::Formed { side, seat, .. } => {
            let on = Area::about(seat.center, seat.size);
            let Some(side) = side else {
                return Place::At(on);
            };
            let [x, y] = seat.center;
            let (o, a) = (side.out(), side.along());
            let half = |way: [f64; 2]| {
                (way[0] * seat.size[0]).abs() / 2.0 + (way[1] * seat.size[1]).abs() / 2.0
            };
            let at = along(a, [x, y, 0.0]);
            Place::Beside(*side, [at, half(a)], along(o, [x, y, 0.0]) - half(o))
        }
        Lead::Ball { at, diameter, .. } => Place::At(Area::about(*at, [*diameter; 2])),
        Lead::Prism { ring, .. } => {
            Place::At(Area::around(ring).unwrap_or(Area::about([0.0; 2], [0.0; 2])))
        }
    }
}

/// Whether a solid is over or under the middle of a lead.
pub(super) fn reaches(solid: &Solid, lead: &Lead) -> bool {
    let (lo, hi) = solid.bounds();
    match place(lead) {
        Place::At(area) => {
            let middle = area.center();
            (0..2).all(|k| lo[k] <= middle[k] && middle[k] <= hi[k])
        }
        Place::Beside(..) => false,
    }
}

/// The lead of a pin that a point is on, where the pin has several.
fn nearest<'a>(leads: &'a [Placed<'a>], p: P3) -> Option<&'a Placed<'a>> {
    match leads {
        [one] => Some(one),
        _ => leads.iter().min_by(|a, b| a.off(p).total_cmp(&b.off(p))),
    }
}

/// How far up a lead a joint can get: to half a thickness under where a bent one leaves the body, so that
/// the bend there is beyond it, or to the board that a pin goes `through`. No limit where all of the metal is at the board.
fn highest_joint(lead: &Lead, through: bool) -> f64 {
    if through {
        return 0.0;
    }
    match lead {
        Lead::GullWing {
            exit_z, thickness, ..
        } => exit_z - thickness,
        Lead::Formed {
            side: Some(_),
            shapes,
            ..
        } => {
            let bent = shapes.iter().filter_map(|s| match s {
                Shape::Rod {
                    path,
                    section: Section::Flat { thickness, .. },
                    ..
                } if *thickness >= THINNEST => {
                    let top = path.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
                    Some(top - thickness)
                }
                _ => None,
            });
            bent.reduce(f64::max).unwrap_or(f64::INFINITY)
        }
        Lead::Formed { side: None, .. }
        | Lead::Flat { .. }
        | Lead::EndCap { .. }
        | Lead::NoLead { .. }
        | Lead::Ball { .. }
        | Lead::Box { .. }
        | Lead::Prism { .. } => f64::INFINITY,
    }
}

/// The way of a normal. Halfway between two, as the facet in the middle of a round edge is, it is the first
/// of up or down, out or in, and the side.
fn facing(side: Option<Side>, normal: P3) -> Facing {
    /// More than rounding turns a normal.
    const HALFWAY: f64 = 1e-6;
    let up = normal[2];
    let flat = normal[0].hypot(normal[1]);
    let out = side.map_or(0.0, |s| along(s.out(), normal));
    if up.abs() > flat - HALFWAY {
        if up > 0.0 { Facing::Up } else { Facing::Down }
    } else if out.abs() > flat * std::f64::consts::FRAC_1_SQRT_2 - HALFWAY {
        if out > 0.0 { Facing::Out } else { Facing::In }
    } else {
        Facing::Side
    }
}

/// Whether a part of a lead is where it was cut from its frame, or from its wire, after plating.
fn is_cut(package: &Package, lead: &Lead, flanks: Flanks, patch: &Patch) -> bool {
    let (n, p) = (patch.normal, patch.middle);
    let at_tip = |side: Side, tip: f64| {
        along(side.out(), n) > SQUARE && (along(side.out(), p) - tip).abs() < AT_END
    };
    match lead {
        Lead::NoLead { side, edge, .. } => flanks == Flanks::Cut && at_tip(*side, *edge),
        // A terminal or an exposed pad that ends at the side of the body.
        Lead::Box { .. } | Lead::Prism { .. } => {
            let b = &package.body;
            let at_side = [(0, b.x), (1, b.y)].into_iter().any(|(k, size)| {
                let from = (p[k] - b.at[k]) * n[k].signum();
                n[k].abs() > SQUARE && (from - size / 2.0).abs() < AT_END
            });
            flanks == Flanks::Cut && is_plastic(package) && at_side
        }
        Lead::GullWing { side, tip, .. } => at_tip(*side, *tip),
        Lead::Flat {
            side,
            tip,
            thickness,
            body_bottom,
            ..
        } => {
            if body_bottom > thickness {
                // Folded under the body: it ends at its inner end.
                along(side.out(), n) < -SQUARE && p[2] < *thickness
            } else {
                at_tip(*side, *tip)
            }
        }
        Lead::Formed { shapes, .. } => shapes.iter().any(|s| is_end(s, patch)),
        Lead::EndCap { .. } | Lead::Ball { .. } => false,
    }
}

/// Whether a patch is a blunt end of a bent strip or wire, or of a pin stamped from sheet.
fn is_end(shape: &Shape, patch: &Patch) -> bool {
    let (path, tips) = match shape {
        // A thinner strip is metal on ceramic, which no frame holds.
        Shape::Rod {
            section: Section::Flat { thickness, .. },
            ..
        } if *thickness < THINNEST => {
            return false;
        }
        Shape::Rod { path, tips, .. } => (path, tips),
        Shape::Plate { ring, facing, .. } if *facing != PlateAxis::Up => {
            let low = ring.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            // One that goes through the board.
            let at_low = low < 0.0 && (patch.middle[2] - low).abs() < AT_END;
            return at_low && patch.normal[2] < -SQUARE;
        }
        _ => return false,
    };
    let end = |points: [Option<&P3>; 2], tip: Tip| {
        let [Some(last), Some(before)] = points else {
            return false;
        };
        let way = normalize(sub(*last, *before));
        let off = sub(patch.middle, *last);
        tip == Tip::Blunt && dot(way, patch.normal) > SQUARE && dot(off, off).sqrt() < AT_END
    };
    let [first, last] = *tips;
    end([path.first(), path.get(1)], first) || end([path.last(), path.iter().rev().nth(1)], last)
}
