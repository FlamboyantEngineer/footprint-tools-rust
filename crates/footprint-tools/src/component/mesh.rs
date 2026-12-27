//! The meshes of a component from either source.

use ecad_model::geometry::to_mm as mm;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{Component, Error, Marking, Primitive, Role, Rule, Shape, Subject, to_mm};
use crate::model::colors;
use crate::solid::{Material, Mesh, P3, Rgba, Solid};

/// How balls are faceted: around, and from pole to pole.
const BALL: (usize, usize) = (32, 16);

/// Colour of a solid and the caller's number for its material.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Finish {
    /// Material slot, passed through.
    pub slot: usize,
    /// sRGB colour.
    pub color: Rgba,
}

impl Finish {
    /// Refuses a colour that is not four numbers from 0 to 1.
    pub(super) fn check(&self, subject: Subject) -> Result<(), Error> {
        // Also refuses NaN.
        if self.color.iter().all(|v| (0.0..=1.0).contains(v)) {
            return Ok(());
        }
        let detail = format!("the colour {:?} is not within 0 to 1", self.color);
        Err(Error::new(Rule::Range, subject, detail))
    }
}

/// How a component looks. It has no part in geometry or measurements.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Appearance {
    /// The body or housing.
    pub body: Finish,
    /// Leads, terminations and posts.
    pub terminal: Finish,
    /// The exposed pad.
    pub exposed: Finish,
    /// Solder balls.
    pub ball: Finish,
    /// Parts of a supplied model whose role is not known.
    pub unknown: Finish,
    /// Everything of the first contact, instead of the finish of its role.
    pub first_contact: Option<Finish>,
    /// Whether parts of a supplied model keep the colours they have in it. Slots, and the
    /// finish of the first contact, are the ones given here all the same.
    pub source_colors: bool,
}

impl Default for Appearance {
    /// Mold compound in slot 0, metal in slot 1 and unknown parts in slot 2, with the colours of
    /// supplied models kept.
    fn default() -> Self {
        let finish = |slot, color| Finish { slot, color };
        Self {
            body: finish(0, colors::MOLD),
            terminal: finish(1, colors::TIN),
            exposed: finish(1, colors::TIN),
            ball: finish(1, colors::SOLDER),
            unknown: finish(2, [0.55, 0.55, 0.57, 1.0]),
            first_contact: None,
            source_colors: true,
        }
    }
}

impl Appearance {
    pub(super) fn of(&self, role: Option<Role>) -> Finish {
        match role {
            Some(Role::Body) => self.body,
            Some(Role::Terminal) => self.terminal,
            Some(Role::ExposedPad) => self.exposed,
            Some(Role::Ball) => self.ball,
            None => self.unknown,
        }
    }
}

/// Which solids to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Visibility {
    /// The body or housing.
    pub body: bool,
    /// Everything that belongs to a contact.
    pub terminals: bool,
    /// Parts of a supplied model that may be either.
    pub unknown: bool,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            body: true,
            terminals: true,
            unknown: true,
        }
    }
}

/// One solid, ready to draw: millimetres, Z up, facing outwards.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedMesh {
    /// Name of the solid. A supplied part is `model-` with its model, counted from 1, and its id.
    pub name: String,
    /// What it is, when known.
    pub role: Option<Role>,
    /// The contact it belongs to, when known.
    pub contact: Option<String>,
    /// Its colour and material slot.
    pub finish: Finish,
    /// What it is made of, when known: metal shines.
    pub material: Option<Material>,
    /// Its triangles.
    pub mesh: Mesh,
    /// Lowest and highest corner of its bounding box.
    pub bounds: [P3; 2],
}

/// The visible meshes of a component.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// One mesh for every visible solid, in order.
    pub meshes: Vec<NamedMesh>,
    /// Lowest and highest corner of the bounding box of the visible ones.
    pub bounds: [P3; 2],
}

impl View {
    /// Adds a marking, if the body it is on is visible.
    #[must_use]
    pub fn with(mut self, marking: &Marking) -> Self {
        let host = |m: &NamedMesh| m.role == Some(Role::Body) && m.name == marking.surface;
        if self.meshes.iter().any(host) {
            let [lo, hi] = &mut self.bounds;
            for k in 0..3 {
                lo[k] = lo[k].min(marking.mesh.bounds[0][k]);
                hi[k] = hi[k].max(marking.mesh.bounds[1][k]);
            }
            self.meshes.push(marking.mesh.clone());
        }
        self
    }

