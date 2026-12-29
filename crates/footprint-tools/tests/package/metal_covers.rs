//! Grid arrays under a metal cover.

use std::collections::BTreeMap;

use footprint_tools::component::{self, Faces, PinStyles, Style};
use footprint_tools::elements::{self, Kind};
use footprint_tools::package::BodyKind;
use footprint_tools::solid::Solid;
use footprint_tools::spec::Form;
use footprint_tools::{Generated, Pick, Spec, codes, generate, jedec};

const EXAMPLE: &str = include_str!("../../../../examples/specs/fcbga-cover.toml");

fn made_at(text: &str, pick: Pick) -> Generated {
    let spec = Spec::from_toml(text).expect("a spec");
    generate(&spec, pick, &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn made(text: &str) -> Generated {
    made_at(text, Pick::Nom)
}

fn small(form: &str, rows: &str) -> String {
    format!(
        "family = {{ type = 'bga', rows = 4, cols = 4 }}\nbody.form = '{form}'\n[dims]\nA = 2.4\n\
         A1 = 0.4\nb = 0.5\nD = 10\nE = 12\ne = 0.8\n{rows}\n"
    )
}

fn solid<'a>(g: &'a Generated, name: &str) -> &'a Solid {
    let mut all = g.model.solids.iter().filter(|s| s.name == name);
    let first = all.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(all.next().is_none(), "{name} is in pieces");
    first
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The half sizes in plan of what a solid has at a height.
fn at(s: &Solid, z: f64) -> [f64; 2] {
    let level = s.vertices.iter().filter(|v| near(v[2], z));
    level.fold([0.0; 2], |m, v| [m[0].max(v[0]), m[1].max(v[1])])
}

/// FP-FAM-2.11: the rows give the substrate, the brim, the slope and the raised flat.
#[test]
fn a_raised_cover_has_the_sizes_of_its_rows() {
    let rows = "c = 0.7\nc2 = 0.5\nE4 = 11.4\nD4 = 9.6\nE3 = 8\nD3 = 6\nS = 1";
    let g = made(&small("raised_cover", rows));
    let cover = solid(&g, "cover");
    assert!(cover.is_closed());
    let (lo, hi) = cover.bounds();
    assert!(near(lo[2], 1.1) && near(hi[2], 2.4), "{lo:?} {hi:?}");
    assert!(near(hi[0], 5.7) && near(hi[1], 4.8), "{hi:?}");
    // The bend at the edge takes a little of the flat.
    let [x, y] = at(cover, 2.4);
    assert!(
        (3.6..=4.0).contains(&x) && (2.6..=3.0).contains(&y),
        "{x} {y}"
    );
    // Half way up, the surface is in the middle of the slope.
    let volume = |x: f64, y: f64, z: f64| x * y * z;
    let slope = volume(9.0, 7.0, 0.8) + 0.8 / 3.0;
    let whole = volume(11.4, 9.6, 0.5) + slope;
    assert!(
        (cover.volume() / whole - 1.0).abs() < 0.02,
        "{}",
        cover.volume()
    );

    let (lo, hi) = solid(&g, "mask_2").bounds();
    assert!(near(hi[2], 1.1) && near(hi[0], 6.0) && lo[2] < hi[2]);
    assert!(near(solid(&g, "mask_1").bounds().0[2], 0.4));
    assert!(g.notes.is_empty(), "{:?}", g.notes);
}

/// FP-FAM-2.11: a flat cover is level on top up to its edges.
#[test]
fn a_flat_cover_is_level() {
    let g = made(&small("flat_cover", ""));
    let cover = solid(&g, "cover");
    assert!(cover.is_closed());
    let [x, y] = at(cover, 2.4);
    assert!(near(x, 5.8) && near(y, 4.8), "{x} {y}");
}

/// FP-FAM-2.11: the mark of ball A1 lies on the brim beside the slope, and the text on the flat.
#[test]
fn the_mark_is_on_the_brim_and_the_text_on_the_flat() {
    let g = made(EXAMPLE);
    assert_eq!(g.footprint.lands.len(), 594);
    let (lo, hi) = solid(&g, "pin1_mark").bounds();
    let brim = 0.307 + 0.66 + 0.59;
    assert!(near(lo[2], brim), "{lo:?}");
    let slope = 11.6 / 2.0 + 1.0;
    assert!(lo[0] > -8.8 && hi[0] < -slope, "{lo:?} {hi:?}");
    assert!(hi[1] < 8.8 && lo[1] > slope, "{lo:?} {hi:?}");
    let text = solid(&g, "marking_part").bounds();
    assert!(text.0[2] > 2.359 && text.1[0] < 5.8, "{text:?}");

    // One that is asked for on the flat is there.
    let asked = format!("{EXAMPLE}\n[pin1]\nkind = 'dot'\nat = [-4, 4]\n");
    assert!(near(solid(&made(&asked), "pin1_mark").bounds().0[2], 2.359));
    // Without room on the brim it goes to the corner of the flat.
    let g = made(&small("raised_cover", "E3 = 10.6\nD3 = 8.6\nS = 0.4"));
    let (lo, hi) = solid(&g, "pin1_mark").bounds();
    assert!(
        near(lo[2], 2.4) && lo[0] > -5.3 && hi[1] < 4.3,
        "{lo:?} {hi:?}"
    );
}

/// FP-FAM-2.11: pieces that do not fit are refused, with the row, also under the datasheet's symbol.
#[test]
fn a_cover_that_does_not_fit_names_its_row() {
    for (form, rows, at) in [
        ("raised_cover", "c = 1.95", "dims.c"),
        ("raised_cover", "c2 = 1.5", "dims.c2"),
        ("raised_cover", "E3 = 11.6", "dims.E3"),
        ("raised_cover", "S = 3", "dims.S"),
        ("flat_cover", "D4 = 10.1", "dims.D4"),
        ("flat_cover", "D9 = 10.1\n[aliases]\nD4 = 'D9'", "dims.D9"),
    ] {
        let spec = Spec::from_toml(&small(form, rows)).expect("a spec");
        let error = generate(&spec, Pick::Nom, &BTreeMap::new()).expect_err(rows);
        assert_eq!(error.at().as_deref(), Some(at), "{rows}: {error}");
    }
}

/// FP-FAM-2.11: the rows of a cover are read with its form only, and `Form::rows` lists them.
#[test]
fn the_rows_belong_to_the_form() {
    let notes = made(&small("ceramic", "c = 0.7")).notes;
    assert!(
        notes.iter().any(|n| n.code == codes::UNUSED_ROW),
        "{notes:?}"
    );
    let of = |form: Form| form.rows().iter().map(|r| r.symbol).collect::<Vec<_>>();
    assert_eq!(of(Form::FlatCover), ["c", "E4", "D4"]);
    assert_eq!(
        of(Form::RaisedCover),
        ["c", "E4", "D4", "c2", "E3", "D3", "S"]
    );
    assert_eq!(of(Form::Ceramic), [] as [&str; 0]);
}

/// FP-FAM-2.11: other grids of contacts take a cover too, and columns are on a laminate then.
#[test]
fn every_grid_takes_a_cover() {
    for prefix in ["LGA", "CGA", "BGAS", "PGA"] {
        let text = small("raised_cover", "").replace(
            "type = 'bga'",
            &format!("type = 'grid_array', prefix = '{prefix}'"),
        );
        let g = made(&text);
        assert!(solid(&g, "cover").is_closed(), "{prefix}");
        assert!(solid(&g, "substrate").is_closed(), "{prefix}");
    }
}

/// FP-BODY-7.20: the die is under the cover, which is hollow there, and reaches up to it.
#[test]
fn the_die_is_under_the_cover() {
    for form in ["raised_cover", "flat_cover"] {
        let plain = made(&small(form, ""));
        for more in ["[inside]", "[inside]\ndie_thickness = 0.2"] {
            let g = made(&small(form, more));
            let (die, cover) = (solid(&g, "die"), solid(&g, "cover"));
            assert!(cover.is_closed() && cover.volume() < 0.95 * solid(&plain, "cover").volume());
            let ((_, top), (low, high)) = (die.bounds(), cover.bounds());
            assert!(near(die.bounds().0[2], low[2]));
            // The underside of the roof.
            let roof = (cover.vertices.iter().map(|v| v[2]))
                .filter(|z| *z > low[2] + 0.3 && *z < high[2] - 0.2)
                .fold(f64::INFINITY, f64::min);
            if more.contains("thickness") {
                assert!(near(top[2], low[2] + 0.2));
            } else if form == "flat_cover" {
                assert!(near(top[2], roof), "{} {roof}", top[2]);
            } else {
                assert!(near(top[2], high[2] - 0.25 * 2.0), "{}", top[2]);
            }
        }
    }
    let spec = Spec::from_toml(&small("raised_cover", "[inside]\ndie = [11, 9]")).expect("a spec");
    assert!(generate(&spec, Pick::Nom, &BTreeMap::new()).is_err());
}

/// FP-BODY-2.4: a ball has 8 sides and 3 bands and shades smoothly, and so does the column of a higher one.
#[test]
fn balls_are_light_and_smooth() {
    for (height, count) in [
        (0.4, 3 * 8 * 2 + 2 * 6),
        (0.55, 3 * 8 * 2 + 2 * 6),
        (0.7, 8 * 2 + 2 * 6),
    ] {
        let text = small("raised_cover", "").replace("A1 = 0.4", &format!("A1 = {height}"));
        let g = made(&text);
        let ball = solid(&g, "pin_A1");
        assert_eq!(ball.mesh().indices.len() / 3, count, "{height}");
        let flat = (0..ball.faces.len()).filter(|i| ball.face_curve(*i).is_none());
        let level = |i: usize| ball.face_normal(&ball.faces[i])[2].abs() > 0.999;
        assert!(flat.clone().all(level), "{height}: {}", flat.count());
    }
}

/// FP-ELEM-1.1: the laminate and its solder mask are one element.
#[test]
fn the_substrate_is_one_element() {
    let all = elements::of(&made(&small("raised_cover", "[inside]")));
    let of = |kind| {
        all.iter()
            .filter(move |e| e.kind == kind)
            .collect::<Vec<_>>()
    };
    let [board] = of(Kind::Substrate)[..] else {
        panic!("one substrate");
    };
    assert_eq!(board.id, "substrate");
    let (lo, hi) = board.solid.bounds();
    assert!(
        near(lo[2], 0.4) && near(hi[2], 0.4 + 0.33 * 2.0),
        "{lo:?} {hi:?}"
    );
    assert!((board.solid.volume() - 120.0 * 0.66).abs() < 1e-6);
    assert_eq!(
        (
            of(Kind::Metal).len(),
            of(Kind::Ball).len(),
            of(Kind::Die).len()
        ),
        (1, 16, 1)
    );
}

/// FP-OUT-2.2: the built-in ones have a cover at every pick, inside of them the die too.
#[test]
fn the_built_in_outlines_have_a_cover() {
    let mut seen = 0;
    for o in jedec::outlines()
        .iter()
        .filter(|o| o.id.starts_with("FCBGA-"))
    {
        for pick in Pick::ALL {
            let g = made_at(&format!("jedec = '{}'\n[inside]", o.id), pick);
            let count: usize =
                o.id.split('-')
                    .nth(1)
                    .and_then(|n| n.parse().ok())
                    .expect("a count");
            assert_eq!(g.footprint.lands.len(), count, "{}", o.id);
            assert!(solid(&g, "cover").is_closed() && solid(&g, "die").is_closed());
            assert!(g.notes.is_empty(), "{}: {:?}", o.id, g.notes);
        }
        seen += 1;
    }
    assert_eq!(seen, 6);
}

/// FP-VIEW-3.9: a see-through body has a see-through cover, over a die that stays as it is.
#[test]
fn the_cover_fades_with_the_body() {
    for form in ["raised_cover", "flat_cover"] {
        let view = component::drawn(&made(&small(form, "[inside]")), Faces::All);
        let styles = PinStyles {
            body: Style::faded(0.3),
            ..PinStyles::default()
        };
        let finishes = view.finishes(&styles).expect("finishes");
        let alpha = |name: &str| {
            let at = view.meshes.iter().position(|m| m.name == name);
            finishes[at.unwrap_or_else(|| panic!("no {name}"))].color[3]
        };
        for name in ["cover", "substrate", "mask_1", "mask_2"] {
            assert!(alpha(name) < 0.5, "{form}: {name}");
        }
        assert!(alpha("die") > 0.99, "{form}");
    }
}

/// FP-FAM-2.11: where the brim is too narrow for the mark of ball A1, it is on the raised flat.
#[test]
fn the_mark_of_ball_a1_is_never_in_the_air() {
    for side in [5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 30.0] {
        let text =
            small("raised_cover", "").replace("D = 10\nE = 12", &format!("D = {side}\nE = {side}"));
        let g = made(&text);
        let (lo, hi) = solid(&g, "pin1_mark").bounds();
        let cover = solid(&g, "cover");
        let reach = lo[0].abs().max(hi[1].abs());
        let inner = hi[0].abs().min(lo[1].abs());
        let top = cover.bounds().1[2];
        if near(lo[2], top) {
            assert!(
                reach <= at(cover, top)[0],
                "{side}: {reach} is beyond the flat"
            );
        } else {
            // On the brim: between its edge and the foot of the slope.
            let BodyKind::Covered { substrate, cover } = g.package.body.kind else {
                panic!("a cover");
            };
            let raised = cover.raised.expect("a raised one");
            assert!(near(lo[2], g.package.body.z0 + substrate + cover.brim));
            assert!(
                reach < cover.size[0] / 2.0,
                "{side}: {reach} is beyond the cover"
            );
            let foot = raised.top[0] / 2.0 + raised.slope;
            assert!(
                inner > foot,
                "{side}: {inner} is on the slope, up to {foot}"
            );
        }
        let corner = lo[0] < 0.0 && hi[1] > 0.0;
        assert!(corner, "{side}: {lo:?} {hi:?}");
    }
}

/// FP-FAM-2.11: a cover as large as the body has the size that the body has at each pick.
#[test]
fn a_reference_size_of_the_cover_follows_the_body() {
    for form in ["flat_cover", "raised_cover"] {
        let rows = "E4 = 12\nD4 = 10";
        let body = "D = [9.9, 10, 10.1]\nE = [11.9, 12, 12.1]";
        let text = small(form, rows).replace("D = 10\nE = 12", body);
        for (pick, x) in [(Pick::Min, 11.9), (Pick::Nom, 12.0), (Pick::Max, 12.0)] {
            let (lo, hi) = solid(&made_at(&text, pick), "cover").bounds();
            assert!(near(hi[0] - lo[0], x), "{form} {pick:?}: {}", hi[0] - lo[0]);
        }
        let large = text.replace("E4 = 12", "E4 = 12.5");
        let spec = Spec::from_toml(&large).expect("a spec");
        let refused = generate(&spec, Pick::Nom, &BTreeMap::new());
        assert!(
            refused
                .unwrap_err()
                .to_string()
                .contains("larger than the body")
        );
    }
}

/// FP-NAME-2.2
#[test]
fn a_plain_name_of_a_grid_of_balls_has_no_metal_cover() {
    for name in [
        "BGA841C80P29X29_2400X2400X180N",
        "BGA1936C100P44X44_4500X4500X260N",
        "BGA841C80P29X29_2400X2400X240N",
    ] {
        let found = footprint_tools::lookup::find(name).expect(name);
        assert!(!found.is_empty(), "{name}");
        for c in found {
            let made = generate(&c.spec, Pick::Nom, &BTreeMap::new()).expect(name);
            assert!(
                !made.model.solids.iter().any(|s| s.name == "cover"),
                "{name}"
            );
        }
    }
    let lids = footprint_tools::lookup::find("FCBGA-841-24x24-0.8").expect("a built-in outline");
    let made = generate(&lids[0].spec, Pick::Nom, &BTreeMap::new()).expect("a package");
    solid(&made, "cover");
}
