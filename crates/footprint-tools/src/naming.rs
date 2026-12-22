//! Footprint names in the style of the KiCad libraries.

use crate::family::Dims;
use crate::jedec;
use crate::package::Package;
use crate::spec::{Family, Spec};

/// Metric code, imperial code, nominal length and width of the chip sizes.
const CHIPS: &[(&str, &str, [f64; 2])] = &[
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
];

/// How far a nominal size of a chip may be from its code or from the size that the code stands for:
/// datasheets of one size round it differently (6.30 and 6.35 mm).
const CHIP_TOLERANCE: f64 = 0.06;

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
    // The outline by its own name, however the spec writes it.
    let outline = spec
        .jedec
        .as_ref()
        .map(|id| jedec::find(id).map_or_else(|| id.clone(), |o| o.id));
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
            let size = [nom("L"), nom("W")];
            let near = |v: f64, of: f64| (v - of).abs() <= CHIP_TOLERANCE + 1e-9;
            // The codes cut hundredths off: 2.00 x 1.25 mm is 2012, and 6.35 x 3.20 mm is 6332.
            let sized = |metric: &str, of: &[f64; 2]| {
                let codes = [&metric[..2], &metric[2..]];
                (0..2).all(|k| {
                    let code = codes[k].parse::<f64>().unwrap_or_default() / 10.0;
                    near(size[k], code) || near(size[k], of[k])
                })
            };
            match CHIPS.iter().find(|(metric, _, of)| sized(metric, of)) {
                Some((metric, imperial, _)) => format!("{class}_{imperial}_{metric}Metric"),
                None => format!("{class}_{}{}Metric", code(size[0]), code(size[1])),
            }
        }
        Family::MoldedFlat { prefix } => match &outline {
            Some(id) => format!("D_{id}"),
            None => format!("{prefix}_{}x{}mm", num(nom("D")), num(nom("E"))),
        },
        Family::GullWingDual { .. } => {
            // The small-outline transistors go by their own names.
            if let Some(id) = outline.filter(|j| j.starts_with("SOT") || j.starts_with("SC")) {
                return id;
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
        Family::Bga { rows, cols } => {
            let [x, y] =
                ["eE", "eD"].map(|s| num(d.get(s).map_or_else(|| nom("e"), |p| p.nominal())));
            let pitch = if x == y { x } else { format!("{x}x{y}") };
            format!(
                "BGA-{pins}_{:.1}x{:.1}mm_Layout{cols}x{rows}_P{pitch}mm",
                nom("E"),
                nom("D"),
            )
        }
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
