//! `fptool`: generates footprints and 3D models from package specs.
//!
//! ```text
//! fptool list
//! fptool generate <spec.toml|spec.json> [options]
//! fptool generate --jedec MS-012-AA [options]
//! fptool find NAME [--out spec.toml]
//! fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE]
//! fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]
//! ```
//!
//! `find` lists the packages that a name such as `SOIC-8` or `QFN50P500X500X90-33N` can mean, with
//! the origin of every dimension, and writes the first one as a spec.
//!
//! `parts` lists the parts of the 3D model with their colors, places and pads, for the `colors`
//! of a spec's `[model]`.
//!
//! Several spec files and `--jedec` ids can be given at once; the libraries then hold all of
//! their footprints.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ecad_model::board::{Board, Model3d, ModelFormat, ModelSource};
use footprint_tools::export::{self, safe_name};
use footprint_tools::footprint::Footprint;
use footprint_tools::ipc::{Density, Heels};
use footprint_tools::lookup::{self, Origin};
use footprint_tools::spec::{Corners, MarkingDirection, Naming, SuppliedModel, Vias};
use footprint_tools::supplied::{Fit, ModelFile};
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with, jedec};

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  fptool list\n  fptool find NAME [--out FILE]\n  fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE]\n  fptool generate <spec.toml|spec.json> | --jedec ID [--out DIR] [--pick min|nom|max|all] [--format step,wrl,glb,stl,svg,json] [--set KEY=VALUE]... [--kicad DIR] [--embed] [--altium DIR] [--model FILE] [--lib NAME] [--density A|B|C|all] [--heels goals|equation] [--naming ipc|kicad] [--pads rounded|square] [--exposed-pads rounded|square] [--paste rounded|square] [--exposed-pin1-corner yes|no] [--silk-pin1-corner yes|no] [--markings along|across] [--vias package|always|never] [--via-drill MM] [--via-diameter MM]"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("list") => {
            for o in jedec::all() {
                println!("{:<26} {:<34} {}", o.id, o.standard, o.description);
            }
            ExitCode::SUCCESS
        }
        Some("find") => match run_find(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        Some("generate") => match run_generate(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        Some("parts") => match run_parts(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        Some("extract") => match run_extract(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        _ => usage(),
    }
}

/// Lists the packages a name can mean, and writes the first one as a spec.
fn run_find(args: &[String]) -> Result<(), String> {
    let (name, out) = match args {
        [name] => (name, None),
        [name, option, out] if option == "--out" => (name, Some(out)),
        _ => return Err("give one name, and --out FILE for a spec".to_owned()),
    };
    let found = lookup::find(name).map_err(|e| e.to_string())?;
    for c in &found {
        let standard = c.standard.as_deref().unwrap_or("not built in");
        println!("{} ({standard}): {}", c.name, c.description);
        for (symbol, row) in &c.spec.dims.0 {
            let origin = match c.origins.get(symbol) {
                Some(Origin::Name) => "name",
                Some(Origin::Standard) => "standard",
                _ => "assumed",
            };
            println!("  {symbol:<3} {:<24} {origin}", row.to_string());
        }
        for note in &c.notes {
            println!("  {note}");
        }
    }
    if let Some(out) = out {
        let text = found[0].spec.to_toml().map_err(|e| e.to_string())?;
        std::fs::write(out, text).map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(())
}

/// Lists the parts of a spec's 3D model, to colour them.
fn run_parts(args: &[String]) -> Result<(), String> {
    let mut spec = None;
    let mut model = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--jedec" => {
                let id = it.next().ok_or("--jedec needs an ID")?;
                let own = Spec {
                    jedec: Some(id.clone()),
                    ..Spec::default()
                };
                spec = Some((own, PathBuf::new()));
            }
            "--model" => model = Some(it.next().ok_or("--model needs a file")?.clone()),
            path if !path.starts_with("--") => {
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
    println!(
        "{:<20} {:<8} {:<10} {:<28} {:<28} name",
        "id", "color", "pads", "from (mm)", "to (mm)"
    );
    for p in parts {
        let color = p.color.map_or("none".to_owned(), |c| {
            let [r, g, b] = [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            format!("#{r:02x}{g:02x}{b:02x}")
        });
        let point = |v: [f64; 3]| format!("{:.2}, {:.2}, {:.2}", v[0], v[1], v[2]);
        println!(
            "{:<20} {color:<8} {:<10} {:<28} {:<28} {}",
            p.id,
            p.pads.join(","),
            point(p.min),
            point(p.max),
            p.name
        );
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
                        .and_then(|p| p.parse::<u32>().ok())
                        .ok_or("--page needs a number")?,
                );
            }
            "--dump" => dump = true,
            p if !p.starts_with("--") => input = Some(PathBuf::from(p)),
            other => return Err(format!("unknown option {other}")),
        }
    }
    let input = input.ok_or("give a PDF or text file")?;
    let bytes = std::fs::read(&input).map_err(|e| format!("{}: {e}", input.display()))?;
    let mut pages = if bytes.starts_with(b"%PDF") {
        footprint_tools::pdf::pages(bytes).map_err(|e| e.to_string())?
    } else {
        vec![footprint_tools::table::Page::from_text(
            1,
            &String::from_utf8_lossy(&bytes),
        )]
    };
    if let Some(n) = page_only {
        pages.retain(|p| p.number == n);
    }
    let say = |line: String| {
        if out.is_some() {
            println!("{line}");
        } else {
            eprintln!("{line}");
        }
    };
    if dump {
        for p in &pages {
            say(format!("--- page {}\n{}", p.number, p.text()));
        }
    }
    let document = input
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (spec, notes) = footprint_tools::drawing::draft(&pages, &document)?;
    say(spec.description.clone());
    // The rows a table gave, to compare with the datasheet; a drawing gives none.
    if spec.pins.extra.is_empty()
        && let Some(found) = footprint_tools::table::extract(&pages)
    {
        say(format!(
            "page {}: {} rows ({:?}), family {:?}, pins {:?}",
            found.page,
            found.rows.len(),
            found.unit,
            found.family_hint,
            found.pins_hint
        ));
        for r in &found.rows {
            say(format!(
                "  {:<4} {:<28} <- {}",
                r.symbol,
                r.dim.to_string(),
                r.text
            ));
        }
    }
    for n in &notes {
        say(format!("note: {n}"));
    }
    let mut text = String::new();
    for n in &notes {
        let _ = writeln!(text, "# CHECK: {n}");
    }
    text.push_str(&spec.to_toml().map_err(|e| e.to_string())?);
    match &out {
        Some(p) => {
            std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display()))?;
            println!("draft spec: {}", p.display());
        }
        None => print!("{text}"),
    }
    Ok(())
}

