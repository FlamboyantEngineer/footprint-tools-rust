//! What differs between two versions of a footprint, as data and as lines for people.

use std::collections::BTreeMap;
use std::fmt;

use ecad_model::board::{Board, BoardText, Pad, PadKind, TextRole};
use ecad_model::geometry::{Coord, NM_PER_MM, degrees_apart, normalize_degrees, to_mm};
use ecad_model::layer::Layer;
use serde::{Deserialize, Serialize};

use super::{slot, slot_turned};

/// A difference between two versions of a footprint. As text it is a line for people. Lengths are
/// millimetres and angles degrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Change {
    /// The name.
    Name {
        /// The old one.
        from: String,
        /// The new one.
        to: String,
    },
    /// The description.
    Description {
        /// The new one.
        to: String,
    },
    /// Pads that changed alike.
    Pads {
        /// Their numbers before, in the order of the footprint.
        numbers: Vec<String>,
        /// How many more have no number: mask and paste openings, and unplated holes.
        unnumbered: usize,
        /// What changed in each.
        what: Vec<PadChange>,
    },
    /// New pads with alike holes.
    PadsAdded {
        /// Their numbers.
        numbers: Vec<String>,
        /// How many more have no number.
        unnumbered: usize,
        /// The hole of each.
        hole: Option<HoleShape>,
    },
    /// Pads with alike holes that are gone.
    PadsRemoved {
        /// Their numbers.
        numbers: Vec<String>,
        /// How many more have no number.
        unnumbered: usize,
        /// The hole of each.
        hole: Option<HoleShape>,
    },
    /// Lines and shapes on one layer.
    Drawings {
        /// The key of the layer.
        layer: String,
        /// How many came.
        added: usize,
        /// How many went.
        removed: usize,
    },
    /// Copper areas, tracks, vias, holes without a pad or texts.
    Items {
        /// Which of them.
        kind: ItemKind,
        /// The key of their layer, when they are on one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layer: Option<String>,
        /// How many came.
        added: usize,
        /// How many went.
        removed: usize,
    },
    /// Something else of the footprint, such as its height, its properties or its outline.
    Settings,
    /// The 3D models.
    Models {
        /// How many there were.
        before: usize,
        /// How many there are.
        after: usize,
    },
    /// The 3D models for simulation.
    AnalysisModels {
        /// How many there were.
        before: usize,
        /// How many there are.
        after: usize,
    },
}

/// What a footprint can have beside pads and drawings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ItemKind {
    /// Copper areas, and areas kept free.
    Areas,
    /// Tracks.
    Tracks,
    /// Vias.
    Vias,
    /// Holes that are no pads.
    Holes,
    /// Texts.
    Texts,
}

impl fmt::Display for ItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ItemKind::Areas => "Areas",
            ItemKind::Tracks => "Tracks",
            ItemKind::Vias => "Vias",
            ItemKind::Holes => "Holes",
            ItemKind::Texts => "Texts",
        })
    }
}

/// What changed in a pad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PadChange {
    /// It has this number now.
    Number(String),
    /// It moved by this much.
    Moved([f64; 2]),
    /// Width and height before rotation.
    Size {
        /// The old ones.
        from: [f64; 2],
        /// The new ones.
        to: [f64; 2],
    },
    /// Its shape.
    Shape,
    /// Its hole, now this one or none.
    Hole(Option<HoleShape>),
    /// It was turned.
    Rotation {
        /// Degrees before.
        from: f64,
        /// Degrees now.
        to: f64,
    },
    /// Something else: its layers, mask, paste or net.
    Other,
}

/// The hole of a pad.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HoleShape {
    /// Whether it is plated.
    pub plated: bool,
    /// Diameter; the width of a slot.
    pub diameter: f64,
    /// Length and direction of a slot on the footprint, with the turn of the pad in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<[f64; 2]>,
}

impl HoleShape {
    fn of(p: &Pad) -> Option<Self> {
        let drill = p.drill.as_ref()?;
        Some(Self {
            plated: p.kind != PadKind::NonPlated,
            diameter: to_mm(drill.diameter),
            slot: slot(drill).map(|s| [s.length, (p.rotation + s.rotation).rem_euclid(180.0)]),
        })
    }

