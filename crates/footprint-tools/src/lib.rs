//! Generates PCB footprints and 3D package models from dimension tables.
//!
//! A [`Spec`] describes a package the way its datasheet does: a family (chip, gull-wing,
//! no-lead, BGA or custom), the dimension table with minimum, nominal and maximum values, the
//! pin map (missing, merged and renumbered pins, the exposed pad) and the body markings.
//! [`generate`] turns it into a [`Footprint`] (IPC-7352 lands, silkscreen, fabrication drawing
//! and courtyard) and a [`Model`] built from the chosen [`Pick`] of every dimension, so the
//! same spec yields the least-material, nominal and most-material models.
//!
//! Built-in JEDEC and EIA outlines ([`jedec`]) give the dimensions of common packages; a
//! datasheet table read from a PDF ([`table`]) overrides them row by row.
//!
//! [`explicit`] is for a caller that already has a land pattern and wants exactly that one on a
//! board: it calculates and styles nothing. Its `Spec`, `Land` and `Error` are its own and have
//! nothing to do with the types of the same names here.
//!
//! [`component`] is the same for 3D models: exact solids from a dimensioned drawing, or existing
//! ECAD models with their placement, both with their contacts named.
//!
//! [`carrier`] draws such a component on its reel, loaded in the first pockets of the tape.
//!
//! ```
//! use std::collections::BTreeMap;
//! use footprint_tools::{Pick, Spec, export, generate};
//!
//! // An SOIC-8 whose datasheet gives its own height and lead width.
//! let spec = Spec::from_toml(
//!     r#"
//!     jedec = "MS-012-AA"
//!     [dims]
//!     A = "1.75 MAX"
//!     b = [0.33, 0.51]
//!     "#,
//! )?;
//! let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
//! assert_eq!(made.footprint.name, "SOIC127P600X175-8N");
//! assert_eq!(made.footprint.lands.len(), 8);
//!
//! let info = export::step::StepInfo { name: made.footprint.name.clone(), ..Default::default() };
//! let step = export::step::write(&made.model, &info);
//! let drawing = export::svg::write(&made.footprint);
//! # assert!(step.starts_with("ISO-10303-21") && drawing.starts_with("<svg"));
//! # Ok::<(), footprint_tools::Error>(())
//! ```
//!
//! # From spec to files
//!
//! | Step | Modules |
//! | --- | --- |
//! | Write or read a spec | [`spec`], [`dim`], [`jedec`] |
//! | Get one from a package name | [`lookup`] |
//! | Draft one from a datasheet | [`table`], [`drawing`], `pdf` |
//! | Tell which datasheet it is | [`datasheet`] |
//! | Lay out the package | [`ipc`] for the lands, giving a [`Package`] |
//! | Draw the footprint | [`footprint`], and [`shape`] for drawings of its own |
//! | Build the 3D model | [`model`] from [`solid`], or [`supplied`] for a manufacturer's |
//! | Name and colour its parts | [`parts`] |
//! | Draw a symbol, its footprint and model together | `part` |
//! | Model a part whose contacts are given | [`component`] |
//! | Take it apart for simulation | [`elements`] |
//! | Show it on its reel | [`carrier`] |
//! | Change a footprint of a library | [`edit`] |
//! | Write files | [`export`], and [`ecad`] for the KiCad and Altium writers and the viewers |
//! | Make the files of a KiCad or Altium library | `library` |
//!
//! [`generate`] and [`generate_with`] do the middle steps; the modules behind them are public for
//! callers that need one alone, such as [`ipc::Ipc::pair`]. [`Settings`] holds the house style.
//!
//! Lengths are millimetres, X right and Y up seen from the top, Z up from the board's surface.
//! Pin 1 is at the top left and numbers run counter-clockwise. The
//! [specifications](https://github.com/FlamboyantEngineer/footprint-tools-rust/tree/HEAD/specs)
//! state every rule, default and limit.
//!
//! # Features
//!
//! None is on by default.
//!
//! - `serde`: write what is made as data, and store an [`explicit`] recommendation. A [`Spec`] is
//!   JSON or TOML without it.
//! - `symbols`: draw schematic symbols with named electrical pins and custom artwork.
//! - `pdf`: the module `pdf`, which reads the pages of a datasheet.
//! - `pdf-render`: `pdf`, and pictures of the pages.
//! - `models`: `supplied::place`, for supplied VRML and STL models, and `supplied::to_step`.
//! - `step`: `models`, and STEP files with the colours of their parts.
//! - `kicad`, `altium`: the module `library`, with the files of such a library.
//! - `symbols` with `models`: the module `part`, which draws a whole part with its checks.

#![cfg_attr(
    not(test),
    warn(
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::unwrap_in_result,
        clippy::unwrap_used
    )
)]

mod area;
mod boolean;
pub mod carrier;
pub mod codes;
pub mod component;
mod cover;
pub mod datasheet;
pub mod dim;
pub mod drawing;
pub mod ecad;
pub mod edit;
pub mod elements;
pub mod explicit;
pub mod export;
#[cfg(feature = "models")]
mod faceted;
mod family;
pub mod footprint;
mod inside;
pub mod ipc;
pub mod jedec;
pub mod kinds;
#[cfg(any(feature = "kicad", feature = "altium"))]
pub mod library;
pub mod lookup;
pub mod model;
mod naming;
pub mod package;
pub mod panel;
#[cfg(feature = "symbols")]
pub mod part;
pub mod parts;
#[cfg(feature = "pdf")]
pub mod pdf;
mod pinmap;
pub mod plan;
mod plane;
mod resistance;
mod rows;
mod schema;
mod seat;
pub mod shape;
pub mod solid;
pub mod spec;
pub mod supplied;
#[cfg(feature = "symbols")]
pub mod symbol;
pub mod table;
mod thread;
mod validate;
mod visible;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ecad_model::Diagnostic;

