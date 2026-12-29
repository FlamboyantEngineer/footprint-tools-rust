//! The lead frame and the die inside packages.

use std::collections::{BTreeMap, BTreeSet};

use footprint_tools::component::{self, Faces, Role};
use footprint_tools::solid::{Material, Solid};
use footprint_tools::{Error, Generated, Pick, Spec, codes, generate, jedec};

fn made(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

fn part(id: &str, inside: &str) -> Generated {
    let text = format!("jedec = \"{id}\"\n[inside]\n{inside}");
    made(&text, Pick::Nom).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// The solids that `[inside]` adds to the model or changes, but for the body.
fn inner(with: &Generated, id: &str, pick: Pick) -> Vec<Solid> {
    let plain = made(&format!("jedec = \"{id}\""), pick).expect("generates");
    assert_eq!(with.footprint, plain.footprint, "{id}");
    let new = |s: &&Solid| !plain.model.solids.contains(s);
    let body = |s: &&Solid| s.material == Material::Body && s.name != "die";
    let added = with.model.solids.iter().filter(|s| new(s) && !body(s));
    added.cloned().collect()
}

/// Whether a point is in a closed solid: a ray from it leaves one time more than it enters.
fn holds(s: &Solid, p: [f64; 3]) -> bool {
    let (lo, hi) = s.bounds();
    if (0..3).any(|k| p[k] < lo[k] || p[k] > hi[k]) {
        return false;
    }
    let way = [0.2137, 0.5311, 0.8197];
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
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
fn points((lo, hi): ([f64; 3], [f64; 3])) -> impl Iterator<Item = [f64; 3]> {
    (1..60).map(move |i| {
        let share = [0.754_877_666, 0.569_840_291, 0.430_159_709];
        [0, 1, 2].map(|k| lo[k] + (f64::from(i) * share[k]).fract() * (hi[k] - lo[k]))
    })
}

/// FP-BODY-7.9: every point of the plain body is in one solid only, and none of the body is lost but for
/// the space around the die in ceramic.
fn fills(with: &Generated, id: &str, pick: Pick, leadframe: bool) {
    let plain = made(&format!("jedec = \"{id}\""), pick).expect("generates");
    let real = |s: &&Solid| !s.sheet && s.material != Material::Marking;
    // The mark of a chip lamp is paint, and the glaze of a resistor array a coat.
    let coat = |s: &Solid| ["cathode_mark", "glaze"].contains(&s.name.as_str());
    let plastic = |s: &&Solid| s.material == Material::Body && !coat(s);
    let sealed = |s: &Solid| ["seam", "lid"].contains(&s.name.as_str());
    let sealed = plain.model.solids.iter().any(sealed);
    for body in plain.model.solids.iter().filter(plastic) {
        let bounds = body.bounds();
        for p in points(bounds).filter(|p| holds(body, *p)) {
            let solids = with.model.solids.iter().filter(real);
            let of: Vec<&Solid> = solids.filter(|s| holds(s, p)).collect();
            let die = of.iter().any(|s| s.name == "die");
            let single = leadframe || die;
            let names: Vec<&str> = of.iter().map(|s| s.name.as_str()).collect();
            assert!(
                (sealed || !of.is_empty()) && (!single || of.len() <= 1),
                "{id} {pick:?} leadframe {leadframe}: {p:?} is in {names:?}"
            );
        }
    }
}

fn one<'a>(solids: &'a [Solid], name: &str) -> &'a Solid {
    let mut found = solids.iter().filter(|s| s.name == name);
    let first = found.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(found.next().is_none(), "two of {name}");
    first
}

/// The heights and plans of its level faces.
fn plans(s: &Solid) -> Vec<(f64, Vec<[f64; 2]>)> {
    let level = s.faces.iter().filter(|f| s.face_normal(f)[2].abs() > 0.999);
    let flat = |f: &Vec<u32>| {
        let points = || f.iter().map(|i| s.vertices[*i as usize]);
        let low = points().map(|p| p[2]).fold(f64::MAX, f64::min);
        (low, points().map(|p| [p[0], p[1]]).collect())
    };
    level.map(flat).collect()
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
    let outlines = jedec::outlines();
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
    assert!(filled > 1850, "only {filled} of {}", outlines.len());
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
        if with.model.solids.iter().all(|s| s.name != "die") {
            let said = with.notes.iter().any(|n| n.message.starts_with("inside"));
            let film = with
                .model
                .solids
                .iter()
                .any(|s| ["resistive", "pellet", "quartz"].contains(&s.name.as_str()));
            // A standoff has its thread drawn, and nothing else inside.
            let film = film || id.starts_with("STANDOFF");
            assert!(said != film, "{id}: {:?}", with.notes);
            if film
                || with
                    .notes
                    .iter()
                    .any(|n| n.message.ends_with("is one block"))
            {
                fills(&with, id, pick, true);
                for s in with.model.solids.iter().filter(|s| !s.sheet) {
                    assert!(s.is_closed(), "{id} {pick:?} {}", s.name);
                }
            }
            continue;
        }
        any = true;
        let b = &with.package.body;
        let (lo, hi) = (
            [b.at[0] - b.x / 2.0, b.at[1] - b.y / 2.0, b.z0],
            [b.at[0] + b.x / 2.0, b.at[1] + b.y / 2.0, b.z1],
        );
        fills(&with, id, pick, true);
        let bare = format!("jedec = \"{id}\"\n[inside]\nleadframe = false");
        fills(&made(&bare, pick).expect("generates"), id, pick, false);
        let note = with.notes.iter().find(|n| n.message.contains("overlap"));
        assert_eq!(note, None, "{id} {pick:?}");
        for s in with.model.solids.iter().filter(|s| !s.sheet) {
            assert!(s.is_closed(), "{id} {pick:?} {}", s.name);
        }
        for s in &solids {
            assert!(
                s.is_closed() && s.volume() > 0.0,
                "{id} {pick:?} {}",
                s.name
            );
            // A pin and a flange go on outside.
            if !["die", "paddle"].contains(&s.name.as_str()) {
                continue;
            }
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
        assert!(solids.iter().any(|s| s.name == "die"), "{id}");
        let plans: Vec<_> = solids.iter().map(plans).collect();
        for (i, a) in solids.iter().enumerate() {
            for (k, b) in solids.iter().enumerate().skip(i + 1) {
                let own = |s: &Solid| !s.name.starts_with("pin_");
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                let apart = (0..3).any(|k| a1[k] <= b0[k] + 1e-9 || b1[k] <= a0[k] + 1e-9);
                // The die lies on the metal of its pin, and a lead goes to the flange.
                let meant = |s: &Solid| ["die", "flange"].contains(&s.name.as_str());
                if a.name == b.name || own(a) && own(b) || meant(a) || meant(b) || apart {
                    continue;
                }
                // At one height that both have: the end of a J-lead is under the inside of others.
                let common = a0[2].max(b0[2]) - 1e-9..a1[2].min(b1[2]) + 1e-9;
                let touch = plans[i].iter().any(|(y, a)| {
                    let mut level = (plans[k].iter()).filter(|(z, _)| {
                        (y - z).abs() < 0.04 && common.contains(y) && common.contains(z)
                    });
                    level.any(|(_, b)| cross(a, b))
                });
                assert!(!touch, "{id} {pick:?}: {} touches {}", a.name, b.name);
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
        let at = got.as_ref().err().and_then(Error::at);
        let refused = matches!(got, Err(Error::Invalid(_)));
        let named = at.is_some_and(|at| at.starts_with("inside."));
        assert!(refused || named, "{inside}: {got:?}");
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
    assert_eq!(area(&tab.name), 1, "the lead with its strip and the plate");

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
    // Nothing but its end caps, which are a coat (FP-BODY-7.10).
    assert_eq!(names(&chip, "0603"), ["pin_1", "pin_2"]);
    let bridge = part("WOB", "");
    assert_eq!(names(&bridge, "WOB"), Vec::<String>::new());
    let note = bridge.notes.first().expect("a note");
    assert!(note.message.starts_with("inside is not used"), "{note:?}");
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
        assert_eq!(roles, [Some(Role::Terminal)]);
    }
}

/// The height of a level face, and its least and greatest corner seen from above.
type Level = (f64, ([f64; 2], [f64; 2]));

/// FP-BODY-7.7: the pad of a QFN has a rim at its top and a bar to every corner, etched from below;
/// that of a two-row package has its bars at the ends without terminals.
#[test]
fn the_pad_of_a_no_lead_package_is_held_by_bars() {
    let levels = |s: &Solid, way: f64| -> Vec<Level> {
        let faces = s.faces.iter().filter(|f| s.face_normal(f)[2] * way > 0.999);
        let of = |f: &Vec<u32>| {
            let points = || f.iter().map(|i| s.vertices[*i as usize]);
            let least = |k: usize| points().map(|p| p[k]).fold(f64::MAX, f64::min);
            let most = |k: usize| points().map(|p| p[k]).fold(f64::MIN, f64::max);
            (least(2), ([least(0), least(1)], [most(0), most(1)]))
        };
        faces.map(of).collect()
    };
    for (id, bars) in [("QFN-32-5x5-0.5", [1, 1]), ("DFN-8-3x3-0.65", [0, 1])] {
        let g = part(id, "");
        let solids = inner(&g, id, Pick::Nom);
        // What the inside changes is the pad.
        assert_eq!(solids.len(), 2, "{id}");
        let pad = solids.iter().find(|s| s.name.starts_with("pin_"));
        let pad = pad.expect("a pad");
        let (up, down) = (levels(pad, 1.0), levels(pad, -1.0));
        assert_eq!((up.len(), down.len()), (1, 2), "{id}");
        let low = down.iter().map(|d| d.0).fold(f64::MAX, f64::min);
        let (contact, etched): (Vec<_>, Vec<_>) = down.into_iter().partition(|d| d.0 < low + 1e-9);
        assert!(etched[0].0 > low + 0.05, "{id}");
        let (lo, hi) = contact[0].1;
        let (a, b) = up[0].1;
        let body = &g.package.body;
        for k in 0..2 {
            assert!(a[k] < lo[k] && b[k] > hi[k], "{id}");
            // The bars nearly reach the sides.
            let side = [body.x, body.y][k] / 2.0;
            let reached = b[k] > 0.85 * side && a[k] < -0.85 * side;
            assert_eq!(reached, bars[k] == 1, "{id} {k}: {a:?} {b:?}");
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
        let s = one(&solids, n);
        let (_, hi) = s.bounds();
        let level = |z: &dyn Fn(f64) -> bool| {
            let there = s.vertices.iter().filter(|p| z(p[2])).map(|p| p[0]);
            let [lo, hi] = there.fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)]);
            hi - lo
        };
        (hi[1], level(&|z| z > hi[2] - 1e-6) / level(&|z| z < 0.0))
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
    let (flange, die) = (
        one(&solids, "flange").bounds(),
        one(&solids, "die").bounds(),
    );
    assert!((flange.0[1] - die.1[1]).abs() < 1e-9 && flange.1[1] - flange.0[1] > 1.0);
    let too_high = "jedec = \"TO-220-3\"\n[inside]\ndie_at = [0.0, 17.0]";
    assert!(matches!(made(too_high, Pick::Nom), Err(Error::Invalid(_))));
}

fn bounds(g: &Generated, name: &str) -> ([f64; 3], [f64; 3]) {
    one(&g.model.solids, name).bounds()
}

/// FP-BODY-7.10: the body of a passive part is one block, whatever it is drawn as.
#[test]
fn a_passive_part_is_one_block() {
    for id in [
        "CAPAE-6.3x5.8",
        "CAP-RADIAL-5x11",
        "CAP-FILM-7.2x2.5x6.5",
        "INDUCTOR-SHIELDED-6033",
        "DIN0207",
        "MMA0204",
    ] {
        let g = part(id, "");
        let solids = g.model.solids.iter().filter(|s| !s.sheet);
        let own = solids.filter(|s| s.material != Material::Marking && !s.name.starts_with("pin_"));
        let names: Vec<_> = own.map(|s| (s.name.as_str(), s.material)).collect();
        assert_eq!(names, [("body", Material::Body)], "{id}");
        assert!(
            g.notes.iter().any(|n| n.message.contains("one block")),
            "{id}"
        );
    }
}

/// FP-BODY-7.11: a chip resistor has its element on the ceramic from one terminal to the other, and an
/// array one for each pair.
#[test]
fn a_resistor_has_its_element_on_the_ceramic() {
    let g = part("0805", "");
    let (lo, hi) = bounds(&g, "resistive");
    let (body, first, second) = (bounds(&g, "body"), bounds(&g, "pin_1"), bounds(&g, "pin_2"));
    assert!((hi[2] - body.1[2]).abs() < 1e-9 && (hi[2] - lo[2] - 0.01).abs() < 1e-9);
    assert!((lo[0] - first.1[0]).abs() < 1e-9 && (hi[0] - second.0[0]).abs() < 1e-9);
    let set = part("0805", "die = [0.8, 0.5]\ndie_thickness = 0.02");
    let (lo, hi) = bounds(&set, "resistive");
    assert!((hi[0] - lo[0] - 0.8).abs() < 1e-9 && (hi[2] - lo[2] - 0.02).abs() < 1e-9);
    let large = "jedec = \"0805\"\n[inside]\ndie = [0.8, 2.0]";
    let Err(Error::Invalid(said)) = made(large, Pick::Nom) else {
        panic!("a wide element is taken");
    };
    assert!(said.contains("resistive element"), "{said}");

    let array = part("4X0603-CONCAVE", "");
    let film = |s: &&Solid| s.name == "resistive";
    assert_eq!(array.model.solids.iter().filter(film).count(), 4);
}

/// FP-BODY-7.12: the other lead of a flat diode goes over the die in a clip that lies on it.
#[test]
fn a_flat_diode_has_a_clip() {
    for id in ["SMA", "SOD-123W", "SMP"] {
        let g = part(id, "");
        let die = bounds(&g, "die");
        let clip = one(&g.model.solids, "pin_2");
        let on = plans(clip).into_iter().any(|(z, ring)| {
            let over = ring
                .iter()
                .any(|p| (0..2).all(|k| p[k] > die.0[k] && p[k] < die.1[k]));
            over && (z - die.1[2]).abs() < 1e-9
        });
        assert!(on, "{id}");
    }
}

/// FP-BODY-7.13: a tantalum capacitor has its pellet between the wire of the anode and the frame of
/// the cathode, which lies on it.
#[test]
fn a_tantalum_capacitor_has_a_pellet() {
    let g = part("EIA-7343-31", "");
    let pellet = bounds(&g, "pellet");
    let (anode, cathode) = (bounds(&g, "pin_1"), bounds(&g, "pin_2"));
    assert!(
        (anode.1[0] - pellet.0[0]).abs() < 1e-9,
        "{anode:?} {pellet:?}"
    );
    assert!(cathode.0[0] < pellet.1[0] && cathode.1[2] > pellet.1[2]);
    let large = "jedec = \"EIA-7343-31\"\n[inside]\ndie_thickness = 5.0";
    assert!(matches!(made(large, Pick::Nom), Err(Error::Invalid(_))));
}

/// FP-BODY-7.14: an in-line bridge has two dies on the plate of its first lead, and one on each of the
/// two in the middle.
#[test]
fn a_bridge_has_four_dies() {
    let g = part("GBU", "");
    let solids = &g.model.solids;
    let dies: Vec<&Solid> = solids.iter().filter(|s| s.name == "die").collect();
    let on = |n: &str| {
        let plate = one(solids, &format!("pin_{n}"));
        let under = |d: &&&Solid| {
            let (lo, hi) = d.bounds();
            let middle = [0, 1, 2].map(|k| f64::midpoint(lo[k], hi[k]));
            // It stands, with the dies in front.
            holds(plate, [middle[0], hi[1] + 0.01, middle[2]])
        };
        dies.iter().filter(under).count()
    };
    assert_eq!(["1", "2", "3", "4"].map(on), [2, 1, 1, 0]);
    let moved = part("GBU", "die_at = [1.0, 1.0]");
    assert!(moved.notes.iter().any(|n| n.message.contains("four dies")));
}

/// FP-BODY-7.15: the chip that a lamp or a glass diode shows is its die, and the metal under it is one
/// piece with its lead.
#[test]
fn what_shows_through_the_body_is_put_together() {
    for id in [
        "LED-5MM",
        "LED-5MM-3",
        "LED-3528-2",
        "LED-0603",
        "DO-35",
        "DO-41",
        "DO-213AB",
    ] {
        let g = part(id, "");
        let names: Vec<&str> = g.model.solids.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"die"), "{id}: {names:?}");
        for loose in ["frame", "stud", "chip"] {
            assert!(
                !names.iter().any(|n| n.starts_with(loose)),
                "{id}: {names:?}"
            );
        }
    }
    let sized = part("LED-5MM", "die = [0.2, 0.2]");
    assert!(
        sized
            .notes
            .iter()
            .any(|n| n.message.contains("of its drawing"))
    );
}

