//! Applies a spec's pin map to a family's lead positions.

use std::collections::{BTreeMap, HashSet};

use ecad_model::Diagnostic;

use crate::area;
use crate::dim::Pick;
use crate::family::{Raw, Slot, bga_row_index, corners, shape_of};
use crate::package::{
    APART, Aperture, Body, HoleSlot, LEAST_PASTE, Land, LandShape, Lead, NO_RING, Package, Pin,
    Shape, Side, half_width,
};
use crate::plan;
use crate::spec::{
    Corners, CustomPad, Family, LeadJoin, Merge, PadJoin, PinMap, Settings, Terminal, ViaGrid, Vias,
};
use crate::validate::MAX_PER_PAD;
use crate::{Error, codes};

/// The positions that a `missing` list names, BGA ranges (`C3:F6`) included.
struct Listed<'a> {
    names: HashSet<&'a str>,
    /// The least and the greatest row and column of each range or ball.
    ranges: Vec<[(usize, usize); 2]>,
}

impl<'a> Listed<'a> {
    fn new(list: &'a [String]) -> Self {
        let corners = |m: &String| {
            let (a, b) = m.split_once(':').unwrap_or((m, m));
            let ((ra, ca), (rb, cb)) = (grid(a)?, grid(b)?);
            Some([(ra.min(rb), ca.min(cb)), (ra.max(rb), ca.max(cb))])
        };
        Listed {
            names: list.iter().map(String::as_str).collect(),
            ranges: list.iter().filter_map(corners).collect(),
        }
    }

    fn has(&self, id: &str) -> bool {
        self.names.contains(id)
            || (!self.ranges.is_empty() && grid(id).is_some_and(|at| self.in_range(at)))
    }

    fn in_range(&self, (r, c): (usize, usize)) -> bool {
        (self.ranges.iter())
            .any(|[lo, hi]| (lo.0..=hi.0).contains(&r) && (lo.1..=hi.1).contains(&c))
    }
}

/// How many positions of a grid family a `missing` list takes away.
pub(crate) fn missing_of_grid(family: &Family, list: &[String]) -> usize {
    let (Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. }) = family else {
        return 0;
    };
    let (rows, cols, staggered) = (*rows, *cols, family.is_staggered());
    if list.is_empty() {
        return 0;
    }
    let listed = Listed::new(list);
    let all = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c)));
    all.filter(|(r, c)| !(staggered && (r + c) % 2 == 1))
        .filter(|(r, c)| listed.in_range((*r, c + 1)))
        .count()
}

/// Row and column of a BGA ball name such as `AB12`.
fn grid(id: &str) -> Option<(usize, usize)> {
    let split = id.find(|c: char| c.is_ascii_digit())?;
    let (r, c) = id.split_at(split);
    Some((bga_row_index(r)?, c.parse().ok()?))
}

/// A pad number that a spec gives: a blank one is none.
pub(crate) fn given(number: Option<&str>) -> Option<&str> {
    number.map(str::trim).filter(|n| !n.is_empty())
}

/// The family's positions that the pin map keeps, with their places in the default order.
pub(crate) fn present<'a>(
    raw: &'a Raw,
    map: &'a PinMap,
) -> impl Iterator<Item = (usize, &'a Slot)> {
    let missing = Listed::new(&map.missing);
    raw.slots.iter().enumerate().filter(move |(i, s)| {
        let number = map.numbers.get(*i).map(|n| n.trim());
        !matches!(number, Some("" | "-")) && !missing.has(&s.id)
    })
}

