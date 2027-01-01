//! What to check on a package that was made from its name.

use std::fmt;

use serde::{Deserialize, Serialize};

/// What a name leaves open, or what was not taken from it. As text it is a whole sentence, for a
/// person who writes a spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Note {
    /// Rows with usual values, which a datasheet should replace.
    Assumed {
        /// Their symbols.
        symbols: Vec<String>,
    },
    /// No built-in outline fits: the sizes are those of the name, with usual tolerances.
    NotBuiltIn,
    /// Contacts are left out, and the name does not say which.
    LeftOut {
        /// How many.
        count: usize,
        /// Of how many positions.
        of: usize,
    },
    /// Contacts are left out as in the built-in outline, which can differ from the part.
    OutlinePattern,
    /// A few leads stand on more positions, and which of them are empty is not known.
    EmptyLeads {
        /// The leads that the name counts.
        leads: usize,
        /// The positions.
        positions: usize,
    },
    /// The name counts the tab as a pin, and leads can be cut off.
    TabCounted,
    /// It has no exposed pad: the name does not mention that of the outline, or the name tells of one
    /// and the outline has none.
    PadLeftOut,
    /// The package has an exposed pad that the name does not mention.
    PadAssumed,
    /// The height of a chip is a guess.
    ChipHeight,
    /// The base of an aluminium capacitor is a guess from its can.
    CanBase,
    /// A chip size was read as a metric code.
    MetricCode {
        /// The code in the name.
        code: String,
        /// The id of the outline.
        outline: String,
    },
    /// The first of the two sizes is the one along the row of contacts.
    Turned {
        /// The size across the rows, mm.
        across: f64,
        /// The size along them, mm.
        along: f64,
        /// How long a row is, mm.
        row: f64,
    },
    /// How the pins share the four sides is a guess from the body.
    SidesGuessed {
        /// Pins on the left, and as many on the right.
        left_right: usize,
        /// Pins at the top, and as many at the bottom.
        top_bottom: usize,
    },
    /// The name gives a tolerance of the lead length.
    LeadTolerance {
        /// The tolerance, mm.
        mm: f64,
    },
    /// The balls do not melt.
    HardBalls,
    /// The latches of a header are not drawn.
    Latches,
    /// The name asks for the longer lands of hand soldering, and they have the usual size.
    HandSoldering,
    /// Words of the name that may change the package or its lands and were not understood.
    NotRead {
        /// The words as they are written.
        words: Vec<String>,
    },
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Assumed { symbols } => write!(
                f,
                "usual values, to be checked against the datasheet: {}",
                symbols.join(", ")
            ),
            Self::NotBuiltIn => f.write_str(
                "no built-in outline has these dimensions, and the tolerances are usual ones",
            ),
            Self::LeftOut { count, of } => write!(
                f,
                "{count} of {of} contacts are left out: list them in pins.missing"
            ),
            Self::OutlinePattern => f.write_str(
                "the empty positions are those of the outline: compare them with the part",
            ),
            Self::EmptyLeads { leads, positions } => write!(
                f,
                "{leads} leads: check which of the {positions} positions are empty in pins.missing"
            ),
            Self::TabCounted => f.write_str(
                "the name counts the tab as a pin: check which leads are cut off in pins.missing",
            ),
            Self::PadLeftOut => {
                f.write_str("it is made without an exposed pad: give D2 and E2 if the part has one")
            }
            Self::PadAssumed => f.write_str(
                "an exposed pad is assumed: the name does not mention one, so check that the part \
                 has it",
            ),
            Self::ChipHeight => f.write_str("the height T is a guess: chip sizes do not fix it"),
            Self::CanBase => {
                f.write_str("the base E and D is a guess from the diameter of the can")
            }
            Self::MetricCode { code, outline } => {
                write!(f, "{code} read as a metric code, which is {outline}")
            }
            Self::Turned { across, along, row } if row + 1e-6 < *across => write!(
                f,
                "read as {across} mm across and {along} mm along, as the built-in outline lies"
            ),
            Self::Turned { across, along, row } => write!(
                f,
                "read as {across} mm across the terminals and {along} mm along them: a row of \
                 {row:.2} mm does not fit the other way"
            ),
            Self::SidesGuessed {
                left_right,
                top_bottom,
            } => write!(
                f,
                "{left_right} pins on the left and right and {top_bottom} at the top and bottom \
                 are a guess from the body"
            ),
            Self::LeadTolerance { mm } => write!(
                f,
                "the name gives a lead tolerance of {mm} mm: check the row L"
            ),
            Self::HardBalls => {
                f.write_str("the balls keep their shape: set footprint.ipc.non_collapsible_balls")
            }
            Self::Latches => f.write_str("the latches at its ends are not part of the model"),
            Self::HandSoldering => f.write_str(
                "the lands have their usual size, without the longer ends for hand soldering",
            ),
            Self::NotRead { words } => write!(f, "not read: {}", words.join(", ")),
        }
    }
}
