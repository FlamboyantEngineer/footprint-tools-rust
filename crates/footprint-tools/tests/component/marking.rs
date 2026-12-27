//! Characters and the pin 1 dot on the body.

use footprint_tools::component::{
    Appearance, Component, Finish, Geometry, Glyph, Marking, Rule, Shape, Subject, Visibility,
    mark, mark_text, meshes, print, text,
};

use crate::fixture::{all, bga, made, mini4, qfn};

/// An L and a T: seven and four pixels down, then across.
const L: Glyph = [16, 16, 16, 16, 16, 16, 31];
const T: Glyph = [31, 4, 4, 4, 4, 4, 4];
const INK: Finish = Finish {
    slot: 5,
    color: [0.9, 0.9, 0.8, 1.0],
};

fn marked(g: &Geometry) -> Marking {
    mark(g, &[L, T], None, INK).unwrap_or_else(|e| panic!("{}: {e}", g.name))
}

/// Middle of every pixel: each is four vertices of its own, before the 24 of the dot.
fn pixels(m: &Marking) -> Vec<[f64; 2]> {
    let p = &m.mesh.mesh.positions;
    let middle =
        |q: &[[f32; 3]]| [0, 1].map(|k| q.iter().map(|p| f64::from(p[k])).sum::<f64>() / 4.0);
    p[..p.len() - 24].chunks(4).map(middle).collect()
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (0..2).all(|k| (a[k] - b[k]).abs() < 1e-6)
}

#[test]
fn text_is_centred_with_a_dot_at_the_first_contact() {
    let m = marked(&made(&qfn()));
    // 4 mm of body: the pitch is at its largest.
    assert_eq!((m.pitch, m.anchor), (Some(170_000), [0, 0, 900_000]));
    // Contact 1 is on the left, above the middle.
    assert_eq!(m.dot, Some([-1_830_000, 1_830_000]));
    let p = pixels(&m);
    assert_eq!(p.len(), 11 + 11);
    let pitch = 0.17;
    // The first column of the L, and the stem of the T six columns and two on.
    assert!(near(p[0], [-5.0 * pitch, 3.0 * pitch]));
    assert!(near(p[10], [-pitch, -3.0 * pitch]));
    assert!(near(p[11], [pitch, 3.0 * pitch]));
    assert!(near(p[21], [3.0 * pitch, -3.0 * pitch]));

    // Pixels are 0.92 of the pitch wide, the ink is 0.001 mm above the body and faces up.
    let mesh = &m.mesh.mesh;
    let side = f64::from(mesh.positions[1][0] - mesh.positions[0][0]);
    assert!((side.abs() - 0.92 * pitch).abs() < 1e-6, "{side}");
    assert!(mesh.positions.iter().all(|p| (p[2] - 0.901).abs() < 1e-6));
    assert!(mesh.normals.iter().all(|n| n[2] > 0.999));
    for t in mesh.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[t[k] as usize]);
        assert!((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0);
    }
    // The dot, of 0.72 pitch, reaches furthest to the left and up.
    let reach = 1.83 + 0.72 * pitch;
    assert!(near(
        [m.mesh.bounds[0][0], m.mesh.bounds[1][1]],
        [-reach, reach]
    ));
}

#[test]
fn text_without_a_dot_is_the_same_text() {
    let mut g = made(&qfn());
    let (dotted, plain) = (
        marked(&g),
        mark_text(&g, &[L, T], None, INK).expect("a marking"),
    );
    assert_eq!(plain.dot, None);
    assert_eq!((plain.anchor, plain.pitch), (dotted.anchor, dotted.pitch));
    let (all, plain_text) = (&dotted.mesh.mesh.positions, &plain.mesh.mesh.positions);
    assert_eq!(plain_text.len(), 4 * 22);
    assert_eq!(all[..plain_text.len()], plain_text[..]);
    // Eleven columns, less the 0.08 of a pitch that the pixels leave.
    let width = plain.mesh.bounds[1][0] - plain.mesh.bounds[0][0];
    assert!((width - 10.92 * 0.17).abs() < 1e-9);
    // Pin 1 does not matter, but some ink does.
    g.first_contact = "99".into();
    assert_eq!(mark_text(&g, &[L, T], None, INK), Ok(plain));
    for nothing in [&[][..], &[[0; 7]]] {
        let e = mark_text(&g, nothing, None, INK).expect_err("nothing");
        assert_eq!((e.rule, e.subject), (Rule::Empty, Subject::Marking));
    }
}

#[test]
fn every_package_takes_two_characters_inside_its_body() {
    for d in all() {
        let g = made(&d);
        let m = marked(&g);
        let [lo, hi] = g.solids[0].shape.bounds();
        let expected = ((hi[0] - lo[0]) / 16)
            .min((hi[1] - lo[1]) / 11)
            .min(170_000);
        assert_eq!(m.pitch, Some(expected), "{}", d.name);
        for k in 0..2 {
            assert!(m.mesh.bounds[0][k] > lo[k] as f64 / 1e6, "{}", d.name);
            assert!(m.mesh.bounds[1][k] < hi[k] as f64 / 1e6, "{}", d.name);
        }
    }
}

#[test]
fn marking_shows_and_hides_with_the_body() {
    let g = made(&qfn());
    let m = marked(&g);
    let c = Component::from(g);
    let count = |body, terminals| {
        let v = Visibility {
            body,
            terminals,
            unknown: true,
        };
        let view = meshes(&c, &Appearance::default(), v).expect("visible");
        view.with(&m).meshes.len()
    };
    assert_eq!((count(true, true), count(true, false)), (19, 2));
    assert_eq!(count(false, true), 17);
    let view = meshes(&c, &Appearance::default(), Visibility::default()).expect("visible");
    let view = view.with(&m);
    assert_eq!(view.meshes[18].finish, INK);
    assert!((view.bounds[1][2] - 0.901).abs() < 1e-12);
}

