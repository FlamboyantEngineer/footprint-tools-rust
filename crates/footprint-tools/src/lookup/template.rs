//! IPC names of the families that came after those of [`super::ipc`]: every prefix with the
//! fields behind it, as a pattern.

use super::ipc::{Cursor, share};
use super::{Named, unknown};
use crate::Error;
use crate::ipc::Density;
use crate::spec::Family;

/// Prefixes and patterns, longer prefixes first. In a pattern `{…}` is a field and the rest
/// stands for itself. Fields are symbols of the dimension table in hundredths of a millimetre,
/// but for `{n}` pins, `{r}` and `{c}` rows and columns, `{xy}` two sizes written together in
/// tenths and `{e}` in a grid, which can be two pitches.
const PATTERNS: &[(&[&str], Kind, &str)] = &[
    // Surface mount.
    (
        &["RESMELF", "DIOMELF", "CAPMELF", "INDMELF", "MELF"],
        Kind::Melf,
        "{xy}",
    ),
    (&["INDS"], Kind::Can, "{E}X{D}X{A}"),
    (&["CAPAE", "XTAL"], Kind::Can, "{E}X{D}X{A}"),
    (&["CAPAE"], Kind::Can, "{E}X{A}"),
    (&["XTALDFN"], Kind::Dfn(4), "{E}X{D}X{A}"),
    (&["OSCDFN"], Kind::Dfn(4), "{e}P{E}X{D}X{A}-{n}"),
    (
        &["DIODFN", "TRXDFN", "RESDFN"],
        Kind::Dfn(2),
        "{E}X{D}X{A}-{n}",
    ),
    (
        &["CAPDFN", "INDDFN", "FUSDFN", "LEDDFN"],
        Kind::Dfn(2),
        "{xy}X{A}",
    ),
    (&["OSCCC"], Kind::Corner, "{E}X{D}X{A}"),
    (
        &[
            "RESCAXE", "RESCAXS", "RESCAV", "RESCAF", "CAPCAV", "CAPCAF", "INDCAV", "INDCAF",
            "FILCAV", "FILCAF", "OSCSC", "DIOCAV", "DIOCAF", "LEDCAV", "LEDCAF",
        ],
        Kind::Array,
        "{e}P{E}X{D}X{A}-{n}",
    ),
    (
        &["DIOSC", "LEDSC", "DIOSF", "LEDSF", "TRXSC", "FILSC"],
        Kind::Array,
        "{E}X{D}X{A}-{n}",
    ),
    (&["XTALSC"], Kind::Array, "{E}X{D}X{A}"),
    (&["FUSSC", "INDSC", "RESSC"], Kind::Array, "{xy}X{A}"),
    (&["OSCJ", "OSCL"], Kind::Rows, "{e}P{E1}X{D}X{A}-{n}"),
    (
        &["SOJ", "SOL", "SOTFL", "CFP", "DIPB", "LEDSOFL", "LEDSOL"],
        Kind::Rows,
        "{e}P{E}X{A}-{n}",
    ),
    (
        &["PLCCS", "PLCC", "LCCS", "LCC"],
        Kind::Carrier,
        "{e}P{E}X{D}X{A}-{n}",
    ),
    (&["TO"], Kind::Tab, "{e}P{E}X{A}-{n}"),
    (&["TO"], Kind::Round, "{e}P{D}X{A}-{n}"),
    (&["TO"], Kind::HalfRound, "{e}P{D}X{E1}X{A}-{n}"),
    (
        &["PCGA", "CGA", "LGA", "BGAS"],
        Kind::Grid,
        "{n}{s}{e}P{c}X{r}_{E}X{D}X{A}",
    ),
    // Through the board.
    (&["PGA"], Kind::Grid, "{n}P{e}C{c}R{r}L{E}X{D}H{A}"),
    (&["JUMP"], Kind::Axial, "{e}W{b}"),
    (
        &["RESADV", "CAPPADV", "CAPADV", "DIOADV", "INDADV", "FUSADV"],
        Kind::Axial,
        "{e}W{b}L{L}D{D}",
    ),
    (
        &["RESAD", "CAPPAD", "CAPAD", "DIOAD", "INDAD", "FUSAD"],
        Kind::Axial,
        "{e}W{b}L{L}D{D}",
    ),
    (
        &["RESARV", "CAPPARV", "CAPARV", "DIOARV", "INDARV", "FUSARV"],
        Kind::Axial,
        "{e}W{b}L{L}T{W}H{T}",
    ),
    (
        &["RESAR", "CAPPAR", "CAPAR", "DIOAR", "INDAR", "FUSAR"],
        Kind::Axial,
        "{e}W{b}L{L}T{W}H{T}",
    ),
    (
        &[
            "CAPPRD", "CAPRD", "LEDRD", "INDRD", "DIORD", "RESRD", "VARRD",
        ],
        Kind::Radial,
        "{e}W{b}D{D}H{A}",
    ),
    (
        &["CAPRR", "INDRR", "RESRR", "FUSRR", "XTALR", "LEDRR"],
        Kind::Radial,
        "{e}W{b}L{L}T{W}H{A}",
    ),
    (
        &["CAPRB", "VARRB", "THRMRB", "FUSRB"],
        Kind::Radial,
        "{e}W{b}L{D}T{W}H{A}",
    ),
    (
        &["CDIP", "DIPC", "DIPS", "DIP", "OSC"],
        Kind::Dip,
        "{eA}W{b}P{e}L{D}H{A}Q{n}",
    ),
    (
        &["RESSIP", "SIP", "ZIP"],
        Kind::Sip,
        "{E1}W{b}P{e}L{D}H{A}Q{n}",
    ),
    (
        &[
            "SMHDRSVR", "SMHDRSV", "SMHDRBV", "SMHDRVR", "SMHDRV", "HDRSRA", "HDRBRA", "HDRSV",
            "HDRBV", "HDRRA", "HDRV",
        ],
        Kind::Header,
        "{n}W{b}P{e}_{r}X{c}_{D}X{E}X{A}",
    ),
    (&["TPC"], Kind::Test, "W{b}D{D}H{A}"),
    (&["TPR"], Kind::Test, "W{b}L{D}H{A}"),
];

