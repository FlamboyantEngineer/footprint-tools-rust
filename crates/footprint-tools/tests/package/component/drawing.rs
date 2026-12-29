//! From dimensions to solids.

use ecad_model::geometry::{Point, Size};
use footprint_tools::Pick;
use footprint_tools::component::{
    Datum, Dimension, Drawing, Error, Feature, Geometry, Primitive, Role, Rule, Selection, Shape,
    Subject, Template, build, validate,
};
use footprint_tools::explicit::Contact;

use super::fixture::{
    SOLIDS, all, bga, chip, custom, header, made, mini4, nominal, qfn, qfp, shape, soic,
};

fn block(min: [i64; 3], max: [i64; 3]) -> Shape {
    Shape::Block { min, max }
}

type Change<T> = fn(&mut T);
type Case<T, S> = (Change<T>, Rule, S);

/// The error of a change to a drawing.
fn refused(mut d: Drawing, change: impl FnOnce(&mut Drawing)) -> Error {
    change(&mut d);
    build(&d, &nominal()).expect_err("must be refused")
}

fn contact(id: &str) -> Subject {
    Subject::Contact(id.into())
}

fn dimension(id: &str) -> Subject {
    Subject::Dimension(id.into())
}

fn solid(name: &str) -> Subject {
    Subject::Solid(name.into())
}

#[test]
fn every_drawing_builds_at_every_pick() {
    for pick in Pick::ALL {
        let (mut contacts, mut solids) = (0, 0);
        for (d, count) in all().iter().zip(SOLIDS) {
            let selection = Selection::Pick(pick);
            let g = build(d, &selection).unwrap_or_else(|e| panic!("{} {pick:?}: {e}", d.name));
            assert_eq!(build(d, &selection).as_ref(), Ok(&g), "{}", d.name);
            assert_eq!(validate(d, &selection, &g), Ok(()), "{}", d.name);
            assert_eq!(g.solids.len(), count, "{}", d.name);
            assert_eq!((&g.name, &g.first_contact), (&d.name, &d.first_contact));
            assert_eq!(g.contacts, d.contacts);
            contacts += g.contacts.len();
            solids += count;

            // The body comes first, then each contact's features in contact order.
            assert_eq!(
                (g.solids[0].name.as_str(), g.solids[0].role),
                ("body", Role::Body)
            );
            let housing = g.solids.iter().take_while(|s| s.role == Role::Body).count();
            let mut order: Vec<&str> = Vec::new();
            for s in &g.solids[housing..] {
                let id = s.contact.as_deref().expect("a contact");
                assert!(s.name.starts_with(&format!("pin-{id}-")), "{}", s.name);
                if order.last() != Some(&id) {
                    order.push(id);
                }
            }
            let ids: Vec<&str> = d.contacts.iter().map(|c| c.id.as_str()).collect();
            assert_eq!(order, ids, "{}", d.name);

            // Contacts stay where they are; the largest package encloses the others.
            for c in &d.contacts {
                let seat = (g.solids.iter())
                    .find(|s| s.contact.as_ref() == Some(&c.id))
                    .expect("a seat");
                let [lo, hi] = seat.shape.bounds();
                let middle = [0, 1].map(|k| i64::midpoint(lo[k], hi[k]));
                assert_eq!(middle, [c.center.x, c.center.y], "{} {}", d.name, c.id);
            }
            let [lo, hi] = g.bounds();
            let largest = build(d, &Selection::Pick(Pick::Max)).expect("builds");
            let [least, most] = largest.bounds();
            assert!((0..3).all(|k| least[k] <= lo[k] && hi[k] <= most[k]));
            let height = match pick {
                Pick::Min => -40_000,
                Pick::Nom => 0,
                Pick::Max => 40_000,
            };
            let drawn = made(d).bounds()[1][2];
            assert_eq!(hi[2], drawn + height, "{}", d.name);
        }
        assert_eq!((contacts, solids), (87, 197), "{pick:?}");
    }
}

