//! The volumes of elements.

use super::{Element, Kind};
use crate::boolean::{cut, reaches_into};
use crate::solid::{Exact, Solid};

/// The volume of a closed solid, mm³, of its exact surface where it has one.
fn whole(solid: &Solid) -> f64 {
    use std::f64::consts::PI;
    match solid.exact {
        Some(Exact::Sphere { radius, .. }) => 4.0 / 3.0 * PI * radius.powi(3),
        Some(Exact::TruncatedSphere {
            center,
            radius,
            z0,
            z1,
        }) => {
            let under = |z: f64| {
                let h = (z - center[2]).clamp(-radius, radius);
                PI * (radius * radius * h - h.powi(3) / 3.0)
            };
            under(z1) - under(z0)
        }
        Some(Exact::Cylinder { radius, height, .. }) => PI * radius * radius * height,
        None => solid.volume(),
    }
}

impl Element {
    /// The volume that its solid encloses, mm³. Where elements overlap, [`volumes`] shares it out.
    pub fn volume(&self) -> f64 {
        whole(&self.solid)
    }
}

/// The volume of each element, mm³, in their order. Space that two have in common is that of the first, so
/// their sum is the volume of the package.
pub fn volumes(elements: &[Element]) -> Vec<f64> {
    let volume = |(i, e): (usize, &Element)| {
        let body = matches!(
            e.kind,
            Kind::Encapsulant | Kind::Housing | Kind::Substrate | Kind::Insulator
        );
        let before = elements.iter().take(i).map(|o| &o.solid);
        let within: Vec<&Solid> = before
            .filter(|o| body && reaches_into(o, &e.solid))
            .collect();
        if within.is_empty() {
            return e.volume();
        }
        cut(&e.solid, &within).map_or_else(|| e.volume(), |left| whole(&left))
    };
    elements.iter().enumerate().map(volume).collect()
}
