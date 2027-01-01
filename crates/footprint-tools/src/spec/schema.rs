//! The JSON Schema of a package spec, for forms, editors and models that write one.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::{Family, Form};
use crate::kinds::{Positions, all};
use crate::schema::{area, color, list, number, object, said, several, text};
use crate::shape::drawings_schema;
use crate::validate::MAX_VALUE;

fn one_of(values: &[&str]) -> Value {
    json!({ "type": "string", "enum": values })
}

fn by_name(of: &Value) -> Value {
    json!({ "type": "object", "additionalProperties": of })
}

fn yes() -> Value {
    json!({ "type": "boolean" })
}

fn size() -> Value {
    json!({ "type": "number", "minimum": 0, "maximum": MAX_VALUE })
}

fn point() -> Value {
    several(&number(), 2)
}

/// A dimension in each of its forms.
fn dim() -> Value {
    let value = json!({ "type": ["number", "null"] });
    let parts = json!({
        "min": { "type": "number" },
        "nom": { "type": "number" },
        "max": { "type": "number" },
        "qualifier": one_of(&["toleranced", "basic", "reference"])
    });
    json!({ "anyOf": [
        said(json!({ "type": "number" }), "An exact value."),
        said(text(), "As a datasheet has it: 0.50 BSC, 1.75 MAX, 0.90 ±0.10, 0.80 0.90 1.00."),
        {
            "type": "array", "items": value, "minItems": 1, "maxItems": 3,
            "description": "[min, max] or [min, nom, max]; null for one that is not given."
        },
        object(&parts, &[])
    ] })
}

fn land_shape() -> Value {
    one_of(&["rect", "roundrect", "oval", "circle"])
}

/// The types of a family with the counts each needs and may have.
const FAMILIES: [(&str, &[&str], &[&str]); 27] = [
    ("chip", &[], &["prefix"]),
    ("molded_flat", &[], &["prefix"]),
    ("gull_wing_dual", &["pins"], &[]),
    ("gull_wing_quad", &["pins_x", "pins_y"], &[]),
    ("no_lead_dual", &["pins"], &[]),
    ("no_lead_quad", &["pins_x", "pins_y"], &[]),
    ("bga", &["rows", "cols"], &[]),
    ("melf", &[], &["prefix"]),
    ("can", &[], &["prefix"]),
    ("dfn", &["pins"], &["prefix"]),
    ("chip_array", &["prefix", "pins"], &[]),
    ("chip_feedthrough", &[], &["prefix"]),
    ("corner_concave", &[], &["prefix"]),
    ("small_outline", &["prefix", "pins"], &[]),
    ("chip_carrier", &["pins_x", "pins_y"], &["prefix"]),
    ("tab", &["pins"], &["prefix"]),
    (
        "grid_array",
        &["prefix", "rows", "cols"],
        &["staggered", "square"],
    ),
    ("axial", &[], &["prefix", "vertical"]),
    ("radial", &[], &["prefix", "pins"]),
    ("dual_in_line", &["pins"], &["prefix"]),
    ("single_in_line", &["pins"], &["prefix"]),
    ("flange", &["pins"], &["prefix", "lying", "face_down"]),
    ("round_can", &["pins"], &["prefix"]),
    ("header", &["rows", "pins"], &["prefix"]),
    ("test_point", &[], &["prefix"]),
    ("standoff", &[], &["prefix"]),
    ("custom", &[], &["prefix"]),
];

/// The same family with each prefix that it knows. Arrays know the ends of theirs, and read more for
/// a diode or a crystal than for the others.
fn with_each_prefix(family: &Family) -> Vec<Family> {
    let heads: &[&str] = match family {
        Family::ChipArray { .. } => &["RES", "DIO", "XTAL"],
        _ => &[""],
    };
    let prefixes = (family.prefixes().iter()).flat_map(|end| heads.iter().map(move |h| (h, end)));
    let named = prefixes.filter_map(|(head, end)| {
        let mut value = json!(family);
        value["prefix"] = json!(format!("{head}{end}"));
        serde_json::from_value(value).ok()
    });
    std::iter::once(family.clone()).chain(named).collect()
}

