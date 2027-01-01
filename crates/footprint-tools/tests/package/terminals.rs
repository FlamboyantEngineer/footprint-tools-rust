//! Terminals, their lands and their metal: what a table can ask for, and what joins the body.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::common::{
    bounds, make, make_at, mesh_stats, near, outline, outline_at, solid, try_make,
};
use crate::outlines;
use footprint_tools::dim::Dim;
use footprint_tools::ipc::{Ipc, IpcOverrides, LeadFamily};
use footprint_tools::package::Land;
use footprint_tools::solid::{Material, Solid};
use footprint_tools::spec::Family;
use footprint_tools::{Generated, Pick, Spec, codes, generate, jedec};

const TAB: &str = "family = { type = 'tab', prefix = 'TO', pins = 3 }\n";
const SEALED: &str = "jedec = 'MO-084-AC'\n";

/// The gap between two lands along X or Y.
fn gap(a: &Land, b: &Land, k: usize) -> f64 {
    (a.center[k] - b.center[k]).abs() - f64::midpoint(a.size[k], b.size[k])
}

fn has_note(g: &Generated, code: &str) -> bool {
    g.notes.iter().any(|n| n.code == code)
}

/// What is wrong with the solids of a model: open, or inside out.
fn faults(g: &Generated) -> Vec<String> {
    (g.model.solids.iter().filter(|s| !s.sheet))
        .filter_map(|s| {
            let (open, volume) = mesh_stats(&s.mesh());
            let wrong = !s.is_closed() || open > 0 || volume <= 0.0;
            wrong.then(|| format!("{} ({open} open edges, {volume:.6} mm3)", s.name))
        })
        .collect()
}

/// FP-FAM-1.9 and FP-FAM-7.3.
#[test]
fn nominal_terminals_that_touch_are_refused_by_the_row() {
    for (family, dims, at) in [
        (
            "type = 'gull_wing_dual', pins = 8",
            "e = 0.5, b = 0.6, L = 0.8, E = 6, E1 = 3.9, D = 4.9",
            "b",
        ),
        (
            "type = 'no_lead_dual', pins = 8",
            "e = 0.5, b = 0.6, L = 0.4, E = 3, D = 3",
            "b",
        ),
        (
            "type = 'no_lead_dual', pins = 8",
            "e = 0.5, b = 0.25, L = 1.6, E = 3, D = 3",
            "L",
        ),
        (
            "type = 'chip_array', prefix = 'RESCAV', pins = 8",
            "e = 0.8, b = 0.4, L = 0.9, E = 1.6, D = 3.2, A = 0.5",
            "L",
        ),
        (
            "type = 'chip_array', prefix = 'RESCAF', pins = 8",
            "e = 0.8, b = 0.4, L = 0.9, E = 1.6, D = 3.2, A = 0.5",
            "L",
        ),
        (
            "type = 'dfn', prefix = 'DIODFN', pins = 2",
            "e = 0.65, b = 0.3, L = 0.7, E = 2, D = 1, A = 0.5",
            "L",
        ),
        (
            "type = 'dfn', prefix = 'DIODFN', pins = 4",
            "e = 2, e1 = 1.7, b = 1.8, L = 0.3, E = 4, D = 5, A = 0.5",
            "b",
        ),
        (
            "type = 'dfn', prefix = 'DIODFN', pins = 2",
            "e = 0.9, b = 0.3, L = 0.4, E = 1, D = 0.6, A = 0.5",
            "L",
        ),
        (
            "type = 'dfn', prefix = 'DIODFN', pins = 2",
            "e = 0.6, b = 0.7, L = 0.3, E = 1, D = 0.6, A = 0.5",
            "b",
        ),
        (
            "type = 'small_outline', prefix = 'SOTFL', pins = 6",
            "e = 0.5, b = 0.6, L = 0.2, E = 1.6, E1 = 1.2, D = 1.6",
            "b",
        ),
        (
            "type = 'tab', prefix = 'TO', pins = 2",
            "e = 2.28, b = 2.5, L = 1.5, E = 9.9, E1 = 6.1, D = 6.5, D2 = 5.2, E2 = 5.5",
            "b",
        ),
        (
            "type = 'chip_carrier', prefix = 'LCC', pins_x = 4, pins_y = 4",
            "e = 1.27, b = 0.5, L = 1.5, E = 6, D = 6, A = 2",
            "L",
        ),
        (
            "type = 'chip_carrier', prefix = 'LCC', pins_x = 4, pins_y = 4",
            "e = 1.27, b = 0.5, L = 0.5, E = 4, D = 6, A = 2",
            "E",
        ),
        (
            "type = 'bga', rows = 4, cols = 4",
            "e = 0.5, b = 0.6, A = 1, A1 = 0.3, D = 5, E = 5",
            "b",
        ),
        (
            "type = 'corner_concave', prefix = 'OSCCC'",
            "E = 2, D = 1.6, A = 0.5, L = 1, b = 0.4",
            "L",
        ),
        (
            "type = 'molded_flat', prefix = 'DIOM'",
            "L = 5, Lp = 2.6, b = 1.5, D = 4.3, E = 2.6",
            "Lp",
        ),
        (
            "type = 'dual_in_line', prefix = 'DIP', pins = 8",
            "e = 2.54, b = 2.6, eA = 7.62, E1 = 6.35, D = 9.3, A = 4",
            "b",
        ),
    ] {
        let text = format!("family = {{ {family} }}\ndims = {{ {dims} }}");
        let error = try_make(&text).expect_err(&text);
        assert_eq!(
            error.at().as_deref(),
            Some(&*format!("dims.{at}")),
            "{text}: {error}"
        );
    }
    // The name of the datasheet counts.
    let error = try_make("jedec = 'MS-012-AA'\naliases = { b = 'Bp' }\ndims = { Bp = 1.3 }");
    let error = error.expect_err("leads that touch");
    assert_eq!(error.at().as_deref(), Some("dims.Bp"));
    // Only the largest ones meet: the lands give way.
    make_at(
        "jedec = 'MS-012-AA'\ndims = { b = [0.3, 0.4, 1.3] }",
        Pick::Max,
    );
}

