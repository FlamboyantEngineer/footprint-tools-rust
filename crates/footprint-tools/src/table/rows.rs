//! The header of a dimension table and the cells of its rows.

use super::{Word, dim_from_sequence, is_known, is_symbol};
use crate::dim::{Dim, Qualifier, Unit};

/// The most unit groups of a header. A line with more of them is no header.
const MAX_GROUPS: usize = 8;
/// The widest gap between words of one phrase, in characters.
const PHRASE: f64 = 1.6;
/// The marks of footnotes.
const MARKS: [char; 14] = [
    '*', '†', '‡', '§', '⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹',
];

/// Kinds of value columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Col {
    Min,
    Nom,
    Max,
}

#[derive(Debug, Clone)]
pub(super) struct Group {
    pub(super) unit: Option<Unit>,
    /// The unit of the values in brackets.
    pub(super) brackets: Option<Unit>,
    cols: Vec<(Col, f64)>,
}

impl Group {
    fn span(&self) -> [f64; 2] {
        let x = || self.cols.iter().map(|c| c.1);
        [
            x().fold(f64::INFINITY, f64::min),
            x().fold(f64::NEG_INFINITY, f64::max),
        ]
    }

    /// How far `x` is from its columns.
    fn distance(&self, x: f64) -> f64 {
        let [low, high] = self.span();
        (low - x).max(x - high).max(0.0)
    }

    fn nearest(&self, x: f64) -> (Col, f64) {
        let gap = |c: &(Col, f64)| (c.1 - x).abs();
        let near = (self.cols.iter()).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        near.copied().unwrap_or((Col::Nom, x))
    }
}

/// The columns of a table.
#[derive(Debug, Clone, Default)]
pub(super) struct Header {
    pub(super) groups: Vec<Group>,
    /// From where to where the titles of notes columns reach.
    notes: Vec<[f64; 2]>,
    /// Where the last column ends: what begins behind it is a remark.
    end: f64,
    /// Whether another column begins there.
    is_closed: bool,
    /// What stands above each group, such as the name of a variant.
    pub(super) labels: Vec<String>,
}

fn col_of(t: &str) -> Option<Col> {
    match t.to_ascii_uppercase().trim_end_matches('.') {
        "MIN" | "MINIMUM" => Some(Col::Min),
        "NOM" | "NOMINAL" | "TYP" => Some(Col::Nom),
        "MAX" | "MAXIMUM" => Some(Col::Max),
        _ => None,
    }
}

fn letters(t: &str) -> String {
    t.to_ascii_uppercase()
        .trim_matches(|c: char| !c.is_ascii_alphabetic())
        .to_owned()
}

fn unit_of(t: &str) -> Option<Unit> {
    match letters(t).as_str() {
        "MM" | "MILLIMETERS" | "MILLIMETER" | "MILLIMETRES" | "MILLIMETRE" => Some(Unit::Mm),
        "INCH" | "INCHES" => Some(Unit::In),
        "MIL" | "MILS" => Some(Unit::Mil),
        _ => None,
    }
}

fn char_width(w: &Word) -> f64 {
    (w.x1 - w.x0) / w.text.chars().count().max(1) as f64
}

/// Whether two words stand about a character apart, as those of one phrase do.
fn close(a: &Word, b: &Word) -> bool {
    b.x0 - a.x1 <= PHRASE * char_width(a).max(char_width(b))
}

fn is_bracketed(t: &str) -> bool {
    t.starts_with(['(', '['])
}

/// Whether word `i` of a line is `IN` for inches: in brackets, or alone in its column. In running
/// text, as in `DIMENSIONS IN MILLIMETERS`, it is the preposition.
fn is_inches(line: &[Word], i: usize) -> bool {
    let t = line[i].text.as_str();
    if letters(t) != "IN" {
        return false;
    }
    let before = (i > 0 && close(&line[i - 1], &line[i])).then(|| line[i - 1].text.as_str());
    let after = (line.get(i + 1))
        .filter(|w| close(&line[i], w))
        .map(|w| w.text.as_str());
    if after.is_some_and(|w| unit_of(w).is_some()) {
        return false;
    }
    is_bracketed(t) && t.ends_with([')', ']'])
        || before.is_none_or(|w| {
            let label = w.ends_with([':', '=']) || w.to_ascii_uppercase().starts_with("UNIT");
            label || col_of(w).is_some() || unit_of(w).is_some()
        }) && after.is_none_or(|w| col_of(w).is_some())
}

