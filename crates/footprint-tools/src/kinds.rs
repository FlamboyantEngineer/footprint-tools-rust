//! The kinds of packages that can be made, for a form or a model that asks which one a part has.
//!
//! ```
//! use footprint_tools::kinds::{self, Positions};
//!
//! let kind = kinds::find("no_leads_four_sides").expect("a kind");
//! assert_eq!(kind.group, "Without leads");
//! // A QFN of 32 contacts, and the dimensions to ask for.
//! let family = kind.family(Positions { left: 8, top: 8, ..Positions::default() });
//! assert_eq!(family.positions(), 32);
//! assert_eq!(family.label(), "No leads, four sides");
//! assert!(family.rows().iter().any(|row| row.symbol == "e" && row.required));
//! ```

use serde::Serialize;

use crate::family::HeaderKind;
use crate::spec::Family;

/// A kind of package: a family with the prefix of its IPC name.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Kind {
    /// Its id, which does not change: `chip_resistor`.
    pub id: &'static str,
    /// What it is, in a line for a person.
    pub name: &'static str,
    /// The heading that it stands under in a list: `Resistors`.
    pub group: &'static str,
    #[serde(skip)]
    make: fn(Positions) -> Family,
}

/// How many positions a package has, each counted as if none were missing. A kind reads those that it
/// has: [`Kind::family`] of a chip needs none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Positions {
    /// Contacts on the left side of a package with two or four sides, without the tab of a power
    /// package. All of them where they are in one row or on a circle.
    pub left: usize,
    /// Contacts on the top side of a package with four.
    pub top: usize,
    /// Rows of a grid or a pin header.
    pub rows: usize,
    /// Columns of a grid, or pins in each row of a header.
    pub columns: usize,
}

impl Default for Positions {
    fn default() -> Self {
        Self {
            left: 4,
            top: 4,
            rows: 4,
            columns: 4,
        }
    }
}

impl Positions {
    fn both(self) -> usize {
        self.left.saturating_mul(2)
    }
}

impl Kind {
    /// The family of such a package with so many positions, for [`Spec::family`](crate::Spec::family).
    /// Its [`rows`](Family::rows) are the dimensions it needs.
    pub fn family(&self, at: Positions) -> Family {
        (self.make)(at)
    }
}

/// Every kind, those of a group together.
pub fn all() -> &'static [Kind] {
    KINDS
}

/// The kind with this id.
pub fn find(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

impl Family {
    /// What a package of this family is in a few words, such as `Gull wing, two sides`.
    pub fn label(&self) -> &'static str {
        match self {
            Family::Chip { .. } => "Chip",
            Family::MoldedFlat { .. } => "Molded, two leads",
            Family::GullWingDual { .. } => "Gull wing, two sides",
            Family::GullWingQuad { .. } => "Gull wing, four sides",
            Family::NoLeadDual { .. } => "No leads, two sides",
            Family::NoLeadQuad { .. } => "No leads, four sides",
            Family::Bga { .. } => "Ball grid",
            Family::Melf { .. } => "Cylinder with metal caps",
            Family::Can { .. } => "Can on a base, two leads",
            Family::Dfn { .. } => "Pads under the body",
            Family::ChipArray { .. } => "Chip array",
            Family::ChipFeedthrough { .. } => "Chip, two ends and two sides",
            Family::CornerConcave { .. } => "Four metal corners",
            Family::SmallOutline { prefix, .. } if prefix.ends_with('J') => "J-leads, two sides",
            Family::SmallOutline { .. } => "Formed leads, two sides",
            Family::ChipCarrier { prefix, .. } if prefix.starts_with("PLCC") => {
                "J-leads, four sides"
            }
            Family::ChipCarrier { .. } => "Ceramic carrier, four sides",
            Family::Tab { .. } => "Power package with a tab",
            Family::GridArray { prefix, .. } => match prefix.as_str() {
                p if p.starts_with("PGA") => "Pin grid",
                p if p.starts_with("LGA") => "Land grid",
                p if p.starts_with("BGA") => "Ball grid",
                _ => "Column grid",
            },
            Family::Axial { .. } => "Through-hole, a wire at each end",
            Family::Radial { .. } => "Through-hole, wires below",
            Family::DualInLine { .. } => "Dual in-line",
            Family::SingleInLine { .. } => "One row of pins",
            Family::Flange { .. } => "Power package with a flange",
            Family::RoundCan { .. } => "Round metal can",
            Family::Header { prefix, .. } => {
                let kind = HeaderKind::of(prefix);
                match (kind.socket, kind.shrouded) {
                    (true, _) => "Pin socket",
                    (_, true) => "Box header",
                    _ => "Pin header",
                }
            }
            Family::TestPoint { .. } => "Test point",
            Family::Standoff { prefix } => match prefix.as_str() {
                p if p.ends_with("PRA") => "Block with a level bore and two pins",
                p if p.ends_with("RA") => "Block with a level bore",
                "SPC" => "Spacer",
                _ => "Threaded standoff",
            },
            Family::Custom { .. } => "Own arrangement",
        }
    }
}

