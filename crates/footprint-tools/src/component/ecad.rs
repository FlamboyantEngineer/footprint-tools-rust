//! Existing ECAD models, placed over physical contacts.

use std::collections::{BTreeSet, HashMap, HashSet};

use ecad_model::Diagnostic;
use ecad_model::board::{Board, Model3d, ModelSource};
use ecad_model::geometry::{Color, Contour, Coord, Point, Size, to_mm};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{Error, MAX_NAME, Role, Rule, Subject};
use crate::area::bounds;
use crate::explicit::limits::{MAX_HOLES, MAX_POSITION};
use crate::explicit::{Contact, Envelope};
use crate::footprint::Footprint;
use crate::package::{Land, LandShape};
use crate::parts;
use crate::seat::{self, even, nm};
use crate::solid::{Material, Mesh, P3, Rgba, Solid, add, cross, dot, normalize, sub};
use crate::spec::MountingHole;
use crate::supplied::{COPLANARITY, Triangle, Turn, fit, fits, is_via, standing};

/// Most models of one component.
pub const MAX_MODELS: usize = 32;
/// Most parts of one component, over all its models.
pub const MAX_PARTS: usize = 4096;
/// Most triangles of one component, over all its models.
pub const MAX_TRIANGLES: usize = 4_000_000;
/// Largest model file, 256 MiB, before and after inflating it.
pub const MAX_BYTES: usize = 256 << 20;

/// How far the outline of an extruded block may leave its curve, nanometres.
const CURVE: f64 = 5_000.0;
/// Farthest coordinate before the fit, millimetres: a model may be drawn far from its origin.
const MAX_RAW: f64 = 10_000.0;

/// A model of an ECAD library, with its data.
#[derive(Debug, Clone, Copy)]
pub struct EcadModel<'a> {
    /// Its entry on the component. The scale, then the turns about X, Y and Z, then the offset
    /// put it into the package frame. A path is never opened.
    pub entry: &'a Model3d,
    /// Its contents.
    pub data: ModelData<'a>,
}

/// The contents of a model.
#[derive(Debug, Clone, Copy)]
pub enum ModelData<'a> {
    /// The file embedded in the entry.
    Embedded,
    /// The file that the caller found for the entry, in the entry's format: VRML or STL with
    /// the `models` feature, also STEP with `step`, plain or gzip-compressed.
    Bytes(&'a [u8]),
    /// Meshes the caller has already read.
    Meshes(&'a [SourceMesh]),
}

/// A mesh of a model in the model's own frame, millimetres.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SourceMesh {
    /// Its id, unique in the model.
    pub id: String,
    /// Its name in the source; may be empty.
    pub name: String,
    /// sRGB colour; `None` when the source gives none.
    pub color: Option<Rgba>,
    /// Vertex positions.
    pub positions: Vec<P3>,
    /// Vertex normals, or none at all for flat faces.
    pub normals: Vec<P3>,
    /// Triangles, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
}

/// The physical contacts that models must meet.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Pinout {
    /// The contacts, in the package frame.
    pub contacts: Vec<Contact>,
    /// Id of the first contact.
    pub first_contact: String,
    /// Ids of the contacts that go through the board. The others stand on it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub through: BTreeSet<String>,
    /// Unplated holes for pegs, which would otherwise be taken to stand on the board.
    #[cfg_attr(feature = "serde", serde(default))]
    pub holes: Vec<MountingHole>,
    /// What the caller knows about parts of the models.
    #[cfg_attr(feature = "serde", serde(default))]
    pub bindings: Vec<Binding>,
}

impl Pinout {
    /// The numbered pads of a footprint that a library reader gave, in its own frame: a contact for
    /// each, as large as its copper or its hole. Vias in a larger pad of their number are none.
    /// Two pads with one number are two contacts with one id, which [`from_ecad`] refuses.
    pub fn of_board(board: &Board) -> Self {
        let outline = crate::edit::outline(board);
        let mut through = BTreeSet::new();
        let lands = outline.lands.iter().filter(|l| !is_via(l, &outline.lands));
        let contacts: Vec<Contact> = lands
            .map(|l| {
                let at = |x: f64, y: f64| Point::new(nm(x), nm(y));
                if let Some(drill) = l.drill {
                    through.insert(l.number.clone());
                    let width = l.slot.map_or(drill, |s| s.length);
                    return Contact::round(&l.number, at(l.center[0], l.center[1]), even(width), 0);
                }
                let [lo, hi] = l.bounds();
                let center = at(f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1]));
                let size = Size::new(even(hi[0] - lo[0]), even(hi[1] - lo[1]));
                if matches!(l.shape, LandShape::Circle | LandShape::Ring(_)) {
                    Contact::round(&l.number, center, size.width, 0)
                } else {
                    Contact::rect(&l.number, center, size, 0)
                }
            })
            .collect();
        Self {
            first_contact: seat::first_of(&contacts),
            contacts,
            through,
            holes: outline.holes,
            bindings: Vec::new(),
        }
    }

    /// The ids of its contacts.
    fn ids(&self) -> HashSet<&str> {
        self.contacts.iter().map(|c| c.id.as_str()).collect()
    }
}

/// What a part of a model is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Binding {
    /// Which model, counted from 0.
    pub model: usize,
    /// Id of the part: that of a [`SourceMesh`], the one `parts::of_supplied` lists (`1`,
    /// `1.2`) in a STEP file, or the number of the mesh from 1 in a VRML or STL file.
    pub part: String,
    /// Its role.
    pub role: Role,
    /// Its contact; `None` for the body.
    #[cfg_attr(feature = "serde", serde(default))]
    pub contact: Option<String>,
}

