//! The package specification: what a datasheet says about a package, in a file a person or an
//! agent can write (TOML or JSON).
//!
//! A spec names a package family, gives the dimension table under the datasheet's own symbols,
//! and adds what the table alone cannot say: the pin map (missing, merged and renumbered pins),
//! the exposed pad, the body look and the markings.
//!
//! ```toml
//! name = "SOIC-8_3.9x4.9mm_P1.27mm"
//! jedec = "MS-012-AA"           # fills rows the datasheet table leaves out
//! family = { type = "gull_wing_dual", pins = 8 }
//!
//! [dims]                        # datasheet symbols, millimetres unless `units` says otherwise
//! A = "1.75 MAX"
//! b = [0.31, 0.41, 0.51]
//! e = "1.27 BSC"
//!
//! [pins]
//! merge = [{ pins = ["5", "6", "7", "8"], leads = "fused" }]
//!
//! [[markings]]
//! name = "part"
//! text = "{part}"
//! [[markings]]
//! name = "date_code"
//! text = "{date_code}"
//! ```

mod schema;

use std::collections::{BTreeMap, BTreeSet};

pub use schema::schema;
use serde::{Deserialize, Serialize};

use crate::dim::{Dim, Table, Unit, unique_keys};
pub use crate::family::{bga_row_index, bga_row_name};
use crate::ipc::{Density, Heels, IpcOverrides, LandPair};
use crate::package::{HoleSlot, Side};
use crate::shape::FootprintDrawing;
use crate::solid::Rgba;

/// How to write a [`Spec`], for people and agents that do so from a datasheet.
pub const GUIDE: &str = include_str!("spec.md");

/// A package specification.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spec {
    /// Footprint and model name. Empty: the IPC name. A character that a file name cannot have, such
    /// as `/` or `:`, becomes `_`.
    pub name: String,
    /// One-line description.
    pub description: String,
    /// Where the dimensions come from.
    pub source: Option<Source>,
    /// A built-in JEDEC outline (see [`crate::jedec`]) whose dimensions fill the rows this
    /// table leaves out, and whose family is used when `family` is not given.
    pub jedec: Option<String>,
    /// Unit of `dims`, and of nothing else: every other length of the spec is in millimetres.
    pub units: Unit,
    /// Package family and counts.
    pub family: Option<Family>,
    /// Dimension table under the datasheet's symbols.
    pub dims: Table,
    /// Maps the symbol a family reads to the symbol this datasheet uses for it, such as
    /// `{ L = "Lp" }` when the datasheet calls the foot length `Lp`.
    #[serde(deserialize_with = "unique_keys")]
    pub aliases: BTreeMap<String, String>,
    /// Pin map.
    pub pins: PinMap,
    /// Body look.
    pub body: BodyOptions,
    /// The lead frame and the die inside a molded package. Not drawn when absent.
    pub inside: Option<Inside>,
    /// Pin 1 mark on the body top. When absent, a dot, except on parts without polarity and
    /// on the three-lead and tabbed outlines whose leads already tell pin 1 (SOT-23, SC-70,
    /// SOT-223), which carry none.
    pub pin1: Option<Pin1Mark>,
    /// Whether the part has a polarity or a pin 1 to mark. When absent, two-terminal
    /// resistors, inductors, fuses and non-polarized capacitors have none (by their IPC
    /// prefix, see [`Family::polarized`]) and everything else has.
    pub polarized: Option<bool>,
    /// Markings printed or lasered on the body top. A chip resistor of 0603 or larger
    /// without any carries its resistance code, `{resistance_code}`, made from the values
    /// `resistance` (`4.7k`) and `tolerance` (percent, default `1`). Without a `resistance` it is
    /// blank.
    pub markings: Vec<Marking>,
    /// Values of the marking parameters (`part`, `date_code`, `lot`, …), overridable when
    /// generating.
    #[serde(deserialize_with = "unique_keys")]
    pub values: BTreeMap<String, String>,
    /// Footprint options.
    pub footprint: FootprintOptions,
    /// A 3D model file supplied with the part, to use instead of the generated model, and
    /// colours for the parts of either.
    pub model: Option<SuppliedModel>,
    /// A detailed 3D model for analysis, to go beside the model that shows the part: this file, or
    /// without one the generated model with its inside ([`Spec::for_analysis`]).
    pub analysis: Option<SuppliedModel>,
}

impl Spec {
    /// The spec of the simplified model that shows the part: nothing inside the package.
    #[must_use]
    pub fn for_rendering(&self) -> Self {
        Self {
            inside: None,
            ..self.clone()
        }
    }

    /// The spec of the detailed model for analysis: with a lead frame and a die, those of
    /// [`Self::inside`] or estimated ones. [`crate::ecad::analysis_model`] is `None` for a package
    /// whose inside is not drawn.
    #[must_use]
    pub fn for_analysis(&self) -> Self {
        Self {
            inside: Some(self.inside.clone().unwrap_or_default()),
            ..self.clone()
        }
    }
}

/// What is drawn inside a molded package. All of it is an estimate from the outside, but for what is
/// given here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Inside {
    /// Whether the lead frame is drawn, and not only the die. Each lead is then one solid with what
    /// continues it inside, and the body is hollow where the metal is, as it is for the die.
    pub leadframe: bool,
    /// Size of the die, X and Y. When absent, 0.7 of the exposed pad each way, 0.6 of the metal of a
    /// flange, or 0.45 of the body. On a flange that stands, the second number is along Z, here and
    /// in [`Self::die_at`].
    pub die: Option<[f64; 2]>,
    /// Middle of the die, from the footprint's origin: that of the body when absent, or of the metal
    /// between the leads and the hole of a flange.
    pub die_at: Option<[f64; 2]>,
    /// Thickness of the die. When absent, 0.25 mm, or half of the room over what it lies on where
    /// that is less.
    pub die_thickness: Option<f64>,
    /// How the contacts of a socket for a pin header are drawn.
    #[serde(skip_serializing_if = "is_default")]
    pub contact: Contact,
}

/// How the contacts of a socket for a pin header are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    /// A fork in the shape of a real one, that touches the pin with the heads of its tines.
    #[default]
    Fork,
    /// The fewest faces that still touch the pin on two sides: a fork with straight tines, for a light
    /// mesh.
    Simplified,
}

impl Default for Inside {
    fn default() -> Self {
        Self {
            leadframe: true,
            die: None,
            die_at: None,
            die_thickness: None,
            contact: Contact::default(),
        }
    }
}

/// A 3D model supplied with a part, such as a manufacturer's STEP file, and the colours of its
/// parts. Without a file, the colours are for the generated model.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuppliedModel {
    /// File, relative to the spec; the generated model when empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Degrees about X, then Y, then Z. When absent, the quarter turn that brings the model's
    /// contacts to the footprint's holes or lands, see [`crate::supplied`].
    pub rotation: Option<[f64; 3]>,
    /// Offset after the turn, millimetres; found like the rotation when absent.
    pub offset: Option<[f64; 3]>,
    /// Colours by part id, as [`crate::parts`] lists them. A key ending in `*` is for every id
    /// that starts with what precedes it; a longer key wins over a shorter one. A supplied model
    /// must be a STEP file, and its colours are written into it.
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "unique_keys"
    )]
    pub colors: BTreeMap<String, Color>,
    /// The metal or plastic that each colour of a supplied STEP or VRML model becomes: the id of a
    /// `pcb_scene3d::refine::Finish` by the colour as `#rrggbb`, or
    /// `none` for surfaces to which the file gives no colour. `supplied::ModelFile::survey` gives
    /// the colours with a suggestion for each. A colour that is not here stays as it is, and so does
    /// the whole model when this is absent or empty.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_unique_keys"
    )]
    pub finishes: Option<BTreeMap<String, String>>,
    /// Writing and signs to take off a supplied STEP or VRML model, such as a maker's name or the
    /// watermark of a website, by their ids in `supplied::ModelFile::survey`. Nothing goes when absent
    /// or empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_marks: Option<BTreeSet<String>>,
    /// Bodies, volumes and faces of a supplied STEP or VRML model with a metal or plastic of their
    /// own, for a model that comes in one colour or the wrong ones. They go over `finishes`, and a later
    /// one over an earlier one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub areas: Option<Vec<ModelArea>>,
}