/// FP-FAM-7.1 and FP-FAM-7.2: and so are a can over its base and terminals beside it.
#[test]
fn parts_of_a_can_fit_its_base() {
    for (id, row, at) in [
        ("CAPAE-8x10", "D1 = 12", "dims.D1"),
        ("CAPAE-8x10", "L = 20", "dims.L"),
        ("SOT-490", "L = 5", "dims.L"),
        ("LED-0201", "t = 1.5", "dims.t"),
        ("EIA-1608-10", "Lp = 5", "dims.Lp"),
        ("2X0402-CONVEX", "L = 2", "dims.L"),
    ] {
        let text = format!("jedec = '{id}'\n[dims]\n{row}");
        let error = try_make(&text).expect_err(&text);
        assert_eq!(error.at().as_deref(), Some(at), "{text}: {error}");
    }
}

/// FP-LAND-4.3: lands are shortened for one that they face, and no more than it takes.
#[test]
fn lands_of_small_bodies_are_cut_only_for_those_they_face() {
    const LEAST: f64 = 0.125;
    let wrong = Mutex::new(Vec::new());
    outlines::each_outline(|outline| {
        let Family::Dfn { .. } = outline.family() else {
            return;
        };
        for level in ["A", "B", "C"] {
            let made = |more: &str| {
                make(&format!(
                    "jedec = '{}'\n[footprint.ipc]\ndensity = '{level}'\n{more}",
                    outline.id
                ))
            };
            let g = made("");
            let goal = [0.05, 0.0, 0.0][usize::from(level > "A")];
            let round = |v: f64| ((v + 2.0 * goal) / 0.01 - 1e-6).ceil() * 0.01;
            let table = outline.table();
            let long = |i: usize| {
                let own = table.get("L1").filter(|_| match g.footprint.lands.len() {
                    2 => i == 0,
                    3 => i == 2,
                    _ => false,
                });
                round(own.or(table.get("L")).expect("a length").maximum())
            };
            let lands = &g.footprint.lands;
            for (i, a) in lands.iter().enumerate() {
                let facing = (lands.iter())
                    .filter(|b| a.center[0] * b.center[0] < 0.0 && gap(a, b, 1) < LEAST - 1e-6)
                    .map(|b| gap(a, b, 0))
                    .fold(f64::INFINITY, f64::min);
                let whole = near(a.size[0], long(i));
                if facing < LEAST - 1e-6 || !(whole || near(facing, LEAST)) {
                    let text = format!("{} {level} {}: {facing}", outline.id, a.number);
                    wrong.lock().expect("no other failed").push(text);
                }
            }
        }
    });
    let wrong = wrong.into_inner().expect("none failed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for id in ["MO-340-AA", "MO-340-AB", "MO-340-BA"] {
        let g = outline(id);
        for (land, lead) in g.footprint.lands.iter().zip(["pin_1", "pin_2", "pin_3"]) {
            let metal = solid(&g, lead).bounds();
            let inner = land.center[0].signum() * (land.center[0].abs() - land.size[0] / 2.0);
            let end = if land.center[0] < 0.0 {
                metal.1[0]
            } else {
                metal.0[0]
            };
            assert!(
                (inner - end) * land.center[0].signum() < 1e-6,
                "{id} {lead}"
            );
        }
    }
}

