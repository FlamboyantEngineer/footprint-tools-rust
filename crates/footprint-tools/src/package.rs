//! A package resolved for one pick of the dimension table: lands for the footprint and
//! abstract leads and body for the 3D model.

use serde::{Deserialize, Serialize};

use crate::area::bounds;
use crate::boolean::common_area;
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Material, Rgba, Tip, Turn, counter_clockwise};
use crate::spec::Face;

/// Copper around a hole of at most this much is no ring, mm: half a step of the nanometre grid.
pub(crate) const NO_RING: f64 = 5e-7;

/// A ring of paste is wider than this, mm.
pub(crate) const LEAST_PASTE: f64 = 0.1;

/// Side of the body a lead leaves from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// −X.
    Left,
    /// −Y.
    Bottom,
    /// +X.
    Right,
    /// +Y.
    Top,
}

impl Side {
    /// Unit vector pointing out of the body.
    pub fn out(self) -> [f64; 2] {
        match self {
            Side::Left => [-1.0, 0.0],
            Side::Bottom => [0.0, -1.0],
            Side::Right => [1.0, 0.0],
            Side::Top => [0.0, 1.0],
        }
    }

    /// Unit vector along the side, the outward vector turned a quarter counter-clockwise.
    pub fn along(self) -> [f64; 2] {
        let o = self.out();
        [-o[1], o[0]]
    }

    /// The point `out` from the package centre and `along` this side.
    pub(crate) fn at(self, out: f64, along: f64) -> [f64; 2] {
        let (o, a) = (self.out(), self.along());
        [o[0] * out + a[0] * along, o[1] * out + a[1] * along]
    }

    /// The counter-clockwise outline of points that say how far out and how far along they are.
    pub(crate) fn ring(self, points: impl IntoIterator<Item = [f64; 2]>) -> Vec<[f64; 2]> {
        let points = points.into_iter().map(|[out, along]| self.at(out, along));
        counter_clockwise(points.collect())
    }

    /// The size in X and Y of what is `deep` out from this side and `wide` along it.
    pub(crate) fn size(self, deep: f64, wide: f64) -> [f64; 2] {
        if self.out()[0] == 0.0 {
            [wide, deep]
        } else {
            [deep, wide]
        }
    }
}

/// Land shape.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LandShape {
    /// Rectangle.
    Rect,
    /// Rounded rectangle, radius as a fraction of the shorter side.
    RoundRect(f64),
    /// Stadium.
    Oval,
    /// Circle.
    Circle,
    /// A rectangle with chamfered corners (pin 1 of an exposed pad).
    Chamfered {
        /// Chamfer leg.
        chamfer: f64,
        /// Which corners: top-left, top-right, bottom-left, bottom-right.
        corners: [bool; 4],
        /// Radius of the other corners.
        radius: f64,
    },
    /// A free-form outline, counter-clockwise, relative to the land centre. The centre lies
    /// on the copper, and `size` is a box about it that is all copper.
    Polygon(Vec<[f64; 2]>),
    /// A circle with a round opening of this diameter in its middle, around a hole that is not plated.
    /// The centre is not on the copper.
    Ring(f64),
}

/// Largest corner radius of a rounded land whose spec states none, mm (IPC-7351C).
const USUAL_RADIUS: f64 = 0.25;

/// Sides of the polygons that a ring is written as.
pub(crate) const RING_SIDES: usize = 64;

/// Two lands that are nearer than this, mm, are not apart on a board.
pub(crate) const APART: f64 = 1e-4;

impl LandShape {
    /// The outline and the opening of a [`LandShape::Ring`] about its middle, both counter-clockwise. The
    /// opening is just clear of a hole of its own diameter.
    pub(crate) fn ring_outlines(outer: f64, inner: f64) -> [Vec<[f64; 2]>; 2] {
        let around = |r: f64| -> Vec<[f64; 2]> {
            (0..RING_SIDES)
                .map(|k| {
                    let turn = std::f64::consts::TAU * k as f64 / RING_SIDES as f64;
                    let (sin, cos) = turn.sin_cos();
                    [r * cos, r * sin]
                })
                .collect()
        };
        let half = std::f64::consts::PI / RING_SIDES as f64;
        [
            around(outer / 2.0),
            around((inner / 2.0 + 0.001) / half.cos()),
        ]
    }

    /// The shape for a land of `size` whose spec states no radius: that of a rounded rectangle
    /// is at most `USUAL_RADIUS`.
    #[must_use]
    pub(crate) fn usual(self, size: [f64; 2]) -> Self {
        match self {
            LandShape::RoundRect(k) => {
                LandShape::RoundRect(k.min(USUAL_RADIUS / size[0].min(size[1])))
            }
            other => other,
        }
    }

    /// The shape for a land of `size`: a circle has equal sides, and with unequal ones it is an
    /// oval. Viewers and writers draw a circle at its larger side.
    #[must_use]
    pub(crate) fn round_as(self, size: [f64; 2]) -> Self {
        // A nanometre, the grid of a board.
        if self == LandShape::Circle && (size[0] - size[1]).abs() > 1e-6 {
            LandShape::Oval
        } else {
            self
        }
    }
}

/// What makes a hole a slot: a hole as wide as its drill and longer.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct HoleSlot {
    /// Length from end to end.
    pub length: f64,
    /// Direction, degrees counter-clockwise from the X axis.
    pub rotation: f64,
}

impl HoleSlot {
    /// A slot must still be longer than its drill after both round to board units.
    pub(crate) fn is_drillable(self, width: f64) -> bool {
        use ecad_model::geometry::mm;

        self.length.is_finite() && self.rotation.is_finite() && mm(self.length) > mm(width)
    }