/// Some pieces of a supplied model and what they are made of.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelArea {
    /// What they are, such as `Contacts`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Which ones: `1` for a body, `1.2` for a volume on it, `1.*` for all of those, `f12` for a
    /// face and `f12-f40` for faces in a row. `supplied::ModelFile::pieces` gives them.
    pub pieces: Vec<String>,
    /// The id of a `pcb_scene3d::refine::Finish`, such as `gold`.
    pub finish: String,
}

/// A map that may be left out, and that has each key once when it is there.
fn optional_unique_keys<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Option<BTreeMap<String, String>>, D::Error> {
    #[derive(Deserialize)]
    struct Unique(#[serde(deserialize_with = "unique_keys")] BTreeMap<String, String>);
    let read = Option::<Unique>::deserialize(from)?;
    Ok(read.map(|Unique(map)| map))
}

/// An unplated hole, such as one for a locating peg: round, or a slot.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountingHole {
    /// Centre.
    pub at: [f64; 2],
    /// Diameter; the width of a slot.
    pub diameter: f64,
    /// Length of a slot from end to end, more than its width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_length: Option<f64>,
    /// Direction of the slot, degrees counter-clockwise from the X axis.
    #[serde(default, skip_serializing_if = "is_default")]
    pub slot_rotation: f64,
}

/// Whether a field has its usual value and need not be written.
pub(crate) fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl MountingHole {
    /// The slot, if it is one.
    #[must_use]
    pub fn slot(&self) -> Option<HoleSlot> {
        self.slot_length.map(|length| HoleSlot {
            length,
            rotation: self.slot_rotation,
        })
    }

    /// Whether it can be made: it has a diameter, and a slot is longer than that.
    pub(crate) fn is_drillable(&self) -> bool {
        self.diameter.is_finite()
            && ecad_model::geometry::mm(self.diameter) > 0
            && self.slot_rotation.is_finite()
            && self.slot().is_none_or(|s| s.is_drillable(self.diameter))
    }
}

/// Provenance of the dimensions.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    /// Datasheet title, file name or URL.
    pub document: String,
    /// Page of the package drawing.
    pub page: Option<u32>,
    /// Revision or date of the document.
    pub revision: Option<String>,
    /// Manufacturer's package or outline code.
    pub outline: Option<String>,
}