/// FP-LAND-1.8: the tolerances of board and assembly enlarge the lands of every rule.
#[test]
fn board_tolerances_enlarge_every_kind_of_land() {
    let more = |c: f64| (c * c + 2.0 * 0.3 * 0.3).sqrt() - c;
    for (spec, land, grows) in [
        // Gull wing and flat rows: along the lead from both spans, across it from `b`.
        ("jedec = 'MS-012-AA'", 0, [None, Some(0.2)]),
        (
            "family = { type = 'small_outline', prefix = 'SOJ', pins = 20 }\ndims = { e = 1.27, b = [0.36, 0.43, 0.5], E = [8.3, 8.5, 8.7], E1 = 7.5, D = 12.8, E2 = [6.5, 6.8, 7.1], A = 3.5 }",
            0,
            [Some(f64::midpoint(more(0.4), more(0.6))), Some(0.14)],
        ),
        (
            "family = { type = 'chip_carrier', prefix = 'PLCC', pins_x = 5, pins_y = 5 }\ndims = { e = 1.27, b = [0.33, 0.43, 0.53], E = [9.8, 9.9, 10.0], D = [9.8, 9.9, 10.0], E1 = 8.9, D1 = 8.9, E2 = [7.4, 7.8, 8.2], D2 = [7.4, 7.8, 8.2], A = 4.4 }",
            3,
            [Some(f64::midpoint(more(0.2), more(0.8))), Some(0.2)],
        ),
        (
            "family = { type = 'dfn', prefix = 'DIODFN', pins = 2 }\ndims = { E = 2, D = 1, A = 0.5, e = 1.2, L = [0.2, 0.25, 0.3], b = [0.45, 0.5, 0.55] }",
            0,
            [Some(more(0.1)), Some(0.1)],
        ),
        (
            "family = { type = 'grid_array', prefix = 'LGA', rows = 4, cols = 4 }\ndims = { e = 1.5, b = [0.5, 0.6, 0.7], A = 1, D = 7, E = 7 }",
            0,
            [Some(more(0.2)), Some(0.2)],
        ),
        (
            "family = { type = 'tab', prefix = 'TO', pins = 2 }\ndims = { e = 2.28, b = [0.64, 0.76, 0.89], L = [1.4, 1.5, 1.78], E = [9.4, 9.9, 10.4], E1 = 6.1, D = 6.5, E2 = [5.2, 5.5, 5.8], D2 = [5.0, 5.2, 5.4] }",
            2,
            [Some(more(0.6)), Some(0.4)],
        ),
    ] {
        let plain = make(spec);
        let text = format!("{spec}\n[footprint.ipc]\nfabrication = 0.3\nplacement = 0.3");
        let wide = make(&text);
        let [a, b] = [&plain, &wide].map(|g| &g.footprint.lands[land]);
        let along = usize::from(a.center[0].abs() < a.center[1].abs() && land == 3);
        let got = [
            b.size[along] - a.size[along],
            b.size[1 - along] - a.size[1 - along],
        ];
        let want = [grows[0], grows[1].map(more)];
        for (got, want) in got.into_iter().zip(want) {
            let right = want.map_or(got > 0.1, |w| (got - w).abs() < 0.0101);
            assert!(right, "{spec}: {got} for {want:?}");
        }
        // Each grows about its own middle.
        if land == 2 {
            assert!((a.center[0] - b.center[0]).abs() < 0.0101, "{spec}");
        }
        assert!(!has_note(&wide, codes::UNUSED_KEY), "{spec}");
    }
    // Balls and holes have no fillets.
    for id in ["BGA-64-5x5-0.5", "DIP-8"] {
        let g = make(&format!("jedec = '{id}'\n[footprint.ipc]\nplacement = 0.3"));
        assert!(has_note(&g, codes::UNUSED_KEY), "{id}");
    }
    // Without them nothing is added.
    let o = IpcOverrides::default();
    let size = Ipc::new(LeadFamily::Underbody, &o).around(&Dim::range(0.2, 0.3));
    assert!(near(size, 0.3));
}

