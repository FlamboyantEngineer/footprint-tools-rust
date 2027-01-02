//! The pins of the package under the pointer and those selected, in both views.

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_egui::{Highlight, Scene3dEvents, Scene3dView, ViewEvents};
use ecad_model::{Board, Owner};
use eframe::egui;
use footprint_tools::component::{PinStyles, Style, View};
use footprint_tools::ecad;

/// The color of selected pins, that of a highlighted net in the board views.
const SELECTED: [f32; 3] = [1.0, 0.545, 0.141];
/// How much of it a selected pin has, and one under the pointer.
const STRENGTH: [f32; 2] = [0.85, 0.45];
/// How much is left of a body that is seen through.
const THROUGH: f32 = 0.22;

/// The pins of the footprint shown.
#[derive(Default)]
pub(crate) struct Pins {
    /// The board with the footprint, whose pads have the numbers.
    pub board: Board,
    /// The generated model as it is drawn, mesh by mesh; none for a supplied one.
    pub view: Option<Arc<View>>,
    /// The numbers of the selected pins.
    pub selected: BTreeSet<String>,
    /// The pads to emphasize in the 2D view.
    pub highlight: Highlight,
    /// The pin under the pointer in the last frame, and the one in this frame so far.
    hovered: Option<String>,
    next: Option<String>,
    /// Whether the body is seen through.
    pub through: bool,
    /// Whether the package has something in its body to see.
    inside: bool,
    /// Whether the colors of the pins say what their surfaces are: then the selected ones keep theirs and
    /// the others fade.
    pub by_class: bool,
    /// The styles that the 3D view has.
    drawn: Option<PinStyles>,
    /// Where the 2D view is in the window.
    #[cfg(test)]
    pub area: Option<egui::Rect>,
}

impl Pins {
    /// Takes another footprint. Its pins keep their selection by number. `inside` says that there is something
    /// in the body to see.
    pub(crate) fn follow(&mut self, board: Board, view: Option<Arc<View>>, inside: bool) {
        self.selected
            .retain(|n| board.pads.iter().any(|p| p.number == *n));
        // It is asked for to be seen.
        self.through |= inside && !self.inside;
        self.inside = inside;
        self.board = board;
        self.view = view;
        self.drawn = None;
        self.hovered = None;
        self.update_highlight();
    }

    /// Only scan all pads when the board, selection or hovered pin changes.
    fn update_highlight(&mut self) {
        let lit: Vec<String> = self.selected.iter().chain(&self.hovered).cloned().collect();
        let pads = ecad::pads_for_pins(&self.board, &lit);
        self.highlight.selected = pads.into_iter().map(Owner::Pad).collect();
    }

    /// The styles of the pins as they are selected and pointed at.
    fn styles(&self) -> PinStyles {
        let mut styles = PinStyles::default();
        if self.through {
            styles.body = Style::faded(THROUGH);
        }
        if let Some(number) = &self.hovered {
            styles
                .pins
                .insert(number.clone(), Style::tint(SELECTED, STRENGTH[1]));
        }
        let selected = if self.by_class && !self.selected.is_empty() {
            styles.others = Style::faded(THROUGH);
            Style::default()
        } else {
            Style::tint(SELECTED, STRENGTH[0])
        };
        for number in &self.selected {
            styles.pins.insert(number.clone(), selected);
        }
        styles
    }

    /// The colors of the meshes of the model, when they are others than in the last frame.
    pub(crate) fn colors(&mut self) -> Option<Vec<[f32; 4]>> {
        let styles = self.styles();
        if self.drawn.as_ref() == Some(&styles) {
            return None;
        }
        let finishes = self.view.as_ref()?.finishes(&styles).ok()?;
        self.drawn = Some(styles);
        Some(finishes.iter().map(|f| f.color).collect())
    }

    /// Follows the pointer in the 2D view.
    pub(crate) fn on_footprint(&mut self, events: &ViewEvents) {
        #[cfg(test)]
        {
            self.area = events.response.as_ref().map(|r| r.rect);
        }
        let number = |owner: &Owner| match owner {
            Owner::Pad(i) => self.board.pads.get(*i).map(|p| p.number.clone()),
            _ => None,
        };
        let named = |n: &String| !n.is_empty();
        let hovered = events.hovered.as_ref().and_then(number).filter(named);
        let clicked = events.clicked.as_ref();
        let clicked = clicked.map(|all| all.iter().filter_map(number).find(named));
        self.point(events.response.as_ref(), hovered);
        if let Some(pin) = clicked {
            self.click(pin, events.additive);
        }
    }

    /// Follows the pointer in the 3D view.
    pub(crate) fn on_model(&mut self, view: &Scene3dView, events: &Scene3dEvents) {
        let Some(response) = &events.response else {
            return;
        };
        // Where the board hides the package there is no component under the pointer.
        let hovered = events.hovered.and(response.hover_pos());
        let hovered = hovered.and_then(|at| self.pin_at(view, response.rect, at));
        let clicked = events.clicked.map(|part| {
            let at = part.and(response.interact_pointer_pos());
            at.and_then(|at| self.pin_at(view, response.rect, at))
        });
        self.point(Some(response), hovered);
        if let Some(pin) = clicked {
            self.click(pin, events.additive);
        }
    }

    /// The pin at a point of the 3D view.
    fn pin_at(&self, view: &Scene3dView, rect: egui::Rect, at: egui::Pos2) -> Option<String> {
        let half = rect.size() / 2.0;
        let from = at - rect.center();
        let ndc = [from.x / half.x, -from.y / half.y];
        let (origin, direction) = view.camera.ray(ndc, rect.width() / rect.height());
        let mut models = view.data().meshes.iter().filter(|m| m.component.is_some());
        // The model lies on the footprint as it was made: only moved to the top of the board.
        let [.., x, y, z, _] = models.next()?.transform;
        let origin = [origin[0] - x, origin[1] - y, origin[2] - z].map(f64::from);
        let mut styles = self.styles();
        if self.through {
            // The leads in it are there to be pointed at too.
            styles.body.opacity = 0.0;
        }
        let hit = (self.view.as_ref()?).pick(&styles, origin, direction.map(f64::from))?;
        hit.contact.clone()
    }

    fn point(&mut self, response: Option<&egui::Response>, pin: Option<String>) {
        if let (Some(response), Some(pin)) = (response, &pin) {
            response.show_tooltip_text(format!("Pin {pin}"));
        }
        self.next = self.next.take().or(pin);
    }

    /// Selects the pin alone, or with the others when `additive`. Again, it is no longer selected.
    fn click(&mut self, pin: Option<String>, additive: bool) {
        if additive {
            let Some(pin) = pin else { return };
            if !self.selected.remove(&pin) {
                self.selected.insert(pin);
            }
        } else {
            let alone = self.selected.len() == 1 && self.selected.first() == pin.as_ref();
            self.selected.clear();
            if !alone {
                self.selected.extend(pin);
            }
        }
        self.update_highlight();
    }

    /// Ends the frame of both views.
    pub(crate) fn end_frame(&mut self, ctx: &egui::Context) {
        let next = self.next.take();
        if next != self.hovered {
            self.hovered = next;
            self.update_highlight();
            ctx.request_repaint();
        }
    }
}
