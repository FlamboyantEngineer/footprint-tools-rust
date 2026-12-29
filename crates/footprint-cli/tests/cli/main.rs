//! The command line as a user runs it.

mod courtyards;
mod fixture;
mod libraries;
mod two_models;
mod writes;

use fixture::folder;
use std::fmt::Write as _;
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

/// FP-CLI-1.6: the kinds of packages stand under their headings, with what each needs.
#[test]
fn the_kinds_of_packages_are_listed() {
    let out = fptool(&folder("kinds"), &["kinds"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let out = text(&out.stdout);
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("no {s:?} in {out}"));
    assert!(at("Resistors\n") < at("chip_resistor") && at("chip_resistor") < at("Capacitors\n"));
    assert!(
        out.lines()
            .any(|l| l.contains("no_leads_four_sides") && l.ends_with("(e, b, L, E, D)"))
    );
}

/// FP-CLI-2: the lengths of a house style.
#[test]
fn the_lengths_of_a_house_style_are_options() {
    let dir = folder("house");
    let made = |options: &[&str]| {
        let args = [
            &[
                "generate",
                "--jedec",
                "LQFP-48-7x7-0.5",
                "--format",
                "svg",
                "--kicad",
                "lib",
            ],
            options,
        ]
        .concat();
        let out = fptool(&dir, &args);
        assert!(out.status.success(), "{}", text(&out.stderr));
        let pretty = dir.join("lib/footprint-tools.pretty");
        let file = std::fs::read_dir(pretty).expect("a library").next();
        std::fs::read_to_string(file.expect("a footprint").expect("a file").path()).expect("text")
    };
    let usual = made(&[]);
    assert!(usual.contains("(width 0.12)") && usual.contains("(width 0.05)"));
    let house = made(&[
        "--least-gap",
        "0.2",
        "--exposed-clearance",
        "0.25",
        "--drill-step",
        "0.1",
        "--silk-width",
        "0.15",
        "--fab-width",
        "0.08",
        "--courtyard-width",
        "0.03",
        "--text-height",
        "0.9",
    ]);
    for width in ["0.15", "0.08", "0.03"] {
        assert!(
            house.contains(&format!("(width {width})")),
            "{width}: {house}"
        );
    }
    assert!(!house.contains("(width 0.12)") && house.contains("(size 0.9 0.9)"));
    let pad = |s: &str| {
        s.lines()
            .find(|l| l.contains("(pad \"1\""))
            .map(str::to_owned)
    };
    assert_ne!(pad(&usual), pad(&house));
    let bad = fptool(&dir, &["generate", "--jedec", "0603", "--least-gap", "-1"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(text(&bad.stderr).contains("--least-gap takes a size"));
}

/// FP-CLI-1.5: what the lists say is data for another program.
#[test]
fn lists_are_printed_as_json() {
    let dir = folder("json");
    let read = |args: &[&str]| -> serde_json::Value {
        let out = fptool(&dir, args);
        assert!(out.status.success(), "{}", text(&out.stderr));
        serde_json::from_slice(&out.stdout).expect("JSON")
    };
    let found = read(&["find", "--json", "LQFP48", "--out", "a.toml"]);
    assert_eq!(found[0]["name"], "LQFP-48-7x7-0.5");
    assert_eq!(found[0]["spec"]["jedec"], found[0]["name"]);
    assert_eq!(found[0]["origins"]["e"], "standard");
    assert!(found[0]["notes"].is_array());
    assert!(files(&dir).contains(&"a.toml".to_owned()));
    let all = read(&["list", "--json"]);
    assert!(all.as_array().is_some_and(|a| a.len() > 2000));
    assert_eq!(
        (&all[0]["jedec"], &all[0]["dims"]["L"]["nom"]),
        (&"01005".into(), &0.4.into())
    );
    let kinds = read(&["kinds", "--json"]);
    let qfn = (kinds.as_array().expect("a list").iter())
        .find(|k| k["id"] == "no_leads_four_sides")
        .expect("a QFN");
    assert_eq!(qfn["group"], "Without leads");
    let pitch = |r: &serde_json::Value| r["symbol"] == "e" && r["required"] == true;
    assert!(qfn["rows"].as_array().is_some_and(|r| r.iter().any(pitch)));
    let parts = read(&["parts", "--jedec", "0603", "--json"]);
    let ids: Vec<_> = (parts.as_array().expect("a list").iter())
        .map(|p| p["id"].clone())
        .collect();
    assert!(ids.contains(&"body".into()), "{ids:?}");
    assert_eq!(fptool(&dir, &["list", "all"]).status.code(), Some(1));
}

/// A PDF with these contents of its pages. `/X` is a drawing that repeats itself without end.
fn pdf(contents: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ];
    let stream = |dict: &str, body: &str| {
        let length = body.len();
        format!("<< {dict} /Length {length} >>\nstream\n{body}\nendstream")
    };
    let form = "/Type /XObject /Subtype /Form /BBox [0 0 600 800]";
    for next in 5..13 {
        let own = format!("{form} /Resources << /XObject << /X {next} 0 R >> >>");
        objects.push(stream(&own, &"/X Do ".repeat(10)));
    }
    objects.push(stream(form, "0 0 m 9 9 l S"));
    let mut kids = String::new();
    for content in contents {
        let page = objects.len() + 1;
        write!(kids, "{page} 0 R ").expect("text");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
            page + 1
        ));
        objects.push(stream("", content));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 600 800] \
         /Resources << /Font << /F 3 0 R >> /XObject << /X 4 0 R >> >> >>",
        contents.len()
    );
    let mut out = "%PDF-1.7\n".to_owned();
    let mut table = String::new();
    for (i, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", out.len()).expect("text");
        write!(out, "{} 0 obj\n{object}\nendobj\n", i + 1).expect("text");
    }
    let (start, size) = (out.len(), objects.len() + 1);
    write!(
        out,
        "xref\n0 {size}\n0000000000 65535 f \n{table}trailer\n<< /Size {size} /Root 1 0 R >>\n\
         startxref\n{start}\n%%EOF\n"
    )
    .expect("text");
    out.into_bytes()
}

