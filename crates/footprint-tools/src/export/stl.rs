//! Binary STL export (geometry only, millimetres).

use crate::model::Model;
use crate::solid::{cross, normalize, sub};

/// Writes every solid as one binary STL.
pub fn write(model: &Model, name: &str) -> Vec<u8> {
    let meshes: Vec<_> = model.solids.iter().map(crate::solid::Solid::mesh).collect();
    let count: usize = meshes.iter().map(|m| m.indices.len() / 3).sum();
    let mut out = Vec::with_capacity(84 + count * 50);
    let mut header = [0u8; 80];
    let tag = format!("footprint-tools {name}");
    let n = tag.len().min(80);
    header[..n].copy_from_slice(&tag.as_bytes()[..n]);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for m in &meshes {
        for t in m.indices.as_chunks::<3>().0 {
            // STL has one normal per triangle; the mesh's follow the curves.
            let [a, b, c] = t.map(|i| m.positions[i as usize].map(f64::from));
            for c in normalize(cross(sub(b, a), sub(c, a))) {
                out.extend_from_slice(&(c as f32).to_le_bytes());
            }
            for &i in t {
                for c in m.positions[i as usize] {
                    out.extend_from_slice(&c.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
    }
    out
}
