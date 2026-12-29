//! A reel with a short length of its tape pulled out and loaded, as an inspection model.
//!
//! [`build_reel`] takes the dimensions of a reel and its tape and a [`Component`] of
//! [`crate::component`], from either source, and seats copies of it in the pockets the way the
//! caller says it is presented. The result is a packaging scene: it has no part in the STEP file,
//! the measurements or the inventory of the component, which stays as it was.
//!
//! What is drawn is the first loaded length once the empty leader is gone. The parts still on
//! the roll are not drawn one by one: the roll is a single ring of the wound length's size.
//!
//! # Frame
//!
//! The frame of the tape drawing: X along the tape, Y across it from its lower edge, Z = 0 on
//! top of the web and up out of the pockets. The reel hangs below the end of the tape that is
//! wound last, with its axle along Y. Lengths are integer nanometres in the input,
//! millimetres in the meshes.
//!
//! The reel's plastic is material slot [`REEL`], all of the tape [`TAPE`], the first contact of
//! every package [`FIRST_CONTACT`], a cover film [`FILM`], and the package's own slots count
//! from [`PACKAGE`] on.

mod check;
mod spool;
mod strip;
mod surface;

use ecad_model::Side;
use ecad_model::geometry::{Coord, Point, to_mm as mm};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::area::bounds;
use crate::component::{
    Appearance, Component, Error, Finish, Marking, NamedMesh, Nm3, Pose, Rule, Subject, View,
    Visibility, meshes,
};
use crate::solid::{Mesh, P3};
use crate::supplied::Turn;

/// Slot of all molded plastic of the reel.
pub const REEL: usize = 0;
/// Slot of the wound tape, its grooves, the return and the strip with its cavities.
pub const TAPE: usize = 1;
/// Slot of the first contact of every polarized package.
pub const FIRST_CONTACT: usize = 2;
/// Slot of the cover film.
pub const FILM: usize = 3;
/// Slot 0 of the package's own appearance; its other slots follow.
pub const PACKAGE: usize = 4;

/// A reel, by its drawing. Diameters and lengths in nanometres.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Reel {
    /// Diameter of the flanges.
    pub flange: Coord,
    /// Diameter of the hub that the tape is wound on.
    pub hub: Coord,
    /// Parts on a full reel.
    pub quantity: u32,
    /// Empty tape before the first part. It is off the reel in the model.
    pub leader: Coord,
    /// Empty tape after the last part.
    pub trailer: Coord,
    /// How far the wound tape reaches.
    pub winding: Winding,
    /// The molded details.
    pub details: Details,
}

/// How far the wound tape reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Winding {
    /// As far as the area of the remaining tape asks, wound without gaps or compression.
    Estimated,
    /// To this measured diameter.
    Diameter(Coord),
}

/// Where the molded details of a reel come from.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Details {
    /// [`Molding::illustration`]: what such a reel looks like, not what this one measures.
    Illustration,
    /// The caller's dimensions.
    Given(Molding),
}

/// The molded details of a reel. Lengths in nanometres.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Molding {
    /// Diameter of the spindle bore.
    pub bore: Coord,
    /// Drive keyways around the bore, up to 6. The first points away from the tape.
    pub keys: u32,
    /// Gap between the edge of the tape and each flange.
    pub clearance: Coord,
    /// Thickness of the flanges.
    pub thickness: Coord,
    /// Height of the rims around the flange and the hub.
    pub rim: Coord,
    /// Height of the ribs around the windows.
    pub rib: Coord,
    /// Windows in each flange, up to 8.
    pub windows: u32,
    /// Angle that each window spans, degrees.
    pub window: f64,
}

impl Molding {
    /// A typical reel of this size: a 13 mm bore with three keyways, and four slim spokes, or
    /// three broad webs from 250 mm on.
    pub fn illustration(flange: Coord, hub: Coord) -> Self {
        let large = flange >= 250_000_000;
        Self {
            bore: 13_000_000.min(hub / 25 * 7),
            keys: 3,
            clearance: 400_000,
            thickness: 1_400_000,
            rim: 800_000,
            rib: 650_000,
            windows: if large { 3 } else { 4 },
            window: if large { 93.0 } else { 78.0 },
        }
    }
}

/// An embossed carrier tape, by its drawing. Lengths in nanometres.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Tape {
    /// Width.
    pub width: Coord,
    /// Thickness of the material.
    pub gauge: Coord,
    /// Centre of pocket 0, from the lower edge and the X origin of the drawing.
    pub first_pocket: Point,
    /// From one pocket to the next.
    pub pocket_pitch: Coord,
    /// Inside of a pocket along X and Y, and its depth.
    pub cavity: Nm3,
    /// Tolerance of each of those, plus and minus.
    pub cavity_tolerance: Nm3,
    /// The sprocket holes.
    pub holes: Holes,
    /// Which way the pockets count.
    pub feed: Feed,
    /// A cover film to draw over the pockets.
    #[cfg_attr(feature = "serde", serde(default))]
    pub film: Option<Film>,
}