    /// From the middle of a slot `width` wide to the centre of one of its round ends.
    #[must_use]
    pub fn arm(self, width: f64) -> [f64; 2] {
        let half = ((self.length - width) / 2.0).max(0.0);
        let (s, c) = self.rotation.to_radians().sin_cos();
        [half * c, half * s]
    }
}

/// A solder paste or mask opening, turned with its land.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Aperture {
    /// Centre, relative to the land centre.
    pub center: [f64; 2],
    /// Size `[x, y]` before rotation.
    pub size: [f64; 2],
    /// Shape.
    pub shape: LandShape,
}

/// A footprint land.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Land {
    /// Pad number or name.
    pub number: String,
    /// Centre.
    pub center: [f64; 2],
    /// Size `[x, y]` before rotation.
    pub size: [f64; 2],
    /// Rotation, degrees counter-clockwise.
    pub rotation: f64,
    /// Shape.
    pub shape: LandShape,
    /// Plated drill diameter for a through-hole pad, the width of a slot.
    pub drill: Option<f64>,
    /// The slot that a through-hole pad has instead of a round hole, turned with the land.
    pub slot: Option<HoleSlot>,
    /// Solder paste apertures; `None` means one aperture of the land's own shape, shrunk by
    /// `paste_margin`, `Some(empty)` means no paste.
    pub paste: Option<Vec<Aperture>>,
    /// Paste margin (negative shrinks).
    pub paste_margin: f64,
    /// Solder mask opening of another shape than the land, for a mask-defined pad.
    pub mask: Option<Aperture>,
    /// Solder mask margin; the board's own rule when absent. Negative for a mask-defined pad.
    pub mask_margin: Option<f64>,
    /// Side the lead leaves from, when the land belongs to a lead row.
    pub side: Option<Side>,
}

/// A slot is the convex hull of its two round ends. In a convex rounded rectangle the
/// smaller of their two clearances is the clearance of the whole slot.
pub(crate) fn rounded_ring(
    size: [f64; 2],
    radius: f64,
    offset: [f64; 2],
    width: f64,
    slot: Option<HoleSlot>,
) -> f64 {
    let arm = slot.map_or([0.0; 2], |s| s.arm(width));
    let end = |side: f64| {
        let [x, y] = [0, 1].map(|k| size[k] / 2.0 - (offset[k] + side * arm[k]).abs());
        if x < radius && y < radius {
            radius - (radius - x).hypot(radius - y)
        } else {
            x.min(y)
        }
    };
    end(-1.0).min(end(1.0)) - width / 2.0
}

/// A slot sweeps a disk along a segment. In its frame, check every copper edge
/// against the segment, including the chords of rounded corners.
fn polygon_slot_ring(copper: &[[f64; 2]], slot: HoleSlot, width: f64) -> f64 {
    use ecad_model::geometry::{mm, to_mm};

    let (sin, cos) = slot.rotation.to_radians().sin_cos();
    let half = ((slot.length - width) / 2.0).max(0.0);
    let local = |p: &[f64; 2]| {
        let [x, y] = p.map(|v| to_mm(mm(v)));
        [x * cos + y * sin, y * cos - x * sin]
    };
    let mut inside = false;
    let mut distance = f64::INFINITY;
    for (a, b) in copper.iter().zip(copper.iter().cycle().skip(1)) {
        let [x, y] = local(a);
        let [u, v] = local(b);
        let (dx, dy) = (u - x, v - y);
        if (y > 0.0) != (v > 0.0) {
            let crossing = x - y * dx / dy;
            if crossing.abs() <= half {
                return -width / 2.0;
            }
            inside ^= crossing > 0.0;
        }
        // Disjoint segments are closest at an endpoint of at least one of them.
        distance = distance.min((x.abs() - half).max(0.0).hypot(y));
        let squared = dx * dx + dy * dy;
        if squared > 0.0 {
            for end in [-half, half] {
                let t = (((end - x) * dx - y * dy) / squared).clamp(0.0, 1.0);
                distance = distance.min((x + t * dx - end).hypot(y + t * dy));
            }
        }
    }
    if !inside {
        return -width / 2.0;
    }
    distance - width / 2.0
}

impl Land {
    /// A land for a surface contact with paste on all of it, by the board's own mask rule, that is
    /// not turned and belongs to no row.
    pub fn new(
        number: impl Into<String>,
        center: [f64; 2],
        size: [f64; 2],
        shape: LandShape,
    ) -> Self {
        Land {
            number: number.into(),
            center,
            size,
            rotation: 0.0,
            shape,
            drill: None,
            slot: None,
            paste: None,
            paste_margin: 0.0,
            mask: None,
            mask_margin: None,
            side: None,
        }
    }

    /// A free-form land grown under the mask keeps the first opening box as its anchor.
    pub(crate) fn ring_size(&self) -> [f64; 2] {
        match (&self.shape, self.mask_margin) {
            (LandShape::Polygon(_), Some(m)) if m < 0.0 => self.size.map(|v| v - 2.0 * m),
            _ => self.size,
        }
    }

    /// The least copper around the hole, limited to the first copper box of a free-form land.
    /// Returns `None` without a hole.
    #[must_use]
    pub fn ring(&self) -> Option<f64> {
        let width = self.drill?;
        let radius = match self.shape {
            LandShape::Oval | LandShape::Circle | LandShape::Ring(_) => {
                self.size[0].min(self.size[1]) / 2.0
            }
            LandShape::RoundRect(k) => crate::ecad::corner_radius(self, k),
            LandShape::Rect | LandShape::Chamfered { .. } | LandShape::Polygon(_) => 0.0,
        };
        let ring = rounded_ring(self.ring_size(), radius, [0.0; 2], width, self.slot);
        if let (LandShape::Polygon(copper), Some(slot)) = (&self.shape, self.slot) {
            return Some(ring.min(polygon_slot_ring(copper, slot, width)));
        }
        Some(ring)
    }

