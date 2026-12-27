//! Component models from a dimensioned drawing or from an existing ECAD library, in one frame.
//!
//! [`crate::generate`] styles a package from a dimension table. This module is for a caller
//! that has either every dimension and contact of a drawing, or a model somebody else made and
//! the place it goes to, and wants exactly that with its contacts named:
//!
//! - [`build`] turns a [`Drawing`] into exact blocks and balls ([`Geometry`]), and [`validate`]
//!   checks such geometry against its drawing. [`measure`] gives volumes and areas.
//! - [`from_ecad`] places [`EcadModel`]s over a [`Pinout`] ([`Supplied`]) and says how well they
//!   fit.
//! - [`meshes`] draws either of them, as a [`Component`]. [`mark`] puts characters and a pin 1
//!   dot on the body.
//! - [`PinStyles`] colours, fades or hides single pins of what is drawn, for highlights and
//!   selections, and [`View::pick`] tells which pin is under a pointer.
//! - [`glb`] writes what is drawn, and [`step`] the exact solids.
//!
//! Nothing is read from disk or network, and one source never stands in for the other: what
//! cannot be built or read is an [`Error`]. The drawing path and prepared meshes need no
//! feature and run on `wasm32-unknown-unknown`; model files need `models` or `step`.
//!
//! # Frame
//!
//! The origin is the centre of the body, projected onto the seating plane. X points right and Y
//! up, seen from above, and Z away from the board: the frame of [`crate::explicit`]. The side
//! of the board and the pocket of a tape are transforms of the caller's, applied to the result.
//! Lengths are integer nanometres in drawings and geometry, millimetres in meshes.
//!
//! ```
//! use ecad_model::geometry::{Point, Size};
//! use footprint_tools::Pick;
//! use footprint_tools::component::{self, *};
//! use footprint_tools::explicit::Contact;
//!
//! let contact = |id: &str, x| Contact::rect(id, Point::new(x, 0), Size::new(400_000, 700_000), 20_000);
//! let mut drawing = Drawing::new("Chip 1608", "A", Template::WrappedChip);
//! drawing.contacts = vec![contact("1", -750_000), contact("2", 750_000)];
//! drawing.first_contact = "1".into();
//! drawing.dimensions = vec![
//!     Dimension::bilateral("body_width", 1_600_000, 20_000)?,
//!     Dimension::bilateral("body_depth", 800_000, 20_000)?,
//!     Dimension::bilateral("height", 600_000, 40_000)?,
//!     Dimension::basic("pitch", 1_500_000)?,
//!     Dimension::bilateral("contact_length", 400_000, 20_000)?,
//!     Dimension::bilateral("contact_width", 700_000, 20_000)?,
//!     Dimension::bilateral("contact_thickness", 100_000, 10_000)?,
//! ];
//! let chip = component::build(&drawing, &Selection::Pick(Pick::Nom))?;
//! assert_eq!(chip.solids[1].name, "pin-1-contact");
//!
//! let view = component::meshes(&chip.into(), &Appearance::default(), Visibility::default())?;
//! assert_eq!(view.meshes.len(), 5);
//! # Ok::<(), component::Error>(())
//! ```

mod check;
mod drawing;
pub(crate) mod ecad;
mod exchange;
mod generated;
mod marking;
mod measure;
mod mesh;
#[cfg(feature = "models")]
mod scene;
mod style;
mod template;
mod wettable;

use std::collections::BTreeMap;
use std::fmt;

use ecad_model::geometry::Coord;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::explicit::Contact;

pub use drawing::{Datum, Dependency, Dimension, Drawing, Feature, Selection, Tolerance};
pub use ecad::{
    Binding, Bound, Conflict, Diagnostics, EcadModel, Facing, MAX_BYTES, MAX_MODELS, MAX_PARTS,
    MAX_TRIANGLES, Match, ModelData, Orientation, Part, Pinout, Placement, Pose, SourceMesh,
    Supplied, from_ecad,
};
pub use exchange::{MIN_STEP_LENGTH, glb, step};
pub use generated::{Faces, drawn, from_generated};
pub use marking::{Glyph, Marking, mark, mark_text, print, text};
pub use measure::{Face, FaceReport, SolidReport, measure};
pub use mesh::{Appearance, Finish, NamedMesh, View, Visibility, meshes};
#[cfg(feature = "models")]
pub use scene::{Look, of_model};
pub use style::{PinStyles, Style};
pub use template::Template;
pub use wettable::wettable;

