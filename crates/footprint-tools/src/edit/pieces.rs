//! What belongs to a pad beside its own entry. A library can store mask and paste openings as pads or
//! drawings of their own, and Altium the copper of a shape its pads lack as areas over a small pad.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::board::{Board, Graphic, Pad, PadKind, PadShape, Zone};
use ecad_model::geometry::{
    BBox, Contour, Coord, PathSegment, Point, Polygon, Shape, Size, normalize_degrees, to_mm,
};
use ecad_model::layer::{Layer, Side};

use super::{EditError, EditReason, refuse};
use crate::area::joined;
use crate::boolean::common_area;
use crate::ecad::pad_bounds;

/// How far a mask or paste opening may reach over the pad it belongs to: a usual mask margin.
const OPENING_MARGIN: Coord = 100_000;

/// How far apart pieces of copper may be that are one: the rounding of a file, nm.
const TOUCHING: f64 = 1_000.0;

/// How finely curves are divided to see whether copper touches, nm.
const TOLERANCE: f64 = 5_000.0;

/// Pads and the pieces that go with them, as indices into the lists of a board.
#[derive(Debug, Default)]
pub(super) struct Group {
    /// The numbered pads: one, or several on the same copper areas.
    pub pads: Vec<usize>,
    /// Openings that are pads.
    pub openings: Vec<usize>,
    /// Openings that are drawings.
    pub graphics: Vec<usize>,
    /// Copper areas.
    pub zones: Vec<usize>,
}

impl Group {
    fn is_empty(&self) -> bool {
        self.openings.is_empty() && self.graphics.is_empty() && self.zones.is_empty()
    }
}

/// The pads of a board that consist of more than their own entry.
#[derive(Debug, Default)]
pub(crate) struct Pieces {
    /// Only those with pieces.
    pub(super) groups: Vec<Group>,
    /// The groups of each pad.
    of_pad: BTreeMap<usize, Vec<usize>>,
    /// The openings that are pads and go with another one.
    owned: BTreeSet<usize>,
}

/// Where a group of pads can have openings.
struct Holder {
    group: Group,
    bounds: BBox,
    /// The faces with its copper.
    faces: [bool; 2],
    drilled: bool,
}

/// An opening looked at for its pad.
struct Opening<'a> {
    bounds: BBox,
    faces: [bool; 2],
    /// The number, if it has one.
    number: &'a str,
}

/// An opening in mask or stencil. A drill on mask layers alone is a hole of its own.
pub(super) fn is_opening(p: &Pad) -> bool {
    p.copper.is_none() && p.drill.is_none()
}

/// A pad that a pin can belong to.
pub(super) fn is_contact(p: &Pad) -> bool {
    p.kind != PadKind::NonPlated && p.copper.is_some() && !p.number.is_empty()
}

fn size_of(b: &BBox) -> i128 {
    i128::from(b.width()) * i128::from(b.height())
}

/// The face of a filled drawing that opens mask or stencil.
fn opened(g: &Graphic) -> Option<Side> {
    match g.layer {
        Layer::SolderMask(side) | Layer::SolderPaste(side)
            if g.filled && !g.clear && g.keepout.is_none() =>
        {
            Some(side)
        }
        _ => None,
    }
}

fn graphic_bounds(g: &Graphic) -> BBox {
    let b = g.shape.bbox();
    if b.is_empty() {
        return b;
    }
    let pen = g.stroke.width.max(0) / 2;
    let pen = Point::new(pen, pen);
    BBox {
        min: b.min - pen,
        max: b.max + pen,
    }
}

fn bounds_of(polygons: &[Polygon]) -> BBox {
    let mut b = BBox::EMPTY;
    for p in polygons {
        b.union(&p.outline.bbox());
    }
    b
}