/// The row of sprocket holes. Lengths in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Holes {
    /// Which edge they are along.
    pub row: Row,
    /// From that edge to their centres.
    pub edge: Coord,
    /// X of the centre of one of them; the row goes on both ways.
    pub first: Coord,
    /// From one hole to the next, whatever the pitch of the pockets.
    pub pitch: Coord,
    /// Diameter.
    pub diameter: Coord,
}

/// An edge of the tape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Row {
    /// Y = 0.
    Lower,
    /// Y = the width of the tape.
    Upper,
}

/// The direction in which the pockets count. The tape itself travels the other way past a
/// pickup position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Feed {
    /// Pocket 1 is right of pocket 0.
    PositiveX,
    /// Pocket 1 is left of pocket 0.
    NegativeX,
}

impl Feed {
    fn sign(self) -> Coord {
        match self {
            Feed::PositiveX => 1,
            Feed::NegativeX => -1,
        }
    }

    /// Which way the tape travels past a pickup position.
    #[must_use]
    pub fn travel(self) -> Self {
        match self {
            Feed::PositiveX => Feed::NegativeX,
            Feed::NegativeX => Feed::PositiveX,
        }
    }
}

/// A cover film, centred on the pockets. Lengths in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Film {
    /// Width.
    pub width: Coord,
    /// Thickness.
    pub thickness: Coord,
}

/// The package that is on the tape.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    /// The component, from either source.
    pub component: &'a Component,
    /// How it looks. The finish of the first contact of a polarized one is
    /// [`Colors::first_contact`] here.
    pub appearance: &'a Appearance,
    /// Its marking. It is left out of parts that lie on it.
    pub marking: Option<&'a Marking>,
    /// The lowest and highest corner that any such package reaches, in its own frame: what has
    /// to fit the smallest cavity.
    pub envelope: [Nm3; 2],
    /// Whether it matters which end pin 1 is on, as for all but parts such as resistors and ceramic
    /// capacitors. The first contact then has [`Colors::first_contact`], and a supplied model that
    /// fits either way around is refused.
    pub polarized: bool,
}

/// How the parts lie in the pockets, seen from above the open tape, as a drawing or an inspection says.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Presentation {
    /// The side of the package that is up. A package with its bottom up is turned 180° about X first.
    pub up: Side,
    /// Degrees counter-clockwise, after that.
    pub rotation: f64,
}

/// How much tape to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Sample {
    /// Loaded pockets outside the roll.
    pub pockets: u32,
    /// Refuse more pockets than this.
    pub max_pockets: u32,
    /// Refuse more sprocket holes than this.
    pub max_holes: u32,
}

/// Most pockets and sprocket holes of a [`Sample`] unless the caller says otherwise: a strip that
/// is quick to draw and longer than any flange needs.
const DEFAULT_POCKETS: u32 = 80;
const DEFAULT_HOLES: u32 = 192;

impl Sample {
    /// This many pockets, with limits of 80 pockets and 192 holes.
    pub fn new(pockets: u32) -> Self {
        Self {
            pockets,
            max_pockets: DEFAULT_POCKETS,
            max_holes: DEFAULT_HOLES,
        }
    }

    /// Enough to see parts well outside the flanges: three quarters of their diameter, or every
    /// part when there are fewer.
    ///
    /// Fewer again where [`build_reel`] would refuse that many: within the limits of
    /// [`Sample::new`], and with some tape left on the roll. For a reel and tape that do not
    /// suit each other at all, `build_reel` says why.
    pub fn readable(reel: &Reel, tape: &Tape) -> Self {
        let length = reel.flange.clamp(0, crate::component::MAX_COORDINATE) * 3 / 4;
        let count = length
            .unsigned_abs()
            .div_ceil(tape.pocket_pitch.max(1).unsigned_abs());
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        let wanted = count.min(reel.quantity).min(DEFAULT_POCKETS);
        let drawable = |n: &u32| {
            strip::layout(tape, &Self::new(*n))
                .and_then(|l| check::winding(reel, tape, l.end - l.start))
                .is_ok()
        };
        // The layout takes only the numbers of a tape that is checked.
        let fits = (check::tape(tape).ok()).and_then(|()| (1..=wanted).rev().find(drawable));
        Self::new(fits.unwrap_or(wanted))
    }
}

