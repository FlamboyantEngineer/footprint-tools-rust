//! Boards built from an explicit land recommendation, to the nanometre.
//!
//! [`crate::generate`] calculates lands from a dimension table. This module does the opposite:
//! the caller supplies every contact, land, mask and stencil opening, hole and minimum of a
//! drawing, and [`build`] either reproduces them exactly as an [`ecad_model::Board`] or says
//! which rule they break. Nothing is inferred, styled, rounded to a grid, recentred or merged,
//! and no default text, model, net or via is added.
//!
//! # Conventions
//!
//! - Lengths are integer nanometres; angles are degrees counter-clockwise, X right, Y up.
//! - Everything in a [`Spec`] except [`Placement::origin`] is in the package frame, seen from
//!   the component face. The board is in board coordinates.
//! - Contacts and lands are matched by their exact id (`"A1"`, `"01"`); lands keep the order
//!   they are written in.
//! - The board lists every numbered land first, in order, then every stencil window in land
//!   and window order as an anonymous pad with paste only. [`Spec::lands`]`.len()` splits them.
//!
//! # Checks
//!
//! [`build`] checks the [`limits`], then measures the contours that the pads really have:
//! copper and open mask contain each contact with its tolerance, drills admit it and leave
//! the annular ring, paste lies on exposed copper, and lands, openings, holes and keep-outs
//! keep their minima. Straight outlines are measured exactly, in integers. A curve is
//! flattened within 500 nm and adds 501 nm to every distance it takes part in, so a marginal
//! fit fails rather than passes. The nominal pattern is checked for both [`Population`]s.
//!
//! ```
//! use ecad_model::geometry::{Point, Size};
//! use footprint_tools::explicit::{self, Contact, Land, Mounting, Paste, Population, Spec};
//!
//! let contact = |id: &str, x| Contact::rect(id, Point::new(x, 0), Size::new(400_000, 700_000), 20_000);
//! let land = |id: &str, x| Land {
//!     mask_margin: 40_000,
//!     paste: Paste::Inset(40_000),
//!     ..Land::smd(id, Point::new(x, 0), Size::new(520_000, 820_000))
//! };
//! let mut spec = Spec::new("Chip", Mounting::Surface, Size::new(1_600_000, 800_000), 600_000);
//! spec.designator = "R?".into();
//! spec.contacts = vec![contact("1", -750_000), contact("2", 750_000)];
//! spec.first_contact = "1".into();
//! spec.lands = vec![land("1", -750_000), land("2", 750_000)];
//!
//! let board = explicit::build(&spec, Population::Populated)?;
//! assert_eq!(board.pads[0].size, Size::new(520_000, 820_000));
//! explicit::verify(&spec, &board, Population::Populated)?;
//! # Ok::<(), explicit::Error>(())
//! ```

mod board;
mod fit;
mod generated;
pub mod limits;
mod region;

use std::fmt;

use ecad_model::board::{Board, Drill, Hole, PadShape};
use ecad_model::geometry::{Coord, Point, Point3, Polygon, Size};
use ecad_model::layer::Side;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub use generated::from_generated;

/// The version of the recommendation layout this module reads, see [`Revision::schema`].
pub const SCHEMA: u16 = 1;

/// A complete land recommendation for one package. The feature `serde` stores it, and
/// [`Revision::schema`] is the version of that form too: a key that is not known is an error.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Spec {
    /// Which recommendation this is. Only its schema is read; the rest is the caller's.
    pub revision: Revision,
    /// Footprint name, written as given.
    pub name: String,
    /// Component designator, written as given.
    pub designator: String,
    /// Body width (X) and depth (Y), centred on the package origin.
    pub body: Size,
    /// Body height.
    pub height: Coord,
    /// How the contacts are mounted.
    pub mounting: Mounting,
    /// The physical contacts, as the drawing dimensions them.
    pub contacts: Vec<Contact>,
    /// Id of the first contact. Leave this, contacts and lands empty for a mechanical part.
    pub first_contact: String,
    /// The recommended lands, one for each contact, in board order.
    pub lands: Vec<Land>,
    /// Free unplated holes and slots.
    #[cfg_attr(feature = "serde", serde(default))]
    pub holes: Vec<Hole>,
    /// Regions, possibly with voids, that keep every feature out.
    #[cfg_attr(feature = "serde", serde(default))]
    pub keepouts: Vec<Polygon>,
    /// Separations the pattern must keep.
    #[cfg_attr(feature = "serde", serde(default))]
    pub minima: Minima,
    /// Fabrication, silkscreen and courtyard drawing.
    #[cfg_attr(feature = "serde", serde(default))]
    pub artwork: Artwork,
    /// Where the package sits on the board.
    #[cfg_attr(feature = "serde", serde(default))]
    pub placement: Placement,
    /// Pickup centroid, on the body.
    #[cfg_attr(feature = "serde", serde(default))]
    pub pickup: Point,
    /// Placement of the 3D model on the package.
    #[cfg_attr(feature = "serde", serde(default))]
    pub model: ModelFrame,
}

