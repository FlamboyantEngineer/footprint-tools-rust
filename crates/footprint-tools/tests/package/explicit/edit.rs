//! Edits of library footprints: vias, pad stacks, stencil windows, impossible values.

use crate::common::make;
use ecad_model::board::{Board, Component, Drill, Pad, PadCopper, PadKind, PadShape};
use ecad_model::geometry::{Point, Size, mm};
use ecad_model::layer::{Layer, LayerSpan};
use footprint_tools::ecad;
use footprint_tools::edit::{Change, FootprintEdit, PadChange, apply, changes, diff};

fn made(text: &str) -> Board {
    ecad::to_board(&make(text).footprint, Vec::new())
}

fn edited(b: &Board, json: &str) -> Result<Board, String> {
    let edit: FootprintEdit = serde_json::from_str(json).expect("an edit");
    apply(b, &edit, None).map_err(|e| e.to_string())
}

fn refused(b: &Board, json: &str, why: &str) {
    let e = edited(b, json).expect_err(json);
    assert!(e.contains(why), "{json}: {e}");
}

fn exposed(vias: &str) -> Board {
    made(&format!(
        "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\nvias = {{ drill = 0.3, diameter = 0.6, pitch = {vias} }}\n"
    ))
}

/// FP-EDIT-2.8: whichever pads are named beside it, an exposed pad and its vias stay apart.
#[test]
fn vias_do_not_get_the_size_of_pads() {
    let b = exposed("1.1");
    for numbers in [r#"["33"]"#, r#"["1","33"]"#, r#"["33","1"]"#, r#"["*"]"#] {
        for look in [
            r#""size":[0.8,0.2]"#,
            r#""shape":"rect""#,
            r#""corner":0.1"#,
        ] {
            let json = format!(r#"{{"pads":[{{"numbers":{numbers},{look}}}]}}"#);
            refused(&b, &json, "pads 33 of different kinds");
        }
    }
    // What does not depend on the kind is for all.
    let moved =
        edited(&b, r#"{"pads":[{"numbers":["*"],"shift":[1,0]}]}"#).expect("a shift is for all");
    assert_eq!(moved.pads.len(), b.pads.len());
    assert!((b.pads.iter().zip(&moved.pads)).all(|(a, b)| b.position.x == a.position.x + mm(1.0)));
}

/// FP-EDIT-2.2: with a via in the middle of the exposed pad, the pad is meant.
#[test]
fn at_chooses_the_pad_over_a_via_in_its_middle() {
    fn of(b: &Board, kind: PadKind) -> Vec<&Pad> {
        b.pads
            .iter()
            .filter(|p| p.number == "33" && p.kind == kind)
            .collect()
    }
    for (pitch, vias) in [("1.1", 9), ("1.5", 4)] {
        let b = exposed(pitch);
        let a = edited(
            &b,
            r#"{"pads":[{"numbers":["33"],"at":[0,0],"size":[3,2.9]}]}"#,
        )
        .expect("one pad");
        let pads = of(&a, PadKind::Smd);
        assert_eq!(pads.len(), 1);
        assert_eq!(pads[0].size, Size::new(mm(3.0), mm(2.9)));
        let holes = of(&a, PadKind::ThroughHole);
        assert_eq!(holes.len(), vias);
        assert_eq!(holes, of(&b, PadKind::ThroughHole));
    }
}

fn pad(number: &str, x: f64, size: f64) -> Pad {
    Pad {
        component: Some(0),
        number: number.into(),
        position: Point::from_mm(x, 0.0),
        shape: PadShape::Rect,
        size: Size::new(mm(size), mm(size)),
        copper: Some(LayerSpan::on(Layer::TOP_COPPER)),
        ..Pad::default()
    }
}

fn through(number: &str, x: f64, size: f64, drill: f64) -> Pad {
    Pad {
        kind: PadKind::ThroughHole,
        copper: Some(LayerSpan::THROUGH),
        drill: Some(Drill {
            diameter: mm(drill),
            plated: true,
            ..Drill::default()
        }),
        ..pad(number, x, size)
    }
}

fn board(pads: Vec<Pad>) -> Board {
    Board {
        copper_layer_count: 2,
        pads,
        components: vec![Component::default()],
        ..Board::default()
    }
}

/// FP-EDIT-2.1, FP-EDIT-2.2, FP-EDIT-2.9: each lookup uses the original footprint.
#[test]
fn repeated_numbers_and_later_edits_keep_the_original_targets() {
    let b = board(vec![
        pad("1", -2.0, 1.0),
        pad("1", -1.0, 0.6),
        pad("2", 2.0, 0.7),
    ]);
    let after = edited(
        &b,
        r#"{
        "pads":[
            {"numbers":["2","1","1"],"shift":[1,0]},
            {"numbers":["1"],"at":[-2,0],"new_number":"2"},
            {"numbers":["2"],"new_number":"3"}
        ],
        "add_pads":[{"number":"4","like":"1","center":[4,0]}],
        "remove_pads":["2"]
    }"#,
    )
    .unwrap();
    assert_eq!(
        after.pads,
        [pad("2", -1.0, 1.0), pad("1", 0.0, 0.6), pad("4", 4.0, 1.0),]
    );
}

/// FP-EDIT-2.2: shrinking the exposed pad cannot redirect the next edit to its via.
#[test]
fn at_keeps_the_original_pad_after_a_resize() {
    let via = through("1", 0.0, 0.6, 0.3);
    let b = board(vec![pad("1", 0.0, 1.0), via.clone()]);
    let after = edited(
        &b,
        r#"{"pads":[
            {"numbers":["1"],"at":[0,0],"size":[0.5,0.5]},
            {"numbers":["1"],"at":[0,0],"new_number":"2"}
        ]}"#,
    )
    .unwrap();
    assert_eq!(after.pads, [pad("2", 0.0, 0.5), via]);
}

