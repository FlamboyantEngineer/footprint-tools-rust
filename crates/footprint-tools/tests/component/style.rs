//! Styles over the pins of a drawn component.

use std::collections::BTreeMap;

use footprint_tools::component::{
    self, Appearance, Component, Faces, PinStyles, Role, Rule, Style, View, Visibility,
};
use footprint_tools::{Pick, Spec, generate};

use crate::fixture::{bga, made, qfn};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

fn view(c: &Component) -> View {
    let view = component::meshes(c, &Appearance::default(), Visibility::default());
    view.expect("something to see")
}

fn package(spec: &str) -> View {
    let spec = Spec::from_toml(spec).expect("a spec");
    let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    component::drawn(&made, Faces::All)
}

/// FP-COMP-8.1 and 8.2: one pin changes, the rest and the view itself stay.
#[test]
fn a_pin_has_a_style_of_its_own() {
    let v = view(&Component::from(made(&qfn())));
    let mut styles = PinStyles::default();
    let own: Vec<_> = v.meshes.iter().map(|m| m.finish).collect();
    assert_eq!(v.finishes(&styles).expect("finishes"), own);

    styles.pins.insert("5".into(), Style::tint(RED, 1.0));
    styles.pins.insert("no such pin".into(), Style::faded(0.0));
    let lit = v.finishes(&styles).expect("finishes");
    let mut changed = 0;
    for ((m, own), lit) in v.meshes.iter().zip(&own).zip(&lit) {
        assert_eq!(own.slot, lit.slot);
        if m.contact.as_deref() == Some("5") {
            assert_eq!(lit.color, [1.0, 0.0, 0.0, 1.0]);
            changed += 1;
        } else {
            assert_eq!(own, lit, "{}", m.name);
        }
    }
    assert_eq!(changed, 1);
    styles.pins.clear();
    assert_eq!(v.finishes(&styles).expect("finishes"), own);
}

/// FP-COMP-8.1: half a tint is half way, and opacity is a share of the part's own.
#[test]
fn a_tint_is_mixed_and_an_opacity_multiplied() {
    let style = Style {
        opacity: 0.5,
        ..Style::tint(RED, 0.5)
    };
    let got = style.over([0.0, 1.0, 0.5, 0.8]);
    for (g, e) in got.iter().zip([0.5, 0.5, 0.25, 0.4]) {
        assert!((g - e).abs() < 1e-6, "{got:?}");
    }
}

/// FP-COMP-8.2: the other pins, the body and what is neither have a style each.
#[test]
fn groups_have_their_own_styles() {
    let v = package("jedec = \"MS-012-AA\"\n[inside]\n");
    let styles = PinStyles {
        pins: BTreeMap::from([("1".to_owned(), Style::default())]),
        others: Style::faded(0.5),
        body: Style::faded(0.25),
        rest: Style::faded(0.75),
    };
    let finishes = v.finishes(&styles).expect("finishes");
    for (m, f) in v.meshes.iter().zip(&finishes) {
        let share = match (m.contact.as_deref(), m.role) {
            (Some("1"), _) => 1.0,
            (Some(_), _) => 0.5,
            (None, Some(Role::Body)) => 0.25,
            (None, _) => 0.75,
        };
        let expected = m.finish.color[3] * share;
        assert!((f.color[3] - expected).abs() < 1e-6, "{}", m.name);
    }
}

/// FP-COMP-8.3: a value outside 0 to 1, or none at all, is refused wherever it stands.
#[test]
fn values_out_of_range_are_refused() {
    let v = view(&Component::from(made(&qfn())));
    for style in [
        Style::tint(RED, 1.5),
        Style::tint([0.0, -0.1, 0.0], 0.5),
        Style::faded(f32::NAN),
    ] {
        let pins = BTreeMap::from([("1".to_owned(), style)]);
        let one = PinStyles {
            pins,
            ..PinStyles::default()
        };
        let body = PinStyles {
            body: style,
            ..PinStyles::default()
        };
        for styles in [one, body] {
            let refused = v.finishes(&styles).expect_err("refused");
            assert_eq!(refused.rule, Rule::Range);
        }
    }
}

/// FP-COMP-8.4: the nearest mesh is hit from any direction, and hidden ones let the ray through.
#[test]
fn a_ray_finds_the_pin_it_meets_first() {
    let v = view(&Component::from(made(&bga())));
    let mut styles = PinStyles::default();
    let ball = v.meshes.iter().find(|m| m.role == Some(Role::Ball));
    let ball = ball.expect("a ball");
    let middle = [0, 1].map(|k| f64::midpoint(ball.bounds[0][k], ball.bounds[1][k]));
    let (below, above) = ([middle[0], middle[1], -5.0], [middle[0], middle[1], 5.0]);
    let (up, down) = ([0.0, 0.0, 2.0], [0.0, 0.0, -1.0]);
    let hit = |styles: &PinStyles, from, to| v.pick(styles, from, to).map(|m| m.name.as_str());
    assert_eq!(hit(&styles, below, up), Some(ball.name.as_str()));
    assert_eq!(hit(&styles, above, down), Some("body"));
    styles.body = Style::faded(0.1);
    assert_eq!(hit(&styles, above, down), Some("body"));
    styles.body = Style::faded(0.0);
    assert_eq!(hit(&styles, above, down), Some(ball.name.as_str()));
    // Behind the eye, and beside everything.
    assert_eq!(hit(&styles, below, down), None);
    assert_eq!(hit(&styles, [50.0, 0.0, 5.0], down), None);
    // Within the box around a ball, past its corner.
    let corner = [ball.bounds[0][0] + 1e-3, ball.bounds[0][1] + 1e-3, -5.0];
    assert_eq!(hit(&styles, corner, up), None);
}

/// FP-COMP-7.3 and 8.1: pads that share a number light up together, and are no error.
#[test]
fn pads_of_one_number_have_one_style() {
    let v = package(
        "jedec = \"MS-012-AA\"\n[[pins.merge]]\npins = [\"5\", \"6\"]\nnumber = \"5\"\npad = \"separate\"\nleads = \"separate\"\n",
    );
    let mut styles = PinStyles::default();
    styles.pins.insert("5".into(), Style::tint(RED, 1.0));
    let finishes = v.finishes(&styles).expect("finishes");
    let red = finishes.iter().filter(|f| f.color[..3] == RED).count();
    assert_eq!(red, 2);
}

/// FP-COMP-7.3: covered faces are left out on request.
#[test]
fn covered_faces_are_optional() {
    let spec = Spec::from_toml("jedec = \"MS-012-AA\"").expect("a spec");
    let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let count = |faces| {
        let view = component::drawn(&made, faces);
        view.meshes
            .iter()
            .map(|m| m.mesh.indices.len())
            .sum::<usize>()
    };
    assert!(count(Faces::Seen) < count(Faces::All));
}

/// FP-COMP-8.5: a mesh of the scene is the mesh of the view in the same place.
#[cfg(feature = "models")]
#[test]
fn the_scene_model_keeps_the_order() {
    let v = package("jedec = \"MS-012-AA\"");
    let scene = v.scene_model(|m| if m.finish.slot == 1 { 0.4 } else { 0.9 });
    assert_eq!(scene.meshes.len(), v.meshes.len());
    for (i, (a, b)) in v.meshes.iter().zip(&scene.meshes).enumerate() {
        assert_eq!((&a.name, i), (&b.name, b.material));
        assert_eq!(a.mesh.indices, b.indices);
        let rough = scene.materials[i].roughness;
        assert!((rough - if a.finish.slot == 1 { 0.4 } else { 0.9 }).abs() < 1e-6);
    }
}
