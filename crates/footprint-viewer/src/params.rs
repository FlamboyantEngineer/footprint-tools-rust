//! The parameters of the package shown, to change without writing the spec by hand.

use std::collections::BTreeMap;

use eframe::egui;
use footprint_tools::dim::{Dim, Qualifier};
use footprint_tools::spec::{Color, Family, Finish, Form};
use footprint_tools::{Spec, Table};

/// The parameters of a spec that reads.
#[derive(Default)]
pub(crate) struct Params {
    /// The spec, with its family and its table after the built-in outline.
    now: Option<(Spec, Family, Table)>,
    /// Texts being typed, by field, until they are left.
    drafts: BTreeMap<String, String>,
    /// Colours of the generated body and leads.
    pub made: [[u8; 3]; 2],
}

const PICKS: [&str; 3] = ["min", "nom", "max"];

fn number(v: f64) -> String {
    let text = format!("{v:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A field, which is empty or a number.
fn read(text: &str) -> Result<Option<f64>, &'static str> {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(Some(v)),
        _ => Err("not a number"),
    }
}

impl Params {
    /// Follows the spec; a new `package` drops what was being typed.
    pub fn follow(&mut self, spec: Option<&Spec>, package: bool) {
        self.now = spec.and_then(|s| {
            let (family, table, _) = s.resolved().ok()?;
            Some((s.clone(), family, table))
        });
        if package {
            self.drafts.clear();
        }
    }

