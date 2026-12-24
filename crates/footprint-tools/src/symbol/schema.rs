use serde_json::{Value, json};

fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// JSON Schema of [`super::SymbolSpec`]: that of `schematic-tools` with the field `drawing`.
pub fn schema() -> Value {
    let mut of = schematic_tools::symbol::schema();
    of["properties"]["drawing"] = drawing_schema();
    of
}

/// JSON Schema for the optional `drawing` field of [`super::SymbolSpec`].
pub fn drawing_schema() -> Value {
    use super::{MAX_COORD, MAX_PINS, MAX_POINTS, MAX_SHAPES, MAX_VERTICES, MAX_WIDTH, MIN_SIZE};

    let coord = json!({"type":"number","minimum":-MAX_COORD,"maximum":MAX_COORD});
    let point = json!({"type":"array","items":coord,"minItems":2,"maxItems":2});
    let points =
        |min: usize| json!({"type":"array","items":point,"minItems":min,"maxItems":MAX_POINTS});
    let radius = json!({"type":"number","minimum":MIN_SIZE,"maximum":MAX_COORD});
    let shape = |kind: &str, mut props: Value, required: &[&str]| {
        props["kind"] = json!({"const":kind});
        props["width"] = json!({"type":"number","minimum":MIN_SIZE,"maximum":MAX_WIDTH,"description":"Stroke width in mm, default 0.254."});
        if matches!(kind, "polygon" | "rect" | "circle") {
            props["fill"] = json!({"type":"string","enum":["none","outline","background"],"description":"Fill with the outline or background color. Default none."});
        }
        let required: Vec<&str> = ["kind"].iter().chain(required).copied().collect();
        object(&props, &required)
    };
    let shapes = json!({"type":"array","minItems":1,"maxItems":MAX_SHAPES,
        "description":format!("Use at most {MAX_VERTICES} points across all polylines and polygons."),
        "items":{"anyOf":[
            shape("line", json!({"start":point,"end":point}), &["start","end"]),
            shape("polyline", json!({"points":points(2)}), &["points"]),
            shape("polygon", json!({"points":points(3)}), &["points"]),
            shape("rect", json!({"start":point,"end":point}), &["start","end"]),
            shape("circle", json!({"center":point,"radius":radius}), &["center","radius"]),
            shape("arc", json!({"center":point,"radius":radius,
                "startAngle":{"type":"number","minimum":-360,"maximum":360,"description":"Degrees counterclockwise from the positive X axis."},
                "sweep":{"type":"number","exclusiveMinimum":-360,"exclusiveMaximum":360,"description":"Nonzero angle in degrees, positive counterclockwise."}
            }), &["center","radius","startAngle","sweep"])
        ]}
    });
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
        "description":"Draw a single unit in place of the automatic box. All points are [x,y] in mm, X right, Y up. Omit units and per-pin group, side and unit.",
        "properties":{
            "shapes":shapes,
            "pins":{"type":"array","minItems":0,"maxItems":MAX_PINS,"items":pin,"description":"Place each symbol.pins entry exactly once. Use [] for a mechanical symbol without pins. Prefer wire ends on the 2.54 mm grid."},
            "showPinNames":{"type":"boolean","description":"Show pin names. Default false."},
            "showPinNumbers":{"type":"boolean","description":"Show pin numbers. Default false."}
        }
    })
}
