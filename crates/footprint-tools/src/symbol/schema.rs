use serde_json::{Value, json};

use crate::shape::schemas;
use crate::validate::MAX_PINS;
use crate::validate::shape::{MAX_COORD, MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE};

fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// JSON Schema of [`super::SymbolSpec`]: that of `schematic-tools` with the fields `drawing` and
/// `shapes`.
pub fn schema() -> Value {
    let mut of = schematic_tools::symbol::schema();
    of["properties"]["drawing"] = drawing_schema();
    let mut shapes = shapes_schema();
    shapes["description"] = json!(
        "Shapes over the automatic box, at any place in mm, X right, Y up. Not with drawing, which has its own."
    );
    of["properties"]["shapes"] = shapes;
    of
}

/// JSON Schema of a list of [`super::Graphic`].
pub(super) fn shapes_schema() -> Value {
    let items = schemas(|closed| {
        let mut own = vec![
            (
                "width",
                json!({"type":"number","minimum":MIN_SIZE,"maximum":MAX_WIDTH,"description":"Stroke width in mm, default 0.254."}),
                false,
            ),
            (
                "unit",
                json!({"type":"integer","minimum":1,"description":"The unit it belongs to, the first by default."}),
                false,
            ),
        ];
        if closed {
            own.push((
                "fill",
                json!({"type":"string","enum":["none","outline","background"],"description":"Fill with the outline or background color. Default none."}),
                false,
            ));
        }
        own
    });
    json!({"type":"array","maxItems":MAX_SHAPES,"items":items,
        "description":format!("Lines and shapes at any place, open, closed or filled, in mm, X right, Y up. Use at most {MAX_VERTICES} points across all polylines and polygons.")})
}

/// JSON Schema for the optional `drawing` field of [`super::SymbolSpec`].
pub fn drawing_schema() -> Value {
    let point = json!({"type":"array","items":{"type":"number","minimum":-MAX_COORD,"maximum":MAX_COORD},"minItems":2,"maxItems":2});
    let mut shapes = shapes_schema();
    shapes["minItems"] = json!(1);
    let pin = object(
        &json!({
            "number":{"type":"string","description":"First number of a symbol.pins entry. Stacked numbers share its placement."},
            "at":point,
            "direction":{"type":"string","enum":["right","up","left","down"],"description":"From the wire connection (at) toward the body."},
            "length":{"type":"number","minimum":0,"maximum":MAX_COORD,"description":"Distance from the wire end to the drawing in mm."}
        }),
        &["number", "at", "direction", "length"],
    );
    json!({
        "type":"object","additionalProperties":false,"required":["shapes","pins"],
        "description":"Draw the symbol in place of the automatic box, with any shape at any place. All points are [x,y] in mm, X right, Y up. Omit units and per-pin group and side. For several units give each pin and shape its unit.",
        "properties":{
            "shapes":shapes,
            "pins":{"type":"array","minItems":0,"maxItems":MAX_PINS,"items":pin,"description":"Place each symbol.pins entry exactly once. Use [] for a mechanical symbol without pins. Prefer wire ends on the 2.54 mm grid."},
            "showPinNames":{"type":"boolean","description":"Show pin names. Default false."},
            "showPinNumbers":{"type":"boolean","description":"Show pin numbers. Default false."}
        }
    })
}