    /// Its copper as an outline on the footprint, grown by `by` unless it is free-form. Cut corners are
    /// not cut.
    fn outline(&self, by: f64) -> plan::Ring {
        let half = self.size.map(|v| v / 2.0 + by);
        let short = half[0].min(half[1]);
        let rect = || plan::rect([-half[0], -half[1], half[0], half[1]]);
        let own = match &self.shape {
            LandShape::Polygon(ring) => ring.clone(),
            LandShape::Rect | LandShape::Chamfered { .. } => rect(),
            LandShape::RoundRect(k) => plan::round(&rect(), &[2.0 * k * short; 4]),
            LandShape::Oval | LandShape::Circle | LandShape::Ring(_) => {
                plan::round(&rect(), &[short; 4])
            }
        };
        let (s, c) = self.rotation.to_radians().sin_cos();
        let place = |[x, y]: [f64; 2]| {
            let [at_x, at_y] = self.center;
            [at_x + x * c - y * s, at_y + x * s + y * c]
        };
        own.into_iter().map(place).collect()
    }

    /// Whether the copper of two lands is one piece.
    pub(crate) fn meets(&self, other: &Land) -> bool {
        let ([a0, a1], [b0, b1]) = (self.bounds(), other.bounds());
        (0..2).all(|k| a0[k] <= b1[k] + APART && b0[k] <= a1[k] + APART)
            && common_area(&self.outline(APART), &other.outline(0.0)) > 0.0
    }

    /// The opening as a land of its own, for drawing.
    #[must_use]
    pub fn opening(&self, a: &Aperture) -> Land {
        let (s, c) = self.rotation.to_radians().sin_cos();
        let center = [
            self.center[0] + a.center[0] * c - a.center[1] * s,
            self.center[1] + a.center[0] * s + a.center[1] * c,
        ];
        Land {
            rotation: self.rotation,
            ..Land::new("", center, a.size, a.shape.clone())
        }
    }

    /// Axis-aligned bounds of the land (rotation taken into account).
    pub fn bounds(&self) -> [[f64; 2]; 2] {
        let (s, c) = self.rotation.to_radians().sin_cos();
        if let LandShape::Polygon(p) = &self.shape {
            return bounds(p.iter().map(|q| {
                let turned = [q[0] * c - q[1] * s, q[0] * s + q[1] * c];
                [0, 1].map(|k| self.center[k] + turned[k])
            }));
        }
        let (hx, hy) = (self.size[0] / 2.0, self.size[1] / 2.0);
        let ex = (hx * c).abs() + (hy * s).abs();
        let ey = (hx * s).abs() + (hy * c).abs();
        [
            [self.center[0] - ex, self.center[1] - ey],
            [self.center[0] + ex, self.center[1] + ey],
        ]
    }
}

/// An abstract lead, meshed by [`crate::model`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Lead {
    /// A gull-wing lead.
    GullWing {
        /// Side it leaves from.
        side: Side,
        /// Position of the lead centre along the side (coordinate along [`Side::along`]).
        along: f64,
        /// Lead width.
        width: f64,
        /// Distance from the package centre to the lead tip.
        tip: f64,
        /// Foot length (flat part on the board).
        foot: f64,
        /// Lead thickness.
        thickness: f64,
        /// Height of the lead centre where it leaves the body.
        exit_z: f64,
        /// Distance from the package centre to the body edge on this side.
        edge: f64,
        /// Width of its wider part next to the body, and how far that reaches out of the body.
        shoulder: Option<[f64; 2]>,
    },
    /// A flat lead folded under a molded body.
    Flat {
        /// Side.
        side: Side,
        /// Position along the side.
        along: f64,
        /// Width.
        width: f64,
        /// Distance from the centre to the lead tip.
        tip: f64,
        /// Length of the foot on the board.
        foot: f64,
        /// Thickness.
        thickness: f64,
        /// Distance from the centre to the body edge.
        edge: f64,
        /// Height of the body bottom.
        body_bottom: f64,
    },
    /// The metal end cap of a chip, a box with its outer edges and corners rounded.
    EndCap {
        /// The end of the chip, left or right.
        side: Side,
        /// Lower corner.
        min: [f64; 3],
        /// Upper corner.
        max: [f64; 3],
        /// Edge radius.
        radius: f64,
    },
    /// A bottom termination (QFN, DFN).
    NoLead {
        /// Side.
        side: Side,
        /// Position along the side.
        along: f64,
        /// Width.
        width: f64,
        /// Length inward from the body edge.
        length: f64,
        /// Terminal thickness.
        thickness: f64,
        /// Distance from the centre to the body edge.
        edge: f64,
    },
    /// A solder ball.
    Ball {
        /// Centre in plan.
        at: [f64; 2],
        /// Diameter.
        diameter: f64,
        /// Height of the ball below the body.
        height: f64,
    },
    /// A box (chip end caps, exposed pads, custom leads).
    Box {
        /// Lower corner.
        min: [f64; 3],
        /// Upper corner.
        max: [f64; 3],
    },
    /// A plan polygon extruded between two heights (a chamfered exposed pad).
    Prism {
        /// Polygon, counter-clockwise.
        ring: Vec<[f64; 2]>,
        /// Bottom.
        z0: f64,
        /// Top.
        z1: f64,
    },
    /// A lead of any other form: J-leads, wires, tabs, columns, castellations.
    Formed {
        /// Side it leaves from, when it belongs to a row.
        side: Option<Side>,
        /// Where it stands on the board, or goes through it.
        seat: Seat,
        /// The metal.
        shapes: Vec<Shape>,
    },
}

