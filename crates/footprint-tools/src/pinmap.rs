//! Applies a spec's pin map to a family's lead positions.

use std::collections::{BTreeMap, HashSet};

use ecad_model::Diagnostic;

use crate::dim::Pick;
use crate::family::{Raw, Slot, bga_row_index, corners, shape_of};
use crate::package::{APART, Aperture, Body, HoleSlot, Land, LandShape, Lead, Package, Pin, Side};
use crate::plan;
use crate::spec::{
    Corners, CustomPad, Family, LeadJoin, PadJoin, PinMap, Settings, Terminal, ViaGrid, Vias,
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

fn bbox(lands: &[Land]) -> [[f64; 2]; 2] {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for l in lands {
        let b = l.bounds();
        for k in 0..2 {
            lo[k] = lo[k].min(b[0][k]);
            hi[k] = hi[k].max(b[1][k]);
        }
    }
    [lo, hi]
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

/// Builds the pins from the family's positions. `thickness` is that of bottom terminals. The diagnostics
/// are notes for the author of the spec.
///
/// # Errors
/// When the pin map names positions that do not exist or `numbers` has the wrong length.
pub fn apply(
    raw: &Raw,
    map: &PinMap,
    pick: Pick,
    thickness: f64,
    settings: &Settings,
) -> Result<(Vec<Pin>, Vec<Diagnostic>), Error> {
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
    for m in &map.missing {
        let one = Listed::new(std::slice::from_ref(m));
        if !ids.contains(m.as_str()) && !raw.slots.iter().any(|s| one.has(&s.id)) {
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
    let mut slots: Vec<Slot> = Vec::new();
    for (i, s) in present(raw, map) {
        let mut s = s.clone();
        if let Some(n) = map.numbers.get(i) {
            n.trim().clone_into(&mut s.land.number);
        }
        slots.push(s);
    }
    let mut pins: Vec<Pin> = Vec::new();
    let mut notes = Vec::new();
    // Keep separate lands and leads in physical order, even when the group names them in reverse.
    let mut groups = vec![Vec::new(); map.merge.len()];
    for s in &slots {
        if let Some(&(g, _)) = group_of.get(s.id.as_str()) {
            groups[g].push(s);
        }
    }
    for s in &slots {
        let Some(&(g, _)) = group_of.get(s.id.as_str()) else {
            pins.push(Pin {
                id: s.id.clone(),
                lands: vec![s.land.clone()],
                leads: s.lead.iter().cloned().collect(),
            });
            continue;
        };
        let members = std::mem::take(&mut groups[g]);
        let Some(&first) = members.iter().min_by_key(|x| group_of[x.id.as_str()].1) else {
            continue;
        };
        let m = &map.merge[g];
        let number =
            given(m.number.as_deref()).map_or_else(|| first.land.number.clone(), str::to_owned);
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
                let all: Vec<Land> = members.iter().map(|x| x.land.clone()).collect();
                let [lo, hi] = bbox(&all);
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
        let leads: Vec<Lead> = match m.leads {
            LeadJoin::Separate => members.iter().filter_map(|x| x.lead.clone()).collect(),
            LeadJoin::Fused => fuse(&members),
        };
        pins.push(Pin {
            id: first.id.clone(),
            lands,
            leads,
        });
    }
    for p in &mut pins {
        if let Some(n) = map.rename.get(&p.id) {
            for l in &mut p.lands {
                l.number.clone_from(n);
            }
        }
        if let Some(o) = map.overrides.get(&p.id) {
            for l in &mut p.lands {
                if let Some(s) = o.size {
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
                    } else if let (Some(w), Some(usual), None) =
                        (o.lead_width, raw.lead_width, o.size)
                    {
                        // The same side fillets as the other leads.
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
                l.shift(o.offset.unwrap_or_default());
            }
            if o.lead_width.is_some() || o.lead_offset.is_some() {
                let turned = |l: &Lead| {
                    let sign = l.side().map_or(1.0, |s| s.along()[0] + s.along()[1]);
                    let by = o.lead_offset.unwrap_or(0.0) * sign;
                    l.along_width().map_or_else(
                        || l.clone(),
                        |(a, w)| l.with_along_width(a + by, o.lead_width.unwrap_or(w)),
                    )
                };
                p.leads = p.leads.iter().map(turned).collect();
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
        let mut lands = vec![land.clone()];
        if let Some(v) = vias(map.exposed.vias.as_ref(), settings)? {
            lands.extend(thermal_vias(&land, &v)?);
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

/// Plated holes inside the exposed pad, at the given positions or on a grid, sharing its number, without paste.
fn thermal_vias(ep: &Land, v: &ViaGrid) -> Result<Vec<Land>, Error> {
    let via = |x: f64, y: f64| Land {
        number: ep.number.clone(),
        center: [ep.center[0] + x, ep.center[1] + y],
        size: [v.diameter, v.diameter],
        rotation: 0.0,
        shape: LandShape::Circle,
        drill: Some(v.drill),
        slot: None,
        paste: Some(Vec::new()),
        paste_margin: 0.0,
        mask: None,
        mask_margin: None,
        side: None,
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

/// One wide lead spanning the group of row leads on the same side.
fn fuse(members: &[&Slot]) -> Vec<Lead> {
    let leads: Vec<&Lead> = members.iter().filter_map(|m| m.lead.as_ref()).collect();
    let Some(first) = leads.first() else {
        return Vec::new();
    };
    let side = first.side();
    if side.is_none() || leads.iter().any(|l| l.side() != side) {
        return leads.into_iter().cloned().collect();
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in &leads {
        if let Some((a, w)) = l.along_width() {
            lo = lo.min(a - w / 2.0);
            hi = hi.max(a + w / 2.0);
        }
    }
    vec![first.with_along_width(f64::midpoint(lo, hi), hi - lo)]
}

fn custom_pin(
    c: &CustomPad,
    body: &Body,
    pick: Pick,
    thickness: f64,
    settings: &Settings,
) -> Result<Pin, Error> {
    let side = c.terminals.first().map(|t| t.edge);
    let mut land = Land {
        number: c.number.clone(),
        center: c.at,
        size: c.size,
        rotation: c.rotation,
        shape: match (c.shape, c.drill) {
            (Some(s), _) => shape_of(s),
            (None, Some(_)) => LandShape::Circle,
            (None, None) => corners(settings.pads),
        },
        drill: c.drill,
        slot: c.slot_length.map(|length| HoleSlot {
            length,
            rotation: c.slot_rotation,
        }),
        paste: (c.no_paste || c.drill.is_some()).then(Vec::new),
        paste_margin: 0.0,
        mask: None,
        mask_margin: None,
        side,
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
        && land.ring().is_some_and(|ring| ring <= 5e-7)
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
            let b = land.bounds();
            if c.boxes.is_empty() && c.rotation.rem_euclid(90.0) > 1e-9 {
                // A pad that stands at an angle has a lead that does.
                let (sin, cos) = c.rotation.to_radians().sin_cos();
                let [x, y] = c.size.map(|v| v / 2.0);
                let corner =
                    |[u, v]: [f64; 2]| [c.at[0] + u * cos - v * sin, c.at[1] + u * sin + v * cos];
                return Lead::Prism {
                    ring: [[-x, -y], [x, -y], [x, y], [-x, y]].map(corner).to_vec(),
                    z0: 0.0,
                    z1: h,
                };
            }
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
    if c.boxes.len() == 1 && c.metal.is_empty() {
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
    let mut plates = c.metal.clone();
    if plates.is_empty() && margin > 0.0 {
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
        if copper.len() != grown.len() || !grown.iter().all(kept) {
            plates = wide;
        }
    }
    if let Some(plate) = plates.first() {
        let metal = joined(&plates, &c.number)?;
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
            over.iter()
                .map(|o| o.map_or(radius + band, |(d, r)| r + d))
                .collect()
        };
        (land.center, land.size) = place(*plate);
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
