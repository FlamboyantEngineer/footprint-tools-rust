//! STEP and GLB files of components, read back with readers of their own.

use std::collections::{BTreeMap, HashMap};

use footprint_tools::component::{
    Appearance, Component, Finish, Geometry, NamedMesh, Primitive, Role, Rule, Shape, Subject,
    Visibility, glb, meshes, step,
};
use serde_json::Value;

use super::fixture::{all, bga, made, qfn};

/// The entities of a STEP file by number: keyword and arguments.
pub struct Step(pub HashMap<usize, (String, String)>);

impl Step {
    pub fn read(text: &str) -> Self {
        let entity = |line: &str| {
            let (id, rest) = line.strip_prefix('#')?.split_once('=')?;
            let (kind, args) = rest.strip_suffix(");")?.split_once('(')?;
            Some((id.parse().ok()?, (kind.to_owned(), args.to_owned())))
        };
        Self(text.lines().filter_map(entity).collect())
    }

    fn get(&self, id: usize, kind: &str) -> &str {
        let (k, args) = &self.0[&id];
        assert_eq!(k, kind, "#{id}");
        args
    }

    /// The entities that one refers to, in order.
    pub fn refs(&self, id: usize, kind: &str) -> Vec<usize> {
        let args = self.get(id, kind).split('#').skip(1);
        args.map(|s| {
            let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            s[..end].parse().expect("a number")
        })
        .collect()
    }

    fn numbers(&self, id: usize, kind: &str) -> [f64; 3] {
        let args = self.get(id, kind);
        let inner = &args[args.find('(').expect("a list") + 1..args.len() - 1];
        let v: Vec<f64> = inner.split(',').map(|v| v.parse().expect("real")).collect();
        v.try_into().expect("three numbers")
    }

    /// Origin, axis and reference direction.
    pub fn placement(&self, id: usize) -> [[f64; 3]; 3] {
        let r = self.refs(id, "AXIS2_PLACEMENT_3D");
        [
            self.numbers(r[0], "CARTESIAN_POINT"),
            self.numbers(r[1], "DIRECTION"),
            self.numbers(r[2], "DIRECTION"),
        ]
    }

    pub fn vertex(&self, id: usize) -> [f64; 3] {
        self.numbers(self.refs(id, "VERTEX_POINT")[0], "CARTESIAN_POINT")
    }

    fn radius(&self, id: usize, kind: &str) -> f64 {
        let last = self.get(id, kind).rsplit(',').next();
        last.expect("a radius").parse().expect("real")
    }
}

type P = [f64; 3];

fn sub(a: P, b: P) -> P {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn dot(a: P, b: P) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

fn cross(a: P, b: P) -> P {
    [0, 1, 2].map(|k| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        a[i] * b[j] - a[j] * b[i]
    })
}

fn near(a: P, b: P) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
}

fn mm(p: [i64; 3]) -> P {
    p.map(|v| v as f64 / 1e6)
}