/// The pins of the family's positions, numbered and merged, and notes for the author of the spec.
fn joined_pins(raw: &Raw, map: &PinMap) -> Result<(Vec<Pin>, Vec<Diagnostic>), Error> {
    let ids: HashSet<&str> = raw.slots.iter().map(|s| s.id.as_str()).collect();
    let check = |id: &str, what: &str| {
        if ids.contains(id) {
            Ok(())
        } else {
            Err(Error::Invalid(format!(
                "{what} names position {id:?}, which the package does not have"
            )))
        }
    };
    // Merge groups by their members.
    let mut group_of: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (g, m) in map.merge.iter().enumerate() {
        for (rank, p) in m.pins.iter().enumerate() {
            check(p, "pins.merge")?;
            if group_of.entry(p).or_insert((g, rank)).0 != g {
                return Err(Error::Invalid(format!(
                    "position {p:?} is in two groups of pins.merge"
                )));
            }
        }
    }
    for m in map.missing.iter().filter(|m| !ids.contains(m.as_str())) {
        let one = Listed::new(std::slice::from_ref(m));
        if !raw.slots.iter().any(|s| one.has(&s.id)) {
            check(m, "pins.missing")?;
        }
    }
    for k in map.rename.keys().chain(map.overrides.keys()) {
        check(k, "pins.rename/overrides")?;
    }
    if let Some((id, _)) = map.rename.iter().find(|(_, n)| n.trim().is_empty()) {
        return Err(Error::Invalid(format!(
            "pins.rename gives position {id:?} no number: pins.missing removes a position"
        )));
    }
    for k in &map.no_lead {
        check(k, "pins.no_lead")?;
    }
    if !map.numbers.is_empty() && map.numbers.len() != raw.slots.len() {
        return Err(Error::Invalid(format!(
            "pins.numbers has {} entries for {} positions",
            map.numbers.len(),
            raw.slots.len()
        )));
    }
    let slots: Vec<_> = present(raw, map).collect();
    let mut pins = Vec::with_capacity(slots.len());
    let mut notes = Vec::new();
    // Keep separate lands and leads in physical order, even when the group names them in reverse.
    let mut groups = vec![Vec::new(); map.merge.len()];
    for &(i, s) in &slots {
        if let Some(&(g, _)) = group_of.get(s.id.as_str()) {
            groups[g].push((i, s));
        }
    }
    for (i, s) in slots {
        let Some(&(g, _)) = group_of.get(s.id.as_str()) else {
            let mut land = s.land.clone();
            if let Some(n) = map.numbers.get(i) {
                n.trim().clone_into(&mut land.number);
            }
            pins.push(Pin {
                id: s.id.clone(),
                lands: vec![land],
                leads: vec![s.lead.clone()],
            });
            continue;
        };
        let members = std::mem::take(&mut groups[g]);
        let Some(&(index, first)) = members
            .iter()
            .min_by_key(|(_, x)| group_of[x.id.as_str()].1)
        else {
            continue;
        };
        let m = &map.merge[g];
        let number = given(m.number.as_deref())
            .or_else(|| map.numbers.get(index).map(|n| n.trim()))
            .unwrap_or(&first.land.number)
            .to_owned();
        let members: Vec<_> = members.into_iter().map(|(_, slot)| slot).collect();
        // One pad over them would have one hole, and none of the leads would go through it.
        let through = members.iter().any(|x| x.land.drill.is_some());
        if through && m.pad == PadJoin::Bbox && members.len() > 1 {
            let ids: Vec<&str> = members.iter().map(|x| x.id.as_str()).collect();
            let text = format!(
                "pins {} go through the board: they keep a pad each, under one number",
                ids.join(", ")
            );
            let note = Diagnostic::warning(codes::JOINED_THROUGH, text);
            notes.push(ids.into_iter().fold(note, Diagnostic::about));
        }
        let lands: Vec<Land> = match m.pad {
            PadJoin::Bbox if !through => {
                let [lo, hi] = area::joined(members.iter().map(|x| x.land.bounds()));
                let size = [hi[0] - lo[0], hi[1] - lo[1]];
                vec![Land {
                    number,
                    center: [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])],
                    size,
                    shape: around(&first.land, size),
                    rotation: 0.0,
                    paste: None,
                    ..first.land.clone()
                }]
            }
            PadJoin::Bbox | PadJoin::Separate => (members.iter())
                .map(|x| Land {
                    number: number.clone(),
                    ..x.land.clone()
                })
                .collect(),
        };
        let separate = || members.iter().map(|x| x.lead.clone()).collect();
        let leads = match m.leads {
            LeadJoin::Separate => separate(),
            LeadJoin::Fused => fuse(&members).unwrap_or_else(|| {
                notes.push(kept_apart(&members));
                separate()
            }),
        };
        pins.push(Pin {
            id: first.id.clone(),
            lands,
            leads,
        });
    }
    Ok((pins, notes))
}

