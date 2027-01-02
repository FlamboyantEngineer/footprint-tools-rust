//! Placing a 3D model that a manufacturer supplies on a generated footprint.
//!
//! Such a model comes in a frame of its own. [`fit`] finds how to turn and move it: it cuts the
//! model just above its lowest points and looks for the turn in which every contact it cuts
//! falls into a hole of the footprint or, without plated holes, onto a land. The seating plane is
//! where something that belongs in no hole begins, or the lowest contact of a surface part
//! without pegs.
//!
//! With the `models` feature, `place` reads VRML and STL files and gives the
//! [`Model3d`](ecad_model::board::Model3d) to attach to the board; the `step` feature adds STEP
//! and IGES files, and makes the latter STEP files. `to_step` makes a STEP file of the others, for Altium libraries. A `ModelFile` keeps what it read, to place one file several times.

use std::collections::HashMap;
use std::fmt;

use ecad_model::board::Board;
use ecad_model::sets::Sets;
use serde::{Deserialize, Serialize};

use crate::area::{bounds, joined};
use crate::footprint::Footprint;
use crate::package::{HoleSlot, Land};
use crate::validate::MAX_VALUE;

/// A triangle of a model, millimetres.
pub type Triangle = [[f64; 3]; 3];

/// Where a model goes: turned about X, then Y, then Z, then moved, as
/// [`Model3d`](ecad_model::board::Model3d) has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Degrees about X, Y and Z.
    pub rotation: [f64; 3],
    /// Offset after the turn, millimetres.
    pub offset: [f64; 3],
    /// Contacts and pegs of the model found in holes, or contacts on lands.
    pub matched: usize,
    /// Largest distance between a hole's centre and what stands in it; for a surface part, also
    /// between a land's and its contact's.
    pub error: f64,
    /// Other turns that fit as well: more than 0 when the part looks the same turned around,
    /// so check pin 1.
    pub alternatives: usize,
}

impl Fit {
    /// What to tell the user about the placement; `None` when only one turn fits.
    pub fn warning(&self) -> Option<&'static str> {
        (self.alternatives > 0).then_some(FITS_TURNED)
    }
}

pub(crate) const FITS_TURNED: &str = "The 3D model fits the footprint more than one way around: \
     check pin 1, and set model.rotation if it is wrong.";

/// Why a supplied model was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelError {
    /// The kind of reason.
    pub reason: ModelReason,
    /// The sentence for the user.
    pub detail: String,
}

/// The kinds of reasons to refuse a supplied model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ModelReason {
    /// The file does not read as a STEP, IGES, VRML or STL model.
    Unreadable,
    /// Reading such a file takes a feature that this build is without.
    FormatNotBuilt,
    /// The entry on the board only names a file and does not hold it.
    NotEmbedded,
    /// It has no triangles, or reaches too far from its origin.
    Geometry,
    /// The rotation or offset is not a number or out of range.
    Placement,
    /// Its contacts do not meet those of the footprint.
    DoesNotFit,
    /// It has too much detail to be placed by its contacts.
    TooMuchDetail,
    /// It lacks the part, colour, marking or face that a colour, finish or removal names, or cannot
    /// take it.
    Look,
}

impl ModelError {
    pub(crate) fn new(reason: ModelReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    #[cfg(feature = "models")]
    pub(crate) fn not_embedded() -> Self {
        Self::new(ModelReason::NotEmbedded, "the 3D model is not embedded")
    }
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ModelError {}

/// How far coplanar contacts may lie apart.
pub(crate) const COPLANARITY: f64 = 0.1;
/// How far pins and pegs may stand off the centres of their holes, which leave about this much
/// room around them.
const CLEARANCE: f64 = 0.25;
/// How far the contacts may be from the middle of the lands where the file's own X and Y put them.
const OWN_PLACE: f64 = 0.25;
/// Errors of a part that stands and of one that lies on its side closer than this tell nothing: the
/// contacts of a model are not drawn more exactly.
const SAME_ERROR: f64 = 0.1;
/// Nor do covers of the lands that differ by less than this factor: a chip can be a little higher than
/// wide.
const SAME_COVER: f64 = 1.15;
/// The height of the end of an axis of length 1 that stands upright.
const UPRIGHT: f64 = 1.0 - 1e-9;
/// Heights closer than this are one level.
const LEVEL: f64 = 1e-3;
/// Points of a cut closer than this belong together.
pub(crate) const JOIN: f64 = 0.01;
/// Farthest vertex of a model from its origin, mm: 1 km, far beyond any part in any unit, and
/// still exact to a nanometre.
const MAX_REACH: f64 = 1e6;
/// Most steps of one search, a step being about one triangle or one hole looked at: some
/// seconds. A pin grid of 1024 pins takes under a hundredth of it.
const MAX_WORK: u64 = 1_000_000_000;

/// Finds the placement of a model on a footprint, trying every quarter turn, or only
/// `rotation` when it is given.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::{Pick, Spec, generate, supplied};
///
/// let spec = Spec::from_toml("jedec = 'MS-012-AA'")?;
/// let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
/// // The generated leads stand in for a supplied model, 2 mm too high.
/// let mut triangles = Vec::new();
/// for solid in made.model.solids.iter().filter(|s| s.name != "body") {
///     for i in 0..solid.faces.len() {
///         triangles.extend(solid.face_triangles(i).into_iter().map(|t| {
///             t.map(|k| solid.vertices[k as usize]).map(|[x, y, z]| [x, y, z + 2.0])
///         }));
///     }
/// }
/// let fit = supplied::fit(&triangles, &made.footprint, None)?;
/// assert_eq!(fit.matched, 8);
/// assert!((fit.offset[2] + 2.0).abs() < 1e-6);
/// # Ok::<(), footprint_tools::Error>(())
/// ```
///
/// # Errors
/// When no turn brings the model's contacts to the footprint's.
pub fn fit(
    triangles: &[Triangle],
    footprint: &Footprint,
    rotation: Option<[f64; 3]>,
) -> Result<Fit, ModelError> {
    search(triangles, footprint, rotation, &mut Work(MAX_WORK)).map(|(best, _)| best)
}

/// Every placement that [`fit`] counts as equal, first the one that it gives: a part that looks the
/// same turned around has one for each way, and a pin 1 mark or the user tells which is right.
///
/// # Errors
/// As [`fit`].
pub fn fits(
    triangles: &[Triangle],
    footprint: &Footprint,
    rotation: Option<[f64; 3]>,
) -> Result<Vec<Fit>, ModelError> {
    let (best, others) = search(triangles, footprint, rotation, &mut Work(MAX_WORK))?;
    Ok(std::iter::once(best).chain(others).collect())
}

/// Like [`fit`], on a footprint that a library reader gave, by the holes its pads really have:
/// slots, and holes beside the middle of their copper.
///
/// # Errors
/// As [`fit`].
pub fn fit_board(
    triangles: &[Triangle],
    board: &Board,
    rotation: Option<[f64; 3]>,
) -> Result<Fit, ModelError> {
    fit(triangles, &crate::edit::outline(board), rotation)
}

/// Like [`fits`], on a footprint that a library reader gave.
///
/// # Errors
/// As [`fit`].
pub fn fits_board(
    triangles: &[Triangle],
    board: &Board,
    rotation: Option<[f64; 3]>,
) -> Result<Vec<Fit>, ModelError> {
    fits(triangles, &crate::edit::outline(board), rotation)
}

fn check_geometry(triangles: &[Triangle]) -> Result<(), ModelError> {
    if triangles.iter().flatten().flatten().any(|v| !v.is_finite()) || triangles.is_empty() {
        return Err(ModelError::new(
            ModelReason::Geometry,
            "the 3D model has no geometry",
        ));
    }
    if (triangles.iter().flatten().flatten()).any(|v| v.abs() > MAX_REACH) {
        return Err(ModelError::new(
            ModelReason::Geometry,
            format!("the 3D model reaches farther than {MAX_REACH} mm from its origin"),
        ));
    }
    Ok(())
}

/// The best placement, and the others that are as good.
fn search(
    triangles: &[Triangle],
    footprint: &Footprint,
    given: Option<[f64; 3]>,
    work: &mut Work,
) -> Result<(Fit, Vec<Fit>), ModelError> {
    check_geometry(triangles)?;
    if let Some(r) = given {
        possible("rotation", r)?;
    }
    let holes = Holes::new(footprint);
    let lands: Vec<Area> = (footprint.lands.iter())
        .filter(|l| l.drill.is_none())
        .map(Area::of)
        .collect();
    let through = holes.needed > 0;
    let mut found: Vec<Pose> = Vec::new();
    let (mut tipped, mut levels) = (None, Vec::new());
    for rotation in given.map_or_else(quarter_turns, |r| vec![r]) {
        // Turning, and sorting by height.
        work.spend(20 * triangles.len())?;
        let turn = Turn::new(rotation);
        let turned: Vec<Triangle> = (triangles.iter())
            .map(|t| t.map(|p| turn.apply(p)))
            .collect();
        // The turn about Z, the last one, leaves the heights as they are.
        let tip = [rotation[0], rotation[1]];
        if tipped != Some(tip) {
            (tipped, levels) = (Some(tip), heights(&turned));
        }
        let place = if through {
            in_holes(&turned, &levels, &lands, &holes, work)?
        } else {
            on_lands(&turned, &levels, &lands, &holes, work)?
        };
        found.extend(place.map(|m| Pose::new(rotation, &m)));
    }
    equal(&found).ok_or_else(|| {
        let on = if through { "holes" } else { "lands" };
        let turned = given.map_or_else(
            || "in any quarter turn; give its rotation and offset".to_owned(),
            |[x, y, z]| {
                format!(
                    "turned by [{x}, {y}, {z}] degrees; give its offset too, or leave the \
                     rotation out"
                )
            },
        );
        ModelError::new(
            ModelReason::DoesNotFit,
            format!("the 3D model's contacts do not match the footprint's {on} {turned}"),
        )
    })
}

/// A placement found, with what it is compared by.
struct Pose {
    fit: Fit,
    /// The error with the contacts centred on the lands, wherever the file has its origin.
    centred: f64,
    /// How much of the lands the contacts cover, from 0 to 1.
    covered: f64,
    /// How high the far end of each axis of the file is: one of them stands upright, at 1 or -1,
    /// after quarter turns.
    up: [f64; 3],
}

impl Pose {
    fn new(rotation: [f64; 3], m: &Match) -> Self {
        let turn = Turn::new(rotation);
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        Self {
            fit: Fit {
                rotation,
                offset: [m.shift[0], m.shift[1], -m.seat],
                matched: m.count,
                error: m.error,
                alternatives: 0,
            },
            centred: m.centred,
            covered: m.covered,
            up: axes.map(|axis| turn.apply(axis)[2]),
        }
    }
}

/// The best of the placements found, and those that are as good.
///
/// Ways around that leave the same axis of the file upright go by their error. A part can have metal
/// on top that looks like its terminals, so it stands on its head only where nothing else fits. Which
/// axis is upright goes by the error too, then by how much of the lands the contacts cover, as the side
/// of a round part touches its land in a line, and last by custom: Z, else Y.
fn equal(all: &[Pose]) -> Option<(Fit, Vec<Fit>)> {
    let most = all.iter().map(|p| p.fit.matched).max()?;
    let all = || all.iter().filter(|p| p.fit.matched == most);
    let best_of = |upright: &dyn Fn(&Pose) -> bool| {
        (all().filter(|p| upright(p))).reduce(|best, p| {
            if p.centred <= best.centred - JOIN {
                p
            } else {
                best
            }
        })
    };
    let ways: Vec<&Pose> = [2, 1, 0]
        .into_iter()
        .filter_map(|axis: usize| {
            best_of(&|p| p.up[axis] > UPRIGHT).or_else(|| best_of(&|p| p.up[axis] < -UPRIGHT))
        })
        .collect();
    let error = ways.iter().map(|p| p.centred).fold(f64::INFINITY, f64::min);
    let close = || ways.iter().filter(|p| p.centred <= error + SAME_ERROR);
    let covered = close().map(|p| p.covered).fold(0.0, f64::max);
    let best = match close().find(|p| p.covered * SAME_COVER >= covered) {
        Some(best) => *best,
        // A given turn that is no quarter turn is the only one.
        None => all().next()?,
    };
    let others: Vec<&Pose> = all()
        .filter(|p| !std::ptr::eq(*p, best) && p.centred < best.centred + JOIN)
        .collect();
    let counted = |p: &Pose| Fit {
        alternatives: others.len(),
        ..p.fit
    };
    Some((counted(best), others.iter().map(|p| counted(p)).collect()))
}

/// Refuses a rotation or an offset that is not a number or out of reach.
fn possible(what: &str, v: [f64; 3]) -> Result<(), ModelError> {
    // Also refuses NaN.
    if v.iter().all(|v| v.abs() <= MAX_VALUE) {
        return Ok(());
    }
    Err(ModelError::new(
        ModelReason::Placement,
        format!("the 3D model's {what} is {v:?}: finite numbers of at most {MAX_VALUE}"),
    ))
}

/// The steps a search may still take.
struct Work(u64);

impl Work {
    fn spend(&mut self, steps: usize) -> Result<(), ModelError> {
        self.0 = self.0.checked_sub(steps as u64).ok_or_else(|| {
            ModelError::new(
                ModelReason::TooMuchDetail,
                "the 3D model has too much detail to be placed by its contacts; \
                 give its rotation and offset",
            )
        })?;
        Ok(())
    }
}

/// A hole in the board: round, or a slot from one end's centre to the other's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bore {
    ends: [[f64; 2]; 2],
    radius: f64,
}

impl Bore {
    /// A hole `diameter` wide about `at`; a slot counts its turn from the X axis of `rotation`.
    fn new(at: [f64; 2], diameter: f64, slot: Option<HoleSlot>, rotation: f64) -> Self {
        let turned = |s: HoleSlot| HoleSlot {
            rotation: s.rotation + rotation,
            ..s
        };
        let arm = slot.map_or([0.0; 2], |s| turned(s).arm(diameter));
        Self {
            ends: [-1.0, 1.0].map(|k| [at[0] + k * arm[0], at[1] + k * arm[1]]),
            radius: diameter / 2.0,
        }
    }

