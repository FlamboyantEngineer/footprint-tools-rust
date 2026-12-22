//! `fptool`: generates footprints and 3D models from package specs.
//!
//! ```text
//! fptool list
//! fptool generate <spec.toml|spec.json> [options]
//! fptool generate --jedec MS-012-AA [options]
//! fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE]
//! fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]
//! ```
//!
//! `parts` lists the parts of the 3D model with their colors, places and pads, for the `colors`
//! of a spec's `[model]`.
//!
//! Several spec files and `--jedec` ids can be given at once; the libraries then hold all of
//! their footprints.
//!

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ecad_model::board::{Model3d, ModelFormat, ModelSource};
use footprint_tools::export::{self, safe_name};
use footprint_tools::footprint::Footprint;
use footprint_tools::ipc::{Density, Heels};
use footprint_tools::spec::{Corners, MarkingDirection, Naming, SuppliedModel, Vias};
use footprint_tools::{Pick, Settings, Spec, generate_with, jedec};

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  fptool list\n  fptool parts <spec.toml|spec.json> | --jedec ID [--model FILE]\n  fptool generate <spec.toml|spec.json> | --jedec ID [--out DIR] [--pick min|nom|max|all] [--format step,wrl,glb,stl,svg,json] [--set KEY=VALUE]... [--kicad DIR] [--embed] [--altium DIR] [--model FILE] [--lib NAME] [--density A|B|C|all] [--heels goals|equation] [--naming ipc|kicad] [--pads rounded|square] [--exposed-pads rounded|square] [--paste rounded|square] [--exposed-pin1-corner yes|no] [--silk-pin1-corner yes|no] [--markings along|across] [--vias package|always|never] [--via-drill MM] [--via-diameter MM]"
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
            let (model, ..) = Supplied::read(m, &path)?.place(&g.footprint)?;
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

/// Finds the dimension table in a datasheet and writes a draft spec.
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
    if dump {
        for p in &pages {
            println!("--- page {}\n{}", p.number, p.text());
        }
    }
    let document = input
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (spec, notes) = footprint_tools::drawing::draft(&pages, &document)?;
    println!("{}", spec.description);
    // The rows a table gave, to compare with the datasheet; a drawing gives none.
    if spec.pins.extra.is_empty()
        && let Some(found) = footprint_tools::table::extract(&pages)
    {
        println!(
            "page {}: {} rows ({:?}), family {:?}, pins {:?}",
            found.page,
            found.rows.len(),
            found.unit,
            found.family_hint,
            found.pins_hint
        );
        for r in &found.rows {
            println!("  {:<4} {:<28} <- {}", r.symbol, r.dim.to_string(), r.text);
        }
    }
    for n in &notes {
        println!("note: {n}");
    }
    let mut text = String::new();
    for n in &notes {
        let _ = writeln!(text, "# CHECK: {n}");
    }
    text.push_str(&spec.to_toml().map_err(|e| e.to_string())?);
    match out {
        Some(p) => {
            std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
            println!("draft spec: {}", p.display());
        }
        None => print!("{text}"),
    }
    Ok(())
}

fn run_generate(args: &[String]) -> Result<(), String> {
    // Each spec with its file, which a model it names is relative to.
    let mut specs: Vec<(Spec, PathBuf)> = Vec::new();
    let mut model: Option<PathBuf> = None;
    let mut out = PathBuf::from(".");
    let mut picks = Pick::ALL.to_vec();
    let mut formats: Vec<String> = ["step", "wrl", "glb", "stl", "svg", "json"]
        .map(String::from)
        .to_vec();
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
    let supplied: Vec<Option<Supplied>> = (specs.iter())
        .map(|(spec, path)| {
            let model = spec.model.as_ref().filter(|m| !m.file.is_empty());
            model.map(|m| Supplied::read(m, path))
        })
        .map(Option::transpose)
        .collect::<Result<_, _>>()?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    // One footprint per density level, or one alone where the level makes no difference.
    let mut jobs: Vec<Job> = Vec::new();
    for ((spec, _), supplied) in specs.iter().zip(&supplied) {
        let fixed = spec.lands_are_drawn() || spec.footprint.ipc.density.is_some();
        for density in densities
            .iter()
            .take(if fixed { 1 } else { densities.len() })
        {
            let settings = Settings {
                density: *density,
                ..settings
            };
            jobs.push(Job {
                spec,
                settings,
                supplied: supplied.as_ref(),
            });
        }
    }
    for job in &jobs {
        write_outputs(job, &values, &out, &picks, &formats)?;
        if let Some(dir) = &kicad {
            write_kicad(job, &values, dir, &lib, embed)?;
        }
    }
    if let Some(dir) = &altium {
        write_altium(&jobs, &values, dir, &lib)?;
    }
    Ok(())
}

/// One footprint to write.
struct Job<'a> {
    spec: &'a Spec,
    settings: Settings,
    supplied: Option<&'a Supplied>,
}

