//! Component models at their edges: supplied models, bindings, colours and names of pieces.

#[allow(dead_code, reason = "shared with the tests of `component`")]
#[path = "component/fixture.rs"]
mod fixture;

use std::collections::BTreeSet;

use ecad_model::board::Model3d;
use ecad_model::geometry::{Point, Size};
use fixture::{all, chip, header, made, mini4, soic};
use footprint_tools::component::*;
use footprint_tools::explicit::Contact;
use footprint_tools::spec::MountingHole;

const INFERRED: Placement = Placement::Inferred {
    turn: None,
    polarized: false,
};

fn cuboid(id: &str, lo: [f64; 3], hi: [f64; 3]) -> SourceMesh {
    let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] });
    SourceMesh {
        id: id.into(),
        positions: (0..8).map(corner).collect(),
        indices: vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ],
        ..SourceMesh::default()
    }
}

fn place(parts: &[SourceMesh], pinout: &Pinout, how: Placement) -> Result<Supplied, Error> {
    let entry = Model3d::from_path("x.step");
    let data = ModelData::Meshes(parts);
    from_ecad(
        &[EcadModel {
            entry: &entry,
            data,
        }],
        pinout,
        &how,
    )
}

/// Two contacts of 0.4 × 0.7 mm, and a hole for a peg between them.
fn pegged() -> Pinout {
    let contact = |id: &str, x| {
        let size = Size::new(400_000, 700_000);
        Contact::rect(id, Point::new(x, 0), size, 20_000)
    };
    Pinout {
        contacts: vec![contact("1", -750_000), contact("2", 750_000)],
        first_contact: "1".into(),
        through: BTreeSet::new(),
        holes: vec![MountingHole {
            at: [0.0, 0.0],
            diameter: 0.9,
            ..MountingHole::default()
        }],
        bindings: Vec::new(),
    }
}

/// A chip whose terminals are `grow` larger than the contacts on every side, `up` above the
/// board, with a peg of half this width.
fn on_a_peg(grow: f64, up: f64, peg: f64) -> Vec<SourceMesh> {
    let terminal = |id: &str, x: f64| {
        let (u, v) = (0.2 + grow, 0.35 + grow);
        cuboid(id, [x - u, -v, up], [x + u, v, up + 0.3])
    };
    vec![
        terminal("a", -0.75),
        terminal("b", 0.75),
        cuboid("body", [-0.9, -0.5, up + 0.2], [0.9, 0.5, up + 0.8]),
        cuboid("peg", [-peg, -0.2, -0.8], [peg, 0.2, up + 0.2]),
    ]
}

/// FP-COMP-4.3, FP-COMP-4.7
#[test]
fn terminals_may_be_larger_than_the_contacts_of_a_part_with_a_peg() {
    let p = pegged();
    for grow in [0.0, 0.03, 0.05, 0.1] {
        // The wider peg ends close to the contacts and is still not what the part stands on.
        for (how, peg) in [
            (Placement::Given, 0.2),
            (Placement::Given, 0.4),
            (INFERRED, 0.2),
            (INFERRED, 0.4),
        ] {
            let s = place(&on_a_peg(grow, 0.0, peg), &p, how).expect("fits");
            assert_eq!(s.check(false), Ok(()), "{grow} {peg} {how:?}");
            assert_eq!(s.diagnostics.unmatched, [""; 0]);
        }
        let s = place(&on_a_peg(grow, 0.5, 0.2), &p, Placement::Given).expect("places");
        let conflicts = &s.diagnostics.conflicts;
        assert!(
            matches!(conflicts[..], [Conflict::Seating { height }] if (height - 0.5).abs() < 1e-9),
            "{grow}: {conflicts:?}"
        );
    }
    // A pointed peg whose flank runs down from over a contact: only what is over it counts.
    let mut parts = on_a_peg(0.03, 0.0, 0.2);
    let flank = |z| [[-0.6, -0.1, 0.05], [-0.6, 0.1, 0.05], [0.0, 0.0, z]];
    parts[3].positions = flank(-0.8).to_vec();
    parts[3].indices = vec![0, 1, 2];
    let s = place(&parts, &p, Placement::Given).expect("places");
    let conflicts = &s.diagnostics.conflicts;
    assert_eq!(s.diagnostics.unmatched, [""; 0], "{conflicts:?}");
}

/// The solids of a drawing as a model, with every piece bound to its contact.
fn bound(d: &Drawing) -> (Vec<SourceMesh>, Pinout) {
    let g = made(d);
    let view = meshes(
        &g.clone().into(),
        &Appearance::default(),
        Visibility::default(),
    );
    let parts = (view.expect("draws").meshes.iter())
        .map(|m| SourceMesh {
            id: m.name.clone(),
            positions: (m.mesh.positions.iter())
                .map(|p| p.map(f64::from))
                .collect(),
            indices: m.mesh.indices.clone(),
            ..SourceMesh::default()
        })
        .collect();
    let bindings = (g.solids.iter())
        .map(|s| Binding {
            model: 0,
            part: s.name.clone(),
            role: s.role,
            contact: s.contact.clone(),
        })
        .collect();
    let posts = g.contacts.iter().filter(|_| d.template == Template::Header);
    let through = posts.map(|c| c.id.clone()).collect();
    let pinout = Pinout {
        contacts: g.contacts.clone(),
        first_contact: g.first_contact,
        through,
        holes: Vec::new(),
        bindings,
    };
    (parts, pinout)
}

