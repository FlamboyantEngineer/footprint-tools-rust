//! Rules that turn dimensions into solids. Adjoining blocks share faces, never volume.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::Coord;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{Datum, Drawing, Error, Feature, Geometry, Primitive, Role, Rule, Shape, Subject};
use crate::explicit::{Contact, Envelope};

/// How a package is put together. Bends are square steps: for rounded leads and reflowed
/// joints, see the families of [`crate::generate`].
///
/// Contacts leave the body on the side where they reach out farthest. `E` is the edge of the
/// body on that side, `heel` and `toe` the inner and outer end of the seated contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Template {
    /// Formed leads on two or four sides (SOIC, QFP, SOT). Each is a `foot` on the seat, a
    /// `riser` above its heel and a `shoulder` into the middle of the body.
    GullWing,
    /// A chip with a `contact` under each end and a `cap` up its side.
    WrappedChip,
    /// Terminals under the edge of the body, a `flank` each, and an optional `exposed` pad.
    NoLead,
    /// Full balls between seat and body, on a grid.
    BallGrid,
    /// Two columns of square posts through a housing, which is a central strip `body` with a
    /// rail on either side and a web between every two posts.
    Header,
}

/// How far the contacts may lie apart in height, which a drawing need not give.
pub(super) const COPLANARITY: &str = "coplanarity";
/// Both sides of a square exposed pad.
pub(super) const EXPOSED_SIDE: &str = "exposed_side";
/// The sides of one that is not square, along X and Y.
pub(super) const EXPOSED_SIDES: [&str; 2] = ["exposed_width", "exposed_depth"];

/// What each dimension measures, and from where.
const MEANINGS: [(&str, Feature, Datum); 17] = [
    ("ball_diameter", Feature::Ball, Datum::ContactCenter),
    ("body_depth", Feature::Body, Datum::PackageCenter),
    ("body_width", Feature::Body, Datum::PackageCenter),
    ("contact_length", Feature::Contact, Datum::ContactCenter),
    ("contact_thickness", Feature::Contact, Datum::SeatingPlane),
    ("contact_width", Feature::Contact, Datum::ContactCenter),
    (COPLANARITY, Feature::Grid, Datum::SeatingPlane),
    (EXPOSED_SIDES[1], Feature::ExposedPad, Datum::ContactCenter),
    (EXPOSED_SIDE, Feature::ExposedPad, Datum::ContactCenter),
    (EXPOSED_SIDES[0], Feature::ExposedPad, Datum::ContactCenter),
    ("height", Feature::Body, Datum::SeatingPlane),
    ("housing_height", Feature::Housing, Datum::SeatingPlane),
    ("lead_thickness", Feature::Lead, Datum::ContactCenter),
    ("pitch", Feature::Grid, Datum::FirstContact),
    ("post_size", Feature::Post, Datum::ContactCenter),
    ("standoff", Feature::Body, Datum::SeatingPlane),
    ("tail_length", Feature::Post, Datum::SeatingPlane),
];

pub(super) fn meaning(id: &str) -> Option<(Feature, Datum)> {
    let (_, feature, datum) = MEANINGS.iter().find(|m| m.0 == id)?;
    Some((*feature, *datum))
}

