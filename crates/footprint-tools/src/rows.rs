//! The rows of the dimension table that each family reads, with a label for forms.

use crate::family::HeaderKind;
use crate::spec::{Family, Form, Row};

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
const D3: Row = may("D3", "Metal in the top along Y, for a heat sink");
const E3: Row = may("E3", "Metal in the top along X, for a heat sink");
const E4: Row = may(
    "E4",
    "Width of a heat slug where it reaches the ends of the body",
);
const D4: Row = may("D4", "Depth of the notches at the ends that show the slug");
const D5: Row = may(
    "D5",
    "Length of a heat slug with narrow ends that stand out",
);
const A4: Row = may("A4", "Thickness of a heat slug that reaches the ends");
const OPENING: Row = may("D1", "Diameter of a round opening");
const OPENING_WIDTH: Row = may("E3", "Width of a rectangular opening");
const OPENING_LENGTH: Row = may("D3", "Length of a rectangular opening");
const PITCH: Row = need("e", "Pitch");
const LEAD: Row = need("b", "Lead width");
const FOOT: Row = need("L", "Foot length");

const CHIP: &[Row] = &[
    need("L", "Length"),
    need("W", "Width"),
    need("T", "Height"),
    need("t", "Length of the end terminals"),
    may("b", "Width of the terminals on top and under it"),
];
const CHIP_FEEDTHROUGH: &[Row] = &[
    need("L", "Length"),
    need("W", "Width"),
    need("T", "Height"),
    need("t", "Length of the end terminals"),
    need("b1", "Width of the terminals on the long sides, along X"),
    need("t1", "How far those reach over the top and the underside"),
    may("b", "Width of the end terminals, narrower than the chip"),
];
const CHIP_LAMP: &[Row] = &[
    need("L", "Length"),
    need("W", "Width"),
    need("T", "Height"),
    need("t", "Length of the end terminals"),
];
const MOLDED_FLAT: &[Row] = &[
    need("L", "Span from lead tip to lead tip"),
    need("Lp", "Foot length"),
    may("L1", "Length of a flat lead 1, if it is another"),
    LEAD,
    may("b1", "Width of a flat lead 1, if it is another"),
    may(
        "E2",
        "Width of the plate that a flat lead 1 is under the body",
    ),
    may("L2", "From the tip of lead 1 to that plate"),
    may("L3", "How far a flat lead 1 sticks out of the body"),
    may("D2", "Length of the base between leads bent under the body"),
    need("D", "Body length, along X"),
    need("E", "Body width, along Y"),
    A,
    A1,
    A2,
    C,
];
/// The same of an LED in a white housing.
const MOLDED_LAMP: &[Row] = &[
    need("L", "Span from lead tip to lead tip"),
    need("Lp", "Foot length"),
    LEAD,
    need("D", "Body length, along X"),
    need("E", "Body width, along Y"),
    OPENING,
    OPENING_WIDTH,
    OPENING_LENGTH,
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
    D3,
    E3,
    E4,
    D4,
    D5,
    A4,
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
    D3,
    E3,
    E4,
    D4,
    D5,
    A4,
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
    may(
        "L1",
        "Pullback of the terminals from the body's edge, a part of L",
    ),
    may("E1", "Mold cap along X, on a frame as large as the body"),
    may("D1", "Mold cap along Y, on a frame as large as the body"),
    D2,
    E2,
    D3,
    E3,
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
    D3,
    E3,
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
    D2,
    E2,
    D3,
    E3,
    E4,
    D4,
    D5,
    A4,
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
const INDUCTOR: &[Row] = &[
    need("E", "Body length, along the terminals"),
    need("D", "Body width"),
    need("A", "Overall height"),
    need("L", "Span over the terminals"),
    need("Lp", "Terminal length on the board"),
    LEAD,
    may("D1", "Core diameter"),
    A1,
    C,
];
const OFF_CENTRE: Row = may(
    "e2",
    "From the middle of the body to the terminals on the right, if not half of e",
);
const FLANK_WIDTH: Row = may("b3", "Width of the metal up the ends of the body");
const FLANK_HEIGHT: Row = may("T", "Height of the metal up the ends of the body");
const DFN: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("L", "Terminal size along X"),
    need("b", "Terminal size along Y"),
    need("e", "Distance between terminal centres along X"),
    may("L1", "Size of terminal 1 along X, if it is another"),
    OFF_CENTRE,
    FLANK_WIDTH,
    FLANK_HEIGHT,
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
    OFF_CENTRE,
    FLANK_WIDTH,
    FLANK_HEIGHT,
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
    OFF_CENTRE,
    FLANK_WIDTH,
    FLANK_HEIGHT,
    A,
    A1,
    A2,
];
const HALF_HOLE: Row = may("R", "Radius of the half holes in the terminals");
const CERAMIC_2: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("A", "Overall height"),
    need("L", "Terminal length, from the edge inward"),
    need("b", "Terminal width"),
    HALF_HOLE,
    A1,
];
/// The same with a middle that stands higher than the ends.
const CHIP_BOARD: &[Row] = &[
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    need("A", "Overall height"),
    need("L", "Terminal length, from the edge inward"),
    need("b", "Terminal width"),
    HALF_HOLE,
    may("E1", "Length of a raised middle along X"),
    may("A3", "Height of the ends beside it"),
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
    HALF_HOLE,
    A1,
];
const J_EXIT: Row = may(
    "A1",
    "Height of the leads where they leave the body, or below 0.45 A the standoff under it",
);
const J_CLEAR: Row = may(
    "A3",
    "Standoff under the body where A1 is the height of the leads",
);
const J_LEAD: &[Row] = &[
    PITCH,
    LEAD,
    need("E", "Overall lead span"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    may("E2", "Span between the lead contacts on the board"),
    may("b2", "Lead width at the body, down to the bend"),
    A,
    J_EXIT,
    A2,
    J_CLEAR,
    C,
];
const LAMP: &[Row] = &[
    PITCH,
    LEAD,
    need("E", "Overall lead span"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    need("L", "Foot length"),
    FIRST_FOOT,
    OPENING,
    OPENING_WIDTH,
    OPENING_LENGTH,
    A,
    A1,
    A2,
    C,
];
const FIRST_FOOT: Row = may("L1", "Foot length on the side of pin 1, if it is another");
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
/// The same with leads bent under the body.
const INWARD: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    FIRST_FOOT,
    need("E", "Span from lead tip to lead tip"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    A,
    A1,
    A2,
    C,
];
const FLAT: &[Row] = &[
    PITCH,
    LEAD,
    FOOT,
    need("E", "Span from lead tip to lead tip"),
    need("E1", "Body width, without the leads"),
    need("D", "Body length"),
    may(
        "L1",
        "Length of the leads of the first side, if it is another",
    ),
    may(
        "E2",
        "Length of a plate that the middle lead of the second side is",
    ),
    may("D2", "Width of that plate"),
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
    may("b1", "Lead width at the body, down to the bend"),
    A,
    J_EXIT,
    A2,
    J_CLEAR,
    C,
];
const LCC: &[Row] = &[
    PITCH,
    need("b", "Terminal width"),
    need("L", "Terminal length"),
    need("E", "Body size along X"),
    need("D", "Body size along Y"),
    may("L1", "Length of terminal 1, if longer"),
    HALF_HOLE,
    may("h", "Cut of the corners of the body"),
    may("h1", "Cut of the corner at pin 1"),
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
    may(
        "b3",
        "Width of the tab outside the body, if it differs from D2",
    ),
    may("c2", "Thickness of the tab, if it differs from the leads"),
    may(
        "D4",
        "Width over the wings of the tab that show at the sides of the body",
    ),
    may("b4", "Length of the wings of the tab"),
    may("b2", "Lead width next to the body"),
    may("L2", "How far the leads have that width"),
    may("b5", "Width of the stub of a lead that is cut off"),
    may("L4", "Length of the stub of a lead that is cut off"),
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
/// Where `L` is the length of the body.
const TAILS: Row = may("L2", "Lead length below the board's surface");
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
    TAILS,
];
const IN_SQUARE: Row = may(
    "e1",
    "Distance between two rows, if it has four leads in a square",
);
const STOPS: Row = may("b1", "Width of the stops on its leads");
const RADIAL: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    may("D", "Body diameter, if it is round"),
    may("L", "Body length, if it is not"),
    may("W", "Body width or thickness, if it is not round"),
    may("c", "Lead thickness, if it is flat"),
    IN_SQUARE,
    A1,
    TAILS,
];
const RADIAL_ROUND: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    need("D", "Body diameter"),
    may("c", "Lead thickness, if it is flat"),
    IN_SQUARE,
    A1,
    TAILS,
];
const RADIAL_BOX: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    need("L", "Body length"),
    need("W", "Body width"),
    may("c", "Lead thickness, if it is flat"),
    IN_SQUARE,
    A1,
    TAILS,
];
const BOX_LAMP: &[Row] = &[
    WIRE,
    need("e", "Lead spacing"),
    need("A", "Overall height"),
    need("L", "Body length"),
    need("W", "Body width"),
    may("c", "Lead thickness, if it is flat"),
    IN_SQUARE,
    STOPS,
    A1,
    TAILS,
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
    IN_SQUARE,
    STOPS,
    A1,
    TAILS,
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
    may(
        "b3",
        "The same of the four leads at the ends, if they are half ones",
    ),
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
    may("b1", "Width of the leads' shoulders, on a dipped body"),
    may("c", "Lead thickness, if it is flat"),
    may("Q", "From the front of the body to the pins"),
    may("e1", "Offset of every second pin"),
    may(
        "e2",
        "Pitch where the pins leave the body, if they are spread",
    ),
    PINS,
];
const FLANGE: &[Row] = &[
    PITCH,
    LEAD,
    need("D", "Width"),
    need("A", "Thickness"),
    need("H", "Length of the body with its flange"),
    may("H1", "Length of the bare flange, or of the thin part"),
    may("A2", "Thickness of the flange, or of the thin part"),
    may("S", "Cut of the corners at the end of the flange"),
    may("P", "Diameter of the hole in the flange"),
    may("Q1", "From the end of the flange to the hole"),
    may(
        "Q",
        "From the back of the flange to the near side of the leads",
    ),
    may("D2", "Width of the metal, if it is narrower than the body"),
    may("R", "Radius of the notches beside the hole"),
    may("R1", "Radius of a second pair of notches"),
    may("Q2", "From the hole to the second pair of notches"),
    may("L1", "Lead length from the body to the board or the bend"),
    may("b1", "Lead width next to the body"),
    may(
        "b2",
        "Width of the middle one of three leads next to the body",
    ),
    may("e1", "How far the second, fourth, ... pin is set forward"),
    may("e2", "How far the first, third, ... pin is set forward"),
    C,
    PINS,
];
const FLANGE_THICKNESS: Row = may("F1", "Thickness of the flange");
const TAB_WIDTH: Row = may("j", "Width of the tab");
const TAB_LENGTH: Row = may("k", "Length of the tab");
const ROUND_CAN: &[Row] = &[
    need("D", "Flange diameter"),
    need("A", "Overall height"),
    need("b", "Pin diameter"),
    need("e", "Diameter of the pin circle"),
    may("D1", "Can diameter"),
    FLANGE_THICKNESS,
    TAB_WIDTH,
    TAB_LENGTH,
    A1,
    PINS,
];
/// A bridge rectifier, which is square or round.
const BRIDGE_CAN: &[Row] = &[
    may("E", "Side of a square body. It or D is needed"),
    may("D", "Diameter of a round body. It or E is needed"),
    need("A", "Overall height"),
    need("b", "Pin diameter"),
    need(
        "e",
        "Diameter of the pin circle, 1.414 times the distance between neighbouring pins",
    ),
    may("P", "Diameter of the screw hole of a square body"),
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
    FLANGE_THICKNESS,
    TAB_WIDTH,
    TAB_LENGTH,
    may("E", "Length of a rhombic flange"),
    may("Q", "Distance between its screws"),
    may("P", "Diameter of its holes"),
    may("F", "From the middle to the line of the pins"),
    A1,
    PINS,
];
const SQUARE_PIN: Row = may("b", "Side of the square pins");
const BETWEEN_ROWS: Row = may("e1", "Distance between the rows");
const HOUSING_LENGTH: Row = may("D", "Housing length, along the rows");
const HOUSING_WIDTH: Row = may("E", "Housing width");
const HOUSING_DEPTH: Row = may("E", "Housing depth");
const TO_HOUSING: Row = may("F", "From the last row to the housing");
const HEADER_SPAN: Row = may("S", "Span from lead tip to lead tip");
const HEADER_FOOT: Row = may("Lp", "Length of the leads on the board");
const SPACER: Row = may("A3", "Height of one spacer");
const HEADER: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Height to the tips of the pins, without spacers"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    may("A2", "Housing height"),
    SPACER,
    PINS,
];
const HEADER_ON_BOARD: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    may("A2", "Housing height"),
    A1,
    HEADER_SPAN,
    HEADER_FOOT,
];
const SOCKET: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Housing height, without spacers"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    SPACER,
    PINS,
];
const SOCKET_ON_BOARD: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    A1,
    HEADER_SPAN,
    HEADER_FOOT,
];
const RIGHT_ANGLE_SOCKET: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_DEPTH,
    TO_HOUSING,
    PINS,
];
const RIGHT_ANGLE_HEADER: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_DEPTH,
    TO_HOUSING,
    may("L1", "Length of the mating ends"),
    PINS,
];
const FLOOR: Row = may("A2", "Thickness of the housing's floor");
const TIPS: Row = may("A3", "From the back of the housing to the tips of the pins");
const WALL: Row = may("T", "Thickness of the housing's walls");
const NOTCH: Row = may("N", "Width of the opening for the plug's key");
const BOX_HEADER: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    FLOOR,
    TIPS,
    WALL,
    NOTCH,
    PINS,
];
const BOX_HEADER_ON_BOARD: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_WIDTH,
    FLOOR,
    TIPS,
    WALL,
    NOTCH,
    A1,
    HEADER_SPAN,
    HEADER_FOOT,
];
const RIGHT_ANGLE_BOX_HEADER: &[Row] = &[
    PITCH,
    SQUARE_PIN,
    need("A", "Overall height"),
    BETWEEN_ROWS,
    HOUSING_LENGTH,
    HOUSING_DEPTH,
    FLOOR,
    TIPS,
    WALL,
    NOTCH,
    TO_HOUSING,
    PINS,
];

