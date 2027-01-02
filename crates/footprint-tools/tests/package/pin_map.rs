//! What the keys of `pins` do to lands and leads, and what its notes say (spec PIN-MAP).

use crate::common::{Filled, bounds, make, make_at, near, points, try_make, try_make_with};
use footprint_tools::package::{Land, LandShape, Lead};
use footprint_tools::solid::Solid;
use footprint_tools::{Error, Generated, Pick, Settings, codes};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

/// FP-PIN-3.4, FP-PIN-3.5: a single box follows the same shape rules as a union.
#[test]
fn one_box_still_honors_its_corners() {
    let one = "family = { type = 'custom' }\ndims = { A = 1, D = 5, E = 5 }\n\
               [[pins.extra]]\nnumber = '1'\nboxes = [[-1,-1,1,1]]\nshape = 'circle'\ndrill = 0.4\n";
    let pad = make(one);
    assert_eq!(land(&pad, "1").shape, LandShape::RoundRect(0.125));
    let custom = make(&format!("{one}corner_radii = [[-1,-1,0]]"));
    let LandShape::Polygon(points) = &land(&custom, "1").shape else {
        panic!("one square corner");
    };
    assert!(points.contains(&[-1.0, -1.0]));
    assert!(!points.contains(&[1.0, 1.0]));
}

/// FP-PIN-3.10: even away from the axes the lead spans the copper under the mask.
#[test]
fn a_turned_lead_covers_the_whole_land() {
    let made = make(
        "family = { type = 'custom' }\ndims = { A = 1, D = 5, E = 5 }\n\
                     [[pins.extra]]\nnumber = '1'\nsize = [2,1]\nrotation = 30\n\
                     lead_height = 0.1\nmask_defined = 0.2",
    );
    let Lead::Prism { ring, .. } = &made.package.pins[0].leads[0] else {
        panic!("a turned lead");
    };
    for (edge, expected) in ring.windows(2).zip(land(&made, "1").size) {
        let [x, y] = [0, 1].map(|i| edge[1][i] - edge[0][i]);
        assert!(near(x.hypot(y), expected));
    }
}

fn land<'a>(g: &'a Generated, number: &str) -> &'a Land {
    let mut all = g.footprint.lands.iter();
    (all.find(|l| l.number == number)).unwrap_or_else(|| panic!("no land {number}"))
}

fn solids<'a>(g: &'a Generated, name: &str) -> Vec<&'a Solid> {
    g.model.solids.iter().filter(|s| s.name == name).collect()
}

/// The notes of one code: what they say, and what they are about.
fn notes(text: &str, code: &str) -> Vec<(String, Vec<String>)> {
    let all = make(text).notes.into_iter().filter(|n| n.code == code);
    all.map(|n| (n.message, n.items)).collect()
}

/// Whether two solids have room in common.
fn overlap(a: &Solid, b: &Solid) -> bool {
    let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
    let lo = [0, 1, 2].map(|k| a0[k].max(b0[k]));
    let hi = [0, 1, 2].map(|k| a1[k].min(b1[k]));
    if (0..3).any(|k| hi[k] - lo[k] < 1e-6) {
        return false;
    }
    let (a, b) = (Filled::new(a), Filled::new(b));
    points((lo, hi), 200).any(|p| a.holds(p) && b.holds(p))
}