impl Template {
    /// The ids of the dimensions a drawing gives for this template; `exposed` for a no-lead
    /// package with an exposed pad.
    ///
    /// All have `body_width` (X), `body_depth` (Y), `height` (seat to highest point), `pitch`
    /// (between neighbouring contacts) and `coplanarity`, which may be left out and must be zero as
    /// every contact stands on the seat. `contact_length` runs away from the body and `contact_width` along
    /// it. `standoff` is the underside of the body above the seat; `lead_thickness` the sheet
    /// of formed leads; `exposed_side` can be two dimensions, `exposed_width` (X) and `exposed_depth`
    /// (Y), instead; `housing_height` the insulator of a header, `tail_length` what is below.
    pub fn dimensions(self, exposed: bool) -> &'static [&'static str] {
        match self {
            Template::GullWing => &[
                "body_width",
                "body_depth",
                "height",
                "pitch",
                "coplanarity",
                "contact_length",
                "contact_width",
                "standoff",
                "lead_thickness",
            ],
            Template::NoLead if exposed => &[
                "body_width",
                "body_depth",
                "height",
                "pitch",
                "coplanarity",
                "contact_length",
                "contact_width",
                "contact_thickness",
                "exposed_side",
            ],
            Template::WrappedChip | Template::NoLead => &[
                "body_width",
                "body_depth",
                "height",
                "pitch",
                "coplanarity",
                "contact_length",
                "contact_width",
                "contact_thickness",
            ],
            Template::BallGrid => &[
                "body_width",
                "body_depth",
                "height",
                "pitch",
                "coplanarity",
                "ball_diameter",
            ],
            Template::Header => &[
                "body_width",
                "body_depth",
                "height",
                "pitch",
                "coplanarity",
                "housing_height",
                "post_size",
                "tail_length",
            ],
        }
    }
}

type Span = [Coord; 2];

fn about(center: Coord, width: Coord) -> Span {
    [center - width / 2, center + width / 2]
}

fn block(x: Span, y: Span, z: Span) -> Shape {
    Shape::Block {
        min: [x[0], y[0], z[0]],
        max: [x[1], y[1], z[1]],
    }
}

fn body(name: impl Into<String>, shape: Shape) -> Primitive {
    Primitive {
        name: name.into(),
        role: Role::Body,
        contact: None,
        shape,
    }
}

fn layout(c: &Contact, detail: &str) -> Error {
    Error::new(Rule::Layout, Subject::Contact(c.id.clone()), detail)
}

fn wrong(id: &str, detail: &str) -> Error {
    Error::new(Rule::Layout, Subject::Dimension(id.to_owned()), detail)
}

/// Values of the selected dimensions. [`super::drawing::select`] has made sure that all of the
/// template's are there, even and at most 500 mm, so sums of a few cannot overflow.
struct Values(BTreeMap<String, Coord>);

impl Values {
    fn get(&self, id: &str) -> Coord {
        self.0.get(id).copied().unwrap_or_default()
    }
}

pub(super) fn build(drawing: &Drawing, values: BTreeMap<String, Coord>) -> Result<Geometry, Error> {
    let v = Values(values);
    if v.get(COPLANARITY) != 0 {
        return Err(wrong(COPLANARITY, "every contact stands on the seat"));
    }
    if v.get("pitch") == 0 {
        return Err(wrong("pitch", "the pitch must be more than 0"));
    }
    let round = drawing.template == Template::BallGrid;
    if let Some(c) = (drawing.contacts.iter()).find(|c| (c.envelope == Envelope::Circle) != round) {
        return Err(layout(
            c,
            "balls are round contacts, all others rectangular",
        ));
    }
    let solids = match drawing.template {
        Template::BallGrid => balls(drawing, &v)?,
        Template::Header => header(drawing, &v)?,
        _ => perimeter(drawing, &v)?,
    };
    Ok(Geometry {
        name: drawing.name.clone(),
        revision: drawing.revision.clone(),
        dimensions: v.0,
        contacts: drawing.contacts.clone(),
        first_contact: drawing.first_contact.clone(),
        solids,
    })
}

fn molded(v: &Values, bottom: Coord) -> Primitive {
    body(
        "body",
        block(
            about(0, v.get("body_width")),
            about(0, v.get("body_depth")),
            [bottom, v.get("height")],
        ),
    )
}

fn feature(c: &Contact, suffix: &str, role: Role, shape: Shape) -> Primitive {
    Primitive {
        name: format!("pin-{}-{suffix}", c.id),
        role,
        contact: Some(c.id.clone()),
        shape,
    }
}

