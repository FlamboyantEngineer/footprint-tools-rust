//! A symbol, its footprint and a model drawn together, with what to check.

use std::collections::BTreeMap;

use ecad_model::board::{ModelFormat, ModelSource};
use footprint_tools::ipc::Density;
use footprint_tools::part::Drawn;
use footprint_tools::part::Files;
use footprint_tools::supplied::ModelFile;
use footprint_tools::symbol::SymbolSpec;
use footprint_tools::{
    Error, Pick, Settings, Spec, codes, ecad, edit, export, generate, part, parts,
};

/// A part in the usual house style.
fn draw(
    symbol: Option<&SymbolSpec>,
    footprint: Option<&Spec>,
    files: Files<'_>,
) -> Result<Drawn, Error> {
    part::draw(symbol, footprint, files, &Settings::default())
}

fn symbol(pins: usize) -> SymbolSpec {
    let pins: Vec<String> = (1..=pins)
        .map(|n| format!(r#"{{"numbers":["{n}"],"kind":"passive"}}"#))
        .collect();
    let json = format!(r#"{{"name":"AX100","pins":[{}]}}"#, pins.join(","));
    serde_json::from_str(&json).expect("a symbol")
}

/// A manufacturer's file with a distinct solid id for each lead.
fn step(spec: &str) -> Vec<u8> {
    let spec = Spec::from_toml(spec).expect("a spec");
    let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    export::step::write_flat(&made.model, &export::step::StepInfo::default()).into_bytes()
}

/// The manufacturer's file of a part.
fn with(model: &mut ModelFile) -> Files<'_> {
    Files {
        model: Some(model),
        ..Files::default()
    }
}

const SOIC: &str = "jedec = 'MS-012-AA'\n";

/// FP-PART-1.1, FP-PART-1.2
#[test]
fn everything_to_check_is_in_one_list() {
    let text = format!("{SOIC}dims = {{ Q = 1.0 }}\n[model]\nfile = 'models/a.step'\n");
    let spec = Spec::from_toml(&text).expect("a spec");
    let mut file = ModelFile::new("models/a.step", &step(SOIC));
    let drawn = draw(Some(&symbol(9)), Some(&spec), with(&mut file)).expect("draws");
    for what in [
        "no pad for pin 9",
        "rows not used by this family: Q",
        "more than one way around",
    ] {
        let found = drawn
            .warnings
            .iter()
            .filter(|w| w.message.contains(what))
            .count();
        assert_eq!(found, 1, "{what}: {:?}", drawn.warnings);
    }

    let codes: Vec<&str> = drawn.warnings.iter().map(|w| w.code.as_str()).collect();
    for code in [
        schematic_tools::codes::PIN_WITHOUT_PAD,
        codes::UNUSED_ROW,
        codes::MODEL_FIT,
    ] {
        assert!(codes.contains(&code), "{code}: {codes:?}");
    }

    // The manufacturer's model is on both boards.
    let library = drawn.library_board().expect("a footprint");
    assert_eq!(
        library.components[0].models[..],
        [drawn.model.clone().expect("placed")]
    );
    let mounted = drawn.mounted_board(1.0).expect("a footprint");
    assert_eq!(mounted.components[0].models, library.components[0].models);
    assert_eq!((library.outlines.len(), mounted.outlines.len()), (0, 1));

    let list = drawn.model_parts(Some(&mut file)).expect("parts");
    assert_eq!(list.iter().filter(|p| p.pads.len() == 1).count(), 8);
    assert_eq!(list, drawn.model_parts(None).expect("parts"));

    let mut unnamed = drawn.clone();
    let model = unnamed.model.as_mut().unwrap();
    model.format = ModelFormat::Unknown;
    if let ModelSource::Embedded { name, .. } = &mut model.source {
        *name = "body".into();
    }
    assert_eq!(unnamed.model_parts(None).unwrap(), list);
    assert_eq!(unnamed.model_parts(Some(&mut file)).unwrap(), list);

    // A file that no longer reads is not a part without parts.
    let mut bad = drawn;
    let model = bad.model.as_mut().expect("placed");
    model.source = ModelSource::Embedded {
        name: "a.step".into(),
        data: b"ISO-10303-21;".to_vec().into(),
    };
    assert!(bad.model_parts(None).is_err());
    bad.model.as_mut().expect("placed").format = ModelFormat::Wrl;
    assert_eq!(bad.model_parts(None).expect("no parts"), []);
}

/// FP-PART-1.1
#[test]
fn a_part_can_be_one_half_only() {
    let drawn = draw(Some(&symbol(2)), None, Files::default()).expect("draws");
    assert!(drawn.symbol.is_some() && drawn.library_board().is_none());
    assert!(
        drawn.mounted_board(1.0).is_none() && drawn.model_parts(None).expect("no parts").is_empty()
    );
    let spec = Spec::from_toml(SOIC).expect("a spec");
    let drawn = draw(None, Some(&spec), Files::default()).expect("draws");
    assert_eq!(drawn.warnings, []);
    let made = drawn.footprint.as_ref().expect("a footprint");
    assert_eq!(drawn.library_board(), Some(ecad::library_board(made)));
    assert_eq!(
        drawn.model_parts(None).expect("parts"),
        parts::of_model(&made.model, &made.footprint)
    );
}

/// FP-PART-1.1: a part without contacts has nothing to match, and its model keeps its own origin.
#[test]
fn a_mechanical_part_has_nothing_to_check() {
    let text = "family = { type = 'custom' }\ndims = { E = 6.0, D = 6.0, A = 5.0 }\n\
                [[footprint.holes]]\nat = [0.0, 0.0]\ndiameter = 3.2\n[model]\nfile = 'a.step'\n";
    let spec = Spec::from_toml(text).expect("a spec");
    let mut file = ModelFile::new("a.step", &step(SOIC));
    let drawn = draw(Some(&symbol(0)), Some(&spec), with(&mut file)).expect("draws");
    assert_eq!(drawn.warnings, []);
    assert_eq!(drawn.symbol.as_ref().expect("a symbol").pins.len(), 0);
    let model = drawn.model.as_ref().expect("placed");
    assert_eq!(model.rotation, [0.0; 3]);
    let board = drawn.library_board().expect("a footprint");
    assert_eq!(edit::describe(&board).contacts(), 0);
    assert_ne!(drawn.model_parts(Some(&mut file)).expect("parts").len(), 0);
}

/// FP-PART-1.4
#[test]
fn a_part_follows_the_house_style() {
    let spec = Spec::from_toml(SOIC).expect("a spec");
    let house = Settings {
        density: Density::A,
        ..Settings::default()
    };
    let drawn = part::draw(None, Some(&spec), Files::default(), &house).expect("draws");
    let made = drawn.footprint.expect("a footprint");
    assert!(
        made.footprint.name.ends_with('M'),
        "{}",
        made.footprint.name
    );
}

/// FP-PART-1.5
#[test]
fn a_model_for_analysis_goes_beside_the_one_that_shows_the_part() {
    let text = format!("{SOIC}[inside]\n[analysis]\n");
    let drawn = draw(
        None,
        Some(&Spec::from_toml(&text).expect("a spec")),
        Files::default(),
    );
    let drawn = drawn.expect("draws");
    // What is inside is in the detailed model alone.
    let made = drawn.footprint.as_ref().expect("a footprint");
    assert!(made.model.solids.iter().all(|s| s.name != "die"));
    let board = drawn.library_board().expect("a footprint");
    let models = &board.components[0].analysis_models;
    assert_eq!(models[..], [drawn.analysis.clone().expect("a model")]);
    assert_ne!(models, &board.components[0].models);

    // A film capacitor has nothing inside to draw.
    let bare = "jedec = 'WOB'\n[analysis]\n";
    let drawn = draw(
        None,
        Some(&Spec::from_toml(bare).expect("a spec")),
        Files::default(),
    );
    let drawn = drawn.expect("draws");
    assert_eq!(drawn.analysis, None);
    assert!(drawn.warnings.iter().any(|w| w.code == codes::NO_ANALYSIS));

    let text = format!("{SOIC}[analysis]\nfile = 'a.step'\n");
    let spec = Spec::from_toml(&text).expect("a spec");
    let e = draw(None, Some(&spec), Files::default()).expect_err("not read");
    assert!(
        e.to_string()
            .contains("analysis model: a.step was not read"),
        "{e}"
    );
    let mut file = ModelFile::new("a.step", &step(SOIC));
    let files = Files {
        analysis: Some(&mut file),
        ..Files::default()
    };
    let drawn = draw(None, Some(&spec), files).expect("draws");
    assert!(drawn.model.is_none() && drawn.analysis.is_some());
    assert!(drawn.warnings.iter().any(|w| w.code == codes::ANALYSIS_FIT));
}

/// FP-PART-1.6
#[test]
fn a_resistor_is_marked_with_the_value_of_its_symbol() {
    let printed = |value: &str, footprint: &str| {
        let symbol = SymbolSpec {
            value: value.to_owned(),
            ..symbol(2)
        };
        let spec = Spec::from_toml(footprint).expect("a spec");
        let drawn = draw(Some(&symbol), Some(&spec), Files::default()).expect("draws");
        let made = drawn.footprint.expect("a footprint");
        made.model.markings.first().map(|m| m.text.clone())
    };
    let chip = "jedec = '0805'\n";
    assert_eq!(printed("4.7k", chip).as_deref(), Some("4701"));
    let own = format!("{chip}values = {{ resistance = '10k' }}");
    assert_eq!(printed("4.7k", &own).as_deref(), Some("1002"));
    // No resistance, no code for it, or no resistor.
    for (value, footprint) in [
        ("RC0805", chip),
        ("1.23456k", chip),
        (
            "4.7k",
            "jedec = '0805'\nfamily = { type = 'chip', prefix = 'INDC' }",
        ),
    ] {
        assert_eq!(printed(value, footprint), None, "{value}");
    }
}

/// FP-PART-1.3
#[test]
fn an_error_says_which_half() {
    let model = Spec::from_toml(&format!("{SOIC}[model]\nfile = 'a.step'\n")).expect("a spec");
    let bad = Spec::from_toml(&format!("{SOIC}[dims]\nA = -1.0\n")).expect("a spec");
    let mut other = ModelFile::new("a.step", &step("jedec = 'SOT-23'"));
    let mut broken = ModelFile::new("a.step", b"nonsense");
    let mut nameless = symbol(1);
    nameless.name.clear();
    for (symbol, footprint, file, what) in [
        (Some(&nameless), None, None, "symbol: "),
        (None, Some(&bad), None, "footprint: "),
        (None, Some(&model), None, "3D model: a.step was not read"),
        (None, Some(&model), Some(&mut other), "3D model: "),
        (None, Some(&model), Some(&mut broken), "3D model: "),
    ] {
        let files = Files {
            model: file,
            ..Files::default()
        };
        let e = draw(symbol, footprint, files).expect_err(what).to_string();
        assert!(e.contains(what), "{what}: {e}");
    }
}

/// FP-FILE-3.8
#[test]
fn numbers_go_on_the_largest_pad() {
    let spec = "jedec = 'QFN-32-5x5-0.5'\n[pins.exposed]\nvias = { drill = 0.3, diameter = 0.6, pitch = 1.1 }\n";
    let spec = Spec::from_toml(spec).expect("a spec");
    let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
    let mut board = ecad::to_board(&made.footprint, Vec::new());
    ecad::number_pads(&mut board);
    assert_eq!(board.texts.len(), 33);
    let text = |n: &str| {
        let found = board.texts.iter().find(|t| t.text.text == n);
        found.expect("the number").text.clone()
    };
    let pad = board.pads.iter().find(|p| p.number == "7").expect("pad 7");
    assert_eq!(text("7").position, pad.position);
    // The exposed pad is large enough for the largest text; its vias are not.
    assert_eq!(text("33").style.height, 800_000);
}