/// FP-BODY-7.15: the metal in a lamp goes on from the lead on its own side, short of the others.
#[test]
fn the_metal_in_a_lamp_is_on_its_own_lead() {
    for pick in [Pick::Min, Pick::Nom, Pick::Max] {
        let text = "jedec = \"LED-3528-2\"\n[inside]\n";
        let with = made(text, pick).expect("generates");
        let first = one(&with.model.solids, "pin_1").bounds();
        let second = one(&with.model.solids, "pin_2").bounds();
        let die = one(&with.model.solids, "die").bounds();
        assert!(first.0[0] < die.0[0] && first.1[0] > die.1[0], "{pick:?}");
        assert!(second.0[0] > first.1[0], "{pick:?} {first:?} {second:?}");
    }
}

/// FP-BODY-7.16: a part in a single line stands on its leads with the die in front of the middle one,
/// and a full pack has its metal inside.
#[test]
fn an_upright_part_has_its_die_on_the_middle_lead() {
    for id in ["TO-92", "TO-220F-3"] {
        let g = part(id, "");
        let (die, body) = (bounds(&g, "die"), bounds(&g, "body"));
        let lead = one(&g.model.solids, "pin_2");
        let at = [0, 2].map(|k| f64::midpoint(die.0[k], die.1[k]));
        assert!(holds(lead, [at[0], die.1[1] + 0.01, at[1]]), "{id}");
        let (lo, hi) = lead.bounds();
        assert!(
            hi[2] < body.1[2] && lo[0] > body.0[0] && hi[0] < body.1[0],
            "{id}"
        );
        assert!(lo[1] > body.0[1] && hi[1] < body.1[1], "{id}");
    }
    let zip = part("ZIP-20", "");
    assert!(zip.model.solids.iter().any(|s| s.name == "paddle"));
}

