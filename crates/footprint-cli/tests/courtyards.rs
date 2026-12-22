//! The courtyard of every package in the library files (FP-ART-1.6).

use std::collections::BTreeMap;

use ecad_model::board::Board;
use ecad_model::geometry::BBox;
use ecad_model::layer::{Layer, Side};
use footprint_tools::{Pick, Spec, ecad, generate, jedec};

/// Families without a built-in outline, and a package whose body is beside its leads.
const MORE: [&str; 5] = [
    "family = { type = 'header', prefix = 'HDRV', rows = 2, pins = 5 }\n\
     dims = { e = 2.54, b = 0.64, A = 8.5 }",
    "family = { type = 'header', prefix = 'HDRSRA', rows = 1, pins = 5 }\n\
     dims = { e = 2.54, b = 0.64, A = 2.54 }",
    "family = { type = 'test_point', prefix = 'TPC' }\ndims = { b = 1.0, D = 2.5, A = 5.8 }",
    "family = { type = 'grid_array', prefix = 'PGA', rows = 5, cols = 5 }\n\
     dims = { A = 4, A1 = 1, b = 0.46, D = 14, E = 14, e = 2.54, L = 3.2 }",
    "family = { type = 'custom' }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n\
     [[pins.extra]]\nnumber = '1'\nat = [2, -1]\nsize = [1.6, 1.6]",
];

/// The box around the drawing on the courtyard layer, millimetres.
fn courtyard(b: &Board) -> Option<[[f64; 2]; 2]> {
    let mut all = BBox::default();
    let drawn = (b.graphics.iter()).filter(|g| g.layer == Layer::Courtyard(Side::Top));
    for g in drawn {
        all.union(&g.shape.bbox());
    }
    let mm = |v: i64| v as f64 / 1e6;
    (!all.is_empty()).then(|| {
        [
            [mm(all.min.x), mm(all.min.y)],
            [mm(all.max.x), mm(all.max.y)],
        ]
    })
}

#[test]
fn every_package_has_a_courtyard_in_both_libraries() {
    let mut texts: Vec<String> = (jedec::all().iter())
        .map(|o| format!("jedec = \"{}\"", o.id))
        .collect();
    texts.extend(MORE.map(str::to_owned));
    for text in &texts {
        let spec = Spec::from_toml(text).expect("a spec");
        let g =
            generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap_or_else(|e| panic!("{text}: {e}"));
        let [lo, hi] = g.footprint.courtyard;
        // It has the lands, the body and what sticks out of it inside.
        let [a, b] = g.package.body.envelope();
        for l in &g.footprint.lands {
            let half = 0.5 * l.size[0].min(l.size[1]);
            for k in 0..2 {
                let inside = l.center[k] - half > lo[k] && l.center[k] + half < hi[k];
                assert!(inside, "{text}: pad {}", l.number);
            }
        }
        assert!((0..2).all(|k| a[k] > lo[k] && b[k] < hi[k]), "{text}: body");

        let board = ecad::to_board(&g.footprint, vec![]);
        let options = kicad_tools::write::FootprintOptions::default();
        let file = kicad_tools::write::footprint_with_report(&board, &options).expect("KiCad");
        let kicad = kicad_tools::pcb::read_footprint("a.kicad_mod", &file.text).expect("reads");
        let options = altium_tools::write::LibraryOptions {
            file_name: "a.PcbLib".into(),
        };
        let file = altium_tools::write::pcblib(std::slice::from_ref(&board), &options);
        let altium = altium_tools::pcb::read_pcblib("a.PcbLib", &file.bytes).expect("reads");
        for (what, design) in [("KiCad", &kicad), ("Altium", &altium)] {
            let all = design.footprints.first().expect("a footprint");
            let found = courtyard(all).unwrap_or_else(|| panic!("{text}: none in {what}"));
            for k in 0..2 {
                // The box of the drawing may have half the pen around it.
                let near = |a: f64, b: f64| (a - b).abs() < 0.03;
                // Y may point the other way.
                let same = near(found[0][k], lo[k]) && near(found[1][k], hi[k]);
                let turned = near(found[0][k], -hi[k]) && near(found[1][k], -lo[k]);
                assert!(
                    same || k == 1 && turned,
                    "{text}: {what} {found:?} {lo:?} {hi:?}"
                );
            }
        }
    }
}
