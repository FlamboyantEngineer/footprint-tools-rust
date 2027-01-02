//! Placing supplied 3D models on footprints by their contacts.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::common::{block, make, outline};
use crate::outlines;
use footprint_tools::footprint::Footprint;
use footprint_tools::spec::Family;
use footprint_tools::supplied::{Fit, Triangle, fit, fits};
use footprint_tools::{Pick, Settings, Spec, generate_with, parts};

fn unturned(f: &Fit) -> bool {
    f.rotation.iter().all(|r| r.abs() < 1e-9)
}

const PINS: [[f64; 2]; 4] = [[-2.0, -1.5], [2.0, -1.5], [-2.0, 1.5], [2.0, 1.5]];
const PEGS: [[f64; 2]; 2] = [[-4.0, 2.5], [4.0, 2.5]];

fn header_spec() -> String {
    let mut s = String::from(
        "family = { type = \"custom\" }\ndims = { A = 6.0, D = 8.0, E = 10.0 }\n[footprint]\nholes = [{ at = [-4.0, 2.5], diameter = 1.1 }, { at = [4.0, 2.5], diameter = 1.1 }]\n",
    );
    for (i, [x, y]) in PINS.iter().enumerate() {
        let _ = write!(
            s,
            "[[pins.extra]]\nnumber = \"{}\"\nat = [{x:?}, {y:?}]\nsize = [1.6, 1.6]\ndrill = 1.0\n",
            i + 1
        );
    }
    s
}

/// A header standing on the board at height 0: pins whose tails lean, short pegs, a body.
fn header() -> Vec<Triangle> {
    let mut t = Vec::new();
    for [x, y] in PINS {
        let r = 0.3;
        t.extend(block(
            [x - r, y - r - 0.15, -3.0],
            [x + r, y + r - 0.15, -1.5],
            0.15,
        ));
        t.extend(block([x - r, y - r, -1.5], [x + r, y + r, 0.0], 0.0));
    }
    for [x, y] in PEGS {
        t.extend(block(
            [x - 0.45, y - 0.45, -0.9],
            [x + 0.45, y + 0.45, 0.0],
            0.0,
        ));
    }
    t.extend(block([-5.0, -4.0, 0.0], [5.0, 4.0, 6.0], 0.0));
    t
}

