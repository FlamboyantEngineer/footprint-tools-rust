//! Footprint names in the style of the KiCad libraries.

use crate::family::{Dims, HeaderKind};
use crate::jedec;
use crate::package::{BodyKind, Package};
use crate::spec::{Family, Spec};

/// Metric code, imperial code, nominal length and width of the chip sizes.
const CHIPS: &[(&str, &str, [f64; 2])] = &[
    ("0201", "008004", [0.25, 0.125]),
    ("0402", "01005", [0.4, 0.2]),
    ("0603", "0201", [0.6, 0.3]),
    ("1005", "0402", [1.0, 0.5]),
    ("1608", "0603", [1.6, 0.8]),
    ("2012", "0805", [2.0, 1.25]),
    ("3216", "1206", [3.2, 1.6]),
    ("3225", "1210", [3.2, 2.5]),
    ("4516", "1806", [4.5, 1.6]),
    ("4532", "1812", [4.5, 3.2]),
    ("5025", "2010", [5.0, 2.5]),
    ("6332", "2512", [6.3, 3.2]),
    ("9110", "3640", [9.1, 10.2]),
];

/// How far a nominal size of a chip may be from its code or from the size that the code stands for:
/// datasheets of one size round it differently (6.30 and 6.35 mm).
const CHIP_TOLERANCE: f64 = 0.06;

/// What a KiCad name starts with, by the IPC prefix: that itself for a kind that is not known.
fn class_of(prefix: &str) -> &str {
    const CLASSES: [(&str, &str); 16] = [
        ("RES", "R"),
        ("CAPP", "CP"),
        ("CAPAE", "CP"),
        ("CAPMP", "CP"),
        ("CAP", "C"),
        ("IND", "L"),
        ("LED", "LED"),
        ("XTAL", "Crystal"),
        ("OSC", "Oscillator"),
        ("JUMP", "Jumper"),
        ("DIO", "D"),
        ("SOD", "D"),
        ("FUS", "Fuse"),
        ("VAR", "RV"),
        ("THRM", "TH"),
        ("BEAD", "L"),
    ];
    (CLASSES.iter())
        .find(|(start, _)| prefix.starts_with(start))
        .map_or(prefix, |(_, class)| class)
}

/// The names of cylindrical, electrolytic, axial and radial parts.
fn two_pin(outline: Option<&str>, family: &Family, d: &Dims, height: f64) -> String {
    let nom = |s: &str| d.get(s).map_or(0.0, |v| v.nominal());
    let class = class_of(family.prefix().unwrap_or_default());
    // The hole spacing may be a calculated one, which is then left out.
    let pitch = (d.get("e")).map_or(String::new(), |e| format!("_P{:.2}mm", e.nominal()));
    let size = |first: char, second: char| match d.get("D") {
        Some(v) if second == 'D' => format!("_L{:.1}mm_D{:.1}mm", nom("L"), v.nominal()),
        Some(v) => format!("_D{:.1}mm", v.nominal()),
        None => format!("_{first}{:.1}mm_W{:.1}mm", nom("L"), nom("W")),
    };
    match (family, outline) {
        (Family::Melf { .. }, Some(id)) => format!("{class}_{id}"),
        (Family::Melf { .. }, None) => format!("{class}_MELF{}", size('L', 'D')),
        (Family::Can { .. }, Some(id)) if class == "L" => format!("L_{id}"),
        (Family::Can { .. }, None) if class == "L" => {
            let [x, y] = [nom("E"), nom("D")].map(num);
            format!("L_Shielded_{x}x{y}mm_H{}mm", num(height))
        }
        (Family::Can { .. }, Some(id)) if class == "Crystal" => format!("Crystal_SMD_{id}"),
        (Family::Radial { .. }, Some(id)) if class == "Crystal" => format!("Crystal_{id}"),
        (Family::Can { .. }, _) if class == "Crystal" => {
            format!("Crystal_SMD_{}x{}mm", num(nom("E")), num(nom("D")))
        }
        (Family::Can { .. }, _) => {
            let around = d.get("D1").map_or(nom("E"), |v| v.nominal());
            let high = d.get("A").map_or(height, |a| a.nominal());
            format!("CP_Elec_{}x{}", num(around), num(high))
        }
        (Family::Axial { prefix, .. }, _) if prefix.starts_with("JUMP") => {
            format!("Jumper{pitch}_D{}mm", num(nom("b")))
        }
        (Family::Axial { vertical, .. }, _) => {
            let stand = if *vertical { "Vertical" } else { "Horizontal" };
            format!("{class}_Axial{}{pitch}_{stand}", size('L', 'D'))
        }
        (Family::Radial { prefix, pins }, _) => {
            let form = match prefix.as_str() {
                p if p.ends_with("RB") => "Disc",
                _ if d.get("D").is_none() => "Rect",
                _ => "Radial",
            };
            // The other distance of four leads in a square.
            let across = d.get("e1").map(|v| format!("x{:.2}mm", v.nominal()));
            let pitch = match across {
                Some(v) => format!("{}{v}", pitch.trim_end_matches("mm")),
                None => pitch,
            };
            let leads = if *pins > 2 {
                format!("-{pins}")
            } else {
                String::new()
            };
            format!(
                "{class}_{form}{leads}{}_H{}mm{pitch}",
                size('L', 'H'),
                num(height)
            )
        }
        _ => String::new(),
    }
}