/// FP-BODY-7.18: every lead of a DIP goes on inside, those at the ends to the pad's ends and the others to
/// its sides, and the pad is held at both ends of the body.
#[test]
fn a_dip_has_its_leads_run_along_the_body() {
    for id in [
        "DIP-8",
        "DIP-28",
        "DIP-40",
        "MS-020-AD",
        "SMDIP-14",
        "CDIP-16",
        "MS-015-AH",
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let with = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            let plain = made(&format!("jedec = \"{id}\""), pick).expect("generates");
            let solids = &with.model.solids;
            let frame = one(solids, "paddle").bounds();
            let die = one(solids, "die").bounds();
            let long = with.package.body.y;
            assert!(frame.1[1] - frame.0[1] > 0.9 * long, "{id} {pick:?}");
            assert!(die.1[1] - die.0[1] < 0.5 * long, "{id} {pick:?}");
            let own = |g: &Generated, name: &str| {
                let of = g.model.solids.iter().filter(|s| s.name == name);
                let near = of
                    .map(Solid::bounds)
                    .map(|(a, b)| a[0].abs().min(b[0].abs()));
                near.fold(f64::MAX, f64::min)
            };
            let numbers: Vec<String> = with
                .package
                .leads()
                .map(|(n, _)| format!("pin_{n}"))
                .collect();
            for name in &numbers {
                assert!(
                    own(&with, name) < own(&plain, name) - 0.05,
                    "{id} {pick:?} {name}"
                );
            }
            // The first lead ends over the pad, closer to the middle than the pad is wide.
            assert!(
                own(&with, "pin_1") < 0.4 * with.package.body.x / 2.0,
                "{id} {pick:?}"
            );
        }
    }
}

