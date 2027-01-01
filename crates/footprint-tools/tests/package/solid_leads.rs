//! Gull-wing leads of every built-in outline and of tight packages (FP-BODY-2.1), and what every
//! model has to satisfy (FP-BODY-1.1).

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::common::{make, make_at, mesh_stats};
use crate::outlines;
use footprint_tools::export::{step, wrl};
use footprint_tools::model;
use footprint_tools::package::Lead;
use footprint_tools::solid::Solid;
use footprint_tools::{Error, Generated, Pick};

const PICKS: [Pick; 3] = [Pick::Min, Pick::Nom, Pick::Max];

/// Finite, closed also as triangles, and facing outward.
fn sound(what: &str, s: &Solid) {
    let what = format!("{what}, {}", s.name);
    assert!(s.vertices.iter().flatten().all(|v| v.is_finite()), "{what}");
    let mesh = s.mesh();
    assert!(!mesh.indices.is_empty(), "{what}");
    assert!(
        mesh.normals.iter().flatten().all(|v| v.is_finite()),
        "{what}"
    );
    if s.sheet {
        return;
    }
    assert!(s.is_closed(), "{what}");
    let (open, volume) = mesh_stats(&mesh);
    assert!(volume > 0.0 && s.volume() > 0.0, "{what}: {volume}");
    assert_eq!(open, 0, "{what}: edges not shared by two triangles");
}

/// The lead of each gull-wing pad: how far it goes out, and that it goes no further.
fn spans(what: &str, g: &Generated) {
    for (number, lead) in g.package.leads() {
        let Lead::GullWing {
            side, tip, edge, ..
        } = lead
        else {
            continue;
        };
        let name = format!("pin_{number}");
        let o = side.out();
        let far = |s: &Solid| {
            let along = |v: &[f64; 3]| v[0] * o[0] + v[1] * o[1];
            s.vertices
                .iter()
                .map(along)
                .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
        };
        // Several leads of one pad share a name: one of them is this one.
        assert!(
            (g.model.solids.iter())
                .filter(|s| s.name == name)
                .map(far)
                .any(|(lo, hi)| (hi - tip).abs() < 1e-9 && lo > 0.0 && lo < *edge),
            "{what}: {name} to {tip}"
        );
    }
}

fn check(what: &str, g: &Generated) {
    for s in &g.model.solids {
        sound(what, s);
    }
    spans(what, g);
    model::check(&g.package).unwrap_or_else(|e| panic!("{what}: {e}"));
}

#[test]
fn every_outline_is_sound_at_every_pick() {
    outlines::each_outline(|o| {
        // Lamps, standoffs and spacers take no text.
        let bare = ["LED", "STANDOFF", "SPACER"];
        let lines = if bare.iter().any(|b| o.id.starts_with(b)) {
            ""
        } else {
            "[[markings]]\ntext = \"AB8%\"\n[[markings]]\ntext = \"1234\""
        };
        for pick in PICKS {
            let text = format!("jedec = \"{}\"\npolarized = true\n{lines}", o.id);
            check(&format!("{} {pick:?}", o.id), &make_at(&text, pick));
        }
    });
}

