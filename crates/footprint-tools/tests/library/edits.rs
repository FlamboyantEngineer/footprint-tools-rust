//! Edits of footprints that an Altium library holds, where one pad can be several items: a small pad,
//! copper areas, and regions in mask and paste.

use std::collections::BTreeMap;

use altium_tools::library::{put_footprint, read_footprint, update_footprint};
use altium_tools::write::LibraryOptions;
use ecad_model::board::{Board, BoardText, Graphic, Model3d, PadShape};
use ecad_model::geometry::{Contour, Point, Polygon, Shape, Text, TextStyle};
use ecad_model::layer::{Layer, Side};
use footprint_tools::edit::{self, EditReason, apply, changes, describe, outline};
use footprint_tools::{Pick, Settings, Spec, ecad, generate_with};

/// Half the side of the square that is compared, and the step, nm.
const REACH: i64 = 6_000_000;
const STEP: i64 = 90_011;

fn board(spec: &str) -> Board {
    let settings = Settings {
        exposed_pin1_corner: true,
        ..Settings::default()
    };
    let spec = Spec::from_toml(spec).expect("a spec");
    let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings).expect("a part");
    plain(ecad::to_board(&made.footprint, Vec::new()))
}

/// With a mask margin for every pad: Altium takes one from its rules where a pad says none.
fn plain(mut board: Board) -> Board {
    for p in board.pads.iter_mut().filter(|p| p.copper.is_some()) {
        p.mask_margin.get_or_insert(50_000);
    }
    board
}

fn name(board: &Board) -> &str {
    &board.components[0].footprint
}

/// The bytes of a new library with the footprint, and the footprint as it reads.
fn stored(board: &Board) -> (Vec<u8>, Board) {
    let options = LibraryOptions {
        file_name: "test.PcbLib".into(),
    };
    let made = put_footprint(None, board, &options, false).expect("a library");
    let read = read_footprint(&made.bytes, name(board)).expect("the footprint");
    (made.bytes, read.item)
}

fn in_altium(board: &Board) -> Board {
    stored(board).1
}

fn in_kicad(board: &Board) -> Board {
    let options = kicad_tools::write::FootprintOptions::default();
    let text = kicad_tools::write::footprint(board, &options)
        .expect("a file")
        .text;
    kicad_tools::pcb::read_footprint("a.kicad_mod", &text)
        .expect("a footprint")
        .footprints
        .remove(0)
}

fn holds(polygon: &Polygon, p: Point) -> bool {
    let inside = |ring: &Contour| {
        let ring = ring.flatten(1_000.0);
        let next = ring.iter().cycle().skip(1);
        let crossed = ring.iter().zip(next).filter(|(a, b)| {
            (a.y > p.y) != (b.y > p.y)
                && (p.x as f64)
                    < (b.x - a.x) as f64 * (p.y - a.y) as f64 / (b.y - a.y) as f64 + a.x as f64
        });
        crossed.count() % 2 == 1
    };
    inside(&polygon.outline) && !polygon.holes.iter().any(inside)
}

/// What is covered on one layer.
fn on(board: &Board, layer: Layer) -> Vec<Polygon> {
    let pads = board.pads.iter().flat_map(|p| match layer {
        Layer::SolderMask(side) => p.mask_polygons(side),
        Layer::SolderPaste(side) => p.paste_polygons(side),
        _ => p
            .copper_on(layer)
            .map(|c| p.placed_polygons(&c, 0))
            .unwrap_or_default(),
    });
    let zones = board.zones.iter().filter(|z| z.layer == layer);
    let drawn = board.graphics.iter().filter(|g| g.layer == layer);
    pads.chain(zones.flat_map(|z| z.fill.clone()))
        .chain(drawn.map(|g| match &g.shape {
            Shape::Polygon(p) => p.clone(),
            other => panic!("{other:?}"),
        }))
        .collect()
}

