//! Turns a triangle model (VRML, STL) into a STEP file, for programs that take no other.
//!
//! Such a model is seldom closed, so each connected piece of it becomes an open shell of flat
//! faces: a surface model, not a solid. Triangles in one plane become one face, which makes the
//! file a fraction of the size.

use std::collections::{HashMap, HashSet};

use ecad_model::Diagnostic;
use ecad_model::board::{Model3d, ModelFormat, ModelSource};
use pcb_scene3d::archive::{is_packed, unpack};
use pcb_scene3d::gzip::MAX_INFLATED;
use pcb_scene3d::loaders::read_bytes;
use pcb_scene3d::mesh::Mesh;

use crate::component::ecad::shown;
use crate::export::step::{self, StepInfo};
use crate::model::Model;
use crate::solid::{Material, P3, Rgba, Solid, cross, dot, scale, sub};
#[cfg(feature = "step")]
use crate::supplied::converted;
use crate::supplied::{ModelError, ModelReason, known, plain_name};

/// How far a corner may lie off the plane of its face, mm: the rounding of the coordinates.
const FLAT: f64 = 5e-6;
/// Area below which a triangle has no direction, mm2.
const NO_AREA: f64 = 1e-9;

/// A STEP model without its compression, which not every program reads in a library.
fn plain(model: &Model3d) -> Result<Model3d, ModelError> {
    let mut out = model.clone();
    if let ModelSource::Embedded { name, data } = &mut out.source {
        if is_packed(data) {
            let step = unpack(data, MAX_INFLATED).map_err(|why| {
                let detail = format!("{name} is not a STEP model: {why}");
                ModelError::new(ModelReason::Unreadable, detail)
            })?;
            *data = step.into();
        }
        // The bytes may already be plain even if the name says otherwise.
        let plain = plain_name(name);
        if plain != name.as_str() {
            *name = plain.into_owned();
        }
    }
    Ok(out)
}

/// A model whose entry does not say its format, unpacked and with the format that its contents tell.
fn of_known_format(model: &Model3d) -> Option<Model3d> {
    let ModelSource::Embedded { name, data } = &model.source else {
        return None;
    };
    if model.format != ModelFormat::Unknown {
        return None;
    }
    let data = unpack(data, MAX_INFLATED).ok()?;
    let (name, format) = known(name, &data);
    Some(Model3d {
        source: ModelSource::Embedded {
            name,
            data: data.into(),
        },
        format,
        ..model.clone()
    })
}

/// The model as an embedded STEP file with its place and colours. A model that is a STEP file
/// stays as it is, unpacked when it was compressed, and one that is an IGES file keeps its exact surfaces (feature `step`).
///
/// VRML and STL files hold triangles only, so the STEP file has their flat faces as surfaces and
/// no solids: it shows the part, but has no volume to measure.
///
/// The notes say what an IGES file was made of and what it lost, as [`ModelFile::notes`] does.
///
/// [`ModelFile::notes`]: crate::supplied::ModelFile::notes
///
/// # Errors
/// When the model is not embedded, or does not read as an IGES, VRML or STL model, or does not unpack.
pub fn to_step(model: &Model3d) -> Result<(Model3d, Vec<Diagnostic>), ModelError> {
    let known = of_known_format(model);
    let model = known.as_ref().unwrap_or(model);
    if model.format == ModelFormat::Step {
        return Ok((plain(model)?, Vec::new()));
    }
    let ModelSource::Embedded { name, data } = &model.source else {
        return Err(ModelError::not_embedded());
    };
    let plain = plain_name(name);
    let stem = plain
        .rsplit_once('.')
        .map_or(plain.as_ref(), |(stem, _)| stem);
    let made = |step: String| Model3d {
        source: ModelSource::Embedded {
            name: format!("{stem}.step"),
            data: step.into_bytes().into(),
        },
        format: ModelFormat::Step,
        ..model.clone()
    };
    #[cfg(feature = "step")]
    if model.format == ModelFormat::Iges {
        let (step, notes) = converted(name, data).map_err(|why| {
            let detail = format!("{name} is not an IGES model: {why}");
            ModelError::new(ModelReason::Unreadable, detail)
        })?;
        return Ok((made(step), notes));
    }
    let read = read_bytes(data, model.format).map_err(|why| {
        let detail = format!("{name} is not a VRML or STL model: {why}");
        ModelError::new(ModelReason::Unreadable, detail)
    })?;
    let solids: Vec<Solid> = (read.meshes.iter().enumerate())
        .map(|(i, mesh)| {
            let material = read.materials.get(mesh.material);
            let color = material.map_or([0.7, 0.7, 0.7, 1.0], shown);
            let name = if mesh.name.is_empty() {
                format!("part_{}", i + 1)
            } else {
                mesh.name.clone()
            };
            sheet(name, color, mesh)
        })
        .filter(|s| !s.faces.is_empty())
        .collect();
    if solids.is_empty() {
        return Err(ModelError::new(
            ModelReason::Geometry,
            format!("{name} has no surface"),
        ));
    }
    let info = StepInfo {
        name: stem.to_owned(),
        ..StepInfo::default()
    };
    // A finish stays with its colour.
    let finish_of = |color: Rgba| {
        let key = color.map(f32::to_bits);
        let same = read
            .materials
            .iter()
            .filter(|m| shown(m).map(f32::to_bits) == key);
        let mut finishes = same.filter_map(|m| pcb_scene3d::refine::finish(&m.name));
        finishes.next().map_or("", |f| f.id)
    };
    let text = step::write_named(
        &Model {
            solids,
            markings: Vec::new(),
        },
        &info,
        finish_of,
    );
    Ok((made(text), Vec::new()))
}

