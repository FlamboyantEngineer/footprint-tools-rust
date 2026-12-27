//! Samples and windows of reels.

#[allow(dead_code, reason = "shared with the tests of `component`")]
#[path = "component/fixture.rs"]
mod fixture;

use ecad_model::Side;
use ecad_model::geometry::{Coord, Point};
use fixture::{chip, made};
use footprint_tools::Pick;
use footprint_tools::carrier::*;
use footprint_tools::component::*;

fn reel(flange: Coord, quantity: u32) -> Reel {
    Reel {
        flange: flange * 1_000_000,
        hub: if flange > 200 {
            100_000_000
        } else {
            60_000_000
        },
        quantity,
        leader: 400_000_000,
        trailer: 300_000_000,
        winding: Winding::Estimated,
        details: Details::Illustration,
    }
}

fn tape(pitch: Coord) -> Tape {
    Tape {
        width: 8_000_000,
        gauge: if pitch < 4_000_000 { 150_000 } else { 200_000 },
        first_pocket: Point::new(2_000_000, 2_750_000),
        pocket_pitch: pitch,
        cavity: [1_100_000, 2_100_000, 750_000],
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

fn load(reel: &Reel, tape: &Tape, sample: &Sample) -> Result<Loaded, Error> {
    let d = chip("Passive");
    let largest = build(&d, &Selection::Pick(Pick::Max)).expect("builds");
    let component = Component::from(made(&d));
    let package = Package {
        component: &component,
        appearance: &Appearance::default(),
        marking: None,
        envelope: largest.bounds(),
        polarized: false,
    };
    let up = Presentation {
        up: Side::Top,
        rotation: 90.0,
    };
    build_reel(reel, tape, &package, &up, sample)
}

/// FP-CAR-5.1
#[test]
fn a_readable_sample_is_accepted() {
    for (flange, quantity, pitch, pockets) in [
        (180, 4_000, 4_000_000, 34),
        (180, 10_000, 2_000_000, 68),
        (330, 10_000, 4_000_000, 62),
        (330, 20_000, 2_000_000, 80),
        (180, 3, 4_000_000, 3),
        // Here the limit of the sprocket holes comes first.
        (990, 1_000, 100_000_000, 7),
    ] {
        let (r, t) = (reel(flange, quantity), tape(pitch));
        let sample = Sample::readable(&r, &t);
        assert_eq!(sample, Sample::new(pockets), "{flange} mm, {pitch} nm");
        let loaded = load(&r, &t, &sample).unwrap_or_else(|e| panic!("{flange} {pitch}: {e}"));
        assert_eq!(loaded.pockets.len(), pockets as usize);
    }
    // Without a trailer, a part stays on the roll.
    let mut short = reel(180, 3);
    short.trailer = 0;
    let sample = Sample::readable(&short, &tape(4_000_000));
    assert_eq!(sample, Sample::new(1));
    load(&short, &tape(4_000_000), &sample).expect("loads");
    // Numbers that make no reel or tape give a sample all the same.
    for (flange, quantity, pitch) in [(0, 0, 0), (i64::MAX / 1_000_000, 5, i64::MIN), (-1, 5, 1)] {
        let mut t = tape(4_000_000);
        t.pocket_pitch = pitch;
        t.holes.pitch = 0;
        let sample = Sample::readable(&reel(flange, quantity), &t);
        assert!(sample.pockets <= quantity, "{sample:?}");
    }
}

/// FP-CAR-4.2
#[test]
fn spokes_leave_room_for_their_ribs() {
    let mut r = reel(330, 10_000);
    let mut windows = |hub: Coord, windows: u32, window: f64| {
        r.hub = hub;
        let bore = 13_000_000.min(hub / 4);
        r.details = Details::Given(Molding {
            windows,
            window,
            bore,
            ..Molding::illustration(r.flange, hub)
        });
        load(&r, &tape(4_000_000), &Sample::new(5)).map(|_| ())
    };
    for (n, window) in [
        (3, 93.0),
        (1, 20.0),
        (4, 22.0),
        (4, 83.7),
        (8, 20.0),
        (1, 170.0),
    ] {
        for hub in [100_000_000, 60_000_000] {
            assert_eq!(windows(hub, n, window), Ok(()), "{hub} {n} x {window}");
        }
    }
    let e = windows(20_000_000, 8, 41.85).expect_err("ribs on top of each other");
    assert!(e.detail.contains("ribs"), "{e}");
    assert_eq!((e.rule, e.subject), (Rule::Layout, Subject::Reel));
}