/// Which places of a raster are covered, for each layer of copper, mask and paste.
fn picture(board: &Board) -> BTreeMap<String, Vec<(i64, i64)>> {
    let layers = [Side::Top, Side::Bottom]
        .into_iter()
        .flat_map(|s| [Layer::SolderMask(s), Layer::SolderPaste(s)])
        .chain([Layer::TOP_COPPER, Layer::BOTTOM_COPPER]);
    let mut out = BTreeMap::new();
    for layer in layers {
        let shapes: Vec<_> = (on(board, layer).into_iter())
            .map(|p| (p.outline.bbox(), p))
            .collect();
        let steps = || (-REACH / STEP..=REACH / STEP).map(|k| k * STEP + 7_013);
        let places = steps().flat_map(|x| steps().map(move |y| (x, y)));
        let covered = places.filter(|&(x, y)| {
            let p = Point::new(x, y);
            shapes.iter().any(|(b, s)| b.contains(p) && holds(s, p))
        });
        out.insert(layer.key(), covered.collect());
    }
    out
}

fn area(covered: &[(i64, i64)]) -> f64 {
    covered.len() as f64 * (STEP as f64 / 1e6).powi(2)
}

fn same_picture(a: &Board, b: &Board, what: &str) {
    for ((layer, a), (_, b)) in picture(a).iter().zip(&picture(b)) {
        // Altium's unit is a 2.54 nm: a place on an edge can go to either side.
        let apart = a.iter().filter(|p| !b.contains(p)).count()
            + b.iter().filter(|p| !a.contains(p)).count();
        assert!(
            apart <= 2,
            "{what}: {layer} covers {:.2} and {:.2} mm2",
            area(a),
            area(b)
        );
    }
}

fn edit_of(json: &str) -> edit::FootprintEdit {
    serde_json::from_str(json).expect(json)
}

fn same_edit(direct: &Board, library: &[u8], read: &Board, json: &str) {
    let edit = edit_of(json);
    let wanted = apply(direct, &edit, None).expect(json);
    let got = apply(read, &edit, None).expect(json);
    same_picture(&wanted, &got, json);
    let changed = update_footprint(library, name(direct), &got).expect(json);
    same_picture(&wanted, &changed.item, json);
}

const WINDOWS: &str = "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\npaste_grid = [2, 2]";

fn custom(pad: &str) -> String {
    format!(
        "family = {{ type = 'custom' }}\ndims = {{ A = 1, E = 9, D = 9 }}\n[[pins.extra]]\n\
         number = '1'\n{pad}\n[[pins.extra]]\nnumber = '2'\nat = [4, 4]\nsize = [0.5, 0.5]\n"
    )
}

const FREE: &str = "boxes = [[-1, -1, 1, 1], [0.9, -0.5, 2, 0.5]]\n\
                    metal = [[-1.5, -1.5, 1.5, 1.5], [1.4, -1, 2.5, 1]]";

