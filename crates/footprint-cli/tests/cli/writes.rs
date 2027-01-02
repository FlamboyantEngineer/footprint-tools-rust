//! What a run may write, and calls that go wrong.

use crate::fixture::{command, fptool};
use std::path::Path;
use std::process::{Output, Stdio};

use ecad_model::board::ModelFormat;

/// A new empty folder of one test.
fn folder(name: &str) -> crate::fixture::Folder {
    crate::fixture::folder(&format!("writes-{name}"))
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Every file below a folder with its contents, by its path from there.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_owned()];
    while let Some(folder) = open.pop() {
        for entry in std::fs::read_dir(folder).expect("the folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                open.push(path);
            } else {
                let name = path.strip_prefix(dir).expect("below").to_string_lossy();
                let name = name.replace('\\', "/");
                found.push((name, std::fs::read(&path).expect("reads")));
            }
        }
    }
    found.sort();
    found
}

/// A run that fails with this in its message and changes nothing.
fn refused(dir: &Path, args: &[&str], why: &str) {
    let before = tree(dir);
    let out = fptool(dir, args);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
    let said = said(&out);
    assert!(said.starts_with("fptool: "), "{args:?}: {said}");
    assert!(said.contains(why), "{args:?}: {said}");
    assert!(tree(dir) == before, "{args:?} changed a file");
}

const LIBRARIES: [&str; 4] = ["--kicad", ".", "--altium", "."];

/// FP-CLI-2.9: the report of a part has the name of its spec.
#[test]
fn a_report_does_not_replace_its_spec() {
    let dir = folder("report");
    let text = "{\"jedec\": \"0603\", \"name\": \"LM358\"}";
    std::fs::write(dir.join("LM358.json"), text).expect("writes");
    refused(&dir, &["generate", "LM358.json"], "LM358.json");
    refused(
        &dir,
        &["generate", "LM358.json", "--out", "../writes-report"],
        "LM358.json",
    );
    let args = ["generate", "LM358.json", "--out", "out"];
    assert!(fptool(&dir, &args).status.success());
    assert_eq!(
        std::fs::read_to_string(dir.join("LM358.json")).expect("reads"),
        text
    );
    assert!(dir.join("out/LM358.json").is_file());
    // Other formats do not touch it.
    let args = ["generate", "LM358.json", "--format", "svg"];
    assert!(fptool(&dir, &args).status.success());
    // Outputs of an earlier run are still replaced.
    let args = ["generate", "LM358.json", "--out", "out"];
    assert!(fptool(&dir, &args).status.success());
}

/// FP-CLI-2.9: every kind of output, by a spec that has its name.
#[test]
fn no_output_replaces_the_spec() {
    let dir = folder("outputs");
    let spec = "jedec = \"0603\"\nname = \"X\"\n";
    std::fs::write(dir.join("a.toml"), spec).expect("writes");
    let run = [&["generate", "a.toml"], &LIBRARIES[..]].concat();
    let out = fptool(&dir, &run);
    assert!(out.status.success(), "{out:?}");
    let mut outputs = tree(&dir);
    outputs.retain(|(name, _)| name != "a.toml");
    // Four models of each pick, the drawing, the report, and in the libraries a footprint, six
    // models and the Altium one.
    assert_eq!(outputs.len(), 3 * 4 + 2 + 1 + 6 + 1);
    for (name, made) in &outputs {
        let json = name == "X.json";
        let text = if json {
            "{\"jedec\": \"0603\", \"name\": \"X\"}"
        } else {
            spec
        };
        std::fs::write(dir.join(name), text).expect("writes");
        let run = [&["generate", name.as_str()], &LIBRARIES[..]].concat();
        refused(&dir, &run, name.rsplit('/').next().expect("a name"));
        std::fs::write(dir.join(name), made).expect("writes");
    }
}