    /// The view with one mesh for each finish and material, in the order in which they come first:
    /// for a scene that repeats a part many times. Its meshes no longer tell the contacts apart.
    #[must_use]
    pub fn by_finish(&self) -> View {
        let mut meshes: Vec<NamedMesh> = Vec::new();
        for m in &self.meshes {
            let same = |o: &&mut NamedMesh| o.finish == m.finish && o.material == m.material;
            let Some(joined) = meshes.iter_mut().find(same) else {
                meshes.push(NamedMesh {
                    name: format!("slot_{}", m.finish.slot),
                    contact: None,
                    ..m.clone()
                });
                continue;
            };
            let first = joined.mesh.positions.len() as u32;
            joined.mesh.positions.extend(&m.mesh.positions);
            joined.mesh.normals.extend(&m.mesh.normals);
            (joined.mesh.indices).extend(m.mesh.indices.iter().map(|i| first + i));
            joined.role = joined.role.filter(|role| Some(*role) == m.role);
            joined.bounds = [
                std::array::from_fn(|k| joined.bounds[0][k].min(m.bounds[0][k])),
                std::array::from_fn(|k| joined.bounds[1][k].max(m.bounds[1][k])),
            ];
        }
        View {
            meshes,
            bounds: self.bounds,
        }
    }
}

/// Draws a component.
///
/// # Errors
/// When nothing is visible, or a colour of the appearance is not within 0 to 1.
pub fn meshes(
    component: &Component,
    appearance: &Appearance,
    visibility: Visibility,
) -> Result<View, Error> {
    let a = appearance;
    let finishes = [a.body, a.terminal, a.exposed, a.ball, a.unknown];
    for finish in finishes.iter().chain(&a.first_contact) {
        finish.check(Subject::View)?;
    }
    let shown = |role: Option<Role>, contact: Option<&String>| match (role, contact) {
        (Some(Role::Body), _) => visibility.body,
        (Some(_), _) | (None, Some(_)) => visibility.terminals,
        (None, None) => visibility.unknown,
    };
    let first = component.first_contact().map(|c| &c.id);
    let marked = |contact: Option<&String>| {
        (appearance.first_contact).filter(|_| contact.is_some() && contact == first)
    };
    let meshes: Vec<NamedMesh> = match component {
        Component::Drawn(g) => (g.solids.iter())
            .filter(|s| shown(Some(s.role), s.contact.as_ref()))
            .map(|s| {
                let finish = marked(s.contact.as_ref()).unwrap_or(appearance.of(Some(s.role)));
                NamedMesh {
                    name: s.name.clone(),
                    role: Some(s.role),
                    contact: s.contact.clone(),
                    finish,
                    material: Some(made_of(s.role)),
                    mesh: solid(s, finish.color).mesh(),
                    bounds: s.shape.bounds().map(to_mm),
                }
            })
            .collect(),
        Component::Supplied(m) => (m.parts.iter())
            .filter(|p| shown(p.role, p.contact.as_ref()))
            .map(|p| {
                let mut finish = appearance.of(p.role);
                if let Some(color) = p.color.filter(|_| appearance.source_colors) {
                    finish.color = color;
                }
                finish = marked(p.contact.as_ref()).unwrap_or(finish);
                finish.color[3] *= p.opacity as f32;
                NamedMesh {
                    name: format!("model-{}-{}", p.model + 1, p.id),
                    role: p.role,
                    contact: p.contact.clone(),
                    finish,
                    // What stands on a contact and nothing else is its lead.
                    material: (p.role.map(made_of)).or(p.contact.as_ref().map(|_| Material::Metal)),
                    mesh: p.mesh.clone(),
                    bounds: p.bounds,
                }
            })
            .collect(),
    };
    let mut boxes = meshes.iter().map(|m| m.bounds);
    let Some(first) = boxes.next() else {
        return Err(Error::new(
            Rule::Empty,
            Subject::View,
            "nothing of the component is visible",
        ));
    };
    let bounds = boxes.fold(first, |[lo, hi], [a, b]| {
        [
            std::array::from_fn(|k| lo[k].min(a[k])),
            std::array::from_fn(|k| hi[k].max(b[k])),
        ]
    });
    Ok(View { meshes, bounds })
}

fn made_of(role: Role) -> Material {
    match role {
        Role::Body => Material::Body,
        Role::Terminal | Role::ExposedPad | Role::Ball => Material::Metal,
    }
}

/// The solid that stands for an exact one.
pub(super) fn solid(s: &Primitive, color: Rgba) -> Solid {
    let material = made_of(s.role);
    match s.shape {
        Shape::Block { min, max } => {
            Solid::cuboid(&s.name, color, material, to_mm(min), to_mm(max))
        }
        Shape::Sphere { center, radius } => Solid::sphere(
            &s.name,
            color,
            material,
            to_mm(center),
            mm(radius),
            BALL.0,
            BALL.1,
        ),
    }
}