/// Package families.
///
/// Every family puts pin 1 at the top left (IPC level A orientation) and numbers pins
/// counter-clockwise seen from the top; the X extent of the package is `E`/`E1` and the Y
/// extent `D`/`D1`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Family {
    /// Two-terminal rectangular chip (resistor, capacitor, inductor, fuse).
    ///
    /// Symbols: `L` length, `W` width, `T` height, `t` terminal band length.
    Chip {
        /// IPC name prefix: `RESC`, `CAPC`, `INDC`, `FUSC`, …
        #[serde(default = "default_chip_prefix")]
        prefix: String,
    },
    /// Two-terminal molded body with flat leads folded under the body (SOD-123F, SMA, SMB,
    /// tantalum capacitors).
    ///
    /// Symbols: `D` body length, `E` body width, `A` height, `L` lead span (tip to tip),
    /// `Lp` foot length, `b` lead width, `c` lead thickness.
    MoldedFlat {
        /// IPC name prefix: `SODFL`, `DIOM`, `CAPMP` (polarized, `CAPM` is not), …
        #[serde(default = "default_molded_prefix")]
        prefix: String,
    },
    /// Gull-wing leads on two sides (SOIC, SOP, SSOP, TSSOP, MSOP, SOT-23, SC-70, SOT-223).
    ///
    /// Symbols: `A` height, `A1` standoff, `b` lead width, `c` lead thickness, `D` body length,
    /// `E` lead span, `E1` body width, `e` pitch, `L` foot length.
    GullWingDual {
        /// Lead positions in total (both sides); a SOT-23 is laid out as 6 positions with 3
        /// missing.
        pins: usize,
    },
    /// Gull-wing leads on four sides (QFP, LQFP, TQFP).
    ///
    /// Symbols: `A`, `A1`, `b`, `c`, `e`, `L` as for [`Family::GullWingDual`]; `E`/`E1` lead span
    /// and body across X, `D`/`D1` across Y.
    GullWingQuad {
        /// Leads on each of the left and right sides.
        pins_x: usize,
        /// Leads on each of the top and bottom sides.
        pins_y: usize,
    },
    /// Bottom terminations on two sides (DFN, SON, WSON).
    ///
    /// Symbols: `A` height, `A1` standoff, `A3` terminal thickness, `b` terminal width,
    /// `D` body length (Y), `E` body width (X), `e` pitch, `L` terminal length; `D2`/`E2`
    /// exposed pad when present.
    NoLeadDual {
        /// Terminal positions in total.
        pins: usize,
    },
    /// Bottom terminations on four sides (QFN, VQFN, WQFN).
    ///
    /// Symbols as for [`Family::NoLeadDual`]; `E` across X, `D` across Y.
    NoLeadQuad {
        /// Terminals on each of the left and right sides.
        pins_x: usize,
        /// Terminals on each of the top and bottom sides.
        pins_y: usize,
    },
    /// Ball grid array.
    ///
    /// Symbols: `A` height, `A1` ball height, `b` ball diameter, `D` body (Y), `E` body (X), `e`
    /// pitch (or `eD`/`eE` per axis).
    /// Rows are lettered from the top (A, B, … skipping I, O, Q, S, X, Z), columns numbered
    /// from the left.
    Bga {
        /// Ball rows (along Y).
        rows: usize,
        /// Ball columns (along X).
        cols: usize,
    },
    /// Cylindrical part with metal end caps (MELF resistors and diodes).
    ///
    /// Symbols: `L` length, `D` diameter, `t` cap length.
    Melf {
        /// IPC name prefix: `RESMELF`, `DIOMELF`.
        #[serde(default = "default_melf_prefix")]
        prefix: String,
    },
    /// Can on a base with two flat leads under it (aluminium electrolytic capacitors, two-pin
    /// surface-mount crystals).
    ///
    /// Symbols: `E` base along X, the way the leads point, `D` base along Y, `A` height, `L` lead
    /// span (tip to tip), `Lp` lead length on the board, `b` lead width, `D1` can diameter.
    Can {
        /// IPC name prefix: `CAPAE`, `XTAL` for a crystal, whose can is oblong, or `INDS` for an
        /// inductor with a shield, in one of four [forms](Form::of).
        #[serde(default = "default_can_prefix")]
        prefix: String,
    },
    /// Two to four flat terminals under a small body (DFN diodes, resistors, transistors,
    /// crystals and oscillators).
    ///
    /// Symbols: `E` body (X), `D` body (Y), `A` height, `L` terminal along X, `b` along Y, `e`
    /// distance between terminal centres along X, `e1` along Y. With three terminals the single
    /// one on the right is `L1` by `b1`.
    Dfn {
        /// IPC name prefix: `DIODFN`, `RESDFN`, `TRXDFN`, `XTALDFN`, `OSCDFN`, …
        #[serde(default = "default_dfn_prefix")]
        prefix: String,
        /// Terminals: 2, 3 or 4.
        pins: usize,
    },
    /// Terminals on two sides of a ceramic body: chip arrays and parts with concave sides.
    ///
    /// Symbols: `E` body (X), `D` body (Y), `A` height, `L` terminal length along X, `b` its
    /// width, `b1` the width of those in the corners, `e` pitch.
    ChipArray {
        /// IPC name prefix, which tells the form of the terminals: concave for `…CAV` and `…SC`
        /// (`RESCAV`, `OSCSC`, `LEDSC`), flat for `…CAF` and `…SF`, convex for `RESCAXE` and
        /// `RESCAXS`.
        prefix: String,
        /// Terminals in total.
        pins: usize,
    },
    /// A chip with a terminal at each end and one around the middle of each long side: feedthrough
    /// capacitors with three terminals. Pads 1 and 3 are the ends, 2 and 4 the
    /// sides, which the part joins: rename 4 to 2 for a symbol with three pins.
    ///
    /// Symbols: `L` length, `W` width, `T` height, `t` length of the end terminals, `b` their width
    /// where they are narrower than the chip, `b1` width of the terminals on the sides along X, `t1`
    /// how far those reach over the top and the underside.
    ChipFeedthrough {
        /// IPC name prefix.
        #[serde(default = "default_feedthrough_prefix")]
        prefix: String,
    },
    /// Four concave corners (crystal oscillators, `OSCCC`).
    ///
    /// Symbols: `E` body (X), `D` body (Y), `A` height, `L` terminal along X, `b` along Y.
    CornerConcave {
        /// IPC name prefix.
        #[serde(default = "default_corner_prefix")]
        prefix: String,
    },
    /// Two rows of leads of another form than a gull wing.
    ///
    /// Symbols: as for [`Family::GullWingDual`]; J-leads have `E2`, the span between the lines
    /// on which they touch the board, instead of `L`.
    SmallOutline {
        /// IPC name prefix, which tells the form of the leads: `SOJ` and `OSCJ` J-leads, `SOTFL`
        /// flat leads, `SOL` and `OSCL` leads bent inwards, `DIPB` straight leads that stand on
        /// the board, `CFP` gull wings of a ceramic flat pack. `LEDSOL` and `LEDSOFL` are the same
        /// for an LED in a white housing, open at the top.
        prefix: String,
        /// Lead positions in total.
        pins: usize,
    },
    /// Four-sided carriers: J-leads (`PLCC`, and `PLCCS` for a socket), castellations (`LCC`,
    /// `LCCS`) or gull wings (`CQFP`).
    ///
    /// Pin 1 is in the middle of the top side for `PLCC`, `PLCCS` and `LCC`, and at the top left
    /// for the others.
    ///
    /// Symbols: `PLCC`: `E`, `D` lead spans, `E1`, `D1` body, `E2`, `D2` spans between the lines on
    /// which the leads touch the board, `b`, `e`, `A`. `LCC`: `E`, `D` body, `L`, `b`, `e`, `A`,
    /// and `L1` for a longer terminal 1. `CQFP`: as for [`Family::GullWingQuad`].
    ChipCarrier {
        /// IPC name prefix.
        #[serde(default = "default_carrier_prefix")]
        prefix: String,
        /// Leads on each of the left and right sides.
        pins_x: usize,
        /// Leads on each of the top and bottom sides.
        pins_y: usize,
    },
    /// Leads on the left and a wide metal tab on the right (DPAK, D²PAK, SOT-89, TO-277).
    ///
    /// Symbols: `E` span from the lead tips to the end of the tab, `E1` body (X), `D` body (Y),
    /// `L` foot, `b`, `c`, `e`, `A`, `E2` and `D2` the metal of the tab along X and Y, `L3` how
    /// far the tab sticks out of the body, `b3` its width there and `c2` its thickness. `D4` and
    /// `b4` are its wings at the sides of the body, `b2` and `L2` the wider part of the leads next
    /// to the body, `b5` and `L4` the stub of a lead that is cut off.
    Tab {
        /// IPC name prefix.
        #[serde(default = "default_transistor_prefix")]
        prefix: String,
        /// Lead positions on the left, those cut off included. The tab is one more.
        pins: usize,
    },
    /// Contacts on a grid other than plain balls: staggered balls, columns, lands and pins.
    ///
    /// Symbols: `E`, `D` body, `A` height, `A1` height of the columns or standoff, `b` contact
    /// size, `e` pitch, or `eE` and `eD`. `PGA` also has `L`, the pin length below the body.
    GridArray {
        /// IPC name prefix: `BGAS`, `CGA`, `PCGA`, `LGA` or `PGA`.
        prefix: String,
        /// Rows (along Y).
        rows: usize,
        /// Columns (along X).
        cols: usize,
        /// Every other position is left out, like the fields of one colour on a chessboard. Those of
        /// `BGAS` are, whatever this says: a full grid of balls is a [`Family::Bga`].
        #[serde(default)]
        staggered: bool,
        /// Square lands or pillars instead of round ones.
        #[serde(default)]
        square: bool,
    },
    /// Through-hole part with a lead at each end, lying or standing (resistors, diodes, wire
    /// jumpers).
    ///
    /// Symbols: `L` body length, `D` body diameter or `W` and `T` for a rectangular one, `b` lead
    /// diameter, `e` distance between the holes; calculated from the body when absent. `JUMP`
    /// reads `b` and `e` only.
    Axial {
        /// IPC name prefix: `RESAD`, `CAPAD`, `CAPPAD`, `DIOAD`, `INDAD`, `RESAR`, `CAPAR`, `JUMP`.
        #[serde(default = "default_axial_prefix")]
        prefix: String,
        /// Standing on one lead, with the other bent over.
        #[serde(default)]
        vertical: bool,
    },
    /// Through-hole part with two parallel leads below its body (capacitors, crystals, LEDs).
    ///
    /// Symbols: `D` diameter of a round body or `L` by `W` of another, `A` height, `b` lead
    /// diameter, `e` lead spacing, `A1` standoff. A round lamp stands on a flange of the diameter
    /// `D1`, or on a block of `L` by `W`, as high as `A2`.
    Radial {
        /// IPC name prefix: `CAPRD` and `CAPPRD` round, `CAPRR` rectangular, `CAPRB` disc,
        /// `XTALR` crystal, `LEDRD`, `INDRD`, …
        #[serde(default = "default_radial_prefix")]
        prefix: String,
        /// Leads in a row: 2, or 3 or 4 for lamps of several colours. With the row `e1`, four of
        /// them stand in a square: pins 1 and 2 on the left, 3 and 4 on the right.
        #[serde(default = "two")]
        pins: usize,
    },
    /// Dual in-line package, or its socket, or an oscillator can with the same pins.
    ///
    /// Symbols: `e` pitch, `eA` row spacing, `b` lead width, `c` lead thickness, `b1` width above
    /// the shoulder, `E1` body width, `D` body length, `A` height, `A1` standoff, `L` lead length
    /// below the seating plane.
    DualInLine {
        /// IPC name prefix: `DIP`, `CDIP`, `DIPC`, `DIPS`, `OSC`.
        #[serde(default = "default_dip_prefix")]
        prefix: String,
        /// Lead positions in total.
        pins: usize,
    },
    /// One row of pins along X, pin 1 on the left (SIP, ZIP, TO-92).
    ///
    /// Symbols: `e` pitch, `b` and `c` lead, round without `c`, `D` body length (X), `E1` body
    /// depth (Y), `Q` from the front of the body to the pins, `A`, `A1`, `L`, `e1` how far every
    /// second pin is set back.
    SingleInLine {
        /// IPC name prefix: `SIP`, `ZIP`, or `TO` for the half-round body of a TO-92.
        #[serde(default = "default_sip_prefix")]
        prefix: String,
        /// Pin positions.
        pins: usize,
    },
    /// Flange-mounted transistor with its leads in one row (TO-220, TO-247, TO-126).
    ///
    /// Symbols: `e` pitch, `b`, `c` lead, `D` width (X), `A` thickness, `H` height of the body
    /// with its flange, `H1` that of the bare flange, `Q` from the back of the flange to the
    /// leads, `P` hole diameter and `Q1` from the end of the flange to it, `L1` lead length
    /// between the board, or the bend, and the body, `b1` their width there, and `b2` that of the
    /// middle one of three, `A2` thickness of the metal, `S` cut of its corners, `e1` how far every
    /// second pin is set forward, or `e2` the others.
    Flange {
        /// IPC name prefix.
        #[serde(default = "default_transistor_prefix")]
        prefix: String,
        /// Lead positions.
        pins: usize,
        /// Lying on its flange, with the leads bent down.
        #[serde(default)]
        lying: bool,
        /// Lying on its face instead, with the flange up.
        #[serde(default)]
        face_down: bool,
    },
    /// Round metal can with its pins on a circle (TO-5, TO-18, TO-99).
    ///
    /// Symbols: `D` flange diameter, `D1` can diameter, `A` height, `b` pin diameter, `e` diameter
    /// of the pin circle, also of a bridge rectifier (`BR`), which has `E`, its side, or `D`. With two
    /// pins and a rhombic flange (TO-3) also `E` its length, `Q` between
    /// the screws, `P` their holes and `F` how far the pins are off the middle.
    RoundCan {
        /// IPC name prefix.
        #[serde(default = "default_transistor_prefix")]
        prefix: String,
        /// Positions on the circle. Two or three of a metal can have the places of four, so that the
        /// pins of a three-pin TO-5 are 90 degrees apart.
        pins: usize,
    },
    /// Pin header, straight or at a right angle.
    ///
    /// Symbols: `e` pitch along the rows, `e1` between them, `b` square pin, `D` housing along the
    /// rows (Y), `E` across, `A` overall height, `A2` housing height, `L` pin length below the
    /// board's surface. A right-angle one has `F` from the last row to the housing and `L1` the
    /// length of the mating ends. A box header has the floor `A2`, walls `T` thick, an opening
    /// `N` wide and pins that end `A3` above the back. One on the board has the lead span `S`, the
    /// foot `Lp` and the standoff `A1`.
    Header {
        /// IPC name prefix: `HDRV` straight, `HDRRA` right-angle, `HDRSV` and `HDRSRA` sockets,
        /// `HDRBV` and `HDRBRA` box headers, with `SM` in front for those soldered on the board.
        /// A single row on the board that starts on the right ends in `VR`.
        #[serde(default = "default_header_prefix")]
        prefix: String,
        /// Rows, 1 to 8.
        rows: usize,
        /// Pins in each row.
        pins: usize,
    },
    /// Test point with one lead.
    ///
    /// Symbols: `b` lead width, `D` diameter or side of the body, `A` height.
    TestPoint {
        /// IPC name prefix: `TPC` round, `TPR` square.
        #[serde(default = "default_test_point_prefix")]
        prefix: String,
    },
    /// Standoff or spacer that is soldered on, with one pad. It has a thread or a plain bore, and may go
    /// into or through an unplated hole.
    ///
    /// Symbols: `D` body diameter, `A` its height above the board, `D1` and `L` diameter and length
    /// of what goes down into the board, `M` thread diameter, `e` thread pitch, the coarse one of ISO
    /// 261 when absent, `P` plain bore. `L2` is the depth of a thread that does not go through, and
    /// `L1` the length of a stud on top. A block with a level bore has its size `E` along the bore,
    /// `D` and `A`, the height `Q` of the bore and steps `L3` long and `A1` high under its ends.
    ///
    /// The land is a ring from `G` to `Z` around a hole of `Dh`, and the paste one from `Gp` to `Zp`
    /// that bars `g` wide part.
    Standoff {
        /// IPC-style name prefix: `STDI` with a thread inside, `STDE` with a stud, `SPC` plain, and
        /// `STDIRA` and `SPCRA` at a right angle, `SPCPRA` with two pins too.
        #[serde(default = "default_standoff_prefix")]
        prefix: String,
    },
    /// Fully custom: pads listed in `pins.extra`, body from `D`, `E`, `A`, `A1`, leads drawn as
    /// boxes where pads are.
    Custom {
        /// IPC-style name prefix.
        #[serde(default)]
        prefix: String,
    },
}