/// A point in nanometres: X, Y and Z.
pub type Nm3 = [Coord; 3];

/// Largest distance of any coordinate from the origin that [`measure`] accepts, 1 m.
pub const MAX_COORDINATE: Coord = 1_000_000_000;
/// Most solids of one component.
pub const MAX_SOLIDS: usize = 2048;
/// Longest name of a solid, in bytes.
pub const MAX_NAME: usize = 128;
/// Longest contact id, in bytes.
pub const MAX_ID: usize = 64;

/// What a solid is to the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Role {
    /// The body or housing.
    Body,
    /// A lead, termination or post.
    Terminal,
    /// The exposed pad.
    ExposedPad,
    /// A solder ball.
    Ball,
}

/// Which piece of a contact, or of the package, a solid of [`build`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Piece {
    /// The body, or any block of a housing.
    Body,
    /// The seated end of a formed lead.
    Foot,
    /// The upright part of a formed lead.
    Riser,
    /// The part of a formed lead that enters the body.
    Shoulder,
    /// The seated part of a wrapped chip's termination.
    Contact,
    /// The end of a wrapped chip's termination, above its seated part.
    Cap,
    /// A terminal under the edge of a no-lead body.
    Flank,
    /// The exposed pad.
    Exposed,
    /// A solder ball.
    Ball,
    /// A post through a housing.
    Post,
}

impl Piece {
    /// From the name that [`build`] gives: `pin-<contact>-<piece>`, or `body` and `body-<block>`.
    fn of(name: &str, role: Role, contact: Option<&str>) -> Option<Self> {
        let Some(contact) = contact else {
            let housing = name == "body" || name.starts_with("body-");
            return (role == Role::Body && housing).then_some(Piece::Body);
        };
        let suffix = (name.strip_prefix("pin-")?.strip_prefix(contact)?).strip_prefix('-')?;
        let (piece, of) = match suffix {
            "foot" => (Piece::Foot, Role::Terminal),
            "riser" => (Piece::Riser, Role::Terminal),
            "shoulder" => (Piece::Shoulder, Role::Terminal),
            "contact" => (Piece::Contact, Role::Terminal),
            "cap" => (Piece::Cap, Role::Terminal),
            "flank" => (Piece::Flank, Role::Terminal),
            "post" => (Piece::Post, Role::Terminal),
            "exposed" => (Piece::Exposed, Role::ExposedPad),
            "ball" => (Piece::Ball, Role::Ball),
            _ => return None,
        };
        (role == of).then_some(piece)
    }

    /// Whether it stands on the board. A post goes through it.
    pub fn is_seated(self) -> bool {
        matches!(
            self,
            Piece::Foot | Piece::Contact | Piece::Flank | Piece::Exposed | Piece::Ball
        )
    }
}

/// An exact shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Shape {
    /// A box along the axes.
    Block {
        /// Lowest corner.
        min: Nm3,
        /// Highest corner.
        max: Nm3,
    },
    /// A full sphere.
    Sphere {
        /// Centre.
        center: Nm3,
        /// Radius.
        radius: Coord,
    },
}

impl Shape {
    /// Lowest and highest corner of the bounding box.
    pub fn bounds(self) -> [Nm3; 2] {
        match self {
            Shape::Block { min, max } => [min, max],
            Shape::Sphere { center, radius } => [
                center.map(|v| v.saturating_sub(radius)),
                center.map(|v| v.saturating_add(radius)),
            ],
        }
    }
}

/// A named exact solid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Primitive {
    /// Unique name, such as `body` or `pin-A1-ball`.
    pub name: String,
    /// What it is.
    pub role: Role,
    /// Id of the contact it belongs to; `None` for the body.
    pub contact: Option<String>,
    /// Its shape.
    pub shape: Shape,
}

