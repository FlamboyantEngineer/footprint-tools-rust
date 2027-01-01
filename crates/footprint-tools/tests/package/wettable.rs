//! Volumes and wettable surfaces of the elements of a package.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use footprint_tools::component::{self, PinStyles, Role};
use footprint_tools::elements::{
    self, Element, Facing, Finish, Flanks, Kind, Reach, Surface, SurfaceClass,
};
use footprint_tools::solid::{Material, Solid};
use footprint_tools::{Generated, Pick, Spec, generate};

fn from(spec: &Spec) -> (Generated, Vec<Element>) {
    let made = generate(spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let all = elements::of(&made);
    (made, all)
}

fn detailed(id: &str) -> (Generated, Vec<Element>) {
    let spec = Spec::from_toml(&format!("jedec = \"{id}\"")).expect("a spec");
    from(&spec.for_analysis())
}

fn surfaces(id: &str, flanks: Flanks) -> Vec<Surface> {
    let (made, all) = detailed(id);
    elements::wettable(&all, Some(&made.package), flanks)
}

/// The area of the surfaces of a pin that face one way and have one finish.
fn area(all: &[Surface], pin: &str, facing: Facing, finish: Finish) -> f64 {
    let own = |s: &&Surface| s.pin == pin && s.facing == facing && s.finish == finish;
    all.iter().filter(own).map(Surface::area).sum()
}

fn volume(all: &[Element], kind: Kind) -> f64 {
    let volumes = elements::volumes(all);
    let own = all.iter().zip(volumes).filter(|(e, _)| e.kind == kind);
    own.map(|(_, v)| v).sum()
}

fn near(a: f64, b: f64, off: f64) -> bool {
    (a - b).abs() < off
}

/// FP-ELEM-2.1: the die has the volume asked for, and the elements fill the block that they are in.
#[test]
fn volumes_add_up_to_the_package() {
    let spec = Spec::from_toml(
        "jedec = 'QFN-32-5x5-0.5'\n[inside]\ndie = [2.0, 1.5]\ndie_thickness = 0.2",
    );
    let (made, all) = from(&spec.expect("a spec"));
    assert!(near(volume(&all, Kind::Die), 0.6, 1e-6));
    let body = &made.package.body;
    // The pads reach 0.02 mm out of the body, down to the board.
    let block = body.x * body.y * (body.z1 - body.z0);
    let sum: f64 = elements::volumes(&all).iter().sum();
    assert!(sum > block && sum < 1.02 * block, "{sum} {block}");

    let (made, all) = detailed("BGA-256-17x17-1.0");
    let ball = all.iter().find(|e| e.kind == Kind::Ball).expect("a ball");
    let (lo, hi) = ball.solid.bounds();
    let radius = (hi[0] - lo[0]) / 2.0;
    let sphere = 4.0 / 3.0 * PI * radius.powi(3);
    assert!(ball.volume() > ball.solid.volume() && ball.volume() < sphere);
    assert_eq!(made.footprint.lands.len(), 256);
}

/// FP-ELEM-2.1: what leads and the body share without a lead frame counts once.
#[test]
fn shared_space_counts_once() {
    let spec = Spec::from_toml("jedec = 'MS-012-AA'").expect("a spec");
    let (_, plain) = from(&spec);
    let enclosed: f64 = plain.iter().map(Element::volume).sum();
    let shared: f64 = elements::volumes(&plain).iter().sum();
    let (_, inside) = detailed("MS-012-AA");
    let detailed: f64 = elements::volumes(&inside).iter().sum();
    assert!(shared < enclosed - 0.01, "{shared} {enclosed}");
    assert!(
        near(shared, detailed, 1e-3 * detailed),
        "{shared} {detailed}"
    );
}

/// FP-BODY-7.10: the metal of a chip is a coat, and its block goes on under it.
#[test]
fn the_end_caps_of_a_chip_are_thin() {
    for id in ["0201", "0805", "2512"] {
        let (made, all) = detailed(id);
        let metal = volume(&all, Kind::Lead);
        let sum: f64 = elements::volumes(&all).iter().sum();
        assert!(metal < 0.35 * sum, "{id}: {metal} of {sum}");
        let spec = Spec::from_toml(&format!("jedec = \"{id}\"")).expect("a spec");
        let (shown, solid) = from(&spec);
        let whole: f64 = solid.iter().map(Element::volume).sum();
        assert!(near(sum, whole, 1e-3 * whole), "{id}: {sum} {whole}");
        assert!(volume(&solid, Kind::Lead) > 1.3 * metal, "{id}");
        let (own, plain) = (made.model.bounds(), shown.model.bounds());
        for k in 0..2 {
            assert!(near(own.0[k], plain.0[k], 1e-6) && near(own.1[k], plain.1[k], 1e-6));
        }
    }
}

/// FP-ELEM-3.1 to 3.3: a gull wing is wettable all around but for the end that it was cut at.
#[test]
fn a_gull_wing_has_a_bare_tip() {
    let all = surfaces("MS-012-AA", Flanks::Cut);
    let (made, _) = detailed("MS-012-AA");
    let lead = made.package.leads().find(|(n, _)| *n == "3");
    let Some((
        _,
        footprint_tools::package::Lead::GullWing {
            width,
            thickness,
            foot,
            ..
        },
    )) = lead
    else {
        panic!("no gull wing");
    };
    let of = |facing, finish| area(&all, "3", facing, finish);
    assert!(near(of(Facing::Out, Finish::Cut), width * thickness, 1e-6));
    // The foot, and what of the lead is over it.
    assert!(of(Facing::Down, Finish::Plated) > 0.8 * width * foot);
    for facing in [Facing::Out, Facing::In, Facing::Side, Facing::Up] {
        assert!(of(facing, Finish::Plated) > 0.1, "{facing:?}");
    }
    let cut = all.iter().filter(|s| s.finish == Finish::Cut);
    assert_eq!(cut.count(), 8);
    // Nothing of the lead within the body.
    let half = made.package.body.x.min(made.package.body.y) / 2.0;
    let corners = all.iter().flat_map(|s| s.triangles.iter().flatten());
    assert!(corners.into_iter().all(|p| p[0].abs() > 0.9 * half));
}

/// FP-ELEM-3.3: the flank of a no-lead terminal is bare, unless the part has wettable ones.
#[test]
fn flanks_are_wettable_where_the_part_has_such() {
    let [cut, wettable] = [Flanks::Cut, Flanks::Wettable].map(|f| surfaces("QFN-32-5x5-0.5", f));
    let out = |all: &[Surface], finish| area(all, "1", Facing::Out, finish);
    // 0.25 by 0.2 mm.
    assert!(near(out(&cut, Finish::Cut), 0.05, 1e-6) && out(&cut, Finish::Plated) < 1e-9);
    assert!(near(out(&wettable, Finish::Plated), 0.05, 1e-6));
    assert!(wettable.iter().all(|s| s.finish == Finish::Plated));
    let pad = area(&cut, "33", Facing::Down, Finish::Plated);
    assert!(pad > 9.0, "{pad}");
}

/// FP-ELEM-3.3: a lead folded under the body was cut at its inner end, and one through the board below.
#[test]
fn other_leads_are_cut_where_they_end() {
    let folded = surfaces("SMA", Flanks::Cut);
    assert!(area(&folded, "1", Facing::In, Finish::Cut) > 0.1);
    assert!(area(&folded, "1", Facing::Out, Finish::Cut) < 1e-9);
    for id in ["TO-220-3", "DO-41", "TO-39-3"] {
        let all = surfaces(id, Flanks::Cut);
        assert!(area(&all, "1", Facing::Down, Finish::Cut) > 0.1, "{id}");
        assert!(area(&all, "1", Facing::Side, Finish::Plated) > 1.0, "{id}");
    }
    for id in ["0805", "LCC-20", "BGA-256-17x17-1.0"] {
        let all = surfaces(id, Flanks::Cut);
        assert!(all.iter().all(|s| s.finish == Finish::Plated), "{id}");
    }
}

/// FP-ELEM-3.1: the fingers and leads in the hollow of a case are not outside.
#[test]
fn metal_in_a_hollow_is_left_out() {
    let (made, all) = detailed("LCC-20");
    let surfaces = elements::wettable(&all, Some(&made.package), Flanks::Cut);
    let pins: std::collections::BTreeSet<&str> = surfaces.iter().map(|s| s.pin.as_str()).collect();
    assert_eq!(pins.len(), 20);
    let highest = surfaces.iter().map(|s| s.heights()[1]);
    let highest = highest.fold(0.0, f64::max);
    let lead = all.iter().find(|e| e.id == "lead_1").expect("a lead");
    // The finger on the shelf is as far in as no outer surface at its height.
    let inner = |s: &Surface| {
        let up = s.triangles.iter().flatten().filter(|p| p[2] > 0.1);
        up.map(|p| p[0].abs().max(p[1].abs()))
            .fold(f64::MAX, f64::min)
    };
    let reach = surfaces.iter().map(inner).fold(f64::MAX, f64::min);
    let half = made.package.body.x / 2.0;
    assert!(reach > half - 0.6, "{reach} of {half}");
    assert!(highest <= lead.solid.bounds().1[2] + 1e-6);

    let can = surfaces_below("TO-39-3");
    assert!(can < 0.5, "a lead over the header at {can}");
}

/// The highest point of the surfaces of a package.
fn surfaces_below(id: &str) -> f64 {
    let all = surfaces(id, Flanks::Cut);
    all.iter().map(|s| s.heights()[1]).fold(0.0, f64::max)
}

/// FP-ELEM-3.4: the area up to a height is a part of the whole.
#[test]
fn a_joint_wets_what_is_no_higher() {
    let all = surfaces("QFN-32-5x5-0.5", Flanks::Wettable);
    let flank = all.iter().find(|s| s.pin == "1" && s.facing == Facing::Out);
    let flank = flank.expect("a flank");
    let [low, high] = flank.heights();
    assert!(near(low, 0.0, 1e-6) && near(high, 0.2, 1e-6));
    assert!(flank.area_up_to(-0.01).abs() < 1e-12);
    assert!(near(flank.area_up_to(0.05), 0.25 * flank.area(), 1e-6));
    assert!(near(flank.area_up_to(1.0), flank.area(), 1e-12));
}

/// FP-ELEM-3.1: every pin of these packages has metal that solder wets, and no triangle is turned.
#[test]
fn every_pin_can_be_soldered() {
    for id in [
        "MS-018-AA",
        "SOT-23",
        "TO-252-3",
        "0402",
        "DIP-8",
        "LCC-20",
        "CDIP-16",
    ] {
        let (made, all) = detailed(id);
        let surfaces = elements::wettable(&all, Some(&made.package), Flanks::Cut);
        for (pin, _) in made.package.leads() {
            let own = surfaces
                .iter()
                .filter(|s| s.pin == pin && s.finish == Finish::Plated);
            let area: f64 = own.map(Surface::area).sum();
            assert!(area > 0.05, "{id} {pin}: {area}");
        }
        for s in surfaces.iter().filter(|s| s.facing == Facing::Down) {
            for [a, b, c] in &s.triangles {
                let up = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                assert!(up <= 1e-12, "{id} {}", s.element);
            }
        }
    }
}

/// FP-ELEM-3.5: tin comes from the plated surfaces that a joint reaches, and not from bare metal.
#[test]
fn a_joint_takes_up_the_plating_that_it_reaches() {
    let all = surfaces("QFN-32-5x5-0.5", Flanks::Cut);
    let own = || all.iter().filter(|s| s.pin == "1");
    let tin = |z: f64| own().map(|s| s.plating_up_to(z, 0.01)).sum::<f64>();
    let foot = area(&all, "1", Facing::Down, Finish::Plated);
    assert!(near(tin(0.0), 0.01 * foot, 1e-9));
    let wettable = surfaces("QFN-32-5x5-0.5", Flanks::Wettable);
    let flank = wettable
        .iter()
        .filter(|s| s.pin == "1" && s.facing == Facing::Out);
    let more: f64 = flank.map(|s| s.plating_up_to(0.1, 0.01)).sum();
    // Half of a flank of 0.25 by 0.2 mm.
    assert!(near(more, 0.01 * 0.025, 1e-8), "{more}");
    let bare = own().filter(|s| s.finish == Finish::Cut);
    assert!(bare.map(|s| s.plating_up_to(1.0, 0.01)).sum::<f64>().abs() < 1e-15);
}

/// FP-ELEM-3.6: elements that come from no generated package have the same surfaces, less what only the
/// package knows.
#[test]
fn elements_of_any_model_have_surfaces() {
    let (made, all) = detailed("LCC-20");
    let known = elements::wettable(&all, Some(&made.package), Flanks::Cut);
    let unknown = elements::wettable(&all, None, Flanks::Cut);
    let sum = |all: &[Surface]| all.iter().map(Surface::area).sum::<f64>();
    assert!(near(sum(&known), sum(&unknown), 1e-9));

    // A block of plastic on two blocks of metal that somebody else drew.
    let block = |id: &str, kind, pin: Option<&str>, lo, hi| Element {
        id: id.into(),
        kind,
        pin: pin.map(Into::into),
        solid: Solid::cuboid(id, [0.5; 4], Material::Body, lo, hi),
    };
    let own = [
        block("a", Kind::Lead, Some("1"), [0.0; 3], [1.0, 1.0, 0.2]),
        block("b", Kind::Lead, Some("2"), [3.0, 0.0, 0.0], [4.0, 1.0, 0.2]),
        block("c", Kind::Housing, None, [0.0, 0.0, 0.2], [4.0, 1.0, 1.0]),
    ];
    assert!(near(elements::volumes(&own).iter().sum(), 3.6, 1e-9));
    let surfaces = elements::wettable(&own, None, Flanks::Cut);
    assert!(surfaces.iter().all(|s| s.finish == Finish::Plated));
    assert!(near(
        area(&surfaces, "1", Facing::Down, Finish::Plated),
        1.0,
        1e-6
    ));
    assert!(near(
        area(&surfaces, "2", Facing::Side, Finish::Plated),
        0.8,
        1e-6
    ));
    assert_eq!(
        surfaces.iter().filter(|s| s.facing == Facing::Up).count(),
        0
    );
}

/// FP-ELEM-3.7: a joint gets to the top of a gull wing's foot and not to its shoulder.
#[test]
fn the_shoulder_of_a_lead_is_beyond_a_joint() {
    let (made, all) = detailed("MS-012-AA");
    let surfaces = elements::wettable(&all, Some(&made.package), Flanks::Cut);
    let up = |reach: Reach| {
        let own = |s: &&Surface| s.pin == "3" && s.facing == Facing::Up && s.reach == reach;
        let found = surfaces.iter().find(own);
        found.unwrap_or_else(|| panic!("no top {reach:?}"))
    };
    let (foot, shoulder) = (up(Reach::Joint), up(Reach::Beyond));
    // The foot is 0.175 mm thick, and the shoulder over 0.6 mm up.
    assert!(foot.heights()[0] < 0.2 && foot.heights()[1] < 0.3);
    assert!(shoulder.heights()[0] > 0.6, "{:?}", shoulder.heights());
    // Nor to the underside of the shoulder.
    let down = |s: &&Surface| s.pin == "3" && s.facing == Facing::Down && s.reach == Reach::Joint;
    let under = surfaces.iter().find(down).expect("a foot").heights();
    assert!(under[1] < 0.3, "{under:?}");
    assert!(foot.plating_up_to(10.0, 0.01) > 0.001);
    assert!(shoulder.plating_up_to(10.0, 0.01).abs() < 1e-15);
    // Nothing is lost or counted twice where a surface is split.
    let own = |s: &&Surface| s.pin == "3";
    let sum: f64 = surfaces.iter().filter(own).map(Surface::area).sum();
    let plain = elements::wettable(&all, None, Flanks::Cut);
    let whole: f64 = plain.iter().filter(own).map(Surface::area).sum();
    assert!(near(sum, whole, 1e-6), "{sum} {whole}");
    assert!(plain.iter().all(|s| s.reach == Reach::Joint));
}

/// FP-ELEM-3.7: the same for leads bent under the body and pins through the board, and all of a part whose
/// metal is at the board.
#[test]
fn other_contacts_have_their_own_limit() {
    let far = |id: &str| -> Vec<Surface> {
        let all = surfaces(id, Flanks::Cut).into_iter();
        all.filter(|s| s.reach == Reach::Beyond).collect()
    };
    for id in ["SMA", "MS-018-AA"] {
        let beyond = far(id);
        assert!(beyond.iter().any(|s| s.facing == Facing::Up), "{id}");
        assert!(beyond.iter().all(|s| s.heights()[0] > 0.5), "{id}");
    }
    for id in ["TO-220-3", "DIP-8", "DO-41"] {
        let beyond = far(id);
        assert!(beyond.iter().any(|s| s.facing == Facing::Side), "{id}");
        assert!(beyond.iter().all(|s| s.heights()[0] > -1e-9), "{id}");
    }
    for id in ["0805", "QFN-32-5x5-0.5", "LCC-20", "BGA-256-17x17-1.0"] {
        assert_eq!(far(id), [], "{id}");
    }
}

/// FP-ELEM-3.2: the facets in the middle of round edges go the same way at every edge, so that a chip has as
/// much metal above as below, and the same at both ends.
#[test]
fn a_chip_has_the_same_surfaces_all_around() {
    for id in ["0201", "0402", "0805", "1206", "2512"] {
        let all = surfaces(id, Flanks::Cut);
        let of = |pin, facing| area(&all, pin, facing, Finish::Plated);
        assert!(
            near(of("1", Facing::Down), of("1", Facing::Up), 1e-6),
            "{id}"
        );
        for facing in [Facing::Down, Facing::Out, Facing::Side, Facing::Up] {
            assert!(
                near(of("1", facing), of("2", facing), 1e-6),
                "{id} {facing:?}"
            );
        }
    }
}

/// FP-ELEM-3.8 and FP-COMP-8.6: a view for hosts has each surface once, in the color of its class and
/// with its pin, and the rest of the package around them.
#[test]
fn surfaces_are_drawn_by_class() {
    for id in ["MS-012-AA", "0603", "QFN-32-5x5-0.5", "BGA-256-17x17-1.0"] {
        let (made, all) = detailed(id);
        let own = elements::wettable(&all, Some(&made.package), Flanks::Cut);
        let view = component::wettable(&all, &own, SurfaceClass::color);
        for (s, m) in own.iter().zip(&view.meshes) {
            assert_eq!(m.contact.as_ref(), Some(&s.pin), "{id}");
            assert_eq!(m.finish.color, s.class().color(), "{id}");
            assert_eq!(m.mesh.indices.len(), 3 * s.triangles.len(), "{id}");
        }
        let rest = view.meshes.get(own.len()..).expect("a body");
        assert!(rest.iter().any(|m| m.role == Some(Role::Body)), "{id}");
        assert!(rest.iter().all(|m| m.contact.is_none()), "{id}");
        for (k, least) in view.bounds[0].iter().enumerate() {
            let lo = all.iter().map(|e| e.solid.bounds().0[k]);
            let lo = lo.fold(f64::INFINITY, f64::min);
            assert!(near(*least, lo, 1e-6), "{id}");
        }
    }
    let (made, all) = detailed("MS-012-AA");
    let own = elements::wettable(&all, Some(&made.package), Flanks::Cut);
    let classes = |s: &&Surface| s.pin == "6" && s.class() == SurfaceClass::Beyond;
    assert!(own.iter().filter(classes).all(|s| s.reach == Reach::Beyond));
    assert!(own.iter().any(|s| s.class() == SurfaceClass::Cut));
    // Seen from above, the end of the foot of pin 6 is what solder gets to, and the shoulder is not.
    let view = component::wettable(&all, &own, SurfaceClass::color);
    let from_above = |x: f64| {
        let hit = view.pick(&PinStyles::default(), [x, -0.635, 9.0], [0.0, 0.0, -1.0]);
        hit.map(|m| (m.contact.clone(), m.finish.color))
    };
    let pin = Some("6".to_owned());
    let (up, beyond) = (SurfaceClass::Up.color(), SurfaceClass::Beyond.color());
    assert_eq!(from_above(2.85), Some((pin.clone(), up)));
    assert_eq!(from_above(2.05), Some((pin, beyond)));
}

/// The surfaces of an element, by what they are, with their areas.
fn classes(all: &[Surface], element: &str) -> BTreeMap<String, f64> {
    let mut found = BTreeMap::new();
    for s in all.iter().filter(|s| s.element == element) {
        *found
            .entry(format!("{:?} {:?} {:?}", s.facing, s.finish, s.reach))
            .or_default() += s.area();
    }
    found
}

fn same(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) -> bool {
    !a.is_empty()
        && a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((p, x), (q, y))| p == q && near(*x, *y, 1e-6))
}