    /// The hole of a land.
    pub(crate) fn of_land(l: &Land) -> Option<Self> {
        Some(Self::new(l.center, l.drill?, l.slot, l.rotation))
    }

    /// The full box of the hole, including the round ends of a slot.
    pub(crate) fn bounds(&self) -> [[f64; 2]; 2] {
        let [lo, hi] = bounds(self.ends);
        [lo.map(|v| v - self.radius), hi.map(|v| v + self.radius)]
    }

    fn center(&self) -> [f64; 2] {
        let [a, b] = self.ends;
        [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])]
    }

    /// Width and height of its box.
    fn extent(&self, k: usize) -> f64 {
        (self.ends[1][k] - self.ends[0][k]).abs() + 2.0 * self.radius
    }

    /// From the middle of a moved piece to the centre.
    fn gap(&self, piece: &Piece, shift: [f64; 2]) -> [f64; 2] {
        let (at, c) = (self.center(), piece.center());
        [0, 1].map(|k| at[k] - c[k] - shift[k])
    }

    /// Whether a point is inside, or at most `slack` outside.
    pub(crate) fn holds(&self, p: [f64; 2], slack: f64) -> bool {
        let [a, b] = self.ends;
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        let along = if long > 0.0 {
            (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        distance(p, [a[0] + d[0] * along, a[1] + d[1] * along]) <= self.radius + slack
    }
}

/// A drilled land within a larger surface pad of the same number is a via, with no pin of its own.
pub(crate) fn pin_lands(lands: &[Land]) -> impl Iterator<Item = &Land> {
    // Only mixed footprints need to match holes with the pads above them.
    let mut surface = HashMap::<&str, Vec<_>>::new();
    if lands.iter().any(|l| l.drill.is_some()) {
        for l in lands.iter().filter(|l| l.drill.is_none()) {
            surface.entry(&l.number).or_default().push(l.bounds());
        }
    }
    let area = |[lo, hi]: [[f64; 2]; 2]| (hi[0] - lo[0]) * (hi[1] - lo[1]);
    lands.iter().filter(move |land| {
        if land.drill.is_none() || surface.is_empty() {
            return true;
        }
        let Some(pads) = surface.get(land.number.as_str()) else {
            return true;
        };
        let size = area(land.bounds());
        !pads.iter().any(|&[lo, hi]| {
            area([lo, hi]) > size && (0..2).all(|k| (lo[k]..=hi[k]).contains(&land.center[k]))
        })
    })
}

/// The 24 ways to set a box down, those that only turn it on the board first.
pub(crate) fn quarter_turns() -> Vec<[f64; 3]> {
    [
        [0.0, 0.0],
        [90.0, 0.0],
        [180.0, 0.0],
        [270.0, 0.0],
        [0.0, 90.0],
        [0.0, 270.0],
    ]
    .iter()
    .flat_map(|[x, y]| [0.0, 90.0, 180.0, 270.0].map(|z| [*x, *y, z]))
    .collect()
}

/// A turn about X, then Y, then Z.
#[derive(Clone, Copy)]
pub(crate) struct Turn([(f64, f64); 3]);

impl Turn {
    /// From degrees. Exact for quarter turns, so that flat faces stay flat.
    pub(crate) fn new(rotation: [f64; 3]) -> Self {
        Self(rotation.map(|d| {
            let (s, c) = d.to_radians().sin_cos();
            let snap = |v: f64| {
                if (v - v.round()).abs() < 1e-12 {
                    v.round()
                } else {
                    v
                }
            };
            (snap(s), snap(c))
        }))
    }

    pub(crate) fn apply(&self, mut p: [f64; 3]) -> [f64; 3] {
        for (axis, (s, c)) in self.0.iter().enumerate() {
            let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
            (p[i], p[j]) = (p[i] * c - p[j] * s, p[i] * s + p[j] * c);
        }
        p
    }
}

/// How far what stands on each land, or in its hole, is from the land's centre, for the parts of a
/// model already in place; `None` where nothing does. The parts are cut just below the seating
/// plane at height 0 for drilled lands, and within the coplanarity above `lowest` for the others.
/// Each is cut by itself, as the terminals of a chip meet its body in every cut.
pub(crate) fn standing(
    parts: &[&[Triangle]],
    footprint: &Footprint,
    lowest: f64,
) -> Vec<Option<f64>> {
    let mut out = vec![None; footprint.lands.len()];
    let cuts = [
        (-JOIN, true),
        (lowest + JOIN, false),
        (lowest + COPLANARITY / 2.0, false),
        (lowest + COPLANARITY, false),
    ];
    for (z, drilled) in cuts {
        let wanted = |i: usize| footprint.lands[i].drill.is_some() == drilled;
        if !(0..out.len()).any(|i| wanted(i) && out[i].is_none()) {
            continue;
        }
        // Four cuts at most, so without a limit.
        let cuts = (parts.iter()).filter_map(|part| cut(*part, z, &mut Work(u64::MAX)).ok());
        let pieces: Vec<Piece> = cuts.flatten().collect();
        for (i, land) in footprint.lands.iter().enumerate() {
            if !wanted(i) || out[i].is_some() {
                continue;
            }
            let [lo, hi] = land.bounds();
            let ends_here = |p: &&Piece| {
                let c = p.center();
                (0..2).all(|k| (lo[k]..=hi[k]).contains(&c[k]))
            };
            // A flat lead goes on inside the body, at the same height, but is no wider than its land.
            let goes_on = |p: &&Piece| {
                (0..2).all(|k| p.0[0][k] <= land.center[k] && land.center[k] <= p.0[1][k])
                    && (0..2).any(|k| p.extent(k) <= hi[k] - lo[k] + JOIN)
            };
            let nearest = |found: &mut dyn Iterator<Item = &Piece>| {
                found
                    .map(|p| distance(p.center(), land.center))
                    .min_by(f64::total_cmp)
            };
            out[i] = nearest(&mut pieces.iter().filter(ends_here))
                .or_else(|| nearest(&mut pieces.iter().filter(goes_on)));
        }
        // A chip that is one solid lies on both of its lands with its middle on neither.
        if !drilled
            && out.iter().all(Option::is_none)
            && let [a, b] = footprint.lands.as_slice()
            && a.drill.is_none()
            && b.drill.is_none()
            && let Some(off) = flush(&pieces, &[Area::of(a), Area::of(b)], [0.0; 2])
        {
            return vec![Some(off); 2];
        }
    }
    out
}

/// A land a contact stands on.
struct Area<'a> {
    number: &'a str,
    at: [f64; 2],
    bounds: [[f64; 2]; 2],
}

impl<'a> Area<'a> {
    fn of(land: &'a Land) -> Self {
        Self {
            number: &land.number,
            at: land.center,
            bounds: land.bounds(),
        }
    }
}

/// The holes that pins and pegs go into.
struct Holes {
    all: Vec<Bore>,
    /// The first ones are plated: each of them needs a pin. The others may stay empty.
    needed: usize,
    /// Holes by the square their centre is in, and the side of the squares: no piece goes into
    /// a hole that is farther away.
    cells: HashMap<(i64, i64), Vec<usize>>,
    side: f64,
}

