//! Built-in outlines: JEDEC packages and EIA chip sizes with their dimension tables.
//!
//! The tables carry the values of the JEDEC, JEITA, EIA and IEC outlines, as commonly published by
//! manufacturers following them. [`Outline::standard`] names each one's. Exposed pad sizes (`D2`,
//! `E2`), BGA tables and outlines called typical are not fixed by a standard: a datasheet's own rows
//! should replace them. A spec names an outline with `jedec = "<id>"` and its own `[dims]` rows win
//! over the outline's.

mod carriers;
pub mod catalog;
mod chips;
mod diodes;
mod grids;
mod inductors;
mod inner;
mod lamps;
mod leaded;
mod leadless;
mod nolead;
mod passive;
mod power;
mod quads;
mod signal;
mod slugs;
mod small;
mod sops;
mod standoffs;
mod thin;
mod through;
mod transistors;

use std::sync::OnceLock;

use serde::ser::{Serialize, SerializeStruct, Serializer};

use crate::dim::{Dim, Table};
use crate::spec::{CustomPad, ExposedPad, Family, Form, PadOverride, PinMap};

/// A built-in outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// Identifier used in specs (`MS-012-AA`, `SOT-23`, `0603`, `QFN-32-5x5-0.5`).
    pub id: String,
    /// The standard and variation it follows.
    pub standard: &'static str,
    /// Short description.
    pub description: String,
    pub(crate) family: Family,
    rows: Vec<(&'static str, Dim)>,
    numbers: Vec<&'static str>,
    overrides: Vec<(&'static str, PadOverride)>,
    /// Positions of a grid without a contact: names and ranges such as `C3:F6`.
    missing: Vec<String>,
    /// Other whole names of this outline, such as `SC-74A`.
    names: &'static [&'static str],
    /// What its kind is called before a pin count, such as `SOIC` and `SO`.
    classes: &'static [&'static str],
    /// Rows that the standard does not fix: typical values.
    typical: &'static [&'static str],
    /// The id of another outline that it is a form of, whose names it goes by too.
    other: Option<&'static str>,
    /// Pads that its family does not place: inner rows of terminals, and those of a custom family.
    extra: Vec<CustomPad>,
    /// What its pins are called before their number: the outer of two rows is `A1`, `A2` and on.
    letter: Option<char>,
    /// The form of its body, when it is not the usual one of its family.
    pub(crate) form: Option<Form>,
    /// The color of its body, when it is not the usual one of its family.
    pub(crate) color: Option<&'static str>,
    /// Cut of the body's corner at pin 1.
    pub(crate) chamfer: Option<f64>,
    /// Where its leads leave the body, as a share of its height, when it is not the usual one.
    pub(crate) lead_exit: Option<f64>,
    /// The corner of an LED that is cut, when it is not the one at pin 1.
    pub(crate) cut_corner: Option<u8>,
    /// The body carries a pin 1 mark. Three leads, or a tab, tell the orientation without.
    pub pin1_mark: bool,
}

/// As `jedec` with the id, `standard`, `description`, `aliases`, `family` and `dims`, the last three
/// as a spec has them.
impl Serialize for Outline {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Outline", 6)?;
        s.serialize_field("jedec", &self.id)?;
        s.serialize_field("standard", self.standard)?;
        s.serialize_field("description", &self.description)?;
        s.serialize_field("aliases", &self.aliases().collect::<Vec<_>>())?;
        s.serialize_field("family", &self.family)?;
        s.serialize_field("dims", &self.table())?;
        s.end()
    }
}

impl Outline {
    /// The dimension table.
    pub fn table(&self) -> Table {
        Table::from_rows(self.rows.iter().copied())
    }

