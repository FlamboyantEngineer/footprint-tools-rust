//! Bounds of the explicit profile, checked before any arithmetic on the input.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use ecad_model::board::{Drill, PadShape};
use ecad_model::geometry::{Coord, PathSegment, Point, Point3, Polygon, Size};

use super::{Envelope, Error, Land, Mounting, Paste, Rule, SCHEMA, Spec, Subject};

/// Largest body dimension and distance of a point from the origin, 500 mm.
pub const MAX_POSITION: Coord = 500_000_000;
/// Largest contact, land, window or drill dimension, 100 mm.
pub const MAX_FEATURE: Coord = 100_000_000;
/// Largest margin or minimum, 10 mm.
pub const MAX_MARGIN: Coord = 10_000_000;
/// Smallest courtyard margin.
pub const MIN_COURTYARD: Coord = 120_000;
/// How many contacts an electrical package has. A mechanical footprint has none.
pub const CONTACTS: RangeInclusive<usize> = 1..=2048;
/// How many windows a segmented land has.
pub const WINDOWS_PER_LAND: RangeInclusive<usize> = 1..=64;
/// Most windows of a footprint.
pub const MAX_WINDOWS: usize = 2048;
/// Most free holes.
pub const MAX_HOLES: usize = 32;
/// Most keep-outs.
pub const MAX_KEEPOUTS: usize = 32;
/// Most voids of a custom region.
pub const MAX_VOIDS: usize = 8;
/// How many segments a ring of a custom region has.
pub const RING_SEGMENTS: RangeInclusive<usize> = 3..=64;

const POSITION: RangeInclusive<Coord> = -MAX_POSITION..=MAX_POSITION;

fn bounded(p: Point) -> bool {
    POSITION.contains(&p.x) && POSITION.contains(&p.y)
}

fn bounded3(p: Point3) -> bool {
    [p.x, p.y, p.z].iter().all(|v| POSITION.contains(v))
}

/// A dimension with a centre on the nanometre grid.
fn even(v: Coord, max: Coord) -> bool {
    (2..=max).contains(&v) && v % 2 == 0
}

pub(super) fn check(spec: &Spec) -> Result<(), Error> {
    let fail = |rule, detail: &str| Err(Error::new(rule, Subject::Spec, detail));
    if spec.revision.schema != SCHEMA {
        return fail(Rule::Schema, "only schema 1 is supported");
    }
    let mechanical =
        spec.contacts.is_empty() && spec.lands.is_empty() && spec.first_contact.is_empty();
    if !mechanical && !CONTACTS.contains(&spec.contacts.len()) {
        return fail(
            Rule::Count,
            "expected 1 to 2048 contacts or a mechanical footprint without lands or a first contact",
        );
    }
    if spec.lands.len() > *CONTACTS.end() {
        return fail(Rule::Count, "at most 2048 lands");
    }
    if spec.holes.len() > MAX_HOLES {
        return fail(Rule::Count, "at most 32 free holes");
    }
    if spec.keepouts.len() > MAX_KEEPOUTS {
        return fail(Rule::Count, "at most 32 keepouts");
    }
    if spec.name.trim().is_empty() || spec.designator.trim().is_empty() {
        return fail(Rule::Blank, "a footprint name and a designator are needed");
    }
    if !even(spec.body.width, MAX_POSITION) || !even(spec.body.height, MAX_POSITION) {
        return fail(
            Rule::Range,
            "body width and depth must be even, 2 nm to 500 mm",
        );
    }
    if !(1..=MAX_POSITION).contains(&spec.height) {
        return fail(Rule::Range, "body height must be 1 nm to 500 mm");
    }
    let m = &spec.minima;
    if [
        m.copper_clearance,
        m.mask_web,
        m.paste_web,
        m.annular_ring,
        spec.artwork.courtyard_margin,
    ]
    .iter()
    .any(|v| !(1..=MAX_MARGIN).contains(v))
    {
        return fail(
            Rule::Range,
            "minima and courtyard margin must be 1 nm to 10 mm",
        );
    }
    if spec.artwork.courtyard_margin < MIN_COURTYARD {
        return fail(Rule::Range, "courtyard margin must be at least 0.12 mm");
    }
    if !bounded(spec.placement.origin) || spec.placement.rotation >= 360 {
        return fail(
            Rule::Range,
            "origin must be within 500 mm and rotation 0 to 359 degrees",
        );
    }
    let (x, y) = (spec.body.width / 2, spec.body.height / 2);
    if !(-x..=x).contains(&spec.pickup.x) || !(-y..=y).contains(&spec.pickup.y) {
        return fail(Rule::Range, "the pickup point must lie on the body");
    }
    if !bounded3(spec.model.offset)
        || (spec.model.rotation.iter()).any(|r| !(-359..=359).contains(r))
    {
        return fail(
            Rule::Range,
            "model offset must be within 500 mm and rotations within 359 degrees",
        );
    }
    if !mechanical {
        contacts(spec)?;
    }
    for (i, h) in spec.holes.iter().enumerate() {
        let fail = |rule, detail: &str| Err(Error::new(rule, Subject::Hole(i), detail));
        if !bounded(h.position) {
            return fail(Rule::Range, "position must be within 500 mm");
        }
        if h.drill.plated || h.span.is_some() || h.drill.offset != Point::ZERO {
            return fail(
                Rule::Mounting,
                "a free hole is unplated, through the whole board and without an offset",
            );
        }
        drill(&h.drill, &Subject::Hole(i))?;
    }
    for (i, k) in spec.keepouts.iter().enumerate() {
        custom(k, &Subject::Keepout(i))?;
    }
    lands(spec)
}

