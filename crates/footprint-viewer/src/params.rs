//! The parameters of the package shown, to change without writing the spec by hand.

use std::collections::BTreeMap;
use std::mem::discriminant;

use eframe::egui;
use footprint_tools::dim::{Dim, Qualifier};
use footprint_tools::jedec::catalog::{self, Mount};
use footprint_tools::kinds::{self, Positions};
use footprint_tools::solid::{Rgba, hex};
use footprint_tools::spec::{Color, Contact, Face, Family, Finish, Form, Inside, Marking};
use footprint_tools::{Spec, Table};
use rusty_components::{Button, Input, PropertyRow, PropertySection, Select, Size, ToggleButton};

use crate::fields::{choice, color, count, length, number};

/// The parameters of a spec that reads.
#[derive(Default)]
pub(crate) struct Params {
    now: Option<Now>,
    /// The table of the outline alone, to go back to.
    usual: Option<Table>,
    /// Texts being typed, by field, until they are left.
    drafts: BTreeMap<String, String>,
    /// Colours of the generated body and leads.
    pub made: [Rgba; 2],
    /// The lines that the generator prints on its own, where the spec has none.
    pub automatic: Vec<Marking>,
    /// The pins of a header by number, removed ones too, and where their pads are.
    pub places: Vec<(String, [f64; 2])>,
    /// The drill of the pins and their pads, on a part with pins through the board.
    pub hole: Option<[Option<f64>; 3]>,
    /// The color of the text on it.
    pub ink: Rgba,
    /// The sides of the body that take markings, the usual one first.
    pub faces: Vec<Face>,
    /// Whether a lead frame and a die can be drawn in it.
    pub takes_inside: bool,
    /// Whether the package stands on its leads, with its die upright.
    pub stands: bool,
    /// What its working part is called, see [`Family::core_name`].
    pub core: &'static str,
    /// The corners of the die, or of that part, when there is one whose size can be set.
    pub die: Option<([f64; 3], [f64; 3])>,
}

/// A spec, with its family and its table after the built-in outline.
struct Now {
    spec: Spec,
    family: Family,
    table: Table,
    /// The kinds of packages that the family makes from the same dimensions, by prefix.
    alike: Vec<(String, &'static str)>,
}

/// The fields of a dimension: what is in an empty one, and what it is.
const PICKS: [(&str, &str); 3] = [("min", "least"), ("nom", "nominal"), ("max", "greatest")];

/// A text field: the name of its draft, its label, what an empty one says, and its width unless it
/// takes the whole row.
#[derive(Clone, Copy)]
struct Line<'a> {
    key: &'a str,
    label: &'a str,
    hint: &'a str,
    width: Option<f32>,
}

/// The most lines of markings that the panel offers to add.
const LINES: usize = 4;

/// The greatest width of the button of a pin.
const PIN: f32 = 40.0;

/// The largest die that the fields take, mm: the package has less room, and says so.
const MOST_DIE: f64 = 100.0;

/// The most spacers that a header takes.
const SPACERS: i64 = 8;

/// The room between the fields of a dimension.
const GAP: f32 = 4.0;

/// How a package with a flange is mounted. A built-in outline gives way to the one that is mounted
/// so, whose leads may be longer; other packages are turned as they are.
fn mounting(
    ui: &mut egui::Ui,
    spec: &Spec,
    [lying, face_down]: [bool; 2],
    changed: &mut Option<Spec>,
) {
    let now = match (lying, face_down) {
        (false, _) => Mount::Upright,
        (true, false) => Mount::Lying,
        (true, true) => Mount::FaceDown,
    };
    let mut next = now;
    let all = [
        (Mount::Upright, "Upright"),
        (Mount::Lying, "Lying"),
        (Mount::FaceDown, "Face down"),
    ];
    let row = PropertyRow::new("Mounting").keywords(["vertical", "horizontal", "tab"]);
    choice(ui, row, &mut next, now, &all);
    if next != now {
        *changed = Some(mounted(spec, next));
    }
}

