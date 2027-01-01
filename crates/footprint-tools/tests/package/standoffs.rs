//! Standoffs and spacers that are soldered to a ring (spec FP-FAM-7.18 to 7.20, FP-LAND-7, FP-BODY-8).

use crate::common::{make, make_at, near, refused};
use footprint_tools::export::step::{StepInfo, write as write_step};
use footprint_tools::package::LandShape;
use footprint_tools::solid::{Plating, Solid};
use footprint_tools::{Generated, Pick, Spec, ecad, edit, jedec};
use std::collections::BTreeMap;

const DRAWING: &str = include_str!("../../../../examples/specs/standoff-m3.toml");

fn outline(id: &str, more: &str) -> Generated {
    make(&format!("jedec = '{id}'\n{more}"))
}

/// The one solid that a part is.
fn metal(g: &Generated) -> &Solid {
    let [solid] = g.model.solids.as_slice() else {
        panic!("{} solids", g.model.solids.len())
    };
    assert_eq!(solid.name, "pin_1");
    assert!(solid.is_closed());
    solid
}

/// The corners of every part of the paste, about the middle of the footprint.
fn paste(g: &Generated) -> Vec<Vec<[f64; 2]>> {
    let of = |land: &footprint_tools::package::Land| {
        let parts = land.paste.clone().expect("openings");
        let corners = parts.into_iter().map(|a| match a.shape {
            LandShape::Polygon(ring) => {
                let at = a.center;
                ring.iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect()
            }
            other => panic!("{other:?}"),
        });
        corners.collect::<Vec<_>>()
    };
    g.footprint.lands.iter().flat_map(of).collect()
}

/// How far a ring of corners is from the middle: the least and the most.
fn reach(ring: &[[f64; 2]]) -> [f64; 2] {
    let all = ring.iter().map(|p| p[0].hypot(p[1]));
    all.fold([f64::INFINITY, 0.0], |[a, b], r| [a.min(r), b.max(r)])
}

/// FP-FAM-7.18, FP-LAND-7.1 and 7.2: the ring, the hole and the four parts of the paste are those of the
/// drawing.
#[test]
fn a_standoff_is_as_its_drawing_has_it() {
    let g = make(DRAWING);
    let [land] = g.footprint.lands.as_slice() else {
        panic!("one land")
    };
    assert_eq!(land.number, "1");
    assert_eq!(land.shape, LandShape::Ring(4.4));
    assert!(near(land.size[0], 7.4) && near(land.size[1], 7.4) && land.drill.is_none());
    let [hole] = g.footprint.holes.as_slice() else {
        panic!("one hole")
    };
    assert!(near(hole.diameter, 4.4));
    assert!(near(hole.at[0], 0.0) && near(hole.at[1], 0.0));

    let paste = paste(&g);
    assert_eq!(paste.len(), 4);
    for (part, [sx, sy]) in paste
        .iter()
        .zip([[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]])
    {
        let [least, most] = reach(part);
        assert!((least - 2.24).abs() < 0.01 && near(most, 7.27 / 2.0));
        // Bars of 0.8 mm lie on both axes.
        for p in part {
            assert!(
                p[0] * sx > 0.4 - 1e-6 && p[1] * sy > 0.4 - 1e-6,
                "{p:?} is in a bar"
            );
        }
    }

    let (lo, hi) = metal(&g).bounds();
    assert!(near(lo[2], -1.4) && near(hi[2], 3.0));
    assert!((hi[0] - lo[0] - 6.0).abs() < 0.01);
    assert!(!g.polarized);
    assert_eq!(
        g.package.ipc_name.trim_end_matches('N'),
        "STDIM300D600H300L140"
    );
}

/// FP-LAND-7.2, 7.3 and 7.4: on every built-in ring the paste is in parts, on the copper and clear of the
/// hole.
#[test]
fn the_paste_of_every_ring_is_split_and_on_the_copper() {
    let mut rings = 0;
    for o in jedec::outlines() {
        if !o.id.starts_with("STANDOFF") && !o.id.starts_with("SPACER") {
            continue;
        }
        let g = outline(&o.id, "");
        if o.id.contains("RIGHT-ANGLE") {
            continue;
        }
        rings += 1;
        let land = &g.footprint.lands[0];
        let parts = paste(&g);
        let pin = o.id.ends_with("-PIN") || o.id.contains("-STUD-");
        assert_eq!(parts.len(), if pin { 2 } else { 4 }, "{}", o.id);
        let inner = match land.shape {
            LandShape::Ring(inner) => inner,
            _ => 0.0,
        };
        for part in &parts {
            let [least, most] = reach(part);
            assert!(2.0 * most <= land.size[0] + 1e-9, "{}", o.id);
            assert!(2.0 * least >= inner - 1e-9, "{}", o.id);
        }
        for hole in &g.footprint.holes {
            assert!(hole.diameter <= inner + 1e-9, "{}", o.id);
        }
    }
    assert_eq!(rings, 185);
}

