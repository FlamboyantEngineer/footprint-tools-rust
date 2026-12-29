//! The elements of a package for simulation.

use std::collections::{BTreeMap, BTreeSet};

use footprint_tools::elements::{self, Element, Kind};
use footprint_tools::{Generated, Pick, Spec, export, generate, jedec};

fn made(id: &str) -> Generated {
    let spec = Spec::from_toml(&format!("jedec = \"{id}\"\n[inside]\n")).expect("a spec");
    generate(&spec, Pick::Nom, &BTreeMap::new()).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn of(all: &[Element], kind: Kind) -> Vec<&Element> {
    all.iter().filter(|e| e.kind == kind).collect()
}

/// FP-ELEM-1.1 and 1.2: every piece is an element of its kind, and of its pin.
#[test]
fn a_package_comes_apart_into_its_elements() {
    let count = |id: &str| {
        let all = elements::of(&made(id));
        let mut kinds = BTreeMap::new();
        for e in &all {
            *kinds.entry(e.kind).or_insert(0) += 1;
        }
        kinds
    };
    let soic = count("MS-012-AA");
    // The paddle has its bars, and each lead what continues it inside.
    let expected = [
        (Kind::Die, 1),
        (Kind::Frame, 1),
        (Kind::Lead, 8),
        (Kind::Encapsulant, 1),
    ];
    assert_eq!(soic, BTreeMap::from(expected));
    let qfn = count("QFN-32-5x5-0.5");
    assert_eq!((qfn[&Kind::Pad], qfn[&Kind::Lead]), (1, 32));
    let to = elements::of(&made("TO-220-3"));
    assert_eq!(of(&to, Kind::Frame).len(), 1);
    assert_eq!(of(&to, Kind::Encapsulant).len(), 1);
    let chip = count("0603");
    assert_eq!(chip.keys().max(), Some(&Kind::Housing));

    // What works in a passive part comes first, as a die does.
    assert_eq!(chip.keys().min(), Some(&Kind::Resistive));
    assert_eq!(count("EIA-7343-31")[&Kind::Pellet], 1);
    assert_eq!(count("LED-3528-2")[&Kind::Housing], 3);
    let film = count("CAP-FILM-7.2x2.5x6.5");
    assert_eq!(film, BTreeMap::from([(Kind::Lead, 2), (Kind::Housing, 1)]));

    let case = count("TO-254-3");
    let expected = [(Kind::Metal, 1), (Kind::Insulator, 3), (Kind::Lead, 3)];
    assert!(
        expected.iter().all(|(k, n)| case.get(k) == Some(n)),
        "{case:?}"
    );
    let dip = count("CDIP-16");
    assert_eq!((dip[&Kind::Housing], dip[&Kind::Lead]), (3, 16));
    assert_eq!(count("CBGA-256-21x21-1.27")[&Kind::Substrate], 1);

    let bga = include_str!("../../../../examples/specs/bga-depop.toml");
    let mut spec = Spec::from_toml(bga).expect("a spec");
    spec.inside = Some(footprint_tools::spec::Inside::default());
    let bga = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let all = elements::of(&bga);
    assert_eq!(of(&all, Kind::Ball).len(), bga.footprint.lands.len());
    assert_eq!(of(&all, Kind::Substrate).len(), 1);

    let soic = elements::of(&made("MS-012-AA"));
    let third = soic.iter().filter(|e| e.pin.as_deref() == Some("3"));
    let ids: Vec<_> = third.map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["lead_3"]);
}

/// FP-ELEM-1.3 and 1.4: in every built-in outline the ids are single, the surfaces are watertight,
/// and what is within the encapsulant comes before it.
#[test]
fn every_element_can_be_meshed() {
    let outlines = jedec::outlines();
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for k in 0..threads {
            let own = outlines.iter().skip(k).step_by(threads);
            scope.spawn(move || own.for_each(|o| meshable(&o.id)));
        }
    });
}

fn meshable(id: &str) {
    let all = elements::of(&made(id));
    let ids: BTreeSet<_> = all.iter().map(|e| &e.id).collect();
    assert_eq!(ids.len(), all.len(), "{id}");
    for e in &all {
        let (vertices, triangles) = e.surface();
        let mut edges = BTreeMap::new();
        for t in &triangles {
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        for ((a, b), n) in &edges {
            let matched = *n == 1 && edges.get(&(*b, *a)) == Some(&1);
            assert!(matched, "{id} {}: {a} {b}", e.id);
        }
        let at = |i: u32| vertices[i as usize];
        let volume: f64 = (triangles.iter())
            .map(|t| {
                let [a, b, c] = t.map(at);
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        assert!(volume > 0.0, "{id} {}: {volume}", e.id);
    }
    let body = |e: &Element| matches!(e.kind, Kind::Encapsulant | Kind::Housing);
    let first = all.iter().position(body).unwrap_or(all.len());
    assert!(all[first..].iter().all(body), "{id}");
    // A bridge and a lamp of several colors have more than one.
    assert!(all.is_sorted_by_key(|e| e.kind != Kind::Die), "{id}");
}

/// FP-ELEM-1.5 and FP-FILE-1.1: the STEP file has a solid for each element, by its id.
#[test]
fn a_step_file_names_the_elements() {
    let all = elements::of(&made("MS-012-AA"));
    let step = export::step::write(&elements::model(&all), &export::step::StepInfo::default());
    for e in &all {
        assert!(step.contains(&format!("'{}'", e.id)), "{}", e.id);
    }
    let solids = ["MANIFOLD_SOLID_BREP(", "BREP_WITH_VOIDS("].map(|k| step.matches(k).count());
    assert_eq!(solids, [all.len() - 1, 1]);
    // The die is all around in the plastic when the frame is not there.
    let bare = "jedec = \"MS-012-AA\"\n[inside]\nleadframe = false";
    let bare = Spec::from_toml(bare).expect("a spec");
    let bare = generate(&bare, Pick::Nom, &BTreeMap::new()).expect("generates");
    let step = export::step::write(&bare.model, &export::step::StepInfo::default());
    let hollow = step
        .lines()
        .filter(|l| l.contains("BREP_WITH_VOIDS('body'"));
    assert_eq!(hollow.count(), 1);
}

/// FP-ELEM-1.6: the kinds have names, which are their data and start the ids.
#[test]
fn a_kind_is_its_name_as_data() {
    for kind in Kind::ALL {
        let data = serde_json::to_value(kind).expect("data");
        assert_eq!(data, kind.name());
        assert_eq!(serde_json::from_value::<Kind>(data).expect("a kind"), kind);
    }
    for id in ["MS-012-AA", "TO-220-3", "BGA-64-5x5-0.5", "0805"] {
        for e in elements::of(&made(id)) {
            assert!(e.id.starts_with(e.kind.name()), "{}", e.id);
        }
    }
    let flanks: elements::Flanks = serde_json::from_str("\"wettable\"").expect("flanks");
    assert_eq!(flanks, elements::Flanks::Wettable);
    let class = serde_json::to_value(elements::SurfaceClass::Beyond).expect("data");
    assert_eq!(class, "beyond");
}