/// A unit word of a header.
struct Named {
    x: f64,
    unit: Unit,
    /// The unit in brackets right behind it.
    brackets: Option<Unit>,
}

/// The unit words of a line.
fn units(line: &[&Word]) -> Vec<Named> {
    let line = pieces(line);
    let mut out: Vec<(usize, Named)> = Vec::new();
    for (k, w) in line.iter().enumerate() {
        let inches = is_inches(&line, k).then_some(Unit::In);
        let Some(unit) = unit_of(&w.text).or(inches) else {
            continue;
        };
        if is_bracketed(&w.text)
            && let Some((at, named)) = out.last_mut()
            && (*at + 1 == k && named.brackets.is_none() && named.unit != unit)
            && close(&line[*at], w)
        {
            named.brackets = Some(unit);
            continue;
        }
        let named = Named {
            x: w.center(),
            unit,
            brackets: None,
        };
        out.push((k, named));
    }
    // `IN` is also a word of its own: it counts after the plain unit words.
    out.sort_by_key(|(k, _)| unit_of(&line[*k].text).is_none());
    out.into_iter().map(|(_, named)| named).collect()
}

/// Splits a header line's MIN/NOM/MAX words into groups: a group ends when a kind repeats.
fn header_groups(line: &[&Word]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for w in line {
        let Some(col) = col_of(&w.text) else { continue };
        match groups.last_mut() {
            Some(g) if !g.cols.iter().any(|(c, _)| *c == col) => g.cols.push((col, w.center())),
            _ => groups.push(Group {
                unit: None,
                brackets: None,
                cols: vec![(col, w.center())],
            }),
        }
    }
    groups.retain(|g| g.cols.len() >= 2);
    if groups.len() > MAX_GROUPS {
        groups.clear();
    }
    groups
}

pub(super) fn is_header(line: &[&Word]) -> bool {
    !header_groups(line).is_empty()
}

fn nearest_group(groups: &[Group], x: f64) -> usize {
    (0..groups.len())
        .min_by(|&a, &b| {
            let gap = |k: usize| groups[k].distance(x);
            gap(a).total_cmp(&gap(b))
        })
        .unwrap_or(0)
}

/// Whether a word is the title of a column of notes.
fn is_notes_title(t: &str) -> bool {
    let title = letters(t);
    let title = title.trim_end_matches("(S").trim_end_matches('S');
    matches!(title, "NOTE" | "REMARK" | "COMMENT")
}

/// The header on the last of `lines`. The ones before it can name the units.
pub(super) fn header(lines: &[Vec<&Word>]) -> Option<Header> {
    let (line, above) = lines.split_last()?;
    let mut groups = header_groups(line);
    let mut last: Vec<f64> = groups.last()?.cols.iter().map(|c| c.1).collect();
    last.sort_by(f64::total_cmp);
    let (mut end, mut is_closed) = match last.as_slice() {
        [.., a, b] => (b + (b - a) / 2.0, false),
        _ => (f64::INFINITY, false),
    };
    let edge = last.last().copied().unwrap_or(end);
    // The title of the last column goes on as far as its words are close, as in `Max Value (mm)`.
    let mut title: Option<&Word> = None;
    for w in line.iter().filter(|w| w.x1 > edge) {
        if title.is_none_or(|t| close(t, w)) {
            title = Some(w);
        } else if col_of(&w.text).is_none() && unit_of(&w.text).is_none() {
            let edge = title.map_or(edge, |t| t.x1);
            (end, is_closed) = (end.min(f64::midpoint(edge, w.x0)).max(edge), true);
            break;
        } else {
            title = Some(w);
        }
    }
    let near = || above.iter().rev().take(3);
    // A line above can also be a sentence with that word.
    let titles = near().flatten().filter(|w| w.x0 > edge).chain(line);
    // `MAX / REMARK` is one column, of values.
    let shared = |w: &Word| {
        line.windows(2)
            .any(|p| p[0].text == "/" && std::ptr::eq(p[1], w))
    };
    let notes = (titles.filter(|w| is_notes_title(&w.text) && !shared(w)))
        .map(|w| [w.x0, w.x1])
        .collect();

    // Units named on the header line or up to three lines above it.
    let named: Vec<Named> = (near().filter(|l| l.len() <= 4)).fold(units(line), |mut all, l| {
        all.extend(units(l));
        all
    });
    for n in &named {
        let g = nearest_group(&groups, n.x);
        if let Some(g) = groups.get_mut(g).filter(|g| g.unit.is_none()) {
            (g.unit, g.brackets) = (Some(n.unit), n.brackets);
        }
    }
    // A word over several groups is for all of them.
    for g in groups.iter_mut().filter(|g| g.unit.is_none()) {
        let gap = |n: &&Named| g.distance(n.x);
        if let Some(n) = (named.iter()).min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            (g.unit, g.brackets) = (Some(n.unit), n.brackets);
        }
    }
    let labels = near().find_map(|l| {
        let words: Vec<&&Word> = (l.iter())
            .filter(|w| unit_of(&w.text).is_none() && col_of(&w.text).is_none())
            .filter(|w| !is_notes_title(&w.text))
            .collect();
        let is_told_apart = words.windows(2).any(|w| w[0].text != w[1].text);
        let one_each = is_told_apart
            && words.len() == groups.len()
            && (words.iter().enumerate()).all(|(k, w)| nearest_group(&groups, w.center()) == k);
        one_each.then(|| words.iter().map(|w| w.text.clone()).collect())
    });
    Some(Header {
        groups,
        notes,
        end,
        is_closed,
        labels: labels.unwrap_or_default(),
    })
}

