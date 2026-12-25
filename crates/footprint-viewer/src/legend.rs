//! The list of layers over the top right corner of a view: each has an eye that shows or hides
//! it, its color and its name.

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_draw::LayerKind;
use ecad_egui::{DrawingView, Scene3dData, Scene3dView};
use eframe::egui;
use egui::{Color32, RichText};
use rusty_components::{
    Button, Disclosure, Glyph, IndicatorPosition, Menu, MenuItem, Size, Theme, Variant,
};

/// One layer of a view.
struct Row {
    name: String,
    color: Color32,
    shown: bool,
    /// Whether it is drawn over the others.
    active: bool,
}

/// What was asked of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Every layer shown, or none.
    All(bool),
    /// A layer shown or hidden.
    Turn(usize),
    /// A click on the name.
    Name(usize),
    /// Only this layer.
    Only(usize),
}

/// How wide the list is over a view.
fn width(view: egui::Rect) -> f32 {
    (view.width() * 0.48).min(218.0)
}

/// What the list leaves of a view beside it.
pub(crate) fn beside(view: egui::Rect) -> egui::Rect {
    // The distance to the edge and the frame of the list, and as much again as a gap.
    egui::Rect::from_min_max(
        view.min,
        egui::pos2(view.max.x - width(view) - 24.0, view.max.y),
    )
}

/// Draws the list over `view`.
fn show(ui: &egui::Ui, view: egui::Rect, id: &str, rows: &[Row]) -> Option<Asked> {
    let theme = Theme::of(ui);
    let mut asked = None;
    egui::Area::new(ui.scope_id().with(id))
        .order(egui::Order::Middle)
        .movable(false)
        .constrain_to(view)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::Align2::RIGHT_TOP.pos_in_rect(&view.shrink(10.0)))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme.surface())
                .stroke(egui::Stroke::new(1.0, theme.border()))
                .corner_radius(4)
                .inner_margin(2)
                .show(ui, |ui| {
                    ui.set_width(width(view));
                    Disclosure::new("Layers", "Layers")
                        .indicator_position(IndicatorPosition::End)
                        .default_expanded(true)
                        .show(ui, |ui| asked = list(ui, view.height() - 132.0, rows));
                });
        });
    asked
}

fn list(ui: &mut egui::Ui, height: f32, rows: &[Row]) -> Option<Asked> {
    let mut asked = None;
    ui.horizontal(|ui| {
        for (label, on) in [("Show all", true), ("Hide all", false)] {
            let button = Button::new(label).variant(Variant::Ghost).size(Size::Xs);
            let of_use = rows.iter().any(|r| r.shown != on);
            if ui.add_enabled(of_use, button).clicked() {
                asked = Some(Asked::All(on));
            }
        }
    });
    let count = rows.iter().filter(|r| r.shown).count();
    egui::ScrollArea::vertical()
        .max_height(height.max(32.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, row) in rows.iter().enumerate() {
                ui.horizontal(|ui| {
                    let glyph = if row.shown {
                        Glyph::Eye
                    } else {
                        Glyph::EyeSlash
                    };
                    let eye = Button::icon(glyph, format!("{} visibility", row.name));
                    let eye = ui.add(eye.variant(Variant::Ghost).size(Size::Xs));
                    if eye.clicked() {
                        asked = Some(Asked::Turn(i));
                    }
                    let (swatch, color) =
                        ui.allocate_exact_size(egui::Vec2::splat(12.0), egui::Sense::click());
                    ui.painter().rect_filled(swatch, 2.0, row.color);
                    let name = RichText::new(&row.name).size(12.0);
                    let name = ui.selectable_label(row.active, name);
                    if name.clicked() {
                        asked = Some(Asked::Name(i));
                    }
                    let whole = name.union(eye).union(color);
                    egui::Popup::context_menu(&whole)
                        .frame(egui::Frame::NONE)
                        .show(|ui| {
                            Menu::show_inline(ui, Size::Md, |menu| {
                                let only = MenuItem::new("Show only this layer");
                                if menu.add(only.enabled(!row.shown || count > 1)).clicked() {
                                    asked = Some(Asked::Only(i));
                                }
                            });
                        });
                });
            }
        });
    asked
}

/// Shows the courtyard of a new view, and not what only the makers of the board need.
pub(crate) fn first_layers(view: &mut DrawingView) {
    let layers = view.drawing().layers.iter();
    let own = layers.filter_map(|l| match l.kind {
        LayerKind::Courtyard => Some((l.key.clone(), true)),
        LayerKind::SolderMask | LayerKind::SolderPaste | LayerKind::Fabrication => {
            Some((l.key.clone(), false))
        }
        _ => None,
    });
    let own: Vec<(String, bool)> = own.collect();
    view.visible.extend(own);
}

/// The layers of the footprint. A click on a name draws that layer over the others.
pub(crate) fn drawing(ui: &egui::Ui, rect: egui::Rect, view: &mut DrawingView) {
    let keys: Vec<String> = (view.drawing().layers.iter())
        .map(|l| l.key.clone())
        .collect();
    let rows: Vec<Row> = (view.drawing().layers.iter())
        .map(|l| {
            let [r, g, b, _] = l.color.0;
            Row {
                name: l.name.clone(),
                color: Color32::from_rgb(r, g, b),
                shown: view.is_visible(&l.key),
                active: view.active_layer.as_ref() == Some(&l.key),
            }
        })
        .collect();
    match show(ui, rect, "layers-2d", &rows) {
        Some(Asked::All(on)) => view.visible = keys.into_iter().map(|k| (k, on)).collect(),
        Some(Asked::Turn(i)) => {
            view.visible.insert(keys[i].clone(), !rows[i].shown);
        }
        Some(Asked::Name(i)) => view.active_layer = Some(keys[i].clone()),
        Some(Asked::Only(i)) => {
            view.active_layer = Some(keys[i].clone());
            let each = keys.into_iter().enumerate();
            view.visible = each.map(|(k, key)| (key, k == i)).collect();
        }
        None => {}
    }
}

