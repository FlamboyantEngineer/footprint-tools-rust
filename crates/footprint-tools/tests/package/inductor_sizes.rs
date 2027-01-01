//! Shielded inductors of sizes unlike the built-in ones (spec FP-FAM-7.13).

use crate::common::{Filled, bounds, make_at, near};
use footprint_tools::solid::{P3, Solid};
use footprint_tools::{Generated, Pick, codes};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];
const FORMS: [&str; 4] = ["shielded", "tower", "corner", "base"];

fn made(form: &str, dims: &str, pick: Pick) -> Generated {
    let text = format!(
        "family = {{ type = 'can', prefix = 'INDS' }}\nbody.form = '{form}'\ndims = {{ {dims} }}"
    );
    make_at(&text, pick)
}

/// Whether two solids touch or overlap: a point a little off a side of one is in the other.
fn meets(a: &Filled, b: &Filled) -> bool {
    let near = |p: P3| {
        (0..6).any(|k| {
            let mut q = p;
            q[k / 2] += if k % 2 == 0 { 2e-3 } else { -2e-3 };
            b.holds(q)
        })
    };
    (0..a.solid.faces.len())
        .flat_map(|i| a.solid.face_triangles(i))
        .any(|t| {
            let t = t.map(|i| a.solid.vertices[i as usize]);
            (1..8).any(|i| {
                (1..8 - i).any(|j| {
                    let [u, v] = [f64::from(i) / 8.0, f64::from(j) / 8.0];
                    near([0, 1, 2].map(|k| u * t[0][k] + v * t[1][k] + (1.0 - u - v) * t[2][k]))
                })
            })
        })
}

/// Nothing is loose: every solid is joined to the first one.
fn assert_one_piece(g: &Generated, what: &str) {
    let all: Vec<Filled> = (g.model.solids.iter())
        .filter(|s| !s.sheet)
        .map(Filled::new)
        .collect();
    let mut joined = vec![false; all.len()];
    joined[0] = true;
    let mut from = vec![0];
    while let Some(i) = from.pop() {
        for k in 0..all.len() {
            if !joined[k] && (meets(&all[i], &all[k]) || meets(&all[k], &all[i])) {
                joined[k] = true;
                from.push(k);
            }
        }
    }
    let loose: Vec<&str> = (all.iter().zip(&joined))
        .filter(|(_, joined)| !**joined)
        .map(|(s, _)| s.solid.name.as_str())
        .collect();
    assert!(loose.is_empty(), "{what}: {loose:?} are loose");
}

fn corners<'a>(g: &'a Generated, name: &'a str) -> impl Iterator<Item = P3> + 'a {
    let own = g
        .model
        .solids
        .iter()
        .filter(move |s| s.name.starts_with(name));
    own.flat_map(|s| s.vertices.iter().copied())
}

/// FP-FAM-7.13: the corners that a square shield stands on are under it, however wide the terminals are.
#[test]
fn the_feet_of_a_shield_are_under_it() {
    for (e, d) in [(5.0, 5.0), (8.0, 5.0)] {
        for share in [0.3, 0.5, 0.6, 0.7, 0.8, 0.9] {
            let dims = format!(
                "A = 3.0, D = {d}, E = {e}, L = {e}, Lp = 1.2, b = {}",
                share * d
            );
            let g = made("shielded", &dims, Pick::Nom);
            let what = format!("{e} x {d}, b {share}");
            let round = 0.14 * d;
            for [x, y, _] in corners(&g, "foot_") {
                let past = [x.abs() - (e / 2.0 - round), y.abs() - (d / 2.0 - round)];
                let out = past[0].max(0.0).hypot(past[1].max(0.0)) - round;
                assert!(out < 1e-6, "{what}: {x}, {y} is {out} mm outside");
            }
            assert!(g.model.solids.iter().all(Solid::is_closed), "{what}");
            assert_one_piece(&g, &what);
        }
    }
}

/// FP-FAM-7.13: a core that leaves no room for its shield is drawn smaller, and a note says so.
#[test]
fn a_large_core_stays_in_its_shield() {
    for form in FORMS {
        for core in [4.0, 4.3, 4.5, 4.6, 4.9] {
            let dims =
                format!("A = 3.0, D = 5.0, E = 5.0, L = 5.0, Lp = 1.2, b = 1.5, D1 = {core}");
            let g = made(form, &dims, Pick::Nom);
            let (lo, hi) = g.model.bounds();
            let out = (0..2).map(|k| hi[k].max(-lo[k])).fold(0.0, f64::max);
            assert!(out < 2.5 + 1e-6, "{form}, {core}: {out}");
            let held = g
                .notes
                .iter()
                .any(|n| n.code == codes::BODY_HELD && n.items == ["D1"]);
            let most = if form == "tower" { 4.75 } else { 4.36 };
            assert_eq!(held, core > most, "{form}, {core}: {:?}", g.notes);
        }
    }
}

/// FP-FAM-7.13: terminals that reach past the body are as long as `L` says, and joined to it.
#[test]
fn terminals_past_the_body_hold_on_to_it() {
    for form in FORMS {
        for more in [0.0, 0.1, 0.3, 0.5, 0.8, 1.0] {
            let l = 6.6 + more;
            let dims = format!("A = 3.0, D = 6.6, E = 6.6, L = {l}, Lp = 1.5, b = 2.0");
            for pick in PICKS {
                let g = made(form, &dims, pick);
                let what = format!("{form}, L {l}, {pick:?}");
                for (name, k) in [("pin_1", 0), ("pin_2", 1)] {
                    let end = bounds(&g, name)[k][0].abs();
                    assert!(near(end, l / 2.0), "{what}: {name} ends at {end}");
                }
                assert!(g.model.solids.iter().all(Solid::is_closed), "{what}");
                assert_one_piece(&g, &what);
            }
        }
        let dims = "A = 3.0, D = 6.6, E = [6.4, 6.6, 6.8], L = [6.5, 6.8, 7.1], Lp = 1.5, b = 2.0";
        for pick in PICKS {
            assert_one_piece(&made(form, dims, pick), form);
        }
    }
}

/// FP-VAL-1.1: a body of any width, as while its size is typed, gives a part or an error.
#[test]
fn a_narrow_body_does_not_stop_the_generator() {
    for form in FORMS {
        for e in [0.001, 0.01, 0.1, 0.24, 0.4, 0.7, 1.0] {
            for c in ["", ", c = 0.5"] {
                let text = format!(
                    "family = {{ type = 'can', prefix = 'INDS' }}\nbody.form = '{form}'\n\
                     dims = {{ A = 2.7, D = 1.5, E = {e}, L = 6.0, Lp = 1.35, b = 5.4{c} }}"
                );
                for pick in PICKS {
                    if let Ok(g) = crate::common::try_make_at(&text, pick) {
                        let closed = g.model.solids.iter().all(Solid::is_closed);
                        assert!(closed, "{form}, {e}, {pick:?}");
                    }
                }
            }
        }
    }
}
