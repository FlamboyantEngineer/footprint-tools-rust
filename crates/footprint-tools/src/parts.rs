//! The parts of a 3D model, and colours for them.
//!
//! [`of_model`] lists the solids of a generated model and, with the `step` feature,
//! `of_supplied` those of a placed STEP file, with what a reader needs to tell them apart:
//! where each one is on the footprint and which pads it belongs to. The ids are the keys of
//! [`SuppliedModel::colors`](crate::spec::SuppliedModel::colors):
//!
//! ```toml
//! [model]
//! file = "header.step"
//! colors = { "1" = "#1a1a1c", "1.*" = "#c4c6ca", "1.3" = "#1a1a1c" }
//! ```

use std::collections::BTreeMap;

#[cfg(feature = "models")]
use ecad_model::board::Model3d;
#[cfg(feature = "models")]
use ecad_model::geometry::to_mm;

use crate::Error;
use crate::area::bounds;
use crate::footprint::Footprint;
use crate::model::Model;
use crate::package::Land;
use crate::solid::{Rgba, signed_area};
use crate::spec::Color;
#[cfg(feature = "models")]
use crate::supplied::Turn;
use crate::supplied::{Bore, ModelError, ModelReason};

/// A part of a 3D model.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Part {
    /// What `colors` names it by: a solid's name (`body`, `pin_1`) in a generated model, a
    /// number in a supplied one (`1`, and `1.1`, `1.2` for what stands on it).
    pub id: String,
    /// Its name in the file; often the same for all, or empty.
    pub name: String,
    /// sRGB colour; `None` when the file gives none.
    pub color: Option<Rgba>,
    /// Lowest corner of its box in footprint coordinates, the board's surface at height 0.
    pub min: [f64; 3],
    /// Highest corner of its box.
    pub max: [f64; 3],
    /// Numbers of the pads whose hole it goes through, whose land it stands on or whose pad
    /// it lies above entirely. Empty for the body, pegs and the like.
    pub pads: Vec<String>,
}

/// Contacts end at most this far above the board.
const CONTACT: f64 = 0.1;

type Triangle = [[f64; 3]; 3];

/// Library readers may provide just the embedded file. Keep already identified models borrowed
/// to preserve cached STEP data across repeated views.
#[cfg(all(feature = "models", any(feature = "step", feature = "symbols")))]
pub(crate) fn identified(model: &Model3d) -> Result<std::borrow::Cow<'_, Model3d>, ModelError> {
    use std::borrow::Cow;

    if model.format == ecad_model::board::ModelFormat::Unknown {
        crate::supplied::plain_model(model).map(Cow::Owned)
    } else {
        Ok(Cow::Borrowed(model))
    }
}

/// The parts of a generated model.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::{Pick, Spec, generate, parts};
///
/// let spec = Spec::from_toml("jedec = 'SOT-23'")?;
/// let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
/// let parts = parts::of_model(&made.model, &made.footprint);
/// let pin = parts.iter().find(|p| p.id == "pin_3").unwrap();
/// assert_eq!(pin.pads, ["3"]);
/// # Ok::<(), footprint_tools::Error>(())
/// ```
pub fn of_model(model: &Model, footprint: &Footprint) -> Vec<Part> {
    let solids = model.solids.iter().filter(|s| !s.faces.is_empty());
    let parts = solids.map(|s| {
        let at = |i: u32| s.vertices[i as usize];
        let triangles: Vec<Triangle> = s
            .faces
            .iter()
            .flat_map(|f| {
                f.windows(2)
                    .skip(1)
                    .map(move |w| [at(f[0]), at(w[0]), at(w[1])])
            })
            .collect();
        (s.name.clone(), s.name.clone(), Some(s.color), triangles)
    });
    describe(parts.collect(), footprint)
}

/// Colours the solids of a generated model.
///
/// # Errors
/// When a key names no solid or a colour does not read.
pub fn color_model(model: &mut Model, colors: &BTreeMap<String, Color>) -> Result<(), Error> {
    let ids: Vec<&str> = model.solids.iter().map(|s| s.name.as_str()).collect();
    let found = resolve(colors, &ids)?;
    for (solid, color) in model.solids.iter_mut().zip(found) {
        // Metal of another colour is not the plating.
        solid.plating = solid.plating.filter(|_| color.is_none());
        solid.color = color.unwrap_or(solid.color);
    }
    Ok(())
}