/// Reads one solid back and checks it against the exact one.
fn same(file: &Step, brep: usize, s: &Primitive) {
    let name = file.get(brep, "MANIFOLD_SOLID_BREP").split('\'').nth(1);
    assert_eq!(name, Some(s.name.as_str()));
    let shell = file.refs(brep, "MANIFOLD_SOLID_BREP")[0];
    let faces = file.refs(shell, "CLOSED_SHELL");
    let mut vertices = BTreeMap::new();
    let mut uses: HashMap<usize, Vec<bool>> = HashMap::new();
    for face in &faces {
        let parts = file.refs(*face, "ADVANCED_FACE");
        assert!(file.get(*face, "ADVANCED_FACE").ends_with(".T."));
        assert_eq!(parts.len(), 2, "one outline and a surface");
        let looped = file.refs(parts[0], "FACE_OUTER_BOUND")[0];
        let mut outline = Vec::new();
        for oriented in file.refs(looped, "EDGE_LOOP") {
            let edge = file.refs(oriented, "ORIENTED_EDGE")[0];
            let forward = file.get(oriented, "ORIENTED_EDGE").ends_with(".T.");
            uses.entry(edge).or_default().push(forward);
            let ends = file.refs(edge, "EDGE_CURVE");
            let (from, to) = (file.vertex(ends[0]), file.vertex(ends[1]));
            vertices.insert(ends[0], from);
            vertices.insert(ends[1], to);
            if let Shape::Sphere { center, radius } = s.shape {
                // A quarter circle about the centre, from one end to the other.
                let axes = file.placement(file.refs(ends[2], "CIRCLE")[0]);
                let r = radius as f64 / 1e6;
                assert!((file.radius(ends[2], "CIRCLE") - r).abs() < 1e-9);
                assert!(near(axes[0], mm(center)));
                assert!(near(sub(from, axes[0]), axes[2].map(|v| v * r)));
                assert!(near(
                    sub(to, axes[0]),
                    cross(axes[1], axes[2]).map(|v| v * r)
                ));
            } else {
                assert_eq!(file.0[&ends[2]].0, "LINE");
            }
            outline.push(if forward {
                (ends[0], ends[1])
            } else {
                (ends[1], ends[0])
            });
        }
        // The outline goes around, and to the left seen from outside.
        for (i, side) in outline.iter().enumerate() {
            assert_eq!(side.1, outline[(i + 1) % outline.len()].0, "{}", s.name);
        }
        let p = [0, 1, 2].map(|i| vertices[&outline[i].0]);
        let turn = cross(sub(p[1], p[0]), sub(p[2], p[1]));
        let [lo, hi] = s.shape.bounds().map(mm);
        let middle = [0, 1, 2].map(|k| f64::midpoint(lo[k], hi[k]));
        assert!(dot(turn, sub(p[0], middle)) > 0.0, "{} inside out", s.name);
        match s.shape {
            Shape::Block { .. } => {
                let axes = file.placement(file.refs(parts[1], "PLANE")[0]);
                assert!(dot(axes[1], turn) > 0.0);
                assert!(
                    p.iter()
                        .all(|p| dot(sub(*p, axes[0]), axes[1]).abs() < 1e-9)
                );
            }
            Shape::Sphere { center, radius } => {
                let kind = "SPHERICAL_SURFACE";
                let axes = file.placement(file.refs(parts[1], kind)[0]);
                assert!(near(axes[0], mm(center)));
                assert!((file.radius(parts[1], kind) - radius as f64 / 1e6).abs() < 1e-9);
            }
        }
    }
    // Closed: every edge joins two faces that go along it in opposite directions.
    assert!(uses.values().all(|u| u.len() == 2 && u[0] != u[1]));
    let corners: Vec<P> = match s.shape {
        Shape::Block { min, max } => (0..8)
            .map(|c| mm([0, 1, 2].map(|k| if c >> k & 1 == 0 { min[k] } else { max[k] })))
            .collect(),
        // Both poles are among them.
        Shape::Sphere { center, radius } => (0..6)
            .map(|c| {
                let mut p = center;
                p[c / 2] += if c % 2 == 0 { radius } else { -radius };
                mm(p)
            })
            .collect(),
    };
    assert_eq!(vertices.len(), corners.len());
    assert!(
        corners
            .iter()
            .all(|c| vertices.values().any(|v| near(*c, *v)))
    );
    // Euler: a closed shell without holes.
    assert_eq!(vertices.len() + faces.len(), uses.len() + 2);
}

fn with(solids: &[(&str, Shape)]) -> Geometry {
    let mut g = made(&bga());
    g.solids = (solids.iter())
        .map(|(name, shape)| Primitive {
            name: (*name).to_owned(),
            role: Role::Body,
            contact: None,
            shape: *shape,
        })
        .collect();
    g
}

fn cube(side: i64) -> Shape {
    Shape::Block {
        min: [0; 3],
        max: [side; 3],
    }
}

#[test]
fn step_reads_back_exactly() {
    let odd = with(&[
        (
            "a",
            Shape::Block {
                min: [-1_000_001, 2_003, 7],
                max: [-1, 1_999_999, 2_007],
            },
        ),
        (
            "b",
            Shape::Sphere {
                center: [123_457, -7, 1_000_003],
                radius: 2_000,
            },
        ),
        (
            "c",
            Shape::Sphere {
                center: [500_000_001, 3, 0],
                radius: 250_000,
            },
        ),
    ]);
    for g in all().iter().map(made).chain([odd]) {
        let text = step(&g).unwrap_or_else(|e| panic!("{}: {e}", g.name));
        assert_eq!(text, step(&g).expect("again"));
        assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"));
        assert!(text.contains("'2000-01-01T00:00:00'") && text.contains("AUTOMOTIVE_DESIGN"));
        let file = Step::read(&text);
        let mut breps: Vec<usize> = (file.0.iter())
            .filter(|(_, e)| e.0 == "MANIFOLD_SOLID_BREP")
            .map(|(id, _)| *id)
            .collect();
        breps.sort_unstable();
        assert_eq!(breps.len(), g.solids.len());
        for (brep, s) in breps.iter().zip(&g.solids) {
            same(&file, *brep, s);
        }
    }
}