/// The same model in the frame its maker drew it in.
fn moved(t: &[Triangle], frame: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<Triangle> {
    t.iter().map(|t| t.map(&frame)).collect()
}

/// Where a fit puts a point.
fn put(f: &Fit, mut p: [f64; 3]) -> [f64; 3] {
    for (axis, angle) in f.rotation.iter().enumerate() {
        let (s, c) = angle.to_radians().sin_cos();
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        (p[i], p[j]) = (p[i] * c - p[j] * s, p[i] * s + p[j] * c);
    }
    [0, 1, 2].map(|k| p[k] + f.offset[k])
}

type Frame = fn([f64; 3]) -> [f64; 3];

/// A placement must undo the maker's transform at every sample point.
fn check_frames(
    model: &[Triangle],
    footprint: &Footprint,
    frames: &[Frame],
    contacts: usize,
    error: f64,
    points: &[[f64; 3]],
) {
    for (i, frame) in frames.iter().enumerate() {
        let model = moved(model, frame);
        let f = fit(&model, footprint, None).unwrap_or_else(|e| panic!("frame {i}: {e}"));
        assert_eq!(
            (f.matched, f.alternatives),
            (contacts, 0),
            "frame {i}: {f:?}"
        );
        assert!((f.error - error).abs() < 1e-6, "frame {i}: {f:?}");
        for &p in points {
            let q = put(&f, frame(p));
            assert!(
                (0..3).all(|k| (p[k] - q[k]).abs() < 1e-6),
                "frame {i}: {p:?} went to {q:?} by {f:?}"
            );
        }
    }
}

#[test]
fn a_header_goes_into_its_holes_from_any_frame() {
    let fp = make(&header_spec()).footprint;
    let frames: &[Frame] = &[
        |[x, y, z]| [x, y, z],
        |[x, y, z]| [x + 12.5, y - 3.25, z - 4.955],
        // Y up, as many mechanical tools have it.
        |[x, y, z]| [x, z, -y],
        |[x, y, z]| [y + 1.0, -x, z],
        // Lying on its side and turned.
        |[x, y, z]| [z - 2.0, x, y + 7.0],
    ];
    let points = [[-2.0, -1.5, 0.0], [4.0, 2.5, -0.9], [5.0, -4.0, 6.0]];
    check_frames(&header(), &fp, frames, 6, 0.0, &points);
    // A model already in the board's frame is left as it is.
    let f = fit(&header(), &fp, None).expect("fits");
    assert!(unturned(&f), "{f:?}");
}

/// FP-SUP-2.9: a connector with two contacts on the board and two pegs, one thicker, through it.
#[test]
fn a_surface_part_with_pegs_goes_into_its_holes() {
    let spec = "family = { type = \"custom\" }\ndims = { A = 3.0, D = 4.0, E = 6.0 }\n\
        footprint.holes = [{ at = [-2.0, 1.0], diameter = 1.0 }, { at = [2.0, 1.0], diameter = 0.7 }]\n\
        [[pins.extra]]\nnumber = \"1\"\nat = [-1.0, -1.5]\nsize = [0.6, 1.4]\n\
        [[pins.extra]]\nnumber = \"2\"\nat = [1.0, -1.5]\nsize = [0.6, 1.4]\n";
    let fp = make(spec).footprint;
    let part = |pegs: &[(f64, f64, f64)]| {
        let mut t = Vec::new();
        for x in [-1.0, 1.0] {
            t.extend(block([x - 0.2, -2.0, 0.0], [x + 0.2, -1.2, 0.3], 0.0));
        }
        for &(x, r, low) in pegs {
            t.extend(block([x - r, 1.0 - r, low], [x + r, 1.0 + r, 0.2], 0.0));
        }
        t.extend(block([-3.0, -1.6, 0.2], [3.0, 2.0, 3.0], 0.0));
        t
    };
    let pegs = [(-2.0, 0.4, -1.0), (2.0, 0.25, -0.8)];
    let frames: &[Frame] = &[
        |p| p,
        |[x, y, z]| [x + 3.0, y - 1.0, z + 0.7],
        |[x, y, z]| [z, x, y],
    ];
    let points = [[-2.0, 1.0, -1.0], [1.0, -1.5, 0.0], [3.0, 2.0, 3.0]];
    // The pegs locate the part with its contacts 0.1 mm off the land centers.
    check_frames(&part(&pegs), &fp, frames, 4, 0.1, &points);
    // One peg may be missing, and all of them: then the lands alone give the place.
    let f = fit(&part(&pegs[..1]), &fp, None).expect("one peg fits");
    assert_eq!(f.matched, 3);
    let f = fit(&part(&[]), &fp, None).expect("fits without pegs");
    assert_eq!(f.matched, 2);
    assert!(f.offset[2].abs() < 1e-9, "{f:?}");
    // A peg beside its hole, or contacts beside their lands, do not fit.
    assert!(
        fit(
            &part(&[(-2.0, 0.4, -1.0), (2.6, 0.25, -0.8)]),
            &fp,
            Some([0.0; 3])
        )
        .is_err()
    );
    let far = moved(&part(&pegs), |[x, y, z]| {
        [x, if y < -1.1 && z < 0.31 { y - 1.0 } else { y }, z]
    });
    assert!(fit(&far, &fp, Some([0.0; 3])).is_err());
}

#[test]
fn a_model_that_does_not_fit_is_refused() {
    let fp = make(&header_spec()).footprint;
    // Stretched by a tenth: the pegs miss their holes.
    let wide = moved(&header(), |[x, y, z]| [x * 1.2, y, z]);
    assert!(fit(&wide, &fp, None).is_err());
    assert!(fit(&[], &fp, None).is_err());
    // Only the given turn is tried.
    assert!(fit(&header(), &fp, Some([90.0, 0.0, 0.0])).is_err());
    let given = fit(&header(), &fp, Some([0.0; 3])).expect("fits as it is");
    assert_eq!(given.matched, 6);
}

#[test]
fn a_part_that_fits_both_ways_says_so() {
    let fp = make(&header_spec().replace("holes", "tags = []\nholes = []\n#")).footprint;
    let t: Vec<Triangle> = header();
    // Without pegs the four pins fit turned half around as well.
    let no_pegs: Vec<Triangle> = (t[..4 * 24].iter().chain(&t[t.len() - 12..]).copied()).collect();
    let f = fit(&no_pegs, &fp, None).expect("fits");
    assert_eq!((f.rotation, f.matched, f.alternatives), ([0.0; 3], 4, 1));
}

/// FP-SUP-2.7: pins that go into the holes both ways, and better one way.
#[test]
fn pins_go_in_where_they_are_closest() {
    let spec = header_spec().replace("holes", "tags = []\nholes = []\n#");
    let fp = make(&spec.replace("at = [-2.0, -1.5]", "at = [-2.0, -1.38]")).footprint;
    let r = 0.3;
    let mut t: Vec<Triangle> = (PINS.iter())
        .map(|[x, y]| [*x, if *x < 0.0 && *y < 0.0 { -1.38 } else { *y }])
        .flat_map(|[x, y]| block([x - r, y - r, -3.0], [x + r, y + r, 0.0], 0.0))
        .collect();
    t.extend(block([-5.0, -4.0, 0.0], [5.0, 4.0, 6.0], 0.0));
    let turned = moved(&t, |[x, y, z]| [-x, -y, z]);
    for (file, z) in [(t, 0.0), (turned, 180.0)] {
        let f = fit(&file, &fp, None).expect("fits");
        assert_eq!((f.rotation, f.matched), ([0.0, 0.0, z], 4), "{f:?}");
        assert!(f.error < 1e-6, "{f:?}");
    }
}

/// FP-SUP-2.12: every way around that fits as well is there to choose from, the best first.
#[test]
fn a_part_that_fits_both_ways_can_be_turned_around() {
    let fp = make("jedec = \"0805\"").footprint;
    let chip = block([-1.0, -0.625, 0.0], [1.0, 0.625, 0.6], 0.0);
    let all = fits(&chip, &fp, None).expect("fits");
    let first = fit(&chip, &fp, None).expect("fits");
    assert_eq!((all[0], all.len()), (first, first.alternatives + 1));
    let half = |f: &Fit| {
        let turn = (f.rotation[2] - first.rotation[2]).rem_euclid(360.0);
        f.rotation[..2] == first.rotation[..2] && (turn - 180.0).abs() < 1e-9
    };
    assert_eq!(all.iter().filter(|f| half(f)).count(), 1, "{all:?}");
    assert!(all.iter().all(|f| f.matched == first.matched));
}

/// FP-SUP-2.4, 2.6: every generated model stands on its own footprint without being moved.
#[test]
fn generated_models_fit_their_footprints() {
    outlines::each_outline(|o| {
        let g = make(&format!("jedec = \"{}\"", o.id));
        let t = crate::common::triangles(&g);
        let f = fit(&t, &g.footprint, None).unwrap_or_else(|e| panic!("{}: {e}", o.id));
        assert!(unturned(&f), "{}: {f:?}", o.id);
        let off = g.package.body.z0;
        let [x, y, z] = f.offset;
        // Where both rows of leads are bent to the front, all of them lean the same way at the
        // height that is taken for the board, by a little more than the room in the holes.
        let table = o.table();
        let both = matches!(o.family(), Family::Flange { .. })
            && ["e1", "e2"].iter().all(|r| table.get(r).is_some());
        let room = if both { 0.3 } else { 0.1 };
        assert!(x.abs().max(y.abs()) < room, "{}: {f:?}", o.id);
        // Leads that are bent on their way to the board show their bend: those of some transistors,
        // and those of an LED with three or four, which spread below the lens.
        let bent = match o.family() {
            Family::SingleInLine { .. } | Family::Flange { .. } => {
                ["e1", "e2"].iter().any(|r| o.table().get(r).is_some())
            }
            Family::Radial { pins, .. } => pins > 2,
            _ => false,
        };
        if bent {
            assert!((-off..=0.0).contains(&z), "{}: {f:?}", o.id);
        } else {
            assert!(z.abs() < 0.02, "{}: {f:?}", o.id);
        }
    });
}

/// The bounds of a model after a fit.
fn placed_bounds(t: &[Triangle], f: &Fit) -> [[f64; 3]; 2] {
    let mut out = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in t.iter().flatten().map(|p| put(f, *p)) {
        for k in 0..3 {
            out[0][k] = out[0][k].min(p[k]);
            out[1][k] = out[1][k].max(p[k]);
        }
    }
    out
}

/// A fit that leaves everything where it is.
const UNMOVED: Fit = Fit {
    rotation: [0.0; 3],
    offset: [0.0; 3],
    matched: 0,
    error: 0.0,
    alternatives: 0,
};

/// FP-SUP-2.7: whichever way up a file is, a part that could lie on its side stands.
#[test]
fn a_part_stands_from_any_quarter_turn() {
    for id in [
        "STANDOFF-M2.5-3",
        "STANDOFF-M3-4",
        "STANDOFF-BLIND-M1.6-4",
        "STANDOFF-REVERSE-M3-4.6",
        "SPACER-REVERSE-3.2-6.6",
        "0504",
        "0805",
        "LED-0603",
        "INDUCTOR-TOWER-3015",
        "INDUCTOR-TOWER-5040",
    ] {
        let g = outline(id);
        let model = crate::common::triangles(&g);
        let want = placed_bounds(&model, &UNMOVED);
        for x in [0.0, 90.0, 180.0, 270.0, 1.0, 2.0] {
            for z in [0.0, 90.0, 180.0, 270.0] {
                // The last two lay the part on its left and on its right side.
                let rotation = match x {
                    1.0 => [0.0, 90.0, z],
                    2.0 => [0.0, 270.0, z],
                    _ => [x, 0.0, z],
                };
                let frame = Fit {
                    rotation,
                    offset: [3.0, -7.0, 0.5],
                    ..UNMOVED
                };
                let file = moved(&model, |p| put(&frame, p));
                let f = fit(&file, &g.footprint, None).expect("fits");
                let got = placed_bounds(&file, &f);
                let same = (want.iter().flatten().zip(got.iter().flatten()))
                    .all(|(a, b)| (a - b).abs() < 0.17);
                assert!(
                    same,
                    "{id} from {rotation:?}: {got:?} not {want:?} by {f:?}"
                );
            }
        }
    }
}

/// FP-SUP-2.7: a part that fits on its head as well stands with the Z axis of its file up, else with Y.
#[test]
fn a_part_that_fits_on_its_head_stands() {
    let g = outline("INDUCTOR-CORNER-5D28");
    let model = crate::common::triangles(&g);
    let y_up = moved(&model, |[x, y, z]| [x, z, -y]);
    for (file, rotation) in [(model, [0.0; 3]), (y_up, [90.0, 0.0, 0.0])] {
        let f = fit(&file, &g.footprint, None).expect("fits");
        assert_eq!(f.rotation, rotation, "{f:?}");
        assert!(f.alternatives > 0, "{f:?}");
    }
}

/// FP-SUP-2.4: leads that fit their holes up to the body do not show the standoff. The file does.
#[test]
fn a_part_on_leads_keeps_the_height_of_its_file() {
    for id in ["TO-92", "TO-220-3", "MS-017-AA", "SIP-4", "MS-019-AA"] {
        let g = outline(id);
        let model = crate::common::triangles(&g);
        let at = |dz: f64| {
            let file = moved(&model, |[x, y, z]| [x, y, z + dz]);
            let f = fit(&file, &g.footprint, None).expect("fits");
            assert!(unturned(&f), "{id}: {f:?}");
            f.offset[2] + dz
        };
        assert!(at(0.0).abs() < 1e-9, "{id}: {}", at(0.0));
        // With the origin below the leads or above the body, the body is the stop.
        let seat = at(20.0);
        assert!(
            (-g.package.body.z0 - 0.01..0.0).contains(&seat),
            "{id}: {seat}"
        );
        assert!((at(-20.0) - seat).abs() < 1e-9, "{id}: {seat}");
    }
}

/// FP-SUP-2.6: the middle of a tab and its leads is not that of their lands.
#[test]
fn a_surface_part_keeps_the_origin_of_its_file() {
    for id in ["TO-252-3", "TO-263-7", "SOT-89", "LFPAK-56", "TO-277A"] {
        let g = outline(id);
        let model = crate::common::triangles(&g);
        let f = fit(&model, &g.footprint, None).expect("fits");
        assert!(f.offset.iter().all(|v| v.abs() < 0.01), "{id}: {f:?}");
        // One with another origin is centred.
        let file = moved(&model, |[x, y, z]| [x + 5.0, y, z]);
        let f = fit(&file, &g.footprint, None).expect("fits");
        let off = f.offset[0] + 5.0;
        assert!(off.abs() > 0.1 && off.abs() < 0.2, "{id}: {f:?}");
    }
}

/// FP-SUP-2.6: a small offset of the file is no reason to leave a symmetric part off its lands.
#[test]
fn a_file_that_is_a_little_off_is_centred() {
    for (id, by) in [
        ("SOT-23", [0.2, 0.1]),
        ("0402", [0.2, 0.1]),
        ("QFN-16-3x3-0.4", [0.1, 0.0]),
    ] {
        let g = outline(id);
        let file = moved(&crate::common::triangles(&g), |[x, y, z]| {
            [x + by[0], y + by[1], z]
        });
        let f = fit(&file, &g.footprint, None).expect("fits");
        let off = (0..2).all(|k| (f.offset[k] + by[k]).abs() < 0.08);
        assert!(off, "{id}: {f:?}");
    }
}

/// FP-SUP-2.8: who gave a rotation is not asked for one.
#[test]
fn a_refusal_names_the_rotation_that_was_given() {
    let g = outline("0603");
    let model = crate::common::triangles(&g);
    let given = fit(&model, &g.footprint, Some([0.0, 0.0, 45.0])).expect_err("is askew");
    let text = given.to_string();
    assert!(text.contains("turned by [0, 0, 45] degrees"), "{text}");
    assert!(!text.contains("any quarter turn"), "{text}");
    let small = moved(&model, |p| p.map(|v| v * 9.0));
    let found = fit(&small, &g.footprint, None).expect_err("is too large");
    assert!(found.to_string().contains("in any quarter turn"), "{found}");
}

/// FP-SUP-3.3: a low body and the lead beside reach a land too, but do not stand on it.
#[test]
fn lands_belong_to_the_leads_that_stand_on_them() {
    outlines::each_outline(|o| {
        let g = make(&format!("jedec = \"{}\"", o.id));
        let listed = parts::of_model(&g.model, &g.footprint);
        for land in g.footprint.lands.iter().filter(|l| l.drill.is_none()) {
            let pin = format!("pin_{}", land.number);
            let mut own = listed.iter().filter(|p| p.id == pin).peekable();
            assert!(
                own.peek().is_none() || own.any(|p| p.pads.contains(&land.number)),
                "{}: {pin}",
                o.id
            );
        }
    });
}

/// FP-SUP-3.3, of a file.
#[cfg(feature = "step")]
#[test]
fn lands_belong_to_the_terminals_of_a_file() {
    use footprint_tools::export::step::{StepInfo, write_flat};
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::supplied;

    for id in ["EIA-3216-18", "SOT-89"] {
        let g = outline(id);
        let file = write_flat(&g.model, &StepInfo::default());
        let own = SuppliedModel {
            file: "part.step".into(),
            ..SuppliedModel::default()
        };
        let (placed, _) = supplied::place(&own, file.as_bytes(), &g.footprint).expect("fits");
        for part in parts::of_supplied(&placed, &g.footprint).expect("lists") {
            let number = part.name.strip_prefix("pin_");
            assert_eq!(part.pads, Vec::from_iter(number), "{id}: {part:?}");
        }
    }
}

/// Pin 1 of a free arrangement can be at any corner; the marks go there.
#[test]
fn pin1_marks_follow_pin1() {
    use footprint_tools::footprint::{Draw, Layer};
    let text = header_spec().replace("holes = [", "holes = []\n#");
    for (turn, corner) in [
        (["-2.0", "1.5"], [-1.0, 1.0]),
        (["2.0", "1.5"], [1.0, 1.0]),
        (["2.0", "-1.5"], [1.0, -1.0]),
        (["-2.0", "-1.5"], [-1.0, -1.0]),
    ] {
        let [x, y] = turn;
        let text = text.replacen("at = [-2.0, -1.5]", &format!("at = [{x}, {y}]"), 1);
        let fp = make(&text).footprint;
        let dot = fp.draws.iter().find_map(|d| match d {
            Draw::Circle {
                layer: Layer::Silk,
                center,
                ..
            } => Some(*center),
            _ => None,
        });
        let dot = dot.expect("a pin 1 dot");
        assert!(
            dot[0] * corner[0] > 5.0 && dot[1] * corner[1] > 4.0,
            "{turn:?}: {dot:?}"
        );
        let angled = fp.draws.iter().any(|d| {
            matches!(d, Draw::Line { layer: Layer::Silk, a, b, .. }
                if (a[0] - b[0]).abs() > 0.1 && (a[1] - b[1]).abs() > 0.1
                    && a[0] * corner[0] > 3.0 && a[1] * corner[1] > 2.0)
        });
        assert!(angled, "{turn:?}");
        // The body corner opposite to it stays square.
        let fab = fp.draws.iter().find_map(|d| match d {
            Draw::Polygon {
                layer: Layer::Fab,
                points,
                ..
            } => Some(points),
            _ => None,
        });
        let fab = fab.expect("a body outline");
        assert_eq!(fab.len(), 5);
        assert!(
            !fab.contains(&[5.0 * corner[0], 4.0 * corner[1]]),
            "{turn:?}: {fab:?}"
        );
        assert!(
            fab.contains(&[-5.0 * corner[0], -4.0 * corner[1]]),
            "{turn:?}: {fab:?}"
        );
    }
}

/// A connector on two pins and two shield legs in slots: one leg is solid, the other has two prongs
/// that bulge out below the board, `gap` apart in the middle.
fn forked(gap: f64) -> (String, Vec<Triangle>) {
    let mut spec = String::from(
        "family = { type = \"custom\" }\ndims = { A = 6.0, D = 8.0, E = 10.0 }\n[[pins.extra]]\nnumber = \"1\"\nat = [-1.0, 1.0]\nsize = [1.1, 1.1]\ndrill = 0.7\n[[pins.extra]]\nnumber = \"2\"\nat = [1.5, 1.0]\nsize = [1.1, 1.1]\ndrill = 0.7\n",
    );
    for (number, x, length) in [(3, -3.0, 2.1), (4, 3.0, 1.4)] {
        let _ = write!(
            spec,
            "[[pins.extra]]\nnumber = \"{number}\"\nat = [{x:?}, -2.0]\nsize = [{:?}, 1.4]\nshape = \"oval\"\ndrill = 0.8\nslot_length = {length:?}\n",
            length + 0.6
        );
    }
    let mut t = Vec::new();
    let mut post = |x: [f64; 2], y: f64, z: [f64; 2]| {
        t.extend(block([x[0], y - 0.15, z[0]], [x[1], y + 0.15, z[1]], 0.0));
    };
    post([-1.2, -0.8], 1.0, [-2.4, 0.0]);
    post([1.3, 1.7], 1.0, [-2.4, 0.0]);
    post([2.5, 3.5], -2.0, [-2.4, 0.0]);
    for side in [-1.0, 1.0] {
        let mut prong = |from: f64, to: f64, z: [f64; 2]| {
            let ends = [-3.0 + side * from, -3.0 + side * to];
            post([ends[0].min(ends[1]), ends[0].max(ends[1])], -2.0, z);
        };
        prong(gap / 2.0, 1.15, [-3.5, -1.5]);
        prong(gap / 2.0, 1.0, [-1.5, 0.0]);
    }
    t.extend(block([-5.0, -4.0, 0.0], [5.0, 4.0, 6.0], 0.0));
    (spec, t)
}

/// FP-SUP-2.4
#[test]
fn the_prongs_of_a_forked_leg_share_a_slot() {
    let (spec, model) = forked(0.7);
    let fp = make(&spec).footprint;
    let frames: &[Frame] = &[
        |[x, y, z]| [x, y, z],
        |[x, y, z]| [y + 1.0, -x, z - 3.0],
        |[x, y, z]| [x, z, -y],
    ];
    let points = [[-3.0, -2.0, 0.0], [1.5, 1.0, -2.4]];
    check_frames(&model, &fp, frames, 4, 0.0, &points);
    // Both prongs have to go into the slot.
    let short = spec.replace("slot_length = 2.1", "slot_length = 1.2");
    let e = fit(&model, &make(&short).footprint, None).expect_err("does not fit");
    assert!(e.to_string().contains("holes"), "{e}");
}

/// FP-SUP-1.5: a plate with a hole in it, both of its sides drawn twice, becomes flat faces.
#[cfg(feature = "models")]
#[test]
fn a_vrml_model_becomes_a_step_file() {
    use ecad_model::board::{Model3d, ModelFormat, ModelSource};
    use footprint_tools::supplied;

    let text = "#VRML V2.0 utf8
Shape{ appearance Appearance { material Material { diffuseColor 0.25 0.36 1.0 } }
geometry IndexedFaceSet { solid FALSE coord DEF co Coordinate { point [
0 0 0, 4 0 0, 4 4 0, 0 4 0, 1 1 0, 3 1 0, 3 3 0, 1 3 0, 0 0 2, 4 0 2 ] }
coordIndex [ 0,1,5,-1, 0,5,4,-1, 1,2,6,-1, 1,6,5,-1, 2,3,7,-1, 2,7,6,-1, 3,0,4,-1, 3,4,7,-1,
5,1,0,-1, 1,0,8,-1, 1,8,9,-1 ] } }";
    let model = Model3d {
        source: ModelSource::Embedded {
            name: "plate.wrl".into(),
            data: text.as_bytes().into(),
        },
        format: ModelFormat::Wrl,
        rotation: [0.0, 0.0, 90.0],
        ..Model3d::from_path("plate.wrl")
    };
    let (step, _) = supplied::to_step(&model).expect("a STEP file");
    assert_eq!(
        (step.format, step.rotation),
        (ModelFormat::Step, model.rotation)
    );
    let ModelSource::Embedded { name, data } = &step.source else {
        panic!("not embedded");
    };
    assert_eq!(name, "plate.step");
    let written = String::from_utf8_lossy(data);
    // The plate with its hole, and the wall.
    assert_eq!(written.matches("ADVANCED_FACE(").count(), 2);
    assert_eq!(written.matches("FACE_BOUND(").count(), 1);
    assert_eq!(written.matches("OPEN_SHELL(").count(), 1);
    assert!(written.contains("COLOUR_RGB('',0.25,0.36,1.)"), "{written}");
    #[cfg(feature = "step")]
    {
        let area = |t: &Triangle| {
            let [a, b] = [1, 2].map(|i| [0, 1, 2].map(|k| t[i][k] - t[0][k]));
            let n = [0, 1, 2].map(|k| {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                a[i] * b[j] - a[j] * b[i]
            });
            n.iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0
        };
        let read = supplied::triangles(name, data).expect("reads");
        let total: f64 = read.iter().map(area).sum();
        // One unit of VRML is 2.54 mm.
        assert!((total - (12.0 + 8.0) * 2.54 * 2.54).abs() < 1e-3, "{total}");
    }
    assert_eq!(supplied::to_step(&step).expect("as it is"), (step, vec![]));
    let broken = Model3d {
        source: ModelSource::Embedded {
            name: "x.wrl".into(),
            data: b"nonsense".as_slice().into(),
        },
        ..model
    };
    assert!(supplied::to_step(&broken).is_err());
}

#[test]
fn unplated_holes_reach_the_board() {
    use ecad_model::board::PadKind;
    let g = make(&header_spec());
    let board = footprint_tools::ecad::to_board(&g.footprint, Vec::new());
    let holes: Vec<_> = (board.pads.iter())
        .filter(|p| p.kind == PadKind::NonPlated)
        .collect();
    assert_eq!(holes.len(), 2);
    assert!(holes.iter().all(|h| {
        h.number.is_empty()
            && h.drill
                .as_ref()
                .is_some_and(|d| d.diameter == h.size.width && !d.plated)
    }));
    let bad = header_spec().replace("diameter = 1.1", "diameter = 0.0");
    let spec = Spec::from_toml(&bad).expect("a spec");
    assert!(generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default()).is_err());
}