/// Where models go.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Placement {
    /// Where their entries put them. The fit is only reported.
    Given,
    /// Where their contacts meet the pinout's: all of them are turned by a quarter turn and
    /// moved together, after their entries.
    Inferred {
        /// Degrees about X, Y and Z, instead of trying every quarter turn.
        turn: Option<[f64; 3]>,
        /// Whether pin 1 matters. If so, a model that fits more than one way around is refused
        /// until `turn` or a [`Binding`] of a contact tells which. Of a model that fits both
        /// upright and tipped over, the Z axis is taken to point up.
        polarized: bool,
    },
}

/// A turn about X, then Y, then Z, in degrees, then a move in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Pose {
    /// Degrees about X, Y and Z.
    pub rotation: [f64; 3],
    /// Offset after the turn.
    pub offset: P3,
}

/// Placed ECAD models.
#[derive(Debug, Clone, PartialEq)]
pub struct Supplied {
    /// The physical contacts, as the pinout gives them.
    pub contacts: Vec<Contact>,
    /// Id of the first contact.
    pub first_contact: String,
    /// The parts of every visible model, in order.
    pub parts: Vec<Part>,
    /// Lowest and highest corner of the bounding box, millimetres.
    pub bounds: [P3; 2],
    /// How well they fit.
    pub diagnostics: Diagnostics,
    /// What the conversion of an IGES model left out, with the code `footprint.model.left-out`.
    pub notes: Vec<Diagnostic>,
}

/// A part of a placed model. Its shape is a surface somebody else made: it says nothing about
/// volume, material or tolerances.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Which model, counted from 0.
    pub model: usize,
    /// The path or name in the model's entry.
    pub source: String,
    /// Its id in the model.
    pub id: String,
    /// Its name in the model; may be empty.
    pub name: String,
    /// sRGB colour in the model; `None` when it has none.
    pub color: Option<Rgba>,
    /// Opacity of the model's entry.
    pub opacity: f64,
    /// What it is; `None` unless a [`Binding`] says so.
    pub role: Option<Role>,
    /// The contact it belongs to, as far as known.
    pub contact: Option<String>,
    /// How its role or contact is known; `None` when neither is.
    pub bound: Option<Bound>,
    /// Which way its surface faces.
    pub facing: Facing,
    /// Its surface in the package frame, millimetres.
    pub mesh: Mesh,
    /// Lowest and highest corner of its bounding box.
    pub bounds: [P3; 2],
}

/// How the role or contact of a part is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Bound {
    /// A [`Binding`] says so.
    Caller,
    /// It is over that contact and no other, perhaps with more parts. Its role stays unknown.
    Position,
}

/// Which way the surface of a part faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Facing {
    /// Closed and facing outwards.
    Outward,
    /// Closed, but it faced inwards in the model and was turned around.
    Turned,
    /// Not closed, so it faces as it does in the model.
    Open,
}

/// How placed models fit their contacts.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Diagnostics {
    /// Where the way around comes from.
    pub orientation: Orientation,
    /// What was added after the entries' own transforms: nothing for [`Placement::Given`].
    pub pose: Pose,
    /// Other ways to turn and move the placed models that fit as well. Empty for
    /// [`from_generated`](super::from_generated), which knows how the package stands.
    pub alternatives: Vec<Pose>,
    /// The contacts that something stands on, in contact order.
    pub matches: Vec<Match>,
    /// Ids of the contacts that nothing stands on.
    pub unmatched: Vec<String>,
    /// Ids of the contacts that no part is known to belong to.
    pub unbound: Vec<String>,
    /// What contradicts the placement.
    pub conflicts: Vec<Conflict>,
}

/// Where the way around of placed models comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Orientation {
    /// The caller gave it: the entries' placement, or the turn.
    Given,
    /// Only this one fits.
    Only,
    /// A binding of the caller chose between several.
    Binding,
    /// Several fit and nothing chooses: pin 1 may be on another contact.
    Ambiguous,
}

/// A contact with something on it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Match {
    /// Id of the contact.
    pub contact: String,
    /// From its centre to the centre of what stands there, millimetres.
    pub residual: f64,
}

/// A contradiction between a placement and the contacts.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Conflict {
    /// The seating plane of the model is this far above the board, or below it when negative.
    Seating {
        /// Millimetres.
        height: f64,
    },
    /// A part is bound to a contact it does not stand on, and no other part bound to that
    /// contact does either, or this one stands on another contact.
    Binding {
        /// Which of the parts.
        part: usize,
        /// Id of the contact.
        contact: String,
    },
}

impl Supplied {
    /// Refuses a placement that leaves a contact empty, contradicts something or, for a part
    /// whose pin 1 matters, may be the wrong way around.
    ///
    /// # Errors
    /// The first such problem.
    pub fn check(&self, polarized: bool) -> Result<(), Error> {
        let d = &self.diagnostics;
        if let Some(id) = d.unmatched.first() {
            return Err(Error::new(
                Rule::Missing,
                Subject::Contact(id.clone()),
                "nothing of the model stands on it",
            ));
        }
        match d.conflicts.first() {
            Some(Conflict::Seating { height }) => {
                return Err(Error::new(
                    Rule::Seating,
                    Subject::Pinout,
                    format!("the model is seated at {height:.3} mm"),
                ));
            }
            Some(Conflict::Binding { part, contact }) => {
                let p = &self.parts[*part];
                return Err(Error::new(
                    Rule::Fit,
                    Subject::Contact(contact.clone()),
                    "the part bound to it stands elsewhere",
                )
                .with(part_of(p.model, &p.id)));
            }
            None => {}
        }
        if polarized && d.orientation == Orientation::Ambiguous {
            return Err(ambiguous(d.alternatives.len()));
        }
        Ok(())
    }
}