/// A row of the dimension table that a family reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Row {
    /// The symbol, as the family reads it.
    pub symbol: &'static str,
    /// What it measures, in a few plain words.
    pub label: &'static str,
    /// Whether the package cannot be made without it. Rows that stand in for each other, such
    /// as the pitches of a grid, are not required alone.
    pub required: bool,
}

impl Family {
    /// The rows of the dimension table that a package of this family reads, for a form: needed
    /// ones first.
    ///
    /// ```
    /// use footprint_tools::spec::Family;
    ///
    /// let rows = Family::NoLeadQuad { pins_x: 8, pins_y: 8 }.rows();
    /// assert!(rows.iter().any(|r| r.symbol == "e" && r.required && r.label == "Pitch"));
    /// assert!(rows.iter().any(|r| r.symbol == "D2" && !r.required));
    /// ```
    pub fn rows(&self) -> &'static [Row] {
        crate::rows::of(self)
    }

    /// [`Self::rows`] and those of the form of the body.
    pub(crate) fn reads(&self, form: Option<Form>) -> impl Iterator<Item = &'static Row> + use<> {
        let own = form.map_or(&[][..], Form::rows);
        self.rows().iter().chain(own)
    }

    /// How many lead positions the family has, before the pin map.
    pub fn positions(&self) -> usize {
        match self {
            Family::Chip { .. }
            | Family::MoldedFlat { .. }
            | Family::Melf { .. }
            | Family::Can { .. }
            | Family::Axial { .. } => 2,
            Family::ChipFeedthrough { .. } | Family::CornerConcave { .. } => 4,
            Family::TestPoint { .. } => 1,
            // A block at a right angle stands on four lands, which are one pad, or with pins on one land.
            Family::Standoff { prefix } => {
                if prefix.ends_with("RA") && !prefix.ends_with("PRA") {
                    4
                } else {
                    1
                }
            }
            Family::Tab { pins, .. } => pins.saturating_add(1),
            Family::Header { rows, pins, .. } => rows.saturating_mul(*pins),
            Family::GridArray { rows, cols, .. } => {
                let all = rows.saturating_mul(*cols);
                if self.is_staggered() {
                    all.div_ceil(2)
                } else {
                    all
                }
            }
            Family::Dfn { pins, .. }
            | Family::Radial { pins, .. }
            | Family::ChipArray { pins, .. }
            | Family::SmallOutline { pins, .. }
            | Family::DualInLine { pins, .. }
            | Family::SingleInLine { pins, .. }
            | Family::Flange { pins, .. }
            | Family::RoundCan { pins, .. }
            | Family::GullWingDual { pins }
            | Family::NoLeadDual { pins } => *pins,
            Family::ChipCarrier { pins_x, pins_y, .. }
            | Family::GullWingQuad { pins_x, pins_y }
            | Family::NoLeadQuad { pins_x, pins_y } => {
                pins_x.saturating_add(*pins_y).saturating_mul(2)
            }
            Family::Bga { rows, cols } => rows.saturating_mul(*cols),
            Family::Custom { .. } => 0,
        }
    }

    /// The dimension symbols that a package of this family reads, needed and optional ones.
    pub fn symbols(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.rows().iter().map(|r| r.symbol)
    }

    /// Whether `D2` and `E2` are an exposed pad in this family. In others they are the metal of a
    /// tab or a contact span.
    pub fn takes_exposed_pad(&self) -> bool {
        match self {
            Family::GullWingDual { .. }
            | Family::GullWingQuad { .. }
            | Family::NoLeadDual { .. }
            | Family::NoLeadQuad { .. }
            | Family::Custom { .. } => true,
            Family::ChipCarrier { prefix, .. } => prefix.starts_with("CQFP"),
            _ => false,
        }
    }

    /// Whether its lands are made for terminals on the board, with fillets: balls, holes and rings are
    /// not, and do not grow with the tolerances of the board and of its assembly.
    pub(crate) fn takes_board_tolerances(&self) -> bool {
        match self {
            Family::Dfn { .. }
            | Family::ChipFeedthrough { .. }
            | Family::CornerConcave { .. }
            | Family::Tab { .. } => true,
            Family::GridArray { prefix, .. } => prefix.starts_with("LGA"),
            _ => self.takes_drawn_lands(),
        }
    }

    /// Whether its lands come in opposite pairs, which a drawing can give by three measures.
    pub(crate) fn takes_drawn_lands(&self) -> bool {
        matches!(
            self,
            Family::Chip { .. }
                | Family::MoldedFlat { .. }
                | Family::GullWingDual { .. }
                | Family::GullWingQuad { .. }
                | Family::NoLeadDual { .. }
                | Family::NoLeadQuad { .. }
                | Family::Melf { .. }
                | Family::Can { .. }
                | Family::ChipArray { .. }
                | Family::SmallOutline { .. }
                | Family::ChipCarrier { .. }
        )
    }

    /// The prefix of its IPC name, of a family that has one.
    pub fn prefix(&self) -> Option<&str> {
        match self {
            Family::GullWingDual { .. }
            | Family::GullWingQuad { .. }
            | Family::NoLeadDual { .. }
            | Family::NoLeadQuad { .. }
            | Family::Bga { .. } => None,
            Family::Chip { prefix }
            | Family::MoldedFlat { prefix }
            | Family::Melf { prefix }
            | Family::Can { prefix }
            | Family::Dfn { prefix, .. }
            | Family::ChipArray { prefix, .. }
            | Family::ChipFeedthrough { prefix }
            | Family::CornerConcave { prefix }
            | Family::SmallOutline { prefix, .. }
            | Family::ChipCarrier { prefix, .. }
            | Family::Tab { prefix, .. }
            | Family::GridArray { prefix, .. }
            | Family::Axial { prefix, .. }
            | Family::Radial { prefix, .. }
            | Family::DualInLine { prefix, .. }
            | Family::SingleInLine { prefix, .. }
            | Family::Flange { prefix, .. }
            | Family::RoundCan { prefix, .. }
            | Family::Header { prefix, .. }
            | Family::TestPoint { prefix }
            | Family::Standoff { prefix }
            | Family::Custom { prefix } => Some(prefix),
        }
    }

    /// Whether the part has a polarity or a pin 1. Only two-terminal resistors, ferrite beads,
    /// thermistors, varistors, inductors, fuses, crystals, capacitors and non-polarized diodes
    /// have none, by their IPC prefix (`RES…`, `BEAD…`, `THRM…`, `VAR…`, `IND…`, `FUS…`, `XTAL…`,
    /// `CAP…`, `DION…`), and wire jumpers, feedthrough chips, standoffs and test points. A polarized capacitor has a second `P`,
    /// `CAPPC`, `CAPPM` or `CAPMP`, or is an electrolytic one, `CAPAE`.
    pub fn polarized(&self) -> bool {
        // A feedthrough chip is the same from both ends.
        if matches!(
            self,
            Family::TestPoint { .. } | Family::ChipFeedthrough { .. } | Family::Standoff { .. }
        ) {
            return false;
        }
        // A film capacitor can have two leads on either side.
        let (2.., Some(prefix)) = (self.positions(), self.prefix()) else {
            return true;
        };
        if self.positions() > 2 && !prefix.starts_with("CAPRR") {
            return true;
        }
        let plain = [
            "RES", "BEAD", "THRM", "VAR", "IND", "FUS", "DION", "XTAL", "JUMP",
        ]
        .iter()
        .any(|p| prefix.starts_with(p))
            || (prefix.starts_with("CAP")
                && !prefix.starts_with("CAPP")
                && prefix != "CAPAE"
                && (prefix == "CAP" || !prefix.ends_with('P')));
        !plain
    }
}