#[test]
fn formed_leads_are_a_foot_a_riser_and_a_shoulder() {
    let g = made(&mini4());
    // The shoulder is in the middle of the body: (0.1 + 0.85 - 0.06) / 2.
    assert_eq!(
        shape(&g, "pin-1-foot"),
        block([-1_500_000, 320_000, 0], [-1_100_000, 680_000, 60_000])
    );
    assert_eq!(
        shape(&g, "pin-1-riser"),
        block(
            [-1_160_000, 320_000, 60_000],
            [-1_100_000, 680_000, 505_000]
        )
    );
    assert_eq!(
        shape(&g, "pin-1-shoulder"),
        block(
            [-1_100_000, 320_000, 445_000],
            [-1_000_000, 680_000, 505_000]
        )
    );
    // The top row of a QFP: turned a quarter.
    let g = made(&qfp());
    assert_eq!(
        shape(&g, "pin-25-foot"),
        block([2_630_000, 3_950_000, 0], [2_970_000, 4_650_000, 120_000])
    );
}

#[test]
fn a_dimension_changes_its_own_feature_only() {
    let d = soic();
    let nominal = made(&d);
    let wide = build(&d, &custom(&[("body_width", 3_910_000)])).expect("builds");
    let foot = block([-3_040_000, 1_705_000, 0], [-2_360_000, 2_105_000, 120_000]);
    for g in [&nominal, &wide] {
        assert_eq!(shape(g, "pin-1-foot"), foot);
        assert_eq!(shape(g, "pin-1-riser"), shape(&nominal, "pin-1-riser"));
        let next = shape(g, "pin-2-foot").bounds()[0][1];
        assert_eq!(foot.bounds()[0][1] - next, 1_270_000);
    }
    assert_eq!(shape(&wide, "pin-1-shoulder").bounds()[1][0], -1_955_000);
    assert_eq!(wide.dimensions["body_width"], 3_910_000);
    assert_eq!(wide.dimensions["height"], 1_600_000);
}

#[test]
fn flanks_pads_balls_and_posts_are_exact() {
    let g = made(&qfn());
    assert_eq!(
        shape(&g, "pin-17-exposed"),
        block([-1_000_000, -1_000_000, 0], [1_000_000, 1_000_000, 100_000])
    );
    assert_eq!(
        shape(&g, "pin-5-flank"),
        block([-850_000, -2_025_000, 0], [-650_000, -1_575_000, 100_000])
    );
    assert_eq!(g.solids[17].role, Role::ExposedPad);

    let g = made(&bga());
    assert_eq!(
        shape(&g, "pin-A1-ball"),
        Shape::Sphere {
            center: [-1_200_000, 1_200_000, 200_000],
            radius: 200_000
        }
    );
    assert_eq!(shape(&g, "body").bounds()[0][2], 400_000);

    let g = made(&chip("Passive"));
    assert_eq!(
        shape(&g, "pin-2-contact"),
        block([550_000, -350_000, 0], [950_000, 350_000, 100_000])
    );
    assert_eq!(
        shape(&g, "pin-2-cap"),
        block([800_000, -350_000, 100_000], [950_000, 350_000, 600_000])
    );

    let g = made(&header());
    assert_eq!(
        shape(&g, "pin-6-post"),
        block(
            [1_020_000, -2_790_000, -3_000_000],
            [1_520_000, -2_290_000, 8_500_000]
        )
    );
    let names: Vec<&str> = g.solids[..11].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "body",
            "body-left",
            "body-left-0",
            "body-left-1",
            "body-left-2",
            "body-left-3",
            "body-right",
            "body-right-0",
            "body-right-1",
            "body-right-2",
            "body-right-3"
        ]
    );
    let housing: i128 = (g.solids[..11].iter())
        .map(|s| {
            let [lo, hi] = s.shape.bounds();
            (0..3).map(|k| i128::from(hi[k] - lo[k])).product::<i128>()
        })
        .sum();
    assert_eq!(
        housing,
        (5_080_000 * 7_620_000 - 6 * 500_000_i128.pow(2)) * 2_500_000
    );
}