impl Primitive {
    /// Which piece it is, by the name, role and contact that [`build`] gives; `None` for a solid
    /// that is named otherwise.
    pub fn piece(&self) -> Option<Piece> {
        Piece::of(&self.name, self.role, self.contact.as_deref())
    }
}

/// The exact geometry of a drawing, for one selection of its dimensions.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Geometry {
    /// Name of the drawing.
    pub name: String,
    /// Revision of the drawing.
    pub revision: String,
    /// The value taken of every dimension.
    pub dimensions: BTreeMap<String, Coord>,
    /// The contacts, as the drawing gives them.
    pub contacts: Vec<Contact>,
    /// Id of the first contact.
    pub first_contact: String,
    /// `body`, the rest of the housing, then the features of each contact in contact order.
    pub solids: Vec<Primitive>,
}

impl Geometry {
    /// Lowest and highest corner of the bounding box of every solid; zero without any.
    pub fn bounds(&self) -> [Nm3; 2] {
        let mut solids = self.solids.iter().map(|s| s.shape.bounds());
        let first = solids.next().unwrap_or_default();
        solids.fold(first, |[lo, hi], [a, b]| {
            [
                std::array::from_fn(|k| lo[k].min(a[k])),
                std::array::from_fn(|k| hi[k].max(b[k])),
            ]
        })
    }
}

/// A component from either source, in the package frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Component {
    /// Generated from a drawing.
    Drawn(Geometry),
    /// Placed from existing ECAD models.
    Supplied(Supplied),
}

impl From<Geometry> for Component {
    fn from(g: Geometry) -> Self {
        Component::Drawn(g)
    }
}

impl From<Supplied> for Component {
    fn from(s: Supplied) -> Self {
        Component::Supplied(s)
    }
}

impl Component {
    /// The physical contacts, in their order.
    pub fn contacts(&self) -> &[Contact] {
        match self {
            Component::Drawn(g) => &g.contacts,
            Component::Supplied(s) => &s.contacts,
        }
    }

    /// The first contact. `None` only when the public fields were changed since it was made.
    pub fn first_contact(&self) -> Option<&Contact> {
        let id = match self {
            Component::Drawn(g) => &g.first_contact,
            Component::Supplied(s) => &s.first_contact,
        };
        self.contacts().iter().find(|c| c.id == *id)
    }

    /// The exact solids, which only a drawing gives: a supplied mesh has no verified volume,
    /// dimension or limit.
    pub fn solids(&self) -> Option<&[Primitive]> {
        match self {
            Component::Drawn(g) => Some(&g.solids),
            Component::Supplied(_) => None,
        }
    }

    /// Lowest and highest corner of the bounding box, millimetres.
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        match self {
            Component::Drawn(g) => g.bounds().map(to_mm),
            Component::Supplied(s) => s.bounds,
        }
    }
}

fn to_mm(p: Nm3) -> [f64; 3] {
    p.map(ecad_model::geometry::to_mm)
}

/// Builds the exact solids of a drawing.
///
/// Every input is bounded before anything is calculated or allocated, and the result has passed
/// the checks of [`validate`]. The same input always gives the same geometry.
///
/// # Errors
/// When the drawing is incomplete or inconsistent, the selection breaks a limit, or the
/// dimensions do not make one connected package; see [`Rule`].
pub fn build(drawing: &Drawing, selection: &Selection) -> Result<Geometry, Error> {
    let values = drawing::select(drawing, selection)?;
    let geometry = template::build(drawing, values)?;
    check::structure(drawing, &geometry)?;
    Ok(geometry)
}

/// Checks geometry, from wherever it comes, against a drawing: its identity and dimensions, the
/// datum and seating, one seated feature on every contact, solids that touch but do not
/// intersect or join two contacts, and in the end every solid exactly.
///
/// # Errors
/// As [`build`], or the first rule the geometry breaks, with the solid that breaks it.
pub fn validate(
    drawing: &Drawing,
    selection: &Selection,
    geometry: &Geometry,
) -> Result<(), Error> {
    let values = drawing::select(drawing, selection)?;
    if geometry.dimensions != values {
        return Err(Error::new(
            Rule::Identity,
            Subject::Drawing,
            "the geometry was made from other dimensions",
        ));
    }
    check::structure(drawing, geometry)?;
    let expected = template::build(drawing, values)?;
    check::same(&expected.solids, &geometry.solids)
}

