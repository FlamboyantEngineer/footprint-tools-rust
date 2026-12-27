//! Reels with loaded tape, of synthetic packages on a synthetic 8 mm tape.

use std::collections::{BTreeSet, HashMap};

use ecad_model::Side;
use ecad_model::board::Model3d;
use ecad_model::geometry::Point;
use footprint_tools::Pick;
use footprint_tools::carrier::{
    Colors, Details, FILM, FIRST_CONTACT, Feed, Film, Group, Holes, Loaded, Molding, PACKAGE,
    Package, Presentation, REEL, Reel, Row, Sample, TAPE, Tape, Winding, build_reel,
};
use footprint_tools::component::{
    Appearance, Component, Drawing, EcadModel, Finish, Marking, ModelData, NamedMesh, Nm3, Pinout,
    Placement, Rule, Selection, SourceMesh, Subject, Visibility, build, from_ecad, glb, mark,
    meshes,
};

#[allow(dead_code, reason = "shared with the tests of `component`")]
#[path = "../component/fixture.rs"]
mod fixture;

use fixture::{chip, made, mini4};

type P = [f64; 3];

const MINI: Nm3 = [3_300_000, 1_800_000, 1_050_000];
const INK: Finish = Finish {
    slot: 5,
    color: [0.9, 0.9, 0.8, 1.0],
};

fn reel(diameter: i64, quantity: u32) -> Reel {
    Reel {
        flange: diameter * 1_000_000,
        hub: 60_000_000,
        quantity,
        leader: 400_000_000,
        trailer: 300_000_000,
        winding: Winding::Estimated,
        details: Details::Illustration,
    }
}

fn tape(cavity: Nm3) -> Tape {
    Tape {
        width: 8_000_000,
        gauge: 300_000,
        first_pocket: Point::new(2_000_000, 2_750_000),
        pocket_pitch: 4_000_000,
        cavity,
        cavity_tolerance: [50_000; 3],
        holes: Holes {
            row: Row::Upper,
            edge: 1_750_000,
            first: 0,
            pitch: 4_000_000,
            diameter: 1_500_000,
        },
        feed: Feed::PositiveX,
        film: None,
    }
}

fn film(width: i64) -> Film {
    Film {
        width,
        thickness: 50_000,
    }
}

type Change = fn(&mut Tape);

fn top(rotation: f64) -> Presentation {
    Presentation {
        up: Side::Top,
        rotation,
    }
}

/// A drawn component with the bounds of its largest version.
struct Case {
    component: Component,
    envelope: [Nm3; 2],
    marking: Marking,
}

impl Case {
    fn new(d: &Drawing) -> Self {
        let g = made(d);
        let largest = build(d, &Selection::Pick(Pick::Max)).expect("the largest");
        let glyph = [31, 17, 17, 17, 17, 17, 31];
        Self {
            marking: mark(&g, &[glyph; 2], None, INK).expect("a marking"),
            envelope: largest.bounds(),
            component: g.into(),
        }
    }

    fn package<'a>(&'a self, appearance: &'a Appearance) -> Package<'a> {
        Package {
            component: &self.component,
            appearance,
            marking: Some(&self.marking),
            envelope: self.envelope,
            polarized: true,
        }
    }

    fn load(&self, r: &Reel, t: &Tape, p: &Presentation, pockets: u32) -> Loaded {
        let look = Appearance::default();
        let made = build_reel(r, t, &self.package(&look), p, &Sample::new(pockets));
        made.unwrap_or_else(|e| panic!("{e}"))
    }

    #[track_caller]
    fn refused(&self, r: &Reel, t: &Tape, p: &Presentation, s: &Sample) -> (Rule, Subject) {
        let look = Appearance::default();
        let made = build_reel(r, t, &self.package(&look), p, s);
        let e = made.map(|l| l.pockets.len()).expect_err("refused");
        (e.rule, e.subject)
    }
}

fn mesh<'a>(l: &'a Loaded, name: &str) -> &'a NamedMesh {
    let mut all = l.groups.iter().flat_map(|(_, m)| m);
    all.find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no mesh {name}"))
}