/// FP-CLI-2.8: two outputs may also be links to each other.
#[cfg(unix)]
#[test]
fn linked_outputs_cannot_overwrite_each_other() {
    let dir = folder("linked-outputs");
    std::fs::write(dir.join("a.toml"), "jedec = \"0603\"\nname = \"X\"\n").expect("writes");
    let svg = dir.join("X.svg");
    let report = dir.join("X.json");
    std::fs::write(&svg, "keep").expect("writes");
    let args = ["generate", "a.toml", "--format", "svg,json"];
    std::fs::hard_link(&svg, &report).expect("links");
    refused(&dir, &args, "two different files");
    std::fs::remove_file(&report).expect("unlinks");
    std::os::unix::fs::symlink("X.svg", report).expect("links");
    refused(&dir, &args, "two different files");
}

/// FP-CLI-2.9: the same file by another name.
#[cfg(unix)]
#[test]
fn a_link_to_the_spec_is_the_spec() {
    let dir = folder("links");
    std::fs::write(dir.join("a.toml"), "jedec = \"0603\"\nname = \"X\"\n").expect("writes");
    let run = ["generate", "a.toml"];
    std::os::unix::fs::symlink("a.toml", dir.join("X.json")).expect("links");
    refused(&dir, &run, "X.json");
    std::fs::remove_file(dir.join("X.json")).expect("removes");
    std::fs::hard_link(dir.join("a.toml"), dir.join("X.svg")).expect("links");
    refused(&dir, &run, "X.svg");
}

/// FP-CLI-2.9: a supplied model that is in the library already stays; a recoloured one would
/// replace it.
#[test]
fn a_supplied_model_is_not_replaced() {
    let dir = folder("supplied");
    let args = [
        "generate",
        "--jedec",
        "MS-012-AA",
        "--format",
        "step",
        "--pick",
        "nom",
    ];
    assert!(fptool(&dir, &args).status.success());
    let (step, model) = tree(&dir).remove(0);
    let shapes = dir.join("k/footprint-tools.3dshapes");
    std::fs::create_dir_all(&shapes).expect("a folder");
    std::fs::rename(dir.join(&step), shapes.join("part.step")).expect("moves");
    let file = "k/footprint-tools.3dshapes/part.step";
    let spec = format!("jedec = \"MS-012-AA\"\nname = \"P\"\n[model]\nfile = \"{file}\"\n");
    std::fs::write(dir.join("p.toml"), &spec).expect("writes");
    let run = [
        "generate", "p.toml", "--out", "out", "--kicad", "k", "--format", "svg",
    ];
    let out = fptool(&dir, &run);
    assert!(out.status.success(), "{out:?}");
    assert!(std::fs::read(dir.join(file)).expect("reads") == model);
    assert!(dir.join("k/footprint-tools.pretty/P.kicad_mod").is_file());

    let coloured = format!("{spec}colors = {{ \"*\" = \"#ff0000\" }}\n");
    std::fs::write(dir.join("p.toml"), coloured).expect("writes");
    refused(&dir, &run, "part.step");
    let elsewhere = [
        "generate", "p.toml", "--out", "out", "--kicad", "k2", "--format", "svg",
    ];
    let out = fptool(&dir, &elsewhere);
    assert!(out.status.success(), "{out:?}");
}

/// FP-CLI-2.8: in a library the picks of one part have names that another part may have.
#[test]
fn a_model_does_not_replace_that_of_another_part() {
    let dir = folder("picks");
    let write = |file: &str, jedec: &str, name: &str| {
        let text = format!("jedec = \"{jedec}\"\nname = \"{name}\"\n");
        std::fs::write(dir.join(file), text).expect("writes");
    };
    write("x.toml", "0603", "X");
    write("min.toml", "MS-012-AA", "x_MIN");
    write("max.toml", "MS-012-AA", "X_max");
    for other in ["min.toml", "max.toml"] {
        for specs in [["x.toml", other], [other, "x.toml"]] {
            for library in ["--kicad", "--altium"] {
                let args = [&["generate"], &specs[..], &[library, "k", "--out", "out"]].concat();
                refused(&dir, &args, "name");
            }
        }
        // Without a library no file is shared.
        let args = ["generate", "x.toml", other, "--out", "out"];
        let out = fptool(&dir, &args);
        assert!(out.status.success(), "{out:?}");
    }
    let args = [
        "generate", "min.toml", "max.toml", "--kicad", "k", "--out", "out",
    ];
    assert!(fptool(&dir, &args).status.success());
}

