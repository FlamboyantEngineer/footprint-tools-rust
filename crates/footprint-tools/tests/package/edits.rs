//! Edits of footprints whose pads share a number, a place or a face.

use ecad_model::board::{Board, Component, Drill, Pad, PadKind, PadShape};
use ecad_model::geometry::{Contour, Point, Polygon, Size, mm};
use ecad_model::layer::{Layer, LayerSpan, Side};
use footprint_tools::component::Pinout;
use footprint_tools::ecad::number_pads;
use footprint_tools::edit::{EditReason, apply, describe, outline};

/// A surface pad with mask and without paste.
fn pad(number: &str, side: Side, at: [f64; 2], size: [f64; 2]) -> Pad {
    let layer = match side {
        Side::Top => Layer::TOP_COPPER,
        Side::Bottom => Layer::BOTTOM_COPPER,
    };
    Pad {
        component: Some(0),
        number: number.into(),
        kind: PadKind::Smd,
        position: Point::from_mm(at[0], at[1]),
        shape: PadShape::Rect,
        size: Size::new(mm(size[0]), mm(size[1])),
        copper: Some(LayerSpan::on(layer)),
        mask: [side == Side::Top, side == Side::Bottom],
        ..Pad::default()
    }
}

fn via(number: &str) -> Pad {
    Pad {
        kind: PadKind::ThroughHole,
        shape: PadShape::Circle,
        copper: Some(LayerSpan::THROUGH),
        drill: Some(Drill {
            diameter: mm(0.3),
            plated: true,
            ..Drill::default()
        }),
        ..pad(number, Side::Top, [0.0; 2], [0.6; 2])
    }
}

/// An opening of the stencil alone.
fn window(number: &str, side: Side, at: [f64; 2], size: [f64; 2]) -> Pad {
    Pad {
        copper: None,
        mask: [false; 2],
        paste: [side == Side::Top, side == Side::Bottom],
        ..pad(number, side, at, size)
    }
}

/// A pad of 3 x 3 mm whose own size is a small anchor.
fn custom(number: &str) -> Pad {
    let [low, high] = [-1.5, 1.5].map(|v| Point::from_mm(v, v));
    Pad {
        shape: PadShape::Custom {
            polygons: vec![Polygon::simple(Contour::rect(low, high))],
        },
        ..pad(number, Side::Top, [0.0; 2], [0.4; 2])
    }
}

fn board(pads: Vec<Pad>) -> Board {
    Board {
        pads,
        components: vec![Component::default()],
        ..Board::default()
    }
}

fn edited(before: &Board, json: &str) -> Result<Board, EditReason> {
    let edit = serde_json::from_str(json).expect(json);
    apply(before, &edit, None).map_err(|e| e.reason)
}

/// The places of the pads, mm along X.
fn places(b: &Board) -> Vec<f64> {
    b.pads.iter().map(|p| p.position.x as f64 / 1e6).collect()
}

/// FP-EDIT-2.2, FP-EDIT-2.9: the largest pad is the one with the most copper, not the largest anchor.
#[test]
fn a_free_form_pad_is_larger_than_the_via_in_it() {
    let b = board(vec![custom("9"), via("9")]);
    let moved = edited(
        &b,
        r#"{"pads":[{"numbers":["9"],"at":[0,0],"shift":[1,0]}]}"#,
    );
    assert_eq!(places(&moved.expect("moves")), [1.0, 0.0]);
    let copied = edited(
        &b,
        r#"{"add_pads":[{"number":"10","like":"9","center":[5,0]}]}"#,
    );
    assert_eq!(copied.expect("copies").pads[2].shape, b.pads[0].shape);
    let mut numbers = b;
    number_pads(&mut numbers);
    assert_eq!(numbers.texts[0].text.style.height, mm(0.8));
}

/// FP-EDIT-2.2, FP-EDIT-2.9: of pads that are as large the first one is copied, and both move.
#[test]
fn equal_pads_on_both_faces_are_told_apart() {
    let size = [1.5, 4.0];
    let faces = [Side::Top, Side::Bottom].map(|s| pad("2", s, [0.0; 2], size));
    let b = board([&faces[..], &[via("2")]].concat());
    let copied = edited(
        &b,
        r#"{"add_pads":[{"number":"3","like":"2","center":[5,0]}]}"#,
    );
    let copied = copied.expect("copies");
    assert_eq!(copied.pads[3].copper, b.pads[0].copper);
    let json = r#"{"pads":[{"numbers":["2"],"at":[0,0],"shift":[1,0]}]}"#;
    assert_eq!(places(&edited(&b, json).expect("moves")), [1.0, 1.0, 0.0]);
}

