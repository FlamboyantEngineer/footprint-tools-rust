//! The explicit profile: reference boards, independent figures and refusals.

mod board;
mod colors;
mod drawing;
mod edit;
mod fit;
mod fixture;

use ecad_model::Board;
use ecad_model::board::{Drill, Hole, KeepOut, Pad, PadShape};
use ecad_model::geometry::{Contour, Coord, PathSegment, Point, Point3, Polygon, Shape, Size};
use ecad_model::layer::{Layer, LayerSpan, Side};
use fixture::{spec, vectors};
use footprint_tools::explicit::{
    self, Contact, Error, Land, Mounting, Paste, Population, Rule, Spec, Subject, Window,
};

const FITTED: Population = Population::Populated;
const DNP: Population = Population::DoNotPopulate;

fn build(s: &Spec) -> Board {
    explicit::build(s, FITTED).unwrap_or_else(|e| panic!("{e}"))
}

/// The error of a spec, the same whether the part is fitted or not.
fn refused(s: &Spec) -> Error {
    let e = explicit::build(s, FITTED).expect_err("must be refused");
    assert_eq!(explicit::build(s, DNP), Err(e.clone()));
    e
}

fn p(x: Coord, y: Coord) -> Point {
    Point::new(x, y)
}

fn ring(points: &[(Coord, Coord)]) -> Contour {
    Contour::from_points(&points.iter().map(|(x, y)| p(*x, *y)).collect::<Vec<_>>())
}

fn rect(w: Coord, h: Coord) -> Contour {
    Contour::rect(p(-w / 2, -h / 2), p(w / 2, h / 2))
}

fn windows(l: &mut Land) -> &mut Vec<Window> {
    match &mut l.paste {
        Paste::Windows(w) => w,
        other => panic!("{other:?}"),
    }
}

fn pads<'a>(b: &'a Board, number: &'a str) -> impl Iterator<Item = &'a Pad> {
    b.pads.iter().filter(move |p| p.number == number)
}

// Reference boards.

#[test]
fn reference_boards_are_reproduced_exactly() {
    let vectors = vectors();
    assert_eq!(vectors.len(), 13);
    for v in &vectors {
        let input = v.spec();
        for (population, expected) in [(FITTED, &v.populated), (DNP, &v.dnp)] {
            let what = format!("{} {population:?}", v.case);
            let first =
                explicit::build(&input, population).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(&first, expected, "{what}");
            // Also the bytes, which tell -0.0 from 0.0 and an omitted field from a null one.
            let bytes = |b: &Board| serde_json::to_string(b).expect("a board");
            assert_eq!(bytes(&first), bytes(expected), "{what}");
            let again = explicit::build(&input, population).expect("twice");
            assert_eq!(bytes(&again), bytes(&first), "{what}");
            explicit::verify(&input, expected, population)
                .unwrap_or_else(|e| panic!("{what}: {e}"));
        }
        assert_eq!(input, v.spec(), "{} changed its input", v.case);
    }
}

#[test]
fn the_eight_families_have_87_lands_and_four_windows() {
    let families = [
        "mini4",
        "passive",
        "polarized",
        "soic",
        "qfp",
        "qfn",
        "bga",
        "header",
    ];
    let boards = families.map(|f| build(&spec(f)));
    let count = |copper: bool| {
        (boards.iter().flat_map(|b| &b.pads))
            .filter(|p| p.copper.is_some() == copper)
            .count()
    };
    assert_eq!((count(true), count(false)), (87, 4));
    for b in &boards {
        assert_eq!(b.components.len(), 1);
        assert!(b.nets.is_empty() && b.texts.is_empty() && b.outlines.is_empty());
        assert!(b.components[0].models.is_empty() && b.components[0].value.is_empty());
    }
}

// Independent figures.

#[test]
fn ball_a1_has_its_three_diameters() {
    let b = build(&spec("bga"));
    let a1 = pads(&b, "A1").next().expect("A1");
    assert_eq!(a1.position, p(-1_200_000, 1_200_000));
    let copper = a1.copper_on(Layer::TOP_COPPER).expect("copper");
    let width = |polygons: Vec<Polygon>| polygons[0].outline.bbox().width();
    assert_eq!(width(a1.placed_polygons(&copper, 0)), 520_000);
    let mask = a1.placed_polygons(&copper, a1.mask_margin.expect("a margin"));
    assert_eq!(width(mask), 480_000);
    assert_eq!(width(a1.paste_polygons(Side::Top)), 440_000);
}