/// A header is not limited to three rows, nor formed leads to fully populated ones.
#[test]
fn templates_take_other_contact_counts() {
    let mut d = header();
    let post = |i: i64| {
        let at = Point::new(
            -1_270_000 + i % 2 * 2_540_000,
            1_270_000 - i / 2 * 2_540_000,
        );
        Contact::rect(format!("P{i}"), at, Size::new(500_000, 500_000), 20_000)
    };
    d.contacts = (0..4).map(post).collect();
    d.first_contact = "P0".into();
    d.dimensions[1] = Dimension::bilateral("body_depth", 5_080_000, 20_000).expect("known");
    let g = made(&d);
    assert_eq!(g.solids.len(), 9 + 4);
    assert_eq!(validate(&d, &nominal(), &g), Ok(()));

    // Without pin 2, and with ids that are not numbers.
    let mut d = soic();
    d.contacts.remove(1);
    d.contacts[1].id = "03".into();
    assert_eq!(made(&d).solids[4].name, "pin-03-foot");

    // Longer than wide: the end contacts are nearer the end than the side, and still on it.
    let mut d = soic();
    for (c, y) in d.contacts.iter_mut().zip([9, 3, -3, -9, -9, -3, 3, 9]) {
        c.center.y = y * 635_000;
    }
    d.dimensions[1] = Dimension::bilateral("body_depth", 12_400_000, 20_000).expect("known");
    let g = made(&d);
    assert_eq!(shape(&g, "pin-1-foot").bounds()[0][0], -3_040_000);
}

#[test]
fn limits_hold_alone_and_together() {
    let d = mini4();
    let select = |values: &[(&str, i64)]| build(&d, &custom(values)).map(|_| ());
    assert_eq!(select(&[("height", 890_000)]), Ok(()));
    assert_eq!(select(&[("standoff", 90_000)]), Ok(()));
    assert_eq!(
        select(&[("height", 890_000), ("standoff", 110_000)]),
        Ok(())
    );
    let e = select(&[("height", 890_000), ("standoff", 90_000)]).expect_err("too thick a body");
    assert_eq!(
        (e.rule, e.subject, e.other),
        (
            Rule::Dependency,
            dimension("height"),
            Some(dimension("standoff"))
        )
    );
    for (values, rule) in [
        (&[][..], Rule::Selection),
        (&[("body_width", 1_960_000)], Rule::Selection),
        (&[("body_width", 2_000_001)], Rule::Selection),
        (&[("pitch", 1_010_000)], Rule::Selection),
        (&[("height", i64::MAX)], Rule::Selection),
        (&[("height", i64::MIN)], Rule::Selection),
        (&[("scale", 2)], Rule::Unknown),
    ] {
        let e = select(values).expect_err("must be refused");
        assert_eq!(e.rule, rule, "{values:?}: {e}");
    }
}

#[test]
fn extreme_readings_are_refused() {
    let cases = [
        ([3, 2, 4], Rule::Limits),
        ([1, 5, 4], Rule::Limits),
        ([-1, 2, 4], Rule::Range),
        ([1, 2, i64::MAX], Rule::Range),
        ([i64::MIN, 2, 4], Rule::Range),
    ];
    for (readings, rule) in cases {
        let e = refused(soic(), |d| d.dimensions[0].readings = readings);
        assert_eq!((e.rule, e.subject), (rule, dimension("body_width")));
    }
    // Tolerances that would leave the range of the numbers.
    let wide = Dimension::bilateral("height", i64::MAX, i64::MAX).expect("known");
    assert_eq!(wide.limits().expect_err("too large").rule, Rule::Range);
    let e = refused(soic(), |d| d.dimensions[3].readings[2] = 1_300_000);
    assert_eq!((e.rule, e.subject), (Rule::Limits, dimension("pitch")));
}

#[test]
fn dimensions_are_the_templates() {
    let rule = |change: fn(&mut Drawing)| refused(soic(), change).rule;
    assert_eq!(rule(|d| drop(d.dimensions.pop())), Rule::Missing);
    assert_eq!(
        rule(|d| d.dimensions[8] = d.dimensions[7].clone()),
        Rule::Duplicate
    );
    assert_eq!(
        rule(|d| d.dimensions[8].id = "ball_diameter".into()),
        Rule::Unknown
    );
    assert_eq!(
        rule(|d| {
            let more = d.dimensions.clone();
            d.dimensions.extend(more);
        }),
        Rule::Count
    );
    assert_eq!(
        Dimension::basic("scale", 1).expect_err("unknown").rule,
        Rule::Unknown
    );
    // Dependencies.
    let with = |id: &str, min, max| {
        let id = id.to_owned();
        refused(soic(), move |d| {
            d.dimensions[2] = d.dimensions[2].clone().minus(id, min, max);
        })
        .rule
    };
    assert_eq!(with("height", 0, 0), Rule::Unknown);
    assert_eq!(with("nothing", 0, 0), Rule::Unknown);
    assert_eq!(with("standoff", 0, 2_000_000), Rule::Duplicate);
    assert_eq!(with("pitch", 1, 0), Rule::Limits);
    assert_eq!(with("pitch", i64::MIN, 0), Rule::Dependency);
}

