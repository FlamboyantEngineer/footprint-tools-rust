//! A component from a generated package.

use std::collections::BTreeSet;

use ecad_model::board::Model3d;
use ecad_model::geometry::{Coord, Point, Size};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::ecad::{placed, source};
use super::{
    Binding, Component, Conflict, EcadModel, Error, Finish, ModelData, NamedMesh, Pinout,
    Placement, Role, View,
};
use crate::Generated;
use crate::area::joined;
use crate::cover::COVER;
use crate::explicit::Contact;
use crate::inside;
use crate::package::Lead;
use crate::seat;
use crate::solid::{Material, Solid};
use crate::spec::MountingHole;
use crate::visible::{visible, without_walls};

/// The 3D model that [`crate::generate`] made of any family, as a component about
/// [`Generated::body_origin`]: every solid bound to its contact, with the bounds of the picked dimensions.
///
/// It is a [`Component::Supplied`]: rounded leads have no exact blocks to report. Draw it with
/// [`super::meshes`] and write it with [`super::glb`]; its STEP file, with the same
/// origin, comes from [`crate::export::step::write`] of [`Generated::model_about_body`]. Its
/// markings are parts of the body.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::component::{self, Appearance, Visibility};
/// use footprint_tools::{Pick, Spec, generate};
///
/// let made = generate(&Spec::from_toml("jedec = 'MS-012-AA'")?, Pick::Max, &BTreeMap::new())?;
/// let part = component::from_generated(&made)?;
/// assert_eq!(part.contacts().len(), 8);
/// // The largest SOIC-8 is 1.75 mm high.
/// assert!(part.bounds()[1][2] > 1.7);
/// let view = component::meshes(&part, &Appearance::default(), Visibility::default())?;
/// assert!(!component::glb(&view, "SOIC-8").is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
/// When two leads share a number, or there are more or fewer contacts than a component has.
pub fn from_generated(made: &Generated) -> Result<Component, Error> {
    let seated = seat::contacts(made);
    let through = (seated.iter().filter(|s| s.land.drill.is_some()))
        .map(|s| s.contact.id.clone())
        .collect();
    let contacts = by_lead(made, seated.into_iter().map(|s| s.contact).collect());
    let origin = seat::origin(made);
    let (ep, balls) = (exposed(made), made.balls());
    let known: BTreeSet<&str> = contacts.iter().map(|c| c.id.as_str()).collect();
    let mut meshes = Vec::new();
    let mut bindings = Vec::new();
    let mut used = BTreeSet::new();
    for s in &made.model.solids {
        let mut id = s.name.clone();
        let mut n = 1;
        while !used.insert(id.clone()) {
            n += 1;
            id = format!("{}_{n}", s.name);
        }
        let contact = (s.name.strip_prefix("pin_"))
            .filter(|c| known.contains(c))
            .map(str::to_owned);
        let role = role(s, contact.as_deref(), ep, &balls);
        bindings.push(Binding {
            model: 0,
            part: id.clone(),
            role,
            contact,
        });
        let mesh = s.mesh();
        let (name, color) = (s.name.clone(), Some(s.color));
        let mut mesh = source(
            id,
            name,
            color,
            &mesh.positions,
            &mesh.normals,
            mesh.indices,
        );
        for [x, y, _] in &mut mesh.positions {
            *x -= origin[0];
            *y -= origin[1];
        }
        meshes.push(mesh);
    }
    let entry = Model3d::from_path(&made.footprint.name);
    let model = EcadModel {
        entry: &entry,
        data: ModelData::Meshes(&meshes),
    };
    let pinout = Pinout {
        first_contact: seat::first_of(&contacts),
        through,
        holes: (made.footprint.holes.iter())
            .map(|h| MountingHole {
                at: [h.at[0] - origin[0], h.at[1] - origin[1]],
                ..*h
            })
            .collect(),
        contacts,
        bindings,
    };
    let mut part = placed(&[model], &pinout, &Placement::Given, false)?;
    // A body can stand off the board without anything of it that shows where the board is, as
    // that of a SIP does. It is made in its place.
    (part.diagnostics.conflicts).retain(|c| !matches!(c, Conflict::Seating { .. }));
    // Neither the body nor of a pin, which a binding cannot say.
    for p in &mut part.parts {
        if inside::NAMES.contains(&p.name.as_str()) {
            (p.role, p.contact, p.bound) = (None, None, None);
        }
    }
    Ok(Component::Supplied(part))
}