/// FP-BODY-7.19: no lead of a metal case touches it, the die is on its flange, and it is hollow.
#[test]
fn the_leads_of_a_metal_case_are_isolated() {
    for id in [
        "TO-254-3",
        "TO-254-3-LYING",
        "TO-257-3-FACE-DOWN",
        "TO-257-AB",
        "TO-258-3",
        "TO-267-3",
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let with = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            let solids = &with.model.solids;
            let (case, flange) = (one(solids, "body"), one(solids, "flange"));
            let rings: Vec<&Solid> = solids.iter().filter(|s| s.name == "insulator").collect();
            assert_eq!(rings.len(), 3, "{id} {pick:?}");
            for (n, ring) in ["pin_1", "pin_2", "pin_3"].into_iter().zip(&rings) {
                let lead = one(solids, n);
                let ((a0, a1), (r0, r1)) = (lead.bounds(), ring.bounds());
                // Through the ring, with ceramic on both sides, and on into the hollow.
                assert!(r0[0] < a0[0] - 0.1 && a1[0] + 0.1 < r1[0], "{id} {pick:?}");
                let middle = [0, 1, 2].map(|k| f64::midpoint(r0[k], r1[k]));
                assert!(holds(lead, middle.map(|v| v + 1e-3)), "{id} {pick:?} {n}");
                for metal in [case, flange] {
                    let near = lead.vertices.iter().any(|p| holds(metal, *p));
                    assert!(!near, "{id} {pick:?}: {n} is in {}", metal.name);
                }
            }
            let (die, hollow) = (one(solids, "die"), case.volume());
            let whole = made(&format!("jedec = \"{id}\""), pick).expect("generates");
            assert!(
                hollow < 0.5 * one(&whole.model.solids, "body").volume(),
                "{id}"
            );
            let ((d0, d1), (f0, f1)) = (die.bounds(), flange.bounds());
            let on = |k: usize| (d0[k] - f1[k]).abs() < 1e-9 || (d1[k] - f0[k]).abs() < 1e-9;
            assert!(on(1) || on(2), "{id} {pick:?}: {d0:?} {d1:?} {f0:?} {f1:?}");
        }
    }
}

