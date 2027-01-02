//! `fptool`: generates footprints and 3D models from package specs.
//!
//! ```text
//! fptool list [--json]
//! fptool generate <spec.toml|spec.json> [options]
//! fptool generate --jedec MS-012-AA [options]
//! fptool find NAME [--out spec.toml] [--json]
//! fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE] [--json]
//! fptool survey <model.step|model.igs|model.wrl>
//! fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]
//! ```
//!
//! `find` lists the packages that a name such as `SOIC-8` or `QFN50P500X500X90-33N` can mean, with
//! the origin of every dimension, and writes the first one as a spec.
//!
//! `parts` lists the parts of the 3D model with their colors, places and pads, for the `colors`
//! of a spec's `[model]`.
//!
//! With `--json`, `list`, `kinds`, `find` and `parts` print one array instead of text.
//!
//! `survey` lists the colors of a supplied model and the writing on it, with what it recommends for the
//! `finishes` and `remove_marks` of a spec's `[model]`.
//!
//! Several spec files and `--jedec` ids can be given at once; the libraries then hold all of
//! their footprints.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ecad_model::board::{Model3d, ModelSource};
use footprint_tools::drawing;
use footprint_tools::ecad;
use footprint_tools::export::{self, safe_name};
use footprint_tools::footprint::Footprint;
use footprint_tools::ipc::{Density, Heels};
use footprint_tools::kinds::{self, Positions};
use footprint_tools::library::{self, Files, KicadOptions, Part};
use footprint_tools::lookup::{self, Candidate, Origin};
use footprint_tools::pdf::Document;
use footprint_tools::solid::hex;
use footprint_tools::spec::{
    Corners, MarkingDirection, Naming, Row, SilkPolarity, Silkscreen, SuppliedModel, Vias,
};
use footprint_tools::supplied::{CONVERTED, Fit, ModelFile};
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with, jedec};

const USAGE: &str = "usage:
  fptool list [--json]
  fptool kinds [--json]
  fptool find NAME [--out FILE] [--json]
  fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE] [--json]
  fptool survey <model.step|model.igs|model.wrl>
  fptool generate <spec.toml|spec.json>... [--jedec ID]... [--out DIR] [--pick min|nom|max|all] [--format step,wrl,glb,stl,svg,json] [--set KEY=VALUE]... [--kicad DIR] [--model-dir PATH] [--embed] [--altium DIR] [--model FILE] [--analysis] [--analysis-model FILE] [--lib NAME] [--density A|B|C|all] [--heels goals|equation] [--naming ipc|kicad] [--pads rounded|square] [--exposed-pads rounded|square] [--paste rounded|square] [--exposed-pin1-corner yes|no] [--silkscreen outer|edge|under] [--silk-pin1-corner yes|no] [--silk-polarity plus|half] [--markings along|across] [--vias package|always|never] [--via-drill MM] [--via-diameter MM] [--least-gap MM] [--exposed-clearance MM] [--drill-step MM] [--silk-width MM] [--fab-width MM] [--courtyard-width MM] [--text-height MM]
  fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            warn(&format!("fptool: {e}"));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = (std::env::args_os().skip(1))
        .map(|a| {
            a.into_string()
                .map_err(|a| format!("the argument {} is not UTF-8", a.display()))
        })
        .collect::<Result<_, _>>()?;
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("list") => run_list(rest)?,
        Some("kinds") => run_kinds(rest)?,
        Some("find") => run_find(rest)?,
        Some("generate") => run_generate(rest)?,
        Some("parts") => run_parts(rest)?,
        Some("survey") => run_survey(rest)?,
        Some("extract") => run_extract(rest)?,
        _ => {
            warn(USAGE);
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Prints a line on standard output. A reader that has seen enough, as `head` has, is no error.
fn say(line: &str) -> Result<(), String> {
    print(&format!("{line}\n"))
}

fn print(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("standard output: {e}"))
        }
        _ => Ok(()),
    }
}