/// Where a lead stands on the board, or its cross section where it goes through.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Seat {
    /// Centre.
    pub center: [f64; 2],
    /// Size `[x, y]`.
    pub size: [f64; 2],
    /// Whether it is round.
    pub round: bool,
}

/// The cross section of a [`Shape::Rod`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Section {
    /// Round, of this diameter.
    Round(f64),
    /// Rectangular.
    Flat {
        /// Size level and square to the path.
        width: f64,
        /// The other size.
        thickness: f64,
    },
}

/// The axis that a [`Shape::Plate`] faces along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum PlateAxis {
    /// Z: it lies.
    Up,
    /// Y: it stands across the part.
    Front,
    /// X: it stands along the part.
    Side,
}

/// A piece of a lead or a body.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Shape {
    /// A plan polygon extruded between two heights.
    Prism {
        /// Polygon, counter-clockwise.
        ring: Vec<[f64; 2]>,
        /// Bottom.
        z0: f64,
        /// Top.
        z1: f64,
    },
    /// A section that follows a line in an upright plane.
    Rod {
        /// The line.
        path: Vec<[f64; 3]>,
        /// Unit vector in plan square to the plane of the line.
        across: [f64; 2],
        /// The section.
        section: Section,
        /// How it ends, at the start and at the end of the line.
        tips: [Tip; 2],
    },
    /// A plate with round holes through it.
    Plate {
        /// Outline, counter-clockwise: in plan, X and Z when it faces the front, or Y and Z when it
        /// faces a side.
        ring: Vec<[f64; 2]>,
        /// Centres and diameters of the holes, in the same plane.
        holes: Vec<([f64; 2], f64)>,
        /// Where it begins, along the way it faces.
        from: f64,
        /// Where it ends.
        to: f64,
        /// The way it faces.
        facing: PlateAxis,
    },
    /// A body dipped in resin, which stands across the part: an outline with all its edges rounded.
    Cushion {
        /// Outline in X and Z, counter-clockwise.
        ring: Vec<[f64; 2]>,
        /// Its front and its back, along Y.
        y: [f64; 2],
        /// Radius of its edges.
        radius: f64,
    },
    /// A plan polygon extruded between two heights, with the edge around its top rounded.
    Can {
        /// Outline, counter-clockwise. Its round corners have at least the radius of the edge.
        ring: Vec<[f64; 2]>,
        /// Bottom and top.
        z: [f64; 2],
        /// Radius of the edge.
        radius: f64,
    },
    /// A plan polygon extruded between two heights, with a hole of any outline through it.
    Frame {
        /// Outline, counter-clockwise.
        ring: Vec<[f64; 2]>,
        /// The hole, counter-clockwise too.
        hole: Vec<[f64; 2]>,
        /// Bottom and top.
        z: [f64; 2],
    },
    /// An upright round core that widens at both ends into rounded rectangles.
    Waist {
        /// Its middle in plan.
        at: [f64; 2],
        /// Bottom and top.
        z: [f64; 2],
        /// Radius of the round part.
        radius: f64,
        /// How far from each end it widens.
        rise: f64,
        /// Size and corner radius of the rectangles at the bottom and at the top.
        ends: [([f64; 2], f64); 2],
    },
    /// A box with square openings for the pins of a header.
    Socket {
        /// Lowest corner.
        min: [f64; 3],
        /// Highest corner.
        max: [f64; 3],
        /// The openings are in the face towards +X, or -X when negative, rather than in the top.
        front: Option<f64>,
        /// Their places: in plan, or in Y and Z.
        openings: Vec<[f64; 2]>,
        /// Their size at the face and further in.
        wide: [f64; 2],
        /// How deep they narrow, and end.
        deep: [f64; 2],
        /// The pins that go in, for the contacts that [`Spec::inside`](crate::Spec::inside) draws; `None`
        /// where the contacts are not known.
        mating: Option<Mating>,
    },
    /// A solid of revolution, or a skin over part of one.
    Turned {
        /// A point of its axis, where distances along it start.
        base: [f64; 3],
        /// Unit vector along its axis.
        axis: [f64; 3],
        /// Where its outline starts: distance along the axis and from it.
        from: [f64; 2],
        /// The outline from there, as [`Solid::turned`](crate::solid::Solid::turned) reads it.
        outline: Vec<Turn>,
        /// Only a skin over it.
        skin: Option<Skin>,
        /// The diameter of the body it is printed on, whose facets it shares. It is a surface around
        /// that, without ends.
        on: Option<f64>,
    },
    /// Shapes that overlap or touch with their faces, as one solid.
    Joined(Vec<Shape>),
    /// Another shape with a hole in it, or a screw on it.
    Bored {
        /// The shape without it, with flat faces square to the axis where it begins and comes out.
        blank: Box<Shape>,
        /// The hole or the screw.
        bore: Bore,
    },
}

/// A round hole or a screw in a [`Shape::Bored`], with or without a thread.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Bore {
    /// A point of its axis, where heights along it start.
    pub base: [f64; 3],
    /// Unit vector along its axis.
    pub axis: [f64; 3],
    /// A hole rather than a screw.
    pub internal: bool,
    /// Radius of a plain one, or the major radius of a thread.
    pub radius: f64,
    /// Its thread.
    pub thread: Option<Thread>,
    /// Heights where it begins and ends. A hole that does not come out of the blank ends flat.
    pub ends: [f64; 2],
    /// Radius at each end, where it has a chamfer of 45 degrees.
    pub mouths: [Option<f64>; 2],
    /// Radius and length of the groove at the beginning of a screw.
    pub relief: Option<[f64; 2]>,
    /// Whether the turns of the thread are drawn. Otherwise it is smooth, at the diameter that is left free
    /// for the mating part: the minor one of a hole and the major one of a screw.
    pub drawn: bool,
}

