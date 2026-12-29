//! What is drawn, as a model of the 3D scene of the viewers, and such a model as something to draw.

use std::collections::HashMap;

use ecad_model::board::{Board, Model3d, ModelSource};
use pcb_scene3d::loaders::LoadedModel;
use pcb_scene3d::mesh::Mesh;

use super::{NamedMesh, View};
use crate::solid::Material;
use crate::supplied::{ModelError, ModelFile};

/// How the surface of a mesh takes the light, both from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// How much it is a metal.
    pub metallic: f32,
    /// How matt it is.
    pub roughness: f32,
}

impl Look {
    /// The usual look: metal shines unless its plating is matt, and all else is as matt as in an exported VRML file.
    pub fn of(mesh: &NamedMesh) -> Self {
        if let Some(plating) = mesh.plating {
            Self {
                metallic: plating.metallic,
                roughness: plating.roughness,
            }
        } else if mesh.material == Some(Material::Metal) {
            Self {
                metallic: 0.9,
                roughness: 0.4,
            }
        } else {
            Self {
                metallic: 0.0,
                roughness: 0.9,
            }
        }
    }
}

impl View {
    /// The view as a model that a `ModelLoader` of the 3D viewers can give: a mesh for each mesh of
    /// it that has triangles, in the same order, with its contact as
    /// [`Mesh::pin`](pcb_scene3d::mesh::Mesh::pin). Meshes that look the same share a material. A
    /// host finds the pin that was clicked in the mesh, and restyles the meshes by their colour alone
    /// ([`View::restyled`]).
    ///
    /// `look` is [`Look::of`], or the host's own.
    pub fn scene_model(&self, look: impl Fn(&NamedMesh) -> Look) -> LoadedModel {
        let mut out = LoadedModel::default();
        let mut materials: HashMap<[u32; 6], usize> = HashMap::new();
        for m in self.meshes.iter().filter(|m| m.is_drawn()) {
            let [r, g, b, a] = m.finish.color;
            let Look {
                metallic,
                roughness,
            } = look(m);
            let key = [r, g, b, a, metallic, roughness].map(f32::to_bits);
            let material = *materials.entry(key).or_insert_with(|| {
                (out.materials).push(pcb_scene3d::Material::from_srgb_f32(
                    &m.name,
                    m.finish.color,
                    metallic,
                    roughness,
                ));
                out.materials.len() - 1
            });
            let mut mesh = Mesh::new(m.name.clone(), material);
            mesh.pin.clone_from(&m.contact);
            mesh.positions.clone_from(&m.mesh.positions);
            mesh.normals.clone_from(&m.mesh.normals);
            mesh.indices.clone_from(&m.mesh.indices);
            out.meshes.push(mesh);
        }
        out
    }
}

/// The parts of a 3D model that a library gives with a footprint, ready to draw with
/// [`super::PinStyles`]: a mesh for each part of a STEP file, or for each look of a VRML file, whose
/// leads then belong to several pads and have no contact.
///
/// They stay in the frame of the file, where the entry's own scale, turn and offset apply to
/// [`View::scene_model`]. A part has a contact when it belongs to one pad and no other
/// ([`crate::parts`]), and no role. The slot of its finish is 1 with a contact and 0 without.
///
/// A host that placed the file itself has [`ModelFile::view`], which reads it no second time.
///
/// # Errors
/// When the model is not embedded, or does not read.
pub fn of_model(model: &Model3d, board: &Board) -> Result<View, ModelError> {
    let ModelSource::Embedded { name, data } = &model.source else {
        return Err(ModelError::not_embedded());
    };
    ModelFile::new(name, data).view_on_board(model, board)
}