fn group(l: &Loaded, wanted: Group) -> &[NamedMesh] {
    let found = l.groups.iter().find(|(g, _)| *g == wanted);
    &found.unwrap_or_else(|| panic!("no {wanted:?}")).1
}

/// Bounding box of the triangles themselves.
fn span(meshes: &[NamedMesh]) -> [P; 2] {
    let mut out = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in meshes.iter().flat_map(|m| &m.mesh.positions) {
        for k in 0..3 {
            out[0][k] = out[0][k].min(f64::from(p[k]));
            out[1][k] = out[1][k].max(f64::from(p[k]));
        }
    }
    out
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4, "{a} is not {b}");
}

/// The volume inside meshes that together have no open edge.
#[track_caller]
fn enclosed(meshes: &[&NamedMesh]) -> f64 {
    let mut edges: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
    let mut volume = 0.0;
    for m in meshes {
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
    }
    // A long edge may face several short ones on the same line along X: there what one side
    // covers has to be covered by the other.
    let mut lines: HashMap<[u32; 3], i32> = HashMap::new();
    for ([a, b], n) in edges.into_iter().filter(|(_, n)| *n > 0) {
        assert_eq!((a[1], a[2]), (b[1], b[2]), "an open edge");
        *lines.entry(a).or_default() += n;
        *lines.entry(b).or_default() -= n;
    }
    assert!(lines.values().all(|n| *n == 0), "an open edge");
    volume / 6.0
}