/// A model file goes in as it is, placed; what the spec gives is kept.
#[cfg(feature = "step")]
#[test]
fn a_step_file_is_placed() {
    use ecad_model::board::{ModelFormat, ModelSource};
    use ecad_model::geometry::mm;
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::{export, supplied};

    let g = make("jedec = \"MS-012-AA\"");
    let info = export::step::StepInfo {
        name: "part".into(),
        description: String::new(),
        timestamp: String::new(),
    };
    let step = export::step::write(&g.model, &info).into_bytes();
    let mut spec = SuppliedModel {
        file: "models/part.STEP".into(),
        ..SuppliedModel::default()
    };
    let (model, fit) = supplied::place(&spec, &step, &g.footprint).expect("fits");
    let fit = fit.expect("was searched for");
    assert_eq!((fit.matched, model.rotation), (8, [0.0; 3]));
    assert_eq!(model.format, ModelFormat::Step);
    assert!(matches!(&model.source, ModelSource::Embedded { name, data }
            if name == "part.STEP" && data[..] == step[..]));
    spec.rotation = Some([0.0, 0.0, 90.0]);
    spec.offset = Some([1.0, 2.0, 3.0]);
    let (model, fit) = supplied::place(&spec, &step, &g.footprint).expect("as given");
    assert_eq!(fit, None);
    assert_eq!(
        (model.rotation, model.offset.y),
        ([0.0, 0.0, 90.0], mm(2.0))
    );
    assert!(supplied::place(&SuppliedModel::default(), b"nonsense", &g.footprint).is_err());
}