/// FP-EDIT-4.2, FP-EDIT-4.4: a copy is a separate pad, even at the same position.
#[test]
fn coincident_pads_are_matched_once_each() {
    let b = board(vec![pad("1", 0.0, 1.0), pad("2", 1.0, 0.5)]);
    let mut two = b.clone();
    two.pads.reverse();
    two.pads.push(b.pads[0].clone());
    assert_eq!(changes(&b, &two), ["Pad 1: added"]);
    assert_eq!(changes(&two, &b), ["Pad 1: removed"]);

    let mut changed = two.clone();
    changed.pads[1].position = Point::from_mm(0.5, 0.0);
    assert_eq!(
        diff(&two, &changed),
        [Change::Pads {
            numbers: vec!["1".to_owned()],
            unnumbered: 0,
            what: vec![PadChange::Moved([0.5, 0.0])],
        }]
    );
}

/// Moving between distant coordinates can span more than a signed coordinate.
#[test]
fn a_move_can_span_the_whole_coordinate_range() {
    let mut b = board(vec![pad("1", 0.0, 1.0)]);
    b.pads[0].position.x = i64::MIN;
    let mut after = b.clone();
    after.pads[0].position.x = i64::MAX;
    refused(
        &after,
        r#"{"pads":[{"numbers":["1"],"shift":[1,0]}]}"#,
        "out of range",
    );
    for extreme in [&b, &after] {
        refused(
            extreme,
            r#"{"pads":[{"numbers":["1"],"outward":1}]}"#,
            "out of range",
        );
    }
    assert_eq!(
        diff(&b, &after),
        [Change::Pads {
            numbers: vec!["1".to_owned()],
            unnumbered: 0,
            what: vec![PadChange::Moved([u64::MAX as f64 / 1_000_000.0, 0.0])],
        }]
    );
}

fn slotted_board() -> Board {
    let mut p = through("1", 0.0, 2.0, 0.6);
    let drill = p.drill.as_mut().unwrap();
    drill.slot_length = Some(mm(1.2));
    drill.slot_rotation = -45.0;
    board(vec![p])
}

/// FP-EDIT-4.2. Match equivalent rotations before pairing changed pads by number.
#[test]
fn coincident_slots_match_after_reordering_and_equivalent_turns() {
    let mut b = slotted_board();
    let mut larger = b.pads[0].clone();
    larger.size = Size::new(mm(3.0), mm(3.0));
    b.pads.push(larger);
    let mut after = b.clone();
    after.pads.reverse();
    for p in &mut after.pads {
        p.rotation += 360.0;
        p.drill.as_mut().unwrap().slot_rotation += 180.0;
    }
    assert_eq!(diff(&b, &after), []);
    after.pads[1].mask[0] = !after.pads[1].mask[0];
    assert_eq!(
        diff(&b, &after),
        [Change::Pads {
            numbers: vec!["1".to_owned()],
            unnumbered: 0,
            what: vec![PadChange::Other],
        }]
    );
}