/// FP-COMP-4.7: a riser stands on nothing, which its foot makes good.
#[test]
fn every_piece_of_a_lead_may_be_bound() {
    for d in all() {
        let (parts, pinout) = bound(&d);
        let polarized = Placement::Inferred {
            turn: None,
            polarized: true,
        };
        for how in [Placement::Given, polarized] {
            let s = place(&parts, &pinout, how).unwrap_or_else(|e| panic!("{}: {e}", d.name));
            assert_eq!(s.check(true), Ok(()), "{} {how:?}", d.name);
            let near = |v: f64| v.abs() < 1e-3;
            assert!(s.diagnostics.pose.offset.into_iter().all(near));
            assert!(s.diagnostics.pose.rotation.into_iter().all(near));
        }
    }
}

/// FP-COMP-4.7
#[test]
fn a_lead_bound_to_another_contact_is_a_conflict() {
    // Both leads the other way around: no piece is where it should be.
    for d in [mini4(), soic(), chip("Polarized"), header()] {
        let (parts, mut p) = bound(&d);
        let ids: Vec<String> = p.contacts.iter().take(2).map(|c| c.id.clone()).collect();
        let mut swapped = 0;
        for id in p.bindings.iter_mut().filter_map(|b| b.contact.as_mut()) {
            if let Some(i) = ids.iter().position(|v| v == id) {
                id.clone_from(&ids[1 - i]);
                swapped += 1;
            }
        }
        let s = place(&parts, &p, Placement::Given).expect("places");
        assert_eq!(s.diagnostics.conflicts.len(), swapped, "{}", d.name);
        assert_eq!(s.check(false).expect_err("swapped").rule, Rule::Fit);
    }
    // One foot with the riser of its neighbour is fine; the foot of the neighbour is not.
    let (parts, mut p) = bound(&soic());
    let foot = p.bindings.iter_mut().find(|b| b.part == "pin-2-foot");
    foot.expect("a foot").contact = Some("1".into());
    let s = place(&parts, &p, Placement::Given).expect("places");
    let conflicts = &s.diagnostics.conflicts;
    let part = |c: &Conflict| match c {
        Conflict::Binding { part, contact } => (s.parts[*part].id.clone(), contact.clone()),
        Conflict::Seating { .. } => panic!("{c:?}"),
    };
    let found: Vec<_> = conflicts.iter().map(part).collect();
    let expected = [
        ("pin-2-foot", "1"),
        ("pin-2-riser", "2"),
        ("pin-2-shoulder", "2"),
    ];
    assert_eq!(found, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
}

/// FP-COMP-5.3
#[test]
fn a_colour_outside_its_range_is_refused() {
    let g = made(&chip("Passive"));
    let look = Appearance::default();
    for bad in [f32::NAN, f32::INFINITY, 2.0, -0.1] {
        let finish = Finish {
            slot: 0,
            color: [0.5, bad, 0.5, 1.0],
        };
        for appearance in [
            Appearance {
                body: finish,
                ..look
            },
            Appearance {
                first_contact: Some(finish),
                ..look
            },
        ] {
            let e = meshes(&g.clone().into(), &appearance, Visibility::default());
            let e = e.expect_err("no colour");
            assert_eq!((e.rule, e.subject), (Rule::Range, Subject::View), "{bad}");
        }
        let e = mark(&g, &[], None, finish).expect_err("no colour");
        assert_eq!((e.rule, e.subject), (Rule::Range, Subject::Marking));

        // A mesh of the caller's own still makes a file that reads.
        let view = meshes(&g.clone().into(), &look, Visibility::default());
        let mut view = view.expect("draws");
        view.meshes[0].finish = finish;
        let file = glb(&view, "x");
        let length = u32::from_le_bytes([file[12], file[13], file[14], file[15]]) as usize;
        let json: serde_json::Value =
            serde_json::from_slice(&file[20..20 + length]).expect("a JSON chunk");
        let materials = json["materials"].as_array().expect("materials");
        for m in materials {
            let color = m["pbrMetallicRoughness"]["baseColorFactor"].as_array();
            let within =
                |v: &serde_json::Value| v.as_f64().is_some_and(|v| (0.0..=1.0).contains(&v));
            assert!(color.expect("a colour").iter().all(within), "{bad}: {m}");
        }
    }
}

/// FP-COMP-2.9
#[test]
fn a_body_named_otherwise_is_no_piece_of_build() {
    let mut body = made(&chip("Passive")).solids.remove(0);
    for (name, piece) in [
        ("body", Some(Piece::Body)),
        ("body-left-0", Some(Piece::Body)),
        ("lid", None),
        ("bodywork", None),
        ("", None),
    ] {
        name.clone_into(&mut body.name);
        assert_eq!(body.piece(), piece, "{name}");
    }
}