fn part_of(model: usize, id: &str) -> Subject {
    Subject::Part {
        model,
        part: id.to_owned(),
    }
}

fn ambiguous(others: usize) -> Error {
    Error::new(
        Rule::Ambiguous,
        Subject::Pinout,
        format!(
            "the model also fits turned otherwise (ways: {others}); give its turn or bind the part \
             of a contact"
        ),
    )
}

/// Places the visible ones of `models` over the contacts of a pinout.
///
/// The models are read, never changed, and the same input always gives the same result. With
/// [`Placement::Given`] a bad fit is not an error but reported in [`Supplied::diagnostics`]; ask
/// [`Supplied::check`].
///
/// # Errors
/// When the pinout is not valid, there is no visible model, one does not read, has no finite
/// transform, breaks a limit or reaches farther than 500 mm; and with [`Placement::Inferred`]
/// when the models do not fit or fit more than one way around.
pub fn from_ecad(
    models: &[EcadModel],
    pinout: &Pinout,
    placement: &Placement,
) -> Result<Supplied, Error> {
    placed(models, pinout, placement, true)
}

/// [`from_ecad`]. `turns` says whether to look for the other turns of models that keep their place,
/// which takes half of the time.
pub(super) fn placed(
    models: &[EcadModel],
    pinout: &Pinout,
    placement: &Placement,
    turns: bool,
) -> Result<Supplied, Error> {
    super::drawing::contacts(
        &pinout.contacts,
        &pinout.first_contact,
        MAX_POSITION,
        &Subject::Pinout,
    )?;
    holes(&pinout.holes)?;
    let known = pinout.ids();
    if let Some(id) = (pinout.through.iter()).find(|id| !known.contains(id.as_str())) {
        return Err(Error::new(
            Rule::Unknown,
            Subject::Contact(id.clone()),
            "it goes through the board but is not among the contacts",
        ));
    }
    if !(1..=MAX_MODELS).contains(&models.len()) {
        let rule = if models.is_empty() {
            Rule::Missing
        } else {
            Rule::Count
        };
        return Err(Error::new(rule, Subject::Pinout, "expected 1 to 32 models"));
    }
    let (mut raw, mut notes) = (Vec::new(), Vec::new());
    let mut budget = Budget::default();
    for (i, m) in models.iter().enumerate().filter(|(_, m)| m.entry.visible) {
        load(i, m, &mut budget, &mut raw, &mut notes)?;
    }
    if raw.is_empty() {
        return Err(Error::new(
            Rule::Missing,
            Subject::Pinout,
            "no model is visible",
        ));
    }
    bind(&mut raw, models, pinout)?;
    let footprint = footprint(pinout);
    let triangles = triangles(&raw);
    let (pose, orientation, alternatives) = match *placement {
        Placement::Given => (
            Pose::default(),
            Orientation::Given,
            if turns {
                other_turns(&triangles, &footprint)
            } else {
                Vec::new()
            },
        ),
        Placement::Inferred { turn, polarized } => {
            if turn.is_some_and(|t| t.iter().any(|v| !v.is_finite())) {
                return Err(Error::new(
                    Rule::Transform,
                    Subject::Pinout,
                    "the turn is not finite",
                ));
            }
            infer(&raw, &triangles, &footprint, turn, polarized)?
        }
    };
    let triangles = if pose == Pose::default() {
        triangles
    } else {
        drop(triangles);
        for r in &mut raw {
            r.pose(&pose);
        }
        self::triangles(&raw)
    };
    let reach = to_mm(MAX_POSITION);
    if let Some(r) = raw
        .iter()
        .find(|r| r.bounds().iter().flatten().any(|v| v.abs() > reach))
    {
        return Err(Error::new(
            Rule::Range,
            part_of(r.model, &r.id),
            "the placed part reaches farther than 500 mm from the origin",
        ));
    }
    Ok(finish(
        raw,
        &triangles,
        pinout,
        &footprint,
        (pose, orientation, alternatives),
        notes,
    ))
}

/// The triangles of all parts, one part after the other.
fn triangles(raw: &[Raw]) -> Vec<Triangle> {
    raw.iter().flat_map(Raw::triangles).collect()
}

fn holes(holes: &[MountingHole]) -> Result<(), Error> {
    let fail = |rule, detail| Err(Error::new(rule, Subject::Pinout, detail));
    if holes.len() > MAX_HOLES {
        return fail(Rule::Count, "at most 32 free holes");
    }
    let reach = to_mm(MAX_POSITION);
    // Also refuses NaN.
    let good = |h: &MountingHole| {
        h.at.iter().all(|v| v.abs() <= reach)
            && h.is_drillable()
            && h.slot_length.unwrap_or(h.diameter) <= reach
    };
    if !holes.iter().all(good) {
        return fail(
            Rule::Range,
            "a free hole must have a diameter, be longer than wide as a slot and lie within 500 mm",
        );
    }
    Ok(())
}

/// The contacts as the lands or holes that [`fit`] looks for.
fn footprint(pinout: &Pinout) -> Footprint {
    let lands = pinout.contacts.iter().map(|c| {
        let size = [c.size.width, c.size.height].map(|v| to_mm(v + 2 * c.tolerance));
        let shape = match c.envelope {
            Envelope::Rect => LandShape::Rect,
            Envelope::Circle => LandShape::Circle,
        };
        Land {
            // Wide enough for the corners of a square post.
            drill: pinout.through.contains(&c.id).then_some(match c.envelope {
                Envelope::Rect => size[0].hypot(size[1]),
                Envelope::Circle => size[0],
            }),
            ..Land::new(&c.id, [c.center.x, c.center.y].map(to_mm), size, shape)
        }
    });
    Footprint {
        name: String::new(),
        description: String::new(),
        tags: Vec::new(),
        lands: lands.collect(),
        holes: pinout.holes.clone(),
        draws: Vec::new(),
        artwork: Vec::new(),
        fields: Vec::new(),
        courtyard: [[0.0; 2]; 2],
        height: 0.0,
    }
}