/// FP-PIN-2.3: a fused lead goes from the outer side of the first lead to that of the last, whatever the
/// form of the leads, and what is next to it stays clear.
#[test]
fn a_fused_lead_is_as_wide_as_its_group() {
    for (part, group) in [
        ("MS-012-AA", vec!["2", "3"]),
        ("QFN-32-5x5-0.5", vec!["3", "4"]),
        ("LCC-16", vec!["4", "5"]),
        ("2X0402-CONCAVE", vec!["1", "2"]),
        ("LED-0404-4", vec!["1", "2"]),
        ("BRIDGE-5.8X5.3", vec!["1", "2"]),
        ("MS-018-AA", vec!["4", "5"]),
        ("MS-018-AA", vec!["4", "5", "6"]),
        ("MS-023-AA", vec!["1", "2"]),
        ("TO-252-5", vec!["1", "2"]),
    ] {
        let apart = format!("jedec = '{part}'");
        let list = group.join("', '");
        let fused = format!("{apart}\npins.merge = [{{ pins = ['{list}'], leads = 'fused' }}]");
        for pick in PICKS {
            let (apart, fused) = (make_at(&apart, pick), make_at(&fused, pick));
            let first = &group[0];
            let own = group.iter().map(|n| bounds(&apart, &format!("pin_{n}")));
            let whole = own.reduce(|[a, b], [c, d]| {
                [
                    [0, 1, 2].map(|k| a[k].min(c[k])),
                    [0, 1, 2].map(|k| b[k].max(d[k])),
                ]
            });
            let whole = whole.expect("leads");
            let name = format!("pin_{first}");
            let made = bounds(&fused, &name);
            for k in 0..2 {
                let same = near(made[k][0], whole[k][0]) && near(made[k][1], whole[k][1]);
                assert!(same, "{part} {pick:?}: {made:?} instead of {whole:?}");
            }
            assert!(fused.model.solids.iter().all(Solid::is_closed), "{part}");
            for lead in solids(&fused, &name) {
                for other in &fused.model.solids {
                    let beside = other.name.starts_with("pin_") && other.name != name;
                    let apart = !(beside && overlap(lead, other));
                    assert!(apart, "{part} {pick:?}: {name} is in {}", other.name);
                }
            }
        }
    }
}

/// FP-PIN-2.3: the lining of a half hole stays where the body has the hole, and the metal under the body
/// goes from one to the next.
#[test]
fn fused_terminals_keep_their_half_holes() {
    let g = make("jedec = 'LCC-16'\npins.merge = [{ pins = ['4', '5'], leads = 'fused' }]");
    let metal = solids(&g, "pin_4");
    assert_eq!(metal.len(), 3, "a plate and two linings");
    let body = Filled::new(solids(&g, "body")[0]);
    for lining in &metal[1..] {
        let own = Filled::new(lining);
        let inside = points(lining.bounds(), 400).filter(|p| own.holds(*p));
        let inside: Vec<_> = inside.collect();
        assert_ne!(inside, [[0.0; 3]; 0]);
        assert!(!inside.iter().any(|p| body.holds(*p)), "metal in ceramic");
    }
    let plate = Filled::new(metal[0]);
    assert!(plate.holds([-3.0, 0.0, 0.01]), "nothing between the two");
}

/// FP-PIN-2.3: leads that cannot be one stay separate, and a note says so.
#[test]
fn leads_that_cannot_be_one_get_a_note() {
    for (part, pins) in [
        ("MS-012-AA", ["4", "5"]),
        ("DIP-8", ["1", "2"]),
        ("BGA-64-5x5-0.5", ["A1", "A2"]),
    ] {
        let list = pins.join("', '");
        let text = format!(
            "jedec = '{part}'\npins.merge = [{{ pins = ['{list}'], pad = 'separate', leads = 'fused' }}]"
        );
        let said = notes(&text, codes::LEADS_APART);
        assert_eq!(said.len(), 1, "{part}");
        assert_eq!(said[0].1, pins, "{part}");
        assert_eq!(
            make(&text).package.pins[usize::from(part == "MS-012-AA") * 3]
                .leads
                .len(),
            2
        );
    }
    let one = "jedec = 'MS-012-AA'\npins = { missing = ['5'], merge = [{ pins = ['4', '5'], leads = 'fused' }] }";
    assert_eq!(notes(one, codes::LEADS_APART).len(), 0);
}

/// How wide the lead of pad 1 stands along its row.
fn width(g: &Generated) -> f64 {
    let pin = (g.package.pins.iter()).find(|p| p.lands[0].number == "1");
    let (_, width) = pin.expect("pad 1").leads[0].along_width().expect("a width");
    width
}