/// The colour of each id: its own key's, or that of the longest key ending in `*` that it
/// starts with.
fn resolve(
    colors: &BTreeMap<String, Color>,
    ids: &[&str],
) -> Result<Vec<Option<Rgba>>, ModelError> {
    let refuse = |detail| ModelError::new(ModelReason::Look, detail);
    let mut read = Vec::new();
    for (key, color) in colors {
        let rgba = color
            .rgba()
            .ok_or_else(|| refuse(format!("the colour of model part {key:?}")))?;
        let start = key.strip_suffix('*');
        if !ids
            .iter()
            .any(|id| start.map_or(id == key, |s| id.starts_with(s)))
        {
            return Err(refuse(format!(
                "the 3D model has no part {key:?}; it has {}",
                ids.join(", ")
            )));
        }
        read.push((key.as_str(), start, rgba));
    }
    let color = |id: &&str| {
        let own = read.iter().find(|(key, ..)| key == id);
        own.or_else(|| {
            read.iter()
                .filter(|(_, start, _)| start.is_some_and(|s| id.starts_with(s)))
                .max_by_key(|(key, ..)| key.len())
        })
        .map(|(.., rgba)| *rgba)
    };
    Ok(ids.iter().map(color).collect())
}

/// Boxes of the parts, and the pads they belong to.
pub(crate) fn describe<T: AsRef<[Triangle]>>(
    parts: Vec<(String, String, Option<Rgba>, T)>,
    footprint: &Footprint,
) -> Vec<Part> {
    let mut out = Vec::with_capacity(parts.len());
    let mut shapes = Vec::with_capacity(parts.len());
    for (id, name, color, triangles) in parts {
        let [min, max] = bounds(triangles.as_ref().iter().flatten());
        out.push(Part {
            id,
            name,
            color,
            min,
            max,
            pads: Vec::new(),
        });
        shapes.push(triangles);
    }
    let mut owners = Vec::new();
    let mut low: Vec<Option<f64>> = vec![None; shapes.len()];
    for land in footprint.lands.iter().filter(|l| !l.number.is_empty()) {
        let on = land.bounds();
        // The triangles are looked at only where the box of the part says that they can matter: a grid
        // has thousands of balls, and each land one of them.
        if let Some(bore) = Bore::of_land(land) {
            let hole = bore.bounds();
            let goes_through = |i: usize| {
                out[i].min[2] < -CONTACT
                    && over(&out[i], hole)
                    && in_bore(shapes[i].as_ref(), &bore)
            };
            owners.extend((0..shapes.len()).filter(|&i| within(&out[i], on) || goes_through(i)));
        } else {
            // The body may reach as low as the contacts, and a lead onto the land of the next one: the
            // contact is what has most of its underside on the land and covers most of it. Where the
            // undersides tell nothing, as those of round parts, it is the smallest part.
            let volume = |i: usize| {
                (0..3)
                    .map(|k| out[i].max[k] - out[i].min[k])
                    .product::<f64>()
            };
            let standing = (0..shapes.len())
                .filter(|&i| out[i].min[2] <= CONTACT && over(&out[i], on))
                .filter(|&i| touches(shapes[i].as_ref(), on))
                .map(|i| {
                    let part = shapes[i].as_ref();
                    let all = *low[i].get_or_insert_with(|| underside(part, None));
                    let here = underside(part, Some(on));
                    let share = if all > 0.0 { here * here / all } else { 0.0 };
                    (i, share)
                });
            owners.extend(
                standing
                    .min_by(|&(a, m), &(b, n)| {
                        n.total_cmp(&m)
                            .then_with(|| volume(a).total_cmp(&volume(b)))
                    })
                    .map(|(i, _)| i),
            );
        }
        for i in owners.drain(..) {
            if !out[i].pads.contains(&land.number) {
                out[i].pads.push(land.number.clone());
            }
        }
    }
    out
}

/// Whether a part reaches below the board through a land's hole.
pub(crate) fn in_hole(part: &[Triangle], land: &Land) -> bool {
    Bore::of_land(land).is_some_and(|bore| in_bore(part, &bore))
}