/// A part that is read, on its way into the package frame.
struct Raw {
    model: usize,
    source: String,
    opacity: f64,
    id: String,
    name: String,
    color: Option<Rgba>,
    positions: Vec<P3>,
    normals: Vec<P3>,
    indices: Vec<u32>,
    binding: Option<(Role, Option<String>)>,
}

impl Raw {
    fn triangles(&self) -> impl Iterator<Item = Triangle> {
        let at = |i: u32| self.positions[i as usize];
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(move |t| t.map(at))
    }

    fn pose(&mut self, pose: &Pose) {
        let turn = Turn::new(pose.rotation);
        for p in &mut self.positions {
            *p = add(turn.apply(*p), pose.offset);
        }
        for n in &mut self.normals {
            *n = turn.apply(*n);
        }
    }

    /// The box around its triangles.
    fn bounds(&self) -> [P3; 2] {
        bounds(self.triangles().flatten())
    }
}

/// What was read so far.
#[derive(Default)]
struct Budget {
    parts: usize,
    triangles: usize,
    vertices: usize,
}

impl Budget {
    fn take(&mut self, model: usize, meshes: &[SourceMesh]) -> Result<(), Error> {
        let fail = |detail| Err(Error::new(Rule::Count, Subject::Model(model), detail));
        self.parts += meshes.len();
        if self.parts > MAX_PARTS {
            return fail("at most 4096 parts in a component");
        }
        for m in meshes {
            self.triangles += m.indices.len() / 3;
            self.vertices += m.positions.len();
        }
        if self.triangles > MAX_TRIANGLES || self.vertices > 3 * MAX_TRIANGLES {
            return fail("at most 4 million triangles in a component");
        }
        Ok(())
    }
}

/// Reads a model and puts its parts where its entry does.
fn load(
    index: usize,
    model: &EcadModel,
    budget: &mut Budget,
    out: &mut Vec<Raw>,
    notes: &mut Vec<Diagnostic>,
) -> Result<(), Error> {
    let e = model.entry;
    let offset = [e.offset.x, e.offset.y, e.offset.z];
    let fail = |rule, detail| Err(Error::new(rule, Subject::Model(index), detail));
    if e.scale.iter().any(|v| !v.is_normal()) || e.rotation.iter().any(|v| !v.is_finite()) {
        return fail(
            Rule::Transform,
            "the scale must be finite and not 0, and the turn finite",
        );
    }
    if (offset.iter()).any(|v| !(-MAX_POSITION..=MAX_POSITION).contains(v)) {
        return fail(Rule::Transform, "the offset must be within 500 mm");
    }
    if !(0.0..=1.0).contains(&e.opacity) {
        return fail(Rule::Range, "the opacity must be 0 to 1");
    }
    let source = match &e.source {
        ModelSource::Path { path } => path.clone(),
        ModelSource::Embedded { name, .. } => name.clone(),
        ModelSource::Extruded { .. } => String::new(),
    };
    let read;
    let meshes = match (model.data, &e.source) {
        (ModelData::Meshes(meshes), _) => meshes,
        (ModelData::Bytes(bytes), _) => {
            let (meshes, lost) = file(index, &source, e, bytes)?;
            notes.extend(lost);
            read = meshes;
            &read
        }
        (ModelData::Embedded, ModelSource::Embedded { data, .. }) => {
            let (meshes, lost) = file(index, &source, e, data)?;
            notes.extend(lost);
            read = meshes;
            &read
        }
        (
            ModelData::Embedded,
            ModelSource::Extruded {
                outline,
                standoff,
                height,
                color,
            },
        ) => {
            read = vec![extruded(outline, [*standoff, *height], *color)];
            &read
        }
        (ModelData::Embedded, ModelSource::Path { .. }) => {
            return fail(
                Rule::Missing,
                "the entry holds no file; give its bytes or meshes",
            );
        }
    };
    if meshes.is_empty() {
        return fail(Rule::Missing, "the model has no parts");
    }
    budget.take(index, meshes)?;
    let mut ids = BTreeSet::new();
    // An extruded block is drawn where it is.
    let own_place = matches!(
        (model.data, &e.source),
        (ModelData::Embedded, ModelSource::Extruded { .. })
    );
    let (scale, pose) = if own_place {
        ([1.0; 3], Pose::default())
    } else {
        let pose = Pose {
            rotation: e.rotation,
            offset: offset.map(to_mm),
        };
        (e.scale, pose)
    };
    for m in meshes {
        if m.id.trim().is_empty() || m.id.len() > MAX_NAME {
            return fail(Rule::Name, "a part needs an id of up to 128 bytes");
        }
        if !ids.insert(m.id.as_str()) {
            return Err(Error::new(
                Rule::Duplicate,
                part_of(index, &m.id),
                "the id is used twice",
            ));
        }
        sound(m).map_err(|detail| Error::new(Rule::Corrupt, part_of(index, &m.id), detail))?;
        let mut raw = Raw {
            model: index,
            source: source.clone(),
            opacity: e.opacity,
            id: m.id.clone(),
            name: m.name.clone(),
            color: m.color,
            positions: (m.positions.iter())
                .map(|p| std::array::from_fn(|k| p[k] * scale[k]))
                .collect(),
            // Normals of a stretched surface lean the other way.
            normals: (m.normals.iter())
                .map(|n| normalize(std::array::from_fn(|k| n[k] / scale[k])))
                .collect(),
            indices: m.indices.clone(),
            binding: None,
        };
        // A mirrored surface is seen from the other side.
        if scale.iter().filter(|v| **v < 0.0).count() % 2 == 1 {
            flip(&mut raw.indices);
        }
        raw.pose(&pose);
        // Also refuses NaN. The fit rounds coordinates to a grid.
        if !raw.positions.iter().flatten().all(|v| v.abs() <= MAX_RAW) {
            return Err(Error::new(
                Rule::Range,
                part_of(index, &m.id),
                "a coordinate is farther than 10 m from the origin",
            ));
        }
        out.push(raw);
    }
    Ok(())
}