/// The layers of a 3D scene from the package down to the back of the board, by the names that
/// the scene has for them.
const SCENE: [(&str, &str); 11] = [
    (PACKAGE, "Package"),
    ("board", "Board"),
    ("top_paste", "Top solder paste"),
    ("top_silkscreen", "Top silkscreen"),
    ("top_soldermask", "Top solder mask"),
    ("top_copper", "Top copper"),
    ("bottom_copper", "Bottom copper"),
    ("bottom_soldermask", "Bottom solder mask"),
    ("bottom_silkscreen", "Bottom silkscreen"),
    ("bottom_paste", "Bottom solder paste"),
    ("vias", "Vias & holes"),
];
const PACKAGE: &str = "package";

/// The scene of the 3D view with the layers that are shown of it.
pub(crate) struct Layers {
    whole: Arc<Scene3dData>,
    /// For each mesh its layer, and one that has to be shown as well: the relief of the solder
    /// mask lies on copper.
    meshes: Vec<(&'static str, Option<&'static str>)>,
    /// Kept from one package to the next.
    shown: BTreeMap<&'static str, bool>,
    /// The color of the package in the list, where it is not that of its first mesh.
    pub package: Option<[f32; 4]>,
}

impl Layers {
    /// Paste covers the finish of the pads, so it is off at first.
    pub(crate) fn new() -> Self {
        let shown = SCENE.map(|(layer, _)| (layer, !layer.ends_with("_paste")));
        Self {
            whole: Arc::default(),
            meshes: Vec::new(),
            shown: shown.into_iter().collect(),
            package: None,
        }
    }

    /// Takes another scene, and gives what is shown of it.
    pub(crate) fn follow(
        &mut self,
        scene: &pcb_scene3d::Scene,
        whole: Scene3dData,
    ) -> Arc<Scene3dData> {
        // Those without triangles are not in the data; the meshes of models come after them.
        let mut board = scene.meshes.iter().filter(|m| !m.is_empty());
        let known = |id: &str| {
            let layer = SCENE.iter().find(|(layer, _)| *layer == id);
            layer.map_or("board", |(layer, _)| layer)
        };
        let models = whole.meshes.iter().map(|m| m.component.is_some());
        let layers = models.map(|model| {
            if model {
                return (PACKAGE, None);
            }
            board.next().map_or(("board", None), |m| {
                (known(m.layer_id()), m.requires_layer())
            })
        });
        self.meshes = layers.collect();
        self.whole = Arc::new(whole);
        self.visible()
    }

    /// The whole scene, hidden layers included.
    pub(crate) fn whole(&self) -> &Scene3dData {
        &self.whole
    }

    /// Draws the meshes of the package in other colors, given in their order, and gives what is shown.
    /// Nothing is loaded again.
    pub(crate) fn color(&mut self, colors: impl Iterator<Item = [f32; 4]>) -> Arc<Scene3dData> {
        let whole = Arc::make_mut(&mut self.whole);
        let package = whole.meshes.iter_mut().filter(|m| m.component.is_some());
        for (mesh, color) in package.zip(colors) {
            mesh.color = color;
        }
        self.visible()
    }

    fn visible(&self) -> Arc<Scene3dData> {
        let on = |layer: &str| self.shown.get(layer).copied().unwrap_or(true);
        let mut keep = (self.meshes.iter()).map(|(layer, on_it)| on(layer) && on_it.is_none_or(on));
        Arc::new(self.whole.filtered(|_| keep.next().unwrap_or(true)))
    }

    /// The layers that the scene has. A click on a name does the same as one on the eye.
    pub(crate) fn show(&mut self, ui: &egui::Ui, rect: egui::Rect, view: &mut Scene3dView) {
        let (mut keys, mut rows) = (Vec::new(), Vec::new());
        for (layer, name) in SCENE {
            let first = self.meshes.iter().position(|(own, _)| *own == layer);
            let Some(mesh) = first.and_then(|i| self.whole.meshes.get(i)) else {
                continue;
            };
            let color = (self.package.filter(|_| layer == PACKAGE)).unwrap_or(mesh.color);
            let [r, g, b, _] = color.map(|v| (v * 255.0).round() as u8);
            keys.push(layer);
            rows.push(Row {
                name: name.to_owned(),
                color: Color32::from_rgb(r, g, b),
                shown: self.shown.get(layer).copied().unwrap_or(true),
                active: false,
            });
        }
        let Some(asked) = show(ui, rect, "layers-3d", &rows) else {
            return;
        };
        for (i, key) in keys.into_iter().enumerate() {
            let on = match asked {
                Asked::All(on) => on,
                Asked::Only(k) => k == i,
                Asked::Turn(k) | Asked::Name(k) if k == i => !rows[i].shown,
                Asked::Turn(_) | Asked::Name(_) => rows[i].shown,
            };
            self.shown.insert(key, on);
        }
        view.set_data(self.visible());
        ui.ctx().request_repaint();
    }
}