const fn kind(
    group: &'static str,
    id: &'static str,
    name: &'static str,
    make: fn(Positions) -> Family,
) -> Kind {
    Kind {
        id,
        name,
        group,
        make,
    }
}

const KINDS: &[Kind] = &[
    kind(
        "Resistors",
        "chip_resistor",
        "Chip resistor with two end terminals",
        |_| chip("RESC"),
    ),
    kind(
        "Resistors",
        "melf_resistor",
        "Cylindrical resistor with two metal caps (MELF)",
        |_| Family::Melf {
            prefix: "RESMELF".into(),
        },
    ),
    kind(
        "Resistors",
        "axial_resistor",
        "Through-hole resistor with a wire at each end",
        |_| axial("RESAD"),
    ),
    kind(
        "Resistors",
        "resistor_array_concave",
        "Resistor array with hollow terminals on two sides",
        |at| array("RESCAV", at),
    ),
    kind(
        "Resistors",
        "resistor_array_flat",
        "Resistor array with flat terminals on two sides",
        |at| array("RESCAF", at),
    ),
    kind(
        "Resistors",
        "resistor_array_one_row",
        "Dipped resistor array with one row of pins",
        |at| in_line("RESSIP", at),
    ),
    kind(
        "Capacitors",
        "chip_capacitor",
        "Chip capacitor with two end terminals",
        |_| chip("CAPC"),
    ),
    kind(
        "Capacitors",
        "feedthrough_capacitor",
        "Feedthrough chip capacitor with three terminals: two ends, and one around both long sides",
        |_| Family::ChipFeedthrough {
            prefix: "CAPFT".into(),
        },
    ),
    kind(
        "Capacitors",
        "molded_capacitor",
        "Molded polarized capacitor with two flat leads",
        |_| Family::MoldedFlat {
            prefix: "CAPMP".into(),
        },
    ),
    kind(
        "Capacitors",
        "can_capacitor",
        "Aluminium electrolytic capacitor, a round can on a square base with two flat leads",
        |_| Family::Can {
            prefix: "CAPAE".into(),
        },
    ),
    kind(
        "Capacitors",
        "capacitor_array",
        "Capacitor array with flat terminals on two sides",
        |at| array("CAPCAF", at),
    ),
    kind(
        "Capacitors",
        "axial_capacitor",
        "Through-hole capacitor with a wire at each end",
        |_| axial("CAPAD"),
    ),
    kind(
        "Capacitors",
        "radial_capacitor",
        "Round through-hole capacitor without polarity, two wires below",
        |_| radial("CAPRD", 2),
    ),
    kind(
        "Capacitors",
        "radial_electrolytic",
        "Round through-hole electrolytic capacitor, two wires below",
        |_| radial("CAPPRD", 2),
    ),
    kind(
        "Capacitors",
        "radial_box",
        "Rectangular through-hole capacitor, two wires below",
        |_| radial("CAPRR", 2),
    ),
    kind(
        "Capacitors",
        "radial_disc",
        "Disc capacitor standing on edge, two wires below",
        |_| radial("CAPRB", 2),
    ),
    kind(
        "Inductors and fuses",
        "chip_inductor",
        "Chip inductor or ferrite bead with two end terminals",
        |_| chip("INDC"),
    ),
    kind(
        "Inductors and fuses",
        "molded_inductor",
        "Molded power inductor with two flat terminals",
        |_| Family::MoldedFlat {
            prefix: "INDM".into(),
        },
    ),
    kind(
        "Inductors and fuses",
        "shielded_inductor",
        "Shielded or wire-wound power inductor on a square base with two flat terminals",
        |_| Family::Can {
            prefix: "INDS".into(),
        },
    ),
    kind(
        "Inductors and fuses",
        "chip_fuse",
        "Chip fuse with two end terminals",
        |_| chip("FUSC"),
    ),
    kind(
        "Diodes",
        "chip_diode",
        "Chip diode with two end terminals",
        |_| chip("DIOC"),
    ),
    kind(
        "Diodes",
        "molded_diode",
        "Molded body with two flat leads, such as SMA, SMB, SOD-123F",
        |_| Family::MoldedFlat {
            prefix: "DIOM".into(),
        },
    ),
    kind(
        "Diodes",
        "melf_diode",
        "Cylindrical diode with two metal caps (MELF, SOD-80)",
        |_| Family::Melf {
            prefix: "DIOMELF".into(),
        },
    ),
    kind(
        "Diodes",
        "two_pads_diode",
        "Small diode with two pads under its body, such as SOD-882",
        |_| dfn("DIODFN", 2),
    ),
    kind(
        "Diodes",
        "axial_diode",
        "Through-hole diode with a wire at each end, such as DO-41",
        |_| axial("DIOAD"),
    ),
    kind(
        "LEDs",
        "chip_led",
        "Chip LED with two end terminals",
        |_| chip("LEDC"),
    ),
    kind(
        "LEDs",
        "radial_led",
        "Round through-hole LED with two to four wires below",
        |at| radial("LEDRD", at.left),
    ),
    kind(
        "Crystals and oscillators",
        "can_crystal",
        "Oblong crystal can on a base with two flat leads (HC-49 SMD)",
        |_| Family::Can {
            prefix: "XTAL".into(),
        },
    ),
    kind(
        "Crystals and oscillators",
        "four_pads_crystal",
        "Crystal with a pad in each corner under its body",
        |_| dfn("XTALDFN", 4),
    ),
    kind(
        "Crystals and oscillators",
        "radial_crystal",
        "Through-hole crystal, two wires below (HC-49)",
        |_| radial("XTALR", 2),
    ),
    kind(
        "Crystals and oscillators",
        "four_pads_oscillator",
        "Oscillator with a pad in each corner under its body",
        |_| dfn("OSCDFN", 4),
    ),
    kind(
        "Crystals and oscillators",
        "concave_corners",
        "Ceramic oscillator with four hollow metal corners",
        |_| Family::CornerConcave {
            prefix: "OSCCC".into(),
        },
    ),
    kind(
        "Transistors and power packages",
        "three_pads_transistor",
        "Small transistor with three pads under its body, two on the left and one on the right, such as SOT-883",
        |_| dfn("TRXDFN", 3),
    ),
    kind(
        "Transistors and power packages",
        "flat_leads_two_sides",
        "Flat leads on two sides, such as SOT-563, SOT-723",
        |at| formed("SOTFL", at),
    ),
    kind(
        "Transistors and power packages",
        "power_tab",
        "Surface-mount power package with leads on the left and one wide metal tab on the right, such as DPAK, D2PAK, SOT-89",
        |at| Family::Tab {
            prefix: "TO".into(),
            pins: at.left,
        },
    ),
    kind(
        "Transistors and power packages",
        "flange",
        "Through-hole power package with a hole in its metal flange and one row of leads, such as TO-220, TO-247",
        |at| Family::Flange {
            prefix: "TO".into(),
            pins: at.left,
            lying: false,
            face_down: false,
        },
    ),
    kind(
        "Transistors and power packages",
        "half_round",
        "Half-round body with one row of wires (TO-92)",
        |at| in_line("TO", at),
    ),
    kind(
        "Transistors and power packages",
        "round_can",
        "Round metal can with wires on a circle, such as TO-5, TO-18, where two or three wires have the places of four",
        |at| Family::RoundCan {
            prefix: "TO".into(),
            pins: at.left,
        },
    ),
    kind(
        "Leads on two or four sides",
        "gull_wing_two_sides",
        "Gull-wing leads on two sides, such as SOIC, TSSOP, SOT-23",
        |at| Family::GullWingDual { pins: at.both() },
    ),
    kind(
        "Leads on two or four sides",
        "gull_wing_four_sides",
        "Gull-wing leads on four sides, such as LQFP",
        |at| Family::GullWingQuad {
            pins_x: at.left,
            pins_y: at.top,
        },
    ),
    kind(
        "Leads on two or four sides",
        "j_leads_two_sides",
        "J-shaped leads on two sides (SOJ)",
        |at| formed("SOJ", at),
    ),
    kind(
        "Leads on two or four sides",
        "j_leads_four_sides",
        "J-shaped leads on four sides, contact 1 in the middle of the top side (PLCC)",
        |at| carrier("PLCC", at),
    ),
    kind(
        "Leads on two or four sides",
        "inward_leads_two_sides",
        "Leads on two sides bent under the body (SOL)",
        |at| formed("SOL", at),
    ),
    kind(
        "Leads on two or four sides",
        "ceramic_flat_pack",
        "Ceramic flat pack with gull-wing leads on two sides",
        |at| formed("CFP", at),
    ),
    kind(
        "Leads on two or four sides",
        "ceramic_flat_pack_four_sides",
        "Ceramic flat pack with gull-wing leads on four sides (CQFP)",
        |at| carrier("CQFP", at),
    ),
    kind(
        "Without leads",
        "no_leads_two_sides",
        "Terminals under two sides, such as DFN, SON",
        |at| Family::NoLeadDual { pins: at.both() },
    ),
    kind(
        "Without leads",
        "no_leads_four_sides",
        "Terminals under four sides, such as QFN",
        |at| Family::NoLeadQuad {
            pins_x: at.left,
            pins_y: at.top,
        },
    ),
    kind(
        "Without leads",
        "ceramic_carrier",
        "Ceramic carrier without leads, hollow terminals on four sides, contact 1 in the middle of the top side (LCC)",
        |at| carrier("LCC", at),
    ),
    kind(
        "Grids",
        "ball_grid",
        "Grid of balls, such as BGA, WLCSP",
        |at| Family::Bga {
            rows: at.rows,
            cols: at.columns,
        },
    ),
    kind(
        "Grids",
        "staggered_ball_grid",
        "Grid of balls where every second position is left out",
        |at| grid("BGAS", true, at),
    ),
    kind("Grids", "land_grid", "Grid of flat lands (LGA)", |at| {
        grid("LGA", false, at)
    }),
    kind(
        "Grids",
        "column_grid",
        "Grid of solder columns (CGA)",
        |at| grid("CGA", false, at),
    ),
    kind(
        "Grids",
        "pin_grid",
        "Grid of pins through the board (PGA)",
        |at| grid("PGA", false, at),
    ),
    kind(
        "In-line packages",
        "dual_in_line",
        "Two rows of pins through the board (DIP)",
        |at| Family::DualInLine {
            prefix: "DIP".into(),
            pins: at.both(),
        },
    ),
    kind(
        "In-line packages",
        "one_row",
        "One row of pins through the board (SIP)",
        |at| in_line("SIP", at),
    ),
    kind(
        "In-line packages",
        "zig_zag",
        "One row of pins that go out alternately to both sides of the body, in two staggered rows of holes (ZIP)",
        |at| in_line("ZIP", at),
    ),
    kind(
        "Headers and sockets",
        "pin_header",
        "Straight pin header",
        |at| header("HDRV", at),
    ),
    kind(
        "Headers and sockets",
        "right_angle_header",
        "Right-angle pin header",
        |at| header("HDRRA", at),
    ),
    kind(
        "Headers and sockets",
        "pin_socket",
        "Straight socket for a pin header",
        |at| header("HDRSV", at),
    ),
    kind(
        "Headers and sockets",
        "right_angle_socket",
        "Right-angle socket for a pin header",
        |at| header("HDRSRA", at),
    ),
    kind(
        "Headers and sockets",
        "box_header",
        "Straight pin header in an open box",
        |at| header("HDRBV", at),
    ),
    kind(
        "Headers and sockets",
        "right_angle_box_header",
        "Right-angle pin header in an open box",
        |at| header("HDRBRA", at),
    ),
    kind(
        "Headers and sockets",
        "surface_header",
        "Surface-mount pin header",
        |at| header("SMHDRV", at),
    ),
    kind(
        "Headers and sockets",
        "surface_socket",
        "Surface-mount socket for a pin header",
        |at| header("SMHDRSV", at),
    ),
    kind(
        "Headers and sockets",
        "surface_box_header",
        "Surface-mount pin header in an open box",
        |at| header("SMHDRBV", at),
    ),
    kind(
        "Standoffs and spacers",
        "standoff",
        "SMT standoff with a thread inside",
        |_| standoff("STDI"),
    ),
    kind(
        "Standoffs and spacers",
        "stud_standoff",
        "SMT standoff with a threaded stud",
        |_| standoff("STDE"),
    ),
    kind(
        "Standoffs and spacers",
        "spacer",
        "SMT spacer without a thread",
        |_| standoff("SPC"),
    ),
    kind(
        "Standoffs and spacers",
        "right_angle_standoff",
        "SMT block with a level thread",
        |_| standoff("STDIRA"),
    ),
    kind(
        "Standoffs and spacers",
        "right_angle_spacer",
        "SMT block with a level bore",
        |_| standoff("SPCRA"),
    ),
    kind(
        "Standoffs and spacers",
        "pinned_right_angle_spacer",
        "SMT block with a level bore and two pins",
        |_| standoff("SPCPRA"),
    ),
    kind("Others", "test_point", "Test point with one lead", |_| {
        Family::TestPoint {
            prefix: "TPC".into(),
        }
    }),
    kind(
        "Others",
        "custom",
        "Pads and a body of any arrangement",
        |_| Family::Custom {
            prefix: String::new(),
        },
    ),
];

