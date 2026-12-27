//! The command line as a user runs it.

mod fixture;

use fixture::folder;
use std::path::Path;
use std::process::{Command, Output};

fn fptool(dir: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fptool"));
    command.current_dir(dir).args(args);
    command.output().expect("runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn files(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).expect("the folder");
    let mut names: Vec<String> = entries
        .map(|e| {
            e.expect("a file")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn conflicting_model_files_do_not_overwrite_each_other() {
    let dir = folder("model-collision");
    let args = [
        "generate", "--jedec", "0603", "--format", "step", "--out", "made",
    ];
    assert!(fptool(&dir, &args).status.success());
    let made = std::fs::read_dir(dir.join("made"))
        .unwrap()
        .flatten()
        .next();
    let step = std::fs::read_to_string(made.unwrap().path()).unwrap();
    for name in ["one", "two"] {
        std::fs::create_dir(dir.join(name)).unwrap();
        let spec = format!(
            "jedec = '0603'\nname = '{name}'\n[model]\nfile = '{name}/body.step'\n\
             rotation = [0,0,0]\noffset = [0,0,0]\n"
        );
        std::fs::write(dir.join(format!("{name}.toml")), spec).unwrap();
        std::fs::write(
            dir.join(name).join("body.step"),
            format!("{step}/* {name} */\n"),
        )
        .unwrap();
    }
    let args = [
        "generate", "one.toml", "two.toml", "--kicad", "lib", "--out", "out",
    ];
    let output = fptool(&dir, &args);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("body.step"));
    assert!(!dir.join("lib").exists());
    assert!(!dir.join("out").exists());
    std::fs::copy(dir.join("one/body.step"), dir.join("two/body.step")).unwrap();
    let output = fptool(&dir, &args);
    assert!(output.status.success(), "{}", text(&output.stderr));
}

/// FP-CLI-2.7
#[test]
fn an_unknown_format_writes_nothing() {
    let dir = folder("format");
    for list in ["step,obj", "obj", "svg,,json", ""] {
        let args = ["generate", "--jedec", "0603", "--out", "out", "--format"];
        let out = fptool(&dir, &[&args[..], &[list]].concat());
        assert_eq!(out.status.code(), Some(1), "{list}");
        assert!(text(&out.stderr).contains("--format"), "{list}: {out:?}");
        assert_eq!(files(&dir), [""; 0], "{list}");
    }
    let args = ["generate", "--jedec", "0603", "--format", "SVG, json"];
    assert!(fptool(&dir, &args).status.success());
    assert_eq!(files(&dir), ["RESC1608X55-2N.json", "RESC1608X55-2N.svg"]);
}

/// FP-CLI-2.8
#[test]
fn two_specs_of_one_name_write_nothing() {
    let dir = folder("names");
    let spec = |name: &str| format!("jedec = \"0603\"\nname = \"{name}\"\n");
    // The same file on a system that does not tell upper and lower case apart.
    for (file, name) in [("a", "Part/1"), ("b", "part_1"), ("c", "Part 2")] {
        std::fs::write(dir.join(file).with_extension("toml"), spec(name)).expect("writes");
    }
    let before = files(&dir);
    let args = ["a.toml", "c.toml", "b.toml", "--out", "out", "--kicad", "k"];
    let out = fptool(&dir, &[&["generate"], &args[..]].concat());
    assert_eq!(out.status.code(), Some(1));
    let said = text(&out.stderr);
    assert!(said.contains("part_1") && said.contains("name"), "{said}");
    assert_eq!(files(&dir), before);
    // Levels of one spec have names of their own.
    let args = [
        "generate",
        "a.toml",
        "c.toml",
        "--density",
        "all",
        "--format",
        "svg",
    ];
    let out = fptool(&dir, &args);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(files(&dir).len(), before.len() + 6);
}

/// FP-CLI-5.2
#[test]
fn a_draft_on_standard_output_is_a_spec() {
    let dir = folder("draft");
    let table = "SOIC 8-PIN, MILLIMETERS\nSYMBOL  MIN   NOM   MAX\nA       1.35  1.55  1.75\n\
                 e             1.27\n";
    std::fs::write(dir.join("table.txt"), table).expect("writes");
    let out = fptool(&dir, &["extract", "table.txt", "--dump"]);
    assert!(out.status.success(), "{out:?}");
    let draft = text(&out.stdout);
    let spec = footprint_tools::Spec::from_toml(&draft).expect("a spec");
    assert_eq!(spec.dims.get("A").and_then(|a| a.max), Some(1.75));
    let said = text(&out.stderr);
    assert!(said.contains("rows") && said.contains("page 1"), "{said}");
    // With a file for the draft, the summary is the output.
    let out = fptool(&dir, &["extract", "table.txt", "--out", "draft.toml"]);
    assert!(text(&out.stdout).contains("rows"), "{out:?}");
    assert_eq!(text(&out.stderr), "");
    let written = std::fs::read_to_string(dir.join("draft.toml")).expect("the draft");
    assert_eq!(written, draft);
}

/// FP-CLI-6.1, 6.2: a package name gives a spec that generates.
#[test]
fn a_name_becomes_a_spec() {
    let dir = folder("find");
    let found = fptool(&dir, &["find", "SOIC-8", "--out", "a.toml"]);
    assert!(found.status.success(), "{}", text(&found.stderr));
    let listed = text(&found.stdout);
    assert!(
        listed.contains("MS-012-AA") && listed.contains("standard"),
        "{listed}"
    );
    let made = fptool(&dir, &["generate", "a.toml", "--format", "svg"]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    assert!(files(&dir).contains(&"SOIC127P600X175-8N.svg".to_owned()));
    let unknown = fptool(&dir, &["find", "FOO-8"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(text(&unknown.stderr).contains("not a kind of package"));
}
