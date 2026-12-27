//! Grids of balls, columns and pins as the package standards have them.

use std::collections::BTreeMap;

use footprint_tools::package::Lead;
use footprint_tools::spec::Family;
use footprint_tools::{Generated, Pick, Spec, generate, jedec, lookup};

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
    for o in jedec::outlines()
        .iter()
        .filter(|o| o.id.starts_with("BGA-"))
    {
        let t = o.table();
        let of = |s: &str| t.get(s).map(footprint_tools::dim::Dim::nominal);
        let least = of("e").or(of("eD").zip(of("eE")).map(|(a, b)| a.min(b)));
        // Staggered balls stand along the diagonals.
        let apart = match o.family() {
            Family::GridArray {
                staggered: true, ..
            } => 2f64.sqrt(),
            _ => 1.0,
        };
        let share = of("b").expect("b") / (apart * least.expect("a pitch"));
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
    assert!(
        notes.iter().any(|n| n.message.ends_with("model: X1")),
        "{notes:?}"
    );
    assert_eq!(array("type = 'bga'", "").notes, []);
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

fn lands(more: &str) -> Vec<String> {
    let g = made(more);
    g.footprint.lands.into_iter().map(|l| l.number).collect()
}

/// FP-OUT-2.8: an id says how many contacts its outline has, and they stand within the body.
#[test]
fn the_count_of_an_id_is_that_of_the_contacts() {
    let mut seen = 0;
    for o in jedec::outlines() {
        let kind = o.id.split('-').next().unwrap_or_default();
        if !["BGA", "CBGA", "CGA"].contains(&kind) {
            continue;
        }
        seen += 1;
        let count = o.id.split('-').nth(1).expect("a count");
        assert_eq!(count, o.pin_count().to_string(), "{}", o.id);
        let (cols, rows) = match o.family() {
            Family::Bga { rows, cols } | Family::GridArray { rows, cols, .. } => (cols, rows),
            other => panic!("{other:?}"),
        };
        let t = o.table();
        let of = |s: &str| t.get(s).or(t.get("e")).expect("a row");
        for (n, pitch, body) in [(cols, "eE", "E"), (rows, "eD", "D")] {
            let across = (n - 1) as f64 * of(pitch).nominal() + of("b").maximum();
            assert!(across < of(body).minimum(), "{}: {across}", o.id);
        }
    }
    assert!(seen > 300, "{seen}");
}

/// FP-OUT-2.8: no grid is there twice.
#[test]
fn every_grid_is_another_package() {
    let grid =
        |o: &&jedec::Outline| matches!(o.family(), Family::Bga { .. } | Family::GridArray { .. });
    let all: Vec<_> = jedec::outlines().iter().filter(grid).collect();
    for (i, o) in all.iter().enumerate() {
        let copy = all[..i].iter().find(|other| o.is_same_package(other));
        assert!(copy.is_none(), "{} is {:?}", o.id, copy.map(|c| &c.id));
    }
}

/// FP-OUT-1.4: an outline has the empty positions of its pattern, and a spec's own list wins.
#[test]
fn an_outline_leaves_out_the_positions_of_its_pattern() {
    let key = lands("jedec = 'BGA-153-11.5x13-0.5'");
    assert_eq!(key.len(), 153);
    let has = |at: &str| key.iter().any(|n| n == at);
    // The ball that tells the corner of A1 from the others.
    assert!(has("A1") && has("D4") && !has("D11") && !has("L4") && !has("L11"));

    let rows = lands("jedec = 'BGA-78-9x11-0.8'");
    assert!(rows.iter().any(|n| n == "N9") && !rows.iter().any(|n| n == "A4"));
    let own = lands("jedec = 'BGA-78-9x11-0.8'\n[pins]\nmissing = ['A1']");
    assert_eq!(own.len(), 9 * 13 - 1);
    let numbers = (1..=117).map(|n| format!("'{n}'")).collect::<Vec<_>>();
    let all = format!(
        "jedec = 'BGA-78-9x11-0.8'\n[pins]\nnumbers = [{}]",
        numbers.join(",")
    );
    assert_eq!(lands(&all).len(), 117);
}

/// FP-OUT-2.8: the pins of a pin grid array stand in rings.
#[test]
fn a_pin_grid_array_has_a_ring_of_pins() {
    for (id, count) in [("MS-017-AA", 84), ("MS-017-AD", 144), ("MS-017-AM", 320)] {
        let g = made(&format!("jedec = '{id}'"));
        assert_eq!(g.footprint.lands.len(), count, "{id}");
        assert!(g.footprint.lands.iter().all(|l| l.drill.is_some()), "{id}");
    }
}

/// FP-LAND-3.2: a ball as high as it is wide has not collapsed, so its land is larger.
#[test]
fn a_ball_that_keeps_its_shape_has_a_larger_land() {
    let width = |id: &str| {
        let g = made(&format!("jedec = '{id}'"));
        g.footprint.lands[0].size[0]
    };
    assert!((width("CBGA-361-25x25-1.27") - 0.98).abs() < 1e-9);
    assert!((width("BGA-361-25x25-1.27") - 0.60).abs() < 1e-9);
}

/// FP-NAME-2.3, 2.6: a count alone finds the outlines whose pattern has as many balls.
#[test]
fn a_count_finds_grids_with_empty_positions() {
    let found = lookup::find("BGA-84").expect("84 balls");
    assert!(found.len() > 3);
    assert!(found.iter().all(|c| c.name.starts_with("BGA-84-")));
    let found = lookup::find("BGA90C80P9X15_800X1300X120N").expect("90 balls");
    assert_eq!(found[0].name, "BGA-90-8x13-0.8");
    assert!(found[0].notes.contains(&lookup::Note::OutlinePattern));
    let found = lookup::find("BGA-200_10x14.5mm_P0.8x0.65mm").expect("two pitches");
    assert_eq!(found[0].name, "BGA-200-10x14.5-0.8x0.65");
    assert!(lookup::find("BGA-83").is_err());
}
