//! From a package name to a spec with every dimension filled in.
//!
//! [`find`] reads IPC-7351 and IPC-7352 names (`SOIC127P600X175-8N`), the ids and other names of
//! the built-in outlines (`MS-012-AA`, `SOT-323`), names as datasheets and the KiCad libraries
//! have them (`SOIC-8`, `QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm`) and chip sizes (`0603`,
//! `R_0603_1608Metric`).
//!
//! No name holds every dimension of a package. What it leaves out comes from the built-in outline
//! that fits it, or is a usual value for its pitch and size, and [`Candidate::origins`] says which
//! is which: a datasheet's own rows should replace whatever is [`Origin::Assumed`].

mod assume;
mod common;
mod ipc;
mod parts;
mod template;
mod usual;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::dim::{Dim, Table};
use crate::jedec::{self, Outline};
use crate::spec::{Family, Naming, PinMap, Settings, Spec};
use crate::{Error, Pick, generate_with, ipc::Density};

/// Longest name that is read, in bytes.
pub const MAX_NAME: usize = 128;

/// Where a dimension of a [`Candidate`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The name gives its nominal value, or for a height the maximum. Its tolerance is that of the
    /// standard, or a usual one.
    Name,
    /// The built-in outline of a standard gives it.
    Standard,
    /// A usual value for a package of this kind and size, which neither gives.
    Assumed,
}

/// A package that a name can mean.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    /// The id of the built-in outline, or the name as it was given.
    pub name: String,
    /// The package in a few words.
    pub description: String,
    /// The standard and variation, when it is a built-in outline.
    pub standard: Option<String>,
    /// The package, with its family and every row that the family needs. Change any row of
    /// [`Spec::dims`] and generate it.
    pub spec: Spec,
    /// Where each row of [`Spec::dims`] comes from, by symbol.
    pub origins: BTreeMap<String, Origin>,
    /// What to check, in plain sentences.
    pub notes: Vec<String>,
}

/// The packages a name can mean, the likeliest first; never none.
///
/// ```
/// use footprint_tools::lookup::{self, Origin};
///
/// let found = lookup::find("SOIC127P600X175-8N")?;
/// assert_eq!(found[0].name, "MS-012-AA");
/// assert_eq!(found[0].origins["e"], Origin::Name);
/// assert_eq!(found[0].origins["b"], Origin::Standard);
///
/// // A name that leaves the size open has several candidates.
/// assert!(lookup::find("LQFP-64")?.len() > 0);
///
/// let error = lookup::find("SOIC-9").unwrap_err();
/// assert!(error.to_string().contains("even number"), "{error}");
/// # Ok::<(), footprint_tools::Error>(())
/// ```
///
/// # Errors
/// [`Error::UnknownName`] with the reason, when no package can be made from the name.
pub fn find(name: &str) -> Result<Vec<Candidate>, Error> {
    let name = name.trim();
    if name.is_empty() {
        return unknown("it is empty");
    }
    if name.len() > MAX_NAME {
        return unknown(format!("it is longer than {MAX_NAME} characters"));
    }
    let text = name.to_uppercase().replace('×', "X").replace(',', ".");
    if !text.is_ascii() {
        return unknown(format!(
            "{name:?} has other characters than letters and digits"
        ));
    }
    let named = common::outlines(&text);
    if !named.is_empty() {
        return Ok(titled(named, name));
    }
    if let Some(found) = by_own_pads(&text) {
        return Ok(titled(found, name));
    }
    if let Some(found) = ipc::read(&text) {
        return found.map(|c| titled(c, name));
    }
    common::read(&text).map(|c| titled(c, name))
}

