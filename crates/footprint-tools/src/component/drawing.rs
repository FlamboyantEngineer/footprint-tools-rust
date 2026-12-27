//! The drawing: contacts, dimensions with their limits, and the choice of a value for each.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::Coord;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::template::{COPLANARITY, EXPOSED_SIDE, EXPOSED_SIDES};
use super::{Error, MAX_ID, Rule, Subject, Template};
use crate::Pick;
use crate::explicit::limits::{CONTACTS, MAX_FEATURE, MAX_POSITION};
use crate::explicit::{Contact, Envelope};

/// Most dependencies of one dimension.
const MAX_DEPENDENCIES: usize = 16;

/// A dimensioned package drawing.
///
/// Physical ids and centres come only from [`Drawing::contacts`]; lands play no part.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Drawing {
    /// The caller's name of the drawing or package.
    pub name: String,
    /// Its revision.
    pub revision: String,
    /// How the solids follow from the dimensions.
    pub template: Template,
    /// The physical contacts, in order: nominal centre and size in the package frame, and how
    /// far each edge may lie outside. A ball is a [`Contact::round`].
    pub contacts: Vec<Contact>,
    /// Id of the first contact.
    pub first_contact: String,
    /// Id of the exposed pad, for [`Template::NoLead`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub exposed_contact: Option<String>,
    /// The dimensions that [`Template::dimensions`] lists, each once, in any order. `coplanarity` may
    /// be left out, and an exposed pad that is not square has `exposed_width` (X) and `exposed_depth`
    /// (Y) in the place of `exposed_side`.
    pub dimensions: Vec<Dimension>,
    /// No coordinate of the package may lie farther from the origin than this, up to 500 mm.
    pub reach: Coord,
}

impl Drawing {
    /// The usual [`Drawing::reach`], 20 mm.
    pub const REACH: Coord = 20_000_000;

    /// A drawing without contacts and dimensions yet.
    pub fn new(name: impl Into<String>, revision: impl Into<String>, template: Template) -> Self {
        Self {
            name: name.into(),
            revision: revision.into(),
            template,
            contacts: Vec::new(),
            first_contact: String::new(),
            exposed_contact: None,
            dimensions: Vec::new(),
            reach: Self::REACH,
        }
    }

    /// Whether this is the exposed pad's id.
    pub(super) fn is_exposed(&self, id: &str) -> bool {
        self.exposed_contact.as_deref() == Some(id)
    }
}

/// What a dimension measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Feature {
    /// The body.
    Body,
    /// The arrangement of the contacts.
    Grid,
    /// The seated part of a contact.
    Contact,
    /// A formed lead.
    Lead,
    /// The exposed pad.
    ExposedPad,
    /// A solder ball.
    Ball,
    /// A post.
    Post,
    /// The housing of a header.
    Housing,
}

/// What a dimension is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Datum {
    /// The centre of the body.
    PackageCenter,
    /// The plane the contacts stand on.
    SeatingPlane,
    /// The centre of each contact.
    ContactCenter,
    /// The first contact.
    FirstContact,
}

/// How the limits of a dimension are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Tolerance {
    /// An exact value without tolerance: the three readings are equal.
    Basic,
    /// A minimum and a maximum around the nominal value.
    Bilateral,
}

/// A dimension of a drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Dimension {
    /// Its id, from [`Template::dimensions`].
    pub id: String,
    /// How its limits are given.
    pub tolerance: Tolerance,
    /// Minimum, nominal and maximum, nanometres.
    pub readings: [Coord; 3],
    /// Bounds on its difference to other dimensions.
    #[cfg_attr(feature = "serde", serde(default))]
    pub dependencies: Vec<Dependency>,
}

/// Bounds on a difference: the dimension that holds this, minus the named one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Dependency {
    /// Id of the dimension to subtract.
    pub id: String,
    /// Least difference.
    pub min: Coord,
    /// Greatest difference.
    pub max: Coord,
}

impl Dimension {
    /// A dimension with an exact value.
    ///
    /// # Errors
    /// When no template has a dimension of that id.
    pub fn basic(id: &str, value: Coord) -> Result<Self, Error> {
        Self::with(id, Tolerance::Basic, [value; 3])
    }

    /// A dimension that may lie `tolerance` to either side of `nominal`.
    ///
    /// # Errors
    /// When no template has a dimension of that id.
    pub fn bilateral(id: &str, nominal: Coord, tolerance: Coord) -> Result<Self, Error> {
        Self::with(
            id,
            Tolerance::Bilateral,
            [
                nominal.saturating_sub(tolerance),
                nominal,
                nominal.saturating_add(tolerance),
            ],
        )
    }

