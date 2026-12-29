//! The contacts inside sockets for pin headers.

use std::collections::BTreeMap;

use footprint_tools::elements::{self, Kind};
use footprint_tools::solid::{P3, Solid};
use footprint_tools::spec::{Contact, Inside};
use footprint_tools::{Dim, Generated, Pick, Spec, ecad, generate, lookup};

const SOCKETS: [&str; 9] = [
    "PinSocket_1x06_P2.54mm_Vertical",
    "PinSocket_2x05_P2.54mm_Vertical",
    "PinSocket_2x05_P2.00mm_Vertical",
    "PinSocket_2x05_P1.27mm_Vertical",
    "PinSocket_1x04_P1.00mm_Vertical",
    "PinSocket_1x06_P2.54mm_Horizontal",
    "PinSocket_2x05_P2.54mm_Horizontal",
    "PinSocket_2x05_P2.54mm_Vertical_SMD",
    "PinSocket_1x01_P2.54mm_Vertical",
];

fn spec(name: &str) -> Spec {
    let found = lookup::find(name).unwrap_or_else(|e| panic!("{name}: {e}"));
    let first = found.into_iter().next();
    first.unwrap_or_else(|| panic!("{name} is not known")).spec
}

fn make(spec: &Spec, pick: Pick) -> Generated {
    generate(spec, pick, &BTreeMap::new()).expect("generates")
}

const CONTACTS: [Contact; 2] = [Contact::Fork, Contact::Simplified];

fn with(name: &str, contact: Contact) -> Spec {
    Spec {
        inside: Some(Inside {
            contact,
            ..Inside::default()
        }),
        ..spec(name)
    }
}

fn detailed(name: &str) -> Generated {
    make(&spec(name).for_analysis(), Pick::Nom)
}

fn triangles(s: &Solid) -> usize {
    (0..s.faces.len()).map(|i| s.face_triangles(i).len()).sum()
}

/// Whether a point is in a closed solid: a ray from it leaves one time more than it enters.
fn holds(s: &Solid, p: P3) -> bool {
    let way = [0.2137, 0.5311, 0.8197];
    let minus = |a: P3, b: P3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: P3, b: P3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let (lo, hi) = s.bounds();
    if (0..3).any(|k| p[k] < lo[k] || p[k] > hi[k]) {
        return false;
    }
    let triangles = (0..s.faces.len()).flat_map(|i| s.face_triangles(i));
    let crossed = triangles.filter(|t| {
        let [a, b, c] = t.map(|i| s.vertices[i as usize]);
        let (e, f) = (minus(b, a), minus(c, a));
        let h = cross(way, f);
        let det = dot(e, h);
        let from = minus(p, a);
        let u = dot(from, h) / det;
        let q = cross(from, e);
        let v = dot(way, q) / det;
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dot(f, q) / det > 0.0
    });
    crossed.count() % 2 == 1
}

/// Points all over a box, none of them on a plane that a part may have.
fn points((lo, hi): (P3, P3)) -> impl Iterator<Item = P3> {
    (1..400).map(move |i| {
        let share = [0.754_877_666, 0.569_840_291, 0.430_159_709];
        [0, 1, 2].map(|k| lo[k] + (f64::from(i) * share[k]).fract() * (hi[k] - lo[k]))
    })
}

fn pins(g: &Generated) -> Vec<&Solid> {
    let all = g.model.solids.iter();
    all.filter(|s| s.name.starts_with("pin_")).collect()
}

/// FP-BODY-7.24, FP-BODY-7.26: each contact is one closed solid from its tail to the tips of its fork, which touches no
/// other, and nothing shares space with the housing.
#[test]
fn a_socket_has_a_fork_on_each_pin() {
    let kinds = [(Contact::Fork, 15), (Contact::Simplified, 7)];
    let all = SOCKETS.iter().flat_map(|n| kinds.map(|k| (*n, k)));
    for (name, (contact, more)) in all {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let plain = make(&spec(name), pick);
            let with = make(&with(name, contact), pick);
            assert_eq!(plain.footprint, with.footprint, "{name}");
            assert_eq!(plain.notes, with.notes, "{name}");
            let (before, after) = (pins(&plain), pins(&with));
            assert_eq!(before.len(), after.len(), "{name}");
            for (a, b) in before.iter().zip(&after) {
                assert_eq!((&a.name, a.color), (&b.name, b.color));
                assert!(b.faces.len() > a.faces.len() + more, "{name} {}", b.name);
            }
            let body = |g: &Generated| {
                let mut all = g.model.solids.iter().filter(|s| s.name == "body");
                all.next().expect("a housing").clone()
            };
            let (old, new) = (body(&plain), body(&with));
            let same = |a: P3, b: P3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
            assert!(same(old.bounds().0, new.bounds().0) && same(old.bounds().1, new.bounds().1));
            for p in points(new.bounds()) {
                let of = with.model.solids.iter().filter(|s| holds(s, p)).count();
                assert!(of <= 1, "{name} {pick:?}: {p:?} is in {of} solids");
            }
        }
    }
}