#[test]
fn contacts_must_be_whole_and_belong_to_the_template() {
    let cases: [Case<Drawing, Subject>; 11] = [
        (|d| d.contacts[2].id = " ".into(), Rule::Name, contact(" ")),
        (
            |d| d.contacts[2].id = "x".repeat(65),
            Rule::Name,
            Subject::Drawing,
        ),
        (
            |d| d.contacts[2].id = "1".into(),
            Rule::Duplicate,
            contact("1"),
        ),
        (
            |d| d.first_contact = "01".into(),
            Rule::Missing,
            Subject::Drawing,
        ),
        (|d| d.contacts.clear(), Rule::Count, Subject::Drawing),
        (
            |d| d.contacts[0].center.x = i64::MIN,
            Rule::Range,
            contact("1"),
        ),
        (
            |d| d.contacts[0].size.width = i64::MAX,
            Rule::Range,
            contact("1"),
        ),
        (
            |d| d.contacts[0].tolerance = 200_000,
            Rule::Range,
            contact("1"),
        ),
        // Off the pitch, over the body, and not as large as the dimensions say.
        (|d| d.contacts[1].center.y += 2, Rule::Layout, contact("2")),
        (
            |d| d.contacts[1].center = Point::ZERO,
            Rule::Layout,
            contact("2"),
        ),
        (
            |d| d.contacts[1].size.width += 100_000,
            Rule::Seating,
            solid("pin-2-foot"),
        ),
    ];
    for (i, (change, rule, subject)) in cases.into_iter().enumerate() {
        let e = refused(soic(), change);
        assert_eq!((e.rule, &e.subject), (rule, &subject), "case {i}: {e}");
    }
    let e = refused(soic(), |d| d.exposed_contact = Some("1".into()));
    assert_eq!(e.rule, Rule::Layout);
    let e = refused(qfn(), |d| d.exposed_contact = Some("18".into()));
    assert_eq!(e.rule, Rule::Unknown);
    // Contact 17 has no side when it is not said to be the exposed pad.
    let e = refused(qfn(), |d| {
        d.exposed_contact = None;
        d.dimensions.pop();
    });
    assert_eq!((e.rule, e.subject), (Rule::Layout, contact("17")));
    let e = refused(bga(), |d| d.contacts[5].center.x += 2);
    assert_eq!((e.rule, e.subject), (Rule::Layout, contact("B2")));
    let e = refused(bga(), |d| {
        d.contacts[0] = Contact::rect("A1", d.contacts[0].center, d.contacts[0].size, 20_000);
    });
    assert_eq!((e.rule, e.subject), (Rule::Layout, contact("A1")));
    let e = refused(header(), |d| drop(d.contacts.pop()));
    assert_eq!(e.rule, Rule::Layout);
    let e = refused(chip("Passive"), |d| {
        d.dimensions[3] = Dimension::basic("pitch", 1_400_000).expect("known");
    });
    assert_eq!((e.rule, e.subject), (Rule::Layout, dimension("pitch")));
}

#[test]
fn dimensions_that_make_no_package_are_refused() {
    let set = |d: &mut Drawing, id: &str, value| {
        let old = d.dimensions.iter_mut().find(|x| x.id == id).expect("there");
        *old = Dimension::basic(id, value).expect("known");
    };
    let e = refused(soic(), |d| set(d, "coplanarity", 100_000));
    assert_eq!(
        (e.rule, e.subject),
        (Rule::Layout, dimension("coplanarity"))
    );
    let e = refused(soic(), |d| set(d, "pitch", 0));
    assert_eq!((e.rule, e.subject), (Rule::Layout, dimension("pitch")));
    let e = refused(soic(), |d| set(d, "lead_thickness", 800_000));
    assert_eq!(
        (e.rule, e.subject),
        (Rule::Layout, dimension("lead_thickness"))
    );
    // A body up to the feet leaves no shoulder; one past them runs into the leads.
    let e = refused(soic(), |d| set(d, "body_width", 4_720_000));
    assert_eq!((e.rule, e.subject), (Rule::Shape, solid("pin-1-shoulder")));
    // Under the body instead of on it, a height below the standoff.
    let e = refused(soic(), |d| {
        set(d, "height", 100_000);
    });
    assert_eq!((e.rule, e.subject), (Rule::Shape, solid("body")));
    let e = refused(soic(), |d| d.reach = 3_000_000);
    assert_eq!((e.rule, e.subject), (Rule::Range, solid("pin-1-foot")));
}