/// FP-EDIT-2.7, FP-EDIT-4.2: only a change to the axis on the footprint counts.
#[test]
fn a_slot_keeps_its_axis_after_a_half_turn_or_compensating_turns() {
    let b = slotted_board();
    let mut same = b.clone();
    same.pads[0].drill.as_mut().unwrap().slot_rotation = 135.0;
    assert_eq!(diff(&b, &same), []);
    refused(
        &b,
        r#"{"pads":[{"numbers":["1"],"slot_rotation":135}]}"#,
        "changes nothing",
    );
    let turned = edited(
        &b,
        r#"{"pads":[{"numbers":["1"],"rotation":90,"slot_rotation":-135}]}"#,
    )
    .unwrap();
    assert_eq!(changes(&b, &turned), ["Pad 1: turned from 0 to 90 degrees"]);
}

/// FP-EDIT-4.2: a library may write the same slot angle in another range.
#[test]
fn a_whole_turn_does_not_change_a_slot() {
    let b = slotted_board();
    let mut after = b.clone();
    after.pads[0].drill.as_mut().unwrap().slot_rotation = 315.0;
    assert_eq!(diff(&b, &after), []);
    assert_eq!(changes(&b, &after), Vec::<String>::new());
    after.pads[0].rotation = 360.0 - 1e-10;
    assert_eq!(diff(&b, &after), []);
    refused(
        &b,
        r#"{"pads":[{"numbers":["1"], "rotation":359.9999999999}]}"#,
        "changes nothing",
    );
    after.pads[0].rotation = 180.0;
    assert_eq!(changes(&b, &after), ["Pad 1: turned from 0 to 180 degrees"]);
    after.pads[0].rotation = 90.0;
    assert_eq!(
        changes(&b, &after),
        ["Pad 1: slot 0.600 x 1.200 mm at 45.000 degrees, turned from 0 to 90 degrees"]
    );
    after.pads[0].rotation = 0.0;
    after.pads[0].drill.as_mut().unwrap().offset = Point::from_mm(0.1, 0.0);
    assert!(
        matches!(&diff(&b, &after)[..], [Change::Pads { what, .. }] if matches!(what[..], [PadChange::Hole(Some(_))]))
    );
}

/// FP-EDIT-4.2: reordering drawings preserves the count of each shape on each layer.
#[test]
fn drawing_copies_are_counted_on_their_layer() {
    let b = made("jedec = '0805'");
    let mut after = b.clone();
    after.graphics.reverse();
    assert_eq!(diff(&b, &after), []);
    after.graphics.push(b.graphics[0].clone());
    assert_eq!(
        diff(&b, &after),
        [Change::Drawings {
            layer: b.graphics[0].layer.key(),
            added: 1,
            removed: 0,
        }]
    );
}

