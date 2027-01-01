//! Names as datasheets, distributors and the KiCad libraries write them.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use super::ipc::share;
use super::{Candidate, Named, Note, complete, standard, unknown};
use crate::Error;
use crate::dim::Dim;
use crate::jedec::{self, Outline};
use crate::spec::{Family, Form};

/// Whether a character stands between the words of a name.
pub(super) fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '_' | '-' | '/')
}

/// The makers that stand in front of a package in names of the KiCad libraries.
const MAKERS: &[&str] = &[
    "ALLEGRO",
    "ALTERA",
    "AMS",
    "ANALOG",
    "BOSCH",
    "CYPRESS",
    "DIODES",
    "INFINEON",
    "LATTICE",
    "LINEAR",
    "MAXIM",
    "MICROCHIP",
    "MICROSEMI",
    "MPS",
    "NEXPERIA",
    "NORDIC",
    "NXP",
    "ONSEMI",
    "QORVO",
    "RENESAS",
    "RICHTEK",
    "ROHM",
    "ST",
    "STM",
    "TI",
    "TEXAS",
    "TOSHIBA",
    "VISHAY",
    "WINBOND",
    "XILINX",
];

/// The name of a footprint behind that of its KiCad library, as in `Package_SO:SOIC-8`.
pub(super) fn without_library(name: &str) -> &str {
    match name.split_once(':') {
        Some((library, rest)) if !library.contains([' ', '(']) => rest.trim(),
        _ => name,
    }
}

/// A name without the `L` for leads behind its pin count, as in `SOT-23-5L`.
pub(super) fn without_leads(text: &str) -> Option<String> {
    let (name, rest) = text.split_at(text.find('_').unwrap_or(text.len()));
    let name = name.strip_suffix('L')?;
    (name.ends_with(|c: char| c.is_ascii_digit())).then(|| format!("{name}{rest}"))
}

/// The name of the package behind that of its maker.
pub(super) fn without_maker(text: &str) -> &str {
    match text.split_once('_') {
        Some((maker, rest)) if MAKERS.contains(&maker) => rest,
        _ => text,
    }
}

/// Reads a name whose text in parentheses is not part of it, as distributors write them:
/// `8-SOIC (0.154", 3.90mm Width)` has the width of the body there, and `SOT-23-3 (TO-236)` another
/// name, which is read when the first one is none.
pub(super) fn with_aside(
    text: &str,
    read: impl Fn(&str) -> Result<Vec<Candidate>, Error>,
) -> Result<Vec<Candidate>, Error> {
    let aside = (text.split_once('(')).and_then(|(name, rest)| {
        let (aside, more) = rest.split_once(')')?;
        Some((format!("{} {}", name.trim(), more.trim()), aside.trim()))
    });
    let Some((name, aside)) = aside else {
        return read(text);
    };
    let mut found = match read(name.trim()) {
        Ok(found) => found,
        Err(e) => return read(aside).map_err(|_| e),
    };
    let width = aside.split_once("MM WIDTH").and_then(|(before, _)| {
        let number = before.rsplit(|c: char| c.is_whitespace()).next()?;
        number.parse::<f64>().ok()
    });
    if let Some(width) = width {
        let wide = |c: &Candidate| {
            let body = c.spec.dims.get("E1").or_else(|| c.spec.dims.get("E"));
            body.is_some_and(|d| (d.nominal() - width).abs() < 0.16)
        };
        if found.iter().any(wide) {
            found.retain(wide);
            return Ok(found);
        }
    } else if read(aside).is_ok() {
        return Ok(found);
    }
    for c in &mut found {
        c.notes.push(Note::NotRead {
            words: vec![aside.to_owned()],
        });
    }
    Ok(found)
}

/// Words that change neither the package nor its lands, or that are read elsewhere.
const PLAIN: &[&str] = &[
    "AK",
    "BODY",
    "CASE",
    "EP",
    "EXPOSED",
    "FACEDOWN",
    "FACEUP",
    "HORIZONTAL",
    "INLINE",
    "KA",
    "LEAD",
    "LEADS",
    "LENS",
    "METRIC",
    "MM",
    "NARROW",
    "PACKAGE",
    "PAD",
    "PB",
    "PIN",
    "PINS",
    "PITCH",
    "RADIAL",
    "SLUGDOWN",
    "SLUGUP",
    "SMD",
    "SMT",
    "STAGGEREVEN",
    "STAGGERODD",
    "TABDOWN",
    "TABUP",
    "THERMALVIAS",
    "TOPEP",
    "VERTICAL",
    "WIDE",
    "WINDOW",
];

