//! Exact volumes and areas of blocks and balls.

use std::f64::consts::PI;

use ecad_model::geometry::to_mm;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::check::{Touch, primitives, strangers, touches};
use super::{Error, Piece, Primitive, Role, Rule, Shape, Subject};

/// A face of a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Face {
    /// Towards −X.
    XMinus,
    /// Towards +X.
    XPlus,
    /// Towards −Y.
    YMinus,
    /// Towards +Y.
    YPlus,
    /// Towards the board.
    Bottom,
    /// Away from the board.
    Top,
    /// The whole surface of a ball.
    Sphere,
}

/// The faces of a block, in the order of the reports.
const FACES: [Face; 6] = [
    Face::XMinus,
    Face::XPlus,
    Face::YMinus,
    Face::YPlus,
    Face::Bottom,
    Face::Top,
];

/// Areas of one face, mm².
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct FaceReport {
    /// Which face.
    pub face: Face,
    /// The whole face.
    pub gross: f64,
    /// Against solids of the same contact, or of the body for a part of the body.
    pub joined: f64,
    /// Between a contact and the body.
    pub covered: f64,
    /// What is left.
    pub exposed: f64,
}

/// Measurements of one solid.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct SolidReport {
    /// Name of the solid.
    pub name: String,
    /// What it is.
    pub role: Role,
    /// Its contact.
    pub contact: Option<String>,
    /// Volume, mm³.
    pub volume: f64,
    /// Shortest edge or radius, µm.
    pub min_feature: f64,
    /// Area of all faces, mm².
    pub gross: f64,
    /// Area that touches nothing, mm².
    pub exposed: f64,
    /// The faces: −X, +X, −Y, +Y, bottom and top of a block, or the one of a ball.
    pub faces: Vec<FaceReport>,
}

impl SolidReport {
    /// As [`Primitive::piece`].
    pub fn piece(&self) -> Option<Piece> {
        Piece::of(&self.name, self.role, self.contact.as_deref())
    }
}

/// Measures solids that may touch but not intersect, in their order. What two of them share is
/// taken off the exposed area of both. Lengths are compared and multiplied as integers; a ball
/// that touches something in one point covers nothing of it.
///
/// # Errors
/// When there are none or more than [`super::MAX_SOLIDS`], one has no valid name, contact,
/// shape or position, two intersect, or two contacts share a face.
pub fn measure(solids: &[Primitive]) -> Result<Vec<SolidReport>, Error> {
    primitives(solids)?;
    // Joined and covered area of every face, nm².
    let mut shared = vec![[[0_i128; 2]; 6]; solids.len()];
    for (i, j, touch) in touches(solids)? {
        let Touch::Face {
            first,
            second,
            area,
        } = touch
        else {
            continue;
        };
        let (a, b) = (&solids[i], &solids[j]);
        if strangers(a, b) {
            let face = |s: &Primitive, k: usize| Subject::Face {
                solid: s.name.clone(),
                face: FACES[k],
            };
            return Err(
                Error::new(Rule::Short, face(a, first), "two contacts share a face")
                    .with(face(b, second)),
            );
        }
        let kind = usize::from(a.contact != b.contact);
        shared[i][first][kind] += area;
        shared[j][second][kind] += area;
    }
    Ok((solids.iter().zip(shared))
        .map(|(s, shared)| report(s, &shared))
        .collect())
}

fn report(s: &Primitive, shared: &[[i128; 2]; 6]) -> SolidReport {
    let (volume, min_feature, faces) = match s.shape {
        Shape::Block { min, max } => {
            let edges: [i128; 3] = std::array::from_fn(|k| i128::from(max[k] - min[k]));
            let faces: Vec<FaceReport> = (FACES.into_iter().zip(shared).enumerate())
                .map(|(i, (face, &[joined, covered]))| {
                    let gross = edges[(i / 2 + 1) % 3] * edges[(i / 2 + 2) % 3];
                    let mm2 = |v: i128| v as f64 / 1e12;
                    FaceReport {
                        face,
                        gross: mm2(gross),
                        joined: mm2(joined),
                        covered: mm2(covered),
                        exposed: mm2(gross - joined - covered),
                    }
                })
                .collect();
            let shortest = edges[0].min(edges[1]).min(edges[2]);
            (
                edges.iter().product::<i128>() as f64 / 1e18,
                shortest as f64 / 1e3,
                faces,
            )
        }
        Shape::Sphere { radius, .. } => {
            let r = to_mm(radius);
            let gross = 4.0 * PI * r * r;
            let face = FaceReport {
                face: Face::Sphere,
                gross,
                joined: 0.0,
                covered: 0.0,
                exposed: gross,
            };
            (gross * r / 3.0, r * 1e3, vec![face])
        }
    };
    SolidReport {
        name: s.name.clone(),
        role: s.role,
        contact: s.contact.clone(),
        volume,
        min_feature,
        gross: faces.iter().map(|f| f.gross).sum(),
        exposed: faces.iter().map(|f| f.exposed).sum(),
        faces,
    }
}