/// FP-SUP-2.3: without contacts, the model's own origin is the placement datum.
#[cfg(feature = "models")]
#[test]
fn mechanical_models_default_to_their_own_frame() {
    use ecad_model::geometry::{Point3, mm};
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::{ecad, export, supplied};

    let made = make("family = { type = 'custom' }\ndims = { A = 2, D = 6, E = 4 }");
    let bytes = export::wrl::write(&made.model).into_bytes();
    let mut spec = SuppliedModel {
        file: "spacer.wrl".into(),
        ..SuppliedModel::default()
    };
    let (placed, fit) = supplied::place(&spec, &bytes, &made.footprint).expect("as drawn");
    assert!(fit.is_none());
    assert_eq!(placed.rotation, [0.0; 3]);
    assert_eq!(placed.offset, Point3::default());
    let board = ecad::to_board(&made.footprint, Vec::new());
    spec.offset = Some([0.0, 0.0, 1.25]);
    let (placed, fit) = supplied::place_on_board(&spec, &bytes, &board).expect("shift");
    assert!(fit.is_none());
    assert_eq!(placed.offset.z, mm(1.25));
    assert_eq!(placed.rotation, [0.0; 3]);
    assert!(supplied::place(&spec, b"invalid model", &made.footprint).is_err());
}

#[test]
fn a_generated_model_takes_colors_by_solid() {
    let text = "jedec = \"SOT-23\"\n[model]\ncolors = { body = \"#ffffff\", \"pin_*\" = \"#ff0000\", pin_3 = [0.0, 1.0, 0.0] }\n";
    let g = make(text);
    let color = |name: &str| {
        let s = g.model.solids.iter().find(|s| s.name == name);
        s.map(|s| s.color)
    };
    assert_eq!(color("body"), Some([1.0; 4]));
    assert_eq!(color("pin_1"), Some([1.0, 0.0, 0.0, 1.0]));
    assert_eq!(color("pin_3"), Some([0.0, 1.0, 0.0, 1.0]));

    let list = parts::of_model(&g.model, &g.footprint);
    let pads = |id: &str| {
        let p = list.iter().find(|p| p.id == id);
        p.expect("the part").pads.clone()
    };
    for n in ["1", "2", "3"] {
        assert_eq!(pads(&format!("pin_{n}")), [n]);
    }
    assert_eq!(pads("body"), [""; 0]);

    let spec = Spec::from_toml(&text.replace("pin_3", "pin_9")).expect("a spec");
    let e = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default());
    let e = e.expect_err("no such pin").to_string();
    assert!(e.contains("pin_9") && e.contains("pin_3"), "{e}");
}

