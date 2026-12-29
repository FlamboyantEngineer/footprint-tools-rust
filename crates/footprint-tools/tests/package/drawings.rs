//! Lines and shapes at any place in footprints and in the edits of a footprint
//! (FP-ART-1.17 to FP-ART-1.20, FP-EDIT-5).

use std::collections::BTreeMap;

use ecad_model::board::{Board, Graphic};
use ecad_model::geometry::{BBox, Point, Shape, mm};
use ecad_model::layer::{Layer, Side};
use footprint_tools::edit::{FootprintEdit, apply, changes, describe};
use footprint_tools::{Error, Generated, Pick, Spec, ecad, export, generate};
use serde_json::{Value, json};

const SILK: Layer = Layer::Silkscreen(Side::Top);
const FAB: Layer = Layer::Fabrication(Side::Top);
const COURTYARD: Layer = Layer::Courtyard(Side::Top);

fn made(spec: &Value) -> Result<Generated, Error> {
    let spec = Spec::from_json(&spec.to_string()).unwrap();
    // A spec with drawings survives both formats.
    assert_eq!(Spec::from_toml(&spec.to_toml().unwrap()).unwrap(), spec);
    generate(&spec, Pick::Nom, &BTreeMap::new())
}

fn soic(footprint: &Value) -> Value {
    json!({"jedec":"MS-012-AA","footprint":footprint})
}

fn on(board: &Board, layer: Layer) -> Vec<&Graphic> {
    board.graphics.iter().filter(|g| g.layer == layer).collect()
}

fn around(graphics: &[&Graphic]) -> BBox {
    let mut all = BBox::EMPTY;
    for g in graphics {
        all.union(&g.shape.bbox());
    }
    all
}

/// FP-ART-1.17: every kind of shape, away from the origin, on layers of both sides.
#[test]
fn shapes_go_where_the_spec_says() {
    let plain = ecad::library_board(&made(&soic(&json!({}))).unwrap());
    let made = made(&soic(&json!({"drawings":[
        {"layer":"top_silkscreen","kind":"polygon","points":[[4,3],[6,3],[6,5]],"filled":true},
        {"layer":"silkscreen","kind":"rect","start":[-9,-9],"end":[-5,-7],"cornerRadius":0.5},
        {"layer":"bottom_silkscreen","kind":"circle","center":[7,-7],"radius":1,"filled":true,"width":0.2},
        {"layer":"top_fabrication","kind":"polyline","points":[[8,0],[9,1],[10,0]]},
        {"layer":"top_solder_mask","kind":"rect","start":[8,8],"end":[9,9],"filled":true},
        {"layer":"top_courtyard","kind":"line","start":[8,0],"end":[9,0]},
        {"layer":"top_silkscreen","kind":"arc","center":[-7,7],"radius":1,"start_angle":0,"sweep":90}
    ]})))
    .unwrap();
    let board = ecad::library_board(&made);
    let own = &board.graphics[plain.graphics.len()..];
    assert_eq!(board.graphics[..plain.graphics.len()], plain.graphics[..]);
    let look: Vec<_> = own
        .iter()
        .map(|g| (g.layer, g.stroke.width, g.filled))
        .collect();
    assert_eq!(
        look,
        [
            (SILK, 0, true),
            (SILK, mm(0.12), false),
            (Layer::Silkscreen(Side::Bottom), mm(0.2), true),
            (FAB, mm(0.1), false),
            (Layer::SolderMask(Side::Top), 0, true),
            (COURTYARD, mm(0.05), false),
            (SILK, mm(0.12), false),
        ]
    );
    assert_eq!(
        own[1].shape,
        Shape::Rect {
            min: Point::from_mm(-9.0, -9.0),
            max: Point::from_mm(-5.0, -7.0),
            corner_radius: mm(0.5),
        }
    );
    // The designator stands clear of what is highest, and the picture shows all of it.
    let designator = |b: &Board| b.texts[0].text.position;
    assert!(designator(&board).y > mm(9.0) && designator(&plain).y < mm(5.0));
    let drawing = export::svg::write(&made.footprint);
    assert!(drawing.contains("<polygon points=\"4.0000,-3.0000 6.0000,-3.0000 6.0000,-5.0000"));
    assert!(drawing.contains("rx=\"0.5000\""), "{drawing}");
}

/// FP-ART-1.18
#[test]
fn own_outlines_take_the_place_of_the_automatic_ones() {
    let made = made(&soic(&json!({
        "omit_drawings":["silkscreen","fabrication","courtyard"],
        "drawings":[
            {"layer":"courtyard","kind":"rect","start":[-10,-5],"end":[20,5]},
            {"layer":"silkscreen","kind":"rect","start":[-9,-4],"end":[19,4]}
        ]
    })))
    .unwrap();
    let board = ecad::library_board(&made);
    assert_eq!(board.graphics.len(), 2);
    assert_eq!(made.footprint.courtyard, [[-10.0, -5.0], [20.0, 5.0]]);
    assert_eq!(board.texts.len(), 3);
    assert_eq!(board.texts[0].text.position.x, mm(5.0));
}