/// FP-BODY-7.20: a ceramic grid array has its die on a board of ceramic, under its lid.
#[test]
fn a_ceramic_grid_array_has_a_board() {
    for id in ["CBGA-256-21x21-1.27", "CGA-361-25x25-1.27", "MS-017-AA"] {
        let g = part(id, "");
        let (die, board, lid) = (
            bounds(&g, "die"),
            bounds(&g, "substrate"),
            bounds(&g, "lid"),
        );
        assert!((die.0[2] - board.1[2]).abs() < 1e-5, "{id}");
        assert!(die.1[2] < lid.0[2], "{id}");
        assert_eq!(board.0[2], g.package.body.z0, "{id}");
        let above = [die.0[0] - 0.1, 0.0, die.1[2]];
        assert!(!g.model.solids.iter().any(|s| holds(s, above)), "{id}");
    }
}

/// The solids that a name stands for.
fn many<'a>(g: &'a Generated, name: &str) -> Vec<&'a Solid> {
    let solids = g.model.solids.iter();
    solids.filter(|s| s.name == name).collect()
}

/// Whether two solids share space, seen from points all over the first.
fn share(a: &Solid, b: &Solid) -> bool {
    points(a.bounds()).any(|p| holds(a, p) && holds(b, p))
}

/// FP-BODY-7.21: a crystal has a quartz in its hollow case, on two mounts or on its two leads, and an
/// oscillator has a chip under it.
#[test]
fn a_crystal_has_its_quartz_on_what_holds_it() {
    for (id, held_by, chip) in [
        ("XTAL-3225-4", "mount", false),
        ("OSC-7050-4", "mount", true),
        ("HC-49-U", "pin", false),
        ("HC-49-US", "pin", false),
        ("HC-49-SMD", "pin", false),
        ("OSC-DIP-14", "mount", true),
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            assert!(g.notes.is_empty(), "{id} {pick:?}: {:?}", g.notes);
            let quartz = one(&g.model.solids, "quartz");
            let holders: Vec<&Solid> = if held_by == "pin" {
                ["pin_1", "pin_2"].map(|n| one(&g.model.solids, n)).into()
            } else {
                many(&g, "mount")
            };
            assert_eq!(holders.len(), 2, "{id} {pick:?}");
            let (lo, hi) = quartz.bounds();
            for h in &holders {
                let (a, b) = h.bounds();
                let near = (0..3).all(|k| a[k] < hi[k] + 1e-5 && lo[k] < b[k] + 1e-5);
                assert!(near && !share(quartz, h), "{id} {pick:?}: {a:?} {b:?}");
            }
            let dies = many(&g, "die");
            assert_eq!(dies.len(), usize::from(chip), "{id} {pick:?}");
            assert!(
                dies.iter().all(|d| d.bounds().1[2] < lo[2]),
                "{id} {pick:?}"
            );
            for case in many(&g, "body") {
                assert!(!share(quartz, case), "{id} {pick:?}");
            }
        }
    }
    let sized = part("XTAL-3225-4", "die = [1.5, 0.8]");
    let (lo, hi) = bounds(&sized, "quartz");
    assert!((hi[0] - lo[0] - 1.5).abs() < 1e-9 && (hi[1] - lo[1] - 0.8).abs() < 1e-9);
    let much = made(
        "jedec = \"XTAL-3225-4\"\n[inside]\ndie = [3.1, 0.8]",
        Pick::Nom,
    );
    assert!(matches!(much, Err(Error::Invalid(m)) if m.contains("quartz")));
}

