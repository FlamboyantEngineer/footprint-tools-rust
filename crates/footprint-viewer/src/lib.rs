//! The footprint-tools previewer: a package spec, its footprint in 2D and its 3D model side by
//! side, regenerated as the spec, the dimension pick or a marking value changes.
//!
//! The 2D view is `ecad-egui`'s board canvas (GPU layers) and the 3D view its OpenGL / WebGL 2
//! scene, so footprints look exactly as they will in the PCB viewers. Specs come from the
//! built-in examples, the JEDEC outline table, the spec editor, or a dropped file: a `.toml` or
//! `.json` spec, a datasheet PDF whose dimension table becomes a draft
//! spec, or a supplied 3D model, which takes the place of the generated one.

#![cfg_attr(
    not(test),
    warn(
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::unwrap_in_result,
        clippy::unwrap_used
    )
)]

mod lab;
mod params;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use ecad_draw::LayerKind;
use ecad_draw::board::{BoardOptions, board_drawing};
use ecad_egui::{DrawingView, Highlight, Projection, Scene3dData, Scene3dView};
use ecad_model::board::{Model3d, ModelFormat, ModelSource};
use ecad_model::geometry::to_mm;
use eframe::egui;
use footprint_tools::footprint::Footprint;
use footprint_tools::ipc::{Density, Heels};
use footprint_tools::spec::{Corners, MarkingDirection, Naming, SuppliedModel, Vias};
use footprint_tools::supplied::ModelFile;
use footprint_tools::{Pick, Settings, Spec, export, generate_with, jedec};
use pcb_scene3d::loaders::{LoadedModel, ModelLoader, load_bytes};

/// Example specs shipped with the repository.
pub const EXAMPLES: &[(&str, &str)] = &[
    (
        "TI VMA0023A, LQFN-CLIP",
        include_str!("../../../examples/specs/ti-vma0023a.toml"),
    ),
    (
        "QFN-32, odd pinout",
        include_str!("../../../examples/specs/qfn-odd.toml"),
    ),
    (
        "Power SO-8, fused drain",
        include_str!("../../../examples/specs/power-so8-fused.toml"),
    ),
    (
        "BGA 12x12, depopulated",
        include_str!("../../../examples/specs/bga-depop.toml"),
    ),
    (
        "SOT-223, by hand",
        include_str!("../../../examples/specs/sot223.toml"),
    ),
    (
        "Resistor 1206",
        "jedec = \"1206\"\n\n[values]\nresistance = \"4.7k\"\ntolerance = \"1\"\n",
    ),
    (
        "Capacitor 0603",
        include_str!("../../../examples/specs/cap-0603.toml"),
    ),
    (
        "SOIC-8, marked",
        "jedec = \"MS-012-AA\"\n\n[values]\npart = \"AB1234\"\ndate_code = \"2451\"\nlot = \"A7K\"\n\n[[markings]]\nname = \"part\"\ntext = \"{part}\"\n[[markings]]\nname = \"date_code\"\ntext = \"{date_code} {lot}\"\n",
    ),
    (
        "DPAK, custom pads",
        include_str!("../../../examples/specs/dpak-custom.toml"),
    ),
    (
        "Molex 43045-0612, header",
        include_str!("../../../examples/specs/molex-43045-0612.toml"),
    ),
];

/// What the previewer opens with.
const FIRST: &str = "0603";

/// A file with its name, and its bytes or why it could not be read.
type Opened = (String, Result<Vec<u8>, String>);

/// Files read in the background.
type Inbox = Arc<std::sync::Mutex<Vec<Opened>>>;

/// Whether a file is a 3D model that the generated one can be replaced with, by its name.
fn is_model(name: &str) -> bool {
    !matches!(
        ModelFormat::from_path(name),
        ModelFormat::Unknown | ModelFormat::Gltf | ModelFormat::Obj
    )
}

/// How long typing has to pause before the footprint is made again, seconds.
const PAUSE: f64 = 0.2;

/// Reads the model of the one component, and keeps the last one read: a supplied STEP file takes
/// seconds, and [`ModelFile`] gives the same allocation while it stays the same.
#[derive(Default)]
struct LastModel(Option<(Arc<[u8]>, LoadedModel)>);

impl ModelLoader for LastModel {
    fn load(&mut self, model: &Model3d) -> Option<LoadedModel> {
        let ModelSource::Embedded { data, .. } = &model.source else {
            return None;
        };
        if let Some((last, read)) = &self.0
            && Arc::ptr_eq(last, data)
        {
            return Some(read.clone());
        }
        let read = load_bytes(data, model.format)?;
        self.0 = Some((data.clone(), read.clone()));
        Some(read)
    }
}

/// What the last generation produced.
struct Shown {
    name: String,
    ipc_name: String,
    pads: usize,
    body: [f64; 3],
}

/// The list of packages.
struct List {
    shown: bool,
    /// Every outline instead of one package of each kind.
    outlines: bool,
    /// Only the packages with these words.
    filter: String,
    /// The package opened from it.
    open: Option<String>,
    /// Bring the open one into view.
    follow: bool,
    /// The outlines with their descriptions.
    all: Vec<(String, String)>,
}

