//! No-lead packages, carriers and J-leads as the standards draw them.

use std::collections::BTreeMap;

use crate::common::bounds;
use footprint_tools::dim::Dim;
use footprint_tools::package::BodyKind;
use footprint_tools::{Error, Generated, Pick, Spec, generate, jedec};

fn try_made(spec: &Spec, pick: Pick) -> Result<Generated, Error> {
    generate(spec, pick, &BTreeMap::new())
}

fn made(spec: &Spec, pick: Pick) -> Generated {
    try_made(spec, pick).unwrap()
}

fn built_in(id: &str) -> Spec {
    Spec {
        jedec: Some(id.into()),
        ..Spec::default()
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} is not {b}");
}

#[test]
fn dhvqfn_pin_1_is_on_the_short_side() {
    // FP-OUT-2.4
    for (id, pins) in [("MO-241-AA", 14), ("MO-241-AB", 16), ("MO-241-AC", 20)] {
        let g = made(&built_in(id), Pick::Nom);
        let at = |n: usize| {
            let land = g.footprint.lands.iter().find(|l| l.number == n.to_string());
            land.unwrap().center
        };
        let half = g.package.body.y / 2.0 - 0.6;
        for (n, side) in [(1, -1.0), (pins, 1.0)] {
            assert!(
                at(n)[1] > half && at(n)[0] * side > 0.0,
                "{id} {n}: {:?}",
                at(n)
            );
        }
        assert!(at(2)[0] < -0.6 && at(pins / 2)[1] < -half);
    }
}

#[test]
fn four_by_five_qfn_have_the_terminals_of_the_standard() {
    for (id, x, y) in [("QFN-24-4x5-0.5", 1.0, 1.5), ("QFN-28-4x5-0.5", 1.25, 1.75)] {
        let g = made(&built_in(id), Pick::Nom);
        let most = |k: usize| {
            (g.footprint.lands.iter())
                .filter(|l| l.side.is_some_and(|s| s.along()[k] != 0.0))
                .map(|l| l.center[k])
                .fold(0.0, f64::max)
        };
        near(most(0), x);
        near(most(1), y);
    }
}

#[test]
fn terminals_never_meet_the_exposed_pad_or_each_other() {
    // FP-FAM-3.5
    for o in jedec::outlines() {
        let family = format!("{:?}", o.family());
        if !family.starts_with("NoLead") {
            continue;
        }
        for pick in Pick::ALL {
            let g = made(&built_in(&o.id), pick);
            let plan: Vec<[[f64; 3]; 2]> = (g.package.pins.iter())
                .filter(|p| !p.leads.is_empty())
                .map(|p| bounds(&g, &format!("pin_{}", p.lands[0].number)))
                .collect();
            for (i, a) in plan.iter().enumerate() {
                for b in &plan[..i] {
                    let gap = |k: usize| (a[0][k] - b[1][k]).max(b[0][k] - a[1][k]).max(0.0);
                    let gap = gap(0).hypot(gap(1));
                    assert!(gap > 0.09, "{} at {pick:?}: {gap}", o.id);
                }
            }
        }
    }
}

#[test]
fn a_pullback_is_a_part_of_the_terminal_length() {
    // FP-FAM-3.4
    let mut spec = built_in("QFN-32-5x5-0.5");
    spec.dims.0.insert("L1".into(), Dim::basic(0.10));
    let g = made(&spec, Pick::Max);
    let one = bounds(&g, "pin_1");
    near(one[1][0], -2.0);
    assert!(one[0][0] > -2.4 - 1e-6);
    spec.dims.0.insert("L1".into(), Dim::basic(0.35));
    assert!(matches!(try_made(&spec, Pick::Nom), Err(Error::Invalid(_))));
}