fn in_bore(part: &[Triangle], bore: &Bore) -> bool {
    (part.iter().flatten()).any(|p| p[2] < -CONTACT && bore.holds([p[0], p[1]], 1e-6))
}

/// Whether a part lies within the box of a land, seen from above.
fn within(part: &Part, [lo, hi]: [[f64; 2]; 2]) -> bool {
    (0..2).all(|k| lo[k] - 1e-6 <= part.min[k] && part.max[k] <= hi[k] + 1e-6)
}

/// Whether the box of a part meets that of a land, seen from above.
fn over(part: &Part, [lo, hi]: [[f64; 2]; 2]) -> bool {
    (0..2).all(|k| part.min[k] <= hi[k] + 1e-6 && lo[k] - 1e-6 <= part.max[k])
}

/// Whether a part comes down onto the box of a land.
pub(crate) fn touches(part: &[Triangle], [lo, hi]: [[f64; 2]; 2]) -> bool {
    part.iter().any(|t| {
        let span = |k: usize| {
            let v = t.map(|p| p[k]);
            (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]))
        };
        span(2).0 <= CONTACT
            && (0..2).all(|k| {
                let (a, b) = span(k);
                a <= hi[k] && b >= lo[k]
            })
    })
}

/// The area of what a part has facing down at the height of the contacts, seen from above, or of what
/// it has of that within the box of a land.
fn underside(part: &[Triangle], on: Option<[[f64; 2]; 2]>) -> f64 {
    let facing = part.iter().filter(|t| {
        let low = t.iter().any(|p| p[2] <= CONTACT);
        let [a, b, c] = **t;
        low && (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0.0
    });
    let mut area = 0.0;
    // Clip into alternating buffers so that the number of faces does not drive allocation.
    let (mut shape, mut next, mut flat) = (Vec::new(), Vec::new(), Vec::new());
    for t in facing {
        below(t, &mut shape, 2, CONTACT, 1.0);
        for (k, lo, hi) in on
            .iter()
            .flat_map(|[lo, hi]| [0, 1].map(|k| (k, lo[k], hi[k])))
        {
            below(&shape, &mut next, k, hi, 1.0);
            below(&next, &mut shape, k, lo, -1.0);
        }
        flat.clear();
        flat.extend(shape.iter().map(|p| [p[0], p[1]]));
        area += signed_area(&flat).abs();
    }
    area
}

/// What a convex shape has up to `limit` along an axis, or from it on with a `side` of -1.
fn below(shape: &[[f64; 3]], out: &mut Vec<[f64; 3]>, axis: usize, limit: f64, side: f64) {
    let past = |p: &[f64; 3]| (p[axis] - limit) * side;
    out.clear();
    for (a, b) in shape.iter().zip(shape.iter().cycle().skip(1)) {
        let (from, to) = (past(a), past(b));
        if from <= 0.0 {
            out.push(*a);
        }
        if from < 0.0 && to > 0.0 || from > 0.0 && to < 0.0 {
            let s = from / (from - to);
            out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * s));
        }
    }
}

/// The triangles of a mesh of a file where the entry `model` puts them: scaled, turned about X, Y and
/// Z, then moved.
#[cfg(feature = "models")]
pub(crate) fn where_put(model: &Model3d, mesh: &pcb_scene3d::mesh::Mesh) -> Vec<Triangle> {
    let offset = [model.offset.x, model.offset.y, model.offset.z].map(to_mm);
    let turn = Turn::new(model.rotation);
    let at = |i: u32| {
        let p = mesh.positions[i as usize];
        let p = turn.apply([0, 1, 2].map(|k| f64::from(p[k]) * model.scale[k]));
        [0, 1, 2].map(|k| p[k] + offset[k])
    };
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    triangles.iter().map(|t| t.map(at)).collect()
}

#[cfg(feature = "step")]
pub(crate) use file::{color_text, placed, read_step};
#[cfg(feature = "step")]
pub use file::{of_supplied, of_supplied_on_board};

#[cfg(feature = "step")]
mod file {
    use std::collections::BTreeMap;

    use ecad_model::board::{Board, Model3d, ModelFormat, ModelSource};
    use pcb_scene3d::step::{StepPart, parts, recolor};

    use super::{Color, Footprint, ModelError, ModelReason, Part, Rgba, describe, resolve};