/// A package of the list: its title, what it opens, and what more to say about it.
struct Item<'a> {
    title: &'a str,
    what: &'a str,
    hint: &'a str,
}

impl List {
    fn new() -> Self {
        Self {
            shown: true,
            outlines: false,
            filter: String::new(),
            open: None,
            follow: false,
            all: (jedec::all().into_iter())
                .map(|o| (o.id, o.description))
                .collect(),
        }
    }

    /// The packages to show, by group.
    fn items(&self) -> Vec<(&str, Vec<Item<'_>>)> {
        let words: Vec<String> = (self.filter.split_whitespace())
            .map(str::to_lowercase)
            .collect();
        let wanted = |group: &str, i: &Item| {
            let text = format!("{group} {} {} {}", i.title, i.what, i.hint).to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        let mut groups: Vec<(&str, Vec<Item>)> = Vec::new();
        if self.outlines {
            let all = self.all.iter().map(|(id, about)| Item {
                title: id,
                what: id,
                hint: about,
            });
            groups.push(("JEDEC and EIA outlines", all.collect()));
        } else {
            for (group, entries) in lab::KINDS {
                let all = entries.iter().map(|(title, what)| Item {
                    title,
                    what,
                    hint: if what.contains('=') { "" } else { what },
                });
                groups.push((group, all.collect()));
            }
            let examples = EXAMPLES.iter().map(|(title, _)| Item {
                title,
                what: title,
                hint: "",
            });
            groups.push(("Examples", examples.collect()));
        }
        for (group, items) in &mut groups {
            items.retain(|i| wanted(group, i));
        }
        groups.retain(|(_, items)| !items.is_empty());
        groups
    }

    /// The package `by` places from the open one, or the first.
    fn step(&self, by: isize) -> Option<String> {
        let groups = self.items();
        let all: Vec<&str> = (groups.iter())
            .flat_map(|(_, items)| items.iter().map(|i| i.what))
            .collect();
        let now = all.iter().position(|w| Some(*w) == self.open.as_deref());
        let next = match now {
            Some(i) => i.checked_add_signed(by)?,
            None => 0,
        };
        all.get(next).map(|w| (*w).to_owned())
    }
}

/// The previewer.
pub struct ViewerApp {
    source: String,
    spec_text: String,
    pick: Pick,
    settings: Settings,
    /// Values of the marking parameters, as shown to edit.
    values: BTreeMap<String, String>,
    /// Those the user changed in their fields; they win over the spec's.
    edited: BTreeMap<String, String>,
    /// Why the density level setting has no effect on the spec shown.
    fixed_lands: Option<&'static str>,
    status: Result<Shown, String>,
    notes: Vec<String>,
    /// What the generator says about the footprint shown.
    made_notes: Vec<String>,
    /// A supplied 3D model shown instead of the generated one, and its name.
    supplied: Option<(String, ModelFile)>,
    /// How the supplied model was placed.
    placed: String,
    model: LastModel,
    view2d: Option<DrawingView>,
    view3d: Option<Scene3dView>,
    dirty: bool,
    /// The package name being typed, and why the last one is none.
    wanted: String,
    not_found: Option<String>,
    /// When the last key was typed into the spec or a value, until the footprint follows.
    typed: Option<f64>,
    /// Fit the views to the next footprint: another one was chosen.
    refit: bool,
    /// Layers over the 2D view that start hidden: kind, label, shown.
    extra_layers: [(LayerKind, &'static str, bool); 4],
    show_editor: bool,
    list: List,
    params: params::Params,
    /// Files read in the background (dropped files on the web).
    inbox: Inbox,
}

impl ViewerApp {
    /// A previewer showing the first example, or the spec named by `initial` (an example title
    /// or a JEDEC outline id).
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<&str>) -> Self {
        rusty_theme::install(&cc.egui_ctx, rusty_theme::Flavor::default());
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        Self::open(initial)
    }

    fn open(initial: Option<&str>) -> Self {
        let mut app = Self {
            source: String::new(),
            spec_text: String::new(),
            pick: Pick::Nom,
            settings: Settings::default(),
            values: BTreeMap::new(),
            edited: BTreeMap::new(),
            fixed_lands: None,
            status: Err(String::new()),
            notes: Vec::new(),
            made_notes: Vec::new(),
            supplied: None,
            placed: String::new(),
            model: LastModel::default(),
            view2d: None,
            view3d: None,
            dirty: true,
            wanted: String::new(),
            not_found: None,
            typed: None,
            refit: true,
            extra_layers: [
                (LayerKind::SolderMask, "Solder mask", false),
                (LayerKind::SolderPaste, "Solder paste", false),
                (LayerKind::Fabrication, "Fabrication", false),
                (LayerKind::Courtyard, "Courtyard", true),
            ],
            show_editor: false,
            list: List::new(),
            params: params::Params::default(),
            inbox: Arc::default(),
        };
        let initial = initial.unwrap_or(FIRST);
        if !app.open_listed(initial) {
            app.open_listed(FIRST);
            initial.clone_into(&mut app.wanted);
            app.look_up();
        }
        app
    }

    /// Opens an example by its title, a package by its name or a spec in TOML, and says whether
    /// it could.
    fn open_listed(&mut self, what: &str) -> bool {
        let example = EXAMPLES.iter().find(|(t, _)| *t == what);
        let spec = match example {
            Some((title, text)) => Ok(((*title).to_owned(), (*text).to_owned())),
            None => lab::spec(what),
        };
        match spec {
            Ok((name, text)) => {
                self.load(&name, text);
                self.list.open = Some(what.to_owned());
                self.list.follow = true;
                self.not_found = None;
                true
            }
            Err(e) => {
                self.not_found = Some(e.to_string());
                false
            }
        }
    }

    /// Opens the package of the name in the name field, or says why there is none.
    fn look_up(&mut self) {
        let name = self.wanted.trim().to_owned();
        self.not_found = None;
        if !name.is_empty() {
            self.open_listed(&name);
        }
    }

    fn load(&mut self, source: &str, text: String) {
        source.clone_into(&mut self.source);
        self.spec_text = text;
        self.values.clear();
        self.edited.clear();
        self.notes.clear();
        self.supplied = None;
        self.list.open = None;
        self.refit = true;
        self.dirty = true;
    }

    fn regenerate(&mut self) {
        self.dirty = false;
        self.typed = None;
        self.made_notes.clear();
        let mut spec = match Spec::from_toml(&self.spec_text) {
            Ok(s) => s,
            Err(e) => {
                self.params.follow(None, self.refit);
                self.status = Err(e.to_string());
                return;
            }
        };
        self.params.follow(Some(&spec), self.refit);
        self.fixed_lands = if spec.lands_are_drawn() {
            Some("As drawn")
        } else {
            spec.footprint.ipc.density.map(|d| match d {
                Density::A => "A, set by the spec",
                Density::B => "B, set by the spec",
                Density::C => "C, set by the spec",
            })
        };
        let mut values = spec.values.clone();
        values.extend(self.edited.clone());
        // A dropped model takes the spec's colours, whether or not the spec names it.
        if let (Some(own), Some((name, _))) = (&mut spec.model, &self.supplied) {
            own.file.clone_from(name);
        }
        let g = match generate_with(&spec, self.pick, &self.edited, &self.settings) {
            Ok(g) => g,
            Err(e) => {
                // Every field stays, to correct the one that is wrong.
                self.values.extend(values);
                self.status = Err(e.to_string());
                return;
            }
        };
        // Values the generator filled in, to edit like the spec's own.
        for key in ["resistance", "tolerance"] {
            if let Some(v) = g.values.get(key) {
                values.entry(key.into()).or_insert_with(|| v.clone());
            }
        }
        self.values = values;
        self.made_notes.clone_from(&g.notes);
        self.placed.clear();
        let supplied = match self.place_supplied(&spec, &g.footprint) {
            Ok(m) => m,
            Err(e) => {
                self.status = Err(e);
                return;
            }
        };
        let model = supplied.unwrap_or_else(|| Model3d {
            source: ModelSource::Embedded {
                name: "model.wrl".to_owned(),
                data: Arc::from(export::wrl::write(&g.model).into_bytes()),
            },
            format: ModelFormat::Wrl,
            ..Model3d::from_path("model.wrl")
        });
        let board = footprint_tools::ecad::preview_board(&g.footprint, vec![model], 1.0);
        let drawing = Arc::new(board_drawing(&board, &BoardOptions::default()));
        if let Some(v) = &mut self.view2d {
            v.set_drawing(drawing);
        } else {
            let mut v = DrawingView::new(drawing);
            v.set_gpu(true);
            // The generator puts the footprint's origin at the board's.
            v.origin = Some([0.0, 0.0]);
            self.view2d = Some(v);
        }
        let scene = pcb_scene3d::build_scene(&board, &pcb_scene3d::SceneOptions::default());
        let data = Arc::new(Scene3dData::from_scene(&scene, &board, &mut self.model));
        if let Some(v) = &mut self.view3d {
            v.set_data(data);
        } else {
            let mut v = Scene3dView::new(data);
            isometric(&mut v);
            self.view3d = Some(v);
        }
        if std::mem::take(&mut self.refit) {
            if let Some(v) = &mut self.view2d {
                v.fit();
            }
            if let Some(v) = &mut self.view3d {
                isometric(v);
                v.fit();
            }
        }
        let color = |name: &str| {
            let mut all = g.model.solids.iter();
            all.find(|s| s.name == name)
                .map_or([128; 3], |s| params::bytes(s.color))
        };
        self.params.made = [color("body"), color(&first_lead(&g))];
        let b = &g.package.body;
        self.status = Ok(Shown {
            name: g.footprint.name.clone(),
            ipc_name: g.package.ipc_name.clone(),
            pads: g.footprint.lands.len(),
            body: [b.x, b.y, b.z1 - b.z0],
        });
    }

    /// The supplied model on the footprint; `None` without one.
    fn place_supplied(
        &mut self,
        spec: &Spec,
        footprint: &Footprint,
    ) -> Result<Option<Model3d>, String> {
        let Some((name, file)) = &mut self.supplied else {
            if let Some(m) = spec.model.as_ref().filter(|m| !m.file.is_empty()) {
                self.placed = format!("Drop {} here to see it on the footprint.", m.file);
            }
            return Ok(None);
        };
        let at = SuppliedModel {
            file: name.clone(),
            ..spec.model.clone().unwrap_or_default()
        };
        let (model, fit) = file
            .place(&at, footprint)
            .map_err(|e| format!("{name}: {e}"))?;
        let [rx, ry, rz] = model.rotation;
        let [x, y, z] = [model.offset.x, model.offset.y, model.offset.z].map(to_mm);
        self.placed =
            format!("{name}\nTurned {rx}, {ry}, {rz} degrees\nMoved {x:.3}, {y:.3}, {z:.3} mm");
        if let Some(f) = fit {
            let _ = write!(
                self.placed,
                "\n{} contacts and pegs in place, at most {:.2} mm off",
                f.matched, f.error
            );
            if f.alternatives > 0 {
                self.placed += "\nCheck pin 1: it also fits turned another way";
            }
        }
        Ok(Some(model))
    }

    fn dropped(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        let files = files.into_iter().map(|f| {
            let name = f.path().file_name();
            let name = name.map(|n| n.to_string_lossy().into_owned());
            (name.unwrap_or_default(), f)
        });
        #[cfg(not(target_arch = "wasm32"))]
        self.open_files(files.map(|(name, f)| (name, f.bytes())).collect());
        #[cfg(target_arch = "wasm32")]
        if files.len() > 0 {
            // Browsers read dropped files asynchronously. Those of one drop arrive together.
            let inbox = self.inbox.clone();
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let mut read: Vec<Opened> = Vec::new();
                for (name, f) in files {
                    let bytes = f.bytes_async().await;
                    read.push((name, bytes));
                }
                inbox
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .extend(read);
                ctx.request_repaint();
            });
        }
        let arrived = std::mem::take(
            &mut *self
                .inbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        self.open_files(arrived);
    }