impl Holes {
    fn new(footprint: &Footprint) -> Self {
        let mut all: Vec<Bore> = pin_lands(&footprint.lands)
            .filter_map(Bore::of_land)
            .collect();
        let needed = all.len();
        all.extend(
            footprint
                .holes
                .iter()
                .map(|h| Bore::new(h.at, h.diameter, h.slot(), 0.0)),
        );
        let side = (all.iter())
            .map(|b| distance(b.ends[0], b.ends[1]) + 2.0 * b.radius)
            .fold(LEVEL, f64::max);
        let mut holes = Self {
            all,
            needed,
            cells: HashMap::new(),
            side,
        };
        for (i, b) in holes.all.iter().enumerate() {
            let cell = holes.cell(b.center());
            holes.cells.entry(cell).or_default().push(i);
        }
        holes
    }

    fn cell(&self, p: [f64; 2]) -> (i64, i64) {
        let [x, y] = p.map(|v| (v / self.side).floor() as i64);
        (x, y)
    }

    /// The holes about `p`: all that a piece there can go into.
    fn about(&self, p: [f64; 2]) -> impl Iterator<Item = usize> {
        let (x, y) = self.cell(p);
        (-1..=1)
            .flat_map(move |i| (-1..=1).map(move |j| (x.saturating_add(i), y.saturating_add(j))))
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .copied()
    }

    /// Whether the whole of a piece goes into one of the holes.
    fn hold(&self, piece: &Piece, shift: [f64; 2]) -> bool {
        let c = piece.center();
        let c = [c[0] + shift[0], c[1] + shift[1]];
        self.about(c).any(|i| {
            let hole = &self.all[i];
            let fits = |k: usize| piece.extent(k) <= hole.extent(k);
            hole.holds(c, 0.0) && fits(0) && fits(1)
        })
    }
}

struct Match {
    shift: [f64; 2],
    seat: f64,
    count: usize,
    /// Plated holes with a piece in them.
    filled: usize,
    error: f64,
    /// The error where the contacts are centred on the lands, which `shift` need not do.
    centred: f64,
    /// How much of the lands the contacts cover, from 0 to 1.
    covered: f64,
}

impl Match {
    fn beats(&self, other: &Self) -> bool {
        self.filled > other.filled || self.filled == other.filled && self.error < other.error
    }
}

/// Bounds of one closed piece of a cut.
#[derive(Debug, Clone, Copy)]
struct Piece([[f64; 2]; 2]);

impl Piece {
    fn center(&self) -> [f64; 2] {
        let [lo, hi] = self.0;
        [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])]
    }

    /// Its size along X or Y.
    fn extent(&self, k: usize) -> f64 {
        self.0[1][k] - self.0[0][k]
    }

    fn meets(&self, other: &Piece) -> bool {
        let ([a, b], [c, d]) = (self.0, other.0);
        (0..2).all(|k| a[k] <= d[k] + JOIN && c[k] <= b[k] + JOIN)
    }

    /// Whether it is the same but for rounding.
    fn is(&self, other: &Piece) -> bool {
        (self.0.iter().flatten().zip(other.0.iter().flatten())).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    fn join(&mut self, other: &Piece) {
        self.0 = joined([self.0, other.0]);
    }
}

/// Follows pins and pegs up from their tips for as long as every piece of the cut stands in a
/// hole. Pins are straight where they enter the body, so the highest cut that shows the most of
/// them gives the position, whatever retention kinks they have below. What stands in no hole
/// begins at the seat, and so does a shoulder that is too wide for its hole, unless there are lands
/// `beside` the holes for contacts of their own.
fn follow(
    triangles: &[Triangle],
    heights: &[f64],
    holes: &Holes,
    beside: bool,
    work: &mut Work,
) -> Result<Option<Match>, ModelError> {
    // Triangles from the lowest, and those that the cut at hand goes through.
    let mut rising: Vec<(f64, f64, &Triangle)> = (triangles.iter())
        .map(|t| {
            let z = t.map(|p| p[2]);
            (z[0].min(z[1]).min(z[2]), z[0].max(z[1]).max(z[2]), t)
        })
        .collect();
    rising.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rising = rising.into_iter().peekable();
    let mut open: Vec<(f64, &Triangle)> = Vec::new();
    let mut last: Vec<Piece> = Vec::new();
    let mut best: Option<Match> = None;
    let mut seat = None;
    let mut fitted = false;
    let mut shoulder = None;
    for w in heights.windows(2) {
        let z = f64::midpoint(w[0], w[1]);
        while let Some((_, top, t)) = rising.next_if(|(low, ..)| *low <= z) {
            open.push((top, t));
        }
        open.retain(|(top, _)| *top > z);
        let pieces = cut(open.iter().map(|(_, t)| *t), z, work)?;
        // Straight pins look the same at many heights.
        if pieces.is_empty()
            || pieces.len() == last.len() && pieces.iter().zip(&last).all(|(a, b)| a.is(b))
        {
            continue;
        }
        let Some(found) = align(&pieces, holes, work)? else {
            seat = Some(w[0]);
            break;
        };
        if pieces.iter().all(|p| holes.hold(p, found.shift)) {
            fitted = true;
            shoulder = None;
        } else if fitted {
            shoulder = shoulder.or(Some(w[0]));
        }
        // Leads that spread above the board no longer show where they go through it.
        let spread = |b: &Match| found.error > CLEARANCE && b.error <= CLEARANCE;
        if best
            .as_ref()
            .is_none_or(|b| found.count >= b.count && !spread(b))
        {
            best = Some(found);
        }
        last = pieces;
    }
    // A contact beside the holes stands on the board, whatever the pins do above it.
    let seat = if beside {
        seat.or(shoulder)
    } else {
        shoulder.or(seat)
    };
    Ok(best
        .zip(seat)
        .filter(|(best, _)| best.error <= CLEARANCE)
        .map(|(best, seat)| Match { seat, ..best }))
}

/// Sets the pins of a through-hole part into the holes. Every plated hole has one, and pegs come
/// on top of them. The contacts of a part that also stands on lands count where each has one: they
/// tell which way around a shell with the same tabs on both sides goes.
fn in_holes(
    triangles: &[Triangle],
    heights: &[f64],
    lands: &[Area],
    holes: &Holes,
    work: &mut Work,
) -> Result<Option<Match>, ModelError> {
    let beside = !lands.is_empty();
    let pins =
        follow(triangles, heights, holes, beside, work)?.filter(|m| m.filled == holes.needed);
    match pins {
        Some(pins) if beside => {
            let standing = stand(triangles, heights, lands, Some((&pins, holes)), work)?;
            Ok(Some(standing.unwrap_or(pins)))
        }
        Some(pins) => at_own_height(triangles, heights, holes, pins, work).map(Some),
        None => Ok(None),
    }
}

/// The height at which the housing of a through-hole part begins that is already turned the right way; `None`
/// when its pins do not fit the holes.
pub(crate) fn seat(triangles: &[Triangle], footprint: &Footprint) -> Option<f64> {
    check_geometry(triangles).ok()?;
    let holes = Holes::new(footprint);
    let beside = footprint.lands.iter().any(|l| l.drill.is_none());
    let levels = heights(triangles);
    let pins = follow(triangles, &levels, &holes, beside, &mut Work(MAX_WORK)).ok()??;
    (pins.filled == holes.needed).then_some(pins.seat)
}

/// Thin leads fit their holes up to the body, and do not show how far it stands off the board. The
/// height of the file does, where it has the board between the tips of the leads and the seat, with
/// every pin in its hole.
fn at_own_height(
    triangles: &[Triangle],
    heights: &[f64],
    holes: &Holes,
    pins: Match,
    work: &mut Work,
) -> Result<Match, ModelError> {
    // A file with its origin at the tips or at the body says nothing else than these do.
    let between = heights.first().is_some_and(|tips| *tips < -COPLANARITY);
    if !between || pins.seat <= 0.0 {
        return Ok(pins);
    }
    let own = align(&cut(triangles, 0.0, work)?, holes, work)?;
    let in_place = own.is_some_and(|own| {
        own.filled == holes.needed
            && own.error <= CLEARANCE
            && distance(own.shift, pins.shift) <= CLEARANCE
    });
    Ok(Match {
        seat: if in_place { 0.0 } else { pins.seat },
        ..pins
    })
}

/// Sets a surface part on the lands: by its pegs when it has some that go into the holes, or
/// centred as a whole.
fn on_lands(
    triangles: &[Triangle],
    heights: &[f64],
    lands: &[Area],
    holes: &Holes,
    work: &mut Work,
) -> Result<Option<Match>, ModelError> {
    if !holes.all.is_empty()
        && let Some(pegs) = follow(triangles, heights, holes, false, work)?
        && let Some(m) = stand(triangles, heights, lands, Some((&pegs, holes)), work)?
    {
        return Ok(Some(m));
    }
    stand(triangles, heights, lands, None, work)
}

/// Sets the contacts of a surface part on the lands: those at the seat of its pegs, where those
/// put them, or without pegs the lowest ones. Contacts are not all equally low, so the first cut
/// within the coplanarity that has one on every land counts.
fn stand(
    triangles: &[Triangle],
    heights: &[f64],
    lands: &[Area],
    pegs: Option<(&Match, &Holes)>,
    work: &mut Work,
) -> Result<Option<Match>, ModelError> {
    let Some(&lowest) = heights.first() else {
        return Ok(None);
    };
    let seat = pegs.map_or(lowest, |(p, _)| p.seat);
    let low: Vec<&Triangle> = triangles
        .iter()
        .filter(|t| t.iter().any(|p| p[2] <= seat + 2.0 * COPLANARITY))
        .collect();
    let levels = (heights.windows(2))
        .skip_while(|w| w[0] < seat)
        .take_while(|w| w[0] <= seat + COPLANARITY);
    for w in levels {
        let level = w[0] + ((w[1] - w[0]) / 2.0).min(COPLANARITY);
        let mut pieces = cut(low.iter().copied(), level, work)?;
        let shift = match pegs {
            Some((pegs, holes)) => {
                let shift = pegs.shift;
                pieces.retain(|p| {
                    let c = p.center();
                    let c = [c[0] + shift[0], c[1] + shift[1]];
                    // The body of a standoff is about its own peg, and stands on the ring around the hole.
                    let on_ring = |hole: &Bore| {
                        let around = |l: &Area| {
                            (0..2).all(|k| (l.bounds[0][k]..=l.bounds[1][k]).contains(&c[k]))
                        };
                        (0..2).all(|k| p.extent(k) > hole.extent(k) + JOIN)
                            && lands.iter().any(around)
                    };
                    !(holes.about(c).map(|i| &holes.all[i]))
                        .any(|hole| hole.holds(c, 0.0) && !on_ring(hole))
                });
                shift
            }
            None => match centred(&pieces, lands) {
                Some(shift) => shift,
                None => continue,
            },
        };
        let Some((centred, coverage)) = contact_fit(&pieces, lands, shift, work)? else {
            continue;
        };
        // Where the lands are centred on the origin, keep the file's origin only if its
        // contacts fit as well there. An exactly centred file needs just one pass.
        let away = shift[0].hypot(shift[1]);
        let own = if pegs.is_none() && away > 0.0 && away <= OWN_PLACE {
            let even = centre(lands.iter().map(|l| Piece(l.bounds)))
                .is_some_and(|p| p.iter().all(|v| v.abs() <= JOIN));
            contact_fit(&pieces, lands, [0.0; 2], work)?
                .filter(|(own, _)| !even || *own <= centred + JOIN)
        } else {
            None
        };
        let (shift, error, covered) = match own {
            Some((error, covered)) => ([0.0; 2], error, covered),
            None => (shift, centred, coverage),
        };
        let with_pegs = |error: f64| pegs.map_or(error, |(p, _)| p.error.max(error));
        return Ok(Some(Match {
            shift,
            seat,
            count: pieces.len() + pegs.map_or(0, |(p, _)| p.count),
            filled: 0,
            error: with_pegs(error),
            centred: with_pegs(centred),
            covered,
        }));
    }
    Ok(None)
}

