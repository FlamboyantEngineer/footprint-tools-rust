//! Files of a component: GLB of what is drawn, STEP of the exact solids.

use std::borrow::Cow;
use std::collections::HashSet;

use ecad_model::geometry::Coord;

use super::{
    Appearance, Error, Geometry, MAX_COORDINATE, MAX_NAME, Role, Rule, Shape, Subject, View, mesh,
};
use crate::export::glb::{Part, encode};
use crate::export::step::{StepInfo, write};
use crate::model::Model;

/// Most solids in a STEP file.
pub const MAX_STEP_SOLIDS: usize = 256;
/// Smallest side of a block and radius of a ball in a STEP file, 2 µm: CAD programs merge
/// points closer than about 1 µm.
pub const MIN_STEP_LENGTH: Coord = 2_000;

/// Writes a view as binary glTF 2.0: one node per mesh, and one material per slot and colour,
/// named `slot_` with its number.
///
/// Colours are limited to 0 to 1, as glTF asks, and what is not a number is 0. Vertices stay in
/// millimetres, Z up. The root node alone turns them Y up and scales them to
/// metres.
pub fn glb(view: &View, name: &str) -> Vec<u8> {
    let share = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    let parts = view.meshes.iter().map(|m| Part {
        name: &m.name,
        mesh: Cow::Borrowed(&m.mesh),
        color: m.finish.color.map(share),
        metal: matches!(m.role, Some(Role::Terminal | Role::ExposedPad | Role::Ball)),
        slot: Some(m.finish.slot),
    });
    encode(parts, name, true)
}

/// Writes the exact solids as STEP AP214, in millimetres: one closed solid each, in order and
/// under its name. A ball is a full sphere, with a vertex on each pole.
///
/// The same geometry always gives the same bytes. Colours are the default ones of each role;
/// markings are not part of it.
///
/// # Errors
/// When there are no solids or more than [`MAX_STEP_SOLIDS`], a name is not 1 to 128 ASCII
/// letters, digits, `-`, `_` or `.`, or is there twice, a solid is smaller than
/// [`MIN_STEP_LENGTH`] or further than 1 m from the origin, or all of them span more than 1 m.
pub fn step(geometry: &Geometry) -> Result<String, Error> {
    let count = geometry.solids.len();
    if !(1..=MAX_STEP_SOLIDS).contains(&count) {
        let detail = format!("{count} solids; a STEP file takes 1 to {MAX_STEP_SOLIDS}");
        return Err(Error::new(Rule::Count, Subject::Drawing, detail));
    }
    let mut names = HashSet::new();
    for s in &geometry.solids {
        let fail =
            |rule, detail: &str| Err(Error::new(rule, Subject::Solid(s.name.clone()), detail));
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
        if s.name.is_empty() || s.name.len() > MAX_NAME || !s.name.bytes().all(plain) {
            let detail = "a name in a STEP file is 1 to 128 ASCII letters, digits, -, _ or .";
            return fail(Rule::Name, detail);
        }
        if !names.insert(&s.name) {
            return fail(Rule::Duplicate, "the name is there twice");
        }
        let [lo, hi] = s.shape.bounds();
        // Not `abs`, which overflows on the smallest integer.
        let far = |v: &Coord| !(-MAX_COORDINATE..=MAX_COORDINATE).contains(v);
        if lo.iter().chain(&hi).any(far) {
            return fail(Rule::Range, "it reaches further than 1 m from the origin");
        }
        let least = match s.shape {
            Shape::Block { min, max } => (0..3).map(|k| max[k] - min[k]).min(),
            Shape::Sphere { radius, .. } => Some(radius),
        };
        if least.is_none_or(|v| v < MIN_STEP_LENGTH) {
            return fail(Rule::Range, "a side or radius is below 0.002 mm");
        }
    }
    let [lo, hi] = geometry.bounds();
    if (0..3).any(|k| hi[k] - lo[k] > MAX_COORDINATE) {
        let detail = "the solids span more than 1 m";
        return Err(Error::new(Rule::Range, Subject::Drawing, detail));
    }
    let look = Appearance::default();
    let solids = (geometry.solids.iter())
        .map(|s| mesh::solid(s, look.of(Some(s.role)).color))
        .collect();
    let model = Model {
        solids,
        markings: Vec::new(),
    };
    let info = StepInfo {
        name: geometry.name.clone(),
        description: format!("{} {}", geometry.name, geometry.revision),
        timestamp: String::new(),
    };
    Ok(write(&model, &info))
}