    /// The hole in words, `what` happened to it between its size and its direction.
    fn text(&self, what: &str) -> String {
        let width = self.diameter;
        let space = if what.is_empty() { "" } else { " " };
        match self.slot {
            Some([length, angle]) => {
                format!("slot {width:.3} x {length:.3} mm{space}{what} at {angle:.3} degrees")
            }
            None => format!("hole {width:.3} mm{space}{what}"),
        }
    }
}

impl fmt::Display for PadChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PadChange::Number(to) => write!(f, "number {to}"),
            PadChange::Moved([x, y]) => write!(f, "moved {:.3} mm", x.hypot(*y)),
            PadChange::Size { from, to } => write!(
                f,
                "{:.3} x {:.3} mm, was {:.3} x {:.3} mm",
                to[0], to[1], from[0], from[1]
            ),
            PadChange::Shape => write!(f, "another shape"),
            PadChange::Hole(Some(hole)) => f.write_str(&hole.text("")),
            PadChange::Hole(None) => write!(f, "no hole"),
            PadChange::Rotation { from, to } => write!(f, "turned from {from} to {to} degrees"),
            PadChange::Other => write!(f, "other settings"),
        }
    }
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = |hole: &Option<HoleShape>, what: &str| match hole {
            Some(hole) if !hole.plated => format!("unplated {}", hole.text(what)),
            Some(hole) if hole.slot.is_some() => hole.text(what),
            _ => what.to_owned(),
        };
        let (numbers, unnumbered, what) = match self {
            Change::Name { from, to } => return write!(f, "Name: {from} is now {to}"),
            Change::Description { to } => return write!(f, "Description: {to}"),
            Change::Drawings {
                layer,
                added,
                removed,
            } => {
                let layer = layer.replace('_', " ");
                return write!(f, "Drawings on {layer}: {}", counts(*added, *removed));
            }
            Change::Items {
                kind,
                layer,
                added,
                removed,
            } => {
                let layer = layer
                    .as_ref()
                    .map(|l| format!(" on {}", l.replace('_', " ")));
                let layer = layer.unwrap_or_default();
                return write!(f, "{kind}{layer}: {}", counts(*added, *removed));
            }
            Change::Settings => return f.write_str("Other settings of the footprint"),
            Change::Models { before, after } => {
                return write!(f, "3D model {}", came_or_went(*before, *after));
            }
            Change::AnalysisModels { before, after } => {
                return write!(f, "Analysis model {}", came_or_went(*before, *after));
            }
            Change::Pads {
                numbers,
                unnumbered,
                what,
            } => {
                let what: Vec<String> = what.iter().map(ToString::to_string).collect();
                (numbers, *unnumbered, what.join(", "))
            }
            Change::PadsAdded {
                numbers,
                unnumbered,
                hole,
            } => (numbers, *unnumbered, whole(hole, "added")),
            Change::PadsRemoved {
                numbers,
                unnumbered,
                hole,
            } => (numbers, *unnumbered, whole(hole, "removed")),
        };
        let pads = if numbers.len() > 1 { "Pads" } else { "Pad" };
        let named = format!("{pads} {}", numbers.join(", "));
        match (numbers.len(), unnumbered) {
            (_, 0) => write!(f, "{named}: {what}"),
            (0, n) => write!(f, "{n} without a number: {what}"),
            (_, n) => write!(f, "{named} and {n} without a number: {what}"),
        }
    }
}

/// How many came and went, in words.
fn counts(added: usize, removed: usize) -> String {
    let counts = [(added, "added"), (removed, "removed")];
    let counts = counts.iter().filter(|(n, _)| *n > 0);
    let counts: Vec<String> = counts.map(|(n, what)| format!("{n} {what}")).collect();
    counts.join(", ")
}

fn came_or_went(before: usize, after: usize) -> &'static str {
    match (before, after) {
        (0, _) => "added",
        (_, 0) => "removed",
        _ => "changed",
    }
}

fn hole_changed(b: &Pad, a: &Pad) -> bool {
    let (Some(mut old), Some(new)) = (b.drill, a.drill) else {
        return b.drill != a.drill;
    };
    let turned = if slot(&new).is_some() {
        slot_turned(
            b.rotation + old.slot_rotation,
            a.rotation + new.slot_rotation,
        )
    } else {
        degrees_apart(old.slot_rotation, new.slot_rotation) > 1e-9
    };
    old.slot_rotation = new.slot_rotation;
    old != new || turned
}