pub use dim::{Dim, Pick, Table};
pub use footprint::Footprint;
pub use model::Model;
pub use package::Package;
pub use spec::{Settings, Spec};

// The examples of the README compile and run with the documentation tests.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;

/// Errors of spec reading and generation. [`Error::at`] says which field of the spec is wrong.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// The family needs a dimension the table lacks.
    MissingDimension(String),
    /// Neither a family nor a built-in outline is given.
    NoFamily,
    /// One field of the spec does not make sense.
    Field {
        /// Its path, such as `dims.E`, `body.color` or `footprint.holes[1]`.
        at: String,
        /// What is wrong, in words that name the field too.
        message: String,
    },
    /// The spec does not make sense as a whole, or what is made from it is impossible.
    Invalid(String),
    /// The spec file does not parse.
    Parse(String),
    /// An unknown JEDEC outline.
    UnknownOutline(String),
    /// A package name that does not say which package it is, and why.
    UnknownName(String),
    /// A supplied 3D model that cannot be used.
    Model(supplied::ModelError),
}

impl From<supplied::ModelError> for Error {
    fn from(e: supplied::ModelError) -> Self {
        Self::Model(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingDimension(s) => write!(f, "the dimension table has no row {s:?}"),
            Error::NoFamily => write!(f, "invalid spec: no family and no jedec outline"),
            Error::Field { message, .. } => write!(f, "invalid spec: {message}"),
            Error::Invalid(s) => write!(f, "invalid spec: {s}"),
            Error::Parse(s) => write!(f, "cannot read the spec: {s}"),
            Error::UnknownName(s) => write!(f, "no package from this name: {s}"),
            Error::UnknownOutline(s) => write!(f, "no built-in outline {s:?}"),
            Error::Model(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// The field of the spec that is wrong, by its path, for a form that marks it. `None` when no
    /// single field is.
    ///
    /// ```
    /// use std::collections::BTreeMap;
    /// use footprint_tools::{Pick, Spec, generate};
    ///
    /// let spec = Spec::from_toml("jedec = 'MS-012-AA'\ndims = { E = [6.0, 5.0, 4.0] }")?;
    /// let error = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap_err();
    /// assert_eq!(error.at().as_deref(), Some("dims.E"));
    /// # Ok::<(), footprint_tools::Error>(())
    /// ```
    pub fn at(&self) -> Option<Cow<'_, str>> {
        match self {
            Error::MissingDimension(row) => Some(format!("dims.{row}").into()),
            Error::NoFamily => Some("family".into()),
            Error::UnknownOutline(_) => Some("jedec".into()),
            Error::Field { at, .. } => Some(at.into()),
            Error::Invalid(_) | Error::Parse(_) | Error::UnknownName(_) | Error::Model(_) => None,
        }
    }

    pub(crate) fn field(at: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Field {
            at: at.into(),
            message: message.into(),
        }
    }
}

/// Of the shapes and symbols of `schematic-tools`, without its words for the kind of error.
impl From<schematic_tools::Error> for Error {
    fn from(e: schematic_tools::Error) -> Self {
        match e {
            schematic_tools::Error::Parse(why) => Self::Parse(why),
            other => Self::Invalid(other.reason()),
        }
    }
}

impl Spec {
    /// Reads a TOML spec. The keys are in the [`spec`] module and in [`spec::GUIDE`].
    ///
    /// ```
    /// use footprint_tools::{Error, Spec};
    ///
    /// let spec = Spec::from_toml("jedec = 'SOT-23'\ndims = { A = '1.12 MAX' }")?;
    /// assert_eq!(spec.dims.get("A").and_then(|a| a.max), Some(1.12));
    /// // Unknown keys are errors.
    /// assert!(matches!(Spec::from_toml("jedce = 'SOT-23'"), Err(Error::Parse(_))));
    /// # Ok::<(), Error>(())
    /// ```
    ///
    /// # Errors
    /// [`Error::Parse`] when the text is not a valid spec. Whether its numbers make sense is
    /// checked when generating.
    #[cfg(feature = "toml")]
    pub fn from_toml(text: &str) -> Result<Spec, Error> {
        toml::from_str(text).map_err(|e| Error::Parse(e.to_string()))
    }

    /// Reads a JSON spec, which may start with a byte order mark.
    ///
    /// # Errors
    /// When the text is not a valid spec.
    pub fn from_json(text: &str) -> Result<Spec, Error> {
        // Windows programs put a byte order mark in front, which TOML takes and JSON does not.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        serde_json::from_str(text).map_err(|e| Error::Parse(e.to_string()))
    }

    /// Writes the spec as TOML.
    ///
    /// # Errors
    /// When TOML cannot hold a value of it.
    #[cfg(feature = "toml")]
    pub fn to_toml(&self) -> Result<String, Error> {
        toml::to_string(self).map_err(|e| Error::Invalid(format!("cannot write the spec: {e}")))
    }

    /// The form of the body: its own, or that of the built-in outline it is made from. `None` is the
    /// usual one of the family.
    pub fn form(&self) -> Option<spec::Form> {
        let outline = || jedec::find(self.jedec.as_ref()?)?.form;
        self.body.form.or_else(outline)
    }

    /// The family, table and pin map after the JEDEC outline has filled the gaps, in
    /// millimetres.
    ///
    /// # Errors
    /// [`Error::UnknownOutline`], or [`Error::NoFamily`].
    pub fn resolved(&self) -> Result<(spec::Family, Table, spec::PinMap), Error> {
        let (mut table, mut pins) = (self.dims.clone(), self.pins.clone());
        let (family, _) = self.resolve_into(&mut table, &mut pins)?;
        Ok((family, table, pins))
    }

    /// Resolve the table and pin map in the caller's copy. Generation also needs the outline
    /// for its form, colours, tags and body settings.
    fn resolve_into(
        &self,
        table: &mut Table,
        pins: &mut spec::PinMap,
    ) -> Result<(spec::Family, Option<&'static jedec::Outline>), Error> {
        table.convert_to_mm(self.units);
        let outline = self
            .jedec
            .as_ref()
            .map(|id| jedec::find(id).ok_or_else(|| Error::UnknownOutline(id.clone())))
            .transpose()?;
        let family = self
            .family
            .as_ref()
            .or_else(|| outline.map(|o| &o.family))
            .ok_or(Error::NoFamily)?;
        if let Some(o) = outline {
            let mut defaults = o.table();
            // Read the aliases before changing the table: a turned drawing can swap two symbols.
            if !self.aliases.is_empty() {
                let renamed: Vec<_> = self
                    .aliases
                    .iter()
                    .filter_map(|(symbol, name)| Some((name, *defaults.get(symbol)?)))
                    .collect();
                defaults.0.retain(|s, _| !self.aliases.contains_key(s));
                for (name, d) in renamed {
                    defaults.0.entry(name.clone()).or_insert(d);
                }
            }
            table.fill_from(&defaults);
            if family == &o.family {
                let base = o.pins();
                // A list of every position's number says which are empty too.
                if pins.missing.is_empty() && pins.numbers.is_empty() {
                    pins.missing = base.missing;
                }
                // Numbers that the spec gives stay, those of a joined pad too: renaming comes after
                // both.
                if pins.rename.is_empty() && pins.numbers.is_empty() {
                    pins.rename = base.rename;
                    for joined in &pins.merge {
                        if pinmap::given(joined.number.as_deref()).is_some() {
                            pins.rename.retain(|id, _| !joined.pins.contains(id));
                        }
                    }
                }
                if pins.numbers.is_empty() {
                    pins.numbers = base.numbers;
                }
                pins.exposed.number = pins.exposed.number.take().or(base.exposed.number);
                if pins.extra.is_empty() {
                    let row = |symbol: &str| {
                        let name = self.aliases.get(symbol).map_or(symbol, String::as_str);
                        table.get(name).copied()
                    };
                    pins.extra = o.own_pads([row("E"), row("D")]);
                }
                for (k, v) in base.overrides {
                    let own = pins.overrides.entry(k).or_default();
                    own.size = own.size.or(v.size);
                    own.offset = own.offset.or(v.offset);
                    own.shape = own.shape.or(v.shape);
                    own.land_width = own.land_width.or(v.land_width);
                    own.lead_width = own.lead_width.or(v.lead_width);
                    own.lead_offset = own.lead_offset.or(v.lead_offset);
                }
            }
        }
        // The four lands of a block at a right angle are one piece of metal.
        let block = matches!(family, spec::Family::Standoff { .. }) && family.positions() > 1;
        if block && pins.merge.is_empty() && pins.numbers.is_empty() && pins.rename.is_empty() {
            pins.merge.push(spec::Merge {
                pins: (1..=family.positions()).map(|i| i.to_string()).collect(),
                pad: spec::PadJoin::Separate,
                ..spec::Merge::default()
            });
        }
        Ok((family.clone(), outline))
    }
}

/// Everything generated from a spec for one pick. With the feature `serde` it can be written as data,
/// but for the 3D model, which has [files](export) of its own.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Generated {
    /// The resolved package.
    pub package: Package,
    /// The footprint (the same for every pick).
    pub footprint: Footprint,
    /// The 3D model of this pick.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub model: Model,
    /// The pick.
    pub pick: Pick,
    /// Marking parameter values used.
    pub values: BTreeMap<String, String>,
    /// The largest body, which the footprint outlines.
    pub largest: package::Body,
    /// Whether pin 1 or the polarity is marked.
    pub polarized: bool,
    /// What the author of the spec should know: lands that are shorter than the density level
    /// asks for, and entries of the spec that this family does not use. [`codes`] has their codes.
    pub notes: Vec<Diagnostic>,
}

impl Generated {
    /// The origin of a component of this package, in the frame of its footprint and
    /// [`model`](Self::model): the middle of the largest body with what sticks out of it. A tab or
    /// a row of pins at one side leaves it off the origin of the footprint. The lands of
    /// [`explicit::from_generated`] and the parts of [`component::from_generated`] are about it.
    pub fn body_origin(&self) -> [f64; 2] {
        seat::origin(self)
    }