/// The kinds of packages that the family makes from the same dimensions, by prefix.
fn alike(family: &Family) -> Vec<(String, &'static str)> {
    (kinds::all().iter())
        .filter_map(|k| {
            let other = k.family(Positions::default());
            let same =
                discriminant(&other) == discriminant(family) && other.rows() == family.rows();
            Some((other.prefix().filter(|_| same)?.to_owned(), k.name))
        })
        .collect()
}

/// A choice of those kinds, where there are several; the prefix of another one that was picked.
fn kind(ui: &mut egui::Ui, now: &Now) -> Option<String> {
    let own = now.family.prefix()?;
    if now.alike.len() < 2 {
        return None;
    }
    let mut picked = own.to_owned();
    PropertyRow::new("Kind").show(ui, |ui| {
        let select = Select::new(&mut picked, now.alike.clone())
            .label("Kind")
            .placeholder("Another")
            .size(Size::Sm)
            .width(ui.available_width());
        ui.add(select);
    });
    (picked != own).then_some(picked)
}

/// The spec of the same package, mounted like this.
fn mounted(spec: &Spec, mount: Mount) -> Spec {
    let mut s = spec.clone();
    let turned = (spec.jedec.as_deref()).and_then(|id| catalog::mounted(id, mount));
    if let Some(outline) = turned {
        s.jedec = Some(outline.id.clone());
    }
    let family = match &turned {
        // Only where the spec has its own, such as another number of leads.
        Some(_) => spec.family.clone(),
        None => spec.resolved().ok().map(|r| r.0),
    };
    s.family = family.map(|family| match family {
        Family::Flange { prefix, pins, .. } => Family::Flange {
            prefix,
            pins,
            lying: mount != Mount::Upright,
            face_down: mount == Mount::FaceDown,
        },
        other => other,
    });
    s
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
            Some(Now {
                alike: alike(&family),
                spec: s.clone(),
                family,
                table,
            })
        });
        self.usual = spec.filter(|s| s.jedec.is_some()).and_then(|s| {
            let mut own = s.clone();
            own.dims = Table::default();
            Some(own.resolved().ok()?.1)
        });
        if package {
            self.drafts.clear();
        }
    }

    /// The family of the spec, when it has one.
    pub fn family(&self) -> Option<&Family> {
        self.now.as_ref().map(|now| &now.family)
    }

    /// Shows the sections of the package; the changed spec, when something was changed.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Spec> {
        let now = self.now.take()?;
        let changed = self.sections(ui, &now);
        self.now = Some(now);
        // The next key counts from here, though the footprint waits for a pause.
        if changed.is_some() {
            self.follow(changed.as_ref(), false);
        }
        changed
    }

    fn sections(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Spec> {
        let Now {
            spec,
            family,
            table,
            ..
        } = now;
        let mut changed = None;
        PropertySection::new("Markings").show(ui, |ui| {
            self.markings(ui, spec, &mut changed);
        });
        if matches!(family, Family::Header { .. }) {
            let count = family.positions();
            PropertySection::new("Pins")
                .count(count - spec.pins.missing.len().min(count))
                .description("Click a pin to remove it with its pad, or to put it back. The hole of a socket is closed.")
                .show(ui, |ui| pins_kept(ui, spec, &self.places, &mut changed));
        }
        if let Family::Header { prefix, .. } = family
            && ["HDRV", "HDRSV"].contains(&prefix.as_str())
        {
            PropertySection::new("Spacers")
                .description("Stacked under the housing. Dimension L is how far the pins reach below the board's surface, A3 the height of a spacer.")
                .show(ui, |ui| {
                    let now = spec.body.spacers.unwrap_or(0);
                    let new = count(ui, "Spacers", now.into(), [0, SPACERS]);
                    if let Some(new) = new.and_then(|v| u8::try_from(v).ok()) {
                        let mut s = spec.clone();
                        s.body.spacers = (new > 0).then_some(new);
                        changed = Some(s);
                    }
                });
        }
        if let Some(made) = self.hole {
            PropertySection::new("Holes")
                .meta("mm")
                .description("An emptied field has the size for the pin again.")
                .show(ui, |ui| self.holes(ui, spec, made, &mut changed));
        }
        if self.takes_inside {
            PropertySection::new("Inside")
                .meta("mm")
                .description("An estimate: outline drawings do not show it.")
                .show(ui, |ui| self.inside(ui, spec, &mut changed));
        }
        PropertySection::new("Dimensions")
            .meta("mm")
            .description("Least, nominal and greatest. An emptied row has its usual values again.")
            .show(ui, |ui| {
                self.dimensions(ui, spec, family, table, &mut changed);
            });
        self.family_rows(ui, now, &mut changed);
        PropertySection::new("Look").show(ui, |ui| {
            self.look(ui, spec, family, &mut changed);
        });
        changed
    }

    /// A text field that keeps what is typed, right or wrong, until it is left. The new text.
    fn text(
        &mut self,
        ui: &mut egui::Ui,
        line: Line<'_>,
        now: &str,
        right: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let draft = self.drafts.get(line.key);
        let mut text = draft.map_or(now, String::as_str).to_owned();
        let wrong = !right(&text);
        let input = Input::new(&mut text)
            .id_salt(line.key)
            .label(line.label)
            .placeholder(line.hint)
            .invalid(wrong)
            .size(Size::Sm)
            .width(line.width.unwrap_or_else(|| ui.available_width()));
        let field = ui.add(input);
        if field.lost_focus() {
            self.drafts.remove(line.key);
        }
        if !field.changed() {
            return None;
        }
        self.drafts.insert(line.key.to_owned(), text.clone());
        Some(text)
    }

    /// The lead frame and the die.
    fn inside(&self, ui: &mut egui::Ui, spec: &Spec, changed: &mut Option<Spec>) {
        // What is drawn: whether the frame is, and how contacts are.
        type Shown = Option<(bool, Contact)>;
        const FRAME: Shown = Some((true, Contact::Fork));
        const CORE: Shown = Some((false, Contact::Fork));
        let of = |inside: &Option<Inside>| inside.as_ref().map(|i| (i.leadframe, i.contact));
        let before = of(&spec.inside);
        let mut shown = before;
        let row = PropertyRow::new("Inside").keywords([
            "lead frame",
            "die",
            "paddle",
            "chip",
            "contact",
            "fork",
            "thread",
        ]);
        let (core, choices): (_, &[_]) = match self.core {
            "resistive" => (
                "Element",
                &[(None, "Nothing"), (FRAME, "Resistive element")],
            ),
            "contact" => (
                "Contact",
                &[
                    (None, "Nothing"),
                    (FRAME, "Contacts"),
                    (Some((true, Contact::Simplified)), "Simplified"),
                ],
            ),
            "thread" => ("Thread", &[(None, "Nothing"), (FRAME, "Thread")]),
            "quartz" => (
                "Quartz",
                &[
                    (None, "Nothing"),
                    (CORE, "Quartz"),
                    (FRAME, "Mounts and quartz"),
                ],
            ),
            "pellet" => (
                "Pellet",
                &[
                    (None, "Nothing"),
                    (CORE, "Pellet"),
                    (FRAME, "Frame and pellet"),
                ],
            ),
            _ => (
                "Die",
                &[(None, "Nothing"), (CORE, "Die"), (FRAME, "Frame and die")],
            ),
        };
        choice(ui, row, &mut shown, None, choices);
        let mut next = shown.map(|(leadframe, contact)| Inside {
            leadframe,
            contact,
            ..spec.inside.clone().unwrap_or_default()
        });
        if let (Some(inside), Some((lo, hi))) = (&mut next, self.die) {
            let rounded = |v: f64| (v * 1000.0).round() / 1000.0;
            // On a part that stands, the die does too.
            let (axes, second) = if self.stands {
                ([0, 2, 1], "Z")
            } else {
                ([0, 1, 2], "Y")
            };
            let size = axes.map(|k| rounded(hi[k] - lo[k]));
            let [across, along, _] = axes;
            let at = [across, along].map(|k| rounded(f64::midpoint(lo[k], hi[k])));
            let label = |name: &str| format!("{name}{second}");
            let (mut new_size, mut new_at) = (size, at);
            let least = if self.core == "resistive" {
                0.001
            } else {
                0.05
            };
            let sizes = [
                format!("{core}, along X"),
                label(&format!("{core}, along ")),
                format!("{core} thickness"),
            ];
            for (size, label) in new_size.iter_mut().zip(&sizes) {
                length(ui, label, size, [least, MOST_DIE]);
            }
            let places = [
                format!("{core} center X"),
                label(&format!("{core} center ")),
            ];
            for (at, label) in new_at.iter_mut().zip(&places) {
                length(ui, label, at, [-MOST_DIE, MOST_DIE]);
            }
            let other = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-9);
            if other(&new_size[..2], &size[..2]) {
                inside.die = Some([new_size[0], new_size[1]]);
            }
            if other(&new_size[2..], &size[2..]) {
                inside.die_thickness = Some(new_size[2]);
            }
            if other(&new_at, &at) {
                inside.die_at = Some(new_at);
            }
        }
        if next != spec.inside {
            let mut s = spec.clone();
            s.inside = next;
            *changed = Some(s);
        }
    }

    /// The drill and the pad of the pins, as they were `made`.
    fn holes(
        &mut self,
        ui: &mut egui::Ui,
        spec: &Spec,
        made: [Option<f64>; 3],
        changed: &mut Option<Spec>,
    ) {
        let through = &spec.footprint.through;
        let own = [through.hole, through.slot_length, through.pad];
        let mut next = own;
        let labels = [
            ("Pin drill", "mm"),
            ("Slot length", "round"),
            ("Pad diameter", "mm"),
        ];
        for (k, (label, hint)) in labels.into_iter().enumerate() {
            let field = Line {
                key: label,
                label,
                hint,
                width: None,
            };
            let now = own[k].or(made[k]).map(number).unwrap_or_default();
            let text = PropertyRow::new(label)
                .overridden(own[k].is_some())
                .show(ui, |ui| self.text(ui, field, &now, |t| read(t).is_ok()));
            if let Some(Ok(v)) = text.inner.as_deref().map(read) {
                next[k] = v;
            }
        }
        if next != own {
            let mut s = spec.clone();
            let through = &mut s.footprint.through;
            [through.hole, through.slot_length, through.pad] = next;
            *changed = Some(s);
        }
    }

    fn dimensions(
        &mut self,
        ui: &mut egui::Ui,
        spec: &Spec,
        family: &Family,
        table: &Table,
        changed: &mut Option<Spec>,
    ) {
        let own = spec.form().map_or(&[][..], Form::rows);
        for row in family.rows().iter().chain(own) {
            // The spec may have it under the datasheet's symbol.
            let symbol = (spec.aliases.get(row.symbol)).map_or(row.symbol, String::as_str);
            let given = table.get(symbol).copied();
            let values = given.map_or([None; 3], |d| [d.min, d.nom, d.max]);
            let usual = self.usual.as_ref().and_then(|t| t.get(symbol));
            let usual = usual.map(|d| [d.min, d.nom, d.max]);
            let mut next = values;
            let mut typed = false;
            PropertyRow::new(format!("{symbol}, {}", row.label))
                .overridden(usual.is_some_and(|u| u != values))
                .show(ui, |ui| {
                    let wide = (ui.available_width() - 2.0 * GAP) / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for (k, (hint, which)) in PICKS.into_iter().enumerate() {
                            let field = Line {
                                key: &format!("{symbol} {hint}"),
                                label: &format!("{}, {which}", row.label),
                                hint,
                                width: Some(wide),
                            };
                            let now = values[k].map(number).unwrap_or_default();
                            let text = self.text(ui, field, &now, |t| read(t).is_ok());
                            typed |= text.is_some();
                            if let Some(Ok(v)) = text.as_deref().map(read) {
                                next[k] = v;
                            }
                        }
                    });
                });
            if typed && next != values {
                let mut s = spec.clone();
                set(&mut s, symbol, next);
                *changed = Some(s);
            }
        }
    }

    /// The kind of package, among those with the same dimensions, and the counts, switches and prefix of
    /// the family, whichever it has.
    fn family_rows(&mut self, ui: &mut egui::Ui, now: &Now, changed: &mut Option<Spec>) {
        let Now { spec, family, .. } = now;
        let Ok(serde_json::Value::Object(mut fields)) = serde_json::to_value(family) else {
            return;
        };
        let name = fields.remove("type").unwrap_or_default();
        let mut next = fields.clone();
        let section = PropertySection::new("Type").meta(family.label());
        section.show(ui, |ui| {
            if let Some(prefix) = kind(ui, now) {
                next.insert("prefix".to_owned(), prefix.into());
            }
            if let Family::Flange {
                lying, face_down, ..
            } = family
            {
                for field in ["lying", "face_down"] {
                    fields.remove(field);
                }
                mounting(ui, spec, [*lying, *face_down], changed);
            }
            for (name, value) in &fields {
                let label = match name.as_str() {
                    "pins_x" => "Pins, left and right".to_owned(),
                    "pins_y" => "Pins, top and bottom".to_owned(),
                    "cols" => "Columns".to_owned(),
                    other => capital(&other.replace('_', " ")),
                };
                let new = match value {
                    serde_json::Value::String(now) => PropertyRow::new(&label)
                        .show(ui, |ui| {
                            let field = Line {
                                key: name,
                                label: &label,
                                hint: "",
                                width: None,
                            };
                            self.text(ui, field, now, |_| true)
                        })
                        .inner
                        .map(|text| text.trim().into()),
                    serde_json::Value::Bool(now) => {
                        let mut on = *now;
                        let all = [(false, "No"), (true, "Yes")];
                        choice(ui, PropertyRow::new(&label), &mut on, *now, &all);
                        Some(on.into())
                    }
                    serde_json::Value::Number(now) => {
                        count(ui, &label, now.as_u64().unwrap_or_default(), [1, 2500])
                            .map(Into::into)
                    }
                    _ => None,
                };
                if let Some(new) = new {
                    next.insert(name.clone(), new);
                }
            }
        });
        if fields
            .iter()
            .all(|(name, value)| next.get(name) == Some(value))
        {
            return;
        }
        next.insert("type".to_owned(), name);
        if let Ok(family) = serde_json::from_value(serde_json::Value::Object(next)) {
            let mut s = spec.clone();
            // Pins that a shorter header does not have cannot be removed from it.
            if matches!(family, Family::Header { .. }) {
                let count = family.positions();
                let has = |id: &String| id.parse::<usize>().is_ok_and(|n| n <= count);
                s.pins.missing.retain(has);
            }
            s.family = Some(family);
            *changed = Some(s);
        }
    }

    /// The text on the body, line by line, the side it is on and its color.
    fn markings(&mut self, ui: &mut egui::Ui, spec: &Spec, changed: &mut Option<Spec>) {
        let mut lines = if spec.markings.is_empty() {
            self.automatic.clone()
        } else {
            spec.markings.clone()
        };
        drop_empty(&mut lines);
        let shown_before = lines.clone();
        if self.faces.is_empty() && lines.is_empty() {
            ui.add(egui::Label::new("Nothing is printed on this package.").wrap());
            return;
        }
        let first = lines.first();
        let (mut face, before) = (first.and_then(|m| m.face), first.and_then(|m| m.face));
        let hue = |m: &Marking| Some(hex(m.color.as_ref()?.rgba()?));
        let hue_before = first.and_then(hue);
        let mut own_hue = hue_before.clone();
        for k in 0..(lines.len() + 1).min(LINES.max(lines.len())) {
            let now = lines.get(k).map_or("", |m| m.text.as_str()).to_owned();
            let label = format!("Line {}", k + 1);
            let shown = PropertyRow::new(&label).show(ui, |ui| {
                let field = Line {
                    key: &format!("marking {k}"),
                    label: &label,
                    hint: "Text, or {value}",
                    width: None,
                };
                self.text(ui, field, &now, |_| true)
            });
            let Some(text) = shown.inner else { continue };
            match lines.get_mut(k) {
                Some(line) => line.text = text,
                None => lines.push(Marking {
                    name: format!("line_{}", k + 1),
                    text,
                    face,
                    color: own_hue.clone().map(Color::Hex),
                    ..Marking::default()
                }),
            }
        }
        drop_empty(&mut lines);
        if !lines.is_empty() {
            if self.faces.len() > 1 || face.is_some() {
                let all: Vec<(Option<Face>, String)> = std::iter::once((None, "Usual".to_owned()))
                    .chain(self.faces.iter().map(|f| (Some(*f), capital(f.name()))))
                    .collect();
                let all: Vec<_> = all.iter().map(|(f, name)| (*f, name.as_str())).collect();
                choice(ui, PropertyRow::new("Side"), &mut face, None, &all);
            }
            color(ui, "Text color", &mut own_hue, &hex(self.ink));
        }
        for line in &mut lines {
            if face != before {
                line.face = face;
            }
            if own_hue != hue_before {
                line.color = own_hue.clone().map(Color::Hex);
            }
        }
        if lines != shown_before {
            // Without any line a resistor would have its code again: an empty one keeps it blank.
            if lines.is_empty() {
                lines.extend(shown_before.into_iter().next().map(|line| Marking {
                    text: String::new(),
                    ..line
                }));
            }
            let mut s = spec.clone();
            s.markings = lines;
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
        let forms = Form::of(family);
        if !forms.is_empty() {
            let all: Vec<(Option<Form>, &str)> = std::iter::once((None, "Usual"))
                .chain(forms.iter().map(|f| (Some(*f), form(*f))))
                .collect();
            choice(ui, PropertyRow::new("Form"), &mut body.form, None, &all);
        }
        if let Family::Radial { prefix, .. } = family
            && prefix.starts_with("LED")
        {
            let all = [
                (None, "Usual"),
                (Some(Finish::Diffused), "Diffused"),
                (Some(Finish::Clear), "Clear"),
                (Some(Finish::Opaque), "Opaque"),
            ];
            choice(ui, PropertyRow::new("Lens"), &mut body.finish, None, &all);
        }
        for (label, now, made) in [
            ("Body color", &mut body.color, self.made[0]),
            ("Lead color", &mut body.lead_color, self.made[1]),
        ] {
            let before = now.as_ref().and_then(Color::rgba).map(hex);
            let mut own = before.clone();
            color(ui, label, &mut own, &hex(made));
            if own != before {
                *now = own.map(Color::Hex);
            }
        }
        if let Family::Radial { prefix, .. } = family
            && prefix == "CAPRR"
        {
            let all = [(None, "Four"), (Some(false), "None")];
            let row = PropertyRow::new("Feet").hint("Without them it stands flat on the board.");
            choice(ui, row, &mut body.feet, None, &all);
        }
        if let Family::Axial { prefix, .. } | Family::Melf { prefix } = family
            && let Some(kind) = Banded::of(prefix)
        {
            let mut count = body.bands.as_ref().map(Vec::len);
            let before = count;
            let row = PropertyRow::new("Number of bands");
            choice(ui, row, &mut count, None, kind.counts());
            if count != before {
                body.bands = count.map(|n| kind.colors(n));
            }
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
            let row = PropertyRow::new("Band colors")
                .hint("Colors such as red, violet, gold, or none.")
                .overridden(body.bands.is_some());
            let shown = row.show(ui, |ui| {
                let field = Line {
                    key: "bands",
                    label: "Band colors",
                    hint: kind.usual(),
                    width: None,
                };
                self.text(ui, field, &now, |_| true)
            });
            if let Some(text) = shown.inner {
                body.bands = bands(&text);
            }
        }
        if body != spec.body {
            let mut s = spec.clone();
            s.body = body;
            *changed = Some(s);
        }
    }
}

