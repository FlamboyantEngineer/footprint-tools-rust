//! Grids of balls, columns and pins as the package standards have them.

use std::collections::BTreeMap;

use footprint_tools::package::Lead;
use footprint_tools::{Generated, Pick, Spec, generate, jedec};

fn made(spec: &str) -> Generated {
    let spec = Spec::from_toml(spec).expect("a spec");
    generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a package")
}

fn array(family: &str, more: &str) -> Generated {
    made(&format!(
        "family = {{ {family}, rows = 4, cols = 4 }}\n[dims]\nA = 3.3\nA1 = 0.9\nb = 0.89\nD = 8\nE = 8\ne = 1.27\n{more}"
    ))
}

fn names(g: &Generated) -> Vec<&str> {
    let all = g.model.solids.iter().map(|s| s.name.as_str());
    all.filter(|n| !n.starts_with("pin")).collect()
}

/// FP-OUT-2.2: every ball fits its pitch, and those of 0.75 mm are not those of a finer one.
#[test]
fn balls_go_with_their_pitch() {
    let ball = |id: &str| {
        jedec::find(id)
            .expect(id)
            .table()
            .get("b")
            .expect("b")
            .nominal()
    };
    assert!((ball("BGA-48-6x8-0.75") - 0.45).abs() < 1e-9);
    assert!((ball("BGA-36-2.6x2.6-0.4") - 0.25).abs() < 1e-9);
    for o in jedec::all().iter().filter(|o| o.id.starts_with("BGA-")) {
        let t = o.table();
        let of = |s: &str| t.get(s).map(footprint_tools::dim::Dim::nominal);
        let least = of("e").or(of("eD").zip(of("eE")).map(|(a, b)| a.min(b)));
        let share = of("b").expect("b") / least.expect("a pitch");
        assert!((0.4..=0.76).contains(&share), "{}: {share}", o.id);
    }
}

/// FP-PIN-2.5: a ball or a pin moves with its land.
#[test]
fn a_contact_moves_with_its_land() {
    for family in ["type = 'bga'", "type = 'grid_array', prefix = 'PGA'"] {
        let g = array(
            family,
            "[pins]\noverrides = { A2 = { offset = [0.2, 0.1] } }",
        );
        let pin = g.package.pins.iter().find(|p| p.id == "A2").expect("A2");
        let at = match &pin.leads[0] {
            Lead::Ball { at, .. } => *at,
            Lead::Formed { seat, .. } => seat.center,
            other => panic!("{other:?}"),
        };
        let land = pin.lands[0].center;
        assert!((at[0] - land[0]).hypot(at[1] - land[1]) < 1e-9);
        assert!((at[0] + 0.635 - 0.2).abs() < 1e-9, "{at:?}");
    }
}

/// FP-PIN-3.10: a pad of its own among balls has no contact, and a note says so.
#[test]
fn an_extra_pad_without_a_ball_is_noted() {
    let extra = "[pins]\nextra = [{ number = 'X1', at = [3, 0], size = [0.5, 0.5] }]";
    let notes = array("type = 'bga'", extra).notes;
    assert!(notes.iter().any(|n| n.ends_with("model: X1")), "{notes:?}");
    assert!(array("type = 'bga'", "").notes.is_empty());
}

/// FP-FAM-2.6, FP-FAM-7.10: ceramic is one piece under a lid, for columns always.
#[test]
fn a_ceramic_grid_array_has_a_lid() {
    let ceramic = "[body]\nform = 'ceramic'";
    for (family, more) in [
        ("type = 'bga'", ceramic),
        ("type = 'grid_array', prefix = 'PGA'", ceramic),
        ("type = 'grid_array', prefix = 'CGA'", ""),
    ] {
        let g = array(family, more);
        assert_eq!(names(&g), ["body", "lid"], "{family}");
        let top = g.model.solids.iter().map(|s| s.bounds().1[2]);
        let top = top.fold(0.0, f64::max);
        assert!((top - 3.3).abs() < 0.02, "{top}");
    }
    assert_eq!(names(&array("type = 'bga'", "")), ["substrate", "body"]);
}