/// FP-LAND-7.1 and 7.5: the lands grow at the level A and shrink at C, a calculated one from the body.
#[test]
fn lands_follow_the_density_level() {
    let size = |text: &str, level: &str| {
        let g = make(&format!("{text}\n[footprint.ipc]\ndensity = \"{level}\"\n"));
        g.footprint.lands[0].size[0]
    };
    let given = ["A", "B", "C"].map(|l| size("jedec = 'STANDOFF-M3-3'", l));
    assert!(near(given[0], 7.7) && near(given[1], 7.4) && near(given[2], 7.1));
    let own = "family = { type = 'standoff', prefix = 'SPC' }\n\
               dims = { P = 3.2, D = 6.0, A = 4.0 }";
    let own = ["A", "B", "C"].map(|l| size(own, l));
    assert!(near(own[0], 7.4) && near(own[1], 7.0) && near(own[2], 6.7));
}

/// FP-FAM-7.18: a stud, a flange with a long barrel, and a spacer without a peg.
#[test]
fn every_form_has_its_own_heights() {
    let heights = |g: &Generated| {
        let (lo, hi) = metal(g).bounds();
        [lo[2], hi[2]]
    };
    let [low, high] = heights(&outline("STANDOFF-STUD-M3-5", ""));
    assert!(near(low, -0.5) && near(high, 11.0));
    let [low, high] = heights(&outline("SPACER-REVERSE-3.2-5.1", ""));
    assert!(near(low, -5.1) && near(high, 1.0));
    let flat = make(
        "family = { type = 'standoff', prefix = 'SPC' }\n\
         dims = { P = 3.2, D = 6.0, A = 4.0 }",
    );
    let [low, high] = heights(&flat);
    assert!(near(low, 0.0) && near(high, 4.0));
    assert_eq!(flat.footprint.holes.len(), 0);
    assert_eq!(flat.footprint.lands[0].shape, LandShape::Circle);
}

/// FP-FAM-7.19 and FP-LAND-7.5: a block at a right angle stands on four lands of one pad.
#[test]
fn a_block_stands_on_four_lands() {
    let g = outline("STANDOFF-RIGHT-ANGLE-M3", "");
    let lands = &g.footprint.lands;
    assert_eq!(lands.len(), 4);
    assert!(lands.iter().all(|l| l.number == "1" && l.paste.is_none()));
    let contacts = edit::contact_count(lands.iter().map(|l| l.number.as_str()));
    assert_eq!(contacts, 1);
    let board = ecad::to_board(&g.footprint, Vec::new());
    assert_eq!(edit::describe(&board).contacts(), contacts);
    // 0.25 mm apart, and 0.075 mm over the foot, which is 6 mm long and 5 mm wide.
    let right = lands.iter().map(|l| l.center[0] + l.size[0] / 2.0);
    let inside = lands.iter().map(|l| l.center[0].abs() - l.size[0] / 2.0);
    assert!(near(right.fold(0.0, f64::max), 3.075));
    assert!(inside.into_iter().all(|x| near(x, 0.125)));
    let (lo, hi) = metal(&g).bounds();
    assert!(near(hi[0] - lo[0], 7.0) && near(hi[1] - lo[1], 5.0) && near(hi[2], 5.0));
}