fn mutated(d: &Drawing, change: impl FnOnce(&mut Geometry)) -> Error {
    let mut g = made(d);
    change(&mut g);
    validate(d, &nominal(), &g).expect_err("must be refused")
}

fn shift(s: &mut Primitive, by: [i64; 3]) {
    match &mut s.shape {
        Shape::Block { min, max } => {
            for k in 0..3 {
                min[k] += by[k];
                max[k] += by[k];
            }
        }
        Shape::Sphere { center, .. } => {
            for k in 0..3 {
                center[k] += by[k];
            }
        }
    }
}

#[test]
fn changed_geometry_is_found() {
    let d = chip("Passive");
    // body, pin-1-contact, pin-1-cap, pin-2-contact, pin-2-cap
    let cases: Vec<(&str, Change<Geometry>, Rule)> = vec![
        ("renamed", |g| g.name = "Other".into(), Rule::Identity),
        ("revision", |g| g.revision = "B".into(), Rule::Identity),
        (
            "first contact",
            |g| g.first_contact = "2".into(),
            Rule::Identity,
        ),
        ("contacts", |g| g.contacts.reverse(), Rule::Identity),
        (
            "dimension",
            |g| *g.dimensions.get_mut("height").expect("there") += 2,
            Rule::Identity,
        ),
        ("empty", |g| g.solids.clear(), Rule::Count),
        ("no contact 2", |g| g.solids.truncate(3), Rule::Datum),
        (
            "moved cap",
            |g| shift(&mut g.solids[2], [0, 2, 0]),
            Rule::Differs,
        ),
        (
            "detached cap",
            |g| shift(&mut g.solids[2], [0, 0, -700_000]),
            Rule::Datum,
        ),
        (
            "moved contact",
            |g| shift(&mut g.solids[1], [0, 2, 0]),
            Rule::Seating,
        ),
        (
            "lifted package",
            |g| g.solids.iter_mut().for_each(|s| shift(s, [0, 0, 2])),
            Rule::Datum,
        ),
        (
            "shifted package",
            |g| g.solids.iter_mut().for_each(|s| shift(s, [2, 0, 0])),
            Rule::Datum,
        ),
        ("order", |g| g.solids.swap(1, 2), Rule::Differs),
        ("body last", |g| g.solids.rotate_left(1), Rule::Identity),
        (
            "name twice",
            |g| g.solids[2].name = "pin-1-contact".into(),
            Rule::Duplicate,
        ),
        (
            "swapped pins",
            |g| {
                g.solids[1].contact = Some("2".into());
                g.solids[3].contact = Some("1".into());
            },
            Rule::Seating,
        ),
        (
            "unknown pin",
            |g| g.solids[2].contact = Some("3".into()),
            Rule::Unknown,
        ),
        (
            "unbound terminal",
            |g| g.solids[2].contact = None,
            Rule::Shape,
        ),
        (
            "bound body",
            |g| g.solids[0].contact = Some("1".into()),
            Rule::Shape,
        ),
        (
            "wrong role",
            |g| g.solids[1].role = Role::ExposedPad,
            Rule::Identity,
        ),
        (
            "a copy of the body",
            |g| {
                let mut s = g.solids[0].clone();
                s.name = "body-2".into();
                g.solids.push(s);
            },
            Rule::Penetration,
        ),
        (
            "flat cap",
            |g| {
                if let Shape::Block { min, max } = &mut g.solids[2].shape {
                    max[2] = min[2];
                }
            },
            Rule::Shape,
        ),
        (
            "extreme cap",
            |g| {
                g.solids[2].shape = block([i64::MIN; 3], [i64::MAX; 3]);
            },
            Rule::Range,
        ),
        (
            "extreme ball",
            |g| {
                g.solids[2].role = Role::Ball;
                g.solids[2].shape = Shape::Sphere {
                    center: [i64::MIN; 3],
                    radius: i64::MAX,
                };
            },
            Rule::Range,
        ),
    ];
    for (what, change, rule) in cases {
        let e = mutated(&d, change);
        assert_eq!(e.rule, rule, "{what}: {e}");
    }
}