fn header(kind: HeaderKind) -> &'static [Row] {
    match (kind.socket, kind.shrouded, kind.right_angle, kind.on_board) {
        (true, _, true, _) => RIGHT_ANGLE_SOCKET,
        (true, _, _, true) => SOCKET_ON_BOARD,
        (true, ..) => SOCKET,
        (_, true, true, _) => RIGHT_ANGLE_BOX_HEADER,
        (_, true, _, true) => BOX_HEADER_ON_BOARD,
        (_, true, ..) => BOX_HEADER,
        (_, _, true, _) => RIGHT_ANGLE_HEADER,
        (.., true) => HEADER_ON_BOARD,
        _ => HEADER,
    }
}

const TEST_POINT: &[Row] = &[
    need("b", "Lead width"),
    need("D", "Diameter or side of the body"),
    need("A", "Overall height"),
    may("c", "Lead thickness, if it is flat"),
    PINS,
];

const DIAMETER: Row = need("D", "Diameter of the body");
const HEIGHT: Row = need("A", "Height of the body above the board");
const PEG: Row = may("D1", "Diameter of the part in the board");
const PEG_LENGTH: Row = may("L", "Length of the part in the board");
const SCREW: Row = need("M", "Thread diameter");
const SCREW_PITCH: Row = may("e", "Thread pitch, if it is not the coarse one");
const BORE: Row = need("P", "Diameter of the bore");
const RING_OUTER: Row = may("Z", "Outer diameter of the pad");
const RING_INNER: Row = may("G", "Inner diameter of the pad");
const BOARD_HOLE: Row = may("Dh", "Hole in the board");
const PASTE_OUTER: Row = may("Zp", "Outer diameter of the paste");
const PASTE_INNER: Row = may("Gp", "Inner diameter of the paste");
const PASTE_BAR: Row = may("g", "Gap between the parts of the paste");
const STANDOFF: &[Row] = &[
    SCREW,
    DIAMETER,
    HEIGHT,
    PEG,
    PEG_LENGTH,
    SCREW_PITCH,
    may("L2", "Thread depth, if it does not go through"),
    RING_OUTER,
    RING_INNER,
    BOARD_HOLE,
    PASTE_OUTER,
    PASTE_INNER,
    PASTE_BAR,
];
const STUD: &[Row] = &[
    SCREW,
    DIAMETER,
    HEIGHT,
    need("L1", "Length of the stud"),
    PEG,
    PEG_LENGTH,
    SCREW_PITCH,
    RING_OUTER,
    RING_INNER,
    BOARD_HOLE,
    PASTE_OUTER,
    PASTE_INNER,
    PASTE_BAR,
];
const PLAIN_STANDOFF: &[Row] = &[
    BORE,
    DIAMETER,
    HEIGHT,
    PEG,
    PEG_LENGTH,
    RING_OUTER,
    RING_INNER,
    BOARD_HOLE,
    PASTE_OUTER,
    PASTE_INNER,
    PASTE_BAR,
];
const BLOCK_LENGTH: Row = need("E", "Length along the bore");
const BLOCK_WIDTH: Row = need("D", "Width across the bore");
const BORE_HEIGHT: Row = need("Q", "Height of the bore's axis above the board");
const STEP_LENGTH: Row = may("L3", "Length of the steps under the ends");
const STEP_HEIGHT: Row = may("A1", "Height of the steps under the ends");
const PAD_GAP: Row = may("g", "Gap between the pads");
const BLOCK: &[Row] = &[
    SCREW,
    BLOCK_LENGTH,
    BLOCK_WIDTH,
    need("A", "Overall height"),
    BORE_HEIGHT,
    SCREW_PITCH,
    STEP_LENGTH,
    STEP_HEIGHT,
    PAD_GAP,
];
const PLAIN_BLOCK: &[Row] = &[
    BORE,
    BLOCK_LENGTH,
    BLOCK_WIDTH,
    need("A", "Overall height"),
    BORE_HEIGHT,
    STEP_LENGTH,
    STEP_HEIGHT,
    PAD_GAP,
];