/// FP-EDIT-2.6: a new size that only some layers would take is refused.
#[test]
fn a_pad_stack_keeps_its_shapes() {
    for layer in [Layer::TOP_COPPER, Layer::BOTTOM_COPPER] {
        let mut p = through("1", -1.0, 1.6, 1.0);
        p.layer_overrides.push((
            layer,
            PadCopper {
                shape: PadShape::Rect,
                size: Size::new(mm(1.2), mm(1.2)),
                offset: Point::ZERO,
            },
        ));
        let b = board(vec![p]);
        for look in [
            r#""size":[2.5,2.5]"#,
            r#""shape":"oval""#,
            r#""corner":0.2"#,
        ] {
            let json = format!(r#"{{"pads":[{{"numbers":["1"],{look}}}]}}"#);
            refused(&b, &json, "some layers");
        }
        refused(
            &b,
            r#"{"add_pads":[{"number":"2","like":"1","center":[3,0],"size":[2,2]}]}"#,
            "some layers",
        );
        let a = edited(
            &b,
            r#"{"pads":[{"numbers":["1"],"shift":[1,0],"drill":0.9}]}"#,
        );
        let a = a.expect("moves");
        assert_eq!(a.pads[0].position, Point::ZERO);
        assert_eq!(a.pads[0].layer_overrides, b.pads[0].layer_overrides);
    }
}

/// FP-EDIT-2.7: on a stack, both the drill and the copper can be off centre.
#[test]
fn the_ring_must_fit_the_offset_copper_on_each_layer() {
    let mut p = through("1", 0.0, 2.0, 0.5);
    p.drill.as_mut().unwrap().offset = Point::from_mm(0.1, 0.0);
    p.layer_overrides.push((
        Layer::BOTTOM_COPPER,
        PadCopper {
            shape: PadShape::Circle,
            size: Size::new(mm(1.0), mm(1.0)),
            offset: Point::from_mm(0.25, 0.0),
        },
    ));
    let b = board(vec![p]);
    edited(&b, r#"{"pads":[{"numbers":["1"],"drill":0.6}]}"#).expect("0.05 mm left");
    refused(
        &b,
        r#"{"pads":[{"numbers":["1"],"drill":0.8}]}"#,
        "no copper",
    );
    refused(
        &b,
        r#"{"pads":[{"numbers":["1"],"slot_length":0.8}]}"#,
        "no copper",
    );
    edited(
        &b,
        r#"{"pads":[{"numbers":["1"],"slot_length":0.8,"slot_rotation":90}]}"#,
    )
    .expect("both ends fit across the offset");
}

/// FP-EDIT-2.10: stencil windows go where their pad goes.
#[test]
fn stencil_windows_follow_their_pad() {
    let mut b = made("jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\npaste_grid = [2, 2]\n");
    let windows = |b: &Board| -> Vec<(Point, f64)> {
        (b.pads.iter())
            .filter(|p| p.number.is_empty())
            .map(|p| (p.position, p.rotation))
            .collect()
    };
    let before = windows(&b);
    assert_eq!(before.len(), 4);
    let by = |d: Point| -> Vec<(Point, f64)> { before.iter().map(|(p, r)| (*p + d, *r)).collect() };

    let a = edited(&b, r#"{"remove_pads":["33"]}"#).expect("removes");
    assert_eq!(windows(&a), []);
    assert_eq!(a.pads.len(), b.pads.len() - 5);
    assert_eq!(
        changes(&b, &a),
        ["Pad 33 and 4 without a number: removed".to_owned()]
    );

    let a = edited(&b, r#"{"pads":[{"numbers":["33"],"shift":[1,0.5]}]}"#).expect("moves");
    assert_eq!(windows(&a), by(Point::from_mm(1.0, 0.5)));
    let a = edited(&b, r#"{"pads":[{"numbers":["33"],"center":[0,2]}]}"#).expect("moves");
    assert_eq!(windows(&a), by(Point::from_mm(0.0, 2.0)));
    let a = edited(&b, r#"{"pads":[{"numbers":["33"],"rotation":90}]}"#).expect("turns");
    for ((p, _), (q, r)) in before.iter().zip(windows(&a)) {
        assert_eq!(r, 90.0);
        assert!(q.distance(Point::new(-p.y, p.x)) < 2.0, "{p:?} {q:?}");
    }
    // Other pads leave them alone.
    let a = edited(&b, r#"{"pads":[{"numbers":["1"],"shift":[-1,0]}]}"#).expect("moves");
    assert_eq!(windows(&a), before);

    for look in [r#""size":[1,1]"#, r#""shape":"oval""#] {
        let json = format!(r#"{{"pads":[{{"numbers":["33"],{look}}}]}}"#);
        refused(&b, &json, "openings");
    }

    for (index, pad) in b.pads.iter_mut().enumerate() {
        pad.id = Some(format!("pad-{index}"));
    }
    let a = edited(
        &b,
        r#"{"add_pads":[{"number":"34","like":"33","center":[8,0]}]}"#,
    )
    .expect("copies");
    let (original, copies) = a.pads.split_at(b.pads.len());
    assert_eq!(original, b.pads.as_slice());
    assert_eq!(copies.len(), 5);
    assert!(copies.iter().all(|p| p.id.is_none()));
    let mut both = before.clone();
    both.extend(by(Point::from_mm(8.0, 0.0)));
    assert_eq!(windows(&a), both);
    refused(
        &b,
        r#"{"add_pads":[{"number":"34","like":"33","center":[8,0],"size":[1,1]}]}"#,
        "openings",
    );
}

/// FP-EDIT-2.10. Intermediate turns must not displace a window by a nanometre.
#[test]
fn stencil_windows_turn_once_to_the_final_position() {
    let aperture = Pad {
        copper: None,
        paste: [true, false],
        ..pad("", 0.300_002, 0.2)
    };
    let b = board(vec![pad("1", 0.0, 1.0), aperture]);
    refused(
        &b,
        r#"{"pads":[{"numbers":["1"],"rotation":45},{"numbers":["1"],"rotation":0}]}"#,
        "changes nothing",
    );
    let a = edited(
        &b,
        r#"{"pads":[{"numbers":["1"],"rotation":45},{"numbers":["1"],"rotation":90,"shift":[1,0]}]}"#,
    ).unwrap();
    assert_eq!(a.pads[1].position, Point::from_mm(1.0, 0.300_002));
    assert_eq!(a.pads[1].rotation, 90.0);
}

/// A mask opening over a row of pads belongs to none of them.
#[test]
fn a_shared_opening_stays() {
    let gang = Pad {
        number: String::new(),
        copper: None,
        mask: [true, false],
        size: Size::new(mm(2.6), mm(0.6)),
        ..pad("", 0.0, 0.0)
    };
    let b = board(vec![
        pad("1", -1.0, 0.5),
        pad("2", 0.0, 0.5),
        pad("3", 1.0, 0.5),
        gang,
    ]);
    let a = edited(&b, r#"{"remove_pads":["2"]}"#).expect("removes");
    assert_eq!(a.pads.len(), 3);
    assert_eq!(a.pads[2], b.pads[3]);
}

fn unplated() -> Pad {
    Pad {
        kind: PadKind::NonPlated,
        copper: None,
        mask: [true, true],
        drill: Some(Drill {
            diameter: mm(0.3),
            plated: false,
            ..Drill::default()
        }),
        ..pad("", 0.0, 0.3)
    }
}

/// FP-EDIT-2.12. Coincident pads can have holes in different places.
#[test]
fn removing_an_offset_hole_uses_its_rotated_center() {
    let mut shifted = unplated();
    shifted.rotation = 90.0;
    shifted.drill.as_mut().unwrap().offset = Point::from_mm(0.5, 0.0);
    let b = board(vec![unplated(), shifted.clone()]);
    let holes = footprint_tools::edit::outline(&b).holes;
    assert_eq!(holes[1].at, [0.0, 0.5]);
    let a = edited(&b, r#"{"remove_holes":[[0,0.5]]}"#).unwrap();
    assert_eq!(a.pads, [unplated()]);
    let a = edited(&b, r#"{"remove_holes":[[0,0]]}"#).unwrap();
    assert_eq!(a.pads, [shifted]);
}

/// FP-EDIT-2.10, FP-EDIT-2.12: a hole on mask layers is not its neighbour's aperture.
#[test]
fn a_drill_without_copper_stays_independent() {
    let hole = unplated();
    let b = board(vec![pad("1", 0.0, 1.0), hole.clone()]);
    let after = edited(
        &b,
        r#"{
        "pads":[{"numbers":["1"],"shift":[1,0]}],
        "add_pads":[{"number":"2","like":"1","center":[2,0]}]
    }"#,
    )
    .unwrap();
    assert_eq!(after.pads.len(), 3);
    assert_eq!(after.pads[1], hole);
    let removed = edited(&b, r#"{"remove_pads":["1"]}"#).unwrap();
    assert_eq!(removed.pads, [hole]);
    let drilled = edited(&b, r#"{"remove_holes":[[0,0]]}"#).unwrap();
    assert_eq!(drilled.pads, [b.pads[0].clone()]);
}

/// FP-EDIT-2.11: a footprint can keep its mechanical drawing without electrical contacts.
#[test]
fn removing_the_last_pads_keeps_the_artwork() {
    let b = made("jedec = '0805'");
    let a = edited(&b, r#"{"remove_pads":["1","2"]}"#).expect("a mechanical footprint");
    assert_eq!(a.pads.len(), 0);
    assert_eq!(a.graphics, b.graphics);
    assert_ne!(a.graphics.len(), 0);
    let mut model = board(vec![pad("1", 0.0, 1.0)]);
    model.components[0]
        .models
        .push(ecad_model::board::Model3d::from_path("spacer.step"));
    let only_model = edited(&model, r#"{"remove_pads":["1"]}"#).expect("the model remains");
    assert_eq!(only_model.pads.len(), 0);
    assert_eq!(only_model.components[0].models.len(), 1);
    refused(
        &model,
        r#"{"remove_pads":["1"],"model":{"remove":true}}"#,
        "needs a pad",
    );
}

/// FP-EDIT-1.3: an edit leaves no pad without size, number, hole or copper.
#[test]
fn impossible_pads_are_refused() {
    let b = board(vec![pad("1", -1.0, 0.5), pad("2", 1.0, 0.5)]);
    for (json, why) in [
        (
            r#"{"pads":[{"numbers":["1"],"size":[1e-9,1]}]}"#,
            "more than 0",
        ),
        (
            r#"{"add_pads":[{"number":"3","like":"1","center":[3,0],"size":[1e-9,1]}]}"#,
            "more than 0",
        ),
        (r#"{"pads":[{"numbers":["1"],"new_number":""}]}"#, "empty"),
        (r#"{"pads":[{"numbers":["1"],"new_number":" "}]}"#, "empty"),
        (r#"{"pads":[{"numbers":["*"],"outward":-1.5}]}"#, "outward"),
        (r#"{"pads":[{"numbers":["*"],"outward":-1}]}"#, "outward"),
        (r#"{"remove_pads":["1","2"]}"#, "needs a pad"),
        (
            r#"{"pads":[{"numbers":["1"],"shape":"rect","corner":0.3}]}"#,
            "corner",
        ),
        (
            r#"{"model":{"remove":true,"file":"a.step"}}"#,
            "leave out the other keys",
        ),
    ] {
        refused(&b, json, why);
    }
    let a = edited(&b, r#"{"pads":[{"numbers":["*"],"outward":-0.5}]}"#).expect("moves");
    assert_eq!(a.pads[0].position, Point::from_mm(-0.5, 0.0));
    // The last pads can make way for new ones.
    edited(
        &b,
        r#"{"remove_pads":["1","2"],"add_pads":[{"number":"1","like":"1","center":[0,0]}]}"#,
    )
    .expect("one is left");
    // A pad in the middle does not move outward, and is no reason to refuse the others.
    let c = board(vec![pad("1", -1.0, 0.5), pad("2", 0.0, 0.5)]);
    edited(&c, r#"{"pads":[{"numbers":["*"],"outward":-0.5}]}"#).expect("moves");

    let t = board(vec![through("1", -1.0, 1.6, 1.0)]);
    for (json, why) in [
        (
            r#"{"pads":[{"numbers":["1"],"drill":1e-9}]}"#,
            "more than 0",
        ),
        (r#"{"pads":[{"numbers":["1"],"drill":3.0}]}"#, "no copper"),
        (r#"{"pads":[{"numbers":["1"],"drill":1.6}]}"#, "no copper"),
        (
            r#"{"pads":[{"numbers":["1"],"size":[2.0,0.9]}]}"#,
            "no copper",
        ),
    ] {
        refused(&t, json, why);
    }
    edited(&t, r#"{"pads":[{"numbers":["1"],"drill":1.5}]}"#).expect("a thin ring");
    // A slot goes by its length along itself.
    let mut slot = through("1", 0.0, 1.6, 0.6);
    slot.size = Size::new(mm(1.1), mm(2.4));
    if let Some(d) = &mut slot.drill {
        d.slot_length = Some(mm(2.0));
        d.slot_rotation = 90.0;
    }
    let s = board(vec![slot]);
    edited(&s, r#"{"pads":[{"numbers":["1"],"size":[1.0,2.2]}]}"#).expect("fits the slot");
    refused(
        &s,
        r#"{"pads":[{"numbers":["1"],"size":[2.2,1.0]}]}"#,
        "no copper",
    );
    // An odd pad of the library can still be moved.
    let odd = board(vec![through("1", -1.0, 0.8, 1.0)]);
    edited(&odd, r#"{"pads":[{"numbers":["1"],"shift":[1,0]}]}"#).expect("moves");
}

/// FP-EDIT-1.2: angles stay below a full turn.
#[test]
fn a_tiny_negative_angle_is_none() {
    let mut p = pad("1", 0.0, 0.5);
    p.rotation = 90.0;
    let b = board(vec![p]);
    for (angle, want) in [("-1e-15", 0.0), ("360", 0.0), ("-90", 270.0)] {
        let json = format!(r#"{{"pads":[{{"numbers":["1"],"rotation":{angle}}}]}}"#);
        let a = edited(&b, &json).expect("turns");
        assert_eq!(a.pads[0].rotation, want, "{angle}");
    }
}
