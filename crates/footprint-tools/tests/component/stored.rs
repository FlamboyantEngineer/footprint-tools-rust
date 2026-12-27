//! Drawings, pinouts and reports as JSON.

use std::fmt::Debug;

use ecad_model::Side;
use ecad_model::geometry::Point;
use footprint_tools::carrier::{
    Colors, Details, Feed, Film, Holes, Molding, Presentation, Reel, Row, Sample, Tape, Winding,
};
use footprint_tools::component::{
    Appearance, Drawing, Geometry, PinStyles, Pinout, Placement, Rule, Selection, Shape, Style,
    build, measure,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::fixture::{all, bga, made, qfn};

fn again<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) -> Value {
    let text = serde_json::to_string(value).expect("written");
    assert_eq!(&serde_json::from_str::<T>(&text).expect("read"), value);
    serde_json::from_str(&text).expect("JSON")
}

/// FP-COMP-1.7: what a host keeps comes back the same.
#[test]
fn drawings_and_packages_are_stored() {
    for d in all() {
        again(&d);
        again::<Geometry>(&made(&d));
    }
    let drawing = again(&qfn());
    assert_eq!(drawing["template"], "no_lead");
    let height = &drawing["dimensions"][2];
    assert_eq!(
        (&height["id"], &height["tolerance"]),
        (&json!("height"), &json!("bilateral"))
    );
    assert_eq!(height["readings"], json!([860_000, 900_000, 940_000]));

    let g = made(&bga());
    let pinout = Pinout {
        contacts: g.contacts.clone(),
        first_contact: g.first_contact,
        through: ["A1".to_owned()].into(),
        holes: Vec::new(),
        bindings: Vec::new(),
    };
    again(&pinout);
    again(&Selection::Custom([("height".to_owned(), 1)].into()));
    again(&Placement::Inferred {
        turn: Some([0.0, 0.0, 90.0]),
        polarized: true,
    });
    let ball = again(&Shape::Sphere {
        center: [1, 2, 3],
        radius: 4,
    });
    assert_eq!(ball, json!({"sphere": {"center": [1, 2, 3], "radius": 4}}));
    assert_eq!(again(&Winding::Diameter(5)), json!({"diameter": 5}));
    again(&Presentation {
        up: Side::Bottom,
        rotation: 90.0,
    });
}

/// FP-COMP-1.7: a reel and what is on it.
#[test]
fn reels_and_tapes_are_stored() {
    let mut reel = Reel {
        flange: 180_000_000,
        hub: 60_000_000,
        quantity: 4_000,
        leader: 400_000_000,
        trailer: 300_000_000,
        winding: Winding::Estimated,
        details: Details::Illustration,
    };
    assert_eq!(again(&reel)["details"], "illustration");
    reel.details = Details::Given(Molding::illustration(180_000_000, 60_000_000));
    again(&reel);
    let mut tape = Tape {
        width: 8_000_000,
        gauge: 250_000,
        first_pocket: Point::new(2_000_000, 2_750_000),
        pocket_pitch: 4_000_000,
        cavity: [1_100_000, 2_200_000, 800_000],
        cavity_tolerance: [50_000; 3],
        holes: Holes {
            row: Row::Upper,
            edge: 1_750_000,
            first: 0,
            pitch: 4_000_000,
            diameter: 1_500_000,
        },
        feed: Feed::PositiveX,
        film: None,
    };
    let mut written = again(&tape);
    assert_eq!(
        (&written["feed"], &written["holes"]["row"]),
        (&json!("positive_x"), &json!("upper"))
    );
    let keys = written.as_object_mut().expect("an object");
    keys.remove("film");
    assert_eq!(
        serde_json::from_value::<Tape>(written).expect("no film"),
        tape
    );
    tape.film = Some(Film {
        width: 5_400_000,
        thickness: 50_000,
    });
    again(&tape);
    again(&Sample::readable(&reel, &tape));
    again(&Colors::default());
}

/// FP-COMP-1.7: what may be left out, and what is not known.
#[test]
fn a_look_is_what_it_changes() {
    let look: Appearance = serde_json::from_value(json!({"source_colors": false})).expect("a look");
    assert_eq!(
        look,
        Appearance {
            source_colors: false,
            ..Appearance::default()
        }
    );
    let styles: PinStyles =
        serde_json::from_value(json!({"pins": {"1": {"opacity": 0.5}}})).expect("styles");
    assert_eq!(styles.pins["1"], Style::faded(0.5));
    serde_json::from_value::<PinStyles>(json!({"pin": {}})).expect_err("no such key");
    let mut drawing = serde_json::to_value(bga()).expect("written");
    drawing["scale"] = json!(2);
    serde_json::from_value::<Drawing>(drawing).expect_err("no such key");
}

/// FP-COMP-1.7: reports and refusals.
#[test]
fn reports_and_refusals_are_written() {
    let reports = measure(&made(&bga()).solids).expect("measured");
    let written = serde_json::to_value(&reports).expect("written");
    assert_eq!(
        (&written[0]["role"], &written[0]["faces"][5]["face"]),
        (&json!("body"), &json!("top"))
    );

    let mut d = bga();
    d.dimensions.pop();
    let e = build(&d, &Selection::Pick(footprint_tools::Pick::Nom)).expect_err("one is missing");
    assert_eq!(e.rule, Rule::Missing);
    let written = serde_json::to_value(&e).expect("written");
    assert_eq!(
        (&written["rule"], &written["subject"]),
        (&json!("missing"), &json!({"dimension": "ball_diameter"}))
    );
}