/// The block that an entry without a file describes. One without an area or height is an empty mesh,
/// which is refused like that of a file.
fn extruded(outline: &Contour, heights: [Coord; 2], color: Option<Color>) -> SourceMesh {
    let ring = outline.flatten(CURVE).into_iter();
    let ring: Vec<[f64; 2]> = ring.map(|p| [to_mm(p.x), to_mm(p.y)]).collect();
    let color = color.map(|c| [c.r, c.g, c.b, c.a].map(|v| f32::from(v) / 255.0));
    let [z0, z1] = heights.map(to_mm);
    let block = if ring.len() > 2 && z1 > z0 {
        Solid::prism("body", [0.0; 4], Material::Body, &ring, z0, z1).mesh()
    } else {
        Mesh::default()
    };
    let (id, name) = ("1".to_owned(), String::new());
    source(
        id,
        name,
        color,
        &block.positions,
        &block.normals,
        block.indices,
    )
}

/// A source mesh from the positions and the normals of a drawn one.
pub(super) fn source(
    id: String,
    name: String,
    color: Option<Rgba>,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    indices: Vec<u32>,
) -> SourceMesh {
    SourceMesh {
        id,
        name,
        color,
        positions: positions.iter().map(|p| p.map(f64::from)).collect(),
        normals: normals.iter().map(|p| p.map(f64::from)).collect(),
        indices,
    }
}

fn flip(indices: &mut [u32]) {
    for t in indices.as_chunks_mut::<3>().0 {
        t.swap(1, 2);
    }
}

/// Whether a mesh is one, or what is wrong with it.
fn sound(m: &SourceMesh) -> Result<(), &'static str> {
    let finite = |v: &[P3]| v.iter().flatten().all(|v| v.is_finite());
    if !finite(&m.positions) || !finite(&m.normals) {
        return Err("a coordinate is not finite");
    }
    if (m.color.iter().flatten()).any(|v| !(0.0..=1.0).contains(v)) {
        return Err("a colour is not within 0 to 1");
    }
    if !m.normals.is_empty() && m.normals.len() != m.positions.len() {
        return Err("there must be a normal for every vertex or none");
    }
    let (triangles, rest) = m.indices.as_chunks::<3>();
    if triangles.is_empty() || !rest.is_empty() {
        return Err("the indices do not make triangles");
    }
    if m.indices.iter().any(|i| *i as usize >= m.positions.len()) {
        return Err("an index has no vertex");
    }
    let surface = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| m.positions[i as usize]);
        cross(sub(b, a), sub(c, a)).iter().any(|v| *v != 0.0)
    };
    if !triangles.iter().any(surface) {
        return Err("the mesh has no surface");
    }
    Ok(())
}

/// The parts of a model file, and what was left out of them.
type Read = (Vec<SourceMesh>, Vec<Diagnostic>);

#[cfg(not(feature = "models"))]
fn file(index: usize, _: &str, _: &Model3d, _: &[u8]) -> Result<Read, Error> {
    Err(Error::new(
        Rule::Format,
        Subject::Model(index),
        "this build reads no model files (features `models` and `step`)",
    ))
}

/// The parts of a model file, in millimetres.
#[cfg(feature = "models")]
fn file(index: usize, name: &str, entry: &Model3d, bytes: &[u8]) -> Result<Read, Error> {
    use ecad_model::board::ModelFormat;
    use pcb_scene3d::gzip::{gunzip, is_gzip};
    use pcb_scene3d::loaders::{ModelError, model_format, read_bytes};

    let fail = |rule, detail: &str| Err(Error::new(rule, Subject::Model(index), detail));
    let unread = |why: ModelError, corrupt: &str| match why {
        ModelError::TooLarge(_) => fail(Rule::Count, &why.to_string()),
        ModelError::Unsupported => fail(Rule::Format, &why.to_string()),
        _ => fail(Rule::Corrupt, corrupt),
    };
    if bytes.len() > MAX_BYTES {
        return fail(Rule::Count, "a model file has at most 256 MiB");
    }
    let format = match entry.format {
        ModelFormat::Unknown => model_format(name),
        f => f,
    };
    let inflated;
    let bytes = if is_gzip(bytes) {
        match gunzip(bytes, MAX_BYTES) {
            Ok(b) => inflated = b,
            Err(why) => return unread(why, "the compressed file is damaged"),
        }
        &inflated
    } else {
        bytes
    };
    let mesh = |id: String, name: String, color, m: pcb_scene3d::mesh::Mesh| {
        source(id, name, color, &m.positions, &m.normals, m.indices)
    };
    match format {
        #[cfg(feature = "step")]
        ModelFormat::Step | ModelFormat::Iges => {
            let mut lost = Vec::new();
            let parts = if format == ModelFormat::Iges {
                crate::supplied::converted(name, bytes).and_then(|(step, said)| {
                    let is_lost = |note: &Diagnostic| note.code == crate::supplied::LEFT_OUT;
                    lost.extend(said.into_iter().filter(is_lost));
                    pcb_scene3d::step::parts(step.as_bytes())
                })
            } else {
                pcb_scene3d::step::parts(bytes)
            };
            let parts = match parts {
                Ok(parts) => parts,
                Err(why) => return unread(why, "the file does not read as a STEP or IGES model"),
            };
            let parts = parts.into_iter();
            let meshes = parts.map(|p| mesh(p.id, p.name, p.color, p.mesh));
            Ok((meshes.collect(), lost))
        }
        #[cfg(not(feature = "step"))]
        ModelFormat::Step | ModelFormat::Iges => fail(
            Rule::Format,
            "this build reads no STEP or IGES models (feature `step`)",
        ),
        ModelFormat::Wrl | ModelFormat::Stl => {
            let model = match read_bytes(bytes, format) {
                Ok(model) => model,
                Err(why) => return unread(why, "the file does not read as a VRML or STL model"),
            };
            // An STL file has no colours.
            let color = |i: usize| {
                let m = model.materials.get(i)?;
                (format == ModelFormat::Wrl).then(|| shown(m))
            };
            let meshes = model.meshes.iter().filter(|m| !m.is_empty()).cloned();
            let meshes = meshes.enumerate().map(|(i, m)| {
                let color = color(m.material);
                mesh((i + 1).to_string(), m.name.clone(), color, m)
            });
            Ok((meshes.collect(), Vec::new()))
        }
        _ => fail(
            Rule::Format,
            "only STEP, IGES, VRML and STL models are supported",
        ),
    }
}

