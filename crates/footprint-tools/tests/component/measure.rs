//! Volumes and areas.

use std::f64::consts::PI;

use footprint_tools::component::{
    Face, MAX_COORDINATE, Piece, Primitive, Role, Rule, Shape, SolidReport, Subject, measure,
};

use crate::fixture::{all, header, made};

const MM: i64 = 1_000_000;

fn solid(name: &str, role: Role, contact: Option<&str>, shape: Shape) -> Primitive {
    Primitive {
        name: name.into(),
        role,
        contact: contact.map(Into::into),
        shape,
    }
}

fn cube() -> Primitive {
    let shape = Shape::Block {
        min: [0; 3],
        max: [MM; 3],
    };
    solid("body", Role::Body, None, shape)
}

/// Lies against the cube's +X side, 2 × 1 × 0.5.
fn lead(id: &str) -> Primitive {
    let shape = Shape::Block {
        min: [MM, 0, 0],
        max: [3 * MM, MM, MM / 2],
    };
    solid("lead", Role::Terminal, Some(id), shape)
}

/// Stands on the lead and against the cube, 0.5 × 1 × 0.5.
fn riser(id: &str) -> Primitive {
    let shape = Shape::Block {
        min: [MM, 0, MM / 2],
        max: [3 * MM / 2, MM, MM],
    };
    solid("riser", Role::Terminal, Some(id), shape)
}