/// Builds the pins from the family's positions. `usual` has them at their nominal sizes, for a map that
/// changes the width of a lead. `thickness` is that of bottom terminals. The diagnostics are notes for
/// the author of the spec.
///
/// # Errors
/// When the pin map names positions that do not exist or `numbers` has the wrong length.
pub fn apply(
    raw: &Raw,
    usual: Option<&Raw>,
    map: &PinMap,
    pick: Pick,
    thickness: f64,
    settings: &Settings,
) -> Result<(Vec<Pin>, Vec<Diagnostic>), Error> {
    let (mut pins, mut notes) = joined_pins(raw, map)?;
    let usual = match usual {
        Some(usual) => joined_pins(usual, map)?.0,
        None => Vec::new(),
    };
    for p in &mut pins {
        if let Some(n) = map.rename.get(&p.id) {
            for l in &mut p.lands {
                l.number.clone_from(n);
            }
        }
        if let Some(o) = map.overrides.get(&p.id) {
            let own = usual.iter().find(|u| u.id == p.id);
            let nominal = own.and_then(|u| u.leads.iter().find(|l| l.has_width())?.along_width());
            let lead_width = o.lead_width.filter(|_| nominal.is_some());
            if o.lead_width.is_some() && lead_width.is_none() {
                let why = "its lead has no width along a row";
                notes.push(not_used(&p.id, "lead_width", why));
            }
            if o.land_width.is_some() && p.lands.iter().all(|l| l.side.is_none()) {
                notes.push(not_used(&p.id, "land_width", "its land is in no row"));
            }
            for l in &mut p.lands {
                if let Some(s) = o.size {
                    fits_shape(&p.id, l, s, o.shape.is_some())?;
                    let less = l.size[0].min(l.size[1]) - s[0].min(s[1]);
                    if less > 1e-6 && !draw_in_paste(l, less / 2.0) {
                        let key = format!("pins.overrides.{}.size", p.id);
                        let text = format!(
                            "{key} of {} x {} mm leaves no room for the paste",
                            s[0], s[1]
                        );
                        return Err(Error::field(key, text));
                    }
                    l.size = s;
                }
                let across = match l.side {
                    Some(Side::Left | Side::Right) => Some(1),
                    Some(Side::Top | Side::Bottom) => Some(0),
                    None => None,
                };
                if let Some(k) = across {
                    if let Some(w) = o.land_width {
                        l.size[k] = w;
                    } else if let (Some(w), Some((_, usual)), None) = (lead_width, nominal, o.size)
                    {
                        // The same side fillets as before.
                        l.size[k] += w - usual;
                    }
                }
                if let (Some(by), Some(side)) = (o.lead_offset, l.side) {
                    // Along the row as X or Y, whichever way the numbers run.
                    let a = side.along();
                    l.center = [l.center[0] + by * a[0].abs(), l.center[1] + by * a[1].abs()];
                }
                if let Some(d) = o.offset {
                    l.center = [l.center[0] + d[0], l.center[1] + d[1]];
                }
                if let Some(s) = o.shape {
                    l.shape = shape_of(s);
                }
            }
            for l in &mut p.leads {
                if let Some(by) = o.offset {
                    l.shift(by);
                }
                if (lead_width.is_some() || o.lead_offset.is_some())
                    && let Some((a, w)) = l.along_width()
                {
                    let sign = l.side().map_or(1.0, |s| s.along()[0] + s.along()[1]);
                    let by = o.lead_offset.unwrap_or(0.0) * sign;
                    *l = l.with_along_width(a + by, lead_width.unwrap_or(w));
                }
            }
        }
        if map.no_lead.contains(&p.id) {
            p.leads.clear();
        }
        // Only now have the lands their final sizes.
        for l in &mut p.lands {
            l.shape = l.shape.clone().usual(l.size).round_as(l.size);
        }
    }
    for c in &map.extra {
        pins.push(custom_pin(c, &raw.body, pick, thickness, settings)?);
    }
    if let Some((land, lead)) = &raw.exposed {
        let mut land = land.clone();
        if raw.slots.is_empty() && given(map.exposed.number.as_deref()).is_none() {
            land.number = next_number(&map.extra);
        }
        let mut lands = vec![land];
        if let Some(v) = vias(map.exposed.vias.as_ref(), settings)? {
            let vias = thermal_vias(&lands[0], &v)?;
            notes.extend(stray_vias(&lands[0], &v));
            lands.extend(vias);
        }
        pins.push(Pin {
            id: "EP".into(),
            lands,
            leads: vec![lead.clone()],
        });
    }
    for l in pins.iter_mut().flat_map(|p| &mut p.lands) {
        own_paste(l, settings.paste);
    }
    Ok((pins, notes))
}

/// A note on a key of an override that changes nothing.
fn not_used(id: &str, key: &str, why: &str) -> Diagnostic {
    let key = format!("pins.overrides.{id}.{key}");
    Diagnostic::warning(codes::UNUSED_KEY, format!("{key} is not used: {why}")).about(key)
}

/// A note on leads that were to be one and are not.
fn kept_apart(members: &[&Slot]) -> Diagnostic {
    let ids: Vec<&str> = members.iter().map(|x| x.id.as_str()).collect();
    let text = format!(
        "pins {} keep a lead each: only flat leads of one form on one side of the body are made one",
        ids.join(", ")
    );
    let note = Diagnostic::warning(codes::LEADS_APART, text);
    ids.into_iter().fold(note, Diagnostic::about)
}

/// Whether a land takes another `size`: a ring has to stay one around its hole, and an outline of its own
/// has no other. `reshaped` when it also gets another shape.
fn fits_shape(id: &str, land: &Land, size: [f64; 2], reshaped: bool) -> Result<(), Error> {
    let key = format!("pins.overrides.{id}.size");
    let [x, y] = size;
    let message = match &land.shape {
        LandShape::Ring(hole) if x.min(y) <= hole + 2.0 * NO_RING => {
            format!("{key} of {x} x {y} mm leaves no copper around the hole of {hole} mm")
        }
        LandShape::Ring(_) if !reshaped && (x - y).abs() > 1e-6 => {
            format!("{key} of {x} x {y} mm is for a ring, which is as wide as it is long")
        }
        LandShape::Polygon(_) if !reshaped => {
            format!("{key} is for a land whose outline goes around holes: it has no other size")
        }
        _ => return Ok(()),
    };
    Err(Error::field(key, message))
}

/// Keeps the parts of the paste on a round land as far from its edge when that moves in by `by`. Whether
/// enough of them is left.
fn draw_in_paste(land: &mut Land, by: f64) -> bool {
    if !matches!(land.shape, LandShape::Ring(_) | LandShape::Circle) {
        return true;
    }
    let radius = |p: &[f64; 2]| p[0].hypot(p[1]);
    for part in land.paste.iter_mut().flatten() {
        let LandShape::Polygon(outline) = &part.shape else {
            continue;
        };
        let [x, y] = part.center;
        let about: plan::Ring = outline.iter().map(|p| [p[0] + x, p[1] + y]).collect();
        let (from, to) = (about.iter().map(radius))
            .fold((f64::INFINITY, 0.0_f64), |(a, b), r| (a.min(r), b.max(r)));
        let to = to - by;
        // As much as a ring of paste has at least.
        if to - from < LEAST_PASTE {
            return false;
        }
        let edge = plan::circle([0.0; 2], to, 96);
        let Some(left) = plan::common(&about, &edge).into_iter().next() else {
            return false;
        };
        let middle = f64::midpoint(from, to) / radius(&part.center);
        let at = [x * middle, y * middle];
        // A square about there that is within the part.
        let next = left.iter().cycle().skip(1);
        let free = (left.iter().zip(next))
            .map(|(a, b)| from_line(at, *a, *b))
            .fold(f64::INFINITY, f64::min);
        part.center = at;
        part.size = [0.9 * std::f64::consts::SQRT_2 * free; 2];
        part.shape =
            LandShape::Polygon(left.iter().map(|p| [p[0] - at[0], p[1] - at[1]]).collect());
    }
    true
}