/// Whether two polygons overlap, or their edges meet.
fn touch(a: &Polygon, b: &Polygon) -> bool {
    let rings = |p: &Polygon| -> Vec<Vec<Point>> {
        let rings = p.rings().map(|c| c.flatten(TOLERANCE));
        rings.filter(|ring| ring.len() > 2).collect()
    };
    let (a, b) = (rings(a), rings(b));
    let edge_near = |p: Point, rings: &[Vec<Point>]| {
        rings.iter().any(|ring| {
            let next = ring.iter().cycle().skip(1);
            (ring.iter().zip(next)).any(|(s, e)| p.distance_to_segment(*s, *e) <= TOUCHING)
        })
    };
    if a.iter().flatten().any(|p| edge_near(*p, &b))
        || b.iter().flatten().any(|p| edge_near(*p, &a))
    {
        return true;
    }
    let mm = |ring: &Vec<Point>| -> Vec<[f64; 2]> {
        ring.iter().map(|p| [to_mm(p.x), to_mm(p.y)]).collect()
    };
    let (Some((a, holes_a)), Some((b, holes_b))) = (a.split_first(), b.split_first()) else {
        return false;
    };
    let common = |x: &Vec<Point>, y: &Vec<Point>| common_area(&mm(x), &mm(y)).abs();
    let least = 1e-9;
    // No edges meet here, so one that lies in a hole of the other lies in it wholly.
    let within = |x: &Vec<Point>, hole: &Vec<Point>| {
        let own = common(x, x);
        common(x, hole) > own - least
    };
    common(a, b) > least
        && !holes_b.iter().any(|hole| within(a, hole))
        && !holes_a.iter().any(|hole| within(b, hole))
}

/// The copper areas that touch each other, with the contacts on them.
fn areas(board: &Board) -> Vec<Group> {
    struct Area {
        zones: Vec<usize>,
        layer: Layer,
        polygons: Vec<Polygon>,
    }
    let mut areas: Vec<Area> = Vec::new();
    for (i, z) in board.zones.iter().enumerate() {
        // The outline of a pour that is not filled is no copper yet.
        if z.keepout.is_some() || !z.layer.is_copper() || z.fill.is_empty() {
            continue;
        }
        let mut new = Area {
            zones: vec![i],
            layer: z.layer,
            polygons: z.fill.clone(),
        };
        let meets = |o: &Area| {
            o.layer == new.layer
                && o.polygons.iter().any(|a| {
                    let near = grown(a.outline.bbox());
                    (new.polygons.iter()).any(|b| near.meets(&b.outline.bbox()) && touch(a, b))
                })
        };
        let (joined, apart): (Vec<_>, Vec<_>) = areas.into_iter().partition(meets);
        for o in joined {
            new.zones.extend(o.zones);
            new.polygons.extend(o.polygons);
        }
        areas = apart;
        areas.push(new);
    }
    let on = |area: &Area, k: usize| {
        let p = &board.pads[k];
        let same = board.zones[area.zones[0]].component == p.component;
        let Some(copper) = p.copper_on(area.layer).filter(|_| same) else {
            return false;
        };
        p.placed_polygons(&copper, 0).iter().any(|land| {
            let near = grown(land.outline.bbox());
            (area.polygons.iter()).any(|a| near.meets(&a.outline.bbox()) && touch(a, land))
        })
    };
    let contacts: Vec<usize> = (0..board.pads.len())
        .filter(|&k| is_contact(&board.pads[k]))
        .collect();
    // A pad that goes through the board can have an area on each of its layers.
    let mut out: Vec<Group> = Vec::new();
    for area in areas {
        let mut pads: Vec<usize> = contacts.iter().copied().filter(|&k| on(&area, k)).collect();
        // Thermal vias are on the copper of a pad, not it on theirs.
        if pads.iter().any(|&k| board.pads[k].drill.is_none()) {
            pads.retain(|&k| board.pads[k].drill.is_none());
        }
        if pads.is_empty() {
            continue;
        }
        let same = out.iter_mut().find(|g| g.pads == pads);
        if let Some(group) = same {
            group.zones.extend(area.zones);
        } else {
            out.push(Group {
                pads,
                zones: area.zones,
                ..Group::default()
            });
        }
    }
    for g in &mut out {
        g.zones.sort_unstable();
    }
    out
}

fn grown(b: BBox) -> BBox {
    let by = Point::new(TOUCHING as Coord, TOUCHING as Coord);
    BBox {
        min: b.min - by,
        max: b.max + by,
    }
}

