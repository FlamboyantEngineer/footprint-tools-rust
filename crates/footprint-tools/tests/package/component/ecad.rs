//! Placing models that somebody else made.

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_model::board::{Model3d, ModelSource};
use ecad_model::geometry::{Point, Point3, Size, mm};
use footprint_tools::component::{
    Appearance, Binding, Bound, Component, Conflict, EcadModel, Error, Facing, ModelData,
    Orientation, Pinout, Placement, Role, Rule, SourceMesh, Subject, Supplied, Visibility,
    from_ecad, meshes,
};
use footprint_tools::explicit::{Contact, Mounting};
use footprint_tools::spec::MountingHole;

use super::fixture::{chip, header, made, soic};
use super::view::enclosed;

const GRAY: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

/// A box as a mesh.
fn cuboid(id: &str, lo: [f64; 3], hi: [f64; 3]) -> SourceMesh {
    let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] });
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    SourceMesh {
        id: id.into(),
        name: format!("solid {id}"),
        color: Some(GRAY),
        positions: (0..8).map(corner).collect(),
        normals: Vec::new(),
        indices: (quads.iter())
            .flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]])
            .collect(),
    }
}

/// The drawn component as somebody's model, moved into a frame of its own.
fn model_of(c: &Component, frame: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<SourceMesh> {
    let v = meshes(c, &Appearance::default(), Visibility::default()).expect("visible");
    (v.meshes.iter().enumerate())
        .map(|(i, m)| {
            let [lo, hi] = m.bounds.map(&frame);
            let min = [0, 1, 2].map(|k| lo[k].min(hi[k]));
            let max = [0, 1, 2].map(|k| lo[k].max(hi[k]));
            cuboid(&i.to_string(), min, max)
        })
        .collect()
}

fn two_contacts() -> Pinout {
    pinout(&chip("Passive").contacts, Mounting::Surface)
}

fn pinout(contacts: &[Contact], mounting: Mounting) -> Pinout {
    Pinout {
        contacts: contacts.to_vec(),
        first_contact: contacts[0].id.clone(),
        through: if mounting == Mounting::Through {
            contacts.iter().map(|c| c.id.clone()).collect()
        } else {
            BTreeSet::new()
        },
        holes: Vec::new(),
        bindings: Vec::new(),
    }
}

fn bind(model: usize, part: &str, role: Role, contact: Option<&str>) -> Binding {
    Binding {
        model,
        part: part.into(),
        role,
        contact: contact.map(Into::into),
    }
}

fn entry() -> Model3d {
    Model3d::from_path("library/part.step")
}

fn place(
    meshes: &[SourceMesh],
    entry: &Model3d,
    pinout: &Pinout,
    how: Placement,
) -> Result<Supplied, Error> {
    let data = ModelData::Meshes(meshes);
    from_ecad(&[EcadModel { entry, data }], pinout, &how)
}

const ANY: Placement = Placement::Inferred {
    turn: None,
    polarized: false,
};
const POLARIZED: Placement = Placement::Inferred {
    turn: None,
    polarized: true,
};

fn near(a: [f64; 3], b: [f64; 3]) {
    assert!(
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9),
        "{a:?} is not {b:?}"
    );
}

#[test]
fn scale_then_turns_then_offset_once() {
    let tip = |scale: [f64; 3], rotation, offset: [f64; 3]| {
        let e = Model3d {
            scale,
            rotation,
            offset: Point3 {
                x: mm(offset[0]),
                y: mm(offset[1]),
                z: mm(offset[2]),
            },
            ..entry()
        };
        // Its first vertex is the point asked about.
        let m = SourceMesh {
            id: "1".into(),
            positions: vec![[1.0, 2.0, 3.0], [2.0, 2.0, 3.0], [1.0, 3.0, 3.0]],
            indices: vec![0, 1, 2],
            ..SourceMesh::default()
        };
        let before = m.clone();
        let place = || {
            place(
                std::slice::from_ref(&m),
                &e,
                &two_contacts(),
                Placement::Given,
            )
        };
        let placed = place().expect("places");
        // Again gives the same, and the input stays as it was.
        assert_eq!(place().expect("places"), placed);
        assert_eq!(m, before);
        placed.parts[0].mesh.positions[0].map(f64::from)
    };
    let z90 = [0.0, 0.0, 90.0];
    let offset = [0.5, -0.25, 1.0];
    assert_eq!(tip([1.0; 3], z90, offset), [-1.5, 0.75, 4.0]);
    assert_eq!(tip([2.0, 0.5, 1.0], z90, offset), [-0.5, 1.75, 4.0]);
    // X, then Y, then Z: (1, 2, 3) to (1, -3, 2) to (2, -3, -1) to (3, 2, -1).
    assert_eq!(tip([1.0; 3], [90.0; 3], [0.0; 3]), [3.0, 2.0, -1.0]);
}

