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

mod fields;
mod house;
mod lab;
mod legend;
mod list;
mod params;
mod pins;
mod wetting;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use ecad_draw::Drawing;
use ecad_draw::board::{BoardOptions, board_drawing};
use ecad_egui::{DrawingView, Projection, Scene3dData, Scene3dView, triangles_text};
use ecad_model::Board;
use ecad_model::board::{Model3d, ModelFormat, ModelSource};
use ecad_model::geometry::to_mm;
use eframe::egui;
use footprint_tools::component::{self, Faces, View};
use footprint_tools::elements::{self, Flanks, SurfaceClass};
use footprint_tools::footprint::Footprint;
use footprint_tools::ipc::Density;
use footprint_tools::package::{Land, LandShape};
use footprint_tools::spec::{Family, Marking, SuppliedModel};
use footprint_tools::supplied::ModelFile;
use footprint_tools::{Generated, Pick, Settings, Spec, generate_with};
use list::{Asked, List};
use pcb_scene3d::Scene;
use pcb_scene3d::archive::unpack;
use pcb_scene3d::gzip::MAX_INFLATED;
use pcb_scene3d::loaders::{LoadedModel, ModelError, ModelLoader, read_bytes, sniff_format};
use rusty_components::{
    Banner, Button, Checkbox, DockPane, DockPaneUi, DockPanel, DockPosition, Glyph, Input,
    Orientation, Pane, PropertyPanel, PropertyRow, PropertySection, SegmentedChoice, Size,
    SplitView, Textarea, Tone,
};

/// Example specs shipped with the repository.
pub const EXAMPLES: &[(&str, &str)] = &[
    (
        "LQFN with a clip",
        include_str!("../../../examples/specs/lqfn-clip.toml"),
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
        "BGA 27x27, metal cover",
        include_str!("../../../examples/specs/fcbga-cover.toml"),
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
        "Connector, 2x3, with pegs",
        include_str!("../../../examples/specs/connector-2x3.toml"),
    ),
];

/// The resistance that a resistor shows until it is given one, `10k` with its usual tolerance.
const EXAMPLE_RESISTANCE: &str = "10k";

/// What the previewer opens with.
const FIRST: &str = "0603";

/// The dock with the packages, and the one with the properties.
const LEFT: &str = "packages";
const RIGHT: &str = "properties";

/// The width below which the docks open over the views, points.
const NARROW: f32 = 960.0;

/// A file with its name, and its bytes or why it could not be read.
type Opened = (String, Result<Vec<u8>, String>);

/// Files read in the background, grouped by drop.
#[cfg(target_arch = "wasm32")]
type Inbox = Arc<std::sync::Mutex<Vec<Vec<Opened>>>>;

/// A known model, or one recognized by its contents, as in a ZIP archive.
fn dropped_model(name: &str, bytes: &[u8]) -> Option<ModelFile> {
    match ModelFormat::from_path(name) {
        ModelFormat::Gltf | ModelFormat::Obj => None,
        ModelFormat::Unknown => {
            // A spec can start with a comment such as #VRML.
            let end = std::path::Path::new(name).extension().unwrap_or_default();
            if end.eq_ignore_ascii_case("toml")
                || end.eq_ignore_ascii_case("json")
                || bytes.starts_with(b"%PDF")
            {
                return None;
            }
            let plain = unpack(bytes, MAX_INFLATED).ok()?;
            (sniff_format(&plain) != ModelFormat::Unknown).then(|| ModelFile::new(name, &plain))
        }
        _ => Some(ModelFile::new(name, bytes)),
    }
}

/// How long typing has to pause before the footprint is made again, seconds.
const PAUSE: f64 = 0.2;

/// The name of the generated model on the board. It has no file: [`LastModel`] has its meshes.
const GENERATED: &str = "generated";

/// Reads the model of the one component, and keeps the last one read: a supplied STEP file takes
/// seconds, and [`ModelFile`] gives the same allocation while it stays the same.
#[derive(Default)]
struct LastModel {
    read: Option<(Arc<[u8]>, LoadedModel)>,
    /// The generated model, to be shown next.
    generated: LoadedModel,
}

impl ModelLoader for LastModel {
    fn try_load(&mut self, model: &Model3d) -> Result<LoadedModel, ModelError> {
        let ModelSource::Embedded { name, data } = &model.source else {
            return Err(ModelError::NotFound);
        };
        if name == GENERATED {
            // A generated model replaces the supplied file, including its cached meshes.
            self.read = None;
            return Ok(std::mem::take(&mut self.generated));
        }
        if let Some((last, read)) = &self.read
            && Arc::ptr_eq(last, data)
        {
            return Ok(read.clone());
        }
        let read = read_bytes(data, model.format)?;
        self.read = Some((data.clone(), read.clone()));
        Ok(read)
    }
}

/// What was made last, with all that it was made of.
type Last<K, V> = Option<(K, V)>;

/// What `make` makes of `from`, or the last one when that was made of the same.
fn kept<K: PartialEq, V: Clone>(last: &mut Last<K, V>, from: K, make: impl FnOnce(&K) -> V) -> V {
    match last {
        Some((same, made)) if *same == from => made.clone(),
        _ => {
            let made = make(&from);
            *last = Some((from, made.clone()));
            made
        }
    }
}

/// The package without the sizes of its lands and what else only the footprint has, so that packages
/// which differ in these alone are the same.
fn landless(made: &Generated) -> Generated {
    let mut package = made.package.clone();
    package.courtyard_excess = 0.0;
    package.ipc_name.clear();
    for land in package.pins.iter_mut().flat_map(|p| &mut p.lands) {
        let number = std::mem::take(&mut land.number);
        *land = Land::new(number, [0.0; 2], [0.0; 2], LandShape::Rect);
    }
    Generated {
        package,
        footprint: Footprint {
            name: String::new(),
            description: String::new(),
            tags: Vec::new(),
            lands: Vec::new(),
            holes: Vec::new(),
            draws: Vec::new(),
            artwork: Vec::new(),
            fields: Vec::new(),
            courtyard: [[0.0; 2]; 2],
            height: 0.0,
        },
        model: made.model.clone(),
        pick: made.pick,
        values: BTreeMap::new(),
        largest: made.largest.clone(),
        polarized: made.polarized,
        notes: Vec::new(),
    }
}

/// What the last generation produced.
struct Shown {
    name: String,
    ipc_name: String,
    pads: usize,
    body: [f64; 3],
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
    /// The generated model as it is drawn, made of a package [without its lands](landless).
    drawn: Last<(Generated, Faces), Arc<View>>,
    /// The board in 2D and in 3D, which are made of the board alone.
    boards: Last<Board, (Arc<Drawing>, Arc<Scene>)>,
    view2d: Option<DrawingView>,
    view3d: Option<Scene3dView>,
    dirty: bool,
    /// Why the last name looked up is none.
    not_found: Option<String>,
    /// When the last key was typed into the spec or a value, until the footprint follows.
    typed: Option<f64>,
    /// Fit the views to the next footprint: another one was chosen.
    refit: bool,
    pins: pins::Pins,
    wetting: wetting::Wetting,
    /// Show the spec's text next: a draft was read that needs checking.
    show_text: bool,
    list: List,
    params: params::Params,
    /// Files read in the background (dropped files on the web).
    #[cfg(target_arch = "wasm32")]
    inbox: Inbox,
}