/// What `generate` writes for every pick, or once for the drawing and the report.
const FORMATS: [&str; 6] = ["step", "wrl", "glb", "stl", "svg", "json"];

fn run_generate(args: &[String]) -> Result<(), String> {
    // Each spec with its file, which a model it names is relative to.
    let mut specs: Vec<(Spec, PathBuf)> = Vec::new();
    let mut model: Option<PathBuf> = None;
    let mut out = PathBuf::from(".");
    let mut picks = Pick::ALL.to_vec();
    let mut formats: Vec<String> = FORMATS.map(String::from).to_vec();
    let mut values = BTreeMap::new();
    let mut kicad: Option<PathBuf> = None;
    let mut altium: Option<PathBuf> = None;
    let mut lib = "footprint-tools".to_owned();
    let mut embed = false;
    let mut settings = Settings::default();
    let mut densities = vec![Density::B];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut next = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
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
            "--embed" => embed = true,
            "--model" => model = Some(PathBuf::from(next()?)),
            "--lib" => lib = next()?,
            "--naming" => {
                settings.naming = match next()?.as_str() {
                    "ipc" => Naming::Ipc,
                    "kicad" => Naming::Kicad,
                    v => return Err(format!("--naming takes ipc or kicad, not {v:?}")),
                };
            }
            "--heels" => {
                settings.heels = match next()?.as_str() {
                    "goals" => Heels::Goals,
                    "equation" => Heels::Equation,
                    v => return Err(format!("--heels takes goals or equation, not {v:?}")),
                };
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
                settings.vias = match next()?.as_str() {
                    "package" => Vias::Package,
                    "always" => Vias::Always,
                    "never" => Vias::Never,
                    v => return Err(format!("--vias takes package, always or never, not {v:?}")),
                };
            }
            "--via-drill" => settings.via_drill = Some(millimetres(a, &next()?)?),
            "--via-diameter" => settings.via_diameter = Some(millimetres(a, &next()?)?),
            "--markings" => {
                settings.markings = match next()?.as_str() {
                    "along" => MarkingDirection::Along,
                    "across" => MarkingDirection::Across,
                    v => return Err(format!("--markings takes along or across, not {v:?}")),
                };
            }
            "--exposed-pin1-corner" => settings.exposed_pin1_corner = yes_no(a, &next()?)?,
            "--silk-pin1-corner" => settings.silk_pin1_corner = yes_no(a, &next()?)?,
            "--format" => {
                formats = next()?
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .collect();
                if let Some(f) = formats.iter().find(|f| !FORMATS.contains(&f.as_str())) {
                    return Err(format!("--format takes {}, not {f:?}", FORMATS.join(",")));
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
    if let Some(model) = model {
        let [(spec, path)] = &mut specs[..] else {
            return Err("--model goes with one spec".to_owned());
        };
        // Relative to where the command runs, not to the spec.
        path.clear();
        spec.model.get_or_insert_default().file = model.to_string_lossy().into_owned();
    }
    let mut supplied: Vec<Option<Supplied>> = (specs.iter())
        .map(|(spec, path)| {
            let model = spec.model.as_ref().filter(|m| !m.file.is_empty());
            model.map(|m| Supplied::read(m, path))
        })
        .map(Option::transpose)
        .collect::<Result<_, _>>()?;
    // The library holds a model of every pick, the output folder of those asked for.
    let made = if kicad.is_some() || altium.is_some() {
        &Pick::ALL[..]
    } else {
        &picks
    };
    // Everything is made before the first file is written, so that a mistake leaves none behind.
    let mut jobs = Vec::new();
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
            let job = Job::new(spec, &values, &settings, supplied.as_mut(), made)?;
            if let Some(name) = job.made.first().map(|m| &m.g.footprint.name)
                && !names.insert(safe_name(name).to_lowercase())
            {
                return Err(format!(
                    "two footprints are called {name} and would share their files: give one of \
                     the specs another `name`"
                ));
            }
            jobs.push(job);
        }
    }
    // Different specs can share a supplied model, including across densities.
    // Check the final bytes after decompression and colouring, before any writes.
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
    create_dir(&out)?;
    let mut boards = Vec::new();
    for job in &jobs {
        write_outputs(job, &out, &picks, &formats)?;
        if let Some(dir) = &kicad {
            write_kicad(job, dir, &lib, embed)?;
        }
        if let Some(dir) = &altium {
            boards.push(altium_board(job, dir, &lib)?);
        }
    }
    if let Some(dir) = &altium {
        write_altium(&boards, dir, &lib)?;
    }
    Ok(())
}