/// FP-BODY-7.22: a can is hollow over its header, the die is in the middle of that, and the leads go
/// through it in glass.
#[test]
fn the_leads_of_a_can_go_through_glass() {
    for id in [
        "TO-18-3",
        "TO-46-4",
        "TO-39-3",
        "TO-99-8",
        "TO-101-12",
        "TO-8-3",
        "TO-38-2",
        "TO-3",
        "TO-66",
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            let solids = &g.model.solids;
            let (cap, header, die) = (
                one(solids, "body"),
                one(solids, "flange"),
                one(solids, "die"),
            );
            let glass = many(&g, "insulator");
            assert!(!glass.is_empty(), "{id} {pick:?}");
            let ((d0, d1), (_, top)) = (die.bounds(), header.bounds());
            assert!((d0[2] - top[2]).abs() < 1e-5, "{id} {pick:?}");
            assert!((d0[0] + d1[0]).abs() < 1e-9 && (d0[1] + d1[1]).abs() < 1e-9);
            assert!(!holds(cap, [0.01, 0.02, d1[2] + 0.1]), "{id} {pick:?}");
            for (n, _) in g.package.leads() {
                let lead = one(solids, &format!("pin_{n}"));
                let (a, b) = lead.bounds();
                assert!(b[2] > top[2] + 0.1, "{id} {pick:?} {n}");
                for other in [cap, header, die] {
                    assert!(!share(lead, other), "{id} {pick:?} {n} {}", other.name);
                }
                // Glass is right beside it at the top of the header.
                let beside = [b[0] + 0.02, f64::midpoint(a[1], b[1]) + 1e-3, top[2] - 0.05];
                assert!(glass.iter().any(|s| holds(s, beside)), "{id} {pick:?} {n}");
            }
        }
    }
    let sensor = "jedec = \"TO-18-3\"\nbody.form = \"window\"\n[inside]\n";
    let g = made(sensor, Pick::Nom).expect("generates");
    let (cap, window) = (bounds(&g, "body"), one(&g.model.solids, "window"));
    let through = [0.01, 0.02, cap.1[2] - 0.05];
    assert!(holds(window, through) && !holds(one(&g.model.solids, "body"), through));
}