    /// Opens a spec, a datasheet, or a 3D model for the footprint shown. Any other file leaves
    /// everything as it is and gives a message.
    pub fn open_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        self.open_files(vec![(name.to_owned(), Ok(bytes))]);
    }

    /// Opens files that came together. A spec takes the model shown away, so models come last.
    fn open_files(&mut self, mut files: Vec<Opened>) {
        files.sort_by_key(|(name, _)| is_model(name));
        let mut refused = Vec::new();
        for (name, bytes) in files {
            if let Err(e) = bytes.and_then(|b| self.open_file(&name, b)) {
                refused.push(format!("{name}: {e}"));
            }
        }
        if refused.is_empty() {
            return;
        }
        if self.dirty {
            // The footprint is about to be made and to set the status.
            self.notes.append(&mut refused);
        } else {
            self.status = Err(refused.join("\n"));
        }
    }

    fn open_file(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        if is_model(name) {
            self.supplied = Some((name.to_owned(), ModelFile::new(name, &bytes)));
            self.refit = true;
            self.dirty = true;
            return Ok(());
        }
        if bytes.starts_with(b"%PDF") {
            let pages = footprint_tools::pdf::pages(bytes).map_err(|e| e.to_string())?;
            let (spec, notes) = footprint_tools::drawing::draft(&pages, name)?;
            let text = spec.to_toml().map_err(|e| e.to_string())?;
            self.load(name, text);
            self.notes = notes;
            self.show_editor = true;
            return Ok(());
        }
        let end = std::path::Path::new(name).extension().unwrap_or_default();
        let json = end.eq_ignore_ascii_case("json");
        if !json && !end.eq_ignore_ascii_case("toml") {
            return Err("not a TOML or JSON spec, a PDF or a STEP, VRML or STL model".to_owned());
        }
        let text = String::from_utf8(bytes).map_err(|_| "the text is not UTF-8")?;
        // Windows programs put a byte order mark in front.
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let text = if json {
            let spec = Spec::from_json(text).and_then(|s| s.to_toml());
            spec.map_err(|e| e.to_string())?
        } else {
            text.to_owned()
        };
        self.load(name, text);
        Ok(())
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let before = self.settings;
        let s = &mut self.settings;
        egui::Grid::new("settings").num_columns(2).show(ui, |ui| {
            ui.label("Density level");
            ui.horizontal(|ui| {
                // A drawing's lands, or a level the spec asks for, do not follow the setting.
                if let Some(why) = self.fixed_lands {
                    ui.label(why);
                    return;
                }
                for d in Density::ALL {
                    let tip = format!("IPC-7352 level {d:?}: {} material", d.name());
                    ui.selectable_value(&mut s.density, d, format!("{d:?} {}", d.name()))
                        .on_hover_text(tip);
                }
            });
            ui.end_row();
            ui.label("Pad inner edges");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut s.heels, Heels::Goals, "Heel goals")
                    .on_hover_text(
                        "Pads reach past the inner end of every contact by IPC-7352's goal",
                    );
                ui.selectable_value(&mut s.heels, Heels::Equation, "Equation 3-6")
                    .on_hover_text("Shorter pads, exactly by the equation IPC-7352 gives");
            });
            ui.end_row();
            ui.label("Names");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut s.naming, Naming::Ipc, "IPC");
                ui.selectable_value(&mut s.naming, Naming::Kicad, "KiCad");
            });
            ui.end_row();
            for (label, corners) in [
                ("Pads", &mut s.pads),
                ("Exposed pads", &mut s.exposed_pads),
                ("Solder paste", &mut s.paste),
            ] {
                ui.label(label);
                ui.horizontal(|ui| {
                    ui.selectable_value(corners, Corners::Rounded, "Rounded");
                    ui.selectable_value(corners, Corners::Square, "Square");
                });
                ui.end_row();
            }
            ui.label("Markings");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut s.markings, MarkingDirection::Along, "Along");
                ui.selectable_value(&mut s.markings, MarkingDirection::Across, "Across");
            });
            ui.end_row();
            ui.label("Exposed pad vias");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut s.vias, Vias::Package, "As drawn");
                ui.selectable_value(&mut s.vias, Vias::Always, "Always");
                ui.selectable_value(&mut s.vias, Vias::Never, "None");
            });
            ui.end_row();
            if s.vias != Vias::Never {
                ui.label("Via size");
                ui.horizontal(|ui| {
                    let mut own = s.via_drill.is_some();
                    if ui.checkbox(&mut own, "Custom").changed() {
                        (s.via_drill, s.via_diameter) = if own {
                            (Some(0.3), Some(0.6))
                        } else {
                            (None, None)
                        };
                    }
                    if let (Some(drill), Some(diameter)) = (&mut s.via_drill, &mut s.via_diameter) {
                        let size = |v: &mut f64, least: f64, tip: &str, ui: &mut egui::Ui| {
                            ui.add(
                                egui::DragValue::new(v)
                                    .speed(0.01)
                                    .range(least..=3.0)
                                    .fixed_decimals(2),
                            )
                            .on_hover_text(tip);
                        };
                        size(drill, 0.05, "Drill diameter, mm", ui);
                        ui.label("in");
                        size(diameter, *drill + 0.05, "Pad diameter, mm", ui);
                    }
                });
                ui.end_row();
            }
            ui.label("Angled pin 1 corner");
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.silk_pin1_corner, "Silkscreen");
                ui.checkbox(&mut s.exposed_pin1_corner, "Exposed pad");
            });
            ui.end_row();
        });
        self.dirty |= self.settings != before;
    }

    /// The packages to choose from.
    fn list_panel(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        ui.add(
            egui::TextEdit::singleline(&mut self.list.filter)
                .hint_text("Filter the list")
                .desired_width(f32::INFINITY),
        );
        let outlines = self.list.outlines;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.list.outlines, false, "Every type");
            ui.selectable_value(&mut self.list.outlines, true, "Every outline");
        });
        // An outline can be in both lists.
        self.list.follow |= self.list.outlines != outlines;
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let key = |k| !typing && ui.input(|i| i.key_pressed(k));
        let (up, down) = (key(egui::Key::ArrowUp), key(egui::Key::ArrowDown));
        ui.horizontal(|ui| {
            for (label, by, pressed) in [("Previous", -1, up), ("Next", 1, down)] {
                let hint = "Also with the up and down arrow keys";
                if ui.button(label).on_hover_text(hint).clicked() || pressed {
                    chosen = self.list.step(by);
                }
            }
        });
        ui.add_space(4.0);
        let follow = std::mem::take(&mut self.list.follow);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let groups = self.list.items();
                if groups.is_empty() {
                    ui.weak("Nothing in the list has these words.");
                }
                for (group, items) in groups {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(group).strong());
                    for item in items {
                        let open = self.list.open.as_deref() == Some(item.what);
                        let mut row = ui.selectable_label(open, item.title);
                        if !item.hint.is_empty() {
                            row = row.on_hover_text(item.hint);
                        }
                        if open && follow {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            row.surrender_focus();
                            chosen = Some(item.what.to_owned());
                        }
                    }
                }
            });
        if let Some(what) = chosen {
            self.open_listed(&what);
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Package");
            ui.toggle_value(&mut self.list.shown, "List");
            let open = self.list.open.clone();
            let reset = ui.add_enabled(open.is_some(), egui::Button::new("Reset"));
            if let Some(what) = open
                && reset
                    .on_hover_text("Back to the usual values and settings")
                    .clicked()
            {
                self.settings = Settings::default();
                self.pick = Pick::Nom;
                self.open_listed(&what);
            }
        });
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.wanted)
                .hint_text("IPC, JEDEC or KiCad name, then Enter")
                .desired_width(f32::INFINITY),
        );
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.look_up();
        }
        if let Some(why) = &self.not_found {
            ui.colored_label(ui.visuals().error_fg_color, why);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("3D model");
            for pick in Pick::ALL {
                if ui
                    .selectable_label(self.pick == pick, pick.name())
                    .clicked()
                    && self.pick != pick
                {
                    self.pick = pick;
                    self.dirty = true;
                }
            }
        });
        ui.add_space(6.0);
        match &self.status {
            Ok(s) => {
                ui.label(egui::RichText::new(&s.name).strong());
                if s.ipc_name != s.name {
                    ui.label(&s.ipc_name);
                }
                ui.label(format!(
                    "{} pads, body {:.2} x {:.2} x {:.2} mm",
                    s.pads, s.body[0], s.body[1], s.body[2]
                ));
            }
            Err(e) if !e.is_empty() => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Err(_) => {}
        }
        for n in self.notes.iter().chain(&self.made_notes) {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Check: {n}"));
        }
        ui.add_space(6.0);
        if let Some(spec) = self.params.show(ui) {
            match spec.to_toml() {
                Ok(text) => {
                    self.spec_text = text;
                    self.typed = Some(ui.input(|i| i.time));
                }
                Err(e) => self.status = Err(e.to_string()),
            }
        }
        if !self.values.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Values").strong());
            egui::Grid::new("values").num_columns(2).show(ui, |ui| {
                for (k, v) in &mut self.values {
                    ui.label(k.as_str());
                    if ui.text_edit_singleline(v).changed() {
                        self.edited.insert(k.clone(), v.clone());
                        self.typed = Some(ui.input(|i| i.time));
                    }
                    ui.end_row();
                }
            });
        }
        ui.add_space(6.0);
        egui::CollapsingHeader::new("Settings")
            .default_open(true)
            .show(ui, |ui| self.settings_panel(ui));
        if !self.placed.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Supplied 3D model").strong());
            ui.label(&self.placed);
        }
        if self.supplied.is_some() && ui.button("Use the generated model").clicked() {
            self.supplied = None;
            self.dirty = true;
        }
        ui.add_space(6.0);
        ui.checkbox(&mut self.show_editor, "Edit spec");
        ui.label(
            egui::RichText::new(
                "Drop a spec (.toml, .json), a datasheet PDF, or a 3D model for this footprint \
                 (.step, .wrl, .stl) here.",
            )
            .small()
            .weak(),
        );
    }
}