/// How far a point is from the line between two others.
fn from_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = u[0] * u[0] + u[1] * u[1];
    let k = if long > 0.0 {
        ((u[0] * v[0] + u[1] * v[1]) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (v[0] - k * u[0]).hypot(v[1] - k * u[1])
}

/// What the keys of `own`, the pin map as the spec has it, name that its author may not have meant:
/// positions without a pad, and the number of another pad than the one that changes. `map` is the one
/// with what the built-in outline adds.
pub(crate) fn misnamed(raw: &Raw, map: &PinMap, own: &PinMap) -> Vec<Diagnostic> {
    // The printed number of each position that is there.
    let pads: BTreeMap<&str, &str> = (present(raw, map))
        .map(|(i, s)| {
            (
                s.id.as_str(),
                map.numbers.get(i).map_or(s.id.as_str(), |n| n.trim()),
            )
        })
        .collect();
    let first = |m: &Merge| {
        (m.pins.iter())
            .find(|p| pads.contains_key(p.as_str()))
            .cloned()
    };
    let joined = |id: &str| {
        let group = map.merge.iter().find(|m| m.pins.iter().any(|p| p == id));
        group.and_then(first).filter(|f| f != id)
    };
    let mut keys: Vec<(String, &str, bool)> = Vec::new();
    keys.extend(
        own.rename
            .keys()
            .map(|k| (format!("pins.rename.{k}"), k.as_str(), true)),
    );
    keys.extend(
        own.overrides
            .keys()
            .map(|k| (format!("pins.overrides.{k}"), k.as_str(), true)),
    );
    keys.extend(
        own.no_lead
            .iter()
            .map(|k| ("pins.no_lead".to_owned(), k.as_str(), true)),
    );
    for (i, m) in own.merge.iter().enumerate() {
        keys.extend((m.pins.iter()).map(|k| (format!("pins.merge[{i}].pins"), k.as_str(), false)));
    }
    let mut notes = Vec::new();
    for (path, id, of_pin) in keys {
        let other = pads.iter().find(|(at, pad)| **at != id && **pad == id);
        let meant = other.map_or_else(String::new, |(at, _)| {
            format!(", and the pad with the number {id} is position {at}")
        });
        let (code, text) = match (pads.get(id), joined(id).filter(|_| of_pin)) {
            (None, _) => (
                codes::NO_POSITION,
                format!("{path} has no effect: position {id} has no pad{meant}"),
            ),
            (Some(_), Some(first)) => (
                codes::NO_POSITION,
                format!("{path} has no effect: position {id} is joined into {first}{meant}"),
            ),
            (Some(pad), None) if other.is_some() && *pad != id => (
                codes::OTHER_NUMBER,
                format!("{path} is for position {id}, whose pad has the number {pad}{meant}"),
            ),
            _ => continue,
        };
        notes.push(Diagnostic::warning(code, text).about(path));
    }
    notes
}

/// How many pairs of overlapping pads a note names.
const NAMED: usize = 10;

/// A note on the pads of different numbers whose copper meets. A pad without a number belongs to no
/// net.
pub(crate) fn overlaps(package: &Package) -> Option<Diagnostic> {
    let mut lands: Vec<(usize, &Land, [[f64; 2]; 2])> = (package.lands().enumerate())
        .filter(|(_, l)| !l.number.trim().is_empty())
        .map(|(i, l)| (i, l, l.bounds()))
        .collect();
    // From the left to the right, so that each is compared with those above and below it only.
    lands.sort_by(|(.., a), (.., b)| a[0][0].total_cmp(&b[0][0]));
    let mut pairs = BTreeMap::new();
    for (k, (i, a, [_, hi])) in lands.iter().enumerate() {
        let near = lands[k + 1..].iter();
        for (j, b, _) in near.take_while(|(.., b)| b[0][0] <= hi[0] + APART) {
            if a.number != b.number && a.meets(b) {
                let (i, a, j, b) = if i < j { (i, a, j, b) } else { (j, b, i, a) };
                let names = (a.number.as_str(), b.number.as_str());
                let first = pairs.entry(names).or_insert((*i, *j));
                *first = (*first).min((*i, *j));
            }
        }
    }
    let mut named: Vec<_> = pairs.into_iter().map(|(names, at)| (at, names)).collect();
    named.sort_unstable();
    let text: Vec<String> = (named.iter().take(NAMED))
        .map(|(_, (a, b))| format!("{a} and {b}"))
        .collect();
    let more = match named.len() {
        0 => return None,
        n if n > NAMED => format!(", and {} more", n - NAMED),
        _ => String::new(),
    };
    let text = format!("pads overlap: {}{more}", text.join(", "));
    // Each number once, in the order of the sentence.
    let mut numbers: Vec<&str> = Vec::new();
    for number in named.iter().take(NAMED).flat_map(|(_, (a, b))| [*a, *b]) {
        if !numbers.contains(&number) {
            numbers.push(number);
        }
    }
    let note = Diagnostic::warning(codes::PADS_OVERLAP, text);
    Some(numbers.into_iter().fold(note, Diagnostic::about))
}

/// The shape of a land of `size` around lands like `one`. Round ones of one row join into an oval;
/// around several rows that would leave out the lands at its corners, so there it is a rectangle
/// whose corners are as round as they are.
fn around(one: &Land, size: [f64; 2]) -> LandShape {
    let round = matches!(one.shape, LandShape::Circle | LandShape::Oval);
    let [own, short] = [one.size, size].map(|s| s[0].min(s[1]));
    if round && short > own + 1e-6 {
        LandShape::RoundRect(own / 2.0 / short)
    } else {
        one.shape.clone()
    }
}

/// The number after those of a custom package's pads: one past the highest, or past their count
/// when none is a number.
fn next_number(pads: &[CustomPad]) -> String {
    let highest = pads.iter().filter_map(|p| p.number.parse::<u32>().ok());
    let last = highest.max().map_or(pads.len() as u64, u64::from);
    (last + 1).to_string()
}

/// Gives a rectangular land a paste opening of its own when the corners asked for differ from
/// the land's.
fn own_paste(l: &mut Land, paste: Corners) {
    let differs = matches!(
        (&l.shape, paste),
        (LandShape::Rect, Corners::Rounded) | (LandShape::RoundRect(_), Corners::Square)
    );
    if differs && l.paste.is_none() && l.drill.is_none() {
        let size = l.size.map(|v| v + 2.0 * l.paste_margin);
        l.paste = Some(vec![Aperture {
            center: [0.0, 0.0],
            size,
            shape: corners(paste).usual(size),
        }]);
    }
}

/// The thermal vias to place: the spec's as the settings change them.
fn vias(own: Option<&ViaGrid>, settings: &Settings) -> Result<Option<ViaGrid>, Error> {
    let mut v = match (settings.vias, own) {
        (Vias::Never, _) | (Vias::Package, None) => return Ok(None),
        (_, Some(v)) => v.clone(),
        (Vias::Always, None) => ViaGrid {
            drill: 0.3,
            diameter: 0.6,
            pitch: 1.1,
            positions: Vec::new(),
        },
    };
    let ring = v.diameter - v.drill;
    v.drill = settings.via_drill.unwrap_or(v.drill);
    v.diameter = settings.via_diameter.unwrap_or(v.drill + ring);
    crate::validate::thermal_via(v.drill, v.diameter)?;
    Ok(Some(v))
}

/// A note on the vias whose hole is not within the exposed pad.
fn stray_vias(ep: &Land, v: &ViaGrid) -> Option<Diagnostic> {
    let out = |p: &[f64; 2]| (0..2).any(|k| p[k].abs() + v.drill / 2.0 > ep.size[k] / 2.0 + 1e-6);
    let stray: Vec<String> = (v.positions.iter().enumerate())
        .filter(|(_, p)| out(p))
        .map(|(i, _)| format!("pins.exposed.vias.positions[{i}]"))
        .collect();
    if stray.is_empty() {
        return None;
    }
    let [x, y] = ep.size;
    let text = format!(
        "{} of {} thermal vias are not within the exposed pad of {x} x {y} mm: their positions count from \
         its centre",
        stray.len(),
        v.positions.len()
    );
    let note = Diagnostic::warning(codes::VIA_OUTSIDE, text);
    Some(stray.into_iter().fold(note, Diagnostic::about))
}

/// Plated holes inside the exposed pad, at the given positions or on a grid, sharing its number, without paste.
fn thermal_vias(ep: &Land, v: &ViaGrid) -> Result<Vec<Land>, Error> {
    let via = |x: f64, y: f64| Land {
        drill: Some(v.drill),
        paste: Some(Vec::new()),
        ..Land::new(
            &ep.number,
            [ep.center[0] + x, ep.center[1] + y],
            [v.diameter; 2],
            LandShape::Circle,
        )
    };
    if !v.positions.is_empty() {
        return Ok(v.positions.iter().map(|p| via(p[0], p[1])).collect());
    }
    if v.pitch <= 0.0 {
        return Err(Error::Invalid(
            "pins.exposed.vias needs a pitch above 0 or positions".into(),
        ));
    }
    let [nx, ny] = grid_in(ep.size, [v.diameter; 2], [v.pitch; 2]).ok_or_else(|| {
        Error::Invalid(format!(
            "a via pitch of {} mm gives more than {MAX_PER_PAD} vias",
            v.pitch
        ))
    })?;
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let x = (i as f64 - (nx as f64 - 1.0) / 2.0) * v.pitch;
            let y = (j as f64 - (ny as f64 - 1.0) / 2.0) * v.pitch;
            out.push(via(x, y));
        }
    }
    Ok(out)
}