#[cfg(feature = "step")]
#[test]
fn shared_pins_take_one_color_and_can_be_picked_separately() {
    use footprint_tools::export::step;
    use footprint_tools::spec::{Color, SuppliedModel};
    use footprint_tools::supplied::ModelFile;

    for id in ["SOT-23", "BGA-64-5x5-0.5"] {
        let made = outline(id);
        let step = step::write(&made.model, &step::StepInfo::default());
        let mut file = ModelFile::new("part.step", step.as_bytes());
        let mut spec = SuppliedModel::default();
        let footprint = &made.footprint;
        let (plain, _) = file.place(&spec, footprint).expect("placed");
        let parts = file.parts(&plain, footprint).expect("parts");
        let pins = parts
            .iter()
            .find(|p| p.name.starts_with("pin_"))
            .expect("pins");
        assert_eq!(pins.pads.len(), footprint.lands.len(), "{id}");
        spec.colors
            .insert(pins.id.clone(), Color::Hex("#ff0000".into()));
        let (red, _) = file.place(&spec, footprint).expect("coloured");
        let view = file.view(&red, footprint).expect("view");
        for pad in &pins.pads {
            let mesh = view.meshes.iter().find(|m| m.contact.as_ref() == Some(pad));
            assert_eq!(
                mesh.map(|m| m.finish.color),
                Some([1.0, 0.0, 0.0, 1.0]),
                "{id} {pad}"
            );
        }
    }
}

#[cfg(feature = "step")]
#[test]
fn a_supplied_step_file_takes_colors_by_part() {
    use ecad_model::board::ModelSource;
    use footprint_tools::spec::{Color, SuppliedModel};
    use footprint_tools::{export, supplied};

    let g = make("jedec = \"SOT-23\"");
    let info = export::step::StepInfo::default();
    let step = export::step::write_flat(&g.model, &info).into_bytes();
    let mut spec = SuppliedModel {
        file: "sot23.step".into(),
        rotation: Some([0.0; 3]),
        offset: Some([0.0; 3]),
        ..SuppliedModel::default()
    };
    let (plain, _) = supplied::place(&spec, &step, &g.footprint).expect("placed");
    let list = parts::of_supplied(&plain, &g.footprint).expect("parts");
    let pin = list.iter().find(|p| p.pads == ["2"]).expect("pin 2");
    let body = list.iter().find(|p| p.pads.is_empty()).expect("the body");
    assert_ne!(pin.id, body.id);

    spec.colors = BTreeMap::from([
        ("*".to_owned(), Color::Hex("#101010".into())),
        (pin.id.clone(), Color::Hex("#c0c0c0".into())),
    ]);
    let (colored, _) = supplied::place(&spec, &step, &g.footprint).expect("placed");
    for p in parts::of_supplied(&colored, &g.footprint).expect("parts") {
        let want = if p.id == pin.id { 192.0 } else { 16.0 } / 255.0;
        let got = p.color.expect("a color")[0];
        assert!((got - want).abs() < 0.005, "{}: {got}", p.id);
    }

    // Only STEP files have parts.
    spec.file = "sot23.wrl".into();
    let wrl = export::wrl::write(&g.model).into_bytes();
    supplied::place(&spec, &wrl, &g.footprint).expect_err("no parts in VRML");
    spec.colors.clear();
    let (model, _) = supplied::place(&spec, &wrl, &g.footprint).expect("placed");
    let ModelSource::Embedded { data, .. } = &model.source else {
        panic!("not embedded");
    };
    assert_eq!(data[..], wrl[..]);
}

/// FP-SUP-1.6: a file with names in another encoding than UTF-8 takes colours, and keeps the bytes of
/// the names.
#[cfg(feature = "step")]
#[test]
fn a_step_file_in_latin_1_takes_colors() {
    use ecad_model::board::ModelSource;
    use footprint_tools::spec::{Color, SuppliedModel};
    use footprint_tools::{export, supplied};

    let g = make("jedec = \"SOT-23\"");
    let info = export::step::StepInfo {
        name: "GehXuse".into(),
        ..export::step::StepInfo::default()
    };
    let mut step = export::step::write_flat(&g.model, &info).into_bytes();
    let count = |bytes: &[u8]| bytes.windows(7).filter(|w| w == b"Geh\xe4use").count();
    let names: Vec<usize> = (0..step.len())
        .filter(|i| step[*i..].starts_with(b"GehXuse"))
        .collect();
    for i in &names {
        step[i + 3] = 0xe4;
    }
    assert!(!names.is_empty() && count(&step) == names.len());
    let spec = SuppliedModel {
        file: "sot23.step".into(),
        colors: BTreeMap::from([("*".to_owned(), Color::Hex("#101010".into()))]),
        ..SuppliedModel::default()
    };
    let (model, _) = supplied::place(&spec, &step, &g.footprint).expect("placed");
    let list = parts::of_supplied(&model, &g.footprint).expect("parts");
    let dark = |p: &parts::Part| p.color.is_some_and(|c| (c[0] - 16.0 / 255.0).abs() < 0.005);
    assert!(list.len() == 4 && list.iter().all(dark));
    let ModelSource::Embedded { data, .. } = &model.source else {
        panic!("not embedded");
    };
    assert_eq!(count(data), names.len());
}

/// One file placed several times: read once, the same contents each time.
#[cfg(feature = "models")]
#[test]
fn a_model_file_is_placed_again() {
    use ecad_model::board::{ModelFormat, ModelSource};
    use footprint_tools::export;
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::supplied::{ModelFile, place};

    let small = make("jedec = \"MS-012-AA\"");
    let wrl = export::wrl::write(&small.model).into_bytes();
    let spec = SuppliedModel {
        file: "models/part.wrl".into(),
        ..SuppliedModel::default()
    };
    let mut file = ModelFile::new(&spec.file, &wrl);
    let once = place(&spec, &wrl, &small.footprint).expect("fits");
    assert_eq!(once.1.expect("searched for").matched, 8);
    let data = |m: &ecad_model::board::Model3d| match &m.source {
        ModelSource::Embedded { data, .. } => data.clone(),
        s => panic!("{s:?}"),
    };
    let first = file.place(&spec, &small.footprint).expect("fits");
    let again = file.place(&spec, &small.footprint).expect("fits again");
    assert_eq!((&first, &again), (&once, &once));
    assert_eq!(first.0.format, ModelFormat::Wrl);
    assert!(std::sync::Arc::ptr_eq(&data(&first.0), &data(&again.0)));
    // Another footprint is searched anew.
    let other = make("jedec = \"SOT-23\"");
    file.place(&spec, &other.footprint)
        .expect_err("does not fit");
    file.place(&spec, &small.footprint).expect("fits once more");
}

/// FP-SUP-2.2: a place that the spec gives does not make a model of any file.
#[cfg(feature = "models")]
#[test]
fn a_file_that_is_no_model_is_refused_wherever_it_goes() {
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::supplied::place;

    let made = make("jedec = 'SOT-23'");
    for file in ["a.wrl", "a.stl", "a.step", "a.sldprt"] {
        let spec = SuppliedModel {
            file: file.into(),
            rotation: Some([0.0; 3]),
            offset: Some([0.0; 3]),
            ..SuppliedModel::default()
        };
        let e = place(&spec, b"%PDF-1.7 <html>", &made.footprint).expect_err(file);
        assert!(e.to_string().contains(file), "{e}");
    }
}

