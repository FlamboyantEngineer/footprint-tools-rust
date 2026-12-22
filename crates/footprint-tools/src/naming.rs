//! Footprint names in the style of the KiCad libraries.

use crate::family::Dims;
use crate::package::Package;
use crate::spec::{Family, Spec};

/// Imperial chip sizes by metric code.
const CHIPS: &[(&str, &str)] = &[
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
];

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
            let code = |v: f64| format!("{:02}", (v * 10.0).round() as i64);
            let metric = format!("{}{}", code(nom("L")), code(nom("W")));
            // The codes cut hundredths off: 2.00 x 1.25 mm is 2012, and 6.35 x 3.20 mm is 6332.
            let near = |a: &str, v: f64| {
                let a = a.parse::<f64>().unwrap_or_default() / 10.0;
                (a - v).abs() < 0.06
            };
            let sized = |m: &str| near(&m[..2], nom("L")) && near(&m[2..], nom("W"));
            match CHIPS.iter().find(|(m, _)| sized(m)) {
                Some((metric, imperial)) => format!("{class}_{imperial}_{metric}Metric"),
                None => format!("{class}_{metric}Metric"),
            }
        }
        Family::MoldedFlat { prefix } => match &spec.jedec {
            Some(id) => format!("D_{id}"),
            None => format!("{prefix}_{}x{}mm", num(nom("D")), num(nom("E"))),
        },
        Family::GullWingDual { .. } => {
            // The small-outline transistors go by their own names.
            if let Some(id) = spec
                .jedec
                .as_ref()
                .filter(|j| j.starts_with("SOT") || j.starts_with("SC"))
            {
                return id.clone();
            }
            let (x, y) = (nom("E1"), nom("D"));
            let pitch = nom("e");
            let class = if x < 2.0 {
                "SOT"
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
