//! Forms that the package standards draw: where leads leave the body, how steep they are, how long
//! their foot is, and how balls and exposed pads stand on the board.

use std::collections::BTreeMap;

use footprint_tools::solid::Solid;
use footprint_tools::{Generated, Pick, Spec, generate};

fn made(spec: &str) -> Generated {
    let spec = Spec::from_toml(spec).expect("a spec");
    generate(&spec, Pick::Nom, &BTreeMap::new()).expect("a package")
}

fn solid<'a>(g: &'a Generated, name: &str) -> &'a Solid {
    (g.model.solids.iter().find(|s| s.name == name)).unwrap_or_else(|| panic!("no {name}"))
}

/// Ends along X of what a solid has at a height, from the edges that cross it.
fn across(s: &Solid, z: f64) -> [f64; 2] {
    let mut out = [f64::MAX, f64::MIN];
    for face in &s.faces {
        for (k, &i) in face.iter().enumerate() {
            let next = face[(k + 1) % face.len()];
            let (a, b) = (s.vertices[i as usize], s.vertices[next as usize]);
            if (a[2] - z) * (b[2] - z) <= 0.0 && (a[2] - b[2]).abs() > 1e-9 {
                let x = a[0] + (b[0] - a[0]) * (z - a[2]) / (b[2] - a[2]);
                out = [out[0].min(x), out[1].max(x)];
            }
        }
    }
    out
}

/// FP-BODY-2.1: the foot is as long as asked at the gauge plane, 0.25 mm up, and the lead runs level
/// before it goes down.
#[test]
fn a_foot_is_measured_at_the_gauge_plane() {
    for (id, foot) in [
        ("MS-012-AA", 0.835),
        ("LQFP-48-7x7-0.5", 0.60),
        ("MS-013-AA", 0.835),
    ] {
        let g = made(&format!("jedec = \"{id}\""));
        let lead = solid(&g, "pin_1");
        let tip = lead.bounds().0[0];
        let length = across(lead, 0.25)[1] - tip;
        assert!((length - foot).abs() < 0.12, "{id}: {length}");
    }
}

/// FP-BODY-2.1: `body.lead_exit` is the share of the height of the body where the leads leave it.
#[test]
fn leads_leave_the_body_where_asked() {
    let top = |exit: &str| {
        let g = made(&format!("jedec = \"MS-012-AA\"\n[body]\n{exit}"));
        solid(&g, "pin_1").bounds().1[2] - g.package.body.z0
    };
    let height = {
        let g = made("jedec = \"MS-012-AA\"");
        g.package.body.z1 - g.package.body.z0
    };
    let moved = top("lead_exit = 0.6") - top("lead_exit = 0.4");
    assert!((moved - 0.2 * height).abs() < 1e-6, "{moved}");
    assert!((top("") - top("lead_exit = 0.4")).abs() < 1e-9);
    let spec = Spec::from_toml("jedec = \"MS-012-AA\"\n[body]\nlead_exit = 1.5").expect("a spec");
    assert!(generate(&spec, Pick::Nom, &BTreeMap::new()).is_err());
}

/// FP-BODY-2.4: a ball touches the board with its round end.
#[test]
fn a_ball_is_round_at_the_board() {
    let g = made(
        "[family]\ntype = 'bga'\nrows = 2\ncols = 2\n[dims]\nA = 1.5\nA1 = 0.3\nb = 0.4\nD = 3\nE = 3\ne = 0.8",
    );
    let ball = solid(&g, "pin_A1");
    let [low, high] = across(ball, 0.001);
    assert!(high - low < 0.1, "{}", high - low);
    let (lo, hi) = ball.bounds();
    assert!((hi[0] - lo[0] - 0.4).abs() < 0.01 && (hi[2] - 0.3).abs() < 1e-9);
}

/// FP-BODY-2.6: the pad of a leaded package is flush with its body.
#[test]
fn an_exposed_pad_is_flush_with_a_leaded_body() {
    let g = made(
        "[family]\ntype = 'gull_wing_dual'\npins = 8\n[dims]\nA = 1.7\nA1 = 0.08\nb = 0.4\nc = 0.2\nD = 4.9\nE = 6\nE1 = 3.9\ne = 1.27\nL = 0.6\nE2 = 2.4\nD2 = 3.1",
    );
    let (lo, hi) = solid(&g, "pin_9").bounds();
    let bottom = g.package.body.z0;
    assert!(
        (lo[2] - (bottom - 0.005)).abs() < 1e-9 && hi[2] > bottom,
        "{lo:?} {hi:?}"
    );
}

/// The first lead of an SOT-143 is wider and closer to the second one.
#[test]
fn a_shifted_lead_stands_on_its_shifted_land() {
    let g = made("jedec = \"SOT-143\"");
    let (lo, hi) = solid(&g, "pin_1").bounds();
    let middle = f64::midpoint(lo[1], hi[1]);
    let land = &g.footprint.lands[0];
    assert!(
        (middle - land.center[1]).abs() < 1e-6,
        "{middle} {:?}",
        land.center
    );
    let (lo, hi) = solid(&g, "pin_2").bounds();
    assert!((f64::midpoint(lo[1], hi[1]) + middle).abs() > 0.1);
}
