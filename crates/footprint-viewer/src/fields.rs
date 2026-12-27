//! Rows of the property panel.

use eframe::egui;
use rusty_components::{
    ColorField, Decimal, Density, LabelLayout, NumberField, PropertyRow, SegmentedChoice, Size,
};

/// A number without needless zeros.
pub(crate) fn number(v: f64) -> String {
    let text = format!("{v:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// One of several. The row is marked while it is not the `usual` one.
pub(crate) fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    row: PropertyRow<'_>,
    now: &mut T,
    usual: T,
    all: &[(T, &str)],
) {
    // Many names of unlike length do not fit in equal shares.
    let equal = all.len() < 5;
    row.overridden(*now != usual).show(ui, |ui| {
        ui.add(
            SegmentedChoice::new(now, all.iter().copied())
                .size(Size::Sm)
                .equal(equal),
        );
    });
}

/// A count from `least` to `most` with buttons for one more and one less; the new one, when it was
/// changed.
pub(crate) fn count(
    ui: &mut egui::Ui,
    label: &str,
    now: u64,
    [least, most]: [i64; 2],
) -> Option<u64> {
    let mut value = i64::try_from(now).ok().map(Decimal::from);
    let shown = PropertyRow::new(label).show(ui, |ui| {
        let field = (NumberField::new(label, &mut value).min(least).max(most)).step(1);
        numbers(ui, field)
    });
    let count = value.and_then(|v| v.to_scaled(0));
    count
        .filter(|_| shown.inner)
        .and_then(|v| u64::try_from(v).ok())
}

/// A length in millimetres from `least` to `most`.
pub(crate) fn length(ui: &mut egui::Ui, label: &str, now: &mut f64, range: [f64; 2]) {
    length_in(ui, PropertyRow::new(label), label, now, range);
}

/// The same for a length that is the `usual` one while nobody chose another. The row is marked then.
pub(crate) fn own_length(
    ui: &mut egui::Ui,
    label: &str,
    own: &mut Option<f64>,
    usual: f64,
    range: [f64; 2],
) {
    let mut now = own.unwrap_or(usual);
    let before = now;
    let row = PropertyRow::new(label).overridden(own.is_some());
    length_in(ui, row, label, &mut now, range);
    if (now - before).abs() > 1e-9 {
        *own = ((now - usual).abs() > 1e-9).then_some(now);
    }
}

fn length_in(
    ui: &mut egui::Ui,
    row: PropertyRow<'_>,
    label: &str,
    now: &mut f64,
    [least, most]: [f64; 2],
) {
    let decimal = |v: f64| number(v).parse::<Decimal>().ok();
    let mut value = decimal(*now);
    // One press goes as far as suits the size that it has. Any other size can be typed.
    let steps = [(0.05, (5, 2)), (0.01, (1, 2))];
    let on = |(step, _): &(f64, _)| ((*now / step).round() * step - *now).abs() < 1e-6;
    let (step, places) = steps.into_iter().find(on).map_or((1, 3), |s| s.1);
    let changed = row.unit("mm").show(ui, |ui| {
        let mut field =
            NumberField::new(label, &mut value).increment(Decimal::from_scaled(step, places));
        if let (Some(least), Some(most)) = (decimal(least), decimal(most)) {
            field = field.min(least).max(most).scale(3);
        }
        numbers(ui, field)
    });
    if changed.inner
        && let Some(v) = value.and_then(|v| v.to_string().parse().ok())
    {
        *now = v;
    }
}

fn numbers(ui: &mut egui::Ui, field: NumberField<'_>) -> bool {
    let shown = (field.show_stepper(true).size(Size::Sm))
        .label_layout(LabelLayout::ControlOnly)
        .density(Density::Compact)
        .width(ui.available_width())
        .show(ui);
    shown.response.changed()
}

/// A color as `#rrggbb`: the `own` one, or else the one `made`.
pub(crate) fn color(ui: &mut egui::Ui, label: &str, own: &mut Option<String>, made: &str) {
    let mut value = own.clone().or_else(|| Some(made.to_owned()));
    let row = PropertyRow::new(label).overridden(own.is_some());
    let shown = row.show(ui, |ui| {
        ColorField::new(label, &mut value)
            .label_layout(LabelLayout::ControlOnly)
            .density(Density::Compact)
            .size(Size::Sm)
            .show(ui)
            .changed
    });
    if shown.inner {
        *own = value;
    }
}
