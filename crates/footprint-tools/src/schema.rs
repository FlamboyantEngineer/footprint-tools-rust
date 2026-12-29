//! Pieces of the JSON Schemas of a spec and of an edit.

use serde_json::{Value, json};

use crate::validate::MAX_VALUE;

/// An object with these keys and no others.
pub(crate) fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// The schema with a description.
pub(crate) fn said(mut of: Value, text: &str) -> Value {
    of["description"] = json!(text);
    of
}

pub(crate) fn list(of: &Value) -> Value {
    json!({ "type": "array", "items": of })
}

/// A list of `n`.
pub(crate) fn several(of: &Value, n: usize) -> Value {
    json!({ "type": "array", "items": of, "minItems": n, "maxItems": n })
}

pub(crate) fn number() -> Value {
    json!({ "type": "number", "minimum": -MAX_VALUE, "maximum": MAX_VALUE })
}

pub(crate) fn text() -> Value {
    json!({ "type": "string" })
}

/// A [`Color`](crate::spec::Color).
pub(crate) fn color() -> Value {
    json!({ "anyOf": [
        said(text(), "#rrggbb, or a name such as black, red, amber or clear."),
        { "type": "array", "items": { "type": "number", "minimum": 0, "maximum": 1 }, "minItems": 3, "maxItems": 4 }
    ] })
}

/// A [`ModelArea`](crate::spec::ModelArea).
pub(crate) fn area() -> Value {
    object(
        &json!({
            "name": said(text(), "What it is, such as Contacts."),
            "pieces": said(list(&text()), "1 for a body, 1.2 for a volume on it, 1.* for all of those, f12 for a face, f12-f40 for faces in a row."),
            "finish": said(text(), "The metal or plastic, such as metal, gold or plastic-jet-black.")
        }),
        &["pieces", "finish"],
    )
}
