//! Recognise copies of a pin after the package has been built and coloured.

use std::collections::HashMap;

use crate::solid::{Curve, CurveShape, Exact, Material, P3, Solid, scale, sub};

pub(super) struct Pin<'a> {
    pub solid: &'a Solid,
    pub places: Vec<Place<'a>>,
}

pub(super) struct Place<'a> {
    pub name: &'a str,
    pub at: P3,
    pub quarters: usize,
}

pub(super) fn turn([x, y, z]: P3, quarters: usize) -> P3 {
    match quarters {
        1 => [-y, x, z],
        2 => [-x, -y, z],
        3 => [y, -x, z],
        _ => [x, y, z],
    }
}

// One thousandth of the STEP writer's precision, to absorb roundoff from moving a lead.
fn key(mm: f64) -> i64 {
    (mm * 1e9).round() as i64
}

type Point = [i64; 3];

#[derive(Eq, PartialEq, Ord, PartialOrd, Hash)]
enum Surface {
    Cylinder(Point, Point),
    Sphere(Point),
    Torus(Point, Point, i64),
}

#[derive(Eq, PartialEq, Ord, PartialOrd, Hash)]
struct Face {
    loops: Vec<Vec<Point>>,
    curve: Option<(Surface, i64, bool)>,
}

#[derive(Eq, PartialEq, Hash)]
enum Shape {
    Sphere(i64),
    Ball(i64, i64, i64),
    Cylinder(i64, i64),
    Faces(Vec<Face>),
}

/// The exact primitives take their dimensions from `exact`, independent of the tessellation.
fn center(s: &Solid) -> P3 {
    match s.exact {
        Some(
            Exact::Sphere { center, .. }
            | Exact::TruncatedSphere { center, .. }
            | Exact::Cylinder { center, .. },
        ) => center,
        None => {
            let (lo, hi) = s.bounds();
            [0, 1, 2].map(|k| f64::midpoint(lo[k], hi[k]))
        }
    }
}

fn shape(s: &Solid, origin: P3, quarters: usize) -> Shape {
    match s.exact {
        Some(Exact::Sphere { radius, .. }) => return Shape::Sphere(key(radius)),
        Some(Exact::TruncatedSphere { radius, z0, z1, .. }) => {
            return Shape::Ball(key(radius), key(z0 - origin[2]), key(z1 - origin[2]));
        }
        Some(Exact::Cylinder { radius, height, .. }) => {
            return Shape::Cylinder(key(radius), key(height));
        }
        None => {}
    }

    let vector = |v| turn(v, quarters).map(key);
    let point = |p| vector(sub(p, origin));
    let axis = |v| vector(v).min(vector(scale(v, -1.0)));
    let curve = |c: &Curve| {
        let surface = match c.shape {
            // Any point along a cylinder's axis gives the same surface.
            CurveShape::Cylinder(d) => Surface::Cylinder(vector(c.radial(origin)), axis(d)),
            CurveShape::Sphere => Surface::Sphere(point(c.center)),
            CurveShape::Torus { axis: d, major } => {
                Surface::Torus(point(c.center), axis(d), key(major))
            }
            CurveShape::Thread { .. } => return None, // Written as facets.
        };
        Some((surface, key(c.radius), c.concave))
    };
    // A box on a different side can start at another corner. Preserve the winding and
    // the association between each face, its holes and its curved surface.
    let ring = |indices: &Vec<u32>| {
        let mut points: Vec<_> = indices
            .iter()
            .map(|&i| point(s.vertices[i as usize]))
            .collect();
        if let Some((first, _)) = points.iter().enumerate().min_by_key(|(_, p)| *p) {
            points.rotate_left(first);
        }
        points
    };
    let mut faces: Vec<_> = s
        .faces
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let loops = std::iter::once(f)
                .chain(s.face_holes(i))
                .map(ring)
                .collect();
            Face {
                loops,
                curve: s.face_curve(i).and_then(|k| curve(&s.curves[k])),
            }
        })
        .collect();
    faces.sort_unstable();
    Shape::Faces(faces)
}

/// Keep singletons with the body. The first solid of each repeated shape stays in its
/// original coordinates, so its first placement is the identity.
pub(super) fn group(solids: &[Solid]) -> (Vec<&Solid>, Vec<Pin<'_>>) {
    let mut known = HashMap::new();
    let mut pins: Vec<Pin<'_>> = Vec::new();
    let mut groups = Vec::with_capacity(solids.len());
    for s in solids {
        if s.sheet
            || s.material != Material::Metal
            || !s.name.starts_with("pin_")
            || s.faces.is_empty()
        {
            groups.push(None);
            continue;
        }
        let at = center(s);
        let signature = |q| {
            (
                s.color.map(f32::to_bits),
                s.plating.map(|p| p.id),
                shape(s, at, q),
            )
        };
        let own = signature(0);
        let (index, quarters) = known.get(&own).copied().unwrap_or_else(|| {
            let index = pins.len();
            pins.push(Pin {
                solid: s,
                places: Vec::new(),
            });
            // Index the four possible sides once, even for a package with thousands of pins.
            if s.exact.is_none() {
                for q in 1..4 {
                    known.entry(signature(q)).or_insert((index, q));
                }
            }
            known.insert(own, (index, 0));
            (index, 0)
        });
        let pin = &mut pins[index];
        pin.places.push(Place {
            name: &s.name,
            at: sub(at, turn(center(pin.solid), quarters)),
            quarters,
        });
        groups.push(Some(index));
    }
    let body = solids
        .iter()
        .zip(groups)
        .filter_map(|(s, g)| g.is_none_or(|i| pins[i].places.len() == 1).then_some(s))
        .collect();
    pins.retain(|p| p.places.len() > 1);
    (body, pins)
}