#[test]
fn step_refuses_what_it_cannot_carry() {
    let rule = |g: &Geometry| step(g).expect_err("refused").rule;
    let ok = |g: &Geometry| assert!(step(g).is_ok());
    let named = |n: usize| {
        let mut g = made(&bga());
        let ball = g.solids[1].clone();
        g.solids = (0..n)
            .map(|i| Primitive {
                name: format!("ball_{i}.x"),
                ..ball.clone()
            })
            .collect();
        g
    };
    assert_eq!(rule(&named(0)), Rule::Count);
    ok(&named(2048));
    assert_eq!(rule(&named(2049)), Rule::Count);

    ok(&with(&[(&"n".repeat(128), cube(2_000))]));
    for name in ["", "a b", "a'b", "é", "a#1", &"n".repeat(129)] {
        assert_eq!(rule(&with(&[(name, cube(2_000))])), Rule::Name, "{name}");
    }
    let twice = step(&with(&[("a", cube(2_000)), ("a", cube(3_000))])).expect_err("twice");
    assert_eq!(twice.rule, Rule::Duplicate);
    assert_eq!(twice.subject, Subject::Solid("a".into()));

    let ball = |x, radius| Shape::Sphere {
        center: [x, 0, 0],
        radius,
    };
    ok(&with(&[("a", ball(0, 2_000))]));
    ok(&with(&[("a", cube(1_000_000_000))]));
    for shape in [
        cube(1_999),
        cube(-2_000),
        cube(1_000_000_001),
        cube(i64::MIN),
        ball(0, 1_999),
        ball(0, i64::MAX),
        ball(i64::MIN, 2_000),
        ball(999_999_000, 2_000),
    ] {
        assert_eq!(rule(&with(&[("a", shape)])), Rule::Range, "{shape:?}");
    }
    let apart = [
        ("a", ball(-500_000_000, 2_000)),
        ("b", ball(500_000_000, 2_000)),
    ];
    assert_eq!(rule(&with(&apart)), Rule::Range);
}

/// The JSON of a GLB and its binary chunk.
fn chunks(file: &[u8]) -> (Value, &[u8]) {
    let word =
        |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("a word")) as usize;
    assert_eq!(
        (&file[..4], word(4), word(8)),
        (&b"glTF"[..], 2, file.len())
    );
    let json = word(12);
    assert_eq!(&file[16..20], b"JSON");
    let bin = 20 + json;
    assert_eq!(&file[bin + 4..bin + 8], b"BIN\0");
    assert_eq!(bin + 8 + word(bin), file.len());
    (
        serde_json::from_slice(&file[20..bin]).expect("JSON"),
        &file[bin + 8..],
    )
}

fn floats(v: &Value) -> Vec<f64> {
    let list = v.as_array().expect("a list");
    list.iter().map(|v| v.as_f64().expect("a number")).collect()
}

