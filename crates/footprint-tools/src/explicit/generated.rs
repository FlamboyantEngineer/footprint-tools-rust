//! A recommendation from a generated footprint.

use ecad_model::board::{Drill, Hole, PadShape};
use ecad_model::geometry::{BBox, Contour, Coord, Point, Polygon, Size, normalize_degrees};

use super::limits::MIN_COURTYARD;
use super::{Artwork, Error, Land, Paste, Revision, Rule, Spec, Subject, Window};
use crate::Generated;
use crate::package::{Aperture, HoleSlot, LandShape};
use crate::seat::{self, even, nm};

/// The recommendation of a footprint that [`crate::generate`] made: its contacts, lands, mask,
/// paste and holes in whole nanometres, for [`super::build`] and [`super::verify`].
///
/// - The contacts are those of the nominal part, or of the pick `made` is of, without a
///   tolerance: the lands already allow for that of the package. What a land does not cover of
///   its contact is left out, so the contact of a ball is as large as its land.
/// - The mask openings are as large as the lands where the spec gives no margin.
/// - The origin is [`Generated::body_origin`], the middle of the largest body with what sticks out of it, which a package
///   with a tab or a row of pins at one side has off the middle of its footprint.
/// - The body and height are the largest ones, the body of a chip with its end terminals, and the first contact is marked when the part
///   has a polarity. The courtyard margin is at least [`MIN_COURTYARD`].
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::explicit::{self, Population};
/// use footprint_tools::{Pick, Spec, generate};
///
/// let made = generate(&Spec::from_toml("jedec = 'MS-012-AA'")?, Pick::Nom, &BTreeMap::new())?;
/// let spec = explicit::from_generated(&made)?;
/// let board = explicit::build(&spec, Population::Populated)?;
/// assert_eq!(board.pads.len(), 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
/// When the footprint has something a recommendation cannot hold: thermal vias, several
/// lands with one number, a mask opening of another shape than its land, or paste that is larger than its land. Whether the rest keeps every rule is for
/// [`super::build`] to say.
pub fn from_generated(made: &Generated) -> Result<Spec, Error> {
    let fp = &made.footprint;
    let [lo, hi] = made.largest.outline();
    let origin = seat::origin(made);
    let place = |p: [f64; 2]| Point::new(nm(p[0] - origin[0]), nm(p[1] - origin[1]));
    let mut spec = Spec::new(
        fp.name.clone(),
        seat::mounting(made),
        Size::new(even(hi[0] - lo[0]), even(hi[1] - lo[1])),
        nm(fp.height),
    );
    spec.revision = Revision {
        label: made.package.ipc_name.clone(),
        ..Revision::default()
    };
    spec.artwork = Artwork {
        first_contact_mark: made.polarized,
        courtyard_margin: nm(made.package.courtyard_excess).max(MIN_COURTYARD),
    };
    for pin in &made.package.pins {
        if pin.id == "EP" && pin.lands.len() > 1 {
            return Err(Error::new(
                Rule::Topology,
                Subject::Land(pin.lands[0].number.clone()),
                "a recommendation holds no thermal vias",
            ));
        }
        let mut on_top = pin.lands.iter().filter(|l| l.drill.is_none());
        if let (Some(a), Some(_)) = (on_top.next(), on_top.find(|l| l.number == pin.id)) {
            return Err(Error::new(
                Rule::Topology,
                Subject::Land(a.number.clone()),
                "a recommendation holds one land for each contact",
            ));
        }
    }
    for s in seat::contacts(made) {
        let l = s.land;
        let subject = || Subject::Land(l.number.clone());
        if l.mask.is_some() {
            return Err(Error::new(
                Rule::Shape,
                subject(),
                "a recommendation holds no mask opening of another shape than its land",
            ));
        }
        if l.drill.is_none() && l.paste.is_none() && nm(l.paste_margin) > 0 {
            return Err(Error::new(
                Rule::Opening,
                subject(),
                "a recommendation holds no paste that is larger than its land",
            ));
        }
        let turn = l.rotation.rem_euclid(360.0);
        if (turn - turn.round()).abs() > 1e-9 {
            return Err(Error::new(
                Rule::Range,
                subject(),
                "a land is turned by whole degrees",
            ));
        }
        let mut center = place(l.center);
        let mut size = Size::new(even(l.size[0]), even(l.size[1]));
        let shape = match &l.shape {
            LandShape::Polygon(ring) => {
                let (shape, c, s) = polygon(ring, center);
                (center, size) = (c, s);
                shape
            }
            LandShape::Ring(inner) => {
                let [outline, hole] = LandShape::ring_outlines(l.size[0], *inner);
                let [outline, hole] = [outline, hole].map(|ring| {
                    let points: Vec<Point> = ring
                        .iter()
                        .map(|p| Point::new(nm(p[0]), nm(p[1])))
                        .collect();
                    Contour::from_points(&points)
                });
                PadShape::Custom {
                    polygons: vec![Polygon {
                        outline,
                        holes: vec![hole],
                    }],
                }
            }
            other => plain(other, size),
        };
        let paste = match &l.paste {
            _ if l.drill.is_some() => Paste::None,
            None => Paste::Inset(nm(-l.paste_margin).max(0)),
            Some(windows) if windows.is_empty() => Paste::None,
            Some(windows) => Paste::Windows(windows.iter().map(window).collect()),
        };
        spec.lands.push(Land {
            contact: s.contact.id.clone(),
            center,
            rotation: turn.round() as u16 % 360,
            size,
            shape,
            drill: l.drill.map(|d| Drill {
                plated: true,
                ..drill(d, l.slot)
            }),
            mask: [true, l.drill.is_some()],
            mask_margin: l.mask_margin.map_or(0, nm),
            paste,
        });
        spec.contacts.push(s.contact);
    }
    spec.first_contact = seat::first_of(&spec.contacts);
    spec.holes = (fp.holes.iter())
        .map(|h| Hole {
            position: place(h.at),
            drill: drill(h.diameter, h.slot()),
            ..Hole::default()
        })
        .collect();
    Ok(spec)
}

