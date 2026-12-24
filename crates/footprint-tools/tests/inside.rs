//! The lead frame and the die inside molded packages.

use std::collections::BTreeMap;

use footprint_tools::component::{self, Faces, Role};
use footprint_tools::solid::Solid;
use footprint_tools::{Error, Generated, Pick, Spec, generate, jedec};

fn made(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

fn part(id: &str, inside: &str) -> Generated {
    let text = format!("jedec = \"{id}\"\n[inside]\n{inside}");
    made(&text, Pick::Nom).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// What `[inside]` adds to the model.
fn inner(with: &Generated, id: &str, pick: Pick) -> Vec<Solid> {
    let plain = made(&format!("jedec = \"{id}\""), pick).expect("generates");
    let n = plain.model.solids.len();
    assert_eq!(with.model.solids[..n], plain.model.solids, "{id}");
    assert_eq!(with.footprint, plain.footprint, "{id}");
    with.model.solids[n..].to_vec()
}

fn one<'a>(solids: &'a [Solid], name: &str) -> &'a Solid {
    let mut found = solids.iter().filter(|s| s.name == name);
    let first = found.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(found.next().is_none(), "two of {name}");
    first
}

/// The plan of a prism: its bottom face.
fn plan(s: &Solid) -> Vec<[f64; 2]> {
    let low = s.bounds().0[2];
    let at = |i: &u32| s.vertices[*i as usize];
    let bottom = s
        .faces
        .iter()
        .find(|f| f.iter().all(|i| at(i)[2] <= low + 1e-9));
    let ring = bottom.expect("a bottom").iter().map(at);
    ring.map(|p| [p[0], p[1]]).collect()
}

fn inside(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut odd = false;
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

fn cross(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    let turn = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let sides = |r: &[[f64; 2]]| -> Vec<[[f64; 2]; 2]> {
        (0..r.len()).map(|i| [r[i], r[(i + 1) % r.len()]]).collect()
    };
    let others = sides(b);
    let meet = sides(a).into_iter().any(|[p, q]| {
        others.iter().any(|[r, s]| {
            turn(p, q, *r) * turn(p, q, *s) < 0.0 && turn(*r, *s, p) * turn(*r, *s, q) < 0.0
        })
    });
    meet || a.iter().any(|p| inside(b, *p)) || b.iter().any(|p| inside(a, *p))
}

/// FP-BODY-7.1, 7.3 and 7.6: in every built-in outline, at every pick, everything is closed, in the
/// body, and nothing that belongs to different pins touches.
#[test]
fn every_outline_has_an_inside_that_shorts_nothing() {
    let outlines = jedec::all();
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let filled: usize = std::thread::scope(|scope| {
        let own = |k: usize| outlines.iter().skip(k).step_by(threads);
        let work: Vec<_> = (0..threads)
            .map(|k| {
                scope.spawn(move || own(k).map(|o| usize::from(checked(&o.id))).sum::<usize>())
            })
            .collect();
        work.into_iter().map(|w| w.join().expect("checked")).sum()
    });
    assert!(filled > 300, "only {filled} of {}", outlines.len());
}

/// Checks one outline, and says whether it has an inside.
fn checked(id: &str) -> bool {
    let mut any = false;
    for pick in [Pick::Min, Pick::Nom, Pick::Max] {
        if made(&format!("jedec = \"{id}\""), pick).is_err() {
            continue;
        }
        let with = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick);
        let with = with.unwrap_or_else(|e| panic!("{id} {pick:?}: {e}"));
        let solids = inner(&with, id, pick);
        if solids.is_empty() {
            assert!(with.notes.iter().any(|n| n.starts_with("inside")), "{id}");
            continue;
        }
        any = true;
        let b = &with.package.body;
        let (lo, hi) = (
            [b.at[0] - b.x / 2.0, b.at[1] - b.y / 2.0, b.z0],
            [b.at[0] + b.x / 2.0, b.at[1] + b.y / 2.0, b.z1],
        );
        for s in &solids {
            assert!(
                s.is_closed() && s.volume() > 0.0,
                "{id} {pick:?} {}",
                s.name
            );
            let (a, z) = s.bounds();
            for k in 0..3 {
                let held = a[k] > lo[k] - 0.011 && z[k] < hi[k] + 0.011;
                assert!(
                    held,
                    "{id} {pick:?} {}: {a:?} {z:?} in {lo:?} {hi:?}",
                    s.name
                );
            }
        }
        one(&solids, "die");
        let plans: Vec<_> = solids.iter().map(plan).collect();
        for (i, a) in solids.iter().enumerate() {
            for (k, b) in solids.iter().enumerate().skip(i + 1) {
                let own = |s: &Solid| !s.name.starts_with("pin_");
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                let apart = (0..3).any(|k| a1[k] <= b0[k] + 1e-9 || b1[k] <= a0[k] + 1e-9);
                if a.name == b.name || own(a) && own(b) || apart {
                    continue;
                }
                assert!(
                    !cross(&plans[i], &plans[k]),
                    "{id} {pick:?}: {} touches {}",
                    a.name,
                    b.name
                );
            }
        }
    }
    any
}