/// FP-PIN-2.5 and 2.6: with another width of a lead, its land and its metal change by as much at every
/// pick, in every family whose leads are in rows.
#[test]
fn a_lead_of_another_width_has_a_land_for_it() {
    for part in [
        "MS-012-AA",
        "QFN-32-5x5-0.5",
        "TO-252-3",
        "MS-018-AA",
        "LCC-16",
        "2X0402-CONCAVE",
        "XTAL-5032-2",
        "DIODE-0603",
        "BRIDGE-5.8X5.3",
        "LED-0404-4",
        "FUSE-1206-LAMINATE",
        "SMA",
        "SOD-123F",
        "EIA-1608-10",
        "INDUCTOR-MOLDED-0420",
        "INDUCTOR-SHIELDED-6033",
        "INDUCTOR-CORNER-5D28",
        "CAPAE-5x5.4",
    ] {
        let usual = make(&format!("jedec = '{part}'"));
        let was = width(&usual);
        for by in [-0.3 * was, 0.2 * was] {
            let text = format!(
                "jedec = '{part}'\npins.overrides.1.lead_width = {}",
                was + by
            );
            for pick in PICKS {
                let made = make_at(&text, pick);
                let (old, new) = (land(&usual, "1").size, land(&made, "1").size);
                let grown = [new[0] - old[0], new[1] - old[1]];
                assert!(
                    near(grown[0] + grown[1], by) && (near(grown[0], 0.0) || near(grown[1], 0.0)),
                    "{part} {pick:?}: the land grows by {grown:?}, not {by}"
                );
                assert!(near(width(&made), was + by), "{part} {pick:?}");
                // The metal on the board is as wide as the lead stands.
                let wide = solids(&made, "pin_1").into_iter().map(|s| {
                    let low = s.vertices.iter().filter(|v| v[2] < 0.01);
                    let along = usize::from(!near(grown[1], 0.0));
                    low.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                        [a.min(v[along]), b.max(v[along])]
                    })
                });
                let [lo, hi] = wide
                    .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
                    .expect("metal");
                assert!(near(hi - lo, was + by), "{part} {pick:?}: {} wide", hi - lo);
                assert!(made.model.solids.iter().all(Solid::is_closed), "{part}");
                assert!(!made.notes.iter().any(|n| n.code == codes::UNUSED_KEY));
            }
        }
    }
}

/// FP-PIN-2.6: the width of a wider corner terminal counts from its own, not from that of the others.
#[test]
fn a_wider_terminal_changes_from_its_own_width() {
    let array = "family = { type = 'chip_array', prefix = 'RESCAV', pins = 8 }\n\
        dims = { A = 0.5, D = 3.2, E = 1.6, L = 0.3, b = 0.4, b1 = 0.6, e = 0.8 }\n";
    let usual = land(&make(array), "1").size[1];
    let wider = make(&format!("{array}pins.overrides.1.lead_width = 0.7"));
    assert!(near(land(&wider, "1").size[1], usual + 0.1), "{usual}");
}

/// FP-PIN-2.5: a width that a lead or a land does not have changes nothing, and a note says so.
#[test]
fn a_width_that_nothing_has_gets_a_note() {
    for part in [
        "0805",
        "MICROMELF",
        "BGA-64-5x5-0.5",
        "DIP-8",
        "SPACER-2.7-3",
    ] {
        let Ok(usual) = try_make(&format!("jedec = '{part}'")) else {
            panic!("{part}");
        };
        let id = usual.package.pins[0].id.clone();
        let text = format!("jedec = '{part}'\npins.overrides.{id}.lead_width = 0.8");
        let made = make(&text);
        assert_eq!(made.footprint.lands, usual.footprint.lands, "{part}");
        assert_eq!(made.model, usual.model, "{part}");
        let said = notes(&text, codes::UNUSED_KEY);
        assert_eq!(said.len(), 1, "{part}");
        assert_eq!(said[0].1, [format!("pins.overrides.{id}.lead_width")]);
    }
    let ring = "jedec = 'SPACER-2.7-3'\npins.overrides.1.land_width = 2.0";
    let said = notes(ring, codes::UNUSED_KEY);
    assert_eq!(said[0].1, ["pins.overrides.1.land_width"]);
}