#[test]
fn every_family_is_sound_at_every_pick() {
    let families = [
        "[family]\ntype = 'chip'\nprefix = 'LEDC'\n[dims]\nL = [0.9, 1.0, 1.1]\nW = 0.5\nT = 0.3\nt = [0.1, 0.2, 0.3]",
        "[family]\ntype = 'molded_flat'\nprefix = 'DIOM'\n[dims]\nL = [4.8, 5.0, 5.2]\nLp = [0.8, 1.2, 1.5]\nb = 1.4\nD = 4.3\nE = 2.6\nA = 2.3\nA1 = [0.0, 0.1, 0.2]",
        "[family]\ntype = 'molded_flat'\nprefix = 'SODFL'\n[dims]\nL = 3.5\nLp = 0.6\nb = 0.9\nD = 2.7\nE = 1.6\nA = 1.0\nA1 = 0.05\nc = 0.15",
        "[family]\ntype = 'gull_wing_quad'\npins_x = 4\npins_y = 4\n[dims]\ne = 0.5\nb = 0.2\nL = [0.3, 0.5, 0.75]\nE = 4.6\nD = 4.5\nE1 = 3.6\nD1 = 3.5\nA = 1.0\nc = 0.12",
        "[family]\ntype = 'no_lead_dual'\npins = 4\n[dims]\ne = 0.5\nb = 0.2\nL = [0.2, 0.3, 0.4]\nE = 2.0\nD = 1.0\nA = 0.4\nA3 = 0.1",
        "[family]\ntype = 'no_lead_quad'\npins_x = 4\npins_y = 4\n[dims]\ne = 0.5\nb = 0.2\nL = 0.4\nE = 3\nD = 3\nD2 = 1.5\nE2 = 1.5\nA = 0.9\n[pins.exposed]\nchamfer = 0.3",
        "[family]\ntype = 'bga'\nrows = 2\ncols = 3\n[dims]\nA = 1.2\nA1 = [0.1, 0.2, 0.4]\nb = 0.4\nD = 3\nE = 3\ne = 0.8",
        "[family]\ntype = 'custom'\n[dims]\nE = 3\nD = 3\nA = 0.8\nA3 = 0.2\n[[pins.extra]]\nnumber = '1'\nat = [-1.3, 0]\nsize = [0.6, 0.4]\nterminals = [{ edge = 'left', at = 0.0, width = 0.4, length = 0.4, radius = 0.2 }]",
    ];
    for text in families {
        for pick in PICKS {
            check(&format!("{text} {pick:?}"), &make_at(text, pick));
        }
    }
}

#[test]
fn packages_with_short_leads_are_sound() {
    // E, E1, L, A.
    let sizes = [
        ("SOT-563", 1.6, 1.2, 0.2, 0.55),
        ("SOT-723", 1.2, 0.8, 0.15, 0.5),
        ("SOT-953", 1.0, 0.8, 0.1, 0.5),
        ("thick", 2.8, 1.6, 0.4, 0.4),
        ("tall", 1.7, 1.2, 0.2, 4.0),
        ("long foot", 2.8, 1.6, 1.3, 1.1),
        ("hardly out", 1.602, 1.6, 0.2, 0.5),
    ];
    for (name, e, e1, l, a) in sizes {
        for c in [0.08, 0.1, 0.11, 0.12, 0.13, 0.15, 0.18, 0.25, 0.5] {
            let text = format!(
                "[family]\ntype = 'gull_wing_dual'\npins = 6\n[dims]\ne = 0.5\nb = [0.17, 0.22, 0.27]\nL = [{}, {l}, {}]\nE = {e}\nE1 = {e1}\nD = 1.6\nA = {a}\nA1 = [0.0, 0.02, 0.05]\nc = {c}",
                0.8 * l,
                1.2 * l
            );
            for pick in PICKS {
                let what = format!("{name}, c {c}, {pick:?}");
                let g = make_at(&text, pick);
                check(&what, &g);
                let s = step::write(&g.model, &step::StepInfo::default());
                assert!(!s.contains("NaN") && !s.contains("inf"), "{what}");
                assert!(!wrl::write(&g.model).contains("NaN"), "{what}");
            }
        }
    }
}

/// The lower edge of the foot on the board and the lead's room, for the first lead.
fn feet(id: &str, pick: Pick) -> Option<[f64; 4]> {
    let g = make_at(&format!("jedec = \"{id}\""), pick);
    let (number, lead) = g.package.leads().next()?;
    let Lead::GullWing {
        side,
        tip,
        foot,
        edge,
        thickness,
        ..
    } = lead
    else {
        return None;
    };
    let out = tip - edge;
    let name = format!("pin_{number}");
    let s = g.model.solids.iter().find(|s| s.name == name)?;
    // The first cap is the profile.
    let o = side.out();
    let ring: Vec<[f64; 2]> = (s.faces[0].iter().map(|i| s.vertices[*i as usize]))
        .map(|v| [v[0] * o[0] + v[1] * o[1], v[2]])
        .collect();
    // It begins where a wider part next to the body ends.
    let edge = ring
        .iter()
        .fold(f64::INFINITY, |m, p| m.min(p[0] + 1e-8))
        .max(*edge);
    // The slope's underside, drawn on to the board: the steepest edge that is nearest to the
    // body for its height.
    let n = ring.len();
    let heel = (0..n)
        .map(|i| (ring[i], ring[(i + 1) % n]))
        .filter(|(p, q)| (p[0] - tip).abs() > 1e-9 || (q[0] - tip).abs() > 1e-9)
        .filter(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-9 && p[0].min(q[0]) > edge - 1e-9)
        .map(|(p, q)| {
            let slope = (p[1] - q[1]).abs().atan2((p[0] - q[0]).abs());
            (slope, p[0] - p[1] * (q[0] - p[0]) / (q[1] - p[1]))
        })
        .fold((0.0f64, 0.0f64), |a, b| {
            if b.0 > a.0 + 1e-9 || (b.0 > a.0 - 1e-9 && b.1 < a.1) {
                b
            } else {
                a
            }
        });
    Some([tip - heel.1, *foot, out, *thickness])
}