    fn with(id: &str, tolerance: Tolerance, values: [Coord; 3]) -> Result<Self, Error> {
        if super::template::meaning(id).is_none() {
            return Err(fail(Rule::Unknown, id, "no template has this dimension"));
        }
        Ok(Self {
            id: id.to_owned(),
            tolerance,
            readings: values,
            dependencies: Vec::new(),
        })
    }

    /// What it measures; `None` for an id that no template has.
    pub fn feature(&self) -> Option<Feature> {
        super::template::meaning(&self.id).map(|(feature, _)| feature)
    }

    /// What it is measured from; `None` for an id that no template has.
    pub fn datum(&self) -> Option<Datum> {
        super::template::meaning(&self.id).map(|(_, datum)| datum)
    }

    /// Bounds its difference to the dimension `id`.
    #[must_use]
    pub fn minus(mut self, id: impl Into<String>, min: Coord, max: Coord) -> Self {
        self.dependencies.push(Dependency {
            id: id.into(),
            min,
            max,
        });
        self
    }

    /// Minimum, nominal and maximum.
    ///
    /// # Errors
    /// When one is out of range or out of order.
    pub fn limits(&self) -> Result<[Coord; 3], Error> {
        let values = self.readings;
        let [min, nominal, max] = values;
        if values.iter().any(|v| !(0..=MAX_POSITION).contains(v)) {
            return Err(fail(Rule::Range, &self.id, "readings must be 0 to 500 mm"));
        }
        if min > nominal || nominal > max {
            return Err(fail(
                Rule::Limits,
                &self.id,
                "minimum, nominal and maximum are out of order",
            ));
        }
        if self.tolerance == Tolerance::Basic && min != max {
            return Err(fail(
                Rule::Limits,
                &self.id,
                "a basic dimension has one value",
            ));
        }
        Ok(values)
    }
}

/// Which value to take of every dimension.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Selection {
    /// All at their minimum, nominal or maximum.
    Pick(Pick),
    /// These values, by dimension id, and nominal for the others. At least one is needed.
    Custom(BTreeMap<String, Coord>),
}

fn fail(rule: Rule, id: &str, detail: impl Into<String>) -> Error {
    Error::new(rule, Subject::Dimension(id.to_owned()), detail)
}

/// Checks ids, positions and sizes of contacts, before any arithmetic on them.
pub(super) fn contacts(
    contacts: &[Contact],
    first: &str,
    reach: Coord,
    owner: &Subject,
) -> Result<(), Error> {
    if !CONTACTS.contains(&contacts.len()) {
        return Err(Error::new(
            Rule::Count,
            owner.clone(),
            "expected 1 to 2048 contacts",
        ));
    }
    let mut ids = BTreeSet::new();
    for c in contacts {
        if c.id.len() > MAX_ID {
            return Err(Error::new(
                Rule::Name,
                owner.clone(),
                "a contact id is longer than 64 bytes",
            ));
        }
        let fail = |rule, detail| Err(Error::new(rule, Subject::Contact(c.id.clone()), detail));
        if c.id.trim().is_empty() {
            return fail(Rule::Name, "a contact needs an id");
        }
        if !ids.insert(c.id.as_str()) {
            return fail(Rule::Duplicate, "the id is used twice");
        }
        let within = -reach..=reach;
        if !within.contains(&c.center.x) || !within.contains(&c.center.y) {
            return fail(Rule::Range, "the centre is too far from the origin");
        }
        for size in [c.size.width, c.size.height] {
            if !(1..=MAX_FEATURE).contains(&size) {
                return fail(Rule::Range, "dimensions must be 1 nm to 100 mm");
            }
            if !(0..=(size - 1) / 2).contains(&c.tolerance) {
                return fail(
                    Rule::Range,
                    "the tolerance must be at least 0 and below half of each dimension",
                );
            }
        }
        if c.envelope == Envelope::Circle && c.size.width != c.size.height {
            return fail(Rule::Shape, "a round contact needs one diameter");
        }
    }
    if !ids.contains(first) {
        return Err(Error::new(
            Rule::Missing,
            owner.clone(),
            "the first contact is not among the contacts",
        ));
    }
    Ok(())
}