/// The prefixes of each pattern.
pub(super) fn prefixes() -> impl Iterator<Item = &'static [&'static str]> {
    PATTERNS.iter().map(|(p, ..)| *p)
}

/// The family that a pattern gives.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Melf,
    Can,
    /// With this many terminals when the name does not say.
    Dfn(usize),
    Corner,
    Array,
    Rows,
    Carrier,
    Tab,
    /// A metal can.
    Round,
    /// A TO-92.
    HalfRound,
    Grid,
    Axial,
    Radial,
    Dip,
    Sip,
    Header,
    Test,
}

impl Kind {
    /// Whether its pins go through the board, where the letter at the end is another one.
    fn is_through(self, prefix: &str) -> bool {
        use Kind::{Axial, Dip, HalfRound, Header, Radial, Round, Sip, Test};
        matches!(
            self,
            Axial | Radial | Dip | Sip | Header | Test | Round | HalfRound
        ) || prefix == "PGA"
    }

    /// The name without its density level, and that.
    fn level<'a>(self, prefix: &str, name: &'a str) -> (&'a str, Option<Density>) {
        let through = self.is_through(prefix);
        for d in Density::ALL {
            let letter = if through { d.letter() } else { d.suffix() };
            if let Some(rest) = name.strip_suffix(letter) {
                return (rest, Some(d));
            }
        }
        // The names of headers and test points end in a `P`.
        let plain = name.strip_suffix('P').filter(|_| through);
        (plain.unwrap_or(name), None)
    }
}

/// What the fields of a name hold.
#[derive(Debug, Default)]
struct Read {
    given: Vec<(&'static str, f64)>,
    height: Option<f64>,
    pins: Option<usize>,
    rows: usize,
    cols: usize,
    square: bool,
}

/// Dimension symbols by their field.
const SYMBOLS: [&str; 10] = ["e", "eA", "b", "L", "D", "W", "T", "E", "E1", "A"];

impl Read {
    /// The next field, or a message that says what is missing.
    fn field(&mut self, name: &str, grid: bool, c: &mut Cursor) -> Result<(), Error> {
        match name {
            "n" => self.pins = Some(c.count("the pin count")?),
            "r" => self.rows = c.count("the count of rows")?,
            "c" => self.cols = c.count("the count of columns")?,
            "s" => {
                self.square = c.eat('S');
                if !self.square {
                    c.need('C', "the pin count")?;
                }
            }
            "xy" => {
                let digits = c.digits().unwrap_or_default();
                let [l, w] = super::ipc::pair(digits, true)?;
                self.given.extend([("x", l), ("y", w)]);
            }
            "A" => self.height = Some(c.length("the height")?),
            "e" if grid => {
                let first = c.length("the pitch")?;
                if c.eat('X') {
                    let second = c.length("the second pitch")?;
                    self.given.extend([("eE", first), ("eD", second)]);
                } else {
                    self.given.push(("e", first));
                }
            }
            _ => {
                let symbol = SYMBOLS.iter().find(|s| **s == name).copied().unwrap_or("e");
                self.given
                    .push((symbol, c.length(&format!("the size {name}"))?));
            }
        }
        Ok(())
    }