    /// Shows the fields; the changed spec, when one was changed.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Spec> {
        let (spec, family, table) = self.now.clone()?;
        let mut changed = None;
        ui.label(egui::RichText::new("Dimensions, mm").strong())
            .on_hover_text("An empty row has its usual value");
        self.dimensions(ui, &spec, &family, &table, &mut changed);
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Type").strong());
        self.family(ui, &spec, &family, &mut changed);
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Look").strong());
        self.look(ui, &spec, &family, &mut changed);
        // The next key counts from here, though the footprint waits for a pause.
        if changed.is_some() {
            self.follow(changed.as_ref(), false);
        }
        changed
    }

    /// A text field that keeps what is typed, right or wrong, until it is left. The new text.
    fn text(&mut self, ui: &mut egui::Ui, key: &str, now: &str, width: f32) -> Option<String> {
        let mut text = self.drafts.get(key).map_or(now, String::as_str).to_owned();
        let field = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id_salt(key)
                .min_size(egui::vec2(width, 0.0))
                .desired_width(width),
        );
        if field.lost_focus() {
            self.drafts.remove(key);
        }
        if !field.changed() {
            return None;
        }
        self.drafts.insert(key.to_owned(), text.clone());
        Some(text)
    }

    fn dimensions(
        &mut self,
        ui: &mut egui::Ui,
        spec: &Spec,
        family: &Family,
        table: &Table,
        changed: &mut Option<Spec>,
    ) {
        egui::Grid::new("dimensions").num_columns(5).show(ui, |ui| {
            ui.label("");
            ui.label("");
            for name in PICKS {
                ui.weak(name);
            }
            ui.end_row();
            for row in family.rows() {
                // The spec may have it under the datasheet's symbol.
                let symbol = (spec.aliases.get(row.symbol)).map_or(row.symbol, String::as_str);
                let given = table.get(symbol).copied();
                ui.monospace(symbol).on_hover_text(row.label);
                ui.scope(|ui| {
                    ui.set_max_width(108.0);
                    let label = egui::Label::new(egui::RichText::new(row.label).small()).truncate();
                    ui.add(label).on_hover_text(row.label);
                });
                let values = given.map_or([None; 3], |d| [d.min, d.nom, d.max]);
                let mut next = values;
                let mut typed = false;
                for (k, value) in values.iter().enumerate() {
                    let key = format!("{symbol} {}", PICKS[k]);
                    let now = value.map(number).unwrap_or_default();
                    let text = self.text(ui, &key, &now, 54.0);
                    typed |= text.is_some();
                    if let Some(Ok(v)) = text.as_deref().map(read) {
                        next[k] = v;
                    }
                }
                ui.end_row();
                if typed && next != values {
                    let mut s = spec.clone();
                    set(&mut s, symbol, next);
                    *changed = Some(s);
                }
            }
        });
    }

    /// The counts, switches and prefix of the family, whichever it has.
    fn family(
        &mut self,
        ui: &mut egui::Ui,
        spec: &Spec,
        family: &Family,
        changed: &mut Option<Spec>,
    ) {
        let Ok(serde_json::Value::Object(fields)) = serde_json::to_value(family) else {
            return;
        };
        let mut next = fields.clone();
        egui::Grid::new("family").num_columns(2).show(ui, |ui| {
            for (name, value) in &fields {
                let label = match name.as_str() {
                    "type" => "family".to_owned(),
                    "pins_x" => "pins, left and right".to_owned(),
                    "pins_y" => "pins, top and bottom".to_owned(),
                    "cols" => "columns".to_owned(),
                    other => other.replace('_', " "),
                };
                ui.label(label);
                match value {
                    serde_json::Value::String(now) if name == "type" => {
                        ui.monospace(now);
                    }
                    serde_json::Value::String(now) => {
                        if let Some(text) = self.text(ui, name, now, 90.0) {
                            next.insert(name.clone(), text.trim().into());
                        }
                    }
                    serde_json::Value::Bool(now) => {
                        let mut on = *now;
                        if ui.checkbox(&mut on, "").changed() {
                            next.insert(name.clone(), on.into());
                        }
                    }
                    serde_json::Value::Number(now) => {
                        let mut count = now.as_u64().unwrap_or_default();
                        let field = egui::DragValue::new(&mut count).range(1..=2500).speed(0.1);
                        if ui.add(field).changed() {
                            next.insert(name.clone(), count.into());
                        }
                    }
                    _ => {}
                }
                ui.end_row();
            }
        });
        if next != fields
            && let Ok(family) = serde_json::from_value(serde_json::Value::Object(next))
        {
            let mut s = spec.clone();
            s.family = Some(family);
            *changed = Some(s);
        }
    }

    fn look(
        &mut self,
        ui: &mut egui::Ui,
        spec: &Spec,
        family: &Family,
        changed: &mut Option<Spec>,
    ) {
        let mut body = spec.body.clone();
        egui::Grid::new("look").num_columns(2).show(ui, |ui| {
            let forms = Form::of(family);
            if !forms.is_empty() {
                let all: Vec<(Form, &str)> = forms.iter().map(|f| (*f, form(*f))).collect();
                choice(ui, "form", &mut body.form, &all);
            }
            if let Family::Radial { prefix, .. } = family
                && prefix.starts_with("LED")
            {
                let all = [
                    (Finish::Diffused, "diffused"),
                    (Finish::Clear, "clear"),
                    (Finish::Opaque, "opaque"),
                ];
                choice(ui, "lens", &mut body.finish, &all);
            }
            color(ui, "body color", &mut body.color, self.made[0]);
            color(ui, "lead color", &mut body.lead_color, self.made[1]);
            if matches!(family, Family::Axial { prefix, .. } | Family::Melf { prefix } if prefix.starts_with("RES"))
            {
                ui.label("bands");
                let now = match &body.bands {
                    None => String::new(),
                    Some(all) if all.is_empty() => "none".to_owned(),
                    Some(all) => (all.iter())
                        .map(|c| match c {
                            Color::Hex(name) => name.clone(),
                            Color::Components(_) => "?".to_owned(),
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                ui.horizontal(|ui| {
                    if let Some(text) = self.text(ui, "bands", &now, 170.0) {
                        body.bands = bands(&text);
                    }
                })
                .response
                .on_hover_text("Empty: from the resistance. \"none\", or colors such as red, violet, gold.");
                ui.end_row();
            }
        });
        if body != spec.body {
            let mut s = spec.clone();
            s.body = body;
            *changed = Some(s);
        }
    }
}

/// Gives the row `symbol` of the spec these values in millimetres; without any, the outline's
/// come back.
fn set(spec: &mut Spec, symbol: &str, [min, nom, max]: [Option<f64>; 3]) {
    if [min, nom, max] == [None; 3] {
        spec.dims.0.remove(symbol);
        return;
    }
    let unit = spec.units.to_mm();
    let own = |v: Option<f64>| v.map(|v| (v / unit * 1e6).round() / 1e6);
    let qualifier = if min.is_none() && max.is_none() {
        Qualifier::Basic
    } else {
        Qualifier::Toleranced
    };
    let dim = Dim {
        min: own(min),
        nom: own(nom),
        max: own(max),
        qualifier,
    };
    spec.dims.set(symbol, dim);
}

fn bands(text: &str) -> Option<Vec<Color>> {
    match text.trim() {
        "" => None,
        "none" => Some(Vec::new()),
        all => Some(
            all.split([',', ' '])
                .filter(|c| !c.is_empty())
                .map(|c| Color::Hex(c.to_owned()))
                .collect(),
        ),
    }
}

fn form(f: Form) -> &'static str {
    match f {
        Form::DogBone => "dog bone",
        Form::Cylinder => "cylinder",
        Form::Glass => "glass",
        Form::Can => "can",
        Form::Dome => "dome",
        Form::FlatTop => "flat top",
        Form::SideView => "side view",
    }
}

/// One of several, or the usual one.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    now: &mut Option<T>,
    all: &[(T, &str)],
) {
    ui.label(label);
    let name = |v: Option<T>| {
        let own = all.iter().find(|(t, _)| Some(*t) == v);
        own.map_or("usual", |(_, name)| *name)
    };
    egui::ComboBox::from_id_salt(label)
        .selected_text(name(*now))
        .show_ui(ui, |ui| {
            ui.selectable_value(now, None, "usual");
            for (value, name) in all {
                ui.selectable_value(now, Some(*value), *name);
            }
        });
    ui.end_row();
}

