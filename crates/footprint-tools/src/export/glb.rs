//! Binary glTF 2.0 export: one node and mesh per solid, a PBR material per colour. glTF is Y
//! up, so the model is turned from the board's Z up by the root node.

use std::borrow::Cow;
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::model::Model;
use crate::solid::{Material, Mesh, Plating, Rgba};
use crate::visible::visible;

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// One mesh to write.
pub(crate) struct Part<'a> {
    pub(crate) name: &'a str,
    pub(crate) mesh: Cow<'a, Mesh>,
    pub(crate) color: Rgba,
    pub(crate) metal: bool,
    pub(crate) plating: Option<Plating>,
    /// The caller's number for the material; one material per slot, or per colour without any.
    pub(crate) slot: Option<usize>,
}

/// What a material is told apart by: its colour, whether it is metal, its plating and its slot.
type Look<'a> = ([u32; 4], bool, Option<&'a str>, Option<usize>);

/// Writes the model as GLB, in metres as glTF asks, without the faces that nothing outside can
/// see.
pub fn write(model: &Model, name: &str) -> Vec<u8> {
    let solids = visible(model);
    let parts = solids.iter().map(|s| Part {
        name: &s.name,
        mesh: Cow::Owned(s.mesh()),
        color: s.color,
        metal: s.material == Material::Metal,
        plating: s.plating,
        slot: None,
    });
    encode(parts, name, false)
}

/// Writes meshes in millimetres as GLB. The vertices are in metres, or stay in millimetres under
/// a root node that scales them.
pub(crate) fn encode<'a>(
    parts: impl Iterator<Item = Part<'a>>,
    name: &str,
    millimetres: bool,
) -> Vec<u8> {
    let unit = if millimetres { 1.0 } else { 1000.0 };
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut by_look: HashMap<Look<'a>, usize> = HashMap::new();
    let mut push_view = |bin: &mut Vec<u8>, bytes: &[u8], target: u32| {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let off = bin.len();
        bin.extend_from_slice(bytes);
        views.push(
            json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len(), "target": target}),
        );
        views.len() - 1
    };
    for s in parts {
        let m = &s.mesh;
        if m.indices.is_empty() {
            continue;
        }
        let metal = s.metal;
        let key = (
            s.color.map(f32::to_bits),
            metal,
            s.plating.map(|p| p.id),
            s.slot,
        );
        let mat = *by_look.entry(key).or_insert_with(|| {
            let [r, g, b, a] = s.color;
            let (metallic, roughness) = match s.plating {
                Some(p) => (p.metallic, p.roughness),
                None if metal => (0.9, 0.35),
                None => (0.0, 0.6),
            };
            materials.push(json!({
                "name": match s.slot {
                    Some(slot) => format!("slot_{slot}"),
                    None => format!("{}{}", if metal { "metal_" } else { "" }, materials.len()),
                },
                "pbrMetallicRoughness": {
                    "baseColorFactor": [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), a],
                    "metallicFactor": metallic,
                    "roughnessFactor": roughness,
                },
                "alphaMode": if a < 1.0 { "BLEND" } else { "OPAQUE" },
            }));
            materials.len() - 1
        });
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let mut pos = Vec::with_capacity(m.positions.len() * 12);
        for p in &m.positions {
            let q = p.map(|v| v / unit);
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
                pos.extend_from_slice(&q[k].to_le_bytes());
            }
        }
        let nrm: Vec<u8> = m
            .normals
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let idx: Vec<u8> = m.indices.iter().flat_map(|v| v.to_le_bytes()).collect();
        let pv = push_view(&mut bin, &pos, 34962);
        let nv = push_view(&mut bin, &nrm, 34962);
        let iv = push_view(&mut bin, &idx, 34963);
        let base = accessors.len();
        accessors.push(json!({"bufferView": pv, "componentType": 5126, "count": m.positions.len(), "type": "VEC3", "min": lo, "max": hi}));
        accessors.push(json!({"bufferView": nv, "componentType": 5126, "count": m.normals.len(), "type": "VEC3"}));
        accessors.push(json!({"bufferView": iv, "componentType": 5125, "count": m.indices.len(), "type": "SCALAR"}));
        meshes.push(json!({"name": s.name, "primitives": [{"attributes": {"POSITION": base, "NORMAL": base + 1}, "indices": base + 2, "material": mat}]}));
        nodes.push(json!({"name": s.name, "mesh": meshes.len() - 1}));
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let mut root = json!({
        "name": name,
        // Z up (board) to Y up (glTF): a quarter turn about X.
        "rotation": [-std::f64::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2],
    });
    if millimetres {
        root["scale"] = json!([0.001, 0.001, 0.001]);
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "footprint-tools"},
        "scene": 0,
        "scenes": [{"name": name, "nodes": [0]}],
    });
    // glTF allows no empty array and no empty buffer: a model without solids has none of them.
    if !nodes.is_empty() {
        root["children"] = (1..=nodes.len()).collect();
        doc["meshes"] = meshes.into();
        doc["materials"] = materials.into();
        doc["accessors"] = accessors.into();
        doc["bufferViews"] = views.into();
        doc["buffers"] = json!([{"byteLength": bin.len()}]);
    }
    nodes.insert(0, root);
    doc["nodes"] = nodes.into();
    let mut js = serde_json::to_vec(&doc).unwrap_or_default();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    let chunk = if bin.is_empty() { 0 } else { 8 + bin.len() };
    let total = 12 + 8 + js.len() + chunk;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    out
}