/// FP-EDIT-2.8, FP-EDIT-2.10, FP-EDIT-4.1, FP-COMP-4.10: stencil windows with the number of their pad.
#[test]
fn a_numbered_window_belongs_to_its_pad() {
    let of = |x: f64| window("9", Side::Top, [x, 0.0], [1.2, 1.2]);
    let b = board(vec![
        pad("9", Side::Top, [0.0; 2], [3.0; 2]),
        of(-0.7),
        of(0.7),
        pad("1", Side::Top, [5.0, 0.0], [1.0; 2]),
    ]);
    let size = r#"{"pads":[{"numbers":["9"],"size":[2.5,2.5]}]}"#;
    assert_eq!(edited(&b, size), Err(EditReason::HasOpenings));
    let with = |change: &str| {
        let json = format!(r#"{{"pads":[{{"numbers":["9"],"at":[0,0],{change}}}]}}"#);
        edited(&b, &json).expect(change)
    };
    assert_eq!(places(&with(r#""shift":[1,0]"#)), [1.0, 0.3, 1.7, 5.0]);
    let renumbered = with(r#""new_number":"8""#);
    let numbers: Vec<_> = renumbered.pads.iter().map(|p| &*p.number).collect();
    assert_eq!(numbers, ["8", "8", "8", "1"]);
    let gone = edited(&b, r#"{"remove_pads":["9"]}"#).expect("goes");
    assert_eq!(places(&gone), [5.0]);
    let json = r#"{"add_pads":[{"number":"7","like":"9","center":[0,5]}]}"#;
    let copied = edited(&b, json).expect("copies");
    assert_eq!(copied.pads.iter().filter(|p| p.number == "7").count(), 3);

    assert_eq!(outline(&b).lands.len(), 2);
    let ids: Vec<_> = (Pinout::of_board(&b).contacts.into_iter())
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, ["9", "1"]);
    let openings: Vec<_> = describe(&b).pads.iter().map(|p| p.opening).collect();
    assert_eq!(openings, [false, true, true, false]);

    // One beside the pad is a pad of its own, and another kind.
    let apart = board(vec![
        pad("9", Side::Top, [0.0; 2], [3.0; 2]),
        window("9", Side::Top, [4.0, 0.0], [1.0; 2]),
    ]);
    assert_eq!(edited(&apart, size), Err(EditReason::AmbiguousPad));
    assert_eq!(outline(&apart).lands.len(), 1);
}

/// FP-EDIT-2.10: an opening belongs to a pad with copper on its face.
#[test]
fn a_window_follows_the_pad_of_its_own_face() {
    for bottom in [3.9, 4.0] {
        let b = board(vec![
            pad("A1", Side::Top, [0.0; 2], [1.0, 4.0]),
            pad("B1", Side::Bottom, [0.0; 2], [1.0, bottom]),
            window("", Side::Top, [0.0; 2], [0.8, 3.0]),
            window("", Side::Bottom, [0.0; 2], [0.8, 2.0]),
        ]);
        let shift = |n: &str| format!(r#"{{"pads":[{{"numbers":["{n}"],"shift":[3,0]}}]}}"#);
        let of = |n: &str| places(&edited(&b, &shift(n)).expect("moves"));
        assert_eq!(of("A1"), [3.0, 0.0, 3.0, 0.0]);
        assert_eq!(of("B1"), [0.0, 3.0, 0.0, 3.0]);
        let gone = edited(&b, r#"{"remove_pads":["B1"]}"#).expect("goes");
        assert_eq!(gone.pads, [b.pads[0].clone(), b.pads[2].clone()]);
        let size = r#"{"pads":[{"numbers":["A1"],"size":[0.5,1]}]}"#;
        assert_eq!(edited(&b, size), Err(EditReason::HasOpenings));
    }
}

/// FP-EDIT-2.10: an opening with a wide margin is that of the one pad in it, and one over several is of none.
#[test]
fn an_opening_around_a_pad_belongs_to_it_alone() {
    let mask = |size: [f64; 2]| Pad {
        mask: [true, false],
        paste: [false; 2],
        ..window("", Side::Top, [0.0; 2], size)
    };
    let pads = [0.0, 2.0].map(|x| {
        pad(
            if x > 0.0 { "2" } else { "1" },
            Side::Top,
            [x, 0.0],
            [1.0; 2],
        )
    });
    let json = r#"{"pads":[{"numbers":["1"],"shift":[0,3]}]}"#;
    for (size, follows) in [([1.5, 1.5], true), ([6.0, 2.0], false)] {
        let b = board([&pads[..], &[mask(size)]].concat());
        let after = edited(&b, json).expect("moves");
        assert_eq!(after.pads[2].position.y == mm(3.0), follows, "{size:?}");
    }
}
