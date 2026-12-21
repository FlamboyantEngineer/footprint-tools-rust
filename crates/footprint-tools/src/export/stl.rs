//! Binary STL export (geometry only, millimetres).

use crate::model::Model;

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
            let nrm = m.normals[t[0] as usize];
            for c in nrm {
                out.extend_from_slice(&c.to_le_bytes());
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
