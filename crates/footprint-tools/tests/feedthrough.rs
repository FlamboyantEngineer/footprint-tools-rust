//! Feedthrough capacitors with three terminals (specs FP-FAM-7.16 and FP-LAND-1.12).

use std::collections::BTreeMap;

use footprint_tools::package::{Land, Lead};
use footprint_tools::spec::Naming;
use footprint_tools::{Error, Generated, Pick, Settings, Spec, generate, generate_with, jedec};

fn made(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

fn outline(id: &str) -> Generated {
    made(&format!("jedec = \"{id}\""), Pick::Nom).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn ids() -> Vec<&'static str> {
    let all = jedec::outlines().iter().map(|o| o.id.as_str());
    all.filter(|id| id.starts_with("FEEDTHROUGH-")).collect()
}

/// How far apart two lands are, along the axis on which they are further from each other.
fn gap(a: &Land, b: &Land) -> f64 {
    let along = |k: usize| (a.center[k] - b.center[k]).abs() - f64::midpoint(a.size[k], b.size[k]);
    along(0).max(along(1))
}

/// Outer and inner distance and width of the end lands, then of those on the sides.
fn pattern(g: &Generated) -> [f64; 6] {
    let [end, side] = [&g.footprint.lands[0], &g.footprint.lands[1]];
    let across = |l: &Land, k: usize| {
        let middle = 2.0 * l.center[k].abs();
        [middle + l.size[k], middle - l.size[k], l.size[1 - k]]
    };
    let [[a, b, c], [d, e, f]] = [across(end, 0), across(side, 1)];
    [a, b, c, d, e, f]
}

/// FP-FAM-7.16: pads 1 and 3 are the ends, 2 and 4 the sides. The part has no orientation.
#[test]
fn the_ends_are_pads_1_and_3() {
    assert_eq!(ids().len(), 8);
    for id in ids() {
        let g = outline(id);
        let numbers: Vec<&str> = g
            .footprint
            .lands
            .iter()
            .map(|l| l.number.as_str())
            .collect();
        assert_eq!(numbers, ["1", "2", "3", "4"], "{id}");
        let at = |i: usize| g.footprint.lands[i].center;
        assert!(at(0)[0] < 0.0 && at(2)[0] > 0.0, "{id}");
        assert!(at(1)[1] < 0.0 && at(3)[1] > 0.0, "{id}");
        assert!(!g.polarized, "{id}");
        assert!(g.model.solids.iter().all(|s| s.name != "pin1_mark"), "{id}");
    }
}

/// FP-FAM-7.16: for a symbol with three pins both sides take one number, with a pad each.
#[test]
fn both_sides_can_be_pad_2() {
    let text = "jedec = \"FEEDTHROUGH-0805\"\n[pins.rename]\n4 = \"2\"\n";
    let g = made(text, Pick::Nom).expect("a part");
    let lands = &g.footprint.lands;
    let numbers: Vec<&str> = lands.iter().map(|l| l.number.as_str()).collect();
    assert_eq!(numbers, ["1", "2", "3", "2"]);
    assert_eq!(lands[1].size, lands[3].size);
    let metal = g.model.solids.iter().filter(|s| s.name == "pin_2");
    assert_eq!(metal.count(), 6);
}

/// FP-FAM-7.16: the metal goes around the sides, from the board to the top, and stands out from the
/// ceramic. Ends as wide as the chip are caps, narrower ones go around the end alone.
#[test]
fn the_terminals_go_around_the_chip() {
    for id in ids() {
        for pick in [Pick::Min, Pick::Nom, Pick::Max] {
            let g =
                made(&format!("jedec = \"{id}\""), pick).unwrap_or_else(|e| panic!("{id}: {e}"));
            let bounds = |name: &str| {
                let own = g.model.solids.iter().filter(|s| s.name == name);
                own.map(footprint_tools::solid::Solid::bounds)
                    .reduce(|(a, b), (c, d)| {
                        let k = [0, 1, 2];
                        (k.map(|k| a[k].min(c[k])), k.map(|k| b[k].max(d[k])))
                    })
                    .unwrap_or_else(|| panic!("{id}: no {name}"))
            };
            let (body, side) = (bounds("body"), bounds("pin_2"));
            assert!(side.0[2].abs() < 1e-9 && side.1[2] > body.1[2], "{id}");
            assert!(side.0[1] < body.0[1], "{id}");
            assert!(bounds("pin_4").1[1] > body.1[1], "{id}");
            let caps = matches!(g.package.pins[0].leads[..], [Lead::EndCap { .. }]);
            assert_eq!(
                caps,
                !["FEEDTHROUGH-0603-WIDE", "FEEDTHROUGH-2220"].contains(&id)
            );
            assert!((g.footprint.height - outline(id).footprint.height).abs() < 1e-9);
        }
    }
}

/// FP-LAND-1.12: 0.2 mm between the lands of the ends and of the sides, at every level.
#[test]
fn the_lands_of_ends_and_sides_keep_apart() {
    for id in ids() {
        for level in ["A", "B", "C"] {
            let text = format!("jedec = \"{id}\"\n[footprint.ipc]\ndensity = \"{level}\"\n");
            let g = made(&text, Pick::Nom).unwrap_or_else(|e| panic!("{id}: {e}"));
            let lands = &g.footprint.lands;
            for end in [&lands[0], &lands[2]] {
                for side in [&lands[1], &lands[3]] {
                    assert!(gap(end, side) > 0.2 - 1e-6, "{id} {level}");
                }
            }
            assert!(gap(&lands[1], &lands[3]) > 0.125 - 1e-6, "{id} {level}");
        }
    }
}

/// FP-LAND-1.12: the outer distances are close to those that makers recommend for these sizes.
#[test]
fn the_lands_are_close_to_those_of_datasheets() {
    for (id, ends, sides) in [
        ("0603", 2.2, 1.2),
        ("0603-WIDE", 2.0, 1.2),
        ("0805", 2.6, 1.9),
        ("1205", 3.9, 2.0),
        ("1806", 5.5, 2.6),
        ("2220", 6.7, 6.5),
    ] {
        let [z, _, _, zy, _, _] = pattern(&outline(&format!("FEEDTHROUGH-{id}")));
        assert!((z - ends).abs() < 0.31, "{id}: {z} for {ends}");
        assert!((zy - sides).abs() < 0.31, "{id}: {zy} for {sides}");
    }
}

/// FP-NAME: the names it gives, and the way back from them.
#[test]
fn names_lead_to_the_part() {
    let g = outline("FEEDTHROUGH-0805");
    assert_eq!(g.footprint.name, "CAPFT200X125X95N");
    let found = footprint_tools::lookup::find("CAPFT200X125X95N").expect("a known name");
    let again = generate(&found[0].spec, Pick::Nom, &BTreeMap::new()).expect("a part");
    assert_eq!(again.footprint.lands.len(), 4);
    let settings = Settings {
        naming: Naming::Kicad,
        ..Settings::default()
    };
    let spec = Spec::from_toml("jedec = \"FEEDTHROUGH-0805\"").expect("a spec");
    let g = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &settings).expect("a part");
    assert_eq!(g.footprint.name, "C_Feedthrough_0805");
}

/// FP-FAM-7.16: terminals that meet are refused, with the rows that say so.
#[test]
fn terminals_that_meet_are_refused() {
    for (rows, words) in [
        ("b1 = 1.5", "meet those at the ends"),
        ("t1 = 0.7", "two terminals"),
        ("t = 1.0", "two terminals"),
        ("b = 1.6", "wider than the chip"),
    ] {
        let text = format!("jedec = \"FEEDTHROUGH-0805\"\n[dims]\n{rows}\n");
        let error = made(&text, Pick::Nom).expect_err(rows).to_string();
        assert!(error.contains(words), "{rows}: {error}");
    }
}

/// FP-VAL-2.2: `t1` can be nothing, but not less.
#[test]
fn terminals_do_not_reach_over_by_less_than_nothing() {
    let rows = "[family]\ntype = 'chip_feedthrough'\n[dims]\nL = 2\nW = 1.25\nT = 0.85\nt = 0.3\nb1 = 0.5\nt1 =";
    let error = made(&format!("{rows} -0.05"), Pick::Nom).unwrap_err();
    assert_eq!(error.at().as_deref(), Some("dims.t1"));
    made(&format!("{rows} 0.2"), Pick::Nom).expect("a part");
}