/// FP-CLI-2.8, FP-CLI-3.2: two models of one file name.
#[test]
fn supplied_models_of_one_name_do_not_mix() {
    let dir = folder("models");
    for (package, folder) in [("MS-012-AA", "a"), ("0603", "b")] {
        let args = [
            "generate", "--jedec", package, "--format", "step", "--pick", "nom",
        ];
        let out = fptool(&dir, &[&args[..], &["--out", folder]].concat());
        assert!(out.status.success(), "{out:?}");
        let (step, _) = tree(&dir.join(folder)).remove(0);
        let own = dir.join(folder);
        std::fs::rename(own.join(step), own.join("part.step")).expect("moves");
        let text = format!(
            "jedec = \"{package}\"\nname = \"{folder}\"\nmodel = {{ file = \"{folder}/part.step\" }}\n"
        );
        std::fs::write(dir.join(folder).with_extension("toml"), text).expect("writes");
    }
    let run = [
        "generate", "a.toml", "b.toml", "--format", "svg", "--out", "out",
    ];
    let library = [&run[..], &["--kicad", "k"]].concat();
    refused(&dir, &library, "a/part.step and b/part.step");
    // Also when one of them is the library's own file, and when they go inside the footprints.
    let shapes = dir.join("k/footprint-tools.3dshapes");
    std::fs::create_dir_all(&shapes).expect("a folder");
    std::fs::copy(dir.join("a/part.step"), shapes.join("part.step")).expect("copies");
    let text = std::fs::read_to_string(dir.join("a.toml")).expect("reads");
    let own = text.replace("a/part.step", "k/footprint-tools.3dshapes/part.step");
    std::fs::write(dir.join("c.toml"), own.replace("\"a\"", "\"c\"")).expect("writes");
    let with = |specs: [&'static str; 2]| {
        let rest = ["--format", "svg", "--out", "out", "--kicad", "k"];
        [&["generate"], &specs[..], &rest].concat()
    };
    refused(&dir, &with(["c.toml", "b.toml"]), "part.step");
    refused(
        &dir,
        &[&library[..], &["--embed"]].concat(),
        "a/part.step and b/part.step",
    );
    // The same bytes share the file, which then stays as it is.
    let out = fptool(&dir, &with(["a.toml", "c.toml"]));
    assert!(out.status.success(), "{out:?}");
    assert!(
        std::fs::read(shapes.join("part.step")).expect("reads")
            == std::fs::read(dir.join("a/part.step")).expect("reads")
    );
    assert!(fptool(&dir, &run).status.success());
}

/// FP-CLI-2.9, FP-CLI-6.2: the spec that `find` writes is an input like any other, and a name that
/// means nothing writes none.
#[test]
fn a_found_spec_is_not_replaced_by_its_report() {
    let dir = folder("found");
    let args = ["find", "SOIC127P600X175-8N", "--out", "a.toml"];
    assert!(fptool(&dir, &args).status.success());
    std::fs::rename(dir.join("a.toml"), dir.join("SOIC127P600X175-8N.svg")).expect("moves");
    refused(
        &dir,
        &["generate", "SOIC127P600X175-8N.svg"],
        "SOIC127P600X175-8N.svg",
    );
    refused(
        &dir,
        &["find", "FOO-8", "--out", "SOIC127P600X175-8N.svg"],
        "FOO",
    );
    refused(&dir, &["find", "SOIC-8", "SOIC-8"], "one name");
}

