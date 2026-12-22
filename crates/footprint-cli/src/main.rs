//! `fptool`: generates footprints and 3D models from package specs.
//!
//! ```text
//! fptool list
//! fptool generate <spec.toml|spec.json> [options]
//! fptool generate --jedec MS-012-AA [options]
//! fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]
//! fptool symbol <symbol.toml|symbol.json>... [--kicad LIB.kicad_sym] [--altium LIB.SchLib]
//!              [--replace]
//!   --out DIR          output directory (default: .)
//!   --pick P           min, nom, max or all (default: all)
//!   --format LIST      step,wrl,glb,stl,svg,json (default: all of them)
//!   --set KEY=VALUE    marking parameter, repeatable (date_code=2451)
//!   --kicad DIR        also write a KiCad library: DIR/LIB.pretty and DIR/LIB.3dshapes
//!   --embed            put the nominal model inside the KiCad footprint instead of linking it
//!   --altium DIR       also write an Altium library: DIR/LIB.PcbLib with the nominal model
//!                      embedded, min/nom/max STEP files in DIR/LIB.3dshapes
//!   --lib NAME         library name (default: footprint-tools)
//!   --density D        IPC-7352 density level: A (most material), B (nominal, default), C (least)
//!                      or all, for a footprint of each
//!   --naming N         footprint names: ipc (default) or kicad
//!   --pads C           lead pad corners: rounded (default) or square
//!   --exposed-pads C   exposed pad corners: rounded (default) or square
//!   --paste C          solder paste opening corners: rounded (default) or square
//!   --exposed-pin1-corner yes|no   angled pin 1 corner on the exposed pad (default: no)
//!   --silk-pin1-corner yes|no      angled pin 1 corner on the silkscreen (default: yes)
//!   --markings D       markings on two-row packages: along the pin rows (default) or across
//!   --vias V           exposed pad vias: package (those in the spec, default), always or never
//!   --via-drill MM     via drill diameter
//!   --via-diameter MM  via pad diameter
//! ```
//!
//! Several spec files and `--jedec` ids can be given at once; the libraries then hold all of
//! their footprints.
//!
//! `symbol` draws schematic symbols and adds them to the named libraries, which are created
//! when they do not exist; `--replace` overwrites symbols of the same name.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use footprint_tools::export::{self, safe_name};
use footprint_tools::ipc::Density;
use footprint_tools::spec::{Corners, MarkingDirection, Naming, Vias};
use footprint_tools::symbol::{self, SymbolSpec};
use footprint_tools::{Pick, Settings, Spec, generate_with, jedec};

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  fptool list\n  fptool generate <spec.toml|spec.json> | --jedec ID [--out DIR] [--pick min|nom|max|all] [--format step,wrl,glb,stl,svg,json] [--set KEY=VALUE]... [--kicad DIR] [--embed] [--altium DIR] [--lib NAME] [--density A|B|C|all] [--naming ipc|kicad] [--pads rounded|square] [--exposed-pads rounded|square] [--paste rounded|square] [--exposed-pin1-corner yes|no] [--silk-pin1-corner yes|no] [--markings along|across] [--vias package|always|never] [--via-drill MM] [--via-diameter MM]\n  fptool symbol <symbol.toml|symbol.json>... [--kicad LIB.kicad_sym] [--altium LIB.SchLib] [--replace]"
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
        Some("extract") => match run_extract(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        Some("symbol") => match run_symbol(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("fptool: {e}");
                ExitCode::FAILURE
            }
        },
        _ => usage(),
    }
}

/// Draws symbols and adds them to a KiCad and an Altium library.
fn run_symbol(args: &[String]) -> Result<(), String> {
    let mut specs = Vec::new();
    let (mut kicad, mut altium) = (None, None);
    let mut replace = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--kicad" => kicad = Some(PathBuf::from(it.next().ok_or("--kicad needs a file")?)),
            "--altium" => altium = Some(PathBuf::from(it.next().ok_or("--altium needs a file")?)),
            "--replace" => replace = true,
            p if !p.starts_with("--") => specs.push(PathBuf::from(p)),
            other => return Err(format!("unknown option {other}")),
        }
    }
    if specs.is_empty() || kicad.is_none() && altium.is_none() {
        return Err("give a symbol file and a library to add it to".into());
    }
    for path in specs {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let spec = if path.extension().is_some_and(|e| e == "json") {
            SymbolSpec::from_json(&text)
        } else {
            SymbolSpec::from_toml(&text)
        };
        let drawn = spec
            .and_then(|s| symbol::build(&s))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for w in &drawn.warnings {
            eprintln!("fptool: {}: {w}", path.display());
        }
        let name = &drawn.symbol.lib_id;
        if let Some(lib) = &kicad {
            let old = existing(lib)?;
            let old = old.map(String::from_utf8).transpose();
            let old = old.map_err(|e| format!("{}: {e}", lib.display()))?;
            let new = kicad_tools::library::put_symbol(old.as_deref(), &drawn.symbol, replace);
            save(lib, new.map_err(|e| e.to_string())?.as_bytes())?;
            println!("{name} added to {}", lib.display());
        }
        if let Some(lib) = &altium {
            use altium_tools::write;
            let written = match existing(lib)? {
                Some(old) => write::add_symbol(&old, &drawn.symbol, replace)
                    .map_err(|e| format!("{}: {e}", lib.display()))?,
                None => write::schlib(
                    std::slice::from_ref(&drawn.symbol),
                    &write::SymbolLibraryOptions::default(),
                ),
            };
            for d in &written.diagnostics {
                eprintln!("fptool: Altium: {}", d.message);
            }
            save(lib, &written.bytes)?;
            println!("{name} added to {}", lib.display());
        }
    }
    Ok(())
}