/// What to say of the words of a name that are not understood.
///
/// # Errors
/// When one says that it is another part.
fn unread<'a>(words: impl Iterator<Item = &'a str>) -> Result<Vec<Note>, Error> {
    let mut notes = Vec::new();
    let mut left = Vec::new();
    for word in words {
        match word {
            "HANDSOLDER" | "HANDSOLDERING" => notes.push(Note::HandSoldering),
            "SMDSOCKET" => {
                return unknown("a socket on the surface of the board is another part");
            }
            _ if PLAIN.contains(&word) => {}
            _ => left.push(word.to_owned()),
        }
    }
    if !left.is_empty() {
        notes.push(Note::NotRead { words: left });
    }
    Ok(notes)
}

/// A name without what separates its parts. The point of a number stays: a standoff of 1.5 mm is not
/// one of 15 mm.
fn key(text: &str) -> String {
    let parts = text.as_bytes();
    let digit = |i: Option<usize>| i.and_then(|i| parts.get(i)).is_some_and(u8::is_ascii_digit);
    (text.char_indices())
        .filter(|(i, c)| {
            c.is_ascii_alphanumeric() || *c == '.' && digit(i.checked_sub(1)) && digit(Some(i + 1))
        })
        .map(|(_, c)| c.to_ascii_uppercase())
        .collect()
}

/// The outline as it is.
pub(super) fn plain(o: &Outline) -> Candidate {
    let mut n = Named::new(o.family());
    n.exposed = true;
    standard(o, &n)
}

/// The outlines by the keys of their ids and other names, in the order they have.
fn by_key() -> &'static HashMap<String, Vec<&'static Outline>> {
    static KEYS: OnceLock<HashMap<String, Vec<&'static Outline>>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let mut keys: HashMap<String, Vec<&Outline>> = HashMap::new();
        for o in jedec::outlines() {
            // Its id and another name can have the same key.
            let own: BTreeSet<String> = o.aliases().chain([o.id.as_str()]).map(key).collect();
            for k in own {
                keys.entry(k).or_default().push(o);
            }
        }
        keys
    })
}

/// What a KiCad name says about the kind of part before its package, as in `D_DO-35` and
/// `R_Axial_DIN0207`.
const LEADING: &[&str] = &[
    "R", "C", "CP", "L", "D", "LED", "CRYSTAL", "SMD", "AXIAL", "MELF",
];

/// The outlines whose id or other name this is, also with a KiCad name's additions around it.
///
/// # Errors
/// When the additions say that it is another part.
pub(super) fn outlines(text: &str) -> Result<Vec<Candidate>, Error> {
    let sized = text
        .split('_')
        .any(|w| w.starts_with('W') || sizes(w).is_some_and(|v| v.len() > 1));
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
            let mut found: Vec<&Outline> = (by_key().get(&want).into_iter().flatten())
                .copied()
                .filter(|_| !chip)
                // A size behind the name of a kind says which of its packages it is.
                .filter(|o| head == from || !sized || o.kinds().is_empty())
                .collect();
            // Two names can differ in their separators alone: `TO-5-2` and `TO-52`.
            let same = |o: &&Outline| {
                let is = |n: &str| n.eq_ignore_ascii_case(head);
                is(&o.id) || o.aliases().any(is)
            };
            if found.iter().any(same) {
                found.retain(same);
            }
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
            _ => return Ok(Vec::new()),
        }
    }
}

/// The position of the tab of an outline that is soldered to the board: that of a tabbed package, or
/// the wide lead that an `SOT-223` has alone on its side.
fn tab(o: &Outline) -> Option<usize> {
    let count = o.family().positions();
    match o.family() {
        Family::Tab { .. } => Some(count),
        Family::GullWingDual { .. } => {
            let pins = o.pins();
            let mut used = (count / 2 + 1..=count)
                .filter(|i| pins.numbers.get(i - 1).is_some_and(|n| !n.is_empty()));
            let (Some(only), None) = (used.next(), used.next()) else {
                return None;
            };
            let wide = pins.overrides.get(&only.to_string())?.lead_width?;
            let body = o.table().get("D")?.nominal();
            (wide > 0.4 * body).then_some(only)
        }
        _ => None,
    }
}

/// Gives the tab the number that a KiCad name has for it, as in `SOT-223-3_TabPin2`. `None` when the
/// outline has no tab on the board.
fn number_tab(c: &mut Candidate, o: &Outline, number: &str) -> Option<()> {
    let at = tab(o)?;
    let numbers = o.pins().numbers;
    if numbers.get(at - 1).is_some_and(|n| n == number) {
        return Some(());
    }
    c.spec.pins.rename.insert(at.to_string(), number.to_owned());
    // A cut lead has the number of the tab.
    if matches!(o.family(), Family::Tab { .. }) && numbers.iter().any(String::is_empty) {
        c.notes.push(Note::TabCounted);
    }
    Some(())
}

