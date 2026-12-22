//! The rows of the dimension table that each family reads, with a label for forms.

use crate::spec::{Family, Row};

const fn need(symbol: &'static str, label: &'static str) -> Row {
    Row {
        symbol,
        label,
        required: true,
    }
}

const fn may(symbol: &'static str, label: &'static str) -> Row {
    Row {
        symbol,
        label,
        required: false,
    }
}

const A: Row = may("A", "Overall height");
const A1: Row = may("A1", "Standoff under the body");
const A2: Row = may("A2", "Body thickness");
const A3: Row = may("A3", "Terminal thickness");
const C: Row = may("c", "Lead thickness");
const D2: Row = may("D2", "Exposed pad size along Y");
const E2: Row = may("E2", "Exposed pad size along X");
const PITCH: Row = need("e", "Pitch");
const LEAD: Row = need("b", "Lead width");
const FOOT: Row = need("L", "Foot length");

const CHIP: &[Row] = &[
    need("L", "Length"),
    need("W", "Width"),
    need("T", "Height"),
    need("t", "Length of the end terminals"),
];
const MOLDED_FLAT: &[Row] = &[
    need("L", "Span from lead tip to lead tip"),
    need("Lp", "Foot length"),
    LEAD,
    need("D", "Body length, along X"),
    need("E", "Body width, along Y"),
    A,
    A1,
    A2,
    C,
];
const GULL_WING_DUAL: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    need("E", "Span from lead tip to lead tip"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    A,
    A1,
    A2,
    C,
    D2,
    E2,
];
const GULL_WING_QUAD: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    need("E", "Lead span along X"),
    need("E1", "Body size along X"),
    need("D", "Lead span along Y"),
    need("D1", "Body size along Y"),
    A,
    A1,
    A2,
    C,
    D2,
    E2,
];
const NO_LEAD: &[Row] = &[
    PITCH,
    need("b", "Terminal width"),
    need("L", "Terminal length"),
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    A,
    A1,
    A2,
    A3,
    may("L1", "Pullback of the terminals from the body's edge"),
    D2,
    E2,
];
const BGA: &[Row] = &[
    need("A", "Overall height"),
    need("A1", "Ball height"),
    need("b", "Ball diameter"),
    need("D", "Body size along Y"),
    need("E", "Body size along X"),
    may("e", "Pitch, the same both ways"),
    may("eE", "Pitch along X, if it differs"),
    may("eD", "Pitch along Y, if it differs"),
];
const CUSTOM: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    A,
    A1,
    A2,
    A3,
    D2,
    E2,
];