/// The families as `anyOf`, each with the prefixes of its kinds, and the rows that it reads with any
/// prefix and count.
fn families() -> Value {
    let custom = Family::Custom {
        prefix: String::new(),
    };
    // One to four contacts a side, as the count changes the rows too. Those of one a side are last.
    let counts = [4, 3, 2, 1].map(|n| Positions {
        left: n,
        ..Positions::default()
    });
    let made: Vec<(Value, Family)> = (counts.iter())
        .flat_map(|at| all().iter().map(|k| k.family(*at)))
        .chain([custom])
        .map(|family| (json!(family)["type"].clone(), family))
        .collect();
    let one = |&(name, needed, optional): &(&str, &[&str], &[&str])| {
        let of_type = || made.iter().filter(|(t, _)| t == name).map(|(_, f)| f);
        let prefixes: BTreeSet<&str> = of_type().filter_map(Family::prefix).collect();
        let mut rows: Vec<&str> = Vec::new();
        let all = of_type().flat_map(with_each_prefix).collect::<Vec<_>>();
        let of_families = all.iter().flat_map(Family::rows);
        let of_forms = all.iter().flat_map(Form::of).flat_map(|f| f.rows());
        for row in of_families.chain(of_forms) {
            if !rows.contains(&row.symbol) {
                rows.push(row.symbol);
            }
        }
        let mut props = Map::from_iter([("type".to_owned(), json!({ "const": name }))]);
        for &field in needed.iter().chain(optional) {
            let of = match field {
                "prefix" if name == "custom" => said(text(), "Prefix of the IPC name."),
                "prefix" => {
                    let known: Vec<&str> = prefixes.iter().copied().collect();
                    let known = known.join(", ");
                    said(text(), &format!("Prefix of the IPC name, such as {known}."))
                }
                "pins" | "pins_x" | "pins_y" | "rows" | "cols" => {
                    json!({ "type": "integer", "minimum": 1 })
                }
                _ => yes(),
            };
            props.insert(field.to_owned(), of);
        }
        let required: Vec<&str> = ["type"].into_iter().chain(needed.iter().copied()).collect();
        let reads = format!("Rows of dims: {}.", rows.join(" "));
        said(object(&Value::Object(props), &required), &reads)
    };
    json!({ "anyOf": FAMILIES.iter().map(one).collect::<Vec<_>>() })
}