/// Functions for the prefixes of the families, as the defaults of `serde` have to be functions.
macro_rules! prefixes {
    ($($name:ident $prefix:literal,)*) => {
        $(fn $name() -> String {
            $prefix.into()
        })*
    };
}

prefixes! {
    default_chip_prefix "RESC",
    default_melf_prefix "RESMELF",
    default_can_prefix "CAPAE",
    default_dfn_prefix "DIODFN",
    default_feedthrough_prefix "CAPFT",
    default_corner_prefix "OSCCC",
    default_carrier_prefix "PLCC",
    default_transistor_prefix "TO",
    default_axial_prefix "RESAD",
    default_radial_prefix "CAPRD",
    default_dip_prefix "DIP",
    default_sip_prefix "SIP",
    default_header_prefix "HDRV",
    default_test_point_prefix "TPC",
    default_standoff_prefix "STDI",
    default_molded_prefix "SODFL",
}

fn two() -> usize {
    2
}

/// How pins map onto the family's lead positions.
///
/// Positions carry their default number (`"1"`, `"2"`, … or `"A1"` for a BGA) as their id; every
/// field refers to positions by that id. Edits apply in field order: `numbers`, `missing`,
/// `merge`, `rename`, `overrides`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PinMap {
    /// Numbers for every position in default order; an empty string or `-` leaves the
    /// position without a pin.
    pub numbers: Vec<String>,
    /// Positions without a pin: no land, no lead. BGA ranges such as `C3:F6` (a rectangle of
    /// rows and columns) are allowed.
    pub missing: Vec<String>,
    /// Positions whose land is kept but which have no lead in the 3D model.
    pub no_lead: Vec<String>,
    /// Groups of positions joined into one pad.
    pub merge: Vec<Merge>,
    /// New pad numbers or names by position id.
    #[serde(deserialize_with = "unique_keys")]
    pub rename: BTreeMap<String, String>,
    /// Per-pad changes by position id.
    #[serde(deserialize_with = "unique_keys")]
    pub overrides: BTreeMap<String, PadOverride>,
    /// Extra pads (mechanical tabs, mounting pads, a custom family's pads).
    pub extra: Vec<CustomPad>,
    /// The exposed (thermal) pad, when the family has `D2`/`E2`.
    pub exposed: ExposedPad,
}

/// A group of pins joined into one pad.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Merge {
    /// Position ids in the group.
    pub pins: Vec<String>,
    /// Number of the joined pad; the first pin's number when absent or blank.
    pub number: Option<String>,
    /// How the lands join.
    pub pad: PadJoin,
    /// How the leads join in the 3D model.
    pub leads: LeadJoin,
}

/// How merged lands join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadJoin {
    /// One land covering the group's bounding box.
    #[default]
    Bbox,
    /// Separate lands sharing one number.
    Separate,
}

/// How merged leads join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeadJoin {
    /// Leads stay separate.
    #[default]
    Separate,
    /// One wide lead spans the group (fused leads, a heat-sink tab).
    Fused,
}

/// Changes to one pad.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PadOverride {
    /// Land size `[x, y]` before rotation.
    pub size: Option<[f64; 2]>,
    /// Shift of the land centre, and of a ball or another contact of a grid with it.
    pub offset: Option<[f64; 2]>,
    /// Shape.
    pub shape: Option<LandShapeSpec>,
    /// Land width across the lead (along the row), keeping the IPC land length.
    pub land_width: Option<f64>,
    /// Width of a lead unlike the others (a wide SOT-223 tab). Its land follows with the same
    /// side fillets unless `size` or `land_width` is given.
    pub lead_width: Option<f64>,
    /// Shift of a lead and its land along the row, for one that is off its position (the wide
    /// lead of an SOT-143).
    pub lead_offset: Option<f64>,
}

/// Land shapes a spec can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandShapeSpec {
    /// Rectangle.
    Rect,
    /// Rounded rectangle (25% radius, capped at 0.25 mm, as IPC-7351C suggests).
    Roundrect,
    /// Stadium.
    Oval,
    /// Circle.
    Circle,
}

/// A pad given explicitly.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CustomPad {
    /// Number or name.
    pub number: String,
    /// Centre.
    pub at: [f64; 2],
    /// Size `[x, y]` before rotation.
    pub size: [f64; 2],
    /// Rotation, degrees counter-clockwise.
    pub rotation: f64,
    /// Shape; the pad corner setting decides between rounded and square when absent.
    pub shape: Option<LandShapeSpec>,
    /// Land as a union of boxes `[x0, y0, x1, y1]` in footprint coordinates, for comb, L and
    /// other free-form pads; replaces `at`, `size` and `shape`.
    pub boxes: Vec<[f64; 4]>,
    /// Corner radius of a rounded land (a quarter of the narrowest side when absent).
    pub radius: Option<f64>,
    /// Corners of `boxes` with another radius: `[x, y, radius]`.
    pub corner_radii: Vec<[f64; 3]>,
    /// Solder mask defined: the land as given is the mask opening, and the copper reaches
    /// this far under the mask all around.
    pub mask_defined: Option<f64>,
    /// Solder mask defined, with copper of another shape than the opening: the copper as a
    /// union of boxes `[x0, y0, x1, y1]`, such as one plate under a comb of openings. The land
    /// as given is the mask opening. Replaces `mask_defined`; needs `boxes`.
    pub metal: Vec<[f64; 4]>,
    /// Bottom terminals of the 3D model, joined into one piece. They move with the picked
    /// dimensions, unlike the land.
    pub terminals: Vec<Terminal>,
    /// Drill diameter for a plated through-hole pad; the width of a slot.
    pub drill: Option<f64>,
    /// Length of the slot that the pad has instead of a round hole, more than `drill`.
    pub slot_length: Option<f64>,
    /// Direction of the slot, degrees counter-clockwise from the X axis of the pad.
    pub slot_rotation: f64,
    /// No solder paste on this pad.
    pub no_paste: bool,
    /// The 3D lead under this pad: a box of the land size and this height, when set.
    pub lead_height: Option<f64>,
}