/// One footprint to write: its picks, each made once for every file they go into.
struct Job {
    made: Vec<Made>,
    supplied: Option<Placed>,
}

/// One pick of a spec.
struct Made {
    g: Generated,
    /// Its STEP file in a library, written when first asked for.
    step: OnceCell<Arc<[u8]>>,
}

impl Job {
    fn new(
        spec: &Spec,
        values: &BTreeMap<String, String>,
        settings: &Settings,
        supplied: Option<&mut Supplied>,
        picks: &[Pick],
    ) -> Result<Self, String> {
        // A supplied model is one size, and its file is there already.
        let picks = if supplied.is_some() {
            &[Pick::Nom]
        } else {
            picks
        };
        let made: Vec<Made> = picks
            .iter()
            .map(|pick| {
                Ok(Made {
                    g: generate_with(spec, *pick, values, settings).map_err(|e| e.to_string())?,
                    step: OnceCell::new(),
                })
            })
            .collect::<Result<_, String>>()?;
        let supplied = match (supplied, made.first()) {
            (Some(s), Some(m)) => Some(s.place(&m.g.footprint)?),
            _ => None,
        };
        Ok(Self { made, supplied })
    }
}

impl Made {
    /// The end of a library model's file name: none for the nominal one.
    fn suffix(&self) -> String {
        match self.g.pick {
            Pick::Nom => String::new(),
            pick => format!("_{}", pick.name()),
        }
    }

    fn step(&self) -> Arc<[u8]> {
        let write = || {
            let name = format!("{}{}", self.g.footprint.name, self.suffix());
            step(&self.g, name).into_bytes().into()
        };
        self.step.get_or_init(write).clone()
    }

