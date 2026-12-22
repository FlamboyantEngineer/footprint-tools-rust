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
//! files. A `ModelFile` keeps what it read, to place one file several times.

use std::collections::HashMap;

use crate::Error;
use crate::footprint::Footprint;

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

/// How far coplanar contacts may lie apart.
pub(crate) const COPLANARITY: f64 = 0.1;
/// How far pins and pegs may stand off the centres of their holes, which leave about this much
/// room around them.
const CLEARANCE: f64 = 0.25;
/// Heights closer than this are one level.
const LEVEL: f64 = 1e-3;
/// Points of a cut closer than this belong together.
pub(crate) const JOIN: f64 = 0.01;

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
) -> Result<Fit, Error> {
    if triangles.iter().flatten().flatten().any(|v| !v.is_finite()) || triangles.is_empty() {
        return Err(Error::Invalid("the 3D model has no geometry".into()));
    }
    let holes: Vec<Target> = (footprint.lands.iter())
        .filter_map(|l| Some(Target::round(l.center, l.drill?, true)))
        .chain((footprint.holes.iter()).map(|h| Target::round(h.at, h.diameter, false)))
        .collect();
    let through = holes.iter().any(|t| t.contact);
    let lands: Vec<Target> = (footprint.lands.iter())
        .map(|l| Target {
            at: l.center,
            bounds: l.bounds(),
            contact: true,
        })
        .collect();
    let turns = rotation.map_or_else(quarter_turns, |r| vec![r]);
    let mut best: Option<Fit> = None;
    for rotation in turns {
        let turned: Vec<Triangle> = triangles.iter().map(|t| turn(t, rotation)).collect();
        let found = if through {
            in_holes(&turned, &holes)
        } else {
            on_lands(&turned, &lands, &holes)
        };
        let Some(m) = found else { continue };
        let fit = Fit {
            rotation,
            offset: [m.shift[0], m.shift[1], -m.seat],
            matched: m.count,
            error: m.error,
            alternatives: 0,
        };
        best = Some(match best {
            None => fit,
            Some(b) if fit.matched == b.matched && (fit.error - b.error).abs() < JOIN => Fit {
                alternatives: b.alternatives + 1,
                ..b
            },
            Some(b) if (b.matched, fit.error) < (fit.matched, b.error) => fit,
            Some(b) if fit.matched > b.matched => fit,
            Some(b) => b,
        });
    }
    best.ok_or_else(|| {
        Error::Invalid(format!(
            "the 3D model's contacts do not match the footprint's {} in any quarter turn; \
             give its rotation and offset",
            if through { "holes" } else { "lands" }
        ))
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

fn turn(t: &Triangle, rotation: [f64; 3]) -> Triangle {
    let turn = Turn::new(rotation);
    t.map(|p| turn.apply(p))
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

/// How far what stands on each land, or in its hole, is from the land's centre, for a model
/// already in place; `None` where nothing does. The model is cut just below the seating plane
/// at height 0 for drilled lands, and within the coplanarity above `lowest` for the others.
pub(crate) fn standing(
    triangles: &[Triangle],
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
        let pieces = cut(triangles, z);
        for (i, land) in footprint.lands.iter().enumerate() {
            if !wanted(i) || out[i].is_some() {
                continue;
            }
            let [lo, hi] = land.bounds();
            out[i] = (pieces.iter().map(Piece::center))
                .filter(|c| (0..2).all(|k| (lo[k]..=hi[k]).contains(&c[k])))
                .map(|c| distance(c, land.center))
                .min_by(f64::total_cmp);
        }
    }
    out
}

/// A hole or a land a contact goes to.
struct Target {
    at: [f64; 2],
    bounds: [[f64; 2]; 2],
    /// Whether a contact must be there; a peg may be missing.
    contact: bool,
}

impl Target {
    fn round(at: [f64; 2], diameter: f64, contact: bool) -> Self {
        let r = diameter / 2.0;
        Self {
            at,
            bounds: [[at[0] - r, at[1] - r], [at[0] + r, at[1] + r]],
            contact,
        }
    }

    /// Whether the middle of a piece is in this hole after the shift.
    fn takes(&self, piece: &Piece, shift: [f64; 2]) -> bool {
        let c = piece.center();
        let r = (self.bounds[1][0] - self.bounds[0][0]) / 2.0;
        distance([c[0] + shift[0], c[1] + shift[1]], self.at) <= r
    }

    /// Whether the whole of a piece goes into this hole.
    fn holds(&self, piece: &Piece, shift: [f64; 2]) -> bool {
        let wide = (0..2).map(|k| piece.0[1][k] - piece.0[0][k]);
        let room = self.bounds[1][0] - self.bounds[0][0];
        self.takes(piece, shift) && wide.fold(0.0, f64::max) <= room
    }
}

struct Match {
    shift: [f64; 2],
    seat: f64,
    count: usize,
    error: f64,
}

/// Bounds of one closed piece of a cut.
#[derive(Clone, Copy)]
struct Piece([[f64; 2]; 2]);

impl Piece {
    fn center(&self) -> [f64; 2] {
        let [lo, hi] = self.0;
        [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])]
    }

    fn meets(&self, other: &Piece) -> bool {
        let ([a, b], [c, d]) = (self.0, other.0);
        (0..2).all(|k| a[k] <= d[k] + JOIN && c[k] <= b[k] + JOIN)
    }

    fn join(&mut self, other: &Piece) {
        for k in 0..2 {
            self.0[0][k] = self.0[0][k].min(other.0[0][k]);
            self.0[1][k] = self.0[1][k].max(other.0[1][k]);
        }
    }
}

/// Follows pins and pegs up from their tips for as long as every piece of the cut stands in a
/// hole. Pins are straight where they enter the body, so the highest cut that shows the most of
/// them gives the position, whatever retention kinks they have below. What stands in no hole
/// begins at the seat, and so does a shoulder that is too wide for its hole.
fn follow(triangles: &[Triangle], holes: &[Target]) -> Option<Match> {
    let heights = heights(triangles);
    let mut best: Option<Match> = None;
    let mut seat = None;
    let mut fitted = false;
    let mut shoulder = None;
    for w in heights.windows(2) {
        let pieces = cut(triangles, f64::midpoint(w[0], w[1]));
        let Some((shift, error)) = align(&pieces, holes) else {
            if pieces.is_empty() {
                continue;
            }
            seat = Some(w[0]);
            break;
        };
        if pieces
            .iter()
            .all(|p| holes.iter().any(|h| h.holds(p, shift)))
        {
            fitted = true;
            shoulder = None;
        } else if fitted {
            shoulder = shoulder.or(Some(w[0]));
        }
        if best.as_ref().is_none_or(|b| pieces.len() >= b.count) {
            best = Some(Match {
                shift,
                seat: 0.0,
                count: pieces.len(),
                error,
            });
        }
    }
    let best = best?;
    (best.error <= CLEARANCE).then_some(Match {
        seat: shoulder.or(seat)?,
        ..best
    })
}

/// Sets the pins of a through-hole part into the holes. Every contact is there, and pegs come on
/// top of them.
fn in_holes(triangles: &[Triangle], holes: &[Target]) -> Option<Match> {
    let needed = holes.iter().filter(|h| h.contact).count();
    follow(triangles, holes).filter(|m| m.count >= needed)
}

/// Sets a surface part on the lands: by its pegs when it has some that go into the holes, or
/// centred as a whole.
fn on_lands(triangles: &[Triangle], lands: &[Target], holes: &[Target]) -> Option<Match> {
    (follow(triangles, holes))
        .and_then(|pegs| stand(triangles, lands, Some((&pegs, holes))))
        .or_else(|| stand(triangles, lands, None))
}

/// Sets the contacts of a surface part on the lands: those at the seat of its pegs, where those
/// put them, or without pegs the lowest ones. Contacts are not all equally low, so the first cut
/// within the coplanarity that has one on every land counts.
fn stand(
    triangles: &[Triangle],
    lands: &[Target],
    pegs: Option<(&Match, &[Target])>,
) -> Option<Match> {
    let heights = heights(triangles);
    let seat = pegs.map_or(*heights.first()?, |(p, _)| p.seat);
    let low: Vec<Triangle> = (triangles.iter().copied())
        .filter(|t| t.iter().any(|p| p[2] <= seat + 2.0 * COPLANARITY))
        .collect();
    (heights.windows(2))
        .skip_while(|w| w[0] < seat)
        .take_while(|w| w[0] <= seat + COPLANARITY)
        .find_map(|w| {
            let level = w[0] + ((w[1] - w[0]) / 2.0).min(COPLANARITY);
            let mut pieces = cut(&low, level);
            let shift = match pegs {
                Some((pegs, holes)) => {
                    pieces.retain(|p| !holes.iter().any(|h| h.takes(p, pegs.shift)));
                    pegs.shift
                }
                None => centred(&pieces, lands)?,
            };
            let error = cover(&pieces, lands, shift)?;
            Some(Match {
                shift,
                seat,
                count: pieces.len() + pegs.map_or(0, |(p, _)| p.count),
                error: pegs.map_or(error, |(p, _)| p.error.max(error)),
            })
        })
}

/// The shift that centres the pieces on the lands.
fn centred(pieces: &[Piece], lands: &[Target]) -> Option<[f64; 2]> {
    let all = |pieces: &mut dyn Iterator<Item = Piece>| {
        pieces.reduce(|mut a, b| {
            a.join(&b);
            a
        })
    };
    let from = all(&mut pieces.iter().copied())?.center();
    let to = all(&mut lands.iter().map(|l| Piece(l.bounds)))?.center();
    Some([to[0] - from[0], to[1] - from[1]])
}

/// The largest distance between a land and what stands on it after the shift, with every piece
/// on a land and every land taken.
fn cover(pieces: &[Piece], lands: &[Target], shift: [f64; 2]) -> Option<f64> {
    let mut covered = vec![false; lands.len()];
    let mut error = 0.0_f64;
    for p in pieces {
        let c = p.center();
        let c = [c[0] + shift[0], c[1] + shift[1]];
        let i = (lands.iter())
            .position(|l| (0..2).all(|k| (l.bounds[0][k]..=l.bounds[1][k]).contains(&c[k])))?;
        covered[i] = true;
        error = error.max(distance(c, lands[i].at));
    }
    covered.iter().all(|c| *c).then_some(error)
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The shift that puts every piece into a hole of its own, and the largest distance left.
fn align(pieces: &[Piece], holes: &[Target]) -> Option<([f64; 2], f64)> {
    let first = pieces.first()?.center();
    if pieces.len() > holes.len() {
        return None;
    }
    let mut best: Option<([f64; 2], f64)> = None;
    for start in holes {
        let shift = [start.at[0] - first[0], start.at[1] - first[1]];
        let mut free: Vec<&Target> = holes.iter().collect();
        let mut sum = [0.0; 2];
        let mut gaps = Vec::with_capacity(pieces.len());
        for p in pieces {
            let c = p.center();
            let c = [c[0] + shift[0], c[1] + shift[1]];
            let near = (0..free.len())
                .min_by(|a, b| distance(free[*a].at, c).total_cmp(&distance(free[*b].at, c)));
            let Some(i) = near else { break };
            let hole = free.swap_remove(i);
            let gap = [hole.at[0] - c[0], hole.at[1] - c[1]];
            let width = hole.bounds[1][0] - hole.bounds[0][0];
            // Twice the reach: the first piece may itself sit off its hole's centre.
            if gap[0].hypot(gap[1]) > width || (0..2).any(|k| p.0[1][k] - p.0[0][k] > 1.2 * width) {
                break;
            }
            sum = [sum[0] + gap[0], sum[1] + gap[1]];
            gaps.push((gap, width));
        }
        if gaps.len() < pieces.len() {
            continue;
        }
        let mean = sum.map(|s| s / gaps.len() as f64);
        let left = |g: [f64; 2]| distance(g, mean);
        if gaps.iter().any(|(g, width)| left(*g) > width / 2.0) {
            continue;
        }
        let error = gaps.iter().map(|(g, _)| left(*g)).fold(0.0, f64::max);
        if best.is_none_or(|(_, e)| error < e) {
            best = Some(([shift[0] + mean[0], shift[1] + mean[1]], error));
        }
    }
    best
}

/// The distinct heights of the vertices, from the lowest.
fn heights(triangles: &[Triangle]) -> Vec<f64> {
    let mut z: Vec<f64> = triangles.iter().flatten().map(|p| p[2]).collect();
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| *a - *b < LEVEL);
    z
}

/// The segment that stands for the group of segment `i`.
fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// The pieces of the model cut at height `z`.
fn cut(triangles: &[Triangle], z: f64) -> Vec<Piece> {
    let mut segments: Vec<[[f64; 2]; 2]> = Vec::new();
    for t in triangles {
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
    // Join segments that share an end, then pieces whose boxes meet: a pin of several solids,
    // or what stands in a hollow, is one.
    let mut group: Vec<usize> = (0..segments.len()).collect();
    let mut cells: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        for p in s {
            let (x, y) = ((p[0] / JOIN).round() as i64, (p[1] / JOIN).round() as i64);
            for (dx, dy) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                if let Some(&j) = cells.get(&(x + dx, y + dy)) {
                    let (a, b) = (root(&mut group, i), root(&mut group, j));
                    group[a] = b;
                }
            }
            cells.insert((x, y), i);
        }
    }
    let mut pieces: HashMap<usize, Piece> = HashMap::new();
    for (i, [a, b]) in segments.iter().enumerate() {
        let own = Piece([
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ]);
        pieces
            .entry(root(&mut group, i))
            .and_modify(|p| p.join(&own))
            .or_insert(own);
    }
    let mut out: Vec<Piece> = Vec::new();
    for mut p in pieces.into_values() {
        while let Some(i) = out.iter().position(|o| o.meets(&p)) {
            p.join(&out.swap_remove(i));
        }
        out.push(p);
    }
    // In reading order, so that the result does not depend on the grouping.
    out.sort_by(|a, b| {
        a.0[0][1]
            .total_cmp(&b.0[0][1])
            .then(a.0[0][0].total_cmp(&b.0[0][0]))
    });
    out
}

