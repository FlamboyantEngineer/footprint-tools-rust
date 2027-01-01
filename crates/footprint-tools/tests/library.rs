//! The files of KiCad and Altium libraries.

#[path = "library/edits.rs"]
mod edits;

use std::collections::BTreeMap;

use ecad_model::board::{Model3d, ModelFormat};
use footprint_tools::library::{self, Error, Files, KicadOptions, Part};
use footprint_tools::{Pick, Spec, generate};

fn part(jedec: &str, name: &str, picks: &[Pick]) -> Part {
    let spec = Spec {
        jedec: Some(jedec.to_owned()),
        name: name.to_owned(),
        ..Spec::default()
    };
    let made = |pick: &Pick| generate(&spec, *pick, &BTreeMap::new()).expect("a part");
    Part::new(picks.iter().map(made).collect())
}

fn paths(files: &Files) -> Vec<String> {
    let paths = files.entries.iter();
    paths
        .map(|(path, _)| path.to_string_lossy().replace('\\', "/"))
        .collect()
}

fn read(files: &Files, end: &str) -> String {
    let file = files.entries.iter().find(|(path, _)| path.ends_with(end));
    String::from_utf8(file.expect("a file").1.to_vec()).expect("text")
}

/// FP-FILE-5.1, 5.2
#[test]
fn a_kicad_library_is_made_without_a_folder() {
    let parts = [
        part("0603", "R", &Pick::ALL),
        part("SOT-23", "Q", &[Pick::Nom]),
    ];
    let mut options = KicadOptions::new("house");
    assert_eq!(options.model_dir, "${KIPRJMOD}/house.3dshapes");
    options.model_dir = "${HOUSE}/3d".to_owned();
    let files = library::kicad(&parts, &options).expect("a library");
    let mut all = paths(&files);
    all.sort_unstable();
    assert_eq!(
        all,
        [
            "house.3dshapes/Q.step",
            "house.3dshapes/Q.wrl",
            "house.3dshapes/R.step",
            "house.3dshapes/R.wrl",
            "house.3dshapes/R_max.step",
            "house.3dshapes/R_max.wrl",
            "house.3dshapes/R_min.step",
            "house.3dshapes/R_min.wrl",
            "house.pretty/Q.kicad_mod",
            "house.pretty/R.kicad_mod",
        ]
    );
    let footprint = read(&files, "R.kicad_mod");
    assert!(
        footprint.contains("(model \"${HOUSE}/3d/R.step\""),
        "{footprint}"
    );
    let height = files
        .diagnostics
        .iter()
        .find(|d| d.code.ends_with("height-not-written"));
    let file = height
        .and_then(|d| d.file.clone())
        .expect("a note with its file");
    assert!(file.ends_with("R.kicad_mod"), "{file}");
}

/// FP-FILE-5.3
#[test]
fn two_files_of_one_path_are_an_error() {
    let same = [
        part("0603", "A", &[Pick::Nom]),
        part("0603", "A", &[Pick::Nom]),
    ];
    let options = KicadOptions::new("house");
    let files = library::kicad(&same, &options).expect("the same files");
    assert_eq!(files.entries.len(), 3);
    let other = [
        part("0603", "A", &[Pick::Nom]),
        part("0805", "a", &[Pick::Nom]),
    ];
    for made in [
        library::kicad(&other, &options),
        library::altium(&other, "house"),
    ] {
        let e = made.expect_err("other files");
        assert!(
            matches!(&e, Error::SameFile { path } if path.ends_with("a.step")),
            "{e}"
        );
    }
    let least = [part("0603", "A", &[Pick::Min])];
    let e = library::kicad(&least, &options).expect_err("no nominal model");
    assert_eq!(
        e,
        Error::NoNominal {
            footprint: "A".into()
        }
    );
}

fn supplied(name: &str) -> Model3d {
    let wrl = b"#VRML V2.0 utf8\nShape { geometry IndexedFaceSet { coord Coordinate { point [0 0 0, 1 0 0, 0 1 0] } coordIndex [0, 1, 2, -1] } }";
    Model3d::embedded(name, ModelFormat::Wrl, wrl.as_slice().into())
}

/// FP-FILE-5.3
#[test]
fn shared_models_use_one_spelling_in_every_link() {
    let parts = [
        part("0603", "A", &[Pick::Nom]).with_model(supplied("Body.wrl")),
        part("0603", "B", &[Pick::Nom]).with_model(supplied("body.WRL")),
    ];
    let files = library::kicad(&parts, &KicadOptions::new("house")).expect("one library");
    assert_eq!(files.entries.len(), 3);
    assert!(paths(&files).contains(&"house.3dshapes/Body.wrl".to_owned()));
    for name in ["A.kicad_mod", "B.kicad_mod"] {
        let text = read(&files, name);
        assert!(
            text.contains("(model \"${KIPRJMOD}/house.3dshapes/Body.wrl\""),
            "{text}"
        );
    }
}

/// FP-FILE-5.4: a supplied model is there as it is, and as STEP in an Altium library.
#[test]
fn a_supplied_model_takes_the_place_of_the_generated_ones() {
    let model = supplied("own.wrl");
    let parts = [part("0603", "A", &Pick::ALL)
        .with_model(model.clone())
        .with_analysis(model)];
    let kicad = library::kicad(&parts, &KicadOptions::new("house")).expect("a library");
    assert_eq!(
        paths(&kicad),
        ["house.3dshapes/own.wrl", "house.pretty/A.kicad_mod"]
    );
    let altium = library::altium(&parts, "house").expect("a library");
    assert_eq!(paths(&altium), ["house.PcbLib"]);
    let codes: Vec<&str> = altium.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&library::MODEL_CONVERTED), "{codes:?}");
    assert!(codes.contains(&library::ANALYSIS_LEFT_OUT), "{codes:?}");
}
