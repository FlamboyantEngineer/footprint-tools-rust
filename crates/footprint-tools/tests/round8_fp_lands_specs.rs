//! Specs whose keys, rows and settings do not fit together: an error or a note, never silence.

use std::collections::BTreeMap;

use footprint_tools::ipc::Density;
use footprint_tools::package::Lead;
use footprint_tools::spec::Corners;
use footprint_tools::{Error, Generated, Pick, Settings, Spec, generate_with};

fn with(text: &str, settings: Settings) -> Result<Generated, Error> {
    generate_with(
        &Spec::from_toml(text)?,
        Pick::Nom,
        &BTreeMap::new(),
        &settings,
    )
}

fn make(text: &str) -> Generated {
    with(text, Settings::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn refused(text: &str) -> String {
    match with(text, Settings::default()) {
        Err(Error::Invalid(m) | Error::Field { message: m, .. }) => m,
        Err(e) => panic!("{text}: {e}"),
        Ok(g) => panic!("{text}: made {}", g.footprint.name),
    }
}

const QFN16: &str = "family = { type = 'no_lead_quad', pins_x = 4, pins_y = 4 }\n[dims]\nA = 0.9\nb = 0.25\nD = 3.0\nE = 3.0\ne = 0.5\nL = 0.4\n";
const QFN32: &str = "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\n";

#[test]
fn an_exposed_pad_needs_both_rows() {
    let missing = |text: String, row: &str| {
        assert_eq!(
            with(&text, Settings::default()).err(),
            Some(Error::MissingDimension(row.to_owned())),
            "{text}"
        );
    };
    missing(
        format!("{QFN16}[pins.exposed]\nnumber = '17'\nsize = [1.7, 1.7]"),
        "D2",
    );
    missing(format!("{QFN16}E2 = 1.7"), "D2");
    missing(format!("{QFN16}D2 = 1.7"), "E2");
    // Nothing asked for, or left out on purpose.
    assert_eq!(make(QFN16).footprint.lands.len(), 16);
    let g = make(&format!("{QFN16}E2 = 1.7\n[pins.exposed]\nomit = true"));
    assert_eq!(g.footprint.lands.len(), 16);
    for id in ["BGA-64-5x5-0.5", "0603"] {
        let g = make(&format!("jedec = '{id}'\n[pins.exposed]\nsize = [1, 1]"));
        let notes: Vec<&str> = g.notes.iter().map(|n| n.message.as_str()).collect();
        assert_eq!(notes, ["pins.exposed is not used by this family"], "{id}");
    }
}

#[test]
fn paste_windows_stay_on_the_exposed_pad() {
    let windows = |more: &str| {
        let g = make(&format!("{QFN32}{more}"));
        let l = g.footprint.lands.last().unwrap().clone();
        for a in l.paste.iter().flatten() {
            for k in 0..2 {
                let reach = a.center[k].abs() + a.size[k] / 2.0;
                assert!(reach <= l.size[k] / 2.0 + 1e-6, "{more}: {reach}");
            }
        }
        l.paste.map_or(0, |p| p.len())
    };
    assert_eq!(windows("paste_pitch = [2.0, 2.0]"), 4);
    assert_eq!(windows("paste_pitch = [1.5, 1.5]"), 4);
    assert_eq!(windows("paste_pitch = [1.0, 1.0]"), 9);
    assert_eq!(windows("paste_pitch = [2.0, 2.0]\npaste_size = [1, 1]"), 4);
    assert_eq!(windows("paste_coverage = 0.6"), 9);
    for more in [
        "paste_grid = [2, 2]\npaste_size = [5, 5]",
        "paste_grid = [3, 3]\npaste_pitch = [2, 2]",
        "paste_size = [4, 1]",
    ] {
        let m = refused(&format!("{QFN32}{more}"));
        assert!(m.contains("pins.exposed.paste_"), "{m}");
    }
    let m = refused(&format!("{QFN32}paste_pitch = [0.01, 0.01]"));
    assert!(m.contains("paste_pitch") && m.contains("1024"), "{m}");
}

#[test]
fn a_paste_margin_leaves_paste() {
    for paste in [Corners::Rounded, Corners::Square] {
        let settings = Settings {
            paste,
            ..Settings::default()
        };
        let spec = |m: f64| {
            with(
                &format!("jedec = 'QFN-16-3x3-0.5'\nfootprint = {{ paste_margin = {m} }}"),
                settings,
            )
        };
        assert!(spec(-0.05).is_ok());
        let Err(Error::Field { message: m, .. }) = spec(-0.2) else {
            panic!("a paste opening of negative size");
        };
        assert!(m.contains("footprint.paste_margin"), "{m}");
    }
    // A narrow free-form pad under a wide margin of copper has its opening's paste.
    make(
        "family = { type = 'custom' }\ndims = { A = 1.0, D = 5.0, E = 5.0 }\n[[pins.extra]]\nnumber = '1'\n\
         mask_defined = 0.2\nboxes = [[0, 0, 0.25, 2], [0, 0, 2, 0.25]]",
    );
}

#[test]
fn an_override_keeps_what_the_outline_says_of_the_same_pad() {
    let tab = |more: &str| {
        let g = make(&format!("jedec = 'SOT-223'\n{more}"));
        let pin = (g.package.pins.iter())
            .find(|p| p.lands[0].number == "4")
            .unwrap();
        let Lead::GullWing { width, .. } = pin.leads[0] else {
            panic!("{:?}", pin.leads);
        };
        (pin.lands[0].size, pin.lands[0].center, width)
    };
    let usual = tab("");
    let moved = tab("[pins.overrides]\n5 = { offset = [0.1, 0.0] }");
    assert_eq!((usual.0, usual.2), (moved.0, moved.2));
    assert!((moved.1[0] - usual.1[0] - 0.1).abs() < 1e-9);
    // What the spec says about the land or the lead wins.
    let own = tab("[pins.overrides]\n5 = { size = [2.0, 3.3] }");
    assert_eq!((own.0, own.2), ([2.0, 3.3], 3.0));
    assert_eq!(tab("[pins.overrides]\n5 = { lead_width = 2.0 }").2, 2.0);
}

#[test]
fn the_density_setting_goes_by_the_family_that_is_made() {
    let at = |density, text: &str| {
        let settings = Settings {
            density,
            ..Settings::default()
        };
        with(text, settings).unwrap().footprint
    };
    let bga = "jedec = 'BGA-64-5x5-0.5'\n";
    let stray = format!("{bga}footprint = {{ drawn = {{ outer = 5, inner = 3, width = 0.3 }} }}");
    let (plain, stray) = (at(Density::A, bga), at(Density::A, &stray));
    assert_eq!(plain.lands, stray.lands);
    assert_eq!(plain.description, stray.description);
    let custom = "jedec = 'QFN-32-5x5-0.5'\nfamily = { type = 'custom' }\n\
                  [[pins.extra]]\nnumber = '1'\nsize = [0.5, 0.5]\nat = [-2.4, 0]";
    assert_eq!(at(Density::C, custom), at(Density::B, custom));
    let quad = "jedec = 'QFN-32-5x5-0.5'";
    assert_ne!(at(Density::C, quad).lands, at(Density::B, quad).lands);
}

#[test]
fn aliases_can_swap_two_symbols_of_an_outline() {
    let swap = "aliases = { D = 'E', E = 'D', D2 = 'E2', E2 = 'D2' }\n";
    let (usual, turned) = (
        make("jedec = 'DFN-8-3x3-0.65'\ndims = { E = 4.0 }"),
        make(&format!(
            "jedec = 'DFN-8-3x3-0.65'\n{swap}dims = {{ D = 4.0 }}"
        )),
    );
    assert_eq!(usual.footprint, turned.footprint);
}

#[test]
fn terminals_are_as_thick_as_the_aliased_row_and_stay_in_the_body() {
    let thick = |text: &str| {
        let g = make(&format!(
            "family = {{ type = 'custom' }}\n{text}\n[[pins.extra]]\nnumber = '1'\nat = [-2, 0]\nsize = [1, 1]\n\
             terminals = [{{ edge = 'left', at = 0.0, width = 0.3, length = 0.4 }}]"
        ));
        let Lead::Prism { z1, .. } = g.package.pins[0].leads[0] else {
            panic!("{:?}", g.package.pins[0].leads);
        };
        assert_eq!(g.notes, []);
        z1
    };
    assert_eq!(thick("dims = { A = 1.0, D = 5.0, E = 5.0 }"), 0.2);
    assert_eq!(
        thick("dims = { A = 1.0, D = 5.0, E = 5.0, A3 = 0.127 }"),
        0.127
    );
    assert_eq!(
        thick("aliases = { A3 = 'c' }\ndims = { A = 1.0, D = 5.0, E = 5.0, c = 0.127 }"),
        0.127
    );
    assert!(thick("dims = { A = 0.15, D = 5.0, E = 5.0 }") < 0.15);
}

#[test]
fn a_chamfer_and_a_courtyard_are_possible() {
    for chamfer in ["4.0", "3.45"] {
        let m = refused(&format!("{QFN32}chamfer = {chamfer}"));
        assert!(m.contains("pins.exposed.chamfer"), "{m}");
    }
    make(&format!("{QFN32}chamfer = 0.4"));
    let m = refused("jedec = 'MS-012-AA'\nfootprint = { ipc = { courtyard = -10 } }");
    assert!(m.contains("courtyard"), "{m}");
}