impl Spec {
    /// A spec with a body and nothing on it yet: no contact, land, hole or keep-out, placed at
    /// the origin of the top side, with the default [`Minima`] and [`Artwork`].
    pub fn new(name: impl Into<String>, mounting: Mounting, body: Size, height: Coord) -> Self {
        Self {
            revision: Revision::default(),
            name: name.into(),
            designator: "U?".into(),
            body,
            height,
            mounting,
            contacts: Vec::new(),
            first_contact: String::new(),
            lands: Vec::new(),
            holes: Vec::new(),
            keepouts: Vec::new(),
            minima: Minima::default(),
            artwork: Artwork::default(),
            placement: Placement::default(),
            pickup: Point::ZERO,
            model: ModelFrame::default(),
        }
    }
}

/// Identity of a recommendation, carried for the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Revision {
    /// Layout version; [`SCHEMA`].
    pub schema: u16,
    /// The caller's own revision or policy label.
    pub label: String,
}

impl Default for Revision {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            label: String::new(),
        }
    }
}

/// How the contacts are mounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Mounting {
    /// Every land is on the component face, without a drill.
    Surface,
    /// Every land has a plated drill through the board.
    Through,
    /// Some lands have a plated drill, as the shell of a connector whose contacts lie on the board.
    /// Each follows the rules of its own kind.
    Mixed,
}

/// A physical contact of the package.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Contact {
    /// Exact id, such as `A1` or `01`.
    pub id: String,
    /// Nominal centre.
    pub center: Point,
    /// Nominal size.
    pub size: Size,
    /// Outline of the contact.
    pub envelope: Envelope,
    /// How far each edge may lie outside the nominal size.
    pub tolerance: Coord,
}

impl Contact {
    /// A rectangular contact.
    pub fn rect(id: impl Into<String>, center: Point, size: Size, tolerance: Coord) -> Self {
        Self {
            id: id.into(),
            center,
            size,
            envelope: Envelope::Rect,
            tolerance,
        }
    }

    /// A round contact, such as a solder ball.
    pub fn round(id: impl Into<String>, center: Point, diameter: Coord, tolerance: Coord) -> Self {
        Self {
            size: Size::new(diameter, diameter),
            envelope: Envelope::Circle,
            ..Self::rect(id, center, Size::default(), tolerance)
        }
    }
}

/// Outline of a contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Envelope {
    /// The full rectangle.
    Rect,
    /// A circle; the contact's width and height must be equal.
    Circle,
}

/// A recommended copper land with its mask and stencil openings.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Land {
    /// Id of its contact.
    pub contact: String,
    /// Centre of the copper, independent of the contact's.
    pub center: Point,
    /// Whole degrees counter-clockwise, 0 to 359.
    pub rotation: u16,
    /// Size before rotation.
    pub size: Size,
    /// Rectangle, oval, circle, octagon, rounded rectangle or one [`PadShape::Custom`] polygon
    /// about the land centre, whose bounds are `size`.
    pub shape: PadShape,
    /// The plated drill of a through land. Its offset and slot angle are in the land's frame.
    #[cfg_attr(feature = "serde", serde(default))]
    pub drill: Option<Drill>,
    /// Whether the mask is open on the component face and on the opposite face.
    pub mask: [bool; 2],
    /// Mask expansion per edge; negative for a mask-defined land.
    pub mask_margin: Coord,
    /// Stencil opening on the component face.
    pub paste: Paste,
}