/// FP-BODY-7.24, FP-BODY-7.26, FP-ELEM-1.4: every contact and the housing can be meshed.
#[test]
fn the_contacts_are_watertight() {
    for (name, contact) in SOCKETS.iter().flat_map(|n| CONTACTS.map(|c| (*n, c))) {
        let g = make(&with(name, contact), Pick::Nom);
        let all = elements::of(&g);
        let count = |kind| all.iter().filter(|e| e.kind == kind).count();
        assert_eq!(count(Kind::Lead), pins(&g).len(), "{name}");
        assert_eq!(count(Kind::Housing), 1, "{name}");
        for e in &all {
            let (_, triangles) = e.surface();
            let mut edges: BTreeMap<(u32, u32), i32> = BTreeMap::new();
            for t in triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
            assert!(edges.values().all(|n| *n == 0), "{name} {}", e.id);
            assert!(e.volume() > 0.0, "{name} {}", e.id);
        }
    }
}

/// FP-BODY-7.25, FP-BODY-7.26: a header put on the socket until the housings meet has each pin against both tines of
/// one contact, and shares no space with it or with the housing.
#[test]
fn a_header_that_is_plugged_in_touches_the_contacts() {
    let headers = [
        ("1x06_P2.54mm", 8.5),
        ("2x05_P2.54mm", 8.5),
        ("2x05_P2.00mm", 6.0),
        ("2x05_P1.27mm", 4.0),
    ];
    let all = headers.iter().flat_map(|h| CONTACTS.map(|c| (*h, c)));
    for ((size, long), contact) in all {
        let name = format!("PinSocket_{size}_Vertical");
        let socket = make(&with(&name, contact), Pick::Nom);
        let header = make(&spec(&format!("PinHeader_{size}_Vertical")), Pick::Nom);
        let top = |g: &Generated| {
            let body = g.model.solids.iter().find(|s| s.name == "body");
            body.expect("a housing").bounds().1[2]
        };
        let (face, base) = (top(&socket), top(&header));
        assert!(
            (pins(&header)[0].bounds().1[2] - long).abs() < 0.01,
            "{size}"
        );
        for pin in pins(&header) {
            let (lo, hi) = pin.bounds();
            // Upside down, over the socket.
            let turned = |[x, y, z]: P3| [-x, y, face + base - z];
            let inserted = ([lo[0], lo[1], base], hi);
            for p in points(inserted) {
                let hit = socket.model.solids.iter().find(|s| holds(s, turned(p)));
                assert!(hit.is_none(), "{size} {}: {p:?} is in {hit:?}", pin.name);
            }
            let middle = [0, 1].map(|k| f64::midpoint(lo[k], hi[k]));
            let mut touched: Vec<&str> = Vec::new();
            for (y, out) in [(lo[1], -1.0), (hi[1], 1.0)] {
                let against = |z: f64| {
                    let p = turned([middle[0] + 0.003, y + out * 1e-4, z]);
                    pins(&socket).into_iter().find(|s| holds(s, p))
                };
                let steps = 200;
                let depth =
                    |i: i32| base + (hi[2] - base) * (f64::from(i) + 0.5) / f64::from(steps);
                let found: Vec<&Solid> = (0..steps).filter_map(|i| against(depth(i))).collect();
                let area = found.len() as f64 / f64::from(steps) * (hi[2] - base);
                assert!(area > 0.3 * (hi[1] - lo[1]), "{size} {}: {area}", pin.name);
                touched.extend(found.iter().map(|s| s.name.as_str()));
            }
            touched.dedup();
            assert_eq!(touched.len(), 1, "{size} {}: {touched:?}", pin.name);
        }
    }
}

/// FP-BODY-7.24: a pin is one strip of one thickness, from its tail to the tips of its fork, with a flat side
/// that is one face from the chamfer of its tail on.
#[test]
fn a_pin_is_one_flat_strip() {
    let name = "PinSocket_1x06_P2.54mm_Vertical";
    for g in [make(&spec(name), Pick::Nom), detailed(name)] {
        for pin in pins(&g) {
            assert!(
                pin.vertices
                    .iter()
                    .all(|v| (v[0].abs() - 0.21).abs() < 1e-9)
            );
        }
    }
    let g = detailed(name);
    let pin = pins(&g)[0];
    let flat = pin
        .faces
        .iter()
        .filter(|f| pin.face_normal(f)[0].abs() > 0.99);
    assert_eq!(flat.count(), 4);
    let half = |z: f64| {
        let steps = (0..200).map(|i| (f64::from(i) + 0.5) / 100.0);
        let last = steps.filter(|s| holds(pin, [0.0013, 6.35 + s, z]));
        last.fold(0.0, f64::max)
    };
    let (tail, neck, fork) = (half(0.5), half(1.2), half(2.0));
    assert!(
        (tail - 0.32).abs() < 0.02 && (fork - 0.9).abs() < 0.02,
        "{tail} {fork}"
    );
    assert!(tail + 0.1 < neck && neck + 0.1 < fork, "{neck}");
}