/// Settings reported together as `Other`. Compare the borrowed stacks and labels in place.
fn other_settings(p: &Pad) -> impl PartialEq + '_ {
    (
        p.component,
        p.kind,
        &p.layer_overrides,
        p.copper,
        p.mask,
        p.paste,
        (p.mask_margin, p.paste_margin, p.paste_margin_ratio),
        p.net,
        &p.die,
        &p.function,
        &p.id,
    )
}

/// Match the same turns and slot axes that the change report treats as unchanged.
fn same_pad(b: &Pad, a: &Pad) -> bool {
    b.position == a.position
        && b.number == a.number
        && b.size == a.size
        && b.shape == a.shape
        && other_settings(b) == other_settings(a)
        && degrees_apart(b.rotation, a.rotation) <= 1e-9
        && !hole_changed(b, a)
}

/// What differs in a pad that is still there. Nothing for the same turn in other degrees.
fn pad_changes(b: &Pad, a: &Pad) -> Vec<PadChange> {
    let mut what = Vec::new();
    if a.number != b.number {
        what.push(PadChange::Number(a.number.clone()));
    }
    if a.position != b.position {
        let delta = |to: Coord, from: Coord| (i128::from(to) - i128::from(from)) as f64 / NM_PER_MM;
        what.push(PadChange::Moved([
            delta(a.position.x, b.position.x),
            delta(a.position.y, b.position.y),
        ]));
    }
    let size = |p: &Pad| [to_mm(p.size.width), to_mm(p.size.height)];
    if a.size != b.size {
        what.push(PadChange::Size {
            from: size(b),
            to: size(a),
        });
    } else if a.shape != b.shape {
        what.push(PadChange::Shape);
    }
    if hole_changed(b, a) {
        what.push(PadChange::Hole(HoleShape::of(a)));
    }
    if degrees_apart(a.rotation, b.rotation) > 1e-9 {
        let [from, to] = [b, a].map(|p| normalize_degrees(p.rotation));
        what.push(PadChange::Rotation { from, to });
    }
    if other_settings(a) != other_settings(b) {
        what.push(PadChange::Other);
    }
    what
}

/// Match unchanged items one for one. Identical copies can come and go independently.
/// The key narrows the search, while equality still checks the complete geometry.
fn unmatched<'a, T, K: Ord>(
    before: &'a [T],
    after: &'a [T],
    key: impl Fn(&'a T) -> K,
    equal: impl Fn(&T, &T) -> bool,
) -> (Vec<&'a T>, Vec<&'a T>) {
    let common = before
        .iter()
        .zip(after)
        .take_while(|(a, b)| equal(a, b))
        .count();
    let (before, after) = (&before[common..], &after[common..]);
    if before.is_empty() || after.is_empty() {
        return (before.iter().collect(), after.iter().collect());
    }
    let mut by_key = BTreeMap::<K, Vec<usize>>::new();
    // The next match is usually the next item in the file, so put it last for cheap removal.
    for (i, item) in after.iter().enumerate().rev() {
        by_key.entry(key(item)).or_default().push(i);
    }
    let mut gone = Vec::new();
    let mut matched = vec![false; after.len()];
    for item in before {
        let found = by_key.get_mut(&key(item)).and_then(|indices| {
            let slot = indices.iter().rposition(|&i| equal(item, &after[i]))?;
            Some(indices.remove(slot))
        });
        if let Some(i) = found {
            matched[i] = true;
        } else {
            gone.push(item);
        }
    }
    let added = after
        .iter()
        .zip(matched)
        .filter_map(|(item, same)| (!same).then_some(item));
    (gone, added.collect())
}