impl Holder {
    fn of(board: &Board, group: Group) -> Self {
        let mut bounds = BBox::EMPTY;
        let mut faces = [false; 2];
        for &k in &group.pads {
            let p = &board.pads[k];
            bounds.union(&pad_bounds(p));
            for (on, layer) in faces
                .iter_mut()
                .zip([Layer::TOP_COPPER, Layer::BOTTOM_COPPER])
            {
                *on |= p.copper.is_some_and(|span| span.contains(layer));
            }
        }
        for &i in &group.zones {
            bounds.union(&bounds_of(&board.zones[i].fill));
        }
        Self {
            drilled: group.pads.iter().all(|&k| board.pads[k].drill.is_some()),
            group,
            bounds,
            faces,
        }
    }
}

/// The holder of an opening: the smallest one that it lies in, else the only one that it surrounds.
fn holder_of(holders: &[Holder], board: &Board, o: &Opening<'_>) -> Option<usize> {
    if o.bounds.is_empty() {
        return None;
    }
    let own = o.bounds;
    let possible = |h: &Holder| {
        (0..2).any(|k| h.faces[k] && o.faces[k])
            && (o.number.is_empty()
                || h.group
                    .pads
                    .iter()
                    .any(|&k| board.pads[k].number == o.number))
    };
    let of = || (holders.iter().enumerate()).filter(|(_, h)| possible(h));
    let margin = Point::new(OPENING_MARGIN, OPENING_MARGIN);
    let inside = of()
        .filter(|(_, h)| {
            own.min.x >= h.bounds.min.x.saturating_sub(margin.x)
                && own.min.y >= h.bounds.min.y.saturating_sub(margin.y)
                && own.max.x <= h.bounds.max.x.saturating_add(margin.x)
                && own.max.y <= h.bounds.max.y.saturating_add(margin.y)
        })
        .min_by_key(|(_, h)| (h.drilled, size_of(&h.bounds)));
    if let Some((k, _)) = inside {
        return Some(k);
    }
    // A wide mask margin. What surrounds several pads is for none of them.
    let around: Vec<_> = of()
        .filter(|(_, h)| !h.bounds.is_empty() && own.contains_box(&h.bounds))
        .collect();
    // The vias of a pad are not pads beside it.
    let is_via = |via: &Holder| {
        let mut flat = around.iter().filter(|(_, h)| !h.drilled);
        via.drilled && flat.any(|(_, h)| h.bounds.contains_box(&via.bounds))
    };
    let mut around = around.iter().filter(|(_, h)| !is_via(h));
    match (around.next(), around.next()) {
        (Some((k, _)), None) => Some(*k),
        _ => None,
    }
}

impl Pieces {
    /// Groups the openings and copper areas of a board by their pads. Most footprints have none.
    pub(crate) fn of(board: &Board) -> Self {
        let pads = board.pads.iter().enumerate();
        let pads: Vec<usize> = pads
            .filter(|(_, p)| is_opening(p))
            .map(|(i, _)| i)
            .collect();
        let drawings = board.graphics.iter().enumerate();
        let drawings: Vec<(usize, Side)> = drawings
            .filter_map(|(i, g)| Some((i, opened(g)?)))
            .collect();
        let areas = areas(board);
        if pads.is_empty() && drawings.is_empty() && areas.is_empty() {
            return Self::default();
        }
        // A pad alone on its areas is one holder with them. Pads that share some are holders
        // without them, beside one of all.
        let alone: BTreeSet<usize> = (areas.iter())
            .filter(|g| g.pads.len() == 1)
            .flat_map(|g| g.pads.iter().copied())
            .collect();
        let others = (board.pads.iter().enumerate())
            .filter(|(k, p)| is_contact(p) && !alone.contains(k))
            .map(|(k, _)| Group {
                pads: vec![k],
                ..Group::default()
            });
        let mut holders: Vec<Holder> = (others.chain(areas))
            .map(|group| Holder::of(board, group))
            .collect();
        let mut owned = BTreeSet::new();
        for i in pads {
            let p = &board.pads[i];
            let opening = Opening {
                bounds: pad_bounds(p),
                faces: [0, 1].map(|k| p.mask[k] || p.paste[k]),
                number: &p.number,
            };
            if let Some(k) = holder_of(&holders, board, &opening) {
                holders[k].group.openings.push(i);
                owned.insert(i);
            }
        }
        for (i, side) in drawings {
            let g = &board.graphics[i];
            let opening = Opening {
                bounds: graphic_bounds(g),
                faces: [side == Side::Top, side == Side::Bottom],
                number: "",
            };
            if let Some(k) = holder_of(&holders, board, &opening) {
                holders[k].group.graphics.push(i);
            }
        }
        let groups: Vec<Group> = (holders.into_iter())
            .map(|h| h.group)
            .filter(|g| !g.is_empty())
            .collect();
        let mut of_pad = BTreeMap::<usize, Vec<usize>>::new();
        for (i, g) in groups.iter().enumerate() {
            for &k in &g.pads {
                of_pad.entry(k).or_default().push(i);
            }
        }
        Self {
            groups,
            of_pad,
            owned,
        }
    }