/// Whether a package has something in its body that is asked for to be seen.
fn has_inside(spec: &Spec, family: Option<&Family>, made: &Generated) -> bool {
    let core = |name: &str| ["die", "pellet", "quartz"].contains(&name);
    let contacts = || {
        spec.inside.as_ref().is_some_and(|i| i.leadframe)
            && family
                .is_some_and(|f| f.core_name() == "contact" && f.takes_inside(&made.package.body))
    };
    made.model.solids.iter().any(|s| core(&s.name)) || contacts()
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
            drawn: None,
            boards: None,
            view2d: None,
            view3d: None,
            dirty: true,
            not_found: None,
            typed: None,
            refit: true,
            pins: pins::Pins::default(),
            wetting: wetting::Wetting::default(),
            show_text: false,
            list: List::new(),
            params: params::Params::default(),
            #[cfg(target_arch = "wasm32")]
            inbox: Arc::default(),
        };
        let initial = initial.unwrap_or(FIRST);
        if !app.open_listed(initial) {
            app.open_listed(FIRST);
            // Says why there is none.
            app.look_up(initial);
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
                self.list.opened(what);
                self.not_found = None;
                true
            }
            Err(e) => {
                self.not_found = Some(e.to_string());
                false
            }
        }
    }

    /// Opens the package with the name, else the first that the filter leaves in the list, or says
    /// why there is none.
    fn look_up(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.open_listed(name) {
            return;
        }
        let why = self.not_found.take();
        let filtered = !self.list.filter.trim().is_empty();
        let first = (self.list.items().into_iter().next()).filter(|_| filtered);
        if !first.is_some_and(|what| self.open_listed(&what)) {
            self.not_found = why;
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
        let mut given = self.edited.clone();
        let family = self.params.family().cloned();
        let prefix = family.as_ref().and_then(Family::prefix);
        let resistor = prefix.is_some_and(|p| p.starts_with("RES"));
        if resistor && !values.contains_key("resistance") {
            given.insert("resistance".into(), EXAMPLE_RESISTANCE.into());
        }
        let g = match generate_with(&spec, self.pick, &given, &self.settings) {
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
        self.made_notes = g.notes.iter().map(|n| n.message.clone()).collect();
        self.placed.clear();
        let supplied = match self.place_supplied(&spec, &g.footprint) {
            Ok(m) => m,
            Err(e) => {
                self.status = Err(e);
                return;
            }
        };
        // Those of the detailed model, which is made for them alone.
        let detailed = if self.wetting.shown && supplied.is_none() {
            match generate_with(&spec.for_analysis(), self.pick, &given, &self.settings) {
                Ok(detailed) => Some(detailed),
                Err(e) => {
                    self.status = Err(e.to_string());
                    return;
                }
            }
        } else {
            None
        };
        self.wetting.surfaces.clear();
        let mut drawn = None;
        let model = supplied.unwrap_or_else(|| {
            // What is inside is there to be seen through the body.
            let faces = if spec.inside.is_some() {
                Faces::All
            } else {
                Faces::Seen
            };
            let view = if let Some(detailed) = &detailed {
                let all = elements::of(detailed);
                let surfaces = elements::wettable(&all, Some(&detailed.package), Flanks::Cut);
                let view = component::wettable(&all, &surfaces, SurfaceClass::color);
                self.wetting.surfaces = surfaces;
                Arc::new(view)
            } else {
                kept(&mut self.drawn, (landless(&g), faces), |(g, faces)| {
                    Arc::new(component::drawn(g, *faces))
                })
            };
            // As matt as the exported VRML has them.
            self.model.generated = view.scene_model(component::Look::of);
            drawn = Some(view);
            Model3d {
                source: ModelSource::Embedded {
                    name: GENERATED.to_owned(),
                    data: Arc::from([]),
                },
                format: ModelFormat::Wrl,
                ..Model3d::from_path(GENERATED)
            }
        });
        let board = footprint_tools::ecad::preview_board(&g.footprint, vec![model], 1.0);
        let (drawing, scene) = kept(&mut self.boards, board.clone(), |board| {
            let scene = pcb_scene3d::build_scene(board, &pcb_scene3d::SceneOptions::default());
            let drawing = board_drawing(board, &BoardOptions::default());
            (Arc::new(drawing), Arc::new(scene))
        });
        if let Some(v) = &mut self.view2d {
            v.set_drawing(drawing);
        } else {
            let mut v = DrawingView::new(drawing);
            v.set_gpu(true);
            legend::first_layers(&mut v);
            // The generator puts the footprint's origin at the board's.
            v.origin = Some([0.0, 0.0]);
            self.view2d = Some(v);
        }
        let whole = Scene3dData::from_scene(&scene, &board, &mut self.model);
        let through = self.pins.through;
        let inside = drawn.is_some() && has_inside(&spec, family.as_ref(), &g);
        self.pins.follow(board, drawn, inside);
        self.pins.by_class = detailed.is_some();
        if detailed.is_some() {
            // Its die is not what is looked at.
            self.pins.through = through;
        }
        let data = Arc::new(whole);
        if let Some(v) = &mut self.view3d {
            v.set_data(data);
        } else {
            let mut v = Scene3dView::new(data);
            isometric(&mut v);
            legend::first_scene_layers(&mut v);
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
            all.find(|s| s.name == name).map_or([0.5; 4], |s| s.color)
        };
        self.params.made = [color("body"), color(&first_lead(&g))];
        let b = &g.package.body;
        let printed = g
            .model
            .solids
            .iter()
            .find(|s| s.name.starts_with("marking_"));
        self.params.ink = printed.map_or([0.82; 4], |s| s.color);
        self.params.automatic = if spec.markings.is_empty() {
            let printed = g.model.markings.iter().map(|m| Marking {
                name: m.name.clone(),
                text: m.template.clone(),
                ..Marking::default()
            });
            printed.collect()
        } else {
            Vec::new()
        };
        let first = g.footprint.lands.first();
        // The pad of a slot is as wide as its shorter side.
        self.params.hole = first.and_then(|l| {
            let [x, y] = l.size;
            let pad = if l.slot.is_some() { x.min(y) } else { x.max(y) };
            Some([Some(l.drill?), l.slot.map(|s| s.length), Some(pad)])
        });
        self.params.core = family.as_ref().map_or("die", Family::core_name);
        let mut cores = (g.model.solids.iter()).filter(|s| s.name == self.params.core);
        // One of several, or one that is as it is drawn, has no size to set here.
        let set = family.as_ref().is_some_and(|f| !f.has_drawn_die());
        self.params.die = match (cores.next(), cores.next()) {
            (Some(one), None) if set => Some(one.bounds()),
            _ => None,
        };
        self.params.takes_inside = family.as_ref().is_some_and(|f| f.takes_inside(b));
        self.params.stands = matches!(
            family,
            Some(Family::Flange { lying: false, .. } | Family::SingleInLine { .. })
        );
        self.params.places = if matches!(family, Some(Family::Header { .. })) {
            self.pins_of(&spec, &g)
        } else {
            Vec::new()
        };
        self.params.faces = b.panels().iter().map(|p| p.face).collect();
        self.status = Ok(Shown {
            name: g.footprint.name.clone(),
            ipc_name: g.package.ipc_name.clone(),
            pads: g.footprint.lands.len(),
            body: [b.x, b.y, b.z1 - b.z0],
        });
    }

    /// The pins of a header with the places of their pads, also of those that are removed.
    fn pins_of(&self, spec: &Spec, made: &Generated) -> Vec<(String, [f64; 2])> {
        let places = |g: &Generated| {
            let lands = g.footprint.lands.iter();
            lands.map(|l| (l.number.clone(), l.center)).collect()
        };
        if spec.pins.missing.is_empty() {
            return places(made);
        }
        let mut whole = spec.clone();
        whole.pins.missing.clear();
        generate_with(&whole, self.pick, &self.edited, &self.settings)
            .map_or_else(|_| places(made), |g| places(&g))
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
        for note in file.notes() {
            let _ = write!(self.placed, "\n{}", note.message);
        }
        Ok(Some(model))
    }

    fn dropped(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if !files.is_empty() {
            let files = files.into_iter().map(|f| {
                let name = f.path().file_name();
                let name = name.map(|n| n.to_string_lossy().into_owned());
                (name.unwrap_or_default(), f)
            });
            #[cfg(not(target_arch = "wasm32"))]
            self.open_files(files.map(|(name, f)| (name, f.bytes())).collect());
            #[cfg(target_arch = "wasm32")]
            {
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
                        .push(read);
                    ctx.request_repaint();
                });
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let arrived = std::mem::take(
                &mut *self
                    .inbox
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
            for batch in arrived {
                self.open_files(batch);
            }
        }
    }

    /// Opens a spec, a datasheet, or a 3D model for the footprint shown. Any other file leaves
    /// everything as it is and gives a message.
    pub fn open_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        self.open_files(vec![(name.to_owned(), Ok(bytes))]);
    }

    /// Says why a file could not be read, where [`Self::open_bytes`] says that one does not parse.
    pub fn report(&mut self, name: &str, message: impl Into<String>) {
        self.open_files(vec![(name.to_owned(), Err(message.into()))]);
    }

    /// Opens files that came together. A spec takes the model shown away, so models come last.
    fn open_files(&mut self, files: Vec<Opened>) {
        let mut model = None;
        let mut refused = Vec::new();
        for (name, bytes) in files {
            if let Ok(data) = &bytes
                && let Some(file) = dropped_model(&name, data)
            {
                model = Some((name, file));
            } else if let Err(e) = bytes.and_then(|b| self.open_document(&name, b)) {
                refused.push(format!("{name}: {e}"));
            }
        }
        if model.is_some() {
            self.supplied = model;
            self.refit = true;
            self.dirty = true;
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

    fn open_document(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.starts_with(b"%PDF") {
            let pages = footprint_tools::pdf::pages(bytes).map_err(|e| e.to_string())?;
            let (spec, notes) =
                footprint_tools::drawing::draft(&pages, name).map_err(|e| e.to_string())?;
            let text = spec.to_toml().map_err(|e| e.to_string())?;
            self.load(name, text);
            self.notes = notes.into_iter().map(|n| n.message).collect();
            self.show_text = true;
            return Ok(());
        }
        let end = std::path::Path::new(name).extension().unwrap_or_default();
        let json = end.eq_ignore_ascii_case("json");
        if !json && !end.eq_ignore_ascii_case("toml") {
            return Err(
                "not a TOML or JSON spec, a PDF or a STEP, IGES, VRML or STL model".to_owned(),
            );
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

    /// The bar over the views: the package shown, and the ways to the next ones.
    fn bar(&mut self, ui: &mut egui::Ui) {
        // Fields and lists use the arrow keys themselves.
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let key = |k| !typing && ui.input(|i| i.key_pressed(k));
        let (up, down) = (key(egui::Key::ArrowUp), key(egui::Key::ArrowDown));
        let mut chosen = None;
        ui.horizontal(|ui| {
            for (glyph, label, by, pressed) in [
                (Glyph::ChevronLeft, "Previous package", -1, up),
                (Glyph::ChevronRight, "Next package", 1, down),
            ] {
                let next = self.list.step(by);
                let button = Button::icon(glyph, label)
                    .size(Size::Sm)
                    .enabled(next.is_some());
                if ui.add(button).clicked() || pressed {
                    chosen = chosen.take().or(next);
                }
            }
            let open = self.list.open.clone();
            let reset = Button::icon(Glyph::ArrowPath, "Back to the usual values and settings")
                .size(Size::Sm)
                .enabled(open.is_some());
            if ui.add(reset).clicked() {
                self.settings = Settings::default();
                self.pick = Pick::Nom;
                chosen = open;
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(egui::Label::new(egui::RichText::new(&self.source).strong()).truncate());
                if let Ok(s) = &self.status {
                    let mut names = s.name.clone();
                    if s.ipc_name != s.name {
                        let _ = write!(names, ", {}", s.ipc_name);
                    }
                    let [x, y, z] = s.body;
                    let facts =
                        format!("{names}, {} pads, body {x:.2} x {y:.2} x {z:.2} mm", s.pads);
                    let facts = egui::RichText::new(facts).small().weak();
                    ui.add(egui::Label::new(facts).wrap());
                }
            });
        });
        if let Some(what) = chosen {
            self.open_listed(&what);
        }
        if let Some(why) = &self.not_found {
            let said = Banner::new("not found").tone(Tone::Warning).title(why);
            if said.dismissible(true).show(ui).dismissed {
                self.not_found = None;
            }
        }
        if let Err(e) = &self.status
            && !e.is_empty()
        {
            Banner::new("error").tone(Tone::Danger).title(e).show(ui);
        }
    }

    /// Everything that can be changed about the package and its footprint.
    fn properties(&mut self, ui: &mut egui::Ui) {
        PropertyPanel::new("properties")
            .label("Properties of the package")
            .searchable(true)
            .placeholder("Filter the properties")
            .show(ui, |ui| {
                let notes: Vec<&String> = self.notes.iter().chain(&self.made_notes).collect();
                if !notes.is_empty() {
                    PropertySection::new("Check")
                        .count(notes.len())
                        .show(ui, |ui| {
                            for note in notes {
                                ui.add(egui::Label::new(note).wrap());
                            }
                        });
                }
                PropertySection::new("3D model").show(ui, |ui| self.model_rows(ui));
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
                    PropertySection::new("Values").show(ui, |ui| self.value_rows(ui));
                }
                let before = self.settings;
                house::show(ui, &mut self.settings, self.fixed_lands);
                self.dirty |= self.settings != before;
            });
    }

    fn model_rows(&mut self, ui: &mut egui::Ui) {
        let before = self.pick;
        let row = PropertyRow::new("Sizes").keywords(["min", "nom", "max"]);
        let all = [
            (Pick::Min, "Least"),
            (Pick::Nom, "Nominal"),
            (Pick::Max, "Greatest"),
        ];
        fields::choice(ui, row, &mut self.pick, Pick::Nom, &all);
        self.dirty |= self.pick != before;
        if !self.placed.is_empty() {
            PropertyRow::new("Supplied model").show(ui, |ui| {
                ui.add(egui::Label::new(&self.placed).wrap());
            });
        }
        if self.supplied.is_some()
            && ui
                .add(Button::new("Use the generated model").size(Size::Sm))
                .clicked()
        {
            self.supplied = None;
            self.dirty = true;
        }
    }

    /// The values that the markings show.
    fn value_rows(&mut self, ui: &mut egui::Ui) {
        for (name, value) in &mut self.values {
            let label = params::capital(&name.replace('_', " "));
            let typed = PropertyRow::new(&label).show(ui, |ui| {
                let field = Input::new(value).label(&label).size(Size::Sm);
                ui.add(field.width(ui.available_width())).changed()
            });
            if typed.inner {
                self.edited.insert(name.clone(), value.clone());
                self.typed = Some(ui.input(|i| i.time));
            }
        }
    }

    /// The spec as text.
    fn text(&mut self, ui: &mut egui::Ui) {
        let hint = "Drop a spec (.toml, .json), a datasheet PDF, or a 3D model for this \
                    footprint (.step, .stpz, .igs, .wrl, .stl) anywhere.";
        ui.add(egui::Label::new(egui::RichText::new(hint).small().weak()).wrap());
        ui.add_space(4.0);
        let area = Textarea::new(&mut self.spec_text)
            .label("The spec as TOML")
            .monospace(true)
            .rows(12, None)
            .size(Size::Sm)
            .width(ui.available_width())
            .invalid(self.status.is_err());
        if ui.add(area).changed() {
            self.typed = Some(ui.input(|i| i.time));
        }
    }

    /// The footprint in 2D and the model in 3D, beside each other or, in a high and narrow place,
    /// one above the other.
    fn views(&mut self, ui: &mut egui::Ui, orientation: Orientation) {
        SplitView::new("views")
            .orientation(orientation)
            .pane(Pane::percent("2D").default_size(50.0).min(20.0))
            .pane(Pane::percent("3D").default_size(50.0).min(20.0))
            .show(ui, |ui, pane| {
                let rect = ui.max_rect();
                if pane == "2D" {
                    self.footprint_view(ui);
                } else {
                    self.model_view(ui);
                }
                ui.advance_cursor_after_rect(rect);
            });
        self.pins.end_frame(ui.ctx());
    }

    fn footprint_view(&mut self, ui: &mut egui::Ui) {
        let Some(v) = &mut self.view2d else { return };
        let rect = ui.max_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let events = v.show(ui, &self.pins.highlight, &[]);
            self.pins.on_footprint(&events);
        });
        legend::drawing(ui, rect, v);
    }

    fn model_view(&mut self, ui: &mut egui::Ui) {
        let Some(v) = &mut self.view3d else { return };
        if let Some(colors) = self.pins.colors() {
            legend::color(v, colors);
        }
        let rect = ui.max_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let events = v.show(ui, &BTreeSet::new());
            self.pins.on_model(v, &events);
        });
        over(ui, legend::beside(rect), |ui| {
            let modes = [
                (Projection::Perspective, "Perspective"),
                (Projection::Parallel, "Orthographic"),
            ];
            let mode = SegmentedChoice::new(&mut v.camera.projection, modes).label("Projection");
            ui.add(mode.size(Size::Sm).equal(false));
            let wireframe = Checkbox::new(&mut v.wireframe, "Wireframe").size(Size::Sm);
            ui.add(wireframe)
                .on_hover_text("The package as the edges of its triangles");
            if self.pins.view.is_some() {
                let through = Checkbox::new(&mut self.pins.through, "See-through body");
                ui.add(through.size(Size::Sm))
                    .on_hover_text("Shows the leads, and what is inside if the package has it");
                let wetting = Checkbox::new(&mut self.wetting.shown, "Wettable surfaces");
                let wetting = ui.add(wetting.size(Size::Sm));
                self.dirty |= wetting.changed();
                wetting.on_hover_text(
                    "The metal of the pins that solder can wet, by the way that it faces",
                );
            }
        });
        self.wetting.legend(ui, rect, &self.pins.selected);
        legend::scene(ui, rect, v, &self.pins.board);
        let count = model_triangles(v.data());
        if count > 0 {
            let corner = rect.shrink2(egui::vec2(10.0, 8.0));
            let layout = egui::Layout::left_to_right(egui::Align::Max);
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(corner).layout(layout),
                |ui| {
                    let text = egui::RichText::new(triangles_text(count)).small().weak();
                    ui.add(egui::Label::new(text).selectable(false));
                },
            );
        }
    }

    /// The docks at the sides and the views between them.
    fn panels(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Where both docks would leave the views too little, they open over them.
        let narrow = ui.available_width() < NARROW;
        let dock = |id: &'static str, label: &str| {
            DockPanel::new(id, label).overlay_below(if narrow { f32::INFINITY } else { 0.0 })
        };
        if std::mem::take(&mut self.show_text) {
            DockPanel::open_pane(&ctx, DockPanel::id_of(RIGHT), "spec");
        }
        let mut asked = None;
        let left = dock(LEFT, "Packages")
            .position(DockPosition::Start)
            .default_size(270.0)
            .size_range(200.0..=480.0)
            .min_main_size(480.0)
            .pane(DockPane::new("packages", "Packages").glyph(Glyph::CircuitBoard))
            .show(ui, |pane| asked = self.list.show(pane));
        match asked {
            Some(Asked::Open(what)) => {
                self.open_listed(&what);
                if narrow {
                    DockPanel::close(&ctx, DockPanel::id_of(LEFT));
                }
            }
            Some(Asked::Name(name)) => self.look_up(&name),
            None => {}
        }
        left.main(ui, |ui| {
            let notes = self.notes.len() + self.made_notes.len();
            let properties = DockPane::new("properties", "Properties")
                .glyph(Glyph::AdjustmentsHorizontal)
                .count(u32::try_from(notes).unwrap_or(u32::MAX));
            let right = dock(RIGHT, "Settings")
                .position(DockPosition::End)
                .default_size(340.0)
                .size_range(260.0..=560.0)
                .min_main_size(320.0)
                .pane(properties)
                .pane(DockPane::new("spec", "Spec").glyph(Glyph::CodeBracket))
                .show(ui, |pane: DockPaneUi<'_>| {
                    let text = pane.id() == "spec";
                    pane.content(|ui| {
                        if text {
                            self.text(ui);
                        } else {
                            self.properties(ui);
                        }
                    });
                });
            right.main(ui, |ui| {
                // Taken before the bar, whose messages must not turn the views.
                let room = ui.available_size();
                let orientation = if room.x < room.y {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                };
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| self.bar(ui));
                self.views(ui, orientation);
            });
        });
    }

    /// One frame of the whole window.
    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.dropped(&ctx);
        let left = (self.typed).map(|t| t + PAUSE - ctx.input(|i| i.time));
        if self.dirty || left.is_some_and(|s| s <= 0.0) {
            self.regenerate();
        } else if let Some(s) = left {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(s));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(0))
            .show(ui, |ui| self.panels(ui));
    }
}