/// FP-PIN-2.9: a ring stays one around its hole.
#[test]
fn a_ring_takes_only_the_size_of_a_ring() {
    let sized =
        |part: &str, more: &str| try_make(&format!("jedec = '{part}'\n[pins.overrides.1]\n{more}"));
    let usual = make("jedec = 'SPACER-2.7-3'").footprint.lands[0].size[0];
    for (part, size) in [
        ("SPACER-2.7-3", "size = [1.0, 2.0]".to_owned()),
        ("SPACER-2.7-3", format!("size = [{}, {usual}]", usual + 1.0)),
        ("SPACER-RIGHT-ANGLE-3.3-PIN", "size = [4.0, 4.0]".to_owned()),
    ] {
        let e = sized(part, &size).expect_err(part);
        assert_eq!(e.at().as_deref(), Some("pins.overrides.1.size"), "{e}");
        assert!(matches!(e, Error::Field { .. }));
    }
    let wide = sized("SPACER-2.7-3", &format!("size = [{0}, {0}]", usual + 1.0));
    assert!(near(
        wide.expect("a ring").footprint.lands[0].size[0],
        usual + 1.0
    ));
}

/// FP-LAND-7.4 and FP-PIN-2.9: the paste moves in with the edge of a smaller ring, and its bars stay.
#[test]
fn the_paste_of_a_smaller_ring_stays_on_it() {
    for part in ["SPACER-2.7-3", "STANDOFF-M3-3"] {
        let usual = make(&format!("jedec = '{part}'"));
        let size = usual.footprint.lands[0].size[0];
        let sized = |to: f64| {
            try_make(&format!(
                "jedec = '{part}'\n[pins.overrides.1]\nsize = [{to}, {to}]"
            ))
        };
        // The edges of the paste, and how far its parts keep from the axes.
        let paste = |land: &Land| {
            let parts = land.paste.as_ref().expect("openings");
            let mut all = (f64::INFINITY, 0.0_f64, f64::INFINITY);
            for part in parts {
                let LandShape::Polygon(ring) = &part.shape else {
                    panic!("{:?}", part.shape)
                };
                for p in ring {
                    let p = [p[0] + part.center[0], p[1] + part.center[1]];
                    let r = p[0].hypot(p[1]);
                    all = (all.0.min(r), all.1.max(r), all.2.min(p[0].abs()));
                }
            }
            (parts.len(), all)
        };
        let (count, (from, to, bar)) = paste(&usual.footprint.lands[0]);
        let g = sized(size - 0.6).expect(part);
        let (left, (inner, outer, between)) = paste(&g.footprint.lands[0]);
        assert_eq!(left, count, "{part}");
        assert!(
            (inner - from).abs() < 1e-3 && (between - bar).abs() < 1e-3,
            "{part}"
        );
        assert!(
            outer <= to - 0.3 + 1e-6 && outer > to - 0.3 - 0.01,
            "{part}: {outer} of {to}"
        );
        // Too little is left of the paste.
        let error = sized(2.0 * from + 0.1).expect_err(part);
        assert_eq!(
            error.at().as_deref(),
            Some("pins.overrides.1.size"),
            "{error}"
        );
    }
}

