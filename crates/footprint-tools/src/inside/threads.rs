//! The turns of the thread of a standoff, which a simple model leaves smooth.

use crate::model::shape_solid;
use crate::package::{Bore, Lead, Package, Shape};
use crate::solid::Solid;

/// The names of the solids that have a thread, each with its shape.
fn threaded(pkg: &Package) -> impl Iterator<Item = (String, &Shape, Bore)> {
    let shapes = pkg.leads().flat_map(|(number, lead)| {
        let shapes = match lead {
            Lead::Formed { shapes, .. } => shapes.as_slice(),
            _ => &[],
        };
        shapes.iter().map(move |s| (format!("pin_{number}"), s))
    });
    shapes.filter_map(|(name, shape)| match shape {
        Shape::Bored { blank, bore } if bore.thread.is_some() => {
            Some((name, blank.as_ref(), *bore))
        }
        _ => None,
    })
}

/// Draws the threads in the place of their smooth holes and screws. The text is a note for the author of
/// the spec.
pub(super) fn draw(pkg: &Package, all: &mut [Solid]) -> Option<String> {
    let mut found = false;
    for (name, blank, bore) in threaded(pkg) {
        let shape = Shape::Bored {
            blank: Box::new(blank.clone()),
            bore: Bore {
                drawn: true,
                ..bore
            },
        };
        if let Some(s) = all.iter_mut().find(|s| s.name == name) {
            let sides = pkg.body.sides.map(|n| n[0]);
            *s = Solid {
                plating: s.plating,
                ..shape_solid(&name, s.color, s.material, &shape, sides)
            };
            found = true;
        }
    }
    (!found).then(|| "inside: a spacer has no thread to draw".into())
}

/// Whether [`draw`] has drawn a thread: its solid has more faces than a smooth one.
pub(super) fn drawn(pkg: &Package, all: &[Solid]) -> bool {
    threaded(pkg).any(|(name, blank, bore)| {
        let turns = |t: crate::package::Thread| (bore.ends[1] - bore.ends[0]) / t.pitch;
        let smooth = shape_solid(
            &name,
            [0.0; 4],
            crate::solid::Material::Metal,
            &Shape::Bored {
                blank: Box::new(blank.clone()),
                bore,
            },
            pkg.body.sides.map(|n| n[0]),
        );
        let more = bore.thread.map_or(0.0, turns);
        (all.iter()).any(|s| {
            s.name == name && s.faces.len() as f64 > smooth.faces.len() as f64 + 16.0 * more
        })
    })
}