const PIN: Row = need("D1", "Diameter of the pins in the board");
const PIN_LENGTH: Row = need("L", "Length of the pins in the board");
const PIN_SPACING: Row = need("S", "Distance between the two pins");
const PINNED_BLOCK: &[Row] = &[
    BORE,
    BLOCK_LENGTH,
    BLOCK_WIDTH,
    need("A", "Overall height"),
    BORE_HEIGHT,
    PIN,
    PIN_LENGTH,
    PIN_SPACING,
    STEP_LENGTH,
    STEP_HEIGHT,
    BOARD_HOLE,
    PASTE_BAR,
];

const SUBSTRATE: Row = may("c", "Substrate thickness, under the metal cover");
const COVER_X: Row = may("E4", "Metal cover along X");
const COVER_Y: Row = may("D4", "Metal cover along Y");
const RAISED_COVER: &[Row] = &[
    SUBSTRATE,
    COVER_X,
    COVER_Y,
    may("c2", "Thickness of the cover at its brim"),
    may("E3", "Raised flat of the cover along X"),
    may("D3", "Raised flat of the cover along Y"),
    may("S", "Width of the slope around the raised flat, from above"),
];
const CERAMIC_LID: &[Row] = &[FLANK_WIDTH, FLANK_HEIGHT];
const FLAT_COVER: &[Row] = &[SUBSTRATE, COVER_X, COVER_Y];