const DIODE: &[Row] = &[
    LEAD,
    FOOT,
    need("E", "Span from lead tip to lead tip"),
    need("E1", "Body length, without the leads"),
    need("D", "Body width"),
    A,
    A1,
    A2,
    C,
];
const MELF: &[Row] = &[
    need("L", "Length"),
    need("D", "Diameter"),
    need("t", "Length of the end caps"),
];
const CAN: &[Row] = &[
    need("E", "Base length, along the leads"),
    need("D", "Base width"),
    need("A", "Overall height"),
    need("L", "Span from lead tip to lead tip"),
    need("Lp", "Lead length on the board"),
    LEAD,
    may("D1", "Can diameter"),
    A1,
    C,
];
const DFN: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("L", "Terminal size along X"),
    need("b", "Terminal size along Y"),
    need("e", "Distance between terminal centres along X"),
    A,
    A1,
    A2,
];
const DFN_3: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("L", "Size of the two terminals along X"),
    need("b", "Size of the two terminals along Y"),
    need("e", "Distance between terminal centres along X"),
    need("e1", "Distance between terminal centres along Y"),
    need("b1", "Size of the single terminal along Y"),
    may("L1", "Size of the single terminal along X"),
    A,
    A1,
    A2,
];
const DFN_4: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("L", "Terminal size along X"),
    need("b", "Terminal size along Y"),
    need("e", "Distance between terminal centres along X"),
    need("e1", "Distance between terminal centres along Y"),
    A,
    A1,
    A2,
];
const CERAMIC_2: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("A", "Overall height"),
    need("L", "Terminal length, from the edge inward"),
    need("b", "Terminal width"),
    A1,
];
const CHIP_ARRAY: &[Row] = &[
    PITCH,
    need("E", "Body size along X, across the rows"),
    need("D", "Body size along Y, along the rows"),
    need("A", "Overall height"),
    need("L", "Terminal length, from the edge inward"),
    need("b", "Terminal width"),
    may("b1", "Width of the corner terminals"),
    A1,
];
const J_LEAD: &[Row] = &[
    PITCH,
    LEAD,
    need("E", "Overall lead span"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    may("E2", "Span between the lead contacts on the board"),
    A,
    A1,
    A2,
    C,
];
const BUTT: &[Row] = &[
    PITCH,
    LEAD,
    need("E", "Overall lead span"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    A,
    A1,
    A2,
    C,
];
const FORMED: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    need("E", "Span from lead tip to lead tip"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    A,
    A1,
    A2,
    C,
];
const PLCC: &[Row] = &[
    PITCH,
    LEAD,
    need("E", "Overall lead span along X"),
    need("E1", "Body size along X"),
    need("D", "Overall lead span along Y"),
    need("D1", "Body size along Y"),
    may("E2", "Span between the lead contacts along X"),
    may("D2", "Span between the lead contacts along Y"),
    A,
    A1,
    A2,
    C,
];
const LCC: &[Row] = &[
    PITCH,
    need("b", "Terminal width"),
    need("L", "Terminal length"),
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    may("L1", "Length of terminal 1, if longer"),
    A,
    A1,
    A2,
];
const TAB: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    need("E", "Span from the lead tips to the end of the tab"),
    need("E1", "Body length, along X"),
    need("D", "Body width, along Y"),
    need("E2", "Solderable metal of the tab along X"),
    need("D2", "Solderable metal of the tab along Y"),
    may("L3", "How far the tab sticks out of the body"),
    A,
    A1,
    A2,
    C,
];
const GRID: &[Row] = &[
    need("A", "Overall height"),
    need("b", "Contact diameter or size"),
    need("D", "Body size along Y"),
    need("E", "Body size along X"),
    may("A1", "Height of the contacts under the body"),
    may("e", "Pitch, the same both ways"),
    may("eE", "Pitch along X, if it differs"),
    may("eD", "Pitch along Y, if it differs"),
];
const PINS: Row = may("L", "Lead length below the board's surface");
const PIN_GRID: &[Row] = &[
    need("A", "Overall height"),
    need("b", "Pin diameter"),
    need("D", "Body size along Y"),
    need("E", "Body size along X"),
    A1,
    may("e", "Pitch, the same both ways"),
    may("eE", "Pitch along X, if it differs"),
    may("eD", "Pitch along Y, if it differs"),
    PINS,
];
const WIRE: Row = need("b", "Lead diameter");
const JUMP: &[Row] = &[WIRE, need("e", "Distance between the holes"), PINS];
const AXIAL: &[Row] = &[
    WIRE,
    need("L", "Body length"),
    may("D", "Body diameter, if it is round"),
    may("W", "Body width, if it is not"),
    may("T", "Body height, if it is not round"),
    may("e", "Distance between the holes"),
    A1,
    PINS,
];
const RADIAL: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    may("D", "Body diameter, if it is round"),
    may("L", "Body length, if it is not"),
    may("W", "Body width or thickness, if it is not round"),
    may("c", "Lead thickness, if it is flat"),
    A1,
];
const ROUND_LAMP: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    need("D", "Lens diameter"),
    may("D1", "Flange diameter"),
    may("A2", "Height of the flange or block"),
    may("L", "Block length, if it has no flange"),
    may("W", "Block width, if it has no flange"),
    may("c", "Lead thickness, if it is flat"),
    A1,
    PINS,
];
const DUAL_IN_LINE: &[Row] = &[
    PITCH,
    need("eA", "Row spacing"),
    LEAD,
    need("E1", "Body width"),
    need("D", "Body length"),
    need("A", "Overall height"),
    A1,
    A2,
    may("b1", "Lead width above the board"),
    C,
    PINS,
];
const SINGLE_IN_LINE: &[Row] = &[
    PITCH,
    LEAD,
    need("D", "Body length, along the pins"),
    need("E1", "Body depth"),
    need("A", "Overall height"),
    A1,
    may("c", "Lead thickness, if it is flat"),
    may("Q", "From the front of the body to the pins"),
    may("e1", "Offset of every second pin"),
    PINS,
];
const FLANGE: &[Row] = &[
    PITCH,
    LEAD,
    need("D", "Width"),
    need("A", "Thickness"),
    need("H", "Length of the body with its flange"),
    may("H1", "Length of the bare flange"),
    may("P", "Diameter of the hole in the flange"),
    may("Q1", "From the end of the flange to the hole"),
    may("Q", "From the back of the flange to the leads"),
    may("L1", "Lead length from the body to the board or the bend"),
    may("e1", "Offset of every second pin"),
    C,
    PINS,
];
const ROUND_CAN: &[Row] = &[
    need("D", "Flange diameter"),
    need("A", "Overall height"),
    need("b", "Pin diameter"),
    need("e", "Diameter of the pin circle"),
    may("D1", "Can diameter"),
    A1,
    PINS,
];
/// A round can may have a rhombic flange when it has two pins.
const TWO_PIN_CAN: &[Row] = &[
    need("D", "Flange diameter"),
    need("A", "Overall height"),
    need("b", "Pin diameter"),
    need("e", "Distance between the pins"),
    may("D1", "Can diameter"),
    may("E", "Length of a rhombic flange"),
    may("Q", "Distance between its screws"),
    may("P", "Diameter of its holes"),
    may("F", "From the middle to the line of the pins"),
    A1,
    PINS,
];
const HEADER: &[Row] = &[
    PITCH,
    need("b", "Side of the square pins"),
    need("A", "Overall height"),
    may("e1", "Distance between the rows"),
    may("D", "Housing length, along the rows"),
    may("E", "Housing width"),
    may("A2", "Housing height"),
    PINS,
];
const SOCKET: &[Row] = &[
    PITCH,
    need("b", "Side of the square pins"),
    need("A", "Overall height, with spacers"),
    may("e1", "Distance between the rows"),
    may("D", "Housing length, along the rows"),
    may("E", "Housing width"),
    may("A2", "Housing height, without spacers"),
    may("A3", "Height of one spacer"),
    PINS,
];
const RIGHT_ANGLE_SOCKET: &[Row] = &[
    PITCH,
    need("b", "Side of the square pins"),
    need("A", "Overall height"),
    may("e1", "Distance between the rows"),
    may("D", "Housing length, along the rows"),
    may("E", "Housing depth"),
    may("F", "From the last row to the housing"),
    PINS,
];
const RIGHT_ANGLE_HEADER: &[Row] = &[
    PITCH,
    need("b", "Side of the square pins"),
    need("A", "Overall height"),
    may("e1", "Distance between the rows"),
    may("D", "Housing length, along the rows"),
    may("E", "Housing depth"),
    may("F", "From the last row to the housing"),
    may("L1", "Length of the mating ends"),
    PINS,
];
const TEST_POINT: &[Row] = &[
    need("b", "Lead width"),
    need("D", "Diameter or side of the body"),
    need("A", "Overall height"),
    may("c", "Lead thickness, if it is flat"),
    PINS,
];