/// The colour of a material, which is linear there, as it is shown.
#[cfg(feature = "models")]
pub(crate) fn shown(m: &pcb_scene3d::Material) -> Rgba {
    let [r, g, b, a] = m.color;
    let [r, g, b] = [r, g, b].map(|v| pcb_scene3d::linear_to_srgb(v).min(1.0));
    [r, g, b, a]
}

/// Attaches the caller's bindings to the parts.
fn bind(raw: &mut [Raw], models: &[EcadModel], pinout: &Pinout) -> Result<(), Error> {
    if pinout.bindings.len() > MAX_PARTS {
        return Err(Error::new(
            Rule::Count,
            Subject::Pinout,
            "at most 4096 bindings",
        ));
    }
    let mut index: HashMap<(usize, String), usize> = (raw.iter().enumerate())
        .map(|(i, r)| ((r.model, r.id.clone()), i))
        .collect();
    let known = pinout.ids();
    let mut seen = BTreeSet::new();
    for b in &pinout.bindings {
        let fail = |rule, detail| Err(Error::new(rule, part_of(b.model, &b.part), detail));
        if !seen.insert((b.model, &b.part)) {
            return fail(Rule::Duplicate, "the part is bound twice");
        }
        if (b.role == Role::Body) != b.contact.is_none() {
            return fail(Rule::Shape, "every part but the body belongs to a contact");
        }
        if (b.contact.iter()).any(|id| !known.contains(id.as_str())) {
            return fail(Rule::Unknown, "the pinout has no such contact");
        }
        match index.remove(&(b.model, b.part.clone())) {
            Some(i) => raw[i].binding = Some((b.role, b.contact.clone())),
            None if models.get(b.model).is_some_and(|m| !m.entry.visible) => {}
            None => return fail(Rule::Unknown, "the model has no such part"),
        }
    }
    Ok(())
}

/// Whether a part stands on a land or in its hole.
fn stands(part: &[Triangle], land: &Land) -> bool {
    if land.drill.is_some() {
        parts::in_hole(part, land)
    } else {
        parts::touches(part, land.bounds())
    }
}

/// The triangles of each part, out of those of all [`triangles`].
fn each<'a>(raw: &[Raw], mut triangles: &'a [Triangle]) -> Vec<&'a [Triangle]> {
    raw.iter()
        .map(|r| {
            let (own, rest) = triangles.split_at(r.indices.len() / 3);
            triangles = rest;
            own
        })
        .collect()
}

/// The parts that the caller bound to a contact: the place of each in the list, then its triangles with the
/// land of that contact.
fn on_contacts<'a>(
    raw: &[Raw],
    shapes: &[&'a [Triangle]],
    footprint: &'a Footprint,
) -> (Vec<usize>, Vec<(&'a [Triangle], &'a Land)>) {
    let lands: HashMap<&str, &Land> = (footprint.lands.iter())
        .map(|l| (l.number.as_str(), l))
        .collect();
    let land = |r: &Raw| {
        let (_, contact) = r.binding.as_ref()?;
        lands.get(contact.as_deref()?).copied()
    };
    (raw.iter().zip(shapes).enumerate())
        .filter_map(|(i, (r, shape))| Some((i, (*shape, land(r)?))))
        .unzip()
}

/// Which of the parts bound to a contact contradict where they stand. A contact may have several:
/// the riser of a lead stands on nothing, and need not where its foot is on the contact.
fn strays(bound: &[(impl AsRef<[Triangle]>, &Land)], footprint: &Footprint) -> Vec<bool> {
    let seated: Vec<bool> = bound
        .iter()
        .map(|(part, land)| stands(part.as_ref(), land))
        .collect();
    let taken: BTreeSet<&str> = (bound.iter().zip(&seated))
        .filter(|(_, seated)| **seated)
        .map(|((_, land), _)| land.number.as_str())
        .collect();
    (bound.iter().zip(&seated))
        .map(|((part, land), seated)| {
            !seated
                && (!taken.contains(land.number.as_str())
                    || footprint.lands.iter().any(|l| stands(part.as_ref(), l)))
        })
        .collect()
}