#[test]
fn stretched_and_mirrored_parts_still_face_outwards() {
    let mut b = cuboid("1", [-0.95, -0.35, 0.0], [0.95, 0.35, 0.5]);
    // Normals along the diagonals, as a smooth-shaded box has them.
    b.normals = (b.positions.iter())
        .map(|p| {
            [
                p[0].signum(),
                p[1].signum(),
                if p[2] > 0.0 { 1.0 } else { -1.0 },
            ]
        })
        .collect();
    for scale in [
        [1.0; 3],
        [2.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
        [-1.0, -1.0, 3.0],
    ] {
        let e = Model3d { scale, ..entry() };
        let s = place(
            std::slice::from_ref(&b),
            &e,
            &two_contacts(),
            Placement::Given,
        )
        .expect("places");
        assert_eq!(s.parts[0].facing, Facing::Outward, "{scale:?}");
        let n = s.parts[0].mesh.normals[7].map(f64::from);
        // Twice as wide, the corner's normal leans half as much along X.
        let want = [1.0 / scale[0], 1.0 / scale[1], 1.0 / scale[2]];
        let length = want.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(
            (0..3).all(|k| (n[k] - want[k] / length).abs() < 1e-6),
            "{scale:?} {n:?}"
        );
    }
    // Inside out in the file: turned around, and said so.
    let mut inside = cuboid("1", [-0.95, -0.35, 0.0], [0.95, 0.35, 0.5]);
    for t in inside.indices.chunks_mut(3) {
        t.swap(1, 2);
    }
    let s = place(&[inside], &entry(), &two_contacts(), Placement::Given).expect("places");
    assert_eq!(s.parts[0].facing, Facing::Turned);
    let v = meshes(&s.into(), &Appearance::default(), Visibility::default()).expect("visible");
    assert!(enclosed(&v.meshes[0]).is_some_and(|v| v > 0.0));
}

#[test]
fn both_sources_share_datum_and_first_contact() {
    let d = soic();
    let drawn = Component::from(made(&d));
    // A model with its origin at a corner and standing at another height.
    let model = model_of(&drawn, |[x, y, z]| [x + 12.5, y - 3.25, z - 4.0]);
    let mut p = pinout(&d.contacts, Mounting::Surface);
    p.bindings = vec![
        bind(0, "0", Role::Body, None),
        bind(0, "1", Role::Terminal, Some("1")),
    ];
    let s = place(&model, &entry(), &p, POLARIZED).expect("fits");
    assert_eq!(s.diagnostics.orientation, Orientation::Binding);
    assert_eq!(s.check(true), Ok(()));
    let supplied = Component::from(s);
    for (a, b) in drawn.bounds().into_iter().zip(supplied.bounds()) {
        near(a, b);
    }
    assert_eq!(drawn.first_contact(), supplied.first_contact());
    let foot = |c: &Component| {
        let look = Appearance::default();
        let v = meshes(c, &look, Visibility::default()).expect("visible");
        (v.meshes.iter())
            .find(|m| m.contact.as_deref() == Some("1"))
            .expect("contact 1")
            .bounds
    };
    for (a, b) in foot(&drawn).into_iter().zip(foot(&supplied)) {
        near(a, b);
    }
    // What a surface cannot tell is not made up.
    assert!(drawn.solids().is_some() && supplied.solids().is_none());
}

#[test]
fn a_symmetric_part_does_not_tell_pin_one() {
    let drawn = Component::from(made(&chip("Polarized")));
    let model = model_of(&drawn, |p| p);
    let p = two_contacts();
    let s = place(&model, &entry(), &p, ANY).expect("fits");
    let d = &s.diagnostics;
    assert_eq!(d.orientation, Orientation::Ambiguous);
    assert!(
        (d.alternatives.iter())
            .any(|a| a.rotation.map(f64::to_bits) == [0.0, 0.0, 180.0_f64].map(f64::to_bits))
    );
    assert_eq!(d.matches.len(), 2);
    assert!(d.matches.iter().all(|m| m.residual < 1e-6));
    assert_eq!(s.check(false), Ok(()));
    assert_eq!(s.check(true).expect_err("pin 1").rule, Rule::Ambiguous);
    let e = place(&model, &entry(), &p, POLARIZED).expect_err("pin 1");
    assert_eq!(e.rule, Rule::Ambiguous);

    // A turn decides it, and so does a binding: here of the part on the right to contact 1.
    let turned = Placement::Inferred {
        turn: Some([0.0, 0.0, 180.0]),
        polarized: true,
    };
    let s = place(&model, &entry(), &p, turned).expect("fits");
    assert_eq!(s.diagnostics.orientation, Orientation::Given);
    let mut bound = p;
    bound.bindings = vec![bind(0, "3", Role::Terminal, Some("1"))];
    let s = place(&model, &entry(), &bound, POLARIZED).expect("fits");
    assert_eq!(s.diagnostics.orientation, Orientation::Binding);
    near(s.diagnostics.pose.rotation, [0.0, 0.0, 180.0]);
    assert!(s.parts[3].bounds[1][0] < 0.0);
    // Its own mark survives a given placement too: it stands, but on the wrong contact.
    let s = place(&model, &entry(), &bound, Placement::Given).expect("places");
    let conflict = Conflict::Binding {
        part: 3,
        contact: "1".into(),
    };
    assert_eq!(s.diagnostics.conflicts, [conflict]);
    assert_eq!(s.check(false).expect_err("wrong contact").rule, Rule::Fit);
}

#[test]
fn an_asymmetric_header_goes_in_one_way() {
    // Three posts of a 2 x 2 grid, and a peg in its middle.
    let mut contacts = header().contacts;
    contacts.truncate(3);
    let mut p = pinout(&contacts, Mounting::Through);
    p.holes = vec![MountingHole {
        at: [0.0, 1.27],
        diameter: 1.0,
        ..MountingHole::default()
    }];
    let mut parts = vec![cuboid("housing", [-2.5, -1.3, 0.0], [2.5, 3.8, 2.5])];
    for c in &contacts {
        let [x, y] = [c.center.x, c.center.y].map(|v| v as f64 / 1e6);
        parts.push(cuboid(
            &c.id,
            [x - 0.25, y - 0.25, -3.0],
            [x + 0.25, y + 0.25, 8.5],
        ));
    }
    parts.push(cuboid("peg", [-0.37, 0.9, -1.5], [0.37, 1.64, 0.0]));
    // Y up, as mechanical tools have it, and turned.
    for part in &mut parts {
        for q in &mut part.positions {
            *q = [q[1] + 4.0, q[2], q[0]];
        }
    }
    let s = place(&parts, &entry(), &p, POLARIZED).expect("fits");
    let d = &s.diagnostics;
    assert_eq!(d.orientation, Orientation::Only);
    assert!(d.alternatives.is_empty() && d.conflicts.is_empty() && d.unmatched.is_empty());
    near(s.bounds[0], [-2.5, -1.3, -3.0]);
    near(s.bounds[1], [2.5, 3.8, 8.5]);
    // Each post alone is on its contact, so it is known without a binding; its role is not.
    for part in &s.parts[1..4] {
        assert_eq!(part.contact.as_deref(), Some(part.id.as_str()));
        assert_eq!((part.bound, part.role), (Some(Bound::Position), None));
    }
    for i in [0, 4] {
        assert_eq!((&s.parts[i].contact, s.parts[i].bound), (&None, None));
    }
    assert_eq!(d.unbound, [""; 0]);

    // Another pattern does not take it.
    p.contacts[2].center.y -= mm(1.0);
    let e = place(&parts, &entry(), &p, ANY).expect_err("does not fit");
    assert_eq!(e.rule, Rule::Fit);
}

/// FP-COMP-4.3: pegs below the board of a part whose contacts stand on it.
#[test]
fn a_surface_part_goes_in_by_its_pegs() {
    let mut p = two_contacts();
    p.holes = vec![MountingHole {
        at: [0.4, 1.2],
        diameter: 0.6,
        ..MountingHole::default()
    }];
    let mut parts = model_of(&Component::from(made(&chip("Passive"))), |p| p);
    parts.push(cuboid("frame", [0.2, 0.3, 0.2], [0.6, 1.4, 0.5]));
    parts.push(cuboid("peg", [0.2, 1.0, -0.8], [0.6, 1.4, 0.2]));
    for q in parts.iter_mut().flat_map(|part| &mut part.positions) {
        *q = [q[1], -q[0], q[2] + 3.0];
    }
    // Alone, the chip would fit both ways around.
    let s = place(&parts, &entry(), &p, POLARIZED).expect("fits");
    assert_eq!(s.diagnostics.orientation, Orientation::Only);
    assert!((s.bounds[0][2] + 0.8).abs() < 1e-9 && s.check(true).is_ok());
}

/// FP-COMP-4.7: a chip whose body and terminals lie in one plane stands on both of its contacts, as
/// three solids and as a single one.
#[test]
fn a_flat_chip_stands_on_its_contacts() {
    let three = [
        cuboid("1", [-0.8, -0.4, 0.0], [-0.5, 0.4, 0.6]),
        cuboid("2", [-0.5, -0.4, 0.0], [0.5, 0.4, 0.6]),
        cuboid("3", [0.5, -0.4, 0.0], [0.8, 0.4, 0.6]),
    ];
    let one = [cuboid("1", [-0.8, -0.4, 0.0], [0.8, 0.4, 0.6])];
    for model in [&three[..], &one[..]] {
        for how in [Placement::Given, ANY] {
            let s = place(model, &entry(), &two_contacts(), how).expect("placed");
            assert_eq!(s.check(false), Ok(()), "{} solids", model.len());
            assert_eq!(s.diagnostics.matches.len(), 2);
        }
    }
    // Beside its contacts it stands on none.
    let aside = [cuboid("1", [-0.8, 1.4, 0.0], [0.8, 2.2, 0.6])];
    let s = place(&aside, &entry(), &two_contacts(), Placement::Given).expect("placed");
    assert_eq!(s.diagnostics.unmatched, ["1", "2"]);
}

#[test]
fn a_bad_given_pose_is_reported() {
    let model = model_of(&Component::from(made(&chip("Passive"))), |p| p);
    let at = |x: f64, z: f64| {
        let offset = Point3 {
            x: mm(x),
            y: 0,
            z: mm(z),
        };
        let e = Model3d { offset, ..entry() };
        place(&model, &e, &two_contacts(), Placement::Given).expect("places")
    };
    let good = at(0.0, 0.0);
    assert_eq!(good.check(true), Ok(()));
    assert_eq!(good.diagnostics.orientation, Orientation::Given);
    assert_eq!(good.diagnostics.alternatives.len(), 1);
    let height = |s: &Supplied| match s.diagnostics.conflicts[..] {
        [Conflict::Seating { height }] => height,
        ref other => panic!("{other:?}"),
    };
    assert!((height(&at(0.0, 0.5)) - 0.5).abs() < 1e-9);
    assert!((height(&at(0.0, -0.3)) + 0.3).abs() < 1e-9);
    assert_eq!(
        at(0.0, 0.5).check(false).expect_err("floats").rule,
        Rule::Seating
    );
    let shifted = at(0.1, 0.0);
    assert!((shifted.diagnostics.matches[0].residual - 0.1).abs() < 1e-6);
    let off = at(5.0, 0.0);
    assert_eq!(off.diagnostics.unmatched, ["1", "2"]);
    assert_eq!(off.diagnostics.unbound, ["1", "2"]);
    let e = off.check(false).expect_err("beside the contacts");
    assert_eq!(
        (e.rule, e.subject),
        (Rule::Missing, Subject::Contact("1".into()))
    );

    // Through the board: the seat is where the housing begins.
    let d = header();
    let posts = model_of(&Component::from(made(&d)), |p| p);
    let p = pinout(&d.contacts, Mounting::Through);
    let e = Model3d {
        offset: Point3 {
            z: mm(1.0),
            ..Point3::default()
        },
        ..entry()
    };
    let s = place(&posts, &e, &p, Placement::Given).expect("places");
    assert!((height(&s) - 1.0).abs() < 1e-9);
    let s = place(&posts, &entry(), &p, Placement::Given).expect("places");
    assert_eq!(s.check(true), Ok(()));
    // FP-COMP-4.7: a standoff that a fitted model has in its file is none of the conflicts.
    let how = Placement::Inferred {
        turn: None,
        polarized: false,
    };
    let s = place(&posts, &e, &p, how).expect("places");
    assert_eq!(s.diagnostics.conflicts, []);
}

#[test]
fn several_models_keep_their_identity() {
    let ends = |id: &str, x: f64| cuboid(id, [x - 0.2, -0.35, 0.0], [x + 0.2, 0.35, 0.6]);
    let body = [cuboid("1", [-0.55, -0.4, 0.1], [0.55, 0.4, 0.6])];
    let mut caps = [ends("1", -0.75), ends("2", 0.75)];
    caps[0].color = Some([0.8, 0.7, 0.1, 1.0]);
    caps[1].color = None;
    let entries = [
        entry(),
        Model3d {
            visible: false,
            ..Model3d::from_path("alternate.wrl")
        },
        Model3d {
            opacity: 0.5,
            ..Model3d::from_path("caps.wrl")
        },
    ];
    let models = [
        EcadModel {
            entry: &entries[0],
            data: ModelData::Meshes(&body),
        },
        // Hidden: not even read.
        EcadModel {
            entry: &entries[1],
            data: ModelData::Embedded,
        },
        EcadModel {
            entry: &entries[2],
            data: ModelData::Meshes(&caps),
        },
    ];
    let mut p = two_contacts();
    p.bindings = vec![
        bind(0, "1", Role::Body, None),
        bind(1, "9", Role::Body, None),
        bind(2, "2", Role::Terminal, Some("2")),
    ];
    let s = from_ecad(&models, &p, &Placement::Given).expect("places");
    let ids: Vec<(usize, &str, &str)> = (s.parts.iter())
        .map(|p| (p.model, p.source.as_str(), p.id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            (0, "library/part.step", "1"),
            (2, "caps.wrl", "1"),
            (2, "caps.wrl", "2")
        ]
    );
    assert_eq!(s.check(true), Ok(()));
    let c = Component::from(s);
    let look = Appearance::default();
    let v = meshes(&c, &look, Visibility::default()).expect("visible");
    let names: Vec<&str> = v.meshes.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["model-1-1", "model-3-1", "model-3-2"]);
    assert_eq!(v.meshes[0].finish.color, GRAY);
    assert_eq!(v.meshes[1].finish.color, [0.8, 0.7, 0.1, 0.5]);
    assert_eq!(v.meshes[2].finish.color[..3], look.terminal.color[..3]);
    // The body alone; then without the colours of the file.
    let body = Visibility {
        body: true,
        terminals: false,
        unknown: false,
    };
    assert_eq!(meshes(&c, &look, body).expect("visible").meshes.len(), 1);
    let own = Appearance {
        source_colors: false,
        ..look
    };
    let v = meshes(&c, &own, body).expect("visible");
    assert_eq!(v.meshes[0].finish, look.body);
}

