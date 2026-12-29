//! Names by the convention of IPC-7351 and IPC-7352: a prefix, then dimensions in hundredths of a
//! millimetre, the pin count and the density level.

use std::sync::OnceLock;

use super::{Candidate, Named, Note, complete, generated, unknown};
use crate::Error;
use crate::ipc::Density;
use crate::jedec::{self, Outline};
use crate::spec::{Family, Naming};

/// How the fields after a prefix are laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fields {
    /// Length and width of a chip in tenths, `X`, height.
    Chip,
    /// Length or span and width of a molded part, `X`, height.
    Molded,
    /// Pitch, `P`, span, `X`, height, `-`, pins.
    Rows,
    /// Pitch, `P`, both spans, height, pins.
    Quad,
    /// The same of a ceramic carrier with gull wings.
    Carrier,
    /// Pitch, `P`, both body sizes, height, pins, exposed pad, on two sides.
    Son,
    /// The same on four sides.
    Qfn,
    /// Balls, `C`, pitch, `P`, columns, rows, `_`, sizes, height.
    Balls,
}

/// The prefixes. One that starts with another comes first.
const PREFIXES: &[(&str, Fields)] = &[
    ("CAPMP", Fields::Molded),
    ("CAPPM", Fields::Molded),
    ("CAPM", Fields::Molded),
    ("DIONM", Fields::Molded),
    ("DIOM", Fields::Molded),
    ("FUSM", Fields::Molded),
    ("INDPM", Fields::Molded),
    ("INDM", Fields::Molded),
    ("LEDM", Fields::Molded),
    ("RESM", Fields::Molded),
    ("SODFL", Fields::Molded),
    ("SOD", Fields::Molded),
    ("BEADC", Fields::Chip),
    ("CAPPC", Fields::Chip),
    ("CAPC", Fields::Chip),
    ("DIONC", Fields::Chip),
    ("DIOC", Fields::Chip),
    ("FUSC", Fields::Chip),
    ("INDC", Fields::Chip),
    ("LEDC", Fields::Chip),
    ("RESC", Fields::Chip),
    ("THRMC", Fields::Chip),
    ("VARC", Fields::Chip),
    ("CQFP", Fields::Carrier),
    ("QFP", Fields::Quad),
    ("PQFN", Fields::Qfn),
    ("PSON", Fields::Son),
    ("QFN", Fields::Qfn),
    ("SON", Fields::Son),
    ("SOIC", Fields::Rows),
    ("SOP", Fields::Rows),
    ("SOT", Fields::Rows),
    ("BGA", Fields::Balls),
];

/// Every prefix, on its own.
pub(super) fn prefixes() -> impl Iterator<Item = &'static [&'static str]> {
    PREFIXES.iter().map(|(p, _)| std::slice::from_ref(p))
}

/// Reads fields one after the other.
pub(super) struct Cursor<'a> {
    pub rest: &'a str,
}

impl<'a> Cursor<'a> {
    pub fn digits(&mut self) -> Option<&'a str> {
        let end = (self.rest)
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(self.rest.len());
        let (digits, rest) = self.rest.split_at(end);
        self.rest = rest;
        (!digits.is_empty()).then_some(digits)
    }

    pub fn eat(&mut self, c: char) -> bool {
        let rest = self.rest.strip_prefix(c);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    pub fn need(&mut self, c: char, what: &str) -> Result<(), Error> {
        if self.eat(c) {
            Ok(())
        } else {
            unknown(format!("{what} should be followed by {c:?}"))
        }
    }

    /// A length in hundredths of a millimetre.
    pub fn length(&mut self, what: &str) -> Result<f64, Error> {
        match self.digits().map(str::parse::<u32>) {
            Some(Ok(v)) if (1..100_000).contains(&v) => Ok(f64::from(v) / 100.0),
            _ => unknown(format!("{what} is missing, in hundredths of a millimetre")),
        }
    }

    pub fn count(&mut self, what: &str) -> Result<usize, Error> {
        match self.digits().map(str::parse::<usize>) {
            Some(Ok(v)) if (1..=4096).contains(&v) => Ok(v),
            _ => unknown(format!("{what} is missing")),
        }
    }
}

