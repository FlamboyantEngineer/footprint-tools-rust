//! Dimension tables as datasheets print them: a symbol per row with minimum, nominal and
//! maximum values.
//!
//! A row may give all three values, only a nominal (`BSC`, basic, or `REF`, reference), or only
//! a minimum and a maximum. [`Dim::pick`] fills the gaps the way a reader of the table would:
//! a missing nominal is the middle of the range, a missing limit is the nominal.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};

/// Which value of every dimension a model is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    /// The smallest value of every dimension (least material).
    Min,
    /// The nominal value of every dimension.
    #[default]
    Nom,
    /// The largest value of every dimension (most material).
    Max,
}

impl Pick {
    /// All three picks, smallest first.
    pub const ALL: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

    /// Lower-case name, as used in file names: `min`, `nom`, `max`.
    pub fn name(self) -> &'static str {
        match self {
            Pick::Min => "min",
            Pick::Nom => "nom",
            Pick::Max => "max",
        }
    }

    /// Parses `min`, `nom`/`nominal` or `max`.
    pub fn parse(s: &str) -> Option<Pick> {
        match s.trim().to_ascii_lowercase().as_str() {
            "min" | "minimum" => Some(Pick::Min),
            "nom" | "nominal" | "typ" => Some(Pick::Nom),
            "max" | "maximum" => Some(Pick::Max),
            _ => None,
        }
    }
}

/// How a row of the table qualifies its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Qualifier {
    /// A toleranced value.
    #[default]
    Toleranced,
    /// A basic (theoretically exact) value, `BSC`.
    Basic,
    /// A reference value, `REF`: for information, not toleranced.
    Reference,
}

/// One row of a dimension table, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Dim {
    /// Minimum, when the table gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// Nominal, when the table gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nom: Option<f64>,
    /// Maximum, when the table gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Basic or reference marking.
    #[serde(skip_serializing_if = "is_toleranced")]
    pub qualifier: Qualifier,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
fn is_toleranced(q: &Qualifier) -> bool {
    *q == Qualifier::Toleranced
}

impl Dim {
    /// A basic (exact) value.
    pub fn basic(v: f64) -> Self {
        Dim {
            nom: Some(v),
            qualifier: Qualifier::Basic,
            ..Dim::default()
        }
    }

    /// A value with all three columns.
    pub fn new(min: f64, nom: f64, max: f64) -> Self {
        Dim {
            min: Some(min),
            nom: Some(nom),
            max: Some(max),
            qualifier: Qualifier::Toleranced,
        }
    }

    /// A range without a nominal.
    pub fn range(min: f64, max: f64) -> Self {
        Dim {
            min: Some(min),
            max: Some(max),
            ..Dim::default()
        }
    }

    /// A maximum only (such as the overall height `A`).
    pub fn max_only(max: f64) -> Self {
        Dim {
            max: Some(max),
            ..Dim::default()
        }
    }

    /// Whether the row holds no value at all.
    pub fn is_empty(&self) -> bool {
        self.min.is_none() && self.nom.is_none() && self.max.is_none()
    }

    /// The nominal: as given, else the middle of the range, else the only limit given.
    pub fn nominal(&self) -> f64 {
        match (self.min, self.nom, self.max) {
            (_, Some(n), _) => n,
            // Without the last bits of the sum, which would show in a form.
            (Some(a), None, Some(b)) => (f64::midpoint(a, b) * 1e9).round() / 1e9,
            (Some(a), None, None) | (None, None, Some(a)) => a,
            (None, None, None) => 0.0,
        }
    }

    /// The minimum: as given, else the nominal.
    pub fn minimum(&self) -> f64 {
        self.min.unwrap_or(match (self.nom, self.max) {
            (Some(n), _) => n,
            (None, Some(b)) => b,
            (None, None) => 0.0,
        })
    }

    /// The maximum: as given, else the nominal.
    pub fn maximum(&self) -> f64 {
        self.max.unwrap_or(match (self.nom, self.min) {
            (Some(n), _) => n,
            (None, Some(a)) => a,
            (None, None) => 0.0,
        })
    }

    /// The value for a pick.
    pub fn pick(&self, pick: Pick) -> f64 {
        match pick {
            Pick::Min => self.minimum(),
            Pick::Nom => self.nominal(),
            Pick::Max => self.maximum(),
        }
    }

    /// Whether the values given ascend from minimum over nominal to maximum.
    pub fn is_ascending(&self) -> bool {
        let given = [self.min, self.nom, self.max];
        given.into_iter().flatten().is_sorted()
    }

    /// The tolerance band, `max - min`.
    pub fn tolerance(&self) -> f64 {
        self.maximum() - self.minimum()
    }