#[test]
fn feet_are_as_long_as_the_table_says() {
    let seen = AtomicUsize::new(0);
    outlines::each_outline(|o| {
        let made = PICKS.map(|pick| feet(&o.id, pick));
        for (pick, m) in PICKS.iter().zip(&made) {
            let Some([drawn, foot, out, _]) = *m else {
                continue;
            };
            let what = format!(
                "{} {pick:?}: {drawn} of {foot}, {out} outside the body",
                o.id
            );
            assert!((drawn - foot.min(out)).abs() < 1e-6, "{what}");
            seen.fetch_add(1, Ordering::Relaxed);
        }
        if let [Some(least), _, Some(most)] = made {
            // A foot ends where the body begins at the latest, as in a TO-277A.
            let whole = most[0] >= most[2] - 1e-9;
            assert!(most[0] > least[0] || whole, "{}: {least:?} {most:?}", o.id);
        }
    });
    let seen = seen.into_inner();
    assert!(seen > 60, "{seen}");
}

#[test]
fn a_lead_inside_the_body_is_an_error() {
    let g = make("jedec = 'SOT-23'");
    let mut package = g.package;
    for pin in &mut package.pins {
        for lead in &mut pin.leads {
            if let Lead::GullWing { tip, edge, .. } = lead {
                *tip = *edge;
            }
        }
    }
    let error = model::check(&package).expect_err("no room");
    assert!(
        matches!(&error, Error::Invalid(m) if m.contains("E is") && m.contains("E1 is")),
        "{error}"
    );
}

/// FP-BODY-1.1, FP-BODY-2.8 and FP-FILE-1.1: leads that are folded under a body and end about flush with
/// it, or whose foot is short, have neither edges without length nor faces without area.
#[test]
fn folded_leads_have_no_empty_faces() {
    let mut texts = Vec::new();
    for (part, d, c) in [
        ("INDUCTOR-MOLDED-0420", 4.06, 0.15),
        ("DO-214BA", 4.45, 0.23),
        ("EIA-3528-21", 3.5, 0.12),
    ] {
        for k in 0..9 {
            let l = d + 0.5 * f64::from(k) * c;
            texts.push(format!(
                "jedec = '{part}'\ndims = {{ D = {d}, L = {l}, c = {c} }}"
            ));
        }
        for foot in [0.5, 1.0, 1.2, 1.6, 2.2] {
            texts.push(format!(
                "jedec = '{part}'\ndims = {{ c = {c}, Lp = {} }}",
                foot * c
            ));
        }
    }
    texts.push("jedec = 'INDUCTOR-MOLDED-0420'\ndims = { A = 0.5, c = 0.2 }".to_owned());
    for text in texts {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = make_at(&text, pick);
            for s in &g.model.solids {
                assert!(s.is_closed(), "{text}, {pick:?}: {}", s.name);
                for face in &s.faces {
                    let area = s.face_area(face);
                    assert!(
                        area > 1e-9,
                        "{text}, {pick:?}: {} has a face of {area}",
                        s.name
                    );
                    for (a, b) in face.iter().zip(face.iter().cycle().skip(1)) {
                        let [a, b] = [a, b].map(|i| s.vertices[*i as usize]);
                        let long = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
                        assert!(
                            long > 1e-6,
                            "{text}, {pick:?}: {} has an edge of {long}",
                            s.name
                        );
                    }
                }
            }
            let step = step::write(&g.model, &step::StepInfo::default());
            assert!(
                !step.contains("DIRECTION('',(0.,0.,0.))"),
                "{text}, {pick:?}"
            );
        }
    }
}
