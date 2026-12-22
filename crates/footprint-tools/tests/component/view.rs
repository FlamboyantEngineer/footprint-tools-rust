//! Meshes of generated components.

use std::collections::HashMap;

use footprint_tools::component::{
    Appearance, Component, Finish, NamedMesh, Role, Rule, Visibility, meshes,
};

use crate::fixture::{all, bga, made, qfn};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn view(c: &Component) -> Vec<NamedMesh> {
    let v = meshes(c, &Appearance::default(), Visibility::default());
    v.expect("something to see").meshes
}

/// Six times the volume inside a mesh, or `None` when it has an open edge.
pub fn enclosed(m: &NamedMesh) -> Option<f64> {
    let mut edges: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
    let mut volume = 0.0;
    for t in m.mesh.indices.chunks(3) {
        let p = [0, 1, 2].map(|k| m.mesh.positions[t[k] as usize]);
        let key = p.map(|p| p.map(|v| (v + 0.0).to_bits()));
        for k in 0..3 {
            let (a, b) = (key[k], key[(k + 1) % 3]);
            *edges.entry([a, b]).or_default() += 1;
            *edges.entry([b, a]).or_default() -= 1;
        }
        let [a, b, c] = p.map(|p| p.map(f64::from));
        volume += a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    edges.values().all(|n| *n == 0).then_some(volume)
}

#[test]
fn every_solid_is_one_closed_outward_mesh() {
    for d in all() {
        let g = made(&d);
        let names: Vec<String> = g.solids.iter().map(|s| s.name.clone()).collect();
        let c = Component::from(g);
        let v = view(&c);
        let got: Vec<String> = v.iter().map(|m| m.name.clone()).collect();
        assert_eq!(got, names, "{}", d.name);
        for m in &v {
            assert!(
                enclosed(m).is_some_and(|v| v > 0.0),
                "{} {}",
                d.name,
                m.name
            );
            // Every normal points away from the middle of its convex solid.
            let middle = [0, 1, 2].map(|k| f64::midpoint(m.bounds[0][k], m.bounds[1][k]));
            for (p, n) in m.mesh.positions.iter().zip(&m.mesh.normals) {
                let out: f64 = (0..3)
                    .map(|k| (f64::from(p[k]) - middle[k]) * f64::from(n[k]))
                    .sum();
                assert!(out > 0.0, "{} {}", d.name, m.name);
                let length: f32 = n.iter().map(|v| v * v).sum();
                assert!((length - 1.0).abs() < 1e-5);
            }
        }
        assert_eq!(c.first_contact().expect("there").id, d.first_contact);
    }
}

#[test]
fn balls_are_smooth_and_keep_their_poles() {
    let c = Component::from(made(&bga()));
    let v = view(&c);
    let ball = &v[1];
    // 32 around, 16 from pole to pole: two rings of triangles and fourteen of quads.
    assert_eq!(ball.mesh.indices.len() / 3, 2 * 32 + 14 * 32 * 2);
    let z =
        |f: fn(f32, f32) -> f32, from| (ball.mesh.positions.iter()).fold(from, |a, p| f(a, p[2]));
    assert!(z(f32::min, 1.0).abs() < 1e-6 && (z(f32::max, 0.0) - 0.4).abs() < 1e-6);
    for (p, n) in ball.mesh.positions.iter().zip(&ball.mesh.normals) {
        let radial = [p[0] + 1.2, p[1] - 1.2, p[2] - 0.2].map(|v| v / 0.2);
        assert!((0..3).all(|k| (radial[k] - n[k]).abs() < 1e-4));
    }
}

#[test]
fn body_and_terminals_show_independently() {
    let c = Component::from(made(&qfn()));
    let look = Appearance::default();
    let count = |body, terminals| {
        let v = Visibility {
            body,
            terminals,
            unknown: true,
        };
        meshes(&c, &look, v).map(|v| v.meshes.len())
    };
    assert_eq!(count(true, true), Ok(18));
    assert_eq!(count(true, false), Ok(1));
    assert_eq!(count(false, true), Ok(17));
    assert_eq!(count(false, false).expect_err("nothing").rule, Rule::Empty);

    let all = meshes(&c, &look, Visibility::default()).expect("visible");
    assert_eq!(all.bounds, c.bounds());
    assert!((all.bounds[0][0] + 2.025).abs() < 1e-12);
    assert!((all.bounds[1][2] - 0.9).abs() < 1e-12);
}

#[test]
fn looks_change_colours_and_slots_only() {
    let c = Component::from(made(&qfn()));
    let plain = view(&c);
    let look = Appearance {
        exposed: Finish {
            slot: 7,
            color: [0.0, 1.0, 0.0, 1.0],
        },
        first_contact: Some(Finish {
            slot: 9,
            color: RED,
        }),
        ..Appearance::default()
    };
    let v = meshes(&c, &look, Visibility::default())
        .expect("visible")
        .meshes;
    for (a, b) in plain.iter().zip(&v) {
        assert_eq!((&a.mesh, &a.name, a.bounds), (&b.mesh, &b.name, b.bounds));
        let slot = match (b.role, b.contact.as_deref()) {
            (Some(Role::Body), _) => 0,
            (_, Some("1")) => 9,
            (_, Some("17")) => 7,
            _ => 1,
        };
        assert_eq!(b.finish.slot, slot, "{}", b.name);
    }
    assert_eq!(v[1].finish.color, RED);
}
