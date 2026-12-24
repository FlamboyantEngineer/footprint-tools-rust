//! What is drawn, as a model of the 3D scene of the viewers.

use pcb_scene3d::Material;
use pcb_scene3d::loaders::LoadedModel;
use pcb_scene3d::mesh::Mesh;

use super::{NamedMesh, View};

impl View {
    /// The view as a model that a `ModelLoader` of the 3D viewers can give: mesh `i` of it is mesh
    /// `i` here, with a material of its own. A host then finds the pin of a mesh by its place, and
    /// styles it by its colour alone ([`View::finishes`]).
    ///
    /// `roughness` says how matt a mesh is, from 0 to 1.
    pub fn scene_model(&self, roughness: impl Fn(&NamedMesh) -> f32) -> LoadedModel {
        let mut out = LoadedModel::default();
        for (i, m) in self.meshes.iter().enumerate() {
            let color = m.finish.color;
            (out.materials).push(Material::from_srgb_f32(&m.name, color, 0.0, roughness(m)));
            let mut mesh = Mesh::new(m.name.clone(), i);
            mesh.positions.clone_from(&m.mesh.positions);
            mesh.normals.clone_from(&m.mesh.normals);
            mesh.indices.clone_from(&m.mesh.indices);
            out.meshes.push(mesh);
        }
        out
    }
}