/// FP-BODY-7.15: the die of a through-hole lamp is in the middle of a cup that is one piece with the
/// lead of the cathode, whatever the lens is.
#[test]
fn the_die_of_a_lamp_is_in_the_middle_of_its_cup() {
    for (id, own) in [
        ("LED-3MM", "pin_1"),
        ("LED-5MM", "pin_1"),
        ("LED-5MM-FLAT", "pin_1"),
        ("LED-2MM-TOWER", "pin_1"),
        ("LED-RECT-5X2", "pin_1"),
        ("LED-SUPERFLUX-5MM", "pin_1"),
        ("LED-5MM-3", "pin_2"),
        ("LED-5MM-4", "pin_2"),
    ] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            let ends = many(&g, "die").into_iter().map(Solid::bounds);
            let all = ends.reduce(|(a, b), (c, d)| {
                let k = [0, 1, 2];
                (k.map(|k| a[k].min(c[k])), k.map(|k| b[k].max(d[k])))
            });
            let (lo, hi) = all.unwrap_or_else(|| panic!("{id} has no die"));
            assert!((lo[0] + hi[0]).abs() < 1e-9 && (lo[1] + hi[1]).abs() < 1e-9);
            // Metal of that lead is under the die and on all sides of it, and higher.
            let lead = |p| many(&g, own).iter().any(|s| holds(s, p));
            assert!(lead([0.011, 0.007, lo[2] - 0.02]), "{id} {pick:?}");
            let top = many(&g, own).into_iter().map(|s| s.bounds().1[2]);
            let top = top.fold(0.0, f64::max);
            assert!(top > hi[2], "{id} {pick:?}");
            for [x, y] in [[1.0, 0.1], [-1.0, 0.1], [0.1, 1.0], [0.1, -1.0]] {
                let mut out = (1..200).map(|k| 0.01 * f64::from(k));
                assert!(
                    out.any(|r| lead([r * x, r * y, top - 0.05])),
                    "{id} {pick:?} {x} {y}"
                );
            }
        }
    }
    // One that shines to the front has its cup open to the front.
    let g = part("LED-SIDE-4.5X1.6", "");
    let (die, lead) = (bounds(&g, "die"), one(&g.model.solids, "pin_1"));
    let z = f64::midpoint(die.0[2], die.1[2]) + 0.003;
    assert!(holds(lead, [0.004, die.1[1] + 0.02, z]));
    assert!(lead.bounds().0[1] < die.0[1]);
    assert!(!holds(lead, [0.004, die.0[1] - 0.05, z]));
}

