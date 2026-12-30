//! Molded bodies with a pin 1 chamfer (FP-BODY-1.1).

use crate::common::{make, mesh_stats, solid};

#[test]
fn a_small_chamfer_leaves_the_body_whole() {
    for chamfer in [
        0.0,
        1e-9,
        1e-5,
        0.01,
        0.03,
        0.046_862_915,
        0.05,
        0.1,
        0.117,
        0.118,
        0.2,
        0.8,
    ] {
        for draft in [0.0, 0.01, 0.08, 0.2, 0.3] {
            let text = format!(
                "jedec = 'SOT-23-6'\ndims = {{ E1 = 1.6, D = 2.9 }}\n[body]\npin1_chamfer = {chamfer}\ndraft = {draft}"
            );
            let g = make(&text);
            let b = solid(&g, "body");
            let what = format!("chamfer {chamfer}, draft {draft}");
            assert!(b.is_closed(), "{what}");
            assert_eq!(mesh_stats(&b.mesh()).0, 0, "{what}");
            // Every horizontal section turns left all the way round.
            for f in &b.faces {
                let up = b.face_normal(f)[2];
                if up.abs() < 0.999 {
                    continue;
                }
                for i in 0..f.len() {
                    let [p, q, r] = [0, 1, 2].map(|k| b.vertices[f[(i + k) % f.len()] as usize]);
                    let turn = (q[0] - p[0]) * (r[1] - q[1]) - (q[1] - p[1]) * (r[0] - q[0]);
                    assert!(turn * up > 0.0, "{what}: {p:?} {q:?} {r:?}");
                }
            }
            // Between the box of the inset section and the full box.
            let (lo, hi) = b.bounds();
            let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
            let most = size[0] * size[1] * size[2];
            let least = (size[0] - 2.0 * draft) * (size[1] - 2.0 * draft) * size[2]
                - chamfer * chamfer / 2.0 * size[2];
            assert!(b.volume() <= most + 1e-9, "{what}: {}", b.volume());
            assert!(b.volume() >= least - 1e-9, "{what}: {}", b.volume());
        }
    }
}