/// The worst distance to the nearest land, and the fraction of land area covered by the
/// contacts. Each contact must stand on a land and every land must have one. Overlapping
/// lands count separately even when the same contact stands on both.
fn contact_fit(
    pieces: &[Piece],
    lands: &[Area],
    shift: [f64; 2],
    work: &mut Work,
) -> Result<Option<(f64, f64)>, ModelError> {
    let across = flush(pieces, lands, shift).or_else(|| spans(pieces, lands, shift));
    // A cut is sorted by bottom edge. The highest top edge so far lets us skip whole rows
    // below each land too, without missing a long contact reaching up from an earlier row.
    let mut top = f64::NEG_INFINITY;
    let tops: Vec<_> = pieces
        .iter()
        .map(|p| {
            top = top.max(p.0[1][1] + shift[1]);
            top
        })
        .collect();
    let mut nearest = vec![f64::INFINITY; pieces.len()];
    let (mut on, mut all) = (0.0, 0.0);
    for land in lands {
        let [lo, hi] = land.bounds;
        let size = (hi[0] - lo[0]) * (hi[1] - lo[1]);
        let start = tops.partition_point(|&y| y < lo[1]);
        let end = pieces.partition_point(|p| p.0[0][1] + shift[1] <= hi[1]);
        work.spend(1 + end.saturating_sub(start))?;
        let mut taken = 0.0;
        let mut hit = across.is_some();
        for i in start..end {
            let piece = &pieces[i];
            if piece.0[0][0] + shift[0] > hi[0] || piece.0[1][0] + shift[0] < lo[0] {
                continue;
            }
            let side = |k: usize| {
                let [from, to] = [0, 1].map(|end| piece.0[end][k] + shift[k]);
                (to.min(hi[k]) - from.max(lo[k])).max(0.0)
            };
            taken += side(0) * side(1);
            let [x, y] = piece.center();
            let at = [x + shift[0], y + shift[1]];
            if (0..2).all(|k| (lo[k]..=hi[k]).contains(&at[k])) {
                hit = true;
                nearest[i] = nearest[i].min(distance(at, land.at));
            }
        }
        if !hit {
            return Ok(None);
        }
        on += taken.min(size);
        all += size;
    }
    let error = across.unwrap_or_else(|| nearest.into_iter().fold(0.0, f64::max));
    let covered = if all > 0.0 { on / all } else { 0.0 };
    Ok(error.is_finite().then_some((error, covered)))
}

fn centre(pieces: impl Iterator<Item = Piece>) -> Option<[f64; 2]> {
    pieces
        .reduce(|mut a, b| {
            a.join(&b);
            a
        })
        .map(|p| p.center())
}

/// The shift that centres the pieces on the lands.
fn centred(pieces: &[Piece], lands: &[Area]) -> Option<[f64; 2]> {
    let from = centre(pieces.iter().copied())?;
    let to = centre(lands.iter().map(|l| Piece(l.bounds)))?;
    Some([to[0] - from[0], to[1] - from[1]])
}

/// The same for a chip that lies flat on both of its lands, body and terminals in one plane: its
/// one piece reaches onto both and, but for a little, not past them, and takes most of their width.
/// The distance is from the middle of a land to the chip.
fn flush(pieces: &[Piece], lands: &[Area], shift: [f64; 2]) -> Option<f64> {
    let ([piece], [a, b]) = (pieces, lands) else {
        return None;
    };
    let apart = [0, 1].map(|k| (a.at[k] - b.at[k]).abs());
    let across = usize::from(apart[0] > apart[1]);
    let width = |ends: &[[f64; 2]; 2]| ends[1][across] - ends[0][across];
    if width(&piece.0) < 0.6 * width(&a.bounds) {
        return None;
    }
    let on = |k: usize, l: &Area| {
        let [from, to] = [0, 1].map(|end| piece.0[end][k] + shift[k]);
        let over = (0.1 * (to - from)).max(0.05);
        let inside = from >= a.bounds[0][k].min(b.bounds[0][k]) - over
            && to <= a.bounds[1][k].max(b.bounds[1][k]) + over;
        let on_it = from < l.bounds[1][k] && to > l.bounds[0][k];
        (inside && on_it).then(|| (from - l.at[k]).max(l.at[k] - to).max(0.0))
    };
    let off = |l: &Area| Some(on(0, l)?.hypot(on(1, l)?));
    Some(off(a)?.max(off(b)?))
}

/// The same for a block that is one contact on several lands of one number: it reaches past the middle
/// of each of them. The distance is from its middle to that of the lands.
fn spans(pieces: &[Piece], lands: &[Area], shift: [f64; 2]) -> Option<f64> {
    let ([piece], [first, others @ ..]) = (pieces, lands) else {
        return None;
    };
    if others.is_empty() || others.iter().any(|l| l.number != first.number) {
        return None;
    }
    let on = |l: &Area| {
        (0..2).all(|k| {
            let [from, to] = [0, 1].map(|end| piece.0[end][k] + shift[k]);
            from < l.at[k] && l.at[k] < to
        })
    };
    let [x, y] = centred(pieces, lands)?;
    lands
        .iter()
        .all(on)
        .then(|| (x - shift[0]).hypot(y - shift[1]))
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The shift that puts every piece into a hole: into one of its own, or where that fails with the
/// prongs of a forked leg together in one. The shift that fills the most plated holes counts, and of
/// those the one that leaves the smallest distance.
fn align(pieces: &[Piece], holes: &Holes, work: &mut Work) -> Result<Option<Match>, ModelError> {
    let Some(first) = pieces.first() else {
        return Ok(None);
    };
    if pieces.len() <= holes.all.len()
        && let Some(found) = align_from(first, pieces, holes, false, work)?
    {
        return Ok(Some(found));
    }
    // What stands in the hole of the first piece is that piece alone, or as wide as it is with
    // the prong farthest from it.
    let mut best = align_from(first, pieces, holes, true, work)?;
    work.spend(pieces.len())?;
    for other in pieces.iter().skip(1) {
        let mut both = *first;
        both.join(other);
        if both.extent(0).max(both.extent(1)) > 1.2 * holes.side {
            continue;
        }
        if let Some(found) = align_from(&both, pieces, holes, true, work)?
            && best.as_ref().is_none_or(|b| found.beats(b))
        {
            best = Some(found);
        }
    }
    Ok(best)
}

/// The best shift with `first` about the middle of a hole. With `forked`, several pieces go into
/// one hole as long as they fit into it together.
fn align_from(
    first: &Piece,
    pieces: &[Piece],
    holes: &Holes,
    forked: bool,
    work: &mut Work,
) -> Result<Option<Match>, ModelError> {
    let first = first.center();
    let mut best: Option<Match> = None;
    // The start that took a hole last, and what it put there.
    let mut taken = vec![(usize::MAX, 0); holes.all.len()];
    let mut legs: Vec<(usize, Piece)> = Vec::with_capacity(pieces.len());
    for (turn, start) in holes.all.iter().enumerate() {
        let at = start.center();
        let shift = [at[0] - first[0], at[1] - first[1]];
        legs.clear();
        let mut all = true;
        for p in pieces {
            let c = p.center();
            let c = [c[0] + shift[0], c[1] + shift[1]];
            let mut near: Option<(f64, usize)> = None;
            // The squares, and the holes in them.
            let mut steps = 9;
            for i in holes.about(c) {
                steps += 1;
                let d = distance(holes.all[i].center(), c);
                if (forked || taken[i].0 != turn) && near.is_none_or(|n| (d, i) < n) {
                    near = Some((d, i));
                }
            }
            work.spend(steps)?;
            let Some((_, i)) = near else {
                all = false;
                break;
            };
            let hole = &holes.all[i];
            if taken[i].0 == turn {
                legs[taken[i].1].1.join(p);
            } else {
                taken[i] = (turn, legs.len());
                legs.push((i, *p));
            }
            let leg = &legs[taken[i].1].1;
            // The prongs of a fork spring together in their hole, so they may be a bit too wide.
            all = (0..2).all(|k| leg.extent(k) <= 1.2 * hole.extent(k));
            // Twice the reach: the first piece may itself sit off its hole's centre.
            let (at, gap) = (hole.center(), hole.gap(leg, shift));
            all &= hole.holds([at[0] - gap[0] / 2.0, at[1] - gap[1] / 2.0], 0.0);
            if !all {
                break;
            }
        }
        if !all {
            continue;
        }
        let gaps = || (legs.iter()).map(|(i, leg)| (holes.all[*i].gap(leg, shift), &holes.all[*i]));
        let sum = gaps().fold([0.0; 2], |s, (g, _)| [s[0] + g[0], s[1] + g[1]]);
        let mean = sum.map(|s| s / legs.len() as f64);
        let held = |(gap, hole): ([f64; 2], &Bore)| {
            let at = hole.center();
            hole.holds([0, 1].map(|k| at[k] - gap[k] + mean[k]), 0.0)
        };
        if !gaps().all(held) {
            continue;
        }
        let error = (gaps().map(|(g, _)| distance(g, mean))).fold(0.0, f64::max);
        let found = Match {
            shift: [shift[0] + mean[0], shift[1] + mean[1]],
            seat: 0.0,
            count: legs.len(),
            filled: legs.iter().filter(|(i, _)| *i < holes.needed).count(),
            error,
            centred: error,
            covered: 0.0,
        };
        if best.as_ref().is_none_or(|b| found.beats(b)) {
            best = Some(found);
        }
    }
    Ok(best)
}

/// The distinct heights of the vertices, from the lowest.
fn heights(triangles: &[Triangle]) -> Vec<f64> {
    let mut z: Vec<f64> = triangles.iter().flatten().map(|p| p[2]).collect();
    z.sort_unstable_by(f64::total_cmp);
    z.dedup_by(|a, b| *a - *b < LEVEL);
    z
}

/// The pieces of the model cut at height `z`.
fn cut<'a>(
    triangles: impl IntoIterator<Item = &'a Triangle>,
    z: f64,
    work: &mut Work,
) -> Result<Vec<Piece>, ModelError> {
    let mut segments: Vec<[[f64; 2]; 2]> = Vec::new();
    let mut looked = 0;
    for t in triangles {
        looked += 1;
        let mut ends = [[0.0; 2]; 2];
        let mut n = 0;
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if (a[2] > z) != (b[2] > z) && n < 2 {
                let s = (z - a[2]) / (b[2] - a[2]);
                ends[n] = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
                n += 1;
            }
        }
        if n == 2 {
            segments.push(ends);
        }
    }
    // A segment is looked up in nine squares at each end.
    work.spend(looked + 18 * segments.len())?;
    // Join segments that share an end, then pieces whose boxes meet: a pin of several solids,
    // or what stands in a hollow, is one.
    let mut groups = sharing_ends(&segments);
    let own = segments.iter().map(|ends| Piece(bounds(ends)));
    let mut out = merged(together(own, &mut groups), work)?;
    // In reading order, so that the result does not depend on the grouping.
    out.sort_by(|a, b| {
        a.0[0][1]
            .total_cmp(&b.0[0][1])
            .then(a.0[0][0].total_cmp(&b.0[0][0]))
    });
    Ok(out)
}