/// FP-FAM-7.21 and FP-LAND-7.6: a block with pins has round ends, one land open around both holes, and paste
/// beside them.
#[test]
fn a_block_with_pins_has_one_land_and_two_parts_of_paste() {
    let g = outline("SPACER-RIGHT-ANGLE-3.3-PIN", "");
    let [land] = g.footprint.lands.as_slice() else {
        panic!("{:?}", g.footprint.lands.len())
    };
    let LandShape::Polygon(ring) = &land.shape else {
        panic!("{:?}", land.shape)
    };
    let most = |k: usize| ring.iter().map(|p| p[k].abs()).fold(0.0, f64::max);
    assert!((most(0) - 1.665).abs() < 1e-6 && (most(1) - 3.5).abs() < 0.04);
    let [a, b] = g.footprint.holes.as_slice() else {
        panic!("{:?}", g.footprint.holes)
    };
    assert!(near(a.at[1], 2.77) && near(b.at[1], -2.77) && near(a.diameter, 0.97));
    for h in [a, b] {
        let least = ring.iter().map(|p| (p[0] - h.at[0]).hypot(p[1] - h.at[1]));
        let least = least.fold(f64::INFINITY, f64::min);
        assert!((0.485..0.488).contains(&least), "{least}");
    }
    let parts = paste(&g);
    assert_eq!(parts.len(), 2);
    for part in &parts {
        // 1 mm apart, out to the edge of the copper, and 1 mm from the line between the holes there.
        let x = part.iter().map(|p| p[0].abs());
        assert!(near(x.clone().fold(f64::INFINITY, f64::min), 0.5));
        assert!(near(x.fold(0.0, f64::max), 1.665));
        let beside = part.iter().filter(|p| p[1].abs() > 2.001);
        assert!(beside.clone().count() > 4);
        assert!(beside.into_iter().all(|p| p[0].abs() > 0.999));
    }
    let solid = metal(&g);
    let (lo, hi) = solid.bounds();
    for (k, size) in [4.33, 7.0, 8.0].into_iter().enumerate() {
        assert!((hi[k] - lo[k] - size).abs() < 0.03, "{k}: {lo:?} {hi:?}");
    }
    // The drilled block without its round ends' corners and steps, and with its pins.
    let volume = solid.volume();
    assert!((140.0..170.0).contains(&volume), "{volume}");
}

/// FP-BODY-8.1 and 8.2: the thread is only in the model with an inside, has the profile of the standard
/// and is one closed solid.
#[test]
fn a_thread_is_drawn_for_analysis_only() {
    let plain = outline("STANDOFF-M3-6", "");
    let drawn = outline("STANDOFF-M3-6", "[inside]\n");
    let (smooth, thread) = (metal(&plain), metal(&drawn));
    assert!(smooth.faces.len() < 200, "{}", smooth.faces.len());
    assert!(thread.faces.len() > 8 * smooth.faces.len());

    // The turns, away from both mouths: an M3 has a minor diameter of 2.459 mm.
    let mesh = thread.mesh();
    let middle = (mesh.positions.iter())
        .map(|p| p.map(f64::from))
        .filter(|p| (0.0..4.5).contains(&p[2]))
        .map(|p| p[0].hypot(p[1]))
        .filter(|r| *r < 1.9);
    let [least, most] = middle.fold([f64::INFINITY, 0.0], |[a, b], r| [a.min(r), b.max(r)]);
    assert!((2.0 * least - 2.459).abs() < 0.005, "{}", 2.0 * least);
    assert!((2.0 * most - 3.0).abs() < 0.005, "{}", 2.0 * most);
    // The smooth hole is the drilled one, into which the turns are cut.
    let cut = smooth.volume() - thread.volume();
    assert!((3.0..12.0).contains(&cut), "{cut}");

    // Those of a stud end at 2.387 mm, and take metal away from it.
    let smooth = outline("STANDOFF-STUD-M3-5", "");
    let screw = outline("STANDOFF-STUD-M3-5", "[inside]\n");
    let cut = metal(&smooth).volume() - metal(&screw).volume();
    assert!((3.0..12.0).contains(&cut), "{cut}");
}

/// FP-BODY-8.4: the sides of every circle, at both levels of detail. Only a drawn thread has its own.
#[test]
fn circles_have_24_sides() {
    let ids = [
        "SPACER-3.3-3",
        "STANDOFF-M2-3",
        "STANDOFF-M3-6",
        "STANDOFF-STUD-M3-5",
        "STANDOFF-M1.6-1.5-SHORT-PEG",
    ];
    for id in ids {
        for more in ["", "[inside]\n"] {
            let g = outline(id, more);
            let solid = metal(&g);
            let widest = solid.vertices.iter().map(|p| p[0].hypot(p[1]));
            let widest = widest.fold(0.0, f64::max);
            let mut circles: BTreeMap<[i64; 2], usize> = BTreeMap::new();
            for p in &solid.vertices {
                let key = [p[2], p[0].hypot(p[1])].map(|v| (v * 1e4).round() as i64);
                *circles.entry(key).or_default() += 1;
            }
            let threaded = !more.is_empty() && !id.starts_with("SPACER");
            // With a thread, the outside alone.
            let outside = |r: i64| (r as f64 / 1e4 - widest).abs() < 1e-3;
            let counted: Vec<usize> = (circles.iter())
                .filter(|([_, r], _)| !threaded || outside(*r))
                .map(|(_, count)| *count)
                .collect();
            assert!(counted.len() >= 2, "{id}: {circles:?}");
            assert!(counted.iter().all(|n| *n == 24), "{id} {more}: {counted:?}");
        }
    }
}

