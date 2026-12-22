//! Checks on exact solids, whatever made them.

use std::collections::BTreeSet;

use ecad_model::geometry::Coord;

use super::{
    Drawing, Error, Geometry, MAX_COORDINATE, MAX_ID, MAX_NAME, MAX_SOLIDS, Primitive, Role, Rule,
    Shape, Subject, Template,
};

fn solid(rule: Rule, s: &Primitive, detail: &str) -> Error {
    Error::new(rule, Subject::Solid(s.name.clone()), detail)
}

fn between(rule: Rule, a: &Primitive, b: &Primitive, detail: &str) -> Error {
    solid(rule, a, detail).with(Subject::Solid(b.name.clone()))
}

/// Names, bindings and dimensions of each solid by itself, and bounds for all arithmetic.
pub(super) fn primitives(solids: &[Primitive]) -> Result<(), Error> {
    if !(1..=MAX_SOLIDS).contains(&solids.len()) {
        return Err(Error::new(
            Rule::Count,
            Subject::Drawing,
            "expected 1 to 2048 solids",
        ));
    }
    let mut names = BTreeSet::new();
    for s in solids {
        if s.name.trim().is_empty() || s.name.len() > MAX_NAME {
            return Err(solid(
                Rule::Name,
                s,
                "a solid needs a name of up to 128 bytes",
            ));
        }
        if !names.insert(&s.name) {
            return Err(solid(Rule::Duplicate, s, "the name is used twice"));
        }
        if (s.contact.as_ref()).is_some_and(|id| id.trim().is_empty() || id.len() > MAX_ID) {
            return Err(solid(Rule::Name, s, "a contact id has 1 to 64 bytes"));
        }
        if (s.role == Role::Body) != s.contact.is_none() {
            return Err(solid(
                Rule::Shape,
                s,
                "every solid but the body belongs to a contact",
            ));
        }
        let range = -MAX_COORDINATE..=MAX_COORDINATE;
        match s.shape {
            Shape::Block { min, max } => {
                if s.role == Role::Ball {
                    return Err(solid(Rule::Shape, s, "a ball is a sphere"));
                }
                if min.iter().chain(&max).any(|v| !range.contains(v)) {
                    return Err(solid(Rule::Range, s, "coordinates must be within 1 m"));
                }
                if (0..3).any(|k| min[k] >= max[k]) {
                    return Err(solid(Rule::Shape, s, "the block has no volume"));
                }
            }
            Shape::Sphere { center, radius } => {
                if s.role != Role::Ball {
                    return Err(solid(Rule::Shape, s, "only a ball is a sphere"));
                }
                if radius < 1 {
                    return Err(solid(Rule::Shape, s, "the ball has no volume"));
                }
                let most = MAX_COORDINATE - radius.min(MAX_COORDINATE);
                if radius > MAX_COORDINATE || center.iter().any(|v| !(-most..=most).contains(v)) {
                    return Err(solid(Rule::Range, s, "coordinates must be within 1 m"));
                }
            }
        }
    }
    Ok(())
}

/// How two solids touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Touch {
    /// A ball touches a face, or another ball, in one point.
    Point,
    /// Two blocks share an area, in nm², on face `first` of the one and `second` of the other,
    /// counted −X, +X, −Y, +Y, −Z, +Z.
    Face {
        first: usize,
        second: usize,
        area: i128,
    },
}

fn square(v: Coord) -> i128 {
    i128::from(v) * i128::from(v)
}

/// How two solids within [`primitives`]' bounds touch, or `Err` when they intersect. Blocks
/// that meet in an edge or a corner do not touch.
fn touch(a: Shape, b: Shape) -> Result<Option<Touch>, ()> {
    match (a, b) {
        (Shape::Block { min: lo, max: hi }, Shape::Block { min: from, max: to }) => {
            let mut face = None;
            let mut area = 1;
            for k in 0..3 {
                let length = hi[k].min(to[k]) - lo[k].max(from[k]);
                if length < 0 || (length == 0 && face.is_some()) {
                    return Ok(None);
                }
                if length == 0 {
                    face = Some(2 * k + usize::from(hi[k] == from[k]));
                } else {
                    area *= i128::from(length);
                }
            }
            face.map_or(Err(()), |first| {
                Ok(Some(Touch::Face {
                    first,
                    second: first ^ 1,
                    area,
                }))
            })
        }
        (
            Shape::Sphere { center, radius },
            Shape::Sphere {
                center: c,
                radius: r,
            },
        ) => near(
            (0..3).map(|k| square(center[k] - c[k])).sum(),
            square(radius + r),
            true,
        ),
        (Shape::Block { min, max }, Shape::Sphere { center, radius })
        | (Shape::Sphere { center, radius }, Shape::Block { min, max }) => {
            // From the centre to the closest point of the block.
            let gap: [Coord; 3] =
                std::array::from_fn(|k| center[k] - center[k].clamp(min[k], max[k]));
            near(
                gap.iter().map(|g| square(*g)).sum(),
                square(radius),
                gap.iter().filter(|g| **g != 0).count() == 1,
            )
        }
    }
}

/// Compares squared distances; `flat` when the point where they are equal is on a face.
fn near(distance: i128, reach: i128, flat: bool) -> Result<Option<Touch>, ()> {
    match distance.cmp(&reach) {
        std::cmp::Ordering::Less => Err(()),
        std::cmp::Ordering::Equal if flat => Ok(Some(Touch::Point)),
        _ => Ok(None),
    }
}