/// A cell without the marks of its footnotes: `0.25⁴`, `0.25*`, `0.25(4)`.
fn without_footnote(t: &str) -> &str {
    let t = t.trim_end_matches(MARKS);
    let note = t.strip_suffix(')').and_then(|r| r.rsplit_once('('));
    match note {
        Some((value, n)) if !value.is_empty() && is_short_whole(n) => value.trim_end_matches(MARKS),
        _ => t,
    }
}

fn is_short_whole(t: &str) -> bool {
    (1..=2).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit())
}

/// Whether a word can be the numbers of notes: `4`, `(4)`, `1,2`, `1-3`.
fn is_reference(t: &str) -> bool {
    let t = t.trim_matches(['(', ')', '[', ']', ',', '.']);
    t.split([',', '-', '–', '/', '&']).all(is_short_whole)
}

pub(super) fn number(t: &str) -> Option<f64> {
    let t = without_footnote(t);
    let t = (t.trim_end_matches(['.', ')', ']', ','])).trim_start_matches(['(', '[']);
    let t = if let Some(r) = t.strip_prefix('.') {
        format!("0.{r}")
    } else {
        t.replace(',', ".").replace('−', "-")
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A range written as one word, `4.80-5.00`.
fn range(t: &str) -> Option<[f64; 2]> {
    let t = without_footnote(t);
    let (from, to) = t.split_once(['-', '–', '—', '−', '~', '∼', '～'])?;
    let span = [number(from)?, number(to)?];
    (span[0] >= 0.0 && span[0] < span[1]).then_some(span)
}

/// The value of a word, whose ends are the same but for a range.
fn span(t: &str) -> Option<[f64; 2]> {
    number(t).map(|v| [v, v]).or_else(|| range(t))
}

fn is_dash(t: &str) -> bool {
    matches!(
        t,
        "-" | "--" | "---" | "–" | "—" | "−" | "N/A" | "n/a" | "N.A."
    )
}

/// What stands between the ends of a range.
fn is_between(t: &str) -> bool {
    matches!(
        t,
        "-" | "–" | "—" | "−" | "~" | "∼" | "～" | "to" | "TO" | "To"
    )
}

/// A value and a tolerance written as one word, `0.90±0.10`; the value is absent in `±0.10`.
/// `None` for a word without a tolerance, and `Some((_, None))` when its number does not read or
/// follows as the next word.
fn tolerance(t: &str) -> Option<(Option<&str>, Option<f64>)> {
    let (value, tol) = t.split_once('±').or_else(|| t.split_once("+/-"))?;
    let tol = number(tol).filter(|v| *v >= 0.0);
    Some(((!value.is_empty()).then_some(value), tol))
}

/// A limit with its sign, `+0.10` or `-0.05`: whether it is the upper one, and its size.
fn limit(t: &str) -> Option<(bool, f64)> {
    let (is_upper, rest) = match t.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix(['-', '−', '–'])?),
    };
    let is_plain = rest.starts_with(|c: char| c.is_ascii_digit() || c == '.');
    Some((is_upper, number(rest).filter(|_| is_plain)?))
}