/// Without the STEP reader, a STEP file is refused with the reason.
#[cfg(all(feature = "models", not(feature = "step")))]
#[test]
fn a_step_file_needs_the_step_feature() {
    use footprint_tools::spec::SuppliedModel;

    let g = make("jedec = \"SOT-23\"");
    let info = footprint_tools::export::step::StepInfo::default();
    let step = footprint_tools::export::step::write(&g.model, &info);
    let spec = SuppliedModel {
        file: "sot23.step".into(),
        ..SuppliedModel::default()
    };
    let e = footprint_tools::supplied::place(&spec, step.as_bytes(), &g.footprint);
    assert!(e.expect_err("no reader").to_string().contains("`step`"));

    // File content gives the same answer with no extension, even in an archive.
    let zip = pcb_scene3d::archive::pack_step("part", step.as_bytes()).unwrap();
    for bytes in [step.as_bytes(), &zip] {
        let err = footprint_tools::supplied::triangles("part", bytes).expect_err("no reader");
        assert_eq!(
            err.reason,
            footprint_tools::supplied::ModelReason::FormatNotBuilt
        );
    }
    // Manual placement without a STEP reader only checks the signature.
    let spec = SuppliedModel {
        rotation: Some([0.0; 3]),
        offset: Some([0.0; 3]),
        ..spec
    };
    let commented = format!("/* supplied by maker */\n{step}");
    footprint_tools::supplied::place(&spec, commented.as_bytes(), &g.footprint).unwrap();
}

#[cfg(feature = "step")]
mod refined {
    use std::collections::{BTreeMap, BTreeSet};

    use ecad_model::board::{Model3d, ModelSource};
    use footprint_tools::spec::{ModelArea, SuppliedModel};
    use footprint_tools::supplied::{ModelFile, to_step};
    use footprint_tools::{Generated, export, parts};
    use pcb_scene3d::loaders::read_bytes;

    fn part() -> Generated {
        super::make("jedec = \"SOT-23\"")
    }

    /// The model of a SOT-23 as STEP and VRML.
    fn files(made: &Generated) -> [ModelFile; 2] {
        let step = export::step::write(&made.model, &export::step::StepInfo::default());
        let wrl = export::wrl::write(&made.model);
        [
            ModelFile::new("a.step", step.as_bytes()),
            ModelFile::new("a.wrl", wrl.as_bytes()),
        ]
    }

    fn materials(model: &Model3d) -> BTreeSet<(String, bool)> {
        let ModelSource::Embedded { data, .. } = &model.source else {
            panic!("not embedded");
        };
        let read = read_bytes(data, model.format).expect("reads");
        let look = read.materials.into_iter();
        look.map(|m| (m.name, m.metallic > 0.5)).collect()
    }

    /// FP-SUP-4.1, FP-SUP-4.2, FP-SUP-1.5
    #[test]
    fn a_model_gets_the_recommended_finishes() {
        let made = part();
        for mut file in files(&made) {
            let mut spec = SuppliedModel::default();
            let (plain, fit) = file.place(&spec, &made.footprint).expect("fits");
            let survey = file.survey(&spec).expect("a survey");
            assert!(survey.colors.iter().any(|c| c.suggested.id == "metal"));
            spec.recommend(&survey);
            let (model, again) = file.place(&spec, &made.footprint).expect("fits");
            assert_eq!(fit, again);
            assert_ne!(model.source, plain.source);
            let found = materials(&model);
            assert!(found.contains(&("metal".to_owned(), true)), "{found:?}");
            assert!(
                found
                    .iter()
                    .all(|(name, _)| name == "metal" || name.starts_with("plastic-"))
            );
            // A file for a program that takes STEP only keeps them.
            assert_eq!(materials(&to_step(&model).expect("a STEP file").0), found);
            // Neither is a decision too.
            let mut own = SuppliedModel {
                finishes: Some(BTreeMap::new()),
                remove_marks: Some(BTreeSet::new()),
                ..SuppliedModel::default()
            };
            own.recommend(&survey);
            assert_eq!(file.place(&own, &made.footprint).expect("fits").0, plain);
        }
    }

    /// FP-SUP-4.2
    #[test]
    fn a_plastic_colour_of_the_spec_stays() {
        let made = part();
        let [mut file, _] = files(&made);
        let hex = |s: &str| footprint_tools::spec::Color::Hex(s.into());
        let mut spec = SuppliedModel {
            colors: BTreeMap::from([
                ("1".to_owned(), hex("#A0A4A8")),
                ("2".to_owned(), hex("#803010")),
            ]),
            ..SuppliedModel::default()
        };
        let survey = file.survey(&spec).expect("a survey");
        let all = survey.recommended().finishes;
        assert!(all.contains_key("#803010"), "{all:?}");
        spec.recommend(&survey);
        let mut left = all;
        left.remove("#803010");
        assert_eq!(left["#a0a4a8"], "metal");
        assert_eq!(spec.finishes, Some(left));
    }

    /// FP-SUP-4.3
    #[test]
    fn finishes_go_by_the_colours_of_the_spec() {
        let made = part();
        let [mut file, _] = files(&made);
        let red = footprint_tools::spec::Color::Hex("#ff0000".into());
        let mut spec = SuppliedModel {
            colors: BTreeMap::from([("1".to_owned(), red)]),
            ..SuppliedModel::default()
        };
        let survey = file.survey(&spec).expect("a survey");
        assert!(survey.colors.iter().any(|c| c.key() == "#ff0000"));
        spec.finishes = Some(BTreeMap::from([("#FF0000".to_owned(), "gold".to_owned())]));
        let (model, _) = file.place(&spec, &made.footprint).expect("fits");
        let listed = file.parts(&model, &made.footprint).expect("parts");
        let read = parts::of_supplied(&model, &made.footprint).expect("parts");
        assert_eq!(listed.len(), read.len());
        for (a, b) in listed.iter().zip(&read) {
            assert_eq!((&a.id, &a.pads), (&b.id, &b.pads));
            let near = |x: f32, y: f32| (x - y).abs() < 1e-3;
            let (a, b) = (a.color.expect("a colour"), b.color.expect("a colour"));
            assert!((0..4).all(|k| near(a[k], b[k])), "{a:?} {b:?}");
        }
    }

    /// FP-SUP-4.4
    #[test]
    fn what_is_not_there_is_an_error_with_what_is() {
        let made = part();
        for mut file in files(&made) {
            let mut refused = |finishes: &[(&str, &str)], marks: &[&str]| {
                let owned = |s: &str| s.to_owned();
                let finishes = finishes.iter().map(|(k, v)| (owned(k), owned(v)));
                let spec = SuppliedModel {
                    finishes: Some(finishes.collect()),
                    remove_marks: Some(marks.iter().map(|m| owned(m)).collect()),
                    ..SuppliedModel::default()
                };
                let e = file.place(&spec, &made.footprint).expect_err("refused");
                e.to_string()
            };
            let e = refused(&[("#123456", "gold")], &[]);
            assert!(e.contains("no colour #123456; there are #"), "{e}");
            let e = refused(&[("#123456", "silver")], &[]);
            assert!(e.contains("no finish silver; there are metal, gold"), "{e}");
            let e = refused(&[], &["W9"]);
            assert!(e.contains("no mark W9; "), "{e}");
        }
    }

    /// FP-SUP-4.6: pieces get a metal or plastic of their own, whatever their colour.
    #[test]
    fn pieces_get_finishes_of_their_own() {
        let made = part();
        for mut file in files(&made) {
            let mut spec = SuppliedModel::default();
            let found = file.pieces(&spec).expect("pieces");
            let last = found.parts.last().expect("a part").id.clone();
            let area = |pieces: &[&str], finish: &str| ModelArea {
                name: String::new(),
                pieces: pieces.iter().map(|p| (*p).to_owned()).collect(),
                finish: finish.to_owned(),
            };
            spec.areas = Some(vec![
                area(&["*"], "plastic-signal-blue"),
                area(&[&last], "gold"),
            ]);
            let (model, _) = file.place(&spec, &made.footprint).expect("fits");
            let expected = [("gold", true), ("plastic-signal-blue", false)];
            let expected = expected.map(|(name, is_metal)| (name.to_owned(), is_metal));
            assert_eq!(materials(&model), BTreeSet::from(expected));
            if let Ok(listed) = file.parts(&model, &made.footprint) {
                let read = parts::of_supplied(&model, &made.footprint).expect("parts");
                let colors = |all: &[parts::Part]| all.iter().map(|p| p.color).collect::<Vec<_>>();
                assert_eq!(colors(&listed), colors(&read));
                let [.., before, gold] = &colors(&listed)[..] else {
                    panic!("two parts");
                };
                assert_ne!(before, gold);
            }
            spec.areas = Some(vec![area(&["1", "99"], "gold")]);
            let e = file.place(&spec, &made.footprint).expect_err("refused");
            let e = e.to_string();
            assert!(e.contains("no piece 99; there are 1, "), "{e}");
            assert!(e.contains("and the faces f1 to f"), "{e}");
        }
    }