/// The changes of pads one by one: each with one number, or none.
fn single_pads(before: &Board, after: &Board) -> Vec<Change> {
    let (mut left, mut fresh) = unmatched(
        &before.pads,
        &after.pads,
        |p| (p.position, p.number.as_str()),
        same_pad,
    );
    let named = |p: &Pad| match p.number.as_str() {
        "" => (Vec::new(), 1),
        number => (vec![number.to_owned()], 0),
    };
    let mut out = Vec::new();
    left.retain(|b| {
        let same = |a: &&Pad| a.number == b.number && a.kind == b.kind;
        let place = fresh
            .iter()
            .position(|a| same(a) && a.position == b.position)
            .or_else(|| fresh.iter().position(same))
            .or_else(|| fresh.iter().position(|a| a.position == b.position));
        let Some(a) = place.map(|i| fresh.remove(i)) else {
            return true;
        };
        let what = pad_changes(b, a);
        if !what.is_empty() {
            let (numbers, unnumbered) = named(b);
            out.push(Change::Pads {
                numbers,
                unnumbered,
                what,
            });
        }
        false
    });
    out.extend(left.into_iter().map(|p| {
        let (numbers, unnumbered) = named(p);
        Change::PadsRemoved {
            numbers,
            unnumbered,
            hole: HoleShape::of(p),
        }
    }));
    out.extend(fresh.into_iter().map(|p| {
        let (numbers, unnumbered) = named(p);
        Change::PadsAdded {
            numbers,
            unnumbered,
            hole: HoleShape::of(p),
        }
    }));
    out
}

/// One change for all pads whose changes have the same key.
fn grouped<K: PartialEq>(single: Vec<Change>, key: impl Fn(&Change) -> K) -> Vec<Change> {
    let mut out: Vec<(K, Change)> = Vec::new();
    for mut one in single {
        let own = key(&one);
        let Some((_, all)) = out.iter_mut().find(|(k, _)| *k == own) else {
            out.push((own, one));
            continue;
        };
        if let (Some((all, count)), Some((own, n))) = (all.pads_mut(), one.pads_mut()) {
            all.append(own);
            *count += *n;
        }
    }
    out.into_iter().map(|(_, change)| change).collect()
}

impl Change {
    fn pads_mut(&mut self) -> Option<(&mut Vec<String>, &mut usize)> {
        match self {
            Change::Pads {
                numbers,
                unnumbered,
                ..
            }
            | Change::PadsAdded {
                numbers,
                unnumbered,
                ..
            }
            | Change::PadsRemoved {
                numbers,
                unnumbered,
                ..
            } => Some((numbers, unnumbered)),
            Change::Name { .. }
            | Change::Description { .. }
            | Change::Drawings { .. }
            | Change::Items { .. }
            | Change::Settings
            | Change::Models { .. }
            | Change::AnalysisModels { .. } => None,
        }
    }

    /// The same without the pads: what those that changed alike share.
    fn without_pads(&self) -> Self {
        let mut out = self.clone();
        if let Some((numbers, unnumbered)) = out.pads_mut() {
            numbers.clear();
            *unnumbered = 0;
        }
        out
    }
}

/// The differences between two versions of a footprint, one for all pads that changed alike.
pub fn diff(before: &Board, after: &Board) -> Vec<Change> {
    all(before, after, |pads| grouped(pads, Change::without_pads))
}

/// The differences between two versions of a footprint, a line each, for people. Pads whose
/// changes read the same share a line, as those that moved by the same distance in different
/// directions.
pub fn changes(before: &Board, after: &Board) -> Vec<String> {
    let lines = all(before, after, |pads| {
        grouped(pads, |c| c.without_pads().to_string())
    });
    lines.iter().map(ToString::to_string).collect()
}

fn all(before: &Board, after: &Board, group: impl Fn(Vec<Change>) -> Vec<Change>) -> Vec<Change> {
    let mut out = Vec::new();
    let (Some(old), Some(new)) = (before.components.first(), after.components.first()) else {
        return out;
    };
    if old.footprint != new.footprint {
        out.push(Change::Name {
            from: old.footprint.clone(),
            to: new.footprint.clone(),
        });
    }
    let text = new.description();
    if old.description() != text {
        out.push(Change::Description {
            to: text.to_owned(),
        });
    }
    out.extend(group(single_pads(before, after)));
    out.extend(drawings(before, after));
    out.extend(items(before, after));
    if old.models != new.models {
        out.push(Change::Models {
            before: old.models.len(),
            after: new.models.len(),
        });
    }
    if old.analysis_models != new.analysis_models {
        out.push(Change::AnalysisModels {
            before: old.analysis_models.len(),
            after: new.analysis_models.len(),
        });
    }
    if before != after {
        let [before, after] = [(before, after), (after, before)].map(|(own, other)| {
            let mut rest = rest(own);
            // These name pads by their place in the list.
            if own.pads != other.pads {
                rest.jumpers.clear();
                rest.fabrication.lands.clear();
            }
            rest
        });
        if before != after {
            out.push(Change::Settings);
        }
    }
    out
}