/// The two colours of the packaging, and that of the first contacts. sRGB, 8 bits a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Colors {
    /// All plastic of the reel.
    pub reel: [u8; 3],
    /// All of the tape.
    pub tape: [u8; 3],
    /// The first contact of every package.
    pub first_contact: [u8; 3],
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            reel: [0x3E, 0xB2, 0xF2],
            tape: [0x44, 0x4E, 0x5A],
            first_contact: [0xFF, 0xB8, 0x2B],
        }
    }
}

impl Colors {
    fn finish(self, slot: usize) -> Finish {
        let color = match slot {
            REEL => self.reel,
            TAPE => self.tape,
            FIRST_CONTACT => self.first_contact,
            _ => {
                return Finish {
                    slot,
                    color: [0.85, 0.9, 0.95, 0.35],
                };
            }
        };
        let [r, g, b] = color.map(|v| f32::from(v) / 255.0);
        Finish {
            slot,
            color: [r, g, b, 1.0],
        }
    }
}

/// What a group of meshes is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Group {
    /// The molded reel.
    Reel,
    /// The tape still wound on it.
    Winding,
    /// The strip pulled out and its bend onto the roll.
    Tape,
    /// The cover film.
    Film,
    /// The package in this pocket.
    Package(u32),
}

/// A pocket that is drawn and the package in it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Pocket {
    /// Its centre on the tape.
    pub center: Point,
    /// Where the package went from its own frame.
    pub pose: Pose,
    /// Centre of the package's first contact on the tape, rounded to a nanometre.
    pub first_contact: Point,
}

/// A reel with loaded tape.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The meshes, by what they are: the reel, the winding, the tape, the film and the package
    /// of each pocket in order.
    pub groups: Vec<(Group, Vec<NamedMesh>)>,
    /// The pockets that are drawn, from pocket 0.
    pub pockets: Vec<Pocket>,
    /// Ends of the straight strip along X.
    pub strip: [Coord; 2],
    /// Diameter of the wound tape, rounded to a nanometre.
    pub winding: Coord,
    /// Whether that diameter is the estimate rather than a measured one.
    pub estimated: bool,
    /// Whether the molded details are an illustration rather than dimensions of the reel.
    pub illustrated: bool,
    /// Lowest and highest corner of the bounding box, millimetres.
    pub bounds: [P3; 2],
}

impl Loaded {
    /// Changes the colours without touching geometry, slots or anything else of the packages.
    pub fn set_colors(&mut self, colors: Colors) {
        for m in self.groups.iter_mut().flat_map(|(_, meshes)| meshes) {
            if m.finish.slot <= FIRST_CONTACT {
                m.finish = colors.finish(m.finish.slot);
            }
        }
    }

    /// Every mesh in order, as [`crate::component::glb`] takes them.
    pub fn view(&self) -> View {
        View {
            meshes: (self.groups.iter())
                .flat_map(|(_, meshes)| meshes.iter().cloned())
                .collect(),
            bounds: self.bounds,
        }
    }
}