#[test]
fn no_lead_bodies_are_upright_and_punched_ones_have_a_cap() {
    // FP-FAM-2.4
    let custom = |prefix: &str| {
        let text = format!(
            "[family]\ntype = \"custom\"\nprefix = \"{prefix}\"\n[dims]\nA = 0.8\nD = 3.0\nE = 3.0\n\
             [[pins.extra]]\nnumber = \"1\"\nat = [-1.3, 0.0]\nsize = [0.6, 0.4]\n"
        );
        made(&Spec::from_toml(&text).unwrap(), Pick::Nom)
            .package
            .body
            .inset()
    };
    assert!(custom("QFN50P") == 0.0 && custom("PSON") == 0.0 && custom("ABC") > 0.0);

    let g = made(&built_in("MO-240-AA"), Pick::Nom);
    let (frame, cap) = (bounds(&g, "base"), bounds(&g, "body"));
    near(frame[1][0] - frame[0][0], 6.15);
    near(frame[1][1] - frame[0][1], 5.15);
    near(cap[1][0] - cap[0][0], 5.80);
    near(cap[1][2], 1.05);
    let mut spec = built_in("MO-240-AA");
    spec.dims.0.insert("E1".into(), Dim::basic(6.5));
    assert!(matches!(try_made(&spec, Pick::Nom), Err(Error::Invalid(_))));
}

#[test]
fn small_dfn_can_have_metal_on_their_ends() {
    // FP-FAM-7.3
    let g = made(&built_in("MO-343-CA"), Pick::Nom);
    let (one, two) = (bounds(&g, "pin_1"), bounds(&g, "pin_2"));
    near(one[0][0], -0.81);
    near(two[1][0], 0.81);
    near(one[1][0], 0.005);
    near(two[0][0], 0.395);
    assert!(one[1][2] >= 0.10);
    let mut spec = built_in("MO-343-CA");
    spec.dims.0.insert("T".into(), Dim::basic(0.6));
    assert!(matches!(try_made(&spec, Pick::Nom), Err(Error::Invalid(_))));
    spec = built_in("MO-343-CA");
    spec.dims.0.insert("e2".into(), Dim::basic(1.2));
    assert!(matches!(try_made(&spec, Pick::Nom), Err(Error::Invalid(_))));
}

#[test]
fn j_leads_leave_the_body_where_the_standard_measures_them() {
    // FP-FAM-7.8
    for (id, a, a1, shoulder) in [
        ("MS-018-AA", 4.369, 2.667, 0.7365),
        ("MS-018-AE", 4.369, 2.667, 0.7365),
        ("MS-016-AE", 3.3655, 1.9685, 0.7365),
        ("MS-023-AA", 3.505, 2.083, 0.711),
        ("MS-027-AH", 3.505, 2.083, 0.711),
    ] {
        let g = made(&built_in(id), Pick::Nom);
        let body = &g.package.body;
        near(body.z1, a);
        assert!((0.6..1.0).contains(&body.z0), "{id}: {}", body.z0);
        let BodyKind::Molded { parting, .. } = body.kind else {
            panic!("{id} is molded");
        };
        let one = bounds(&g, "pin_1");
        near(one[1][2], a1);
        assert!(parting < a1 && parting > a1 - 0.2, "{id}: {parting}");
        // Wide at the body and narrow on the board.
        let k = usize::from(!id.starts_with("MS-01"));
        near(one[1][k] - one[0][k], shoulder);
        let foot = (g.model.solids.iter())
            .filter(|s| s.name == "pin_1")
            .flat_map(|s| &s.vertices)
            .filter(|v| v[2] < 0.3)
            .fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
                [m[0].min(v[k]), m[1].max(v[k])]
            });
        assert!(foot[1] - foot[0] < 0.46, "{id}: {foot:?}");
    }
    // A low `A1` stays the standoff, and a lead that is wider than its pitch is an error.
    let mut spec = built_in("MS-023-AA");
    spec.dims.0.insert("A1".into(), Dim::basic(0.8));
    near(made(&spec, Pick::Nom).package.body.z0, 0.8);
    spec.dims.0.insert("b2".into(), Dim::basic(1.3));
    assert!(matches!(try_made(&spec, Pick::Nom), Err(Error::Invalid(_))));
}

#[test]
fn plcc_heights_follow_their_standards() {
    for v in ["AA", "AB", "AC", "AD", "AE", "AF", "AG"] {
        let id = format!("MS-018-{v}");
        for (pick, a) in [(Pick::Min, 4.191), (Pick::Nom, 4.369), (Pick::Max, 4.572)] {
            near(made(&built_in(&id), pick).package.body.z1, a);
        }
    }
    near(
        made(&built_in("MS-016-AE"), Pick::Max).package.body.z1,
        3.556,
    );
}