fn balls(drawing: &Drawing, v: &Values) -> Result<Vec<Primitive>, Error> {
    let (pitch, diameter) = (v.get("pitch"), v.get("ball_diameter"));
    let origin = drawing.contacts[0].center;
    let mut solids = vec![molded(v, diameter)];
    for c in &drawing.contacts {
        if (c.center.x - origin.x) % pitch != 0 || (c.center.y - origin.y) % pitch != 0 {
            return Err(layout(c, "the ball is off the grid of the pitch"));
        }
        let radius = diameter / 2;
        let center = [c.center.x, c.center.y, radius];
        solids.push(feature(
            c,
            "ball",
            Role::Ball,
            Shape::Sphere { center, radius },
        ));
    }
    Ok(solids)
}

/// The side of the body a contact leaves from: whether along X, and the sign.
fn side(c: &Contact, nominal: [Coord; 2]) -> Result<(bool, Coord), Error> {
    let [x, y] = [c.center.x, c.center.y];
    // Twice the distance past the edge of the body, to stay on the grid.
    let out = [2 * x.abs() - nominal[0], 2 * y.abs() - nominal[1]];
    let along_x = out[0] > out[1];
    let radial = if along_x { x } else { y };
    if out[0] == out[1] || radial == 0 {
        return Err(layout(c, "the contact belongs to no side of the body"));
    }
    Ok((along_x, radial.signum()))
}

fn perimeter(drawing: &Drawing, v: &Values) -> Result<Vec<Primitive>, Error> {
    // The side must not depend on the selection.
    let nominal = |id: &str| {
        (drawing.dimensions.iter())
            .find(|d| d.id == id)
            .map_or(Ok(0), |d| d.limits().map(|l| l[1]))
    };
    let nominal = [nominal("body_width")?, nominal("body_depth")?];
    let gull = drawing.template == Template::GullWing;
    let bottom = v.get(if gull {
        "standoff"
    } else {
        "contact_thickness"
    });
    let top = v.get("height");
    let mut solids = vec![molded(v, bottom)];
    let mut rows: BTreeMap<(bool, Coord), Vec<&Contact>> = BTreeMap::new();
    for c in &drawing.contacts {
        let thickness = v.get("contact_thickness");
        if drawing.is_exposed(&c.id) {
            let [width, depth] = EXPOSED_SIDES.map(|id| match v.get(EXPOSED_SIDE) {
                0 => v.get(id),
                side => side,
            });
            solids.push(feature(
                c,
                "exposed",
                Role::ExposedPad,
                block(
                    about(c.center.x, width),
                    about(c.center.y, depth),
                    [0, thickness],
                ),
            ));
            continue;
        }
        let (along_x, sign) = side(c, nominal)?;
        rows.entry((along_x, sign)).or_default().push(c);
        let (radial, tangential, edge) = if along_x {
            (c.center.x, c.center.y, v.get("body_width") / 2)
        } else {
            (c.center.y, c.center.x, v.get("body_depth") / 2)
        };
        let across = about(tangential, v.get("contact_width"));
        let [heel, toe] = about(radial.abs(), v.get("contact_length"));
        let mut emit = |suffix: &str, from: Coord, to: Coord, z: Span| {
            let along = if sign < 0 { [-to, -from] } else { [from, to] };
            let (x, y) = if along_x {
                (along, across)
            } else {
                (across, along)
            };
            solids.push(feature(c, suffix, Role::Terminal, block(x, y, z)));
        };
        match drawing.template {
            Template::WrappedChip => {
                emit("contact", heel, toe, [0, thickness]);
                emit("cap", edge, toe, [thickness, top]);
            }
            Template::NoLead => emit("flank", heel, toe, [0, thickness]),
            _ => {
                let gauge = v.get("lead_thickness");
                if heel + gauge > toe {
                    return Err(wrong(
                        "lead_thickness",
                        "the lead is thicker than its foot is long",
                    ));
                }
                let shoulder = (bottom + top - gauge) / 2;
                emit("foot", heel, toe, [0, gauge]);
                emit("riser", heel, heel + gauge, [gauge, shoulder + gauge]);
                emit("shoulder", edge, heel, [shoulder, shoulder + gauge]);
            }
        }
    }
    check_pitch(drawing, rows, v.get("pitch"))?;
    Ok(solids)
}

