//! What `footprint_tools::symbol` has of `schematic-tools` (FP-SYM).

#![cfg(feature = "symbols")]

use footprint_tools::Error;
use footprint_tools::shape::Primitive;
use footprint_tools::symbol::{SymbolEdit, SymbolSpec, apply, build, describe_shapes, edit_schema};
use schematic_tools::shape::Primitive as Shape;
use schematic_tools::symbol::{SymbolSpec as Original, build as original};
use serde_json::{Value, json};

fn capacitor() -> Value {
    json!({
        "name": "Capacitor", "reference": "C", "value": "100n",
        "pins": [{"numbers":["1"],"kind":"passive"},{"numbers":["2"],"kind":"passive"}],
        "drawing": {
            "shapes": [
                {"kind":"line","start":[-1.27,0.5],"end":[1.27,0.5]},
                {"kind":"line","start":[-1.27,-0.5],"end":[1.27,-0.5]}
            ],
            "pins": [
                {"number":"2","at":[0,-2.54],"direction":"up","length":2.04},
                {"number":"1","at":[0,2.54],"direction":"down","length":2.04}
            ]
        }
    })
}

/// FP-SYM-1.1: the types are those of `schematic-tools`, and draw, describe and edit a symbol.
#[test]
fn a_symbol_with_artwork_is_drawn_and_edited_here() {
    let spec: SymbolSpec = serde_json::from_value(capacitor()).unwrap();
    let drawn = build(&spec).unwrap().symbol;
    let same: Original = spec;
    assert_eq!(original(&same).unwrap().symbol, drawn);
    assert_eq!(describe_shapes(&drawn).len(), 2);
    let edit = json!({
        "remove_shapes": [1],
        "add_shapes": [{"kind":"circle","center":[0,0],"radius":0.5}]
    });
    let edit: SymbolEdit = serde_json::from_value(edit).unwrap();
    let (after, _) = apply(&drawn, &edit).unwrap();
    assert_eq!(describe_shapes(&after).len(), 2);
    assert_ne!(after.graphics, drawn.graphics);
    assert!(edit_schema()["properties"].get("remove_shapes").is_some());
}

/// FP-SYM-1.2: an error keeps its reason, and says once what kind it is.
#[test]
fn errors_become_those_of_this_crate() {
    let mut input = capacitor();
    input["pins"][1]["numbers"] = json!(["3"]);
    let spec: SymbolSpec = serde_json::from_value(input).unwrap();
    let theirs = build(&spec).unwrap_err();
    let reason = theirs.to_string();
    let ours = Error::from(theirs);
    assert!(matches!(ours, Error::Invalid(_)), "{ours:?}");
    assert_eq!(ours.to_string().matches("invalid").count(), 1, "{ours}");
    let why = |text: &str| text.split_once(": ").unwrap().1.to_owned();
    assert_eq!(why(&ours.to_string()), why(&reason));
}

/// FP-SYM-2.1: the shapes of footprints and of symbols are one type.
#[test]
fn footprints_and_symbols_share_their_shapes() {
    let shape = json!({"kind":"circle","center":[0,0],"radius":0.5});
    let ours: Primitive = serde_json::from_value(shape.clone()).unwrap();
    let theirs: Shape = ours;
    assert_eq!(serde_json::to_value(theirs).unwrap()["kind"], shape["kind"]);
}