/// A hole with an even diameter and length, as a recommendation has them.
fn drill(diameter: f64, slot: Option<HoleSlot>) -> Drill {
    Drill {
        diameter: even(diameter),
        slot_length: slot.map(|s| even(s.length)),
        slot_rotation: slot.map_or(0.0, |s| normalize_degrees(s.rotation)),
        ..Drill::default()
    }
}

fn window(a: &Aperture) -> Window {
    if let LandShape::Polygon(ring) = &a.shape {
        let middle = Point::new(nm(a.center[0]), nm(a.center[1]));
        let (shape, offset, size) = polygon(ring, middle);
        return Window {
            offset,
            size,
            shape,
        };
    }
    let size = Size::new(even(a.size[0]), even(a.size[1]));
    Window {
        offset: Point::new(nm(a.center[0]), nm(a.center[1])),
        size,
        shape: plain(&a.shape, size),
    }
}

/// The shape of a land that is not free-form, at its size on the grid.
fn plain(shape: &LandShape, size: Size) -> PadShape {
    let short = size.width.min(size.height);
    match shape {
        LandShape::RoundRect(k) if *k > 0.0 => PadShape::RoundRect {
            corner_radius: ((k * short as f64).round() as Coord).clamp(1, short / 2),
        },
        LandShape::Circle if size.width == size.height => PadShape::Circle,
        LandShape::Oval | LandShape::Circle | LandShape::Ring(_) => PadShape::Oval,
        LandShape::Chamfered {
            chamfer, corners, ..
        } => chamfered(size, nm(*chamfer), *corners),
        LandShape::Rect | LandShape::RoundRect(_) | LandShape::Polygon(_) => PadShape::Rect,
    }
}

/// A chamfered rectangle as one polygon about its centre. Its other corners stay sharp.
fn chamfered(size: Size, cut: Coord, corners: [bool; 4]) -> PadShape {
    let (x, y) = (size.width / 2, size.height / 2);
    let [top_left, top_right, bottom_left, bottom_right] = corners;
    let mut points = Vec::new();
    for (on, corner, before, after) in [
        (bottom_left, [-x, -y], [0, cut], [cut, 0]),
        (bottom_right, [x, -y], [-cut, 0], [0, cut]),
        (top_right, [x, y], [0, -cut], [-cut, 0]),
        (top_left, [-x, y], [cut, 0], [0, -cut]),
    ] {
        let at = |d: [Coord; 2]| Point::new(corner[0] + d[0], corner[1] + d[1]);
        if on {
            points.extend([at(before), at(after)]);
        } else {
            points.push(at([0, 0]));
        }
    }
    PadShape::Custom {
        polygons: vec![Polygon::simple(Contour::from_points(&points))],
    }
}

/// A free-form land about the middle of its bounds, with that centre and its size.
fn polygon(ring: &[[f64; 2]], center: Point) -> (PadShape, Point, Size) {
    let points: Vec<Point> = ring
        .iter()
        .map(|p| Point::new(nm(p[0]), nm(p[1])))
        .collect();
    let BBox { min: lo, max: hi } = if points.is_empty() {
        BBox::from_iter([Point::ZERO])
    } else {
        points.iter().copied().collect()
    };
    // An odd length would put the middle off the grid: its last nanometre goes.
    let hi = Point::new(hi.x - (hi.x - lo.x) % 2, hi.y - (hi.y - lo.y) % 2);
    let mid = Point::new(Coord::midpoint(lo.x, hi.x), Coord::midpoint(lo.y, hi.y));
    let points: Vec<Point> = (points.iter())
        .map(|p| Point::new(p.x.min(hi.x) - mid.x, p.y.min(hi.y) - mid.y))
        .collect();
    let shape = PadShape::Custom {
        polygons: vec![Polygon::simple(Contour::from_points(&points))],
    };
    let size = Size::new(hi.x - lo.x, hi.y - lo.y);
    (shape, Point::new(center.x + mid.x, center.y + mid.y), size)
}