#[test]
fn glb_scales_and_turns_once() {
    let view = meshes(
        &Component::from(made(&qfn())),
        &Appearance::default(),
        Visibility::default(),
    )
    .expect("visible");
    let file = glb(&view, "QFN");
    assert_eq!(file, glb(&view, "QFN"));
    let (doc, bin) = chunks(&file);
    let nodes = doc["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), 19);
    let root = &nodes[0];
    assert!(nodes[1..].iter().all(|n| {
        n.get("scale")
            .or(n.get("rotation"))
            .or(n.get("matrix"))
            .is_none()
    }));
    let scale = floats(&root["scale"]);
    assert!(scale.iter().all(|s| (s - 0.001).abs() < 1e-15));
    let q = floats(&root["rotation"]);
    let (axis, w) = ([q[0], q[1], q[2]], q[3]);
    let turn = |p: P| {
        let t = cross(axis, p).map(|v| 2.0 * v);
        let u = cross(axis, t);
        [0, 1, 2].map(|k| (p[k] + w * t[k] + u[k]) * 0.001)
    };
    let mut local = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    let mut world = local;
    for (node, m) in nodes[1..].iter().zip(&view.meshes) {
        assert_eq!(node["name"], m.name.as_str());
        let mesh = &doc["meshes"][node["mesh"].as_u64().expect("a mesh") as usize];
        let at = &mesh["primitives"][0]["attributes"]["POSITION"];
        let accessor = &doc["accessors"][at.as_u64().expect("an accessor") as usize];
        let buffer = accessor["bufferView"].as_u64().expect("a view") as usize;
        let from = doc["bufferViews"][buffer]["byteOffset"]
            .as_u64()
            .expect("offset") as usize;
        let count = accessor["count"].as_u64().expect("a count") as usize;
        assert_eq!(count, m.mesh.positions.len());
        for raw in bin[from..from + count * 12].chunks(12) {
            let p = [0, 4, 8].map(|k| {
                f64::from(f32::from_le_bytes(
                    raw[k..k + 4].try_into().expect("a float"),
                ))
            });
            let q = turn(p);
            for k in 0..3 {
                local[0][k] = local[0][k].min(p[k]);
                local[1][k] = local[1][k].max(p[k]);
                world[0][k] = world[0][k].min(q[k]);
                world[1][k] = world[1][k].max(q[k]);
            }
        }
    }
    assert!((local[0][0] + 2.025).abs() < 1e-6 && (local[1][2] - 0.9).abs() < 1e-6);
    assert!((world[0][0] + 0.002_025).abs() < 1e-9 && (world[1][1] - 0.000_9).abs() < 1e-9);
}

#[test]
fn glb_materials_follow_the_slots() {
    let look = Appearance {
        first_contact: Some(Finish {
            slot: 9,
            color: [0.5, 0.0, 0.0, 1.0],
        }),
        ..Appearance::default()
    };
    let view = meshes(&Component::from(made(&qfn())), &look, Visibility::default());
    let view = view.expect("visible");
    let file = glb(&view, "QFN");
    let (doc, _) = chunks(&file);
    let names: Vec<&str> = (doc["materials"].as_array().expect("materials").iter())
        .map(|m| m["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, ["slot_0", "slot_9", "slot_1"]);
    // glTF colours are linear.
    let red = floats(&doc["materials"][1]["pbrMetallicRoughness"]["baseColorFactor"]);
    assert!((red[0] - 0.214_041).abs() < 1e-5 && red[1].abs() < 1e-9);
    let used = |m: &NamedMesh| view.meshes.iter().position(|v| v.name == m.name);
    let first = view
        .meshes
        .iter()
        .find(|m| m.contact.as_deref() == Some("1"));
    let at = used(first.expect("contact 1")).expect("there");
    assert_eq!(doc["meshes"][at]["primitives"][0]["material"], 1);
}

/// The STEP reader of the 3D view gets the same solids back.
#[cfg(feature = "step")]
#[test]
fn step_comes_back_as_a_supplied_model() {
    use ecad_model::board::Model3d;
    use footprint_tools::component::{EcadModel, ModelData, Pinout, Placement, from_ecad};
    use std::collections::BTreeSet;

    for d in [bga(), qfn()] {
        let g = made(&d);
        let data = step(&g).expect("written").into_bytes();
        let entry = Model3d::from_path("part.step");
        let model = EcadModel {
            entry: &entry,
            data: ModelData::Bytes(&data),
        };
        let pinout = Pinout {
            contacts: g.contacts.clone(),
            first_contact: g.first_contact.clone(),
            through: BTreeSet::new(),
            holes: Vec::new(),
            bindings: Vec::new(),
        };
        let placed = from_ecad(&[model], &pinout, &Placement::Given).expect("read");
        assert_eq!(placed.parts.len(), g.solids.len());
        let expected = Component::from(g).bounds();
        for (a, b) in placed
            .bounds
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
        {
            assert!((a - b).abs() < 1e-4, "{}: {a} {b}", d.name);
        }
    }
}

/// FP-COMP-6.1: metal is metal in the file too.
#[test]
fn metal_shines_in_a_glb() {
    use footprint_tools::component::{Faces, drawn};
    use footprint_tools::{Pick, Spec, generate};
    let spec = Spec::from_toml("jedec = \"TO-220-3\"").expect("a spec");
    let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let view = drawn(&made, Faces::All);
    let (doc, _) = chunks(&glb(&view, "TO-220"));
    let metal = |name: &str| {
        let i = view.meshes.iter().position(|m| m.name == name);
        let i = i.unwrap_or_else(|| panic!("no {name}"));
        let at = doc["meshes"][i]["primitives"][0]["material"].as_u64();
        let look = &doc["materials"][at.expect("a material") as usize]["pbrMetallicRoughness"];
        look["metallicFactor"].as_f64().expect("a factor")
    };
    assert!((metal("flange") - 0.9).abs() < 1e-6 && (metal("pin_1") - 0.9).abs() < 1e-6);
    assert!(metal("body").abs() < 1e-6);
}

/// FP-COMP-6.3: a package of a hundred leads in three pieces each.
#[test]
fn a_large_leaded_package_is_a_step_file() {
    let text = step(&made(&super::fixture::qfp100())).expect("written");
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP").count(), 301);
}