/// Contacts of a row lie whole pitches apart, so that some may be missing. Where every row has
/// one contact, the pitch is what separates the two nearest.
fn check_pitch(
    drawing: &Drawing,
    rows: BTreeMap<(bool, Coord), Vec<&Contact>>,
    pitch: Coord,
) -> Result<(), Error> {
    let mut single = true;
    for ((along_x, _), row) in rows {
        let at = |c: &Contact| if along_x { c.center.y } else { c.center.x };
        for c in &row[1..] {
            single = false;
            if (at(c) - at(row[0])) % pitch != 0 {
                return Err(layout(c, "the contact is off the pitch of its row"));
            }
        }
    }
    let first = (drawing.contacts.iter()).find(|c| !drawing.is_exposed(&c.id));
    let Some(first) = first.filter(|_| single) else {
        return Ok(());
    };
    let nearest = (drawing.contacts.iter())
        .filter(|c| c.id != first.id && !drawing.is_exposed(&c.id))
        .map(|c| {
            let (x, y) = (c.center.x - first.center.x, c.center.y - first.center.y);
            x.abs().max(y.abs())
        })
        .min();
    if nearest.is_some_and(|d| d != pitch) {
        return Err(wrong("pitch", "the contacts are not this far apart"));
    }
    Ok(())
}

fn header(drawing: &Drawing, v: &Values) -> Result<Vec<Primitive>, Error> {
    let (pitch, size) = (v.get("pitch"), v.get("post_size"));
    let rows = drawing.contacts.len() / 2;
    // From the lowest row up; whole numbers, as the pitch is even.
    let ys: Vec<Coord> = (0..rows)
        .map(|i| (2 * i as Coord + 1 - rows as Coord) * (pitch / 2))
        .collect();
    let mut free: BTreeSet<[Coord; 2]> = (ys.iter())
        .flat_map(|y| [[-pitch / 2, *y], [pitch / 2, *y]])
        .collect();
    for c in &drawing.contacts {
        if !free.remove(&[c.center.x, c.center.y]) {
            return Err(layout(
                c,
                "the posts must fill two columns, one pitch apart and centred on the body",
            ));
        }
    }
    let (gap, outer) = ((pitch - size) / 2, pitch / 2 + size / 2);
    let [half, depth] = ["body_width", "body_depth"].map(|id| v.get(id) / 2);
    let z = [0, v.get("housing_height")];
    let mut solids = vec![body("body", block([-gap, gap], [-depth, depth], z))];
    for (name, rail, bore) in [
        ("left", [-half, -outer], [-outer, -gap]),
        ("right", [outer, half], [gap, outer]),
    ] {
        solids.push(body(
            format!("body-{name}"),
            block(rail, [-depth, depth], z),
        ));
        let mut from = -depth;
        for (i, y) in ys.iter().enumerate() {
            let [lo, hi] = about(*y, size);
            solids.push(body(format!("body-{name}-{i}"), block(bore, [from, lo], z)));
            from = hi;
        }
        solids.push(body(
            format!("body-{name}-{rows}"),
            block(bore, [from, depth], z),
        ));
    }
    for c in &drawing.contacts {
        solids.push(feature(
            c,
            "post",
            Role::Terminal,
            block(
                about(c.center.x, size),
                about(c.center.y, size),
                [-v.get("tail_length"), v.get("height")],
            ),
        ));
    }
    Ok(solids)
}