/// FP-ELEM-3.7: no metal over the board is in reach of a joint where its lead goes through, with the pieces
/// of the lead apart or one.
#[test]
fn the_shoulder_of_a_through_hole_lead_is_out_of_reach() {
    let dip = "family = { type = 'dual_in_line', pins = 8 }\n\
               dims = { e = 2.54, eA = 7.62, b = 0.46, c = 0.25, E1 = 6.35, D = 10, A = 4.5 }\n";
    for inside in ["", "[inside]\n"] {
        let (made, all) = from(&Spec::from_toml(&format!("{dip}{inside}")).expect("a spec"));
        let found = elements::wettable(&all, Some(&made.package), Flanks::Cut);
        let over = |reach: Reach| {
            let own = found
                .iter()
                .filter(move |s| s.pin == "1" && s.reach == reach);
            own.map(|s| s.area() - s.area_up_to(1e-9)).sum::<f64>()
        };
        assert!(over(Reach::Joint) < 1e-6, "{inside} {}", over(Reach::Joint));
        assert!(over(Reach::Beyond) > 3.0);
    }
}

/// FP-ELEM-1.1, 3.3 and 3.7: a lead with the number of another, or of the exposed pad, is what it is.
#[test]
fn leads_of_one_number_keep_their_own_surfaces() {
    let gull = "family = { type = 'gull_wing_dual', pins = 8 }\n\
                dims = { e = 1.27, b = 0.4, L = 0.6, E = 6, E1 = 3.9, D = 4.9, A = 1.6, D2 = 3, E2 = 2.4 }\n\
                pins.exposed.number = '4'\n";
    for inside in ["", "[inside]\n"] {
        let (made, all) = from(&Spec::from_toml(&format!("{gull}{inside}")).expect("a spec"));
        let found = elements::wettable(&all, Some(&made.package), Flanks::Cut);
        let kinds: Vec<(&str, Kind)> = (all.iter().filter(|e| e.pin.as_deref() == Some("4")))
            .map(|e| (e.id.as_str(), e.kind))
            .collect();
        assert!(
            kinds.len() == 2
                && kinds.contains(&("lead_4", Kind::Lead))
                && kinds.contains(&("pad_4", Kind::Pad)),
            "{kinds:?}"
        );
        let [third, fourth] = ["lead_3", "lead_4"].map(|n| classes(&found, n));
        assert!(same(&third, &fourth), "{third:?} {fourth:?}");
    }
    let row = "family = { type = 'single_in_line', pins = 3 }\n\
               dims = { e = 2.54, b = 0.5, c = 0.3, D = 8, E1 = 3, A = 6 }\n\
               pins.rename = { '3' = '1' }";
    let (made, all) = from(&Spec::from_toml(row).expect("a spec"));
    let found = elements::wettable(&all, Some(&made.package), Flanks::Cut);
    let [first, third] = ["lead_1", "lead_1_2"].map(|n| classes(&found, n));
    assert!(same(&first, &third), "{first:?} {third:?}");
}
