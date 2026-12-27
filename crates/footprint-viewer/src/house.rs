//! The settings for every footprint, whatever its package.

use eframe::egui;
use footprint_tools::Settings;
use footprint_tools::ipc::{Density, Heels, LandPair};
use footprint_tools::spec::{Corners, MarkingDirection, Naming, SilkPolarity, Silkscreen, Vias};
use rusty_components::{PropertyGroup, PropertyRow, PropertySection};

use crate::fields::{choice, length, own_length};

/// Drill and pad of the vias of a footprint with a size of its own, before another is chosen, mm.
const VIA: [f64; 2] = [0.3, 0.6];

/// Height of the texts before another is chosen, mm.
const TEXT: f64 = 0.8;

/// Whether a corner shows pin 1.
const PIN1: [(bool, &str); 2] = [(false, "Like the others"), (true, "Angled")];

/// Shows the settings; `fixed_lands` says why the density level has no effect on the footprint.
pub(crate) fn show(ui: &mut egui::Ui, s: &mut Settings, fixed_lands: Option<&str>) {
    let usual = Settings::default();
    PropertySection::new("Footprint").show(ui, |ui| {
        PropertyGroup::new().title("Pads").show(ui, |ui| {
            let row = PropertyRow::new("Density level").keywords(["IPC-7352", "courtyard"]);
            // A drawing's lands, or a level the spec asks for, do not follow the setting.
            if let Some(why) = fixed_lands {
                row.show(ui, |ui| ui.label(why));
            } else {
                let names = Density::ALL.map(|d| (d, format!("{d:?} {}", d.name())));
                let all: Vec<(Density, &str)> =
                    names.iter().map(|(d, name)| (*d, name.as_str())).collect();
                choice(ui, row, &mut s.density, usual.density, &all);
            }
            choice(
                ui,
                PropertyRow::new("Pad inner edges").hint(match s.heels {
                    Heels::Goals => "Past the inner end of each contact by IPC-7352's goal.",
                    Heels::Equation => "Shorter pads, exactly by IPC-7352's equation.",
                }),
                &mut s.heels,
                usual.heels,
                &[
                    (Heels::Goals, "Heel goals"),
                    (Heels::Equation, "Equation 3-6"),
                ],
            );
            let corners = [(Corners::Rounded, "Rounded"), (Corners::Square, "Square")];
            for (label, now, usual) in [
                ("Pad corners", &mut s.pads, usual.pads),
                (
                    "Exposed pad corners",
                    &mut s.exposed_pads,
                    usual.exposed_pads,
                ),
                ("Solder paste corners", &mut s.paste, usual.paste),
            ] {
                choice(ui, PropertyRow::new(label), now, usual, &corners);
            }
            choice(
                ui,
                PropertyRow::new("Exposed pad corner at pin 1"),
                &mut s.exposed_pin1_corner,
                usual.exposed_pin1_corner,
                &PIN1,
            );
        });
        PropertyGroup::new()
            .title("Exposed pad vias")
            .show(ui, |ui| vias(ui, s, &usual));
        PropertyGroup::new()
            .title("Clearances and drills")
            .show(ui, |ui| clearances(ui, s));
        PropertyGroup::new()
            .title("Lines and texts")
            .show(ui, |ui| lines(ui, s));
        PropertyGroup::new()
            .title("Names and markings")
            .show(ui, |ui| {
                choice(
                    ui,
                    PropertyRow::new("Names"),
                    &mut s.naming,
                    usual.naming,
                    &[(Naming::Ipc, "IPC"), (Naming::Kicad, "KiCad")],
                );
                choice(
                    ui,
                    PropertyRow::new("Marking direction").keywords(["text", "part number"]),
                    &mut s.markings,
                    usual.markings,
                    &[
                        (MarkingDirection::Along, "Along"),
                        (MarkingDirection::Across, "Across"),
                    ],
                );
                choice(
                    ui,
                    PropertyRow::new("Silkscreen").keywords(["outline", "box"]),
                    &mut s.silkscreen,
                    usual.silkscreen,
                    &[
                        (Silkscreen::Outer, "Outer box"),
                        (Silkscreen::Edge, "Edge"),
                        (Silkscreen::Under, "Under"),
                    ],
                );
                choice(
                    ui,
                    PropertyRow::new("Silkscreen corner at pin 1"),
                    &mut s.silk_pin1_corner,
                    usual.silk_pin1_corner,
                    &PIN1,
                );
                choice(
                    ui,
                    PropertyRow::new("Radial capacitor polarity")
                        .keywords(["silkscreen", "plus", "negative"])
                        .hint("On the silkscreen of electrolytic ones."),
                    &mut s.silk_polarity,
                    usual.silk_polarity,
                    &[
                        (SilkPolarity::Plus, "Plus sign"),
                        (SilkPolarity::Half, "Filled half"),
                    ],
                );
            });
    });
}

/// What the lands and the holes keep to, as the board house asks for it.
fn clearances(ui: &mut egui::Ui, s: &mut Settings) {
    let (gap, pad) = (LandPair::LEAST_GAP, LandPair::EXPOSED_CLEARANCE);
    own_length(ui, "Pad gap", &mut s.least_gap, gap, [0.0, 1.0]);
    let label = "Exposed pad clearance";
    own_length(ui, label, &mut s.exposed_clearance, pad, [0.0, 1.0]);
    let step = Settings::DRILL_STEP;
    own_length(ui, "Drill step", &mut s.drill_step, step, [0.01, 0.5]);
}

/// The widths of the lines, and the height of the texts, of which the usual one differs with the layer.
fn lines(ui: &mut egui::Ui, s: &mut Settings) {
    for (label, own, usual) in [
        ("Silkscreen line", &mut s.silk_width, Settings::SILK_WIDTH),
        ("Fabrication line", &mut s.fab_width, Settings::FAB_WIDTH),
        (
            "Courtyard line",
            &mut s.courtyard_width,
            Settings::COURTYARD_WIDTH,
        ),
    ] {
        own_length(ui, label, own, usual, [0.01, 1.0]);
    }
    let mut own = s.text_height.is_some();
    let sizes = [(false, "Usual"), (true, "Custom")];
    let row = PropertyRow::new("Text size").keywords(["designator", "name"]);
    choice(ui, row, &mut own, false, &sizes);
    if own != s.text_height.is_some() {
        s.text_height = own.then_some(TEXT);
    }
    if let Some(height) = &mut s.text_height {
        length(ui, "Text height", height, [0.2, 5.0]);
    }
}

fn vias(ui: &mut egui::Ui, s: &mut Settings, usual: &Settings) {
    let all = [
        (Vias::Package, "As drawn"),
        (Vias::Always, "Always"),
        (Vias::Never, "None"),
    ];
    choice(ui, PropertyRow::new("Vias"), &mut s.vias, usual.vias, &all);
    if s.vias == Vias::Never {
        return;
    }
    let mut own = s.via_drill.is_some();
    let sizes = [(false, "Usual"), (true, "Custom")];
    choice(ui, PropertyRow::new("Via size"), &mut own, false, &sizes);
    if own != s.via_drill.is_some() {
        let [drill, pad] = VIA.map(|v| own.then_some(v));
        (s.via_drill, s.via_diameter) = (drill, pad);
    }
    if let (Some(drill), Some(pad)) = (&mut s.via_drill, &mut s.via_diameter) {
        length(ui, "Via drill", drill, [0.05, 3.0]);
        length(ui, "Via pad", pad, [*drill + 0.05, 3.1]);
        *pad = pad.max(*drill + 0.05);
    }
}
