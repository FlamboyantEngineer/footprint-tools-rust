//! Names of the KiCad libraries for parts that no standard names: `CP_Radial_D5.0mm_P2.00mm`,
//! `C_Rect_L7.2mm_W2.5mm_P5.00mm`, `CP_Elec_6.3x5.8`, `PinHeader_2x05_P2.54mm_Vertical`.

use super::common::sizes;
use super::{Candidate, Named, Note, complete, unknown};
use crate::Error;
use crate::spec::Family;

/// The sizes of a name by their letter.
struct Sizes(Vec<(char, f64)>);

impl Sizes {
    fn of(words: &[&str]) -> Self {
        let one = |w: &&str| {
            let letter = w.chars().next().filter(char::is_ascii_uppercase)?;
            let v = sizes(&w[1..])?;
            (v.len() == 1).then(|| (letter, v[0]))
        };
        Sizes(words.iter().filter_map(one).collect())
    }

    fn get(&self, letter: char) -> Option<f64> {
        self.0.iter().find(|s| s.0 == letter).map(|s| s.1)
    }

    fn need(&self, letter: char, what: &str) -> Result<f64, Error> {
        self.get(letter).map_or_else(
            || unknown(format!("it needs the {what}, such as {letter}5.0mm")),
            Ok,
        )
    }
}

/// The start of the IPC prefix of a part, by what KiCad calls it.
fn kind(class: &str) -> Option<&'static str> {
    Some(match class {
        "R" => "RES",
        "C" => "CAP",
        "CP" => "CAPP",
        "L" => "IND",
        "D" => "DIO",
        "LED" => "LED",
        "FUSE" => "FUS",
        "RV" | "VARISTOR" => "VAR",
        "CRYSTAL" => "XTAL",
        _ => return None,
    })
}