/// FP-BODY-7.23: the die of a ceramic carrier is on the gold floor of the hollow under its lid, and each
/// lead goes on as a finger to the shelf around that, short of the others.
#[test]
fn a_ceramic_carrier_has_fingers_on_a_shelf() {
    for id in ["LCC-20", "MO-041-AB", "MS-014-AH", "MO-082-AA", "MO-114-CA"] {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g = made(&format!("jedec = \"{id}\"\n[inside]\n"), pick).expect("generates");
            let (die, floor) = (bounds(&g, "die"), bounds(&g, "paddle"));
            let lid = bounds(&g, "lid");
            assert!((die.0[2] - floor.1[2]).abs() < 1e-9, "{id} {pick:?}");
            assert!(floor.0[0] < die.0[0] && die.1[0] < floor.1[0], "{id}");
            // Nothing is over the die, up to the lid, nor over the end of a finger.
            let empty = |p: [f64; 3]| !g.model.solids.iter().any(|s| holds(s, p));
            assert!(empty([0.011, 0.007, die.1[2] + 0.02]), "{id} {pick:?}");
            assert!(empty([0.011, 0.007, lid.0[2] - 0.02]), "{id} {pick:?}");
            let pins: BTreeSet<&str> = g.package.leads().map(|(n, _)| n).collect();
            for n in &pins {
                // One piece, from the outside of the package to the shelf.
                let lead = one(&g.model.solids, &format!("pin_{n}"));
                // The long pad of the first lead goes under the floor.
                let up = lead.vertices.iter().filter(|p| p[2] > floor.1[2]);
                let out = |k: usize, v: f64| (v - floor.1[k]).max(floor.0[k] - v);
                let near = up.map(|p| out(0, p[0]).max(out(1, p[1])));
                let near = near.fold(f64::MAX, f64::min);
                let wide = lid.1[0] - floor.1[0];
                assert!(near > 0.0 && near < wide, "{id} {pick:?} {n}: {near}");
            }
            assert!(pins.len() >= 20, "{id}");
        }
    }
    let ring = part("LCC-20", "");
    let seam = one(&ring.model.solids, "seam");
    let (lo, hi) = seam.bounds();
    assert!(!holds(seam, [0.01, 0.02, f64::midpoint(lo[2], hi[2])]));
    let much = made("jedec = \"LCC-20\"\n[inside]\ndie = [6.0, 6.0]", Pick::Nom);
    assert!(matches!(much, Err(Error::Invalid(m)) if m.contains("the die")));
}

/// FP-BODY-7.17: the die of a small DFN lies on what one terminal goes on as, short of the other.
#[test]
fn a_small_dfn_has_its_die_on_a_ledge() {
    let g = part("DFN1006-2", "");
    let (die, own, other) = (bounds(&g, "die"), bounds(&g, "pin_1"), bounds(&g, "pin_2"));
    assert!((die.0[2] - own.1[2]).abs() < 1e-9);
    assert!(own.0[0] < die.0[0] && die.1[0] < own.1[0] && own.1[0] < other.0[0]);
}

/// FP-BODY-7.27: an estimate that does not fit is left out, and a size that the spec gives is an error.
#[test]
fn a_package_without_room_for_the_usual_die_has_no_inside() {
    let thin = "family = { type = 'tab', pins = 2 }\n\
                dims = { A = 0.45, E = 9.9, E1 = 6.1, D = 6.6, L = 1.5, b = 0.8, c = 0.4, e = 4.58, E2 = 5.5, D2 = 5.3 }\n";
    let plain = made(thin, Pick::Nom).expect("generates");
    let spec = Spec::from_toml(thin).expect("a spec").for_analysis();
    let with = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    assert_eq!(with.model, plain.model);
    let notes: Vec<_> = with
        .notes
        .iter()
        .filter(|n| !plain.notes.contains(n))
        .collect();
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].message.contains("no room for the usual die"),
        "{notes:?}"
    );
    assert_eq!(notes[0].code, codes::NO_ROOM_INSIDE);
    let given = made(&format!("{thin}[inside]\ndie_thickness = 0.1"), Pick::Nom);
    assert!(matches!(given, Err(Error::Invalid(m)) if m.contains("0.100 mm thick")));
}