/// FP-BODY-7.2: the die is in the middle, or where and as large as the spec says.
#[test]
fn the_die_has_the_size_and_place_asked_for() {
    let usual = part("MS-012-AA", "");
    let solids = inner(&usual, "MS-012-AA", Pick::Nom);
    let (a, b) = one(&solids, "die").bounds();
    for k in 0..2 {
        assert!((a[k] + b[k]).abs() < 1e-9, "{a:?} {b:?}");
    }
    let asked = part(
        "MS-012-AA",
        "die = [1.2, 2.0]\ndie_at = [0.1, -0.3]\ndie_thickness = 0.2",
    );
    let solids = inner(&asked, "MS-012-AA", Pick::Nom);
    let (a, b) = one(&solids, "die").bounds();
    let expected = [[-0.5, 0.7], [-1.3, 0.7]];
    for k in 0..2 {
        assert!((a[k] - expected[k][0]).abs() < 1e-9 && (b[k] - expected[k][1]).abs() < 1e-9);
    }
    assert!((b[2] - a[2] - 0.2).abs() < 1e-9);
    // It lies on the paddle.
    let top = one(&solids, "paddle").bounds().1[2];
    assert!((a[2] - top).abs() < 1e-9);
}

/// FP-BODY-7.2: a die that does not fit is an error that says what would.
#[test]
fn a_die_too_large_is_refused() {
    for inside in [
        "die = [3.9, 2.0]",
        "die_at = [1.9, 0.0]\ndie = [1.0, 1.0]",
        "die_thickness = 1.4",
        "die = [0.0, 1.0]",
        "die_thickness = -0.1",
        "die_at = [50.0, 0.0]",
    ] {
        let text = format!("jedec = \"MS-012-AA\"\n[inside]\n{inside}");
        let got = made(&text, Pick::Nom);
        assert!(matches!(got, Err(Error::Invalid(_))), "{inside}: {got:?}");
    }
}

/// FP-BODY-7.4: the single lead of a side carries the die, and an exposed pad does.
#[test]
fn a_tab_or_an_exposed_pad_carries_the_die() {
    let sot = part("SOT-223", "");
    let solids = inner(&sot, "SOT-223", Pick::Nom);
    let die = one(&solids, "die").bounds();
    let under = |s: &Solid| {
        let (a, b) = s.bounds();
        (b[2] - die.0[2]).abs() < 1e-9 && (0..2).all(|k| a[k] <= die.0[k] && b[k] >= die.1[k])
    };
    let tab = solids
        .iter()
        .find(|s| under(s))
        .expect("something under the die");
    assert!(tab.name.starts_with("pin_"), "{}", tab.name);
    let pins = component::drawn(&sot, Faces::All);
    let area = |n: &str| pins.meshes.iter().filter(|m| m.name == n).count();
    assert_eq!(area(&tab.name), 3, "the lead, its strip and the plate");

    let text = "jedec = \"MS-012-AA\"\ndims = { D2 = 3.0, E2 = 2.2 }\n[inside]\n";
    let soic = made(text, Pick::Nom).expect("generates");
    assert!(soic.model.solids.iter().all(|s| s.name != "paddle"));
    let (lo, _) = one(&soic.model.solids, "die").bounds();
    let pad = soic
        .model
        .solids
        .iter()
        .find(|s| s.name == "pin_9")
        .expect("a pad");
    assert!((pad.bounds().1[2] - lo[2]).abs() < 1e-9);
}

/// FP-BODY-7.1: the die alone, a grid array with its die on the substrate, and a part with neither.
#[test]
fn the_lead_frame_is_optional() {
    let names = |g: &Generated, id: &str| -> Vec<String> {
        inner(g, id, Pick::Nom)
            .into_iter()
            .map(|s| s.name)
            .collect()
    };
    let bare = part("MS-012-AA", "leadframe = false");
    assert_eq!(names(&bare, "MS-012-AA"), ["die"]);
    let chip = part("0603", "");
    assert_eq!(names(&chip, "0603"), Vec::<String>::new());
    assert!(
        chip.notes[0].starts_with("inside is not used"),
        "{:?}",
        chip.notes
    );
    let bga = made(
        include_str!("../../../examples/specs/bga-depop.toml"),
        Pick::Nom,
    );
    assert!(
        bga.expect("generates")
            .model
            .solids
            .iter()
            .all(|s| s.name != "die")
    );
    let mut spec =
        Spec::from_toml(include_str!("../../../examples/specs/bga-depop.toml")).expect("a spec");
    spec.inside = Some(footprint_tools::spec::Inside::default());
    let bga = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let substrate = one(&bga.model.solids, "substrate").bounds().1[2];
    let (lo, _) = one(&bga.model.solids, "die").bounds();
    assert!((lo[2] - substrate).abs() < 1e-9);
    assert!(bga.model.solids.iter().all(|s| s.name != "paddle"));
}