/// A word that is meant as a number, such as `0.3O` with a letter for the zero: digits, a decimal
/// point or comma, and at most two other characters.
fn like_number(t: &str) -> bool {
    let digits = t.chars().filter(char::is_ascii_digit).count();
    let points = t.chars().filter(|c| matches!(c, '.' | ',')).count();
    t.starts_with(|c: char| c.is_ascii_digit())
        && points == 1
        && t.chars().count() - digits - points <= 2
}

/// A word that begins as a number with decimals does, such as `0.1.7` or `1.25x1.65`.
fn begins_as_number(t: &str) -> bool {
    let rest = t.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.len() < t.len()
        && (rest.strip_prefix(['.', ',']))
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether a word can be the first cell of a row.
fn is_cell(t: &str) -> bool {
    let value = tolerance(t).and_then(|t| t.0).unwrap_or(t);
    span(value).is_some() || is_dash(value) || like_number(value) || begins_as_number(value)
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Qual {
    Basic,
    Reference,
    MaxOnly,
    MinOnly,
}

fn qual_of(t: &str) -> Option<Qual> {
    let t = t.trim_matches(['(', ')', '[', ']']);
    match t.to_ascii_uppercase().trim_end_matches('.') {
        "BSC" | "BASIC" | "TYP" => Some(Qual::Basic),
        "REF" => Some(Qual::Reference),
        "MAX" => Some(Qual::MaxOnly),
        "MIN" => Some(Qual::MinOnly),
        _ => None,
    }
}

/// The units of two printings of one size, when they are that: 25.4 or 1000/25.4 apart, as far as
/// two and three decimals tell.
fn units_of(a: [f64; 2], b: [f64; 2]) -> Option<(Unit, Unit)> {
    let same = |(ua, ub): &(Unit, Unit)| {
        (0..2).all(|k| {
            let (a, b) = (a[k] * ua.to_mm(), b[k] * ub.to_mm());
            (a - b).abs() <= 0.02 + 0.01 * a.abs()
        })
    };
    [
        (Unit::Mm, Unit::In),
        (Unit::In, Unit::Mm),
        (Unit::Mm, Unit::Mil),
        (Unit::Mil, Unit::Mm),
    ]
    .into_iter()
    .find(same)
}

/// The units that most of these pairs of values have, when they are the same sizes in two units.
pub(super) fn common_units(pairs: &[[f64; 2]]) -> Option<(Unit, Unit)> {
    // Nothing is nothing in every unit.
    let told: Vec<_> = (pairs.iter())
        .filter(|p| p.iter().all(|v| *v > 0.0))
        .map(|[a, b]| units_of([*a; 2], [*b; 2]))
        .collect();
    let votes = |u: &(Unit, Unit)| told.iter().flatten().filter(|t| *t == u).count();
    let most = told.iter().flatten().copied().max_by_key(votes)?;
    (2 * votes(&most) > told.len()).then_some(most)
}

/// The values of a row in one group.
#[derive(Debug, Clone, Default)]
pub(super) struct Values {
    pub(super) own: Dim,
    /// Those in brackets behind them.
    pub(super) brackets: Dim,
    /// What was not taken, and why.
    pub(super) notes: Vec<String>,
}

/// A parsed row before the group is chosen.
#[derive(Debug, Default)]
pub(super) struct RawRow {
    /// Two in a row such as `D/E`.
    pub(super) symbols: Vec<String>,
    /// For each group its values; without a header one.
    pub(super) groups: Vec<Values>,
    pub(super) text: String,
    pub(super) angle: bool,
    /// Words among the cells that are no values.
    pub(super) unread: Vec<String>,
}

/// What a line below a header is.
pub(super) enum Line {
    Row(RawRow),
    /// Values without a symbol in front of them.
    Nameless(String),
    Other,
}

/// A value of a row.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cell {
    /// Twice the value, or the ends of a range.
    pub(super) span: [f64; 2],
    x: f64,
    end: f64,
    group: usize,
    pub(super) qual: Option<Qual>,
    /// How much less and how much more it can be.
    pub(super) tolerance: Option<[f64; 2]>,
    /// The same in another unit, in brackets behind it.
    brackets: Option<[f64; 2]>,
    /// Written as the number of a note is, in a row of values with decimals.
    may_be_note: bool,
}

impl Cell {
    /// The value, or the middle of a range.
    pub(super) fn value(&self) -> f64 {
        f64::midpoint(self.span[0], self.span[1])
    }

    pub(super) fn is_range(&self) -> bool {
        self.span[0] < self.span[1]
    }
}

/// The words of a line, with what some write without a blank between them apart: `1.35(.053)`,
/// `MM(INCH)` and `4.90+0.10/-0.05`.
fn pieces(line: &[&Word]) -> Vec<Word> {
    let mut out = Vec::with_capacity(line.len());
    for w in line {
        let bracket = w.text.find(['(', '[']).filter(|at| {
            let (before, behind) = w.text.split_at(*at);
            let is_value = span(before).is_some() && span(behind).is_some();
            is_value || unit_of(before).is_some()
        });
        let plus = || {
            let at = w.text.find('+')?;
            let (before, behind) = w.text.split_at(at);
            let goes_on = behind
                .get(1..)?
                .starts_with(|c: char| c.is_ascii_digit() || c == '.');
            (goes_on && number(before).is_some()).then_some(at)
        };
        let Some(at) = bracket.or_else(plus) else {
            out.push((*w).clone());
            continue;
        };
        let (before, behind) = w.text.split_at(at);
        let share = before.chars().count() as f64 / w.text.chars().count() as f64;
        let x = w.x0 + share * (w.x1 - w.x0);
        let part = |text: &str, x0: f64, x1: f64| Word {
            text: text.to_owned(),
            x0,
            x1,
            ..(*w).clone()
        };
        out.push(part(before, w.x0, x));
        out.push(part(behind, x, w.x1));
    }
    out
}

fn joined(line: &[&Word]) -> String {
    let words: Vec<&str> = line.iter().map(|w| w.text.as_str()).collect();
    words.join(" ")
}

/// The symbols that a word names: one, or two known ones as in `D/E`.
fn symbols_of(t: &str) -> Vec<String> {
    let t = t.trim_end_matches(':').trim_end_matches(MARKS);
    if is_symbol(t) {
        return vec![t.to_owned()];
    }
    match t.split_once('/') {
        Some((a, b)) if is_known(a) && is_known(b) => vec![a.to_owned(), b.to_owned()],
        _ => Vec::new(),
    }
}

/// The place of the first cell, behind the row's symbol: that in front of the first number, or a
/// known one behind a description with numbers in it, as in `Pin 1 to end D 4.80`.
fn first_cell(line: &[Word], header: &Header) -> Option<usize> {
    // A description can begin with a size, as `1.27-mm pitch` does.
    let first = line.iter().position(|w| is_cell(&w.text))?;
    let mut known = (first.max(1)..line.len()).filter(|&k| {
        is_cell(&line[k].text) && symbols_of(&line[k - 1].text).iter().any(|s| is_known(s))
    });
    let plain = Some(first).filter(|&k| k > 0 && !symbols_of(&line[k - 1].text).is_empty());
    match header.groups.first() {
        Some(g) => {
            let column = g.span()[0];
            (known.rfind(|&k| line[k - 1].center() < column)).or(plain)
        }
        None => plain.map(|k| known.next().unwrap_or(k)),
    }
}

/// Whether a line without a symbol ends in values under the columns.
fn is_nameless(line: &[Word], header: &Header) -> bool {
    let Some([low, _]) = header.groups.first().map(Group::span) else {
        return false;
    };
    let margin = header.end - header.groups.last().map_or(low, |g| g.span()[1]);
    let cells = (line.iter())
        .skip_while(|w| w.center() < low - margin || span(&w.text).is_none())
        .collect::<Vec<_>>();
    let decimals = cells
        .iter()
        .filter(|w| w.text.contains('.') && number(&w.text).is_some());
    decimals.count() >= 2
        && (cells.iter())
            .all(|w| is_cell(&w.text) || qual_of(&w.text).is_some() || unit_of(&w.text).is_some())
}

/// Reads a line as a row: below a header by the places of its cells, otherwise in their order.
pub(super) fn parse(line: &[&Word], header: &Header) -> Line {
    let words = pieces(line);
    let Some(first) = first_cell(&words, header) else {
        return if is_nameless(&words, header) {
            Line::Nameless(joined(line))
        } else {
            Line::Other
        };
    };
    let symbols = symbols_of(&words[first - 1].text);
    let (cells, mut row) = Cells::read(&words, first, header);
    row.text = joined(line);
    let has_header = !header.groups.is_empty();
    if cells.is_empty()
        && row.unread.is_empty()
        && !(has_header && symbols.iter().all(|s| is_known(s)))
    {
        return Line::Other;
    }
    row.angle |= symbols.iter().any(|s| is_angle(s));
    row.symbols = symbols;
    row.groups = if has_header {
        (header.groups.iter().enumerate())
            .map(|(k, g)| values(g, cells.iter().filter(|c| c.group == k)))
            .collect()
    } else {
        // Without a header, cells are read in order: three per group, or the qualified ones.
        let own = dim_from_sequence(&cells);
        if own.is_empty() && row.unread.is_empty() {
            row.unread.push(row.text.clone());
        }
        vec![Values {
            own,
            ..Values::default()
        }]
    };
    Line::Row(row)
}

/// Whether a symbol names an angle.
fn is_angle(symbol: &str) -> bool {
    symbol.starts_with(['θ', 'Θ', 'φ', 'α', 'β'])
}

/// Reads the cells of a row from left to right.
struct Cells<'a> {
    header: &'a Header,
    /// Whether the values of the row have decimal points, so that a comma separates numbers.
    has_points: bool,
    /// Whether the symbol stands right of all columns, as in a list beside the table.
    is_beside: bool,
    taken: Vec<Cell>,
}