/// Checks the drawing and takes a value of every dimension.
pub(super) fn select(
    drawing: &Drawing,
    selection: &Selection,
) -> Result<BTreeMap<String, Coord>, Error> {
    let whole = |rule, detail: &str| Err(Error::new(rule, Subject::Drawing, detail));
    if drawing.name.trim().is_empty() {
        return whole(Rule::Name, "a drawing needs a name");
    }
    if !(1..=MAX_POSITION).contains(&drawing.reach) {
        return whole(Rule::Range, "the reach must be 1 nm to 500 mm");
    }
    contacts(
        &drawing.contacts,
        &drawing.first_contact,
        drawing.reach,
        &Subject::Drawing,
    )?;
    if let Some(id) = &drawing.exposed_contact {
        if drawing.template != Template::NoLead {
            return whole(Rule::Layout, "only a no-lead package has an exposed pad");
        }
        if !drawing.contacts.iter().any(|c| c.id == *id) {
            return whole(
                Rule::Unknown,
                "the exposed contact is not among the contacts",
            );
        }
    }
    let limits = limits(drawing)?;
    if let Selection::Custom(values) = selection {
        if values.is_empty() {
            return whole(Rule::Selection, "a custom selection needs an override");
        }
        if let Some(id) = values.keys().find(|id| !limits.contains_key(id.as_str())) {
            return Err(fail(Rule::Unknown, id, "the drawing has no such dimension"));
        }
    }
    let mut out = BTreeMap::new();
    for (&id, &[min, nominal, max]) in &limits {
        let value = match selection {
            Selection::Pick(Pick::Min) => min,
            Selection::Pick(Pick::Nom) => nominal,
            Selection::Pick(Pick::Max) => max,
            Selection::Custom(values) => values.get(id).copied().unwrap_or(nominal),
        };
        if !(min..=max).contains(&value) || value % 2 != 0 {
            return Err(fail(
                Rule::Selection,
                id,
                format!("{value} nm is not an even value within {min} to {max} nm"),
            ));
        }
        out.insert(id.to_owned(), value);
    }
    for d in &drawing.dimensions {
        for bound in &d.dependencies {
            let difference = out[&d.id] - out[&bound.id];
            if !(bound.min..=bound.max).contains(&difference) {
                return Err(fail(
                    Rule::Dependency,
                    &d.id,
                    format!(
                        "the difference is {difference} nm, not {} to {} nm",
                        bound.min, bound.max
                    ),
                )
                .with(Subject::Dimension(bound.id.clone())));
            }
        }
    }
    Ok(out)
}

/// The limits of every dimension: exactly those of the template, each once and with its meaning.
fn limits(drawing: &Drawing) -> Result<BTreeMap<&str, [Coord; 3]>, Error> {
    let has = |id: &str| drawing.dimensions.iter().any(|d| d.id == id);
    // The exposed pad has one side, or two that differ.
    let sides = EXPOSED_SIDES.iter().any(|id| has(id)) && !has(EXPOSED_SIDE);
    let mut expected: Vec<&str> = Vec::new();
    for &id in drawing
        .template
        .dimensions(drawing.exposed_contact.is_some())
    {
        if id == EXPOSED_SIDE && sides {
            expected.extend(EXPOSED_SIDES);
        } else if id != COPLANARITY || has(id) {
            expected.push(id);
        }
    }
    if drawing.dimensions.len() > expected.len() + 1 {
        return Err(Error::new(
            Rule::Count,
            Subject::Drawing,
            format!("this template has {} dimensions", expected.len()),
        ));
    }
    let mut limits = BTreeMap::new();
    for d in &drawing.dimensions {
        if !expected.contains(&d.id.as_str()) {
            return Err(fail(
                Rule::Unknown,
                &d.id,
                "the template has no such dimension",
            ));
        }
        if limits.insert(d.id.as_str(), d.limits()?).is_some() {
            return Err(fail(Rule::Duplicate, &d.id, "the dimension is given twice"));
        }
    }
    if let Some(id) = expected.iter().find(|id| !limits.contains_key(*id)) {
        return Err(fail(Rule::Missing, id, "the template needs this dimension"));
    }
    for d in &drawing.dimensions {
        if d.dependencies.len() > MAX_DEPENDENCIES {
            return Err(fail(Rule::Count, &d.id, "at most 16 dependencies"));
        }
        let mut seen = BTreeSet::new();
        for bound in &d.dependencies {
            let bad = |rule, detail| {
                Err(fail(rule, &d.id, detail).with(Subject::Dimension(bound.id.clone())))
            };
            if bound.id == d.id || !limits.contains_key(bound.id.as_str()) {
                return bad(Rule::Unknown, "a dependency names another dimension");
            }
            if !seen.insert(bound.id.as_str()) {
                return bad(Rule::Duplicate, "the dependency is given twice");
            }
            if bound.min > bound.max {
                return bad(
                    Rule::Limits,
                    "the bounds of the difference are out of order",
                );
            }
        }
    }
    Ok(limits)
}
