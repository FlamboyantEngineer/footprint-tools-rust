//! Resistance codes as printed on chip resistors (IEC 60062 and the EIA-96 table).

use std::fmt::Write as _;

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
    if !(1e-4..1e12).contains(&ohms) {
        return None;
    }
    // Three significant digits: ohms = value * 10^exp, value in 100..=999.
    let mut exp = ohms.log10().floor() as i32 - 2;
    let mut value = (ohms / 10f64.powi(exp)).round();
    if value >= 1000.0 {
        value /= 10.0;
        exp += 1;
    }
    if (value * 10f64.powi(exp) / ohms - 1.0).abs() > 1e-6 {
        return None;
    }
    let value = value as u32;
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
}