pub(super) fn model_point(p: Point3) -> Result<(), Error> {
    if bounded3(p) {
        return Ok(());
    }
    Err(Error::new(
        Rule::Range,
        Subject::Spec,
        "a model point must be within 500 mm",
    ))
}

fn contacts(spec: &Spec) -> Result<(), Error> {
    let mut ids = BTreeSet::new();
    let mut centers = BTreeSet::new();
    for c in &spec.contacts {
        let fail =
            |rule, detail: &str| Err(Error::new(rule, Subject::Contact(c.id.clone()), detail));
        if c.id.trim().is_empty() {
            return fail(Rule::Blank, "a contact needs an id");
        }
        if !ids.insert(c.id.as_str()) {
            return fail(Rule::Duplicate, "the id is used twice");
        }
        if !bounded(c.center) {
            return fail(Rule::Range, "position must be within 500 mm");
        }
        if !centers.insert((c.center.x, c.center.y)) {
            return fail(Rule::Duplicate, "another contact has the same position");
        }
        for size in [c.size.width, c.size.height] {
            if !(1..=MAX_FEATURE).contains(&size) {
                return fail(Rule::Range, "dimensions must be 1 nm to 100 mm");
            }
            // Strictly below half: 2 * tolerance < size.
            if !(0..=(size - 1) / 2).contains(&c.tolerance) {
                return fail(
                    Rule::Range,
                    "tolerance must be at least 0 and below half of each dimension",
                );
            }
        }
        if c.envelope == Envelope::Circle && c.size.width != c.size.height {
            return fail(Rule::Shape, "a round contact needs one diameter");
        }
    }
    if !ids.contains(spec.first_contact.as_str()) {
        return Err(Error::new(
            Rule::MissingContact,
            Subject::Contact(spec.first_contact.clone()),
            "the first contact is not among the contacts",
        ));
    }
    let mut open = ids.clone();
    for l in &spec.lands {
        if !open.remove(l.contact.as_str()) {
            let (rule, detail) = if ids.contains(l.contact.as_str()) {
                (Rule::Duplicate, "the contact has two lands")
            } else {
                (Rule::UnknownContact, "there is no such contact")
            };
            return Err(Error::new(rule, Subject::Land(l.contact.clone()), detail));
        }
    }
    if let Some(id) = open.first() {
        return Err(Error::new(
            Rule::MissingContact,
            Subject::Contact((*id).to_owned()),
            "the contact has no land",
        ));
    }
    Ok(())
}

fn lands(spec: &Spec) -> Result<(), Error> {
    let mut windows = 0;
    for l in &spec.lands {
        let subject = Subject::Land(l.contact.clone());
        let fail = |rule, detail: &str| Err(Error::new(rule, subject.clone(), detail));
        if !bounded(l.center) || l.rotation >= 360 {
            return fail(
                Rule::Range,
                "centre must be within 500 mm and rotation 0 to 359 degrees",
            );
        }
        if !(-MAX_MARGIN..=MAX_MARGIN).contains(&l.mask_margin) {
            return fail(Rule::Range, "mask margin must be within 10 mm");
        }
        shape(l.size, &l.shape, &subject)?;
        mounting(spec.mounting, l, &subject)?;
        if !l.mask[0] {
            return fail(Rule::Opening, "the mask must be open on the component face");
        }
        match &l.paste {
            Paste::None => {}
            Paste::Inset(edge) => {
                if !(0..=MAX_MARGIN).contains(edge) {
                    return fail(Rule::Range, "paste inset must be 0 to 10 mm");
                }
            }
            Paste::Windows(list) => {
                windows += list.len();
                if !WINDOWS_PER_LAND.contains(&list.len()) || windows > MAX_WINDOWS {
                    return fail(
                        Rule::Count,
                        "expected 1 to 64 windows, at most 2048 in the footprint",
                    );
                }
                for (index, w) in list.iter().enumerate() {
                    let subject = Subject::Window {
                        land: l.contact.clone(),
                        index,
                    };
                    if !bounded(w.offset) {
                        return Err(Error::new(
                            Rule::Range,
                            subject,
                            "offset must be within 500 mm",
                        ));
                    }
                    shape(w.size, &w.shape, &subject)?;
                }
            }
        }
        if matches!(l.shape, PadShape::Custom { .. })
            && (l.mask_margin != 0 || matches!(l.paste, Paste::Inset(edge) if edge != 0))
        {
            return fail(
                Rule::Opening,
                "custom copper takes no mask margin or paste inset; use zero, no paste or windows",
            );
        }
    }
    Ok(())
}