impl CustomPad {
    /// Moves the land and the terminals, but for their distance from the edges of the body.
    pub(crate) fn shift(&mut self, by: [f64; 2]) {
        let add = |at: f64, by: f64| ((at + by) * 1e6).round() / 1e6;
        self.at = [add(self.at[0], by[0]), add(self.at[1], by[1])];
        for b in self.boxes.iter_mut().chain(&mut self.metal) {
            *b = [
                add(b[0], by[0]),
                add(b[1], by[1]),
                add(b[2], by[0]),
                add(b[3], by[1]),
            ];
        }
        for corner in &mut self.corner_radii {
            *corner = [add(corner[0], by[0]), add(corner[1], by[1]), corner[2]];
        }
        for t in &mut self.terminals {
            let along = if t.edge.out()[0] == 0.0 { by[0] } else { by[1] };
            t.at = add(t.at, along);
        }
    }
}

/// A flat terminal on the package bottom, running in from a body edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminal {
    /// Body edge it runs in from.
    pub edge: Side,
    /// Centre along the edge, from the middle of the body: Y for the left and right edges, X for the
    /// top and bottom.
    pub at: f64,
    /// Width along the edge.
    pub width: Dim,
    /// Distance from the edge to the inner end.
    pub length: Dim,
    /// Distance from the edge to the outer end (0: flush with the edge).
    #[serde(default)]
    pub setback: f64,
    /// Radius of the corners of the inner end; half the width gives a round end.
    #[serde(default)]
    pub radius: f64,
}

/// Exposed pad options.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExposedPad {
    /// Pad number; one past the last pin when absent or blank.
    pub number: Option<String>,
    /// Leave the exposed pad out even though `D2`/`E2` are given.
    pub omit: bool,
    /// Land size override `[x, y]`; the nominal `E2` x `D2` otherwise.
    pub size: Option<[f64; 2]>,
    /// Centre of the pad (the package centre when absent).
    pub at: Option<[f64; 2]>,
    /// Corner radius of a rounded land (a quarter of the shorter side up to 0.25 mm when
    /// absent).
    pub radius: Option<f64>,
    /// Paste windows `[columns, rows]`; as many as fit at `paste_pitch` when only that is given;
    /// the whole pad when neither these nor another paste option is given, as IPC-7352 has it,
    /// for the assembler to divide and reduce.
    pub paste_grid: Option<[usize; 2]>,
    /// Size `[x, y]` of each paste window; from `paste_coverage` when absent.
    pub paste_size: Option<[f64; 2]>,
    /// Pitch `[x, y]` of the paste windows; the pad divided evenly when absent.
    pub paste_pitch: Option<[f64; 2]>,
    /// Paste coverage of the land area by the windows (default 0.5).
    pub paste_coverage: Option<f64>,
    /// Thermal vias.
    pub vias: Option<ViaGrid>,
    /// Corner chamfer of the exposed pad at pin 1, as many datasheets draw it. The 3D pad
    /// always has it; the land follows [`Settings::exposed_pin1_corner`].
    pub chamfer: Option<f64>,
}

/// Thermal vias in the exposed pad: a grid, or the positions a datasheet gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViaGrid {
    /// Drill diameter.
    pub drill: f64,
    /// Pad (annular) diameter.
    pub diameter: f64,
    /// Centre-to-centre pitch of the grid.
    #[serde(default)]
    pub pitch: f64,
    /// Via centres from the pad centre, instead of a grid.
    #[serde(default)]
    pub positions: Vec<[f64; 2]>,
}

/// Body look.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BodyOptions {
    /// Where the middle of the body is from the footprint's origin, for the family `custom` only:
    /// its drawings, the exposed pad and the 3D model go with it. The origin itself when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Body colour (sRGB, `[r, g, b]` or `[r, g, b, a]` in `[0, 1]`, `#rrggbb` or a name).
    pub color: Option<Color>,
    /// Form of the body of an axial, MELF or radial part, when it is not the usual one.
    pub form: Option<Form>,
    /// How clear the lens of a lamp is, unless the colour has an alpha of its own. Diffused when
    /// absent.
    pub finish: Option<Finish>,
    /// Colour bands of an axial or MELF resistor, up to 6, instead of those of its resistance;
    /// empty for none.
    pub bands: Option<Vec<Color>>,
    /// Lead colour.
    pub lead_color: Option<Color>,
    /// Marking colour.
    pub marking_color: Option<Color>,
    /// Reading direction of the markings on a two-row package, when this manufacturer's
    /// differs from the setting.
    pub marking_direction: Option<MarkingDirection>,
    /// Mold draft: how much the top and bottom faces are inset from the parting line.
    pub draft: Option<f64>,
    /// Chamfer of the body corner at pin 1 (seen from the top).
    pub pin1_chamfer: Option<f64>,
    /// Which corner of the housing of an LED is cut: 1 to 4, counterclockwise from the first pin,
    /// which has it by default.
    pub cut_corner: Option<u8>,
    /// Height of the parting line (where gull-wing leads leave the body) above the board.
    pub parting: Option<f64>,
    /// The same as a share of the body's height, from 0 to 1, which holds at every pick: 0.4 when
    /// both are absent.
    pub lead_exit: Option<f64>,
    /// How many spacers are stacked under the housing of an upright header or socket through the
    /// board, each as high as its `A3`: none when absent.
    pub spacers: Option<u8>,
    /// Whether the case of a film capacitor stands on a foot in each corner, as it does when absent,
    /// or flat on the board.
    pub feet: Option<bool>,
}

/// The form of a round body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Axial: domed ends that are thicker than the waist, as lacquered resistors have.
    DogBone,
    /// Axial or MELF: a cylinder with rounded edges, as moulded and cemented parts are.
    Cylinder,
    /// Axial or MELF: clear glass around the studs and the chip of a diode.
    Glass,
    /// Axial: an electrolytic capacitor, rolled in near one end.
    Can,
    /// Lamp with a round lens: a dome.
    Dome,
    /// Lamp with a round lens: flat on top.
    FlatTop,
    /// Rectangular lamp with a lens on its front.
    SideView,
    /// Flange-mounted: a metal tab sticks out of the plastic, as on a TO-220.
    OpenTab,
    /// Flange-mounted: plastic over the whole length, with metal in its back, as on a TO-247.
    MetalBack,
    /// Flange-mounted: no metal shows, and the part with the hole is thinner, as on a TO-220F.
    FullPack,
    /// Flange-mounted: a metal case on a metal flange, with round leads, as on a TO-254.
    MetalCase,
    /// Round metal can: glass flush in its top, as on light sensors.
    Window,
    /// Round metal can: a glass lens on its top.
    Lens,
    /// Inductor: a square shield around the core.
    Shielded,
    /// Inductor: two flanges with the winding between them.
    Tower,
    /// Inductor: a shield with its corners cut, and clips over its sides.
    Corner,
    /// Inductor: a round shield on a square base.
    Base,
    /// Contacts on a grid: one piece of ceramic under a metal lid, not a laminate with a mold cap.
    Ceramic,
    /// Contacts on a grid: a laminate under a metal cover that is stamped up over the die.
    RaisedCover,
    /// Contacts on a grid: a laminate under a metal cover that is flat on top.
    FlatCover,
    /// Crystal or oscillator on a ceramic base: a lid of ceramic too, sealed with glass, not one of
    /// metal.
    CeramicLid,
}