impl<'a> Cells<'a> {
    fn read(words: &[Word], first: usize, header: &'a Header) -> (Vec<Cell>, RawRow) {
        let symbol = first.checked_sub(1).and_then(|k| words.get(k));
        let edge = header.groups.last().map(|g| g.span()[1]);
        let words = words.get(first..).unwrap_or_default();
        let mut own = Cells {
            header,
            is_beside: symbol.zip(edge).is_some_and(|(w, edge)| w.x0 > edge),
            has_points: (words.iter()).any(|w| w.text.contains('.') && span(&w.text).is_some()),
            taken: Vec::new(),
        };
        let mut row = RawRow::default();
        let mut k = 0;
        while let Some(w) = words.get(k) {
            row.angle |= w.text.contains('°');
            let t = w.text.trim_end_matches('°');
            if own.is_remark(w, t) {
                if own.header.is_notes(w) {
                    k += 1;
                    continue;
                }
                break;
            }
            k += 1;
            if k > 1 && is_raised(&words[k - 2], w) || own.is_note(w, t) {
                continue;
            }
            let rest = &words[k..];
            if let Some(taken) = own.limits(t, rest).or_else(|| own.goes_on_to(w, t, rest)) {
                k += taken;
            } else if own.in_brackets(t) || is_dash(t) || unit_of(t).is_some() {
            } else if let Some(span) = span(t) {
                own.push(w, t, span, None);
            } else if let Some((value, tol)) = tolerance(t) {
                // `0.90 ± 0.10` is three words.
                let tol = tol.or_else(|| {
                    let next = rest.first().filter(|_| t.ends_with(['±', '-']))?;
                    k += 1;
                    number(&next.text).filter(|v| *v >= 0.0)
                });
                if own.tolerate(w, value, tol).is_none() {
                    row.unread.push(w.text.clone());
                }
            } else if let Some(q) = qual_of(t) {
                if let Some(last) = own.taken.last_mut() {
                    last.qual = Some(q);
                }
            } else if t.starts_with(['(', '[']) || t.chars().all(|c| c.is_ascii_digit()) {
                // A note reference.
            } else if like_number(t) || !header.groups.is_empty() && w.x0 < header.end {
                row.unread.push(w.text.clone());
            } else {
                break;
            }
        }
        (own.taken, row)
    }

