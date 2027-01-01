//! Sizes of through-hole parts that no built-in outline has: where the pins stand, what does not go
//! together, and what is inside (FP-FAM-8, FP-BODY-7).

use std::collections::BTreeMap;

use crate::common::{bounds, make, make_at, one, refused, solid, try_make};
use crate::outlines;
use footprint_tools::kinds::{self, Positions};
use footprint_tools::solid::Solid;
use footprint_tools::spec::Family;
use footprint_tools::{Dim, Error, Generated, Pick, Spec, codes, generate};

/// The number and the middle of every land.
fn lands(g: &Generated) -> Vec<(String, [f64; 2])> {
    let all = g.footprint.lands.iter();
    all.map(|l| (l.number.clone(), l.center)).collect()
}

/// The field that the error of a spec is at.
fn field(text: &str) -> String {
    match try_make(text) {
        Err(Error::Field { at, .. }) => at,
        other => panic!("{text}: {:?}", other.map(|g| g.footprint.name)),
    }
}

fn can(pins: &str) -> String {
    format!(
        "family = {{ type = 'round_can', prefix = 'TO', pins = {pins} }}\n\
         dims = {{ D = 5.6, D1 = 4.7, A = 5.3, b = 0.45, e = 2.54 }}\n"
    )
}

/// FP-FAM-8.6: two and three pins have the places of four, numbered in order.
#[test]
fn a_can_of_two_or_three_pins_has_the_places_of_four() {
    let three = make(&can("3"));
    let of_four = make(&format!("{}pins.missing = ['4']", can("4")));
    assert_eq!(three.footprint.lands, of_four.footprint.lands);
    assert_eq!(three.footprint.name, of_four.footprint.name);
    let two = make(&can("2"));
    let of_four = make(&format!("{}pins.numbers = ['1', '', '2', '']", can("4")));
    assert_eq!(two.footprint.lands, of_four.footprint.lands);
    // So that they fit the outline of that name.
    assert_eq!(lands(&two), lands(&make("jedec = 'TO-18-2'")));
}

/// FP-FAM-8.6: in every kind of a form that is a can, the tab is 45 degrees from pin 1.
#[test]
fn the_tab_of_a_can_from_a_form_is_beside_pin_1() {
    let mut cans = 0;
    for kind in kinds::all() {
        for left in [2, 3] {
            let family = kind.family(Positions {
                left,
                ..Positions::default()
            });
            if !matches!(family, Family::RoundCan { .. }) {
                continue;
            }
            let mut spec = Spec {
                family: Some(family),
                ..Spec::default()
            };
            for (row, v) in [("D", 9.1), ("A", 6.35), ("b", 0.45), ("e", 5.08)] {
                spec.dims.set(row, Dim::basic(v));
            }
            let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a can");
            let [x, y] = made.footprint.lands[0].center;
            assert!((x + 1.796).abs() < 1e-3 && (y - 1.796).abs() < 1e-3);
            let (lo, hi) = solid(&made, "tab").bounds();
            assert!(lo[1] > 4.0 && (lo[0] + hi[0]).abs() < 1e-9);
            cans += 1;
        }
    }
    assert!(cans >= 2);
}

/// FP-FAM-8.6: the side of a square bridge is enough, and `e` is the circle of its pins.
#[test]
fn a_square_bridge_needs_its_side_only() {
    let bridge = |rows: &str| {
        make(&format!(
            "family = {{ type = 'round_can', prefix = 'BR', pins = 4 }}\n\
             dims = {{ A = 11, b = 1, e = 25.456, P = 5, {rows} }}"
        ))
    };
    let (side, both) = (bridge("E = 28.6"), bridge("E = 28.6, D = 28.6"));
    assert_eq!(side.footprint, both.footprint);
    assert_eq!(side.package.body, both.package.body);
    let [a, b] = [0, 1].map(|i| side.footprint.lands[i].center);
    assert!(((a[0] - b[0]).hypot(a[1] - b[1]) - 18.0).abs() < 1e-3);
    let round = bridge("D = 28.6");
    assert_eq!(round.footprint.lands, side.footprint.lands);
}

/// FP-FAM-8.6, FP-ART-1.6, FP-VAL-4.10: a can that is wider than its flange, and pins beside it, are no part.
#[test]
fn a_can_is_within_its_flange_and_its_pins_under_it() {
    assert_eq!(field("jedec = 'TO-5-2'\ndims = { D1 = 12.4 }"), "dims.D1");
    assert_eq!(field("jedec = 'TO-5-2'\ndims = { e = 12 }"), "dims.e");
    let square = |e: f64| {
        format!(
            "family = {{ type = 'round_can', prefix = 'BR', pins = 4 }}\n\
             dims = {{ E = 15, A = 6, b = 1, e = {e} }}"
        )
    };
    assert!(try_make(&square(19.0)).is_ok());
    assert_eq!(field(&square(21.5)), "dims.e");
}