/// FP-EDIT-2.6, FP-EDIT-2.9, FP-EDIT-2.10, FP-EDIT-2.13: what an edit does to a pad does not depend on
/// how many items the library has for it.
#[test]
fn a_pad_of_several_items_is_edited_as_one() {
    let free = custom(FREE);
    let drilled = custom(&format!("{FREE}\ndrill = 0.8"));
    for (spec, pad, margin) in [
        ("jedec = 'QFN-32-5x5-0.5'", "33", 50_000),
        (WINDOWS, "33", 50_000),
        // Its mask opening reaches far over it.
        (WINDOWS, "33", 180_000),
        (&*free, "1", 0),
        (&*drilled, "1", 0),
    ] {
        let mut direct = board(spec);
        for p in direct.pads.iter_mut().filter(|p| p.number == pad) {
            p.mask_margin = Some(margin);
        }
        let (library, read) = stored(&direct);
        assert!(!read.zones.is_empty(), "{spec}: an area of copper");
        same_picture(&direct, &read, spec);
        for json in [
            format!(r#"{{"remove_pads":["{pad}"]}}"#),
            format!(r#"{{"pads":[{{"numbers":["{pad}"],"shift":[0.3,1.7]}}]}}"#),
            format!(
                r#"{{"pads":[{{"numbers":["{pad}"],"shift":[1,0]}},{{"numbers":["{pad}"],"shift":[-3,-1]}}]}}"#
            ),
            format!(r#"{{"pads":[{{"numbers":["{pad}"],"new_number":"X"}}]}}"#),
        ] {
            let what = format!("{spec}: {json}");
            let wanted = apply(&direct, &edit_of(&json), None).expect(&what);
            let got = apply(&read, &edit_of(&json), None).expect(&what);
            same_picture(&wanted, &got, &what);
            same_picture(&wanted, &in_altium(&got), &what);
            // In place, copper areas cannot change: that is refused, and nothing is written by half.
            let changed = update_footprint(&library, name(&direct), &got);
            assert_eq!(changed.is_ok(), got.zones == read.zones, "{what}");
            if let Ok(changed) = changed {
                same_picture(&wanted, &changed.item, &what);
            }
        }
        // About the same place: the small pad is not in the middle of every shape.
        let small = read.pads.iter().find(|p| p.number == pad).expect("the pad");
        let at = direct.pads.iter().find(|p| p.number == pad).expect("it");
        for turn in [90.0, 30.0] {
            let turned = format!(r#"{{"pads":[{{"numbers":["{pad}"],"rotation":{turn}}}]}}"#);
            let mut wanted = apply(&direct, &edit_of(&turned), None).expect(spec);
            let got = in_altium(&apply(&read, &edit_of(&turned), None).expect(spec));
            let off = small.position - at.position;
            let back = off - off.rotated(Point::ZERO, turn);
            let (x, y) = (back.x as f64 / 1e6, back.y as f64 / 1e6);
            if off != Point::ZERO {
                let shift = format!(r#"{{"pads":[{{"numbers":["{pad}"],"shift":[{x},{y}]}}]}}"#);
                wanted = apply(&wanted, &edit_of(&shift), None).expect(spec);
            }
            same_picture(&wanted, &got, &format!("{spec}: {turned}"));
        }
        // Another size would leave the rest as it is.
        for change in [r#""size":[1,1]"#, r#""size":[1,1],"shape":"rect""#] {
            let json = format!(r#"{{"pads":[{{"numbers":["{pad}"],{change}}}]}}"#);
            let e = apply(&read, &edit_of(&json), None).expect_err(&json);
            assert_eq!(e.reason, EditReason::ShapeOfItsOwn, "{json}: {e}");
        }
    }
}

/// FP-EDIT-2.9: a copy has all that the pad has.
#[test]
fn a_pad_of_several_items_is_copied_whole() {
    for (spec, pad) in [(WINDOWS, "33"), (&*custom(FREE), "1")] {
        let direct = board(spec);
        let read = in_altium(&direct);
        let of = |b: &Board| b.pads.iter().find(|p| p.number == pad).map(|p| p.position);
        let (a, b) = (of(&direct).expect("a pad"), of(&read).expect("a pad"));
        let copy = |b: &Board, x: i64, y: i64| {
            let (x, y) = (x as f64 / 1e6, y as f64 / 1e6);
            let json =
                format!(r#"{{"add_pads":[{{"number":"C","like":"{pad}","center":[{x},{y}]}}]}}"#);
            apply(b, &edit_of(&json), None).expect(spec)
        };
        let wanted = copy(&direct, a.x + 400_000, a.y - 2_000_000);
        let got = copy(&read, b.x + 400_000, b.y - 2_000_000);
        same_picture(&wanted, &got, spec);
        same_picture(&wanted, &in_altium(&got), spec);
        assert!(got.zones.len() > read.zones.len());
        // A drilled copy would have copper on one face only.
        let json = format!(
            r#"{{"add_pads":[{{"number":"C","like":"{pad}","center":[0,0],"drill":0.3}}]}}"#
        );
        let e = apply(&read, &edit_of(&json), None).expect_err(&json);
        assert_eq!(e.reason, EditReason::ShapeOfItsOwn, "{e}");
    }
}

/// FP-EDIT-2.10: paste windows of a pad that Altium has are written in place with it.
#[test]
fn windows_follow_in_the_library() {
    let direct = {
        let spec = Spec::from_toml(WINDOWS).expect("a spec");
        let made = footprint_tools::generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a part");
        plain(ecad::to_board(&made.footprint, Vec::new()))
    };
    let (library, read) = stored(&direct);
    assert_eq!(read.zones, []);
    for json in [
        r#"{"remove_pads":["33"]}"#,
        r#"{"pads":[{"numbers":["33"],"shift":[0,3]}]}"#,
        r#"{"pads":[{"numbers":["33"],"rotation":30}]}"#,
        r#"{"remove_drawings":[0],"remove_pads":["33"]}"#,
        r#"{"add_pads":[{"number":"34","like":"33","center":[0,1]}]}"#,
    ] {
        same_edit(&direct, &library, &read, json);
    }
    let json = r#"{"pads":[{"numbers":["33"],"size":[0.5,0.5]}]}"#;
    let e = apply(&read, &edit_of(json), None).expect_err(json);
    assert_eq!(e.reason, EditReason::HasOpenings, "{e}");
}

/// FP-EDIT-2.10: Altium has the paste of a pad with a ratio as a region. It follows the size of its pad.
#[test]
fn paste_with_a_ratio_follows_a_new_size() {
    let mut direct = board(&custom("at = [-2, 1]\nsize = [2, 1]"));
    for p in &mut direct.pads {
        (p.shape, p.rotation) = (PadShape::Rect, 30.0);
    }
    direct.pads[0].paste_margin_ratio = Some(-0.125);
    let (library, read) = stored(&direct);
    let paste = |g: &&Graphic| matches!(g.layer, Layer::SolderPaste(_));
    assert_eq!(read.graphics.iter().filter(paste).count(), 1);
    for json in [
        r#"{"pads":[{"numbers":["1"],"size":[1.2,1.4]}]}"#,
        r#"{"pads":[{"numbers":["*"],"size":[0.6,2],"rotation":75}]}"#,
        r#"{"pads":[{"numbers":["1"],"size":[1.2,1.4],"shift":[1,-2]}]}"#,
        r#"{"add_pads":[{"number":"3","like":"1","center":[0,-3],"size":[3,0.8]}]}"#,
    ] {
        same_edit(&direct, &library, &read, json);
    }
    // Its corners would have to change too.
    let round = r#"{"pads":[{"numbers":["1"],"shape":"oval"}]}"#;
    let e = apply(&read, &edit_of(round), None).expect_err(round);
    assert_eq!(e.reason, EditReason::HasOpenings, "{e}");
    // A mask margin is a length and not a part of the size.
    let mut mask = read;
    for g in &mut mask.graphics {
        if let Layer::SolderPaste(side) = g.layer {
            g.layer = Layer::SolderMask(side);
        }
    }
    let size = r#"{"pads":[{"numbers":["1"],"size":[1,1]}]}"#;
    let e = apply(&mask, &edit_of(size), None).expect_err(size);
    assert_eq!(e.reason, EditReason::HasOpenings, "{e}");
}

/// FP-EDIT-2.10: preserving a ratio must not leave an invisible zero-width opening.
#[test]
fn a_paste_window_must_survive_a_resize() {
    let mut direct = board(&custom("at = [0, 0]\nsize = [2, 1]"));
    direct.pads[0].shape = PadShape::Rect;
    direct.pads[0].paste_margin_ratio = Some(-0.125);
    let mut read = in_altium(&direct);
    let opening = read
        .graphics
        .iter_mut()
        .find(|g| matches!(g.layer, Layer::SolderPaste(_)))
        .unwrap();
    let corner = Point::new(500, 100_000);
    opening.shape = Shape::Polygon(Polygon::simple(Contour::rect(-corner, corner)));
    let edit = edit_of(r#"{"pads":[{"numbers":["1"],"size":[0.001,1]}]}"#);
    let e = apply(&read, &edit, None).expect_err("the half-width would be 0.25 nm");
    assert_eq!(e.reason, EditReason::HasOpenings);
}

/// FP-EDIT-2.13: pads on one piece of copper move and go together.
#[test]
fn a_shared_area_takes_only_edits_of_all_its_pads() {
    let mut shared = in_altium(&board(&custom(FREE)));
    let mut second = shared.pads[0].clone();
    second.number = "1B".into();
    second.position.x += 600_000;
    shared.pads.push(second);
    for json in [
        r#"{"remove_pads":["1"]}"#,
        r#"{"pads":[{"numbers":["1"],"shift":[1,0]}]}"#,
        r#"{"pads":[{"numbers":["1","1B"],"rotation":90}]}"#,
        r#"{"add_pads":[{"number":"C","like":"1","center":[0,0]}]}"#,
    ] {
        let e = apply(&shared, &edit_of(json), None).expect_err(json);
        assert_eq!(e.reason, EditReason::ShapeOfItsOwn, "{json}: {e}");
    }
    let both = r#"{"pads":[{"numbers":["1","1B"],"shift":[1,0]}]}"#;
    let moved = apply(&shared, &edit_of(both), None).expect(both);
    let x = |b: &Board| b.zones[0].outline.bbox().min.x;
    assert_eq!(x(&moved), x(&shared) + 1_000_000);
    let gone = apply(&shared, &edit_of(r#"{"remove_pads":["1","1B"]}"#), None).expect("gone");
    assert_eq!(gone.zones, []);
    let number = r#"{"pads":[{"numbers":["1"],"new_number":"7"}]}"#;
    apply(&shared, &edit_of(number), None).expect("the copper stays");
}

/// FP-EDIT-4.1, FP-EDIT-4.3: the copper of a pad is its box, however it is stored.
#[test]
fn outlines_agree_before_and_after_an_altium_library() {
    for spec in [
        "jedec = 'QFN-32-5x5-0.5'",
        &*custom(FREE),
        &*custom("boxes = [[0, 0, 2, 1], [0, 0, 1, 3]]"),
    ] {
        let direct = board(spec);
        let read = in_altium(&direct);
        let (a, b) = (outline(&direct), outline(&read));
        assert_eq!(a.lands.len(), b.lands.len());
        for (a, b) in a.lands.iter().zip(&b.lands) {
            let (a, b) = (a.bounds(), b.bounds());
            for k in 0..2 {
                for i in 0..2 {
                    assert!((a[k][i] - b[k][i]).abs() < 1e-3, "{spec}: {a:?} {b:?}");
                }
            }
        }
        let own = |b: &Board| -> Vec<bool> {
            let pads = describe(b)
                .pads
                .into_iter()
                .filter(|p| !p.number.is_empty());
            pads.map(|p| p.own_shape).collect()
        };
        assert_eq!(own(&direct), own(&read), "{spec}");
    }
}

/// FP-PIN-3.6, FP-PIN-3.7: the mask of a free-form pad with a hole opens where the spec says, on both faces.
#[test]
fn a_drilled_free_form_pad_keeps_its_mask_opening() {
    let narrow = "boxes = [[-1, -1, 1, 0], [-1, -0.1, -0.1, 1], [0.1, -0.1, 1, 1]]\n\
                  mask_defined = 0.15\ndrill = 0.4";
    for (pad, least) in [
        (format!("{FREE}\ndrill = 0.8"), 5.0),
        (narrow.to_owned(), 3.8),
    ] {
        let direct = board(&custom(&pad).replace("number = '2'", "number = '2'\nno_paste = true"));
        for (how, b) in [
            ("made", direct.clone()),
            ("KiCad", in_kicad(&direct)),
            ("Altium", in_altium(&direct)),
        ] {
            let mut b = b;
            // The other pad is not looked at.
            b.pads.retain(|p| p.number != "2");
            let covered = picture(&b);
            let of = |layer: Layer| area(&covered[&layer.key()]);
            for side in [Side::Top, Side::Bottom] {
                let open = of(Layer::SolderMask(side));
                assert!((open - least).abs() < 0.15, "{how} {side:?}: {open}");
                assert!(open + 0.9 < of(Layer::TOP_COPPER), "{how} {side:?}: {open}");
            }
        }
    }
}

type Clear = fn(&mut Board);

/// FP-EDIT-4.2: nothing that a footprint loses goes unsaid.
#[test]
fn every_list_of_a_footprint_is_in_the_differences() {
    let mut full = in_altium(&board(WINDOWS));
    full.texts = board(WINDOWS).texts;
    full.tracks.push(ecad_model::board::Track {
        layer: Layer::TOP_COPPER,
        width: 100_000,
        shape: Shape::Line {
            start: Point::ZERO,
            end: Point::new(1, 1),
        },
        net: None,
        component: Some(0),
        id: None,
    });
    full.vias
        .push(ecad_model::board::Via::new(Point::ZERO, 600_000, 300_000));
    full.holes.push(ecad_model::board::Hole::default());
    let clear: [(Clear, &str); 10] = [
        (|b| b.pads.clear(), "Pads"),
        (|b| b.graphics.clear(), "Drawings on"),
        (|b| b.zones.clear(), "Areas on top copper: 1 removed"),
        (|b| b.texts.clear(), "Texts on"),
        (|b| b.tracks.clear(), "Tracks on top copper: 1 removed"),
        (|b| b.vias.clear(), "Vias: 1 removed"),
        (|b| b.holes.clear(), "Holes: 1 removed"),
        (
            |b| b.components[0].height = None,
            "Other settings of the footprint",
        ),
        (
            |b| b.cutouts.push(Contour::default()),
            "Other settings of the footprint",
        ),
        (
            |b| {
                b.components[0].models.push(Model3d::from_path("a.step"));
            },
            "3D model added",
        ),
    ];
    for (change, text) in clear {
        let mut after = full.clone();
        change(&mut after);
        let lines = changes(&full, &after);
        assert!(
            lines.iter().any(|l| l.starts_with(text)),
            "{text}: {lines:?}"
        );
    }
    assert_eq!(changes(&full, &full.clone()), [""; 0]);
}

/// FP-EDIT-2.10: an area over several pads is of none of them, also when some have holes. Vias within a
/// pad are part of it.
#[test]
fn an_area_over_pads_with_and_without_holes_stays() {
    let read = |pads: &str, area: &str| {
        let text = format!(
            "(footprint \"a\" (version 20240108) (generator \"test\") (layer \"F.Cu\")\n\
             (pad \"1\" smd rect (at 0 0) (size 2 2) (layers \"F.Cu\" \"F.Paste\"))\n{pads}\n\
             (fp_poly (pts {area}) (stroke (width 0) (type solid)) (fill solid) (layer \"F.Mask\")))"
        );
        kicad_tools::pcb::read_footprint("a.kicad_mod", &text)
            .expect("a footprint")
            .footprints
            .remove(0)
    };
    let through = |n: u8, x: f64, y: f64| {
        format!(
            "(pad \"{n}\" thru_hole circle (at {x} {y}) (size 0.8 0.8) (drill 0.4) (layers \"*.Cu\"))"
        )
    };
    let mask = |b: &Board| on(b, Layer::SolderMask(Side::Top));
    let shift = edit_of(r#"{"pads":[{"numbers":["1"],"shift":[0.5,0]}]}"#);
    let beside = [through(2, 0.0, 3.0), through(3, 3.0, 0.0)].concat();
    let board = read(&beside, "(xy -1.5 -1.5) (xy 4 -1.5) (xy 4 4) (xy -1.5 4)");
    for edit in [&shift, &edit_of(r#"{"remove_pads":["1"]}"#)] {
        let after = apply(&board, edit, None).expect("an edit");
        assert_eq!(mask(&after), mask(&board));
    }
    let within = [through(1, 0.5, 0.0), through(1, -0.5, 0.0)].concat();
    let board = read(
        &within,
        "(xy -1.5 -1.5) (xy 1.5 -1.5) (xy 1.5 1.5) (xy -1.5 1.5)",
    );
    let after = apply(&board, &shift, None).expect("an edit");
    assert_ne!(mask(&after), mask(&board));
}

/// FP-EDIT-4.2: the hidden text of a property goes with it and is no line of its own.
#[test]
fn a_new_description_is_one_change() {
    let hidden = |text: &str, y: i64| {
        let style = TextStyle::default();
        BoardText {
            component: Some(0),
            ..BoardText::new(
                Layer::Fabrication(Side::Top),
                Text {
                    text: text.into(),
                    position: Point::new(0, y),
                    rotation: 0.0,
                    style,
                    visible: false,
                },
            )
        }
    };
    let with = |description: &str| {
        let mut b = board(WINDOWS);
        let properties = &mut b.components[0].properties;
        properties.insert("description".into(), description.into());
        properties.insert("Description".into(), description.into());
        properties.insert("Comment".into(), "Old".into());
        b.texts.extend([hidden(description, 0), hidden("Old", 1)]);
        b
    };
    let lines = changes(&with("Old"), &with("New"));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("Description"), "{lines:?}");
    // Most files have the text in one place and an empty property beside it.
    let mut old = with("");
    let properties = &mut old.components[0].properties;
    properties.insert("description".into(), "Old".into());
    let lines = changes(&old, &with("New"));
    assert_eq!(lines.len(), 1, "{lines:?}");
    // One that nobody changed a property for is told.
    let mut after = with("Old");
    after.texts.push(hidden("More", 2));
    assert_eq!(changes(&with("Old"), &after).len(), 1);
}