    /// The parts of a STEP file as [`place`](crate::supplied::place) put it on the footprint,
    /// in the colours it has now. The same file always gives the same ids.
    ///
    /// Many manufacturers join a whole part into one gray solid. What stands on its faces, such
    /// as pins, pegs and posts, is listed on its own.
    ///
    /// # Errors
    /// When the model is not a STEP file, or does not read.
    pub fn of_supplied(model: &Model3d, footprint: &Footprint) -> Result<Vec<Part>, ModelError> {
        let model = super::identified(model)?;
        let ModelSource::Embedded { name, data } = &model.source else {
            return Err(ModelError::not_embedded());
        };
        let found = read_step(name, model.format, data)?;
        Ok(placed(&found, &[], &model, footprint))
    }

    /// Like [`of_supplied`], on a footprint that a library reader gave, by the holes its pads
    /// really have: slots, and holes beside the middle of their copper.
    ///
    /// # Errors
    /// As [`of_supplied`].
    pub fn of_supplied_on_board(model: &Model3d, board: &Board) -> Result<Vec<Part>, ModelError> {
        of_supplied(model, &crate::edit::outline(board))
    }

    /// The parts of a file where `model` puts them. `colors` go before the file's own, one for each
    /// part or none at all.
    pub(crate) fn placed(
        found: &[StepPart],
        colors: &[Option<Rgba>],
        model: &Model3d,
        footprint: &Footprint,
    ) -> Vec<Part> {
        let shapes = found.iter().enumerate().map(|(k, p)| {
            let triangles = super::where_put(model, &p.mesh);
            let color = colors.get(k).copied().flatten().or(p.color);
            (p.id.clone(), p.name.clone(), color, triangles)
        });
        describe(shapes.collect(), footprint)
    }

    /// Writes the colours of a spec into the STEP file that `found` was read from. Also returns the
    /// colour of each part that gets one.
    pub(crate) fn color_text(
        name: &str,
        bytes: &[u8],
        found: &[StepPart],
        colors: &BTreeMap<String, Color>,
    ) -> Result<(Vec<u8>, Vec<Option<Rgba>>), ModelError> {
        let ids: Vec<&str> = found.iter().map(|p| p.id.as_str()).collect();
        let wanted = resolve(colors, &ids)?;
        let chosen: Vec<_> = (found.iter().zip(&wanted))
            .filter_map(|(p, c)| Some((p, (*c)?)))
            .collect();
        let text = recolor(bytes, &chosen).map_err(|why| {
            ModelError::new(ModelReason::Look, format!("{name} takes no colours: {why}"))
        })?;
        Ok((text, wanted))
    }

    /// Reads the parts of a STEP file, which for a manufacturer's can take seconds.
    pub(crate) fn read_step(
        name: &str,
        format: ModelFormat,
        bytes: &[u8],
    ) -> Result<Vec<StepPart>, ModelError> {
        if format != ModelFormat::Step {
            return Err(ModelError::new(
                ModelReason::Look,
                format!("{name} is not a STEP file: only those have parts to colour"),
            ));
        }
        parts(bytes).map_err(|why| {
            let detail = format!("{name} does not read as a STEP model: {why}");
            ModelError::new(ModelReason::Unreadable, detail)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_key_gives_the_colour() {
        let hex = |s: &str| Color::Hex(s.into());
        let colors = BTreeMap::from([
            ("1*".to_owned(), hex("#ff0000")),
            ("1.2*".to_owned(), hex("#00ff00")),
            ("1.2".to_owned(), hex("#0000ff")),
        ]);
        let got = resolve(&colors, &["1", "1.1", "1.2", "1.21", "2"]).expect("resolves");
        let c = |v: [f32; 3]| Some([v[0], v[1], v[2], 1.0]);
        let (red, green, blue) = (c([1., 0., 0.]), c([0., 1., 0.]), c([0., 0., 1.]));
        assert_eq!(got, [red, red, blue, green, None]);

        let e = resolve(&colors, &["2", "3"]).expect_err("no such part");
        assert!(e.to_string().contains("2, 3"), "{e}");
        let bad = BTreeMap::from([("2".to_owned(), hex("grayish"))]);
        resolve(&bad, &["2"]).expect_err("no such colour");
    }
}