/// Every pair of solids that touch.
pub(super) fn touches(solids: &[Primitive]) -> Result<Vec<(usize, usize, Touch)>, Error> {
    let mut out = Vec::new();
    for (i, a) in solids.iter().enumerate() {
        for (j, b) in solids.iter().enumerate().skip(i + 1) {
            match touch(a.shape, b.shape) {
                Err(()) => {
                    return Err(between(Rule::Penetration, a, b, "the solids intersect"));
                }
                Ok(Some(t)) => out.push((i, j, t)),
                Ok(None) => {}
            }
        }
    }
    Ok(out)
}

/// Whether two solids belong to different contacts.
pub(super) fn strangers(a: &Primitive, b: &Primitive) -> bool {
    a.contact.is_some() && b.contact.is_some() && a.contact != b.contact
}

/// Everything that must hold for a drawing without repeating how its template builds it.
pub(super) fn structure(drawing: &Drawing, g: &Geometry) -> Result<(), Error> {
    let whole = |rule, detail: &str| Err(Error::new(rule, Subject::Drawing, detail));
    if g.name != drawing.name
        || g.revision != drawing.revision
        || g.contacts != drawing.contacts
        || g.first_contact != drawing.first_contact
    {
        return whole(Rule::Identity, "the geometry is of another drawing");
    }
    primitives(&g.solids)?;
    let main = &g.solids[0];
    if main.name != "body" || main.role != Role::Body {
        return Err(solid(Rule::Identity, main, "the first solid is the body"));
    }
    let value = |id: &str| g.dimensions.get(id).copied().unwrap_or_default();
    let base = if drawing.template == Template::Header {
        -value("tail_length")
    } else {
        0
    };
    let [lo, hi] = g.bounds();
    if lo[0] != -hi[0] || lo[1] != -hi[1] {
        return whole(Rule::Datum, "the package is not centred on its origin");
    }
    if lo[2] != base || hi[2] != value("height") {
        return whole(
            Rule::Datum,
            "the lowest or highest point is not where the drawing has it",
        );
    }
    let reach = -drawing.reach..=drawing.reach;
    if let Some(s) = g.solids.iter().find(|s| {
        let b = s.shape.bounds();
        b.iter().flatten().any(|v| !reach.contains(v))
    }) {
        return Err(solid(
            Rule::Range,
            s,
            "the solid is outside the drawing's reach",
        ));
    }
    seats(drawing, g, base)?;
    let mut next = vec![Vec::new(); g.solids.len()];
    for (i, j, _) in touches(&g.solids)? {
        let (a, b) = (&g.solids[i], &g.solids[j]);
        if strangers(a, b) {
            return Err(between(Rule::Short, a, b, "two contacts touch"));
        }
        next[i].push(j);
        next[j].push(i);
    }
    let mut reached = vec![false; g.solids.len()];
    let mut open = vec![0];
    while let Some(i) = open.pop() {
        if !std::mem::replace(&mut reached[i], true) {
            open.extend(&next[i]);
        }
    }
    match reached.iter().position(|r| !r) {
        Some(i) => Err(solid(
            Rule::Detached,
            &g.solids[i],
            "the solid is not connected to the body",
        )),
        None => Ok(()),
    }
}

/// One feature of every contact stands at the base, centred on it and of its size.
fn seats(drawing: &Drawing, g: &Geometry, base: Coord) -> Result<(), Error> {
    let mut seated = BTreeSet::new();
    for s in &g.solids {
        let Some(id) = &s.contact else { continue };
        let Some(c) = drawing.contacts.iter().find(|c| c.id == *id) else {
            return Err(solid(Rule::Unknown, s, "the drawing has no such contact"));
        };
        let exposed = drawing.is_exposed(id);
        if (s.role == Role::ExposedPad) != exposed {
            return Err(solid(
                Rule::Identity,
                s,
                "the exposed pad is another contact",
            ));
        }
        let [lo, hi] = s.shape.bounds();
        // Header posts pass through the seat; everything else stands on it.
        if lo[2] > 0 {
            continue;
        }
        if lo[2] != base {
            return Err(solid(
                Rule::Seating,
                s,
                "the feature does not end at the seat",
            ));
        }
        if !seated.insert(id) {
            return Err(solid(Rule::Seating, s, "the contact has two seats"));
        }
        for (k, center, size) in [
            (0, c.center.x, c.size.width),
            (1, c.center.y, c.size.height),
        ] {
            if lo[k] + hi[k] != 2 * center {
                return Err(solid(
                    Rule::Seating,
                    s,
                    "the feature is not centred on its contact",
                ));
            }
            if (hi[k] - lo[k] - size).abs() > 2 * c.tolerance {
                return Err(solid(
                    Rule::Seating,
                    s,
                    "the feature is not within the size of its contact",
                ));
            }
        }
    }
    match drawing.contacts.iter().find(|c| !seated.contains(&c.id)) {
        Some(c) => Err(Error::new(
            Rule::Missing,
            Subject::Contact(c.id.clone()),
            "no feature stands on the seat",
        )),
        None => Ok(()),
    }
}

/// Compares solids with the ones a drawing gives, in order.
pub(super) fn same(expected: &[Primitive], given: &[Primitive]) -> Result<(), Error> {
    for (a, b) in expected.iter().zip(given) {
        if a != b {
            return Err(solid(
                Rule::Differs,
                b,
                &format!("expected {} with its drawn shape here", a.name),
            ));
        }
    }
    match (expected.get(given.len()), given.get(expected.len())) {
        (Some(s), _) => Err(solid(Rule::Missing, s, "the drawing has this solid")),
        (_, Some(s)) => Err(solid(Rule::Differs, s, "the drawing has no such solid")),
        _ => Ok(()),
    }
}