/// The name of the solid of the first lead.
fn first_lead(g: &footprint_tools::Generated) -> String {
    let names = g.model.solids.iter().map(|s| &s.name);
    let mut leads = names.filter(|n| n.starts_with("pin_"));
    leads.next().cloned().unwrap_or_default()
}

/// Turns the camera to the isometric direction, where the three axes look equally long in a
/// parallel view.
fn isometric(v: &mut Scene3dView) {
    v.camera.yaw = -45.0;
    v.camera.pitch = 35.264;
}

impl eframe::App for ViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.dropped(&ctx);
        let left = (self.typed).map(|t| t + PAUSE - ctx.input(|i| i.time));
        if self.dirty || left.is_some_and(|s| s <= 0.0) {
            self.regenerate();
        } else if let Some(s) = left {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(s));
        }
        if self.list.shown {
            egui::Panel::left("list")
                .resizable(true)
                .default_size(230.0)
                .show(ui, |ui| self.list_panel(ui));
        }
        egui::Panel::left("side")
            .resizable(true)
            .default_size(400.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side_panel(ui));
            });
        if self.show_editor {
            egui::Panel::bottom("editor")
                .resizable(true)
                .default_size(240.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let edit = egui::TextEdit::multiline(&mut self.spec_text)
                            .code_editor()
                            .desired_width(f32::INFINITY);
                        if ui.add(edit).changed() {
                            self.typed = Some(ui.input(|i| i.time));
                        }
                    });
                });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let half = rect.width() / 2.0;
            let left = egui::Rect::from_min_size(rect.min, egui::vec2(half - 2.0, rect.height()));
            let right =
                egui::Rect::from_min_max(egui::pos2(rect.min.x + half + 2.0, rect.min.y), rect.max);
            if let Some(v) = &mut self.view2d {
                for (kind, _, shown) in &self.extra_layers {
                    let layers = v.drawing().layers.iter().filter(|l| l.kind == *kind);
                    let keys: Vec<String> = layers.map(|l| l.key.clone()).collect();
                    v.visible.extend(keys.into_iter().map(|k| (k, *shown)));
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
                    v.show(ui, &Highlight::default(), &[]);
                });
                let corner = egui::Rect::from_min_max(left.min + egui::vec2(10.0, 8.0), left.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                    ui.horizontal(|ui| {
                        for (_, label, shown) in &mut self.extra_layers {
                            ui.checkbox(shown, *label);
                        }
                    });
                });
            }
            if let Some(v) = &mut self.view3d {
                ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                    v.show(ui, &BTreeSet::new());
                });
                // Over the view's corner; added after it, so they take the clicks.
                let corner = egui::Rect::from_min_max(right.min + egui::vec2(10.0, 8.0), right.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut v.show_board, "PCB")
                            .on_hover_text("Laminate, solder mask, paste and silkscreen");
                        ui.checkbox(&mut v.show_copper, "Footprint")
                            .on_hover_text("Pads and plated holes");
                        ui.checkbox(&mut v.show_components, "Package");
                    });
                    ui.horizontal(|ui| {
                        let mode = &mut v.camera.projection;
                        ui.selectable_value(mode, Projection::Perspective, "Perspective");
                        ui.selectable_value(mode, Projection::Parallel, "Orthographic")
                            .on_hover_text("Parallel edges stay parallel, sizes stay to scale");
                    });
                });
            }
        });
    }
}

