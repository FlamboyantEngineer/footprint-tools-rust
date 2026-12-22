//! Boards of footprints: the reference text, and the board around free-form pads.

use std::collections::BTreeMap;

use ecad_model::board::{Board, Component, Pad, PadShape, TextRole};
use ecad_model::geometry::{Contour, Point, Polygon, Size, mm};
use ecad_model::layer::{Layer, LayerSpan};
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