/// FP-BODY-7.24: the curves of a fork have few faces.
#[test]
fn a_contact_has_few_triangles() {
    for name in SOCKETS {
        let (plain, with) = (make(&spec(name), Pick::Nom), detailed(name));
        for (a, b) in pins(&plain).into_iter().zip(pins(&with)) {
            let (a, b) = (triangles(a), triangles(b));
            assert!(b <= a + 90, "{name}: {a} and {b}");
        }
    }
}

/// FP-BODY-7.26: a simplified contact has the fewest triangles of a sheet with a slot, and is as large as a
/// fork. The choice is kept in the text of a spec.
#[test]
fn a_simplified_contact_has_the_fewest_triangles() {
    for name in SOCKETS {
        let asked = with(name, Contact::Simplified);
        let text = asked.to_toml().expect("a text");
        assert!(text.contains("contact = \"simplified\""), "{text}");
        assert_eq!(Spec::from_toml(&text).expect("a spec"), asked);
        assert!(
            !with(name, Contact::Fork)
                .to_toml()
                .expect("a text")
                .contains("contact")
        );
        let (plain, fork, simple) = (
            make(&spec(name), Pick::Nom),
            detailed(name),
            make(&asked, Pick::Nom),
        );
        let all = pins(&plain).into_iter().zip(pins(&fork)).zip(pins(&simple));
        for ((a, b), c) in all {
            // Eight corners more on both sides of the sheet, each a triangle there and two on the edge.
            assert_eq!(triangles(c), triangles(a) + 32, "{name}");
            let same = |a: P3, b: P3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
            assert!(same(b.bounds().0, c.bounds().0) && same(b.bounds().1, c.bounds().1));
        }
    }
}

/// FP-BODY-7.26: a package without contacts says so, and stays as it is.
#[test]
fn other_packages_have_no_contact_to_simplify() {
    for name in ["PinHeader_1x06_P2.54mm_Vertical", "MS-012-AA"] {
        let (usual, asked) = (
            detailed(name),
            make(&with(name, Contact::Simplified), Pick::Nom),
        );
        assert_eq!(usual.model, asked.model);
        assert!(
            asked
                .notes
                .iter()
                .any(|n| n.message.contains("contact to simplify")),
            "{:?}",
            asked.notes
        );
    }
}

/// FP-FILE-4.1: the detailed model of a socket goes with the footprint for analysis; a header has none.
#[test]
fn a_socket_has_a_model_for_analysis() {
    let name = "PinSocket_1x06_P2.54mm_Vertical";
    assert!(ecad::analysis_model(&detailed(name)).is_some());
    assert!(ecad::analysis_model(&make(&spec(name).for_rendering(), Pick::Nom)).is_none());
    let header = detailed("PinHeader_1x06_P2.54mm_Vertical");
    assert!(ecad::analysis_model(&header).is_none());
}

/// FP-BODY-7.24: what a socket cannot have is said, and the model stays as it is without.
#[test]
fn a_socket_without_room_for_contacts_gets_a_note() {
    let name = "PinSocket_1x06_P2.54mm_Vertical";
    let plain = make(&spec(name), Pick::Nom);
    let mut low = spec(name);
    low.dims.set("A", Dim::basic(2.5));
    let with = make(&low.for_analysis(), Pick::Nom);
    assert!(
        with.notes
            .iter()
            .any(|n| n.message.contains("no room for its contacts")),
        "{:?}",
        with.notes
    );
    assert_eq!(with.model, make(&low, Pick::Nom).model);
    assert!(ecad::analysis_model(&with).is_none());

    let mut none = spec(name).for_analysis();
    if let Some(inside) = &mut none.inside {
        inside.leadframe = false;
    }
    let with = make(&none, Pick::Nom);
    assert!(
        with.notes
            .iter()
            .any(|n| n.message.contains("only its contacts")),
        "{:?}",
        with.notes
    );
    assert_eq!(with.model, plain.model);
}

/// FP-BODY-7.24: a pin that is left out has no cavity.
#[test]
fn a_missing_pin_leaves_the_housing_closed() {
    let mut keyed = spec("PinSocket_1x06_P2.54mm_Vertical").for_analysis();
    keyed.pins.missing = vec!["3".into()];
    let g = make(&keyed, Pick::Nom);
    assert_eq!(pins(&g).len(), 5);
    let body = g
        .model
        .solids
        .iter()
        .find(|s| s.name == "body")
        .expect("a housing");
    let (lo, hi) = body.bounds();
    let at = |i: f64, z: f64| [0.011, 6.35 - 2.54 * i, z];
    assert!(holds(body, at(2.0, f64::midpoint(lo[2], hi[2]))));
    assert!(!holds(body, at(1.0, f64::midpoint(lo[2], hi[2]))));
}
