//! Generated packages as explicit recommendations and as components.

use std::collections::{BTreeMap, HashSet};

use crate::component::Step;
use crate::outlines;
use footprint_tools::component::{self, Appearance, Component, Orientation, Visibility};
use footprint_tools::explicit::{self, Mounting, Population};
use footprint_tools::export::step::{self, StepInfo};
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
            // FP-EXP-5.4: a block that stands on several lands with one number is refused.
            if o.id.contains("-RIGHT-ANGLE-") && !o.id.ends_with("-PIN") && o.id.starts_with('S') {
                let refused = explicit::from_generated(&made).unwrap_err();
                assert_eq!(refused.rule, explicit::Rule::Topology, "{}", o.id);
                assert_eq!(made.footprint.lands.len(), 4, "{}", o.id);
                continue;
            }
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
            // FP-COMP-4.8: each contact has something on it, also under a chip that lies flat.
            assert_eq!(s.check(true), Ok(()), "{}", o.id);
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

/// Bounds of the STEP vertices after placing every copy of each part.
fn step_bounds(text: &str) -> [[f64; 3]; 2] {
    let file = Step::read(text);
    let assembly = text.contains("ITEM_DEFINED_TRANSFORMATION(");
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for (&id, (kind, args)) in &file.0 {
        let (part, at, u, v) = if args.starts_with("REPRESENTATION_RELATIONSHIP(") {
            // The child starts at the origin. Its X axis turns about Z.
            let relation = file.refs(id, kind);
            let transform = file.refs(relation[2], "ITEM_DEFINED_TRANSFORMATION");
            let [at, _, [u, v, _]] = file.placement(transform[1]);
            (relation[0], at, u, v)
        } else if !assembly && kind == "ADVANCED_BREP_SHAPE_REPRESENTATION" {
            (id, [0.0; 3], 1.0, 0.0)
        } else {
            continue;
        };
        let mut pending = vec![part];
        let mut seen = HashSet::new();
        while let Some(item) = pending.pop() {
            if !seen.insert(item) {
                continue;
            }
            let kind = &file.0[&item].0;
            if kind == "VERTEX_POINT" {
                let [x, y, z] = file.vertex(item);
                let placed = [u * x - v * y + at[0], v * x + u * y + at[1], z + at[2]];
                for (k, p) in placed.into_iter().enumerate() {
                    bounds[0][k] = bounds[0][k].min(p);
                    bounds[1][k] = bounds[1][k].max(p);
                }
            } else {
                pending.extend(file.refs(item, kind));
            }
        }
    }
    bounds
}

/// FP-COMP-7.2 and FP-EXP-5.5: the component, its STEP file and the recommendation have one origin,
/// also where the body is off the middle of the footprint.
#[test]
fn a_component_its_step_file_and_its_lands_have_one_origin() {
    for (id, off) in [
        ("MS-012-AA", false),
        ("TO-252-3", true),
        ("TO-263-3", true),
        ("TO-220-3", true),
        ("SIP-9", true),
    ] {
        let made = made(&outline(id), Pick::Nom, Density::B);
        let [x, y] = made.body_origin();
        assert_eq!(x.hypot(y) > 0.1, off, "{id}: {x} {y}");
        let info = StepInfo::default();
        let own = step::write(&made.model, &info);
        let model = made.model_about_body();
        let text = step::write(&model, &info);
        if id == "MS-012-AA" {
            assert!(text.contains("ITEM_DEFINED_TRANSFORMATION("));
        }
        for kind in ["ADVANCED_FACE(", "CYLINDRICAL_SURFACE(", "PLANE("] {
            assert_eq!(
                text.matches(kind).count(),
                own.matches(kind).count(),
                "{id}"
            );
        }
        let part = component::from_generated(&made).unwrap();
        let (file, part) = (step_bounds(&text), part.bounds());
        for (a, b) in file.iter().flatten().zip(part.iter().flatten()) {
            assert!((a - b).abs() < 1e-3, "{id}: {file:?} {part:?}");
        }
        // Pin 1 stands on its land of the recommendation.
        let spec = explicit::from_generated(&made).unwrap();
        let board = explicit::build(&spec, Population::Populated).unwrap();
        let pad = board.pads.iter().find(|p| p.number == "1").unwrap();
        let at = [pad.position.x, pad.position.y].map(|v| v as f64 / 1e6);
        let pin = model.solids.iter().find(|s| s.name == "pin_1").unwrap();
        let (lo, hi) = pin.bounds();
        for k in 0..2 {
            assert!(
                lo[k] - 0.1 < at[k] && at[k] < hi[k] + 0.1,
                "{id}: {at:?} {lo:?} {hi:?}"
            );
        }
    }
}