fn chip(prefix: &str) -> Family {
    Family::Chip {
        prefix: prefix.into(),
    }
}

fn dfn(prefix: &str, pins: usize) -> Family {
    Family::Dfn {
        prefix: prefix.into(),
        pins,
    }
}

fn array(prefix: &str, at: Positions) -> Family {
    Family::ChipArray {
        prefix: prefix.into(),
        pins: at.both(),
    }
}

fn formed(prefix: &str, at: Positions) -> Family {
    Family::SmallOutline {
        prefix: prefix.into(),
        pins: at.both(),
    }
}

fn carrier(prefix: &str, at: Positions) -> Family {
    Family::ChipCarrier {
        prefix: prefix.into(),
        pins_x: at.left,
        pins_y: at.top,
    }
}

fn grid(prefix: &str, staggered: bool, at: Positions) -> Family {
    Family::GridArray {
        prefix: prefix.into(),
        rows: at.rows,
        cols: at.columns,
        staggered,
        square: false,
    }
}

fn standoff(prefix: &str) -> Family {
    Family::Standoff {
        prefix: prefix.into(),
    }
}

fn axial(prefix: &str) -> Family {
    Family::Axial {
        prefix: prefix.into(),
        vertical: false,
    }
}

fn radial(prefix: &str, pins: usize) -> Family {
    Family::Radial {
        prefix: prefix.into(),
        pins,
    }
}

fn in_line(prefix: &str, at: Positions) -> Family {
    Family::SingleInLine {
        prefix: prefix.into(),
        pins: at.left,
    }
}

fn header(prefix: &str, at: Positions) -> Family {
    Family::Header {
        prefix: prefix.into(),
        rows: at.rows,
        pins: at.columns,
    }
}