/// FP-BODY-1.11 and FP-FILE-1.10: the metal is matte tin in what is drawn and in the files, unless the
/// spec gives a colour.
#[test]
fn standoffs_and_spacers_are_matte_tin() {
    for id in ["SPACER-3.3-3", "STANDOFF-M3-6"] {
        for more in ["", "[inside]\n"] {
            let g = outline(id, more);
            assert_eq!(metal(&g).plating, Some(Plating::MATTE_TIN), "{id} {more}");
            let step = write_step(&g.model, &StepInfo::default());
            assert!(step.contains("COLOUR_RGB('matte-tin',"), "{id}");
            let wrl = footprint_tools::export::wrl::write(&g.model);
            assert!(wrl.contains("material DEF matte-tin Material"), "{id}");
            assert!(wrl.contains("shininess 0.15"), "{id}");
            let glb = footprint_tools::export::glb::write(&g.model, id);
            let text = String::from_utf8_lossy(&glb);
            assert!(text.contains("\"roughnessFactor\":0.85"), "{id}");
        }
    }
    let painted = outline("STANDOFF-M3-6", "body.lead_color = '#c8a030'\n");
    assert_eq!(metal(&painted).plating, None);
    let painted = outline("STANDOFF-M3-6", "model.colors = { pin_1 = '#c8a030' }\n");
    assert_eq!(metal(&painted).plating, None);
    // Leads of other parts keep the usual shine.
    let other = outline("SOT-23", "");
    assert!(other.model.solids.iter().all(|s| s.plating.is_none()));
}

/// FP-BODY-1.11: the plating is the one that the library has, and the viewers read it from the files.
#[cfg(feature = "step")]
#[test]
fn the_plating_is_that_of_the_material_library() {
    use footprint_tools::component::{Faces, Look, drawn};
    let of = Plating::MATTE_TIN;
    let finish = pcb_scene3d::refine::finish(of.id).expect("in the library");
    assert_eq!(
        (finish.metallic, finish.roughness),
        (of.metallic, of.roughness)
    );
    let color = [finish.color.r, finish.color.g, finish.color.b].map(|v| f32::from(v) / 255.0);
    assert_eq!(color, [of.color[0], of.color[1], of.color[2]]);

    let g = outline("STANDOFF-M3-6", "");
    let view = drawn(&g, Faces::Seen);
    let look = Look::of(&view.meshes[0]);
    assert_eq!((look.metallic, look.roughness), (of.metallic, of.roughness));
    let step = write_step(&g.model, &StepInfo::default());
    let wrl = footprint_tools::export::wrl::write(&g.model);
    for (name, file) in [("a.step", step), ("a.wrl", wrl)] {
        let mut file = footprint_tools::supplied::ModelFile::new(name, file.as_bytes());
        let spec = footprint_tools::spec::SuppliedModel::default();
        let found = file.survey(&spec).expect("a model").colors;
        let [color] = found.as_slice() else {
            panic!("{name}: {found:?}")
        };
        assert_eq!(color.finish.map(|f| f.id), Some(of.id), "{name}");
    }
}

/// FP-BODY-8.1: the detailed model is one for analysis of a threaded part. A spacer says that it has no
/// thread.
#[test]
fn a_spacer_has_no_thread() {
    let of = |id: &str| {
        let spec = Spec::from_toml(&format!("jedec = '{id}'\n[inside]\n")).expect("a spec");
        let [shown, detailed] = [spec.for_rendering(), spec.for_analysis()]
            .map(|s| make(&s.to_toml().expect("a spec")));
        (shown, detailed)
    };
    let (shown, detailed) = of("STANDOFF-M2-3");
    assert!(metal(&shown).faces.len() < metal(&detailed).faces.len() / 4);
    assert!(ecad::analysis_model(&detailed).is_some());
    let (shown, detailed) = of("SPACER-3.3-3");
    assert_eq!(metal(&shown).faces.len(), metal(&detailed).faces.len());
    assert!(
        (detailed.notes.iter()).any(|n| n.message.contains("no thread")),
        "{:?}",
        detailed.notes
    );
}