/// Groups of the segments with ends in one square of a grid of [`JOIN`], or in two that touch.
fn sharing_ends(segments: &[[[f64; 2]; 2]]) -> Sets {
    let mut groups = Sets::new(segments.len());
    let mut squares: Vec<([i64; 2], usize)> = (segments.iter().enumerate())
        .flat_map(|(i, ends)| ends.map(|p| (p.map(|v| (v / JOIN).round() as i64), i)))
        .collect();
    squares.sort_unstable();
    // One segment stands for all in a square.
    squares.dedup_by(|(b, j), (a, i)| {
        let same = a == b;
        if same {
            groups.join(*i, *j);
        }
        same
    });
    // Each square joins the one above it and the three beside those in the next column.
    let mut beside = 0;
    for (n, &([x, y], i)) in squares.iter().enumerate() {
        if let Some((_, j)) = squares.get(n + 1).filter(|(s, _)| *s == [x, y + 1]) {
            groups.join(i, *j);
        }
        while squares
            .get(beside)
            .is_some_and(|(s, _)| *s < [x + 1, y - 1])
        {
            beside += 1;
        }
        for (_, j) in (squares.iter().skip(beside)).take_while(|(s, _)| *s <= [x + 1, y + 1]) {
            groups.join(i, *j);
        }
    }
    groups
}

/// One piece for each group, in the order of their first members.
fn together(pieces: impl IntoIterator<Item = Piece>, groups: &mut Sets) -> Vec<Piece> {
    let mut place = Vec::new();
    let mut out: Vec<Piece> = Vec::new();
    for (i, p) in pieces.into_iter().enumerate() {
        let first = groups.find(i);
        if first == i {
            place.push(out.len());
            out.push(p);
        } else {
            place.push(place[first]);
            out[place[first]].join(&p);
        }
    }
    out
}

/// The pieces with those joined whose boxes meet, until none do.
fn merged(mut pieces: Vec<Piece>, work: &mut Work) -> Result<Vec<Piece>, ModelError> {
    loop {
        // From left to right, against those that reach as far.
        pieces.sort_by(|a, b| a.0[0][0].total_cmp(&b.0[0][0]));
        let mut groups = Sets::new(pieces.len());
        let mut open: Vec<usize> = Vec::new();
        let mut joined = false;
        for (i, p) in pieces.iter().enumerate() {
            open.retain(|&j| pieces[j].0[1][0] + JOIN >= p.0[0][0]);
            work.spend(open.len() + 1)?;
            for &j in &open {
                if pieces[j].meets(p) {
                    groups.join(i, j);
                    joined = true;
                }
            }
            open.push(i);
        }
        if !joined {
            return Ok(pieces);
        }
        pieces = together(pieces, &mut groups);
    }
}

#[cfg(feature = "models")]
pub use crate::faceted::{plain_model, to_step};
#[cfg(feature = "step")]
pub(crate) use file::converted;
#[cfg(feature = "models")]
pub use file::{CONVERTED, LEFT_OUT, ModelFile, place, place_on_board, triangles};
#[cfg(feature = "models")]
pub(crate) use file::{known, plain_name};

#[cfg(feature = "models")]
mod file {
    use std::borrow::Cow;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use ecad_model::Diagnostic;
    use ecad_model::board::{Board, Model3d, ModelFormat, ModelSource};
    use ecad_model::geometry::{Point3, mm};
    use pcb_scene3d::archive::unpack;
    use pcb_scene3d::gzip::MAX_INFLATED;
    use pcb_scene3d::loaders::{
        ModelError as ModelError3d, model_format, read_bytes, sniff_format,
    };
    use pcb_scene3d::mesh::Mesh;
    use pcb_scene3d::refine::{self, Area, Choices, FinishKind, Pieces, RefineError, Survey};

    use super::{
        Fit, Footprint, MAX_WORK, ModelError, ModelReason, Triangle, Work, possible, search,
    };
    use crate::area::joined;
    use crate::component::ecad::shown;
    use crate::component::{Finish, NamedMesh, View};
    use crate::solid::{Material, hex};
    use crate::spec::{Color, ModelArea, SuppliedModel};

    type Colors = BTreeMap<String, Color>;

    /// How many parts an error names.
    const MAX_LISTED: usize = 40;

    /// What a STEP file was made from, and what it has.
    pub const CONVERTED: &str = "footprint.model.converted";
    /// What a model file shows and the STEP file made from it does not have.
    pub const LEFT_OUT: &str = "footprint.model.left-out";

    /// Whether only the `step` feature reads a file. An IGES file becomes a STEP file.
    #[cfg(not(feature = "step"))]
    fn needs_step(format: ModelFormat) -> bool {
        matches!(format, ModelFormat::Step | ModelFormat::Iges)
    }

    /// Such files take the `step` feature: says so instead of calling the file broken.
    #[cfg(not(feature = "step"))]
    fn no_step(name: &str) -> ModelError {
        ModelError::new(
            ModelReason::FormatNotBuilt,
            format!("{name}: this build reads no STEP or IGES models (feature `step`)"),
        )
    }

    impl From<ModelArea> for Area {
        fn from(area: ModelArea) -> Self {
            Self {
                name: area.name,
                pieces: area.pieces,
                finish: area.finish,
            }
        }
    }

    impl From<Area> for ModelArea {
        fn from(area: Area) -> Self {
            Self {
                name: area.name,
                pieces: area.pieces,
                finish: area.finish,
            }
        }
    }

    impl SuppliedModel {
        /// What it does to the file besides [`Self::colors`].
        pub fn choices(&self) -> Choices {
            Choices {
                finishes: self.finishes.clone().unwrap_or_default(),
                remove: self.remove_marks.clone().unwrap_or_default(),
                areas: self
                    .areas
                    .iter()
                    .flatten()
                    .cloned()
                    .map(Area::from)
                    .collect(),
            }
        }

        /// What a survey recommends for this model. A colour from [`Self::colors`] was chosen on
        /// purpose, so it becomes a metal but not another plastic.
        pub fn recommended(&self, survey: &Survey) -> Choices {
            let mut all = survey.recommended();
            let chosen = self.colors.values().filter_map(Color::rgba);
            let chosen: BTreeSet<String> = chosen.map(hex).collect();
            all.finishes.retain(|key, id| {
                let is_metal = refine::finish(id).is_some_and(|f| f.kind == FinishKind::Metal);
                is_metal || !chosen.contains(key)
            });
            all
        }

        /// Takes over what [`Self::recommended`] gives, where the spec says nothing itself.
        pub fn recommend(&mut self, survey: &Survey) {
            let Choices {
                finishes, remove, ..
            } = self.recommended(survey);
            self.finishes.get_or_insert(finishes);
            self.remove_marks.get_or_insert(remove);
        }
    }

    /// What a file looks like in the colours and finishes of a spec.
    #[derive(Debug, Clone)]
    struct Colored {
        colors: Colors,
        choices: Choices,
        data: Arc<[u8]>,
        /// The colour of each part, when it got one.
        #[cfg(feature = "step")]
        parts: Vec<Option<crate::solid::Rgba>>,
    }

    /// Reads the triangles of a VRML or STL file, or with the `step` feature a STEP or IGES file, in
    /// millimetres.
    ///
    /// # Errors
    /// When the file does not read as a model.
    pub fn triangles(name: &str, bytes: &[u8]) -> Result<Vec<Triangle>, ModelError> {
        let bytes = unpack(bytes, MAX_INFLATED).map_err(|why| unreadable(name, &why))?;
        let format = match model_format(name) {
            ModelFormat::Unknown => sniff_format(&bytes),
            format => format,
        };
        #[cfg(not(feature = "step"))]
        if needs_step(format) {
            return Err(no_step(name));
        }
        let model = read_bytes(&bytes, format).map_err(|why| unreadable(name, &why))?;
        Ok(of_meshes(&model.meshes))
    }