/// FP-BODY-1.8: the places of markings go with a model that is moved.
#[test]
fn a_moved_model_keeps_its_markings() {
    let spec =
        Spec::from_toml("jedec = 'TO-220-3'\n[[markings]]\ntext = 'A'\nface = 'front'\n").unwrap();
    let front = made(&spec, Pick::Nom, Density::B).model;
    let moved = front.clone().moved([1.0, 2.0, 0.0]);
    assert_eq!(moved.markings, front.markings);
    let spec = Spec::from_toml("jedec = 'MS-012-AA'\n[[markings]]\ntext = 'A'\n").unwrap();
    let top = made(&spec, Pick::Nom, Density::B).model;
    let moved = top.clone().moved([1.0, 2.0, 0.5]);
    let [from, to] = [&top, &moved].map(|m| m.markings[0].at);
    assert_eq!([to[0] - from[0], to[1] - from[1]], [1.0, 2.0]);
    let ([lo, _], [low, _]) = ([top.bounds().0; 2], [moved.bounds().0; 2]);
    assert!((0..3).all(|k| (low[k] - lo[k] - [1.0, 2.0, 0.5][k]).abs() < 1e-9));
}

/// FP-SUP-3.1: each ball of a large grid belongs to the pad under it and to no other.
#[test]
fn every_ball_of_a_large_grid_has_its_own_pad() {
    let text = "family = { type = 'bga', rows = 44, cols = 44 }\n\
                dims = { A = 1.5, A1 = 0.4, b = 0.5, D = 36.0, E = 36.0, e = 0.8 }";
    let made = made(&Spec::from_toml(text).unwrap(), Pick::Nom, Density::B);
    let parts = footprint_tools::parts::of_model(&made.model, &made.footprint);
    let balls = parts
        .iter()
        .filter_map(|p| Some((p.id.strip_prefix("pin_")?, &p.pads)));
    assert_eq!(balls.clone().count(), 44 * 44);
    for (number, pads) in balls {
        assert_eq!(pads, &[number]);
    }
}

/// FP-COMP-7.4: a generated part stands as it was made, so nothing looks for its other turns.
#[test]
fn a_generated_component_has_no_other_turns() {
    for id in ["QFN-32-5x5-0.5", "0603", "TO-220-3"] {
        let made = made(&outline(id), Pick::Nom, Density::B);
        let Component::Supplied(part) = component::from_generated(&made).unwrap() else {
            panic!("{id}")
        };
        assert_eq!(part.diagnostics.alternatives, [], "{id}");
        assert_eq!(part.diagnostics.orientation, Orientation::Given, "{id}");
        assert_eq!(part.check(true), Ok(()), "{id}");
    }
}

/// FP-COMP-4.7: nothing stands on the only pad of this part.
#[test]
fn one_pad_that_nothing_stands_on_is_unmatched() {
    let spec = Spec::from_toml(
        "family = { type = 'custom' }\ndims = { A = 0.8, D = 3, E = 3 }\n\
         [[pins.extra]]\nnumber = '1'\nat = [-1.3, 0]\nsize = [0.6, 0.4]",
    );
    let made = made(&spec.unwrap(), Pick::Nom, Density::B);
    let Component::Supplied(part) = component::from_generated(&made).unwrap() else {
        panic!("not a supplied part")
    };
    assert_eq!(part.diagnostics.unmatched, ["1"]);
}