/// The lowest point of a triangle over a land, seen from above; infinity when it is beside it.
fn lowest_over(t: &Triangle, land: &Land) -> f64 {
    let [lo, hi] = land.bounds();
    let mut ring = t.to_vec();
    for k in 0..2 {
        // The coordinate grows into the land from its lower side, and shrinks from its upper one.
        for (sign, limit) in [(1.0, lo[k]), (-1.0, hi[k])] {
            let depth = |p: &P3| sign * (p[k] - limit);
            let mut kept = Vec::with_capacity(ring.len() + 1);
            for (i, p) in ring.iter().enumerate() {
                let q = &ring[(i + 1) % ring.len()];
                let (a, b) = (depth(p), depth(q));
                if a >= 0.0 {
                    kept.push(*p);
                }
                if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
                    let s = a / (a - b);
                    kept.push(std::array::from_fn(|j| p[j] + s * (q[j] - p[j])));
                }
            }
            ring = kept;
        }
    }
    ring.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min)
}

/// The lowest point of a model over any land that it stands on. Pegs and pins reach below the board,
/// so what is beside those lands does not count.
fn lowest_on_lands(triangles: &[Triangle], footprint: &Footprint) -> f64 {
    let mut lowest = f64::INFINITY;
    for t in triangles {
        for land in footprint.lands.iter().filter(|l| l.drill.is_none()) {
            if t.iter().all(|p| p[2] >= lowest) {
                break;
            }
            let [lo, hi] = land.bounds();
            let beside =
                |k: usize| t.iter().all(|p| p[k] < lo[k]) || t.iter().all(|p| p[k] > hi[k]);
            if !beside(0) && !beside(1) {
                lowest = lowest.min(lowest_over(t, land));
            }
        }
    }
    lowest
}

/// The ways to turn the models that bring every contact to a land and fit equally well, the best
/// one first.
fn turns(triangles: &[Triangle], footprint: &Footprint, turn: Option<[f64; 3]>) -> Vec<Pose> {
    (fits(triangles, footprint, turn).unwrap_or_default().iter())
        .map(|f| Pose {
            rotation: f.rotation,
            offset: f.offset,
        })
        .collect()
}

fn upright(p: &Pose) -> bool {
    p.rotation[0] == 0.0 && p.rotation[1] == 0.0
}

/// How models already in place may be turned on the board and still fit.
fn other_turns(triangles: &[Triangle], footprint: &Footprint) -> Vec<Pose> {
    [90.0, 180.0, 270.0]
        .into_iter()
        .filter_map(|z| {
            let f = fit(triangles, footprint, Some([0.0, 0.0, z])).ok()?;
            Some(Pose {
                rotation: f.rotation,
                offset: f.offset,
            })
        })
        .collect()
}

fn infer(
    raw: &[Raw],
    triangles: &[Triangle],
    footprint: &Footprint,
    turn: Option<[f64; 3]>,
    polarized: bool,
) -> Result<(Pose, Orientation, Vec<Pose>), Error> {
    let all = turns(triangles, footprint, turn);
    if all.is_empty() {
        return Err(Error::new(
            Rule::Fit,
            Subject::Pinout,
            "the model does not meet the contacts; give its placement",
        ));
    }
    // Where the parts that the caller knows stand on their contacts.
    let (_, bound) = on_contacts(raw, &each(raw, triangles), footprint);
    let agree = |pose: &Pose| {
        let turn = Turn::new(pose.rotation);
        let placed: Vec<(Vec<Triangle>, &Land)> = (bound.iter())
            .map(|(part, land)| {
                let put = |t: &Triangle| t.map(|p| add(turn.apply(p), pose.offset));
                (part.iter().map(put).collect(), *land)
            })
            .collect();
        !strays(&placed, footprint).contains(&true)
    };
    let good: Vec<Pose> = all.iter().filter(|p| agree(p)).copied().collect();
    let Some(&best) = good.first() else {
        return Err(Error::new(
            Rule::Fit,
            Subject::Pinout,
            "the model meets the contacts only where a bound part is on another one",
        ));
    };
    let rivals = |poses: &[Pose]| {
        (poses.iter())
            .filter(|p| **p != best && (!upright(&best) || upright(p)))
            .count()
    };
    let orientation = if turn.is_some() {
        Orientation::Given
    } else if rivals(&good) > 0 {
        if polarized {
            return Err(ambiguous(rivals(&good)));
        }
        Orientation::Ambiguous
    } else if rivals(&all) > 0 {
        Orientation::Binding
    } else {
        Orientation::Only
    };
    let others = all.into_iter().filter(|p| *p != best).collect();
    Ok((best, orientation, others))
}