/// The thread of a [`Bore`], a right-hand one with the ISO metric profile.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Thread {
    /// How far it advances in a turn.
    pub pitch: f64,
    /// How deep it goes into a hole from its far end, where that is drilled deeper.
    pub depth: Option<f64>,
}

/// The pins that go into a [`Shape::Socket`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Mating {
    /// Side of a square pin.
    pub pin: f64,
    /// Distance between two along their row, which is along Y.
    pub pitch: f64,
}

/// A piece of the surface of a [`Shape::Turned`], such as a stripe along a can.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Skin {
    /// Unit vector square to the axis that the angles count from.
    pub zero: [f64; 3],
    /// First and last angle, radians.
    pub angles: [f64; 2],
    /// How far it stands out of the surface and reaches into it.
    pub layer: [f64; 2],
}

/// A named piece of a body.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Part {
    /// Name of its solid.
    pub name: &'static str,
    /// Colour, or the body's when absent.
    pub color: Option<Rgba>,
    /// Material.
    pub material: Material,
    /// Shape.
    pub shape: Shape,
}

/// The outline of a body in plan.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Outline {
    /// The rectangle of its size.
    #[default]
    Rect,
    /// The circle of its size.
    Circle,
    /// A polygon about its centre, counter-clockwise.
    Ring(Vec<[f64; 2]>),
}

impl Lead {
    /// Moves a contact that belongs to no row, such as a ball or a pin of a grid. Others stay: only
    /// their land moves.
    pub(crate) fn shift(&mut self, by: [f64; 2]) {
        let moved = |p: [f64; 2]| [p[0] + by[0], p[1] + by[1]];
        match self {
            Lead::Ball { at, .. } => *at = moved(*at),
            Lead::Formed {
                side: None,
                seat,
                shapes,
            } => {
                seat.center = moved(seat.center);
                for s in shapes {
                    s.shift(by);
                }
            }
            _ => {}
        }
    }

    /// Side of a row lead.
    pub fn side(&self) -> Option<Side> {
        match self {
            Lead::GullWing { side, .. } | Lead::Flat { side, .. } | Lead::NoLead { side, .. } => {
                Some(*side)
            }
            Lead::Formed { side, .. } => *side,
            _ => None,
        }
    }

    /// Centre along the side and width, for row leads.
    pub fn along_width(&self) -> Option<(f64, f64)> {
        match self {
            Lead::GullWing { along, width, .. }
            | Lead::Flat { along, width, .. }
            | Lead::NoLead { along, width, .. } => Some((*along, *width)),
            Lead::Formed {
                side: Some(side),
                seat,
                ..
            } => {
                let a = side.along();
                let dot = |v: [f64; 2]| v[0] * a[0] + v[1] * a[1];
                Some((dot(seat.center), dot(seat.size).abs()))
            }
            _ => None,
        }
    }

    /// Whether [`Self::with_along_width`] changes its metal: a lead of a row that is neither round nor a
    /// body of its own.
    pub(crate) fn has_width(&self) -> bool {
        match self {
            Lead::GullWing { .. } | Lead::Flat { .. } | Lead::NoLead { .. } => true,
            Lead::Formed {
                side: Some(_),
                shapes,
                ..
            } => shapes.iter().all(|s| match s {
                Shape::Prism { .. } => true,
                Shape::Rod { section, .. } => matches!(section, Section::Flat { .. }),
                _ => false,
            }),
            _ => false,
        }
    }

    /// The same lead centred at `along` with `width`. A part of it that is wider, such as the shoulder
    /// of a J-lead, stays wider by as much.
    #[must_use]
    pub fn with_along_width(&self, a: f64, w: f64) -> Lead {
        let mut l = self.clone();
        match &mut l {
            Lead::GullWing {
                along,
                width,
                shoulder,
                ..
            } => {
                if let Some([wide, _]) = shoulder {
                    *wide += w - *width;
                }
                *along = a;
                *width = w;
            }
            Lead::Flat { along, width, .. } | Lead::NoLead { along, width, .. } => {
                *along = a;
                *width = w;
            }
            Lead::Formed {
                side: Some(side),
                seat,
                shapes,
            } => {
                let v = side.along();
                let was = (seat.size[0] * v[0] + seat.size[1] * v[1]).abs();
                let from = seat.center[0] * v[0] + seat.center[1] * v[1];
                let by = [v[0] * (a - from), v[1] * (a - from)];
                for k in 0..2 {
                    seat.center[k] += by[k];
                    if v[k] != 0.0 {
                        seat.size[k] = w;
                    }
                }
                for s in shapes {
                    s.shift(by);
                    s.widen(v, a, [was, w]);
                }
            }
            _ => {}
        }
        l
    }
}

/// How near to the side of a lead its metal ends there, mm.
const AT_SIDE: f64 = 1e-6;

/// How far along `way` the points of an outline are from the one at `at`, at most.
pub(crate) fn half_width(ring: &[[f64; 2]], way: [f64; 2], at: f64) -> f64 {
    (ring.iter()).fold(0.0, |m, p| {
        m.max((p[0] * way[0] + p[1] * way[1] - at).abs())
    })
}