#[test]
fn an_unknown_role_is_not_shown_as_body() {
    // One solid for everything: it stands on both contacts and belongs to neither.
    let one = [cuboid("1", [-0.95, -0.35, 0.0], [0.95, 0.35, 0.6])];
    let mut contacts = two_contacts();
    contacts.contacts[0].size = Size::new(1_000_000, 700_000);
    contacts.contacts[0].center = Point::new(-450_000, 0);
    contacts.contacts[1].size = Size::new(800_000, 700_000);
    contacts.contacts[1].center = Point::new(550_000, 0);
    let s = place(&one, &entry(), &contacts, Placement::Given).expect("places");
    assert_eq!((s.parts[0].role, &s.parts[0].contact), (None, &None));
    assert_eq!(s.diagnostics.unbound, ["1", "2"]);
    let only = |body, unknown| Visibility {
        body,
        terminals: true,
        unknown,
    };
    let c = Component::from(s);
    let look = Appearance::default();
    let e = meshes(&c, &look, only(true, false)).expect_err("no body is known");
    assert_eq!(e.rule, Rule::Empty);
    let v = meshes(&c, &look, only(false, true)).expect("visible");
    assert_eq!(v.meshes[0].finish.slot, look.unknown.slot);
}

#[test]
fn bad_models_are_refused() {
    let good = cuboid("1", [-0.95, -0.35, 0.0], [0.95, 0.35, 0.5]);
    let mesh = |change: fn(&mut SourceMesh), rule| {
        let mut m = good.clone();
        change(&mut m);
        let e = place(&[m], &entry(), &two_contacts(), Placement::Given).expect_err("refused");
        assert_eq!(e.rule, rule, "{e}");
    };
    mesh(|m| m.positions[3][1] = f64::NAN, Rule::Corrupt);
    mesh(|m| m.normals = vec![[f64::INFINITY; 3]; 8], Rule::Corrupt);
    mesh(|m| m.normals = vec![[0.0, 0.0, 1.0]; 7], Rule::Corrupt);
    mesh(|m| m.indices[5] = 8, Rule::Corrupt);
    mesh(|m| m.indices.truncate(35), Rule::Corrupt);
    mesh(|m| m.indices.clear(), Rule::Corrupt);
    mesh(|m| m.indices = vec![0, 0, 1], Rule::Corrupt);
    mesh(|m| m.color = Some([f32::NAN; 4]), Rule::Corrupt);
    mesh(|m| m.id.clear(), Rule::Name);
    mesh(|m| m.positions[7][0] = 1e300, Rule::Range);

    let transform = |change: fn(&mut Model3d), rule| {
        let mut e = entry();
        change(&mut e);
        let m = std::slice::from_ref(&good);
        let e = place(m, &e, &two_contacts(), Placement::Given).expect_err("refused");
        assert_eq!((e.rule, &e.subject), (rule, &Subject::Model(0)), "{e}");
    };
    transform(|e| e.scale[1] = 0.0, Rule::Transform);
    transform(|e| e.scale[1] = f64::NAN, Rule::Transform);
    transform(|e| e.rotation[2] = f64::INFINITY, Rule::Transform);
    transform(|e| e.offset.z = i64::MIN, Rule::Transform);
    transform(|e| e.opacity = 2.0, Rule::Range);

    let twice = [good.clone(), good.clone()];
    let e = place(&twice, &entry(), &two_contacts(), Placement::Given).expect_err("refused");
    assert_eq!(e.rule, Rule::Duplicate);
    let many = vec![SourceMesh::default(); 4097];
    let e = place(&many, &entry(), &two_contacts(), Placement::Given).expect_err("refused");
    assert_eq!(e.rule, Rule::Count);
    let e = place(&[], &entry(), &two_contacts(), Placement::Given).expect_err("refused");
    assert_eq!(e.rule, Rule::Missing);
}

