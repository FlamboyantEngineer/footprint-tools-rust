//! The surfaces of the pins that solder can wet, and what their colors mean.

use std::collections::BTreeSet;

use eframe::egui;
use egui::{Color32, RichText};
use footprint_tools::elements::{Surface, SurfaceClass};
use rusty_components::Theme;

/// The wettable surfaces of the package shown.
#[derive(Default)]
pub(crate) struct Wetting {
    /// Whether the 3D view has them in place of the package as it looks.
    pub shown: bool,
    /// Those in the 3D view; none when it has the package as it looks.
    pub surfaces: Vec<Surface>,
}

impl Wetting {
    /// The classes that the package has, with the area of each on the `selected` pins, or on all of them
    /// when none is selected.
    pub(crate) fn areas(&self, selected: &BTreeSet<String>) -> Vec<(SurfaceClass, f64)> {
        let has = |class: &SurfaceClass| self.surfaces.iter().any(|s| s.class() == *class);
        let area = |class: SurfaceClass| {
            let own = self.surfaces.iter().filter(|s| s.class() == class);
            let own = own.filter(|s| selected.is_empty() || selected.contains(&s.pin));
            (class, own.map(Surface::area).sum())
        };
        let all = SurfaceClass::ALL.into_iter().filter(has);
        all.map(area).collect()
    }

    /// Draws the legend over the bottom right corner of `view`.
    pub(crate) fn legend(&self, ui: &egui::Ui, view: egui::Rect, selected: &BTreeSet<String>) {
        let rows = self.areas(selected);
        if rows.is_empty() {
            return;
        }
        let whose = match (selected.first(), selected.len()) {
            (None, _) => "All pins".to_owned(),
            (Some(pin), 1) => format!("Pin {pin}"),
            (Some(_), n) => format!("{n} pins"),
        };
        let theme = Theme::of(ui);
        egui::Area::new(ui.scope_id().with("wettable-legend"))
            .order(egui::Order::Middle)
            .movable(false)
            .interactable(false)
            .constrain_to(view)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(egui::Align2::RIGHT_BOTTOM.pos_in_rect(&view.shrink(10.0)))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(theme.surface())
                    .stroke(egui::Stroke::new(1.0, theme.border()))
                    .corner_radius(4)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        let text = |t: String| {
                            egui::Label::new(RichText::new(t).size(12.0)).selectable(false)
                        };
                        egui::Grid::new("wettable-classes")
                            .num_columns(3)
                            .spacing([8.0, 4.0])
                            .show(ui, |ui| {
                                ui.label("");
                                ui.add(text(whose));
                                ui.add(text("mm²".to_owned()));
                                ui.end_row();
                                for (class, area) in rows {
                                    let [r, g, b, _] =
                                        class.color().map(|v| (v * 255.0).round() as u8);
                                    let size = egui::Vec2::splat(12.0);
                                    let (swatch, _) =
                                        ui.allocate_exact_size(size, egui::Sense::hover());
                                    let color = Color32::from_rgb(r, g, b);
                                    ui.painter().rect_filled(swatch, 2.0, color);
                                    ui.add(text(class.label().to_owned()));
                                    ui.add(text(format!("{area:.3}")));
                                    ui.end_row();
                                }
                            });
                    });
            });
    }
}