    /// Writes the STEP file into a library's model folder and gives the name of the file.
    fn write_step(&self, shapes: &Path) -> Result<String, String> {
        let file = format!(
            "{}{}.step",
            safe_name(&self.g.footprint.name),
            self.suffix()
        );
        write(&shapes.join(&file), &self.step())?;
        Ok(file)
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

/// A generated or supplied STEP file, inside the board it goes with.
fn embedded(name: String, data: Arc<[u8]>) -> Model3d {
    Model3d {
        source: ModelSource::Embedded { name, data },
        format: ModelFormat::Step,
        ..Model3d::from_path("x.step")
    }
}

/// A 3D model file given with a spec.
struct Supplied {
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
}

/// Says where a supplied model goes.
fn report_supplied(placed: &Placed) -> serde_json::Value {
    let Placed {
        given, model, fit, ..
    } = placed;
    let offset = [model.offset.x, model.offset.y, model.offset.z]
        .map(ecad_model::geometry::to_mm)
        .map(|v| (v * 1e4).round() / 1e4);
    println!(
        "{given}: turned {:?} degrees, moved {offset:?} mm",
        model.rotation
    );
    if let Some(f) = fit {
        println!(
            "{} contacts and pegs in place, at most {:.3} mm off centre",
            f.matched, f.error
        );
        if f.alternatives > 0 {
            println!(
                "check pin 1: the model also fits turned {} other way(s)",
                f.alternatives
            );
        }
    }
    serde_json::json!({
        "file": given, "rotation": model.rotation, "offset": offset,
        "matched": fit.map(|f| f.matched), "error": fit.map(|f| f.error),
        "alternatives": fit.map(|f| f.alternatives) })
}

fn corners(option: &str, v: &str) -> Result<Corners, String> {
    match v {
        "rounded" => Ok(Corners::Rounded),
        "square" => Ok(Corners::Square),
        _ => Err(format!("{option} takes rounded or square, not {v:?}")),
    }
}

fn millimetres(option: &str, v: &str) -> Result<f64, String> {
    v.parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0)
        .ok_or_else(|| format!("{option} takes a size in millimetres, not {v:?}"))
}

fn yes_no(option: &str, v: &str) -> Result<bool, String> {
    match v {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("{option} takes yes or no, not {v:?}")),
    }
}

/// Writes the model and footprint files of one spec into `out`.
fn write_outputs(job: &Job, out: &Path, picks: &[Pick], formats: &[String]) -> Result<(), String> {
    let mut report = Vec::new();
    // The footprint and its name are the same for every pick.
    let Some(stem) = job.made.first().map(|m| safe_name(&m.g.footprint.name)) else {
        return Ok(());
    };
    for n in job.made.first().into_iter().flat_map(|m| &m.g.notes) {
        eprintln!("fptool: {stem}: note: {n}");
    }
    let wanted = |m: &&Made| job.supplied.is_some() || picks.contains(&m.g.pick);
    for (i, Made { g, .. }) in job.made.iter().filter(wanted).enumerate() {
        let pick = g.pick.name();
        let file = |ext: &str| out.join(format!("{stem}_{pick}.{ext}"));
        for f in formats {
            match f.as_str() {
                "step" | "wrl" | "glb" | "stl" if job.supplied.is_some() => {}
                "step" => {
                    let name = format!("{}_{pick}", g.footprint.name);
                    write(&file("step"), step(g, name).as_bytes())?;
                }
                "wrl" => write(&file("wrl"), export::wrl::write(&g.model).as_bytes())?,
                "glb" => write(&file("glb"), &export::glb::write(&g.model, &stem))?,
                "stl" => write(&file("stl"), &export::stl::write(&g.model, &stem))?,
                "svg" if i == 0 => write(
                    &out.join(format!("{stem}.svg")),
                    export::svg::write(&g.footprint).as_bytes(),
                )?,
                // The drawing is written, and the report comes last.
                _ => {}
            }
        }
        let model = job.supplied.as_ref().map(report_supplied);
        report.push(serde_json::json!({
            "supplied_model": model,
            "pick": pick,
            "name": g.footprint.name,
            "ipc_name": g.package.ipc_name,
            "body": { "x": g.package.body.x, "y": g.package.body.y, "z0": g.package.body.z0, "z1": g.package.body.z1 },
            "lands": g.footprint.lands.iter().map(|l| serde_json::json!({
                "number": l.number, "at": l.center, "size": l.size, "drill": l.drill })).collect::<Vec<_>>(),
            "holes": g.footprint.holes,
            "markings": g.model.markings.iter().map(|m| serde_json::json!({
                "name": m.name, "template": m.template, "text": m.text, "parameters": m.parameters,
                "at": m.at, "height": m.height, "rotation": m.rotation })).collect::<Vec<_>>(),
            "solids": g.model.solids.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            "values": g.values,
            "notes": g.notes,
        }));
        println!(
            "{} ({pick}): {} pads, {} solids",
            g.footprint.name,
            g.footprint.lands.len(),
            if job.supplied.is_some() {
                0
            } else {
                g.model.solids.len()
            }
        );
    }
    if formats.iter().any(|f| f == "json") {
        let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        write(&out.join(format!("{stem}.json")), text.as_bytes())?;
    }
    Ok(())
}