    fn push(&mut self, w: &Word, t: &str, span: [f64; 2], tolerance: Option<[f64; 2]>) {
        let x = w.center();
        self.taken.push(Cell {
            span,
            x,
            end: w.x1,
            group: nearest_group(&self.header.groups, x),
            qual: None,
            tolerance,
            brackets: None,
            may_be_note: self.has_points && is_reference(t),
        });
    }

    /// Whether a number stands in a column of notes, or behind the last column when that has its
    /// value. Other words there are seen to where nothing else fits them.
    fn is_remark(&self, w: &Word, t: &str) -> bool {
        let Some(last) = self.header.groups.last() else {
            return false;
        };
        if self.is_beside || span(t).is_none() {
            return false;
        }
        if self.header.is_notes(w) {
            return true;
        }
        let edge = last.span()[1];
        let is_filled = || {
            let own = self
                .taken
                .iter()
                .filter(|c| c.group + 1 == self.header.groups.len());
            own.into_iter().any(|c| {
                c.qual.is_some()
                    || c.tolerance.is_some()
                    || c.is_range()
                    || last.nearest(c.x).1 >= edge
            })
        };
        // In brackets it can be the last value in another unit.
        w.x0 >= self.header.end
            && !is_bracketed(t)
            && (self.header.is_closed && !self.taken.is_empty()
                || self.has_points && is_reference(t)
                || is_filled())
    }

