//! Names as datasheets, distributors and the KiCad libraries write them.

use super::ipc::share;
use super::{Candidate, Named, complete, standard, unknown};
use crate::Error;
use crate::jedec::{self, Outline};
use crate::spec::{Family, Form};

/// A name without what separates its parts.
fn key(text: &str) -> String {
    (text.chars().filter(char::is_ascii_alphanumeric))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// The outline as it is.
pub(super) fn plain(o: &Outline) -> Candidate {
    let mut n = Named::new(o.family());
    n.exposed = true;
    standard(o, &n)
}

/// What a KiCad name says about the kind of part before its package, as in `D_DO-35` and
/// `R_Axial_DIN0207`.
const LEADING: &[&str] = &[
    "R", "C", "CP", "L", "D", "LED", "CRYSTAL", "SMD", "AXIAL", "MELF",
];

/// The outlines whose id or other name this is, also with a KiCad name's additions around it.
pub(super) fn outlines(text: &str) -> Vec<Candidate> {
    let sized = text
        .split('_')
        .any(|w| w.starts_with('W') || sizes(w).is_some_and(|v| v.len() > 1));
    let all = jedec::built_in();
    let mut from = text;
    loop {
        let mut head = from;
        loop {
            let want = key(head);
            // `0603` is read elsewhere, where it can be a capacitor too, but not `4X0603`.
            let chip = want
                .trim_end_matches('M')
                .bytes()
                .all(|c| c.is_ascii_digit());
            let found: Vec<Outline> = all
                .iter()
                .filter(|_| !chip)
                // A size behind the name of a kind says which of its packages it is.
                .filter(|o| head == from || !sized || o.kinds().is_empty())
                .filter(|o| key(&o.id) == want || o.aliases().any(|a| key(a) == want))
                .cloned()
                .collect();
            if !found.is_empty() {
                return with(&found, from.strip_prefix(head).unwrap_or_default());
            }
            match head.rsplit_once('_') {
                Some((before, _)) => head = before,
                None => break,
            }
        }
        match from.split_once('_') {
            Some((first, rest)) if LEADING.contains(&first) => from = rest,
            _ => return Vec::new(),
        }
    }
}

/// The outlines with what the rest of a KiCad name adds to them: the distance between the holes,
/// and whether the part lies or stands.
fn with(found: &[Outline], rest: &str) -> Vec<Candidate> {
    let has = |word: &str| rest.contains(word);
    let holes = (rest.split('_'))
        .find_map(|w| w.strip_prefix('P').and_then(sizes))
        .and_then(|v| (v.len() == 1).then(|| v[0]));
    // Whether it stands, or lies on its flange or its face.
    let other_way = |o: &Outline| match o.family() {
        Family::Flange { lying: false, .. } => {
            ["HORIZONTAL", "TABUP", "TABDOWN"].iter().any(|w| has(w))
        }
        Family::Flange { face_down, .. } => {
            has("VERTICAL") || has(if face_down { "TABDOWN" } else { "TABUP" })
        }
        _ => false,
    };
    let mut all = Vec::new();
    for o in found {
        if other_way(o) {
            continue;
        }
        let mut c = plain(o);
        if let Family::Flange { .. } = o.family() {
            staggered(&mut c, rest);
        }
        if let Family::RoundCan { .. } = o.family() {
            c.spec.body.form = [("WINDOW", Form::Window), ("LENS", Form::Lens)]
                .iter()
                .find_map(|(word, form)| has(word).then_some(*form));
        }
        if let (Some(e), Family::Axial { .. } | Family::Radial { .. }) = (holes, o.family()) {
            c.spec.dims.set("e", crate::dim::Dim::basic(e));
            c.origins.insert("e".into(), super::Origin::Name);
        }
        if let (true, Family::Axial { prefix, .. }) = (has("VERTICAL"), o.family()) {
            // A family of its own hides the outline's numbers.
            c.spec.pins = o.pins();
            c.spec.family = Some(Family::Axial {
                prefix,
                vertical: true,
            });
        }
        all.push(c);
    }
    all
}

/// What a KiCad name of a flange-mounted part says of its leads: `P2.54x3.7mm` is the pitch in a
/// row and the distance between the two rows, `StaggerOdd` and `StaggerEven` say which leads stand
/// in front, and `Lead3.8mm` how long they are.
fn staggered(c: &mut Candidate, rest: &str) {
    let word = |start: &str| {
        (rest.split('_'))
            .find_map(|w| w.strip_prefix(start).and_then(sizes))
            .unwrap_or_default()
    };
    let mut given = Vec::new();
    let front = [("STAGGERODD", "e2", "e1"), ("STAGGEREVEN", "e1", "e2")];
    let front = front.iter().find(|(w, ..)| rest.contains(w));
    if let (Some((_, row, other)), [pitch, between]) = (front, &word("P")[..]) {
        given.extend([("e", pitch / 2.0), (*row, *between), (*other, 0.0)]);
    }
    if let [long] = word("LEAD")[..] {
        given.push(("L1", long));
    }
    for (row, v) in given {
        c.spec.dims.set(row, crate::dim::Dim::basic(v));
        c.origins.insert(row.into(), super::Origin::Name);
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
    /// The pitch between rows, when it is another one than that between columns.
    pitch_y: Option<f64>,
    /// The distance between two rows of holes.
    row: Option<f64>,
    /// It has an exposed pad.
    exposed: bool,
    /// Its size.
    pad: Option<(f64, f64)>,
    grid: Option<(usize, usize)>,
}

pub(super) fn sizes(text: &str) -> Option<Vec<f64>> {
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
            let v = sizes(number).filter(|v| v.len() <= 2);
            let Some(v) = v else {
                return unknown(format!("{word:?} is not a pitch"));
            };
            p.pitch = Some(v[0]);
            p.pitch_y = v.get(1).copied();
            continue;
        } else if letters == "W" {
            p.row = sizes(number).filter(|v| v.len() == 1).map(|v| v[0]);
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
        } else if let (None, Ok(count @ 1000..=4096)) = (p.pins, number.parse()) {
            // More than any size.
            p.pins = Some(count);
        } else if let Some([v]) = sizes(number).as_deref() {
            let whole = !number.contains('.') && !number.ends_with("MM");
            if whole && p.pins.is_none() {
                p.pins = Some(*v as usize);
            } else if p.pitch.is_none() {
                p.pitch = Some(*v);
            }
        } else if let Some(Ok(v)) = number.strip_suffix('W').map(str::parse) {
            // `SOIC-16W`, the wide body, which its size says too.
            p.pins = Some(v);
        } else {
            return unknown(format!("{word:?} means nothing"));
        }
    }
    Ok(p)
}