/// The packages of an IPC name, or `None` when the text is not one.
pub(super) fn read(text: &str) -> Option<Result<Vec<Candidate>, Error>> {
    // A manufacturer's abbreviation may stand in front: `XY-QFN50P…`.
    let starts = |t: &str| {
        PREFIXES.iter().find_map(|(p, f)| {
            let rest = t.strip_prefix(p)?;
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            // `SOIC8` and `QFN32` are not IPC names: those go on after the first number.
            let field = rest.as_bytes().get(digits);
            let ipc = match f {
                Fields::Chip | Fields::Molded => digits > 0 && field.is_none_or(|c| *c == b'X'),
                Fields::Balls => digits > 0 && matches!(field, Some(b'C' | b'N')),
                _ => digits > 0 && matches!(field, Some(b'P')),
            };
            ipc.then(|| (p.to_string(), *f, rest.to_owned()))
        })
    };
    let both = |t: &str| match starts(t) {
        Some((prefix, fields, rest)) => Some(parse(&prefix, fields, &rest).map(|n| vec![n])),
        None => super::template::read(t),
    };
    if let Some(found) = transistors(text) {
        return Some(Ok(found));
    }
    let read = both(text).or_else(|| text.split_once('-').and_then(|(_, t)| both(t)))?;
    Some(read.and_then(|all| {
        let (mut found, mut wrong) = (Vec::new(), None);
        for n in all {
            match complete(n, |_| true) {
                Ok(c) => found.push(c),
                Err(e) => wrong = wrong.or(Some(e)),
            }
        }
        if let (true, Some(e)) = (found.is_empty(), wrong) {
            return Err(e);
        }
        // Where a name fits several kinds of package, the built-in ones come first.
        found.sort_by_key(|c| c.first().is_none_or(|c| c.standard.is_none()));
        Ok(found.concat())
    }))
}