/// Heights at which a vertical line meets horizontal faces.
fn hits(meshes: &[NamedMesh], x: f64, y: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for m in meshes {
        for t in m.mesh.indices.chunks(3) {
            let p = [0, 1, 2].map(|k| m.mesh.positions[t[k] as usize].map(f64::from));
            if (p[0][2] - p[1][2]).abs() > 1e-9 || (p[0][2] - p[2][2]).abs() > 1e-9 {
                continue;
            }
            let side = |a: P, b: P| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let s = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
            if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) {
                out.push((p[0][2] * 1e4).round() / 1e4);
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

#[test]
fn packages_sit_where_the_drawing_has_them() {
    // Drawing, reel, parts, rotation, cavity, X and Y of pin 1 in pocket 0, and of the package.
    let passive = [1_100_000, 2_200_000, 800_000];
    let polarized = [2_200_000, 1_100_000, 800_000];
    let turned = [1_800_000, 3_300_000, 1_050_000];
    let cases = [
        (mini4(), 180, 1000, 0.0, MINI, [0.70, 3.25], [3.0, 1.5]),
        (mini4(), 180, 1000, 180.0, MINI, [3.30, 2.25], [3.0, 1.5]),
        (mini4(), 330, 5000, 90.0, turned, [1.50, 1.45], [1.5, 3.0]),
        (
            chip("Passive"),
            330,
            5000,
            270.0,
            passive,
            [2.0, 3.5],
            [0.8, 1.9],
        ),
        (
            chip("Polarized"),
            180,
            1000,
            0.0,
            polarized,
            [1.25, 2.75],
            [1.9, 0.8],
        ),
    ];
    for (d, diameter, quantity, rotation, cavity, pin, size) in cases {
        let case = Case::new(&d);
        let (r, t) = (reel(diameter, quantity), tape(cavity));
        let sample = Sample::readable(&r, &t);
        let (count, length) = if diameter == 180 {
            (34, 140)
        } else {
            (62, 252)
        };
        assert_eq!(sample, Sample::new(count));
        let l = case.load(&r, &t, &top(rotation), sample.pockets);
        assert_eq!(l.strip[1] - l.strip[0], length * 1_000_000);
        assert_eq!(l.pockets.len(), count as usize);
        let depth = cavity[2] as f64 / 1e6;
        for (i, pocket) in (0..count).zip(&l.pockets) {
            let along = 4.0 * f64::from(i);
            let center = Point::from_mm(2.0 + along, 2.75);
            assert_eq!(pocket.center, center);
            assert_eq!(pocket.first_contact, Point::from_mm(pin[0] + along, pin[1]));
            let package = group(&l, Group::Package(i));
            // The seated feature of contact 1 is around it, on the floor.
            let seated = &package[1];
            assert_eq!(seated.contact.as_deref(), Some("1"));
            let [lo, hi] = seated.bounds;
            close(lo[0].midpoint(hi[0]), pin[0] + along);
            close(lo[1].midpoint(hi[1]), pin[1]);
            close(lo[2], -depth);
            let [lo, hi] = span(package);
            for k in 0..2 {
                close(hi[k] - lo[k], size[k]);
            }
            close(lo[0].midpoint(hi[0]), 2.0 + along);
            close(lo[1].midpoint(hi[1]), 2.75);
            close(lo[2], -depth);
            assert!(hi[2] < 0.0);
        }
        // Flanges, hub and tape have the drawing's sizes.
        let [lo, hi] = span(group(&l, Group::Reel));
        close(hi[0] - lo[0], diameter as f64);
        close(hi[2] - lo[2], diameter as f64);
        let [lo, hi] = mesh(&l, "tape-web").bounds;
        close(hi[1] - lo[1], 8.0);
        close(hi[2] - lo[2], 0.3);
        let all = span(&l.view().meshes);
        for k in 0..3 {
            close(all[0][k], l.bounds[0][k]);
            close(all[1][k], l.bounds[1][k]);
        }
        assert!(l.estimated && l.illustrated);
    }
}

#[test]
fn a_placed_package_is_the_same_mesh_turned() {
    let case = Case::new(&mini4());
    let before = case.component.clone();
    let look = Appearance::default();
    let turned = [1_800_000, 3_300_000, 1_050_000];
    let l = case.load(&reel(330, 5000), &tape(turned), &top(90.0), 62);
    assert_eq!(case.component, before);
    let own = meshes(&case.component, &look, Visibility::default()).expect("visible");
    let own = own.with(&case.marking).meshes;
    for i in [0_u32, 61] {
        let placed = group(&l, Group::Package(i));
        assert_eq!(placed.len(), own.len());
        for (a, b) in own.iter().zip(placed) {
            assert_eq!(b.name, format!("pocket-{i}-{}", a.name));
            assert_eq!((a.role, &a.contact), (b.role, &b.contact));
            assert_eq!(a.mesh.indices, b.mesh.indices);
            for (p, q) in a.mesh.positions.iter().zip(&b.mesh.positions) {
                let [p, q] = [p, q].map(|p| p.map(f64::from));
                close(q[0], 2.0 + 4.0 * f64::from(i) - p[1]);
                close(q[1], 2.75 + p[0]);
                close(q[2], p[2] - 1.05);
            }
            for (n, m) in a.mesh.normals.iter().zip(&b.mesh.normals) {
                let [n, m] = [n, m].map(|n| n.map(f64::from));
                close(m[0], -n[1]);
                close(m[1], n[0]);
                close(m[2], n[2]);
            }
        }
    }
}

#[test]
fn bottom_up_on_a_reversed_tape_with_holes_below() {
    let case = Case::new(&mini4());
    let mut t = tape(MINI);
    t.feed = Feed::NegativeX;
    t.first_pocket = Point::new(1_000_000, 5_250_000);
    t.holes.row = Row::Lower;
    t.holes.pitch = 2_000_000;
    let up = Presentation {
        up: Side::Bottom,
        rotation: 0.0,
    };
    let l = case.load(&reel(180, 1000), &t, &up, 34);
    assert_eq!(l.pockets[1].center, Point::new(-3_000_000, 5_250_000));
    assert_eq!(
        l.pockets[1].first_contact,
        Point::new(-4_300_000, 4_750_000)
    );
    let foot = mesh(&l, "pocket-1-pin-1-foot");
    close(foot.bounds[0][0].midpoint(foot.bounds[1][0]), -4.3);
    close(foot.bounds[0][1].midpoint(foot.bounds[1][1]), 4.75);
    // It lies on its top, 0.85 mm below the seating plane, and the ink under it is left out.
    close(foot.bounds[1][2], -0.2);
    close(mesh(&l, "pocket-1-body").bounds[0][2], -1.05);
    assert_eq!(group(&l, Group::Package(1)).len(), 13);
    // Holes at Y = 1.75, and the roll on the left.
    let holes = mesh(&l, "tape-sprockets").bounds;
    close(holes[0][1], 1.0);
    close(holes[1][1], 2.5);
    let r = span(group(&l, Group::Reel));
    close(r[0][0].midpoint(r[1][0]), l.strip[0] as f64 / 1e6);
    assert_eq!(t.feed.travel(), Feed::PositiveX);
}

#[test]
fn holes_go_through_and_pockets_have_floors() {
    let case = Case::new(&mini4());
    let l = case.load(&reel(180, 1000), &tape(MINI), &top(0.0), 34);
    let parts = &group(&l, Group::Tape)[..4];
    for i in 0..34 {
        let x = 4.0 * f64::from(i);
        assert_eq!(hits(parts, x, 6.25).len(), 0);
        assert_eq!(hits(parts, x + 0.74, 6.25).len(), 0);
        assert_eq!(hits(parts, x + 0.76, 6.25), [-0.3, 0.0]);
        assert_eq!(hits(parts, x + 2.0, 2.75), [-1.35, -1.05]);
        // Just inside and outside the cavity's wall.
        assert_eq!(hits(parts, x + 2.0 + 1.64, 2.75), [-1.35, -1.05]);
        assert_eq!(hits(parts, x + 2.0 + 1.95, 2.75), [-0.3, 0.0]);
    }
}

#[test]
fn tape_and_reel_are_closed_solids_facing_out() {
    let case = Case::new(&mini4());
    let measured = Molding {
        bore: 15_000_000,
        keys: 0,
        clearance: 700_000,
        thickness: 2_000_000,
        rim: 500_000,
        rib: 300_000,
        windows: 6,
        window: 40.0,
    };
    let plain = Molding {
        windows: 0,
        ..measured
    };
    for (diameter, details) in [
        (180, Details::Illustration),
        (330, Details::Illustration),
        (180, Details::Given(measured)),
        (180, Details::Given(plain)),
    ] {
        let mut r = reel(diameter, 1000);
        r.details = details;
        let l = case.load(&r, &tape(MINI), &top(0.0), 34);
        let all: Vec<&NamedMesh> = group(&l, Group::Reel).iter().collect();
        assert!(enclosed(&all) > 0.0);
        let strip: Vec<&NamedMesh> = group(&l, Group::Tape).iter().collect();
        // Web without 35 holes, and per pocket a box of 0.28 mm walls below it instead.
        let hole = 16.0 * 0.75_f64.powi(2) * (std::f64::consts::TAU / 32.0).sin();
        let (outer, inner) = (3.86 * 2.36, 3.3 * 1.8);
        let pocket = outer * 1.05 - inner * 1.05;
        close(
            enclosed(&strip[..4]) / 100.0,
            (0.3 * (140.0 * 8.0 - 35.0 * hole) + 34.0 * pocket) / 100.0,
        );
        assert!(enclosed(&strip[4..]) > 0.0);
        for m in l.groups.iter().flat_map(|(_, m)| m) {
            for t in m.mesh.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| m.mesh.positions[t[k] as usize]);
                let (u, v) = (
                    [0, 1, 2].map(|k| b[k] - a[k]),
                    [0, 1, 2].map(|k| c[k] - a[k]),
                );
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                for i in t {
                    let given = m.mesh.normals[*i as usize];
                    assert!(
                        (0..3).map(|k| n[k] * given[k]).sum::<f32>() > 0.0,
                        "{}",
                        m.name
                    );
                }
            }
        }
    }
}

#[test]
fn the_winding_fits_the_tape_that_is_left() {
    let case = Case::new(&mini4());
    let l = case.load(&reel(180, 1000), &tape(MINI), &top(0.0), 34);
    // 1000 × 4 + 300 - 140 mm of tape, 1.35 mm deep, around a hub of 60 mm.
    let radius = (900.0 + 4160.0 * 1.35 / std::f64::consts::PI).sqrt();
    close(l.winding as f64 / 1e6, 2.0 * radius);
    let [lo, hi] = mesh(&l, "winding-roll").bounds;
    close(hi[0] - lo[0], 2.0 * radius);
    // The strip lies on top of it, and the bend starts where the strip ends.
    close(hi[2], -1.35);
    let bend = mesh(&l, "tape-return").bounds;
    close(bend[0][0], l.strip[1] as f64 / 1e6);
    close(bend[1][2], 0.0);

    let mut r = reel(180, 1000);
    r.winding = Winding::Diameter(100_000_000);
    let l = case.load(&r, &tape(MINI), &top(0.0), 34);
    assert_eq!((l.winding, l.estimated), (100_000_000, false));
}

#[test]
fn colours_change_alone_and_reach_the_glb() {
    let case = Case::new(&mini4());
    let mut t = tape(MINI);
    t.film = Some(film(5_400_000));
    let original = case.load(&reel(180, 1000), &t, &top(0.0), 5);
    let mut l = original.clone();
    let colors = Colors {
        reel: [240, 110, 20],
        ..Colors::default()
    };
    assert_eq!(Colors::default().reel, [0x3E, 0xB2, 0xF2]);
    assert_eq!(Colors::default().tape, [0x44, 0x4E, 0x5A]);
    l.set_colors(colors);
    let (a, b) = (original.view().meshes, l.view().meshes);
    for ((a, b), (kind, _)) in a
        .iter()
        .zip(&b)
        .zip((l.groups.iter()).flat_map(|(g, m)| m.iter().map(move |m| (*g, m))))
    {
        let (slot, ink) = (b.finish.slot, b.name.ends_with("-marking"));
        assert_eq!((&a.mesh, &a.name, a.finish.slot), (&b.mesh, &b.name, slot));
        assert_eq!(a.finish == b.finish, slot != REEL);
        let expected = match kind {
            Group::Reel => REEL,
            Group::Winding | Group::Tape => TAPE,
            Group::Film => FILM,
            Group::Package(_) if b.contact.as_deref() == Some("1") => FIRST_CONTACT,
            Group::Package(_) if ink => PACKAGE + INK.slot,
            Group::Package(_) if b.contact.is_none() => PACKAGE,
            Group::Package(_) => PACKAGE + 1,
        };
        assert_eq!(slot, expected, "{}", b.name);
    }
    l.set_colors(Colors::default());
    assert_eq!(l, original);

    let file = glb(&original.view(), "reel");
    let length = u32::from_le_bytes(file[12..16].try_into().expect("a word")) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&file[20..20 + length]).expect("JSON");
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    for (slot, rgb) in [(REEL, [0x3E, 0xB2, 0xF2]), (TAPE, [0x44, 0x4E, 0x5A])] {
        let name = format!("slot_{slot}");
        let all = doc["materials"].as_array().expect("materials");
        let mut found = all.iter().filter(|m| m["name"] == name.as_str());
        let one = &found.next().expect("a material")["pbrMetallicRoughness"]["baseColorFactor"];
        assert!(found.next().is_none());
        for (k, v) in rgb.into_iter().enumerate() {
            assert!((one[k].as_f64().expect("a number") - linear(v)).abs() < 1e-5);
        }
    }
    let nodes = doc["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), 1 + a.len());
    assert!(nodes[1..].iter().all(|n| n.get("scale").is_none()));
}

#[test]
fn an_ecad_model_loads_like_a_drawn_one() {
    let d = mini4();
    let case = Case::new(&d);
    let drawn = meshes(
        &case.component,
        &Appearance::default(),
        Visibility::default(),
    );
    let parts: Vec<SourceMesh> = (drawn.expect("visible").meshes.iter())
        .map(|m| SourceMesh {
            id: m.name.clone(),
            positions: (m.mesh.positions.iter())
                .map(|p| p.map(f64::from))
                .collect(),
            indices: m.mesh.indices.clone(),
            ..SourceMesh::default()
        })
        .collect();
    let entry = Model3d::from_path("part.step");
    let model = EcadModel {
        entry: &entry,
        data: ModelData::Meshes(&parts),
    };
    let pinout = Pinout {
        contacts: d.contacts.clone(),
        first_contact: d.first_contact,
        through: BTreeSet::new(),
        holes: Vec::new(),
        bindings: Vec::new(),
    };
    let place = |p: &Placement| from_ecad(&[model], &pinout, p).expect("placed");
    let load = |component: &Component, polarized| {
        let look = Appearance::default();
        let package = Package {
            component,
            appearance: &look,
            marking: None,
            envelope: case.envelope,
            polarized,
        };
        build_reel(
            &reel(180, 1000),
            &tape(MINI),
            &package,
            &top(180.0),
            &Sample::new(5),
        )
    };
    let placed = place(&Placement::Given).into();
    let (a, b) = (load(&case.component, true), load(&placed, true));
    let (a, b) = (a.expect("drawn"), b.expect("supplied"));
    assert_eq!(a.pockets.len(), b.pockets.len());
    for (i, (p, q)) in (0..).zip(a.pockets.iter().zip(&b.pockets)) {
        assert_eq!(p.first_contact, q.first_contact);
        let [p, q] = [&a, &b].map(|l| span(group(l, Group::Package(i))));
        for k in 0..3 {
            close(p[0][k], q[0][k]);
            close(p[1][k], q[1][k]);
        }
    }
    let first = |l: &Loaded| {
        let all = group(l, Group::Package(0)).iter();
        all.filter(|m| m.finish.slot == FIRST_CONTACT).count()
    };
    assert!(first(&a) == 3 && first(&b) > 0);

    // Fitted without knowing which end pin 1 is on, it cannot go on a tape.
    let either = place(&Placement::Inferred {
        turn: None,
        polarized: false,
    });
    let either = either.into();
    let refused = load(&either, true).expect_err("refused");
    assert_eq!(refused.rule, Rule::Ambiguous);
    // But for a part that has no pin 1 to look for, which then shows none.
    let load = load(&either, false).expect("either way will do");
    assert_eq!((load.pockets.len(), first(&load)), (a.pockets.len(), 0));
}

#[test]
fn unclear_or_impossible_loads_are_refused() {
    let case = Case::new(&mini4());
    let (r, t, s) = (reel(180, 1000), tape(MINI), Sample::new(34));
    for p in [top(f64::NAN), top(f64::INFINITY)] {
        let expected = (Rule::Range, Subject::Package);
        assert_eq!(case.refused(&r, &t, &p, &s), expected);
    }
    // The largest package is 3.02 mm long: across the pocket, or 45° in it, it does not fit.
    let fit = (Rule::Fit, Subject::Package);
    for p in [top(90.0), top(45.0)] {
        assert_eq!(case.refused(&r, &t, &p, &s), fit);
    }
    let mut tight = t.clone();
    tight.cavity[2] = 939_999;
    assert_eq!(case.refused(&r, &tight, &top(0.0), &s), fit);
    tight.cavity[2] = 940_000;
    case.load(&r, &tight, &top(0.0), 34);

    let tapes: [(Change, Rule); 16] = [
        (|t| t.width = 0, Rule::Range),
        (|t| t.gauge = -1, Rule::Range),
        (|t| t.pocket_pitch = i64::MAX, Rule::Range),
        (|t| t.cavity[1] = i64::MIN, Rule::Range),
        (|t| t.holes.first = i64::MIN, Rule::Range),
        (|t| t.first_pocket.x = i64::MAX, Rule::Range),
        (|t| t.cavity_tolerance[0] = -1, Rule::Range),
        (|t| t.cavity_tolerance[0] = 3_300_000, Rule::Layout),
        (|t| t.holes.edge = 750_000, Rule::Layout),
        (|t| t.holes.edge = 7_300_000, Rule::Layout),
        (|t| t.holes.pitch = 1_500_000, Rule::Layout),
        (|t| t.pocket_pitch = 3_350_000, Rule::Layout),
        (|t| t.first_pocket.y = 900_000, Rule::Layout),
        (|t| t.first_pocket.y = 4_600_000, Rule::Layout),
        (|t| t.film = Some(film(5_600_000)), Rule::Layout),
        (|t| t.film = Some(film(1_000_000)), Rule::Layout),
    ];
    for (i, (change, rule)) in tapes.into_iter().enumerate() {
        let mut t = t.clone();
        change(&mut t);
        let got = case.refused(&r, &t, &top(0.0), &Sample::new(4));
        assert_eq!(got, (rule, Subject::Tape), "tape {i}");
    }
    let molding = |change: fn(&mut Molding)| {
        let mut m = Molding::illustration(180_000_000, 60_000_000);
        change(&mut m);
        Details::Given(m)
    };
    let reels = [
        (
            Reel {
                flange: 0,
                ..r.clone()
            },
            Rule::Range,
        ),
        (
            Reel {
                hub: -1,
                ..r.clone()
            },
            Rule::Range,
        ),
        (
            Reel {
                trailer: -1,
                ..r.clone()
            },
            Rule::Range,
        ),
        (
            Reel {
                quantity: 0,
                ..r.clone()
            },
            Rule::Count,
        ),
        (
            Reel {
                flange: 60_000_000,
                ..r.clone()
            },
            Rule::Layout,
        ),
        // Too much tape for the flanges, a hub too small for its depth, and all of it pulled out.
        (
            Reel {
                quantity: 10_000,
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                hub: 2_600_000,
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                quantity: 34,
                trailer: 0,
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                winding: Winding::Diameter(60_000_000),
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                winding: Winding::Diameter(i64::MAX),
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                details: molding(|m| m.bore = 20_000_000),
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                details: molding(|m| m.window = 90.0),
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                details: molding(|m| m.window = f64::NAN),
                ..r.clone()
            },
            Rule::Layout,
        ),
        (
            Reel {
                details: molding(|m| m.windows = 9),
                ..r.clone()
            },
            Rule::Count,
        ),
        (
            Reel {
                details: molding(|m| m.rib = 0),
                ..r
            },
            Rule::Range,
        ),
    ];
    for (r, rule) in reels {
        let got = case.refused(&r, &t, &top(0.0), &s);
        assert_eq!(got, (rule, Subject::Reel), "{r:?}");
    }
}

#[test]
fn the_sample_is_bounded_before_it_is_drawn() {
    let case = Case::new(&mini4());
    let (r, t) = (reel(330, 5000), tape(MINI));
    let count = |s: &Sample, t: &Tape| case.refused(&r, t, &top(0.0), s);
    let counted = (Rule::Count, Subject::Tape);
    assert_eq!(case.load(&r, &t, &top(0.0), 80).pockets.len(), 80);
    assert_eq!(count(&Sample::new(0), &t), counted);
    assert_eq!(count(&Sample::new(81), &t), counted);
    let more = Sample {
        max_pockets: 120,
        ..Sample::new(120)
    };
    let look = Appearance::default();
    let l = build_reel(&r, &t, &case.package(&look), &top(0.0), &more).expect("allowed");
    assert_eq!(l.pockets.len(), 120);
    let huge = Sample {
        pockets: u32::MAX,
        max_pockets: u32::MAX,
        max_holes: u32::MAX,
    };
    assert_eq!(count(&huge, &t), counted);
    // Exactly as many holes as allowed, then one less.
    let mut fine = t.clone();
    fine.holes.pitch = 2_000_000;
    let holes = |max_holes| Sample {
        max_holes,
        ..Sample::new(60)
    };
    let l = build_reel(&r, &fine, &case.package(&look), &top(0.0), &holes(121));
    let l = l.expect("allowed");
    assert_eq!(l.strip[1] - l.strip[0], 121 * 2_000_000);
    assert_eq!(count(&holes(120), &fine), counted);
    // Never more parts than there are on the reel.
    let few = reel(180, 3);
    assert_eq!(Sample::readable(&few, &t), Sample::new(3));
    assert_eq!(case.refused(&few, &t, &top(0.0), &Sample::new(4)), counted);

    // An envelope smaller than the package is a mistake, not a tight fit.
    let mut wrong = Case::new(&mini4());
    wrong.envelope[1][0] -= 40_000;
    let got = wrong.refused(&r, &t, &top(0.0), &Sample::new(4));
    assert_eq!(got, (Rule::Limits, Subject::Package));
}