/// Draws a reel and the first pockets of its tape, loaded.
///
/// Every package is seated on the floor of its cavity with its origin on the centre of the
/// pocket. It is never scaled.
///
/// # Errors
/// When a dimension is not positive or does not suit the others, the tape does not fit the
/// reel, the rotation is not a number, the package's envelope does not fit the smallest cavity,
/// a supplied model does not pass [`crate::component::Supplied::check`], or the sample is over
/// its limits.
pub fn build_reel(
    reel: &Reel,
    tape: &Tape,
    package: &Package<'_>,
    presentation: &Presentation,
    sample: &Sample,
) -> Result<Loaded, Error> {
    let Presentation { up, rotation } = *presentation;
    if !rotation.is_finite() {
        let detail = "the rotation is not a number";
        return Err(Error::new(Rule::Range, Subject::Package, detail));
    }
    let flipped = up == Side::Bottom;
    let molding = match &reel.details {
        Details::Illustration => Molding::illustration(reel.flange, reel.hub),
        Details::Given(m) => m.clone(),
    };
    check::reel(reel, &molding)?;
    check::tape(tape)?;
    let layout = strip::layout(tape, sample)?;
    if sample.pockets > reel.quantity {
        let detail = format!("{} pockets of a reel of {}", sample.pockets, reel.quantity);
        return Err(Error::new(Rule::Count, Subject::Tape, detail));
    }
    let winding = check::winding(reel, tape, layout.end - layout.start)?;

    let turn = Turn::new([if flipped { 180.0 } else { 0.0 }, 0.0, rotation]);
    if let Component::Supplied(s) = package.component {
        s.check(package.polarized)?;
    }
    check::clearance(package, tape, &turn)?;
    let local = local(package, flipped)?;
    let triangles: usize = local.meshes.iter().map(|m| m.mesh.indices.len() / 3).sum();
    if triangles.saturating_mul(sample.pockets as usize) > crate::component::MAX_TRIANGLES {
        let detail = format!("{} packages of {triangles} triangles", sample.pockets);
        return Err(Error::new(Rule::Count, Subject::Package, detail));
    }

    let colors = Colors::default();
    let end = mm(match tape.feed {
        Feed::PositiveX => layout.end,
        Feed::NegativeX => layout.start,
    });
    let layer = mm(tape.cavity[2] + tape.gauge);
    let axle = [end, mm(tape.width) / 2.0, -winding - layer];
    let mut groups = vec![
        (
            Group::Reel,
            spool::reel(reel, &molding, tape.width, axle, colors),
        ),
        (
            Group::Winding,
            spool::winding(reel.hub, tape.width, winding, axle, colors),
        ),
        (
            Group::Tape,
            strip::tape(tape, &layout, winding, axle, colors)?,
        ),
    ];
    if let Some(film) = tape.film {
        groups.push((Group::Film, strip::film(tape, film, &layout, colors)));
    }

    // Turned over, the top of the package is what lies on the floor.
    let [lo, hi] = package.component.bounds();
    let height = if flipped { hi[2] } else { -lo[2] } - mm(tape.cavity[2]);
    let first = package
        .component
        .first_contact()
        .ok_or_else(|| Error::new(Rule::Missing, Subject::Package, "there is no first contact"))?;
    let first = turn.apply([mm(first.center.x), mm(first.center.y), 0.0]);
    let mut pockets = Vec::with_capacity(layout.centers.len());
    for (i, center) in (0..).zip(&layout.centers) {
        let offset = [mm(center.x), mm(center.y), height];
        let placed = |m: &NamedMesh| place(m, i, &turn, offset);
        groups.push((Group::Package(i), local.meshes.iter().map(placed).collect()));
        pockets.push(Pocket {
            center: *center,
            pose: Pose {
                rotation: [if flipped { 180.0 } else { 0.0 }, 0.0, rotation],
                offset,
            },
            first_contact: Point::from_mm(offset[0] + first[0], offset[1] + first[1]),
        });
    }
    let bounds = bounds(groups.iter().flat_map(|(_, m)| m).flat_map(|m| m.bounds));
    Ok(Loaded {
        groups,
        pockets,
        strip: [layout.start, layout.end],
        winding: ecad_model::geometry::mm(2.0 * winding),
        estimated: reel.winding == Winding::Estimated,
        illustrated: reel.details == Details::Illustration,
        bounds,
    })
}

/// The package in its own frame with the slots it has here.
fn local(package: &Package<'_>, flipped: bool) -> Result<View, Error> {
    let look = Appearance {
        first_contact: None,
        ..*package.appearance
    };
    let mut view = meshes(package.component, &look, Visibility::default())?;
    if let Some(marking) = package.marking.filter(|_| !flipped) {
        view = view.with(marking);
    }
    let first = package.component.first_contact().map(|c| &c.id);
    let first = first.filter(|_| package.polarized);
    for m in &mut view.meshes {
        if m.contact.is_some() && m.contact.as_ref() == first {
            m.finish = Colors::default().finish(FIRST_CONTACT);
        } else {
            m.finish.slot = m.finish.slot.saturating_add(PACKAGE);
        }
    }
    Ok(view)
}

/// A mesh of the package in a pocket.
fn place(m: &NamedMesh, pocket: u32, turn: &Turn, offset: P3) -> NamedMesh {
    let single = |p: P3| p.map(|v| v as f32);
    let moved = |p: P3| {
        let p = turn.apply(p);
        [0, 1, 2].map(|k| p[k] + offset[k])
    };
    let mesh = Mesh {
        positions: (m.mesh.positions.iter())
            .map(|p| single(moved(p.map(f64::from))))
            .collect(),
        normals: (m.mesh.normals.iter())
            .map(|n| single(turn.apply(n.map(f64::from))))
            .collect(),
        indices: m.mesh.indices.clone(),
    };
    let bounds = bounds(mesh.positions.iter().map(|p| p.map(f64::from)));
    // Every field by its name: `..m.clone()` would copy the mesh to drop it.
    NamedMesh {
        name: format!("pocket-{pocket}-{}", m.name),
        role: m.role,
        contact: m.contact.clone(),
        finish: m.finish,
        material: m.material,
        plating: m.plating,
        mesh,
        bounds,
    }
}