    /// Whether a word is the number of a note behind a value, or several with commas.
    fn is_note(&self, w: &Word, t: &str) -> bool {
        let Some(last) = self.taken.last() else {
            return self.has_points && t.contains(',') && is_reference(t);
        };
        if !(self.has_points && is_reference(t)) {
            return false;
        }
        let group = nearest_group(&self.header.groups, w.center());
        // `5 (0.197)` and its like are not notes.
        let is_pair = || span(t).is_some_and(|v| units_of(last.span, v).is_some());
        t.contains([',', '-', '–'])
            || is_bracketed(t) && !is_pair()
            || last.qual.is_some() && last.group == group && !is_bracketed(t)
    }

    /// Takes `+0.10 -0.05` behind a value as its limits; gives how many more words that took.
    fn limits(&mut self, t: &str, rest: &[Word]) -> Option<usize> {
        let last = self
            .taken
            .last_mut()
            .filter(|c| c.tolerance.is_none() && !c.is_range())?;
        let (first, second) = match t.split_once('/') {
            Some((a, "")) => (a, None),
            Some((a, b)) => (a, Some(b)),
            None => (t, None),
        };
        let first = limit(first)?;
        let (second, taken) = if let Some(second) = second {
            (limit(second)?, 0)
        } else {
            let slash = usize::from(rest.first().is_some_and(|w| w.text == "/"));
            let next = rest.get(slash)?.text.trim_start_matches('/');
            (limit(next)?, slash + 1)
        };
        let (((true, more), (false, less)) | ((false, less), (true, more))) = (first, second)
        else {
            return None;
        };
        last.tolerance = Some([less, more]);
        Some(taken)
    }

    /// Takes `- 0.25` right behind a value of the same group as the end of a range. Cells of a
    /// table stand further apart, and there a dash is an empty one.
    fn goes_on_to(&mut self, w: &Word, t: &str, rest: &[Word]) -> Option<usize> {
        let next = rest.first().filter(|_| is_between(t))?;
        let to = number(&next.text)?;
        let group = nearest_group(&self.header.groups, next.center());
        let last = self.taken.last_mut()?;
        let fits = last.tolerance.is_none() && last.qual.is_none() && last.brackets.is_none();
        let wide = PHRASE * char_width(w).max(char_width(next));
        let is_close = w.x0 - last.end <= wide && next.x0 - w.x1 <= wide;
        (fits && !last.is_range() && is_close && last.group == group && last.span[0] < to)
            .then(|| last.span[1] = to)
            .map(|()| 1)
    }

    /// Takes a value in brackets as the last one in another unit, or leaves it as one of its own.
    fn in_brackets(&mut self, t: &str) -> bool {
        let Some(last) = self.taken.last_mut().filter(|c| c.brackets.is_none()) else {
            return false;
        };
        let Some(value) = span(t).filter(|_| is_bracketed(t)) else {
            return false;
        };
        let named = self.header.groups.get(last.group);
        let is_pair =
            named.is_some_and(|g| g.brackets.is_some()) || units_of(last.span, value).is_some();
        if is_pair {
            last.brackets = Some(value);
        }
        is_pair
    }