    /// Whether it makes the same package as `other`, under another name.
    pub fn is_same_package(&self, other: &Self) -> bool {
        self.family == other.family
            && self.table() == other.table()
            && self.numbers == other.numbers
            && self.overrides == other.overrides
            && (&self.extra, self.letter) == (&other.extra, other.letter)
            && self.missing == other.missing
            && (self.form, self.color, self.chamfer) == (other.form, other.color, other.chamfer)
            && (self.cut_corner, self.pin1_mark, self.lead_exit)
                == (other.cut_corner, other.pin1_mark, other.lead_exit)
    }

    /// The family.
    pub fn family(&self) -> Family {
        self.family.clone()
    }

    fn names(mut self, names: &'static [&'static str]) -> Self {
        self.names = names;
        self
    }

    fn missing(mut self, positions: Vec<String>) -> Self {
        self.missing = positions;
        self
    }

    fn classes(mut self, classes: &'static [&'static str]) -> Self {
        self.classes = classes;
        self
    }

    fn typical(mut self, rows: &'static [&'static str]) -> Self {
        self.typical = rows;
        self
    }

    fn form(mut self, form: Form) -> Self {
        self.form = Some(form);
        self
    }

    fn color(mut self, color: &'static str) -> Self {
        self.color = Some(color);
        self
    }

    /// Has the leads leave the body at a share of its height, from its bottom.
    fn lead_exit(mut self, share: f64) -> Self {
        self.lead_exit = Some(share);
        self
    }

    /// Other names of the outline, besides its id.
    pub fn aliases(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.names.iter().copied().chain(self.other)
    }

    /// What packages of its kind are called before a pin count: `SOIC` and `SO`, say.
    pub fn kinds(&self) -> &'static [&'static str] {
        self.classes
    }

    /// Whether the value of a row is a typical one, which the standard does not fix.
    pub fn is_typical(&self, symbol: &str) -> bool {
        self.typical.iter().any(|t| *t == symbol || *t == "*")
    }

    /// How many leads the package has, without the exposed pad.
    pub fn pin_count(&self) -> usize {
        let positions = self.family.positions();
        let empty = |n: &&&str| matches!(n.trim(), "" | "-");
        let empty = self.numbers.iter().filter(empty).count();
        let missing = crate::pinmap::missing_of_grid(&self.family, &self.missing);
        positions.saturating_sub(empty + missing) + self.extra.len()
    }

    /// Whether it has pads that its family does not place.
    pub(crate) fn has_own_pads(&self) -> bool {
        !self.extra.is_empty()
    }

    /// The outline's pin map defaults (SOT-23 numbering, the SOT-223 tab).
    pub fn pins(&self) -> PinMap {
        PinMap {
            numbers: self.numbers.iter().map(|s| (*s).to_owned()).collect(),
            overrides: self
                .overrides
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
            rename: (self.letter.iter())
                .flat_map(|c| (1..=self.family.positions()).map(move |i| (c, i)))
                .map(|(c, i)| (i.to_string(), format!("{c}{i}")))
                .collect(),
            extra: self.extra.clone(),
            exposed: ExposedPad {
                // What follows the last pin would be the number of none.
                number: self.letter.map(|_| "EP".to_owned()),
                ..ExposedPad::default()
            },
            missing: self.missing.clone(),
            ..PinMap::default()
        }
    }
}

/// Where the leads leave a thin body, such as that of a TSSOP, as a share of its height.
const THIN_EXIT: f64 = 0.5;