/// FP-CLI-2.8, FP-CLI-3.4
#[test]
fn a_vrml_model_goes_into_an_altium_library_as_step() {
    let dir = folder("altium");
    let args = [
        "generate",
        "--jedec",
        "MS-012-AA",
        "--format",
        "wrl",
        "--pick",
        "nom",
    ];
    assert!(fptool(&dir, &args).status.success());
    let (wrl, _) = tree(&dir).remove(0);
    let args = [
        "generate",
        "--jedec",
        "MS-012-AA",
        "--model",
        &wrl,
        "--out",
        "out",
        "--kicad",
        "k",
    ];
    let out = fptool(&dir, &[&args[..], &["--altium", "a"]].concat());
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("written as STEP surfaces"));
    let bytes = std::fs::read(dir.join("a/footprint-tools.PcbLib")).expect("a library");
    let read = altium_tools::read_any("a.PcbLib", &bytes).expect("reads");
    let model = &read.footprints[0].components[0].models[0];
    assert_eq!(model.format, ModelFormat::Step);
}

/// FP-CLI-3.5
#[test]
fn both_libraries_say_what_they_leave_out() {
    let dir = folder("losses");
    let args = [
        "generate", "--jedec", "0603", "--jedec", "0402", "--format", "svg", "--kicad", "k",
    ];
    let out = fptool(&dir, &args);
    assert!(out.status.success(), "{out:?}");
    let said = said(&out);
    assert_eq!(said.matches("component height").count(), 1, "{said}");
    assert!(said.contains("fptool: KiCad: RESC1608"), "{said}");
}

/// FP-CLI-1.2
#[test]
fn a_byte_order_mark_is_no_part_of_a_spec() {
    let dir = folder("mark");
    std::fs::write(dir.join("a.toml"), "\u{feff}jedec = \"0603\"\n").expect("writes");
    std::fs::write(dir.join("b.json"), "\u{feff}{\"jedec\": \"0402\"}").expect("writes");
    let out = fptool(&dir, &["generate", "a.toml", "b.json", "--format", "svg"]);
    assert!(out.status.success(), "{out:?}");
}

fn table_and_spec(dir: &Path) {
    let table = "SOIC 8-PIN, MILLIMETERS\nSYMBOL  MIN   NOM   MAX\nA       1.35  1.55  1.75\n\
                 e             1.27\n";
    std::fs::write(dir.join("t.txt"), table).expect("writes");
    std::fs::write(dir.join("a.toml"), "jedec = \"0603\"\n").expect("writes");
}

/// FP-CLI-4.1, FP-CLI-5.1
#[test]
fn one_input_where_one_is_meant() {
    let dir = folder("one");
    table_and_spec(&dir);
    refused(
        &dir,
        &["parts", "--jedec", "0603", "--jedec", "0402"],
        "one spec",
    );
    refused(&dir, &["parts", "a.toml", "--jedec", "0402"], "one spec");
    refused(&dir, &["parts", "a.toml", "a.toml"], "one spec");
    refused(&dir, &["extract", "t.txt", "t.txt"], "one PDF");
    refused(&dir, &["extract", "t.txt", "--out", "t.txt"], "t.txt");
}

/// FP-CLI-7.1
#[test]
fn a_survey_says_what_a_model_can_become() {
    let dir = folder("survey");
    let model = "#VRML V2.0 utf8\nShape { appearance Appearance { material Material {\n\
                 diffuseColor 0.75 0.75 0.75 } } geometry IndexedFaceSet {\n\
                 coord Coordinate { point [0 0 0, 1 0 0, 0 1 0] } coordIndex [0 1 2 -1] } }\n";
    std::fs::write(dir.join("a.wrl"), model).expect("writes");
    let out = fptool(&dir, &["survey", "a.wrl"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text,
        "#bfbfbf  100.0 %  metal\n1        faces f1 to f1, 2.54 x 2.54 x 0.00 mm\n"
    );
    refused(&dir, &["survey"], "one STEP, IGES or VRML model");
    refused(&dir, &["survey", "b.wrl"], "b.wrl");
}

/// FP-CLI-1.1
#[test]
fn the_usage_names_every_command() {
    let out = fptool(&folder("usage"), &[]);
    assert_eq!(out.status.code(), Some(2));
    let said = said(&out);
    for command in ["list", "find", "parts", "survey", "generate", "extract"] {
        assert!(
            said.contains(&format!("fptool {command}")),
            "{command}: {said}"
        );
    }
}

/// FP-CLI-1.1
#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_an_error() {
    use std::os::unix::ffi::OsStrExt as _;
    let dir = folder("latin");
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.toml");
    let out = command(&dir, &["generate"])
        .arg(name)
        .output()
        .expect("runs");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(said(&out).starts_with("fptool: the argument"), "{out:?}");
}

