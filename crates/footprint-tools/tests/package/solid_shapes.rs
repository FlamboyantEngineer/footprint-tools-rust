//! The public solid builders at their limits (FP-BODY-1.1).

use crate::common::mesh_stats;
use footprint_tools::Model;
use footprint_tools::export::{step, stl, wrl};
use footprint_tools::model::append;
use footprint_tools::plan::rect;
use footprint_tools::solid::{Material, Solid};

const C: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

fn step_of(s: Solid) -> String {
    let m = Model {
        solids: vec![s],
        markings: Vec::new(),
    };
    let _ = (wrl::write(&m), stl::write(&m, ""));
    step::write(&m, &step::StepInfo::default())
}

#[test]
fn bars_stay_closed_at_any_radius() {
    let sizes = [
        [1.0, 0.2, 0.2],
        [1.0, 0.2, 0.5],
        [1.0, 0.5, 0.33],
        [0.2, 0.2, 0.2],
        [0.15, 0.5, 0.33],
        [0.1, 1.0, 1.0],
    ];
    for size in sizes {
        for min in [[0.0; 3], [-0.37, 1.13, 0.021]] {
            let max = [0, 1, 2].map(|k| min[k] + size[k]);
            for radius in [
                0.0,
                1e-7,
                1e-4,
                0.05,
                0.0999,
                0.1,
                0.1 - 1e-9,
                0.15,
                0.165,
                0.25,
                1.0,
            ] {
                for ends in [[false, false], [true, false], [false, true], [true, true]] {
                    let s = Solid::rounded_bar("b", C, Material::Metal, min, max, radius, ends);
                    let what = format!("{size:?} at {min:?}, radius {radius}, {ends:?}");
                    assert!(s.is_closed(), "{what}");
                    assert_eq!(mesh_stats(&s.mesh()).0, 0, "{what}");
                    let volume: f64 = size.iter().product();
                    assert!(s.volume() > 0.4 * volume, "{what}: {}", s.volume());
                    assert!(s.volume() < volume + 1e-9, "{what}: {}", s.volume());
                    let (lo, hi) = s.bounds();
                    for k in 0..3 {
                        assert!((lo[k] - min[k]).abs() < 2e-6, "{what}: {lo:?}");
                        assert!((hi[k] - max[k]).abs() < 2e-6, "{what}: {hi:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn builders_without_enough_points_give_nothing() {
    let sweep = |p: &[[f64; 2]]| {
        let (u, v) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        Solid::sweep("s", C, Material::Metal, p, [0.0; 3], u, v, 1.0)
    };
    let line = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]];
    let empty = [
        sweep(&[]),
        sweep(&line[..2]),
        sweep(&line),
        Solid::cylinder("s", C, Material::Metal, [0.0; 3], 1.0, 1.0, 2),
        Solid::truncated_sphere("s", C, Material::Metal, [0.0; 3], 1.0, (-0.5, 0.5), 2, 4),
    ];
    for s in empty {
        assert!(s.faces.is_empty() && s.exact.is_none(), "{s:?}");
        assert!(!step_of(s).contains("BREP("));
    }
    // A repeated point is dropped.
    let s = sweep(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [1.0, 1.0], [0.0, 1.0]]);
    assert_eq!((s.vertices.len(), s.faces.len()), (8, 6));
    assert!(s.is_closed() && (s.volume() - 1.0).abs() < 1e-12);
    assert!(!step_of(s).contains("DIRECTION('',(0.,0.,0.))"));
    // A bar rounded to a ball has no border to write: it keeps its facets.
    let ball = Solid::rounded_bar(
        "s",
        C,
        Material::Metal,
        [0.0; 3],
        [0.2; 3],
        0.1,
        [true, true],
    );
    let facets = ball.faces.len();
    let text = step_of(ball);
    assert!(!text.contains("EDGE_LOOP('',())"));
    assert_eq!(text.matches("ADVANCED_FACE(").count(), facets);
    // A face without corners is skipped.
    let mut s = Solid::cuboid("s", C, Material::Metal, [0.0; 3], [1.0; 3]);
    s.faces.push(Vec::new());
    assert!((s.volume() - 1.0).abs() < 1e-12);
    assert_eq!(step_of(s).matches("ADVANCED_FACE(").count(), 6);
}

#[test]
fn appended_shells_and_holes_reach_every_format() {
    let mut a = Solid::sphere("s", C, Material::Metal, [0.0; 3], 1.0, 16, 8);
    let cube = Solid::cuboid("b", C, Material::Metal, [3.0; 3], [4.0; 3]);
    append(&mut a, cube);
    assert!(a.is_closed());
    assert_eq!(step_of(a).matches("MANIFOLD_SOLID_BREP(").count(), 2);

    let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
    let full = Solid::region_face("w", C, Material::Marking, &[vec![square(9.0, 10.0)]], 0.0);
    let holed = Solid::region_face(
        "w",
        C,
        Material::Marking,
        &[vec![square(0.0, 4.0), square(1.0, 3.0)]],
        0.0,
    );
    let mut ink = full;
    append(&mut ink, holed.clone());
    append(&mut ink, holed);
    let holes: Vec<usize> = (0..3).map(|i| ink.face_holes(i).len()).collect();
    assert_eq!(holes, [0, 1, 1]);
    // The holes are the appended faces' own: 1 and twice 12 mm² of ink.
    let mesh = ink.mesh();
    let triangles = mesh.indices.as_chunks::<3>().0;
    let area: f64 = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|k| mesh.positions[k as usize].map(f64::from));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
        })
        .sum();
    assert!((area - 25.0).abs() < 1e-6, "{area}");
    // STL writes the same corners in the same order, including faces with holes.
    let model = Model {
        solids: vec![ink],
        markings: Vec::new(),
    };
    let bytes = stl::write(&model, "plate");
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(count * 3, mesh.indices.len());
    assert_eq!(bytes.len(), 84 + 50 * count);
    for (record, indices) in std::iter::zip(bytes[84..].as_chunks::<50>().0, triangles) {
        let expected = indices.iter().flat_map(|&i| mesh.positions[i as usize]);
        assert!(
            record[12..48]
                .iter()
                .copied()
                .eq(expected.flat_map(f32::to_le_bytes))
        );
    }
}