pub(crate) fn of(family: &Family) -> &'static [Row] {
    match family {
        Family::Chip { .. } => CHIP,
        Family::MoldedFlat { .. } => MOLDED_FLAT,
        Family::GullWingDual { pins: 2 } => DIODE,
        Family::GullWingDual { .. } => GULL_WING_DUAL,
        Family::GullWingQuad { .. } => GULL_WING_QUAD,
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => NO_LEAD,
        Family::Bga { .. } => BGA,
        Family::Custom { .. } => CUSTOM,
        Family::Melf { .. } => MELF,
        Family::Can { .. } => CAN,
        Family::Dfn { pins: 3, .. } => DFN_3,
        Family::Dfn { pins: 4, .. } => DFN_4,
        Family::Dfn { .. } => DFN,
        Family::ChipArray { pins: 2, .. } | Family::CornerConcave { .. } => CERAMIC_2,
        Family::ChipArray { .. } => CHIP_ARRAY,
        Family::SmallOutline { prefix, .. } => match prefix.as_str() {
            p if p.ends_with('J') => J_LEAD,
            p if p.starts_with("DIPB") => BUTT,
            _ => FORMED,
        },
        Family::ChipCarrier { prefix, .. } => match prefix.as_str() {
            p if p.starts_with("PLCC") => PLCC,
            p if p.starts_with("LCC") => LCC,
            _ => GULL_WING_QUAD,
        },
        Family::Tab { .. } => TAB,
        Family::GridArray { prefix, .. } if prefix.starts_with("PGA") => PIN_GRID,
        Family::GridArray { .. } => GRID,
        Family::Axial { prefix, .. } if prefix.starts_with("JUMP") => JUMP,
        Family::Axial { .. } => AXIAL,
        Family::Radial { prefix, .. } if prefix.starts_with("LEDRD") => ROUND_LAMP,
        Family::Radial { .. } => RADIAL,
        Family::DualInLine { .. } => DUAL_IN_LINE,
        Family::SingleInLine { .. } => SINGLE_IN_LINE,
        Family::Flange { .. } => FLANGE,
        Family::RoundCan { pins: 2, .. } => TWO_PIN_CAN,
        Family::RoundCan { .. } => ROUND_CAN,
        Family::Header { prefix, .. } if prefix.starts_with("HDRRA") => RIGHT_ANGLE_HEADER,
        Family::Header { prefix, .. } if prefix.starts_with("HDRSRA") => RIGHT_ANGLE_SOCKET,
        Family::Header { prefix, .. } if prefix.starts_with("HDRS") => SOCKET,
        Family::Header { .. } => HEADER,
        Family::TestPoint { .. } => TEST_POINT,
    }
}