/// Starts the previewer in the page's `<canvas id="footprint-viewer">`. A `?spec=` query names
/// the first spec (an example title or a package name) or is one, in TOML. Without it a `#` and a
/// package name does the same.
///
/// # Panics
///
/// When the page has no window, document or such canvas.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    use wasm_bindgen::JsCast;
    // It fails when the page has a logger already, which then goes on.
    let _ = eframe::WebLogger::init(log::LevelFilter::Warn);
    wasm_bindgen_futures::spawn_local(async {
        let window = web_sys::window().expect("a window");
        let document = window.document().expect("a document");
        let initial = window
            .location()
            .search()
            .ok()
            .and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok())
            .and_then(|p| p.get("spec"))
            .or_else(|| {
                let hash = window.location().hash().ok()?;
                hash.strip_prefix('#')
                    .filter(|h| !h.is_empty())
                    .map(str::to_owned)
            });
        let canvas = document
            .get_element_by_id("footprint-viewer")
            .expect("a canvas with id footprint-viewer")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("a canvas");
        let options = eframe::WebOptions {
            depth_buffer: 24,
            ..Default::default()
        };
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(move |cc| Ok(Box::new(ViewerApp::new(cc, initial.as_deref())))),
            )
            .await;
        if let Some(loading) = document.get_element_by_id("loading") {
            match result {
                Ok(()) => loading.remove(),
                Err(e) => loading.set_inner_html(&format!("<p>Could not start: {e:?}</p>")),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(app: &mut ViewerApp, text: &str) {
        text.clone_into(&mut app.spec_text);
        app.regenerate();
    }

    fn name(app: &ViewerApp) -> &str {
        match &app.status {
            Ok(shown) => &shown.name,
            Err(e) => panic!("{e}"),
        }
    }

    /// A value changed in the spec text takes effect, one changed in its field wins, and one
    /// taken out of the text is gone.
    #[test]
    fn values_follow_the_spec_text() {
        let spec = |r: &str| format!("jedec = \"1206\"\n[values]\nresistance = \"{r}\"\n");
        let mut app = ViewerApp::open(None);
        app.load("a resistor", spec("4.7k"));
        app.regenerate();
        name(&app);
        assert_eq!(app.values["resistance"], "4.7k");
        assert_eq!(app.values["tolerance"], "1");
        text(&mut app, &spec("22k"));
        assert_eq!(app.values["resistance"], "22k");
        // An error keeps every field.
        text(&mut app, &spec("22 what"));
        assert!(app.status.is_err());
        assert_eq!(app.values["tolerance"], "1");

        app.edited.insert("resistance".into(), "1k".into());
        text(&mut app, &spec("33k"));
        assert_eq!(app.values["resistance"], "1k");
        app.edited.clear();
        text(&mut app, "jedec = \"1206\"\n");
        assert_eq!(app.values["resistance"], "10k");
    }

    /// Half-typed numbers give a message, not a crash.
    #[test]
    fn a_spec_in_the_middle_of_typing_is_an_error() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.regenerate();
        name(&app);
        for a in ["", "0", "0.0", "0.05", "-1", "nan", "4000000000"] {
            text(
                &mut app,
                &format!("jedec = \"MS-012-AA\"\n[dims]\nA = {a}\n"),
            );
            assert!(app.status.is_err(), "{a}");
        }
        text(&mut app, "jedec = \"MS-012-AA\"\n[dims]\nA = 1.6\n");
        name(&app);
    }

    /// FP-VIEW-3.4: the cross is on the footprint's origin, also of the next footprint.
    #[test]
    fn the_origin_is_marked() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.regenerate();
        name(&app);
        let origin = |app: &ViewerApp| app.view2d.as_ref().and_then(|v| v.origin);
        assert_eq!(origin(&app), Some([0.0, 0.0]));
        text(&mut app, "jedec = \"0603\"\n");
        name(&app);
        assert_eq!(origin(&app), Some([0.0, 0.0]));
    }

    /// What the generator says goes with the footprint it is about.
    #[test]
    fn notes_follow_the_spec() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.regenerate();
        assert_eq!(app.made_notes, [""; 0]);
        let wide = "jedec = \"MS-012-AA\"\ndims = { D2 = 3.0, E2 = 3.4 }\n";
        text(&mut app, wide);
        assert_eq!(app.made_notes.len(), 1);
        text(&mut app, "jedec = \"MS-012-AA\"\n");
        assert_eq!(app.made_notes, [""; 0]);
    }

    /// A supplied model is read once while only the footprint changes.
    #[test]
    fn a_supplied_model_is_kept() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.regenerate();
        let spec = Spec::from_toml("jedec = \"MS-012-AA\"").expect("a spec");
        let made = generate_with(&spec, Pick::Nom, &BTreeMap::new(), &Settings::default());
        let model = made.expect("generates").model;
        let step = export::step::write(&model, &export::step::StepInfo::default());
        app.open_bytes("part.step", step.into_bytes());
        app.regenerate();
        name(&app);
        let kept = |app: &ViewerApp| app.model.0.as_ref().expect("a model").0.clone();
        let first = kept(&app);
        app.settings.density = Density::C;
        app.regenerate();
        name(&app);
        assert!(app.placed.starts_with("part.step"), "{}", app.placed);
        assert!(Arc::ptr_eq(&first, &kept(&app)));
    }

    /// FP-VIEW-5.2 and 5.3: the list is walked in its order, as far as it is filtered.
    #[test]
    fn the_list_is_walked() {
        let mut app = ViewerApp::open(None);
        assert_eq!(app.list.open.as_deref(), Some(FIRST));
        assert_eq!(app.list.step(-1), None);
        let mut seen = BTreeSet::from([FIRST.to_owned()]);
        while let Some(next) = app.list.step(1) {
            assert!(app.open_listed(&next), "{next}: {:?}", app.not_found);
            assert!(seen.insert(next.clone()), "{next} is there twice");
        }
        let listed: usize = lab::KINDS.iter().map(|(_, all)| all.len()).sum();
        assert_eq!(seen.len(), listed + EXAMPLES.len());
        app.list.filter = "pinsocket RIGHT".into();
        let first = app.list.step(1).expect("a socket");
        assert!(first.starts_with("PinSocket_1x06"), "{first}");
        app.list.outlines = true;
        app.list.filter.clear();
        assert_eq!(app.list.items()[0].1.len(), jedec::all().len());
        app.list.filter = "no such package".into();
        assert!(app.list.items().is_empty() && app.list.step(1).is_none());
    }

    /// FP-VIEW-2.8: a parameter changed by hand is written to the spec.
    #[test]
    fn parameters_follow_the_spec() {
        let mut app = ViewerApp::open(Some("PinHeader_1x06_P2.54mm_Vertical"));
        app.regenerate();
        let before = name(&app).to_owned();
        let ctx = egui::Context::default();
        let mut shown = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            shown = app.params.show(ui);
        });
        out.textures_delta.clear();
        // Looking at them changes nothing.
        assert!(shown.is_none());
        text(&mut app, "jedec = ");
        assert!(app.status.is_err());
        let again = "PinHeader_1x06_P2.54mm_Vertical";
        assert!(app.open_listed(again));
        app.regenerate();
        assert_eq!(name(&app), before);
    }

    /// FP-VIEW-4.5: the user's text has no other copy.
    #[test]
    fn an_unknown_file_leaves_the_spec_alone() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.edited.insert("part".into(), "AB12".into());
        app.regenerate();
        let before = app.spec_text.clone();
        let files: [(&str, &[u8]); 8] = [
            ("part.glb", b"glTF\x02\0\0\0"),
            ("part.obj", b"v 0 0 0\n"),
            ("photo.png", b"\x89PNG\r\n"),
            ("part.kicad_mod", b"(footprint \"X\")"),
            ("notes.txt", b"jedec = \"0603\"\n"),
            ("noname", b""),
            ("latin.toml", b"# caf\xe9\njedec = \"0603\"\n"),
            ("bad.json", b"{\"jedec\": "),
        ];
        for (name, bytes) in files {
            app.open_bytes(name, bytes.to_vec());
            let said = app.status.as_ref().err().cloned().unwrap_or_default();
            assert!(said.starts_with(name), "{name}: {said}");
            assert_eq!(app.spec_text, before, "{name}");
            assert_eq!(app.edited["part"], "AB12", "{name}");
            assert!(app.supplied.is_none() && !app.dirty, "{name}");
        }
        // While a footprint waits to be made, the message is a note, which that keeps.
        app.dirty = true;
        app.open_bytes("part.glb", b"glTF".to_vec());
        app.regenerate();
        name(&app);
        assert!(app.notes[0].starts_with("part.glb"), "{:?}", app.notes);
        // A byte order mark is no part of a spec.
        app.open_bytes("a.json", b"\xef\xbb\xbf{\"jedec\": \"0603\"}".to_vec());
        app.regenerate();
        name(&app);
        app.open_bytes("a.toml", b"\xef\xbb\xbfjedec = \"0603\"\n".to_vec());
        assert_eq!(app.spec_text, "jedec = \"0603\"\n");
    }

    /// FP-VIEW-4.4: a spec and its model dropped together, in either order.
    #[test]
    fn a_model_is_kept_beside_its_spec() {
        let spec = || {
            let text = b"jedec = \"0603\"\n".to_vec();
            ("part.toml".to_owned(), Ok(text))
        };
        let model = || ("part.step".to_owned(), Ok(b"ISO-10303-21;".to_vec()));
        for files in [vec![spec(), model()], vec![model(), spec()]] {
            let mut app = ViewerApp::open(None);
            app.open_files(files);
            assert_eq!(app.source, "part.toml");
            assert_eq!(app.supplied.as_ref().expect("a model").0, "part.step");
        }
        // One that cannot be read is said, and the others open.
        let mut app = ViewerApp::open(None);
        let lost = ("part.step".to_owned(), Err("gone".to_owned()));
        app.open_files(vec![lost, spec()]);
        assert_eq!(app.source, "part.toml");
        assert_eq!(app.notes, ["part.step: gone"]);
    }
}