/// Drops the empty lines at the end: one before another line would move that one up under the
/// cursor.
fn drop_empty(lines: &mut Vec<Marking>) {
    while lines.last().is_some_and(|m| m.text.trim().is_empty()) {
        lines.pop();
    }
}

/// A button for each pin of a header, in for those that it has, laid out as the pins are.
fn pins_kept(
    ui: &mut egui::Ui,
    spec: &Spec,
    places: &[(String, [f64; 2])],
    changed: &mut Option<Spec>,
) {
    // Columns from the left and rows from the top, as in the 2D view.
    let lines = |axis: usize| {
        let mut all: Vec<i64> = places.iter().map(|(_, at)| line_of(at[axis])).collect();
        all.sort_unstable();
        all.dedup();
        all
    };
    let (columns, rows) = (lines(0), lines(1));
    let across = columns.len().max(1) as f32;
    let wide = ((ui.available_width() + GAP) / across - GAP).min(PIN);
    let size = egui::vec2(wide, ui.spacing().interact_size.y);
    ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
    for y in rows.into_iter().rev() {
        ui.horizontal(|ui| {
            for x in &columns {
                let here =
                    |(_, at): &&(String, [f64; 2])| [line_of(at[0]), line_of(at[1])] == [*x, y];
                let Some((id, _)) = places.iter().find(here) else {
                    ui.allocate_space(size);
                    continue;
                };
                let mut kept = !spec.pins.missing.contains(id);
                let what = if kept { "Remove" } else { "Put back" };
                let look = |b: Button| {
                    (b.size(Size::Sm).full_width(true)).tooltip(format!("{what} pin {id}"))
                };
                let pressed = ui.allocate_ui(size, |ui| {
                    ui.add(ToggleButton::new(&mut kept, id).button(look))
                        .clicked()
                });
                if pressed.inner {
                    let mut s = spec.clone();
                    if kept {
                        s.pins.missing.retain(|m| m != id);
                    } else {
                        s.pins.missing.push(id.clone());
                    }
                    *changed = Some(s);
                }
            }
        });
    }
}