/// The name of the solid of the first lead.
fn first_lead(g: &Generated) -> String {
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

/// The triangles of the package's model, without the board and the footprint under it.
fn model_triangles(scene: &Scene3dData) -> usize {
    let model = scene.meshes.iter().filter(|m| m.component.is_some());
    model.map(|m| m.indices.len() / 3).sum()
}

/// Controls over the top corner of a view. Added after the view, they take the clicks.
fn over(ui: &mut egui::Ui, view: egui::Rect, controls: impl FnOnce(&mut egui::Ui)) {
    let corner = egui::Rect::from_min_max(view.min + egui::vec2(10.0, 8.0), view.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
        ui.horizontal_wrapped(controls);
    });
}

impl eframe::App for ViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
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
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use footprint_tools::export;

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

    /// Only what a change is about is made again, and it is what a new previewer makes.
    #[test]
    fn what_stays_the_same_is_not_made_again() {
        let made = |app: &mut ViewerApp, text: &str, density| {
            app.load("SOIC", format!("jedec = 'MS-012-AA'\n{text}"));
            app.settings.density = density;
            app.regenerate();
            let (_, (drawing, scene)) = app.boards.as_ref().expect("a board");
            let view = app.pins.view.clone().expect("a model");
            (view, drawing.clone(), scene.clone())
        };
        let red = "body.color = '#ff0000'";
        let mut app = ViewerApp::open(None);
        let first = made(&mut app, "", Density::B);
        let pads = made(&mut app, "", Density::A);
        assert!(Arc::ptr_eq(&first.0, &pads.0));
        assert!(!Arc::ptr_eq(&first.1, &pads.1) && first.2 != pads.2);
        let color = made(&mut app, red, Density::A);
        assert!(Arc::ptr_eq(&pads.1, &color.1) && Arc::ptr_eq(&pads.2, &color.2));
        assert_ne!(pads.0, color.0);
        let new = made(&mut ViewerApp::open(None), red, Density::A);
        assert_eq!((&new.0, &new.2), (&color.0, &color.2));
        // The body is seen through, with all of its faces.
        let inside = made(&mut app, "body.color = '#ff0000'\n[inside]", Density::A);
        assert_ne!(color.0, inside.0);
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
        let kept = |app: &ViewerApp| app.model.read.as_ref().expect("a model").0.clone();
        let first = kept(&app);
        app.settings.density = Density::C;
        app.regenerate();
        name(&app);
        assert!(app.placed.starts_with("part.step"), "{}", app.placed);
        assert!(Arc::ptr_eq(&first, &kept(&app)));
        assert!(app.open_listed("0603"));
        app.regenerate();
        name(&app);
        assert!(app.model.read.is_none());
    }

    /// FP-VIEW-5.2 and 5.3: the list is walked in its order, as far as it is filtered.
    #[test]
    fn the_list_is_walked() {
        let mut app = ViewerApp::open(None);
        assert_eq!(app.list.open.as_deref(), Some(FIRST));
        let first = app.list.items().into_iter().take(3).collect::<Vec<_>>();
        assert_eq!(first, ["008004", "01005", "0201"]);
        assert_eq!(app.list.step(-1).as_deref(), Some("0508"));
        app.list.opened(&first[0]);
        assert_eq!(app.list.step(-1), None);
        let mut seen = BTreeSet::from([first[0].clone()]);
        while let Some(next) = app.list.step(1) {
            app.list.opened(&next);
            assert!(seen.insert(next.clone()), "{next} is there twice");
        }
        for o in footprint_tools::jedec::outlines() {
            app.list.opened(&o.id);
            let row = app.list.open.clone().expect("a row");
            assert!(seen.contains(&row), "{} is not listed", o.id);
        }
        for (title, _) in EXAMPLES {
            assert!(seen.contains(*title), "{title}");
        }
        for (words, what) in [("tantalum", "EIA-1608-10"), ("to-11-3", "TO-5-3")] {
            app.list.filter = words.into();
            assert_eq!(app.list.items().first().map(String::as_str), Some(what));
        }
        app.list.filter = "pinsocket RIGHT".into();
        let first = app.list.step(1).expect("a socket");
        assert!(first.starts_with("PinSocket_1x06"), "{first}");
        app.list.filter = "no such package".into();
        assert!(app.list.items().is_empty() && app.list.step(1).is_none());
    }

    /// The window of a size, with one of the packages open.
    fn window(size: [f32; 2], package: &str) -> Harness<'static, ViewerApp> {
        let mut h = Harness::builder().with_size(size).build_ui_state(
            |ui, app: &mut ViewerApp| app.show(ui),
            ViewerApp::open(None),
        );
        rusty_theme::install(&h.ctx, rusty_theme::Flavor::default());
        assert!(h.state_mut().open_listed(package), "{package}");
        h.run_steps(4);
        name(h.state());
        h
    }

    /// Clicks one of several with the label, counted from the top.
    fn click_nth(h: &mut Harness<'_, ViewerApp>, label: &str, n: usize) {
        let found = h.get_all_by_label(label).nth(n);
        found.expect("so many with the label").click();
        h.run_steps(4);
    }

    fn click(h: &mut Harness<'_, ViewerApp>, label: &str) {
        h.get_by_label(label).click();
        h.run_steps(4);
    }

    /// FP-VIEW-2.8: looking at the parameters changes nothing, a dimension typed and a segment
    /// picked change the spec, and the package can be opened again as it was.
    #[test]
    fn parameters_follow_the_spec() {
        let mut h = window([1500.0, 2400.0], "0603");
        let text = h.state().spec_text.clone();
        let body = |h: &Harness<'_, ViewerApp>| h.state().status.as_ref().ok().map(|s| s.body);
        let before = body(&h);
        let length = |h: &Harness<'_, ViewerApp>| {
            let spec = Spec::from_toml(&h.state().spec_text).expect("a spec");
            spec.resolved().expect("resolves").1.get("L").copied()
        };
        let usual = length(&h);
        h.run_steps(4);
        assert_eq!(h.state().spec_text, text);
        let field = h.get_by_label("Length, nominal");
        field.click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("1.65".into()));
        h.run_steps(4);
        assert_eq!(length(&h).and_then(|d| d.nom), Some(1.65));
        assert!(body(&h).is_some() && body(&h) != before);
        // FP-VIEW-2.1: a changed row has no button of its own.
        assert!(h.query_by_label("Reset to inherited value").is_none());

        click(&mut h, "Greatest");
        assert_eq!(h.state().pick, Pick::Max);
        click(&mut h, "A most");
        assert_eq!(h.state().settings.density, Density::A);
        click(&mut h, "Back to the usual values and settings");
        assert_eq!(h.state().pick, Pick::Nom);
        assert_eq!(h.state().settings, Settings::default());
        assert_eq!(h.state().spec_text, text);
        assert_eq!(length(&h), usual);
        assert_eq!(body(&h), before);
    }

    /// FP-VIEW-2.3 and FP-VIEW-2.8: a length of the house style changes the footprint, and another kind
    /// of part keeps the dimensions.
    #[test]
    fn the_house_style_has_lengths_and_a_package_a_kind() {
        let mut h = window([1500.0, 3400.0], "0603");
        let settings = |h: &Harness<'_, ViewerApp>| h.state().settings;
        assert_eq!(settings(&h), Settings::default());
        let type_in = |h: &mut Harness<'_, ViewerApp>, label: &str, value: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label)
                .click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(value.into()));
            h.run_steps(2);
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
        };
        type_in(&mut h, "Silkscreen line", "0.15");
        assert_eq!(settings(&h).silk_width, Some(0.15));
        // The usual length again is no choice.
        type_in(&mut h, "Silkscreen line", "0.12");
        assert_eq!(settings(&h).silk_width, None);
        type_in(&mut h, "Pad gap", "0.2");
        assert_eq!(settings(&h).least_gap, Some(0.2));

        let family = |h: &Harness<'_, ViewerApp>| {
            let spec = Spec::from_toml(&h.state().spec_text).expect("a spec");
            let (family, table, _) = spec.resolved().expect("resolves");
            (family.prefix().map(str::to_owned), table)
        };
        let (prefix, table) = family(&h);
        assert_eq!(prefix.as_deref(), Some("RESC"));
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Kind")
            .click();
        h.run_steps(4);
        click(&mut h, "Chip capacitor with two end terminals");
        assert_eq!(family(&h), (Some("CAPC".to_owned()), table));
        assert!(h.state().status.is_ok());
    }

    /// FP-VIEW-3.2: the wireframe is switched on for the view and kept for the next package.
    #[test]
    fn the_package_is_shown_as_a_wireframe() {
        let mut h = window([1500.0, 950.0], "0603");
        let wireframe = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            view.wireframe
        };
        assert!(!wireframe(&h));
        click(&mut h, "Wireframe");
        assert!(wireframe(&h));
        assert!(h.state_mut().open_listed("MS-012-AA"));
        h.run_steps(4);
        assert!(wireframe(&h));
        click(&mut h, "Wireframe");
        assert!(!wireframe(&h));
    }

    /// The colors of the meshes in the 3D view that belong to a pin.
    fn colors(h: &Harness<'_, ViewerApp>, pin: &str) -> Vec<[f32; 4]> {
        let app = h.state();
        let view = app.pins.view.as_ref().expect("a generated model");
        let shown = app.view3d.as_ref().expect("a 3D view").data();
        let package = shown.meshes.iter().filter(|m| m.component.is_some());
        let named = view.meshes.iter().zip(package);
        let own = named.filter(|(m, _)| m.contact.as_deref() == Some(pin));
        own.map(|(_, m)| m.color).collect()
    }

    /// Where a point of the footprint, on the board or over it, is in the 3D view.
    fn in_3d(h: &Harness<'_, ViewerApp>, p: [f32; 3]) -> egui::Pos2 {
        let view = h.state().view3d.as_ref().expect("a 3D view");
        let top = view.data().thickness / 2.0;
        let at = view.data().from_board([p[0], p[1], p[2] + top]);
        view.project(at).expect("in front of the camera")
    }

    fn click_at(h: &mut Harness<'_, ViewerApp>, at: egui::Pos2, modifiers: egui::Modifiers) {
        h.hover_at(at);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event_modifiers(
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers,
                },
                modifiers,
            );
            h.run_steps(1);
        }
        h.run_steps(3);
    }

    /// FP-VIEW-3.8: a pin lights up under the pointer, a click selects it in both views, and the
    /// others keep their look and the model its geometry.
    #[test]
    fn pins_are_selected_in_both_views() {
        let mut h = window([1700.0, 950.0], "MS-012-AA");
        let vertices = |h: &Harness<'_, ViewerApp>| -> Vec<Arc<[f32]>> {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            let meshes = view.data().meshes.iter();
            meshes.map(|m| m.vertices.clone()).collect()
        };
        let selected = |h: &Harness<'_, ViewerApp>| -> Vec<String> {
            h.state().pins.selected.iter().cloned().collect()
        };
        let lit = |h: &Harness<'_, ViewerApp>| h.state().pins.highlight.selected.len();
        let (plain, second, before) = (colors(&h, "6"), colors(&h, "2"), vertices(&h));
        // On the foot of pin 6, which is towards the viewer.
        let foot = in_3d(&h, [2.6, -0.635, 0.175]);
        h.hover_at(foot);
        h.run_steps(4);
        let hovered = colors(&h, "6");
        assert_ne!(hovered, plain);
        assert!(h.query_by_label("Pin 6").is_some());
        assert!(selected(&h).is_empty() && lit(&h) == 1);

        click_at(&mut h, foot, egui::Modifiers::NONE);
        assert_eq!(selected(&h), ["6"]);
        assert!(colors(&h, "6") != hovered && colors(&h, "2") == second);
        // The same allocations: nothing is uploaded again.
        let after = vertices(&h);
        assert!(before.iter().zip(&after).all(|(a, b)| Arc::ptr_eq(a, b)));

        // Another one in the 2D view, with the first.
        let view = h.state().view2d.as_ref().expect("a 2D view");
        let area = h.state().pins.area.expect("drawn");
        let pad = view.camera.to_screen(area, [-2.7, 0.635]);
        click_at(&mut h, pad, egui::Modifiers::COMMAND);
        assert_eq!(selected(&h), ["2", "6"]);
        assert_ne!(colors(&h, "2"), second);
        click_at(&mut h, pad, egui::Modifiers::NONE);
        assert_eq!(selected(&h), ["2"]);
        // The body is no pin.
        let body = in_3d(&h, [0.0, 0.0, 1.62]);
        click_at(&mut h, body, egui::Modifiers::NONE);
        assert!(selected(&h).is_empty() && lit(&h) == 0);
        assert_eq!(colors(&h, "6"), plain);
    }

    /// FP-VIEW-3.8: retain only the selected numbers that the next package has.
    #[test]
    fn a_new_package_keeps_the_pins_it_has() {
        let mut app = ViewerApp::open(Some("MS-012-AA"));
        app.regenerate();
        app.pins.selected.extend(["1".to_owned(), "6".to_owned()]);
        assert!(app.open_listed("0603"));
        app.regenerate();
        name(&app);
        assert_eq!(app.pins.selected, BTreeSet::from(["1".to_owned()]));
        assert_eq!(app.pins.highlight.selected.len(), 1);
    }

    /// FP-VIEW-2.13, FP-VIEW-3.9: a socket has its contacts inside, seen through its housing, and no die.
    #[test]
    fn the_contacts_of_a_socket_are_shown() {
        let mut h = window([1500.0, 2600.0], "PinSocket_1x06_P2.54mm_Vertical");
        let triangles = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            let all = view.data().meshes.iter().map(|m| m.indices.len() / 3);
            all.sum::<usize>()
        };
        let alpha = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            let mut package = view.data().meshes.iter().filter(|m| m.component.is_some());
            package.next().expect("a housing").color[3]
        };
        let before = triangles(&h);
        assert!(h.query_by_label("Frame and die").is_none() && alpha(&h) > 0.99);
        click(&mut h, "Contacts");
        h.run_steps(20);
        assert!(alpha(&h) < 0.5);
        assert!(triangles(&h) > before + 6 * 50);
        assert!(h.query_by_label("Increase Die, along X").is_none());
        let forks = triangles(&h);
        click(&mut h, "Simplified");
        h.run_steps(20);
        assert!(alpha(&h) < 0.5);
        assert!((before + 1..forks - 6 * 40).contains(&triangles(&h)));
        click(&mut h, "Nothing");
        h.run_steps(20);
        assert_eq!(triangles(&h), before);
    }

    /// FP-VIEW-2.13: the thread of a standoff is switched on, and there is no die to size.
    #[test]
    fn the_thread_of_a_standoff_is_shown() {
        let mut h = window([1500.0, 2600.0], "STANDOFF-M3-6");
        let triangles = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            let all = view.data().meshes.iter().map(|m| m.indices.len() / 3);
            all.sum::<usize>()
        };
        let before = triangles(&h);
        click(&mut h, "Thread");
        h.run_steps(20);
        assert!(triangles(&h) > before + 500);
        assert!(h.query_by_label("Increase Die, along X").is_none());
        click(&mut h, "Nothing");
        h.run_steps(20);
        assert_eq!(triangles(&h), before);
    }

    /// FP-VIEW-2.13 and 3.9: the lead frame and the die are switched on, are seen through the body,
    /// and the die is resized.
    #[test]
    fn the_inside_is_shown() {
        let mut h = window([1500.0, 2600.0], "MS-012-AA");
        let alpha = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            let mut package = view.data().meshes.iter().filter(|m| m.component.is_some());
            package.next().expect("a body").color[3]
        };
        assert!(alpha(&h) > 0.99 && h.state().params.die.is_none());
        click(&mut h, "Frame and die");
        h.run_steps(20);
        name(h.state());
        let die = |h: &Harness<'_, ViewerApp>| {
            let (lo, hi) = h.state().params.die.expect("a die");
            hi[0] - lo[0]
        };
        let usual = die(&h);
        assert!(alpha(&h) < 0.5 && colors(&h, "3").len() == 1);
        // The end of pin 6 in the body is reached only through it.
        let lead = in_3d(&h, [1.8, -0.635, 0.84]);
        click_at(&mut h, lead, egui::Modifiers::NONE);
        assert!(h.state().pins.selected.contains("6"));
        click(&mut h, "See-through body");
        click_at(&mut h, lead, egui::Modifiers::NONE);
        assert!(h.state().pins.selected.is_empty());
        click(&mut h, "See-through body");
        click(&mut h, "Increase Die, along X");
        h.run_steps(20);
        assert!((die(&h) - usual - 0.05).abs() < 1e-6, "{}", die(&h));
        click(&mut h, "See-through body");
        assert!(alpha(&h) > 0.99);
        click(&mut h, "Nothing");
        h.run_steps(20);
        assert!(h.state().params.die.is_none());
        assert!(h.state_mut().open_listed("0603"));
        h.run_steps(4);
        assert!(h.query_by_label("Frame and die").is_none());
        click(&mut h, "Resistive element");
        h.run_steps(20);
        assert!(h.query_by_label("Increase Element thickness").is_some());
        assert!(h.state_mut().open_listed("XTAL-3225-4"));
        h.run_steps(4);
        assert!(h.query_by_label("Resistive element").is_none());
        click(&mut h, "Mounts and quartz");
        h.run_steps(20);
        assert!(alpha(&h) < 0.5);
        assert!(h.query_by_label("Increase Quartz thickness").is_some());
        // A round bridge has nothing to draw.
        assert!(h.state_mut().open_listed("WOB"));
        h.run_steps(4);
        assert!(h.query_by_label("Nothing").is_none());
    }

    /// FP-VIEW-3.10: the wettable surfaces are shown in their colors with a legend, whose areas are those
    /// of the selected pins, and the package as it looks comes back.
    #[test]
    fn the_wettable_surfaces_are_shown() {
        let mut h = window([1500.0, 1400.0], "MS-012-AA");
        let plain = colors(&h, "3");
        assert!(h.query_by_label("Out, the toe").is_none());
        click(&mut h, "Wettable surfaces");
        for class in SurfaceClass::ALL {
            assert!(h.query_by_label(class.label()).is_some(), "{class:?}");
            assert!(colors(&h, "3").contains(&class.color()), "{class:?}");
        }
        assert!(!h.state().pins.through);
        let down = |h: &Harness<'_, ViewerApp>| {
            let app = h.state();
            let rows = app.wetting.areas(&app.pins.selected);
            rows.first().expect("a row").1
        };
        let all = down(&h);
        // The top of the foot of pin 6.
        let foot = in_3d(&h, [2.8, -0.635, 0.21]);
        click_at(&mut h, foot, egui::Modifiers::NONE);
        assert!(h.state().pins.selected.contains("6"));
        // In the legend, and in the tooltip at the pointer.
        assert_eq!(h.query_all_by_label("Pin 6").count(), 2);
        assert!((down(&h) * 8.0 - all).abs() < 1e-3 * all, "{all}");
        // It keeps its colors, and the other pins fade.
        assert!(colors(&h, "6").contains(&SurfaceClass::Up.color()));
        assert!(colors(&h, "3").iter().all(|c| c[3] < 0.5));
        // A chip has neither a heel nor metal that was cut.
        assert!(h.state_mut().open_listed("0603"));
        h.run_steps(4);
        assert!(h.query_by_label("Up").is_some());
        assert!(h.query_by_label("In, the heel").is_none());
        assert!(h.query_by_label("Bare cut metal").is_none());
        assert!(h.state_mut().open_listed("MS-012-AA"));
        h.run_steps(4);
        click(&mut h, "Wettable surfaces");
        assert_eq!(colors(&h, "3"), plain);
        assert!(h.query_by_label("Out, the toe").is_none());
    }

    /// FP-VIEW-2.9: a pin of a header is removed with its pad and put back; a header made shorter
    /// forgets the pins that it no longer has.
    #[test]
    fn pins_of_a_header_are_removed() {
        let mut h = window([1500.0, 2400.0], "PinSocket_2x05_P2.54mm_Vertical");
        let pin = |h: &mut Harness<'_, ViewerApp>, n: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::Button, n)
                .click();
            h.run_steps(4);
        };
        let pads = |h: &Harness<'_, ViewerApp>| h.state().status.as_ref().map(|s| s.pads).ok();
        assert_eq!(pads(&h), Some(10));
        pin(&mut h, "4");
        pin(&mut h, "10");
        assert_eq!(pads(&h), Some(8));
        pin(&mut h, "4");
        assert_eq!(pads(&h), Some(9));
        pin(&mut h, "10");
        assert_eq!(pads(&h), Some(10));
        pin(&mut h, "10");
        click(&mut h, "Decrease Pins");
        assert_eq!(pads(&h), Some(8));
    }

    /// FP-VIEW-2.9: the buttons stand as the pins do, and one that is removed keeps its place.
    #[test]
    fn pin_buttons_stand_as_the_pins_do() {
        let mut h = window([1500.0, 2400.0], "PinHeader_2x05_P2.54mm_Vertical");
        let at = |h: &Harness<'_, ViewerApp>, n: &str| {
            let button = h.get_by_role_and_label(egui::accesskit::Role::Button, n);
            button.rect().center()
        };
        let [one, two, three] = ["1", "2", "3"].map(|n| at(&h, n));
        assert!(two.x > one.x && (two.y - one.y).abs() < 1.0);
        assert!(three.y > one.y && (three.x - one.x).abs() < 1.0);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "2")
            .click();
        h.run_steps(4);
        assert!((at(&h, "2") - two).length() < 1.0);
    }

    /// FP-VIEW-2.11: the drill, the slot and the pad of the pins are there to change; FP-LAND-6.1: a header
    /// has a drill of 1 mm.
    #[test]
    fn the_holes_of_pins_are_changed() {
        let mut h = window([1500.0, 2400.0], "PinHeader_2x05_P2.54mm_Vertical");
        let hole = |h: &Harness<'_, ViewerApp>| h.state().params.hole.expect("a hole");
        assert_eq!(hole(&h)[..2], [Some(1.0), None]);
        for (field, typed, made) in [
            ("Pin drill", "1.1", [Some(1.1), None]),
            ("Pin drill", "", [Some(1.0), None]),
            ("Slot length", "1.5", [Some(1.0), Some(1.5)]),
            ("Slot length", "", [Some(1.0), None]),
        ] {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, field)
                .click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.key_press(egui::Key::Backspace);
            h.event(egui::Event::Text(typed.into()));
            h.run_steps(4);
            name(h.state());
            assert_eq!(hole(&h)[..2], made, "{field}: {typed}");
        }
        assert!(h.state_mut().open_listed("0603"));
        h.run_steps(4);
        assert!(h.query_by_label("Pin drill").is_none());
    }

    /// FP-BODY-6.2: resistors and inductors take a count of bands, a film capacitor no feet.
    #[test]
    fn bands_and_feet_are_chosen() {
        let count = |h: &Harness<'_, ViewerApp>, start: &str| {
            let solids = made(h).solids;
            solids.iter().filter(|s| s.name.starts_with(start)).count()
        };
        let mut h = window([1500.0, 2400.0], "DIN0207");
        assert_eq!(count(&h, "band_"), 5);
        for (choice, bands) in [("6", 6), ("3", 3), ("By value", 5)] {
            h.get_by_role_and_label(egui::accesskit::Role::RadioButton, choice)
                .click();
            h.run_steps(4);
            assert_eq!(count(&h, "band_"), bands, "{choice}");
        }
        let mut h = window([1500.0, 2400.0], "INDAD1200W60L900D350B");
        assert_eq!(count(&h, "band_"), 0);
        click(&mut h, "4");
        assert_eq!(count(&h, "band_"), 4);
        let mut h = window([1500.0, 2400.0], "CAP-FILM-7.2x2.5x6.5");
        assert_eq!(count(&h, "foot_"), 4);
        // The choice for the vias, further down, has a "None" too.
        let none: Vec<_> = h.get_all_by_label("None").collect();
        none.first().expect("a choice without feet").click();
        drop(none);
        h.run_steps(4);
        assert_eq!(count(&h, "foot_"), 0);
    }

    /// FP-VIEW-3.7: the eyes of both lists hide layers, also of the next package.
    #[test]
    fn layers_are_hidden() {
        let mut h = window([1500.0, 1300.0], "0603");
        let copper = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view2d.as_ref().expect("a 2D view");
            let mut layers = view.drawing().layers.iter();
            let top = layers.find(|l| l.name == "Top copper").expect("copper");
            view.is_visible(&top.key)
        };
        let models = |h: &Harness<'_, ViewerApp>| {
            let view = h.state().view3d.as_ref().expect("a 3D view");
            view.layers.is_visible(pcb_scene3d::SceneLayer::Models)
        };
        assert!(copper(&h) && models(&h));
        click(&mut h, "Show Models");
        assert!(copper(&h) && !models(&h));
        assert!(h.state_mut().open_listed("MS-012-AA"));
        h.run_steps(4);
        assert!(!models(&h));
        click(&mut h, "Show Models");
        assert!(models(&h));
        // The 2D list comes first of the two with this row.
        let menu = |h: &mut Harness<'_, ViewerApp>, item: &str| {
            let eyes: Vec<_> = h.get_all_by_label("Show Top copper").collect();
            eyes[0].click_secondary();
            h.run_steps(4);
            click(h, item);
        };
        menu(&mut h, "Hide all");
        assert!(!copper(&h) && models(&h));
        menu(&mut h, "Show all");
        assert!(copper(&h));
    }

    /// FP-VIEW-1.1: a file that cannot be read is said, and is not taken for the example shown.
    #[test]
    fn an_unreadable_file_is_said() {
        let mut h = window([1500.0, 1300.0], "0603");
        h.state_mut().report("part.toml", "permission denied");
        h.run_steps(4);
        let said = "part.toml: permission denied";
        h.get_by_role_and_label(egui::accesskit::Role::Alert, said);
    }

    /// The model of the spec as it stands.
    fn made(h: &Harness<'_, ViewerApp>) -> footprint_tools::model::Model {
        let spec = Spec::from_toml(&h.state().spec_text).expect("a spec");
        let made = generate_with(&spec, Pick::Nom, &h.state().values, &Settings::default());
        made.expect("generates").model
    }

    /// Whether that model has text on it.
    fn inked(h: &Harness<'_, ViewerApp>) -> bool {
        let solids = made(h).solids;
        solids.iter().any(|s| s.name.starts_with("marking_"))
    }

    /// FP-VIEW-2.10: the code of a resistor is a line like others, and an emptied field prints
    /// nothing.
    #[test]
    fn an_empty_marking_prints_nothing() {
        let mut h = window([1500.0, 2400.0], "0603");
        assert!(inked(&h));
        assert_eq!(h.state().params.automatic[0].text, "{resistance_code}");
        let line = |h: &mut Harness<'_, ViewerApp>| {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Line 1")
                .click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        };
        line(&mut h);
        h.key_press(egui::Key::Backspace);
        h.run_steps(4);
        name(h.state());
        assert!(!inked(&h));
        line(&mut h);
        h.event(egui::Event::Text("7".into()));
        h.run_steps(4);
        name(h.state());
        assert!(inked(&h));
    }

    /// FP-VIEW-2.10: text typed for a can is printed, on the side of the can that is chosen.
    #[test]
    fn markings_are_typed() {
        let mut h = window([1500.0, 2400.0], "CAPAE-6.3x5.8");
        let markings = |h: &Harness<'_, ViewerApp>| {
            let spec = Spec::from_toml(&h.state().spec_text).expect("a spec");
            spec.markings.into_iter().map(|m| (m.text, m.face))
        };
        for (line, typed) in [("Line 1", "47"), ("Line 2", "16V")] {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, line)
                .click();
            h.run_steps(2);
            h.event(egui::Event::Text(typed.into()));
            h.run_steps(4);
        }
        click(&mut h, "Front");
        name(h.state());
        let front = Some(footprint_tools::spec::Face::Front);
        let lines: Vec<_> = markings(&h).collect();
        assert_eq!(lines, [("47".into(), front), ("16V".into(), front)]);
        for line in ["Line 2", "Line 1"] {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, line)
                .click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.key_press(egui::Key::Backspace);
            h.run_steps(4);
        }
        assert!(markings(&h).all(|(text, _)| text.is_empty()));
        assert!(!inked(&h));
        assert!(h.state_mut().open_listed("LED-5MM"));
        h.run_steps(4);
        h.get_by_label("Nothing is printed on this package.");
    }

    /// FP-VIEW-2.12: a transistor is turned in the panel, and stays the same row of the list.
    #[test]
    fn a_package_with_a_flange_is_turned() {
        let mut h = window([1500.0, 2400.0], "TO-220-3");
        let upright = name(h.state()).to_owned();
        for (choice, id) in [
            ("Lying", "TO-220-3-LYING"),
            ("Face down", "TO-220-3-FACE-DOWN"),
            ("Upright", "TO-220-3"),
        ] {
            click(&mut h, choice);
            h.run_steps(8);
            let text = &h.state().spec_text;
            assert!(text.contains(&format!("\"{id}\"")), "{text}");
            assert_eq!(name(h.state()) == upright, choice == "Upright");
            assert_eq!(h.state().list.open.as_deref(), Some("TO-220-3"));
        }
    }

    /// FP-VIEW-5.2 to 5.4: a package chosen in the dock, the next ones, and a name with Enter.
    #[test]
    fn packages_are_chosen_in_the_dock() {
        let mut h = window([1500.0, 950.0], "0603");
        // The type of the open package is unfolded; a click folds it, and unfolds another.
        click_nth(&mut h, "Chip", 0);
        assert!(h.query_by_label("0805 (2012 metric)").is_none());
        click_nth(&mut h, "Chip", 2);
        click(&mut h, "0805 (2012 metric)");
        let first = h.state().list.open.clone().expect("a package");
        assert!(name(h.state()).starts_with("INDC"), "{first}");
        // The focused row walks on by itself.
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(4);
        assert!(
            name(h.state()).starts_with("INDC2038"),
            "{}",
            name(h.state())
        );
        click(&mut h, "Previous package");
        assert_eq!(h.state().list.open.as_ref(), Some(&first));

        h.get_by_label("Filter the packages").click();
        h.run_steps(2);
        for (typed, opened) in [
            ("SOIC127P600X175-8N", "SOIC127P600X175-8N"),
            ("tantalum", "CAPMP"),
        ] {
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(typed.into()));
            h.run_steps(2);
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
            let name = name(h.state());
            assert!(name.starts_with(opened), "{typed}: {name}");
        }
    }

    /// The open package is in sight in the list, from the start and after a jump.
    #[test]
    fn the_open_package_is_in_sight() {
        let mut h = window([1500.0, 950.0], "DIN0207");
        let rows = |h: &Harness<'_, ViewerApp>, name: &str| h.query_all_by_label(name).count();
        h.run_steps(4);
        assert!(rows(&h, "DIN0204") > 0);
        assert!(h.state_mut().open_listed("TO-220-3"));
        h.run_steps(8);
        assert!(rows(&h, "TO-220-2") > 0);
    }

    /// FP-VIEW-3.5: on a phone the docks open over the views, and a chosen package closes them.
    #[test]
    fn docks_are_drawers_on_a_phone() {
        let mut h = window([390.0, 780.0], "0603");
        assert!(h.query_by_label("Capacitors").is_none());
        click(&mut h, "Packages");
        click_nth(&mut h, "Chip", 0);
        click_nth(&mut h, "Chip", 1);
        click(&mut h, "0805 (2012 metric)");
        h.run_steps(4);
        assert!(name(h.state()).starts_with("CAPC"), "{}", name(h.state()));
        assert!(h.query_by_label("Capacitors").is_none());
        click(&mut h, "Properties");
        assert!(h.query_by_label("Greatest").is_some());
    }

    /// FP-VIEW-3.6: the count is the model's alone, also of the next one, and hiding the board
    /// does not change it.
    #[test]
    fn the_triangles_of_the_model_are_counted() {
        let mut h = window([1500.0, 950.0], "0603");
        let made = |package: &str| {
            let spec = Spec::from_toml(&format!("jedec = \"{package}\"")).expect("a spec");
            let example = [("resistance".to_owned(), EXAMPLE_RESISTANCE.to_owned())].into();
            let made = generate_with(&spec, Pick::Nom, &example, &Settings::default());
            let wrl = export::wrl::write(&made.expect("generates").model);
            let read = read_bytes(wrl.as_bytes(), ModelFormat::Wrl).expect("a model");
            read.meshes.iter().map(|m| m.indices.len() / 3).sum()
        };
        let small = triangles_text(made("0603"));
        let label = h.get_by_label(&small).rect();
        let window = h.ctx.content_rect();
        assert!(label.bottom() > window.bottom() - 30.0, "{label}");
        click(&mut h, "Show Models");
        assert!(h.query_by_label(&small).is_some());
        assert!(h.state_mut().open_listed("MS-012-AA"));
        h.run_steps(4);
        let large = triangles_text(made("MS-012-AA"));
        assert_ne!(small, large);
        assert!(h.query_by_label(&large).is_some(), "{large}");
        assert!(h.query_by_label(&small).is_none());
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
        let spec = "#VRML model to follow\njedec = \"0603\"\n";
        app.open_bytes("a.toml", format!("\u{feff}{spec}").into_bytes());
        assert_eq!(app.spec_text, spec);
        assert!(app.supplied.is_none());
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
        // FP-SUP-1.1: a ZIP archive is told by what is in it.
        let packed = pcb_scene3d::archive::pack_step("part", b"ISO-10303-21;").expect("packs");
        let mut app = ViewerApp::open(None);
        app.open_files(vec![("part.zip".to_owned(), Ok(packed)), spec()]);
        assert_eq!(app.source, "part.toml");
        assert_eq!(app.supplied.as_ref().expect("a model").0, "part.zip");
        // One that cannot be read is said, and the others open.
        let mut app = ViewerApp::open(None);
        let lost = ("part.step".to_owned(), Err("gone".to_owned()));
        app.open_files(vec![lost, spec()]);
        assert_eq!(app.source, "part.toml");
        assert_eq!(app.notes, ["part.step: gone"]);
    }
}