/// How many items of `size` fit in `area` at `pitch`, at least one each way; `None` for more than
/// a pad may have.
pub(crate) fn grid_in(area: [f64; 2], size: [f64; 2], pitch: [f64; 2]) -> Option<[usize; 2]> {
    // The hair is for a grid that fits exactly: 2.4 / 0.8 is a little under 3.
    let [x, y] = [0, 1].map(|k| (((area[k] - size[k]) / pitch[k] + 1e-6).floor() + 1.0).max(1.0));
    // Compared before the conversion: a pitch near zero gives a number no integer holds.
    (x * y <= MAX_PER_PAD as f64).then_some([x as usize, y as usize])
}

/// One wide lead over the group of row leads, unless they are of different sides or forms or have no
/// width to change.
fn fuse(members: &[&Slot]) -> Option<Vec<Lead>> {
    let leads: Vec<&Lead> = members.iter().map(|m| &m.lead).collect();
    let (first, others) = leads.split_first()?;
    if others.is_empty() {
        return Some(vec![(*first).clone()]);
    }
    let side = first.side()?;
    let mut spans = Vec::new();
    for lead in leads
        .iter()
        .filter(|l| l.has_width() && l.side() == Some(side))
    {
        let (at, wide) = lead.along_width()?;
        spans.push(([at - wide / 2.0, at + wide / 2.0], *lead));
    }
    if spans.len() < leads.len() {
        return None;
    }
    spans.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let lo = spans.first()?.0[0];
    let hi = spans.iter().fold(lo, |m, s| m.max(s.0[1]));
    let mut whole = first.with_along_width(f64::midpoint(lo, hi), hi - lo);
    if let Lead::Formed { shapes, .. } = &mut whole
        && !shapes.iter().all(|s| matches!(s, Shape::Rod { .. }))
    {
        *shapes = bridged(side, &spans)?;
    }
    Some(vec![whole])
}