/// Prints data for another program.
fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    say(&serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

/// Whether `--json` is among the arguments, and the others.
fn take_json(args: &[String]) -> (bool, Vec<String>) {
    let mut others = args.to_vec();
    others.retain(|a| a != "--json");
    (others.len() < args.len(), others)
}

/// Prints a line on standard error, where there is nowhere to report a failure of that.
fn warn(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// Lists the built-in outlines.
fn run_list(args: &[String]) -> Result<(), String> {
    let (json, others) = take_json(args);
    if let Some(other) = others.first() {
        return Err(format!("list takes only --json, not {other}"));
    }
    if json {
        return print_json(&jedec::outlines());
    }
    for o in jedec::outlines() {
        say(&format!(
            "{:<26} {:<34} {}",
            o.id, o.standard, o.description
        ))?;
    }
    Ok(())
}

/// A kind of package with the rows of the dimension table that it reads.
#[derive(serde::Serialize)]
struct KindRows {
    #[serde(flatten)]
    kind: kinds::Kind,
    rows: &'static [Row],
}

/// Lists the kinds of packages, each with the dimensions it needs.
fn run_kinds(args: &[String]) -> Result<(), String> {
    let (json, others) = take_json(args);
    if let Some(other) = others.first() {
        return Err(format!("kinds takes only --json, not {other}"));
    }
    let all = kinds::all().iter().map(|kind| KindRows {
        kind: *kind,
        rows: kind.family(Positions::default()).rows(),
    });
    if json {
        return print_json(&all.collect::<Vec<_>>());
    }
    let mut group = "";
    for KindRows { kind, rows } in all {
        if kind.group != group {
            group = kind.group;
            say(group)?;
        }
        let needed = rows.iter().filter(|r| r.required).map(|r| r.symbol);
        say(&format!(
            "  {:<28} {} ({})",
            kind.id,
            kind.name,
            needed.collect::<Vec<_>>().join(", ")
        ))?;
    }
    Ok(())
}

/// Lists what a supplied model can lose or become.
fn run_survey(args: &[String]) -> Result<(), String> {
    let [name] = args else {
        return Err("give one STEP, IGES or VRML model".to_owned());
    };
    let bytes = std::fs::read(name).map_err(|e| format!("{name}: {e}"))?;
    let (mut file, spec) = (ModelFile::new(name, &bytes), SuppliedModel::default());
    for note in file.notes() {
        say(&note.message)?;
    }
    let survey = file.survey(&spec).map_err(|e| e.to_string())?;
    let pieces = file.pieces(&spec).map_err(|e| e.to_string())?;
    for c in &survey.colors {
        let part = c.share * 100.0;
        let to = c.color.map_or("stays", |_| c.suggested.id);
        say(&format!("{:<8} {part:>5.1} %  {to}", c.key()))?;
    }
    for m in &survey.marks {
        let [width, height, depth] = m.size;
        let advice = if m.is_recommended { "remove" } else { "keep" };
        say(&format!(
            "{:<8} {advice:<7}  {:?} {:?}, {} pieces, {width:.2} x {height:.2} x {depth:.3} mm",
            m.id, m.form, m.kind, m.pieces
        ))?;
    }
    for p in &pieces.parts {
        let faces = p.faces.clone().collect();
        let [low, high] = pieces.bounds(&faces).unwrap_or_default();
        let [x, y, z] = [0, 1, 2].map(|k| high[k] - low[k]);
        let (first, last) = (p.faces.start + 1, p.faces.end);
        say(&format!(
            "{:<8} faces f{first} to f{last}, {x:.2} x {y:.2} x {z:.2} mm",
            p.id
        ))?;
    }
    Ok(())
}

/// Lists the packages a name can mean, and writes the first one as a spec.
fn run_find(args: &[String]) -> Result<(), String> {
    let (json, args) = take_json(args);
    let (name, out) = match &args[..] {
        [name] => (name, None),
        [name, option, out] if option == "--out" => (name, Some(out)),
        _ => return Err("give one name, and --out FILE for a spec".to_owned()),
    };
    let found = lookup::find(name).map_err(|e| e.to_string())?;
    let mut plan = Plan::default();
    let listed: &[Candidate] = if json { &[] } else { &found };
    for c in listed {
        let standard = c.standard.as_deref().unwrap_or("not built in");
        let line = format!("{} ({standard}): {}", c.name, c.description);
        plan.lines.push(line);
        for (symbol, row) in &c.spec.dims.0 {
            let origin = match c.origins.get(symbol) {
                Some(Origin::Name) => "name",
                Some(Origin::Standard) => "standard",
                _ => "assumed",
            };
            let line = format!("  {symbol:<3} {:<24} {origin}", row.to_string());
            plan.lines.push(line);
        }
        plan.lines.extend(c.notes.iter().map(|n| format!("  {n}")));
    }
    if let (Some(out), Some(first)) = (out, found.first()) {
        let text = first.spec.to_toml().map_err(|e| e.to_string())?;
        plan.file(PathBuf::from(out), text.into_bytes());
    }
    plan.check(&[])?;
    plan.write()?;
    if json {
        return print_json(&found);
    }
    Ok(())
}

/// Lists the parts of a spec's 3D model, to colour them.
fn run_parts(args: &[String]) -> Result<(), String> {
    let (json, args) = take_json(args);
    let mut spec = None;
    let mut model = None;
    let one = |spec: &Option<_>| match spec {
        None => Ok(()),
        Some(_) => Err("give one spec file or --jedec ID"),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--jedec" => {
                one(&spec)?;
                let id = it.next().ok_or("--jedec needs an ID")?;
                let own = Spec {
                    jedec: Some(id.clone()),
                    ..Spec::default()
                };
                spec = Some((own, PathBuf::new()));
            }
            "--model" => {
                let file = it.next().filter(|f| !f.trim().is_empty());
                model = Some(file.ok_or("--model needs a file")?.clone());
            }
            path if !path.starts_with("--") => {
                one(&spec)?;
                spec = Some((read_spec(Path::new(path))?, PathBuf::from(path)));
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let (mut spec, mut path) = spec.ok_or("give a spec file or --jedec ID")?;
    if let Some(file) = model {
        path.clear();
        spec.model.get_or_insert_default().file = file;
    }
    let g = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default())
        .map_err(|e| e.to_string())?;
    let parts = match spec.model.as_ref().filter(|m| !m.file.is_empty()) {
        Some(m) => {
            let Placed { model, .. } = Supplied::read(m, &path)?.place(&g.footprint)?;
            footprint_tools::parts::of_supplied(&model, &g.footprint).map_err(|e| e.to_string())?
        }
        None => footprint_tools::parts::of_model(&g.model, &g.footprint),
    };
    if json {
        return print_json(&parts);
    }
    say(&format!(
        "{:<20} {:<8} {:<10} {:<28} {:<28} name",
        "id", "color", "pads", "from (mm)", "to (mm)"
    ))?;
    for p in parts {
        let color = p.color.map_or("none".to_owned(), hex);
        let point = |v: [f64; 3]| format!("{:.2}, {:.2}, {:.2}", v[0], v[1], v[2]);
        say(&format!(
            "{:<20} {color:<8} {:<10} {:<28} {:<28} {}",
            p.id,
            p.pads.join(","),
            point(p.min),
            point(p.max),
            p.name
        ))?;
    }
    Ok(())
}

/// Finds the dimension table in a datasheet and writes a draft spec. When that goes to standard
/// output, everything else goes to standard error.
fn run_extract(args: &[String]) -> Result<(), String> {
    let mut input = None;
    let mut out = None;
    let mut page_only = None;
    let mut dump = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a file")?)),
            "--page" => {
                page_only = Some(
                    it.next()
                        .and_then(|p| p.parse::<usize>().ok())
                        .ok_or("--page needs a number")?,
                );
            }
            "--dump" => dump = true,
            p if !p.starts_with("--") => {
                if input.is_some() {
                    return Err("give one PDF or text file".to_owned());
                }
                input = Some(PathBuf::from(p));
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let input = input.ok_or("give a PDF or text file")?;
    let bytes = std::fs::read(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    if let Some(out) = out.as_ref().filter(|p| same_file(p, &input)) {
        return Err(format!(
            "the draft would replace {}, which it is made from: give another --out",
            out.display()
        ));
    }
    let document = input
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // One page is read alone: what the others hold costs nothing and cannot fail.
    let (pages, draft) = if !bytes.starts_with(b"%PDF") {
        if let Some(page) = page_only.filter(|p| *p != 1) {
            return Err(format!("there is no page {page}: a text is one page"));
        }
        let text = String::from_utf8_lossy(&bytes);
        let pages = vec![footprint_tools::table::Page::from_text(1, &text)];
        let draft = drawing::draft(&pages, &document);
        (pages, draft)
    } else if let Some(page) = page_only {
        let pdf = Document::open(bytes).map_err(|e| e.to_string())?;
        let words = pdf.words(page).map_err(|e| e.to_string())?;
        // The board layout of a drawing is on the pages behind its outline.
        let pages = vec![words];
        let draft = drawing::draft(&pages, &document).or_else(|e| {
            let drawn = drawing::draft_at(&pdf, page, &document);
            drawn.map_err(|_| e)
        });
        (pages, draft)
    } else {
        let pages = footprint_tools::pdf::pages(bytes).map_err(|e| e.to_string())?;
        let draft = drawing::draft(&pages, &document);
        (pages, draft)
    };
    let tell = |line: String| {
        if out.is_some() {
            say(&line)
        } else {
            warn(&line);
            Ok(())
        }
    };
    if dump {
        for p in &pages {
            tell(format!("--- page {}\n{}", p.number, p.text()))?;
        }
    }
    let (spec, notes) = draft.map_err(|e| e.to_string())?;
    if let Some(dir) = out.as_deref().and_then(Path::parent) {
        create_dir(dir)?;
    }
    tell(spec.description.clone())?;
    // The rows a table gave, to compare with the datasheet; a drawing gives none.
    if spec.pins.extra.is_empty()
        && let Some(found) = footprint_tools::table::extract(&pages)
    {
        tell(format!(
            "page {}: {} rows ({:?}), family {:?}, pins {:?}",
            found.page,
            found.rows.len(),
            found.unit,
            found.family_hint,
            found.pins_hint
        ))?;
        for r in &found.rows {
            tell(format!(
                "  {:<4} {:<28} <- {}",
                r.symbol,
                r.dim.to_string(),
                r.text
            ))?;
        }
    }
    for n in &notes {
        tell(format!("note: {}", n.message))?;
    }
    let mut text = String::new();
    for n in &notes {
        let _ = writeln!(text, "# CHECK: {}", n.message);
    }
    text.push_str(&spec.to_toml().map_err(|e| e.to_string())?);
    match &out {
        Some(p) => {
            write(p, text.as_bytes())?;
            say(&format!("draft spec: {}", p.display()))
        }
        None => print(&text),
    }
}

/// The code of what the KiCad writer says when a footprint has a height.
const HEIGHT: &str = "kicad.lib.height-not-written";

/// What `generate` writes for every pick, or once for the drawing and the report.
const FORMATS: [&str; 6] = ["step", "wrl", "glb", "stl", "svg", "json"];

fn run_generate(args: &[String]) -> Result<(), String> {
    // Each spec with its file, which a model it names is relative to.
    let mut specs: Vec<(Spec, PathBuf)> = Vec::new();
    let mut model: Option<PathBuf> = None;
    let mut out = PathBuf::from(".");
    let mut picks = Pick::ALL.to_vec();
    let mut formats = FORMATS.to_vec();
    let mut values = BTreeMap::new();
    let mut kicad: Option<PathBuf> = None;
    let mut altium: Option<PathBuf> = None;
    let mut lib = "footprint-tools".to_owned();
    let mut model_dir: Option<String> = None;
    let mut embed = false;
    let mut analysis = false;
    let mut analysis_model: Option<PathBuf> = None;
    let mut settings = Settings::default();
    let mut densities = vec![Density::B];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut next = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        let file = |name: String| {
            let is_empty = name.trim().is_empty();
            (!is_empty)
                .then(|| PathBuf::from(name))
                .ok_or_else(|| format!("{a} needs a file"))
        };
        match a.as_str() {
            "--out" => out = PathBuf::from(next()?),
            "--jedec" => {
                let spec = Spec {
                    jedec: Some(next()?),
                    ..Spec::default()
                };
                specs.push((spec, PathBuf::new()));
            }
            "--pick" => {
                let v = next()?;
                picks = if v == "all" {
                    Pick::ALL.to_vec()
                } else {
                    vec![Pick::parse(&v).ok_or_else(|| format!("unknown pick {v:?}"))?]
                };
            }
            "--kicad" => kicad = Some(PathBuf::from(next()?)),
            "--altium" => altium = Some(PathBuf::from(next()?)),
            "--model-dir" => model_dir = Some(next()?),
            "--embed" => embed = true,
            "--model" => model = Some(file(next()?)?),
            "--analysis" => analysis = true,
            "--analysis-model" => analysis_model = Some(file(next()?)?),
            "--lib" => {
                lib = next()?;
                // It is the start of file names in the folders that are given.
                if safe_name(&lib) != lib {
                    return Err(format!(
                        "--lib takes a name that files can have, without a folder, not {lib:?}"
                    ));
                }
            }
            "--naming" => {
                let all = [("ipc", Naming::Ipc), ("kicad", Naming::Kicad)];
                settings.naming = one_of(a, &next()?, &all)?;
            }
            "--heels" => {
                let all = [("goals", Heels::Goals), ("equation", Heels::Equation)];
                settings.heels = one_of(a, &next()?, &all)?;
            }
            "--density" => {
                let v = next()?;
                densities = if v == "all" {
                    Density::ALL.to_vec()
                } else {
                    vec![
                        Density::parse(&v)
                            .ok_or_else(|| format!("--density takes A, B, C or all, not {v:?}"))?,
                    ]
                };
            }
            "--pads" => settings.pads = corners(a, &next()?)?,
            "--exposed-pads" => settings.exposed_pads = corners(a, &next()?)?,
            "--paste" => settings.paste = corners(a, &next()?)?,
            "--vias" => {
                let all = [
                    ("package", Vias::Package),
                    ("always", Vias::Always),
                    ("never", Vias::Never),
                ];
                settings.vias = one_of(a, &next()?, &all)?;
            }
            "--via-drill" => settings.via_drill = Some(millimetres(a, &next()?)?),
            "--via-diameter" => settings.via_diameter = Some(millimetres(a, &next()?)?),
            "--least-gap" => settings.least_gap = Some(gap(a, &next()?)?),
            "--exposed-clearance" => settings.exposed_clearance = Some(gap(a, &next()?)?),
            "--drill-step" => settings.drill_step = Some(millimetres(a, &next()?)?),
            "--silk-width" => settings.silk_width = Some(millimetres(a, &next()?)?),
            "--fab-width" => settings.fab_width = Some(millimetres(a, &next()?)?),
            "--courtyard-width" => settings.courtyard_width = Some(millimetres(a, &next()?)?),
            "--text-height" => settings.text_height = Some(millimetres(a, &next()?)?),
            "--markings" => {
                let all = [
                    ("along", MarkingDirection::Along),
                    ("across", MarkingDirection::Across),
                ];
                settings.markings = one_of(a, &next()?, &all)?;
            }
            "--exposed-pin1-corner" => settings.exposed_pin1_corner = yes_no(a, &next()?)?,
            "--silkscreen" => {
                let all = [
                    ("outer", Silkscreen::Outer),
                    ("edge", Silkscreen::Edge),
                    ("under", Silkscreen::Under),
                ];
                settings.silkscreen = one_of(a, &next()?, &all)?;
            }
            "--silk-polarity" => {
                let all = [("plus", SilkPolarity::Plus), ("half", SilkPolarity::Half)];
                settings.silk_polarity = one_of(a, &next()?, &all)?;
            }
            "--silk-pin1-corner" => settings.silk_pin1_corner = yes_no(a, &next()?)?,
            "--format" => {
                formats.clear();
                for f in next()?.split(',').map(str::trim) {
                    let Some(format) = FORMATS.into_iter().find(|v| v.eq_ignore_ascii_case(f))
                    else {
                        return Err(format!(
                            "--format takes {}, not {:?}",
                            FORMATS.join(","),
                            f.to_ascii_lowercase()
                        ));
                    };
                    if !formats.contains(&format) {
                        formats.push(format);
                    }
                }
            }
            "--set" => {
                let v = next()?;
                let (k, val) = v.split_once('=').ok_or("--set takes KEY=VALUE")?;
                values.insert(k.to_owned(), val.to_owned());
            }
            path if !path.starts_with("--") => {
                specs.push((read_spec(Path::new(path))?, PathBuf::from(path)));
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if specs.is_empty() {
        return Err("give a spec file or --jedec ID".to_owned());
    }
    for (option, given) in [("--model", &model), ("--analysis-model", &analysis_model)] {
        if given.is_some() && specs.len() != 1 {
            return Err(format!("{option} goes with one spec"));
        }
    }
    // An option is relative to where the command runs, a file in a spec to the spec.
    let read = |given: Option<&PathBuf>, own: Option<&SuppliedModel>, spec: &Path| {
        let mut model = own.cloned().unwrap_or_default();
        let beside = match given {
            Some(file) => {
                model.file = file.to_string_lossy().into_owned();
                Path::new("")
            }
            None => spec,
        };
        let named = !model.file.is_empty();
        named.then(|| Supplied::read(&model, beside)).transpose()
    };
    let mut supplied = Vec::new();
    for (spec, path) in &specs {
        supplied.push(Models {
            shown: read(model.as_ref(), spec.model.as_ref(), path)?,
            detailed: read(analysis_model.as_ref(), spec.analysis.as_ref(), path)?,
            analysis: analysis || spec.analysis.is_some(),
        });
    }
    // The library holds a model of every pick, the output folder of those asked for.
    let made = if kicad.is_some() || altium.is_some() {
        &Pick::ALL[..]
    } else {
        &picks
    };
    // Everything is made before the first file is written, so that a mistake leaves none behind.
    let (mut jobs, mut parts) = (Vec::new(), Vec::new());
    let mut names = BTreeSet::new();
    for ((spec, _), supplied) in specs.iter().zip(&mut supplied) {
        // One footprint per density level, or one alone where the level makes no difference.
        let fixed = spec.lands_are_drawn() || spec.footprint.ipc.density.is_some();
        let levels = if fixed { 1 } else { densities.len() };
        for density in densities.iter().take(levels) {
            let settings = Settings {
                density: *density,
                ..settings
            };
            let (job, part) = Job::new(spec, &values, &settings, supplied, made)?;
            if let Some(name) = part.picks().next().map(|g| &g.footprint.name)
                && !names.insert(safe_name(name).to_lowercase())
            {
                return Err(format!(
                    "two footprints are called {name} and would share their files: give one of \
                     the specs another `name`"
                ));
            }
            jobs.push(job);
            parts.push(part);
        }
    }
    // Different specs can share a supplied model, including across densities.
    // Check the final bytes after decompression and colouring. `Plan::check` would find this too,
    // but could not say which two models they are.
    if kicad.is_some() {
        let mut files = BTreeMap::new();
        for model in jobs.iter().filter_map(|job| job.supplied.as_ref()) {
            if let Some(previous) = files.insert(model.file.to_lowercase(), model)
                && previous.data != model.data
            {
                return Err(format!(
                    "{} and {} would write different models to {} in the KiCad library: \
                     give them different file names",
                    previous.given, model.given, model.file
                ));
            }
        }
    }
    let mut plan = Plan::default();
    for (job, part) in jobs.iter().zip(&parts) {
        outputs(&mut plan, job, part, &out, &picks, &formats)?;
    }
    if let Some(dir) = &kicad {
        let mut options = KicadOptions::new(&lib);
        options.embed = embed;
        if let Some(path) = model_dir {
            path.trim_end_matches('/')
                .clone_into(&mut options.model_dir);
        }
        let files = library::kicad(&parts, &options).map_err(|e| e.to_string())?;
        kicad_library(&mut plan, files, dir);
    }
    if let Some(dir) = &altium {
        let files = library::altium(&parts, &lib).map_err(|e| e.to_string())?;
        altium_library(&mut plan, files, dir, parts.len());
    }
    let given = specs.iter().map(|(_, path)| path.clone());
    let models = supplied
        .into_iter()
        .flat_map(|m| [m.shown, m.detailed])
        .flatten()
        .map(|s| s.path);
    let inputs: Vec<PathBuf> = (given.filter(|p| !p.as_os_str().is_empty()))
        .chain(models)
        .collect();
    plan.check(&inputs)?;
    create_dir(&out)?;
    plan.write()
}

/// Everything a run writes and says, made before the first file is written.
#[derive(Default)]
struct Plan {
    files: Vec<(PathBuf, Arc<[u8]>)>,
    lines: Vec<String>,
}

impl Plan {
    fn file(&mut self, path: PathBuf, contents: impl Into<Arc<[u8]>>) {
        self.files.push((path, contents.into()));
    }

    /// Refuses a plan that gives one file two contents or that writes over what it was made
    /// from. A file that is an input and stays as it is, such as a supplied model that is in the
    /// library already, is taken out of the plan.
    fn check(&mut self, inputs: &[PathBuf]) -> Result<(), String> {
        let inputs: HashMap<Identity, &PathBuf> = inputs
            .iter()
            .filter_map(|p| Some((identity(p)?, p)))
            .collect();
        let mut paths: HashMap<String, &[u8]> = HashMap::new();
        let mut existing: HashMap<Identity, &[u8]> = HashMap::new();
        let mut unchanged = BTreeSet::new();
        for (path, contents) in &self.files {
            // Two different output names can be links to the same existing file.
            let (input, alias) = match identity(path) {
                Some(id) => (inputs.get(&id), existing.insert(id, contents)),
                None => (None, None),
            };
            let before = paths.insert(place_of(path), contents);
            let differs = |b: &[u8]| b != &contents[..];
            if before.is_some_and(differs) || alias.is_some_and(differs) {
                return Err(format!(
                    "two different files would be written to {}: give one of the specs another \
                     `name`, or its model another file name",
                    path.display()
                ));
            }
            let Some(input) = input else { continue };
            if std::fs::read(input).ok().as_deref() != Some(&contents[..]) {
                return Err(format!(
                    "{} would replace {}, which it is made from: give another folder or `name`",
                    path.display(),
                    input.display()
                ));
            }
            unchanged.insert(path.clone());
        }
        self.files.retain(|(path, _)| !unchanged.contains(path));
        Ok(())
    }

    fn write(self) -> Result<(), String> {
        for (path, contents) in &self.files {
            if let Some(dir) = path.parent() {
                create_dir(dir)?;
            }
            write(path, contents)?;
        }
        self.lines.iter().try_for_each(|line| say(line))
    }
}

/// What tells whether two paths are one file, also through links and in another case.
#[cfg(unix)]
type Identity = (u64, u64);
#[cfg(not(unix))]
type Identity = PathBuf;

/// The identity of a file that exists.
fn identity(path: &Path) -> Option<Identity> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let m = std::fs::metadata(path).ok()?;
        Some((m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    std::fs::canonicalize(path).ok()
}

fn same_file(a: &Path, b: &Path) -> bool {
    identity(a).is_some_and(|a| Some(a) == identity(b))
}

/// Where a file will be, whether or not its folders exist yet, in lower case for systems that do
/// not tell the cases apart.
fn place_of(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let known =
        (full.ancestors().skip(1)).find_map(|dir| Some((dir, std::fs::canonicalize(dir).ok()?)));
    let mut place = PathBuf::new();
    if let Some((_, real)) = &known {
        place.clone_from(real);
    }
    let new = known.and_then(|(dir, _)| full.strip_prefix(dir).ok());
    for part in new.unwrap_or(&full).components() {
        match part {
            Component::ParentDir => {
                place.pop();
            }
            part => place.push(part),
        }
    }
    place.to_string_lossy().to_lowercase()
}

/// What is told of a footprint to write besides the footprint: the models given for it.
struct Job {
    supplied: Option<Placed>,
    analysis: Option<Detailed>,
}

/// The model files given for one spec, and whether a detailed model is made without one.
struct Models {
    shown: Option<Supplied>,
    detailed: Option<Supplied>,
    analysis: bool,
}

/// The detailed model for analysis, which goes with the one that shows the part.
enum Detailed {
    /// A file given for it.
    Given(Placed),
    /// Generated, with the lead frame and the die, and the names of its solids.
    Made(Model3d, Vec<String>),
}

impl Job {
    fn new(
        spec: &Spec,
        values: &BTreeMap<String, String>,
        settings: &Settings,
        models: &mut Models,
        picks: &[Pick],
    ) -> Result<(Self, Part), String> {
        let detailed = models.analysis || models.detailed.is_some();
        // What the detailed model shows is left out of the other.
        let shown = if detailed {
            &spec.for_rendering()
        } else {
            spec
        };
        // A supplied model is one size, and its file is there already.
        let picks = if models.shown.is_some() {
            &[Pick::Nom]
        } else {
            picks
        };
        let made: Vec<Generated> = picks
            .iter()
            .map(|pick| generate_with(shown, *pick, values, settings).map_err(|e| e.to_string()))
            .collect::<Result<_, String>>()?;
        let place = |given: &mut Option<Supplied>| match (given, made.first()) {
            (Some(s), Some(g)) => s.place(&g.footprint).map(Some),
            _ => Ok(None),
        };
        let supplied = place(&mut models.shown)?;
        let mut analysis = place(&mut models.detailed)?.map(Detailed::Given);
        if detailed && analysis.is_none() {
            let g = generate_with(&spec.for_analysis(), Pick::Nom, values, settings);
            let g = g.map_err(|e| e.to_string())?;
            let names = g.model.solids.iter().map(|s| s.name.clone()).collect();
            analysis = ecad::analysis_model(&g).map(|model| Detailed::Made(model, names));
            if analysis.is_none() {
                warn(&format!(
                    "fptool: {}: nothing is drawn inside this package, so it has no model for \
                     analysis; --analysis-model takes one",
                    g.footprint.name
                ));
            }
        }
        let mut part = Part::new(made);
        if let Some(placed) = &supplied {
            part = part.with_model(placed.model.clone());
        }
        if let Some(analysis) = &analysis {
            part = part.with_analysis(match analysis {
                Detailed::Given(placed) => placed.model.clone(),
                Detailed::Made(model, _) => model.clone(),
            });
        }
        Ok((Self { supplied, analysis }, part))
    }
}

/// The generated model as STEP text.
fn step(g: &Generated, name: String) -> String {
    let info = export::step::StepInfo {
        name,
        description: g.footprint.description.clone(),
        timestamp: String::new(),
    };
    export::step::write(&g.model, &info)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn create_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A 3D model file given with a spec.
struct Supplied {
    /// Where it was read.
    path: PathBuf,
    spec: SuppliedModel,
    file: ModelFile,
}

impl Supplied {
    fn read(spec: &SuppliedModel, beside: &Path) -> Result<Self, String> {
        let path = beside.with_file_name(&spec.file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self {
            spec: spec.clone(),
            file: ModelFile::new(&spec.file, &bytes),
            path,
        })
    }

    fn place(&mut self, footprint: &Footprint) -> Result<Placed, String> {
        let placed = self.file.place(&self.spec, footprint);
        let (model, fit) = placed.map_err(|e| e.to_string())?;
        let ModelSource::Embedded { name, data } = &model.source else {
            return Err(format!("{} is not embedded", self.spec.file));
        };
        Ok(Placed {
            given: self.spec.file.clone(),
            notes: self.file.notes().to_vec(),
            file: name.clone(),
            data: data.clone(),
            model,
            fit,
        })
    }
}

/// A supplied model on its footprint.
struct Placed {
    /// The path the spec or the command line gives.
    given: String,
    /// Name and contents of the file in a library.
    file: String,
    data: Arc<[u8]>,
    model: Model3d,
    /// How it was found to fit, when it was searched for.
    fit: Option<Fit>,
    /// What became of the file when it was read.
    notes: Vec<ecad_model::Diagnostic>,
}

/// Says where a supplied model goes.
fn report_supplied(plan: &mut Plan, placed: &Placed) -> serde_json::Value {
    let Placed {
        given,
        model,
        fit,
        notes,
        ..
    } = placed;
    for note in notes {
        if note.code == CONVERTED {
            plan.lines.push(note.message.clone());
        } else {
            warn(&format!("fptool: {}", note.message));
        }
    }
    let offset = [model.offset.x, model.offset.y, model.offset.z].map(ecad_model::geometry::to_mm);
    let shown = offset.map(|v| (v * 1e4).round() / 1e4);
    plan.lines.push(format!(
        "{given}: turned {:?} degrees, moved {shown:?} mm",
        model.rotation
    ));
    if let Some(f) = fit {
        plan.lines.push(format!(
            "{} contacts and pegs in place, at most {:.3} mm off centre",
            f.matched, f.error
        ));
        if f.alternatives > 0 {
            plan.lines.push(format!(
                "check pin 1: the model also fits turned {} other way(s)",
                f.alternatives
            ));
        }
    }
    serde_json::json!({
        "file": given, "rotation": model.rotation, "offset": offset,
        "matched": fit.map(|f| f.matched), "error": fit.map(|f| f.error),
        "alternatives": fit.map(|f| f.alternatives) })
}

/// The value of the word that an option was given, one of `all`.
fn one_of<T: Copy>(option: &str, v: &str, all: &[(&str, T)]) -> Result<T, String> {
    if let Some((_, value)) = all.iter().find(|(word, _)| *word == v) {
        return Ok(*value);
    }
    let words: Vec<&str> = all.iter().map(|(word, _)| *word).collect();
    let (last, others) = words.split_last().unwrap_or((&"nothing", &[]));
    let others = others.join(", ");
    Err(format!("{option} takes {others} or {last}, not {v:?}"))
}

fn corners(option: &str, v: &str) -> Result<Corners, String> {
    let all = [("rounded", Corners::Rounded), ("square", Corners::Square)];
    one_of(option, v, &all)
}

/// A size, or none.
fn gap(option: &str, v: &str) -> Result<f64, String> {
    if v.parse() == Ok(0.0) {
        return Ok(0.0);
    }
    millimetres(option, v)
}

fn millimetres(option: &str, v: &str) -> Result<f64, String> {
    v.parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)
        .ok_or_else(|| format!("{option} takes a size in millimetres, not {v:?}"))
}

fn yes_no(option: &str, v: &str) -> Result<bool, String> {
    one_of(option, v, &[("yes", true), ("no", false)])
}

/// The model and footprint files of one spec in `out`.
fn outputs(
    plan: &mut Plan,
    job: &Job,
    part: &Part,
    out: &Path,
    picks: &[Pick],
    formats: &[&str],
) -> Result<(), String> {
    let json = formats.contains(&"json");
    let mut report = Vec::new();
    // The footprint and its name are the same for every pick.
    let Some(first) = part.picks().next() else {
        return Ok(());
    };
    let stem = safe_name(&first.footprint.name);
    for n in &first.notes {
        warn(&format!("fptool: {stem}: note: {}", n.message));
    }
    let wanted = |g: &&Generated| job.supplied.is_some() || picks.contains(&g.pick);
    for (i, g) in part.picks().filter(wanted).enumerate() {
        let pick = g.pick.name();
        let file = |ext: &str| out.join(format!("{stem}_{pick}.{ext}"));
        for &f in formats {
            match f {
                "step" | "wrl" | "glb" | "stl" if job.supplied.is_some() => {}
                "step" => {
                    let name = format!("{}_{pick}", g.footprint.name);
                    plan.file(file("step"), step(g, name).into_bytes());
                }
                "wrl" => plan.file(file("wrl"), export::wrl::write(&g.model).into_bytes()),
                "glb" => plan.file(file("glb"), export::glb::write(&g.model, &stem)),
                "stl" => plan.file(file("stl"), export::stl::write(&g.model, &stem)),
                "svg" if i == 0 => plan.file(
                    out.join(format!("{stem}.svg")),
                    export::svg::write(&g.footprint).into_bytes(),
                ),
                // The drawing is there, and the report comes last.
                _ => {}
            }
        }
        let model = (job.supplied.as_ref()).map(|placed| report_supplied(plan, placed));
        // One size of it is made, so it is written and told once.
        let analysis = job.analysis.as_ref().filter(|_| i == 0).map(|analysis| {
            let (model, solids) = match analysis {
                Detailed::Given(placed) => return report_supplied(plan, placed),
                Detailed::Made(model, solids) => (model, solids),
            };
            if let ModelSource::Embedded { name, data } = &model.source {
                if formats.contains(&"step") {
                    plan.file(out.join(name), data.clone());
                }
                plan.lines
                    .push(format!("{name}: {} solids for analysis", solids.len()));
            }
            serde_json::json!({ "solids": solids })
        });
        if json {
            report.push(serde_json::json!({
                "supplied_model": model,
                "analysis_model": analysis,
                "pick": pick,
                "name": g.footprint.name,
                "ipc_name": g.package.ipc_name,
                "body": { "x": g.package.body.x, "y": g.package.body.y, "z0": g.package.body.z0, "z1": g.package.body.z1 },
                "lands": g.footprint.lands.iter().map(|l| serde_json::json!({
                    "number": l.number, "at": l.center, "size": l.size, "drill": l.drill,
                    "slot": l.slot.map(|s| serde_json::json!({ "length": s.length, "rotation": s.rotation })) })).collect::<Vec<_>>(),
                "holes": g.footprint.holes,
                "markings": g.model.markings.iter().map(|m| serde_json::json!({
                    "name": m.name, "template": m.template, "text": m.text, "parameters": m.parameters,
                    "face": m.face, "at": m.at, "height": m.height, "rotation": m.rotation })).collect::<Vec<_>>(),
                "solids": g.model.solids.iter().map(|s| &s.name).collect::<Vec<_>>(),
                "values": g.values,
                "notes": g.notes.iter().map(|n| &n.message).collect::<Vec<_>>(),
            }));
        }
        plan.lines.push(format!(
            "{} ({pick}): {} pads, {} solids",
            g.footprint.name,
            g.footprint.lands.len(),
            if job.supplied.is_some() {
                0
            } else {
                g.model.solids.len()
            }
        ));
    }
    if json {
        let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        plan.file(out.join(format!("{stem}.json")), text.into_bytes());
    }
    Ok(())
}

fn read_spec(path: &Path) -> Result<Spec, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Windows programs put a byte order mark in front.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let spec = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        Spec::from_json(text)
    } else {
        Spec::from_toml(text)
    };
    spec.map_err(|e| format!("{}: {e}", path.display()))
}

/// Puts the files of a KiCad library into `dir`, and says what they do not hold.
fn kicad_library(plan: &mut Plan, files: Files, dir: &Path) {
    let mut height_left_out = false;
    for left in &files.diagnostics {
        if left.code == library::MODEL_CONVERTED {
            plan.lines.push(left.message.clone());
            continue;
        }
        // Nearly every footprint has a height, so it is said once for all of them.
        if left.code == HEIGHT && std::mem::replace(&mut height_left_out, true) {
            continue;
        }
        let file = left.file.as_deref().map(Path::new);
        let name = file.and_then(Path::file_stem).unwrap_or_default();
        let name = name.to_string_lossy();
        warn(&format!("fptool: KiCad: {name}: {}", left.message));
    }
    for (path, contents) in files.entries {
        let path = dir.join(path);
        if path.extension().is_some_and(|e| e == "kicad_mod") {
            plan.lines
                .push(format!("KiCad library: {}", path.display()));
        }
        plan.file(path, contents);
    }
}

/// Puts the files of an Altium library of so many footprints into `dir`, and says what they do not
/// hold.
fn altium_library(plan: &mut Plan, files: Files, dir: &Path, footprints: usize) {
    for d in files.diagnostics {
        if d.code == library::MODEL_CONVERTED {
            plan.lines.push(d.message);
        } else {
            warn(&format!("fptool: Altium: {}", d.message));
        }
    }
    for (path, contents) in files.entries {
        let path = dir.join(path);
        if path.extension().is_some_and(|e| e == "PcbLib") {
            plan.lines.push(format!(
                "Altium library: {} ({footprints} footprints)",
                path.display()
            ));
        }
        plan.file(path, contents);
    }
}
