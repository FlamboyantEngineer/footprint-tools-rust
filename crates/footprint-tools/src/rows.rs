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

pub(crate) fn of(family: &Family) -> &'static [Row] {
    match family {
        Family::Chip { .. } => CHIP,
        Family::MoldedFlat { .. } => MOLDED_FLAT,
        Family::GullWingDual { .. } => GULL_WING_DUAL,
        Family::GullWingQuad { .. } => GULL_WING_QUAD,
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => NO_LEAD,
        Family::Bga { .. } => BGA,
        Family::Custom { .. } => CUSTOM,
    }
}