#[test]
fn a_missing_model_is_not_replaced() {
    let refused = |models: &[EcadModel]| {
        from_ecad(models, &two_contacts(), &Placement::Given)
            .expect_err("refused")
            .rule
    };
    assert_eq!(refused(&[]), Rule::Missing);
    // A path, which nobody opened.
    let path = entry();
    let model = |entry, data| EcadModel { entry, data };
    assert_eq!(refused(&[model(&path, ModelData::Embedded)]), Rule::Missing);
    let hidden = Model3d {
        visible: false,
        ..entry()
    };
    assert_eq!(
        refused(&[model(&hidden, ModelData::Embedded)]),
        Rule::Missing
    );
    assert_eq!(
        refused(&vec![model(&path, ModelData::Embedded); 33]),
        Rule::Count
    );
    // Nothing reads this, with or without the features.
    let gltf = Model3d::from_path("part.glb");
    assert_eq!(
        refused(&[model(&gltf, ModelData::Bytes(b"glTF"))]),
        Rule::Format
    );
}

#[test]
fn bindings_name_what_is_there() {
    let model = model_of(&Component::from(made(&chip("Passive"))), |p| p);
    let refused = |bindings: Vec<Binding>| {
        let p = Pinout {
            bindings,
            ..two_contacts()
        };
        let e = place(&model, &entry(), &p, Placement::Given).expect_err("refused");
        e.rule
    };
    let one = bind(0, "1", Role::Terminal, Some("1"));
    assert_eq!(refused(vec![one.clone(), one]), Rule::Duplicate);
    assert_eq!(refused(vec![bind(0, "9", Role::Body, None)]), Rule::Unknown);
    assert_eq!(refused(vec![bind(1, "1", Role::Body, None)]), Rule::Unknown);
    assert_eq!(
        refused(vec![bind(0, "1", Role::Terminal, Some("3"))]),
        Rule::Unknown
    );
    assert_eq!(
        refused(vec![bind(0, "1", Role::Terminal, None)]),
        Rule::Shape
    );
    let hole = |diameter| {
        let p = Pinout {
            holes: vec![MountingHole {
                at: [0.0; 2],
                diameter,
                ..MountingHole::default()
            }],
            ..two_contacts()
        };
        place(&model, &entry(), &p, Placement::Given).map_err(|e| e.rule)
    };
    assert_eq!(hole(f64::NAN).expect_err("refused"), Rule::Range);
    assert_eq!(hole(-1.0).expect_err("refused"), Rule::Range);
    assert!(hole(1.0).is_ok());
}