impl Shape {
    /// Makes a piece of a lead that was `was` wide along `way`, about `at`, fit one `w` wide. In a wider
    /// lead a notch keeps its size, and so does what lines it; a narrower one has all of it narrower.
    /// Metal that is wider than the lead, over all of the end of a body, stays.
    fn widen(&mut self, way: [f64; 2], at: f64, [was, w]: [f64; 2]) {
        let half = was / 2.0;
        match self {
            Shape::Rod {
                section: Section::Flat { width, .. },
                ..
            } => {
                *width = if (*width - was).abs() < AT_SIDE {
                    w
                } else if *width > was {
                    *width + w - was
                } else {
                    *width * (w / was).min(1.0)
                };
            }
            Shape::Prism { ring, .. } => {
                let reach = half_width(ring, way, at);
                if reach > half + AT_SIDE {
                    return;
                }
                let plain = plan::is_convex(ring);
                for p in ring {
                    let off = p[0] * way[0] + p[1] * way[1] - at;
                    let side = plain && off.abs() > AT_SIDE || off.abs() > half - AT_SIDE;
                    let to = if w < was {
                        off * w / was
                    } else if reach > half - AT_SIDE && side {
                        off + ((w - was) / 2.0).copysign(off)
                    } else {
                        off
                    };
                    *p = [p[0] + way[0] * (to - off), p[1] + way[1] * (to - off)];
                }
            }
            _ => {}
        }
    }

    /// Moves the shape in plan.
    pub(crate) fn shift(&mut self, by: [f64; 2]) {
        match self {
            Shape::Prism { ring, .. } | Shape::Can { ring, .. } => {
                for p in ring {
                    *p = [p[0] + by[0], p[1] + by[1]];
                }
            }
            Shape::Rod { path, .. } => {
                for p in path {
                    *p = [p[0] + by[0], p[1] + by[1], p[2]];
                }
            }
            Shape::Socket {
                min,
                max,
                front,
                openings,
                ..
            } => {
                for k in 0..2 {
                    min[k] += by[k];
                    max[k] += by[k];
                }
                for p in openings {
                    *p = if front.is_some() {
                        [p[0] + by[1], p[1]]
                    } else {
                        [p[0] + by[0], p[1] + by[1]]
                    };
                }
            }
            Shape::Frame { ring, hole, .. } => {
                for p in ring.iter_mut().chain(hole) {
                    *p = [p[0] + by[0], p[1] + by[1]];
                }
            }
            Shape::Cushion { ring, y, .. } => {
                for p in ring {
                    p[0] += by[0];
                }
                *y = y.map(|v| v + by[1]);
            }
            Shape::Waist { at, .. } => *at = [at[0] + by[0], at[1] + by[1]],
            Shape::Joined(shapes) => {
                for s in shapes {
                    s.shift(by);
                }
            }
            Shape::Bored { blank, bore } => {
                blank.shift(by);
                bore.base = [bore.base[0] + by[0], bore.base[1] + by[1], bore.base[2]];
            }
            Shape::Turned { base, .. } => {
                *base = [base[0] + by[0], base[1] + by[1], base[2]];
            }
            Shape::Plate {
                ring,
                holes,
                from,
                to,
                facing,
            } => {
                let (plan, deep) = match facing {
                    PlateAxis::Up => (by, 0.0),
                    PlateAxis::Front => ([by[0], 0.0], by[1]),
                    PlateAxis::Side => ([by[1], 0.0], by[0]),
                };
                for p in ring.iter_mut().chain(holes.iter_mut().map(|h| &mut h.0)) {
                    *p = [p[0] + plan[0], p[1] + plan[1]];
                }
                *from += deep;
                *to += deep;
            }
        }
    }
}

/// Kind of body.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum BodyKind {
    /// A molded body with draft above and below the parting line.
    Molded {
        /// Height of the parting line.
        parting: f64,
        /// Draft inset of the top and bottom faces.
        draft: f64,
    },
    /// A ceramic chip body between end caps.
    Chip {
        /// Radius of its long edges.
        radius: f64,
        /// Length of the end caps beyond the body.
        cap: f64,
    },
    /// A BGA: laminate substrate under a mold cap.
    Bga {
        /// Substrate thickness.
        substrate: f64,
        /// How much of the substrate is seen around the mold cap, which then has slanted sides.
        /// 0 when the package is sawn through both.
        ledge: f64,
    },
    /// A mold cap on a lead frame that is larger than it, as of a no-lead package that is punched
    /// out of its strip.
    Capped {
        /// Height of the top of the frame.
        frame: f64,
        /// How much of the frame is seen beside the cap, along X and along Y.
        ledge: [f64; 2],
        /// Draft inset of the top of the cap.
        draft: f64,
    },
    /// One piece of ceramic with a metal lid on it.
    Ceramic {
        /// Height of the lid.
        lid: f64,
        /// How much of the ceramic is seen around it.
        rim: f64,
    },
    /// A laminate substrate under a metal cover, as of a flip chip.
    Covered {
        /// Substrate thickness, solder mask included.
        substrate: f64,
        /// The cover.
        cover: Cover,
    },
    /// Made of [`Body::parts`].
    Parts,
}

/// A metal cover over the die of a grid array.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Cover {
    /// Its size along X and along Y.
    pub size: [f64; 2],
    /// How thick it is at its edges: the brim of a stamped cover, all of a flat one.
    pub brim: f64,
    /// The part in the middle that is stamped up to the top of the body; none on a flat cover.
    pub raised: Option<Raised>,
}

/// The raised middle of a [`Cover`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Raised {
    /// Size of the flat at the top, along X and along Y.
    pub top: [f64; 2],
    /// Width in plan of the slope all around it, down to the brim.
    pub slope: f64,
}

