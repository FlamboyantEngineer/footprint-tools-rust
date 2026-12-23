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

/// One of several. The row offers the way back to the `usual` one.
pub(crate) fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    row: PropertyRow<'_>,
    now: &mut T,
    usual: T,
    all: &[(T, &str)],
) {
    // Many names of unlike length do not fit in equal shares.
    let equal = all.len() < 5;
    let shown = own(row, now, usual).show(ui, |ui| {
        ui.add(
            SegmentedChoice::new(now, all.iter().copied())
                .size(Size::Sm)
                .equal(equal),
        );
    });
    if shown.reset {
        *now = usual;
    }
}

fn own<'a, T: Copy + PartialEq>(row: PropertyRow<'a>, now: &T, usual: T) -> PropertyRow<'a> {
    row.overridden(*now != usual).resettable(true)
}

/// A count with buttons for one more and one less; the new one, when it was changed.
pub(crate) fn count(ui: &mut egui::Ui, label: &str, now: u64) -> Option<u64> {
    let mut value = i64::try_from(now).ok().map(Decimal::from);
    let shown = PropertyRow::new(label).show(ui, |ui| {
        let field = NumberField::new(label, &mut value).min(1).max(2500).step(1);
        numbers(ui, field)
    });
    let count = value.and_then(|v| v.to_scaled(0));
    count
        .filter(|_| shown.inner)
        .and_then(|v| u64::try_from(v).ok())
}

/// A length in millimetres from `least` to `most`.
pub(crate) fn length(ui: &mut egui::Ui, label: &str, now: &mut f64, [least, most]: [f64; 2]) {
    let decimal = |v: f64| number(v).parse::<Decimal>().ok();
    let mut value = decimal(*now);
    let changed = PropertyRow::new(label).unit("mm").show(ui, |ui| {
        let mut field = NumberField::new(label, &mut value).step(Decimal::from_scaled(5, 2));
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
    let row = PropertyRow::new(label)
        .overridden(own.is_some())
        .resettable(true);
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
    if shown.reset {
        *own = None;
    }
}