/// The packages of such a name, or `None` when it is none.
pub(super) fn read(text: &str) -> Option<Result<Vec<Candidate>, Error>> {
    let words: Vec<&str> = text.split('_').filter(|w| !w.is_empty()).collect();
    let (first, rest) = words.split_first()?;
    let given = Sizes::of(rest);
    let named = match (*first, rest.first().copied()) {
        ("PINHEADER", Some(count)) => header("", count, &given, rest),
        ("PINSOCKET", Some(count)) => header("S", count, &given, rest),
        ("IDC-HEADER" | "BOXHEADER", Some(count)) => header("B", count, &given, rest),
        ("TESTPOINT", _) => test_point(&given),
        ("STANDOFF" | "SPACER", Some("SMD")) => standoff(first, &given, rest),
        ("R" | "C" | "L", Some("ARRAY")) => array(kind(first)?, rest.get(1..).unwrap_or_default()),
        ("CRYSTAL" | "OSCILLATOR", Some("SMD")) => oscillator(first, rest),
        ("CP", Some("ELEC")) => can(rest.get(1).copied().unwrap_or_default()),
        ("LED", Some(w)) if w.starts_with('D') => round("LEDRD", &given, 2),
        (class, Some(form)) => {
            let kind = kind(class)?;
            match form {
                "AXIAL" => axial(kind, &given, rest),
                "RADIAL" if given.get('D').is_some() => round(&format!("{kind}RD"), &given, 2),
                "RADIAL-3" => round(&format!("{kind}RD"), &given, 3),
                "RADIAL-4" if let Some([e, e1]) = square(rest) => {
                    given.need('D', "diameter").map(|d| {
                        let family = Family::Radial {
                            prefix: format!("{kind}RD"),
                            pins: 4,
                        };
                        named(family, vec![("D", d), ("e", e), ("e1", e1)], given.get('H'))
                    })
                }
                "RADIAL-4" => round(&format!("{kind}RD"), &given, 4),
                "DISC" => disc(kind, &given),
                "RECT" | "RADIAL" => rect(kind, &given, None),
                "RECT-4" => match square(rest) {
                    Some(four) => rect(kind, &given, Some(four)),
                    None => {
                        unknown("it needs both distances between the leads, such as P37.50x10.20mm")
                    }
                },
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(named.and_then(|n| complete(n, |_| true)))
}

/// How far four leads in a square are apart, along the part and across it: `P37.50x10.20mm`.
fn square(words: &[&str]) -> Option<[f64; 2]> {
    let both = (words.iter()).find_map(|w| w.strip_prefix('P').and_then(sizes))?;
    both.try_into().ok()
}

/// A standoff or a spacer: `Standoff_SMD_M3_D6mm_H3mm_Peg4.35mm_Below1.4mm`.
fn standoff(class: &str, s: &Sizes, words: &[&str]) -> Result<Named, Error> {
    let after = |start: &str| {
        let size = |w: &&str| w.strip_prefix(start).and_then(sizes);
        words.iter().find_map(size).and_then(|v| v.first().copied())
    };
    let plain = class == "SPACER";
    let bore = if plain {
        after("HOLE").map_or_else(|| unknown("it needs the hole, such as Hole3.3mm"), Ok)?
    } else {
        s.need('M', "thread")?
    };
    let mut given = vec![(if plain { "P" } else { "M" }, bore)];
    let level = words.contains(&"HORIZONTAL");
    if level {
        given.push(("E", s.need('L', "length")?));
        given.push(("D", s.need('W', "width")?));
        let pins = [("D1", "PEG"), ("L", "BELOW")];
        given.extend((pins.into_iter()).filter_map(|(row, w)| Some((row, after(w)?))));
    } else {
        given.push(("D", s.need('D', "diameter")?));
        let more = [
            ("D1", "PEG"),
            ("L", "BELOW"),
            ("L2", "THREADDEPTH"),
            ("L1", "STUD"),
        ];
        given.extend(
            more.into_iter()
                .filter_map(|(row, w)| Some((row, after(w)?))),
        );
    }
    let prefix = match (plain, level) {
        (true, true) if after("PEG").is_some() => "SPCPRA",
        (true, true) => "SPCRA",
        (true, false) => "SPC",
        (false, true) => "STDIRA",
        (false, false) if after("STUD").is_some() => "STDE",
        (false, false) => "STDI",
    };
    let family = Family::Standoff {
        prefix: prefix.to_owned(),
    };
    Ok(named(family, given, Some(s.need('H', "height")?)))
}

fn named(family: Family, given: Vec<(&'static str, f64)>, height: Option<f64>) -> Named {
    let mut n = Named::new(family);
    n.given = given;
    n.height = height;
    n
}

fn round(prefix: &str, s: &Sizes, pins: usize) -> Result<Named, Error> {
    let d = s.need('D', "diameter")?;
    let mut given = vec![("D", d)];
    let usual = prefix.starts_with("LED").then_some(2.54);
    match s.get('P').or(usual) {
        Some(e) => given.push(("e", e)),
        None => return unknown("it needs the distance between the leads, such as P2.00mm"),
    }
    let prefix = prefix.to_owned();
    Ok(named(Family::Radial { prefix, pins }, given, s.get('H')))
}

fn disc(kind: &str, s: &Sizes) -> Result<Named, Error> {
    let given = vec![
        ("D", s.need('D', "diameter")?),
        ("W", s.need('W', "thickness")?),
        ("e", s.need('P', "distance between the leads")?),
    ];
    let prefix = format!("{kind}RB");
    Ok(named(Family::Radial { prefix, pins: 2 }, given, s.get('H')))
}

fn rect(kind: &str, s: &Sizes, four: Option<[f64; 2]>) -> Result<Named, Error> {
    let mut given = vec![("L", s.need('L', "length")?), ("W", s.need('W', "width")?)];
    match four {
        Some([along, across]) => given.extend([("e", along), ("e1", across)]),
        None => given.push(("e", s.need('P', "distance between the leads")?)),
    }
    let pins = if four.is_some() { 4 } else { 2 };
    let prefix = match kind {
        "XTAL" => "XTALR".to_owned(),
        _ => format!("{kind}RR"),
    };
    Ok(named(Family::Radial { prefix, pins }, given, s.get('H')))
}

fn axial(kind: &str, s: &Sizes, words: &[&str]) -> Result<Named, Error> {
    let mut given = vec![("L", s.need('L', "length")?)];
    let form = match (s.get('D'), s.get('W')) {
        (Some(d), _) => {
            given.push(("D", d));
            "AD"
        }
        (None, Some(w)) => {
            given.push(("W", w));
            "AR"
        }
        _ => return unknown("it needs the diameter, such as D2.5mm"),
    };
    given.extend(s.get('P').map(|e| ("e", e)));
    let family = Family::Axial {
        prefix: format!("{kind}{form}"),
        vertical: words.contains(&"VERTICAL"),
    };
    Ok(named(family, given, None))
}

/// An aluminium electrolytic capacitor, by the diameter and height of its can.
fn can(size: &str) -> Result<Named, Error> {
    let Some([d, h]) = sizes(size)
        .as_deref()
        .and_then(|v| <[f64; 2]>::try_from(v).ok())
    else {
        return unknown("it needs the diameter and height of the can, such as 6.3x5.8");
    };
    let mut n = named(
        Family::Can {
            prefix: "CAPAE".into(),
        },
        vec![("D1", d), ("A", h)],
        None,
    );
    n.notes.push(Note::CanBase);
    Ok(n)
}

/// A header, a box header (`B`) or a socket (`S`), upright or at a right angle, through the board or
/// on it.
fn header(kind: &str, count: &str, s: &Sizes, words: &[&str]) -> Result<Named, Error> {
    let numbers: Option<Vec<usize>> = count.split('X').map(|v| v.parse().ok()).collect();
    let Some(&[rows, pins]) = numbers.as_deref() else {
        return unknown(format!(
            "{count:?} is not a count of rows and pins, such as 2x05"
        ));
    };
    if !(1..=8).contains(&rows) || !(1..=512).contains(&pins) {
        return unknown(format!(
            "a header of {rows} rows with {pins} pins cannot be made"
        ));
    }
    let on_board = words.contains(&"SMD");
    let right = words.contains(&"HORIZONTAL");
    if on_board && (right || rows > 2) {
        return unknown("an SMT header is upright, with 1 or 2 rows");
    }
    let prefix = format!(
        "{}HDR{kind}{}{}",
        if on_board { "SM" } else { "" },
        if right { "RA" } else { "V" },
        if on_board && kind != "B" && words.contains(&"PIN1RIGHT") {
            "R"
        } else {
            ""
        }
    );
    let pitch = s.get('P').unwrap_or(2.54);
    let family = Family::Header { prefix, rows, pins };
    let mut n = named(family, vec![("e", pitch)], None);
    if words.iter().any(|w| w.starts_with("LATCH")) {
        n.notes.push(Note::Latches);
    }
    Ok(n)
}

fn test_point(s: &Sizes) -> Result<Named, Error> {
    let given = vec![("D", s.need('D', "diameter")?)];
    let prefix = "TPC".to_owned();
    Ok(named(Family::TestPoint { prefix }, given, None))
}

/// A crystal or oscillator on terminals under its corners, or under its ends.
fn oscillator(class: &str, words: &[&str]) -> Result<Named, Error> {
    let size = (words.iter().rev()).find_map(|w| sizes(w).filter(|v| v.len() == 2));
    let Some([x, y]) = size.and_then(|v| <[f64; 2]>::try_from(v).ok()) else {
        return unknown("it needs the size of the body, such as 3.2x2.5mm");
    };
    let given = vec![("E", x), ("D", y)];
    let ends = |what: &str| words.iter().any(|w| w.ends_with(what));
    if class == "CRYSTAL" && !ends("PIN") {
        let prefix = "XTAL".to_owned();
        return Ok(named(Family::Can { prefix }, given, None));
    }
    let two = ends("2PIN");
    let family = Family::Dfn {
        prefix: if class == "CRYSTAL" {
            "XTALDFN"
        } else {
            "OSCDFN"
        }
        .into(),
        pins: if two { 2 } else { 4 },
    };
    Ok(named(family, given, None))
}

/// An array of chips in one body: `Convex-8`, its size and its pitch.
fn array(kind: &str, words: &[&str]) -> Result<Named, Error> {
    let first = words.first().copied().unwrap_or_default();
    let (form, pins) = first.split_once('-').unwrap_or((first, ""));
    let form = match form {
        "CONVEX" if kind == "RES" => "CAXE",
        "CONCAVE" => "CAV",
        "FLAT" => "CAF",
        _ => return unknown("an array is Convex, Concave or Flat"),
    };
    let pins = pins.parse().unwrap_or(0);
    if !(2..=256).contains(&pins) || pins % 2 != 0 {
        return unknown("it needs an even count of terminals, such as Convex-8");
    }
    let size = words.iter().find_map(|w| sizes(w).filter(|v| v.len() == 2));
    let Some([x, y]) = size.and_then(|v| <[f64; 2]>::try_from(v).ok()) else {
        return unknown("it needs the size of the body, such as 1.6x3.2mm");
    };
    let family = Family::ChipArray {
        prefix: format!("{kind}{form}"),
        pins,
    };
    let pitch = Sizes::of(words).need('P', "pitch")?;
    let given = vec![("E", x), ("D", y), ("e", pitch)];
    Ok(named(family, given, None))
}
