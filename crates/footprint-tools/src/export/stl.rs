//! Binary STL export (geometry only, millimetres).

use crate::model::Model;
use crate::solid::{cross, normalize, sub};

/// Writes every solid as one binary STL.
pub fn write(model: &Model, name: &str) -> Vec<u8> {
    // The triangle count precedes the geometry. Fill it in last to avoid retaining all
    // meshes and computing per-vertex shading that STL cannot represent.
    let mut out = vec![0; 84];
    let tag = format!("footprint-tools {name}");
    let n = tag.len().min(80);
    out[..n].copy_from_slice(&tag.as_bytes()[..n]);
    let mut earcut = earcut::Earcut::new();
    for solid in &model.solids {
        for face in 0..solid.faces.len() {
            for t in solid.triangulate(face, &mut earcut) {
                let corners = t.map(|i| solid.vertices[i as usize].map(|v| v as f32));
                let [a, b, c] = corners.map(|p| p.map(f64::from));
                let normal = normalize(cross(sub(b, a), sub(c, a))).map(|v| v as f32);
                for value in normal.into_iter().chain(corners.into_iter().flatten()) {
                    out.extend_from_slice(&value.to_le_bytes());
                }
                out.extend_from_slice(&[0, 0]);
            }
        }
    }
    let count = (out.len() - 84) / 50;
    out[80..84].copy_from_slice(&(count as u32).to_le_bytes());
    out
}
