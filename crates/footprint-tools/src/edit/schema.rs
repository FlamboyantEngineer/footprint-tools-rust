//! The JSON Schema of an edit, for models that write one.

use serde_json::{Value, json};

use super::MIN_LENGTH;
use crate::shape::{DrawingLayer, drawings_schema};
use crate::validate::MAX_VALUE;

fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// JSON Schema of [`FootprintEdit`](super::FootprintEdit).
pub fn schema() -> Value {
    let said = |mut of: Value, text: &str| {
        of["description"] = json!(text);
        of
    };
    let text = json!({"type":"string"});
    let number = json!({"type":"number","minimum":-MAX_VALUE,"maximum":MAX_VALUE});
    let length = json!({"type":"number","minimum":MIN_LENGTH,"maximum":MAX_VALUE});
    let list = |of: &Value, n: usize| json!({"type":"array","items":of,"minItems":n,"maxItems":n});
    let size = said(
        list(&length, 2),
        "Width and height before rotation. A pad with a shape of its own needs shape too.",
    );
    let rotation = said(number.clone(), "Degrees counter-clockwise.");
    let drill = said(
        length.clone(),
        "Hole diameter, less than the size of the pad; the width of a slot.",
    );
    let slot_length = said(
        json!({"type":"number","minimum":0,"maximum":MAX_VALUE}),
        "Length of a slot from end to end, more than drill. 0 makes the hole round.",
    );
    let slot_rotation = said(
        number.clone(),
        "Direction of a slot, degrees counter-clockwise from the x axis of the pad.",
    );
    let color = json!({"anyOf":[
        {"type":"string","description":"#rrggbb"},
        {"type":"array","items":{"type":"number","minimum":0,"maximum":1},"minItems":3,"maxItems":4}
    ]});
    let pad = object(
        &json!({
            "numbers":{"type":"array","items":text,"minItems":1,"description":"The numbers they have now, or * for every numbered pad."},
            "at":said(list(&number, 2), "Only the pad with this center, when several share the number."),
            "new_number":text,
            "center":said(list(&number, 2), "The new center, for one pad."),
            "shift":said(list(&number, 2), "Moves the pads by this much."),
            "outward":said(number.clone(), "Moves the pads away from the middle of the part, or towards it when negative."),
            "size":size,
            "rotation":rotation,
            "shape":{"type":"string","enum":["rect","round_rect","circle","oval"]},
            "corner":{"type":"number","minimum":0,"maximum":0.5,"description":"Corner radius of a round_rect as a part of the shorter side."},
            "drill":drill,
            "slot_length":slot_length,
            "slot_rotation":slot_rotation
        }),
        &["numbers"],
    );
    let new_pad = object(
        &json!({
            "number":text,
            "center":list(&number, 2),
            "like":{"type":"string","description":"The pad to copy size, shape, layers and hole from."},
            "size":size,
            "rotation":rotation,
            "drill":drill,
            "slot_length":slot_length,
            "slot_rotation":slot_rotation
        }),
        &["number", "center", "like"],
    );
    let hole = object(
        &json!({
            "at":said(list(&number, 2), "Center."),
            "diameter":said(length.clone(), "Diameter; the width of a slot."),
            "slot_length":said(length, "Length of a slot from end to end, more than its width."),
            "slot_rotation":said(number.clone(), "Direction of a slot, degrees counter-clockwise from the x axis.")
        }),
        &["at", "diameter"],
    );
    let area = object(
        &json!({
            "name":{"type":"string","description":"What it is, such as Contacts."},
            "pieces":{"type":"array","items":text,"description":"1 for a body, 1.2 for a volume on it, 1.* for all of those, f12 for a face, f12-f40 for faces in a row."},
            "finish":{"type":"string","description":"The metal or plastic, such as metal, gold or plastic-jet-black."}
        }),
        &["pieces", "finish"],
    );
    let model = object(
        &json!({
            "index":{"type":"integer","minimum":0,"description":"Which 3D model, counted from 0, when the footprint has several. Left out, file and remove are for all of them and the other keys for the first."},
            "file":{"type":"string","description":"STEP, IGES, VRML or STL file to use instead; it is embedded, an IGES file as STEP."},
            "rotation":said(list(&number, 3), "Degrees about X, then Y, then Z. For a new file, found when left out."),
            "offset":said(list(&number, 3), "Offset after the turn."),
            "scale":said(list(&number, 3), "Size against that of the file along X, Y and Z, before the turn; 1 for its own. A new file with it needs rotation and offset."),
            "colors":{"type":"object","additionalProperties":color,"description":"Colors by part id; an id ending in * is for every part that starts so."},
            "finishes":{"type":"object","additionalProperties":{"type":"string"},"description":"The metal or plastic, such as metal, gold or plastic-jet-black, that each color of a STEP or VRML model becomes, by the color as #rrggbb."},
            "remove_marks":{"type":"array","items":text,"description":"Ids of writing and signs to take off a STEP or VRML model."},
            "areas":{"type":"array","items":area,"description":"Metals and plastics for bodies, volumes and faces of a STEP or VRML model, whatever their color. A later one goes over an earlier one."},
            "remove":{"type":"boolean","description":"Takes the model out; no other key beside it."}
        }),
        &[],
    );
    let edit = object(
        &json!({
            "name":{"type":"string","description":"New name in the library."},
            "description":text,
            "pads":{"type":"array","items":pad,"description":"Pads to change, in this order."},
            "add_pads":{"type":"array","items":new_pad,"description":"A drill makes a copy of a pad without a hole a plated through-hole pad."},
            "remove_pads":{"type":"array","items":text,"description":"Numbers of the pads to remove."},
            "remove_drawings":{"type":"array","items":{"type":"integer","minimum":0},"description":"Drawings to take out, by their index in the footprint as it was read. To change one, remove it and add the new one."},
            "clear_layers":{"type":"array","items":{"type":"string","enum":DrawingLayer::ALL},"description":"Layers to take all drawings from before the new ones come. Texts stay."},
            "add_drawings":drawings_schema(),
            "remove_holes":{"type":"array","items":list(&number, 2),"description":"Centers of the unplated holes to take out."},
            "add_holes":{"type":"array","items":hole,"description":"Unplated holes and slots to add, such as for a locating peg."},
            "model":said(model, "The 3D model.")
        }),
        &[],
    );
    said(
        edit,
        "Changes to a footprint, in mm with x to the right and y up. What is left out stays as it is.",
    )
}
