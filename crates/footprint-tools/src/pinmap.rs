//! Applies a spec's pin map to a family's lead positions.

use std::collections::{BTreeMap, HashSet};

use crate::Error;
use crate::family::{Raw, Slot, bga_row_index, shape_of};
use crate::package::{Land, LandShape, Lead, Pin, Side};
use crate::spec::{CustomPad, LeadJoin, PadJoin, PinMap};

/// Whether `id` is listed in `missing`, BGA ranges (`C3:F6`) included.
fn listed(list: &[String], id: &str) -> bool {
    list.iter().any(|m| {
        if m == id {
            return true;
        }
        let Some((a, b)) = m.split_once(':') else {
            return false;
        };
        let (Some((ra, ca)), Some((rb, cb)), Some((r, c))) = (grid(a), grid(b), grid(id)) else {
            return false;
        };
        (ra.min(rb)..=ra.max(rb)).contains(&r) && (ca.min(cb)..=ca.max(cb)).contains(&c)
    })
}

/// Row and column of a BGA ball name such as `AB12`.
fn grid(id: &str) -> Option<(usize, usize)> {
    let split = id.find(|c: char| c.is_ascii_digit())?;
    let (r, c) = id.split_at(split);
    Some((bga_row_index(r)?, c.parse().ok()?))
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

/// Builds the pins from the family's positions.
///
/// # Errors
/// When the pin map names positions that do not exist or `numbers` has the wrong length.
pub fn apply(raw: &Raw, map: &PinMap) -> Result<Vec<Pin>, Error> {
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
    for m in &map.merge {
        for p in &m.pins {
            check(p, "pins.merge")?;
        }
    }
    for k in map.rename.keys().chain(map.overrides.keys()) {
        check(k, "pins.rename/overrides")?;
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
    for (i, s) in raw.slots.iter().enumerate() {
        let mut s = s.clone();
        if let Some(n) = map.numbers.get(i) {
            let n = n.trim();
            if n.is_empty() || n == "-" {
                continue;
            }
            n.clone_into(&mut s.land.number);
        }
        if listed(&map.missing, &s.id) {
            continue;
        }
        slots.push(s);
    }
    // Merge groups, keyed by their first member.
    let mut group_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (g, m) in map.merge.iter().enumerate() {
        for p in &m.pins {
            group_of.insert(p.as_str(), g);
        }
    }
    let mut pins: Vec<Pin> = Vec::new();
    let mut done: HashSet<usize> = HashSet::new();
    for s in &slots {
        let Some(&g) = group_of.get(s.id.as_str()) else {
            pins.push(Pin {
                id: s.id.clone(),
                lands: vec![s.land.clone()],
                leads: s.lead.iter().cloned().collect(),
            });
            continue;
        };
        if !done.insert(g) {
            continue;
        }
        let m = &map.merge[g];
        let members: Vec<&Slot> = slots.iter().filter(|x| m.pins.contains(&x.id)).collect();
        let number = m
            .number
            .clone()
            .unwrap_or_else(|| members[0].land.number.clone());
        let lands: Vec<Land> = match m.pad {
            PadJoin::Separate => members
                .iter()
                .map(|x| Land {
                    number: number.clone(),
                    ..x.land.clone()
                })
                .collect(),
            PadJoin::Bbox => {
                let all: Vec<Land> = members.iter().map(|x| x.land.clone()).collect();
                let [lo, hi] = bbox(&all);
                vec![Land {
                    number: number.clone(),
                    center: [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])],
                    size: [hi[0] - lo[0], hi[1] - lo[1]],
                    rotation: 0.0,
                    paste: None,
                    ..members[0].land.clone()
                }]
            }
        };
        let leads: Vec<Lead> = match m.leads {
            LeadJoin::Separate => members.iter().filter_map(|x| x.lead.clone()).collect(),
            LeadJoin::Fused => fuse(&members),
        };
        pins.push(Pin {
            id: members[0].id.clone(),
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
                if let Some(w) = o.land_width {
                    match l.side {
                        Some(Side::Left | Side::Right) => l.size[1] = w,
                        Some(Side::Top | Side::Bottom) => l.size[0] = w,
                        None => {}
                    }
                }
                if let Some(d) = o.offset {
                    l.center = [l.center[0] + d[0], l.center[1] + d[1]];
                }
                if let Some(s) = o.shape {
                    l.shape = shape_of(s);
                }
            }
            if let Some(w) = o.lead_width {
                p.leads = p
                    .leads
                    .iter()
                    .map(|l| {
                        l.along_width()
                            .map_or_else(|| l.clone(), |(a, _)| l.with_along_width(a, w))
                    })
                    .collect();
            }
        }
        if map.no_lead.contains(&p.id) {
            p.leads.clear();
        }
    }
    for c in &map.extra {
        pins.push(custom_pin(c));
    }
    if let Some((land, lead)) = &raw.exposed {
        let mut lands = vec![land.clone()];
        if let Some(v) = map.exposed.vias {
            lands.extend(thermal_vias(land, v));
        }
        pins.push(Pin {
            id: "EP".into(),
            lands,
            leads: vec![lead.clone()],
        });
    }
    Ok(pins)
}

/// Plated holes on a grid inside the exposed pad, sharing its number, without paste.
fn thermal_vias(ep: &Land, v: crate::spec::ViaGrid) -> Vec<Land> {
    if v.pitch <= 0.0 || v.diameter <= 0.0 {
        return Vec::new();
    }
    let count = |w: f64| (((w - v.diameter) / v.pitch).floor() as i64 + 1).max(1) as usize;
    let (nx, ny) = (count(ep.size[0]), count(ep.size[1]));
    let mut out = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let x = (i as f64 - (nx as f64 - 1.0) / 2.0) * v.pitch;
            let y = (j as f64 - (ny as f64 - 1.0) / 2.0) * v.pitch;
            out.push(Land {
                number: ep.number.clone(),
                center: [ep.center[0] + x, ep.center[1] + y],
                size: [v.diameter, v.diameter],
                rotation: 0.0,
                shape: LandShape::Circle,
                drill: Some(v.drill),
                paste: Some(Vec::new()),
                paste_margin: 0.0,
                side: None,
            });
        }
    }
    out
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

fn custom_pin(c: &CustomPad) -> Pin {
    let land = Land {
        number: c.number.clone(),
        center: c.at,
        size: c.size,
        rotation: c.rotation,
        shape: c.shape.map_or(
            if c.drill.is_some() {
                LandShape::Circle
            } else {
                LandShape::Rect
            },
            shape_of,
        ),
        drill: c.drill,
        paste: (c.no_paste || c.drill.is_some()).then(Vec::new),
        paste_margin: 0.0,
        side: None,
    };
    let leads = c
        .lead_height
        .map(|h| {
            let b = land.bounds();
            Lead::Box {
                min: [b[0][0], b[0][1], 0.0],
                max: [b[1][0], b[1][1], h],
            }
        })
        .into_iter()
        .collect();
    Pin {
        id: c.number.clone(),
        lands: vec![land],
        leads,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bga_ranges() {
        let list = vec!["C3:D4".to_owned(), "A1".to_owned()];
        assert!(listed(&list, "A1"));
        assert!(listed(&list, "C3"));
        assert!(listed(&list, "D4"));
        assert!(!listed(&list, "E4"));
        assert!(!listed(&list, "C5"));
    }
}
