//! Slotted holes of generated footprints.

use std::collections::BTreeMap;

use ecad_model::board::{PadKind, PadShape};
use footprint_tools::package::{Land, LandShape};
use footprint_tools::{Error, Generated, Pick, Spec, ecad, export, generate, jedec};

fn try_make(text: &str) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, Pick::Nom, &BTreeMap::new())
}

fn make(text: &str) -> Generated {
    try_make(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn custom(rest: &str) -> String {
    format!("family = {{ type = 'custom' }}\ndims = {{ A = 1.0, D = 5.0, E = 5.0 }}\n{rest}")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Whether a box, relative to the hole of a land, lies in its slot.
fn holds(land: &Land, corner: [f64; 2]) -> bool {
    let (width, slot) = (land.drill.expect("a hole"), land.slot.expect("a slot"));
    let arm = slot.arm(width);
    let half = arm[0].hypot(arm[1]);
    let unit = arm.map(|v| v / half);
    let along = (corner[0] * unit[0] + corner[1] * unit[1]).clamp(-half, half);
    let off = [0, 1].map(|k| corner[k] - along * unit[k]);
    off[0].hypot(off[1]) <= width / 2.0
}

/// FP-LAND-6.8: every built-in part with flat leads through the board takes slots, and its leads
/// stand in them.
#[test]
fn flat_leads_stand_in_their_slots() {
    let mut seen = 0;
    for outline in jedec::outlines() {
        let text = format!(
            "jedec = '{}'\nfootprint = {{ through = {{ slots = true }} }}",
            outline.id
        );
        let g = make(&text);
        let round = make(&format!("jedec = '{}'", outline.id));
        for (land, usual) in g.footprint.lands.iter().zip(&round.footprint.lands) {
            assert_eq!(usual.slot, None, "{}", outline.id);
            let (Some(slot), Some(drill)) = (land.slot, land.drill) else {
                assert_eq!(land.size, usual.size, "{}", outline.id);
                continue;
            };
            seen += 1;
            assert!(drill < usual.drill.expect("a hole"), "{}", outline.id);
            assert!(slot.length > drill, "{}", outline.id);
            assert!(land.ring().expect("a ring") >= 0.0499, "{}", outline.id);
            // The metal below the board.
            let mut metal = 0;
            for solid in &g.model.solids {
                let mesh = solid.mesh();
                for p in mesh.positions.iter().filter(|p| p[2] < -0.5) {
                    let from = [0, 1].map(|k| f64::from(p[k]) - land.center[k]);
                    if from[0].hypot(from[1]) < 0.75 * slot.length {
                        assert!(holds(land, from), "{}: {from:?} {land:?}", outline.id);
                        metal += 1;
                    }
                }
            }
            assert!(metal > 0, "{}: no lead in {land:?}", outline.id);
        }
    }
    assert!(seen > 20, "{seen}");
}

/// FP-LAND-6.8
#[test]
fn the_size_of_a_slot_is_given() {
    let text = "jedec = 'DIP-8'\n[footprint.through]\nhole = 0.7\nslot_length = 1.2\npad = 1.3";
    let g = make(text);
    let first = &g.footprint.lands[0];
    assert_eq!(first.drill, Some(0.7));
    let slot = first.slot.expect("a slot");
    assert!(close(slot.length, 1.2) && close(slot.rotation, 90.0));
    assert!(close(first.size[0], 1.3) && close(first.size[1], 1.8));
    // Pin 1 is told by its shape.
    assert_eq!(g.footprint.lands[1].shape, LandShape::Oval);
    let e = try_make("jedec = 'DIP-8'\n[footprint.through]\nslot_length = 0.5").unwrap_err();
    assert!(e.to_string().contains("longer"), "{e}");
}

/// FP-PIN-3.3
#[test]
fn an_extra_pad_has_a_slot() {
    let pad = |rest: &str| {
        custom(&format!(
            "[[pins.extra]]\nnumber = '1'\nsize = [3, 2]\ndrill = 1.0\n{rest}"
        ))
    };
    let g = make(&pad("rotation = 30\nslot_length = 1.9\nslot_rotation = 10"));
    let board = ecad::to_board(&g.footprint, vec![]);
    let made = board.pads.iter().find(|p| p.number == "1").expect("a pad");
    let drill = made.drill.expect("a hole");
    assert_eq!(made.shape, PadShape::Oval);
    assert_eq!(
        (drill.diameter, drill.slot_length),
        (1_000_000, Some(1_900_000))
    );
    assert!(drill.plated && close(drill.slot_rotation, 10.0) && close(made.rotation, 30.0));
    for (rest, why) in [
        ("slot_length = 1.0", "longer than wide"),
        ("slot_length = 2.0\nslot_rotation = 90", "leaves no ring"),
    ] {
        let e = try_make(&pad(rest)).expect_err(rest).to_string();
        assert!(e.contains(why), "{rest}: {e}");
    }
    let e = try_make(&custom(
        "[[pins.extra]]\nnumber = '1'\nsize = [3, 2]\nslot_length = 2",
    ));
    let e = e.expect_err("no width").to_string();
    assert!(e.contains("no drill"), "{e}");
}

/// FP-PIN-3.3, FP-PIN-3.6
#[test]
fn a_free_form_slot_uses_the_copper_under_the_mask() {
    let pad = |slot: &str| {
        custom(&format!(
            "[[pins.extra]]\nnumber = '1'\nboxes = [[0, 0, 1, 1], [0.5, 0, 1.5, 1]]\n\
             mask_defined = 0.2\ndrill = 0.3\n{slot}"
        ))
    };
    let g = make(&pad("slot_length = 1.1"));
    let land = &g.footprint.lands[0];
    assert!(close(land.ring().unwrap(), 0.15));
    let made = &ecad::pads(land)[0];
    assert_eq!(made.mask_margin, Some(-200_000));
    assert_eq!(made.drill.unwrap().slot_length, Some(1_100_000));
    let PadShape::Custom { polygons } = &made.shape else {
        panic!("expected free-form copper");
    };
    let bounds = polygons[0].outline.bbox();
    assert_eq!((bounds.min.x, bounds.max.x), (-700_000, 1_200_000));
    // A second box can expose both ends while the first still locates the drill.
    let joined = pad("slot_length = 1.1").replace("[0.5, 0, 1.5, 1]", "[-0.2, 0, 1.2, 1]");
    let g = make(&joined);
    assert!(
        g.footprint.lands[0]
            .center
            .into_iter()
            .all(|v| close(v, 0.5))
    );
    for slot in [
        "slot_length = 1.4",
        "slot_length = 1.7\nslot_rotation = 45\nradius = 0.6",
    ] {
        let error = try_make(&pad(slot)).unwrap_err().to_string();
        assert!(error.contains("leaves no ring"), "{error}");
    }
}

/// FP-PIN-3.3
#[test]
fn a_diagonal_slot_must_fit_the_rounded_corners() {
    let pad = |radius: &str| {
        custom(&format!(
            "[[pins.extra]]\nnumber = '1'\nsize = [2, 2]\nshape = 'roundrect'\n\
            drill = 0.6\nslot_length = 2.4\nslot_rotation = 45\n{radius}"
        ))
    };
    let g = make(&pad(""));
    assert!(g.footprint.lands[0].ring().unwrap() > 0.0);
    let e = try_make(&pad("radius = 1")).unwrap_err().to_string();
    assert!(e.contains("leaves no ring"), "{e}");
}

/// FP-ART-1.8, FP-FILE-2.1, FP-FILE-3.2
#[test]
fn an_unplated_slot_reaches_the_board_and_the_drawing() {
    let hole = |rest: &str| {
        custom(&format!(
            "[footprint]\nholes = [{{ at = [1, 2], diameter = 0.9{rest} }}]"
        ))
    };
    let g = make(&hole(", slot_length = 2.1, slot_rotation = 45"));
    let board = ecad::to_board(&g.footprint, vec![]);
    let pad = board.pads.iter().find(|p| p.kind == PadKind::NonPlated);
    let pad = pad.expect("an unplated pad");
    assert_eq!((pad.size.width, pad.size.height), (2_100_000, 900_000));
    assert!(close(pad.rotation, 45.0) && pad.shape == PadShape::Oval);
    let drill = pad.drill.expect("a hole");
    assert_eq!((drill.slot_length, drill.plated), (Some(2_100_000), false));
    let svg = export::svg::write(&g.footprint);
    assert!(svg.contains("rotate(-45 1 -2)"), "{svg}");
    let e = try_make(&hole(", slot_length = 0.9")).unwrap_err();
    assert!(e.to_string().contains("longer than wide"), "{e}");
}
