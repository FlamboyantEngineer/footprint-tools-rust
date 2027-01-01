//! The elements of a generated package one by one, for simulation: the encapsulant, the die, the
//! lead frame, every lead and every ball, each a closed solid that says what it is, to be given a
//! material and a mesh.
//!
//! ```
//! use std::collections::BTreeMap;
//! use footprint_tools::elements::{self, Kind};
//! use footprint_tools::{Pick, Spec, export, generate};
//!
//! let spec = Spec::from_toml("jedec = 'QFN-32-5x5-0.5'\n[inside]\ndie = [2.4, 2.4]")?;
//! let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
//! let elements = elements::of(&made);
//! for e in &elements {
//!     let conductivity = match e.kind {
//!         Kind::Die => 148.0, // W/(m K)
//!         Kind::Resistive => 5.0,
//!         Kind::Quartz => 8.0,
//!         Kind::Pellet => 50.0,
//!         Kind::Frame | Kind::Pad | Kind::Lead | Kind::Ball | Kind::Metal => 260.0,
//!         Kind::Substrate | Kind::Insulator | Kind::Encapsulant | Kind::Housing => 0.9,
//!     };
//!     let (vertices, triangles) = e.surface(); // watertight, in millimetres
//!     assert!(conductivity > 0.0 && !vertices.is_empty() && !triangles.is_empty());
//! }
//! // Or one STEP file, whose solids have the ids of the elements.
//! let step = export::step::write(&elements::model(&elements), &Default::default());
//! assert!(step.contains("'encapsulant'") && step.contains("'lead_7'"));
//! # Ok::<(), footprint_tools::Error>(())
//! ```

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Generated;
use crate::boolean::join;
use crate::inside;
use crate::model::Model;
use crate::package::BodyKind;
use crate::solid::{Material, P3, Solid};

mod volume;
mod wettable;

pub use volume::volumes;
pub use wettable::{Facing, Finish, Flanks, Reach, Surface, SurfaceClass, wettable};

/// What an element is. The order is that of [`of`]. As data it is its [`name`](Self::name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The semiconductor die.
    Die,
    /// The film of a chip resistor, on its ceramic.
    Resistive,
    /// The plate of a crystal or an oscillator.
    Quartz,
    /// The pellet of a tantalum capacitor.
    Pellet,
    /// The lead frame but for the leads: the paddle and its tie bars, or the metal flange that the
    /// die lies on, and the mounts of a crystal.
    Frame,
    /// The exposed pad.
    Pad,
    /// A lead or termination, with what continues it inside the package.
    Lead,
    /// A solder ball.
    Ball,
    /// Other metal of the body, such as a can or a lid.
    Metal,
    /// The laminate or the ceramic board under the die of a grid array.
    Substrate,
    /// The ceramic or the glass around a lead in the wall of a metal case.
    Insulator,
    /// Mold compound around a die.
    Encapsulant,
    /// Any other body: ceramic, the plastic of a connector, glass.
    Housing,
}

impl Kind {
    /// All of them, in their order.
    pub const ALL: [Self; 13] = [
        Self::Die,
        Self::Resistive,
        Self::Quartz,
        Self::Pellet,
        Self::Frame,
        Self::Pad,
        Self::Lead,
        Self::Ball,
        Self::Metal,
        Self::Substrate,
        Self::Insulator,
        Self::Encapsulant,
        Self::Housing,
    ];

    /// The word for it that starts the [`id`](Element::id) of an element, as `encapsulant`: the key of a
    /// table of materials.
    pub fn name(self) -> &'static str {
        match self {
            Self::Die => "die",
            Self::Resistive => "resistive",
            Self::Quartz => "quartz",
            Self::Pellet => "pellet",
            Self::Frame => "frame",
            Self::Pad => "pad",
            Self::Lead => "lead",
            Self::Ball => "ball",
            Self::Metal => "metal",
            Self::Substrate => "substrate",
            Self::Insulator => "insulator",
            Self::Encapsulant => "encapsulant",
            Self::Housing => "housing",
        }
    }
}

/// One closed solid of a package.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// A name of its own in the package, the same each time it is generated: `die`, `encapsulant`,
    /// `lead_3`, and `lead_3_2` for a second one with that number.
    pub id: String,
    /// What it is.
    pub kind: Kind,
    /// The number of the pin that it belongs to. Those with the same number are one conductor.
    pub pin: Option<String>,
    /// Its geometry, in millimetres and the place it has on the footprint. Its name is the
    /// [`id`](Self::id).
    pub solid: Solid,
}

impl Element {
    /// Its surface as vertices and triangles that share them, counter-clockwise seen from outside.
    /// It is watertight: every edge has a triangle on both sides.
    pub fn surface(&self) -> (Vec<P3>, Vec<[u32; 3]>) {
        let faces = 0..self.solid.faces.len();
        let triangles = faces.flat_map(|i| self.solid.face_triangles(i));
        (self.solid.vertices.clone(), triangles.collect())
    }
}

