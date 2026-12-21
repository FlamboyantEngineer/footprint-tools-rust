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

use crate::dim::{Table, Unit};
use crate::ipc::IpcOverrides;
use crate::solid::Rgba;

/// A package specification.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spec {
    /// Footprint and model name. Empty: the IPC-7351 name.
    pub name: String,
    /// One-line description.
    pub description: String,
    /// Where the dimensions come from.
    pub source: Option<Source>,
    /// A built-in JEDEC outline (see [`crate::jedec`]) whose dimensions fill the rows this
    /// table leaves out, and whose family is used when `family` is not given.
    pub jedec: Option<String>,
    /// Unit of `dims`.
    pub units: Unit,
    /// Package family and counts.
    pub family: Option<Family>,
    /// Dimension table under the datasheet's symbols.
    pub dims: Table,
    /// Maps the symbol a family reads to the symbol this datasheet uses for it, such as
    /// `{ L = "Lp" }` when the datasheet calls the foot length `Lp`.
    pub aliases: BTreeMap<String, String>,
    /// Pin map.
    pub pins: PinMap,
    /// Body look.
    pub body: BodyOptions,
    /// Pin 1 mark on the body top.
    pub pin1: Pin1Mark,
    /// Markings printed or lasered on the body top.
    pub markings: Vec<Marking>,
    /// Values of the marking parameters (`part`, `date_code`, `lot`, …), overridable when
    /// generating.
    pub values: BTreeMap<String, String>,
    /// Footprint options.
    pub footprint: FootprintOptions,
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
/// Every family puts pin 1 at the top left (IPC-7351 level A orientation) and numbers pins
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
        /// IPC name prefix: `SODFL`, `DIOM`, `CAPM`, …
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
    pub rename: BTreeMap<String, String>,
    /// Per-pad changes by position id.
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
    /// Number of the joined pad; the first pin's number when empty.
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
    /// Lead width in the 3D model (a wide SOT-223 tab).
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
    /// Shape (rectangle when absent).
    pub shape: Option<LandShapeSpec>,
    /// Drill diameter for a plated through-hole pad.
    pub drill: Option<f64>,
    /// No solder paste on this pad.
    pub no_paste: bool,
    /// The 3D lead under this pad: a box of the land size and this height, when set.
    pub lead_height: Option<f64>,
}

/// Exposed pad options.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExposedPad {
    /// Pad number; one past the last pin when empty.
    pub number: Option<String>,
    /// Leave the exposed pad out even though `D2`/`E2` are given.
    pub omit: bool,
    /// Land size override `[x, y]`; the nominal `E2` x `D2` otherwise.
    pub size: Option<[f64; 2]>,
    /// Paste windows `[columns, rows]`; one aperture of 50% area when absent.
    pub paste_grid: Option<[usize; 2]>,
    /// Paste coverage of the land area (default 0.5).
    pub paste_coverage: Option<f64>,
    /// Thermal vias.
    pub vias: Option<ViaGrid>,
    /// Corner chamfer of the exposed pad at pin 1, as many datasheets draw it.
    pub chamfer: Option<f64>,
}

/// A grid of thermal vias in the exposed pad.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViaGrid {
    /// Drill diameter.
    pub drill: f64,
    /// Pad (annular) diameter.
    pub diameter: f64,
    /// Centre-to-centre pitch.
    pub pitch: f64,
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
    /// The colour as RGBA, or `None` when it does not read.
    pub fn rgba(&self) -> Option<Rgba> {
        match self {
            Color::Components(c) if c.len() == 3 => Some([c[0], c[1], c[2], 1.0]),
            Color::Components(c) if c.len() == 4 => Some([c[0], c[1], c[2], c[3]]),
            Color::Components(_) => None,
            Color::Hex(h) => {
                let h = h.trim_start_matches('#');
                let v = u32::from_str_radix(h, 16).ok()?;
                (h.len() == 6).then(|| {
                    let c = |s: u32| ((v >> s) & 0xff) as f32 / 255.0;
                    [c(16), c(8), c(0), 1.0]
                })
            }
        }
    }
}

/// The pin 1 mark on the body top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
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
    /// absent (along X for square bodies, down Y for two-row packages, whose datasheet
    /// marking drawings show the leads top and bottom).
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
    /// Land shape for leads (round rectangles unless set).
    pub shape: Option<LandShapeSpec>,
    /// Silkscreen line width (default 0.12 mm).
    pub silk_width: Option<f64>,
    /// Silkscreen clearance to lands (default 0.2 mm).
    pub silk_clearance: Option<f64>,
    /// Keywords for the library.
    pub tags: Vec<String>,
    /// Paste reduction of lead lands, a negative margin (none by default).
    pub paste_margin: Option<f64>,
}
