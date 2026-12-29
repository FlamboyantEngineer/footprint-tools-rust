//! The list of layers over the top right corner of a view.

use std::sync::Arc;

use ecad_draw::LayerKind;
use ecad_egui::legend::{LegendOptions, layer_legend_with};
use ecad_egui::{DrawingView, Scene3dView, scene_legend_within};
use ecad_model::Board;
use eframe::egui;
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

/// Shows `add` in a frame that `area` holds in a corner of `view`.
pub(crate) fn framed(
    ui: &egui::Ui,
    view: egui::Rect,
    corner: egui::Align2,
    area: egui::Area,
    margin: i8,
    add: impl FnOnce(&mut egui::Ui),
) {
    let theme = Theme::of(ui);
    area.order(egui::Order::Middle)
        .movable(false)
        .constrain_to(view)
        .pivot(corner)
        .fixed_pos(corner.pos_in_rect(&view.shrink(10.0)))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme.surface())
                .stroke(egui::Stroke::new(1.0, theme.border()))
                .corner_radius(4)
                .inner_margin(margin)
                .show(ui, add);
        });
}

/// Draws a list over `view`. `list` is given how high its rows can be.
fn over(ui: &egui::Ui, view: egui::Rect, id: &str, list: impl FnOnce(&mut egui::Ui, f32)) {
    let area = egui::Area::new(ui.scope_id().with(id));
    framed(ui, view, egui::Align2::RIGHT_TOP, area, 2, |ui| {
        ui.set_width(width(view));
        Disclosure::new("Layers", "Layers")
            .indicator_position(IndicatorPosition::End)
            .default_expanded(true)
            .show(ui, |ui| list(ui, (view.height() - 100.0).max(32.0)));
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

/// The layers of the scene.
pub(crate) fn scene(ui: &egui::Ui, rect: egui::Rect, view: &mut Scene3dView, board: &Board) {
    over(ui, rect, "layers-3d", |ui, height| {
        scene_legend_within(ui, view, board, height);
    });
}
