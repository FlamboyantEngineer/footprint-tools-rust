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

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dim::{Dim, Table, Unit, unique_keys};
use crate::ipc::{Density, Heels, IpcOverrides};
use crate::package::Side;
use crate::solid::Rgba;

/// How to write a [`Spec`], for people and agents that do so from a datasheet.
pub const GUIDE: &str = include_str!("spec.md");

/// A package specification.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spec {
    /// Footprint and model name. Empty: the IPC name.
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
    /// `resistance` (`4.7k`, default `10k`) and `tolerance` (percent, default `1`); an empty
    /// `resistance` leaves it blank.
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
}

/// An unplated round hole, such as one for a locating peg.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountingHole {
    /// Centre.
    pub at: [f64; 2],
    /// Diameter.
    pub diameter: f64,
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
    /// Symbols: `A` height, `A1` ball height, `A2` body (substrate and mold) thickness,
    /// `b` ball diameter, `D` body (Y), `E` body (X), `e` pitch (or `eD`/`eE` per axis).
    /// Rows are lettered from the top (A, B, … skipping I, O, Q, S, X, Z), columns numbered
    /// from the left.
    Bga {
        /// Ball rows (along Y).
        rows: usize,
        /// Ball columns (along X).
        cols: usize,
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

    /// How many lead positions the family has, before the pin map.
    pub fn positions(&self) -> usize {
        match self {
            Family::Chip { .. } | Family::MoldedFlat { .. } => 2,
            Family::GullWingDual { pins } | Family::NoLeadDual { pins } => *pins,
            Family::GullWingQuad { pins_x, pins_y } | Family::NoLeadQuad { pins_x, pins_y } => {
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

    /// Whether the part has a polarity or a pin 1. Only two-terminal resistors, ferrite beads,
    /// thermistors, varistors, inductors, fuses, capacitors and non-polarized diodes have none,
    /// by their IPC prefix (`RES…`, `BEAD…`, `THRM…`, `VAR…`, `IND…`, `FUS…`, `CAP…`, `DION…`).
    /// A polarized capacitor has a second `P`: `CAPPC`, `CAPPM`, or `CAPMP`.
    pub fn polarized(&self) -> bool {
        let (Family::Chip { prefix } | Family::MoldedFlat { prefix }) = self else {
            return true;
        };
        let plain = ["RES", "BEAD", "THRM", "VAR", "IND", "FUS", "DION"]
            .iter()
            .any(|p| prefix.starts_with(p))
            || (prefix.starts_with("CAP")
                && !prefix.starts_with("CAPP")
                && (prefix == "CAP" || !prefix.ends_with('P')));
        !plain
    }
}

fn default_chip_prefix() -> String {
    "RESC".into()
}

fn default_molded_prefix() -> String {
    "SODFL".into()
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
    /// Shift of the land centre.
    pub offset: Option<[f64; 2]>,
    /// Shape.
    pub shape: Option<LandShapeSpec>,
    /// Land width across the lead (along the row), keeping the IPC land length.
    pub land_width: Option<f64>,
    /// Width of a lead unlike the others (a wide SOT-223 tab). Its land follows with the same
    /// side fillets unless `size` or `land_width` is given.
    pub lead_width: Option<f64>,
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
    /// Drill diameter for a plated through-hole pad.
    pub drill: Option<f64>,
    /// No solder paste on this pad.
    pub no_paste: bool,
    /// The 3D lead under this pad: a box of the land size and this height, when set.
    pub lead_height: Option<f64>,
}

/// A flat terminal on the package bottom, running in from a body edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminal {
    /// Body edge it runs in from.
    pub edge: Side,
    /// Centre along the edge: Y for the left and right edges, X for the top and bottom.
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
    /// Body colour (sRGB, `[r, g, b]` or `[r, g, b, a]` in `[0, 1]`, or `#rrggbb`).
    pub color: Option<Color>,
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
    /// Height of the parting line (where gull-wing leads leave the body) above the board.
    pub parting: Option<f64>,
}

/// A colour in a spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Color {
    /// `[r, g, b]` or `[r, g, b, a]`.
    Components(Vec<f32>),
    /// `#rrggbb`.
    Hex(String),
}

impl Color {
    /// The colour as RGBA, or `None` when it does not read: a component outside 0 to 1, or a text
    /// that is not six hexadecimal digits, with or without one `#` in front.
    pub fn rgba(&self) -> Option<Rgba> {
        match self {
            Color::Components(c) if !c.iter().all(|v| (0.0..=1.0).contains(v)) => None,
            Color::Components(c) if c.len() == 3 => Some([c[0], c[1], c[2], 1.0]),
            Color::Components(c) if c.len() == 4 => Some([c[0], c[1], c[2], c[3]]),
            Color::Components(_) => None,
            Color::Hex(h) => {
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

/// One marking line on the body top.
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
    /// Silkscreen line width (default 0.12 mm).
    pub silk_width: Option<f64>,
    /// Silkscreen clearance to lands (default 0.2 mm).
    pub silk_clearance: Option<f64>,
    /// Keywords for the library.
    pub tags: Vec<String>,
    /// Paste reduction of lead lands, a negative margin (none by default).
    pub paste_margin: Option<f64>,
    /// Unplated holes, for pegs and screws.
    pub holes: Vec<MountingHole>,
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
    /// Angled corner at pin 1 on the silkscreen outline.
    pub silk_pin1_corner: bool,
    /// Reading direction of markings on two-row packages.
    pub markings: MarkingDirection,
    /// Thermal vias in exposed pads.
    pub vias: Vias,
    /// Via drill diameter instead of the spec's.
    pub via_drill: Option<f64>,
    /// Via pad diameter instead of the spec's; when only the drill is given, the ring around
    /// it stays as wide.
    pub via_diameter: Option<f64>,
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
            silk_pin1_corner: true,
            markings: MarkingDirection::Along,
            vias: Vias::Package,
            via_drill: None,
            via_diameter: None,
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
        assert_eq!(examples.len(), 2);
        for text in examples {
            let spec = Spec::from_json(text).unwrap();
            let made = generate(&spec, Pick::Nom, &std::collections::BTreeMap::new()).unwrap();
            assert!(!made.footprint.lands.is_empty(), "{text}");
        }
    }
}
