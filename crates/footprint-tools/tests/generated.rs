//! Generated packages as explicit recommendations and as components.

mod outlines;

use std::collections::BTreeMap;

use footprint_tools::component::{self, Appearance, Component, Visibility};
use footprint_tools::explicit::{self, Mounting, Population};
use footprint_tools::ipc::Density;
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with};

fn made(spec: &Spec, pick: Pick, density: Density) -> Generated {
    let settings = Settings {
        density,
        ..Settings::default()
    };
    generate_with(spec, pick, &BTreeMap::new(), &settings).unwrap()
}

fn outline(id: &str) -> Spec {
    Spec {
        jedec: Some(id.to_owned()),
        ..Spec::default()
    }
}

/// FP-EXP-5.1, 5.2: what is made of every outline passes the checks of `explicit`.
#[test]
fn every_outline_is_a_valid_recommendation() {
    let wrong = std::sync::Mutex::new(Vec::new());
    outlines::each_outline(|o| {
        for density in Density::ALL {
            let made = made(&outline(&o.id), Pick::Nom, density);
            let checked = explicit::from_generated(&made).and_then(|spec| {
                assert_eq!(spec.artwork.first_contact_mark, made.polarized, "{}", o.id);
                assert_eq!(spec.contacts.len(), made.package.pins.len(), "{}", o.id);
                let board = explicit::build(&spec, Population::Populated)?;
                explicit::verify(&spec, &board, Population::Populated)
            });
            if let Err(e) = checked {
                let text = format!("{} {density:?}: {e}", o.id);
                wrong.lock().unwrap().push(text);
            }
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-COMP-7.1, 7.2: every outline is a component with all its contacts bound.
#[test]
fn every_outline_is_a_component() {
    outlines::each_outline(|o| {
        for pick in [Pick::Min, Pick::Max] {
            let made = made(&outline(&o.id), pick, Density::B);
            let part = component::from_generated(&made).unwrap_or_else(|e| panic!("{}: {e}", o.id));
            let Component::Supplied(s) = &part else {
                panic!("{}", o.id)
            };
            let d = &s.diagnostics;
            assert!(d.unbound.is_empty(), "{}: {:?}", o.id, d.unbound);
            assert!(d.conflicts.is_empty(), "{}: {:?}", o.id, d.conflicts);
            let (lo, hi) = made.model.bounds();
            // The origin of a component is the middle of its body, that of a footprint is not.
            let [from, to] = made.largest.envelope();
            let at = [
                f64::midpoint(from[0], to[0]),
                f64::midpoint(from[1], to[1]),
                0.0,
            ];
            for k in 0..3 {
                let [low, high] = part.bounds().map(|b| b[k] + at[k]);
                assert!((low - lo[k]).abs() < 1e-4, "{}", o.id);
                assert!((high - hi[k]).abs() < 1e-4, "{}", o.id);
            }
            let look = Appearance::default();
            assert!(component::meshes(&part, &look, Visibility::default()).is_ok());
        }
    });
}

/// FP-EXP-5.3: free-form, turned and mask-defined pads of a custom package.
#[test]
fn custom_pads_are_a_valid_recommendation() {
    let spec = Spec::from_toml(
        r#"
        family = { type = "custom", prefix = "PKG" }
        dims = { A = [0.8, 0.9, 1.0], D = 4.0, E = 4.0 }
        [[pins.extra]]
        number = "1"
        boxes = [[-2.2, 0.2, -1.2, 0.6], [-2.2, 0.5, -1.8, 1.5]]
        [[pins.extra]]
        number = "2"
        at = [1.5, 1.0]
        size = [1.0, 0.4]
        rotation = 90
        [[pins.extra]]
        number = "3"
        at = [1.2345678, -1.0]
        size = [0.7654321, 0.4]
        shape = "circle"
        [[pins.extra]]
        number = "4"
        at = [-1.0, -1.0]
        size = [0.5, 0.5]
        mask_defined = 0.05
        "#,
    )
    .unwrap();
    let recommendation = explicit::from_generated(&made(&spec, Pick::Nom, Density::B)).unwrap();
    assert_eq!(recommendation.mounting, Mounting::Surface);
    explicit::build(&recommendation, Population::Populated).unwrap();
}

/// FP-EXP-5.4: what a recommendation cannot hold is refused.
#[test]
fn thermal_vias_are_refused() {
    let mut spec = outline("QFN-32-5x5-0.5");
    spec.pins.exposed.vias = Some(footprint_tools::spec::ViaGrid {
        drill: 0.3,
        diameter: 0.6,
        pitch: 1.1,
        positions: Vec::new(),
    });
    let made = made(&spec, Pick::Nom, Density::B);
    let error = explicit::from_generated(&made).unwrap_err();
    assert_eq!(error.rule, explicit::Rule::Topology);
    // The vias belong to the pad of the component.
    assert_eq!(
        component::from_generated(&made).unwrap().contacts().len(),
        33
    );
}

/// FP-EXP-5.1: the body is that of the package with the caps at its ends, as large as it can be.
#[test]
fn a_chip_is_as_long_as_its_caps() {
    let mut spec = outline("0603");
    spec.dims = Spec::from_toml("dims = { L = [1.5, 1.6, 1.7] }")
        .unwrap()
        .dims;
    let made = made(&spec, Pick::Nom, Density::B);
    let recommendation = explicit::from_generated(&made).unwrap();
    assert_eq!(recommendation.body.width, 1_700_000);
}

/// FP-CONV-3.7: a host in another language takes the result as data.
#[cfg(feature = "serde")]
#[test]
fn a_result_is_data() {
    let made = made(&outline("MS-012-AA"), Pick::Nom, Density::B);
    let footprint = serde_json::to_value(&made.footprint).unwrap();
    assert_eq!(footprint["lands"].as_array().unwrap().len(), 8);
    let whole = serde_json::to_value(&made).unwrap();
    assert_eq!(whole["footprint"], footprint);
    assert!(whole.get("model").is_none());
}