impl Form {
    /// Every form.
    pub(crate) const ALL: [Self; 21] = [
        Self::DogBone,
        Self::Cylinder,
        Self::Glass,
        Self::Can,
        Self::Dome,
        Self::FlatTop,
        Self::SideView,
        Self::OpenTab,
        Self::MetalBack,
        Self::FullPack,
        Self::MetalCase,
        Self::Window,
        Self::Lens,
        Self::Shielded,
        Self::Tower,
        Self::Corner,
        Self::Base,
        Self::Ceramic,
        Self::RaisedCover,
        Self::FlatCover,
        Self::CeramicLid,
    ];

    /// Whether it is a metal cover over a laminate.
    pub(crate) fn is_cover(self) -> bool {
        matches!(self, Form::RaisedCover | Form::FlatCover)
    }

    /// The rows of the dimension table that a body of this form reads besides the
    /// [rows of its family](Family::rows). None of them is required.
    pub fn rows(self) -> &'static [Row] {
        crate::rows::of_form(self)
    }

    /// The forms a body of a family can have.
    pub fn of(family: &Family) -> &'static [Form] {
        match family {
            Family::Axial { prefix, .. } if !prefix.starts_with("JUMP") => {
                &[Form::DogBone, Form::Cylinder, Form::Glass, Form::Can]
            }
            Family::Melf { .. } => &[Form::Cylinder, Form::Glass],
            Family::Radial { prefix, .. } if prefix.starts_with("LEDRR") => &[Form::SideView],
            Family::Radial { prefix, .. } if prefix.starts_with("LED") => {
                &[Form::Dome, Form::FlatTop]
            }
            Family::Can { prefix } if prefix.starts_with("IND") => {
                &[Form::Shielded, Form::Tower, Form::Corner, Form::Base]
            }
            Family::Bga { .. } | Family::GridArray { .. } => {
                &[Form::Ceramic, Form::RaisedCover, Form::FlatCover]
            }
            Family::ChipArray { prefix, .. } | Family::Dfn { prefix, .. }
                if ["XTAL", "OSC"].iter().any(|p| prefix.starts_with(p)) =>
            {
                &[Form::CeramicLid]
            }
            Family::Flange { .. } => &[
                Form::OpenTab,
                Form::MetalBack,
                Form::FullPack,
                Form::MetalCase,
            ],
            Family::RoundCan { prefix, .. } if prefix.starts_with("TO") => {
                &[Form::Window, Form::Lens]
            }
            _ => &[],
        }
    }
}

/// How clear the lens of a lamp is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    /// Shows the metal inside; water-clear without a colour.
    Clear,
    /// Milky.
    Diffused,
    /// Not see-through.
    Opaque,
}

/// A colour in a spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Color {
    /// `[r, g, b]` or `[r, g, b, a]`.
    Components(Vec<f32>),
    /// `#rrggbb`, or a name: those of the resistor colour code, `amber` and `clear`.
    Hex(String),
}

impl Color {
    /// The colour as RGBA, or `None` when it does not read: a component outside 0 to 1, or a text
    /// that is neither a name nor six hexadecimal digits, with or without one `#` in front.
    pub fn rgba(&self) -> Option<Rgba> {
        match self {
            Color::Components(c) if !c.iter().all(|v| (0.0..=1.0).contains(v)) => None,
            Color::Components(c) if c.len() == 3 => Some([c[0], c[1], c[2], 1.0]),
            Color::Components(c) if c.len() == 4 => Some([c[0], c[1], c[2], c[3]]),
            Color::Components(_) => None,
            Color::Hex(h) => {
                if let Some(c) = crate::resistance::named_color(h) {
                    return Some(c);
                }
                let h = h.strip_prefix('#').unwrap_or(h);
                // A number may have a sign, which a colour has not.
                if h.len() != 6 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                let v = u32::from_str_radix(h, 16).ok()?;
                let c = |s: u32| ((v >> s) & 0xff) as f32 / 255.0;
                Some([c(16), c(8), c(0), 1.0])
            }
        }
    }
}

/// [`Pin1Mark`] as a file has it. An unknown key beside a unit variant is not an error to serde, but
/// it is beside one with fields, none here.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Pin1MarkFile {
    Dot {
        diameter: Option<f64>,
        at: Option<[f64; 2]>,
    },
    None {},
}

impl From<Pin1MarkFile> for Pin1Mark {
    fn from(mark: Pin1MarkFile) -> Self {
        match mark {
            Pin1MarkFile::Dot { diameter, at } => Pin1Mark::Dot { diameter, at },
            Pin1MarkFile::None {} => Pin1Mark::None,
        }
    }
}

/// The pin 1 mark on the body top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", from = "Pin1MarkFile")]
pub enum Pin1Mark {
    /// A round dot (or dimple), placed near the pin 1 corner unless `at` is given.
    Dot {
        /// Diameter; scales with the body when absent.
        diameter: Option<f64>,
        /// Centre on the body top.
        at: Option<[f64; 2]>,
    },
    /// No mark.
    None,
}

impl Default for Pin1Mark {
    fn default() -> Self {
        Pin1Mark::Dot {
            diameter: None,
            at: None,
        }
    }
}

/// One marking line on the body.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Marking {
    /// Name of the line (`part`, `date_code`, `lot`, `logo_text`); names the 3D solid.
    pub name: String,
    /// Text with `{parameter}` fields filled from [`Spec::values`] (unknown fields stay as
    /// written, so `{YYWW}` shows as a placeholder).
    pub text: String,
    /// Centre of the line on the body top, in the reading frame; stacked automatically when
    /// absent.
    pub at: Option<[f64; 2]>,
    /// Cap height; fitted to the body when absent.
    pub height: Option<f64>,
    /// Reading direction, degrees counter-clockwise; the package's reading direction when
    /// absent (along X for square bodies; for two-row packages see [`MarkingDirection`]).
    pub rotation: Option<f64>,
    /// Bold pen.
    pub bold: bool,
    /// Colour override.
    pub color: Option<Color>,
    /// The side of the body that it is on; the one that such parts are usually printed on when
    /// absent. A place `at` on another side than the top is measured from the middle of the side.
    pub face: Option<Face>,
}

/// A side of a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    /// Seen from above.
    Top,
    /// Towards -Y.
    Front,
    /// Towards +Y.
    Back,
    /// Towards -X.
    Left,
    /// Towards +X.
    Right,
}

/// Footprint options.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FootprintOptions {
    /// IPC parameters.
    pub ipc: IpcOverrides,
    /// The lands as the datasheet draws them. They replace the IPC calculation, so the
    /// footprint is the same at every density level.
    pub drawn: Option<DrawnLands>,
    /// Land shape for leads; the pad corner setting decides when absent.
    pub shape: Option<LandShapeSpec>,
    /// Silkscreen line width; that of the [`Settings`] when absent, 0.12 mm.
    pub silk_width: Option<f64>,
    /// Silkscreen clearance to lands (default 0.2 mm).
    pub silk_clearance: Option<f64>,
    /// Keywords for the library.
    pub tags: Vec<String>,
    /// Paste reduction of lead lands, a negative margin (none by default).
    pub paste_margin: Option<f64>,
    /// Unplated holes, for pegs and screws.
    pub holes: Vec<MountingHole>,
    /// Holes and pads of a through-hole family.
    pub through: Through,
    /// Lines and shapes of its own, at any place, open or filled. They are drawn as given: pads do
    /// not cut them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drawings: Vec<FootprintDrawing>,
    /// Automatic drawings to leave out, for `drawings` that take their place. The texts stay.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub omit_drawings: Vec<Automatic>,
}

/// The drawings that a footprint gets from its package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Automatic {
    /// The outline and the marks of the first pin on the silkscreen.
    Silkscreen,
    /// The outline of the body on the fabrication layer.
    Fabrication,
    /// The box around the pads and the body.
    Courtyard,
}