impl Generated {
    /// Whether a body is what a lamp stands in or on, and not the resin over its die.
    fn is_housing(&self, name: &str) -> bool {
        let opening = self.model.solids.iter().any(|s| s.name == "window");
        name == "base" || opening && (name == "body" || name.starts_with("wall_"))
    }
}

/// The elements of a package. Markings, which have no thickness of their own, are left out.
///
/// With the lead frame of [`Spec::inside`](crate::Spec::inside) no two of them share space: the
/// encapsulant is hollow where the die and the metal are, and touches them all around.
///
/// With the die alone, or nothing inside, the leads reach into the body. There the element that is first
/// in the list has the volume: cut each by those before it, or give a cell to the first that holds it.
pub fn of(made: &Generated) -> Vec<Element> {
    let pad = made.package.pins.iter().find(|p| p.id == "EP");
    let pad = pad.and_then(|p| Some((p.lands.first()?.number.as_str(), p.leads.as_slice())));
    // A lead can have the number of the pad, whose middle it does not reach.
    let is_pad = |s: &Solid, n: &str| {
        pad.is_some_and(|(number, own)| {
            let others = || made.package.leads().filter(|(of, _)| *of == number).count();
            number == n && (others() == own.len() || own.iter().any(|l| wettable::reaches(s, l)))
        })
    };
    let body = &made.package.body;
    let molded = match body.kind {
        BodyKind::Molded { .. } | BodyKind::Capped { .. } | BodyKind::Bga { .. } => true,
        BodyKind::Chip { .. } | BodyKind::Ceramic { .. } | BodyKind::Covered { .. } => false,
        // The halves of a ceramic case, or one with a lid.
        BodyKind::Parts if body.parts.iter().any(|p| ["seam", "lid"].contains(&p.name)) => false,
        BodyKind::Parts => {
            inside::on_flange(body)
                || made
                    .model
                    .solids
                    .iter()
                    .any(|s| s.name == inside::DIE || s.name == inside::PELLET)
        }
    };
    let kept = |s: &&Solid| !s.sheet && s.material != Material::Marking;
    // A substrate and its solder mask are one element: a mesh of such thin layers has no use.
    let layered = matches!(body.kind, BodyKind::Covered { .. });
    let layers = |s: &&Solid| layered && s.material == Material::Substrate;
    let board: Vec<&Solid> = made.model.solids.iter().filter(layers).collect();
    let board = join(&board);
    let rest = |s: &&Solid| board.is_none() || !layers(s);
    let solids = (board.iter()).chain(made.model.solids.iter().filter(kept).filter(rest));
    let balls = made.balls();
    let mut elements: Vec<Element> = solids
        .map(|s| {
            let pin = s.name.strip_prefix("pin_");
            let kind = match (pin, s.material) {
                (Some(n), _) if balls.contains(n) => Kind::Ball,
                (Some(n), Material::Metal) if is_pad(s, n) => Kind::Pad,
                (Some(_), _) => Kind::Lead,
                (None, _) if s.name == inside::DIE => Kind::Die,
                (None, _) if s.name == inside::RESISTIVE => Kind::Resistive,
                (None, _) if s.name == inside::QUARTZ => Kind::Quartz,
                (None, _) if s.name == inside::PELLET => Kind::Pellet,
                (None, _) if s.name == inside::INSULATOR => Kind::Insulator,
                (None, Material::Metal) if inside::NAMES.contains(&s.name.as_str()) => Kind::Frame,
                (None, Material::Metal) if molded && s.name == "flange" => Kind::Frame,
                (None, Material::Metal) => Kind::Metal,
                (None, Material::Substrate) => Kind::Substrate,
                (None, Material::Body) if made.is_housing(&s.name) => Kind::Housing,
                (None, Material::Body | Material::Marking) if molded => Kind::Encapsulant,
                (None, Material::Body | Material::Marking) => Kind::Housing,
            };
            Element {
                id: String::new(),
                kind,
                pin: pin.map(str::to_owned),
                solid: s.clone(),
            }
        })
        .collect();
    elements.sort_by_key(|e| match e.kind {
        // Metal does not overlap other metal, and stays in the order of the model.
        Kind::Pad | Kind::Lead | Kind::Ball | Kind::Metal => Kind::Frame,
        other => other,
    });
    let mut used = BTreeSet::new();
    for e in &mut elements {
        let name = e.kind.name();
        let first = (e.pin.as_ref()).map_or_else(|| name.to_owned(), |n| format!("{name}_{n}"));
        let mut id = first.clone();
        let mut n = 1;
        while !used.insert(id.clone()) {
            n += 1;
            id = format!("{first}_{n}");
        }
        e.solid.name.clone_from(&id);
        e.id = id;
    }
    elements
}

/// A model of some elements, for [`crate::export`]. The STEP file has a solid for each, named by
/// its id, in this order; some meshers read only the order.
pub fn model(elements: &[Element]) -> Model {
    Model {
        solids: elements.iter().map(|e| e.solid.clone()).collect(),
        markings: Vec::new(),
    }
}