    /// Takes a value with a tolerance, or the tolerance of the last value.
    fn tolerate(&mut self, w: &Word, value: Option<&str>, tol: Option<f64>) -> Option<()> {
        let tol = Some([tol?; 2]);
        if let Some(value) = value {
            let value_of = number(value)?;
            self.push(w, value, [value_of; 2], tol);
        } else {
            let last = self.taken.last_mut().filter(|c| c.tolerance.is_none())?;
            last.tolerance = tol;
        }
        Some(())
    }
}

impl Header {
    /// Whether a word stands under the title of a notes column rather than in one of values.
    fn is_notes(&self, w: &Word) -> bool {
        let x = w.center();
        let values = (self.groups.iter())
            .map(|g| (g.nearest(x).1 - x).abs())
            .fold(f64::INFINITY, f64::min);
        (self.notes.iter()).any(|[from, to]| (from - x).max(x - to) < values)
    }
}

/// Whether a word is the raised mark of a footnote on the one before it.
fn is_raised(before: &Word, w: &Word) -> bool {
    w.size < 0.85 * before.size
        && before.y - w.y > 0.05 * before.size
        && w.x0 - before.x1 < 0.3 * before.size
        && is_reference(&w.text)
}

/// The values of a row in the columns of a group.
fn values<'a>(group: &Group, cells: impl Iterator<Item = &'a Cell>) -> Values {
    let mut out = Values::default();
    // Which cell has given each of the three, and what it was.
    let mut given: [Option<&Cell>; 3] = [None; 3];
    for c in cells {
        let at: &[usize] = match (c.tolerance, c.qual) {
            (Some(_), _) => &[0, 1, 2],
            _ if c.is_range() => &[0, 2],
            (None, Some(Qual::Basic | Qual::Reference)) => &[1],
            (None, Some(Qual::MaxOnly)) => &[2],
            (None, Some(Qual::MinOnly)) => &[0],
            (None, None) => match group.nearest(c.x).0 {
                Col::Min => &[0],
                Col::Nom => &[1],
                Col::Max => &[2],
            },
        };
        if let Some(before) = at.iter().find_map(|k| given[*k]) {
            if c.may_be_note {
                continue;
            }
            // The number of a note can also stand in front of the value.
            let keeps = !before.may_be_note;
            let (kept, left) = if keeps { (before, c) } else { (c, before) };
            out.notes.push(format!(
                "{} and {} stand in one column: {} was read and {} left out",
                before.value(),
                c.value(),
                kept.value(),
                left.value()
            ));
            if keeps {
                continue;
            }
        }
        for k in at {
            given[*k] = Some(c);
        }
        if let Some(other) = c.brackets.filter(|b| units_of(c.span, *b).is_none()) {
            out.notes.push(format!(
                "{} in brackets is not {} in another unit",
                f64::midpoint(other[0], other[1]),
                c.value()
            ));
        }
        match c.qual {
            Some(Qual::Basic) if c.tolerance.is_none() => out.own.qualifier = Qualifier::Basic,
            Some(Qual::Reference) if c.tolerance.is_none() => {
                out.own.qualifier = Qualifier::Reference;
            }
            _ => {}
        }
    }
    let dim = |value: &dyn Fn(&Cell, usize) -> Option<f64>| {
        let [min, nom, max] = [0, 1, 2].map(|k| given[k].and_then(|c| value(c, k)));
        Dim {
            min,
            nom,
            max,
            qualifier: out.own.qualifier,
        }
    };
    let own = dim(&|c, k| {
        let [less, more] = c.tolerance.unwrap_or_default();
        Some([c.span[0] - less, c.value(), c.span[1] + more][k])
    });
    // Limits are in the unit of the value.
    let brackets = dim(&|c, k| {
        let [from, to] = c.brackets.filter(|_| c.tolerance.is_none())?;
        Some([from, f64::midpoint(from, to), to][k])
    });
    (out.own, out.brackets) = (own, brackets);
    out
}