impl Land {
    /// A rectangular surface land with a mask opening of its own size and no paste.
    pub fn smd(contact: impl Into<String>, center: Point, size: Size) -> Self {
        Self {
            contact: contact.into(),
            center,
            rotation: 0,
            size,
            shape: PadShape::Rect,
            drill: None,
            mask: [true, false],
            mask_margin: 0,
            paste: Paste::None,
        }
    }

    /// A rectangular through land with a plated drill, open to the mask on both faces.
    pub fn through(contact: impl Into<String>, center: Point, size: Size, drill: Drill) -> Self {
        Self {
            drill: Some(drill),
            mask: [true, true],
            ..Self::smd(contact, center, size)
        }
    }
}

/// The stencil opening of a land.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Paste {
    /// No paste.
    None,
    /// One opening of the land's shape, smaller by this much per edge. Zero is a full opening
    /// and is written as an explicit zero margin.
    Inset(Coord),
    /// Separate openings instead of one over the land.
    Windows(Vec<Window>),
}

/// One stencil opening of a land.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Window {
    /// Centre from the land's centre, before the land's rotation.
    pub offset: Point,
    /// Size before rotation.
    pub size: Size,
    /// Shape, as for [`Land::shape`].
    pub shape: PadShape,
}

/// Separations, each measured edge to edge. The defaults are the smallest the checks accept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Minima {
    /// Between lands, and from holes and keep-outs to anything they must clear.
    pub copper_clearance: Coord,
    /// Between mask openings.
    pub mask_web: Coord,
    /// Between stencil openings.
    pub paste_web: Coord,
    /// Copper around a plated drill.
    pub annular_ring: Coord,
}

impl Default for Minima {
    fn default() -> Self {
        Self {
            copper_clearance: 1,
            mask_web: 1,
            paste_web: 1,
            annular_ring: 1,
        }
    }
}

/// The drawing around the lands.
///
/// The body is a rectangle on the fabrication layer (stroke [`Artwork::FABRICATION_STROKE`]).
/// The silkscreen is a rectangle ([`Artwork::SILK_STROKE`]) around the body, pads, mask
/// openings, holes and keep-outs, [`Minima::copper_clearance`] plus one silkscreen stroke
/// away. The courtyard is a rectangle ([`Artwork::COURTYARD_STROKE`]) around the silkscreen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Artwork {
    /// Whether to mark the first contact with a dot on the silkscreen rectangle. Turn it off
    /// for a part without polarity.
    pub first_contact_mark: bool,
    /// From the silkscreen rectangle to the courtyard.
    pub courtyard_margin: Coord,
}

impl Artwork {
    /// Line width of the body on the fabrication layer.
    pub const FABRICATION_STROKE: Coord = 50_000;
    /// Line width of the silkscreen.
    pub const SILK_STROKE: Coord = 100_000;
    /// Line width of the courtyard.
    pub const COURTYARD_STROKE: Coord = 50_000;
    /// Radius of the first contact's dot.
    pub const MARK_RADIUS: Coord = 90_000;
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            first_contact_mark: true,
            courtyard_margin: 250_000,
        }
    }
}

/// Where the package sits on the board. A bottom part is first mirrored in its own Y.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Placement {
    /// Package origin on the board.
    pub origin: Point,
    /// Component face.
    pub side: Side,
    /// Whole degrees counter-clockwise as seen from the top, 0 to 359.
    pub rotation: u16,
}

/// Placement of a 3D model on the package: rotated about X, then Y, then Z, then moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct ModelFrame {
    /// Offset after rotation; Z from the mounting face.
    pub offset: Point3,
    /// Whole degrees about X, Y and Z, −359 to 359.
    pub rotation: [i16; 3],
}

/// Whether the part is fitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Population {
    /// Fitted: the board has every stencil opening.
    #[default]
    Populated,
    /// Not fitted: the same copper, mask, holes and artwork without any paste.
    DoNotPopulate,
}

/// Builds the board of a recommendation.
///
/// The nominal pattern is checked whatever the population, so a part that is not fitted still
/// needs a valid stencil. The same input always gives the same board.
///
/// # Errors
/// When the spec breaks a limit or its geometry breaks a rule; see [`Rule`].
pub fn build(spec: &Spec, population: Population) -> Result<Board, Error> {
    limits::check(spec)?;
    board::build(spec, population)
}