#[cfg(feature = "models")]
pub use file::{ModelFile, place, triangles};

#[cfg(feature = "models")]
mod file {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use ecad_model::board::{Model3d, ModelFormat, ModelSource};
    use ecad_model::geometry::{Point3, mm};
    use pcb_scene3d::gzip::{MAX_INFLATED, gunzip};
    use pcb_scene3d::loaders::{load_bytes, model_format};

    use super::{Fit, Footprint, Triangle, fit};
    use crate::Error;
    use crate::spec::{Color, SuppliedModel};

    type Colors = BTreeMap<String, Color>;

    /// STEP files take the `step` feature: says so instead of calling the file broken.
    #[cfg(not(feature = "step"))]
    fn no_step(name: &str) -> Error {
        Error::Invalid(format!(
            "{name}: this build reads no STEP models (feature `step`)"
        ))
    }

    #[cfg(not(feature = "step"))]
    fn color_file(name: &str, _: ModelFormat, _: &[u8], _: &Colors) -> Result<Vec<u8>, Error> {
        Err(no_step(name))
    }
    #[cfg(feature = "step")]
    use crate::parts::color_file;

    /// Reads the triangles of a VRML or STL file, or with the `step` feature a STEP file, in
    /// millimetres.
    ///
    /// # Errors
    /// When the file does not read as a model.
    pub fn triangles(name: &str, bytes: &[u8]) -> Result<Vec<Triangle>, Error> {
        let format = model_format(name);
        #[cfg(not(feature = "step"))]
        if format == ModelFormat::Step {
            return Err(no_step(name));
        }
        let model = load_bytes(bytes, format)
            .ok_or_else(|| Error::Parse(format!("{name} is not a STEP, VRML or STL model")))?;
        let mut out = Vec::new();
        for mesh in &model.meshes {
            let at = |i: u32| mesh.positions[i as usize].map(f64::from);
            out.extend(mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(at)));
        }
        Ok(out)
    }

    /// Places a supplied model file on a footprint: as the spec says, and by [`fit`] for what
    /// it leaves out. The file is embedded as it is, inflated when it was compressed
    /// (`.stpz`, `.wrz`), with the spec's colours written into it. [`ModelFile::place`] does the
    /// same several times without reading the file again.
    ///
    /// # Errors
    /// When the file does not read, does not fit and the spec gives no placement, or lacks the
    /// parts the spec colours.
    pub fn place(
        spec: &SuppliedModel,
        bytes: &[u8],
        footprint: &Footprint,
    ) -> Result<(Model3d, Option<Fit>), Error> {
        ModelFile::new(&spec.file, bytes).place(spec, footprint)
    }

    /// A supplied model file that remembers what was read from it, since a manufacturer's STEP
    /// file can take seconds.
    #[derive(Debug, Clone)]
    pub struct ModelFile {
        name: String,
        format: ModelFormat,
        bytes: Arc<[u8]>,
        triangles: Option<Vec<Triangle>>,
        /// The file with the last colours, and those.
        colored: Option<(Colors, Arc<[u8]>)>,
    }

    impl ModelFile {
        /// A file by its name or path, whose extension tells the format, and its contents.
        pub fn new(name: &str, bytes: &[u8]) -> Self {
            let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
            let name = match name.rsplit_once('.') {
                Some((stem, end)) if end.eq_ignore_ascii_case("stpz") => format!("{stem}.step"),
                Some((stem, end)) if end.eq_ignore_ascii_case("wrz") => format!("{stem}.wrl"),
                _ => name.to_owned(),
            };
            Self {
                format: model_format(&name),
                name,
                bytes: gunzip(bytes, MAX_INFLATED).map_or_else(|| Arc::from(bytes), Arc::from),
                triangles: None,
                colored: None,
            }
        }

        /// Like [`place`], for this file whatever `spec.file` says. With the same colours as the
        /// last time, the model holds the same allocation of the file's contents.
        ///
        /// # Errors
        /// As [`place`].
        pub fn place(
            &mut self,
            spec: &SuppliedModel,
            footprint: &Footprint,
        ) -> Result<(Model3d, Option<Fit>), Error> {
            let (rotation, offset, found) = match (spec.rotation, spec.offset) {
                (Some(r), Some(o)) => (r, o, None),
                (rotation, offset) => {
                    let read = match self.triangles.take() {
                        Some(t) => t,
                        None => triangles(&self.name, &self.bytes)?,
                    };
                    let found = fit(self.triangles.insert(read), footprint, rotation)?;
                    (found.rotation, offset.unwrap_or(found.offset), Some(found))
                }
            };
            let data = if spec.colors.is_empty() {
                self.bytes.clone()
            } else {
                match &self.colored {
                    Some((colors, data)) if *colors == spec.colors => data.clone(),
                    _ => {
                        let data: Arc<[u8]> =
                            color_file(&self.name, self.format, &self.bytes, &spec.colors)?.into();
                        self.colored = Some((spec.colors.clone(), data.clone()));
                        data
                    }
                }
            };
            let model = Model3d {
                format: self.format,
                rotation,
                offset: Point3 {
                    x: mm(offset[0]),
                    y: mm(offset[1]),
                    z: mm(offset[2]),
                },
                source: ModelSource::Embedded {
                    name: self.name.clone(),
                    data,
                },
                ..Model3d::from_path(&self.name)
            };
            Ok((model, found))
        }
    }
}