fn pins() -> Value {
    let merge = object(
        &json!({
            "pins": list(&text()),
            "number": said(text(), "Number of the joined pad; the first of them when left out."),
            "pad": said(one_of(&["bbox", "separate"]), "One pad around them, or their own with one number."),
            "leads": one_of(&["separate", "fused"])
        }),
        &["pins"],
    );
    let change = object(
        &json!({
            "size": several(&size(), 2),
            "offset": point(),
            "shape": land_shape(),
            "land_width": size(),
            "lead_width": said(size(), "Width of a lead unlike the others."),
            "lead_offset": said(number(), "Shift of the lead and its land along the row.")
        }),
        &[],
    );
    let terminal = object(
        &json!({
            "edge": one_of(&["left", "bottom", "right", "top"]),
            "at": said(number(), "Center along the edge, from the middle of the body."),
            "width": dim(),
            "length": said(dim(), "From the edge to the inner end."),
            "setback": said(size(), "From the edge to the outer end. Default 0."),
            "radius": said(size(), "Of the corners of the inner end.")
        }),
        &["edge", "at", "width", "length"],
    );
    let boxes = list(&several(&number(), 4));
    let extra = object(
        &json!({
            "number": text(),
            "at": said(point(), "Center."),
            "size": said(several(&size(), 2), "Width and height before rotation."),
            "rotation": said(number(), "Degrees counter-clockwise."),
            "shape": land_shape(),
            "boxes": said(boxes.clone(), "The pad as boxes [x0, y0, x1, y1] joined into one, instead of at, size and shape."),
            "radius": said(size(), "Corner radius."),
            "corner_radii": said(list(&several(&number(), 3)), "Corners of boxes with another radius: [x, y, radius]."),
            "mask_defined": said(size(), "How far the copper reaches under the solder mask, all around."),
            "metal": said(boxes, "The copper as boxes, where the pad as given is the opening in the solder mask."),
            "terminals": said(list(&terminal), "Terminals of the 3D model over this pad."),
            "drill": said(size(), "Hole diameter; the width of a slot."),
            "slot_length": said(size(), "Length of a slot from end to end, more than drill."),
            "slot_rotation": said(number(), "Direction of a slot, degrees counter-clockwise from the x axis of the pad."),
            "no_paste": yes(),
            "lead_height": said(size(), "Height of a box over the pad in the 3D model.")
        }),
        &["number"],
    );
    let vias = object(
        &json!({
            "drill": size(),
            "diameter": size(),
            "pitch": said(size(), "Of a grid of vias."),
            "positions": said(list(&point()), "Centers from the middle of the pad, instead of a grid.")
        }),
        &["drill", "diameter"],
    );
    let exposed = object(
        &json!({
            "number": said(text(), "One past the last pin when left out."),
            "omit": said(yes(), "Leaves the pad out although dims has D2 and E2."),
            "size": several(&size(), 2),
            "at": said(point(), "Center. Default the middle of the package."),
            "radius": size(),
            "paste_grid": said(several(&json!({ "type": "integer", "minimum": 1 }), 2), "Columns and rows of paste windows."),
            "paste_size": said(several(&size(), 2), "Size of each paste window."),
            "paste_pitch": several(&size(), 2),
            "paste_coverage": { "type": "number", "exclusiveMinimum": 0, "maximum": 1, "description": "Share of the pad under paste. Default 0.5 with windows." },
            "vias": said(vias, "Thermal vias."),
            "chamfer": said(size(), "Cut corner at pin 1.")
        }),
        &[],
    );
    object(
        &json!({
            "numbers": said(list(&text()), "A number for every position in order; an empty text leaves the position without a pin."),
            "missing": said(list(&text()), "Positions without a pin; a range such as C3:F6 on a grid."),
            "no_lead": said(list(&text()), "Positions with a pad but no lead."),
            "merge": said(list(&merge), "Pins joined into one pad."),
            "rename": said(by_name(&text()), "New number or name by position."),
            "overrides": said(by_name(&change), "Changes to one pad, by position."),
            "extra": said(list(&extra), "More pads."),
            "exposed": said(exposed, "The exposed pad, of the size D2 and E2 in dims.")
        }),
        &[],
    )
}

fn body() -> Value {
    object(
        &json!({
            "at": said(point(), "Middle of the body from the origin, for the family custom only."),
            "color": color(),
            "form": { "type": "string", "enum": Form::ALL },
            "finish": said(one_of(&["clear", "diffused", "opaque"]), "Of the lens of a lamp."),
            "bands": { "type": "array", "items": color(), "maxItems": 6, "description": "Color bands of a resistor instead of those of its resistance." },
            "lead_color": color(),
            "marking_color": color(),
            "marking_direction": one_of(&["along", "across"]),
            "draft": said(size(), "How much the top and bottom are smaller than the middle, on each side."),
            "pin1_chamfer": said(size(), "Cut corner of the body at pin 1."),
            "cut_corner": { "type": "integer", "minimum": 1, "maximum": 4, "description": "Which corner of an LED housing is cut." },
            "parting": said(size(), "Height at which the leads leave the body."),
            "lead_exit": { "type": "number", "minimum": 0, "maximum": 1, "description": "The same as a share of the height of the body." },
            "spacers": { "type": "integer", "minimum": 0, "description": "Spacers under the housing of a pin header." },
            "feet": said(yes(), "Whether a film capacitor stands on feet.")
        }),
        &[],
    )
}