/// A 3D model file given with a spec.
struct Supplied {
    spec: SuppliedModel,
    bytes: Vec<u8>,
}

impl Supplied {
    fn read(spec: &SuppliedModel, beside: &Path) -> Result<Self, String> {
        let path = beside.with_file_name(&spec.file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self {
            spec: spec.clone(),
            bytes,
        })
    }

    /// The model placed on a footprint, with its file name and contents.
    fn place(&self, footprint: &Footprint) -> Result<(Model3d, String, Vec<u8>), String> {
        let (model, _) = footprint_tools::supplied::place(&self.spec, &self.bytes, footprint)
            .map_err(|e| e.to_string())?;
        let ModelSource::Embedded { name, data } = &model.source else {
            return Err(format!("{} is not embedded", self.spec.file));
        };
        let (name, data) = (name.clone(), data.to_vec());
        Ok((model, name, data))
    }

    /// Says where the model goes.
    fn report(&self, footprint: &Footprint) -> Result<serde_json::Value, String> {
        let (model, fit) = footprint_tools::supplied::place(&self.spec, &self.bytes, footprint)
            .map_err(|e| e.to_string())?;
        let offset = [model.offset.x, model.offset.y, model.offset.z]
            .map(ecad_model::geometry::to_mm)
            .map(|v| (v * 1e4).round() / 1e4);
        println!(
            "{}: turned {:?} degrees, moved {offset:?} mm",
            self.spec.file, model.rotation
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
        Ok(serde_json::json!({
            "file": self.spec.file, "rotation": model.rotation, "offset": offset,
            "matched": fit.map(|f| f.matched), "error": fit.map(|f| f.error),
            "alternatives": fit.map(|f| f.alternatives) }))
    }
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
fn write_outputs(
    job: &Job,
    values: &BTreeMap<String, String>,
    out: &Path,
    picks: &[Pick],
    formats: &[String],
) -> Result<(), String> {
    let Job { spec, settings, .. } = job;
    let mut report = Vec::new();
    // A supplied model is one size, and its file is there already.
    let picks = if job.supplied.is_some() {
        &[Pick::Nom]
    } else {
        picks
    };
    for (i, pick) in picks.iter().enumerate() {
        let g = generate_with(spec, *pick, values, settings).map_err(|e| e.to_string())?;
        let stem = safe_name(&g.footprint.name);
        let file = |ext: &str| out.join(format!("{stem}_{}.{ext}", pick.name()));
        let write = |p: PathBuf, bytes: &[u8]| {
            std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))
        };
        for f in formats {
            match f.as_str() {
                "step" | "wrl" | "glb" | "stl" if job.supplied.is_some() => {}
                "step" => {
                    let info = export::step::StepInfo {
                        name: format!("{}_{}", g.footprint.name, pick.name()),
                        description: g.footprint.description.clone(),
                        timestamp: String::new(),
                    };
                    write(
                        file("step"),
                        export::step::write(&g.model, &info).as_bytes(),
                    )?;
                }
                "wrl" => write(file("wrl"), export::wrl::write(&g.model).as_bytes())?,
                "glb" => write(file("glb"), &export::glb::write(&g.model, &stem))?,
                "stl" => write(file("stl"), &export::stl::write(&g.model, &stem))?,
                "svg" if i == 0 => write(
                    out.join(format!("{stem}.svg")),
                    export::svg::write(&g.footprint).as_bytes(),
                )?,
                "svg" | "json" => {}
                other => return Err(format!("unknown format {other:?}")),
            }
        }
        let model = job.supplied.map(|s| s.report(&g.footprint)).transpose()?;
        report.push(serde_json::json!({
            "supplied_model": model,
            "pick": pick.name(),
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
        }));
        println!(
            "{} ({}): {} pads, {} solids",
            g.footprint.name,
            pick.name(),
            g.footprint.lands.len(),
            if job.supplied.is_some() {
                0
            } else {
                g.model.solids.len()
            }
        );
    }
    if formats.iter().any(|f| f == "json") {
        let stem = generate_with(spec, Pick::Nom, values, settings)
            .map(|g| safe_name(&g.footprint.name))
            .map_err(|e| e.to_string())?;
        let p = out.join(format!("{stem}.json"));
        std::fs::write(
            &p,
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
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
fn write_kicad(
    job: &Job,
    values: &BTreeMap<String, String>,
    dir: &Path,
    lib: &str,
    embed: bool,
) -> Result<(), String> {
    let pretty = dir.join(format!("{lib}.pretty"));
    let shapes = dir.join(format!("{lib}.3dshapes"));
    for d in [&pretty, &shapes] {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let Job { spec, settings, .. } = job;
    let write_footprint = |footprint: &Footprint, model: Model3d, file: &str| {
        let board = footprint_tools::ecad::to_board(footprint, vec![model]);
        let options = kicad_tools::write::FootprintOptions {
            tags: Vec::new(),
            model_paths: vec![format!("${{KIPRJMOD}}/{lib}.3dshapes/{file}")],
            embed_models: embed,
        };
        let text = kicad_tools::write::footprint(&board, &options).map_err(|e| e.to_string())?;
        let p = pretty.join(format!("{}.kicad_mod", safe_name(&footprint.name)));
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("KiCad library: {}", p.display());
        Ok(())
    };
    if let Some(supplied) = job.supplied {
        let g = generate_with(spec, Pick::Nom, values, settings).map_err(|e| e.to_string())?;
        let (model, file, bytes) = supplied.place(&g.footprint)?;
        let p = shapes.join(&file);
        std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
        return write_footprint(&g.footprint, model, &file);
    }
    for pick in Pick::ALL {
        let g = generate_with(spec, pick, values, settings).map_err(|e| e.to_string())?;
        let name = safe_name(&g.footprint.name);
        let suffix = if pick == Pick::Nom {
            String::new()
        } else {
            format!("_{}", pick.name())
        };
        let info = export::step::StepInfo {
            name: format!("{}{suffix}", g.footprint.name),
            description: g.footprint.description.clone(),
            timestamp: String::new(),
        };
        let step = shapes.join(format!("{name}{suffix}.step"));
        std::fs::write(&step, export::step::write(&g.model, &info)).map_err(|e| e.to_string())?;
        let wrl = shapes.join(format!("{name}{suffix}.wrl"));
        std::fs::write(&wrl, export::wrl::write(&g.model)).map_err(|e| e.to_string())?;
        if pick == Pick::Nom {
            let data = if embed {
                export::step::write(&g.model, &info).into_bytes()
            } else {
                Vec::new()
            };
            let model = Model3d {
                source: ModelSource::Embedded {
                    name: format!("{name}.step"),
                    data: data.into(),
                },
                format: ModelFormat::Step,
                ..Model3d::from_path("x.step")
            };
            write_footprint(&g.footprint, model, &format!("{name}.step"))?;
        }
    }
    Ok(())
}

/// Writes every spec's footprint into `DIR/LIB.PcbLib` with its nominal STEP model embedded,
/// and the min, nominal and max STEP files to `DIR/LIB.3dshapes`.
fn write_altium(
    jobs: &[Job],
    values: &BTreeMap<String, String>,
    dir: &Path,
    lib: &str,
) -> Result<(), String> {
    let shapes = dir.join(format!("{lib}.3dshapes"));
    std::fs::create_dir_all(&shapes).map_err(|e| format!("{}: {e}", shapes.display()))?;
    let mut boards = Vec::new();
    for job in jobs {
        let Job { spec, settings, .. } = job;
        if let Some(supplied) = job.supplied {
            let g = generate_with(spec, Pick::Nom, values, settings).map_err(|e| e.to_string())?;
            let (model, ..) = supplied.place(&g.footprint)?;
            if model.format != ModelFormat::Step {
                return Err(format!(
                    "{}: an Altium library takes STEP models only",
                    supplied.spec.file
                ));
            }
            boards.push(footprint_tools::ecad::to_board(&g.footprint, vec![model]));
            continue;
        }
        for pick in Pick::ALL {
            let g = generate_with(spec, pick, values, settings).map_err(|e| e.to_string())?;
            let name = safe_name(&g.footprint.name);
            let suffix = if pick == Pick::Nom {
                String::new()
            } else {
                format!("_{}", pick.name())
            };
            let info = export::step::StepInfo {
                name: format!("{}{suffix}", g.footprint.name),
                description: g.footprint.description.clone(),
                timestamp: String::new(),
            };
            let step = export::step::write(&g.model, &info);
            let p = shapes.join(format!("{name}{suffix}.step"));
            std::fs::write(&p, &step).map_err(|e| format!("{}: {e}", p.display()))?;
            if pick == Pick::Nom {
                let model = Model3d {
                    source: ModelSource::Embedded {
                        name: format!("{name}.step"),
                        data: std::sync::Arc::from(step.into_bytes()),
                    },
                    format: ModelFormat::Step,
                    ..Model3d::from_path("x.step")
                };
                boards.push(footprint_tools::ecad::to_board(&g.footprint, vec![model]));
            }
        }
    }
    let file = format!("{lib}.PcbLib");
    let written = altium_tools::write::pcblib(
        &boards,
        &altium_tools::write::LibraryOptions {
            file_name: file.clone(),
        },
    );
    for d in &written.diagnostics {
        eprintln!("fptool: Altium: {}", d.message);
    }
    let p = dir.join(&file);
    std::fs::write(&p, &written.bytes).map_err(|e| format!("{}: {e}", p.display()))?;
    println!(
        "Altium library: {} ({} footprints)",
        p.display(),
        boards.len()
    );
    Ok(())
}