/// The contacts with one for each lead: one that stands on several lands of the same number, as a
/// block does, touches the board on all that lies between them.
fn by_lead(made: &Generated, contacts: Vec<Contact>) -> Vec<Contact> {
    let one_lead = |id: &str| {
        let mut own = (made.package.pins.iter())
            .filter(|p| p.lands.first().is_some_and(|land| land.number == id));
        own.next().is_some_and(|pin| {
            // Only the first foot of a block has its shape.
            let empty = |l: &&Lead| matches!(l, Lead::Formed { shapes, .. } if shapes.is_empty());
            pin.leads.iter().filter(|l| !empty(l)).count() == 1
        }) && own.next().is_none()
    };
    let mut out: Vec<Contact> = Vec::new();
    for c in contacts {
        match out.last_mut() {
            Some(last) if last.id == c.id && one_lead(&c.id) => {
                let ends = |[a, b]: [(Coord, Coord); 2]| {
                    let low = (a.0 - a.1 / 2).min(b.0 - b.1 / 2);
                    let high = (a.0 + a.1 / 2).max(b.0 + b.1 / 2);
                    (low + (high - low) / 2, high - low)
                };
                let across = |c: &Contact| (c.center.x, c.size.width);
                let along = |c: &Contact| (c.center.y, c.size.height);
                let (x, width) = ends([across(last), across(&c)]);
                let (y, height) = ends([along(last), along(&c)]);
                last.center = Point::new(x, y);
                last.size = Size::new(width, height);
            }
            _ => out.push(c),
        }
    }
    out
}

/// The number of the exposed pad.
fn exposed(made: &Generated) -> Option<&str> {
    let pad = made.package.pins.iter().find(|p| p.id == "EP")?;
    Some(pad.lands.first()?.number.as_str())
}

/// What a solid of the model is, for one that belongs to `contact`.
fn role(
    solid: &Solid,
    contact: Option<&str>,
    exposed: Option<&str>,
    balls: &BTreeSet<&str>,
) -> Role {
    match contact {
        None => Role::Body,
        Some(_) if solid.material == Material::Metal && contact == exposed => Role::ExposedPad,
        Some(n) if balls.contains(n) => Role::Ball,
        Some(_) => Role::Terminal,
    }
}

/// Which faces [`drawn`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Faces {
    /// Every face, so that a body can be seen through, but for the walls of the body around what is
    /// inside it: that shows its own surface there.
    #[default]
    All,
    /// Those that no other solid covers: fewer triangles, for a body that stays opaque.
    Seen,
}

/// The 3D model that [`crate::generate`] made, ready to draw with [`super::PinStyles`]: one mesh for
/// each solid, with the number of its pin.
///
/// Unlike [`from_generated`] it takes every package, also one whose pads share a number or that has
/// none, and has the place that the model has on its footprint. The slot of a finish is 0 for the
/// body, 1 for metal, 2 for markings and 3 for a substrate.
pub fn drawn(made: &Generated, faces: Faces) -> View {
    let (ep, balls) = (exposed(made), made.balls());
    let numbers: BTreeSet<&str> = made.package.lands().map(|l| l.number.as_str()).collect();
    let mut meshes = Vec::with_capacity(made.model.solids.len());
    let solids = match faces {
        Faces::All => without_walls(&made.model),
        Faces::Seen => visible(&made.model),
    };
    for s in &solids {
        let mesh = s.mesh();
        if mesh.indices.is_empty() {
            continue;
        }
        let contact = (s.name.strip_prefix("pin_")).filter(|n| numbers.contains(n));
        // The metal that a part shows beside its plastic, such as the flange of a TO-220, is neither
        // its body nor one of its pins. A lid or a cover closes the body.
        let metal = contact.is_none()
            && s.material == Material::Metal
            && !["body", "lid", COVER].contains(&s.name.as_str());
        let known = !metal && !inside::NAMES.contains(&s.name.as_str());
        let role = known.then(|| role(s, contact, ep, &balls));
        let slot = match s.material {
            Material::Body => 0,
            Material::Metal => 1,
            Material::Marking => 2,
            Material::Substrate => 3,
        };
        meshes.push(NamedMesh {
            name: s.name.clone(),
            role,
            contact: contact.map(str::to_owned),
            finish: Finish {
                slot,
                color: s.color,
            },
            material: Some(s.material),
            plating: s.plating,
            mesh,
            bounds: s.bounds().into(),
        });
    }
    View {
        bounds: joined(meshes.iter().map(|m| m.bounds)),
        meshes,
    }
}
