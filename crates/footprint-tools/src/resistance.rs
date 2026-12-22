//! Resistance codes as printed on chip resistors (IEC 60062 and the EIA-96 table).

use std::fmt::Write as _;

use crate::solid::Rgba;

/// The E96 series: the EIA-96 code of a value is its place here, from 01.
const E96: [u32; 96] = [
    100, 102, 105, 107, 110, 113, 115, 118, 121, 124, 127, 130, 133, 137, 140, 143, 147, 150, 154,
    158, 162, 165, 169, 174, 178, 182, 187, 191, 196, 200, 205, 210, 215, 221, 226, 232, 237, 243,
    249, 255, 261, 267, 274, 280, 287, 294, 301, 309, 316, 324, 332, 340, 348, 357, 365, 374, 383,
    392, 402, 412, 422, 432, 442, 453, 464, 475, 487, 499, 511, 523, 536, 549, 562, 576, 590, 604,
    619, 634, 649, 665, 681, 698, 715, 732, 750, 768, 787, 806, 825, 845, 866, 887, 909, 931, 953,
    976,
];

/// Reads a resistance in ohms: `4700`, `4.7k`, `4k7`, `0R05`, `10 mΩ`, `1M`.
pub fn parse(text: &str) -> Option<f64> {
    let mut t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    for unit in ["ohms", "ohm", "Ohms", "Ohm", "Ω", "\u{2126}"] {
        if let Some(s) = t.strip_suffix(unit) {
            t = s.to_owned();
            break;
        }
    }
    let mut factor = 1.0;
    if let Some(i) = t.find(|c: char| c.is_alphabetic()) {
        factor = match t[i..].chars().next()? {
            'm' => 1e-3,
            'R' | 'r' => 1.0,
            'k' | 'K' => 1e3,
            'M' => 1e6,
            'G' => 1e9,
            _ => return None,
        };
        // The letter stands for the decimal point when digits follow it.
        let tail = t.split_off(i + 1);
        t.pop();
        if !tail.is_empty() {
            if t.contains('.') {
                return None;
            }
            t.push('.');
            t.push_str(&tail);
        }
    }
    let digits = t.chars().all(|c| c.is_ascii_digit() || c == '.');
    let v = t.parse::<f64>().ok().filter(|_| digits)? * factor;
    v.is_finite().then_some(v)
}

/// The code for `ohms`: three characters for parts looser than 1 %, four for 1 % and
/// tighter, or the EIA-96 code when the part is `small` (0603). More digits are used when
/// the value needs them. `None` when it has more than three significant digits.
pub fn code(ohms: f64, tolerance: f64, small: bool) -> Option<String> {
    if ohms == 0.0 {
        return Some("0".into());
    }
    let (value, exp) = significant(ohms)?;
    let precise = tolerance <= 1.0;
    if precise
        && small
        && let Ok(i) = E96.binary_search(&value)
        && let Some(letter) = usize::try_from(exp + 3)
            .ok()
            .and_then(|k| "ZYXABCDEF".chars().nth(k))
    {
        return Some(format!("{:02}{letter}", i + 1));
    }
    let two = value.is_multiple_of(10) && (small || !precise);
    let (digits, exp) = if two {
        (value / 10, exp + 1)
    } else {
        (value, exp)
    };
    let mut out = digits.to_string();
    if (0..=9).contains(&exp) {
        let _ = write!(out, "{exp}");
    } else if exp < 0 {
        // R marks the decimal point.
        let places = exp.unsigned_abs() as usize;
        if places < out.len() {
            out.insert(out.len() - places, 'R');
        } else {
            out = format!("R{out:0>places$}");
            // Zeros at the end only fill up the usual number of characters.
            let least = if two { 3 } else { 4 };
            while out.len() > least && out.ends_with('0') {
                out.pop();
            }
        }
    } else {
        return None;
    }
    Some(out)
}

/// The colours of the code of IEC 60062, by digit from black, then gold, silver and pink, and two
/// that lamps have.
const COLORS: [(&str, [u8; 3]); 15] = [
    ("black", [22, 22, 24]),
    ("brown", [92, 44, 22]),
    ("red", [206, 32, 24]),
    ("orange", [238, 104, 22]),
    ("yellow", [242, 208, 30]),
    ("green", [28, 128, 58]),
    ("blue", [30, 72, 180]),
    ("violet", [110, 60, 160]),
    ("grey", [128, 130, 134]),
    ("white", [240, 240, 238]),
    ("gold", [190, 146, 62]),
    ("silver", [186, 190, 196]),
    ("pink", [232, 130, 160]),
    ("amber", [250, 164, 20]),
    ("gray", [128, 130, 134]),
];

fn rgba(c: [u8; 3]) -> Rgba {
    let c = c.map(|v| f32::from(v) / 255.0);
    [c[0], c[1], c[2], 1.0]
}

/// The colour of this name.
pub(crate) fn named_color(name: &str) -> Option<Rgba> {
    if name == "clear" {
        return Some(crate::model::colors::CLEAR);
    }
    COLORS.iter().find(|c| c.0 == name).map(|c| rgba(c.1))
}