/// A colour of its own, or the usual one, which is `made` until then.
fn color(ui: &mut egui::Ui, label: &str, now: &mut Option<Color>, made: [u8; 3]) {
    ui.label(label);
    ui.horizontal(|ui| {
        let mut rgb = (now.as_ref().and_then(Color::rgba)).map_or(made, bytes);
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *now = Some(Color::Hex(format!(
                "#{:02x}{:02x}{:02x}",
                rgb[0], rgb[1], rgb[2]
            )));
        }
        if now.is_some() && ui.small_button("Usual").clicked() {
            *now = None;
        }
    });
    ui.end_row();
}

/// The colour in sRGB bytes.
pub(crate) fn bytes(c: [f32; 4]) -> [u8; 3] {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "within 0 to 255"
    )]
    [c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_read() {
        assert_eq!(read(" 1,5 "), Ok(Some(1.5)));
        assert_eq!(read(""), Ok(None));
        for wrong in ["1.5.", "-", "x", "nan", "inf"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert_eq!(
            [number(2.54), number(3.0), number(0.6350)],
            ["2.54", "3", "0.635"]
        );
        assert_eq!(bands("none"), Some(Vec::new()));
        assert_eq!(bands(" "), None);
        assert_eq!(bands("red, violet gold").expect("three").len(), 3);
    }

    /// FP-VIEW-2.8: in the unit of the spec; an emptied row is the outline's again.
    #[test]
    fn a_row_is_written_to_the_spec() {
        let mut s = Spec::from_toml("jedec = \"0603\"\nunits = \"mil\"").expect("a spec");
        let usual = s.resolved().expect("resolves").1;
        set(&mut s, "L", [None, Some(2.54), None]);
        assert_eq!(s.dims.get("L"), Some(&Dim::basic(100.0)));
        let again = Spec::from_toml(&s.to_toml().expect("writes")).expect("reads");
        let l = again.resolved().expect("resolves").1.get("L").copied();
        assert!((l.expect("a length").nominal() - 2.54).abs() < 1e-9);
        set(&mut s, "L", [None; 3]);
        assert_eq!(s.resolved().expect("resolves").1, usual);
    }
}