/// The package body.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Body {
    /// Size across X.
    pub x: f64,
    /// Size across Y.
    pub y: f64,
    /// Bottom height (standoff).
    pub z0: f64,
    /// Top height.
    pub z1: f64,
    /// Kind.
    pub kind: BodyKind,
    /// Pin 1 corner chamfer in plan.
    pub pin1_chamfer: f64,
    /// Width and depth of a notch in the middle of each end along Y, over the whole height, where a
    /// heat slug shows.
    pub notches: Option<[f64; 2]>,
    /// Whether the back edge of the top of a molded body is beveled, as far as its corner is cut:
    /// a carrier whose pin 1 is there.
    pub beveled: bool,
    /// Centre in plan.
    pub at: [f64; 2],
    /// Outline in plan.
    pub outline: Outline,
    /// What a body of the kind [`BodyKind::Parts`] is made of, or what another kind has besides.
    pub parts: Vec<Part>,
    /// Bounds in plan of what sticks out of the body over the board, such as the mating ends of
    /// a right-angle header.
    pub reach: Option<[[f64; 2]; 2]>,
    /// Centre of the pin 1 mark on the top, where it is not in the corner. A body of parts without
    /// it has no mark by default.
    pub mark: Option<[f64; 2]>,
    /// Where the mark of pin 1 is a band across the top, as on diodes: its two ends along X.
    pub band: Option<[f64; 2]>,
    /// The printed dot at pin 1 on the front of a body that stands: its place along X, its height
    /// and its diameter.
    pub front_mark: Option<[f64; 3]>,
    /// Where it takes markings, the usual place first. `None` is all of its flat top, and an empty
    /// list nowhere, as on a lens.
    pub panels: Option<Vec<Panel>>,
    /// How many sides the round leads and the round parts of the body have, where it is not the
    /// usual count for their size.
    pub sides: Option<[usize; 2]>,
    /// Where the band of the cathode is on a body that lies: its two ends along X. The silkscreen
    /// has a line as wide there.
    pub cathode: Option<[f64; 2]>,
    /// The opening in the wall of a box header for the key of its plug.
    pub key: Option<Key>,
}

/// An opening in the middle of one side of a body, as seen from above.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Key {
    /// The side it is open to, left or right.
    pub side: Side,
    /// Its size along that side.
    pub width: f64,
    /// How far it reaches in from there.
    pub depth: f64,
}

/// Share of the height of a body below which its parting line is low.
const LOW: f64 = 0.39;

impl Body {
    /// The lowest and the highest corner in plan of what the rectangles of two bodies share.
    pub(crate) fn overlap(&self, other: &Body) -> [[f64; 2]; 2] {
        let edge = |b: &Body, k: usize, to: f64| b.at[k] + to * [b.x, b.y][k] / 2.0;
        [
            [0, 1].map(|k| edge(self, k, -1.0).max(edge(other, k, -1.0))),
            [0, 1].map(|k| edge(self, k, 1.0).min(edge(other, k, 1.0))),
        ]
    }

    /// This body as far as the rectangle of another covers it in plan.
    pub(crate) fn within(mut self, other: &Body) -> Body {
        if self.outline == Outline::Rect && other.outline == Outline::Rect {
            let [low, high] = self.overlap(other);
            self.at = [0, 1].map(|k| f64::midpoint(low[k], high[k]));
            [self.x, self.y] = [0, 1].map(|k| (high[k] - low[k]).max(0.0));
        }
        self
    }

    /// How far its top is drawn in from its outline.
    pub fn inset(&self) -> f64 {
        match self.kind {
            BodyKind::Molded { draft, .. } => draft,
            BodyKind::Bga { substrate, ledge } if ledge > 0.0 => {
                ledge + 0.5 * (self.z1 - self.z0 - substrate)
            }
            BodyKind::Capped { ledge, draft, .. } => ledge[0].max(ledge[1]) + draft,
            BodyKind::Ceramic { rim, .. } => rim,
            BodyKind::Covered { cover, .. } => {
                let top = cover.raised.map_or(cover.size, |r| r.top);
                (self.x - top[0]).max(self.y - top[1]) / 2.0
            }
            _ => 0.0,
        }
    }

    /// How far its bottom is drawn in: as far as the top, or by 9 degrees where the parting line is
    /// low, as at the top of leads that lie on the board.
    pub(crate) fn inset_below(&self) -> f64 {
        match self.kind {
            BodyKind::Molded { parting, draft }
                if parting - self.z0 < LOW * (self.z1 - self.z0) =>
            {
                draft.min(0.16 * (parting - self.z0))
            }
            _ => self.inset(),
        }
    }

    /// Inner end of a lead that lies on the board, out from the centre: its foot is as long as asked
    /// and at least goes in under the flat of the bottom, whose side is at `edge`.
    pub(crate) fn flat_end(&self, edge: f64, tip: f64, foot: f64) -> f64 {
        let into = ((0.2 * edge.min(foot)).min(0.1)).max(self.inset_below() + 0.02);
        (tip - foot).min(edge - into)
    }

    /// Where it takes markings, the usual place first.
    pub fn panels(&self) -> Vec<Panel> {
        if let Some(own) = &self.panels {
            return own.clone();
        }
        let draft = self.inset();
        let [mut from, to] = [draft - self.x / 2.0, self.x / 2.0 - draft];
        // Beside the band of the cathode.
        if let Some([_, end]) = self.band {
            from = end.clamp(from, to);
        }
        let center = [self.at[0] + f64::midpoint(from, to), self.at[1], self.z1];
        let bevel = if self.beveled { self.pin1_chamfer } else { 0.0 };
        let mut size = [to - from, self.y - 2.0 * (draft + bevel)];
        if self.outline == Outline::Circle {
            size = [0.8 * size[0], 0.6 * size[1]];
        }
        vec![Panel::flat(Face::Top, center, size)]
    }