/// Describes placed parts and how they fit.
fn finish(
    raw: Vec<Raw>,
    triangles: &[Triangle],
    pinout: &Pinout,
    footprint: &Footprint,
    (pose, orientation, alternatives): (Pose, Orientation, Vec<Pose>),
    notes: Vec<Diagnostic>,
) -> Supplied {
    let through = (pinout.contacts.iter()).all(|c| pinout.through.contains(&c.id));
    let bounds = bounds(triangles.iter().flatten());
    let lowest = if pinout.holes.is_empty() && pinout.through.is_empty() {
        bounds[0][2]
    } else {
        lowest_on_lands(triangles, footprint)
    };
    let mut conflicts = Vec::new();
    let height = if through {
        // The seat of a through-hole part is where its housing begins.
        (fit(triangles, footprint, Some([0.0; 3])).ok()).map(|f| -f.offset[2])
    } else {
        lowest.is_finite().then_some(lowest)
    };
    if let Some(height) = height.filter(|h| h.abs() > COPLANARITY) {
        conflicts.push(Conflict::Seating { height });
    }
    let shapes = each(&raw, triangles);
    let mut matches = Vec::new();
    let mut unmatched = Vec::new();
    for (land, found) in (footprint.lands.iter()).zip(standing(&shapes, footprint, lowest)) {
        let contact = land.number.clone();
        match found {
            Some(residual) => matches.push(Match { contact, residual }),
            None => unmatched.push(contact),
        }
    }
    let (owners, bound) = on_contacts(&raw, &shapes, footprint);
    for (i, (_, land)) in (owners.iter().zip(&bound))
        .zip(strays(&bound, footprint))
        .filter_map(|(part, stray)| stray.then_some(part))
    {
        conflicts.push(Conflict::Binding {
            part: *i,
            contact: land.number.clone(),
        });
    }
    let shapes = (shapes.into_iter())
        .map(|triangles| (String::new(), String::new(), None, triangles))
        .collect();
    let described = parts::describe(shapes, footprint);
    let mut parts = Vec::with_capacity(raw.len());
    for (r, d) in raw.into_iter().zip(described) {
        let (role, contact, bound) = if let Some((role, contact)) = r.binding.clone() {
            (Some(role), contact, Some(Bound::Caller))
        } else {
            let own = alone(&d, footprint);
            let bound = own.is_some().then_some(Bound::Position);
            (None, own, bound)
        };
        parts.push(part(r, role, contact, bound));
    }
    let owned: HashSet<&str> = parts.iter().filter_map(|p| p.contact.as_deref()).collect();
    let unbound = (pinout.contacts.iter())
        .filter(|c| !owned.contains(c.id.as_str()))
        .map(|c| c.id.clone())
        .collect();
    Supplied {
        contacts: pinout.contacts.clone(),
        first_contact: pinout.first_contact.clone(),
        parts,
        bounds,
        notes,
        diagnostics: Diagnostics {
            orientation,
            pose,
            alternatives,
            matches,
            unmatched,
            unbound,
            conflicts,
        },
    }
}

/// The contact of a part that stands on that one only. A part over the middle of another
/// contact or of the package may be a body that hides a missing contact.
fn alone(part: &parts::Part, footprint: &Footprint) -> Option<String> {
    let [id] = part.pads.as_slice() else {
        return None;
    };
    let over = |p: [f64; 2]| (0..2).all(|k| (part.min[k]..=part.max[k]).contains(&p[k]));
    let own = footprint.lands.iter().find(|l| l.number == *id)?;
    let [lo, hi] = own.bounds();
    let central = (0..2).all(|k| lo[k] <= 0.0 && 0.0 <= hi[k]);
    let others = footprint.lands.iter().filter(|l| l.number != *id);
    let clear = others.into_iter().all(|l| !over(l.center)) && (central || !over([0.0; 2]));
    clear.then(|| id.clone())
}

fn part(mut r: Raw, role: Option<Role>, contact: Option<String>, bound: Option<Bound>) -> Part {
    let facing = match enclosed(&r) {
        Some(v) if v < 0.0 => {
            flip(&mut r.indices);
            Facing::Turned
        }
        Some(_) => Facing::Outward,
        None => Facing::Open,
    };
    Part {
        model: r.model,
        bounds: r.bounds(),
        mesh: mesh(&r),
        source: r.source,
        id: r.id,
        name: r.name,
        color: r.color,
        opacity: r.opacity,
        role,
        contact,
        bound,
        facing,
    }
}

/// Six times the volume a mesh encloses, negative when it faces inwards; `None` when it is not
/// closed. Vertices are the same when their positions are.
fn enclosed(r: &Raw) -> Option<f64> {
    let mut ids: HashMap<[u64; 3], u32> = HashMap::new();
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    let origin = r.positions[r.indices[0] as usize];
    let mut volume = 0.0;
    for t in r.triangles() {
        let v = t.map(|p| {
            let next = ids.len() as u32;
            // Adding 0 makes one zero of the two.
            *ids.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(next)
        });
        if v[0] == v[1] || v[1] == v[2] || v[2] == v[0] {
            continue;
        }
        for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
        let [a, b, c] = t.map(|p| sub(p, origin));
        volume += dot(a, cross(b, c));
    }
    (edges.values().all(|n| *n == 0) && volume != 0.0).then_some(volume)
}

/// The mesh of a part, with its own normals on the side the triangles face, or flat ones.
fn mesh(r: &Raw) -> Mesh {
    let short = |p: P3| p.map(|v| v as f32);
    let face = |t: &Triangle| cross(sub(t[1], t[0]), sub(t[2], t[0]));
    if !r.normals.is_empty() && r.normals.iter().all(|n| dot(*n, *n) > 0.0) {
        let normal = |i: u32| r.normals[i as usize];
        let along: f64 = (r.triangles().zip(r.indices.as_chunks::<3>().0))
            .map(|(t, i)| {
                let [a, b, c] = i.map(normal);
                dot(face(&t), add(a, add(b, c)))
            })
            .sum();
        let sign = if along < 0.0 { -1.0 } else { 1.0 };
        return Mesh {
            positions: r.positions.iter().map(|p| short(*p)).collect(),
            normals: r
                .normals
                .iter()
                .map(|n| short(n.map(|v| v * sign)))
                .collect(),
            indices: r.indices.clone(),
        };
    }
    let mut m = Mesh::default();
    for t in r.triangles() {
        let n = normalize(face(&t));
        if dot(n, n) > 0.0 {
            let base = m.positions.len() as u32;
            m.positions.extend(t.map(short));
            m.normals.extend([short(n); 3]);
            m.indices.extend([base, base + 1, base + 2]);
        }
    }
    m
}
