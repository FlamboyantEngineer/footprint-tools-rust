//! Conversion to `ecad-model`: a board holding the footprint as one component at the origin,
//! the form the KiCad and Altium writers and the viewers take.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::board::{
    Board, BoardText, Component, Drill, Graphic, Hole, Model3d, ModelFormat, ModelSource, Pad,
    PadCopper, PadKind, PadShape, TextRole,
};
use ecad_model::geometry::{
    BBox, Contour, HAlign, Point, Polygon, Shape, Size, Stroke, Text, TextStyle, VAlign, mm,
};
use ecad_model::layer::{Layer, LayerSpan, Side};

use crate::footprint::{self, Draw, FieldRole, Footprint};
use crate::inside;
use crate::package::{Aperture, HoleSlot, Land, LandShape};
use crate::solid::Material;
use crate::spec::MountingHole;

fn pt(p: [f64; 2]) -> Point {
    Point::from_mm(p[0], p[1])
}

fn size(s: [f64; 2]) -> Size {
    Size {
        width: mm(s[0]),
        height: mm(s[1]),
    }
}

fn layer(l: footprint::Layer) -> Layer {
    match l {
        footprint::Layer::Silk => Layer::Silkscreen(Side::Top),
        footprint::Layer::Fab => Layer::Fabrication(Side::Top),
        footprint::Layer::Courtyard => Layer::Courtyard(Side::Top),
    }
}

/// Corner radius of a round-rectangle land: the ratio of the shorter side. The generators have
/// capped the usual ratio at 0.25 mm already; a radius that a spec states is as large as it says.
pub fn corner_radius(land: &Land, ratio: f64) -> f64 {
    ratio * land.size[0].min(land.size[1])
}

fn pad_shape(l: &Land) -> PadShape {
    match &l.shape {
        LandShape::Rect => PadShape::Rect,
        LandShape::RoundRect(k) => PadShape::RoundRect {
            corner_radius: mm(corner_radius(l, *k)),
        },
        LandShape::Oval => PadShape::Oval,
        LandShape::Circle => PadShape::Circle,
        LandShape::Chamfered {
            chamfer,
            corners,
            radius,
        } => PadShape::Chamfered {
            chamfer: mm(*chamfer),
            corners: *corners,
            corner_radius: mm(*radius),
        },
        LandShape::Polygon(p) => PadShape::Custom {
            polygons: vec![Polygon::simple(contour(p))],
        },
        LandShape::Ring(inner) => {
            let [outline, hole] = LandShape::ring_outlines(l.size[0], *inner);
            PadShape::Custom {
                polygons: vec![Polygon {
                    outline: contour(&outline),
                    holes: vec![contour(&hole)],
                }],
            }
        }
    }
}

/// The designator of a part that is not on a board yet.
const DESIGNATOR: &str = "REF**";

const TOP: LayerSpan = LayerSpan {
    from: Layer::TOP_COPPER,
    to: Layer::TOP_COPPER,
};

/// The pads of a land: the land itself and a pad without copper for every mask or paste
/// opening of its own shape.
pub fn pads(l: &Land) -> Vec<Pad> {
    let mut out = Vec::new();
    let through = l.drill.is_some();
    out.push(Pad {
        component: Some(0),
        number: l.number.clone(),
        kind: if through {
            PadKind::ThroughHole
        } else {
            PadKind::Smd
        },
        position: pt(l.center),
        rotation: l.rotation,
        shape: pad_shape(l),
        size: size(l.size),
        copper: Some(if through { LayerSpan::THROUGH } else { TOP }),
        mask: match (through, &l.mask) {
            (true, _) => [true, true],
            (false, mask) => [mask.is_none(), false],
        },
        paste: [!through && l.paste.is_none(), false],
        mask_margin: l.mask_margin.map(mm),
        paste_margin: (l.paste_margin != 0.0 && l.paste.is_none()).then(|| mm(l.paste_margin)),
        drill: l.drill.map(|d| Drill {
            plated: true,
            ..drill(d, l.slot)
        }),
        ..Pad::default()
    });
    let mut aperture = |a: &Aperture, mask: bool, paste: bool| {
        let o = l.opening(a);
        out.push(Pad {
            component: Some(0),
            number: String::new(),
            kind: PadKind::Smd,
            position: pt(o.center),
            rotation: o.rotation,
            shape: pad_shape(&o),
            size: size(o.size),
            copper: None,
            mask: [mask, false],
            paste: [paste, false],
            mask_margin: mask.then_some(0),
            ..Pad::default()
        });
    };
    let openings = l.paste.as_deref().unwrap_or_default();
    // Mask and paste of one shape make one pad.
    let shared = l
        .mask
        .as_ref()
        .filter(|m| openings == std::slice::from_ref(*m));
    if let Some(m) = &l.mask {
        aperture(m, true, shared.is_some());
    }
    if shared.is_none() {
        for a in openings {
            aperture(a, false, true);
        }
    }
    out
}

