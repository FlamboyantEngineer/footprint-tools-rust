//! STEP files of the shapes at the limits, read back: the size and the volume of each solid
//! (FP-FILE-1.1).

use std::collections::BTreeMap;

use footprint_tools::elements::{self, Kind};
use footprint_tools::export::step;
use footprint_tools::solid::{Material, Solid};
use footprint_tools::{Model, Pick, Spec, generate, supplied};

/// FP-FILE-1.9. Follow the assembly links as a CAD reader does, including every rotation.
#[test]
fn each_occurrence_puts_its_lead_on_the_right_pad() {
    use pcb_scene3d::math::apply;
    use pcb_scene3d::step::source::Source;

    for (id, count) in [("LQFP-48-7x7-0.5", 48), ("BGA-64-5x5-0.5", 64)] {
        let made = crate::common::outline(id);
        let text = step::write(&made.model, &step::StepInfo::default());
        let file = Source::read(&text).expect("a STEP assembly");
        let products = file.products();
        let root = products
            .values()
            .find(|p| p.name == "package")
            .expect("package");
        let pin = file
            .bodies()
            .values()
            .find(|b| b.name.starts_with("pin_"))
            .expect("pin");
        let first = crate::common::solid(&made, &pin.name);
        assert_eq!(pin.placements.len(), count);
        assert_eq!(pin.color, Some(first.color));
        let mut names = std::collections::BTreeSet::new();
        for usage in root.children.iter().filter(|c| c.name.starts_with("pin_")) {
            assert_eq!(Some(usage.product), pin.product);
            assert!(names.insert(&usage.name));
            let original = crate::common::solid(&made, &usage.name);
            let transform = usage.placement.expect("placed");
            assert!(pin.placements.contains(&transform));
            for &v in &first.vertices {
                let p = apply(&transform, v);
                let near = |q: &[f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-6);
                assert!(original.vertices.iter().any(near), "{} {p:?}", usage.name);
            }
        }
        assert_eq!(names.len(), count);
    }
}

/// Reads the STEP file of one solid and compares it with the solid's facets, and with its volume: the
/// file is at most that part off.
fn reads_back(what: &str, s: &Solid, full: f64, most: f64) {
    let model = Model {
        solids: vec![s.clone()],
        markings: Vec::new(),
    };
    let text = step::write(&model, &step::StepInfo::default());
    let triangles = supplied::triangles("a.step", text.as_bytes())
        .unwrap_or_else(|e| panic!("{what}, {}: {e}", s.name));
    let mut volume = 0.0;
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for [a, b, c] in triangles {
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
        for p in [a, b, c] {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let what = format!("{what}, {}: {volume} for {full}", s.name);
    // The reader makes facets of its own of every curve.
    assert!((volume / full - 1.0).abs() < most, "{what}");
    let bounds = s.bounds();
    for k in 0..3 {
        assert!(
            (lo[k] - bounds.0[k]).abs() < 0.02,
            "{what}: {lo:?} {bounds:?}"
        );
        assert!(
            (hi[k] - bounds.1[k]).abs() < 0.02,
            "{what}: {hi:?} {bounds:?}"
        );
    }
}

#[test]
fn shapes_at_the_limits_read_back_from_step() {
    let sot = |c: f64, body: &str| {
        format!(
            "[family]\ntype = 'gull_wing_dual'\npins = 2\n[dims]\ne = 0.5\nb = 0.22\nL = 0.2\nE = 1.6\nE1 = 1.2\nD = 1.6\nA = 0.55\nA1 = 0.02\nc = {c}\n[body]\n{body}"
        )
    };
    let folded = "[family]\ntype = 'molded_flat'\nprefix = 'DIOM'\n[dims]\nL = 5.0\nLp = 1.2\nb = 1.4\nD = 4.3\nE = 2.6\nA = 2.3\nA1 = 0.4\nc = 0.2";
    let ball = "[family]\ntype = 'bga'\nrows = 1\ncols = 2\n[dims]\nA = 1.5\nA1 = 0.39\nb = 0.4\nD = 3\nE = 3\ne = 0.8";
    for text in [
        sot(0.1, ""),
        sot(0.12, "pin1_chamfer = 0.03"),
        sot(0.19, "pin1_chamfer = 0.05\ndraft = 0.2"),
        sot(0.3, ""),
        "jedec = 'SC-70'".to_owned(),
        "jedec = 'MS-012-AA'".to_owned(),
        folded.to_owned(),
        ball.to_owned(),
    ] {
        for pick in [Pick::Nom, Pick::Max] {
            let spec = Spec::from_toml(&text).expect("spec");
            let g = generate(&spec, pick, &BTreeMap::new()).expect("generates");
            for name in ["body", "pin_2", "pin_A1"] {
                if let Some(s) = g.model.solids.iter().find(|s| s.name == name) {
                    // The file has the true ball, of which the model and the reader each have
                    // some coarse facets.
                    let ball = (elements::of(&g).into_iter()).find(|e| {
                        e.kind == Kind::Ball && e.pin.as_deref() == name.strip_prefix("pin_")
                    });
                    let (full, most) = ball.map_or((s.volume(), 0.08), |b| (b.volume(), 0.14));
                    reads_back(&text, s, full, most);
                }
            }
        }
    }
    for (size, radius) in [
        ([1.0, 0.2, 0.2], 1.0),
        ([1.0, 0.2, 0.5], 0.1),
        ([0.2, 0.2, 0.2], 0.1),
        ([0.1, 1.0, 1.0], 0.2),
    ] {
        for ends in [[false, false], [true, false], [true, true]] {
            let c = [0.5, 0.5, 0.5, 1.0];
            let s = Solid::rounded_bar("bar", c, Material::Metal, [0.0; 3], size, radius, ends);
            // A full circle is a true cylinder in the file, which the reader gives eight
            // facets, and the solid here 16.
            let full = 2.0 * radius >= size[1].min(size[2]) - 1e-9;
            let most = if full { 0.13 } else { 0.08 };
            reads_back(&format!("{size:?} {radius} {ends:?}"), &s, s.volume(), most);
        }
    }
}
