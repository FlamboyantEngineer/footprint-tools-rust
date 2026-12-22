//! Names as datasheets, distributors and the KiCad libraries write them.

use super::ipc::share;
use super::{Candidate, Named, complete, standard, unknown};
use crate::Error;
use crate::jedec::{self, Outline};
use crate::spec::Family;

/// A name without what separates its parts.
fn key(text: &str) -> String {
    text.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// The outline as it is.
fn plain(o: &Outline) -> Candidate {
    let mut n = Named::new(o.family());
    n.exposed = true;
    standard(o, &n)
}

/// The outlines whose id or other name this is, also with a KiCad name's additions behind it.
pub(super) fn outlines(text: &str) -> Vec<Candidate> {
    let mut text = text;
    loop {
        let want = key(text);
        let chip = want.len() <= 6 && want.starts_with(|c: char| c.is_ascii_digit());
        let found: Vec<Candidate> = jedec::all()
            .iter()
            .filter(|_| !chip)
            .filter(|o| key(&o.id) == want || o.aliases().iter().any(|a| key(a) == want))
            .map(plain)
            .collect();
        if !found.is_empty() {
            return found;
        }
        match text.rsplit_once('_') {
            Some((before, _)) => text = before,
            None => return Vec::new(),
        }
    }
}

/// What a part is called in front of a chip size, and the IPC prefix of its chip.
const CHIPS: &[(&str, &str)] = &[
    ("R", "RESC"),
    ("RES", "RESC"),
    ("RESISTOR", "RESC"),
    ("C", "CAPC"),
    ("CAP", "CAPC"),
    ("CAPACITOR", "CAPC"),
    ("CP", "CAPPC"),
    ("L", "INDC"),
    ("IND", "INDC"),
    ("INDUCTOR", "INDC"),
    ("FB", "BEADC"),
    ("BEAD", "BEADC"),
    ("F", "FUSC"),
    ("FUSE", "FUSC"),
    ("D", "DIOC"),
    ("DIODE", "DIOC"),
    ("LED", "LEDC"),
    ("TH", "THRMC"),
    ("NTC", "THRMC"),
    ("PTC", "THRMC"),
    ("VAR", "VARC"),
    ("RV", "VARC"),
];

/// The parts of a name.
#[derive(Debug, Default)]
struct Parts {
    /// The leading letters.
    kind: String,
    pins: Option<usize>,
    /// The two or three sizes.
    body: Option<(f64, f64, Option<f64>)>,
    pitch: Option<f64>,
    /// It has an exposed pad.
    exposed: bool,
    /// Its size.
    pad: Option<(f64, f64)>,
    grid: Option<(usize, usize)>,
}

fn sizes(text: &str) -> Option<Vec<f64>> {
    let text = text.strip_suffix("MM").unwrap_or(text);
    text.split('X')
        .map(|v| v.trim_end_matches("MM").parse::<f64>().ok())
        .map(|v| v.filter(|v| *v > 0.0 && *v < 1000.0))
        .collect()
}

fn split(text: &str) -> Result<Parts, Error> {
    let mut p = Parts::default();
    let words = text.split(|c: char| c.is_whitespace() || matches!(c, '_' | '-' | '/'));
    for word in words.filter(|w| !w.is_empty()) {
        let digit = word.find(|c: char| c.is_ascii_digit());
        let (letters, number) = word.split_at(digit.unwrap_or(word.len()));
        if p.kind.is_empty() && !letters.is_empty() {
            letters.clone_into(&mut p.kind);
            if number.is_empty() {
                continue;
            }
        } else if letters == "P" {
            let v = sizes(number).filter(|v| v.len() == 1);
            let Some(v) = v else {
                return unknown(format!("{word:?} is not a pitch"));
            };
            p.pitch = Some(v[0]);
            continue;
        } else if letters == "EP" && !number.is_empty() {
            let v = sizes(number).filter(|v| v.len() == 2);
            let Some(v) = v else {
                return unknown(format!("{word:?} is not the size of an exposed pad"));
            };
            p.exposed = true;
            p.pad = Some((v[0], v[1]));
            continue;
        } else if letters == "LAYOUT" {
            let v = sizes(number).filter(|v| v.len() == 2);
            p.grid = v.map(|v| (v[0] as usize, v[1] as usize));
            continue;
        } else if !letters.is_empty() {
            // `HandSoldering`, `ThermalVias` and the like.
            continue;
        }
        if number.ends_with("EP") {
            p.exposed = true;
        } else if number.contains('X') {
            match sizes(number).as_deref() {
                Some([x, y]) => p.body = Some((*x, *y, None)),
                Some([x, y, h]) => p.body = Some((*x, *y, Some(*h))),
                _ => return unknown(format!("{word:?} is not a size")),
            }
        } else if let Some([v]) = sizes(number).as_deref() {
            let whole = !number.contains('.') && !number.ends_with("MM");
            if whole && p.pins.is_none() {
                p.pins = Some(*v as usize);
            } else if p.pitch.is_none() {
                p.pitch = Some(*v);
            }
        } else {
            return unknown(format!("{word:?} means nothing"));
        }
    }
    Ok(p)
}

/// The packages of a name that is no outline's and no IPC name.
pub(super) fn read(text: &str) -> Result<Vec<Candidate>, Error> {
    if let Some(found) = chips(text) {
        return found;
    }
    let p = split(text)?;
    let kind = p.kind.as_str();
    let all = jedec::all();
    let same: Vec<&Outline> = (all.iter()).filter(|o| o.kinds().contains(&kind)).collect();
    let Some(first) = same.first() else {
        return unknown(format!(
            "{kind:?} is not a kind of package that is built in, and {text:?} is not an IPC name \
             such as SOIC127P600X175-8N"
        ));
    };
    let Some(pins) = p.pins else {
        return unknown(format!("{kind} needs a pin count, such as {}", {
            let n = first.pin_count();
            format!("{kind}-{n}")
        }));
    };
    // An exposed pad may be counted with the pins.
    let sides = match first.family() {
        Family::GullWingDual { .. } | Family::NoLeadDual { .. } => 2,
        Family::GullWingQuad { .. } | Family::NoLeadQuad { .. } => 4,
        _ => 1,
    };
    let counted = pins > sides && pins % sides == 1 && sides == 4;
    let leads = pins - usize::from(counted);
    if leads == 0 || leads > 4096 || leads % sides.min(2) != 0 {
        return unknown(format!(
            "{kind} packages have an even number of pins, not {pins}"
        ));
    }
    let no_lead = matches!(
        first.family(),
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. }
    );
    let mut family = match first.family() {
        Family::GullWingDual { .. } => Family::GullWingDual { pins: leads },
        Family::NoLeadDual { .. } => Family::NoLeadDual { pins: leads },
        quad @ (Family::GullWingQuad { .. } | Family::NoLeadQuad { .. }) => {
            let (x, y) = p.body.map_or((1.0, 1.0), |b| (b.0, b.1));
            let [pins_x, pins_y] = share(leads, x, y);
            if matches!(quad, Family::GullWingQuad { .. }) {
                Family::GullWingQuad { pins_x, pins_y }
            } else {
                Family::NoLeadQuad { pins_x, pins_y }
            }
        }
        other => other,
    };
    if let Family::Bga { .. } = family {
        family = grid(&p, leads)?;
    }
    let mut n = Named::new(family);
    n.exposed = counted || p.exposed || no_lead;
    if let Some((x, y, h)) = p.body {
        let quad = matches!(n.family, Family::GullWingQuad { .. });
        let gull = quad || matches!(n.family, Family::GullWingDual { .. });
        n.given.push((if gull { "E1" } else { "E" }, x));
        n.given.push((if quad { "D1" } else { "D" }, y));
        n.height = h;
    }
    n.given.extend(p.pitch.map(|v| ("e", v)));
    if let Some((x, y)) = p.pad {
        n.given.extend([("E2", x), ("D2", y)]);
    }
    let missing = n.family.positions() - leads;
    if missing > 0 {
        n.notes.push(format!(
            "{missing} of {} balls are left out: list them in pins.missing",
            n.family.positions()
        ));
    }
    let found = complete(&n, |o| o.kinds().contains(&kind));
    // Without a size and a pitch, only a built-in outline says what the package is.
    if found[0].standard.is_none() && (n.get("e").is_none() || p.body.is_none()) {
        let mut have: Vec<usize> = same.iter().map(|o| o.pin_count()).collect();
        have.sort_unstable();
        have.dedup();
        let have: Vec<String> = have.iter().map(ToString::to_string).collect();
        return unknown(format!(
            "no built-in {kind} fits it (they have {} pins): add the body size and the pitch, \
             such as {kind}-{pins}_5x5mm_P0.5mm",
            have.join(", ")
        ));
    }
    Ok(found)
}