/// The colour bands for `ohms`: two digits, or three where the value needs them or the tolerance
/// is 2 % or less, the multiplier, the tolerance in percent and, when given, the temperature
/// coefficient in 10⁻⁶/K. Zero is one black band. `None` when the code has no such value.
pub(crate) fn bands(ohms: f64, tolerance: f64, tempco: Option<f64>) -> Option<Vec<Rgba>> {
    let color = |i: usize| rgba(COLORS[i].1);
    if ohms == 0.0 {
        return Some(vec![color(0)]);
    }
    let near = |table: &[(f64, usize)], v: f64| {
        let of = table.iter().find(|t| (t.0 - v).abs() < 1e-9)?;
        Some(color(of.1))
    };
    let last = near(
        &[
            (1.0, 1),
            (2.0, 2),
            (0.05, 3),
            (0.02, 4),
            (0.5, 5),
            (0.25, 6),
            (0.1, 7),
            (0.01, 8),
            (5.0, 10),
            (10.0, 11),
        ],
        tolerance,
    )?;
    let (mut value, mut exp) = significant(ohms)?;
    let mut digits = 3;
    if (tolerance > 2.0 || exp < -3) && value.is_multiple_of(10) && tempco.is_none() {
        (value, exp, digits) = (value / 10, exp + 1, 2);
    }
    let multiplier = match exp {
        0..=9 => exp as usize,
        -3..=-1 => 9 + exp.unsigned_abs() as usize,
        _ => return None,
    };
    let mut out: Vec<Rgba> = (0..digits)
        .rev()
        .map(|k| color((value / 10u32.pow(k) % 10) as usize))
        .collect();
    out.extend([color(multiplier), last]);
    if let Some(t) = tempco {
        out.push(near(
            &[
                (250.0, 0),
                (100.0, 1),
                (50.0, 2),
                (15.0, 3),
                (25.0, 4),
                (20.0, 5),
                (10.0, 6),
                (5.0, 7),
                (1.0, 8),
            ],
            t,
        )?);
    }
    Some(out)
}

/// The three significant digits of a value, 100 to 999, and the power of ten they are multiplied by.
/// `None` when it has more of them.
fn significant(ohms: f64) -> Option<(u32, i32)> {
    if !(1e-4..1e12).contains(&ohms) {
        return None;
    }
    let mut exp = ohms.log10().floor() as i32 - 2;
    let mut value = (ohms / 10f64.powi(exp)).round();
    if value >= 1000.0 {
        value /= 10.0;
        exp += 1;
    }
    let exact = (value * 10f64.powi(exp) / ohms - 1.0).abs() <= 1e-6;
    exact.then_some((value as u32, exp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values() {
        for (t, v) in [
            ("4700", 4700.0),
            ("4.7k", 4700.0),
            ("4k7", 4700.0),
            ("10 kΩ", 10_000.0),
            ("0R05", 0.05),
            ("5m", 0.005),
            ("1M", 1e6),
            ("100 ohm", 100.0),
            ("0", 0.0),
        ] {
            let got = parse(t).expect(t);
            assert!((got - v).abs() < 1e-9 * v.max(1.0), "{t}: {got}");
        }
        for t in ["", "k", "abc", "1.2k3", "-5", "1e3", "nan"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn writes_codes() {
        for (ohms, tolerance, small, want) in [
            (10_000.0, 5.0, false, "103"),
            (4.7, 5.0, false, "4R7"),
            (0.47, 5.0, false, "R47"),
            (100.0, 5.0, false, "101"),
            (10.0, 5.0, false, "100"),
            (10_000.0, 1.0, false, "1002"),
            (49.9, 1.0, false, "49R9"),
            (100.0, 1.0, false, "1000"),
            (4.99, 1.0, false, "4R99"),
            (0.001, 1.0, false, "R001"),
            (0.05, 1.0, false, "R050"),
            (10_000.0, 1.0, true, "01C"),
            (49_900.0, 1.0, true, "68C"),
            (49.9, 1.0, true, "68X"),
            // Not an E96 value: the two-digit code.
            (4700.0, 1.0, true, "472"),
            // Three digits needed.
            (4990.0, 5.0, false, "4991"),
            (0.0, 5.0, false, "0"),
        ] {
            assert_eq!(
                code(ohms, tolerance, small).as_deref(),
                Some(want),
                "{ohms} {tolerance} {small}"
            );
        }
        assert_eq!(code(12_345.0, 1.0, false), None);
    }

    #[test]
    fn writes_bands() {
        for (ohms, tolerance, tempco, want) in [
            (10_000.0, 5.0, None, "brown black orange gold"),
            (4.7, 5.0, None, "yellow violet gold gold"),
            (0.47, 10.0, None, "yellow violet silver silver"),
            (10_000.0, 1.0, None, "brown black black red brown"),
            (12_000.0, 1.0, None, "brown red black red brown"),
            (49.9, 1.0, None, "yellow white white gold brown"),
            (4990.0, 5.0, None, "yellow white white brown gold"),
            (
                100.0,
                0.1,
                Some(25.0),
                "brown black black black violet yellow",
            ),
            (0.05, 1.0, None, "green black pink brown"),
            (0.0, 1.0, None, "black"),
        ] {
            let want: Vec<_> = want.split(' ').map(named_color).collect();
            let got = bands(ohms, tolerance, tempco).map(|b| b.into_iter().map(Some).collect());
            assert_eq!(got, Some(want), "{ohms} {tolerance}");
        }
        assert_eq!(bands(12_345.0, 1.0, None), None);
        assert_eq!(bands(100.0, 3.0, None), None);
        assert_eq!(bands(100.0, 1.0, Some(30.0)), None);
    }
}