/// Packages with gull wings that are known by the names of their outlines.
const OWN: &[&str] = &[
    "SOT", "TSOT", "HSOT", "SC", "TO-236", "TO-269", "DO-215", "ABS", "DFS", "SMDIP", "SOP-4",
    "LSOP",
];

/// Kinds of SOP that have a heat sink, and those that their size does not tell from others.
const KINDS: &[&str] = &[
    "HSOP", "HSSOP", "HTSSOP", "PowerSSO", "HDSOP", "TSOP-I", "TSOP-II", "WSOP-I",
];

/// Which of [`KINDS`] the outline `id` is.
fn kind_of(id: &str) -> Option<&'static str> {
    let of = jedec::find(id)?.kinds().first().copied()?;
    KINDS.iter().find(|k| k.eq_ignore_ascii_case(of)).copied()
}

/// A length without trailing zeros.
fn num(v: f64) -> String {
    format!("{}", (v * 1000.0).round() / 1000.0)
}

/// The name of a crystal or an oscillator: its size in tenths, its terminals and its size.
fn timing(class: &str, pins: usize, size: [f64; 2]) -> String {
    let [a, b] = size.map(|v| (v * 10.0).round() as i64);
    let [x, y] = size;
    format!("{class}_SMD_{a:02}{b:02}-{pins}Pin_{x:.1}x{y:.1}mm")
}