/// Indices in `board.pads` for the physical pin numbers of a single footprint.
///
/// A pin can have several lands or share its number with thermal vias. Return every
/// matching copper pad in board order, skipping unplated holes and apertures.
/// Numbers match exactly, including case and leading zeroes. Blank numbers are ignored.
/// The indices also apply after [`mounted`] adds the preview board outline.
pub fn pads_for_pins(board: &Board, numbers: &[String]) -> BTreeSet<usize> {
    let wanted: BTreeSet<&str> = numbers
        .iter()
        .map(String::as_str)
        .filter(|n| !n.trim().is_empty())
        .collect();
    if wanted.is_empty() {
        return BTreeSet::new();
    }
    board
        .pads
        .iter()
        .enumerate()
        .filter(|(_, pad)| {
            pad.kind != PadKind::NonPlated
                && pad.copper.is_some()
                && wanted.contains(pad.number.as_str())
        })
        .map(|(index, _)| index)
        .collect()
}

/// A hole of `diameter`, or a slot of that width.
fn drill(diameter: f64, slot: Option<HoleSlot>) -> Drill {
    Drill {
        diameter: mm(diameter),
        slot_length: slot.map(|s| mm(s.length)),
        slot_rotation: slot.map_or(0.0, |s| s.rotation),
        ..Drill::default()
    }
}

/// The pad of an unplated hole; `None` for one without a size.
pub(crate) fn hole_pad(h: &MountingHole) -> Option<Pad> {
    let hole = Hole {
        position: pt(h.at),
        drill: drill(h.diameter, h.slot()),
        ..Hole::default()
    };
    Some(Pad {
        component: Some(0),
        ..hole.bare_pad()?
    })
}

fn contour(points: &[[f64; 2]]) -> Contour {
    let pts: Vec<Point> = points.iter().copied().map(pt).collect();
    Contour::from_points(&pts)
}

/// The footprint with its 3D model inside as a STEP file, ready for a library writer.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::{Pick, Spec, ecad, generate};
///
/// let spec = Spec::from_toml("jedec = 'SOT-23'")?;
/// let board = ecad::library_board(&generate(&spec, Pick::Nom, &BTreeMap::new())?);
/// assert_eq!(board.pads.len(), 3);
/// assert_eq!(board.components[0].models.len(), 1);
/// # Ok::<(), footprint_tools::Error>(())
/// ```
pub fn library_board(g: &crate::Generated) -> Board {
    to_board(&g.footprint, vec![step_model(g, "")])
}

/// The model of a package with something inside, for [`Component::analysis_models`]: a STEP file
/// named as the KiCad reader finds it, without the markings. `None` when nothing is drawn inside, as in a
/// ceramic capacitor, whose shown model is a block already.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::{Pick, Spec, ecad, generate};
///
/// let spec = Spec::from_toml("jedec = 'SOT-23'")?;
/// let make = |spec: &Spec| generate(spec, Pick::Nom, &BTreeMap::new());
/// let mut board = ecad::library_board(&make(&spec.for_rendering())?);
/// let detailed = ecad::analysis_model(&make(&spec.for_analysis())?);
/// board.components[0].analysis_models.extend(detailed);
/// assert_eq!(board.components[0].analysis_models.len(), 1);
/// # Ok::<(), footprint_tools::Error>(())
/// ```
pub fn analysis_model(g: &crate::Generated) -> Option<Model3d> {
    if !inside::is_drawn(&g.package, &g.model.solids) {
        return None;
    }
    let mut plain = g.clone();
    plain.model.markings.clear();
    (plain.model.solids).retain(|s| !s.sheet && s.material != Material::Marking);
    Some(step_model(&plain, ".analysis"))
}

/// The STEP file of a generated model, with `mark` in its name.
fn step_model(g: &crate::Generated, mark: &str) -> Model3d {
    let info = crate::export::step::StepInfo {
        name: g.footprint.name.clone(),
        description: g.footprint.description.clone(),
        timestamp: String::new(),
    };
    let step = crate::export::step::write(&g.model, &info);
    let name = crate::export::safe_name(&g.footprint.name);
    Model3d {
        source: ModelSource::Embedded {
            name: format!("{name}{mark}.step"),
            data: step.into_bytes().into(),
        },
        format: ModelFormat::Step,
        ..Model3d::from_path("")
    }
}