/// The built-in outlines with pads of their own that generate a footprint of this name: what their
/// family makes of a name has none of those pads.
fn by_own_pads(text: &str) -> Option<Vec<Candidate>> {
    static NAMES: OnceLock<Vec<([String; 2], Outline)>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        (jedec::all().into_iter())
            .filter(Outline::has_own_pads)
            .filter_map(|o| {
                let spec = Spec {
                    jedec: Some(o.id.clone()),
                    ..Spec::default()
                };
                let named = |naming| {
                    let settings = Settings {
                        naming,
                        ..Settings::default()
                    };
                    generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings)
                        .map(|g| g.footprint.name.to_uppercase())
                };
                Some(([named(Naming::Ipc).ok()?, named(Naming::Kicad).ok()?], o))
            })
            .collect()
    });
    let level = Density::ALL
        .into_iter()
        .find(|d| text.ends_with(d.suffix()));
    let stem = |name: &str| name.strip_suffix(char::is_alphabetic).map(str::to_owned);
    let found: Vec<Candidate> = (names.iter())
        .filter_map(|([ipc, kicad], o)| {
            // The last letter of an IPC name is the density level.
            let same = level.is_some() && stem(ipc) == stem(text);
            if !same && kicad != text {
                return None;
            }
            let mut c = common::plain(o);
            c.spec.footprint.ipc.density = level.filter(|_| same);
            Some(c)
        })
        .collect();
    (!found.is_empty()).then_some(found)
}

/// The prefixes of the IPC names that [`find`] reads, those with the same fields behind them
/// together.
pub fn prefixes() -> impl Iterator<Item = &'static [&'static str]> {
    ipc::prefixes().chain(template::prefixes())
}

/// Gives candidates that are no built-in outline the name they were asked for by, and all of them
/// rows without the noise of the sums they come from.
fn titled(mut found: Vec<Candidate>, name: &str) -> Vec<Candidate> {
    for c in &mut found {
        if c.name.is_empty() {
            name.clone_into(&mut c.name);
        }
        for d in c.spec.dims.0.values_mut() {
            for v in [&mut d.min, &mut d.nom, &mut d.max].into_iter().flatten() {
                *v = (*v * 1e6).round() / 1e6;
            }
        }
    }
    found
}

fn unknown<T>(why: impl Into<String>) -> Result<T, Error> {
    Err(Error::UnknownName(why.into()))
}

/// What a name says about a package.
#[derive(Debug, Clone)]
struct Named {
    family: Family,
    /// Leads without the exposed pad.
    pins: usize,
    /// Nominal values by symbol.
    given: Vec<(&'static str, f64)>,
    /// The greatest height.
    height: Option<f64>,
    /// Whether it has an exposed pad.
    exposed: bool,
    density: Option<Density>,
    /// Whether the terminals under it stop short of the edge of the body.
    set_in: bool,
    /// Positions without a lead.
    missing: Vec<String>,
    /// What to say of contacts that are left out, when no outline says which.
    left_out: Option<String>,
    /// Whether the name says how many rows and columns its grid has.
    grid: bool,
    notes: Vec<String>,
}

impl Named {
    fn new(family: Family) -> Self {
        Named {
            pins: family.positions(),
            family,
            given: Vec::new(),
            height: None,
            exposed: false,
            density: None,
            set_in: false,
            missing: Vec::new(),
            left_out: None,
            grid: true,
            notes: Vec::new(),
        }
    }