    /// FP-SUP-4.2: the spec says it in both formats, and a key twice is a mistake.
    #[test]
    fn a_spec_names_finishes_and_marks() {
        use footprint_tools::Spec;
        let text = "jedec = 'SOT-23'\n[model]\nfile = 'a.step'\nremove_marks = ['W1']\n\
                    [[model.areas]]\npieces = ['1.*', 'f3']\nfinish = 'gold'\n\
                    [model.finishes]\n'#c0c0c0' = 'metal'\n";
        let spec = Spec::from_toml(text).expect("a spec");
        let own = spec.model.clone().expect("a model");
        assert_eq!(own.choices().finishes["#c0c0c0"], "metal");
        assert_eq!(own.choices().areas[0].pieces, ["1.*", "f3"]);
        assert_eq!(own.choices().remove, BTreeSet::from(["W1".to_owned()]));
        let again = Spec::from_toml(&spec.to_toml().expect("text")).expect("a spec");
        assert_eq!(again.model, spec.model);
        let twice = "{\"jedec\":\"SOT-23\",\"model\":{\"finishes\":{\"#1\":\"a\",\"#1\":\"b\"}}}";
        Spec::from_json(twice).expect_err("the same colour twice");
    }
}

#[cfg(feature = "step")]
mod iges {
    use ecad_model::board::{Model3d, ModelFormat, ModelSource};
    use footprint_tools::spec::SuppliedModel;
    use footprint_tools::supplied::{CONVERTED, LEFT_OUT, ModelFile, to_step, triangles};

    use super::make;

    type P = [f64; 3];

    /// An IGES file of blocks, each side a bounded plane with four lines of its own, and an entity of the
    /// type `other` behind them.
    fn blocks(all: &[[P; 2]], other: Option<u32>) -> String {
        let mut entities: Vec<(u32, u32, String)> = Vec::new();
        for [low, high] in all {
            for side in 0..6 {
                let (k, up) = (side % 3, side / 3 == 1);
                let corner = |i: usize, j: usize| {
                    let mut p = if up { *high } else { *low };
                    p[(k + 1) % 3] = [low, high][i][(k + 1) % 3];
                    p[(k + 2) % 3] = [low, high][j][(k + 2) % 3];
                    p
                };
                let points = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                let first = 2 * entities.len() + 1;
                for i in 0..4 {
                    let ([a, b, c], [x, y, z]) = (points[i], points[(i + 1) % 4]);
                    entities.push((110, 0, format!("110,{a},{b},{c},{x},{y},{z};")));
                }
                let lines = [first, first + 2, first + 4, first + 6];
                let [a, b, c, d] = lines;
                entities.push((102, 0, format!("102,4,{a},{b},{c},{d};")));
                let mut normal = [0; 3];
                normal[k] = 1;
                let ([x, y, z], at) = (normal, points[0][k]);
                entities.push((108, 1, format!("108,{x},{y},{z},{at},{};", first + 8)));
            }
        }
        entities.extend(other.map(|kind| (kind, 0, format!("{kind},1,0,0,0;"))));
        let card = |body: String, section: char, n: usize| format!("{body:<72}{section}{n:>7}\n");
        let mut out = card("blocks".into(), 'S', 1);
        out += &card(
            ",,1Hx,1Hx,1Hx,1Hx,32,38,6,308,15,,1,2,2HMM,1,0.1,,1E-5,;".into(),
            'G',
            1,
        );
        for (i, (kind, form, _)) in entities.iter().enumerate() {
            let first = format!("{kind:>8}{:>8}{}", i + 1, format!("{:>8}", 0).repeat(7));
            out += &card(first, 'D', 2 * i + 1);
            let second = format!("{kind:>8}{0:>8}{0:>8}{1:>8}{form:>8}", 0, 1);
            out += &card(second, 'D', 2 * i + 2);
        }
        for (i, (_, _, fields)) in entities.iter().enumerate() {
            out += &card(format!("{fields:<64}{:>8}", 2 * i + 1), 'P', i + 1);
        }
        out + &card(String::new(), 'T', 1)
    }

    /// A chip resistor 0603, lying on its side, away from the origin.
    fn chip() -> String {
        let at = |x0: f64, x1: f64, y: f64, z: f64| {
            // Z of the part is Y of the file.
            let (low, high) = ([x0 + 5.0, 1.0 + z, -y], [x1 + 5.0, 1.45 - z, y]);
            [low, high]
        };
        blocks(
            &[
                at(-0.8, -0.5, 0.4, 0.0),
                at(-0.5, 0.5, 0.38, 0.02),
                at(0.5, 0.8, 0.4, 0.0),
            ],
            None,
        )
    }