/// The packages of a name that is no outline's and no IPC name.
pub(super) fn read(text: &str) -> Result<Vec<Candidate>, Error> {
    if let Some(found) = chips(text).or_else(|| super::parts::read(text)) {
        return found;
    }
    let p = split(text)?;
    let kind = p.kind.as_str();
    let same: Vec<&Outline> = (jedec::built_in().iter())
        .filter(|o| o.kinds().contains(&kind))
        .collect();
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
    let four = matches!(
        first.family(),
        Family::GullWingQuad { .. } | Family::NoLeadQuad { .. }
    );
    let counted = four && pins > 4 && pins % 4 == 1;
    let leads = pins - usize::from(counted);
    if leads == 0 || leads > 4096 {
        return unknown(format!("{kind} packages do not have {pins} pins"));
    }
    let no_lead = matches!(
        first.family(),
        Family::NoLeadDual { .. } | Family::NoLeadQuad { .. }
    );
    // A built-in outline may say how a count that fills no square is laid out.
    let (family, unlike) = match resized(&first.family(), &p, leads) {
        Ok(family) => (family, None),
        Err(e) if p.grid.is_none() => match same.iter().find(|o| o.pin_count() == leads) {
            Some(o) => (o.family(), Some(e)),
            None => return Err(e),
        },
        Err(e) => return Err(e),
    };
    let mut n = Named::new(family);
    n.grid = p.grid.is_some();
    n.exposed = counted || p.exposed || no_lead;
    if let Some((x, y, h)) = p.body {
        let [across, along] = body_symbols(&n.family);
        n.given.extend([(across, x), (along, y)]);
        n.height = h;
    }
    // The leads of a shrink DIP are closer than the usual ones.
    let pitch = p.pitch.or((kind == "SDIP").then_some(1.778));
    match (pitch, p.pitch_y) {
        (Some(x), Some(y)) => n.given.extend([("eE", x), ("eD", y)]),
        (x, _) => n.given.extend(x.map(|v| ("e", v))),
    }
    if let (Family::DualInLine { .. }, Some(row)) = (&n.family, p.row) {
        n.given.push(("eA", row));
    }
    if let Some((x, y)) = p.pad {
        n.given.extend([("E2", x), ("D2", y)]);
    }
    let missing = n.family.positions().saturating_sub(leads);
    if missing > 0 && matches!(n.family, Family::GullWingDual { .. }) {
        n.pins = leads;
        n.notes.push(
            "three or five leads: the empty ones of the six positions go in pins.missing".into(),
        );
    } else if missing > 0 {
        n.pins = leads;
        n.left_out = Some(format!(
            "{missing} of {} contacts are left out: list them in pins.missing",
            n.family.positions()
        ));
    }
    let mut found = complete(&n, |o| o.kinds().contains(&kind));
    if let (Some(e), None) = (unlike, &found[0].standard) {
        return Err(e);
    }
    // Metal in the top.
    let up = |c: &Candidate| c.spec.dims.get("D3").is_some();
    if ["SLUGUP", "TOPEP"].iter().any(|w| text.contains(w)) && found.iter().any(up) {
        found.retain(up);
    }
    // Without a size and a pitch, only a built-in outline says what the package is.
    let enough = match n.family {
        // Those with a usual pitch: the row spacing, or the pin count alone, says the rest.
        Family::DualInLine { .. } | Family::SingleInLine { .. } => true,
        _ => p.pitch.is_some() && p.body.is_some(),
    };
    if found[0].standard.is_none() && !enough {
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

/// The rows that hold the two body sizes of a name.
fn body_symbols(family: &Family) -> [&'static str; 2] {
    match family {
        Family::GullWingQuad { .. } => ["E1", "D1"],
        Family::ChipCarrier { prefix, .. } if !prefix.starts_with("LCC") => ["E1", "D1"],
        Family::GullWingDual { .. } | Family::SmallOutline { .. } | Family::DualInLine { .. } => {
            ["E1", "D"]
        }
        Family::SingleInLine { .. } => ["D", "E1"],
        _ => ["E", "D"],
    }
}

/// The family of a built-in outline with another count of leads.
fn resized(family: &Family, p: &Parts, leads: usize) -> Result<Family, Error> {
    let (x, y) = p.body.map_or((1.0, 1.0), |b| (b.0, b.1));
    let two = || {
        if leads.is_multiple_of(2) {
            Ok(leads)
        } else {
            unknown(format!(
                "{} packages have an even number of pins, not {leads}",
                p.kind
            ))
        }
    };
    let four = || two().map(|n| share(n.max(4), x, y));
    let mut family = family.clone();
    match &mut family {
        // Three and five leads stand on six positions.
        Family::GullWingDual { pins } if matches!(leads, 3 | 5) => *pins = 6,
        Family::GullWingDual { pins }
        | Family::NoLeadDual { pins }
        | Family::SmallOutline { pins, .. }
        | Family::ChipArray { pins, .. }
        | Family::DualInLine { pins, .. } => *pins = two()?,
        Family::SingleInLine { pins, .. } => *pins = leads,
        Family::GullWingQuad { pins_x, pins_y }
        | Family::NoLeadQuad { pins_x, pins_y }
        | Family::ChipCarrier { pins_x, pins_y, .. } => [*pins_x, *pins_y] = four()?,
        Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. } => {
            [*rows, *cols] = grid(p, leads)?;
        }
        _ => {}
    }
    Ok(family)
}

/// The rows and columns of a grid of balls.
fn grid(p: &Parts, balls: usize) -> Result<[usize; 2], Error> {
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
    Ok([rows, cols])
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
        (4..=6, "") => (digits, None),
        (4, "M" | "METRIC") => (digits, Some(true)),
        (8..=10, "METRIC") => (&digits[..digits.len() - 4], Some(false)),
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