/// FP-COMP-5.5: a longer line has smaller pixels, or those that are asked for.
#[test]
fn a_part_number_fits_the_body() {
    // Four characters are 22.92 pitches of 0.17 mm, just inside 4 mm; five are not.
    let g = made(&qfn());
    let pitch = |n: usize| mark(&g, &vec![L; n], None, INK).expect("fits").pitch;
    assert_eq!([4, 5, 7].map(pitch), [170_000, 133_333, 95_238].map(Some));
    assert!(mark(&made(&mini4()), &[L; 3], None, INK).is_ok());
    let small = mark(&g, &[L; 7], Some(50_000), INK).expect("fits");
    assert!(near(
        [
            small.mesh.bounds[0][1],
            small.pitch.map_or(0.0, |p| p as f64)
        ],
        [-0.05 * 3.46, 50_000.0]
    ));
    // As high as asked for, wider than the body, or over the dot.
    for (n, pitch, fits) in [(7, 98_000, false), (1, 370_000, false), (1, 360_000, true)] {
        let made = mark(&g, &vec![L; n], Some(pitch), INK);
        assert_eq!(made.is_ok(), fits, "{n} of {pitch}");
    }
}

/// FP-COMP-5.8, FP-COMP-5.9: text in the stroke font, and shapes of the caller.
#[test]
fn text_and_shapes_are_printed_on_the_body() {
    let g = made(&qfn());
    let size = |m: &Marking| [0, 1].map(|k| m.mesh.bounds[1][k] - m.mesh.bounds[0][k]);
    let line = text(&g, "LM358DR", None, INK).expect("a text");
    assert_eq!((line.pitch, line.dot), (None, None));
    let [width, height] = size(&line);
    assert!(
        width > 3.2 && width < 3.6 && height > 0.3,
        "{width} {height}"
    );
    let middle = f64::midpoint(line.mesh.bounds[1][0], line.mesh.bounds[0][0]);
    assert!(middle.abs() < 0.1, "{middle}");
    let low = text(&g, "LM358DR", Some(0.3), INK).expect("a text");
    assert!(size(&low)[1] < 0.45 && size(&low)[0] < width);

    let ring = |r: f64| vec![[-r, -r], [r, -r], [r, r], [-r, r]];
    let logo = print(&g, &[vec![ring(1.0), ring(0.5)]], INK).expect("a logo");
    let p = &logo.mesh.mesh.positions;
    let area: f64 = (logo.mesh.mesh.indices.chunks(3))
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| p[t[k] as usize].map(f64::from));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
        })
        .sum();
    assert!((area - 3.0).abs() < 1e-6, "{area}");

    let refused = |m: Result<Marking, footprint_tools::component::Error>| m.expect_err("no").rule;
    assert_eq!(refused(text(&g, "LM358DR", Some(2.0), INK)), Rule::Range);
    assert_eq!(refused(text(&g, "L", Some(f64::NAN), INK)), Rule::Range);
    assert_eq!(refused(text(&g, " ", None, INK)), Rule::Empty);
    assert_eq!(refused(print(&g, &[vec![ring(2.1)]], INK)), Rule::Range);
    let nan = vec![[f64::NAN, 0.0], [1.0, 0.0], [1.0, 1.0]];
    assert_eq!(refused(print(&g, &[vec![nan]], INK)), Rule::Range);
    assert_eq!(
        refused(print(&g, &[vec![ring(1.0)[..2].to_vec()]], INK)),
        Rule::Shape
    );
    assert_eq!(refused(print(&g, &[], INK)), Rule::Empty);
}

#[test]
fn markings_that_do_not_fit_are_refused() {
    let g = made(&qfn());
    let rule = |g: &Geometry, glyphs: &[Glyph]| {
        let e = mark(g, glyphs, None, INK).expect_err("refused");
        assert_eq!(e.subject, Subject::Marking);
        e.rule
    };
    // Not even the smallest pitch gives room.
    assert_eq!(rule(&g, &[L; 40]), Rule::Range);
    assert_eq!(rule(&g, &[[32, 0, 0, 0, 0, 0, 0]]), Rule::Shape);
    // Without characters there is still the dot.
    assert_eq!(pixels(&mark(&g, &[], None, INK).expect("a dot")).len(), 0);

    let with_body = |max| {
        let mut g = made(&bga());
        let min = [0, 0, 400_000];
        g.solids[0].shape = Shape::Block { min, max };
        g
    };
    // 0.32 mm across gives the smallest pitch, 0.02 mm.
    assert!(mark(&with_body([320_000, 320_000, 500_000]), &[L], None, INK).is_ok());
    assert_eq!(
        rule(&with_body([319_999, 320_000, 500_000]), &[L]),
        Rule::Range
    );
    assert_eq!(
        rule(&with_body([320_000, 219_999, 500_000]), &[L]),
        Rule::Range
    );
    assert_eq!(rule(&with_body([i64::MIN, 0, i64::MAX]), &[L]), Rule::Range);

    let mut bare = g.clone();
    bare.solids.remove(0);
    assert_eq!(rule(&bare, &[L]), Rule::Missing);
    let mut unknown = g;
    unknown.first_contact = "99".into();
    assert_eq!(rule(&unknown, &[L]), Rule::Missing);
}