/// The chip as an ASCII STL file.
#[cfg(feature = "models")]
fn stl(parts: &[SourceMesh]) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut s = String::from("solid chip\n");
    for m in parts {
        for t in m.indices.chunks(3) {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for i in t {
                let [x, y, z] = m.positions[*i as usize];
                let _ = writeln!(s, "vertex {x} {y} {z}");
            }
            s.push_str("endloop\nendfacet\n");
        }
    }
    s.push_str("endsolid chip\n");
    s.into_bytes()
}

fn embedded(name: &str, data: &[u8]) -> Model3d {
    Model3d {
        source: ModelSource::Embedded {
            name: name.into(),
            data: Arc::from(data),
        },
        ..Model3d::from_path(name)
    }
}

#[cfg(not(feature = "models"))]
#[test]
fn files_need_a_feature() {
    let e = embedded("chip.stl", b"solid");
    let data = ModelData::Embedded;
    let e = from_ecad(
        &[EcadModel { entry: &e, data }],
        &two_contacts(),
        &Placement::Given,
    );
    assert_eq!(e.expect_err("no reader").rule, Rule::Format);
}

#[cfg(feature = "models")]
#[test]
fn files_read_the_same_from_the_entry_or_the_caller() {
    let meshes = model_of(&Component::from(made(&chip("Passive"))), |p| p);
    let bytes = stl(&meshes);
    let (inside, outside) = (embedded("chip.stl", &bytes), Model3d::from_path("chip.stl"));
    let read = |entry, data| {
        let model = EcadModel { entry, data };
        from_ecad(&[model], &two_contacts(), &Placement::Given)
    };
    let s = read(&inside, ModelData::Embedded).expect("reads");
    assert_eq!(read(&outside, ModelData::Bytes(&bytes)), Ok(s.clone()));
    assert_eq!((s.parts.len(), s.parts[0].color), (1, None));
    assert_eq!(s.check(true), Ok(()));
    for damaged in [&bytes[..bytes.len() / 2 - 20], b"", b"solid"] {
        let e = read(&outside, ModelData::Bytes(damaged)).expect_err("damaged");
        assert_eq!(e.rule, Rule::Corrupt);
    }
}