/// The built-in transistor and bridge packages that have this name. The sizes in it are those of the whole
/// part with its leads as they are mounted, so that they do not lead back to the rows.
fn transistors(text: &str) -> Option<Vec<Candidate>> {
    const PREFIXES: [&str; 2] = ["TO", "BR"];
    /// Their names without the level.
    static NAMES: OnceLock<Vec<(String, &'static Outline)>> = OnceLock::new();
    let level = |t: &str| {
        t.trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .to_owned()
    };
    let prefix = PREFIXES.into_iter().find(|p| text.starts_with(p))?;
    let digits = &text[prefix.len()..];
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let density = Density::ALL
        .into_iter()
        .find(|d| text.ends_with([d.suffix(), d.letter()]));
    let names = NAMES.get_or_init(|| {
        (jedec::outlines().iter())
            .filter(|o| o.family.prefix().is_some_and(|p| PREFIXES.contains(&p)))
            .filter_map(|o| {
                let made = generated(o, Naming::Ipc)?;
                Some((level(&made.package.ipc_name), o))
            })
            .collect()
    });
    let stem = level(text);
    let found: Vec<Candidate> = (names.iter())
        .filter(|(name, o)| *name == stem && o.family.prefix() == Some(prefix))
        .map(|(_, o)| {
            let mut c = super::common::plain(o);
            c.spec.footprint.ipc.density = density;
            c
        })
        .collect();
    (!found.is_empty()).then_some(found)
}

/// The length and width of a chip or molded part, written together. Four digits are tenths, and
/// six or eight are hundredths. Of
/// five, those of a `chip` are tenths and split where its sides differ least, and else the length
/// has three, in hundredths.
pub(super) fn pair(digits: &str, chip: bool) -> Result<[f64; 2], Error> {
    let scale = match digits.len() {
        4 => 10.0,
        5 if chip => 10.0,
        5 | 6 | 8 => 100.0,
        _ => return unknown(format!("{digits:?} is not a length and a width")),
    };
    let v = |s: &str| s.parse::<u32>().map_or(0.0, |v| f64::from(v) / scale);
    let less = digits.len() / 2;
    let more = digits.len() - less;
    let ratio = |at: usize| {
        let [a, b] = [v(&digits[..at]), v(&digits[at..])];
        a.max(b) / a.min(b)
    };
    let at = if chip && ratio(less) < ratio(more) {
        less
    } else {
        more
    };
    let (a, b) = digits.split_at(at);
    if v(a) == 0.0 || v(b) == 0.0 {
        return unknown(format!("{digits:?} is not a length and a width"));
    }
    Ok([v(a), v(b)])
}

fn parse(prefix: &str, fields: Fields, rest: &str) -> Result<Named, Error> {
    // The density level is the last letter, unless digits follow it as in `L60`.
    let (body, density) = match rest.char_indices().last() {
        Some((i, c)) => match Density::ALL.into_iter().find(|d| d.suffix() == c) {
            Some(d) => (&rest[..i], Some(d)),
            None => (rest, None),
        },
        None => (rest, None),
    };
    let mut c = Cursor { rest: body };
    let mut n = match fields {
        Fields::Chip | Fields::Molded => {
            let digits = c.digits().unwrap_or_default();
            let [l, w] = pair(digits, fields == Fields::Chip)?;
            let gull = prefix == "SOD";
            let mut n = Named::new(if gull {
                Family::GullWingDual { pins: 2 }
            } else if fields == Fields::Chip {
                Family::Chip {
                    prefix: prefix.to_owned(),
                }
            } else {
                Family::MoldedFlat {
                    prefix: prefix.to_owned(),
                }
            });
            let across = if fields == Fields::Chip { "W" } else { "E" };
            n.given = if gull {
                vec![("E", l), ("D", w)]
            } else {
                vec![("L", l), (across, w)]
            };
            if c.eat('X') {
                n.height = Some(c.length("the height")?);
            }
            n
        }
        Fields::Balls => balls(&mut c)?,
        _ => rows(fields, &mut c)?,
    };
    n.density = density;
    n.set_in = matches!(prefix, "PQFN" | "PSON");
    tail(&mut n, &mut c)?;
    if !c.rest.is_empty() {
        return unknown(format!("{:?} at its end means nothing", c.rest));
    }
    Ok(n)
}

fn rows(fields: Fields, c: &mut Cursor) -> Result<Named, Error> {
    let pitch = c.length("the pitch")?;
    c.need('P', "the pitch")?;
    let x = c.length("the first size")?;
    c.need('X', "the first size")?;
    let mut sizes = vec![("e", pitch), ("E", x)];
    if fields != Fields::Rows {
        sizes.push(("D", c.length("the second size")?));
        c.need('X', "the second size")?;
    }
    let height = c.length("the height")?;
    c.need('-', "the height")?;
    let mut pins = c.count("the pin count")?;
    let mut notes = Vec::new();
    if c.eat('_') {
        let other = c.count("the count of positions")?;
        notes.push(Note::LeftOut {
            count: pins.abs_diff(other),
            of: pins.max(other),
        });
        pins = pins.max(other);
    }
    // One pin more than the sides can share is the exposed pad.
    let sides = if matches!(fields, Fields::Rows | Fields::Son) {
        2
    } else {
        4
    };
    let few = fields == Fields::Rows && matches!(pins, 3 | 5);
    let exposed = c.rest.contains('T') || (pins % sides == 1 && !few);
    let leads = pins - usize::from(exposed);
    let family = match fields {
        Fields::Rows if few => Family::GullWingDual { pins: 6 },
        _ if leads == 0 || leads % 2 != 0 => {
            return unknown(format!("{leads} pins do not fill two equal sides"));
        }
        Fields::Rows => Family::GullWingDual { pins: leads },
        Fields::Son => Family::NoLeadDual { pins: leads },
        _ => {
            let y = sizes.iter().find(|s| s.0 == "D").map_or(x, |s| s.1);
            let [pins_x, pins_y] = share(leads, x, y);
            if pins_x != pins_y {
                notes.push(Note::SidesGuessed {
                    left_right: pins_x,
                    top_bottom: pins_y,
                });
            }
            if fields == Fields::Carrier {
                Family::ChipCarrier {
                    prefix: "CQFP".into(),
                    pins_x,
                    pins_y,
                }
            } else if fields == Fields::Quad {
                Family::GullWingQuad { pins_x, pins_y }
            } else {
                Family::NoLeadQuad { pins_x, pins_y }
            }
        }
    };
    let mut n = Named::new(family);
    n.pins = leads;
    n.given = sizes;
    n.height = Some(height);
    n.exposed = exposed;
    n.notes = notes;
    if few {
        n.notes.push(Note::EmptyLeads {
            leads,
            positions: 6,
        });
    }
    Ok(n)
}

/// How `leads` pins share the sides of a body `x` by `y`: on the left and right, and at the top
/// and bottom.
pub(super) fn share(leads: usize, x: f64, y: f64) -> [usize; 2] {
    let half = leads / 2;
    if (x - y).abs() < 0.01 && half.is_multiple_of(2) {
        return [half / 2; 2];
    }
    let side = (half as f64 * y / (x + y)).round() as usize;
    let side = side.clamp(1, half.max(2) - 1);
    [side, half - side]
}

fn balls(c: &mut Cursor) -> Result<Named, Error> {
    let count = c.count("the ball count")?;
    let hard = c.eat('N');
    if !hard {
        c.need('C', "the ball count")?;
    }
    let first = c.length("the pitch")?;
    let second = if c.eat('X') {
        Some(c.length("the second pitch")?)
    } else {
        None
    };
    c.need('P', "the pitch")?;
    let cols = c.count("the count of columns")?;
    c.need('X', "the count of columns")?;
    let rows = c.count("the count of rows")?;
    c.need('_', "the count of rows")?;
    let x = c.length("the first size")?;
    c.need('X', "the first size")?;
    let y = c.length("the second size")?;
    c.need('X', "the second size")?;
    let height = c.length("the height")?;
    let most = crate::validate::MAX_ROWS;
    if rows > most || cols > most {
        return unknown(format!("a grid has at most {most} rows and columns"));
    }
    if count > rows * cols {
        return unknown(format!("{count} balls do not fit on {cols} x {rows}"));
    }
    let mut n = Named::new(Family::Bga { rows, cols });
    n.given = vec![("E", x), ("D", y)];
    match second {
        Some(second) => n.given.extend([("eE", first), ("eD", second)]),
        None => n.given.push(("e", first)),
    }
    n.height = Some(height);
    if count < rows * cols {
        n.pins = count;
        n.left_out = Some(Note::LeftOut {
            count: rows * cols - count,
            of: rows * cols,
        });
    }
    if hard {
        n.notes.push(Note::HardBalls);
    }
    Ok(n)
}

/// What can follow the pin count: lead length and width, ball diameter and exposed pad. A two-pin
/// part may have a count too.
fn tail(n: &mut Named, c: &mut Cursor) -> Result<(), Error> {
    if (n.pins == 2 || matches!(n.family, Family::Chip { .. } | Family::MoldedFlat { .. }))
        && c.eat('-')
        && c.count("the pin count")? != 2
    {
        return unknown("such a part has two pins");
    }
    let mut set = |symbol: &'static str, v: f64| {
        n.given.retain(|g| g.0 != symbol);
        n.given.push((symbol, v));
    };
    if c.eat('L') {
        let length = c.length("the lead length")?;
        match n.family {
            Family::Chip { .. } => set("t", length),
            Family::MoldedFlat { .. } => set("Lp", length),
            _ if c.eat('X') => {
                set("L", length);
                set("b", c.length("the lead width")?);
            }
            _ => n.notes.push(Note::LeadTolerance { mm: length }),
        }
    }
    if c.eat('D') {
        let ball = c.length("the ball diameter")?;
        n.given.push(("b", ball));
    }
    if c.eat('T') {
        let x = c.length("the exposed pad")?;
        let y = if c.eat('X') {
            c.length("the exposed pad")?
        } else {
            x
        };
        n.given.extend([("E2", x), ("D2", y)]);
        n.exposed = true;
    }
    Ok(())
}
