//! The list of layers over the top right corner of a view.

use std::sync::Arc;

use ecad_draw::LayerKind;
use ecad_egui::legend::{LayerAction, LayerList, LegendOptions, ListedLayer, layer_legend_with};
use ecad_egui::{DrawingView, Scene3dView};
use ecad_model::Board;
use eframe::egui;
use egui::Color32;
use pcb_scene3d::SceneLayer;
use rusty_components::{Disclosure, IndicatorPosition, Theme};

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

/// Draws a list over `view`. `list` is given how high its rows can be.
fn over(ui: &egui::Ui, view: egui::Rect, id: &str, list: impl FnOnce(&mut egui::Ui, f32)) {
    let theme = Theme::of(ui);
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
                        .show(ui, |ui| list(ui, (view.height() - 100.0).max(32.0)));
                });
        });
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

/// The layers of the footprint.
pub(crate) fn drawing(ui: &egui::Ui, rect: egui::Rect, view: &mut DrawingView) {
    over(ui, rect, "layers-2d", |ui, height| {
        let options = LegendOptions {
            max_height: Some(height),
            plain: true,
            ..LegendOptions::default()
        };
        layer_legend_with(ui, view, options);
    });
}

/// Hides the paste of a new view, which covers the finish of the pads.
pub(crate) fn first_scene_layers(view: &mut Scene3dView) {
    for paste in [SceneLayer::TopPaste, SceneLayer::BottomPaste] {
        view.layers.set(paste, false);
    }
}

/// Draws the meshes of the package in other colors, given in their order. Nothing is loaded again.
pub(crate) fn color(view: &mut Scene3dView, colors: impl IntoIterator<Item = [f32; 4]>) {
    let mut data = view.data().clone();
    let package = Arc::make_mut(&mut data)
        .meshes
        .iter_mut()
        .filter(|m| m.component.is_some());
    for (mesh, color) in package.zip(colors) {
        mesh.color = color;
    }
    view.set_data(data);
}

/// The layers of the scene. `package` is the color of the package in the list, where it is not that of
/// its first mesh.
pub(crate) fn scene(
    ui: &egui::Ui,
    rect: egui::Rect,
    view: &mut Scene3dView,
    board: &Board,
    package: Option<[f32; 4]>,
) {
    let layers = view.layer_rows();
    let rows = layers.iter().map(|row| {
        let own = package.filter(|_| row.layer == SceneLayer::Models);
        let own = own.map(|c| c.map(|v| (v * 255.0).round() as u8));
        ListedLayer {
            key: row.layer.id().to_owned(),
            name: row.layer.label(board),
            color: own.map_or(row.color, |[r, g, b, _]| Color32::from_rgb(r, g, b)),
            shown: row.visible,
            active: false,
        }
    });
    let rows: Vec<ListedLayer> = rows.collect();
    over(ui, rect, "layers-3d", |ui, height| {
        match LayerList::new(&rows).max_height(height).show(ui) {
            Some(LayerAction::ShowAll) => view.layers.set_all(true),
            Some(LayerAction::HideAll) => view.layers.set_all(false),
            Some(LayerAction::Only(i)) => view.layers.isolate(layers[i].layer),
            Some(LayerAction::Toggle(i) | LayerAction::Activate(i)) => {
                view.layers.set(layers[i].layer, !layers[i].visible);
            }
            _ => {}
        }
    });
}