    fn get(&self, symbol: &str) -> Option<f64> {
        self.given.iter().find(|g| g.0 == symbol).map(|g| g.1)
    }
}

/// How far a nominal value of a name may be from the outline's to mean the same package.
fn slack(family: &Family) -> f64 {
    match family {
        // Chip codes are in tenths of a millimetre, and 0805 is 1.25 mm wide.
        Family::Chip { .. } | Family::MoldedFlat { .. } | Family::Melf { .. } => 0.11,
        Family::Can { .. } => 0.21,
        _ => 0.051,
    }
}

/// The packages that fit what a name says: the built-in outlines of `kind` with these pins and
/// sizes, or one of usual dimensions.
fn complete(n: &Named, fits: impl Fn(&Outline) -> bool) -> Vec<Candidate> {
    let slack = slack(&n.family);
    let mut found: Vec<(f64, &Outline)> = jedec::built_in()
        .iter()
        .filter(|o| {
            let any_grid = !n.grid && same_contacts(&o.family, &n.family);
            (any_grid || alike(&o.family, &n.family)) && fits(o) && o.pin_count() == n.pins
        })
        .filter_map(|o| {
            let t = o.table();
            let mut off = 0.0;
            for (symbol, v) in &n.given {
                let bent = matches!(n.family, Family::Axial { .. }) && *symbol == "e";
                if matches!(*symbol, "D2" | "E2") || (bent && t.get("e").is_none()) {
                    continue;
                }
                let d = (t.get(symbol)?.nominal() - v).abs();
                if d > slack {
                    return None;
                }
                off += d;
            }
            if let (Some(h), Some(a)) = (n.height, height_row(&n.family, &t)) {
                off += (a.maximum() - h).abs();
            }
            Some((off, o))
        })
        .collect();
    // Sizes for this kind of chip go before those for any.
    let own = |o: &Outline| o.family() == n.family;
    if matches!(n.family, Family::Chip { .. }) && found.iter().any(|f| own(f.1)) {
        found.retain(|f| own(f.1));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    // One that fits to the hundredth leaves no doubt about the others.
    let given = !n.given.is_empty() && n.height.is_some();
    if given && found.first().is_some_and(|f| f.0 < 0.011) {
        found.retain(|f| f.0 < 0.011);
    }
    if found.is_empty() {
        return vec![assumed(n)];
    }
    found.iter().map(|(_, o)| standard(o, n)).collect()
}

/// Whether both are grids of the same contacts, whatever their rows and columns.
fn same_contacts(a: &Family, b: &Family) -> bool {
    match (a, b) {
        (Family::Bga { .. }, Family::Bga { .. }) => true,
        (Family::GridArray { prefix: a, .. }, Family::GridArray { prefix: b, .. }) => a == b,
        _ => false,
    }
}

/// Whether two families are the same but for the prefix of their names.
fn alike(a: &Family, b: &Family) -> bool {
    match (a, b) {
        (Family::MoldedFlat { prefix: a }, Family::MoldedFlat { prefix: b }) => {
            a.starts_with("SO") == b.starts_with("SO")
        }
        (Family::Tab { prefix: a, .. }, Family::Tab { prefix: b, .. })
        | (Family::RoundCan { prefix: a, .. }, Family::RoundCan { prefix: b, .. })
        | (Family::DualInLine { prefix: a, .. }, Family::DualInLine { prefix: b, .. })
        | (Family::SingleInLine { prefix: a, .. }, Family::SingleInLine { prefix: b, .. })
        | (Family::SmallOutline { prefix: a, .. }, Family::SmallOutline { prefix: b, .. }) => {
            a == b
        }
        // Positions left out do not count: an SOT-23 has six.
        (Family::GullWingDual { .. }, Family::GullWingDual { .. })
        // How the leads share the sides is a guess of the name's reader.
        | (Family::GullWingQuad { .. }, Family::GullWingQuad { .. })
        | (Family::NoLeadQuad { .. }, Family::NoLeadQuad { .. })
        => true,
        (
            Family::ChipCarrier { prefix: a, .. },
            Family::ChipCarrier { prefix: b, .. },
        ) => a == b,
        // The sizes of resistors are those of any chip.
        (Family::Chip { prefix }, Family::Chip { .. }) if prefix == "RESC" => true,
        _ => a == b,
    }
}

/// The row that holds the overall height.
fn height_row(family: &Family, t: &Table) -> Option<Dim> {
    t.get(height_symbol(family)?).copied()
}

/// The symbol of the height that a name gives, where the family has one.
fn height_symbol(family: &Family) -> Option<&'static str> {
    match family {
        Family::Chip { .. } => Some("T"),
        // A cylinder is as high as wide, and axial names have the height among the sizes.
        Family::Melf { .. } | Family::Axial { .. } => None,
        _ => Some("A"),
    }
}

/// A row moved to another nominal value, with its tolerances, unless it is as `near` already.
fn moved(d: &Dim, nominal: f64, near: f64) -> Dim {
    let by = nominal - d.nominal();
    if by.abs() < near {
        return *d;
    }
    let to = |v: f64| ((v + by) * 1e4).round() / 1e4;
    Dim {
        min: d.min.map(to),
        nom: d.nom.map(to),
        max: d.max.map(to),
        qualifier: d.qualifier,
    }
}

/// The candidate of an outline, with what the name says about it.
fn standard(o: &Outline, n: &Named) -> Candidate {
    let mut table = o.table();
    let mut origins: BTreeMap<String, Origin> = (table.0.keys())
        .map(|k| {
            let origin = if o.is_typical(k) {
                Origin::Assumed
            } else {
                Origin::Standard
            };
            (k.clone(), origin)
        })
        .collect();
    let mut notes = n.notes.clone();
    if n.left_out.is_some() {
        notes.push(
            "the empty positions are those of the outline: compare them with the part".into(),
        );
    }
    let pad = n.family.takes_exposed_pad();
    if pad && !n.exposed && n.given.iter().any(|g| g.0 == "e") && table.0.remove("D2").is_some() {
        table.0.remove("E2");
        origins.retain(|k, _| k != "D2" && k != "E2");
        notes.push("the name has no exposed pad: give D2 and E2 if the part has one".into());
    }
    // Chip codes have one decimal only.
    let chip = matches!(n.family, Family::Chip { .. } | Family::Melf { .. });
    for (symbol, v) in &n.given {
        let near = if chip && matches!(*symbol, "L" | "W" | "D") {
            0.051
        } else {
            0.006
        };
        let row = match table.get(symbol) {
            Some(d) => moved(d, *v, near),
            None => Dim::basic(*v),
        };
        table.set(symbol, row);
        origins.insert((*symbol).into(), Origin::Name);
    }
    if let (Some(h), Some(symbol)) = (n.height, height_symbol(&n.family)) {
        let same = (table.get(symbol)).is_some_and(|a| (a.maximum() - h).abs() < 0.006);
        if !same {
            let row = match (symbol, table.get(symbol)) {
                (_, Some(t)) if symbol == "T" || t.min.is_some() => {
                    moved(t, h - (t.maximum() - t.nominal()), 0.006)
                }
                _ => Dim::max_only(h),
            };
            table.set(symbol, row);
            // The body's own thickness is that of another height.
            table.0.remove("A2");
            origins.remove("A2");
        }
        origins.insert(symbol.into(), Origin::Name);
    }
    let family = match (&n.family, o.family()) {
        // The name's own prefix, but the outline's positions.
        (Family::Chip { prefix }, _) => Family::Chip {
            prefix: prefix.clone(),
        },
        (Family::MoldedFlat { prefix }, _) => Family::MoldedFlat {
            prefix: prefix.clone(),
        },
        (_, own) => own,
    };
    let other_part = matches!(n.family, Family::Chip { .. }) && n.family != o.family();
    if other_part && n.height.is_none() {
        let width = table.get("W").map_or(0.5, Dim::nominal);
        table.set("T", assume::chip_height(width));
        origins.insert("T".into(), Origin::Assumed);
        notes.push("the height T is a guess: chip sizes do not fix it".into());
    }
    if origins.values().any(|o| *o == Origin::Assumed) {
        let rows: Vec<&str> = (origins.iter())
            .filter(|(_, o)| **o == Origin::Assumed)
            .map(|(k, _)| k.as_str())
            .collect();
        notes.push(format!(
            "usual values, to be checked against the datasheet: {}",
            rows.join(", ")
        ));
    }
    let mut spec = Spec {
        jedec: Some(o.id.clone()),
        // The outline gives the numbers only to a family of its own.
        pins: if family == o.family() {
            PinMap::default()
        } else {
            o.pins()
        },
        family: Some(family),
        dims: table,
        ..Spec::default()
    };
    spec.pins.exposed.omit =
        pad && !spec.dims.0.contains_key("D2") && o.table().get("D2").is_some();
    spec.footprint.ipc.density = n.density;
    Candidate {
        name: o.id.clone(),
        description: o.description.clone(),
        standard: Some(o.standard.to_owned()),
        spec,
        origins,
        notes,
    }
}

/// A package that no outline fits: what the name says, and usual values for the rest.
fn assumed(n: &Named) -> Candidate {
    let mut table = Table::default();
    let mut origins = BTreeMap::new();
    for (symbol, v) in &n.given {
        table.set(symbol, Dim::basic(*v));
        origins.insert((*symbol).to_owned(), Origin::Name);
    }
    if let (Some(h), Some(symbol)) = (n.height, height_symbol(&n.family)) {
        table.set(symbol, Dim::max_only(h));
        origins.insert(symbol.to_owned(), Origin::Name);
    }
    assume::fill(n, &mut table);
    for k in table.0.keys() {
        origins.entry(k.clone()).or_insert(Origin::Assumed);
    }
    let rows: Vec<&str> = (origins.iter())
        .filter(|(_, o)| **o == Origin::Assumed)
        .map(|(k, _)| k.as_str())
        .collect();
    let mut notes = n.notes.clone();
    notes.extend(n.left_out.clone());
    notes
        .push("no built-in outline has these dimensions, and the tolerances are usual ones".into());
    if !rows.is_empty() {
        notes.push(format!(
            "usual values, to be checked against the datasheet: {}",
            rows.join(", ")
        ));
    }
    let mut spec = Spec {
        family: Some(n.family.clone()),
        dims: table,
        ..Spec::default()
    };
    spec.pins.missing.clone_from(&n.missing);
    spec.footprint.ipc.density = n.density;
    Candidate {
        name: String::new(),
        description: describe(&n.family, n.pins),
        standard: None,
        spec,
        origins,
        notes,
    }
}

fn describe(family: &Family, pins: usize) -> String {
    let what = match family {
        Family::Chip { .. } => return "Chip".into(),
        Family::MoldedFlat { .. } => return "Molded two-terminal part".into(),
        Family::GullWingDual { .. } => "gull-wing leads on two sides",
        Family::GullWingQuad { .. } => "gull-wing leads on four sides",
        Family::NoLeadDual { .. } => "terminals under two sides",
        Family::NoLeadQuad { .. } => "terminals under four sides",
        Family::Bga { .. } => "balls on a grid",
        Family::Melf { .. } => return "Cylindrical part with end caps (MELF)".into(),
        Family::Can { prefix } if prefix.starts_with("XTAL") => {
            return "Surface-mount crystal can".into();
        }
        Family::Can { prefix } if prefix.starts_with("IND") => {
            return "Shielded inductor".into();
        }
        Family::Can { .. } => return "Aluminium electrolytic capacitor".into(),
        Family::Axial { vertical: true, .. } => return "Axial part, standing".into(),
        Family::Axial { prefix, .. } if prefix.starts_with("JUMP") => return "Wire jumper".into(),
        Family::Axial { .. } => return "Axial part, lying".into(),
        Family::Radial { .. } => return "Radial part with two leads".into(),
        Family::TestPoint { .. } => return "Test point".into(),
        Family::Dfn { .. } => "terminals under a small body",
        Family::ChipArray { .. } => "terminals on two sides of a ceramic body",
        Family::CornerConcave { .. } => "terminals in the corners",
        Family::SmallOutline { prefix, .. } => match prefix.as_str() {
            p if p.ends_with('J') => "J-leads on two sides",
            p if p.ends_with("FL") => "flat leads on two sides",
            p if p.starts_with("CFP") => "leads of a ceramic flat pack",
            p if p.starts_with("DIPB") => "straight leads standing on the board",
            _ => "leads bent inwards on two sides",
        },
        Family::ChipCarrier { prefix, .. } => match prefix.as_str() {
            p if p.starts_with("PLCC") => "J-leads on four sides",
            p if p.starts_with("LCC") => "castellations on four sides",
            _ => "gull-wing leads on four sides",
        },
        Family::Tab { .. } => "leads, with a wide tab",
        Family::GridArray { prefix, .. } => match prefix.as_str() {
            p if p.starts_with("PGA") => "pins on a grid",
            p if p.starts_with("LGA") => "lands on a grid",
            p if p.starts_with("BGA") => "balls on a staggered grid",
            _ => "columns on a grid",
        },
        Family::DualInLine { .. } => "pins in two rows",
        Family::SingleInLine { .. } => "pins in one row",
        Family::Flange {
            lying: true,
            face_down: true,
            ..
        } => "leads, lying on its face",
        Family::Flange { lying: true, .. } => "leads, lying on its flange",
        Family::Flange { .. } => "leads, standing, with a flange",
        Family::RoundCan { .. } => "pins on a circle",
        Family::Header { .. } => "pins of a header",
        Family::Custom { .. } => "pads",
    };
    format!("{pins} {what}")
}