fn read_spec(path: &Path) -> Result<Spec, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        Spec::from_json(&text)
    } else {
        Spec::from_toml(&text)
    };
    spec.map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the footprint to `DIR/LIB.pretty` and the min, nominal and max STEP and VRML models
/// to `DIR/LIB.3dshapes`; the footprint points at the nominal STEP.
fn write_kicad(job: &Job, dir: &Path, lib: &str, embed: bool) -> Result<(), String> {
    let pretty = dir.join(format!("{lib}.pretty"));
    let shapes = dir.join(format!("{lib}.3dshapes"));
    create_dir(&pretty)?;
    create_dir(&shapes)?;
    let write_footprint =
        |footprint: &Footprint, model: Model3d, file: &str| -> Result<(), String> {
            let board = footprint_tools::ecad::to_board(footprint, vec![model]);
            let options = kicad_tools::write::FootprintOptions {
                tags: Vec::new(),
                model_paths: vec![format!("${{KIPRJMOD}}/{lib}.3dshapes/{file}")],
                embed_models: embed,
            };
            let text =
                kicad_tools::write::footprint(&board, &options).map_err(|e| e.to_string())?;
            let p = pretty.join(format!("{}.kicad_mod", safe_name(&footprint.name)));
            write(&p, text.as_bytes())?;
            println!("KiCad library: {}", p.display());
            Ok(())
        };
    for made in &job.made {
        let g = &made.g;
        if let Some(own) = &job.supplied {
            write(&shapes.join(&own.file), &own.data)?;
            write_footprint(&g.footprint, own.model.clone(), &own.file)?;
            continue;
        }
        let file = made.write_step(&shapes)?;
        let wrl = shapes.join(&file).with_extension("wrl");
        write(&wrl, export::wrl::write(&g.model).as_bytes())?;
        if g.pick == Pick::Nom {
            let data = if embed { made.step() } else { Arc::default() };
            write_footprint(&g.footprint, embedded(file.clone(), data), &file)?;
        }
    }
    Ok(())
}

/// The footprint with its nominal STEP model for an Altium library, after writing the min,
/// nominal and max STEP files to `DIR/LIB.3dshapes`.
fn altium_board(job: &Job, dir: &Path, lib: &str) -> Result<Board, String> {
    let shapes = dir.join(format!("{lib}.3dshapes"));
    create_dir(&shapes)?;
    if let (Some(own), Some(made)) = (&job.supplied, job.made.first()) {
        if own.model.format != ModelFormat::Step {
            return Err(format!(
                "{}: an Altium library takes STEP models only",
                own.given
            ));
        }
        let models = vec![own.model.clone()];
        return Ok(footprint_tools::ecad::to_board(&made.g.footprint, models));
    }
    let mut board = None;
    for made in &job.made {
        let file = made.write_step(&shapes)?;
        if made.g.pick == Pick::Nom {
            let model = embedded(file, made.step());
            board = Some(footprint_tools::ecad::to_board(
                &made.g.footprint,
                vec![model],
            ));
        }
    }
    board.ok_or_else(|| "no nominal model was made".to_owned())
}

/// Writes the footprints into `DIR/LIB.PcbLib`.
fn write_altium(boards: &[Board], dir: &Path, lib: &str) -> Result<(), String> {
    let file = format!("{lib}.PcbLib");
    let p = dir.join(&file);
    let written = altium_tools::write::pcblib(
        boards,
        &altium_tools::write::LibraryOptions { file_name: file },
    );
    for d in &written.diagnostics {
        eprintln!("fptool: Altium: {}", d.message);
    }
    write(&p, &written.bytes)?;
    println!(
        "Altium library: {} ({} footprints)",
        p.display(),
        boards.len()
    );
    Ok(())
}