    /// The same row scaled (a unit conversion).
    #[must_use]
    pub fn scaled(self, k: f64) -> Dim {
        Dim {
            min: self.min.map(|v| v * k),
            nom: self.nom.map(|v| v * k),
            max: self.max.map(|v| v * k),
            qualifier: self.qualifier,
        }
    }

    /// Parses the text of a table row's value cells: `0.80 0.90 1.00`, `0.80 - 1.00`,
    /// `0.50 BSC`, `0.20 REF`, `1.75 MAX`, `0.10 MIN`, `0.90 ±0.10`, `-- 0.90 1.00` (a dash
    /// or `-` stands for an empty cell when there are three cells). `None` for values out of
    /// order, more than three of them, or a word such as `MAX` that does not say which value it
    /// is for: these are cells of two units. `None` also for a decimal comma, `1,27`.
    ///
    /// ```
    /// use footprint_tools::{Dim, Pick};
    ///
    /// assert_eq!(Dim::parse("0.50 BSC"), Some(Dim::basic(0.5)));
    /// assert_eq!(Dim::parse("0.80 - 1.00"), Some(Dim::range(0.8, 1.0)));
    /// let height = Dim::parse("1.75 MAX").unwrap();
    /// assert_eq!(height.pick(Pick::Max), 1.75);
    /// assert_eq!(Dim::parse("1.75 0.069"), None);
    /// assert_eq!(Dim::parse("0.069 MAX 1.75"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Dim> {
        let upper = text.trim().to_ascii_uppercase();
        if has_decimal_comma(&upper) {
            return None;
        }
        let mut qualifier = None;
        // The limits named, in order.
        let mut limits: Vec<Pick> = Vec::new();
        let mut cells: Vec<Option<f64>> = Vec::new();
        let mut plus_minus = None;
        let spaced = upper
            .replace('±', " ± ")
            .replace("+/-", " ± ")
            .replace(['–', '—', '~'], " - ")
            .replace(',', " ");
        let mut tokens = spaced.split_whitespace();
        while let Some(t) = tokens.next() {
            match t {
                "BSC" | "BASIC" => qualifier = Some(Qualifier::Basic),
                "REF" | "REF." => qualifier = Some(Qualifier::Reference),
                "MAX" | "MAX." => limits.push(Pick::Max),
                "MIN" | "MIN." => limits.push(Pick::Min),
                "NOM" | "NOM." | "TYP" | "TYP." => {}
                "±" if plus_minus.is_none() => plus_minus = Some(parse_number(tokens.next()?)?),
                "-" | "--" | "---" | "—" => cells.push(None),
                // Nothing follows a tolerance.
                _ if plus_minus.is_some() => return None,
                _ => cells.push(Some(parse_number(t)?)),
            }
        }
        let first = cells.iter().flatten().next().copied()?;
        let one = cells.iter().flatten().count() == 1;
        // One word cannot be for several values, but the two limits can be named.
        if !one
            && (qualifier.is_some() || !matches!(limits.as_slice(), [] | [Pick::Min, Pick::Max]))
        {
            return None;
        }
        let dim = match (cells.as_slice(), limits.last(), plus_minus) {
            ([_], None, Some(tol)) => Dim::new(first - tol, first, first + tol),
            (_, _, Some(_)) => return None,
            (_, Some(Pick::Max), _) if one => Dim::max_only(first),
            (_, Some(_), _) if one => Dim {
                min: Some(first),
                ..Dim::default()
            },
            ([_], ..) => Dim::basic(first),
            ([a, b], ..) => Dim {
                min: *a,
                max: *b,
                ..Dim::default()
            },
            // The dash of a range `a - b` reads as an empty nominal.
            ([a, n, b], ..) => Dim {
                min: *a,
                nom: *n,
                max: *b,
                ..Dim::default()
            },
            _ => return None,
        };
        let dim = Dim {
            qualifier: qualifier.unwrap_or(dim.qualifier),
            ..dim
        };
        (!dim.is_empty() && dim.is_ascending()).then_some(dim)
    }
}

/// Whether a comma stands where a decimal point would: after a digit of a number without a point
/// and before another digit. `0.8,0.9,1.0` are three values.
fn has_decimal_comma(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let mut parts = word.split(',').peekable();
        while let Some(left) = parts.next() {
            let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
            let right = parts.peek().and_then(|r| r.chars().next());
            if !left.contains('.') && digit(left.chars().last()) && digit(right) {
                return true;
            }
        }
        false
    })
}

fn parse_number(t: &str) -> Option<f64> {
    let t = t.trim_end_matches(['.', ')']).trim_start_matches('(');
    let t = t
        .strip_prefix('.')
        .map_or_else(|| t.to_owned(), |r| format!("0.{r}"));
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cell = |v: Option<f64>| v.map_or_else(|| "-".to_owned(), |v| format!("{v:.3}"));
        write!(
            f,
            "{} {} {}",
            cell(self.min),
            cell(self.nom),
            cell(self.max)
        )?;
        match self.qualifier {
            Qualifier::Basic => write!(f, " BSC"),
            Qualifier::Reference => write!(f, " REF"),
            Qualifier::Toleranced => Ok(()),
        }
    }
}