/// FP-LAND-4.3: the note about lead lands that end early beside a tab, and about a plate.
#[test]
fn lands_beside_a_tab_are_shortened_with_a_note() {
    let tab = |e2: f64| {
        make(&format!(
            "family = {{ type = 'tab', prefix = 'TO', pins = 2 }}\ndims = {{ E = [9.4, 9.9, 10.4], E1 = [5.97, 6.1, 6.22], D = [6.35, 6.5, 6.73], D2 = 5.2, E2 = {e2}, L = [1.4, 1.5, 1.78], b = [0.64, 0.76, 0.89], e = 2.28 }}"
        ))
    };
    for (e2, noted) in [(7.5, false), (7.9, true)] {
        let g = tab(e2);
        assert_eq!(has_note(&g, codes::LANDS_SHORTENED), noted, "{e2}");
        assert!(gap(&g.footprint.lands[0], &g.footprint.lands[2], 0) > 0.2 - 1e-6);
    }
    let plate = |reach: f64| {
        make(&format!(
            "family = {{ type = 'small_outline', prefix = 'SOTFL', pins = 6 }}\ndims = {{ e = 1.5, b = 0.4, L = 1.95, E = 4.2, E1 = 2.5, D = 4.5, A = 1.5, E2 = {reach}, D2 = 1.7 }}"
        ))
    };
    for (reach, noted) in [(1.7, false), (2.08, true)] {
        assert_eq!(
            has_note(&plate(reach), codes::LANDS_SHORTENED),
            noted,
            "{reach}"
        );
    }
}

/// FP-FAM-7.4: the lining of every terminal is in the hole made for it.
#[test]
fn the_plating_of_wider_corner_terminals_is_in_its_holes() {
    let text = "family = { type = 'chip_array', prefix = 'RESCAV', pins = 8 }\ndims = { e = 0.8, E = [1.5, 1.6, 1.7], D = [3.1, 3.2, 3.3], A = [0.45, 0.5, 0.55], L = [0.2, 0.3, 0.4], b = [0.3, 0.4, 0.5], b1 = [0.5, 0.6, 0.7] }";
    for pick in Pick::ALL {
        let g = make_at(text, pick);
        let body = solid(&g, "body");
        let side = body.bounds().0[0];
        // Each hole leaves the side at two corners.
        let mut ends: Vec<f64> = (body.vertices.iter())
            .filter(|v| near(v[0], side) && near(v[2], body.bounds().0[2]))
            .map(|v| v[1])
            .collect();
        ends.sort_by(f64::total_cmp);
        assert_eq!(ends.len(), 10, "{pick:?}: {ends:?}");
        let holes: Vec<f64> = ends[1..9]
            .chunks(2)
            .map(|p| f64::midpoint(p[0], p[1]))
            .collect();
        for (pin, hole) in ["pin_4", "pin_3", "pin_2", "pin_1"].into_iter().zip(holes) {
            let lining = (g.model.solids.iter().filter(|s| s.name == pin))
                .map(Solid::bounds)
                .max_by(|a, b| (a.1[2] - a.0[2]).total_cmp(&(b.1[2] - b.0[2])))
                .expect("a lining");
            let middle = f64::midpoint(lining.0[1], lining.1[1]);
            assert!(near(middle, hole), "{pick:?} {pin}: {middle} in {hole}");
        }
    }
    let wide = text.replace("b1 = [0.5, 0.6, 0.7]", "b1 = 1.0");
    assert!(crate::common::refused(&wide).contains("past the end of the body"));
}