#[cfg(feature = "step")]
#[test]
fn step_solids_keep_names_and_colours() {
    use footprint_tools::export::step::{StepInfo, write};
    use footprint_tools::model::Model;
    use footprint_tools::solid::{Material, Solid};
    let solid = |name, color, lo, hi| Solid::cuboid(name, color, Material::Body, lo, hi);
    let gold = [0.8, 0.6, 0.2, 1.0];
    let model = Model {
        solids: vec![
            solid("ceramic", GRAY, [-0.55, -0.4, 0.1], [0.55, 0.4, 0.6]),
            solid("end", gold, [-0.95, -0.35, 0.0], [-0.55, 0.35, 0.6]),
            solid("end", gold, [0.55, -0.35, 0.0], [0.95, 0.35, 0.6]),
        ],
        markings: Vec::new(),
    };
    let text = write(&model, &StepInfo::default());
    let e = embedded("chip.step", text.as_bytes());
    let data = ModelData::Embedded;
    let s = from_ecad(&[EcadModel { entry: &e, data }], &two_contacts(), &ANY).expect("fits");
    let parts: Vec<(&str, &str, Option<&str>)> = (s.parts.iter())
        .map(|p| (p.id.as_str(), p.name.as_str(), p.contact.as_deref()))
        .collect();
    assert_eq!(
        parts,
        [
            ("1", "ceramic", None),
            ("2", "end", Some("1")),
            ("3", "end", Some("2"))
        ]
    );
    let c = s.parts[1].color.expect("a colour");
    assert!((0..4).all(|k| (c[k] - gold[k]).abs() < 0.01), "{c:?}");
}