    /// FP-SUP-1.8
    #[test]
    fn an_iges_model_goes_in_as_step() {
        let made = make("jedec = '0603'");
        let own = SuppliedModel {
            file: "maker/R0603.IGS".into(),
            ..SuppliedModel::default()
        };
        let mut file = ModelFile::new(&own.file, chip().as_bytes());
        let (placed, fit) = file.place(&own, &made.footprint).expect("fits");
        assert_eq!(fit.expect("searched for").matched, 2);
        assert_eq!(placed.format, ModelFormat::Step);
        let ModelSource::Embedded { name, data } = &placed.source else {
            panic!("not embedded");
        };
        assert_eq!(name, "R0603.step");
        let text = String::from_utf8_lossy(data);
        assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 3);
        let parts = file.parts(&placed, &made.footprint).expect("lists");
        let pads: Vec<_> = parts.iter().map(|p| p.pads.concat()).collect();
        assert_eq!(pads.len(), 3);
        assert!(
            pads.contains(&"1".to_owned()) && pads.contains(&"2".to_owned()),
            "{pads:?}"
        );
        let [note] = file.notes() else {
            panic!("one note: {:?}", file.notes());
        };
        assert_eq!(note.code, CONVERTED);
        assert_eq!(
            note.message,
            "R0603.IGS: converted from IGES to STEP, 3 solids"
        );
        assert_eq!(
            triangles("a.iges", chip().as_bytes()).expect("reads").len(),
            36
        );
    }

    /// FP-SUP-1.1
    #[test]
    fn a_compressed_step_model_goes_in_unpacked() {
        let made = make("jedec = '0603'");
        let own = SuppliedModel::default();
        let source = |name: &str, bytes: &[u8]| {
            let mut file = ModelFile::new(name, bytes);
            let (placed, _) = file.place(&own, &made.footprint).expect("fits");
            assert_eq!(placed.format, ModelFormat::Step);
            match placed.source {
                ModelSource::Embedded { name, data } => (name, data),
                other => panic!("not embedded: {other:?}"),
            }
        };
        let plain = source("R0603.igs", chip().as_bytes());
        let packed = pcb_scene3d::archive::pack_step("R0603", &plain.1).expect("packs");
        for end in ["stpZ", "STEPZ", "stp.gz", "stpA"] {
            let (name, data) = source(&format!("maker/R0603.{end}"), &packed);
            assert!(data == plain.1, "{end}");
            assert!(
                ["R0603.step", "R0603.stp"].contains(&name.as_str()),
                "{name}"
            );
        }
        assert_eq!(source("R0603.p21", &plain.1), plain);
        // A file that calls itself plain is told by its contents.
        assert_eq!(source("R0603.step", &packed), plain);
        for (file, bytes) in [
            ("R0603.stpz", packed.into()),
            ("R0603.P21", plain.1.clone()),
        ] {
            let placed = Model3d::embedded(file, ModelFormat::from_path(file), bytes);
            let (step, notes) = to_step(&placed).expect("unpacks");
            assert_eq!(notes, []);
            assert!(matches!(&step.source, ModelSource::Embedded { name, data }
                if name == "R0603.step" && *data == plain.1));
        }
    }

    /// FP-SUP-1.1: an extension that is none of a model's leaves it to the contents.
    #[test]
    fn a_model_is_told_by_its_contents() {
        use std::sync::Arc;

        let made = make("jedec = '0603'");
        let own = SuppliedModel::default();
        let open = |name: &str, bytes: &[u8]| {
            let mut file = ModelFile::new(name, bytes);
            let notes = file
                .notes()
                .iter()
                .map(|n| n.code.clone())
                .collect::<Vec<_>>();
            let (placed, _) = file.place(&own, &made.footprint).expect("fits");
            let ModelSource::Embedded { name, data } = placed.source else {
                panic!("not embedded");
            };
            (name, placed.format, data, notes)
        };
        let (_, _, step, _) = open("R0603.igs", chip().as_bytes());
        let packed = pcb_scene3d::archive::pack_step("R0603", &step).expect("packs");
        for (name, bytes, want) in [
            ("R0603.zip", &packed[..], "R0603.step"),
            ("R0603.stp.zip", &packed[..], "R0603.stp"),
            ("R0603.txt", &step[..], "R0603.step"),
            ("R-1.27", &step[..], "R-1.27.step"),
            ("R0603", &step[..], "R0603.step"),
        ] {
            let (opened, format, data, notes) = open(name, bytes);
            assert_eq!((opened.as_str(), format), (want, ModelFormat::Step));
            assert!(data == step && notes.is_empty(), "{want}");
            // One that is on a board already.
            let source = Arc::<[u8]>::from(bytes);
            let placed = Model3d::embedded(name, ModelFormat::Unknown, source.clone());
            let (again, notes) = to_step(&placed).expect("a STEP file");
            assert_eq!(notes, Vec::new());
            assert_eq!(again.format, ModelFormat::Step);
            let ModelSource::Embedded { name, data } = &again.source else {
                panic!("not embedded");
            };
            assert_eq!(name, want);
            assert_eq!(*data, step);
            if bytes == step.as_ref() {
                assert!(Arc::ptr_eq(data, &source));
            }
        }
        for name in ["R0603", "R0603.zip"] {
            let (name, format, data, notes) = open(name, chip().as_bytes());
            assert_eq!((name.as_str(), format), ("R0603.step", ModelFormat::Step));
            assert_eq!(notes, [CONVERTED]);
            assert!(data == step);
        }
    }

    /// FP-SUP-1.5, FP-SUP-1.8: a model that is on a board already.
    #[test]
    fn a_placed_iges_model_becomes_step() {
        let of = |text: String| Model3d {
            source: ModelSource::Embedded {
                name: "R.igs".into(),
                data: text.into_bytes().into(),
            },
            rotation: [90.0, 0.0, 0.0],
            ..Model3d::from_path("R.igs")
        };
        let model = of(chip());
        assert_eq!(model.format, ModelFormat::Iges);
        let (step, notes) = to_step(&model).expect("a STEP file");
        assert_eq!(
            (step.format, step.rotation),
            (ModelFormat::Step, model.rotation)
        );
        assert!(matches!(&step.source, ModelSource::Embedded { name, .. } if name == "R.step"));
        let with_suffix =
            Model3d::embedded("R.iges.GZ", ModelFormat::Iges, chip().into_bytes().into());
        let converted = to_step(&with_suffix).expect("a STEP file").0;
        assert!(
            matches!(&converted.source, ModelSource::Embedded { name, .. } if name == "R.step")
        );
        let codes = |notes: &[ecad_model::Diagnostic]| -> Vec<String> {
            notes.iter().map(|n| n.code.clone()).collect()
        };
        assert_eq!(codes(&notes), [CONVERTED]);
        // What was left out is told.
        let (_, notes) =
            to_step(&of(blocks(&[[[0.0; 3], [1.0; 3]]], Some(158)))).expect("a STEP file");
        assert_eq!(codes(&notes), [CONVERTED, LEFT_OUT]);
        assert!(to_step(&of("nonsense".into())).is_err());
    }

    /// FP-SUP-1.8, FP-PART-1.2
    #[test]
    fn what_an_iges_model_loses_is_said() {
        let bad = ModelFile::new("a.igs", b"nonsense");
        assert_eq!(bad.notes(), []);
        let block = [[[0.0; 3], [1.0; 3]]];
        let file = ModelFile::new("a.igs", blocks(&block, Some(158)).as_bytes());
        let codes: Vec<&str> = file.notes().iter().map(|n| n.code.as_str()).collect();
        assert_eq!(codes, [CONVERTED, LEFT_OUT]);
        assert!(file.notes()[1].message.contains("1 of type 158"));
    }

    /// FP-PART-1.2
    #[cfg(feature = "symbols")]
    #[test]
    fn a_part_warns_of_what_its_model_lost() {
        let block = [[[0.0; 3], [1.0; 3]]];
        let mut file = ModelFile::new("a.igs", blocks(&block, Some(158)).as_bytes());
        let text =
            "jedec = '0603'\n[model]\nfile = 'a.igs'\nrotation = [0, 0, 0]\noffset = [0, 0, 0]";
        let spec = footprint_tools::Spec::from_toml(text).expect("a spec");
        let files = footprint_tools::part::Files {
            model: Some(&mut file),
            ..Default::default()
        };
        let house = footprint_tools::Settings::default();
        let drawn = footprint_tools::part::draw(None, Some(&spec), files, &house).expect("draws");
        assert!(drawn.warnings.iter().any(|w| w.code == LEFT_OUT));
        assert!(drawn.model.is_some());
    }

    /// FP-SUP-1.8, FP-EDIT-3.4: a footprint of a library that gets an IGES file.
    #[test]
    fn an_edit_warns_of_what_its_model_lost() {
        let made = footprint_tools::generate(
            &footprint_tools::Spec::from_toml("jedec = '0603'").expect("a spec"),
            footprint_tools::Pick::Nom,
            &std::collections::BTreeMap::new(),
        )
        .expect("a chip");
        let board = footprint_tools::ecad::to_board(&made.footprint, Vec::new());
        let edit = r#"{"model":{"file":"a.igs","rotation":[0,0,0],"offset":[0,0,0]}}"#;
        let edit = serde_json::from_str(edit).expect("an edit");
        let file = blocks(&[[[0.0; 3], [1.0; 3]]], Some(158));
        let (_, warnings) =
            footprint_tools::edit::apply_with_warnings(&board, &edit, Some(file.as_bytes()))
                .expect("applies");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].to_string().contains("1 of type 158"));
    }

    /// FP-SUP-1.8, FP-EDIT-3.2: a model that gets colours is a STEP file, and its entry says so.
    #[test]
    fn an_edit_of_an_iges_model_makes_it_a_step_model() {
        use footprint_tools::{component, edit};
        let mut board = footprint_tools::ecad::to_board(&make("jedec = '0603'").footprint, vec![]);
        board.components[0].models = vec![Model3d {
            rotation: [90.0, 0.0, 0.0],
            opacity: 0.5,
            ..Model3d::embedded("R.igs", ModelFormat::Iges, chip().into_bytes().into())
        }];
        for change in [
            r##""colors":{"1":"#ff0000"}"##,
            r#""areas":[{"name":"Contacts","pieces":["1"],"finish":"gold"}]"#,
        ] {
            let json = format!("{{\"model\":{{{change},\"offset\":[0,0,1]}}}}");
            let wanted = serde_json::from_str(&json).expect("an edit");
            let after = edit::apply(&board, &wanted, None).expect(change);
            let model = &after.components[0].models[0];
            assert_eq!(model.format, ModelFormat::Step, "{change}");
            assert_eq!((model.offset.z, model.opacity), (1_000_000, 0.5));
            assert_eq!(model.rotation, [90.0, 0.0, 0.0]);
            component::of_model(model, &after).expect(change);
            #[cfg(feature = "kicad")]
            {
                let form = kicad_tools::write::FootprintOptions::default();
                let text = kicad_tools::write::footprint(&after, &form)
                    .expect("a file")
                    .text;
                let read = kicad_tools::pcb::read_footprint("a.kicad_mod", &text);
                let read = read.expect("a footprint").footprints.remove(0);
                let model = &read.components[0].models[0];
                assert_eq!(model.format, ModelFormat::Step, "{change}");
                component::of_model(model, &read).expect(change);
            }
        }
    }
}