/// Whether a word is a size behind its letter, as `P2.54mm` and `EP3x3mm`, a metric chip code, or counts
/// exposed pads.
fn is_size(word: &str) -> bool {
    let number = word.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let is_length = number.ends_with("MM") || number.contains(['.', 'X']);
    number.ends_with("EP") || number.ends_with("METRIC") || is_length && sizes(number).is_some()
}

/// The outlines with what the rest of a KiCad name adds to them: the distance between the holes,
/// the number of the tab, and whether the part lies or stands.
fn with(found: &[&Outline], rest: &str) -> Result<Vec<Candidate>, Error> {
    // `D_DO-35_SOD27` has two names of the same part.
    let words = (rest.split('_').filter(|w| !by_key().contains_key(&key(w))))
        .flat_map(|w| w.split(is_separator))
        .filter(|w| w.len() > 2 && !is_size(w) && !w.starts_with("TABPIN"));
    let notes = unread(words)?;
    let tab_word = rest.split('_').find(|w| w.starts_with("TABPIN"));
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
            c.spec.dims.set("e", Dim::basic(e));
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
        c.notes.extend(notes.iter().cloned());
        if let Some(word) = tab_word {
            let number = word.trim_start_matches("TABPIN");
            let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
            if !is_number || number_tab(&mut c, o, number).is_none() {
                c.notes.push(Note::NotRead {
                    words: vec![word.to_owned()],
                });
            }
        }
        all.push(c);
    }
    Ok(all)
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
        c.spec.dims.set(row, Dim::basic(v));
        c.origins.insert(row.into(), super::Origin::Name);
    }
}