/// FP-BODY-7.5: the fingers belong to their pins, the die and the paddle to none, nor to the body.
#[test]
fn a_component_knows_the_inside_from_the_body() {
    let g = part("MS-012-AA", "");
    let from = component::from_generated(&g).expect("a component");
    let looks = component::Appearance::default();
    let view = component::meshes(&from, &looks, component::Visibility::default()).expect("a view");
    for view in [view, component::drawn(&g, Faces::All)] {
        for name in ["die", "paddle"] {
            let mut all = view.meshes.iter();
            let m = all.find(|m| m.name.ends_with(name));
            let m = m.unwrap_or_else(|| panic!("no {name}"));
            assert_eq!((m.role, m.contact.as_deref()), (None, None), "{name}");
        }
        let third = view
            .meshes
            .iter()
            .filter(|m| m.contact.as_deref() == Some("3"));
        let roles: Vec<_> = third.map(|m| m.role).collect();
        assert_eq!(roles, [Some(Role::Terminal); 2]);
    }
}

/// FP-BODY-7.7: the pad of a QFN has a rim at its top and a bar to every corner, etched from below;
/// that of a two-row package has its bars at the ends without terminals.
#[test]
fn the_pad_of_a_no_lead_package_is_held_by_bars() {
    for (id, bars) in [("QFN-32-5x5-0.5", 4), ("DFN-8-3x3-0.65", 2)] {
        let g = part(id, "");
        let solids = inner(&g, id, Pick::Nom);
        let all = g.model.solids.iter();
        let mut pads: Vec<_> = all.filter(|s| s.name.starts_with("pin_")).collect();
        pads.sort_by(|a, b| a.volume().total_cmp(&b.volume()));
        let (lo, hi) = pads.last().expect("a pad").bounds();
        let (rim_lo, rim_hi) = one(&solids, "paddle").bounds();
        for k in 0..2 {
            assert!(rim_lo[k] < lo[k] && rim_hi[k] > hi[k], "{id}");
        }
        let held: Vec<_> = solids.iter().filter(|s| s.name == "tie_bar").collect();
        assert_eq!(held.len(), bars, "{id}");
        for (a, b) in held.iter().map(|s| s.bounds()).chain([(rim_lo, rim_hi)]) {
            assert!((b[2] - hi[2]).abs() < 1e-9 && a[2] > lo[2] + 0.05, "{id}");
        }
    }
}

/// FP-BODY-7.8: on a TO-220 the die lies on the flange. The middle lead goes to it, and the others
/// end in a wider pad that keeps off it.
#[test]
fn the_die_of_a_flange_mounted_part_lies_on_the_flange() {
    let g = part("TO-220-3", "die = [3.0, 2.5]");
    let solids = inner(&g, "TO-220-3", Pick::Nom);
    let (flange, _) = one(&g.model.solids, "flange").bounds();
    // It stands with its plastic in front of the metal, towards -Y.
    let (lo, hi) = one(&solids, "die").bounds();
    assert!((hi[1] - flange[1]).abs() < 1e-9 && lo[1] < hi[1]);
    assert!((hi[0] - lo[0] - 3.0).abs() < 1e-9 && (hi[2] - lo[2] - 2.5).abs() < 1e-9);
    assert!((lo[0] + hi[0]).abs() < 1e-9);
    let of = |n: &str| {
        let own = solids.iter().filter(|s| s.name == n).map(Solid::bounds);
        let parts: Vec<_> = own.collect();
        let back = parts.iter().map(|b| b.1[1]).fold(f64::MIN, f64::max);
        let widths = parts.iter().map(|b| b.1[0] - b.0[0]);
        let (thin, wide) = widths.fold((f64::MAX, 0.0), |(a, b), w| (w.min(a), w.max(b)));
        (back, wide / thin)
    };
    assert!((of("pin_2").0 - flange[1]).abs() < 1e-9);
    for n in ["pin_1", "pin_3"] {
        let (back, wider) = of(n);
        assert!(
            back < flange[1] - 0.05 && wider > 1.3,
            "{n}: {back} {wider}"
        );
    }
    let view = component::drawn(&g, Faces::All);
    let shown = view.meshes.iter().find(|m| m.name == "flange");
    assert_eq!(shown.expect("a flange").role, None);

    // Where the plastic covers the metal, there is more of it than its back, short of the hole.
    let g = part("TO-247-3", "");
    let solids = inner(&g, "TO-247-3", Pick::Nom);
    let (paddle, die) = (
        one(&solids, "paddle").bounds(),
        one(&solids, "die").bounds(),
    );
    assert!((paddle.0[1] - die.1[1]).abs() < 1e-9 && paddle.1[1] - paddle.0[1] > 1.0);
    let too_high = "jedec = \"TO-220-3\"\n[inside]\ndie_at = [0.0, 17.0]";
    assert!(matches!(made(too_high, Pick::Nom), Err(Error::Invalid(_))));
}