#[test]
fn exposed_pad_has_four_windows_in_order() {
    let mut s = spec("qfn");
    let b = build(&s);
    let ep = pads(&b, "17").next().expect("17");
    assert_eq!(ep.size, Size::new(2_120_000, 2_120_000));
    assert_eq!(
        ep.size.width + 2 * ep.mask_margin.expect("a margin"),
        2_200_000
    );
    assert!(ep.paste_polygons(Side::Top).is_empty() && ep.paste_margin.is_none());
    // Every numbered land comes first.
    let (lands, openings) = b.pads.split_at(s.lands.len());
    assert!(
        lands
            .iter()
            .all(|p| p.copper.is_some() && !p.number.is_empty())
    );
    let at: Vec<Point> = openings.iter().map(|w| w.position).collect();
    let d = 530_000;
    assert_eq!(at, [p(-d, -d), p(d, -d), p(-d, d), p(d, d)]);
    for w in openings {
        assert!(w.number.is_empty() && w.copper.is_none());
        assert_eq!((w.mask, w.paste), ([false; 2], [true, false]));
        assert_eq!(w.paste_margin, Some(0));
    }
    let area: f64 = (openings.iter())
        .map(|w| w.paste_polygons(Side::Top)[0].outline.signed_area().abs())
        .sum();
    assert!((area - 2.9584e12).abs() < 1.0);
    let count = |f: fn(&Pad) -> bool| b.pads.iter().filter(|p| f(p)).count();
    assert_eq!(count(|p| p.copper.is_some()), 17);
    assert_eq!(count(|p| p.mask_open(Side::Top)), 17);
    assert_eq!(count(|p| p.has_paste(Side::Top)), 20);

    let empty = explicit::build(&s, DNP).expect("not fitted");
    assert_eq!(empty.pads.len(), 17);
    assert!(empty.components[0].do_not_populate);
    assert!((empty.pads.iter()).all(|p| p.paste == [false; 2] && p.paste_margin.is_none()));
    assert_eq!(empty.graphics, b.graphics);
    let wrong = explicit::verify(&s, &b, DNP).expect_err("the fitted board");
    assert_eq!(wrong.rule, Rule::BoardDiffers);

    // The windows are 0.20 mm apart.
    s.minima.paste_web = 200_000;
    build(&s);
    s.minima.paste_web = 210_000;
    let e = refused(&s);
    assert_eq!(e.rule, Rule::PasteWeb);
    let window = |index| Subject::Window {
        land: "17".into(),
        index,
    };
    assert_eq!((e.subject, e.other), (window(1), Some(window(0))));
}

#[test]
fn header_has_round_drills_and_one_slot() {
    let mut s = spec("header");
    let b = build(&s);
    assert_eq!(
        (&b.pads[0].shape, b.pads[0].size.width),
        (&PadShape::Rect, 1_600_000)
    );
    assert!(b.pads[1..].iter().all(|p| p.shape == PadShape::Circle));
    let drills: Vec<Drill> = b.pads.iter().filter_map(|p| p.drill).collect();
    assert!((drills.iter()).all(|d| d.plated && d.diameter == 1_000_000));
    let slots: Vec<_> = drills.iter().map(|d| d.slot_length).collect();
    assert_eq!(slots, [None, None, None, None, None, Some(1_200_000)]);
    assert!(
        b.pads
            .iter()
            .all(|p| p.copper == Some(LayerSpan::THROUGH) && p.paste == [false; 2])
    );
    // 0.1 mm of copper is asked for; this leaves 0.025 mm.
    s.lands[0].drill.as_mut().expect("a drill").diameter = 1_550_000;
    assert_eq!(refused(&s).rule, Rule::AnnularRing);
}

#[test]
fn bottom_side_header_with_an_offset_slot() {
    let b = build(&spec("slots"));
    let six = pads(&b, "6").next().expect("6");
    let drill = six.drill.expect("a drill");
    assert_eq!(
        (drill.offset, drill.slot_rotation),
        (p(10_000, -20_000), 330.0)
    );
    assert_eq!(six.mask, [false, true], "the opposite face is closed");
    let hole = &b.holes[0];
    assert!(!hole.drill.plated && hole.span.is_none());
    // 45 degrees mirrored to -45, then turned by 270.
    assert!((hole.drill.slot_rotation - 225.0).abs() < 1e-9);
}