/// Touches the middle of the cube's top.
fn ball(z: i64) -> Primitive {
    let shape = Shape::Sphere {
        center: [MM / 2, MM / 2, z],
        radius: MM / 2,
    };
    solid("ball", Role::Ball, Some("2"), shape)
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

fn sum(r: &[SolidReport], f: impl Fn(&SolidReport) -> f64) -> f64 {
    r.iter().map(f).sum()
}

#[test]
fn shared_faces_come_off_both_sides() {
    use Face::{Bottom, Top, XMinus, XPlus, YMinus, YPlus};
    let r = measure(&[cube(), lead("1")]).expect("measures");
    close(sum(&r, |s| s.volume), 2.0);
    close(r[0].exposed, 5.5);
    close(r[1].exposed, 6.5);
    close(r[1].gross, 7.0);
    close(r[0].min_feature, 1000.0);
    close(r[1].min_feature, 500.0);
    let order: Vec<Face> = r[0].faces.iter().map(|f| f.face).collect();
    assert_eq!(order, [XMinus, XPlus, YMinus, YPlus, Bottom, Top]);
    let side = r[0].faces[1];
    close(side.gross, 1.0);
    close(side.covered, 0.5);
    close(side.joined, 0.0);
    close(side.exposed, 0.5);
    close(r[1].faces[0].exposed, 0.0);
}

#[test]
fn pieces_of_one_contact_are_joined() {
    let r = measure(&[cube(), lead("1"), riser("1")]).expect("measures");
    let joined = |s: &SolidReport| s.faces.iter().map(|f| f.joined).sum::<f64>();
    close(joined(&r[1]), 0.5);
    close(joined(&r[2]), 0.5);
    // The lead and the riser as one: less what joins them, then less what the cube covers.
    close(sum(&r[1..], |s| s.gross - joined(s)), 8.5);
    close(sum(&r[1..], |s| s.exposed), 7.5);
    // Of two contacts, the same is a short.
    let e = measure(&[cube(), lead("1"), riser("2")]).expect_err("shorted");
    assert_eq!(e.rule, Rule::Short);
    let face = |solid: &str, face| Subject::Face {
        solid: solid.into(),
        face,
    };
    assert_eq!(e.subject, face("lead", Face::Top));
    assert_eq!(e.other, Some(face("riser", Face::Bottom)));
}

#[test]
fn a_tangent_ball_covers_nothing() {
    let r = measure(&[cube(), ball(3 * MM / 2)]).expect("measures");
    close(r[0].exposed, 6.0);
    close(r[1].exposed, PI);
    close(r[1].volume, PI / 6.0);
    close(r[1].min_feature, 500.0);
    assert_eq!(r[1].faces.len(), 1);
    assert_eq!(r[1].faces[0].face, Face::Sphere);
    // One nanometre lower it is inside.
    let e = measure(&[cube(), ball(3 * MM / 2 - 1)]).expect_err("intersects");
    assert_eq!(e.rule, Rule::Penetration);
    // Towards an edge of the cube the closest point counts, not the box around the ball.
    let mut beside = ball(MM);
    if let Shape::Sphere { center, .. } = &mut beside.shape {
        *center = [MM + 400_000, MM / 2, MM + 400_000];
    }
    assert!(measure(&[cube(), beside.clone()]).is_ok());
    if let Shape::Sphere { center, .. } = &mut beside.shape {
        *center = [MM + 300_000, MM / 2, MM + 300_000];
    }
    assert!(measure(&[cube(), beside]).is_err());
}

#[test]
fn balls_and_blocks_a_nanometre_into_each_other_are_refused() {
    let mut other = ball(5 * MM / 2);
    other.name = "other".into();
    assert!(measure(&[ball(3 * MM / 2), other.clone()]).is_ok());
    if let Shape::Sphere { center, .. } = &mut other.shape {
        center[2] -= 1;
    }
    assert!(measure(&[ball(3 * MM / 2), other]).is_err());
    let mut lead = lead("1");
    if let Shape::Block { min, .. } = &mut lead.shape {
        min[0] -= 1;
    }
    let e = measure(&[cube(), lead]).expect_err("intersects");
    assert_eq!(e.rule, Rule::Penetration);
}

#[test]
fn only_bounded_named_solids_are_measured() {
    let refused = |change: fn(&mut Primitive), rule| {
        let mut s = lead("1");
        change(&mut s);
        let e = measure(&[cube(), s]).expect_err("must be refused");
        assert_eq!(e.rule, rule, "{e}");
    };
    refused(|s| s.name = " ".into(), Rule::Name);
    refused(|s| s.name = "x".repeat(129), Rule::Name);
    refused(|s| s.name = "body".into(), Rule::Duplicate);
    refused(|s| s.contact = Some(String::new()), Rule::Name);
    refused(|s| s.contact = Some("x".repeat(65)), Rule::Name);
    refused(|s| s.contact = None, Rule::Shape);
    refused(|s| s.role = Role::Ball, Rule::Shape);
    refused(
        |s| {
            s.shape = Shape::Sphere {
                center: [5 * MM; 3],
                radius: 1,
            };
        },
        Rule::Shape,
    );
    refused(
        |s| {
            s.shape = Shape::Block {
                min: [MM; 3],
                max: [MM, 2 * MM, 2 * MM],
            };
        },
        Rule::Shape,
    );
    refused(
        |s| {
            s.shape = Shape::Block {
                min: [MM; 3],
                max: [MAX_COORDINATE + 1; 3],
            };
        },
        Rule::Range,
    );
    let count = |n: usize| {
        let row: Vec<Primitive> = (0..n as i64)
            .map(|i| {
                let shape = Shape::Block {
                    min: [2 * i, 0, 0],
                    max: [2 * i + 1, 1, 1],
                };
                solid(&format!("b{i}"), Role::Body, None, shape)
            })
            .collect();
        measure(&row).map(|r| r.len()).map_err(|e| e.rule)
    };
    assert_eq!(count(0), Err(Rule::Count));
    assert_eq!(count(2048), Ok(2048));
    assert_eq!(count(2049), Err(Rule::Count));
    // The largest block there can be.
    let mut s = cube();
    s.shape = Shape::Block {
        min: [-MAX_COORDINATE; 3],
        max: [MAX_COORDINATE; 3],
    };
    let r = measure(&[s]).expect("measures");
    assert!((r[0].volume / 8e9 - 1.0).abs() < 1e-12);
}

#[test]
fn drawings_measure_as_drawn() {
    for d in all() {
        let g = made(&d);
        let r = measure(&g.solids).unwrap_or_else(|e| panic!("{}: {e}", d.name));
        assert_eq!(r.len(), g.solids.len());
        assert!(r.iter().flat_map(|s| &s.faces).all(|f| f.exposed >= 0.0));
    }
    let r = measure(&made(&header()).solids).expect("measures");
    let housing = sum(&r[..11], |s| s.volume);
    close(housing, (5.08 * 7.62 - 6.0 * 0.25) * 2.5);
}

#[test]
fn every_solid_says_which_piece_it_is() {
    use Piece::{Ball, Body, Cap, Contact, Exposed, Flank, Foot, Post, Riser, Shoulder};
    let lead = &[Foot, Riser, Shoulder][..];
    let chip = &[Contact, Cap][..];
    let pieces = [lead, chip, chip, lead, lead, &[Flank], &[Ball], &[Post]];
    for (d, expected) in all().iter().zip(pieces) {
        let g = made(d);
        let reports = measure(&g.solids).expect("measured");
        for (s, r) in g.solids.iter().zip(&reports) {
            let piece = s.piece().unwrap_or_else(|| panic!("{} {}", d.name, s.name));
            assert_eq!(r.piece(), Some(piece));
            match s.role {
                Role::Body => assert_eq!(piece, Body),
                Role::ExposedPad => assert_eq!(piece, Exposed),
                _ => assert!(expected.contains(&piece), "{} {}", d.name, s.name),
            }
            // What is seated has its lowest point on the board.
            assert_eq!(
                piece.is_seated(),
                s.contact.is_some() && s.shape.bounds()[0][2] == 0
            );
        }
        // Each contact has them all, in order.
        for c in &g.contacts {
            let own = g
                .solids
                .iter()
                .filter(|s| s.contact.as_ref() == Some(&c.id));
            let own: Vec<Piece> = own.filter_map(Primitive::piece).collect();
            assert!(own == expected || own == [Exposed], "{} {}", d.name, c.id);
        }
    }
    // A name, role or contact of another kind says nothing.
    let mut foot = made(&all()[0]).solids[1].clone();
    assert_eq!(foot.piece(), Some(Foot));
    foot.role = Role::Ball;
    assert_eq!(foot.piece(), None);
    foot.role = Role::Terminal;
    foot.contact = Some("11".into());
    assert_eq!(foot.piece(), None);
    foot.contact = Some("1".into());
    foot.name = "pin-1-tab".into();
    assert_eq!(foot.piece(), None);
}