/// FP-PIN-1.7: a key that names no position with a pad, or the number of another pad, gets a note with
/// both.
#[test]
fn a_key_that_is_no_position_or_the_number_of_another_gets_a_note() {
    let gone = |keys: &str| {
        notes(
            &format!("jedec = 'SOT-23'\n[pins]\n{keys}"),
            codes::NO_POSITION,
        )
    };
    let other = |keys: &str| {
        notes(
            &format!("jedec = 'SOT-23'\n[pins]\n{keys}"),
            codes::OTHER_NUMBER,
        )
    };
    for (keys, path) in [
        ("rename = { 2 = 'T' }", "pins.rename.2"),
        (
            "overrides = { 2 = { size = [1.0, 0.5] } }",
            "pins.overrides.2",
        ),
        ("no_lead = ['2']", "pins.no_lead"),
        ("merge = [{ pins = ['1', '2'] }]", "pins.merge[0].pins"),
    ] {
        let said = gone(keys);
        assert_eq!(said.len(), 1, "{keys}");
        assert_eq!(said[0].1, [path]);
        let text = &said[0].0;
        assert!(text.contains("position 2 has no pad"), "{text}");
        assert!(text.contains("number 2 is position 3"), "{text}");
        assert!(other(keys).is_empty(), "{keys}");
    }
    // It does what it says, for the pad with another number.
    let said = other("rename = { 3 = 'T' }");
    assert_eq!(said.len(), 1);
    assert!(
        said[0].0.contains("position 3, whose pad has the number 2"),
        "{said:?}"
    );
    assert!(said[0].0.contains("number 3 is position 5"), "{said:?}");
    // One that is joined into another.
    let soic =
        "jedec = 'MS-012-AA'\npins = { merge = [{ pins = ['5', '6'] }], rename = { 6 = 'D' } }";
    let said = notes(soic, codes::NO_POSITION);
    assert!(
        said[0].0.contains("position 6 is joined into 5"),
        "{said:?}"
    );
    // Keys of an outline without numbers of its own, and the outline's own keys, say nothing.
    for quiet in [
        "jedec = 'SOT-223'",
        "jedec = 'MS-012-AA'\npins = { rename = { 2 = 'T' }, no_lead = ['3'] }",
        "jedec = 'SOT-23'\npins = { rename = { 1 = 'B' } }",
        // Pad 2 is at two positions, of which this is one.
        "jedec = 'MS-012-AA'\npins = { numbers = ['1', '2', '3', '4', '5', '6', '7', '2'], rename = { 2 = 'C' } }",
    ] {
        let all = make(quiet).notes;
        assert!(
            all.iter().all(|n| !n.code.starts_with("footprint.pins")),
            "{all:?}"
        );
    }
}

/// FP-PIN-5.1: vias that are not within the pad are kept, and a note names them.
#[test]
fn vias_outside_the_exposed_pad_get_a_note() {
    let said = |at: &str| {
        let text = format!(
            "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\n\
             vias = {{ drill = 0.3, diameter = 0.6, positions = {at} }}"
        );
        notes(&text, codes::VIA_OUTSIDE)
    };
    let one = said("[[0, 0], [6, 6]]");
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].1, ["pins.exposed.vias.positions[1]"]);
    assert_eq!(said("[[0, 0], [1, 1]]").len(), 0);
}

/// FP-LAND-4.3: the note says how much is between the lands, also where that is less than asked for.
#[test]
fn the_note_on_narrow_lands_tells_the_gap_there_is() {
    let text = "family = { type = 'gull_wing_quad', pins_x = 16, pins_y = 16 }\n\
        dims = { A = 1.6, A1 = 0.1, b = [0.13, 0.18, 0.23], D = 9.0, D1 = 7.0, E = 9.0, E1 = 7.0, \
        L = 0.6, e = 0.4 }";
    let with = |least: f64| {
        let settings = Settings {
            least_gap: Some(least),
            ..Settings::default()
        };
        let made = try_make_with(text, &settings).expect("generates");
        let (a, b) = (land(&made, "1"), land(&made, "2"));
        let gap = (a.center[1] - b.center[1]).abs() - a.size[1];
        let note = made
            .notes
            .into_iter()
            .find(|n| n.code == codes::LANDS_SHORTENED);
        (gap, note.expect("a note").message)
    };
    let (gap, note) = with(0.3);
    assert!(gap < 0.3 - 1e-3, "{gap}");
    let told = format!("only {} mm of the 0.3 mm", (gap * 1000.0).round() / 1000.0);
    assert!(note.contains(&told), "{note}");
    let (gap, note) = with(0.2);
    assert!(
        near(gap, 0.2) && note.contains("to keep 0.2 mm"),
        "{gap}: {note}"
    );
}

/// FP-PIN-2.5: a lead that is moved keeps its width.
#[test]
fn a_moved_lead_keeps_its_width() {
    let g = make("jedec = 'MS-012-AA'\npins.overrides.1.lead_offset = 0.1");
    let usual = make("jedec = 'MS-012-AA'");
    let at = |g: &Generated| match g.package.pins[0].leads[0] {
        Lead::GullWing { along, width, .. } => (along, width),
        ref other => panic!("{other:?}"),
    };
    let (moved, own) = (at(&g), at(&usual));
    assert!(near((moved.0 - own.0).abs(), 0.1) && near(moved.1, own.1));
}