/// FP-COMP-4.3: four contacts on the board and two tabs through it, as a socket has them.
#[test]
fn contacts_on_the_board_and_through_it_go_together() {
    let size = Size::new(400_000, 800_000);
    let mut contacts: Vec<Contact> = (0..4)
        .map(|i| {
            let at = Point::new(-1_500_000 + 1_000_000 * i, 1_500_000);
            Contact::rect((i + 1).to_string(), at, size, 0)
        })
        .collect();
    for (id, x) in [("S1", -3_000_000), ("S2", 3_000_000)] {
        contacts.push(Contact::rect(
            id,
            Point::new(x, 0),
            Size::new(500_000, 500_000),
            0,
        ));
    }
    let mut parts = vec![cuboid("shell", [-3.4, -2.0, 0.3], [3.4, 1.0, 2.5])];
    for c in &contacts {
        let [x, y] = [c.center.x, c.center.y].map(|v| v as f64 / 1e6);
        let [w, d] = [c.size.width, c.size.height].map(|v| v as f64 / 2e6);
        let [z0, z1] = if c.id.starts_with('S') {
            [-1.0, 0.3]
        } else {
            [0.0, 0.3]
        };
        parts.push(cuboid(&c.id, [x - w, y - d, z0], [x + w, y + d, z1]));
    }
    let mut p = pinout(&contacts, Mounting::Surface);
    p.through = ["S1", "S2"].map(String::from).into();
    for how in [Placement::Given, ANY] {
        let s = place(&parts, &entry(), &p, how).expect("placed");
        let d = &s.diagnostics;
        near(d.pose.offset, [0.0; 3]);
        assert_eq!(
            (d.matches.len(), d.conflicts.len()),
            (6, 0),
            "{how:?}: {d:?}"
        );
        assert_eq!(s.check(true), Ok(()), "{how:?}");
    }
    p.through.insert("S3".into());
    let e = place(&parts, &entry(), &p, ANY).expect_err("no such contact");
    assert_eq!(
        (e.rule, e.subject),
        (Rule::Unknown, Subject::Contact("S3".into()))
    );
}

/// FP-COMP-4.1: a block that a library gives in place of a file is a part among the others, where it
/// is drawn.
#[test]
fn an_extruded_block_is_a_part() {
    use ecad_model::geometry::Contour;
    let block = Model3d {
        source: ModelSource::Extruded {
            outline: Contour::from_points(&[
                Point::new(-500_000, -400_000),
                Point::new(500_000, -400_000),
                Point::new(500_000, 400_000),
                Point::new(-500_000, 400_000),
            ]),
            standoff: 100_000,
            height: 600_000,
            color: None,
        },
        // It applies to files.
        rotation: [0.0, 0.0, 90.0],
        ..entry()
    };
    let ends = [
        cuboid("1", [-0.95, -0.35, 0.0], [-0.5, 0.35, 0.6]),
        cuboid("2", [0.5, -0.35, 0.0], [0.95, 0.35, 0.6]),
    ];
    let own = entry();
    let models = [
        EcadModel {
            entry: &own,
            data: ModelData::Meshes(&ends),
        },
        EcadModel {
            entry: &block,
            data: ModelData::Embedded,
        },
    ];
    let s = from_ecad(&models, &two_contacts(), &Placement::Given).expect("placed");
    assert_eq!(s.parts.len(), 3);
    assert_eq!((s.parts[2].model, s.parts[2].facing), (1, Facing::Outward));
    let about = s.parts[2]
        .bounds
        .map(|p| p.map(|v| (v * 1e5).round() / 1e5));
    assert_eq!(about, [[-0.5, -0.4, 0.1], [0.5, 0.4, 0.6]]);
}