pub(crate) fn of_form(form: Form) -> &'static [Row] {
    match form {
        Form::RaisedCover => RAISED_COVER,
        Form::FlatCover => FLAT_COVER,
        Form::CeramicLid => CERAMIC_LID,
        _ => &[],
    }
}

pub(crate) fn of(family: &Family) -> &'static [Row] {
    match family {
        Family::Chip { prefix } if prefix.starts_with("LED") => CHIP_LAMP,
        Family::Chip { .. } => CHIP,
        Family::MoldedFlat { prefix } if prefix.starts_with("LED") => MOLDED_LAMP,
        Family::MoldedFlat { .. } => MOLDED_FLAT,
        Family::GullWingDual { pins: 2 } => DIODE,
        Family::GullWingDual { .. } => GULL_WING_DUAL,
        Family::GullWingQuad { .. } => GULL_WING_QUAD,
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. } => NO_LEAD,
        Family::Bga { .. } => BGA,
        Family::Custom { .. } => CUSTOM,
        Family::Melf { .. } => MELF,
        Family::Can { prefix } if prefix.starts_with("IND") => INDUCTOR,
        Family::Can { .. } => CAN,
        Family::Dfn { pins: 3, .. } => DFN_3,
        Family::Dfn { pins: 4, .. } => DFN_4,
        Family::Dfn { .. } => DFN,
        Family::ChipFeedthrough { .. } => CHIP_FEEDTHROUGH,
        Family::ChipArray { pins: 2, prefix }
            if prefix.starts_with("DIO") || prefix.starts_with("LED") =>
        {
            CHIP_BOARD
        }
        Family::ChipArray { pins: 2, .. } | Family::CornerConcave { .. } => CERAMIC_2,
        Family::ChipArray { .. } => CHIP_ARRAY,
        Family::SmallOutline { prefix, .. } => match prefix.as_str() {
            p if p.starts_with("LED") => LAMP,
            p if p.ends_with('J') => J_LEAD,
            p if p.starts_with("DIPB") => BUTT,
            p if p.ends_with("FL") => FLAT,
            p if p.starts_with("CFP") => FORMED,
            _ => INWARD,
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
        Family::Radial { prefix, .. } if prefix.starts_with("LEDRR") => BOX_LAMP,
        Family::Radial { prefix, .. } if prefix.ends_with("RD") => RADIAL_ROUND,
        Family::Radial { prefix, .. } if prefix.ends_with("RR") => RADIAL_BOX,
        Family::Radial { .. } => RADIAL,
        Family::DualInLine { .. } => DUAL_IN_LINE,
        Family::SingleInLine { .. } => SINGLE_IN_LINE,
        Family::Flange { .. } => FLANGE,
        Family::RoundCan { prefix, pins: 2 } if !prefix.starts_with("BR") => TWO_PIN_CAN,
        Family::RoundCan { prefix, .. } if !prefix.starts_with("TO") => BRIDGE_CAN,
        Family::RoundCan { .. } => ROUND_CAN,
        Family::Header { prefix, .. } => header(HeaderKind::of(prefix)),
        Family::TestPoint { .. } => TEST_POINT,
        Family::Standoff { prefix } => match prefix.as_str() {
            "SPC" => PLAIN_STANDOFF,
            "SPCRA" => PLAIN_BLOCK,
            "SPCPRA" => PINNED_BLOCK,
            "STDE" => STUD,
            p if p.ends_with("RA") => BLOCK,
            _ => STANDOFF,
        },
    }
}
