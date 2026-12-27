//! The board of a checked recommendation: pads, artwork, then the placement, once.

use std::collections::BTreeMap;

use ecad_model::board::{Board, Component, Graphic, KeepOut, Pad, PadKind, PadShape, Zone};
use ecad_model::geometry::{Coord, Point, Point3, Shape, Stroke, normalize_degrees};
use ecad_model::layer::{Layer, LayerSpan, Side};

use super::fit::Pattern;
use super::{Artwork, Error, Land, Paste, Population, Rule, Spec, Subject};

const TOP: LayerSpan = LayerSpan {
    from: Layer::TOP_COPPER,
    to: Layer::TOP_COPPER,
};

/// Builds the board. The spec has passed [`super::limits::check`].
pub(super) fn build(spec: &Spec, population: Population) -> Result<Board, Error> {
    let contacts: BTreeMap<&str, _> = spec.contacts.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut board = Board {
        copper_layer_count: 2,
        holes: spec.holes.clone(),
        ..Board::default()
    };
    let mut windows = Vec::new();
    let mut pattern = Pattern::default();
    for land in &spec.lands {
        let pad = pad(land);
        let own = openings(land, &pad);
        pattern.add(spec, contacts[land.contact.as_str()], &pad, &own)?;
        board.pads.push(pad);
        windows.extend(own);
    }
    pattern.check_separation(spec)?;
    match population {
        Population::Populated => board.pads.extend(windows),
        Population::DoNotPopulate => {
            for pad in &mut board.pads {
                pad.paste = [false; 2];
                pad.paste_margin = None;
            }
        }
    }
    draw(spec, &mut board);
    place(&mut board, component(spec, population));
    Ok(board)
}

/// The numbered pad of a land, on the top side of the package frame.
fn pad(l: &Land) -> Pad {
    let through = l.drill.is_some();
    let inset = match l.paste {
        Paste::Inset(edge) => Some(-edge),
        Paste::None | Paste::Windows(_) => None,
    };
    Pad {
        component: Some(0),
        number: l.contact.clone(),
        kind: if through {
            PadKind::ThroughHole
        } else {
            PadKind::Smd
        },
        position: l.center,
        rotation: l.rotation.into(),
        shape: l.shape.clone(),
        size: l.size,
        copper: Some(if through { LayerSpan::THROUGH } else { TOP }),
        mask: l.mask,
        mask_margin: Some(l.mask_margin),
        paste: [inset.is_some(), false],
        paste_margin: inset,
        drill: l.drill,
        ..Pad::default()
    }
}

/// The stencil windows of a land. The turned offset is rounded before it is added, so a
/// window keeps its place relative to the land wherever the land lies.
fn openings(l: &Land, pad: &Pad) -> Vec<Pad> {
    let Paste::Windows(windows) = &l.paste else {
        return Vec::new();
    };
    windows
        .iter()
        .map(|w| Pad {
            component: Some(0),
            position: pad.position + w.offset.rotated(Point::ZERO, pad.rotation),
            rotation: pad.rotation,
            shape: w.shape.clone(),
            size: w.size,
            copper: None,
            paste: [true, false],
            paste_margin: Some(0),
            ..Pad::default()
        })
        .collect()
}

fn draw(spec: &Spec, board: &mut Board) {
    let graphic = |layer, shape, width| Graphic {
        id: None,
        layer,
        shape,
        stroke: Stroke {
            width,
            ..Stroke::default()
        },
        filled: false,
        component: Some(0),
        net: None,
        clear: false,
        keepout: None,
    };
    let rect = |min, max| Shape::Rect {
        min,
        max,
        corner_radius: 0,
    };
    let body = Point::new(spec.body.width / 2, spec.body.height / 2);
    board.graphics.push(graphic(
        Layer::Fabrication(Side::Top),
        rect(-body, body),
        Artwork::FABRICATION_STROKE,
    ));
    board.zones.extend(spec.keepouts.iter().map(|k| Zone {
        settings: None,
        id: None,
        layer: Layer::KeepOut,
        net: None,
        outline: k.outline.clone(),
        holes: k.holes.clone(),
        fill: Vec::new(),
        priority: 0,
        keepout: Some(KeepOut::ALL),
        component: Some(0),
        name: None,
    }));

    let mut extent = board.bbox();
    for p in board.pads.iter().filter(|p| p.mask_open(Side::Top)) {
        let margin = p.mask_margin.unwrap_or_default();
        for opening in p.placed_polygons(&p.mask_geometry(Side::Top), margin) {
            extent.union(&opening.outline.bbox());
        }
    }
    let gap = spec.minima.copper_clearance + Artwork::SILK_STROKE;
    let (min, max) = (
        extent.min - Point::new(gap, gap),
        extent.max + Point::new(gap, gap),
    );
    let silk = Layer::Silkscreen(Side::Top);
    board
        .graphics
        .push(graphic(silk, rect(min, max), Artwork::SILK_STROKE));
    let first = (spec.lands.iter())
        .find(|l| l.contact == spec.first_contact)
        .filter(|_| spec.artwork.first_contact_mark);
    if let Some(land) = first {
        let p = land.center;
        let center = if p.x.abs() >= p.y.abs() {
            Point::new(if p.x < 0 { min.x } else { max.x }, p.y)
        } else {
            Point::new(p.x, if p.y < 0 { min.y } else { max.y })
        };
        let dot = Shape::Circle {
            center,
            radius: Artwork::MARK_RADIUS,
        };
        board.graphics.push(Graphic {
            filled: true,
            ..graphic(silk, dot, -1)
        });
    }
    let margin = Point::new(spec.artwork.courtyard_margin, spec.artwork.courtyard_margin);
    board.graphics.push(graphic(
        Layer::Courtyard(Side::Top),
        rect(min - margin, max + margin),
        Artwork::COURTYARD_STROKE,
    ));
}