/// Other names of an outline.
type Names = &'static [&'static str];
/// The rows of its table.
type Rows = Vec<(&'static str, Dim)>;

const QFN: &[&str] = &[
    "QFN", "VQFN", "WQFN", "UQFN", "TQFN", "HVQFN", "LFCSP", "MLF", "VFQFN", "UFQFN", "UFQFPN",
    "VFQFPN", "XQFN",
];
const DFN: &[&str] = &[
    "DFN", "SON", "WSON", "VSON", "USON", "TDFN", "UDFN", "LFCSP", "XSON", "XDFN", "WDFN", "VDFN",
];
const BGA: &[&str] = &[
    "BGA", "FBGA", "TFBGA", "LFBGA", "VFBGA", "PBGA", "WLCSP", "CSP", "UFBGA", "WFBGA", "LBGA",
    "FCBGA",
];

fn r(a: f64, b: f64) -> Dim {
    Dim::range(a, b)
}
fn n(a: f64, b: f64, c: f64) -> Dim {
    Dim::new(a, b, c)
}
fn bsc(v: f64) -> Dim {
    Dim::basic(v)
}
fn max(v: f64) -> Dim {
    Dim::max_only(v)
}
fn tol(v: f64, t: f64) -> Dim {
    Dim::new(v - t, v, v + t)
}

/// A length in inches, as many of these drawings have them.
fn inch(v: f64) -> f64 {
    (v * 25.4 * 1000.0).round() / 1000.0
}

fn outline(
    id: impl Into<String>,
    standard: &'static str,
    description: impl Into<String>,
    family: Family,
    rows: Vec<(&'static str, Dim)>,
) -> Outline {
    Outline {
        id: id.into(),
        standard,
        description: description.into(),
        family,
        rows,
        numbers: Vec::new(),
        overrides: Vec::new(),
        extra: Vec::new(),
        letter: None,
        missing: Vec::new(),
        names: &[],
        classes: &[],
        typical: &[],
        other: None,
        pin1_mark: true,
        form: None,
        color: None,
        chamfer: None,
        lead_exit: None,
        cut_corner: None,
    }
}

/// The outlines that every word of `query` is in: in the id, the standard, the description, another
/// name, or what the package is called with its pins, such as `SOIC-8`. All of them for an empty
/// query. For the full name of a package, such as that of a KiCad footprint, use
/// [`lookup::find`](crate::lookup::find), which makes a spec of it.
///
/// ```
/// use footprint_tools::jedec;
///
/// let found = jedec::search("soic-8");
/// assert!(found.iter().any(|o| o.id == "MS-012-AA"));
/// ```
pub fn search(query: &str) -> Vec<&'static Outline> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let has_all = |o: &&Outline| {
        let mut text = format!("{} {} {}", o.id, o.standard, o.description);
        for name in o.aliases() {
            text.extend([" ", name]);
        }
        let pins = o.pin_count();
        for kind in o.kinds() {
            text.extend([format!(" {kind}-{pins}"), format!(" {kind}{pins}")]);
        }
        let text = text.to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    outlines().iter().filter(has_all).collect()
}

/// Every built-in outline. They are made once, at the first call.
pub fn outlines() -> &'static [Outline] {
    static OUTLINES: OnceLock<Vec<Outline>> = OnceLock::new();
    OUTLINES.get_or_init(make)
}

