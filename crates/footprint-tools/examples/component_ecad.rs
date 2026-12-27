//! A chip capacitor from an existing ECAD model, placed over the contacts of its drawing. The
//! model here is made of meshes; with the features `models` and `step`, give the bytes of a
//! file as `ModelData::Bytes`.
//!
//! `python ../pcb-dev.py footprint run -p footprint-tools --example component_ecad`

use std::collections::BTreeSet;

use ecad_model::board::Model3d;
use ecad_model::geometry::{Point, Size};
use footprint_tools::component::{
    self, Appearance, Binding, Component, EcadModel, Error, ModelData, Pinout, Placement, Role,
    SourceMesh, Visibility,
};
use footprint_tools::explicit::Contact;
use footprint_tools::solid::{Material, Solid};

/// A box of the library's model, drawn from its corner instead of its centre.
fn part(id: &str, color: [f32; 4], x: [f64; 2], z: [f64; 2]) -> SourceMesh {
    let solid = Solid::cuboid(
        id,
        color,
        Material::Body,
        [x[0], 0.0, z[0]],
        [x[1], 0.8, z[1]],
    );
    let mesh = solid.mesh();
    SourceMesh {
        id: id.into(),
        name: id.into(),
        color: Some(color),
        positions: mesh.positions.iter().map(|p| p.map(f64::from)).collect(),
        normals: mesh.normals.iter().map(|n| n.map(f64::from)).collect(),
        indices: mesh.indices,
    }
}

fn main() -> Result<(), Error> {
    let (tan, tin) = ([0.70, 0.60, 0.44, 1.0], [0.80, 0.80, 0.82, 1.0]);
    let model = [
        part("ceramic", tan, [0.35, 1.25], [0.02, 0.78]),
        part("plus", tin, [0.0, 0.35], [0.0, 0.8]),
        part("minus", tin, [1.25, 1.6], [0.0, 0.8]),
    ];
    let contact = |id: &str, x| {
        let size = Size::new(350_000, 800_000);
        Contact::rect(id, Point::new(x, 0), size, 50_000)
    };
    let bind = |part: &str, role, contact: Option<&str>| Binding {
        model: 0,
        part: part.into(),
        role,
        contact: contact.map(Into::into),
    };
    let mut pinout = Pinout {
        contacts: vec![contact("1", -625_000), contact("2", 625_000)],
        first_contact: "1".into(),
        through: BTreeSet::new(),
        holes: Vec::new(),
        bindings: Vec::new(),
    };
    let entry = Model3d::from_path("library/C_1608.step");
    let models = [EcadModel {
        entry: &entry,
        data: ModelData::Meshes(&model),
    }];
    let placement = Placement::Inferred {
        turn: None,
        polarized: true,
    };

    // The part looks the same turned around, so the contacts alone do not tell which end is 1.
    if let Err(e) = component::from_ecad(&models, &pinout, &placement) {
        println!("without bindings: {e}");
    }
    pinout.bindings = vec![
        bind("ceramic", Role::Body, None),
        bind("plus", Role::Terminal, Some("1")),
        bind("minus", Role::Terminal, Some("2")),
    ];
    let placed = component::from_ecad(&models, &pinout, &placement)?;
    placed.check(true)?;
    println!("moved by {:?} mm", placed.diagnostics.pose.offset);

    let component = Component::from(placed);
    let view = component::meshes(&component, &Appearance::default(), Visibility::default())?;
    for m in &view.meshes {
        println!("{} {:?} {:?} {:?}", m.name, m.role, m.contact, m.bounds);
    }
    Ok(())
}