/// The footprint as a board with one component at the origin. `models` are attached to the
/// component as given.
pub fn to_board(fp: &Footprint, models: Vec<Model3d>) -> Board {
    let mut board = Board {
        copper_layer_count: 2,
        ..Board::default()
    };
    let mut component = Component {
        designator: DESIGNATOR.into(),
        value: fp.name.clone(),
        footprint: fp.name.clone(),
        height: Some(mm(fp.height)),
        models,
        ..Component::default()
    };
    if !fp.description.is_empty() {
        component
            .properties
            .insert("description".into(), fp.description.clone());
    }
    if !fp.tags.is_empty() {
        component
            .properties
            .insert("tags".into(), fp.tags.join(" "));
    }
    board.components.push(component);
    for l in &fp.lands {
        board.pads.extend(pads(l));
    }
    // An unplated hole is a pad without copper around it, the form footprint libraries have.
    board.pads.extend(fp.holes.iter().filter_map(hole_pad));
    for d in &fp.draws {
        let (l, shape, width, filled) = match d {
            Draw::Line {
                layer: l,
                a,
                b,
                width,
            } => (
                *l,
                Shape::Line {
                    start: pt(*a),
                    end: pt(*b),
                },
                *width,
                false,
            ),
            Draw::Circle {
                layer: l,
                center,
                radius,
                width,
                filled,
            } => (
                *l,
                Shape::Circle {
                    center: pt(*center),
                    radius: mm(*radius),
                },
                *width,
                *filled,
            ),
            Draw::Polygon {
                layer: l,
                points,
                width,
            } => (
                *l,
                Shape::Polygon(Polygon::simple(contour(points))),
                *width,
                false,
            ),
        };
        board.graphics.push(Graphic {
            id: None,
            layer: layer(l),
            shape,
            stroke: Stroke {
                width: mm(width),
                ..Stroke::default()
            },
            filled,
            component: Some(0),
            net: None,
            clear: false,
            keepout: None,
        });
    }
    board.graphics.extend(fp.artwork.iter().cloned());
    for f in &fp.fields {
        let role = match f.role {
            FieldRole::Reference => TextRole::Designator,
            FieldRole::Value => TextRole::Value,
            FieldRole::FabReference => TextRole::Plain,
        };
        board.texts.push(BoardText {
            id: None,
            layer: layer(f.layer),
            text: Text {
                // The variable is a form of the file: a board holds what it stands for, as the
                // KiCad reader gives it, and the KiCad writer writes the variable again.
                text: match f.role {
                    FieldRole::FabReference => DESIGNATOR.to_owned(),
                    FieldRole::Reference | FieldRole::Value => f.text.clone(),
                },
                position: pt(f.at),
                rotation: 0.0,
                style: TextStyle {
                    height: mm(f.height),
                    width: mm(f.height),
                    thickness: mm(f.line),
                    h_align: HAlign::Center,
                    v_align: VAlign::Middle,
                    ..TextStyle::default()
                },
                visible: true,
            },
            role,
            component: Some(0),
            knockout: false,
            frame: None,
        });
    }
    board
}

/// The box around a pad as it lies on the board: its copper or opening on every layer, its hole.
pub(crate) fn pad_bounds(p: &Pad) -> BBox {
    let mut b = BBox::EMPTY;
    let base = PadCopper {
        shape: p.shape.clone(),
        size: p.size,
        offset: Point::ZERO,
    };
    for copper in std::iter::once(&base).chain(p.layer_overrides.iter().map(|(_, c)| c)) {
        for polygon in p.placed_polygons(copper, 0) {
            b.union(&polygon.outline.bbox());
        }
    }
    if let Some(drill) = &p.drill {
        b.union(&drill.contour(p.position, p.rotation).bbox());
    }
    b
}

/// Writes the number of every pad on it, in place of the texts on the board, for a picture in which
/// the pins are compared with a datasheet. Of several pads with one number, as an exposed pad and
/// its vias, the largest gets it.
pub fn number_pads(board: &mut Board) {
    let area = |p: &Pad| i128::from(p.size.width) * i128::from(p.size.height);
    let mut largest: BTreeMap<&str, &Pad> = BTreeMap::new();
    for pad in board.pads.iter().filter(|p| !p.number.is_empty()) {
        let best = largest.entry(&pad.number).or_insert(pad);
        if area(pad) > area(best) {
            *best = pad;
        }
    }
    let texts = largest.into_values().map(|pad| {
        let height = (pad.size.width.min(pad.size.height) * 7 / 10).clamp(mm(0.15), mm(0.8));
        BoardText {
            id: None,
            layer: Layer::Silkscreen(Side::Top),
            text: Text {
                text: pad.number.clone(),
                position: pad.position,
                rotation: 0.0,
                style: TextStyle {
                    height,
                    width: height,
                    thickness: height / 7,
                    h_align: HAlign::Center,
                    v_align: VAlign::Middle,
                    ..TextStyle::default()
                },
                visible: true,
            },
            role: TextRole::Plain,
            component: None,
            knockout: false,
            frame: None,
        }
    });
    board.texts = texts.collect();
}