#[test]
fn a_turned_bottom_part_moves_lands_and_windows_together() {
    let b = build(&spec("bottom"));
    assert_eq!(
        (b.pads[0].position, b.pads[0].rotation),
        (p(1_000_000, 1_260_000), 0.0)
    );
    let w = &b.pads[2];
    assert_eq!(
        (w.position, &w.shape),
        (p(1_100_000, 1_210_000), &PadShape::Oval)
    );
    assert_eq!((w.paste, w.copper), ([false, true], None));
    let bottom = Some(LayerSpan {
        from: Layer::BOTTOM_COPPER,
        to: Layer::BOTTOM_COPPER,
    });
    assert_eq!(b.pads[0].copper, bottom);
    assert_eq!(b.zones[0].keepout, Some(KeepOut::ALL));
    assert_eq!(
        (b.zones[0].layer, b.zones[0].component),
        (Layer::KeepOut, Some(0))
    );
    let layers: Vec<Layer> = b.graphics.iter().map(|g| g.layer).collect();
    let silk = Layer::Silkscreen(Side::Bottom);
    let fab = Layer::Fabrication(Side::Bottom);
    assert_eq!(layers, [fab, silk, silk, Layer::Courtyard(Side::Bottom)]);
}

#[test]
fn edited_recommendations_keep_what_was_written() {
    let s = spec("segments");
    let b = build(&s);
    let openings = &b.pads[s.lands.len()..];
    assert_eq!(openings.len(), 4);
    let written: Vec<Point> = (s.lands.iter())
        .filter_map(|l| match &l.paste {
            Paste::Windows(w) => Some(w.iter().map(|w| l.center + w.offset)),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        openings.iter().map(|w| w.position).collect::<Vec<_>>(),
        written
    );
    assert_eq!(
        (b.pads[1].paste, b.pads[1].paste_margin),
        ([true, false], Some(0))
    );

    let b = build(&spec("custom"));
    assert_eq!(b.pads[1].shape, PadShape::Octagon);
    assert_eq!(b.pads[2].paste_polygons(Side::Top)[0].holes.len(), 1);

    let b = build(&spec("absolute_radius"));
    let radius = PadShape::RoundRect {
        corner_radius: 325_001,
    };
    assert!(b.pads.iter().any(|p| p.shape == radius));
}

#[test]
fn a_window_is_rounded_before_it_is_moved() {
    let mut s = spec("bga");
    s.lands[0].rotation = 60;
    s.lands[0].paste = Paste::Windows(vec![Window {
        offset: p(1, 0),
        size: Size::new(120_002, 80_006),
        shape: PadShape::Oval,
    }]);
    let b = build(&s);
    let w = b.pads.last().expect("the window");
    assert_eq!((w.position, w.rotation), (p(-1_199_999, 1_200_001), 60.0));
}

#[test]
fn model_points_and_pickup_follow_the_placement() {
    let mm = |x: Coord| x * 100_000;
    let mut s = spec("qfp");
    s.placement.origin = p(mm(100), mm(200));
    s.placement.rotation = 90;
    s.model.rotation = [90; 3];
    s.model.offset = Point3 {
        x: mm(1),
        y: mm(2),
        z: mm(3),
    };
    s.pickup = p(mm(2), mm(1));
    let point = Point3 {
        x: mm(10),
        y: mm(20),
        z: mm(30),
    };
    let at = |x, y, z| Point3 {
        x: mm(x),
        y: mm(y),
        z: mm(z),
    };
    assert_eq!(explicit::model_to_board(&s, point), Ok(at(78, 231, -7)));
    s.placement.side = Side::Bottom;
    assert_eq!(explicit::model_to_board(&s, point), Ok(at(122, 231, 7)));
    assert_eq!(explicit::pickup_to_board(&s), Ok(p(mm(101), mm(202))));
    let far = Point3 {
        z: Coord::MIN,
        ..point
    };
    assert_eq!(
        explicit::model_to_board(&s, far).map_err(|e| e.rule),
        Err(Rule::Range)
    );
    s.pickup.x = Coord::MIN;
    assert_eq!(
        explicit::pickup_to_board(&s).map_err(|e| e.rule),
        Err(Rule::Range)
    );
}

/// An L about the land centre with a void in its foot, touching all four sides of its size.
fn ell() -> Polygon {
    Polygon {
        outline: ring(&[
            (-500_000, -400_000),
            (500_000, -400_000),
            (500_000, 0),
            (-100_000, 0),
            (-100_000, 400_000),
            (-500_000, 400_000),
        ]),
        holes: vec![ring(&[
            (200_000, -300_000),
            (400_000, -300_000),
            (400_000, -100_000),
            (200_000, -100_000),
        ])],
    }
}

/// Two contacts, the first with the L turned by `rotation`.
fn with_ell(rotation: u16) -> Spec {
    let size = Size::new(20_000, 20_000);
    let mut s = Spec::new(
        "L",
        Mounting::Surface,
        Size::new(1_000_000, 1_000_000),
        500_000,
    );
    s.contacts = vec![
        Contact::rect("01", p(-3_000_000, -2_000_000), size, 1_000),
        Contact::rect("tab", p(3_000_000, 0), size, 1_000),
    ];
    s.first_contact = "01".into();
    s.lands = vec![
        Land {
            rotation,
            shape: PadShape::Custom {
                polygons: vec![ell()],
            },
            ..Land::smd(
                "01",
                p(-3_000_000, -2_000_000),
                Size::new(1_000_000, 800_000),
            )
        },
        Land::smd("tab", p(3_000_000, 0), Size::new(100_000, 100_000)),
    ];
    // The contact sits in the corner of the L, off the land's centre.
    let (sin, cos) = f64::from(rotation).to_radians().sin_cos();
    let (x, y) = (-300_000.0, -200_000.0);
    s.contacts[0].center =
        s.lands[0].center + Point::from_f64(x * cos - y * sin, x * sin + y * cos);
    s
}

#[test]
fn a_turned_polygon_with_a_void_keeps_its_true_extent() {
    for rotation in [0, 30, 90, 217] {
        let mut s = with_ell(rotation);
        let b = build(&s);
        let copper = b.pads[0].copper_on(Layer::TOP_COPPER).expect("copper");
        let placed = &b.pads[0].placed_polygons(&copper, 0)[0];
        assert_eq!(placed.holes.len(), 1);
        // The extremes of the six turned corners, worked out here.
        let (sin, cos) = f64::from(rotation).to_radians().sin_cos();
        let shape = ell();
        let corners = shape.outline.segments.iter().map(|s| {
            let q = s.end();
            let (x, y) = (q.x as f64, q.y as f64);
            s_point(x * cos - y * sin, x * sin + y * cos)
        });
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (x, y) in corners {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        let bounds = placed.outline.bbox();
        for (found, expected) in [
            (bounds.min.x, lo.0),
            (bounds.min.y, lo.1),
            (bounds.max.x, hi.0),
            (bounds.max.y, hi.1),
        ] {
            assert!(
                (found as f64 - expected).abs() <= 1.0,
                "{rotation}: {found} {expected}"
            );
        }
        // The silkscreen follows that extent to the left and below.
        let Shape::Rect { min, .. } = b.graphics[1].shape else {
            panic!("{:?}", b.graphics[1]);
        };
        let gap = s.minima.copper_clearance + 100_000;
        assert_eq!(min, p(bounds.min.x - gap, bounds.min.y - gap));

        // A contact over the void is not on copper.
        let (x, y) = (300_000.0, -200_000.0);
        s.contacts[0].center =
            s.lands[0].center + Point::from_f64(x * cos - y * sin, x * sin + y * cos);
        assert_eq!(refused(&s).rule, Rule::ContactFit, "{rotation}");
    }
}

fn s_point(x: f64, y: f64) -> (f64, f64) {
    (x - 3_000_000.0, y - 2_000_000.0)
}

#[test]
fn a_mirrored_polygon_keeps_its_ring_order_and_void() {
    let mut s = with_ell(0);
    s.placement.side = Side::Bottom;
    let b = build(&s);
    let PadShape::Custom { polygons } = &b.pads[0].shape else {
        panic!("{:?}", b.pads[0].shape);
    };
    // The same vertices from the same start, each with its Y negated, as in the reference
    // keep-out of the `bottom` case.
    let source = ell();
    let rings = |p: &Polygon| -> Vec<Vec<Point>> {
        std::iter::once(&p.outline)
            .chain(&p.holes)
            .map(|c| {
                std::iter::once(c.start)
                    .chain(c.segments.iter().map(PathSegment::end))
                    .collect()
            })
            .collect()
    };
    let mut expected = rings(&source);
    for q in expected.iter_mut().flatten() {
        q.y = -q.y;
    }
    assert_eq!(rings(&polygons[0]), expected);
    assert_eq!(b.pads[0].position, p(-3_000_000, 2_000_000));
}

#[test]
fn a_spec_without_a_reference_case_builds() {
    // A part no catalogue knows: ids with leading zeros and words, lands out of order.
    let mut s = with_ell(0);
    s.lands.reverse();
    let b = build(&s);
    let ids: Vec<&str> = b.pads.iter().map(|p| p.number.as_str()).collect();
    assert_eq!(ids, ["tab", "01"]);
    assert_eq!(b.components[0].position, Point::ZERO);
}

// Refusals.

/// Edits a case, then gives the rule it breaks.
fn rule(case: &str, edit: impl FnOnce(&mut Spec)) -> Rule {
    let mut s = spec(case);
    edit(&mut s);
    refused(&s).rule
}

#[test]
fn contacts_and_lands_must_pair_up() {
    assert_eq!(rule("mini4", |s| drop(s.lands.pop())), Rule::MissingContact);
    assert_eq!(
        rule("mini4", |s| s.lands[1].contact = "1".into()),
        Rule::Duplicate
    );
    assert_eq!(
        rule("mini4", |s| s.lands[1].contact = "02".into()),
        Rule::UnknownContact
    );
    assert_eq!(
        rule("mini4", |s| {
            let extra = s.lands[0].clone();
            s.lands.push(Land {
                contact: "5".into(),
                ..extra
            });
        }),
        Rule::UnknownContact
    );
    assert_eq!(
        rule("mini4", |s| s.contacts[1].id = "1".into()),
        Rule::Duplicate
    );
    assert_eq!(
        rule("mini4", |s| s.contacts[1].center = s.contacts[0].center),
        Rule::Duplicate
    );
    assert_eq!(
        rule("mini4", |s| s.contacts[1].id = " ".into()),
        Rule::Blank
    );
    assert_eq!(rule("mini4", |s| s.name.clear()), Rule::Blank);
    assert_eq!(
        rule("mini4", |s| s.first_contact = "9".into()),
        Rule::MissingContact
    );
    let mut s = spec("mini4");
    s.lands[1].contact = "02".into();
    let e = refused(&s);
    assert_eq!(e.subject, Subject::Land("02".into()));
    assert_eq!(e.to_string(), "land 02: there is no such contact");
}

#[test]
fn contacts_must_lie_on_exposed_copper() {
    let displaced = |s: &mut Spec| s.lands[0].center.x += 110_000;
    assert_eq!(rule("mini4", displaced), Rule::ContactFit);
    let covered = |s: &mut Spec| s.lands[0].mask_margin = -120_000;
    assert_eq!(rule("qfn", covered), Rule::ContactFit);
    // An odd dimension is rounded up: 400 001 / 2 + 60 000 no longer fits half of 520 000.
    let mut s = spec("mini4");
    (s.contacts[0].size.width, s.contacts[0].tolerance) = (400_000, 60_000);
    build(&s);
    s.contacts[0].size.width = 400_001;
    assert_eq!(refused(&s).rule, Rule::ContactFit);
    let closed = |s: &mut Spec| s.lands[0].mask = [false, false];
    assert_eq!(rule("mini4", closed), Rule::Opening);
    let thick = |s: &mut Spec| s.contacts[0].size = Size::new(900_000, 900_000);
    assert_eq!(rule("header", thick), Rule::ContactFit);
}

#[test]
fn features_must_keep_apart() {
    assert_eq!(
        rule("mini4", |s| s.lands[0].size.height = 2_000_000),
        Rule::CopperClearance
    );
    assert_eq!(
        rule("mini4", |s| s.minima.mask_web = 1_000_000),
        Rule::MaskWeb
    );
    let hole = |x| Hole {
        position: p(x, 0),
        drill: Drill {
            diameter: 1_000_000,
            ..Drill::default()
        },
        span: None,
        ..Hole::default()
    };
    let mut s = spec("header");
    s.holes = vec![hole(10_000_000)];
    build(&s);
    s.holes.push(hole(11_000_000));
    let e = refused(&s);
    assert_eq!(
        (e.rule, e.other),
        (Rule::HoleClearance, Some(Subject::Hole(0)))
    );
    s.holes = vec![hole(1_270_000)];
    assert_eq!(refused(&s).rule, Rule::HoleClearance);

    let mut s = spec("polarized");
    s.keepouts = vec![Polygon::simple(rect(200_000, 100_000))];
    build(&s);
    s.keepouts = vec![Polygon::simple(rect(1_200_000, 100_000))];
    let e = refused(&s);
    assert_eq!(
        (e.rule, e.subject),
        (Rule::KeepoutClearance, Subject::Keepout(0))
    );
    // The same frame around the part, with the part in its void.
    let frame = |void| Polygon {
        outline: rect(6_000_000, 6_000_000),
        holes: vec![void],
    };
    s.keepouts = vec![frame(rect(4_000_000, 4_000_000))];
    build(&s);
    s.keepouts = vec![frame(rect(2_100_000, 4_000_000))];
    assert_eq!(refused(&s).rule, Rule::KeepoutClearance);
    s.keepouts = vec![frame(rect(4_000_000, 4_000_000))];
    s.holes = vec![hole(2_500_000)];
    assert_eq!(refused(&s).rule, Rule::KeepoutClearance);
}

#[test]
fn mounting_must_be_consistent() {
    assert_eq!(
        rule("header", |s| s.lands[2]
            .drill
            .as_mut()
            .expect("a drill")
            .plated = false),
        Rule::Mounting
    );
    assert_eq!(rule("header", |s| s.lands[2].drill = None), Rule::Mounting);
    assert_eq!(
        rule("header", |s| s.lands[2].paste = Paste::Inset(0)),
        Rule::Mounting
    );
    assert_eq!(
        rule("mini4", |s| s.lands[2].mask = [true, true]),
        Rule::Mounting
    );
    let drill = Drill {
        diameter: 100_000,
        plated: true,
        ..Drill::default()
    };
    assert_eq!(
        rule("mini4", |s| s.lands[2].drill = Some(drill)),
        Rule::Mounting
    );
    for edit in [
        |h: &mut Hole| h.drill.plated = true,
        |h: &mut Hole| h.drill.offset.x = 1,
        |h: &mut Hole| h.span = Some(LayerSpan::THROUGH),
    ] {
        assert_eq!(rule("slots", |s| edit(&mut s.holes[0])), Rule::Mounting);
    }
}

/// FP-EXP-2.2: a connector whose shell goes through the board.
#[test]
fn surface_and_through_lands_can_mix() {
    let mut s = spec("mini4");
    s.contacts[2].size = Size::new(60_000, 60_000);
    s.contacts[2].tolerance = 0;
    s.lands[2].drill = Some(Drill {
        diameter: 100_000,
        plated: true,
        ..Drill::default()
    });
    s.lands[2].paste = Paste::None;
    s.lands[2].mask = [true, true];
    assert_eq!(refused(&s).rule, Rule::Mounting);
    s.mounting = Mounting::Mixed;
    let board = build(&s);
    assert_eq!(board.pads.iter().filter(|p| p.drill.is_some()).count(), 1);
    // Each land keeps the rules of its kind.
    let mut paste = s.clone();
    paste.lands[2].paste = Paste::Inset(0);
    assert_eq!(refused(&paste).rule, Rule::Mounting);
    s.lands[1].mask = [true, true];
    assert_eq!(refused(&s).rule, Rule::Mounting);
}

/// FP-EXP-1.6
#[cfg(feature = "serde")]
#[test]
fn a_recommendation_is_stored_whole() {
    for case in ["mini4", "header", "slots"] {
        let s = spec(case);
        let mut json = serde_json::to_value(&s).expect("serializes");
        let read: Spec = serde_json::from_value(json.clone()).expect("reads");
        assert_eq!(read, s, "{case}");
        json["lands"][0]["solder"] = true.into();
        let error = serde_json::from_value::<Spec>(json).expect_err("an unknown key");
        assert!(error.to_string().contains("solder"), "{error}");
    }
}

#[test]
fn shapes_must_be_supported_and_connected() {
    assert_eq!(
        rule("passive", |s| s.lands[0].shape = PadShape::Circle),
        Rule::Shape
    );
    assert_eq!(rule("bga", |s| s.contacts[3].size.width += 2), Rule::Shape);
    let trapezoid = PadShape::Trapezoid {
        delta: Size::new(2, 0),
    };
    assert_eq!(
        rule("passive", |s| s.lands[0].shape = trapezoid),
        Rule::Shape
    );
    for corner_radius in [0, 260_001, Coord::MAX] {
        let shape = PadShape::RoundRect { corner_radius };
        assert_eq!(rule("passive", |s| s.lands[0].shape = shape), Rule::Shape);
    }
    let custom = |polygons| {
        rule("passive", |s| {
            s.lands[0].paste = Paste::Windows(vec![Window {
                offset: Point::ZERO,
                size: Size::new(100_000, 100_000),
                shape: PadShape::Custom { polygons },
            }]);
        })
    };
    let square = || rect(100_000, 100_000);
    let bow = ring(&[
        (-50_000, -50_000),
        (50_000, 50_000),
        (-50_000, 50_000),
        (50_000, -50_000),
    ]);
    assert_eq!(custom(vec![Polygon::simple(bow)]), Rule::Topology);
    let islands = vec![Polygon::simple(square()), Polygon::simple(square())];
    assert_eq!(custom(islands), Rule::Shape);
    let with_void = |void| {
        vec![Polygon {
            outline: square(),
            holes: vec![void],
        }]
    };
    assert_eq!(custom(with_void(rect(150_000, 150_000))), Rule::Topology);
    assert_eq!(custom(with_void(rect(100_000, 20_000))), Rule::Topology);
    assert_eq!(
        custom(vec![Polygon::simple(rect(100_000, 99_998))]),
        Rule::Shape,
        "not the declared bounds"
    );
    let mut open = square();
    open.segments.pop();
    assert_eq!(custom(vec![Polygon::simple(open)]), Rule::Topology);
    let mut arc = square();
    arc.segments[0] = PathSegment::Arc {
        center: Point::ZERO,
        to: arc.segments[0].end(),
        sweep: 90.0,
    };
    assert_eq!(custom(vec![Polygon::simple(arc)]), Rule::Shape);
    let many = vec![Polygon {
        outline: square(),
        holes: vec![rect(2, 2); 9],
    }];
    assert_eq!(custom(many), Rule::Count);
}

#[test]
fn openings_must_survive_and_stay_inside() {
    assert_eq!(
        rule("mini4", |s| s.lands[0].paste = Paste::Inset(2_000_000)),
        Rule::Topology
    );
    assert_eq!(
        rule("qfn", |s| {
            let w = windows(&mut s.lands[16]);
            w[1].offset = w[0].offset;
        }),
        Rule::PasteWeb
    );
    assert_eq!(
        rule("qfn", |s| windows(&mut s.lands[16])[1].offset.x =
            40_000_000),
        Rule::PasteFit
    );
    for (margin, paste) in [(1, Paste::None), (0, Paste::Inset(1))] {
        let e = rule("custom", |s| {
            s.lands[0].mask_margin = margin;
            s.lands[0].paste = paste;
        });
        assert_eq!(e, Rule::Opening);
    }
}

#[test]
fn numbers_outside_the_profile_are_refused_before_any_arithmetic() {
    for v in [Coord::MIN, Coord::MAX, -1, 0] {
        for edit in [
            (|s, v| s.body.width = v) as fn(&mut Spec, Coord),
            |s, v| s.body.height = v,
            |s, v| s.height = v,
            |s, v| s.minima.copper_clearance = v,
            |s, v| s.minima.mask_web = v,
            |s, v| s.minima.paste_web = v,
            |s, v| s.minima.annular_ring = v,
            |s, v| s.artwork.courtyard_margin = v,
            |s, v| s.contacts[0].size.width = v,
            |s, v| s.lands[0].size.height = v,
            |s, v| s.lands[0].drill.as_mut().expect("a drill").diameter = v,
            |s, v| s.holes[0].drill.slot_length = Some(v),
        ] {
            assert_eq!(rule("slots", |s| edit(s, v)), Rule::Range, "{v}");
        }
    }
    for v in [Coord::MIN, Coord::MAX, 500_000_001, -500_000_001] {
        for edit in [
            (|s, v| s.placement.origin.x = v) as fn(&mut Spec, Coord),
            |s, v| s.pickup.y = v,
            |s, v| s.model.offset.z = v,
            |s, v| s.contacts[0].center.y = v,
            |s, v| s.contacts[0].tolerance = v,
            |s, v| s.lands[0].center.x = v,
            |s, v| s.lands[0].mask_margin = v,
            |s, v| s.lands[0].drill.as_mut().expect("a drill").offset.x = v,
            |s, v| s.holes[0].position.y = v,
        ] {
            assert_eq!(rule("slots", |s| edit(s, v)), Rule::Range, "{v}");
        }
        assert_eq!(
            rule("qfn", |s| windows(&mut s.lands[16])[0].offset.x = v),
            Rule::Range
        );
        assert_eq!(
            rule("mini4", |s| s.lands[0].paste = Paste::Inset(v)),
            Rule::Range
        );
        assert_eq!(
            rule("bottom", |s| s.keepouts[0].outline.segments[1] =
                PathSegment::Line { to: p(v, 0) }),
            Rule::Range
        );
    }
    for a in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 360.0] {
        assert_eq!(
            rule("slots", |s| s.holes[0].drill.slot_rotation = a),
            Rule::Range,
            "{a}"
        );
    }
    assert_eq!(rule("mini4", |s| s.lands[0].size.width += 1), Rule::Range);
    assert_eq!(rule("mini4", |s| s.body.width += 1), Rule::Range);
    assert_eq!(rule("mini4", |s| s.lands[0].rotation = 360), Rule::Range);
    assert_eq!(rule("mini4", |s| s.placement.rotation = 360), Rule::Range);
    assert_eq!(rule("mini4", |s| s.model.rotation[1] = -360), Rule::Range);
    assert_eq!(
        rule("mini4", |s| s.artwork.courtyard_margin = 119_999),
        Rule::Range
    );
    // Half of 360 000 is not below half.
    assert_eq!(
        rule("mini4", |s| s.contacts[0].tolerance = 180_000),
        Rule::Range
    );
    assert_eq!(rule("mini4", |s| s.revision.schema = 2), Rule::Schema);
}

#[test]
fn counts_are_bounded() {
    let grid = |n: usize| {
        let mut s = spec("bga");
        s.contacts.clear();
        s.lands.clear();
        s.first_contact = "0".into();
        for i in 0..n {
            let at = p((i % 32) as Coord * 800_000, (i / 32) as Coord * 800_000);
            s.contacts
                .push(Contact::round(i.to_string(), at, 400_000, 20_000));
            s.lands.push(Land {
                shape: PadShape::Circle,
                paste: Paste::Windows(vec![Window {
                    offset: Point::ZERO,
                    size: Size::new(400_000, 400_000),
                    shape: PadShape::Circle,
                }]),
                ..Land::smd(i.to_string(), at, Size::new(520_000, 520_000))
            });
        }
        s
    };
    assert_eq!(build(&grid(2048)).pads.len(), 4096);
    assert_eq!(refused(&grid(2049)).rule, Rule::Count);
    assert_eq!(refused(&grid(0)).rule, Rule::Count);
    let mut s = grid(2048);
    let again = windows(&mut s.lands[0])[0].clone();
    windows(&mut s.lands[0]).push(again.clone());
    assert_eq!(refused(&s).rule, Rule::Count);
    s = grid(2);
    *windows(&mut s.lands[0]) = vec![again; 65];
    assert_eq!(refused(&s).rule, Rule::Count);
    windows(&mut s.lands[0]).clear();
    assert_eq!(refused(&s).rule, Rule::Count);
    let mut s = spec("slots");
    s.holes = vec![s.holes[0].clone(); 33];
    assert_eq!(refused(&s).rule, Rule::Count);
    let mut s = spec("bottom");
    s.keepouts = vec![s.keepouts[0].clone(); 33];
    assert_eq!(refused(&s).rule, Rule::Count);
}

#[test]
fn an_edited_board_does_not_verify() {
    let s = spec("slots");
    let mut original = build(&s);
    explicit::verify(&s, &original, FITTED).expect("the board itself");
    for (part, edit) in [
        ("pads[1]", (|b| b.pads[1].position.x += 1) as fn(&mut Board)),
        ("pads[2]", |b| b.pads[2].mask = [true, false]),
        ("pads[6]", |b| b.pads.push(Pad::default())),
        ("graphics[1]", |b| {
            b.graphics[1].layer = Layer::Courtyard(Side::Top);
        }),
        ("components[0]", |b| b.components[0].value = "x".into()),
        ("holes[0]", |b| b.holes[0].drill.diameter += 2),
        ("holes[0]", |b| b.holes[0].drill.slot_rotation = f64::NAN),
        ("settings", |b| b.thickness = 1),
        ("settings", |b| {
            b.intern_net("GND");
        }),
    ] {
        let mut board = original.clone();
        edit(&mut board);
        let e = explicit::verify(&s, &board, FITTED).expect_err(part);
        assert_eq!(e.rule, Rule::BoardDiffers);
        assert_eq!(e.subject, Subject::Board(part.into()));
    }
    original = build(&spec("bottom"));
    original.zones[0].keepout = None;
    let e = explicit::verify(&spec("bottom"), &original, FITTED).expect_err("no keep-out");
    assert_eq!(e.subject, Subject::Board("zones[0]".into()));
}