/// Checks that `board` is exactly the board of a recommendation, by building it again.
///
/// # Errors
/// As [`build`], or [`Rule::BoardDiffers`] naming the first part that differs.
pub fn verify(spec: &Spec, board: &Board, population: Population) -> Result<(), Error> {
    let expected = build(spec, population)?;
    if expected == *board {
        return Ok(());
    }
    Err(board::difference(&expected, board))
}

/// Where the pickup centroid lies on the board.
///
/// # Errors
/// When the spec breaks a limit.
pub fn pickup_to_board(spec: &Spec) -> Result<Point, Error> {
    limits::check(spec)?;
    Ok(board::component(spec, Population::Populated).local_to_board(spec.pickup))
}

/// Where a point of the 3D model, already in nanometres, lies on the board. Z is measured from
/// the mounting face, up from the top of the board.
///
/// # Errors
/// When the spec breaks a limit or the point is out of range.
pub fn model_to_board(spec: &Spec, point: Point3) -> Result<Point3, Error> {
    limits::check(spec)?;
    limits::model_point(point)?;
    Ok(board::model_point(spec, point))
}

/// Why a recommendation was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The rule that failed.
    pub rule: Rule,
    /// What broke it.
    pub subject: Subject,
    /// The other party, for a rule between two features.
    pub other: Option<Subject>,
    /// What was expected.
    pub detail: String,
}

// anti-slop: allow(copied-block) -- `component` has an error of the same form, with its own rules and subjects
impl Error {
    fn new(rule: Rule, subject: Subject, detail: impl Into<String>) -> Self {
        Self {
            rule,
            subject,
            other: None,
            detail: detail.into(),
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

/// A rule of the profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Rule {
    /// The recommendation has another layout version than [`SCHEMA`].
    Schema,
    /// Too few or too many features.
    Count,
    /// A blank name or id.
    Blank,
    /// A repeated contact id, contact position or land.
    Duplicate,
    /// A land for a contact that does not exist.
    UnknownContact,
    /// A contact without a land, or a first contact that is not among the contacts.
    MissingContact,
    /// A length, position or angle outside its range.
    Range,
    /// A shape this profile does not support, or whose dimensions do not fit it.
    Shape,
    /// A ring that is open, collapsed or crosses itself, or voids that touch or escape.
    Topology,
    /// A drill, plating or hole that does not suit the mounting.
    Mounting,
    /// Mask or paste that does not suit the land.
    Opening,
    /// A contact outside its land, its mask opening or its drill.
    ContactFit,
    /// Too little copper around a drill.
    AnnularRing,
    /// Paste outside the exposed copper.
    PasteFit,
    /// Copper too close to other copper.
    CopperClearance,
    /// Mask openings too close together.
    MaskWeb,
    /// Stencil openings too close together.
    PasteWeb,
    /// A free hole too close to copper, a mask opening or another hole.
    HoleClearance,
    /// A keep-out too close to copper or a free hole.
    KeepoutClearance,
    /// The board is not the one the recommendation builds.
    BoardDiffers,
}

/// What an [`Error`] is about.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Subject {
    /// The recommendation as a whole.
    Spec,
    /// A contact, by id.
    Contact(String),
    /// The land of a contact.
    Land(String),
    /// A stencil window of a land, counted from 0.
    Window {
        /// The land's contact.
        land: String,
        /// Which window.
        index: usize,
    },
    /// A free hole, counted from 0.
    Hole(usize),
    /// A keep-out, counted from 0.
    Keepout(usize),
    /// A part of a board, such as `pads[3]`.
    Board(String),
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Subject::Spec => write!(f, "recommendation"),
            Subject::Contact(id) => write!(f, "contact {id}"),
            Subject::Land(id) => write!(f, "land {id}"),
            Subject::Window { land, index } => write!(f, "land {land} window {index}"),
            Subject::Hole(i) => write!(f, "hole {i}"),
            Subject::Keepout(i) => write!(f, "keepout {i}"),
            Subject::Board(part) => write!(f, "board {part}"),
        }
    }
}