/// FP-ART-1.20
#[test]
fn a_custom_body_can_be_off_the_origin() {
    let spec = |at: Value| {
        json!({"name":"J","family":{"type":"custom"},"dims":{"E":10,"D":6,"A":3},
            "body":{"at":at},
            "pins":{"extra":[{"number":"1","at":[0,0],"size":[1.6,1.6],"drill":1.0}]}})
    };
    let (here, there) = (made(&spec(json!([0, 0]))), made(&spec(json!([4, -7]))));
    let (here, there) = (here.unwrap(), there.unwrap());
    let fab = |g: &Generated| around(&on(&ecad::library_board(g), FAB));
    let (a, b) = (fab(&here), fab(&there));
    assert_eq!((b.min.x - a.min.x, b.min.y - a.min.y), (mm(4.0), mm(-7.0)));
    assert_eq!((b.width(), b.height()), (a.width(), a.height()));
    assert_eq!(there.footprint.lands, here.footprint.lands);
    assert_eq!(there.package.body.at, [4.0, -7.0]);
    // The courtyard still goes around the pad at the origin.
    let [lo, hi] = there.footprint.courtyard;
    assert!(lo[1] < -10.0 && hi[1] > 0.8, "{lo:?} {hi:?}");
    // The solid of the body moves, too.
    let reach = |g: &Generated| {
        let solid = g.model.solids.iter().find(|s| s.name == "body").unwrap();
        let points = solid.vertices.iter();
        points.fold([f64::MAX; 2], |low, p| [low[0].min(p[0]), low[1].min(p[1])])
    };
    let (a, b) = (reach(&here), reach(&there));
    assert!((b[0] - a[0] - 4.0).abs() < 1e-6 && (b[1] - a[1] + 7.0).abs() < 1e-6);

    let mut other = soic(&json!({}));
    other["body"] = json!({"at":[1,0]});
    let refused = made(&other).unwrap_err().to_string();
    assert!(refused.contains("body.at"), "{refused}");
}

/// FP-ART-1.17
#[test]
fn impossible_drawings_name_their_place() {
    for (drawing, why) in [
        (
            json!({"layer":"top_silkscreen","kind":"line","start":[0,0],"end":[1,0],"filled":true}),
            "Fill only",
        ),
        (
            json!({"layer":"top_silkscreen","kind":"line","start":[0,0],"end":[0,0]}),
            "endpoints",
        ),
        (
            json!({"layer":"top_silkscreen","kind":"line","start":[0,0],"end":[501,0]}),
            "between",
        ),
        (
            json!({"layer":"top_silkscreen","kind":"circle","center":[0,0],"radius":1,"width":0}),
            "width",
        ),
        (
            json!({"layer":"top_silkscreen","kind":"rect","start":[0,0],"end":[2,1],"cornerRadius":0.6}),
            "cornerRadius",
        ),
    ] {
        let good = json!({"layer":"top_silkscreen","kind":"circle","center":[0,0],"radius":1});
        let error = made(&soic(&json!({"drawings":[good, drawing]}))).unwrap_err();
        let text = error.to_string();
        assert!(
            text.contains("footprint.drawings[1]") && text.contains(why),
            "{text}"
        );
    }
    let unknown = [
        json!({"layer":"top_copper","kind":"circle","center":[0,0],"radius":1}),
        json!({"layer":"top_silkscreen","kind":"circle","center":[0,0],"radius":1,"typo":1}),
        json!({"kind":"circle","center":[0,0],"radius":1}),
    ];
    for drawing in unknown {
        let text = soic(&json!({"drawings":[drawing]})).to_string();
        assert!(Spec::from_json(&text).is_err(), "{text}");
    }
}

fn edit(value: Value) -> FootprintEdit {
    serde_json::from_value(value).unwrap()
}

/// FP-EDIT-5.1, FP-EDIT-5.2, FP-EDIT-4.2 and FP-EDIT-4.3
#[test]
fn an_edit_draws_and_erases_anywhere() {
    let before = ecad::library_board(&made(&soic(&json!({}))).unwrap());
    let known = describe(&before).drawings;
    assert_eq!(known.len(), before.graphics.len());
    let first = known.iter().find(|d| d.layer == "top_silkscreen").unwrap();
    let after = apply(
        &before,
        &edit(json!({
            "remove_drawings":[first.index],
            "clear_layers":["top_fabrication"],
            "add_drawings":[
                {"layer":"top_silkscreen","kind":"polygon","points":[[4,3],[6,3],[6,5]],"filled":true},
                {"layer":"bottom_silkscreen","kind":"rect","start":[7,7],"end":[9,8],"cornerRadius":0.25}
            ]
        })),
        None,
    )
    .unwrap();
    assert_eq!(on(&after, FAB).len(), 0);
    assert_eq!(on(&after, SILK).len(), on(&before, SILK).len());
    assert_eq!((&after.pads, &after.texts), (&before.pads, &before.texts));
    assert_eq!(
        changes(&before, &after),
        [
            "Drawings on bottom silkscreen: 1 added".to_owned(),
            format!(
                "Drawings on top fabrication: {} removed",
                on(&before, FAB).len()
            ),
            "Drawings on top silkscreen: 1 added, 1 removed".to_owned(),
        ]
    );

    // What is described can be drawn again as it is.
    let all: Vec<Value> = describe(&after)
        .drawings
        .iter()
        .map(|d| {
            let mut d = serde_json::to_value(d).unwrap();
            d.as_object_mut().unwrap().remove("index");
            d
        })
        .collect();
    let every: Vec<usize> = (0..after.graphics.len()).collect();
    let mut again = edit(json!({"remove_drawings":every,"add_drawings":all}));
    again.name = Some("Again".into());
    let again = apply(&after, &again, None).unwrap();
    let shapes = |b: &Board| -> Vec<Shape> { b.graphics.iter().map(|g| g.shape.clone()).collect() };
    assert_eq!(shapes(&again), shapes(&after));

    for (bad, why) in [
        (json!({"remove_drawings":[999]}), "no drawing 999"),
        (
            json!({"clear_layers":["bottom_courtyard"]}),
            "changes nothing",
        ),
        (
            json!({"add_drawings":[{"layer":"top_silkscreen","kind":"polyline","points":[[0,0]]}]}),
            "add_drawings[0]",
        ),
    ] {
        let error = apply(&before, &edit(bad), None).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    }
}