fn make() -> Vec<Outline> {
    let mut out = Vec::new();
    // EIA chip sizes: imperial code, metric code, L, W, T (thick-film resistor height), band.
    let chips: [(&str, &str, Dim, Dim, Dim, Dim); 8] = [
        (
            "01005",
            "0402",
            tol(0.40, 0.02),
            tol(0.20, 0.02),
            tol(0.13, 0.02),
            tol(0.10, 0.03),
        ),
        (
            "0201",
            "0603",
            tol(0.60, 0.03),
            tol(0.30, 0.03),
            tol(0.23, 0.03),
            tol(0.15, 0.05),
        ),
        (
            "0402",
            "1005",
            tol(1.00, 0.05),
            tol(0.50, 0.05),
            tol(0.35, 0.05),
            tol(0.25, 0.10),
        ),
        (
            "0603",
            "1608",
            tol(1.60, 0.15),
            tol(0.80, 0.15),
            tol(0.45, 0.10),
            tol(0.30, 0.15),
        ),
        (
            "0805",
            "2012",
            tol(2.00, 0.20),
            tol(1.25, 0.20),
            tol(0.50, 0.10),
            tol(0.40, 0.20),
        ),
        (
            "1206",
            "3216",
            tol(3.20, 0.20),
            tol(1.60, 0.20),
            tol(0.55, 0.10),
            tol(0.50, 0.25),
        ),
        (
            "1210",
            "3225",
            tol(3.20, 0.20),
            tol(2.50, 0.20),
            tol(0.55, 0.10),
            tol(0.50, 0.25),
        ),
        (
            "2512",
            "6332",
            tol(6.35, 0.20),
            tol(3.20, 0.20),
            tol(0.55, 0.10),
            tol(0.60, 0.25),
        ),
    ];
    for (imp, met, l, w, t, b) in chips {
        out.push(outline(
            imp,
            "EIA-198 / IEC 60115-8",
            format!("Chip {imp} ({met} metric), thick-film resistor height"),
            Family::Chip {
                prefix: "RESC".into(),
            },
            vec![("L", l), ("W", w), ("T", t), ("t", b)],
        ));
    }

    // MS-012 narrow SOIC, 3.9 mm body.
    for (v, pins, d) in [
        ("AA", 8, n(4.80, 4.90, 5.00)),
        ("AB", 14, n(8.55, 8.65, 8.75)),
        ("AC", 16, n(9.80, 9.90, 10.00)),
    ] {
        out.push(
            outline(
                format!("MS-012-{v}"),
                "JEDEC MS-012",
                format!("SOIC-{pins}, 3.9 mm body, 1.27 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", r(1.35, 1.75)),
                    ("A1", r(0.10, 0.25)),
                    ("A2", r(1.25, 1.65)),
                    ("b", r(0.31, 0.51)),
                    ("c", r(0.10, 0.25)),
                    ("D", d),
                    ("E", n(5.80, 6.00, 6.20)),
                    ("E1", n(3.80, 3.90, 4.00)),
                    ("e", bsc(1.27)),
                    ("L", r(0.40, 1.27)),
                ],
            )
            .classes(&["SOIC", "SO", "SOP", "SOIC-N", "SOICN"]),
        );
    }
    // MS-013 wide SOIC, 7.5 mm body.
    for (v, pins, d) in [
        ("AA", 16, n(10.10, 10.30, 10.50)),
        ("AB", 18, n(11.35, 11.55, 11.75)),
        ("AC", 20, n(12.60, 12.80, 13.00)),
        ("AD", 24, n(15.20, 15.40, 15.60)),
        ("AE", 28, n(17.70, 17.90, 18.10)),
    ] {
        out.push(
            outline(
                format!("MS-013-{v}"),
                "JEDEC MS-013",
                format!("SOIC-{pins} wide, 7.5 mm body, 1.27 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", r(2.35, 2.65)),
                    ("A1", r(0.10, 0.30)),
                    ("A2", r(2.05, 2.55)),
                    ("b", r(0.31, 0.51)),
                    ("c", r(0.10, 0.33)),
                    ("D", d),
                    ("E", n(10.00, 10.30, 10.65)),
                    ("E1", n(7.40, 7.50, 7.60)),
                    ("e", bsc(1.27)),
                    ("L", r(0.40, 1.27)),
                ],
            )
            .classes(&["SOIC", "SO", "SOP", "SOIC-W", "SOICW"]),
        );
    }
    // MO-153 TSSOP, 4.4 mm body, 0.65 mm pitch.
    for (pins, d) in [
        (8, 3.00),
        (14, 5.00),
        (16, 5.00),
        (20, 6.50),
        (24, 7.80),
        (28, 9.70),
    ] {
        out.push(
            outline(
                format!("TSSOP-{pins}"),
                "JEDEC MO-153",
                format!("TSSOP-{pins}, 4.4 mm body, 0.65 mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", max(1.20)),
                    ("A1", r(0.05, 0.15)),
                    ("A2", n(0.80, 1.00, 1.05)),
                    ("b", r(0.17, 0.30)),
                    ("c", r(0.09, 0.20)),
                    ("D", tol(d, 0.10)),
                    ("E", n(6.20, 6.40, 6.60)),
                    ("E1", n(4.30, 4.40, 4.50)),
                    ("e", bsc(0.65)),
                    ("L", n(0.45, 0.60, 0.75)),
                ],
            )
            .classes(&["TSSOP", "HTSSOP"])
            .lead_exit(THIN_EXIT),
        );
    }
    // MO-187 MSOP.
    for (id, pins, e, b) in [
        ("MSOP-8", 8, 0.65, r(0.22, 0.38)),
        ("MSOP-10", 10, 0.50, r(0.17, 0.33)),
    ] {
        out.push(
            outline(
                id,
                "JEDEC MO-187",
                format!("{id}, 3.0 mm body, {e} mm pitch"),
                Family::GullWingDual { pins },
                vec![
                    ("A", max(1.10)),
                    ("A1", r(0.00, 0.15)),
                    ("A2", n(0.75, 0.85, 0.95)),
                    ("b", b),
                    ("c", r(0.08, 0.23)),
                    ("D", n(2.90, 3.00, 3.10)),
                    ("E", n(4.75, 4.90, 5.05)),
                    ("E1", n(2.90, 3.00, 3.10)),
                    ("e", bsc(e)),
                    ("L", n(0.40, 0.60, 0.80)),
                ],
            )
            .classes(&["MSOP", "VSSOP", "TSSOP", "HMSOP", "HVSSOP"])
            .lead_exit(THIN_EXIT),
        );
    }
    // SOT-23 family, laid out as 6 positions (3 per side).
    let sot23 = |id: &str,
                 std: &'static str,
                 desc: &str,
                 numbers: Vec<&'static str>,
                 rows: Vec<(&'static str, Dim)>| {
        let mut o = outline(id, std, desc, Family::GullWingDual { pins: 6 }, rows);
        // Single leads facing pairs: the outline has no pin 1 identifier.
        o.pin1_mark = !matches!(id, "SOT-23" | "SC-70" | "SOT-223");
        o.numbers = numbers;
        o.lead_exit = match id {
            "SOT-223" => None,
            _ if id.starts_with("SC-70") => Some(0.62),
            _ => Some(0.5),
        };
        o.names = match id {
            "SOT-23" => &["SOT-23-3", "TO-236", "TO-236AB", "TO-236-AB"],
            "SOT-23-5" => &["SOT-25", "SC-74A", "MO-178-AA"],
            "SOT-23-6" => &["SOT-26", "MO-178-AB"],
            "SC-70" => &["SOT-323", "SC-70-3"],
            "SC-70-5" => &["SOT-353", "SC-88A", "MO-203-AA"],
            "SC-70-6" => &["SOT-363", "SC-88", "MO-203-AB"],
            _ => &[
                "TO-261",
                "TO-261AA",
                "TO-261-AA",
                "SOT-223-3",
                "SOT-223-4",
                "SC-73",
            ],
        };
        o
    };
    out.push(sot23(
        "SOT-23",
        "JEDEC TO-236-AB",
        "SOT-23-3, 1.3 mm body, 0.95 mm pitch",
        vec!["1", "", "2", "", "3", ""],
        vec![
            ("A", r(0.89, 1.12)),
            ("A1", r(0.01, 0.10)),
            ("b", r(0.30, 0.50)),
            ("c", r(0.08, 0.20)),
            ("D", n(2.80, 2.90, 3.04)),
            ("E", n(2.10, 2.37, 2.64)),
            ("E1", n(1.20, 1.30, 1.40)),
            ("e", bsc(0.95)),
            ("L", tol(0.50, 0.10)),
        ],
    ));
    let sot23_5 = vec![
        ("A", r(0.90, 1.45)),
        ("A1", r(0.00, 0.15)),
        ("b", r(0.30, 0.50)),
        ("c", r(0.08, 0.22)),
        ("D", n(2.80, 2.90, 3.00)),
        ("E", n(2.60, 2.80, 3.00)),
        ("E1", n(1.50, 1.60, 1.70)),
        ("e", bsc(0.95)),
        ("L", r(0.30, 0.60)),
    ];
    out.push(sot23(
        "SOT-23-5",
        "JEDEC MO-178-AA",
        "SOT-23-5, 1.6 mm body, 0.95 mm pitch",
        vec!["1", "2", "3", "4", "", "5"],
        sot23_5.clone(),
    ));
    out.push(sot23(
        "SOT-23-6",
        "JEDEC MO-178-AB",
        "SOT-23-6, 1.6 mm body, 0.95 mm pitch",
        Vec::new(),
        sot23_5,
    ));
    let sc70 = |b: Dim, c: Dim, d: Dim| {
        vec![
            ("A", r(0.80, 1.10)),
            ("A1", r(0.00, 0.10)),
            ("b", b),
            ("c", c),
            ("D", d),
            ("E", tol(2.10, 0.30)),
            ("E1", tol(1.25, 0.10)),
            ("e", bsc(0.65)),
            ("L", r(0.26, 0.46)),
        ]
    };
    let more = sc70(r(0.15, 0.30), r(0.08, 0.22), tol(2.00, 0.15));
    out.push(sot23(
        "SC-70",
        "JEITA SC-70 (SOT-323)",
        "SC-70-3, 1.25 mm body, 0.65 mm pitch",
        vec!["1", "", "2", "", "3", ""],
        sc70(r(0.25, 0.40), r(0.10, 0.26), tol(2.00, 0.20)),
    ));
    out.push(sot23(
        "SC-70-5",
        "JEDEC MO-203-AA (SOT-353)",
        "SC-70-5, 1.25 mm body, 0.65 mm pitch",
        vec!["1", "2", "3", "4", "", "5"],
        more.clone(),
    ));
    out.push(sot23(
        "SC-70-6",
        "JEDEC MO-203-AB (SOT-363)",
        "SC-70-6, 1.25 mm body, 0.65 mm pitch",
        Vec::new(),
        more,
    ));
    let mut sot223 = sot23(
        "SOT-223",
        "JEDEC TO-261-AA",
        "SOT-223-4, 3.5 mm body, 2.3 mm pitch, wide tab",
        vec!["1", "2", "3", "", "4", ""],
        vec![
            ("A", max(1.80)),
            ("A1", r(0.02, 0.10)),
            ("A2", tol(1.60, 0.10)),
            ("b", n(0.66, 0.76, 0.84)),
            ("c", n(0.23, 0.30, 0.35)),
            ("D", n(6.30, 6.50, 6.70)),
            ("E", n(6.70, 7.00, 7.30)),
            ("E1", n(3.30, 3.50, 3.70)),
            ("e", bsc(2.30)),
            ("L", r(0.75, 1.10)),
        ],
    );
    sot223.overrides = vec![(
        "5",
        PadOverride {
            lead_width: Some(3.0),
            ..PadOverride::default()
        },
    )];
    out.push(sot223);

    // MS-026 LQFP (1.4 mm body) and TQFP (1.0 mm body).
    for (pins, body, e) in [
        (32, 7.0, 0.8),
        (44, 10.0, 0.8),
        (48, 7.0, 0.5),
        (64, 10.0, 0.5),
        (100, 14.0, 0.5),
        (144, 20.0, 0.5),
    ] {
        let b = if e >= 0.8 {
            n(0.30, 0.37, 0.45)
        } else {
            n(0.17, 0.22, 0.27)
        };
        for (kind, a, a2) in [
            ("LQFP", max(1.60), n(1.35, 1.40, 1.45)),
            ("TQFP", max(1.20), n(0.95, 1.00, 1.05)),
        ] {
            out.push(
                outline(
                    format!("{kind}-{pins}-{body:.0}x{body:.0}-{e}"),
                    "JEDEC MS-026",
                    format!("{kind}-{pins}, {body:.0} x {body:.0} mm body, {e} mm pitch"),
                    Family::GullWingQuad {
                        pins_x: pins / 4,
                        pins_y: pins / 4,
                    },
                    vec![
                        ("A", a),
                        ("A1", r(0.05, 0.15)),
                        ("A2", a2),
                        ("b", b),
                        ("c", r(0.09, 0.20)),
                        ("D", bsc(body + 2.0)),
                        ("D1", bsc(body)),
                        ("E", bsc(body + 2.0)),
                        ("E1", bsc(body)),
                        ("e", bsc(e)),
                        ("L", n(0.45, 0.60, 0.75)),
                    ],
                )
                .classes(if kind == "LQFP" {
                    &["LQFP", "QFP", "HLQFP"]
                } else {
                    &["TQFP", "QFP", "HTQFP"]
                }),
            );
        }
    }

    // MO-220 QFN, 0.5 mm pitch, with typical exposed pads.
    for (pins, body, ep) in [
        (16, 3.0, 1.70),
        (20, 4.0, 2.60),
        (24, 4.0, 2.60),
        (32, 5.0, 3.45),
        (40, 6.0, 4.50),
        (48, 7.0, 5.15),
        (64, 9.0, 7.15),
    ] {
        out.push(
            outline(
                format!("QFN-{pins}-{body:.0}x{body:.0}-0.5"),
                "JEDEC MO-220 (exposed pad typical)",
                format!("QFN-{pins}, {body:.0} x {body:.0} mm body, 0.5 mm pitch"),
                Family::NoLeadQuad {
                    pins_x: pins / 4,
                    pins_y: pins / 4,
                },
                vec![
                    ("A", n(0.80, 0.90, 1.00)),
                    ("A1", n(0.00, 0.02, 0.05)),
                    (
                        "A3",
                        Dim {
                            qualifier: crate::dim::Qualifier::Reference,
                            ..bsc(0.20)
                        },
                    ),
                    ("b", n(0.18, 0.25, 0.30)),
                    ("D", bsc(body)),
                    ("E", bsc(body)),
                    ("D2", tol(ep, 0.05)),
                    ("E2", tol(ep, 0.05)),
                    ("e", bsc(0.5)),
                    ("L", n(0.30, 0.40, 0.50)),
                ],
            )
            .classes(QFN)
            .typical(&["D2", "E2"]),
        );
    }
    // MO-229 DFN.
    let long = n(0.30, 0.40, 0.50);
    for (id, pins, d, e_body, e, b, d2, e2, l) in [
        (
            "DFN-6-2x2-0.65",
            6,
            2.0,
            2.0,
            0.65,
            n(0.25, 0.30, 0.35),
            1.50,
            0.70,
            n(0.20, 0.30, 0.45),
        ),
        (
            "DFN-8-3x3-0.65",
            8,
            3.0,
            3.0,
            0.65,
            n(0.25, 0.30, 0.35),
            2.40,
            1.65,
            long,
        ),
        (
            "DFN-10-3x3-0.5",
            10,
            3.0,
            3.0,
            0.50,
            n(0.18, 0.25, 0.30),
            2.40,
            1.65,
            long,
        ),
    ] {
        out.push(
            outline(
                id,
                "JEDEC MO-229 (exposed pad typical)",
                format!("DFN-{pins}, {d:.0} x {e_body:.0} mm body, {e} mm pitch"),
                Family::NoLeadDual { pins },
                vec![
                    ("A", n(0.70, 0.75, 0.80)),
                    ("A1", n(0.00, 0.02, 0.05)),
                    (
                        "A3",
                        Dim {
                            qualifier: crate::dim::Qualifier::Reference,
                            ..bsc(0.20)
                        },
                    ),
                    ("b", b),
                    ("D", bsc(d)),
                    ("E", bsc(e_body)),
                    ("D2", tol(d2, 0.05)),
                    ("E2", tol(e2, 0.05)),
                    ("e", bsc(e)),
                    ("L", l),
                ],
            )
            .classes(DFN)
            .typical(&["D2", "E2"]),
        );
    }
    out.extend(grids::all());
    out.extend(leaded::all());
    out.extend(diodes::all());
    out.extend(signal::all());
    out.extend(leadless::all());
    out.extend(carriers::all());
    out.extend(nolead::all());
    out.extend(thin::all());
    out.extend(inner::all());
    out.extend(passive::all());
    out.extend(through::all());
    out.extend(transistors::all());
    out.extend(power::all());
    out.extend(slugs::all());
    out.extend(small::all());
    out.extend(lamps::all());
    out.extend(chips::all());
    out.extend(inductors::all());
    out.extend(quads::all());
    out.extend(sops::all());
    out.extend(standoffs::all());
    out
}