/// The metal of leads that are more than strips, such as terminals with half holes: all of it where it
/// was, as the body has recesses for it, and joined between their sides. `spans` are the two sides of
/// each, in order.
fn bridged(side: Side, spans: &[([f64; 2], &Lead)]) -> Option<Vec<Shape>> {
    let way = side.along();
    let mut layers: Vec<Vec<([f64; 2], &Shape)>> = Vec::new();
    for (span, lead) in spans {
        let Lead::Formed { shapes, .. } = lead else {
            return None;
        };
        layers.resize(layers.len().max(shapes.len()), Vec::new());
        for (layer, shape) in layers.iter_mut().zip(shapes) {
            layer.push((*span, shape));
        }
    }
    let mut out = Vec::new();
    for layer in layers {
        let mut rings: Vec<plan::Ring> = Vec::new();
        let mut level = None;
        for ([from, to], shape) in &layer {
            // Only what is as wide as its terminal goes on to the next one.
            if let Shape::Prism { ring, z0, z1 } = shape
                && half_width(ring, way, f64::midpoint(*from, *to)) > (to - from) / 2.0 - 1e-6
                && (level.get_or_insert([*z0, *z1]).iter().zip([z0, z1]))
                    .all(|(a, b)| (a - b).abs() < 1e-9)
            {
                rings.push(ring.clone());
            }
        }
        let (Some([z0, z1]), true) = (level, rings.len() == layer.len()) else {
            out.extend(layer.into_iter().map(|(_, shape)| shape.clone()));
            continue;
        };
        let deep = |ring: &plan::Ring| {
            let o = side.out();
            let all = ring.iter().map(|p| p[0] * o[0] + p[1] * o[1]);
            all.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                [a.min(v), b.max(v)]
            })
        };
        let mut all = rings.clone();
        for (two, ring) in layer.windows(2).zip(rings.windows(2)) {
            let (from, to) = (two[0].0[1], two[1].0[0]);
            let [[a, b], [c, d]] = [deep(&ring[0]), deep(&ring[1])];
            let (near, far) = (a.max(c), b.min(d));
            if to > from && far > near {
                all.push(side.ring([[near, from], [far, from], [far, to], [near, to]]));
            }
        }
        let outlines = plan::union(&all).into_iter();
        out.extend(outlines.filter_map(|shape| {
            let ring = shape.into_iter().next()?;
            Some(Shape::Prism { ring, z0, z1 })
        }));
    }
    Some(out)
}

