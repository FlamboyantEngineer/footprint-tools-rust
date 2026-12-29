//! Stacked markings (FP-BODY-4.4), and the pin 1 dot under them (FP-BODY-3.1, FP-BODY-4.6).

use std::collections::BTreeMap;

use footprint_tools::package::BodyKind;
use footprint_tools::spec::Face;
use footprint_tools::{Generated, Pick, Spec, generate, jedec};

fn make(text: &str) -> Generated {
    generate(
        &Spec::from_toml(text).expect("spec"),
        Pick::Nom,
        &BTreeMap::new(),
    )
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A square package whose text reads along X, with these markings.
fn marked(markings: &str) -> Generated {
    make(&format!(
        "jedec = 'QFN-16-3x3-0.5'\nmarkings = [{markings}]"
    ))
}

/// Bottom and top of the ink of every line.
fn ink(g: &Generated) -> Vec<[f64; 2]> {
    (g.model.solids.iter())
        .filter(|s| s.sheet)
        .map(|s| [s.bounds().0[1], s.bounds().1[1]])
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn lines_with_a_height_do_not_overlap() {
    for heights in [[0.3, 0.3, 0.3], [0.6, 0.2, 0.3], [0.1, 0.5, 0.8]] {
        let [a, b, c] = heights;
        let g = marked(&format!(
            "{{ text = 'ABCDEFGH', height = {a} }}, {{ text = '1234', height = {b} }}, {{ text = 'XY', height = {c} }}"
        ));
        let at: Vec<f64> = g.model.markings.iter().map(|m| m.at[1]).collect();
        assert!(close(at[0] - at[1], 0.8 * (a + b)), "{at:?}");
        assert!(close(at[1] - at[2], 0.8 * (b + c)), "{at:?}");
        // The block is centred.
        assert!(close(at[0] + a / 2.0, -(at[2] - c / 2.0)), "{at:?}");
        let ink = ink(&g);
        assert!(ink[0][0] > ink[1][1] && ink[1][0] > ink[2][1], "{ink:?}");
    }
    // Text that reads down keeps its order: the first line is on the right.
    let g = make(
        "jedec = 'MS-012-AA'\nmarkings = [{ text = 'A', height = 0.5 }, { text = 'B', height = 0.5 }]",
    );
    let [a, b] = [0, 1].map(|k| g.model.markings[k].at);
    assert!(
        close(a[0], 0.4) && close(b[0], -0.4) && close(a[1], 0.0),
        "{a:?} {b:?}"
    );
}

#[test]
fn placed_lines_leave_the_stack_alone() {
    let alone = marked("{ text = '1234' }").model.markings[0].clone();
    assert_eq!(alone.at, [0.0, 0.0]);
    for order in [
        "{ text = 'TI', at = [0.8, -0.8], height = 0.3 }, { text = '1234' }",
        "{ text = '1234' }, { text = 'TI', at = [0.8, -0.8], height = 0.3 }, { text = 'X', at = [0.8, 0.8] }",
        "{ text = 'A LINE THAT SETS NO HEIGHT BUT ITS OWN', at = [0, -1], height = 0.1 }, { text = '1234' }",
    ] {
        let g = marked(order);
        let line = g
            .model
            .markings
            .iter()
            .find(|m| m.text == "1234")
            .expect("the line");
        assert!(
            close(line.at[0], 0.0) && close(line.at[1], 0.0),
            "{order}: {line:?}"
        );
        assert!(close(line.height, alone.height), "{order}: {line:?}");
    }
    // Equal lines without heights: as ever, 1.6 heights apart around the centre.
    let g = marked("{ text = '1234' }, { text = '5678' }");
    let [a, b] = [&g.model.markings[0], &g.model.markings[1]];
    assert!(
        close(a.height, b.height) && close(a.at[1], 0.8 * a.height) && close(b.at[1], -a.at[1])
    );
}

#[test]
fn the_dot_lies_on_the_flat_top_under_the_ink() {
    let mut bodies: Vec<String> = (jedec::outlines().iter())
        .map(|o| format!("jedec = \"{}\"\npolarized = true", o.id))
        .collect();
    // A steep draft, a large chamfer, and a chip far below the smallest outline.
    bodies.push("jedec = 'SOT-23-6'\nbody = { draft = 0.6 }".into());
    bodies.push("jedec = 'SOT-23-6'\nbody = { pin1_chamfer = 0.7 }".into());
    bodies.push("polarized = true\nfamily = { type = 'chip', prefix = 'LEDC' }\ndims = { L = 0.25, W = 0.125, T = 0.1, t = 0.05 }".into());
    for text in bodies {
        let dotted = format!("{text}\npin1 = {{ kind = 'dot' }}");
        let plain = make(&dotted);
        // Lamps take no text, and that of round and standing parts is not in the plane of the dot.
        let printed = (plain.package.body.panels().first())
            .is_some_and(|p| p.face == Face::Top && p.round.is_none());
        let g = if printed {
            make(&format!(
                "{dotted}\nmarkings = [{{ text = 'MMMM' }}, {{ text = 'MMMM' }}]"
            ))
        } else {
            plain
        };
        let b = &g.package.body;
        // One on the front of a standing part is tested in `chips_and_inductors.rs`.
        if b.front_mark.is_some() {
            continue;
        }
        let rim = match b.kind {
            BodyKind::Molded { draft, .. } => draft,
            BodyKind::Chip { radius, .. } => radius,
            BodyKind::Capped { .. } => b.inset(),
            // On the brim of the cover, which `metal_covers.rs` tests.
            BodyKind::Covered { cover, .. } => (b.x - cover.size[0]) / 2.0,
            BodyKind::Bga { .. } | BodyKind::Parts => 0.0,
            BodyKind::Ceramic { rim, .. } => rim,
        };
        let dot = (g.model.solids.iter())
            .find(|s| s.name == "pin1_mark")
            .expect("a dot");
        let (lo, hi) = dot.bounds();
        let most = [b.x / 2.0 - rim + 1e-9, b.y / 2.0 - rim + 1e-9];
        for k in 0..2 {
            assert!(
                lo[k] - b.at[k] >= -most[k] && hi[k] - b.at[k] <= most[k],
                "{text}: {lo:?} {hi:?}"
            );
        }
        if printed {
            let ink = g.model.solids.iter().find(|s| s.sheet).expect("ink");
            assert!(ink.bounds().0[2] > hi[2] + 1e-3, "{text}");
        }
    }
    // A diameter and a centre of the spec stay as they are.
    let g = make("jedec = '0603'\npin1 = { kind = 'dot', diameter = 0.4, at = [0.1, 0.2] }");
    let dot = g
        .model
        .solids
        .iter()
        .find(|s| s.name == "pin1_mark")
        .expect("a dot");
    assert!(close(dot.bounds().1[0], 0.3) && close(dot.bounds().0[0], -0.1));
}