/// What a part is called in front of a chip size, and the IPC prefix of its chip.
const CHIPS: &[(&str, &str)] = &[
    ("R", "RESC"),
    ("RES", "RESC"),
    ("RESISTOR", "RESC"),
    ("RC", "RESC"),
    ("C", "CAPC"),
    ("CC", "CAPC"),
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
    /// Lands at the top and at the left of a grid array that has them only around its border.
    border: Option<(usize, usize)>,
    /// The word that asks for a wide body, or for a narrow one, and whether it is wide.
    width: Option<(String, bool)>,
    /// The pitch is written as in the KiCad libraries, whose names mention every exposed pad.
    is_kicad: bool,
    /// Words that were not understood.
    unread: Vec<String>,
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
    for word in text.split(is_separator).filter(|w| !w.is_empty()) {
        // `X2SON` is a thinner `XSON`.
        let thin = ["X1", "X2"].iter().find_map(|x| word.strip_prefix(x));
        if let Some(rest) = thin.filter(|r| ["SON", "QFN", "DFN"].contains(r))
            && p.kind.is_empty()
        {
            p.kind = format!("X{rest}");
            continue;
        }
        if matches!(word, "I" | "II") && p.kind == "TSOP" {
            p.kind = format!("TSOP-{word}");
            continue;
        }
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
            p.is_kicad = true;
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
        } else if letters == "LAYOUTBORDER" {
            let v = sizes(number.trim_end_matches('Y')).filter(|v| v.len() == 2);
            let Some(v) = v else {
                return unknown(format!("{word:?} is no border of lands, such as 3x4Y"));
            };
            p.border = Some((v[0] as usize, v[1] as usize));
            continue;
        } else if !letters.is_empty() {
            p.exposed |= matches!(word, "EXPOSED" | "THERMALVIAS");
            if word == "WIDE" {
                p.width = Some((word.to_owned(), true));
            }
            p.unread.push(word.to_owned());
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
        } else if let (None, Some(Ok(v))) =
            (p.pins, number.strip_suffix(['W', 'N', 'L']).map(str::parse))
        {
            // `SOIC-16W` is the wide body and `SOIC-16N` the narrow one; `L` counts leads.
            p.pins = Some(v);
            if !number.ends_with('L') {
                p.width = Some((number.to_owned(), number.ends_with('W')));
            }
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
    let of_kind = |o: &Outline| o.kinds().contains(&kind);
    let same: Vec<&Outline> = (jedec::outlines().iter()).filter(|o| of_kind(o)).collect();
    // No standard has land grids that many parts share, but their names say all about them.
    let lands = (kind == "LGA").then(|| Family::GridArray {
        prefix: "LGA".into(),
        rows: 1,
        cols: 1,
        staggered: false,
        square: true,
    });
    let Some(first) = same.first().map(|o| o.family()).or(lands) else {
        let found = of_standard(text);
        if !found.is_empty() {
            return Ok(found);
        }
        return unknown(format!(
            "{kind:?} is not a kind of package that is built in, and {text:?} is not an IPC name \
             such as SOIC127P600X175-8N"
        ));
    };
    let Some(pins) = p.pins else {
        let usual = same.first().map_or(64, |o| o.pin_count());
        return unknown(format!("{kind} needs a pin count, such as {kind}-{usual}"));
    };
    if kind == "SOT" && pins > 8 {
        return unknown(format!("SOT-{pins} is not built in"));
    }
    // An exposed pad may be counted with the pins.
    let four = matches!(
        first,
        Family::GullWingQuad { .. } | Family::NoLeadQuad { .. }
    );
    let counted = four && pins > 4 && pins % 4 == 1;
    let leads = pins - usize::from(counted);
    if leads == 0 || leads > 4096 {
        return unknown(format!("{kind} packages do not have {pins} pins"));
    }
    let no_lead = matches!(first, Family::NoLeadDual { .. } | Family::NoLeadQuad { .. });
    // A built-in outline may say how a count that fills no square is laid out.
    let (family, unlike) = match resized(&first, &p, leads) {
        Ok(family) => (family, None),
        Err(e) if p.grid.is_none() => match same.iter().find(|o| o.pin_count() == leads) {
            Some(o) => (o.family(), Some(e)),
            None => return Err(e),
        },
        Err(e) => return Err(e),
    };
    let mut n = Named::new(family);
    n.grid = p.grid.is_some();
    let gull = matches!(
        first,
        Family::GullWingDual { .. } | Family::GullWingQuad { .. }
    );
    // The `H` of an HTSSOP is its heat sink.
    let sinks = gull && kind.starts_with('H');
    let stated = counted || p.exposed || sinks;
    // Names of the KiCad libraries mention the pad of every package that has one.
    n.pad_guessed = no_lead && !stated && !(p.is_kicad && p.body.is_some());
    n.exposed = stated || n.pad_guessed;
    n.notes = unread(p.unread.iter().map(String::as_str))?;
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
        n.notes.push(Note::EmptyLeads {
            leads,
            positions: n.family.positions(),
        });
    } else if missing > 0 {
        n.pins = leads;
        n.left_out = Some(Note::LeftOut {
            count: missing,
            of: n.family.positions(),
        });
    }
    let sized = matches!(
        n.family,
        // Those with a usual pitch: the row spacing, or the pin count alone, says the rest.
        Family::DualInLine { .. } | Family::SingleInLine { .. }
    );
    let guessed = match n.family {
        Family::GullWingQuad { pins_x, pins_y }
        | Family::NoLeadQuad { pins_x, pins_y }
        | Family::ChipCarrier { pins_x, pins_y, .. }
            if pins_x != pins_y && p.border.is_none() =>
        {
            Some(Note::SidesGuessed {
                left_right: pins_x,
                top_bottom: pins_y,
            })
        }
        _ => None,
    };
    let mut found = complete(n, of_kind)?;
    // An HDSOP is cooled at its top.
    if gull && stated && kind != "HDSOP" {
        pads_first(&mut found);
    }
    if let (Some(width), None, None) = (&p.width, p.body, p.row) {
        of_width(&mut found, width);
    }
    for c in found.iter_mut().filter(|c| c.standard.is_none()) {
        c.notes.extend(guessed.clone());
    }
    let built_in = found.first().is_some_and(|c| c.standard.is_some());
    if let (Some(e), false) = (unlike, built_in) {
        return Err(e);
    }
    // Metal in the top.
    let up = |c: &Candidate| c.spec.dims.get("D3").is_some();
    if ["SLUGUP", "TOPEP"].iter().any(|w| text.contains(w)) && found.iter().any(up) {
        found.retain(up);
    }
    // Without a size and a pitch, only a built-in outline says what the package is.
    let enough = sized || p.pitch.is_some() && p.body.is_some();
    if !built_in && !enough {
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

/// Puts the packages with metal under the body first, then those with metal in the top, and says so of
/// the others. One of the size of the likeliest package goes before those of other sizes.
fn pads_first(found: &mut [Candidate]) {
    let Some(first) = found.first().map(|c| c.spec.dims.clone()) else {
        return;
    };
    let same_size = |c: &Candidate| {
        ["E1", "D", "e"].iter().all(|row| {
            let [a, b] = [&c.spec.dims, &first].map(|t| t.get(row).map_or(0.0, Dim::nominal));
            (a - b).abs() < 0.051
        })
    };
    let rank = |c: &Candidate| {
        ["D2", "D3"]
            .iter()
            .position(|row| c.spec.dims.get(row).is_some())
    };
    found.sort_by_key(|c| (rank(c).unwrap_or(2), !same_size(c)));
    for c in found.iter_mut().filter(|c| rank(c).is_none()) {
        c.notes.push(Note::PadLeftOut);
    }
}

/// Puts the small outlines with a wide body first, or those with a narrow one. When there is none, a
/// note has the word that asks for it.
fn of_width(found: &mut [Candidate], (word, wide): &(String, bool)) {
    let fits = |c: &Candidate| {
        let gull = matches!(c.spec.family, Some(Family::GullWingDual { .. }));
        gull && c
            .spec
            .dims
            .get("E1")
            .is_some_and(|d| (d.nominal() > 7.0) == *wide)
    };
    if found.iter().any(fits) {
        found.sort_by_key(|c| !fits(c));
        return;
    }
    for c in found {
        c.notes.push(Note::NotRead {
            words: vec![word.clone()],
        });
    }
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
    if let Some((top, left)) = p.border {
        if top == 0 || left == 0 || 2 * (top + left) != leads {
            return unknown(format!(
                "{top} lands at the top and {left} at the left are not a half of {leads}"
            ));
        }
        return Ok(Family::NoLeadQuad {
            pins_x: left,
            pins_y: top,
        });
    }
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

/// The outlines of a standard named without a variation, such as `MO-187`.
fn of_standard(text: &str) -> Vec<Candidate> {
    let Some((letters, number)) = text.split_once('-') else {
        return Vec::new();
    };
    let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    if !is_number || !letters.bytes().all(|b| b.is_ascii_uppercase()) {
        return Vec::new();
    }
    let named = |o: &&Outline| {
        let mut words = o.standard.split([' ', ',', '(', ')']);
        words.any(|w| {
            w.strip_prefix(text)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        })
    };
    jedec::outlines().iter().filter(named).map(plain).collect()
}

/// The rows and columns of a grid of balls.
fn grid(p: &Parts, balls: usize) -> Result<[usize; 2], Error> {
    if p.grid.is_none() && p.kind == "LGA" {
        return unknown(
            "an LGA needs the layout of its lands, such as Layout8x8, or LayoutBorder3x4Y for \
             lands around its border",
        );
    }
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
/// `R_0603_1608Metric`, also with the size of longer lands behind it or with the letter of a series,
/// as in `C0603C`. `None` when the text is none.
fn chips(text: &str) -> Option<Result<Vec<Candidate>, Error>> {
    let pad = |w: &str| {
        w.strip_prefix("PAD")
            .and_then(sizes)
            .is_some_and(|v| v.len() == 2)
    };
    let by_hand = |w: &str| pad(w) || matches!(w, "HANDSOLDER" | "HANDSOLDERING");
    let mut code = text;
    while let Some((before, last)) = code.rsplit_once('_')
        && by_hand(last)
    {
        code = before;
    }
    let is_for_hand = code != text;
    let word = key(code);
    let digit = word.find(|c: char| c.is_ascii_digit())?;
    let (letters, code) = word.split_at(digit);
    let prefix = CHIPS.iter().find(|(l, _)| *l == letters).map(|(_, p)| *p);
    if prefix.is_none() && !letters.is_empty() {
        return None;
    }
    let end = (code.find(|c: char| !c.is_ascii_digit())).unwrap_or(code.len());
    let (digits, unit) = code.split_at(end);
    // KiCad joins both codes: `0603` and `1608Metric`, `01005` and `0402Metric`.
    let mut series = false;
    let (code, metric) = match (digits.len(), unit) {
        (4..=6, "") => (digits, None),
        (4, "M" | "METRIC") => (digits, Some(true)),
        (8..=10, "METRIC") => (&digits[..digits.len() - 4], Some(false)),
        // The letter of a series, which stands right behind the size of a part whose kind is known.
        (4 | 5, _) if prefix.is_some() && unit.len() == 1 && text.ends_with(code) => {
            series = true;
            (digits, None)
        }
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
                n.notes.push(Note::MetricCode {
                    code: code.to_owned(),
                    outline: o.id.clone(),
                });
            }
            if is_for_hand {
                n.notes.push(Note::HandSoldering);
            }
            if series {
                n.notes.push(Note::NotRead {
                    words: vec![unit.to_owned()],
                });
            }
            found.push(standard(o, &n));
        }
    }
    if found.is_empty() {
        if series {
            return None;
        }
        return Some(unknown(format!("no chip size {code} is built in")));
    }
    Some(Ok(found))
}
