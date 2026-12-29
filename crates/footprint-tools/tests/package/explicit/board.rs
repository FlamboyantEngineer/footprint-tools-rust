//! Boards of footprints: the reference text, and the board around free-form pads.

use std::collections::BTreeMap;

use ecad_model::board::{Board, Component, Pad, PadShape, TextRole};
use ecad_model::geometry::{Contour, Point, Polygon, Shape, Size, mm};
use ecad_model::layer::{Layer, LayerSpan, Side};
use footprint_tools::{Generated, Pick, Settings, Spec, ecad, generate_with};

fn generate(text: &str) -> Generated {
    let spec = Spec::from_toml(text).expect("a spec");
    generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default()).expect("generates")
}

/// FP-FILE-3.6: no drawing of the board shows the name of a variable.
#[test]
fn the_reference_text_is_the_designator() {
    let g = generate("jedec = 'SOT-23'");
    let board = ecad::to_board(&g.footprint, Vec::new());
    let designator = &board.components[0].designator;
    let plain: Vec<&str> = (board.texts.iter())
        .filter(|t| t.role == TextRole::Plain)
        .map(|t| t.text.text.as_str())
        .collect();
    assert_eq!(plain, [designator]);
    assert!(board.texts.iter().all(|t| !t.text.text.contains('$')));
}

/// FP-FILE-3.4: the reference and an asymmetric silkscreen extend past the courtyard.
#[test]
fn a_courtyard_does_not_clip_the_print_on_either_face() {
    let mut fp = generate("jedec = 'SOT-23'").footprint;
    let label = fp.fields.iter_mut().find(|f| f.text == "REF**").unwrap();
    label.at = [0.0, 20.0];
    label.height = 1.0;
    let mut silk = ecad::to_board(&fp, vec![]).graphics[0].clone();
    silk.layer = Layer::Silkscreen(Side::Bottom);
    silk.shape = Shape::Line {
        start: Point::from_mm(-9.0, 0.0),
        end: Point::ZERO,
    };
    silk.stroke.width = mm(0.4);
    fp.artwork.push(silk);
    let mounted = ecad::preview_board(&fp, vec![], 1.0);
    let edge = mounted.outlines[0].bbox();
    assert_eq!(edge.min.x, mm(-10.2));
    assert!(edge.max.y >= mm(21.5));
    assert_eq!(mounted.thickness, mm(1.6));
}

/// FP-FILE-3.4: the pads alone do not give the size of a library footprint.
#[test]
fn a_turned_reference_counts_but_hidden_and_fabrication_text_do_not() {
    let mut b = ecad::library_board(&generate("jedec = 'SOT-23'"));
    b.graphics.clear();
    for text in &mut b.texts {
        text.text.position = Point::from_mm(100.0, 100.0);
    }
    let reference = b
        .texts
        .iter_mut()
        .find(|t| t.role == TextRole::Designator)
        .unwrap();
    reference.text.position = Point::from_mm(0.0, 10.0);
    reference.text.rotation = 90.0;
    reference.text.style.width = mm(2.0);
    let mut hidden = reference.clone();
    hidden.text.visible = false;
    hidden.text.position = Point::from_mm(-100.0, -100.0);
    b.texts.push(hidden);
    let edge = ecad::mounted(b, 1.0).outlines[0].bbox();
    assert!(edge.max.y > mm(15.0) && edge.max.y < mm(20.0));
    assert!(edge.min.y > mm(-10.0));
}

/// FP-FILE-3.4: openings also need board under them on the component and solder sides.
#[test]
fn enlarged_mask_and_paste_extend_the_board() {
    let mut p = pad("1", [0.0, 0.0], [2.0, 1.0]);
    p.mask = [false, true];
    p.mask_margin = Some(mm(0.3));
    p.paste_margin_ratio = Some(0.2);
    let edge = ecad::mounted(board(vec![p]), 0.5).outlines[0].bbox();
    assert_eq!(edge.max, Point::from_mm(1.9, 1.3));
}

fn pad(number: &str, at: [f64; 2], size: [f64; 2]) -> Pad {
    Pad {
        component: Some(0),
        number: number.into(),
        position: Point::from_mm(at[0], at[1]),
        shape: PadShape::Rect,
        size: Size::new(mm(size[0]), mm(size[1])),
        copper: Some(LayerSpan {
            from: Layer::TOP_COPPER,
            to: Layer::TOP_COPPER,
        }),
        mask: [true, false],
        paste: [true, false],
        ..Pad::default()
    }
}

fn board(pads: Vec<Pad>) -> Board {
    Board {
        copper_layer_count: 2,
        pads,
        components: vec![Component {
            footprint: "X".into(),
            ..Component::default()
        }],
        ..Board::default()
    }
}

fn lopsided() -> Board {
    let custom = |number: &str, at: [f64; 2], from: f64, to: f64| Pad {
        shape: PadShape::Custom {
            polygons: vec![Polygon::simple(Contour::rect(
                Point::from_mm(from, -0.25),
                Point::from_mm(to, 0.25),
            ))],
        },
        ..pad(number, at, [0.5, 0.5])
    };
    board(vec![
        custom("1", [1.0, 0.0], -0.25, 3.0),
        custom("2", [-1.0, 0.0], -3.0, 0.25),
        custom("3", [1.0, 2.0], -0.25, 3.0),
    ])
}

/// FP-FILE-3.4: the preview's board holds all of the copper.
#[test]
fn the_preview_board_is_larger_than_free_form_and_turned_pads() {
    let around = |b: Board| {
        let o = ecad::mounted(b, 0.5).outlines[0].bbox();
        [o.min.x, o.min.y, o.max.x, o.max.y]
    };
    assert_eq!(
        around(lopsided()),
        [-4.5, -0.75, 4.5, 2.75].map(mm),
        "custom pads"
    );
    let turned = Pad {
        rotation: 45.0,
        ..pad("1", [0.0, 0.0], [2.0, 2.0])
    };
    let [x0, _, x1, _] = around(board(vec![turned]));
    let reach = mm(2.0_f64.sqrt() + 0.5);
    assert!((x1 - reach).abs() < 10 && (x0 + reach).abs() < 10);
}