fn footprint() -> Value {
    let ipc = object(
        &json!({
            "density": said(one_of(&["A", "B", "C"]), "A has the largest pads, C the smallest."),
            "heels": one_of(&["goals", "equation"]),
            "toe": number(),
            "heel": number(),
            "side": number(),
            "courtyard": size(),
            "fabrication": said(size(), "Tolerance of the board."),
            "placement": said(size(), "Accuracy of the placement."),
            "round_off": size(),
            "non_collapsible_balls": yes(),
            "ball_land_ratio": size()
        }),
        &[],
    );
    let drawn = object(
        &json!({
            "outer": said(size(), "Outer edge to outer edge of opposite pads."),
            "inner": said(size(), "Inner edge to inner edge."),
            "width": said(size(), "Width of a pad along the row."),
            "outer_y": size(),
            "inner_y": size()
        }),
        &["outer", "inner", "width"],
    );
    let hole = object(
        &json!({
            "at": said(point(), "Center."),
            "diameter": { "type": "number", "exclusiveMinimum": 0, "maximum": MAX_VALUE, "description": "Diameter; the width of a slot." },
            "slot_length": said(size(), "Length of a slot from end to end, more than its width."),
            "slot_rotation": said(number(), "Direction of a slot, degrees counter-clockwise from the x axis.")
        }),
        &["at", "diameter"],
    );
    let through = object(
        &json!({
            "hole": said(size(), "Finished hole diameter."),
            "slots": said(yes(), "Slots for flat leads."),
            "slot_length": size(),
            "pad": said(size(), "Pad diameter."),
            "solder": one_of(&["flow", "paste"]),
            "board": said(size(), "Thickness of the board.")
        }),
        &[],
    );
    object(
        &json!({
            "ipc": said(ipc, "How the pads are calculated."),
            "drawn": said(drawn, "The pads as the datasheet draws them, instead of calculated ones."),
            "shape": land_shape(),
            "silk_width": size(),
            "silk_clearance": size(),
            "tags": said(list(&text()), "Keywords for a library."),
            "paste_margin": said(number(), "How much larger the paste is than a pad, on each side."),
            "holes": said(list(&hole), "Unplated holes."),
            "through": said(through, "Holes and pads of a through-hole part."),
            "drawings": drawings_schema(),
            "omit_drawings": said(
                list(&one_of(&["silkscreen", "fabrication", "courtyard"])),
                "Automatic drawings to leave out."
            )
        }),
        &[],
    )
}

fn marking() -> Value {
    object(
        &json!({
            "name": said(text(), "Name of the line, such as part or date_code."),
            "text": said(text(), "The text, with fields such as {part} that values fills in."),
            "at": said(point(), "Center on the body."),
            "height": said(size(), "Height of a capital."),
            "rotation": said(number(), "Degrees counter-clockwise."),
            "bold": yes(),
            "color": color(),
            "face": one_of(&["top", "front", "back", "left", "right"])
        }),
        &["text"],
    )
}

fn model(what: &str) -> Value {
    let of = object(
        &json!({
            "file": said(text(), "Path from the spec. The generated model when left out."),
            "rotation": said(several(&number(), 3), "Degrees about X, then Y, then Z. Found from the pads when left out."),
            "offset": said(several(&number(), 3), "Offset after the turn."),
            "colors": said(by_name(&color()), "Colors by part id; an id ending in * is for every part that starts so."),
            "finishes": said(by_name(&text()), "The metal or plastic that each color of a file becomes, by the color as #rrggbb."),
            "remove_marks": said(list(&text()), "Ids of writing and signs to take off."),
            "areas": said(list(&area()), "Metals and plastics for bodies, volumes and faces.")
        }),
        &[],
    );
    said(of, what)
}