fn repeated<E: de::Error>(key: &str) -> E {
    E::custom(format!("the key {key:?} appears twice"))
}

/// Reads a map whose keys may not repeat. JSON allows it, and the last value would win; TOML
/// refuses it itself.
pub(crate) fn unique_keys<'de, D, V>(d: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Unique<V>(std::marker::PhantomData<V>);
    impl<'de, V: Deserialize<'de>> Visitor<'de> for Unique<V> {
        type Value = BTreeMap<String, V>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a map")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some(key) = map.next_key::<String>()? {
                if out.contains_key(&key) {
                    return Err(repeated(&key));
                }
                let value = map.next_value()?;
                out.insert(key, value);
            }
            Ok(out)
        }
    }
    d.deserialize_map(Unique(std::marker::PhantomData))
}

fn finite<E: de::Error>(v: f64) -> Result<f64, E> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(E::custom(format!("a dimension is finite, not {v}")))
    }
}

/// A dimension written in a spec file: a number (basic), `[min, nom, max]` (any of them
/// `nan` or omitted with a shorter array of two: `[min, max]`), a string the table parser
/// reads (`"0.50 BSC"`, `"0.80 0.90 1.00"`), or a table `{ min, nom, max }`.
impl<'de> Deserialize<'de> for Dim {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Dim;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a number, [min, nom, max], \"0.50 BSC\" or { min, nom, max }")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Dim, E> {
                Ok(Dim::basic(finite(v)?))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Dim, E> {
                Ok(Dim::basic(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Dim, E> {
                Ok(Dim::basic(v as f64))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Dim, E> {
                Dim::parse(v).ok_or_else(|| E::custom(format!("cannot read dimension {v:?}")))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Dim, A::Error> {
                let mut cells: Vec<Option<f64>> = Vec::new();
                while let Some(v) = seq.next_element::<Option<f64>>()? {
                    // Only `null` and `nan` leave a value out.
                    let given = v.filter(|v| !v.is_nan());
                    cells.push(given.map(finite).transpose()?);
                }
                match cells.as_slice() {
                    [n] => Ok(Dim {
                        nom: *n,
                        qualifier: Qualifier::Basic,
                        ..Dim::default()
                    }),
                    [a, b] => Ok(Dim {
                        min: *a,
                        max: *b,
                        ..Dim::default()
                    }),
                    [a, n, b] => Ok(Dim {
                        min: *a,
                        nom: *n,
                        max: *b,
                        ..Dim::default()
                    }),
                    _ => Err(de::Error::custom("expected 1 to 3 values")),
                }
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Dim, A::Error> {
                let mut dim = Dim::default();
                let mut seen: Vec<String> = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    if seen.contains(&key) {
                        return Err(repeated(&key));
                    }
                    seen.push(key.clone());
                    match key.as_str() {
                        "min" => dim.min = Some(finite(map.next_value()?)?),
                        "nom" => dim.nom = Some(finite(map.next_value()?)?),
                        "max" => dim.max = Some(finite(map.next_value()?)?),
                        "qualifier" => dim.qualifier = map.next_value()?,
                        other => {
                            return Err(de::Error::unknown_field(
                                other,
                                &["min", "nom", "max", "qualifier"],
                            ));
                        }
                    }
                }
                Ok(dim)
            }
        }
        d.deserialize_any(V)
    }
}

/// Length unit of a dimension table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Millimetres.
    #[default]
    Mm,
    /// Inches.
    #[serde(alias = "inch")]
    In,
    /// Thousandths of an inch.
    Mil,
}

impl Unit {
    /// Millimetres per unit.
    pub fn to_mm(self) -> f64 {
        match self {
            Unit::Mm => 1.0,
            Unit::In => 25.4,
            Unit::Mil => 0.0254,
        }
    }
}

/// A dimension table keyed by the datasheet's symbols (`A`, `A1`, `b`, `D`, `E1`, `e`, …),
/// case-sensitive as datasheets are (`E` and `e` differ). Values are millimetres.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Table(#[serde(deserialize_with = "unique_keys")] pub BTreeMap<String, Dim>);

impl Table {
    /// A table from `(symbol, row)` pairs.
    pub fn from_rows<'a>(rows: impl IntoIterator<Item = (&'a str, Dim)>) -> Self {
        Table(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    /// The row of a symbol.
    pub fn get(&self, symbol: &str) -> Option<&Dim> {
        self.0.get(symbol).filter(|d| !d.is_empty())
    }

    /// Sets a row.
    pub fn set(&mut self, symbol: &str, dim: Dim) {
        self.0.insert(symbol.to_owned(), dim);
    }

    /// The row of a symbol, or an error naming it.
    ///
    /// # Errors
    /// When the table has no such row.
    pub fn need(&self, symbol: &str) -> Result<&Dim, crate::Error> {
        self.get(symbol)
            .ok_or_else(|| crate::Error::MissingDimension(symbol.to_owned()))
    }

    /// The picked value of a symbol, or `default` when the row is missing.
    pub fn value_or(&self, symbol: &str, pick: Pick, default: f64) -> f64 {
        self.get(symbol).map_or(default, |d| d.pick(pick))
    }

    /// The table converted to millimetres from `unit`, on a nanometre grid: 175 mil and 4.445 mm
    /// are then the same number, and round to the same name.
    #[must_use]
    pub fn to_mm(&self, unit: Unit) -> Table {
        if unit == Unit::Mm {
            return self.clone();
        }
        let k = unit.to_mm();
        let mm = |v: f64| (v * k * 1e6).round() / 1e6;
        let row = |d: &Dim| Dim {
            min: d.min.map(mm),
            nom: d.nom.map(mm),
            max: d.max.map(mm),
            ..*d
        };
        Table(self.0.iter().map(|(s, d)| (s.clone(), row(d))).collect())
    }

    /// Fills rows missing here, or without any value, from `defaults` (a JEDEC outline under a
    /// datasheet's table).
    pub fn fill_from(&mut self, defaults: &Table) {
        for (s, d) in &defaults.0 {
            if self.get(s).is_none() {
                self.set(s, *d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_datasheet_cells() {
        assert_eq!(Dim::parse("0.80 0.90 1.00"), Some(Dim::new(0.8, 0.9, 1.0)));
        assert_eq!(Dim::parse("0.50 BSC"), Some(Dim::basic(0.5)));
        assert_eq!(Dim::parse("0.80 - 1.00"), Some(Dim::range(0.8, 1.0)));
        assert_eq!(Dim::parse("1.75 MAX"), Some(Dim::max_only(1.75)));
        let r = Dim::parse("0.20 REF").unwrap();
        assert_eq!((r.nom, r.qualifier), (Some(0.2), Qualifier::Reference));
        let pm = Dim::parse("0.90 ±0.10").unwrap();
        assert!((pm.minimum() - 0.8).abs() < 1e-9 && (pm.maximum() - 1.0).abs() < 1e-9);
        let gap = Dim::parse("- 0.90 1.00").unwrap();
        assert_eq!((gap.min, gap.nom, gap.max), (None, Some(0.9), Some(1.0)));
        assert_eq!(Dim::parse(".25"), Some(Dim::basic(0.25)));
        assert!(Dim::parse("abc").is_none());
        // One value alone is basic, as it is written without quotes.
        assert_eq!(Dim::parse("0.5"), Some(Dim::basic(0.5)));
        assert_eq!(Dim::parse("0.80 – 1.00"), Some(Dim::range(0.8, 1.0)));
        // Two units in one cell are not a range.
        assert_eq!(Dim::parse("1.75 MAX 0.069"), None);
        assert_eq!(Dim::parse("0.5 0.4 0.6"), None);
    }

    #[test]
    fn picks_fill_gaps_like_a_reader() {
        let r = Dim::range(0.8, 1.0);
        assert!((r.pick(Pick::Nom) - 0.9).abs() < 1e-12);
        let a = Dim::max_only(1.75);
        assert_eq!(
            (a.pick(Pick::Min), a.pick(Pick::Nom), a.pick(Pick::Max)),
            (1.75, 1.75, 1.75)
        );
        let b = Dim::basic(1.27);
        assert!(b.tolerance().abs() < 1e-12);
    }

    #[test]
    fn reads_every_spec_form() {
        #[derive(Deserialize)]
        struct T {
            dims: Table,
        }
        let t: T = toml::from_str(
            r#"[dims]
A = 1.0
b = [0.18, 0.25, 0.30]
L = [0.3, 0.5]
e = "0.50 BSC"
D2 = { min = 3.0, max = 3.2 }
"#,
        )
        .unwrap();
        assert_eq!(t.dims.get("A"), Some(&Dim::basic(1.0)));
        assert_eq!(t.dims.get("b"), Some(&Dim::new(0.18, 0.25, 0.30)));
        assert_eq!(t.dims.get("L"), Some(&Dim::range(0.3, 0.5)));
        assert_eq!(t.dims.get("e"), Some(&Dim::basic(0.5)));
        assert!((t.dims.get("D2").unwrap().nominal() - 3.1).abs() < 1e-12);
    }
}