/// FP-FAM-8.3, FP-VAL-4.10: straight pins stand under their body.
#[test]
fn a_socket_or_an_oscillator_covers_its_pins() {
    for (prefix, pins) in [("DIPS", 8), ("OSC", 4)] {
        let wide = |e1: f64| {
            format!(
                "family = {{ type = 'dual_in_line', prefix = '{prefix}', pins = {pins} }}\n\
                 dims = {{ e = 2.54, eA = 7.62, b = 0.46, c = 0.25, E1 = {e1}, D = 10.5, A = 4.5 }}"
            )
        };
        assert_eq!(field(&wide(6.35)), "dims.E1", "{prefix}");
        assert!(try_make(&wide(7.87)).is_ok(), "{prefix}");
    }
}

/// FP-FAM-8.4, FP-VAL-4.10: a dipped array is as long as its row of pins.
#[test]
fn a_dipped_array_covers_its_pins() {
    let long = |d: f64| format!("jedec = 'RESISTOR-SIP-6'\ndims = {{ D = {d} }}");
    assert_eq!(field(&long(10.6)), "dims.D");
    assert!(refused(&long(10.6)).contains("12.700 mm apart along D"));
    for d in [12.8, 15.14] {
        let g = make(&long(d));
        let (lo, hi) = solid(&g, "body").bounds();
        assert!(solid(&g, "body").volume() > 100.0);
        assert!(hi[0] - lo[0] > d - 1e-6);
    }
}

/// FP-FAM-8.7, FP-VAL-4.10: the pins of a right-angle header lie over the board.
#[test]
fn the_lowest_row_of_a_right_angle_header_is_over_the_board() {
    let header = |rows: usize, a: f64| {
        format!(
            "family = {{ type = 'header', prefix = 'HDRRA', pins = 2, rows = {rows} }}\n\
             dims = {{ b = 0.64, e = 2.54, A = {a} }}"
        )
    };
    for rows in [2, 4] {
        assert_eq!(field(&header(rows, 2.54)), "dims.A");
        let g = make(&header(rows, 2.54 * rows as f64));
        let last = solid(&g, &format!("pin_{rows}"));
        // Beside its hole.
        let beside = last.vertices.iter().filter(|p| p[0] > 0.0 && p[2] < 0.0);
        let hole = g.footprint.lands[rows - 1].center[0] + 0.5;
        assert!(beside.into_iter().all(|p| p[0] < hole));
    }
    assert!(refused(&header(2, 2.54)).contains("3.180"));
}

/// FP-LAND-6.8: the slots of a socket are along the wide side of its contacts.
#[test]
fn a_contact_of_a_socket_fits_its_slot() {
    for prefix in ["HDRSV", "HDRSRA"] {
        let g = make(&format!(
            "family = {{ type = 'header', prefix = '{prefix}', pins = 3, rows = 1 }}\n\
             dims = {{ e = 2.54, A = 8.5, b = 0.64 }}\n\
             footprint.through = {{ hole = 0.55, slot_length = 0.9 }}"
        ));
        for land in &g.footprint.lands {
            let slot = land.slot.expect("a slot");
            assert!((slot.length, slot.rotation) == (0.9, 90.0), "{prefix}");
            let pin = solid(&g, &format!("pin_{}", land.number));
            for p in pin.vertices.iter().filter(|p| p[2] < 0.0) {
                let [x, y] = [0, 1].map(|k| (p[k] - land.center[k]).abs());
                let end = (y - (0.9 - 0.55) / 2.0).max(0.0);
                assert!(x.hypot(end) <= 0.55 / 2.0, "{prefix} {p:?}");
            }
        }
    }
}

/// FP-BODY-2.8, FP-FAM-8.3: what is wider than the hole of a pin does not go into the board.
#[test]
fn shoulders_end_on_the_board() {
    outlines::each_outline(|o| {
        let through = matches!(
            o.family(),
            Family::DualInLine { .. }
                | Family::SingleInLine { .. }
                | Family::RoundCan { .. }
                | Family::Axial { .. }
                | Family::Radial { .. }
                | Family::Flange { .. }
        );
        if !through {
            return;
        }
        let text = format!("jedec = \"{}\"", o.id);
        let g = make_at(&text, Pick::Max);
        for land in &g.footprint.lands {
            let Some(drill) = land.drill else { continue };
            let name = format!("pin_{}", land.number);
            let own = g.model.solids.iter().filter(|s| s.name == name);
            for p in own.flat_map(|s| &s.vertices).filter(|p| p[2] < -0.001) {
                let off = (p[0] - land.center[0]).hypot(p[1] - land.center[1]);
                assert!(off < drill / 2.0 + 1e-6, "{} {name}: {p:?}", o.id);
            }
        }
    });
}
