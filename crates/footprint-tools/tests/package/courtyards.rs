//! The courtyard goes around the part and its lands, and around nothing else (FP-ART-1.6).

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::outlines;
use footprint_tools::{Pick, Spec, generate};

/// How far a courtyard can be off: its edges are on a grid of 0.01 mm, and what is printed on a part
/// stands 0.02 mm out of it.
const NEAR: f64 = 0.021;

#[test]
fn every_courtyard_fits_the_part_and_its_lands() {
    let wrong = Mutex::new(Vec::new());
    outlines::each_outline(|outline| {
        let id = &outline.id;
        let spec = Spec::from_toml(&format!("jedec = \"{id}\"")).expect("a spec");
        let made =
            generate(&spec, Pick::Max, &BTreeMap::new()).unwrap_or_else(|e| panic!("{id}: {e}"));
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let mut hold = |at: [f64; 2], half: [f64; 2]| {
            for k in 0..2 {
                lo[k] = lo[k].min(at[k] - half[k]);
                hi[k] = hi[k].max(at[k] + half[k]);
            }
        };
        for solid in &made.model.solids {
            for v in &solid.vertices {
                hold([v[0], v[1]], [0.0; 2]);
            }
        }
        for land in &made.footprint.lands {
            let (sin, cos) = land.rotation.to_radians().sin_cos();
            let half = land.size.map(|s| s / 2.0);
            hold(
                land.center,
                [
                    half[0] * cos.abs() + half[1] * sin.abs(),
                    half[0] * sin.abs() + half[1] * cos.abs(),
                ],
            );
        }
        let excess = made.package.courtyard_excess;
        let [a, b] = made.footprint.courtyard;
        let off = [
            lo[0] - excess - a[0],
            lo[1] - excess - a[1],
            b[0] - hi[0] - excess,
            b[1] - hi[1] - excess,
        ];
        if off.iter().any(|d| d.abs() > NEAR) {
            let line = format!("{id}: {off:.3?}");
            wrong.lock().expect("no other failed").push(line);
        }
    });
    let wrong = wrong.into_inner().expect("none failed");
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}