pub(super) fn component(spec: &Spec, population: Population) -> Component {
    Component {
        designator: spec.designator.clone(),
        footprint: spec.name.clone(),
        position: spec.placement.origin,
        rotation: spec.placement.rotation.into(),
        side: spec.placement.side,
        height: Some(spec.height),
        do_not_populate: population == Population::DoNotPopulate,
        ..Component::default()
    }
}

/// Moves everything from the package frame to the board and adds the component.
fn place(board: &mut Board, component: Component) {
    let map = |p| component.local_to_board(p);
    let mirrored = component.side == Side::Bottom;
    let flip = |p: Point| Point::new(p.x, -p.y);
    // `-0.0` stays as it is: it is what a mirrored zero angle has always been written as.
    let angle = |a: f64| normalize_degrees(component.rotation + if mirrored { -a } else { a });
    for p in &mut board.pads {
        p.position = map(p.position);
        p.rotation = angle(p.rotation);
        if !mirrored {
            continue;
        }
        p.mask.swap(0, 1);
        p.paste.swap(0, 1);
        p.copper = p.copper.map(|span| LayerSpan {
            from: span.to.flipped(),
            to: span.from.flipped(),
        });
        if let Some(drill) = &mut p.drill {
            drill.offset = flip(drill.offset);
            drill.slot_rotation = normalize_degrees(-drill.slot_rotation);
        }
        if let PadShape::Custom { polygons } = &mut p.shape {
            for polygon in polygons {
                polygon.outline = polygon.outline.mapped(flip, true);
                for hole in &mut polygon.holes {
                    *hole = hole.mapped(flip, true);
                }
            }
        }
    }
    for h in &mut board.holes {
        h.position = map(h.position);
        h.drill.slot_rotation = angle(h.drill.slot_rotation);
    }
    for g in &mut board.graphics {
        if mirrored {
            g.layer = g.layer.flipped();
        }
        g.shape = g.shape.mapped(map, component.rotation, mirrored);
    }
    for z in &mut board.zones {
        z.outline = z.outline.mapped(map, mirrored);
        for hole in &mut z.holes {
            *hole = hole.mapped(map, mirrored);
        }
    }
    board.components.push(component);
}

pub(super) fn model_point(spec: &Spec, p: Point3) -> Point3 {
    let turn = |a: f64, b: f64, degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (a * cos - b * sin, a * sin + b * cos)
    };
    let [rx, ry, rz] = spec.model.rotation.map(f64::from);
    let offset = spec.model.offset;
    let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
    let (y, z) = turn(y, z, rx);
    let (z, x) = turn(z, x, ry);
    let (x, y) = turn(x, y, rz);
    let up = match spec.placement.side {
        Side::Top => 1.0,
        Side::Bottom => -1.0,
    };
    let (x, y) = turn(
        x + offset.x as f64,
        up * (y + offset.y as f64),
        spec.placement.rotation.into(),
    );
    let at = spec.placement.origin + Point::from_f64(x, y);
    Point3 {
        x: at.x,
        y: at.y,
        z: (up * (z + offset.z as f64)).round() as Coord,
    }
}

/// Names the first part in which `found` is not `expected`.
pub(super) fn difference(expected: &Board, found: &Board) -> Error {
    fn list<T: PartialEq>(name: &str, a: &[T], b: &[T]) -> Option<String> {
        let i = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i))?;
        Some(format!("{name}[{i}]"))
    }
    let part = list("components", &expected.components, &found.components)
        .or_else(|| list("pads", &expected.pads, &found.pads))
        .or_else(|| list("holes", &expected.holes, &found.holes))
        .or_else(|| list("zones", &expected.zones, &found.zones))
        .or_else(|| list("graphics", &expected.graphics, &found.graphics))
        .unwrap_or_else(|| "settings".to_owned());
    Error::new(
        Rule::BoardDiffers,
        Subject::Board(part),
        "is not what the recommendation builds",
    )
}