/// The name of a package of `pins` pins, joined ones counted singly:
/// `QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm`, `C_0603_1608Metric`.
pub fn kicad(spec: &Spec, family: &Family, d: &Dims, pkg: &Package, pins: usize) -> String {
    let nom = |s: &str| d.get(s).map_or(0.0, |v| v.nominal());
    let height = d.get("A").map_or(pkg.body.z1, |a| a.maximum());
    let exposed = pkg.pins.iter().find(|p| p.id == "EP").map(|p| {
        let s = p.lands[0].size;
        format!("_EP{}x{}mm", num(s[0]), num(s[1]))
    });
    let one_ep = if exposed.is_some() { "-1EP" } else { "" };
    let exposed = exposed.unwrap_or_default();
    let full = |class: &str, x: f64, y: f64, pitch: Option<f64>| {
        let pitch = pitch.map_or(String::new(), |p| format!("_P{}mm", num(p)));
        format!(
            "{class}-{pins}{one_ep}_{}x{}mm{pitch}{exposed}",
            num(x),
            num(y)
        )
    };
    // The outline by its own name, however the spec writes it.
    let outline = spec
        .jedec
        .as_ref()
        .map(|id| jedec::find(id).map_or_else(|| id.clone(), |o| o.id.clone()));
    match family {
        Family::Chip { prefix } => {
            let class = class_of(prefix);
            // The codes have two digits for each side: 10 mm and more is written in millimetres.
            let code = |v: f64| match (v * 10.0).round() as i64 {
                v if v > 99 => format!("{:02}", v / 10),
                v => format!("{v:02}"),
            };
            let size = [nom("L"), nom("W")];
            let metric = format!("{}{}", code(size[0]), code(size[1]));
            let near = |v: f64, of: f64| (v - of).abs() <= CHIP_TOLERANCE + 1e-9;
            // The codes cut hundredths off: 2.00 x 1.25 mm is 2012, and 6.35 x 3.20 mm is 6332.
            let sized = |metric: &str, of: &[f64; 2]| {
                let codes = [&metric[..2], &metric[2..]];
                (0..2).all(|k| {
                    let code = codes[k].parse::<f64>().unwrap_or_default() / 10.0;
                    near(size[k], code) || near(size[k], of[k])
                })
            };
            // The code of the outline, unless the spec gives the chip another size.
            let same = |id: &str| {
                jedec::find(id).is_some_and(|o| {
                    let t = o.table();
                    ["L", "W"]
                        .iter()
                        .zip(size)
                        .all(|(k, v)| t.get(k).is_some_and(|d| near(v, d.nominal())))
                })
            };
            let own =
                (outline.as_deref()).filter(|j| j.bytes().all(|c| c.is_ascii_digit()) && same(j));
            // Fuses of one size differ in their terminals and lands.
            let other = (outline.as_deref()).filter(|j| j.starts_with("FUSE-") && same(j));
            if let Some(id) = other {
                return format!("{class}_{}", id.trim_start_matches("FUSE-"));
            }
            let known = CHIPS.iter().find(|(m, i, of)| match own {
                Some(j) => *i == j,
                None => sized(m, of),
            });
            match (known, own) {
                (Some((metric, imperial, _)), _) => format!("{class}_{imperial}_{metric}Metric"),
                (None, Some(imperial)) => format!("{class}_{imperial}_{metric}Metric"),
                (None, None) => format!("{class}_{metric}Metric"),
            }
        }
        Family::MoldedFlat { prefix } => match &outline {
            Some(id) => {
                let class = class_of(prefix);
                format!("{class}_{}", id.trim_start_matches("FUSE-"))
            }
            None => format!("{prefix}_{}x{}mm", num(nom("D")), num(nom("E"))),
        },
        Family::GullWingDual { .. } => {
            // The small-outline transistors go by their own names.
            match outline.as_deref() {
                Some(id) if OWN.iter().any(|k| id.starts_with(k)) => return id.to_owned(),
                // Those with a heat sink go by their kind, and say where it is.
                Some(id) if let Some(class) = kind_of(id) => {
                    let name = full(class, nom("E1"), nom("D"), pkg.pitch);
                    return match d.get("D3").zip(d.get("E3")) {
                        Some((along, across)) => {
                            let [x, y] = [across, along].map(|v| num(v.nominal()));
                            format!("{name}_TopEP{x}x{y}mm")
                        }
                        None => name,
                    };
                }
                Some(id) if id.starts_with("SOD") => return format!("D_{id}"),
                _ => {}
            }
            let (x, y) = (nom("E1"), nom("D"));
            let pitch = nom("e");
            let class = if x < 2.0 {
                "SOT"
            } else if x > 10.0 && height <= 1.2 {
                // The leads are at the ends of a TSOP I and along the sides of a TSOP II.
                if x > y { "TSOP-I" } else { "TSOP-II" }
            } else if pitch >= 1.27 {
                "SOIC"
            } else if height <= 1.2 && (x - 3.0).abs() < 0.11 && (y - 3.0).abs() < 0.11 {
                "MSOP"
            } else if height <= 1.2 {
                "TSSOP"
            } else {
                "SSOP"
            };
            full(class, x, y, pkg.pitch)
        }
        Family::GullWingQuad { .. } => {
            let class = if height <= 1.2 {
                "TQFP"
            } else if height <= 1.6 {
                "LQFP"
            } else {
                "QFP"
            };
            full(class, nom("E1"), nom("D1"), pkg.pitch)
        }
        Family::NoLeadDual { .. } => full("DFN", nom("E"), nom("D"), pkg.pitch),
        Family::NoLeadQuad { .. } => full("QFN", nom("E"), nom("D"), pkg.pitch),
        Family::Bga { rows, cols } => {
            let [x, y] =
                ["eE", "eD"].map(|s| num(d.get(s).map_or_else(|| nom("e"), |p| p.nominal())));
            let pitch = if x == y { x } else { format!("{x}x{y}") };
            // It would share the name of the plain one of its size.
            let covered = matches!(pkg.body.kind, BodyKind::Covered { .. });
            let class = if covered { "FCBGA" } else { "BGA" };
            format!(
                "{class}-{pins}_{:.1}x{:.1}mm_Layout{cols}x{rows}_P{pitch}mm",
                nom("E"),
                nom("D"),
            )
        }
        Family::Melf { .. } | Family::Can { .. } | Family::Axial { .. } | Family::Radial { .. } => {
            two_pin(outline.as_deref(), family, d, height)
        }
        Family::Dfn { prefix, .. } | Family::CornerConcave { prefix } => {
            let (x, y) = (nom("E"), nom("D"));
            match class_of(prefix) {
                class @ ("Crystal" | "Oscillator") => timing(class, pins, [x, y]),
                _ => match &outline {
                    Some(id) => id.clone(),
                    None => full(prefix, x, y, None),
                },
            }
        }
        Family::ChipArray { prefix, .. }
            if matches!(class_of(prefix), "Crystal" | "Oscillator") =>
        {
            timing(class_of(prefix), pins, [nom("E"), nom("D")])
        }
        Family::ChipArray { prefix, .. } => {
            let form = match prefix.as_str() {
                p if p.ends_with("CAF") || p.ends_with("SF") => "Flat",
                p if p.contains("CAX") => "Convex",
                _ => "Concave",
            };
            let class = format!("{}_Array_{form}", class_of(prefix));
            if let Some(id) = &outline {
                // One part with castellated terminals goes by its own name, not as an array.
                if id.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    return match id.strip_prefix("LED-") {
                        Some(size) => format!("LED_{size}"),
                        None => format!("{}_{}", class_of(prefix), id.trim_start_matches("FUSE-")),
                    };
                }
                let size = id.split_once('-').map_or(id.as_str(), |(size, _)| size);
                return format!("{class}_{}", size.to_lowercase());
            }
            full(&class, nom("E"), nom("D"), pkg.pitch)
        }
        Family::ChipFeedthrough { prefix } => {
            let class = format!("{}_Feedthrough", class_of(prefix));
            match outline
                .as_deref()
                .and_then(|id| id.strip_prefix("FEEDTHROUGH-"))
            {
                Some(size) => format!("{class}_{size}"),
                None => format!("{class}_{}x{}mm", num(nom("L")), num(nom("W"))),
            }
        }
        Family::SmallOutline { prefix, .. } if prefix.starts_with("LED") => match &outline {
            Some(id) => id.replacen("LED-", "LED_", 1),
            None => full(prefix, nom("E1"), nom("D"), pkg.pitch),
        },
        Family::SmallOutline { prefix, .. } if prefix.starts_with("SOTFL") => match &outline {
            Some(id) => id.clone(),
            None => full(prefix, nom("E1"), nom("D"), pkg.pitch),
        },
        Family::SmallOutline { prefix, .. } => full(prefix, nom("E1"), nom("D"), pkg.pitch),
        Family::ChipCarrier { prefix, .. } => {
            let [x, y] = if prefix.starts_with("LCC") {
                ["E", "D"]
            } else {
                ["E1", "D1"]
            };
            full(prefix, nom(x), nom(y), pkg.pitch)
        }
        Family::GridArray {
            prefix, rows, cols, ..
        } => format!(
            "{prefix}-{pins}_{:.1}x{:.1}mm_Layout{cols}x{rows}_P{}mm",
            nom("E"),
            nom("D"),
            num(pkg.pitch.unwrap_or_default())
        ),
        Family::DualInLine { prefix, pins } if prefix == "OSC" => format!("Oscillator_DIP-{pins}"),
        Family::DualInLine { prefix, .. } => {
            // Leads closer than the usual 2.54 mm make a shrink DIP.
            let shrink = prefix == "DIP" && pkg.pitch.is_some_and(|e| e < 2.0);
            let class = if shrink { "SDIP" } else { prefix };
            format!("{class}-{pins}_W{:.2}mm", nom("eA"))
        }
        Family::Tab { prefix, .. } | Family::RoundCan { prefix, .. } => match &outline {
            Some(id) => id.clone(),
            None => {
                // A square bridge rectifier has a side, and no diameter.
                let size = Some(nom("D")).filter(|d| *d > 0.0);
                format!(
                    "{prefix}-{pins}_{}mm",
                    num(size.unwrap_or_else(|| nom("E")))
                )
            }
        },
        Family::SingleInLine { prefix, .. } => match &outline {
            Some(id) => id.clone(),
            None => full(prefix, nom("D"), nom("E1"), pkg.pitch),
        },
        Family::Flange {
            prefix,
            lying,
            face_down,
            ..
        } => {
            let class = outline.unwrap_or(format!("{prefix}-{pins}"));
            let class = (class.trim_end_matches("-LYING")).trim_end_matches("-FACE-DOWN");
            match (lying, face_down) {
                (false, _) => format!("{class}_Vertical"),
                (_, false) => format!("{class}_Horizontal_TabDown"),
                _ => format!("{class}_Horizontal_TabUp"),
            }
        }
        Family::Header { prefix, rows, pins } => {
            let kind = HeaderKind::of(prefix);
            format!(
                "{}_{rows}x{pins:02}_P{:.2}mm_{}{}",
                match (kind.socket, kind.shrouded) {
                    (true, _) => "PinSocket",
                    (_, true) => "IDC-Header",
                    _ => "PinHeader",
                },
                nom("e"),
                if kind.right_angle {
                    "Horizontal"
                } else {
                    "Vertical"
                },
                match (kind.on_board, *rows, kind.from_right) {
                    (false, ..) => "",
                    (true, 1, false) => "_SMD_Pin1Left",
                    (true, 1, true) => "_SMD_Pin1Right",
                    (true, ..) => "_SMD",
                }
            )
        }
        Family::Standoff { prefix } => {
            let plain = prefix.starts_with("SPC");
            let part = if plain { "Spacer" } else { "Standoff" };
            let bore = if plain {
                format!("Hole{}mm", num(nom("P")))
            } else {
                format!("M{}", num(nom("M")))
            };
            let given = |s: &str| d.get(s).map(|v| num(v.nominal()));
            if prefix.ends_with("RA") {
                let [long, wide, high] = ["E", "D", "A"].map(|s| num(nom(s)));
                let pins = (given("D1").zip(given("L")))
                    .map_or_else(String::new, |(d, l)| format!("_Peg{d}mm_Below{l}mm"));
                format!("{part}_SMD_{bore}_L{long}mm_W{wide}mm_H{high}mm{pins}_Horizontal")
            } else {
                let more = [
                    ("Peg", given("D1").filter(|_| nom("L") > 0.0)),
                    ("Below", given("L").filter(|_| nom("L") > 0.0)),
                    ("ThreadDepth", given("L2")),
                    ("Stud", given("L1")),
                ];
                let more = more
                    .into_iter()
                    .filter_map(|(what, v)| Some(format!("_{what}{}mm", v?)));
                let (across, high) = (num(nom("D")), num(nom("A")));
                format!(
                    "{part}_SMD_{bore}_D{across}mm_H{high}mm{}",
                    more.collect::<String>()
                )
            }
        }
        Family::TestPoint { .. } => format!("TestPoint_THTPad_D{}mm", num(nom("D"))),
        Family::Custom { prefix } => {
            // An IPC prefix may carry the pitch: `QFN50P`.
            let stem = prefix.trim_end_matches('P');
            let class = stem.trim_end_matches(|c: char| c.is_ascii_digit());
            let pitch = (stem.len() < prefix.len() && !class.is_empty())
                .then(|| stem[class.len()..].parse::<f64>().ok())
                .flatten();
            let class = match pitch {
                Some(_) => class,
                None if prefix.is_empty() => "PKG",
                None => prefix,
            };
            full(class, nom("E"), nom("D"), pitch.map(|p| p / 100.0))
        }
    }
}