/// JSON Schema of a [`Spec`](super::Spec). What the fields mean together is in
/// [`GUIDE`](super::GUIDE).
///
/// ```
/// let schema = footprint_tools::spec::schema();
/// assert_eq!(schema["properties"]["units"]["enum"][0], "mm");
/// ```
pub fn schema() -> Value {
    let inside = object(
        &json!({
            "leadframe": yes(),
            "die": said(several(&size(), 2), "Size of the die."),
            "die_at": said(point(), "Middle of the die."),
            "die_thickness": size(),
            "contact": said(one_of(&["fork", "simplified"]), "Contacts of a socket for a pin header.")
        }),
        &[],
    );
    let source = object(
        &json!({
            "document": said(text(), "Title, file name or address of the datasheet."),
            "page": { "type": "integer", "minimum": 0 },
            "revision": text(),
            "outline": said(text(), "The maker's code of the package.")
        }),
        &[],
    );
    let dot = json!({ "kind": { "const": "dot" }, "diameter": size(), "at": point() });
    let pin1 = json!({ "anyOf": [
        object(&dot, &["kind"]),
        object(&json!({ "kind": { "const": "none" } }), &["kind"])
    ] });
    let spec = object(
        &json!({
            "name": said(text(), "Name in a library. The IPC name when left out."),
            "description": text(),
            "source": source,
            "jedec": said(text(), "Id of a built-in outline, which gives the family and the dimensions that dims leaves out."),
            "units": said(one_of(&["mm", "in", "inch", "mil"]), "Unit of dims. Every other length is in mm."),
            "family": said(families(), "Needed without jedec."),
            "dims": said(by_name(&dim()), "Dimensions by their symbol, as the family reads them."),
            "aliases": said(by_name(&text()), "The datasheet's symbol for one that the family reads."),
            "pins": pins(),
            "body": body(),
            "inside": said(inside, "Draws the lead frame and the die inside."),
            "pin1": said(pin1, "Mark of pin 1 on the body."),
            "polarized": said(yes(), "Whether the part has a polarity or a pin 1 to mark."),
            "markings": said(list(&marking()), "Lines of text on the body."),
            "values": said(by_name(&text()), "What the fields of markings stand for, and resistance and tolerance of a resistor."),
            "footprint": footprint(),
            "model": model("A 3D model file instead of the generated one, and colors."),
            "analysis": model("A detailed 3D model for analysis, beside the one that shows the part.")
        }),
        &[],
    );
    said(
        spec,
        "A package from its datasheet. Lengths in mm, seen from above, x to the right, y up, pin 1 at the top left.",
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{FAMILIES, schema};
    use crate::Spec;
    use crate::spec::{Family, Form, GUIDE};

    /// Whether a value fits a schema of the few forms that are used here.
    fn fits(value: &Value, schema: &Value, at: &str) -> Result<(), String> {
        if let Some(any) = schema["anyOf"].as_array().or(schema["oneOf"].as_array()) {
            let tried: Vec<_> = any.iter().map(|s| fits(value, s, at)).collect();
            return if tried.iter().any(Result::is_ok) {
                Ok(())
            } else {
                Err(format!("{at}: {tried:?}"))
            };
        }
        if let Some(only) = schema.get("const") {
            return (only == value)
                .then_some(())
                .ok_or(format!("{at}: {value}"));
        }
        if let Some(known) = schema["enum"].as_array()
            && !known.contains(value)
        {
            return Err(format!("{at}: {value} is not one of {known:?}"));
        }
        let kind = match value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        };
        let whole = value.as_u64().is_some() && schema["type"] == "integer";
        let listed = (schema["type"].as_array()).is_some_and(|t| t.contains(&json!(kind)));
        if !(whole || listed || schema["type"] == kind) {
            return Err(format!("{at}: {kind} for {}", schema["type"]));
        }
        if let Value::Array(items) = value {
            for (i, v) in items.iter().enumerate() {
                fits(v, &schema["items"], &format!("{at}[{i}]"))?;
            }
        }
        let Value::Object(map) = value else {
            return Ok(());
        };
        for key in schema["required"].as_array().into_iter().flatten() {
            if !map.contains_key(key.as_str().ok_or("a key")?) {
                return Err(format!("{at}: no {key}"));
            }
        }
        for (key, v) in map {
            let at = format!("{at}.{key}");
            match schema["properties"].get(key) {
                Some(s) => fits(v, s, &at)?,
                None if schema["additionalProperties"].is_object() => {
                    fits(v, &schema["additionalProperties"], &at)?;
                }
                None => return Err(format!("{at} is not known")),
            }
        }
        Ok(())
    }

    /// Every key of `schema` is in the value, so that the value tests all of it.
    fn fills(value: &Value, schema: &Value, at: &str) {
        for (key, s) in schema["properties"].as_object().into_iter().flatten() {
            assert!(value.get(key).is_some(), "{at}.{key} is not in the value");
            fills(&value[key], s, &format!("{at}.{key}"));
        }
        if schema["items"].is_object() {
            fills(&value[0], &schema["items"], &format!("{at}[]"));
        }
        if schema["additionalProperties"].is_object() {
            let first = value.as_object().and_then(|m| m.values().next());
            let first = first.unwrap_or_else(|| panic!("{at} is empty"));
            fills(first, &schema["additionalProperties"], &format!("{at}.*"));
        }
    }

    /// FP-SPEC-1.6
    #[test]
    fn the_schema_has_every_key_of_a_spec() {
        let model = json!({
            "file": "a.step", "rotation": [0, 0, 90], "offset": [0, 0, 1],
            "colors": { "body": "#112233" }, "finishes": { "#112233": "gold" },
            "remove_marks": ["m1"],
            "areas": [{ "name": "Contacts", "pieces": ["1"], "finish": "gold" }]
        });
        let full = json!({
            "name": "n", "description": "d",
            "source": { "document": "d", "page": 3, "revision": "B", "outline": "DGK" },
            "jedec": "MS-012-AA", "units": "in",
            "family": { "type": "gull_wing_dual", "pins": 8 },
            "dims": { "A": 1.75, "b": "0.41 BSC", "c": [0.1, null, 0.2], "e": { "min": 1, "nom": 1.27, "max": 2, "qualifier": "basic" } },
            "aliases": { "L": "Lp" },
            "pins": {
                "numbers": ["1"], "missing": ["2"], "no_lead": ["3"],
                "merge": [{ "pins": ["5", "6"], "number": "5", "pad": "separate", "leads": "fused" }],
                "rename": { "1": "A" },
                "overrides": { "1": { "size": [1, 1], "offset": [0, 0], "shape": "rect", "land_width": 1, "lead_width": 1, "lead_offset": 0 } },
                "extra": [{
                    "number": "9", "at": [0, 0], "size": [1, 1], "rotation": 0, "shape": "oval",
                    "boxes": [[0, 0, 1, 1]], "radius": 0.1, "corner_radii": [[0, 0, 0.1]],
                    "mask_defined": 0.05, "metal": [[0, 0, 1, 1]],
                    "terminals": [{ "edge": "left", "at": 0, "width": 1, "length": [1, 2], "setback": 0, "radius": 0 }],
                    "drill": 0.5, "slot_length": 1, "slot_rotation": 0, "no_paste": true, "lead_height": 1
                }],
                "exposed": {
                    "number": "9", "omit": false, "size": [1, 1], "at": [0, 0], "radius": 0.1,
                    "paste_grid": [2, 2], "paste_size": [0.4, 0.4], "paste_pitch": [0.5, 0.5],
                    "paste_coverage": 0.5, "chamfer": 0.3,
                    "vias": { "drill": 0.2, "diameter": 0.4, "pitch": 1, "positions": [[0, 0]] }
                }
            },
            "body": {
                "at": [0, 0], "color": [0, 0, 0, 1], "form": "glass", "finish": "clear",
                "bands": ["red"], "lead_color": "#aabbcc", "marking_color": "white",
                "marking_direction": "across", "draft": 0.1, "pin1_chamfer": 0.3, "cut_corner": 2,
                "parting": 0.5, "lead_exit": 0.4, "spacers": 1, "feet": false
            },
            "inside": { "leadframe": true, "die": [1, 1], "die_at": [0, 0], "die_thickness": 0.2, "contact": "simplified" },
            "pin1": { "kind": "dot", "diameter": 0.4, "at": [0, 0] },
            "polarized": true,
            "markings": [{ "name": "part", "text": "{part}", "at": [0, 0], "height": 1, "rotation": 0, "bold": true, "color": "white", "face": "front" }],
            "values": { "part": "X1" },
            "footprint": {
                "ipc": {
                    "density": "C", "heels": "equation", "toe": 0.3, "heel": 0.3, "side": 0.05,
                    "courtyard": 0.25, "fabrication": 0.05, "placement": 0.05, "round_off": 0.01,
                    "non_collapsible_balls": true, "ball_land_ratio": 0.8
                },
                "drawn": { "outer": 6, "inner": 3, "width": 0.6, "outer_y": 6, "inner_y": 3 },
                "shape": "roundrect", "silk_width": 0.12, "silk_clearance": 0.2, "tags": ["t"],
                "paste_margin": -0.05,
                "holes": [{ "at": [0, 0], "diameter": 1, "slot_length": 2, "slot_rotation": 0 }],
                "through": { "hole": 1, "slots": true, "slot_length": 2, "pad": 2, "solder": "paste", "board": 1.6 },
                "drawings": [{ "layer": "top_silkscreen", "kind": "circle", "center": [0, 0], "radius": 1 }],
                "omit_drawings": ["silkscreen"]
            },
            "model": model, "analysis": model
        });
        let schema = schema();
        fills(&full, &schema, "spec");
        fits(&full, &schema, "spec").unwrap();
        // The type reads all of it, and writes no key that the schema has not.
        let spec: Spec = serde_json::from_value(full).unwrap();
        let written = serde_json::to_value(&spec).unwrap();
        for (key, v) in written.as_object().unwrap() {
            assert!(!v.is_null(), "{key}");
            assert!(schema["properties"].get(key).is_some(), "{key}");
        }
        for typo in [json!({ "dim": {} }), json!({ "units": "cm" })] {
            assert!(fits(&typo, &schema, "spec").is_err(), "{typo}");
        }
    }

    /// FP-SPEC-1.6: `serde` names every form of the enum when it does not know one.
    #[test]
    fn the_schema_has_every_form_of_a_body() {
        let error = serde_json::from_value::<Form>(json!("none")).unwrap_err();
        let error = error.to_string();
        let known: Vec<&str> = error.split('`').skip(3).step_by(2).collect();
        assert!(known.contains(&"ceramic_lid"), "{error}");
        let schema = schema();
        assert_eq!(
            schema["properties"]["body"]["properties"]["form"]["enum"],
            json!(known)
        );
    }

    /// FP-SPEC-1.6, FP-EDIT-1.4: a spec and an edit take the same colors, and no hole without a size.
    #[test]
    fn the_schemas_of_a_spec_and_of_an_edit_say_the_same_of_colors_and_holes() {
        let (spec, edit) = (schema(), crate::edit::schema());
        let of_spec = &spec["properties"]["body"]["properties"]["color"];
        let model = &edit["properties"]["model"]["properties"];
        assert_eq!(of_spec, &model["colors"]["additionalProperties"]);
        let said = of_spec["anyOf"][0]["description"].as_str().unwrap();
        assert!(
            said.contains("#rrggbb") && said.contains("name such as black"),
            "{said}"
        );

        let holes = &spec["properties"]["footprint"]["properties"]["holes"];
        let diameter = &holes["items"]["properties"]["diameter"];
        assert_eq!(
            (&diameter["exclusiveMinimum"], diameter.get("minimum")),
            (&json!(0), None)
        );
        let holes = &edit["properties"]["add_holes"]["items"]["properties"];
        assert_eq!(
            holes["diameter"]["minimum"],
            json!(crate::validate::MIN_LENGTH)
        );
    }

    /// FP-SPEC-1.6
    #[test]
    fn the_schema_takes_the_examples_of_the_guide() {
        let schema = schema();
        for line in GUIDE.lines().filter(|l| l.starts_with("{\"")) {
            let example: Value = serde_json::from_str(line).unwrap();
            fits(&example, &schema, "spec").unwrap();
        }
        // The families in the text, `{"type":"chip","prefix":"RESC"}`.
        let families = &schema["properties"]["family"];
        let written = GUIDE.split("{\"type\":").skip(1).map(|rest| {
            let end = rest.find('}').unwrap();
            format!("{{\"type\":{}}}", &rest[..end])
        });
        let read: Vec<Value> = written.map(|t| serde_json::from_str(&t).unwrap()).collect();
        assert!(read.len() >= FAMILIES.len(), "{}", read.len());
        for family in &read {
            fits(family, families, "family").unwrap();
        }
    }

    /// FP-SPEC-1.6
    #[test]
    fn a_family_names_every_row_that_it_reads() {
        let schema = schema();
        let families = &schema["properties"]["family"]["anyOf"];
        let rows = |family: &Family| {
            let name = &json!(family)["type"];
            let found = families.as_array().unwrap().iter();
            let mut found = found.filter(|f| &f["properties"]["type"]["const"] == name);
            let said = found.next().unwrap()["description"].as_str().unwrap();
            said.trim_end_matches('.')
                .split(' ')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        for outline in crate::jedec::outlines() {
            let family = outline.family();
            let said = rows(&family);
            for row in family.reads(outline.form) {
                assert!(
                    said.iter().any(|s| s == row.symbol),
                    "{}: {}",
                    outline.id,
                    row.symbol
                );
            }
        }
        let lamp = Family::MoldedFlat {
            prefix: "LEDM".into(),
        };
        assert!(rows(&lamp).contains(&"D1".to_owned()));
    }

    /// FP-SPEC-1.6, FP-DIM-3.2: the limit of 1000 is one of millimetres, and the table can be in mil.
    #[test]
    fn a_dimension_in_mil_is_over_no_limit() {
        let of = &schema()["properties"]["dims"]["additionalProperties"]["anyOf"];
        let named = of
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["type"] == "object");
        for (key, schema) in named.unwrap()["properties"].as_object().unwrap() {
            assert!(schema.get("maximum").is_none(), "{key}");
        }
        let text =
            r#"{"jedec": "MS-018-AF", "units": "mil", "dims": {"E": {"min": 1185, "max": 1195}}}"#;
        let spec = Spec::from_json(text).unwrap();
        crate::generate(&spec, crate::Pick::Nom, &std::collections::BTreeMap::new()).unwrap();
    }

    /// FP-SPEC-1.6: the reference has every key.
    #[test]
    fn the_reference_has_every_key_of_the_schema() {
        fn keys(schema: &Value, out: &mut Vec<String>) {
            for (key, of) in schema["properties"].as_object().into_iter().flatten() {
                out.push(key.clone());
                keys(of, out);
            }
            for inner in ["items", "additionalProperties"] {
                if schema[inner].is_object() {
                    keys(&schema[inner], out);
                }
            }
            for of in schema["anyOf"].as_array().into_iter().flatten() {
                keys(of, out);
            }
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../specs/SPEC-FORMAT.md");
        let reference = std::fs::read_to_string(path).unwrap();
        let mut all = Vec::new();
        keys(&schema(), &mut all);
        all.sort();
        all.dedup();
        let missing: Vec<&String> = (all.iter())
            .filter(|key| {
                let whole = [format!("`{key}`"), format!(".{key}`")];
                !whole.iter().any(|k| reference.contains(k))
            })
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// FP-SPEC-1.6
    #[test]
    fn a_family_has_the_fields_of_its_type() {
        for (name, needed, optional) in FAMILIES {
            let mut family = serde_json::Map::from_iter([("type".to_owned(), json!(name))]);
            for &field in needed {
                let value = if field == "prefix" {
                    json!("RESCAV")
                } else {
                    json!(4)
                };
                family.insert(field.to_owned(), value);
            }
            let read: Family = serde_json::from_value(family.clone().into()).unwrap();
            // Written with its defaults, it has every field.
            let written = serde_json::to_value(&read).unwrap();
            let fields = 1 + needed.len() + optional.len();
            assert_eq!(written.as_object().unwrap().len(), fields, "{name}");
            for &field in optional {
                assert!(written.get(field).is_some(), "{name}.{field}");
            }
            for &field in needed {
                let mut without = family.clone();
                without.remove(field);
                let read = serde_json::from_value::<Family>(without.into());
                assert!(read.is_err(), "{name} without {field}");
            }
        }
    }
}
