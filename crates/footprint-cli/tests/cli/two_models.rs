//! A simplified model that shows a part, and a detailed one for analysis.

use crate::fixture::fptool;
use std::path::Path;
use std::process::Output;

use ecad_model::board::{Component, Model3d, ModelSource};

/// The run's messages, once it succeeded.
fn done(out: &Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The part of a footprint in the library `k`.
fn part(dir: &Path, name: &str) -> Component {
    let path = dir.join(format!("k/footprint-tools.pretty/{name}.kicad_mod"));
    let text = std::fs::read_to_string(path).expect("a footprint");
    assert_eq!(text.matches("\n\t(model ").count(), 1);
    let mut read = kicad_tools::read_footprint("a.kicad_mod", &text).expect("reads");
    assert!(read.diagnostics.is_empty(), "{:?}", read.diagnostics);
    read.footprints.remove(0).components.remove(0)
}

fn file(models: &[Model3d]) -> (&str, String) {
    let [model] = models else {
        panic!("one model expected: {models:?}");
    };
    let ModelSource::Embedded { name, data } = &model.source else {
        panic!("{:?} is not inside", model.source);
    };
    (name, String::from_utf8_lossy(data).into_owned())
}

/// FP-CLI-2.10, FP-CLI-3.6, FP-FILE-4.1 and 4.2: both are in the footprint, and the inside is in the
/// one for analysis alone, whether the spec has it or not.
#[test]
fn a_package_has_a_simple_and_a_detailed_model() {
    let dir = crate::fixture::folder("two-models");
    let spec = "jedec = \"MS-012-AA\"\nname = \"X\"\n[inside]\ndie = [1.5, 1.0]\n";
    std::fs::write(dir.join("a.toml"), spec).expect("writes");
    let run = ["generate", "a.toml", "--kicad", "k", "--altium", "a"];
    let run = [&run[..], &["--analysis", "--out", "o"]].concat();
    let said = done(&fptool(&dir, &run));
    assert_eq!(
        said.matches("Altium: left out: the models for analysis")
            .count(),
        1
    );
    let x = part(&dir, "X");
    let (name, simple) = file(&x.models);
    assert_eq!(name, "X.step");
    let (name, detailed) = file(&x.analysis_models);
    assert_eq!(name, "X.analysis.step");
    assert!(!simple.contains("'die'") && detailed.contains("'die'"));
    // The same file is among the outputs, and the models beside it have nothing inside.
    let read = |name: &str| std::fs::read_to_string(dir.join("o").join(name)).expect(name);
    assert_eq!(read("X.analysis.step").trim_end(), detailed.trim_end());
    assert!(!read("X_nom.step").contains("'die'"));
    let report: serde_json::Value = serde_json::from_str(&read("X.json")).expect("JSON");
    let told: Vec<bool> = (report.as_array().expect("a list").iter())
        .map(|pick| pick["analysis_model"]["solids"].is_array())
        .collect();
    assert_eq!(told, [true, false, false]);

    // `[analysis]` in the spec asks for the same.
    std::fs::write(dir.join("a.toml"), format!("{spec}[analysis]\n")).expect("writes");
    done(&fptool(
        &dir,
        &["generate", "a.toml", "--kicad", "k", "--out", "o"],
    ));
    assert_eq!(file(&part(&dir, "X").analysis_models).1, detailed);

    // Without either, the model has what the spec asks for.
    std::fs::write(dir.join("a.toml"), spec).expect("writes");
    done(&fptool(
        &dir,
        &[
            "generate", "a.toml", "--kicad", "k", "--embed", "--out", "o",
        ],
    ));
    let x = part(&dir, "X");
    assert!(file(&x.models).1.contains("'die'"));
    assert_eq!(x.analysis_models, []);
}

/// FP-FILE-4.3, FP-CLI-2.10: a package with nothing to draw inside takes a file.
#[test]
fn a_detailed_model_can_be_supplied() {
    let dir = crate::fixture::folder("own-detailed");
    let run = ["generate", "a.toml", "--kicad", "k", "--out", "o"];
    let spec = "jedec = \"CAP-FILM-7.2x2.5x6.5\"\nname = \"R\"\n";
    std::fs::write(dir.join("a.toml"), spec).expect("writes");
    let said = done(&fptool(&dir, &[&run[..], &["--analysis"]].concat()));
    assert!(
        said.contains("nothing is drawn inside this package"),
        "{said}"
    );
    assert_eq!(part(&dir, "R").analysis_models, []);

    // The generated model stands in for one with electrodes and layers.
    std::fs::create_dir(dir.join("own")).expect("a folder");
    let own = std::fs::read_to_string(dir.join("o/R_nom.step")).expect("a model");
    let own = own.replacen("DATA;", "DATA;\n/* detailed */", 1);
    std::fs::write(dir.join("own/detailed.step"), &own).expect("writes");
    done(&fptool(
        &dir,
        &[&run[..], &["--analysis-model", "own/detailed.step"]].concat(),
    ));
    let r = part(&dir, "R");
    assert_eq!(file(&r.models).0, "R.step");
    let (name, data) = file(&r.analysis_models);
    assert_eq!(
        (name, data.trim_end()),
        ("detailed.analysis.step", own.trim_end())
    );

    // By the spec, with a place of its own, relative to the spec.
    let table = "[analysis]\nfile = \"detailed.step\"\nrotation = [0, 0, 90]\noffset = [1, 0.000001, -0.123456]\n";
    std::fs::write(dir.join("own/b.toml"), format!("{spec}{table}")).expect("writes");
    done(&fptool(
        &dir,
        &["generate", "own/b.toml", "--kicad", "k", "--out", "o"],
    ));
    let r = part(&dir, "R");
    assert_eq!(r.models[0].offset.x, 0);
    let at = r.analysis_models[0].offset;
    assert_eq!([at.x, at.y, at.z], [1_000_000, 1, -123_456]);
    let report = std::fs::read(dir.join("o/R.json")).expect("a report");
    let report: serde_json::Value = serde_json::from_slice(&report).expect("JSON");
    assert_eq!(
        report[0]["analysis_model"]["offset"],
        serde_json::json!([1.0, 0.000_001, -0.123_456])
    );
    assert!((r.analysis_models[0].rotation[2] - 90.0).abs() < 1e-9);

    let missing = fptool(
        &dir,
        &[&run[..], &["--analysis-model", "none.step"]].concat(),
    );
    assert_eq!(missing.status.code(), Some(1));
    let two = [
        &run[..],
        &["--jedec", "0402", "--analysis-model", "own/detailed.step"],
    ]
    .concat();
    let two = fptool(&dir, &two);
    let said = String::from_utf8_lossy(&two.stderr);
    assert!(
        said.contains("--analysis-model goes with one spec"),
        "{said}"
    );
}