/// A place in hundredths of a millimetre, to tell the pins of one line.
fn line_of(at: f64) -> i64 {
    (at * 100.0).round() as i64
}

/// The text with a capital in front.
pub(crate) fn capital(text: &str) -> String {
    let mut rest = text.chars();
    let first = rest.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(rest).collect()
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

/// The parts whose value can be told by bands.
#[derive(Clone, Copy)]
enum Banded {
    Resistor,
    Inductor,
}

impl Banded {
    fn of(prefix: &str) -> Option<Self> {
        match prefix {
            // Rectangular ones have their value in text.
            p if p.starts_with("RESAR") => None,
            p if p.starts_with("RES") => Some(Banded::Resistor),
            p if p.starts_with("IND") => Some(Banded::Inductor),
            _ => None,
        }
    }

    /// How many bands there can be, and what that is called.
    fn counts(self) -> &'static [(Option<usize>, &'static str)] {
        match self {
            Banded::Resistor => &[
                (None, "By value"),
                (Some(0), "None"),
                (Some(3), "3"),
                (Some(4), "4"),
                (Some(5), "5"),
                (Some(6), "6"),
            ],
            Banded::Inductor => &[(None, "None"), (Some(3), "3"), (Some(4), "4")],
        }
    }

    /// What it has without colors of its own.
    fn usual(self) -> &'static str {
        match self {
            Banded::Resistor => "From the resistance",
            Banded::Inductor => "None",
        }
    }

    /// So many bands to begin with: 4.7 kilohms, or 47 microhenries.
    fn colors(self, count: usize) -> Vec<Color> {
        let all: &[&str] = match (self, count) {
            (Banded::Resistor, 3 | 4) => &["yellow", "violet", "red", "gold"],
            (Banded::Resistor, _) => &["yellow", "violet", "black", "brown", "brown", "red"],
            (Banded::Inductor, _) => &["yellow", "violet", "black", "silver"],
        };
        (all.iter().take(count))
            .map(|c| Color::Hex((*c).to_owned()))
            .collect()
    }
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
        Form::DogBone => "Dog bone",
        Form::Cylinder => "Cylinder",
        Form::Glass => "Glass",
        Form::Can => "Can",
        Form::Dome => "Dome",
        Form::FlatTop => "Flat top",
        Form::SideView => "Side view",
        Form::OpenTab => "Open tab",
        Form::MetalBack => "Metal back",
        Form::FullPack => "Full plastic",
        Form::MetalCase => "Metal case",
        Form::Window => "Window",
        Form::Lens => "Lens",
        Form::Shielded => "Square",
        Form::Tower => "Tower",
        Form::Corner => "Corner",
        Form::Base => "Base",
        Form::Ceramic => "Ceramic",
        Form::RaisedCover => "Metal cover, raised",
        Form::FlatCover => "Metal cover, flat",
        Form::CeramicLid => "Ceramic lid",
    }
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