fn custom_pin(
    c: &CustomPad,
    body: &Body,
    pick: Pick,
    thickness: f64,
    settings: &Settings,
) -> Result<Pin, Error> {
    let side = c.terminals.first().map(|t| t.edge);
    let shape = match (c.shape, c.drill) {
        (Some(s), _) => shape_of(s),
        (None, Some(_)) => LandShape::Circle,
        (None, None) => corners(settings.pads),
    };
    let mut land = Land {
        rotation: c.rotation,
        drill: c.drill,
        slot: c.slot_length.map(|length| HoleSlot {
            length,
            rotation: c.slot_rotation,
        }),
        paste: (c.no_paste || c.drill.is_some()).then(Vec::new),
        side,
        ..Land::new(&c.number, c.at, c.size, shape)
    };
    if !c.metal.is_empty() && c.boxes.is_empty() {
        return Err(Error::Invalid(format!(
            "pad {} gives metal but no boxes for the mask opening",
            c.number
        )));
    }
    if let Some(first) = c.boxes.first() {
        free_form(&mut land, c, *first, settings)?;
    }
    if land.size.iter().any(|v| *v <= 0.0) {
        return Err(Error::Invalid(format!("pad {} has no size", c.number)));
    }
    if let (LandShape::RoundRect(k), Some(r)) = (&mut land.shape, c.radius) {
        *k = (r / land.size[0].min(land.size[1])).clamp(0.0, 0.5);
    }
    if let Some(m) = c.mask_defined.filter(|_| land.mask.is_none()) {
        // The land given is the mask opening: grow the copper, and pull mask and paste back.
        // A free-form land was grown before its corners were rounded.
        if !matches!(land.shape, LandShape::Polygon(_)) {
            land.size = land.size.map(|v| v + 2.0 * m);
        }
        land.mask_margin = Some(-m);
        land.paste_margin = -m;
    }
    if c.slot_length.is_some() && c.drill.is_none() {
        return Err(Error::Invalid(format!(
            "pad {} gives slot_length but no drill, the width of the slot",
            c.number
        )));
    }
    if c.radius.is_none() {
        land.shape = land.shape.usual(land.size);
    }
    land.shape = land.shape.round_as(land.size);
    if let Some(d) = land.drill
        && land.ring().is_some_and(|ring| ring <= NO_RING)
    {
        let [x, y] = land.ring_size();
        return Err(Error::Invalid(match c.slot_length {
            Some(l) => format!(
                "the slot of {d} x {l} mm of pad {} leaves no ring in a land of {x} x {y} mm",
                c.number
            ),
            None => format!(
                "the {d} mm hole of pad {} leaves no ring in a land {} mm wide",
                c.number,
                x.min(y)
            ),
        }));
    }
    let mut leads: Vec<Lead> = c
        .lead_height
        .map(|h| {
            if c.boxes.is_empty() && c.rotation.rem_euclid(90.0) > 1e-9 {
                // A pad that stands at an angle has a lead that does.
                let (sin, cos) = c.rotation.to_radians().sin_cos();
                let [x, y] = land.size.map(|v| v / 2.0);
                let corner =
                    |[u, v]: [f64; 2]| [c.at[0] + u * cos - v * sin, c.at[1] + u * sin + v * cos];
                return Lead::Prism {
                    ring: [[-x, -y], [x, -y], [x, y], [-x, y]].map(corner).to_vec(),
                    z0: 0.0,
                    z1: h,
                };
            }
            let b = land.bounds();
            Lead::Box {
                min: [b[0][0], b[0][1], 0.0],
                max: [b[1][0], b[1][1], h],
            }
        })
        .into_iter()
        .collect();
    let bars: Vec<plan::Ring> = c.terminals.iter().map(|t| bar(t, body, pick)).collect();
    leads.extend(plan::union(&bars).into_iter().filter_map(|shape| {
        Some(Lead::Prism {
            ring: shape.into_iter().next()?,
            z0: 0.0,
            z1: thickness,
        })
    }));
    Ok(Pin {
        id: c.number.clone(),
        lands: vec![land],
        leads,
    })
}

/// The single outline of a union of boxes.
fn joined(boxes: &[[f64; 4]], number: &str) -> Result<plan::Ring, Error> {
    let rings: Vec<plan::Ring> = boxes.iter().map(|b| plan::rect(*b)).collect();
    let shapes = plan::union(&rings);
    let [shape] = shapes.as_slice() else {
        return Err(Error::Invalid(format!(
            "the boxes of pad {number} are not joined"
        )));
    };
    let [ring] = shape.as_slice() else {
        return Err(Error::Invalid(format!(
            "the boxes of pad {number} enclose a hole"
        )));
    };
    // Snapping and removing straight edges can erase an outline even when its first box has size.
    if crate::solid::signed_area(ring) <= 0.0 {
        return Err(Error::Invalid(format!(
            "the boxes of pad {number} leave no area on the nanometre grid"
        )));
    }
    Ok(ring.clone())
}