    /// A body of `kind` about the origin, `size` in plan, between two heights.
    pub fn new(size: [f64; 2], z0: f64, z1: f64, kind: BodyKind) -> Self {
        Body {
            x: size[0],
            y: size[1],
            z0,
            z1,
            kind,
            pin1_chamfer: 0.0,
            notches: None,
            beveled: false,
            at: [0.0; 2],
            outline: Outline::Rect,
            parts: Vec::new(),
            reach: None,
            mark: None,
            band: None,
            front_mark: None,
            panels: None,
            sides: None,
            cathode: None,
            key: None,
        }
    }

    /// Whether it can be marked on this side, or on its usual one.
    pub fn takes(&self, face: Option<Face>) -> bool {
        let all = self.panels();
        face.map_or(!all.is_empty(), |f| all.iter().any(|p| p.face == f))
    }

    /// Whether it has a pin 1 mark by default. One made of parts has it only where `mark` or
    /// `front_mark` says.
    pub fn has_mark(&self) -> bool {
        self.kind != BodyKind::Parts || self.mark.is_some() || self.front_mark.is_some()
    }

    /// The bounds in plan of the part without its leads: [`Self::envelope`] with the end terminals of
    /// a chip, which belong to its stated size.
    pub fn outline(&self) -> [[f64; 2]; 2] {
        let [mut lo, mut hi] = self.envelope();
        if let BodyKind::Chip { cap, .. } = self.kind {
            lo[0] -= cap;
            hi[0] += cap;
        }
        [lo, hi]
    }

    /// Counts a part that lies between two corners in plan to what sticks out of the body, if it does.
    pub(crate) fn reach_to(&mut self, [low, high]: [[f64; 2]; 2]) {
        let [from, to] = self.envelope();
        if (0..2).any(|k| low[k] < from[k] - 1e-6 || high[k] > to[k] + 1e-6) {
            let all = self.reach.unwrap_or([low, high]);
            self.reach = Some([
                [all[0][0].min(low[0]), all[0][1].min(low[1])],
                [all[1][0].max(high[0]), all[1][1].max(high[1])],
            ]);
        }
    }

    /// The bounds in plan of the body and what sticks out of it.
    pub fn envelope(&self) -> [[f64; 2]; 2] {
        let half = [self.x / 2.0, self.y / 2.0];
        let own = [
            [self.at[0] - half[0], self.at[1] - half[1]],
            [self.at[0] + half[0], self.at[1] + half[1]],
        ];
        self.reach.map_or(own, |r| {
            [
                [own[0][0].min(r[0][0]), own[0][1].min(r[0][1])],
                [own[1][0].max(r[1][0]), own[1][1].max(r[1][1])],
            ]
        })
    }
}

/// One lead position after the pin map.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Pin {
    /// Position id (the default number).
    pub id: String,
    /// Land(s); a merged pad or separate pads sharing a number.
    pub lands: Vec<Land>,
    /// 3D lead(s).
    pub leads: Vec<Lead>,
}

/// A package resolved for one pick.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Package {
    /// Pins in pad order.
    pub pins: Vec<Pin>,
    /// Body.
    pub body: Body,
    /// Courtyard excess around the lands and the body.
    pub courtyard_excess: f64,
    /// IPC style name.
    pub ipc_name: String,
    /// Whether text on the body reads down the Y axis (two-row packages).
    pub reads_down: bool,
    /// Pitch, for the summary.
    pub pitch: Option<f64>,
    /// Where pin 1 of a header would be that has been removed: its side still counts.
    pub removed_pin1: Option<[f64; 2]>,
}

impl Package {
    /// Every land.
    pub fn lands(&self) -> impl Iterator<Item = &Land> {
        self.pins.iter().flat_map(|p| p.lands.iter())
    }

    /// Every lead.
    pub fn leads(&self) -> impl Iterator<Item = (&str, &Lead)> {
        self.pins.iter().flat_map(|p| {
            p.leads.iter().map(move |l| {
                (
                    p.lands.first().map_or(p.id.as_str(), |l| l.number.as_str()),
                    l,
                )
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_places_points_out_and_along_it() {
        assert_eq!(Side::Right.at(2.0, 1.0), [2.0, 1.0]);
        assert_eq!(Side::Top.at(2.0, 1.0), [-1.0, 2.0]);
        assert_eq!(Side::Left.at(2.0, 1.0), [-2.0, -1.0]);
        assert_eq!(Side::Bottom.at(2.0, 1.0), [1.0, -2.0]);
        assert_eq!(Side::Right.size(3.0, 1.0), [3.0, 1.0]);
        assert_eq!(Side::Top.size(3.0, 1.0), [1.0, 3.0]);
        let corners = [[1.0, 0.0], [2.0, 0.0], [2.0, 1.0]];
        for side in [Side::Left, Side::Bottom, Side::Right, Side::Top] {
            let ring = side.ring(corners);
            assert_eq!(crate::solid::signed_area(&ring), 0.5, "{side:?}");
            assert_eq!(side.ring(corners.into_iter().rev()), ring, "{side:?}");
        }
    }

    #[test]
    fn a_turned_polygon_has_turned_bounds() {
        let land = Land {
            rotation: 90.0,
            ..Land::new(
                "1",
                [10.0, -5.0],
                [1.0, 1.0],
                LandShape::Polygon(vec![[-1.0, -0.5], [4.0, -0.5], [-1.0, 2.0]]),
            )
        };
        let [lo, hi] = land.bounds();
        for (found, expected) in [(lo, [8.0, -6.0]), (hi, [10.5, -1.0])] {
            assert!(
                (0..2).all(|k| (found[k] - expected[k]).abs() < 1e-9),
                "{found:?}"
            );
        }
    }
}