/// A board without what the other changes tell of.
fn rest(board: &Board) -> Board {
    let mut components = board.components.clone();
    if let Some(own) = components.first_mut() {
        own.footprint.clear();
        own.models.clear();
        own.analysis_models.clear();
        let text = own.description().to_owned();
        let tells = |key: &str| key.to_ascii_lowercase().ends_with("description");
        // Many files have the text in one place and another that is empty. An edit fills both.
        let said = |value: &String| value.is_empty() || *value == text;
        (own.properties).retain(|key, value| !(tells(key) && said(value)));
    }
    Board {
        components,
        pads: Vec::new(),
        graphics: Vec::new(),
        zones: Vec::new(),
        tracks: Vec::new(),
        vias: Vec::new(),
        holes: Vec::new(),
        texts: Vec::new(),
        ..board.clone()
    }
}

/// What came and went, by kind and layer.
type Counts = BTreeMap<(ItemKind, Option<String>), [usize; 2]>;

/// Counts what came and went of one list, by the layer that an item says.
fn count<T: PartialEq>(
    found: &mut Counts,
    kind: ItemKind,
    [before, after]: [&[T]; 2],
    layer: impl Fn(&T) -> Option<Layer>,
) {
    let changed = unmatched(before, after, &layer, PartialEq::eq);
    tally(found, kind, changed, layer);
}

/// Adds up the items that went and those that came.
fn tally<T>(
    found: &mut Counts,
    kind: ItemKind,
    (gone, added): (Vec<&T>, Vec<&T>),
    layer: impl Fn(&T) -> Option<Layer>,
) {
    for (k, items) in [added, gone].into_iter().enumerate() {
        for item in items {
            let key = (kind, layer(item).map(Layer::key));
            found.entry(key).or_default()[k] += 1;
        }
    }
}

/// Whether a text of `own` is the hidden one of a property that `other` has with another value.
fn follows(text: &BoardText, own: &Board, other: &Board) -> bool {
    let (Some(own), Some(other)) = (own.components.first(), other.components.first()) else {
        return false;
    };
    let changed = |(key, value): (&String, &String)| {
        *value == text.text.text && other.properties.get(key) != Some(value)
    };
    !text.text.visible
        && text.role == TextRole::Plain
        && text.component == Some(0)
        && own.properties.iter().any(changed)
}

/// The copper areas, tracks, vias, holes and texts that came and went.
fn items(before: &Board, after: &Board) -> Vec<Change> {
    let mut found = Counts::new();
    let f = &mut found;
    let (b, a) = (before, after);
    count(f, ItemKind::Areas, [&b.zones, &a.zones], |z| Some(z.layer));
    count(f, ItemKind::Tracks, [&b.tracks, &a.tracks], |t| {
        Some(t.layer)
    });
    count(f, ItemKind::Vias, [&b.vias, &a.vias], |_| None);
    count(f, ItemKind::Holes, [&b.holes, &a.holes], |_| None);
    // The hidden text of a property follows it, and the change of the property has a line already.
    let (mut gone, mut added) = unmatched(&b.texts, &a.texts, |t| t.layer, PartialEq::eq);
    gone.retain(|t| !follows(t, b, a));
    added.retain(|t| !follows(t, a, b));
    tally(f, ItemKind::Texts, (gone, added), |t| Some(t.layer));
    (found.into_iter())
        .map(|((kind, layer), [added, removed])| Change::Items {
            kind,
            layer,
            added,
            removed,
        })
        .collect()
}

/// The drawings that came and went, by layer.
fn drawings(before: &Board, after: &Board) -> Vec<Change> {
    let (gone, added) = unmatched(
        &before.graphics,
        &after.graphics,
        |g| g.layer,
        PartialEq::eq,
    );
    let mut layers: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for g in added {
        layers.entry(g.layer.key()).or_default()[0] += 1;
    }
    for g in gone {
        layers.entry(g.layer.key()).or_default()[1] += 1;
    }
    (layers.into_iter())
        .map(|(layer, [added, removed])| Change::Drawings {
            layer,
            added,
            removed,
        })
        .collect()
}