/// Why an input was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Error {
    /// The rule that failed.
    pub rule: Rule,
    /// What broke it.
    pub subject: Subject,
    /// The other party, for a rule between two things.
    pub other: Option<Subject>,
    /// What was expected.
    pub detail: String,
}

impl Error {
    pub(crate) fn new(rule: Rule, subject: Subject, detail: impl Into<String>) -> Self {
        Self {
            rule,
            subject,
            other: None,
            detail: detail.into(),
        }
    }

    fn with(self, other: Subject) -> Self {
        Self {
            other: Some(other),
            ..self
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.subject)?;
        if let Some(other) = &self.other {
            write!(f, " and {other}")?;
        }
        write!(f, ": {}", self.detail)
    }
}

impl std::error::Error for Error {}

/// A rule of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Rule {
    /// Too few or too many of something, or too much data.
    Count,
    /// A blank or overlong name or id.
    Name,
    /// A name or id used twice.
    Duplicate,
    /// A contact, dimension or part that does not exist or that the template does not have.
    Unknown,
    /// A contact, dimension, model or feature that is needed and not there.
    Missing,
    /// Readings out of order, or that do not suit their tolerance.
    Limits,
    /// A length or position outside its range.
    Range,
    /// An override outside its limits or off the grid, or a custom selection without any.
    Selection,
    /// A difference between two dimensions outside its bounds.
    Dependency,
    /// Contacts or dimensions that the template cannot build.
    Layout,
    /// Geometry of another drawing, or made from other dimensions.
    Identity,
    /// Geometry off the package datum.
    Datum,
    /// A contact that is not seated where the drawing has it.
    Seating,
    /// A solid without volume, or with a shape or contact that does not suit its role.
    Shape,
    /// Solids that intersect.
    Penetration,
    /// Solids of two contacts that touch.
    Short,
    /// A solid that touches nothing else of the package.
    Detached,
    /// A solid that is not the one the drawing gives.
    Differs,
    /// A model format that is not supported, or not in this build.
    Format,
    /// Model data that does not read, or a mesh that is not one.
    Corrupt,
    /// A scale, turn or offset that is not finite or removes a dimension.
    Transform,
    /// A supplied model that does not fit its contacts.
    Fit,
    /// A part that fits more than one way around.
    Ambiguous,
    /// A view with nothing in it.
    Empty,
}

/// What an [`Error`] is about.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Subject {
    /// The drawing as a whole.
    Drawing,
    /// The pinout of supplied models.
    Pinout,
    /// A contact, by id.
    Contact(String),
    /// A dimension, by id.
    Dimension(String),
    /// A solid, by name.
    Solid(String),
    /// A face of a solid.
    Face {
        /// The solid's name.
        solid: String,
        /// Which face.
        face: Face,
    },
    /// A supplied model, counted from 0.
    Model(usize),
    /// A part of a supplied model.
    Part {
        /// Which model, counted from 0.
        model: usize,
        /// The part's id.
        part: String,
    },
    /// The visible meshes.
    View,
    /// A marking, on its body.
    Marking,
    /// A reel, of [`crate::carrier`].
    Reel,
    /// A carrier tape.
    Tape,
    /// The package on a carrier tape.
    Package,
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Subject::Drawing => write!(f, "drawing"),
            Subject::Pinout => write!(f, "pinout"),
            Subject::Contact(id) => write!(f, "contact {id}"),
            Subject::Dimension(id) => write!(f, "dimension {id}"),
            Subject::Solid(name) => write!(f, "solid {name}"),
            Subject::Face { solid, face } => write!(f, "face {face:?} of solid {solid}"),
            Subject::Model(i) => write!(f, "model {i}"),
            Subject::Part { model, part } => write!(f, "part {part:?} of model {model}"),
            Subject::View => write!(f, "view"),
            Subject::Marking => write!(f, "marking"),
            Subject::Reel => write!(f, "reel"),
            Subject::Tape => write!(f, "tape"),
            Subject::Package => write!(f, "package"),
        }
    }
}