#[test]
fn loose_and_shorted_features_are_named() {
    // A web of the header's housing, moved off its strip but still apart from the posts.
    let d = header();
    let e = mutated(&d, |g| {
        let web = &mut g.solids[3].shape;
        if let Shape::Block { min, max } = web {
            min[0] += 100_000;
            max[0] -= 100_000;
            min[1] += 100_000;
            max[1] -= 100_000;
        }
    });
    assert_eq!((e.rule, e.subject), (Rule::Detached, solid("body-left-1")));

    // Pin 1's foot reaches pin 2's: wide enough to share a face.
    let d = mini4();
    let e = mutated(&d, |g| {
        let mut bridge = g.solids[1].clone();
        bridge.name = "pin-1-bridge".into();
        bridge.shape = block(
            [-1_500_000, -320_000, 10_000],
            [-1_100_000, 320_000, 60_000],
        );
        g.solids.push(bridge);
    });
    assert_eq!(e.rule, Rule::Short, "{e}");
    assert_eq!(e.other, Some(solid("pin-1-bridge")));

    // A ball a nanometre too high runs into the body; one that is gone is missed.
    let d = bga();
    let e = mutated(&d, |g| {
        if let Shape::Sphere { radius, .. } = &mut g.solids[1].shape {
            *radius += 1;
        }
    });
    assert_eq!(e.rule, Rule::Datum, "{e}");
    let e = mutated(&d, |g| drop(g.solids.remove(6)));
    assert_eq!((e.rule, e.subject), (Rule::Missing, contact("B2")));
    let e = mutated(&d, |g| {
        let mut s = g.solids[0].clone();
        s.name = "lid".into();
        s.shape = block([0, 0, 0], [10, 10, 10]);
        g.solids.push(s);
    });
    assert_eq!((e.rule, e.subject), (Rule::Detached, solid("lid")));
}

#[test]
fn drawings_need_a_name_and_a_bounded_reach() {
    assert_eq!(refused(qfp(), |d| d.name.clear()).rule, Rule::Name);
    assert_eq!(refused(qfp(), |d| d.reach = i64::MAX).rule, Rule::Range);
    assert_eq!(refused(qfp(), |d| d.reach = 0).rule, Rule::Range);
    // Another template's dimensions.
    let e = refused(qfp(), |d| d.template = Template::NoLead);
    assert_eq!((e.rule, e.subject), (Rule::Unknown, dimension("standoff")));
}

/// FP-COMP-2.1: an exposed pad with two sides, on a drawing that gives no coplanarity.
#[test]
fn an_exposed_pad_has_two_sides() {
    let d = super::fixture::dfn();
    let g = made(&d);
    let pad = g.solids.iter().find(|s| s.role == Role::ExposedPad);
    let [lo, hi] = pad.expect("a pad").shape.bounds();
    assert_eq!([hi[0] - lo[0], hi[1] - lo[1]], [1_600_000, 2_400_000]);
    // One of the sides alone, or the side of a square besides, is no pad.
    let e = refused(super::fixture::dfn(), |d| drop(d.dimensions.pop()));
    assert_eq!(
        (e.rule, e.subject),
        (Rule::Missing, dimension("exposed_depth"))
    );
    let e = refused(super::fixture::dfn(), |d| {
        let side = Dimension::basic("exposed_side", 1_600_000);
        d.dimensions.push(side.expect("known"));
    });
    assert_eq!(e.rule, Rule::Count);
}

/// FP-COMP-2.2: an id says what the dimension is.
#[test]
fn a_dimension_knows_its_feature_and_datum() {
    let mut d = Dimension::basic("standoff", 100_000).expect("known");
    assert_eq!(
        (d.feature(), d.datum()),
        (Some(Feature::Body), Some(Datum::SeatingPlane))
    );
    d.id = "scale".into();
    assert_eq!((d.feature(), d.datum()), (None, None));
}