    /// The model about [`body_origin`](Self::body_origin): what the STEP file of a component of
    /// this package is written from.
    pub fn model_about_body(&self) -> Model {
        let [x, y] = self.body_origin();
        self.model.clone().moved([-x, -y, 0.0])
    }

    /// The numbers of the solder balls.
    pub(crate) fn balls(&self) -> BTreeSet<&str> {
        let balls = (self.package.leads()).filter(|(_, l)| matches!(l, package::Lead::Ball { .. }));
        balls.map(|(number, _)| number).collect()
    }
}

impl Spec {
    /// Whether the lands come from a drawing and so are the same at every density level: those of
    /// a custom package always do, those of a grid, a tab or holes never, and others with
    /// [`footprint.drawn`](spec::FootprintOptions::drawn).
    pub fn lands_are_drawn(&self) -> bool {
        let family = self
            .family
            .as_ref()
            .or_else(|| Some(&jedec::find(self.jedec.as_ref()?)?.family));
        self.drawn_for(family)
    }

    fn drawn_for(&self, family: Option<&spec::Family>) -> bool {
        match family {
            Some(spec::Family::Custom { .. }) => true,
            Some(family) if !family.takes_drawn_lands() => false,
            _ => self.footprint.drawn.is_some(),
        }
    }
}

/// What [`Generated::notes`] says about a spec. `shortened` when lead lands were.
fn notes(
    spec: &Spec,
    family: &spec::Family,
    form: Option<spec::Form>,
    shortened: bool,
    settings: &Settings,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if shortened {
        let text = format!(
            "the lead lands are shortened to end {} mm from the exposed pad: check the heel joints",
            settings.exposed_clearance()
        );
        out.push(Diagnostic::warning(codes::LANDS_SHORTENED, text));
    }
    let read: Vec<&str> = (family.reads(form))
        .map(|r| spec.aliases.get(r.symbol).map_or(r.symbol, String::as_str))
        .collect();
    // Bottom terminals, which extra pads of any family can have, are as thick as `A3`.
    let terminals = spec.pins.extra.iter().any(|p| !p.terminals.is_empty());
    let a3 = spec.aliases.get("A3").map_or("A3", String::as_str);
    let unused: Vec<&str> = (spec.dims.0.keys().map(String::as_str))
        .filter(|k| !(read.contains(k) || terminals && *k == a3))
        .collect();
    if !unused.is_empty() {
        let text = format!("rows not used by this family: {}", unused.join(", "));
        let note = Diagnostic::warning(codes::UNUSED_ROW, text);
        out.push(unused.into_iter().fold(note, Diagnostic::about));
    }
    let grid = matches!(
        family,
        spec::Family::Bga { .. } | spec::Family::GridArray { .. }
    );
    let bare: Vec<&str> = (spec.pins.extra.iter())
        .filter(|p| p.drill.is_none() && p.lead_height.is_none() && p.terminals.is_empty())
        .map(|p| p.number.trim())
        .filter(|n| !n.is_empty())
        .collect();
    if grid && !bare.is_empty() {
        let text = format!(
            "extra pads without a contact in the 3D model: {}",
            bare.join(", ")
        );
        let note = Diagnostic::warning(codes::PAD_WITHOUT_CONTACT, text);
        out.push(bare.into_iter().fold(note, Diagnostic::about));
    }
    // Whether it is an error was checked before.
    out.extend(family.check_prefix().ok().flatten());
    let mut unused = |key: &str| {
        let text = format!("{key} is not used by this family");
        out.push(Diagnostic::warning(codes::UNUSED_KEY, text).about(key));
    };
    if !family.takes_drawn_lands() && spec.footprint.drawn.is_some() {
        unused("footprint.drawn");
    }
    if !family.takes_board_tolerances() {
        let ipc = &spec.footprint.ipc;
        if ipc.fabrication.is_some() {
            unused("footprint.ipc.fabrication");
        }
        if ipc.placement.is_some() {
            unused("footprint.ipc.placement");
        }
    }
    let asked = spec::ExposedPad {
        omit: false,
        ..spec.pins.exposed.clone()
    };
    if asked != spec::ExposedPad::default() && !family.takes_exposed_pad() {
        unused("pins.exposed");
    }
    out
}

/// Generates the footprint and the model of a spec for one pick in the default house style.
/// `values` override the spec's marking parameters.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::{Pick, Spec, generate};
///
/// let spec = Spec::from_toml("jedec = '0805'")?;
/// let values = BTreeMap::from([("resistance".to_owned(), "4k7".to_owned())]);
/// let [least, most] = [Pick::Min, Pick::Max].map(|pick| generate(&spec, pick, &values));
/// let (least, most) = (least?, most?);
/// assert_eq!(least.footprint, most.footprint);
/// assert!(least.model.bounds().1[0] < most.model.bounds().1[0]);
/// assert_eq!(least.model.markings[0].text, "4701");
/// # Ok::<(), footprint_tools::Error>(())
/// ```
///
/// # Errors
/// When the spec is incomplete or inconsistent: [`Error::MissingDimension`],
/// [`Error::UnknownOutline`] or [`Error::Invalid`].
pub fn generate(
    spec: &Spec,
    pick: Pick,
    values: &BTreeMap<String, String>,
) -> Result<Generated, Error> {
    generate_with(spec, pick, values, &Settings::default())
}

/// Like [`generate`], with the house style `settings`.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::ipc::Density;
/// use footprint_tools::spec::Naming;
/// use footprint_tools::{Pick, Settings, Spec, generate_with};
///
/// let spec = Spec::from_toml("jedec = 'MS-012-AA'")?;
/// let settings = Settings { density: Density::C, naming: Naming::Kicad, ..Settings::default() };
/// let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings)?;
/// assert_eq!(made.footprint.name, "SOIC-8_3.9x4.9mm_P1.27mm_DensityC");
/// # Ok::<(), footprint_tools::Error>(())
/// ```
///
/// # Errors
/// As [`generate`].
pub fn generate_with(
    spec: &Spec,
    pick: Pick,
    values: &BTreeMap<String, String>,
    settings: &Settings,
) -> Result<Generated, Error> {
    let mut resolved = spec.clone();
    let (family, built_in) = spec.resolve_into(&mut resolved.dims, &mut resolved.pins)?;
    let dims = family::Dims {
        table: &resolved.dims,
        aliases: &spec.aliases,
        family: &family,
        form: spec.body.form.or_else(|| built_in.and_then(|o| o.form)),
    };
    validate::spec(&resolved, &dims)?;
    validate::settings(settings)?;
    let pinmap = &resolved.pins;
    // What a drawing gives does not change with the density level.
    let drawn = spec.drawn_for(Some(&family));
    let density = spec.footprint.ipc.density.unwrap_or(if drawn {
        ipc::Density::default()
    } else {
        settings.density
    });
    let ipc = ipc::IpcOverrides {
        density: Some(density),
        heels: spec.footprint.ipc.heels.or(Some(settings.heels)),
        ..spec.footprint.ipc
    };
    let polarized = spec.polarized.unwrap_or_else(|| family.polarized());
    let bands = resistor_bands(spec, &family, values)?;
    let mut body = resolved.body;
    let cut = built_in.and_then(|o| o.chamfer);
    body.pin1_chamfer = body.pin1_chamfer.or(cut);
    let bare = matches!(family, spec::Family::Custom { .. });
    if body.at.is_some() && !bare {
        return Err(Error::field(
            "body.at",
            "body.at is for the family custom: the leads of the others are about the origin",
        ));
    }
    if bare && pinmap.extra.iter().any(|p| !p.terminals.is_empty()) {
        // A body with terminals under it has upright sides.
        body.draft = body.draft.or(Some(0.0));
    }
    let exit = built_in.and_then(|o| o.lead_exit);
    body.lead_exit = body.lead_exit.or(exit);
    let corner = built_in.and_then(|o| o.cut_corner);
    body.cut_corner = body.cut_corner.or(corner);
    // A family without one says so in a note.
    let no_pad = spec::ExposedPad::default();
    let opts = family::Options {
        bands: &bands,
        form: dims.form,
        ipc: &ipc,
        drawn: spec.footprint.drawn.as_ref(),
        body: &body,
        shape: spec.footprint.shape,
        paste_margin: spec.footprint.paste_margin.unwrap_or(0.0),
        exposed: if family.takes_exposed_pad() {
            &pinmap.exposed
        } else {
            &no_pad
        },
        settings,
        through: &spec.footprint.through,
        polarized,
        listed: built_in.is_some_and(|o| o.family == family),
    };
    let mut raw = family::generate(&family, &dims, pick, &opts)?;
    match family {
        spec::Family::Tab { .. } => family::cut_leads(&mut raw, pinmap, &dims, pick),
        spec::Family::Header { .. } | spec::Family::DualInLine { .. } => {
            family::block_openings(&mut raw, pinmap);
        }
        _ => {}
    }
    // Bottom terminals are inside the body, as those of a no-lead family are.
    let a3 = spec.aliases.get("A3").map_or("A3", String::as_str);
    let terminal = (dims.table.get(a3).map_or(0.2, |a3| a3.pick(pick))).min(raw.body.z1 * 0.9);
    let widened = (pinmap.overrides.values()).any(|o| o.lead_width.is_some());
    let usual = if widened {
        Some(family::generate(&family, &dims, Pick::Nom, &opts)?)
    } else {
        None
    };
    let (pins, joined) = pinmap::apply(&raw, usual.as_ref(), pinmap, pick, terminal, settings)?;
    if pins.is_empty() && !matches!(family, spec::Family::Custom { .. }) {
        return Err(Error::Invalid("the package has no pads".into()));
    }
    // A mechanical body has no first contact to distinguish on the silk or the model.
    let polarized = polarized && !pins.is_empty();
    validate::made(spec, &raw, &pins)?;
    if spec.pins.extra.is_empty() {
        validate::own_pads(spec, &raw.body, pick, &pinmap.extra, &pins)?;
    }
    if !drawn {
        let kept = pinmap::present(&raw, pinmap).map(|(_, slot)| slot);
        validate::contacts_on_body(&family, &raw.body, kept)?;
    }
    // The exposed pad is one of them, and so is an extra pad called `EP`.
    let numbered = pins.len();
    // `T345` or `T345X200`: the exposed pad's size, last before the density level.
    let thermal = raw.exposed.as_ref().map_or(String::new(), |(land, _)| {
        let [x, y] = land.size.map(family::hundredths);
        if x == y {
            format!("T{x}")
        } else {
            format!("T{x}X{y}")
        }
    });
    let whole = ["{s}", "{f}"].iter().any(|end| raw.ipc_stem.contains(end));
    let ipc_name = if whole {
        (raw.ipc_stem)
            .replace("{n}", &numbered.to_string())
            .replace("{s}", &density.suffix().to_string())
            .replace("{f}", &format!("{density:?}"))
    } else if raw.ipc_stem.contains("{n}") {
        format!(
            "{}{}",
            raw.ipc_stem.replace("{n}", &numbered.to_string()),
            density.suffix()
        )
    } else {
        format!("{}-{numbered}{thermal}{}", raw.ipc_stem, density.suffix())
    };
    let package = Package {
        pins,
        body: raw.body.clone(),
        courtyard_excess: raw.courtyard,
        ipc_name: ipc_name.clone(),
        reads_down: raw.reads_down
            && spec.body.marking_direction.unwrap_or(settings.markings)
                == spec::MarkingDirection::Along,
        pitch: raw.pitch,
        removed_pin1: removed_pin1(&family, &raw, pinmap),
    };
    let palette = palette(spec, &dims, built_in);
    let leads = model::leads(&package, palette)?;
    let mut notes = notes(spec, &family, opts.form, raw.shortened, settings);
    notes.extend(raw.notes.iter().cloned());
    notes.extend(pinmap::misnamed(&raw, pinmap, &spec.pins));
    notes.extend(joined);
    notes.extend(pinmap::overlaps(&package));
    let present = pinmap::present(&raw, pinmap).count();
    // The footprint outlines the largest body.
    let largest = if pick == Pick::Max {
        raw
    } else {
        family::generate(&family, &dims, Pick::Max, &opts)?
    };
    validate::parting(&body, &largest.body)?;
    // The IPC name ends in the density level; other names tell when it is not the nominal one.
    let level = if density == ipc::Density::B {
        String::new()
    } else {
        format!("_Density{density:?}")
    };
    let given = spec.name.trim();
    let name = if !given.is_empty() {
        // Libraries keep a footprint in a file of its name.
        export::safe_name(given) + &level
    } else if settings.naming == spec::Naming::Kicad {
        let extra = pinmap.extra.iter().filter(|p| p.number != "EP").count();
        naming::kicad(spec, &family, &dims, &package, present + extra) + &level
    } else {
        ipc_name.clone()
    };
    let mut description = resolved.description;
    if description.is_empty() {
        description = if drawn {
            format!("{ipc_name}, lands as drawn")
        } else {
            let heels = match ipc.heels {
                Some(ipc::Heels::Equation) => ", inner pad edges by equation 3-6",
                _ => "",
            };
            format!("{ipc_name}, IPC-7352 density level {density:?}{heels}")
        };
    }
    let mut tags = resolved.footprint.tags;
    if let Some(j) = built_in {
        tags.push(j.id.clone());
    }
    let smallest;
    let draw = footprint::DrawOptions {
        silk: match settings.silkscreen {
            spec::Silkscreen::Outer => footprint::SilkOutline::Outer,
            spec::Silkscreen::Edge => footprint::SilkOutline::Edge,
            spec::Silkscreen::Under => {
                let least = family::generate(&family, &dims, Pick::Min, &opts)?.body;
                let usual = family::generate(&family, &dims, Pick::Nom, &opts)?.body;
                smallest = least.within(&usual);
                footprint::SilkOutline::Under(&smallest)
            }
        },
        silk_width: (spec.footprint.silk_width)
            .or(settings.silk_width)
            .unwrap_or(Settings::SILK_WIDTH),
        silk_clearance: spec.footprint.silk_clearance.unwrap_or(0.2),
        pin1_corner: settings.silk_pin1_corner && largest.body.cathode.is_none(),
        polarized,
        mark: match &family {
            // The corner of the outline alone tells the first pin.
            spec::Family::Header { .. } => footprint::Pin1Silk::Bare,
            spec::Family::Dfn { .. } | spec::Family::NoLeadDual { .. } => {
                footprint::Pin1Silk::Corner
            }
            spec::Family::Axial { .. } if largest.body.cathode.is_some() => {
                footprint::Pin1Silk::Bare
            }
            spec::Family::Radial { prefix, .. } if prefix.starts_with("CAPPRD") => {
                match settings.silk_polarity {
                    spec::SilkPolarity::Plus => footprint::Pin1Silk::Plus,
                    spec::SilkPolarity::Half => footprint::Pin1Silk::Half,
                }
            }
            _ => footprint::Pin1Silk::Dot,
        },
        fab_width: settings.fab_width.unwrap_or(Settings::FAB_WIDTH),
        courtyard_width: (settings.courtyard_width).unwrap_or(Settings::COURTYARD_WIDTH),
        text_height: settings.text_height,
    };
    let holes = &[spec.footprint.holes.as_slice(), &largest.holes].concat();
    // Those of the spec come first.
    if let Some((i, h)) = (holes.iter().enumerate()).find(|(_, h)| !h.is_drillable()) {
        let message = match h.slot_length {
            Some(l) => format!(
                "a slot {} mm wide and {l} mm long must be longer than wide after rounding to nanometres",
                h.diameter
            ),
            None => format!("a hole of {} mm cannot be drilled", h.diameter),
        };
        return Err(if i < spec.footprint.holes.len() {
            Error::field(format!("footprint.holes[{i}]"), message)
        } else {
            Error::Invalid(message)
        });
    }
    let (mut fp, left_out) = footprint::build(
        &name,
        &description,
        &tags,
        &package,
        holes,
        &largest.body,
        draw,
    );
    notes.extend(left_out);
    let artwork = shape::graphics(&spec.footprint.drawings, "footprint.drawings")?;
    if !(artwork.is_empty() && spec.footprint.omit_drawings.is_empty()) {
        fp.draw(artwork, &spec.footprint.omit_drawings);
    }
    // The terminals of a chip can stand higher than its body.
    for slot in &largest.slots {
        match &slot.lead {
            package::Lead::EndCap { max, .. } => fp.height = fp.height.max(max[2]),
            package::Lead::Formed { shapes, .. }
                if matches!(
                    family,
                    spec::Family::Chip { .. }
                        | spec::Family::ChipArray { .. }
                        | spec::Family::ChipFeedthrough { .. }
                ) =>
            {
                for shape in shapes {
                    if let package::Shape::Prism { z1, .. } = shape {
                        fp.height = fp.height.max(*z1);
                    }
                }
            }
            _ => {}
        }
    }
    let mut all_values = spec.values.clone();
    all_values.entry("part".into()).or_insert_with(|| {
        if given.is_empty() {
            name.clone()
        } else {
            format!("{given}{level}")
        }
    });
    for (k, v) in values {
        all_values.insert(k.clone(), v.clone());
    }
    let marked = built_in.is_none_or(|o| o.pin1_mark);
    let pin1 = match &spec.pin1 {
        Some(mark) if !package.pins.is_empty() => mark.clone(),
        // Cans, bands, stripes and square pads tell the orientation of the others.
        None if polarized && marked && package.body.has_mark() => spec::Pin1Mark::default(),
        _ => spec::Pin1Mark::None,
    };
    let mut markings = spec.markings.clone();
    let mut code = None;
    let small = resistor_size(&family, &dims);
    let marked_by_value = small.is_some() || has_bands(&family) && spec.body.bands.is_none();
    if marked_by_value && (all_values.get("resistance")).is_some_and(|v| !v.trim().is_empty()) {
        (all_values.entry("tolerance".into())).or_insert_with(|| USUAL_TOLERANCE.to_owned());
    }
    if let Some(small) = small {
        code = resistance_code(&all_values, small)?;
        if code.is_some() && markings.is_empty() {
            markings.push(spec::Marking {
                name: "resistance".into(),
                text: "{resistance_code}".into(),
                ..spec::Marking::default()
            });
        }
    }
    if let Some((i, m)) = (markings.iter().enumerate()).find(|(_, m)| !package.body.takes(m.face)) {
        return Err(Error::field(
            format!("markings[{i}]"),
            cannot_mark(&package.body, m),
        ));
    }
    let mut fields = all_values.clone();
    fields.extend(code.map(|c| ("resistance_code".into(), c)));
    // The same corner as on the footprint.
    let mirror = footprint::pin1_mirror(&package, &largest.body);
    let mut model = model::build_on(&package, leads, &pin1, mirror, &markings, &fields, palette);
    if let Some(asked) = &spec.inside {
        notes.extend(inside::add(asked, &family, &package, &mut model.solids)?);
    }
    // The colours of a supplied model are for its own parts.
    if let Some(own) = spec.model.as_ref().filter(|m| m.file.is_empty()) {
        parts::color_model(&mut model, &own.colors)?;
    }
    Ok(Generated {
        package,
        footprint: fp,
        model,
        pick,
        values: all_values,
        largest: largest.body,
        polarized,
        notes,
    })
}

/// Why a line of markings has no place on this body.
fn cannot_mark(body: &package::Body, line: &spec::Marking) -> String {
    let sides: Vec<&str> = body.panels().iter().map(|p| p.face.name()).collect();
    match line.face {
        _ if sides.is_empty() => {
            "this package has no surface for markings: remove them from the spec".into()
        }
        Some(face) => format!(
            "a marking is on the {} of the body, which takes markings on: {}",
            face.name(),
            sides.join(", ")
        ),
        None => String::new(),
    }
}

/// Whether a chip resistor is a small one (0603), or `None` for other parts and for
/// resistors too small to print on.
fn resistor_size(family: &spec::Family, dims: &family::Dims) -> Option<bool> {
    let spec::Family::Chip { prefix } = family else {
        return None;
    };
    let length = dims.get("L")?.nominal();
    (prefix.starts_with("RES") && length > 1.45).then_some(length < 1.8)
}

/// The value a resistor is marked with, by its path in a spec.
const RESISTANCE: &str = "values.resistance";

/// Whether the part is a resistor with colour bands: a round one with a lead or cap at each end.
fn has_bands(family: &spec::Family) -> bool {
    matches!(family, spec::Family::Axial { prefix, .. } | spec::Family::Melf { prefix }
        if prefix.starts_with("RES") && !prefix.starts_with("RESAR"))
}

/// The place of pin 1 of a header that does not have it.
fn removed_pin1(family: &spec::Family, raw: &family::Raw, pins: &spec::PinMap) -> Option<[f64; 2]> {
    let first = raw.slots.first()?;
    let header = matches!(family, spec::Family::Header { .. });
    let gone = pinmap::present(raw, pins).next().is_none_or(|(i, _)| i > 0);
    (header && gone).then_some(first.land.center)
}

/// The colour bands of a resistor: those of the spec, or those of the values `resistance`,
/// `tolerance` and `tempco`.
fn resistor_bands(
    spec: &Spec,
    family: &spec::Family,
    values: &BTreeMap<String, String>,
) -> Result<Vec<solid::Rgba>, Error> {
    if let Some(own) = &spec.body.bands {
        // The validation has read them.
        return Ok(own.iter().filter_map(spec::Color::rgba).collect());
    }
    if !has_bands(family) {
        return Ok(Vec::new());
    }
    let get = |k: &str| {
        let given = values.get(k).or_else(|| spec.values.get(k));
        given.map_or("", |v| v.trim())
    };
    let text = get("resistance");
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let ohms = resistance::parse(text)
        .ok_or_else(|| Error::field(RESISTANCE, format!("{text:?} is not a resistance")))?;
    let tempco = match get("tempco") {
        "" => None,
        t => Some(t.parse::<f64>().map_err(|_| {
            Error::field(
                "values.tempco",
                format!("{t:?} is not a temperature coefficient in ppm/K"),
            )
        })?),
    };
    let percent = percent(values.get("tolerance").or(spec.values.get("tolerance")))?;
    resistance::bands(ohms, percent, tempco).ok_or_else(|| {
        Error::field(
            RESISTANCE,
            format!(
                "no color bands exist for {text} at {percent} %: list them in body.bands, or leave \
                 that empty for none"
            ),
        )
    })
}

/// The tolerance of a resistor whose values give its resistance alone, percent.
const USUAL_TOLERANCE: &str = "1";

fn percent(tolerance: Option<&String>) -> Result<f64, Error> {
    let tolerance = (tolerance.map(|v| v.trim()))
        .filter(|v| !v.is_empty())
        .unwrap_or(USUAL_TOLERANCE);
    tolerance
        .trim_start_matches('±')
        .trim_end_matches('%')
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or_else(|| {
            let message = format!("{tolerance:?} is not a tolerance in percent");
            Error::field("values.tolerance", message)
        })
}

/// The code printed for the values `resistance` and `tolerance`; `None` without a resistance.
fn resistance_code(
    values: &BTreeMap<String, String>,
    small: bool,
) -> Result<Option<String>, Error> {
    let get = |k: &str| values.get(k).map_or("", |v| v.trim());
    let text = get("resistance");
    if text.is_empty() {
        return Ok(None);
    }
    let ohms = resistance::parse(text)
        .ok_or_else(|| Error::field(RESISTANCE, format!("{text:?} is not a resistance")))?;
    let percent = percent(values.get("tolerance"))?;
    resistance::code(ohms, percent, small)
        .map(Some)
        .ok_or_else(|| Error::field(RESISTANCE, format!("no resistor code exists for {text}")))
}

fn palette(spec: &Spec, dims: &family::Dims, own: Option<&jedec::Outline>) -> model::Palette {
    // Metal cases are plated all over.
    let (family, form) = (dims.family, dims.form);
    let gold_case = form == Some(spec::Form::MetalCase);
    let c = |o: &Option<spec::Color>| o.as_ref().and_then(spec::Color::rgba);
    let own = own.and_then(|o| o.color);
    let own = own.and_then(|text| spec::Color::Hex(text.to_owned()).rgba());
    let body_default = own.unwrap_or(match family {
        spec::Family::Chip { prefix } | spec::Family::ChipArray { prefix, .. }
            if prefix.starts_with("CAP") =>
        {
            if family.polarized() {
                model::colors::TANTALUM
            } else {
                model::colors::CERAMIC
            }
        }
        spec::Family::DualInLine { prefix, .. }
            if prefix.starts_with("CDIP") || prefix.starts_with("DIPC") =>
        {
            model::colors::DARK_CERAMIC
        }
        spec::Family::ChipCarrier { prefix, .. } if prefix.starts_with("LCC") => {
            model::colors::DARK_CERAMIC
        }
        spec::Family::ChipFeedthrough { .. } => model::colors::DARK_CERAMIC,
        _ if family::is_ceramic_grid(family, form) => model::colors::DARK_CERAMIC,
        spec::Family::Bga { .. } | spec::Family::GridArray { .. }
            if form.is_some_and(spec::Form::is_cover) =>
        {
            model::colors::CAN
        }
        spec::Family::Chip { prefix }
            if prefix.starts_with("IND") || prefix.starts_with("BEAD") =>
        {
            model::colors::POWDER
        }
        spec::Family::Chip { .. } => model::colors::RESISTOR,
        spec::Family::Melf { .. } => model::colors::LACQUER,
        spec::Family::ChipArray { prefix, .. } if prefix.starts_with("DIO") => model::colors::MOLD,
        spec::Family::ChipArray { prefix, .. } if prefix.starts_with("FUS") => {
            model::colors::BROWN_LAMINATE
        }
        spec::Family::ChipArray { .. }
        | spec::Family::CornerConcave { .. }
        | spec::Family::TestPoint { .. } => model::colors::WHITE,
        spec::Family::Header { .. } => model::colors::HOUSING,
        spec::Family::Can { prefix } if prefix.starts_with("IND") => model::colors::FERRITE,
        spec::Family::MoldedFlat { prefix } if prefix.starts_with("IND") => model::colors::POWDER,
        spec::Family::MoldedFlat { prefix } if prefix.starts_with("CAPM") => {
            model::colors::TANTALUM
        }
        _ => model::colors::MOLD,
    });
    let given = c(&spec.body.lead_color);
    // Soldered hardware is plated with tin that stays matt.
    let plating = matches!(family, spec::Family::Standoff { .. })
        .then_some(solid::Plating::MATTE_TIN)
        .filter(|_| given.is_none());
    model::Palette {
        body: c(&spec.body.color).unwrap_or(body_default),
        plating,
        lead: given.or(plating.map(|p| p.color)).unwrap_or(match family {
            spec::Family::Header { .. } => model::colors::GOLD,
            spec::Family::DualInLine { prefix, .. } if prefix.starts_with("DIPC") => {
                model::colors::GOLD
            }
            spec::Family::Flange { .. } if gold_case => model::colors::GOLD,
            spec::Family::Dfn { prefix, .. }
            | spec::Family::ChipCarrier { prefix, .. }
            | spec::Family::CornerConcave { prefix }
            | spec::Family::ChipArray { prefix, .. }
                if family::has_lid(prefix) =>
            {
                model::colors::GOLD
            }
            _ => model::colors::TIN,
        }),
        ink: c(&spec.body.marking_color),
        mark: c(&spec.body.marking_color).unwrap_or(match family {
            spec::Family::MoldedFlat { prefix } | spec::Family::Chip { prefix }
                if prefix.starts_with("CAPM") || prefix.starts_with("CAPP") =>
            {
                model::colors::DARK_MARK
            }
            // Printed in black on the gray of pressed powder.
            spec::Family::MoldedFlat { prefix } if prefix.starts_with("IND") => {
                model::colors::RESISTOR
            }
            _ => model::colors::MARK,
        }),
    }
}