/// Makes `land` the union of the pad's boxes, centred on the first one.
fn free_form(
    land: &mut Land,
    c: &CustomPad,
    first: [f64; 4],
    settings: &Settings,
) -> Result<(), Error> {
    let place = |b: [f64; 4]| {
        (
            [f64::midpoint(b[0], b[2]), f64::midpoint(b[1], b[3])],
            [(b[2] - b[0]).abs(), (b[3] - b[1]).abs()],
        )
    };
    let (center, size) = place(first);
    (land.center, land.size, land.rotation) = (center, size, 0.0);
    if c.boxes.len() == 1 && c.metal.is_empty() && c.corner_radii.is_empty() {
        // A box replaces the drill's default circle and any explicit shape, like a union of boxes.
        land.shape = corners(settings.pads);
        return Ok(());
    }
    let ring = joined(&c.boxes, &c.number)?;
    let radius = c.radius.unwrap_or_else(|| {
        let narrow = c
            .boxes
            .iter()
            .map(|b| (b[2] - b[0]).abs().min((b[3] - b[1]).abs()))
            .fold(f64::INFINITY, f64::min);
        (0.25 * narrow).min(0.25)
    });
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    // The radius at each corner of the opening.
    let radii: Vec<f64> = ring
        .iter()
        .map(|p| {
            c.corner_radii
                .iter()
                .find(|r| near([r[0], r[1]], *p) < 1e-3)
                .map_or(radius, |r| r[2])
        })
        .collect();
    let about = |center: [f64; 2], ring: &[[f64; 2]], radii: &[f64], corners| {
        let ring = match corners {
            Corners::Square => ring.to_vec(),
            Corners::Rounded => plan::round(ring, radii),
        };
        LandShape::Polygon(
            ring.into_iter()
                .map(|p| [p[0] - center[0], p[1] - center[1]])
                .collect(),
        )
    };
    let opening = |corners| about(center, &ring, &radii, corners);
    // Growing moves every corner by the margin and keeps the radii, unless it closes a slit: then
    // the copper is another shape than the opening.
    let margin = c.mask_defined.unwrap_or(0.0);
    let grown = plan::grow(&ring, margin);
    let separate = if let Some(&first) = c.metal.first() {
        Some((first, joined(&c.metal, &c.number)?))
    } else if margin > 0.0 {
        let wide: Vec<[f64; 4]> = (c.boxes.iter())
            .map(|b| {
                [
                    b[0].min(b[2]) - margin,
                    b[1].min(b[3]) - margin,
                    b[0].max(b[2]) + margin,
                    b[1].max(b[3]) + margin,
                ]
            })
            .collect();
        let copper = joined(&wide, &c.number).map_err(|_| {
            Error::Invalid(format!(
                "the copper of pad {} closes around a hole: a smaller mask_defined, or metal",
                c.number
            ))
        })?;
        let kept = |p: &[f64; 2]| copper.iter().any(|q| near(*p, *q) < 1e-5);
        (copper.len() != grown.len() || !grown.iter().all(kept)).then_some((wide[0], copper))
    } else {
        None
    };
    if let Some((plate, metal)) = separate {
        let metal_radii: Vec<f64> = if c.metal.is_empty() {
            // Grown by the margin: a corner of the opening keeps its radius.
            let moved = |p: &[f64; 2]| {
                ring.iter()
                    .zip(&radii)
                    .find(|(q, _)| (near(*p, **q) - margin).abs() < 1e-3)
                    .map_or(radius, |(_, r)| *r)
            };
            metal.iter().map(moved).collect()
        } else {
            // A corner over one of the opening's keeps an even band around it.
            let over: Vec<Option<(f64, f64)>> = metal
                .iter()
                .map(|p| {
                    ring.iter()
                        .zip(&radii)
                        .map(|(q, r)| (near(*p, *q), *r))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .filter(|(d, _)| *d < 0.15)
                })
                .collect();
            let band = over.iter().flatten().map(|o| o.0).fold(0.0, f64::max);
            over.iter()
                .map(|o| o.map_or(radius + band, |(d, r)| r + d))
                .collect()
        };
        (land.center, land.size) = place(plate);
        land.shape = about(land.center, &metal, &metal_radii, settings.pads);
        let aperture = |corners| Aperture {
            center: [center[0] - land.center[0], center[1] - land.center[1]],
            size,
            shape: opening(corners),
        };
        land.mask = Some(aperture(settings.pads));
        if land.paste.is_none() {
            land.paste = Some(vec![aperture(settings.paste)]);
        }
        return Ok(());
    }
    land.shape = about(center, &grown, &radii, settings.pads);
    if settings.paste != settings.pads && land.paste.is_none() {
        land.paste = Some(vec![Aperture {
            center: [0.0, 0.0],
            size,
            shape: opening(settings.paste),
        }]);
    }
    Ok(())
}

/// The plan outline of a terminal, reaching a hair past the body edge so it shows there.
fn bar(t: &Terminal, body: &Body, pick: Pick) -> plan::Ring {
    let edge = match t.edge {
        Side::Left | Side::Right => body.x,
        Side::Top | Side::Bottom => body.y,
    } / 2.0;
    let (o, a) = (t.edge.out(), t.edge.along());
    // `at` is a coordinate; `along` may run against its axis.
    let along = t.at * (a[0] + a[1]);
    let half = t.width.pick(pick) / 2.0;
    let outer = if t.setback > 0.0 {
        edge - t.setback
    } else {
        edge + 0.005
    };
    let inner = edge - t.length.pick(pick);
    let at = |s: f64, k: f64| {
        [
            body.at[0] + o[0] * s + a[0] * (along + k * half),
            body.at[1] + o[1] * s + a[1] * (along + k * half),
        ]
    };
    let corners = [
        at(inner, 1.0),
        at(inner, -1.0),
        at(outer, -1.0),
        at(outer, 1.0),
    ];
    let mut ring = Vec::new();
    for (i, c) in corners.iter().enumerate() {
        let r = if i < 2 { t.radius.min(half) } else { 0.0 };
        plan::corner(&mut ring, corners[(i + 3) % 4], *c, corners[(i + 1) % 4], r);
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bga_ranges() {
        let list = vec!["C3:D4".to_owned(), "A1".to_owned()];
        assert!(Listed::new(&list).has("A1"));
        assert!(Listed::new(&list).has("C3"));
        assert!(Listed::new(&list).has("D4"));
        assert!(!Listed::new(&list).has("E4"));
        assert!(!Listed::new(&list).has("C5"));
    }
}