/// FP-CLI-5.4: one page is read alone.
#[test]
fn a_page_is_read_without_the_others() {
    let dir = folder("page");
    let rows = [
        "PACKAGE SOIC-8",
        "MILLIMETERS",
        "SYMBOL     MIN     NOM     MAX",
        "A     1.35     1.55     1.75",
        "D     4.80     4.90     5.00",
        "E     5.80     6.00     6.20",
        "E1     3.80     3.90     4.00",
        "L     0.40     0.60     1.27",
        "b     0.31     0.41     0.51",
        "e     1.27 BSC",
    ];
    let mut content = String::new();
    for (i, row) in rows.iter().enumerate() {
        for (k, cell) in row.split("     ").enumerate() {
            let (x, y) = (50 + 100 * k, 700 - 20 * i);
            writeln!(content, "BT /F 10 Tf {x} {y} Td ({cell}) Tj ET").expect("text");
        }
    }
    std::fs::write(dir.join("a.pdf"), pdf(&[&content, "/X Do"])).expect("a PDF");
    let run = |args: &[&str]| fptool(&dir, &[&["extract", "a.pdf"], args].concat());
    let whole = run(&[]);
    assert_eq!(whole.status.code(), Some(1), "the second page is too much");
    let out = run(&["--page", "1", "--dump"]);
    let said = text(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains("--- page 1") && !said.contains("--- page 2"),
        "{said}"
    );
    let spec = footprint_tools::Spec::from_toml(&text(&out.stdout)).expect("a spec");
    assert_eq!(spec.dims.get("D").and_then(|d| d.nom), Some(4.9));
    for (page, why) in [
        ("2", "page 2 draws too much"),
        ("3", "no page 3: its pages are 1 to 2"),
    ] {
        let out = run(&["--page", page]);
        assert_eq!(out.status.code(), Some(1));
        let said = text(&out.stderr);
        assert!(said.starts_with("fptool: ") && said.contains(why), "{said}");
    }
    std::fs::write(dir.join("a.txt"), rows.join("\n")).expect("a text");
    let out = fptool(&dir, &["extract", "a.txt", "--page", "2"]);
    assert!(text(&out.stderr).contains("no page 2"), "{out:?}");
}

/// FP-CLI-3.2: a library that several projects share has a path of its own.
#[test]
fn the_models_of_a_library_can_be_elsewhere() {
    let dir = folder("model-dir");
    let made = fptool(
        &dir,
        &[
            "generate",
            "--jedec",
            "SOT-23",
            "--format",
            "json",
            "--kicad",
            ".",
            "--lib",
            "house",
            "--model-dir",
            "${HOUSE}/house.3dshapes/",
        ],
    );
    assert!(made.status.success(), "{}", text(&made.stderr));
    let footprint = std::fs::read_dir(dir.join("house.pretty"))
        .expect("a library")
        .next();
    let path = footprint.expect("a footprint").expect("reads").path();
    let written = std::fs::read_to_string(path).expect("reads");
    assert!(
        written.contains("(model \"${HOUSE}/house.3dshapes/SOT95"),
        "{written}"
    );
}