    /// Walks the pattern along the name.
    fn follow(pattern: &str, grid: bool, c: &mut Cursor) -> Result<Read, Error> {
        let mut read = Read::default();
        let mut rest = pattern;
        while let Some(first) = rest.chars().next() {
            if first == '{' {
                let end = rest.find('}').unwrap_or(rest.len() - 1);
                read.field(&rest[1..end], grid, c)?;
                rest = &rest[end + 1..];
            } else {
                c.need(first, "what comes before it")?;
                rest = &rest[first.len_utf8()..];
            }
        }
        Ok(read)
    }

    fn get(&self, symbol: &str) -> Option<f64> {
        self.given.iter().find(|g| g.0 == symbol).map(|g| g.1)
    }
}

/// What a name of one of these families can mean, or `None` when it is none.
pub(super) fn read(text: &str) -> Option<Result<Vec<Named>, Error>> {
    let mut found = Vec::new();
    let mut wrong = None;
    let mut longest = 0;
    for (prefixes, kind, pattern) in PATTERNS {
        for prefix in *prefixes {
            let Some(rest) = text.strip_prefix(prefix) else {
                continue;
            };
            // `DIP8` and `PLCC44` are not IPC names: those have more behind the first number.
            let start = usize::from(pattern.starts_with('W'));
            let digits = rest
                .bytes()
                .skip(start)
                .take_while(u8::is_ascii_digit)
                .count();
            let more = rest.len() > start + digits || matches!(kind, Kind::Melf);
            if digits == 0 || !more || prefix.len() < longest {
                continue;
            }
            longest = prefix.len();
            let (rest, density) = kind.level(prefix, rest);
            // A lamp of several colours ends in its number of leads.
            let (rest, leads) = match rest.rsplit_once('-') {
                Some((r, n @ ("3" | "4"))) if matches!(kind, Kind::Radial) => (r, n.parse().ok()),
                _ => (rest, None),
            };
            let mut c = Cursor { rest };
            let grid = matches!(kind, Kind::Grid | Kind::Header);
            let named = Read::follow(pattern, grid, &mut c).and_then(|mut read| {
                read.pins = read.pins.or(leads);
                if c.rest.is_empty() {
                    family(*kind, prefix, &read)
                } else {
                    unknown(format!("{:?} at its end means nothing", c.rest))
                }
            });
            match named {
                Ok(n) => found.push(Named { density, ..n }),
                Err(e) => wrong = wrong.or(Some(Err(e))),
            }
        }
    }
    if found.is_empty() {
        return wrong;
    }
    Some(Ok(found))
}

fn family(kind: Kind, prefix: &str, read: &Read) -> Result<Named, Error> {
    let own = prefix.to_owned();
    let pins = read.pins.unwrap_or(2);
    // Positions without a lead.
    let mut missing: Vec<String> = Vec::new();
    let even = |pins: usize| {
        if pins == 0 || !pins.is_multiple_of(2) {
            return unknown(format!("{pins} pins do not fill two equal sides"));
        }
        Ok(pins)
    };
    let mut notes = Vec::new();
    let mut left_out = None;
    let family = match kind {
        Kind::Melf => Family::Melf {
            prefix: if own == "MELF" { "RESMELF".into() } else { own },
        },
        Kind::Can => Family::Can { prefix: own },
        Kind::Dfn(usual) => {
            let pins = read.pins.unwrap_or(usual);
            if !(2..=4).contains(&pins) {
                return unknown(format!("such a part has 2 to 4 terminals, not {pins}"));
            }
            Family::Dfn { prefix: own, pins }
        }
        Kind::Corner => Family::CornerConcave { prefix: own },
        Kind::Array => Family::ChipArray {
            prefix: own,
            pins: even(pins)?,
        },
        Kind::Rows => {
            // Three and five leads stand on six positions.
            let few = matches!(pins, 3 | 5);
            if few {
                notes.push(
                    "three or five leads: check which of the six positions are empty in \
                     pins.missing"
                        .into(),
                );
            }
            Family::SmallOutline {
                prefix: own,
                pins: even(if few { 6 } else { pins })?,
            }
        }
        Kind::Carrier => {
            let (x, y) = (read.get("E").unwrap_or(1.0), read.get("D").unwrap_or(1.0));
            let [pins_x, pins_y] = share(even(pins)?.max(4), x, y);
            if pins_x != pins_y {
                notes.push(format!(
                    "{pins_x} pins on the left and right and {pins_y} at the top and bottom are \
                     a guess from the body"
                ));
            }
            Family::ChipCarrier {
                prefix: own,
                pins_x,
                pins_y,
            }
        }
        Kind::Tab => {
            // The tab is counted with the leads.
            if pins < 2 {
                return unknown("a tabbed package has a lead and its tab");
            }
            notes.push(
                "the name counts the tab as a pin: check which leads are cut off in pins.missing"
                    .into(),
            );
            // Three pins are two leads beside a third that is cut off, and the tab.
            let positions = if pins == 3 { 3 } else { pins - 1 };
            if pins == 3 {
                missing.push("2".into());
            }
            Family::Tab {
                prefix: own,
                pins: positions,
            }
        }
        Kind::Grid => {
            let most = crate::validate::MAX_ROWS;
            let (rows, cols) = (read.rows, read.cols);
            if rows > most || cols > most {
                return unknown(format!("a grid has at most {most} rows and columns"));
            }
            let staggered = own == "BGAS" || (own == "PGA" && pins == (rows * cols).div_ceil(2));
            let family = Family::GridArray {
                prefix: own,
                rows,
                cols,
                staggered,
                square: read.square,
            };
            let all = family.positions();
            if pins > all {
                return unknown(format!("{pins} contacts do not fit on {cols} x {rows}"));
            }
            if pins < all {
                left_out = Some(format!(
                    "{} of {all} contacts are left out: list them in pins.missing",
                    all - pins
                ));
            }
            family
        }
        Kind::Axial => {
            let standing = own.ends_with('V');
            Family::Axial {
                prefix: own.trim_end_matches('V').to_owned(),
                vertical: standing,
            }
        }
        Kind::Radial => Family::Radial {
            prefix: own,
            pins: pins.max(2),
        },
        Kind::Round => {
            if !(2..=16).contains(&pins) {
                return unknown(format!("a can has 2 to 16 pins, not {pins}"));
            }
            // Three pins stand on four positions.
            if pins == 3 {
                missing.push("4".into());
            }
            Family::RoundCan {
                prefix: own,
                pins: if pins == 3 { 4 } else { pins },
            }
        }
        Kind::Dip => {
            let mut positions = even(pins)?;
            // An oscillator can has a pin in each corner.
            if own == "OSC" && pins == 4 {
                let long = read.get("D").unwrap_or(0.0) - 5.0;
                let side = (long / read.get("e").unwrap_or(2.54))
                    .round()
                    .clamp(1.0, 20.0);
                let side = side as usize + 1;
                positions = 2 * side;
                missing.extend((2..side).chain(side + 2..positions).map(|n| n.to_string()));
            }
            Family::DualInLine {
                prefix: own,
                pins: positions,
            }
        }
        Kind::Sip | Kind::HalfRound => Family::SingleInLine { prefix: own, pins },
        Kind::Header => {
            if read.rows > 8 || read.rows * read.cols != pins {
                return unknown(format!(
                    "{} rows of {} are not {pins} pins",
                    read.rows, read.cols
                ));
            }
            Family::Header {
                prefix: own,
                rows: read.rows,
                pins: read.cols,
            }
        }
        Kind::Test => Family::TestPoint { prefix: own },
    };
    let mut turned = false;
    if let (Kind::Array, Some(x), Some(y), Some(e)) =
        (kind, read.get("E"), read.get("D"), read.get("e"))
    {
        // Some give the length of the body first, along which the terminals stand.
        let row = e * (pins as f64 / 2.0 - 1.0);
        turned = row >= y && row < x;
        if turned {
            notes.push(format!(
                "read as {y} mm across the terminals and {x} mm along them: a row of {row:.2} mm \
                 does not fit the other way"
            ));
        }
    }
    let mut n = Named::new(family);
    n.given = (read.given.iter())
        .map(|(symbol, v)| {
            let symbol = match (*symbol, kind) {
                ("E", Kind::Array) if turned => "D",
                ("D", Kind::Array) if turned => "E",
                ("x", Kind::Melf) => "L",
                ("y", _) => "D",
                ("x", _) => "E",
                // The first of two pitches of a header is the one between its rows.
                ("eE", Kind::Header) => "e1",
                ("eD", Kind::Header) => "e",
                (other, _) => other,
            };
            (symbol, *v)
        })
        .collect();
    n.height = read.height;
    n.notes = notes;
    n.left_out = left_out;
    n.pins = match kind {
        Kind::Rows | Kind::Grid => pins,
        _ => n.family.positions() - missing.len(),
    };
    n.missing = missing;
    Ok(n)
}