fn mounting(mounting: Mounting, l: &Land, subject: &Subject) -> Result<(), Error> {
    let fail = |detail: &str| Err(Error::new(Rule::Mounting, subject.clone(), detail));
    match (mounting, &l.drill) {
        (Mounting::Surface, Some(_)) => fail("a surface land has no drill"),
        (Mounting::Surface | Mounting::Mixed, None) if l.mask[1] => {
            fail("a surface land has no mask opening on the opposite face")
        }
        (Mounting::Surface | Mounting::Mixed, None) => Ok(()),
        (Mounting::Through, None) => fail("a through land needs a drill"),
        (Mounting::Through | Mounting::Mixed, Some(d)) if !d.plated => {
            fail("a terminal drill must be plated")
        }
        (Mounting::Through | Mounting::Mixed, Some(_)) if l.paste != Paste::None => {
            fail("a through land takes no paste")
        }
        (Mounting::Through | Mounting::Mixed, Some(d)) => drill(d, subject),
    }
}

fn drill(d: &Drill, subject: &Subject) -> Result<(), Error> {
    let fail = |detail: &str| Err(Error::new(Rule::Range, subject.clone(), detail));
    if !even(d.diameter, MAX_FEATURE) {
        return fail("drill diameter must be even, 2 nm to 100 mm");
    }
    if (d.slot_length).is_some_and(|l| !even(l, MAX_FEATURE) || l <= d.diameter) {
        return fail("slot length must be even, up to 100 mm and longer than the diameter");
    }
    // Also refuses NaN.
    if !(0.0..360.0).contains(&d.slot_rotation) {
        return fail("slot angle must be at least 0 and below 360 degrees");
    }
    if !bounded(d.offset) {
        return fail("drill offset must be within 500 mm");
    }
    Ok(())
}

fn shape(size: Size, shape: &PadShape, subject: &Subject) -> Result<(), Error> {
    let fail = |rule, detail: &str| Err(Error::new(rule, subject.clone(), detail));
    if !even(size.width, MAX_FEATURE) || !even(size.height, MAX_FEATURE) {
        return fail(Rule::Range, "dimensions must be even, 2 nm to 100 mm");
    }
    match shape {
        PadShape::Rect | PadShape::Oval | PadShape::Octagon => Ok(()),
        PadShape::Circle if size.width == size.height => Ok(()),
        PadShape::Circle => fail(Rule::Shape, "a circle needs equal width and height"),
        PadShape::RoundRect { corner_radius } => {
            if (1..=size.width.min(size.height) / 2).contains(corner_radius) {
                Ok(())
            } else {
                fail(
                    Rule::Shape,
                    "corner radius must be 1 nm to half the shorter side",
                )
            }
        }
        PadShape::Custom { polygons } => {
            let [polygon] = polygons.as_slice() else {
                return fail(Rule::Shape, "a custom shape is one connected polygon");
            };
            custom(polygon, subject)?;
            let half = Point::new(size.width / 2, size.height / 2);
            let bounds = polygon.outline.bbox();
            if bounds.min != -half || bounds.max != half {
                return fail(
                    Rule::Shape,
                    "the bounds of a custom shape must be its centred size",
                );
            }
            Ok(())
        }
        PadShape::Chamfered { .. } | PadShape::Trapezoid { .. } => {
            fail(Rule::Shape, "unsupported shape")
        }
    }
}

/// Closed rings of bounded straight segments. Whether they cross is measured later.
fn custom(polygon: &Polygon, subject: &Subject) -> Result<(), Error> {
    let fail = |rule, detail: &str| Err(Error::new(rule, subject.clone(), detail));
    if polygon.holes.len() > MAX_VOIDS {
        return fail(Rule::Count, "at most 8 voids");
    }
    for ring in std::iter::once(&polygon.outline).chain(&polygon.holes) {
        if !RING_SEGMENTS.contains(&ring.segments.len()) {
            return fail(Rule::Count, "a ring has 3 to 64 segments");
        }
        for s in &ring.segments {
            match s {
                PathSegment::Line { to } if bounded(*to) => {}
                PathSegment::Line { .. } => {
                    return fail(Rule::Range, "vertices must be within 500 mm");
                }
                PathSegment::Arc { .. } => {
                    return fail(Rule::Shape, "a ring has straight segments only");
                }
            }
        }
        if ring.segments.last().map(PathSegment::end) != Some(ring.start) {
            return fail(Rule::Topology, "a ring must end where it starts");
        }
    }
    Ok(())
}