#[test]
fn ceramic_carriers_have_castellations_and_cut_corners() {
    // FP-FAM-7.14
    let g = made(&built_in("LCC-20"), Pick::Nom);
    let body = g.model.solids.iter().find(|s| s.name == "body").unwrap();
    // Two flat faces, four sides and corners, and round holes between them.
    assert!(body.faces.len() > 100, "{}", body.faces.len());
    let corner = |x: f64, y: f64| {
        (body.vertices.iter())
            .map(|v| v[0] * x + v[1] * y)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    // The corner at pin 1 is cut less than the others.
    near(corner(-1.0, 1.0), 8.89 - 0.38);
    near(corner(1.0, 1.0), 8.89 - 1.02);
    near(bounds(&g, "pin_1")[1][1], 4.445);
    // Heights of the larger ones.
    for (id, least) in [("LCC-44", 1.76), ("LCC-52", 2.09), ("LCC-68", 2.09)] {
        near(made(&built_in(id), Pick::Min).package.body.z1, least);
    }
}

#[test]
fn cerquads_are_sealed_between_upright_slabs() {
    // FP-FAM-7.14
    let text = "[family]\ntype = \"chip_carrier\"\nprefix = \"CQFP\"\npins_x = 33\npins_y = 33\n\
                [dims]\nA = 4.42\nA1 = 0.76\nb = 0.26\nc = 0.16\nD = 27.43\nD1 = 22.35\nE = 27.43\n\
                E1 = 22.35\ne = 0.635\nL = 0.63\n";
    let g = made(&Spec::from_toml(text).unwrap(), Pick::Nom);
    for name in ["base", "glaze", "body", "lid"] {
        bounds(&g, name);
    }
    near(bounds(&g, "base")[1][0], 11.175);
    near(bounds(&g, "lid")[1][2], 4.42);
    let seal = bounds(&g, "glaze");
    assert!(g.package.body.inset() == 0.0 && seal[0][2] < 2.59 && seal[1][2] > 2.59);
}

#[test]
fn a_second_row_stands_inside_the_first() {
    // FP-OUT-2.5
    for (id, outer, inner, corners) in [
        ("MO-247-AVLLA", 36, 24, 8),
        ("MO-247-AVLLB", 48, 36, 8),
        ("MO-247-AVLLC", 60, 48, 8),
        ("MO-257-VJJB", 28, 16, 4),
    ] {
        let g = made(&built_in(id), Pick::Nom);
        let called = |c: &str| {
            let of = |l: &&footprint_tools::package::Land| {
                l.number.starts_with(c) && l.number[1..].parse::<usize>().is_ok()
            };
            g.footprint.lands.iter().filter(of).count()
        };
        assert_eq!(
            [called("A"), called("B"), called("D")],
            [outer, inner, corners],
            "{id}"
        );
        assert!(g.footprint.lands.iter().any(|l| l.number == "EP"));
        let [a, b] = ["pin_A2", "pin_B2"].map(|n| bounds(&g, n));
        // Both on the left, one behind the other, half a pitch or so apart along it.
        assert!(a[1][0] + 0.15 < b[0][0], "{id}: {a:?} {b:?}");
        assert!(a[0][1] > b[1][1], "{id}: {a:?} {b:?}");
    }
    // Pads of the spec take the place of the outline's.
    let mut own = built_in("MO-247-AVLLB");
    own.pins = jedec::find("MO-257-VJJB").unwrap().pins();
    let g = made(&own, Pick::Nom);
    assert_eq!(g.footprint.lands.len(), 48 + 20 + 1);
}

#[test]
fn joined_terminals_are_one_piece_with_the_size_of_the_standard() {
    // FP-OUT-2.5
    let g = made(&built_in("MO-364-A"), Pick::Nom);
    let [source, gate, drain] = ["pin_1", "pin_4", "pin_5"].map(|n| bounds(&g, n));
    near(source[1][1] - source[0][1], 2.98);
    near(source[1][0], -2.30);
    near(gate[1][1] - gate[0][1], 0.44);
    near(drain[0][0], -1.10);
    // Metal at the edge stands a hair out of it, to be seen.
    near(drain[1][0], 3.005);
    // Pin 1 is at the top left.
    assert!(source[1][1] > 0.0 && gate[1][1] < 0.0);
    let g = made(&built_in("TO-276-AA"), Pick::Nom);
    let [small, large] = ["pin_1", "pin_3"].map(|n| bounds(&g, n));
    near(small[1][1] - small[0][1], 2.413);
    near(large[1][1] - large[0][1], 7.264);
    near(large[1][0] - large[0][0], 5.715);
    // The gap, from two edges that are each rounded.
    assert!((large[0][0] - small[1][0] - 0.762).abs() < 2e-3);
}

#[test]
fn a_lead_under_a_turned_pad_is_turned() {
    // FP-PIN-3.10
    let text = "family = { type = 'dfn', prefix = 'TRXDFN', pins = 4 }\n\
                dims = { A = 0.5, b = 0.23, L = 0.25, D = 1.1, E = 0.85, e = 0.6, e1 = 0.75 }\n\
                [[pins.extra]]\nnumber = '5'\nat = [0, 0]\nsize = [0.3, 0.3]\n\
                rotation = 45\nlead_height = 0.07\n";
    let g = made(&Spec::from_toml(text).unwrap(), Pick::Nom);
    let b = bounds(&g, "pin_5");
    near(b[1][0], 0.15 * 2.0_f64.sqrt());
    let corners = g.model.solids.iter().find(|s| s.name == "pin_5").unwrap();
    assert!((corners.vertices.iter()).all(|v| v[0].abs() < 1e-6 || v[1].abs() < 1e-6));
}

#[test]
fn names_of_outlines_with_their_own_pads_are_read() {
    // FP-NAME-2.7
    for (id, name) in [
        ("MO-364-A", "TRXDFN600X500X110-3M"),
        ("TO-276-AA", "TRXLCC1016X752X315-3N"),
    ] {
        let found = footprint_tools::lookup::find(name).unwrap();
        assert_eq!(found[0].name, id);
        assert_eq!(made(&found[0].spec, Pick::Nom).package.ipc_name, name);
    }
    let found = footprint_tools::lookup::find("PSON50P210X310X80-8N").unwrap();
    assert!(found[0].spec.dims.get("L1").is_some());
}

#[test]
fn terminals_beside_metal_on_the_ends_stop_at_the_end() {
    // FP-FAM-7.14
    let g = made(&built_in("MO-340-CA"), Pick::Max);
    let end = g.package.body.x / 2.0;
    assert!(bounds(&g, "pin_1")[0][0] > -end - 0.02);
}

#[test]
fn leads_curled_in_beside_a_corner_do_not_meet() {
    // FP-BODY-2.10
    for (id, last) in [("MS-018-AB", 4), ("MO-087-AA", 4), ("MS-016-AC", 2)] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = made(&built_in(id), pick);
            // The curls of the last lead of the top row and of the first one on the left, below
            // the wide part of both.
            let curl = |n: usize| {
                let name = format!("pin_{n}");
                let own = (g.model.solids.iter()).filter(move |s| s.name == name);
                own.flat_map(|s| &s.vertices).filter(|v| v[2] < 0.9)
            };
            let side = curl(last).map(|v| v[0]).fold(f64::INFINITY, f64::min);
            let end = curl(last + 1)
                .map(|v| v[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let apart = side - end;
            assert!(apart > 0.04, "{id} {pick:?}: {apart}");
        }
    }
}

#[test]
fn soj_and_carriers_of_registrations_follow_their_tables() {
    // FP-OUT-1.3
    for (id, pins, span, body, high) in [
        ("MO-088-AA", 14, 8.66, 7.52, 3.30),
        ("MO-091-AA", 20, 9.78, 8.89, 3.51),
        ("MO-105-AA", 20, 8.51, 7.49, 1.78),
        ("MO-124-BA", 70, 13.71, 12.70, 3.50),
        ("MO-199-AK", 66, 11.15, 10.15, 1.80),
        ("MO-087-AC", 52, 20.07, 19.05, 4.37),
        ("MO-047-AH", 124, 42.93, 42.01, 4.64),
        ("MO-041-AC", 18, 7.43, 7.43, 2.29),
        ("MS-014-AJ", 96, 26.49, 26.49, 1.78),
    ] {
        let g = made(&built_in(id), Pick::Nom);
        assert_eq!(g.package.leads().count(), pins, "{id}");
        let own = &g.package.body;
        assert!((own.x - body).abs() < 0.02, "{id}: body {}", own.x);
        assert!((own.z1 - high).abs() < 0.02, "{id}: height {}", own.z1);
        let leads = (g.model.solids.iter()).filter(|s| s.name.starts_with("pin_"));
        let sides = leads.flat_map(|s| &s.vertices).map(|v| v[0]);
        let out = 2.0 * sides.fold(0.0, f64::max);
        assert!((out - span).abs() < 0.05, "{id}: span {out}");
    }
    // The frame stands out around the body that is molded on it.
    let g = made(&built_in("MO-263-VBBD"), Pick::Nom);
    let frame = bounds(&g, "pin_1");
    assert!(frame[0][0] < -1.99 && g.package.leads().count() == 24);
}

/// Every land of an own pad and the metal over it, by number, as distances from the nearest edges.
fn from_edges(spec: &Spec) -> Vec<(String, [f64; 2])> {
    let g = made(spec, Pick::Nom);
    let body = [g.package.body.x, g.package.body.y];
    (g.footprint.lands.iter())
        .map(|l| {
            let b = l.bounds();
            let gap = |k: usize| (body[k] / 2.0 - b[1][k]).min(body[k] / 2.0 + b[0][k]);
            (l.number.clone(), [gap(0), gap(1)])
        })
        .collect()
}

#[test]
fn own_pads_of_an_outline_follow_the_edges_of_its_body() {
    // FP-OUT-1.9
    for (id, e) in [
        ("TO-276-AA", 10.4),
        ("TO-276-AB", 15.7),
        ("TO-276-AC", 17.9),
        ("MO-364-A", 6.3),
        ("MO-364-B", 5.8),
    ] {
        let usual = built_in(id);
        let mut other = usual.clone();
        other.dims.set("E", Dim::basic(e));
        for ((number, a), (_, b)) in from_edges(&usual).iter().zip(from_edges(&other)) {
            assert!((a[0] - b[0]).abs() < 2e-3, "{id} {number}: {a:?} {b:?}");
            assert!((a[1] - b[1]).abs() < 2e-3, "{id} {number}: {a:?} {b:?}");
        }
        // The metal is where the land is.
        let g = made(&other, Pick::Nom);
        for l in &g.footprint.lands {
            let [lo, hi] = bounds(&g, &format!("pin_{}", l.number));
            let b = l.bounds();
            assert!(lo[0] > b[0][0] - 0.01 && hi[0] < b[1][0] + 0.01, "{id}");
        }
    }
    // Under another symbol of the datasheet too.
    let text = "jedec = 'TO-276-AA'\naliases = { E = 'A_len' }\ndims = { A_len = 10.4 }";
    let named = Spec::from_toml(text).unwrap();
    let mut plain = built_in("TO-276-AA");
    plain.dims.set("E", Dim::basic(10.4));
    assert_eq!(
        made(&named, Pick::Nom).footprint.lands,
        made(&plain, Pick::Nom).footprint.lands
    );
    // The second row and the corners of a quad, on a body that is 0.1 mm larger.
    let mut quad = built_in("MO-247-AVLLB");
    let before = from_edges(&quad);
    for row in ["D", "E"] {
        quad.dims.set(row, Dim::basic(7.1));
    }
    for ((number, a), (_, b)) in before.iter().zip(from_edges(&quad)) {
        let same = [0, 1].map(|k| (a[k] - b[k]).abs() < 2e-3);
        let corner = number.starts_with('D');
        let ok = if corner {
            same == [true; 2]
        } else {
            same[0] || same[1]
        };
        assert!(ok || number == "EP", "{number}: {a:?} {b:?}");
    }
}

#[test]
fn a_body_too_small_for_the_own_pads_of_its_outline_is_refused() {
    // FP-VAL-4.13
    for (id, row, size) in [
        ("TO-276-AB", "E", 4.0),
        ("TO-276-AA", "E", 9.0),
        ("TO-276-AC", "D", 9.0),
        ("MO-364-A", "E", 4.6),
        ("MO-364-B", "D", 7.0),
        ("MO-247-AVLLB", "E", 6.4),
    ] {
        let mut spec = built_in(id);
        spec.dims.set(row, Dim::basic(size));
        let error = generate(&spec, Pick::Nom, &BTreeMap::new()).expect_err(id);
        assert_eq!(
            error.at().as_deref(),
            Some(&*format!("dims.{row}")),
            "{id}: {error}"
        );
    }
}