    /// Whether pad `k` is an opening that goes with another pad.
    pub(crate) fn is_owned(&self, k: usize) -> bool {
        self.owned.contains(&k)
    }

    /// The groups that pad `k` is in.
    pub(super) fn groups_of(&self, k: usize) -> impl Iterator<Item = &Group> {
        let own = self.of_pad.get(&k).into_iter().flatten();
        own.filter_map(|&i| self.groups.get(i))
    }

    /// Whether copper of pad `k` is in areas.
    pub(super) fn has_areas(&self, k: usize) -> bool {
        self.groups_of(k).any(|g| !g.zones.is_empty())
    }

    /// The box around the copper of pad `k` in its own frame, mm, with the areas that are its alone; and
    /// whether it has such.
    pub(crate) fn copper(&self, board: &Board, k: usize) -> ([[f64; 2]; 2], bool) {
        let p = &board.pads[k];
        let own = copper(p);
        let zones = (self.groups_of(k).filter(|g| g.pads.len() == 1)).flat_map(|g| &g.zones);
        let boxes: Vec<[[f64; 2]; 2]> = zones
            .map(|&i| {
                let polygons = board.zones[i].fill.iter().map(|a| {
                    let back = |q: Point| (q - p.position).rotated(Point::ZERO, -p.rotation);
                    a.mapped(back, false)
                });
                let b = bounds_of(&polygons.collect::<Vec<_>>());
                [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)])
            })
            .collect();
        let some = !boxes.is_empty();
        (joined(std::iter::once(own).chain(boxes)), some)
    }

    /// The size by which to choose among pads of one number: that of the box around the copper on the
    /// layer with the most, square nanometres. It does not depend on the turn of the pad.
    pub(crate) fn area(&self, board: &Board, k: usize) -> i128 {
        let area = |[lo, hi]: [[f64; 2]; 2]| {
            let side = |k: usize| ((hi[k] - lo[k]) * 1e6).round() as i128;
            side(0) * side(1)
        };
        let layers = board.pads[k].layer_overrides.iter();
        let layers = layers.map(|(_, c)| area(shape_box(&c.shape, c.size)));
        layers.fold(area(self.copper(board, k).0), i128::max)
    }
}

/// The box of a shape about its middle, mm. The size of a custom one is only that of its anchor.
fn shape_box(shape: &PadShape, size: Size) -> [[f64; 2]; 2] {
    if let PadShape::Custom { polygons } = shape {
        let b = bounds_of(polygons);
        if !b.is_empty() {
            return [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)]);
        }
    }
    let half = [to_mm(size.width) / 2.0, to_mm(size.height) / 2.0];
    [half.map(|v| -v), half]
}

/// The box of a pad's own copper in its frame, mm.
pub(super) fn copper(p: &Pad) -> [[f64; 2]; 2] {
    shape_box(&p.shape, p.size)
}

/// How a pad moved and turned.
#[derive(Debug, Clone, Copy)]
pub(super) struct Motion {
    from: Point,
    to: Point,
    turn: f64,
}

impl Motion {
    pub fn of(before: &Pad, after: &Pad) -> Self {
        Self {
            from: before.position,
            to: after.position,
            turn: after.rotation - before.rotation,
        }
    }

    fn is_none(self) -> bool {
        self.turn == 0.0 && self.from == self.to
    }

    fn point(self, p: Point) -> Point {
        self.to + (p - self.from).rotated(Point::ZERO, self.turn)
    }

    /// Whether another pad moved as if both were one piece.
    fn same(self, o: Self) -> bool {
        let at = self.point(o.from);
        ecad_model::geometry::degrees_apart(self.turn, o.turn) < 1e-9
            && at.x.abs_diff(o.to.x) <= 2
            && at.y.abs_diff(o.to.y) <= 2
    }

