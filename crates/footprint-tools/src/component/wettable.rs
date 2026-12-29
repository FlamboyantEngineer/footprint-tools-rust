//! The surfaces that solder can wet, as something to draw.

use std::collections::{BTreeSet, HashMap};

use super::{Finish, NamedMesh, Role, View};
use crate::elements::{self, Element, Kind, Surface, SurfaceClass};
use crate::solid::{Material, Mesh, P3, Rgba, cross, normalize, sub};
use crate::visible::without_walls;

/// A package with the metal of its pins in the colors of what each surface is to a joint, to draw like
/// [`super::drawn`]: with [`super::PinStyles`], `View::pick` and `View::scene_model`.
///
/// Each of `surfaces` is a mesh with the number of its pin, in their order and in material slot 1. The
/// elements that they are not of follow in their own colors, in slot 0. What other elements cover of the
/// pins is not drawn. `color` is [`SurfaceClass::color`], or the host's own.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::component;
/// use footprint_tools::elements::{self, Flanks, SurfaceClass};
/// use footprint_tools::{Pick, Spec, generate};
///
/// let spec = Spec::from_toml("jedec = 'MS-012-AA'")?.for_analysis();
/// let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
/// let all = elements::of(&made);
/// let surfaces = elements::wettable(&all, Some(&made.package), Flanks::Cut);
/// let view = component::wettable(&all, &surfaces, SurfaceClass::color);
/// let toe = view.meshes.iter().find(|m| m.finish.color == SurfaceClass::Out.color());
/// assert_eq!(toe.and_then(|m| m.contact.as_deref()), Some("1"));
/// for class in SurfaceClass::ALL {
///     let own = surfaces.iter().filter(|s| s.class() == class);
///     println!("{}: {:.3} mm2", class.label(), own.map(|s| s.area()).sum::<f64>());
/// }
/// # Ok::<(), footprint_tools::Error>(())
/// ```
pub fn wettable(
    elements: &[Element],
    surfaces: &[Surface],
    color: impl Fn(SurfaceClass) -> Rgba,
) -> View {
    let role = |kind: Kind| match kind {
        Kind::Lead => Some(Role::Terminal),
        Kind::Pad => Some(Role::ExposedPad),
        Kind::Ball => Some(Role::Ball),
        Kind::Substrate | Kind::Encapsulant | Kind::Housing => Some(Role::Body),
        Kind::Die
        | Kind::Resistive
        | Kind::Quartz
        | Kind::Pellet
        | Kind::Frame
        | Kind::Metal
        | Kind::Insulator => None,
    };
    let mut by_id: HashMap<&str, &Element> = HashMap::new();
    for e in elements {
        // Of two with one name it is the first.
        by_id.entry(&e.id).or_insert(e);
    }
    let mut meshes: Vec<NamedMesh> = (surfaces.iter())
        .map(|s| {
            let own = by_id.get(s.element.as_str());
            NamedMesh {
                name: format!("{} {}", s.element, s.class().label()),
                role: own.and_then(|e| role(e.kind)),
                contact: Some(s.pin.clone()),
                finish: Finish {
                    slot: 1,
                    color: color(s.class()),
                },
                material: Some(Material::Metal),
                plating: None,
                mesh: flat(&s.triangles),
                bounds: bounds(s.triangles.iter().flatten()),
            }
        })
        .collect();
    let shown: BTreeSet<&str> = surfaces.iter().map(|s| s.element.as_str()).collect();
    for solid in without_walls(&elements::model(elements)) {
        let own = by_id.get(solid.name.as_str());
        let Some(e) = own.filter(|e| !shown.contains(e.id.as_str())) else {
            continue;
        };
        meshes.push(NamedMesh {
            name: e.id.clone(),
            role: role(e.kind),
            contact: e.pin.clone(),
            finish: Finish {
                slot: 0,
                color: solid.color,
            },
            material: Some(solid.material),
            plating: solid.plating,
            mesh: solid.mesh(),
            bounds: bounds(&solid.vertices),
        });
    }
    let all = bounds(meshes.iter().flat_map(|m| &m.bounds));
    View {
        meshes,
        bounds: all,
    }
}

/// Triangles as a mesh, each with its own normal.
fn flat(triangles: &[[P3; 3]]) -> Mesh {
    let single = |p: P3| p.map(|v| v as f32);
    let mut mesh = Mesh::default();
    for [a, b, c] in triangles {
        let normal = single(normalize(cross(sub(*b, *a), sub(*c, *a))));
        for corner in [a, b, c] {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push(single(*corner));
            mesh.normals.push(normal);
        }
    }
    mesh
}

/// As [`crate::area::bounds`], but the two can differ in which of 0 and -0 they give, which is part of what
/// a view holds.
fn bounds<'a>(points: impl IntoIterator<Item = &'a P3>) -> [P3; 2] {
    let none = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    points.into_iter().fold(none, |[lo, hi], p| {
        [
            [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
            [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
        ]
    })
}