/// A mesh as a surface with its flat faces whole.
fn sheet(name: String, color: Rgba, mesh: &Mesh) -> Solid {
    let (vertices, triangles) = welded(mesh);
    let mut faces = Vec::new();
    let mut holes = Vec::new();
    for region in regions(&vertices, &triangles) {
        if let Some((outline, inner)) = outlines(&vertices, &triangles, &region) {
            faces.push(outline);
            holes.push(inner);
        } else {
            for t in region {
                faces.push(triangles[t].to_vec());
                holes.push(Vec::new());
            }
        }
    }
    Solid {
        name,
        color,
        material: Material::Body,
        plating: None,
        vertices,
        faces,
        holes,
        sheet: true,
        exact: None,
        curves: Vec::new(),
        blends: Vec::new(),
    }
}

/// The triangles over shared corners, without those that have no area or are there twice, as the
/// back of a two-sided face is. Where more than two meet in an edge, or two that face opposite ways,
/// the later one gets corners of its own: an edge of a STEP shell has a face on each side.
fn welded(mesh: &Mesh) -> (Vec<P3>, Vec<[u32; 3]>) {
    let mut vertices: Vec<P3> = Vec::new();
    let mut known: HashMap<[u32; 3], u32> = HashMap::new();
    let mut index = Vec::with_capacity(mesh.positions.len());
    for p in &mesh.positions {
        // Adding 0 makes one zero of both.
        let next = vertices.len() as u32;
        let at = *known.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(next);
        if at == next {
            vertices.push(p.map(f64::from));
        }
        index.push(at);
    }
    let mut seen = HashSet::new();
    let mut sides = HashSet::new();
    let mut triangles = Vec::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let mut t = t.map(|i| index[i as usize]);
        let mut key = t;
        key.sort_unstable();
        if !seen.insert(key) || length(normal(&vertices, t)) < 2.0 * NO_AREA {
            continue;
        }
        if edges(t).iter().any(|e| sides.contains(e)) {
            t = t.map(|v| {
                vertices.push(vertices[v as usize]);
                vertices.len() as u32 - 1
            });
        }
        sides.extend(edges(t));
        triangles.push(t);
    }
    (vertices, triangles)
}

fn edges([a, b, c]: [u32; 3]) -> [(u32, u32); 3] {
    [(a, b), (b, c), (c, a)]
}

/// Across the triangle, twice its area long.
fn normal(vertices: &[P3], t: [u32; 3]) -> P3 {
    let [a, b, c] = t.map(|v| vertices[v as usize]);
    cross(sub(b, a), sub(c, a))
}

fn length(v: P3) -> f64 {
    dot(v, v).sqrt()
}

/// Groups of triangles that hang together in one plane.
fn regions(vertices: &[P3], triangles: &[[u32; 3]]) -> Vec<Vec<usize>> {
    let left: HashMap<(u32, u32), usize> = (triangles.iter().enumerate())
        .flat_map(|(i, t)| edges(*t).map(|e| (e, i)))
        .collect();
    let mut taken = vec![false; triangles.len()];
    let mut out = Vec::new();
    for first in 0..triangles.len() {
        if taken[first] {
            continue;
        }
        taken[first] = true;
        let n = normal(vertices, triangles[first]);
        let n = scale(n, 1.0 / length(n));
        let from = vertices[triangles[first][0] as usize];
        let mut region = vec![first];
        let mut next = 0;
        while let Some(&t) = region.get(next) {
            next += 1;
            for (a, b) in edges(triangles[t]) {
                let Some(&other) = left.get(&(b, a)) else {
                    continue;
                };
                let flat = |v: u32| dot(sub(vertices[v as usize], from), n).abs() <= FLAT;
                if !taken[other]
                    && triangles[other].into_iter().all(flat)
                    && dot(normal(vertices, triangles[other]), n) > 0.0
                {
                    taken[other] = true;
                    region.push(other);
                }
            }
        }
        out.push(region);
    }
    out
}

/// The outline of a region and those of the holes in it; `None` where it touches itself in a
/// corner, which leaves more than one way around.
fn outlines(
    vertices: &[P3],
    triangles: &[[u32; 3]],
    region: &[usize],
) -> Option<(Vec<u32>, Vec<Vec<u32>>)> {
    let sides: Vec<(u32, u32)> = region.iter().flat_map(|t| edges(triangles[*t])).collect();
    let own: HashSet<(u32, u32)> = sides.iter().copied().collect();
    let border: Vec<(u32, u32)> = (sides.into_iter())
        .filter(|(a, b)| !own.contains(&(*b, *a)))
        .collect();
    let mut next: HashMap<u32, u32> = border.iter().copied().collect();
    if next.len() < border.len() {
        return None;
    }
    let n = normal(vertices, triangles[*region.first()?]);
    let mut outer = None;
    let mut holes = Vec::new();
    for (start, _) in border {
        let mut v = start;
        let mut outline = Vec::new();
        while let Some(b) = next.remove(&v) {
            outline.push(v);
            v = b;
        }
        if outline.is_empty() {
            continue;
        }
        let origin = vertices[start as usize];
        let area: f64 = (outline.iter().zip(outline.iter().cycle().skip(1)))
            .map(|(a, b)| {
                let [a, b] = [a, b].map(|v| sub(vertices[*v as usize], origin));
                dot(cross(a, b), n)
            })
            .sum();
        if area <= 0.0 {
            holes.push(outline);
        } else if outer.replace(outline).is_some() {
            return None;
        }
    }
    Some((outer?, holes))
}