/// The rows and columns of a grid of balls.
fn grid(p: &Parts, balls: usize) -> Result<Family, Error> {
    let most = crate::validate::MAX_ROWS;
    let side = (balls as f64).sqrt().round() as usize;
    if p.grid.is_none() && side * side != balls {
        return unknown(format!(
            "{balls} balls make no square grid: give it, such as Layout16x16"
        ));
    }
    let (cols, rows) = p.grid.unwrap_or((side, side));
    if cols == 0 || rows == 0 || cols > most || rows > most || cols * rows < balls {
        return unknown(format!("{balls} balls do not fit on {cols} x {rows}"));
    }
    Ok(Family::Bga { rows, cols })
}

/// A chip size with or without the kind of part and its other code: `0603`, `C0603`, `1608M`,
/// `R_0603_1608Metric`. `None` when the text is none.
fn chips(text: &str) -> Option<Result<Vec<Candidate>, Error>> {
    let word = key(text);
    let digit = word.find(|c: char| c.is_ascii_digit())?;
    let (letters, code) = word.split_at(digit);
    let prefix = CHIPS.iter().find(|(l, _)| *l == letters).map(|(_, p)| *p);
    if prefix.is_none() && !letters.is_empty() {
        return None;
    }
    let end = (code.find(|c: char| !c.is_ascii_digit())).unwrap_or(code.len());
    let (digits, unit) = code.split_at(end);
    // KiCad joins both codes: `0603` and `1608Metric`, `01005` and `0402Metric`.
    let (code, metric) = match (digits.len(), unit) {
        (4 | 5, "") => (digits, None),
        (4, "M" | "METRIC") => (digits, Some(true)),
        (8 | 9, "METRIC") => (&digits[..digits.len() - 4], Some(false)),
        _ => return None,
    };
    let prefixes: &[&str] = match &prefix {
        Some(p) => std::slice::from_ref(p),
        None => &["RESC", "CAPC", "INDC"],
    };
    let mut found = Vec::new();
    for as_metric in [false, true] {
        if metric.is_some_and(|m| m != as_metric) {
            continue;
        }
        let id = if as_metric {
            format!("{code}M")
        } else {
            code.to_owned()
        };
        let Some(o) = jedec::find(&id) else {
            continue;
        };
        for prefix in prefixes {
            let mut n = Named::new(Family::Chip {
                prefix: (*prefix).to_owned(),
            });
            if as_metric && metric.is_none() {
                n.notes
                    .push(format!("{code} read as a metric code, which is {}", o.id));
            }
            found.push(standard(&o, &n));
        }
    }
    if found.is_empty() {
        return Some(unknown(format!("no chip size {code} is built in")));
    }
    Some(Ok(found))
}