    fn of_meshes<'a>(meshes: impl IntoIterator<Item = &'a Mesh>) -> Vec<Triangle> {
        let mut out = Vec::new();
        for mesh in meshes {
            let at = |i: u32| mesh.positions[i as usize].map(f64::from);
            out.extend(mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(at)));
        }
        out
    }

    /// Places a supplied model file on a footprint: as the spec says, and by
    /// [`fit`](super::fit) for what it leaves out. Without lands, missing rotations and offsets
    /// default to zero. The file is embedded as it is, unpacked when it was compressed
    /// (`.stpz`, `.wrz`) and as STEP when it is an IGES file (`.igs`, `.iges`), with the spec's colours and finishes written into it and without the marks
    /// that it removes. [`ModelFile::place`] does the
    /// same several times without reading the file again, and [`ModelFile::notes`] says what the conversion of an
    /// IGES file left out.
    ///
    /// # Errors
    /// When the file does not read, does not fit and the spec gives no placement, or lacks the
    /// parts the spec colours.
    pub fn place(
        spec: &SuppliedModel,
        bytes: &[u8],
        footprint: &Footprint,
    ) -> Result<(Model3d, Option<Fit>), ModelError> {
        ModelFile::new(&spec.file, bytes).place(spec, footprint)
    }

    /// Like [`place`], on a footprint that a library reader gave, as [`fit_board`](super::fit_board)
    /// does. [`ModelFile::notes`] says what the conversion of an IGES file left out.
    ///
    /// # Errors
    /// As [`place`].
    pub fn place_on_board(
        spec: &SuppliedModel,
        bytes: &[u8],
        board: &Board,
    ) -> Result<(Model3d, Option<Fit>), ModelError> {
        ModelFile::new(&spec.file, bytes).place_on_board(spec, board)
    }

    /// A supplied model file that remembers what was read from it, since a manufacturer's STEP
    /// file can take seconds.
    #[derive(Debug, Clone)]
    pub struct ModelFile {
        name: String,
        format: ModelFormat,
        bytes: Arc<[u8]>,
        triangles: Option<Vec<Triangle>>,
        /// The parts of a STEP file.
        #[cfg(feature = "step")]
        solids: Option<Vec<pcb_scene3d::step::StepPart>>,
        /// The file with the last colours.
        colored: Option<Colored>,
        notes: Vec<Diagnostic>,
        /// How often the file was read.
        #[cfg(test)]
        pub(super) reads: usize,
    }

    fn unreadable(name: &str, why: &ModelError3d) -> ModelError {
        ModelError::new(
            ModelReason::Unreadable,
            format!("{name} is not a STEP, IGES, VRML or STL model: {why}"),
        )
    }

    /// The STEP reader gathers all uses of one solid into one mesh. For picking a generated
    /// pin, separate those uses again. Faces have their own vertices even on a common edge.
    #[cfg(feature = "step")]
    fn separate_pins(mesh: &Mesh) -> Vec<Mesh> {
        use std::collections::HashMap;

        use ecad_model::sets::Sets;

        let triangles = mesh.indices.as_chunks::<3>().0;
        let mut count = triangles.len();
        let mut joined = Sets::new(count);
        let mut at = HashMap::new();
        for (i, t) in triangles.iter().enumerate() {
            for &v in t {
                let point = mesh.positions[v as usize].map(|x| mm(f64::from(x)));
                if let Some(other) = at.insert(point, i)
                    && joined.join(other, i)
                {
                    count -= 1;
                }
            }
        }
        drop(at);
        // A repeated mesh has the same triangles at every placement. Keep it together
        // if the triangles do not tell the placements apart.
        let most = crate::validate::MAX_PINS.max(crate::validate::MAX_ROWS.pow(2));
        if !(2..=most).contains(&count) || !triangles.len().is_multiple_of(count) {
            return Vec::new();
        }
        let mut pins = BTreeMap::<_, Mesh>::new();
        for (i, t) in triangles.iter().enumerate() {
            let pin = pins.entry(joined.find(i)).or_default();
            for &v in t {
                pin.indices.push(pin.positions.len() as u32);
                pin.positions.push(mesh.positions[v as usize]);
                pin.normals.push(mesh.normals[v as usize]);
            }
        }
        let size = triangles.len() / count;
        if pins.values().any(|p| p.triangle_count() != size) {
            return Vec::new();
        }
        pins.into_values().collect()
    }

    /// The meshes of a file, each with whether the file says that it is metal, as the parts that they
    /// are on the footprint.
    fn drawn<'a>(
        meshes: impl Iterator<Item = (Cow<'a, Mesh>, bool)>,
        parts: &[crate::parts::Part],
    ) -> View {
        let mut out = Vec::with_capacity(parts.len());
        for ((mesh, metal), part) in meshes.zip(parts) {
            let contact = match part.pads.as_slice() {
                [number] => Some(number.clone()),
                _ => None,
            };
            let Some((lo, hi)) = mesh.bounds() else {
                continue;
            };
            let mesh = mesh.into_owned();
            out.push(NamedMesh {
                name: part.id.clone(),
                role: None,
                finish: Finish {
                    slot: usize::from(contact.is_some()),
                    color: part.color.unwrap_or([0.7, 0.7, 0.7, 1.0]),
                },
                material: (metal || contact.is_some()).then_some(Material::Metal),
                plating: None,
                contact,
                mesh: crate::solid::Mesh {
                    positions: mesh.positions,
                    normals: mesh.normals,
                    indices: mesh.indices,
                },
                bounds: [lo, hi].map(|p| p.map(f64::from)),
            });
        }
        View {
            bounds: joined(out.iter().map(|m| m.bounds)),
            meshes: out,
        }
    }

    /// The STEP file made of an IGES file, and what to say about it.
    #[cfg(feature = "step")]
    pub(crate) fn converted(
        name: &str,
        bytes: &[u8],
    ) -> Result<(String, Vec<Diagnostic>), ModelError3d> {
        let made = pcb_scene3d::iges::to_step(bytes)?;
        let count = |n: usize, what: &str| match n {
            0 => None,
            1 => Some(format!("1 {what}")),
            _ => Some(format!("{n} {what}s")),
        };
        let has = [
            count(made.solids, "solid"),
            count(made.sheets, "open surface"),
        ];
        let has = has.into_iter().flatten().collect::<Vec<_>>().join(" and ");
        let message = format!("{name}: converted from IGES to STEP, {has}");
        let mut notes = vec![Diagnostic::info(CONVERTED, message).in_file(name)];
        if !made.left_out.is_empty() {
            let kinds = made
                .left_out
                .iter()
                .map(|l| format!("{} of type {}", l.count, l.kind));
            let kinds = kinds.collect::<Vec<_>>().join(", ");
            let message = format!("{name}: IGES entities that could not be read: {kinds}");
            notes.push(Diagnostic::warning(LEFT_OUT, message).in_file(name));
        }
        Ok((made.step, notes))
    }

    /// The name that a file has once it is unpacked. Footprint programs know `.step` and `.stp` only.
    pub(crate) fn plain_name(name: &str) -> Cow<'_, str> {
        let name = match name.rsplit_once('.') {
            Some((inner, end)) if end.eq_ignore_ascii_case("gz") && inner.contains('.') => inner,
            _ => name,
        };
        let step = |end: &str| {
            ["stpz", "stepz", "stpa", "p21"]
                .iter()
                .any(|k| end.eq_ignore_ascii_case(k))
        };
        match name.rsplit_once('.') {
            Some((stem, end)) if step(end) => format!("{stem}.step").into(),
            Some((stem, end)) if ["wrz", "vrml"].iter().any(|k| end.eq_ignore_ascii_case(k)) => {
                format!("{stem}.wrl").into()
            }
            _ => name.into(),
        }
    }

    /// The format of an unpacked file and the name that programs know it by. What the extension does
    /// not tell, as that of a ZIP archive, the contents do.
    pub(crate) fn known(name: &str, bytes: &[u8]) -> (String, ModelFormat) {
        let name = plain_name(name);
        let format = model_format(&name);
        if format != ModelFormat::Unknown {
            return (name.into_owned(), format);
        }
        let format = sniff_format(bytes);
        let end = match format {
            ModelFormat::Step => "step",
            ModelFormat::Iges => "igs",
            ModelFormat::Wrl => "wrl",
            ModelFormat::Stl => "stl",
            _ => return (name.into_owned(), format),
        };
        // `1.27` at the end of a name is no extension.
        let is_end = |end: &str| end.starts_with(|c: char| c.is_ascii_alphabetic());
        let stem = match name.rsplit_once('.') {
            Some((stem, end)) if !stem.is_empty() && is_end(end) => stem,
            _ => &name,
        };
        let inner = plain_name(stem);
        if model_format(&inner) == format {
            return (inner.into_owned(), format);
        }
        (format!("{stem}.{end}"), format)
    }

    impl ModelFile {
        /// A file by its name or path, whose extension tells the format, and its contents, which tell it
        /// where the extension is another one. With the `step`
        /// feature an IGES file is made a STEP file at once, and has the extension of one from then on.
        pub fn new(name: &str, bytes: &[u8]) -> Self {
            let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
            let bytes = unpack(bytes, MAX_INFLATED).map_or_else(|_| Arc::from(bytes), Arc::from);
            let (name, format) = known(name, &bytes);
            // One that does not read stays as it is, and is refused where it is used.
            #[cfg(feature = "step")]
            if format == ModelFormat::Iges
                && let Ok((step, notes)) = converted(&name, &bytes)
            {
                let stem = name
                    .rsplit_once('.')
                    .map_or(name.as_str(), |(stem, _)| stem);
                return Self {
                    notes,
                    ..Self::of(
                        format!("{stem}.step"),
                        ModelFormat::Step,
                        step.into_bytes().into(),
                    )
                };
            }
            Self::of(name, format, bytes)
        }

        fn of(name: String, format: ModelFormat, bytes: Arc<[u8]>) -> Self {
            Self {
                format,
                name,
                bytes,
                triangles: None,
                #[cfg(feature = "step")]
                solids: None,
                colored: None,
                notes: Vec::new(),
                #[cfg(test)]
                reads: 0,
            }
        }

        /// What became of the file when it was opened: that it was converted ([`CONVERTED`]), and what
        /// got lost in that ([`LEFT_OUT`]). Nothing for a file that is used as it is.
        pub fn notes(&self) -> &[Diagnostic] {
            &self.notes
        }

        /// Refuses a file that is no model, before it goes into a library. Without a reader of STEP
        /// files such a file has at least to say that it is one.
        fn check_readable(&mut self) -> Result<(), ModelError> {
            #[cfg(not(feature = "step"))]
            if self.format == ModelFormat::Step {
                if sniff_format(self.bytes.trim_ascii_start()) == ModelFormat::Step {
                    return Ok(());
                }
                return Err(ModelError::new(
                    ModelReason::Unreadable,
                    format!("{} is not a STEP model", self.name),
                ));
            }
            super::check_geometry(self.triangles()?)
        }

        /// Its triangles, read once.
        fn triangles(&mut self) -> Result<&[Triangle], ModelError> {
            let read = match self.triangles.take() {
                Some(read) => read,
                None => self.read_triangles()?,
            };
            Ok(self.triangles.insert(read))
        }

        fn read_triangles(&mut self) -> Result<Vec<Triangle>, ModelError> {
            #[cfg(feature = "step")]
            if self.format == ModelFormat::Step {
                let meshes = self.solids()?.iter().map(|p| &p.mesh);
                return Ok(of_meshes(meshes));
            }
            #[cfg(test)]
            {
                self.reads += 1;
            }
            triangles(&self.name, &self.bytes)
        }

        /// The parts of a STEP file, read once.
        #[cfg(feature = "step")]
        fn solids(&mut self) -> Result<&[pcb_scene3d::step::StepPart], ModelError> {
            let read = if let Some(read) = self.solids.take() {
                read
            } else {
                #[cfg(test)]
                {
                    self.reads += 1;
                }
                crate::parts::read_step(&self.name, self.format, &self.bytes)?
            };
            Ok(self.solids.insert(read))
        }

        #[cfg(feature = "step")]
        fn color(&mut self, colors: &Colors) -> Result<Colored, ModelError> {
            let (name, bytes) = (self.name.clone(), self.bytes.clone());
            let (data, parts) = crate::parts::color_text(&name, &bytes, self.solids()?, colors)?;
            Ok(Colored {
                colors: colors.clone(),
                choices: Choices::default(),
                data: data.into(),
                parts,
            })
        }

        /// The file with the colours, finishes and removals of a spec.
        fn look(&mut self, colors: &Colors, choices: &Choices) -> Result<Colored, ModelError> {
            let mut out = if colors.is_empty() {
                Colored {
                    colors: Colors::new(),
                    choices: Choices::default(),
                    data: self.bytes.clone(),
                    #[cfg(feature = "step")]
                    parts: Vec::new(),
                }
            } else {
                self.color(colors)?
            };
            if choices.is_empty() {
                return Ok(out);
            }
            #[cfg(not(feature = "step"))]
            if needs_step(self.format) {
                return Err(no_step(&self.name));
            }
            let refined = refine::refine(&out.data, self.format, choices);
            out.data = refined.map_err(|e| self.refused(&e, &out.data))?.into();
            out.choices = choices.clone();
            #[cfg(feature = "step")]
            if self.format == ModelFormat::Step && !choices.areas.is_empty() {
                #[cfg(test)]
                {
                    self.reads += 1;
                }
                // A part can have several finishes now: the reader says which one it shows.
                let read = crate::parts::read_step(&self.name, self.format, &out.data)?;
                out.parts = read.iter().map(|p| p.color).collect();
            } else if self.format == ModelFormat::Step {
                let own = self.solids()?;
                out.parts.resize(own.len(), None);
                for (color, part) in out.parts.iter_mut().zip(own) {
                    let key =
                        (color.or(part.color)).map_or_else(|| refine::NO_COLOR.to_owned(), hex);
                    let chosen =
                        (choices.finishes.iter()).find(|(k, _)| k.eq_ignore_ascii_case(&key));
                    if let Some(finish) = chosen.and_then(|(_, id)| refine::finish(id)) {
                        let alpha = color.or(part.color).map_or(1.0, |c| c[3]);
                        let c = finish.color;
                        let [r, g, b] = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0);
                        *color = Some([r, g, b, alpha]);
                    }
                }
            }
            Ok(out)
        }

        /// Says what the file has instead of what a spec names.
        fn refused(&self, e: &RefineError, data: &[u8]) -> ModelError {
            let survey = || refine::survey(data, self.format).ok();
            let has = match e {
                RefineError::NoColor(_) => survey().map(|s| {
                    let keys = s.colors.iter().map(refine::ColorUse::key);
                    keys.collect::<Vec<_>>()
                }),
                RefineError::NoMark(_) => {
                    survey().map(|s| s.marks.into_iter().map(|m| m.id).collect())
                }
                RefineError::NoFinish(_) => {
                    Some((refine::FINISHES.iter()).map(|f| f.id.to_owned()).collect())
                }
                RefineError::NoPiece(_) => refine::pieces(data, self.format).ok().map(|p| {
                    let mut all: Vec<String> = p.parts.into_iter().map(|p| p.id).collect();
                    if all.len() > MAX_LISTED {
                        all.truncate(MAX_LISTED);
                        all.push("…".to_owned());
                    }
                    all.push(format!("and the faces f1 to f{}", p.faces.len()));
                    all
                }),
                _ => None,
            };
            let has = has.map_or_else(String::new, |has| {
                if has.is_empty() {
                    "; it has none".to_owned()
                } else {
                    format!("; there are {}", has.join(", "))
                }
            });
            ModelError::new(ModelReason::Look, format!("{}: {e}{has}", self.name))
        }

        /// Which colours and which writing the model has once the spec's `colors` are in it, with
        /// what it recommends for each: what [`SuppliedModel::finishes`] and
        /// [`SuppliedModel::remove_marks`] can name. Sizes and places are in the frame of the file.
        ///
        /// # Errors
        /// When the file does not read, or lacks the parts the spec colours.
        pub fn survey(&mut self, spec: &SuppliedModel) -> Result<Survey, ModelError> {
            self.ask(spec, refine::survey)
        }

        /// What `read` finds in the file with the spec's `colors` in it.
        fn ask<T>(
            &mut self,
            spec: &SuppliedModel,
            read: impl FnOnce(&[u8], ModelFormat) -> Result<T, RefineError>,
        ) -> Result<T, ModelError> {
            #[cfg(not(feature = "step"))]
            if needs_step(self.format) {
                return Err(no_step(&self.name));
            }
            let (data, format) = self.source(spec)?;
            #[cfg(test)]
            {
                self.reads += 1;
            }
            read(&data, format).map_err(|e| self.refused(&e, &data))
        }

        /// The file as the finishes, areas and removals of `spec` find it: with its `colors` alone.
        ///
        /// # Errors
        /// When the file lacks the parts that the spec colours.
        pub fn source(
            &mut self,
            spec: &SuppliedModel,
        ) -> Result<(Arc<[u8]>, ModelFormat), ModelError> {
            let own = self.look(&spec.colors, &Choices::default())?;
            Ok((own.data, self.format))
        }

        /// The bodies, volumes and faces of the model with the spec's `colors` in it: what
        /// [`SuppliedModel::areas`] can name. They are in the frame of the file.
        ///
        /// # Errors
        /// As [`Self::survey`].
        pub fn pieces(&mut self, spec: &SuppliedModel) -> Result<Pieces, ModelError> {
            self.ask(spec, refine::pieces)
        }

        #[cfg(not(feature = "step"))]
        fn color(&mut self, _: &Colors) -> Result<Colored, ModelError> {
            Err(no_step(&self.name))
        }

        /// The parts of the model that [`ModelFile::place`] put on the footprint, as
        /// `parts::of_supplied` gives them, without reading the file again.
        ///
        /// # Errors
        /// When the file is not a STEP model, or does not read.
        pub fn parts(
            &mut self,
            placed: &Model3d,
            footprint: &Footprint,
        ) -> Result<Vec<crate::parts::Part>, ModelError> {
            #[cfg(not(feature = "step"))]
            {
                // Only the STEP reader uses them.
                let _ = (placed, footprint);
                Err(no_step(&self.name))
            }
            #[cfg(feature = "step")]
            {
                let ModelSource::Embedded { data, .. } = &placed.source else {
                    return Err(ModelError::not_embedded());
                };
                let colored = self.colored.as_ref();
                let colors = colored.filter(|c| Arc::ptr_eq(&c.data, data));
                let colors = colors.map(|c| c.parts.clone());
                if colors.is_none() && !Arc::ptr_eq(&self.bytes, data) {
                    // Another file, or one with colours of an earlier time.
                    return crate::parts::of_supplied(placed, footprint);
                }
                let found = self.solids()?;
                let colors = colors.unwrap_or_default();
                Ok(crate::parts::placed(found, &colors, placed, footprint))
            }
        }

        /// The parts of the model that [`ModelFile::place`] put on the footprint, ready to draw, as
        /// [`component::of_model`](crate::component::of_model) gives them, without reading the file
        /// again where nothing was taken off it.
        ///
        /// # Errors
        /// When the model does not hold its file, or that does not read.
        pub fn view(
            &mut self,
            placed: &Model3d,
            footprint: &Footprint,
        ) -> Result<View, ModelError> {
            let ModelSource::Embedded { name, data } = &placed.source else {
                return Err(ModelError::not_embedded());
            };
            #[cfg(feature = "step")]
            if placed.format == ModelFormat::Step {
                let colored = (self.colored.as_ref())
                    .filter(|c| c.choices.is_empty() && Arc::ptr_eq(&c.data, data));
                let colors = colored.map(|c| c.parts.clone());
                let fresh;
                let found = if colors.is_some() || Arc::ptr_eq(&self.bytes, data) {
                    self.solids()?
                } else {
                    fresh = crate::parts::read_step(name, placed.format, data)?;
                    &fresh
                };
                let colors = colors.unwrap_or_default();
                let assembly = found.iter().any(|p| p.name.starts_with("pin_"))
                    && std::str::from_utf8(data).is_ok_and(|text| {
                        text.contains("'footprint-tools','footprint-tools'")
                            && text.contains("=NEXT_ASSEMBLY_USAGE_OCCURRENCE(")
                    });
                let mut meshes = Vec::with_capacity(found.len());
                for (i, p) in found.iter().enumerate() {
                    if assembly && p.name.starts_with("pin_") {
                        let pins = separate_pins(&p.mesh);
                        if !pins.is_empty() {
                            meshes.extend(pins.into_iter().map(|m| (i, Cow::Owned(m))));
                            continue;
                        }
                    }
                    meshes.push((i, Cow::Borrowed(&p.mesh)));
                }
                let shapes = meshes.iter().map(|(i, mesh)| {
                    let p = &found[*i];
                    let color = colors.get(*i).copied().flatten().or(p.color);
                    let triangles = crate::parts::where_put(placed, mesh);
                    (p.id.clone(), String::new(), color, triangles)
                });
                let parts = crate::parts::describe(shapes.collect(), footprint);
                return Ok(drawn(meshes.into_iter().map(|(_, m)| (m, false)), &parts));
            }
            #[cfg(not(feature = "step"))]
            if placed.format == ModelFormat::Step {
                return Err(no_step(name));
            }
            let mut model =
                read_bytes(data, placed.format).map_err(|why| unreadable(name, &why))?;
            model.meshes.retain(|m| !m.is_empty());
            let meshes = model.meshes;
            let material = |m: &Mesh| model.materials.get(m.material);
            let shapes = (meshes.iter().enumerate()).map(|(i, m)| {
                // An STL file has no colours.
                let color = material(m).filter(|_| placed.format != ModelFormat::Stl);
                let color = color.map(shown);
                let triangles = crate::parts::where_put(placed, m);
                ((i + 1).to_string(), String::new(), color, triangles)
            });
            let parts = crate::parts::describe(shapes.collect(), footprint);
            let meshes = meshes.into_iter().map(|m| {
                let metal = material(&m).is_some_and(|m| m.metallic > 0.5);
                (Cow::Owned(m), metal)
            });
            Ok(drawn(meshes, &parts))
        }

        /// Like [`ModelFile::view`], on a footprint that a library reader gave.
        ///
        /// # Errors
        /// As [`ModelFile::view`].
        pub fn view_on_board(
            &mut self,
            placed: &Model3d,
            board: &Board,
        ) -> Result<View, ModelError> {
            self.view(placed, &crate::edit::outline(board))
        }

        /// Like [`place`], for this file whatever `spec.file` says. With the same colours and
        /// finishes as the last time, the model holds the same allocation of the file's contents.
        ///
        /// # Errors
        /// As [`place`].
        pub fn place(
            &mut self,
            spec: &SuppliedModel,
            footprint: &Footprint,
        ) -> Result<(Model3d, Option<Fit>), ModelError> {
            if let Some(r) = spec.rotation {
                possible("rotation", r)?;
            }
            if let Some(o) = spec.offset {
                possible("offset", o)?;
            }
            let (rotation, offset, found) = match (spec.rotation, spec.offset) {
                (Some(r), Some(o)) => {
                    self.check_readable()?;
                    (r, o, None)
                }
                (rotation, offset) => {
                    let geometry = self.triangles()?;
                    if footprint.lands.is_empty() {
                        // Without electrical contacts the model's own frame is the datum.
                        super::check_geometry(geometry)?;
                        (
                            rotation.unwrap_or_default(),
                            offset.unwrap_or_default(),
                            None,
                        )
                    } else {
                        let (found, _) =
                            search(geometry, footprint, rotation, &mut Work(MAX_WORK))?;
                        (found.rotation, offset.unwrap_or(found.offset), Some(found))
                    }
                }
            };
            let choices = spec.choices();
            let data = if spec.colors.is_empty() && choices.is_empty() {
                self.bytes.clone()
            } else {
                let colored = match self.colored.take() {
                    Some(last) if last.colors == spec.colors && last.choices == choices => last,
                    _ => self.look(&spec.colors, &choices)?,
                };
                self.colored.insert(colored).data.clone()
            };
            let model = Model3d {
                rotation,
                offset: Point3 {
                    x: mm(offset[0]),
                    y: mm(offset[1]),
                    z: mm(offset[2]),
                },
                ..Model3d::embedded(&self.name, self.format, data)
            };
            Ok((model, found))
        }

        /// Like [`ModelFile::place`], on a footprint that a library reader gave, as
        /// [`fit_board`](super::fit_board) does.
        ///
        /// # Errors
        /// As [`place`].
        pub fn place_on_board(
            &mut self,
            spec: &SuppliedModel,
            board: &Board,
        ) -> Result<(Model3d, Option<Fit>), ModelError> {
            self.place(spec, &crate::edit::outline(board))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FP-SUP-1.4: a manufacturer's file can take seconds, so it is read once for its place, its
    /// colours and its parts.
    #[cfg(feature = "step")]
    #[test]
    fn a_step_file_is_read_once() {
        use crate::spec::{Color, SuppliedModel};
        use crate::{Pick, Spec, export, generate, parts};
        use std::collections::BTreeMap;

        let spec = Spec::from_toml("jedec = 'SOT-23'").expect("a spec");
        let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
        let step = export::step::write_flat(&made.model, &export::step::StepInfo::default());
        let mut file = ModelFile::new("a.step", step.as_bytes());
        let mut own = SuppliedModel {
            file: "a.step".into(),
            ..SuppliedModel::default()
        };
        let (plain, fit) = file.place(&own, &made.footprint).expect("fits");
        assert_eq!(fit.map(|f| f.matched), Some(3));
        let list = file.parts(&plain, &made.footprint).expect("has parts");
        assert_eq!(
            list,
            parts::of_supplied(&plain, &made.footprint).expect("parts")
        );
        let pin = list.iter().find(|p| p.pads == ["2"]).expect("pin 2");
        let red = Color::Hex("#ff0000".into());
        own.colors = BTreeMap::from([(pin.id.clone(), red)]);
        let (colored, _) = file.place(&own, &made.footprint).expect("fits");
        let list = file.parts(&colored, &made.footprint).expect("has parts");
        let again = parts::of_supplied(&colored, &made.footprint).expect("parts");
        assert_eq!(list, again);
        let red = list
            .iter()
            .filter(|p| p.color == Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(red.count(), 1);
        // The model of an earlier call has its own colours.
        assert_eq!(
            file.parts(&plain, &made.footprint).expect("has parts"),
            parts::of_supplied(&plain, &made.footprint).expect("parts")
        );
        assert_eq!(file.reads, 1);
    }

    fn pegs(points: impl IntoIterator<Item = [f64; 2]>, diameter: f64) -> Footprint {
        let mut footprint = crate::edit::outline(&Board::default());
        footprint.holes = points
            .into_iter()
            .map(|at| crate::spec::MountingHole {
                at,
                diameter,
                ..crate::spec::MountingHole::default()
            })
            .collect();
        footprint
    }

    /// A model that takes too many steps ends in an error that says what to do.
    #[test]
    fn a_search_has_an_end() {
        let site = pegs([[0.0; 2]], 1.0);
        let t = vec![[[0.0; 3], [0.1, 0.0, 1.0], [0.0, 0.1, 1.0]]; 100];
        let e = search(&t, &site, None, &mut Work(10_000)).expect_err("ends");
        assert!(e.to_string().contains("rotation and offset"), "{e}");
        let e = search(&t, &site, None, &mut Work(MAX_WORK)).expect_err("fits nothing");
        assert!(e.to_string().contains("do not match"), "{e}");
    }

    /// Boxes that only meet once others are joined are joined too.
    #[test]
    fn pieces_join_until_none_meet() {
        let piece = |x: f64, y: f64, w: f64, h: f64| Piece([[x, y], [x + w, y + h]]);
        let pieces = vec![
            piece(0.0, 0.0, 1.0, 1.0),
            piece(5.0, 5.0, 1.0, 1.0),
            // Joins the first two; only their box takes in the next.
            piece(0.9, 0.9, 4.2, 4.2),
            piece(5.5, 0.1, 0.1, 0.1),
            piece(9.0, 0.0, 1.0, 1.0),
        ];
        let out = merged(pieces, &mut Work(1_000)).expect("few steps");
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].is(&piece(0.0, 0.0, 6.0, 6.0)), "{out:?}");
    }

    /// An upright square bar from `z` to `top`: its sides, at `levels` heights.
    fn bar(at: [f64; 2], half: f64, z: f64, top: f64, levels: usize) -> Vec<Triangle> {
        let corner = |k: usize, z: f64| {
            let (x, y) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
            [at[0] + x * half, at[1] + y * half, z]
        };
        let height = |l: usize| z + (top - z) * l as f64 / levels as f64;
        (0..levels)
            .flat_map(|l| (0..4).map(move |k| (l, k)))
            .flat_map(|(l, k)| {
                let (a, b) = (height(l), height(l + 1));
                let (p, q) = (corner(k, a), corner(k + 1, a));
                let (r, s) = (corner(k + 1, b), corner(k, b));
                [[p, q, r], [p, r, s]]
            })
            .collect()
    }

    /// The steps for a grid of `n` by `n` pins and a body.
    fn grid(n: usize, levels: usize) -> u64 {
        let at = |i: usize| (i as f64 - (n as f64 - 1.0) / 2.0) * 1.27;
        let pins: Vec<[f64; 2]> = (0..n * n).map(|i| [at(i % n), at(i / n)]).collect();
        let mut t: Vec<Triangle> = (pins.iter())
            .flat_map(|p| bar(*p, 0.2, -3.0, 0.0, levels))
            .collect();
        t.extend(bar([0.0; 2], n as f64, 0.0, 2.0, 1));
        let holes = Holes::new(&pegs(pins, 0.6));
        let mut work = Work(MAX_WORK);
        let m = follow(&t, &heights(&t), &holes, false, &mut work).expect("few steps");
        let m = m.expect("fits");
        assert_eq!((m.count, m.seat), (n * n, 0.0));
        MAX_WORK - work.0
    }

    #[test]
    fn segments_with_ends_in_squares_that_touch_are_together() {
        // The middle of a square, `x` and `y` squares from the origin.
        let at = |x: i32, y: i32| [f64::from(x) * JOIN, f64::from(y) * JOIN];
        let far = |i: i32| at(1000 * (i + 1), 0);
        for (x, y) in (-2..=2).flat_map(|x| (-2..=2).map(move |y| (x, y))) {
            let segments = [[far(0), at(0, 0)], [far(1), far(2)], [at(x, y), far(3)]];
            let mut groups = sharing_ends(&segments);
            let together = x.abs() < 2 && y.abs() < 2;
            assert_eq!(groups.find(2), if together { 0 } else { 2 }, "{x} {y}");
            assert_eq!(groups.find(1), 1);
        }
    }

    /// FP-SUP-2.6: the low edge alone is not enough to tell which contacts cross a row.
    #[test]
    fn a_long_contact_can_start_several_rows_below_its_land() {
        let pieces = [
            Piece([[0.0, 0.0], [2.0, 10.0]]),
            Piece([[3.0, 1.0], [4.0, 2.0]]),
            Piece([[3.0, 3.0], [4.0, 4.0]]),
        ];
        let lands = pieces.map(|piece| {
            let [x, y] = piece.center();
            Area {
                number: "1",
                at: [x, y],
                bounds: [[x - 0.5, y - 0.5], [x + 0.5, y + 0.5]],
            }
        });
        let mut work = Work(MAX_WORK);
        let fit = contact_fit(&pieces, &lands, [0.0; 2], &mut work).expect("few steps");
        assert_eq!(fit, Some((0.0, 1.0)));
        // A shifted contact on the edge still counts, but not one beyond it.
        assert_eq!(
            contact_fit(&pieces, &lands, [0.5, 0.0], &mut work).unwrap(),
            Some((0.5, 2.0 / 3.0))
        );
        assert_eq!(
            contact_fit(&pieces, &lands, [0.51, 0.0], &mut work).unwrap(),
            None
        );
        assert_eq!(
            contact_fit(&pieces, &lands[1..], [0.0; 2], &mut work).unwrap(),
            None
        );
    }

    /// Every pin against every hole and every other hole would be 1e9 steps for 1024 pins, and
    /// every triangle at every height 9e7 for 1000 heights.
    #[test]
    fn dense_models_take_few_steps() {
        let steps = grid(32, 2);
        assert!(steps < 1_500_000, "{steps}");
        let steps = grid(3, 1000);
        assert!(steps < 5_000_000, "{steps}");
        // Each of 10,000 loose triangles is a piece: 1e8 steps each against each.
        let loose: Vec<Triangle> = (0..10_000)
            .map(|i| {
                let (x, y) = (f64::from(i % 100) * 0.1, f64::from(i / 100) * 0.1);
                [[x, y, 0.0], [x + 0.03, y, 0.05], [x, y + 0.03, 0.05]]
            })
            .collect();
        let mut work = Work(MAX_WORK);
        let pieces = cut(&loose, 0.025, &mut work).expect("few steps");
        assert_eq!(pieces.len(), 10_000);
        let steps = MAX_WORK - work.0;
        assert!(steps < 3_000_000, "{steps}");
        // 10,000 surface contacts on a grid need only nearby rows, not 100 million checks.
        let lands: Vec<_> = pieces
            .iter()
            .map(|p| Area {
                number: "1",
                at: p.center(),
                bounds: p.0,
            })
            .collect();
        let mut work = Work(1_100_000);
        let fit = contact_fit(&pieces, &lands, [0.0; 2], &mut work).expect("few steps");
        assert_eq!(fit, Some((0.0, 1.0)));
    }
}