/// The footprint on a 1.6 mm thick preview board with `margin_mm` beyond the courtyard
/// and the artwork on both faces, including the reference designator.
pub fn preview_board(fp: &Footprint, models: Vec<Model3d>, margin_mm: f64) -> Board {
    mounted(to_board(fp, models), margin_mm)
}

/// A footprint as a library reader gives it, on a small board like that of [`preview_board`].
pub fn mounted(mut board: Board, margin_mm: f64) -> Board {
    // Board::bbox stops at an existing outline. Measure the primitives as well, and
    // keep long fabrication labels off the board that carries the printed artwork.
    let outlines = std::mem::take(&mut board.outlines);
    let texts = std::mem::take(&mut board.texts);
    let mut bbox = board.bbox();
    board.texts = texts;
    for outline in outlines.iter().filter(|o| !o.is_empty()) {
        bbox.union(&outline.bbox());
    }
    for t in &board.texts {
        if !t.text.visible
            || !matches!(
                t.layer,
                Layer::Silkscreen(_)
                    | Layer::Copper(_)
                    | Layer::SolderMask(_)
                    | Layer::SolderPaste(_)
            )
        {
            continue;
        }
        bbox.union(&t.estimated_bbox());
        // A row of wide glyphs can exceed the estimate even after adding the margin.
        if let Some(ink) = ecad_draw::board::board_text_prim(t).stroke_bounds() {
            bbox.include(pt(ink.min.map(f64::from)));
            bbox.include(pt(ink.max.map(f64::from)));
        }
    }
    for pad in &board.pads {
        for side in [Side::Top, Side::Bottom] {
            if pad.mask_open(side) {
                let margin = pad.mask_margin.unwrap_or_default();
                for p in pad.placed_polygons(&pad.mask_geometry(side), margin) {
                    bbox.union(&p.outline.bbox());
                }
            }
            for p in pad.paste_polygons(side) {
                bbox.union(&p.outline.bbox());
            }
        }
    }
    if !bbox.is_empty() {
        let margin = Point::from_mm(margin_mm, margin_mm);
        board
            .outlines
            .push(Contour::rect(bbox.min - margin, bbox.max + margin));
    }
    board.thickness = mm(1.6);
    board
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pick, Spec, generate};
    use std::collections::BTreeMap;

    /// FP-FILE-3.7. Four paste windows lie between the exposed pad and its thermal via.
    #[test]
    fn pads_for_pins_keep_their_indices_across_previews() {
        let spec = Spec::from_toml(
            r#"
            jedec = "QFN-32-5x5-0.5"
            [pins.exposed]
            paste_grid = [2, 2]
            vias = { drill = 0.3, diameter = 0.6, positions = [[0.0, 0.0]] }
            "#,
        )
        .unwrap();
        let made = generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap();
        let board = library_board(&made);
        let numbers = ["33".to_owned()];
        let indices = pads_for_pins(&board, &numbers);
        assert_eq!(indices, BTreeSet::from([32, 37]));
        assert_eq!(board.pads[32].kind, PadKind::Smd);
        assert_eq!(board.pads[37].kind, PadKind::ThroughHole);
        for preview in [
            mounted(board, 1.0),
            preview_board(&made.footprint, Vec::new(), 1.0),
        ] {
            assert_eq!(pads_for_pins(&preview, &numbers), indices);
        }
    }

    /// FP-FILE-3.7. A stack can name several pads and a split land can repeat a number.
    #[test]
    fn pads_for_pins_match_exact_numbers_on_electrical_pads() {
        let pad = |number: &str| Pad {
            number: number.to_owned(),
            ..Pad::default()
        };
        let board = Board {
            pads: vec![
                pad("1"),
                pad("01"),
                pad("a1"),
                pad("A1"),
                pad(""),
                pad(" "),
                Pad {
                    kind: PadKind::NonPlated,
                    ..pad("01")
                },
                Pad {
                    copper: None,
                    paste: [true, false],
                    ..pad("A1")
                },
                Pad {
                    kind: PadKind::Connector,
                    ..pad("A1")
                },
            ],
            ..Board::default()
        };
        let pins = ["A1", "01", "A1", "", " ", "missing"].map(String::from);
        assert_eq!(pads_for_pins(&board, &pins), BTreeSet::from([1, 3, 8]));
        assert!(pads_for_pins(&board, &[]).is_empty());
        assert!(pads_for_pins(&board, &["A1 ".into()]).is_empty());
    }
}