/// How the holes of a through-hole family are made.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Through {
    /// Finished hole diameter instead of the calculated one; the width of slots.
    pub hole: Option<f64>,
    /// Slots for flat leads, along their wide side, instead of round holes around them.
    pub slots: bool,
    /// Length of the slots from end to end, instead of the calculated one; makes slots for leads
    /// of every form.
    pub slot_length: Option<f64>,
    /// Pad diameter instead of the calculated one; the width of the pad around a slot.
    pub pad: Option<f64>,
    /// How the joints get their solder.
    pub solder: Solder,
    /// Board thickness: solder that flows up through a thick board needs more room.
    pub board: Option<f64>,
}

/// How a plated hole gets its solder, which decides on the room around the lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Solder {
    /// As much as it takes: wave, pot, selective and hand soldering.
    #[default]
    Flow,
    /// A fixed amount: paste in the hole, or preforms.
    Paste,
}

/// A datasheet's own land pattern for the leads of a family.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnLands {
    /// Outer edge to outer edge of opposite lands, across X.
    pub outer: f64,
    /// Inner edge to inner edge, across X.
    pub inner: f64,
    /// Land width, along the row.
    pub width: f64,
    /// Outer edge to outer edge across Y, of a four-sided package (`outer` when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_y: Option<f64>,
    /// Inner edge to inner edge across Y (`inner` when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_y: Option<f64>,
}

/// How generated footprints are named when the spec gives no name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Naming {
    /// The IPC convention: `QFN50P500X500X100-33T345N`.
    #[default]
    Ipc,
    /// The KiCad library convention: `QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm`.
    Kicad,
}

/// Which way markings read on a two-row package (SOIC, TSSOP, SON). Manufacturers differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkingDirection {
    /// Along the rows of pins: upright with the leads at the top and bottom.
    #[default]
    Along,
    /// Across, from one row to the other: upright with pin 1 at the top left.
    Across,
}

/// Corners of rectangular pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Corners {
    /// Rounded, a quarter of the shorter side up to 0.25 mm.
    #[default]
    Rounded,
    /// Square.
    Square,
}

/// How the silkscreen shows the polarity of a radial electrolytic capacitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SilkPolarity {
    /// A plus sign beside the positive lead.
    #[default]
    Plus,
    /// The half of the outline on the side of the negative lead is filled.
    Half,
}

/// Where the silkscreen outline of a footprint goes. The pads cut it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Silkscreen {
    /// A box around the pads and the package.
    Outer,
    /// Along the edge of the package, in sight.
    #[default]
    Edge,
    /// Along the edge, under the package, which hides it.
    Under,
}

/// Whether exposed pads get thermal vias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Vias {
    /// Those the spec describes.
    #[default]
    Package,
    /// Those the spec describes, or a grid on exposed pads without any.
    Always,
    /// None.
    Never,
}

/// House style for every footprint, apart from what a datasheet says about one package. A
/// shape or name the spec gives explicitly wins.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// IPC-7352 density level of calculated lands: larger or smaller fillets and courtyards.
    /// Lands a drawing gives stay as drawn.
    pub density: Density,
    /// What the inner edges of calculated lands are measured from.
    pub heels: Heels,
    /// Footprint names.
    pub naming: Naming,
    /// Corners of lead pads.
    pub pads: Corners,
    /// Corners of exposed pads.
    pub exposed_pads: Corners,
    /// Corners of the solder paste openings of rectangular pads, whatever the pads' own are.
    pub paste: Corners,
    /// Angled corner at pin 1 on the exposed pad's land.
    pub exposed_pin1_corner: bool,
    /// Where the silkscreen outline goes.
    pub silkscreen: Silkscreen,
    /// Angled corner at pin 1 on the silkscreen outline.
    pub silk_pin1_corner: bool,
    /// How the silkscreen shows the polarity of a radial electrolytic capacitor.
    pub silk_polarity: SilkPolarity,
    /// Reading direction of markings on two-row packages.
    pub markings: MarkingDirection,
    /// Thermal vias in exposed pads.
    pub vias: Vias,
    /// Via drill diameter instead of the spec's.
    pub via_drill: Option<f64>,
    /// Via pad diameter instead of the spec's; when only the drill is given, the ring around
    /// it stays as wide.
    pub via_diameter: Option<f64>,
    /// Line width of the silkscreen where the spec gives none, mm; [`Settings::SILK_WIDTH`] when absent.
    pub silk_width: Option<f64>,
    /// Line width of the body on the fabrication layer, mm; [`Settings::FAB_WIDTH`] when absent.
    pub fab_width: Option<f64>,
    /// Line width of the courtyard, mm; [`Settings::COURTYARD_WIDTH`] when absent.
    pub courtyard_width: Option<f64>,
    /// Height of the designator on the silkscreen and of the name on the fabrication layer, with
    /// lines of 15 % of it: 0.7 mm with lines of 0.1 mm, and 1 mm, when absent.
    pub text_height: Option<f64>,
    /// Least gap between two calculated lands, mm; [`LandPair::LEAST_GAP`] when absent. A larger
    /// one than 0.2 mm is also kept where the lands stay 0.2 mm apart without it: from an exposed
    /// pad, and between the pads of plated holes.
    pub least_gap: Option<f64>,
    /// Least gap between calculated lead lands and an exposed pad's land or a tab's, mm;
    /// [`LandPair::EXPOSED_CLEARANCE`] when absent.
    pub exposed_clearance: Option<f64>,
    /// Step that calculated drills are rounded up to, mm; [`Settings::DRILL_STEP`] when absent.
    pub drill_step: Option<f64>,
}

impl Settings {
    /// The usual [`silk_width`](field@Self::silk_width), mm.
    pub const SILK_WIDTH: f64 = 0.12;
    /// The usual [`fab_width`](field@Self::fab_width), mm.
    pub const FAB_WIDTH: f64 = 0.1;
    /// The usual [`courtyard_width`](field@Self::courtyard_width), mm.
    pub const COURTYARD_WIDTH: f64 = 0.05;
    /// The usual [`drill_step`](field@Self::drill_step), mm.
    pub const DRILL_STEP: f64 = 0.05;
    /// The usual gap where [`least_gap`](field@Self::least_gap) is not enough for a good joint.
    const WIDE_GAP: f64 = 0.2;

    pub(crate) fn least_gap(&self) -> f64 {
        self.least_gap.unwrap_or(LandPair::LEAST_GAP)
    }

    pub(crate) fn exposed_clearance(&self) -> f64 {
        (self
            .exposed_clearance
            .unwrap_or(LandPair::EXPOSED_CLEARANCE))
        .max(self.least_gap())
    }

    /// The gap between pads of plated holes, between the lands of flat leads that face each other
    /// and between those of a chip array.
    pub(crate) fn wide_gap(&self) -> f64 {
        self.least_gap().max(Self::WIDE_GAP)
    }

    pub(crate) fn drill_step(&self) -> f64 {
        self.drill_step.unwrap_or(Self::DRILL_STEP)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            density: Density::B,
            heels: Heels::Goals,
            naming: Naming::Ipc,
            pads: Corners::Rounded,
            exposed_pads: Corners::Rounded,
            paste: Corners::Rounded,
            exposed_pin1_corner: false,
            silkscreen: Silkscreen::Edge,
            silk_pin1_corner: true,
            silk_polarity: SilkPolarity::Plus,
            markings: MarkingDirection::Along,
            vias: Vias::Package,
            via_drill: None,
            via_diameter: None,
            silk_width: None,
            fab_width: None,
            courtyard_width: None,
            text_height: None,
            least_gap: None,
            exposed_clearance: None,
            drill_step: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Pick, Spec, generate};

    #[test]
    fn examples_of_the_guide_generate() {
        let examples: Vec<&str> = super::GUIDE
            .lines()
            .filter(|l| l.starts_with("{\""))
            .collect();
        // QFN with an exposed pad, mechanical spacer, custom two-pad package.
        let land_counts = [33, 0, 2];
        assert_eq!(examples.len(), land_counts.len());
        for (text, count) in examples.into_iter().zip(land_counts) {
            let spec = Spec::from_json(text).unwrap();
            let made = generate(&spec, Pick::Nom, &std::collections::BTreeMap::new()).unwrap();
            assert_eq!(made.footprint.lands.len(), count, "{text}");
        }
    }
}