/// FP-FAM-7.4: the model of an array is as high as the table says, but for the mark on it.
#[test]
fn arrays_are_as_high_as_their_table_says() {
    let wrong = Mutex::new(Vec::new());
    outlines::each_outline(|outline| {
        let Family::ChipArray { .. } = outline.family() else {
            return;
        };
        for pick in Pick::ALL {
            let g = outline_at(&outline.id, pick);
            let top = (g.model.solids.iter())
                .filter(|s| s.material != Material::Marking)
                .map(|s| s.bounds().1[2])
                .fold(0.0, f64::max);
            let high = outline.table().get("A").expect("a height").pick(pick);
            if !near(top, high) {
                let text = format!("{} {pick:?}: {top} for {high}", outline.id);
                wrong.lock().expect("no other failed").push(text);
            }
        }
    });
    let wrong = wrong.into_inner().expect("none failed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-FAM-7.2, FP-FAM-7.9 and FP-BODY-2.3: metal on the board goes up into a body that stands higher.
#[test]
fn metal_reaches_a_body_that_stands_high() {
    let can = |kind: &str, size: &str| {
        format!("family = {{ type = 'can', prefix = '{kind}' }}\ndims = {{ b = 0.7, {size} }}")
    };
    for (text, body, metal) in [
        (can("CAPAE", "E = 6.6, D = 6.6, A = 5.4, L = 7.2, Lp = 2, A1 = [0, 0.1, 0.3]"), "base", &["pin_1", "pin_2"][..]),
        (can("CAPAE", "E = 6.6, D = 6.6, A = 5.4, L = 7.2, Lp = 2, A1 = [0, 0.2, 0.4], c = 0.15"), "base", &["pin_1", "pin_2"]),
        (can("XTAL", "E = 5, D = 3.2, A = 1.3, L = 5.4, Lp = 1.2, A1 = 0.3"), "base", &["pin_1", "pin_2"]),
        ("family = { type = 'no_lead_quad', pins_x = 3, pins_y = 3 }\ndims = { E = 3, D = 3, e = 0.5, b = 0.25, L = 0.4, A = 0.9, A1 = 0.3, D2 = 1.5, E2 = 1.5 }".into(), "body", &["pin_1", "pin_13"]),
        (format!("{TAB}dims = {{ E = 9.9, E1 = 6.1, D = 6.5, D2 = 5.2, E2 = 5.5, L = 1.5, b = 0.76, e = 2.28, A = 2.3, A1 = 0.4, c = 0.2 }}"), "body", &["pin_1", "pin_4"]),
    ] {
        for pick in Pick::ALL {
            let g = make_at(&text, pick);
            let [low, high] = bounds(&g, body);
            for name in metal {
                // Some of it is within the body, where the two can be one piece.
                let inside = (g.model.solids.iter().filter(|s| s.name == *name)).any(|s| {
                    (s.vertices.iter()).any(|v| (0..3).all(|k| v[k] > low[k] - 1e-9 && v[k] < high[k]))
                });
                assert!(inside, "{text} {pick:?}: {name} is loose");
            }
            assert!(faults(&g).is_empty(), "{text}: {:?}", faults(&g));
        }
    }
}

/// FP-FAM-7.9: a lead that is left out leaves its stub, also where the leads are flat.
#[test]
fn a_cut_flat_lead_leaves_a_stub() {
    for (a1, low) in [("0", 0.1), ("0.05", 0.3)] {
        let g = make(&format!(
            "{TAB}pins = {{ missing = ['2'] }}\ndims = {{ E = 9.9, E1 = 6.1, D = 6.5, D2 = 5.2, E2 = 5.5, L = 1.5, b = 0.76, e = 2.28, A = 2.3, A1 = {a1} }}"
        ));
        let stub = crate::common::one(&g.model.solids, "stub").bounds();
        let [body, _] = bounds(&g, "body");
        assert!(
            stub.0[0] < body[0] - 0.5 && stub.1[0] > body[0],
            "A1 = {a1}: {stub:?}"
        );
        assert!(stub.0[2] >= low, "A1 = {a1}: {stub:?}");
    }
    // The metal of the tab may begin right behind the side of the body.
    let g = make("jedec = 'SOT-89'\npins = { missing = ['1'] }");
    assert!(bounds(&g, "stub")[1][0] <= bounds(&g, "pin_4")[0][0]);
}

/// FP-FAM-7.14: both slabs of a sealed package stay whole wherever its leads leave it.
#[test]
fn a_sealed_package_keeps_both_slabs() {
    for (body, moved) in [
        ("lead_exit = 0.0", true),
        ("lead_exit = 0.05", true),
        ("lead_exit = 0.5", false),
        ("lead_exit = 0.7", false),
        ("lead_exit = 0.9", true),
        ("lead_exit = 1.0", true),
        ("parting = 0.1", true),
        ("parting = 4.9", true),
    ] {
        for pick in Pick::ALL {
            let g = make_at(&format!("{SEALED}body = {{ {body} }}"), pick);
            assert!(faults(&g).is_empty(), "{body} {pick:?}: {:?}", faults(&g));
            assert_eq!(has_note(&g, codes::LEAD_EXIT), moved, "{body} {pick:?}");
            // The leads are in the glass.
            let [low, high] = bounds(&g, "glaze");
            let top = bounds(&g, "pin_1")[1][2];
            assert!(top > low[2] && top < high[2] + 0.1, "{body} {pick:?}");
            assert!(bounds(&g, "lid")[0][2] > high[2], "{body} {pick:?}");
        }
    }
}

/// Scales one row of each table at a time. Every solid is to be closed, face outward and be within the
/// courtyard, or the table is refused for one of its rows.
fn expect_whole(specs: &[(&str, Spec)]) {
    let wrong = Mutex::new(Vec::new());
    outlines::each(specs, |(name, own)| {
        let (family, table) = match own.jedec.as_deref() {
            Some(id) => {
                let listed = jedec::find(id).unwrap_or_else(|| panic!("no {id}"));
                (listed.family(), listed.table())
            }
            None => (own.family.clone().expect("a family"), own.dims.clone()),
        };
        for row in family.rows() {
            let Some(d) = table.get(row.symbol).copied() else {
                continue;
            };
            for k in [0.25, 0.5, 0.75, 1.25, 1.5, 2.0] {
                let mut spec = own.clone();
                spec.dims.set(row.symbol, d.scaled(k));
                for pick in Pick::ALL {
                    let Ok(g) = generate(&spec, pick, &BTreeMap::new()) else {
                        continue;
                    };
                    let mut all = faults(&g);
                    let [from, to] = g.footprint.courtyard;
                    let (lo, hi) = g.model.bounds();
                    if (0..2).any(|k| lo[k] < from[k] || hi[k] > to[k]) {
                        all.push("out of the courtyard".into());
                    }
                    if !all.is_empty() {
                        let text =
                            format!("{name} {} x {k} {pick:?}: {}", row.symbol, all.join(", "));
                        wrong.lock().expect("no other failed").push(text);
                    }
                }
            }
        }
    });
    let wrong = wrong.into_inner().expect("none failed");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// FP-BODY-1.1 and FP-ART-1.6: whatever size a row of a surface-mount form has, every solid is closed,
/// faces outward and is within the courtyard, or the table is refused.
#[test]
fn solids_of_unusual_tables_are_whole() {
    let ids = [
        "MS-023-AA",
        "MS-018-AA",
        "LCC-16",
        "FEEDTHROUGH-0402",
        "LED-0404-4",
        "LED-2020-4",
        "LED-3528-2",
        "SMA",
        "EIA-1608-10",
        "CAPAE-8x10",
        "2X0402-CONVEX",
        "2X0402-CONCAVE",
        "MO-340-AB",
        "TO-252-3",
        "SOT-89",
        "SOT-490",
        "XTAL-5032-2",
        "FUSE-1206-LAMINATE",
        "MO-084-AC",
        "TO-276-AA",
        "TO-276-AB",
        "TO-276-AC",
        "MO-364-A",
        "MO-364-B",
        "MO-247-AVLLB",
    ];
    let specs = ids.map(|id| {
        let spec = Spec::from_toml(&format!("jedec = '{id}'")).expect("a spec");
        (id, spec)
    });
    expect_whole(&specs);
    // Lengths of nothing where a length of metal or room for a bend is needed.
    for (id, row, at) in [
        ("LCC-16", "L1", "dims.L1"),
        ("TO-220-3", "L1", "dims.L1"),
        ("ZIP-16", "A1", "dims.A1"),
    ] {
        let error = try_make(&format!("jedec = '{id}'\ndims = {{ {row} = 0 }}")).expect_err(id);
        assert_eq!(error.at().as_deref(), Some(at), "{id}: {error}");
    }
}

/// The same for parts with leads through the board, those without an outline of their own too.
#[test]
fn solids_of_unusual_tables_of_leaded_parts_are_whole() {
    let ids = [
        "MS-030-AF",
        "MO-095-AA",
        "CDIP-14",
        "DIN0204",
        "DO-34",
        "DO-204AM",
        "RESISTOR-SIP-5",
        "ZIP-16",
        "TO-92",
        "TO-220-3",
        "TO-220-3-LYING",
        "TO-220F-4",
        "TO-218-3",
        "TO-126-3",
        "TO-126-3-FACE-DOWN",
        "TO-247-3",
        "TO-264-3-LYING",
        "TO-254-3",
        "TO-254-3-FACE-DOWN",
        "TO-274-3",
        "MO-048-AA",
        "MO-168-AA",
        "GBL",
        "TO-3",
        "TO-39-3",
        "LED-2MM-TOWER",
        "LED-3MM",
        "LED-SIDE-4.5X1.6",
        "LED-SUPERFLUX-3MM",
        "INDUCTOR-BASE-6028",
    ];
    let listed = ids.map(|id| {
        let spec = Spec::from_toml(&format!("jedec = '{id}'")).expect("a spec");
        (id, spec)
    });
    let headers = [
        ("HDRSV", "A = 8.5, E = 5.08"),
        ("HDRSRA", "A = 5.08, E = 8.5, F = 1.5"),
        ("HDRRA", "A = 5.08, E = 2.54, F = 1.5, L1 = 6"),
        (
            "HDRBV",
            "A = 8.8, E = 8.84, A2 = 2.35, A3 = 8.2, T = 0.85, N = 4.5",
        ),
        (
            "SMHDRV",
            "A = 9.26, E = 5.08, A1 = 0.76, S = 8.18, Lp = 1.92",
        ),
        (
            "SMHDRSV",
            "A = 9.26, E = 5.08, A1 = 0.76, S = 8.18, Lp = 1.92",
        ),
    ]
    .map(|(prefix, more)| {
        let long = if prefix == "HDRBV" { 20.3 } else { 12.7 };
        let text = format!(
            "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 5 }}\n\
             dims = {{ e = 2.54, e1 = 2.54, b = 0.64, D = {long}, {more} }}"
        );
        (prefix, Spec::from_toml(&text).expect("a spec"))
    });
    let named = crate::common::IPC_NAMES.iter().filter_map(|name| {
        let found = footprint_tools::lookup::find(name).expect("a name");
        let spec = found.into_iter().next()?.spec;
        let leaded = matches!(
            spec.family,
            Some(
                Family::Axial { .. }
                    | Family::Radial { .. }
                    | Family::DualInLine { .. }
                    | Family::SingleInLine { .. }
                    | Family::RoundCan { .. }
                    | Family::Header { .. }
                    | Family::TestPoint { .. }
            )
        );
        leaded.then_some((*name, spec))
    });
    let all: Vec<(&str, Spec)> = (listed.into_iter().chain(headers)).chain(named).collect();
    expect_whole(&all);
}

/// FP-VAL-4.10: sizes of parts with leads through the board that no part can have, each by its row.
#[test]
fn leaded_parts_that_cannot_exist_are_refused_by_the_row() {
    let socket = |prefix: &str, more: &str| {
        format!(
            "family = {{ type = 'header', prefix = '{prefix}', rows = 2, pins = 5 }}\n\
             dims = {{ e = 2.54, b = 0.64, A = 8.5, {more} }}"
        )
    };
    for (text, at) in [
        ("jedec = 'DO-41'\ndims = { D = 0.6 }".to_owned(), "dims.D"),
        (
            "family = { type = 'axial', prefix = 'CAPAR' }\ndims = { b = 0.6, L = 6, W = 2.5, T = 0.5 }"
                .to_owned(),
            "dims.T",
        ),
        ("jedec = 'TO-3'\ndims = { Q = 8 }".to_owned(), "dims.Q"),
        ("jedec = 'TO-3'\ndims = { D = 50 }".to_owned(), "dims.D"),
        (socket("HDRSV", "D = 10"), "dims.D"),
        (socket("HDRSV", "E = 3"), "dims.E"),
        (socket("SMHDRV", "S = 3"), "dims.S"),
        ("jedec = 'TO-252-3'\ndims = { E = 5 }".to_owned(), "dims.E"),
        (
            "family = { type = 'gull_wing_dual', pins = 8 }\n\
             dims = { e = 1.27, b = 0.4, L = 0.6, E = 6, E1 = 3.9, D = 4.9, A = 1.7, D3 = 5.5, E3 = 2 }"
                .to_owned(),
            "dims.D3",
        ),
    ] {
        let error = try_make(&text).expect_err(&text);
        assert_eq!(error.at().as_deref(), Some(at), "{text}: {error}");
    }
}

/// FP-FAM-8.5: a hole that the end of the plastic or a notch runs through is open there, as the
/// plastic is.
#[test]
fn a_hole_at_the_edge_of_the_plastic_is_a_notch() {
    let g = make("jedec = 'TO-220-3'\ndims = { H1 = 3.2 }");
    let (body, flange) = (solid(&g, "body"), solid(&g, "flange"));
    assert!(faults(&g).is_empty(), "{:?}", faults(&g));
    let end = body.bounds().1[2];
    // The end of the plastic is open in the middle, and the hole of the metal goes on in it.
    let points = body.vertices.iter().filter(|v| near(v[2], end));
    let nearest = points.map(|v| v[0].abs()).fold(f64::INFINITY, f64::min);
    assert!(nearest > 1.0, "{nearest}");
    assert!(flange.holes.iter().any(|h| !h.is_empty()));
}

/// FP-BODY-6.4: a lamp too low for a cup and its posts has none, and a note says so.
#[test]
fn a_lamp_too_low_for_its_metal_gets_a_note() {
    for (high, noted) in [(5.3, false), (0.4, true)] {
        let g = make(&format!(
            "jedec = 'LED-3MM'\ndims = {{ A = {high}, A1 = 0 }}"
        ));
        assert_eq!(has_note(&g, codes::NO_ROOM_INSIDE), noted, "{high}");
        assert_eq!(g.model.solids.iter().any(|s| s.name == "cup"), !noted);
        assert!(faults(&g).is_empty(), "{:?}", faults(&g));
    }
}