/// Finds an outline by id (case-insensitive); the metric chip codes are accepted with an `M`
/// suffix (`1608M`).
///
/// ```
/// use footprint_tools::jedec;
///
/// let outline = jedec::find("ms-012-aa").unwrap();
/// assert_eq!(outline.table().get("e").unwrap().nominal(), 1.27);
/// assert!(jedec::find("MS-999").is_none());
/// ```
pub fn find(id: &str) -> Option<&'static Outline> {
    let want = id.trim().to_ascii_uppercase();
    let all = outlines();
    // An array is convex unless its name says otherwise.
    for id in [&want, &format!("{want}-CONVEX")] {
        if let Some(o) = all.iter().find(|o| o.id.eq_ignore_ascii_case(id)) {
            return Some(o);
        }
    }
    let metric = want.strip_suffix('M')?;
    all.iter().find(|o| {
        matches!(o.family, Family::Chip { .. })
            && o.description.contains(&format!("({metric} metric)"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pick, Spec, generate};
    use std::collections::BTreeMap;

    #[test]
    fn every_outline_generates_every_pick() {
        for o in outlines() {
            let spec = Spec {
                jedec: Some(o.id.clone()),
                ..Spec::default()
            };
            for pick in Pick::ALL {
                let g = generate(&spec, pick, &BTreeMap::new())
                    .unwrap_or_else(|e| panic!("{}: {e}", o.id));
                assert!(!g.footprint.lands.is_empty(), "{}", o.id);
                for s in g.model.solids.iter().filter(|s| !s.sheet) {
                    assert!(s.is_closed(), "{} {} is not closed", o.id, s.name);
                    assert!(s.volume() > 0.0, "{} {} is inside out", o.id, s.name);
                }
            }
        }
    }

    /// FP-OUT-1.7
    #[test]
    fn a_search_finds_every_word_and_the_usual_names() {
        let ids =
            |query: &str| -> Vec<&str> { search(query).iter().map(|o| o.id.as_str()).collect() };
        assert_eq!(ids("").len(), outlines().len());
        let qfn = ids("qfn 32 0.5");
        assert!(qfn.contains(&"QFN-32-5x5-0.5"), "{qfn:?}");
        assert!(ids("ms-012").len() >= 3);
        assert!(ids("SOIC-8").contains(&"MS-012-AA"));
        assert!(
            ids("lqfp48")
                .iter()
                .all(|id| find(id).is_some_and(|o| o.pin_count() == 48))
        );
        assert_ne!(ids("lqfp48"), [""; 0]);
        assert!(ids("sot-323").contains(&"SC-70"));
        assert_eq!(ids("qfn no-such-word"), [""; 0]);
    }

    #[test]
    fn finds_metric_chip_codes() {
        assert_eq!(find("1608M").unwrap().id, "0603");
        assert_eq!(find("0603").unwrap().id, "0603");
        assert!(find("0603X").is_none());
        assert_eq!(find("ms-012-aa").unwrap().id, "MS-012-AA");
    }
}