/// The file's bytes, or `None` when there is no such file.
fn existing(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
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
    text.push_str(&spec.to_toml());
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
    let mut specs: Vec<Spec> = Vec::new();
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
                specs.push(Spec {
                    jedec: Some(next()?),
                    ..Spec::default()
                });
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
            "--lib" => lib = next()?,
            "--naming" => {
                settings.naming = match next()?.as_str() {
                    "ipc" => Naming::Ipc,
                    "kicad" => Naming::Kicad,
                    v => return Err(format!("--naming takes ipc or kicad, not {v:?}")),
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
            path if !path.starts_with("--") => specs.push(read_spec(Path::new(path))?),
            other => return Err(format!("unknown option {other}")),
        }
    }
    if specs.is_empty() {
        return Err("give a spec file or --jedec ID".to_owned());
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    // One footprint per density level, or one alone where the level makes no difference.
    let mut jobs: Vec<(&Spec, Settings)> = Vec::new();
    for spec in &specs {
        let fixed = spec.lands_are_drawn() || spec.footprint.ipc.density.is_some();
        for density in densities
            .iter()
            .take(if fixed { 1 } else { densities.len() })
        {
            let settings = Settings {
                density: *density,
                ..settings
            };
            jobs.push((spec, settings));
        }
    }
    for (spec, settings) in &jobs {
        write_outputs(spec, &values, settings, &out, &picks, &formats)?;
        if let Some(dir) = &kicad {
            write_kicad(spec, &values, settings, dir, &lib, embed)?;
        }
    }
    if let Some(dir) = &altium {
        write_altium(&jobs, &values, dir, &lib)?;
    }
    Ok(())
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
    spec: &Spec,
    values: &BTreeMap<String, String>,
    settings: &Settings,
    out: &Path,
    picks: &[Pick],
    formats: &[String],
) -> Result<(), String> {
    let mut report = Vec::new();
    for (i, pick) in picks.iter().enumerate() {
        let g = generate_with(spec, *pick, values, settings).map_err(|e| e.to_string())?;
        let stem = safe_name(&g.footprint.name);
        let file = |ext: &str| out.join(format!("{stem}_{}.{ext}", pick.name()));
        let write = |p: PathBuf, bytes: &[u8]| {
            std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))
        };
        for f in formats {
            match f.as_str() {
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
        report.push(serde_json::json!({
            "pick": pick.name(),
            "name": g.footprint.name,
            "ipc_name": g.package.ipc_name,
            "body": { "x": g.package.body.x, "y": g.package.body.y, "z0": g.package.body.z0, "z1": g.package.body.z1 },
            "lands": g.footprint.lands.iter().map(|l| serde_json::json!({
                "number": l.number, "at": l.center, "size": l.size, "drill": l.drill })).collect::<Vec<_>>(),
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
            g.model.solids.len()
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
    spec: &Spec,
    values: &BTreeMap<String, String>,
    settings: &Settings,
    dir: &Path,
    lib: &str,
    embed: bool,
) -> Result<(), String> {
    let pretty = dir.join(format!("{lib}.pretty"));
    let shapes = dir.join(format!("{lib}.3dshapes"));
    for d in [&pretty, &shapes] {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let mut name = String::new();
    for pick in Pick::ALL {
        let g = generate_with(spec, pick, values, settings).map_err(|e| e.to_string())?;
        name = safe_name(&g.footprint.name);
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
            let board = footprint_tools::ecad::library_board(&g);
            let options = kicad_tools::write::FootprintOptions {
                tags: Vec::new(),
                model_paths: vec![format!("${{KIPRJMOD}}/{lib}.3dshapes/{name}.step")],
                embed_models: embed,
            };
            let text =
                kicad_tools::write::footprint(&board, &options).map_err(|e| e.to_string())?;
            let p = pretty.join(format!("{name}.kicad_mod"));
            std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    println!("KiCad library: {}/{name}.kicad_mod", pretty.display());
    Ok(())
}

/// Writes every spec's footprint into `DIR/LIB.PcbLib` with its nominal STEP model embedded,
/// and the min, nominal and max STEP files to `DIR/LIB.3dshapes`.
fn write_altium(
    jobs: &[(&Spec, Settings)],
    values: &BTreeMap<String, String>,
    dir: &Path,
    lib: &str,
) -> Result<(), String> {
    let shapes = dir.join(format!("{lib}.3dshapes"));
    std::fs::create_dir_all(&shapes).map_err(|e| format!("{}: {e}", shapes.display()))?;
    let mut boards = Vec::new();
    for (spec, settings) in jobs {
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
                boards.push(footprint_tools::ecad::library_board(&g));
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