/// FP-BODY-1.9: legs that are flush with a side of their plate, or round, and two that overlap.
#[test]
fn joined_parts_are_one_closed_solid() {
    let prism = |ring: &[[f64; 2]], z0, z1| Solid::prism("core", C, Material::Body, ring, z0, z1);
    let plate = prism(&rect([0.0, 0.0, 20.0, 10.0]), 0.0, 2.0);
    let flush = prism(&rect([0.0, 0.0, 3.0, 10.0]), 2.0, 4.0);
    let round: Vec<_> = (0..48)
        .map(|i| f64::from(i) * std::f64::consts::TAU / 48.0)
        .map(|t| [15.0 + 5.0 * t.cos(), 5.0 + 5.0 * t.sin()])
        .collect();
    let round = prism(&round, 2.0, 4.0);
    let across = prism(&rect([8.0, 4.0, 11.0, 6.0]), 1.0, 4.0);
    let core = Solid::joined(&[&plate, &flush, &round, &across]).expect("one solid");
    assert!(core.is_closed());
    assert_eq!(mesh_stats(&core.mesh()).0, 0);
    let apart = 400.0 + 60.0 + round.volume() + 12.0;
    // The bar reaches almost 1 mm into the round leg over its width of 2 mm and 2 mm of height.
    let shared = apart - core.volume();
    assert!((3.8..3.9).contains(&shared), "{shared}");
    let step = step_of(core);
    assert_eq!(step.matches("MANIFOLD_SOLID_BREP").count(), 1);
    // The round leg stays round.
    assert!(step.contains("CYLINDRICAL_SURFACE"));
    assert!(Solid::joined(&[]).is_none());
}

/// FP-FILE-1.1: every edge has two faces, also where a round leg touches a side of its plate in one point.
#[test]
fn a_leg_that_touches_the_edge_of_its_plate_shares_its_edges() {
    let plate = rect([0.0, 0.0, 20.0, 10.0]);
    let plate = Solid::prism("core", C, Material::Body, &plate, 0.0, 2.0);
    let round: Vec<_> = (0..48)
        .map(|i| f64::from(i) * std::f64::consts::TAU / 48.0)
        .map(|t| [10.0 + 3.0 * t.cos(), 3.0 + 3.0 * t.sin()])
        .collect();
    let leg = Solid::prism("core", C, Material::Body, &round, 2.0, 4.0);
    let step = step_of(Solid::joined(&[&plate, &leg]).expect("one solid"));
    let edges = step.lines().filter_map(|l| l.split_once("=EDGE_CURVE("));
    let edges: Vec<_> = edges.map(|(id, _)| id).collect();
    assert!(edges.len() > 12);
    for edge in edges {
        let used = |sense: &str| step.matches(&format!("*,*,{edge},{sense})")).count();
        assert_eq!([used(".T."), used(".F.")], [1, 1], "{edge}");
    }
}