    pub fn pad(self, p: &mut Pad) {
        if self.is_none() {
            return;
        }
        p.position = self.point(p.position);
        if self.turn != 0.0 {
            p.rotation = normalize_degrees(p.rotation + self.turn);
        }
    }

    pub fn graphic(self, g: &mut Graphic) {
        if !self.is_none() {
            g.shape = g.shape.mapped(|p| self.point(p), self.turn, false);
        }
    }

    pub fn zone(self, z: &mut Zone) {
        if self.is_none() {
            return;
        }
        let at = |p: Point| self.point(p);
        z.outline = z.outline.mapped(at, false);
        for hole in &mut z.holes {
            *hole = hole.mapped(at, false);
        }
        for piece in &mut z.fill {
            *piece = piece.mapped(at, false);
        }
    }
}

/// `g` as the paste opening of `after`, which is the rectangular pad `before` in another size. A rectangle in the middle
/// of the pad keeps its part of the width and height, which is how KiCad gives a paste ratio. `None` for any other
/// opening, whose place on the new pad nothing tells. It stays where `before` is.
pub(super) fn resized(g: &Graphic, before: &Pad, after: &Pad) -> Option<Shape> {
    let (Layer::SolderPaste(_), Shape::Polygon(polygon)) = (g.layer, &g.shape) else {
        return None;
    };
    if !matches!(
        (&before.shape, &after.shape),
        (PadShape::Rect, PadShape::Rect)
    ) || !polygon.holes.is_empty()
        || g.stroke.width > 0
    {
        return None;
    }
    let mut corners = vec![polygon.outline.start];
    for segment in &polygon.outline.segments {
        match segment {
            PathSegment::Line { to } => corners.push(*to),
            PathSegment::Arc { .. } => return None,
        }
    }
    corners.dedup();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    for p in &mut corners {
        *p = (*p - before.position).rotated(Point::ZERO, -before.rotation);
    }
    let [a, b, c, d] = corners.as_slice() else {
        return None;
    };
    let (from, to) = (before.size, after.size);
    if a.x.checked_abs()? > from.width / 2 || a.y.checked_abs()? > from.height / 2 {
        return None;
    }
    let near = |p: Point, q: Point| p.distance(q) <= TOUCHING;
    let flipped = Point::new(-a.x, a.y);
    let is_centered = near(*c, Point::ZERO - *a)
        && (near(*b, flipped) && near(*d, Point::ZERO - flipped)
            || near(*d, flipped) && near(*b, Point::ZERO - flipped));
    if !is_centered {
        return None;
    }
    let part = |v: Coord, from: Coord, to: Coord| {
        (from > 0).then(|| (v as f64 * to as f64 / from as f64).round() as Coord)
    };
    let corner = Point::new(
        part(a.x, from.width, to.width)?,
        part(a.y, from.height, to.height)?,
    );
    let half = Point::new(corner.x.abs(), corner.y.abs());
    if half.x == 0 || half.y == 0 {
        return None;
    }
    let outline = Contour::rect(Point::ZERO - half, half).mapped(
        |p| before.position + p.rotated(Point::ZERO, before.rotation),
        false,
    );
    Some(Shape::Polygon(Polygon::simple(outline)))
}

/// How the pads of a group moved, when as one piece; `None` when all of them are gone.
pub(super) fn together(
    group: &Group,
    was: &[Pad],
    now: &[Pad],
    removed: &[bool],
) -> Result<Option<Motion>, EditError> {
    let left: Vec<Motion> = (group.pads.iter())
        .filter(|&&k| !removed[k])
        .map(|&k| Motion::of(&was[k], &now[k]))
        .collect();
    let Some(first) = left.first() else {
        return Ok(None);
    };
    if left.len() == group.pads.len() && left.iter().all(|m| first.same(*m)) {
        return Ok(Some(*first));
    }
    let numbers: BTreeSet<&str> = (group.pads.iter())
        .map(|&k| was[k].number.as_str())
        .collect();
    let numbers: Vec<&str> = numbers.into_iter().collect();
    refuse(
        EditReason::ShapeOfItsOwn,
        format!(
            "pads {} share a copper area, which cannot follow one of them alone: change all of them \
             alike",
            numbers.join(", ")
        ),
    )
}