/// A generated SOT-23 as a library footprint with its STEP or VRML file.
#[cfg(feature = "step")]
fn sot23(name: &str, step: bool) -> (Model3d, ecad_model::board::Board) {
    use footprint_tools::{Pick, Spec, ecad, export, generate};
    let spec = Spec::from_toml("jedec = \"SOT-23\"").expect("a spec");
    let made = generate(&spec, Pick::Nom, &std::collections::BTreeMap::new()).expect("generates");
    let data = if step {
        export::step::write(&made.model, &export::step::StepInfo::default())
    } else {
        export::wrl::write(&made.model)
    };
    let model = embedded(name, data.as_bytes());
    (model.clone(), ecad::to_board(&made.footprint, vec![model]))
}

/// FP-COMP-4.11: the model of a library footprint is drawn with its pins, to be clicked and styled.
#[cfg(feature = "step")]
#[test]
fn a_library_model_is_drawn_with_its_pins() {
    use footprint_tools::component::{PinStyles, Style, of_model};
    let (model, board) = sot23("sot23.step", true);
    let view = of_model(&model, &board).expect("reads");
    let mut pins: Vec<_> = view.meshes.iter().map(|m| m.contact.as_deref()).collect();
    pins.sort_unstable();
    assert_eq!(pins, [None, Some("1"), Some("2"), Some("3")]);
    let lead = view
        .meshes
        .iter()
        .find(|m| m.contact.as_deref() == Some("2"));
    let lead = lead.expect("lead 2");
    // Its foot, beyond the body.
    let x = lead.bounds[usize::from(lead.bounds[0][0] >= -1.0)][0] * 0.95;
    let from = [x, f64::midpoint(lead.bounds[0][1], lead.bounds[1][1]), 5.0];
    let styles = PinStyles {
        body: Style::faded(0.5),
        ..PinStyles::default()
    };
    let hit = view.pick(&styles, from, [0.0, 0.0, -1.0]);
    assert_eq!(hit.and_then(|m| m.contact.as_deref()), Some("2"));

    // Moved to another place by its entry it meets no pads, and stays as it is in the file.
    let pinned = |view: &footprint_tools::component::View| {
        view.meshes.iter().filter(|m| m.contact.is_some()).count()
    };
    let aside = Model3d {
        offset: Point3 {
            x: mm(20.0),
            ..Point3::default()
        },
        ..model
    };
    let moved = of_model(&aside, &board).expect("reads");
    assert_eq!((pinned(&moved), moved.bounds), (0, view.bounds));

    // A VRML file is read as one mesh for each look: its leads belong to no pad alone.
    let (model, board) = sot23("sot23.wrl", false);
    let view = of_model(&model, &board).expect("reads");
    assert_eq!((view.meshes.len(), pinned(&view)), (2, 0));
    let e = of_model(&entry(), &board).expect_err("no contents");
    assert_eq!(
        e.reason,
        footprint_tools::supplied::ModelReason::NotEmbedded
    );
    let e = of_model(&embedded("a.step", b"nothing"), &board).expect_err("no model");
    assert_eq!(e.reason, footprint_tools::supplied::ModelReason::Unreadable);
}

/// FP-COMP-4.10: the pads of a library footprint are the contacts of its pinout.
#[cfg(feature = "step")]
#[test]
fn a_library_footprint_is_a_pinout() {
    let (model, board) = sot23("sot23.step", true);
    let pinout = Pinout::of_board(&board);
    let ids: Vec<&str> = pinout.contacts.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        (ids, pinout.first_contact.as_str()),
        (vec!["1", "2", "3"], "1")
    );
    assert!(pinout.through.is_empty());
    let data = ModelData::Embedded;
    let s = from_ecad(
        &[EcadModel {
            entry: &model,
            data,
        }],
        &pinout,
        &POLARIZED,
    )
    .expect("fits");
    assert_eq!((s.check(true), s.diagnostics.matches.len()), (Ok(()), 3));

    let spec = footprint_tools::Spec::from_toml("jedec = \"DIP-8\"").expect("a spec");
    let made = footprint_tools::generate(
        &spec,
        footprint_tools::Pick::Nom,
        &std::collections::BTreeMap::new(),
    )
    .expect("generates");
    let board = footprint_tools::ecad::to_board(&made.footprint, Vec::new());
    let dip = Pinout::of_board(&board);
    assert_eq!((dip.contacts.len(), dip.through.len()), (8, 8));
}