/// FP-CLI-1.1: `fptool list | head -1`.
#[test]
fn a_closed_output_stops_nothing() {
    let dir = folder("closed");
    table_and_spec(&dir);
    let run = |args: &[&str], errors: bool| {
        let mut command = command(&dir, args);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().expect("runs");
        drop(child.stdout.take());
        if errors {
            drop(child.stderr.take());
        }
        child.wait_with_output().expect("ends")
    };
    for args in [
        &["list"][..],
        &["find", "SOIC-8", "--out", "found.toml"],
        &["parts", "a.toml"],
        &["extract", "t.txt"],
        &["generate", "a.toml", "--out", "out", "--kicad", "k"],
    ] {
        let out = run(args, false);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert!(!said(&out).contains("panicked"), "{args:?}: {out:?}");
    }
    assert_eq!(tree(&dir.join("out")).len(), 14);
    assert!(dir.join("found.toml").is_file());
    // Nowhere to say anything at all.
    assert_eq!(run(&[], true).status.code(), Some(2));
    assert_eq!(run(&["generate"], true).status.code(), Some(1));
}

/// A full disk behind the standard output is a failure, not a panic.
#[cfg(target_os = "linux")]
#[test]
fn an_output_that_cannot_be_written_is_an_error() {
    let full = std::fs::File::create("/dev/full").expect("opens");
    let out = command(Path::new("."), &["list"])
        .stdout(full)
        .output()
        .expect("runs");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(said(&out).contains("standard output"), "{out:?}");
}

/// FP-CLI-3.7: the name of a library is no path.
#[test]
fn a_library_name_stays_in_its_folder() {
    let dir = folder("library-names");
    for name in ["", " ", "../../up", "sub/name", "..\\up", "/up"] {
        let args = [
            "generate", "--jedec", "0603", "--kicad", "k/in", "--altium", "k/in",
        ];
        refused(&dir, &[&args[..], &["--lib", name]].concat(), "--lib");
    }
    assert!(!dir.join("k").exists());
}

/// FP-CLI-2.5: an empty file name is a mistake, not the choice of no file.
#[test]
fn a_model_needs_a_name() {
    let dir = folder("model-names");
    for option in ["--model", "--analysis-model"] {
        refused(&dir, &["generate", "--jedec", "0603", option, ""], option);
    }
    refused(
        &dir,
        &["parts", "--jedec", "0603", "--model", ""],
        "--model",
    );
}

/// FP-CLI-5.2
#[test]
fn a_draft_goes_into_a_new_folder() {
    let dir = folder("new-folder");
    let table = "SOIC-8 MM\nDIM   MIN   MAX\nA     1.35  1.75\nE     5.80  6.20\n";
    std::fs::write(dir.join("t.txt"), table).expect("writes");
    let out = fptool(&dir, &["extract", "t.txt", "--out", "new/dir/x.toml"]);
    assert!(out.status.success(), "{out:?}");
    assert!(dir.join("new/dir/x.toml").is_file());
    // Without a draft there is no folder.
    std::fs::write(dir.join("none.txt"), "nothing").expect("writes");
    refused(
        &dir,
        &["extract", "none.txt", "--out", "other/x.toml"],
        "no dimension table",
    );
    assert!(!dir.join("other").exists());
}
