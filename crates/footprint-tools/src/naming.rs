//! Footprint names in the style of the KiCad libraries.

use crate::family::Dims;
use crate::package::Package;
use crate::spec::{Family, Spec};

/// Imperial chip sizes by metric code.
const CHIPS: &[(&str, &str)] = &[
    ("0201", "008004"),
    ("0402", "01005"),
    ("0603", "0201"),
    ("1005", "0402"),
    ("1608", "0603"),
    ("2012", "0805"),
    ("3216", "1206"),
    ("3225", "1210"),
    ("4516", "1806"),
    ("4532", "1812"),
    ("5025", "2010"),
    ("6332", "2512"),
    ("9110", "3640"),
];

/// What a KiCad name starts with, by the IPC prefix.
fn class_of(prefix: &str) -> &'static str {
    const CLASSES: [(&str, &str); 9] = [
        ("RES", "R"),
        ("CAPP", "CP"),
        ("CAPAE", "CP"),
        ("CAP", "C"),
        ("IND", "L"),
        ("LED", "LED"),
        ("XTAL", "Crystal"),
        ("OSC", "Oscillator"),
        ("JUMP", "Jumper"),
    ];
    (CLASSES.iter())
        .find(|(start, _)| prefix.starts_with(start))
        .map_or("D", |(_, class)| class)
}

/// The names of cylindrical, electrolytic, axial and radial parts.
fn two_pin(spec: &Spec, family: &Family, d: &Dims, height: f64) -> String {
    let nom = |s: &str| d.get(s).map_or(0.0, |v| v.nominal());
    let class = class_of(family.prefix().unwrap_or_default());
    // The hole spacing may be a calculated one, which is then left out.
    let pitch = (d.get("e")).map_or(String::new(), |e| format!("_P{:.2}mm", e.nominal()));
    let size = |first: char, second: char| match d.get("D") {
        Some(v) if second == 'D' => format!("_L{:.1}mm_D{:.1}mm", nom("L"), v.nominal()),
        Some(v) => format!("_D{:.1}mm", v.nominal()),
        None => format!("_{first}{:.1}mm_W{:.1}mm", nom("L"), nom("W")),
    };
    match (family, &spec.jedec) {
        (Family::Melf { .. }, Some(id)) => format!("{class}_{id}"),
        (Family::Melf { .. }, None) => format!("{class}_MELF{}", size('L', 'D')),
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
        (Family::Radial { prefix }, _) => {
            let form = match prefix.as_str() {
                p if p.ends_with("RB") => "Disc",
                _ if d.get("D").is_none() => "Rect",
                _ => "Radial",
            };
            format!("{class}_{form}{}_H{}mm{pitch}", size('L', 'H'), num(height))
        }
        _ => String::new(),
    }
}

/// A length without trailing zeros.
fn num(v: f64) -> String {
    format!("{}", (v * 1000.0).round() / 1000.0)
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
    match family {
        Family::Chip { prefix } => {
            let class = match prefix.as_str() {
                "RESC" => "R",
                "CAPC" => "C",
                "INDC" => "L",
                "FUSC" => "Fuse",
                "DIOC" => "D",
                "LEDC" => "LED",
                other => other,
            };
            // The codes have two digits for each side: 10 mm and more is written in millimetres.
            let code = |v: f64| match (v * 10.0).round() as i64 {
                v if v > 99 => format!("{:02}", v / 10),
                v => format!("{v:02}"),
            };
            let metric = format!("{}{}", code(nom("L")), code(nom("W")));
            // The codes cut hundredths off: 2.00 x 1.25 mm is 2012, and 6.35 x 3.20 mm is 6332.
            let near = |a: &str, v: f64| {
                let a = a.parse::<f64>().unwrap_or_default() / 10.0;
                (a - v).abs() < 0.06
            };
            let sized = |m: &str| near(&m[..2], nom("L")) && near(&m[2..], nom("W"));
            let own = (spec.jedec.as_deref()).filter(|j| j.bytes().all(|c| c.is_ascii_digit()));
            let known = CHIPS
                .iter()
                .find(|(m, i)| own.map_or_else(|| sized(m), |j| *i == j));
            match (known, own) {
                (Some((metric, imperial)), _) => format!("{class}_{imperial}_{metric}Metric"),
                (None, Some(imperial)) => format!("{class}_{imperial}_{metric}Metric"),
                (None, None) => format!("{class}_{metric}Metric"),
            }
        }
        Family::MoldedFlat { prefix } => match &spec.jedec {
            Some(id) => format!("D_{id}"),
            None => format!("{prefix}_{}x{}mm", num(nom("D")), num(nom("E"))),
        },
        Family::GullWingDual { .. } => {
            // The small-outline transistors go by their own names.
            match spec.jedec.as_deref() {
                Some(id) if ["SOT", "TSOT", "SC"].iter().any(|k| id.starts_with(k)) => {
                    return id.to_owned();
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
        Family::Bga { rows, cols } => format!(
            "BGA-{pins}_{:.1}x{:.1}mm_Layout{cols}x{rows}_P{}mm",
            nom("E"),
            nom("D"),
            num(nom("e"))
        ),
        Family::Melf { .. } | Family::Can { .. } | Family::Axial { .. } | Family::Radial { .. } => {
            two_pin(spec, family, d, height)
        }
        Family::Dfn { prefix, .. } | Family::CornerConcave { prefix } => {
            let (x, y) = (nom("E"), nom("D"));
            match class_of(prefix) {
                class @ ("Crystal" | "Oscillator") => {
                    let code = |v: f64| (v * 10.0).round() as i64;
                    let [a, b] = [code(x), code(y)];
                    format!("{class}_SMD_{a:02}{b:02}-{pins}Pin_{x:.1}x{y:.1}mm")
                }
                _ => match &spec.jedec {
                    Some(id) => id.clone(),
                    None => full(prefix, x, y, None),
                },
            }
        }
        Family::ChipArray { prefix, .. } => {
            let form = match prefix.as_str() {
                p if p.ends_with("CAF") || p.ends_with("SF") => "Flat",
                p if p.contains("CAX") => "Convex",
                _ => "Concave",
            };
            let class = format!("{}_Array_{form}", class_of(prefix));
            if let Some(id) = &spec.jedec {
                return format!("{class}_{}", id.to_lowercase());
            }
            full(&class, nom("E"), nom("D"), pkg.pitch)
        }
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
        Family::DualInLine { prefix, .. } => format!("{prefix}-{pins}_W{:.2}mm", nom("eA")),
        Family::Tab { prefix, .. } | Family::RoundCan { prefix, .. } => match &spec.jedec {
            Some(id) => id.clone(),
            None => format!("{prefix}-{pins}_{}mm", num(nom("D"))),
        },
        Family::SingleInLine { prefix, .. } => match &spec.jedec {
            Some(id) => id.clone(),
            None => full(prefix, nom("D"), nom("E1"), pkg.pitch),
        },
        Family::Flange { prefix, lying, .. } => {
            let class = spec.jedec.clone().unwrap_or(format!("{prefix}-{pins}"));
            let class = class.trim_end_matches("-LYING");
            if *lying {
                format!("{class}_Horizontal_TabDown")
            } else {
                format!("{class}_Vertical")
            }
        }
        Family::Header { prefix, rows, pins } => format!(
            "PinHeader_{rows}x{pins:02}_P{:.2}mm_{}",
            nom("e"),
            if prefix.starts_with("HDRRA") {
                "Horizontal"
            } else {
                "Vertical"
            }
        ),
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