/// FP-FAM-7.20: what cannot be made is refused with the row that is wrong.
#[test]
fn sizes_that_do_not_go_together_are_refused() {
    let of = |prefix: &str, dims: &str| {
        refused(&format!(
            "family = {{ type = 'standoff', prefix = '{prefix}' }}\ndims = {{ {dims} }}"
        ))
    };
    let said = |text: String, what: &str| assert!(text.contains(what), "{text}");
    said(of("STDI", "M = 6.0, D = 6.0, A = 3.0"), "no wall");
    said(of("STDI", "M = 2.9, D = 6.0, A = 3.0"), "give it as e");
    said(of("STDI", "M = 3.0, e = 2.0, D = 6.0, A = 3.0"), "(e)");
    said(of("STDI", "M = 3.0, D = 6.0, A = 3.0, L2 = 3.0"), "L2");
    said(of("SPC", "P = 3.2, D = 6.0, A = 3.0, L = 1.4"), "D1");
    said(
        of("SPC", "P = 3.2, D = 6.0, A = 3.0, D1 = 6.5, L = 1.4"),
        "D1",
    );
    let peg = "P = 3.2, D = 6.0, A = 3.0, D1 = 4.2, L = 1.4";
    said(of("SPC", &format!("{peg}, Dh = 4.1")), "Dh");
    said(of("SPC", &format!("{peg}, G = 7.5")), "(G)");
    said(of("SPC", &format!("{peg}, Zp = 9.0")), "(Zp)");
    said(of("SPC", &format!("{peg}, g = 5.0")), "(g)");
    // The largest peg is what has to go in.
    let peg = "P = 3.2, D = 6.0, A = 3.0, D1 = [3.9, 4.0, 4.3], L = 1.4";
    said(of("SPC", &format!("{peg}, Dh = 4.2")), "4.3");
    let pins =
        "P = 3.3, E = 4.33, D = 7.0, A = 7.0, Q = 3.5, D1 = [0.8, 0.9, 1.1], L = 1.0, S = 5.0";
    said(of("SPCPRA", &format!("{pins}, Dh = 1.0")), "1.1");
}

/// FP-FAM-7.18 and 7.21: a hole without a row of its own has room for the largest peg.
#[test]
fn a_hole_has_room_for_the_largest_peg() {
    for (prefix, dims, most) in [
        (
            "SPC",
            "P = 3.2, D = 7.0, A = 3.0, D1 = [3.9, 4.0, 4.3], L = 1.4",
            4.5,
        ),
        (
            "SPCPRA",
            "P = 3.3, E = 4.33, D = 7.0, A = 7.0, Q = 3.5, D1 = [0.8, 0.9, 1.0], L = 1.0, S = 5.0",
            1.13,
        ),
    ] {
        let g = make(&format!(
            "family = {{ type = 'standoff', prefix = '{prefix}' }}\ndims = {{ {dims} }}"
        ));
        for hole in &g.footprint.holes {
            assert!(near(hole.diameter, most), "{prefix}: {}", hole.diameter);
        }
        assert!(!g.footprint.holes.is_empty(), "{prefix}");
    }
}

/// FP-CONV-2.2: the footprint of a standoff or a spacer is the same at every pick, also with a wide
/// tolerance on its length.
#[test]
fn the_lands_of_a_standoff_do_not_follow_the_pick() {
    let mut texts: Vec<String> = (jedec::outlines().iter())
        .filter(|o| o.id.starts_with("STANDOFF-") || o.id.starts_with("SPACER-"))
        .map(|o| format!("jedec = '{}'", o.id))
        .collect();
    assert!(texts.len() > 5);
    texts.push("jedec = 'STANDOFF-RIGHT-ANGLE-M3'\ndims.E = [5.7, 6.0, 6.3]".to_owned());
    for text in texts {
        let usual = make(&text).footprint;
        for pick in [Pick::Min, Pick::Max] {
            assert_eq!(make_at(&text, pick).footprint, usual, "{text}, {pick:?}");
        }
    }
}
