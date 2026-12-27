//! Styles for single pins, laid over a drawn component without drawing it again.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::{Error, Finish, NamedMesh, Role, Rule, Subject, View};
use crate::solid::{P3, Rgba, cross, dot, sub};

/// How a pin, or another part of a component, differs from its own look.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Style {
    /// sRGB colour laid over the part's own.
    pub color: [f32; 3],
    /// How much of that colour shows: 0 leaves the part's own, 1 replaces it.
    pub strength: f32,
    /// Share of the part's own opacity that is left: 0 hides it, and nothing hits it then.
    pub opacity: f32,
}

impl Default for Style {
    /// The part's own look.
    fn default() -> Self {
        Self {
            color: [1.0; 3],
            strength: 0.0,
            opacity: 1.0,
        }
    }
}

impl Style {
    /// The part's own look with some of a colour over it.
    pub fn tint(color: [f32; 3], strength: f32) -> Self {
        Self {
            color,
            strength,
            ..Self::default()
        }
    }

    /// The part's own look, seen through.
    pub fn faded(opacity: f32) -> Self {
        Self {
            opacity,
            ..Self::default()
        }
    }

    /// The colour that a part of the colour `own` gets.
    #[must_use]
    pub fn over(&self, own: Rgba) -> Rgba {
        let [r, g, b, a] = own;
        let [tr, tg, tb] = self.color;
        let mix = |own: f32, tint: f32| own + (tint - own) * self.strength;
        [mix(r, tr), mix(g, tg), mix(b, tb), a * self.opacity]
    }

    fn check(&self) -> Result<(), Error> {
        let mut values = self.color.iter().chain([&self.strength, &self.opacity]);
        // Also refuses NaN.
        if values.all(|v| (0.0..=1.0).contains(v)) {
            return Ok(());
        }
        let detail = format!("{self:?} has a value that is not within 0 to 1");
        Err(Error::new(Rule::Range, Subject::View, detail))
    }
}

/// Styles by pin, for highlights and selections that change from frame to frame.
///
/// They are laid over a [`View`] that stays as it is: [`View::finishes`] gives the colours to draw
/// its meshes in, so changing a style moves no geometry, and leaving it out gives the pin its own
/// look again.
///
/// ```
/// use std::collections::BTreeMap;
/// use footprint_tools::component::{self, Faces, PinStyles, Style};
/// use footprint_tools::{Pick, Spec, generate};
///
/// let made = generate(&Spec::from_toml("jedec = 'MS-012-AA'")?, Pick::Nom, &BTreeMap::new())?;
/// let view = component::drawn(&made, Faces::All);
///
/// let mut styles = PinStyles::default();
/// styles.pins.insert("3".into(), Style::tint([1.0, 0.55, 0.14], 0.8));
/// styles.body = Style::faded(0.3);
/// let finishes = view.finishes(&styles)?;
/// for (mesh, finish) in view.meshes.iter().zip(&finishes) {
///     let lit = mesh.contact.as_deref() == Some("3");
///     assert_eq!(lit, finish.color[..3] != mesh.finish.color[..3]);
/// }
///
/// // The pin that a ray from the viewer's eye meets first.
/// let from = [-2.7, 0.635, 10.0];
/// let hit = view.pick(&styles, from, [0.0, 0.0, -1.0]);
/// assert_eq!(hit.and_then(|m| m.contact.as_deref()), Some("2"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct PinStyles {
    /// Styles by contact id. One that the component does not have changes nothing.
    pub pins: BTreeMap<String, Style>,
    /// Every other pin.
    pub others: Style,
    /// The body with its markings.
    pub body: Style,
    /// What is neither, or not known: the die and its paddle, and parts of a supplied model.
    pub rest: Style,
}

impl PinStyles {
    /// The style of a mesh.
    pub fn of(&self, mesh: &NamedMesh) -> &Style {
        match (&mesh.contact, mesh.role) {
            (Some(id), _) => self.pins.get(id).unwrap_or(&self.others),
            (None, Some(Role::Body)) => &self.body,
            (None, Some(Role::Terminal | Role::ExposedPad | Role::Ball)) => &self.others,
            (None, None) => &self.rest,
        }
    }

    fn check(&self) -> Result<(), Error> {
        let all = [&self.others, &self.body, &self.rest].into_iter();
        all.chain(self.pins.values()).try_for_each(Style::check)
    }
}

impl NamedMesh {
    /// Whether it has triangles: a viewer leaves out a mesh without any.
    pub(super) fn is_drawn(&self) -> bool {
        !self.mesh.indices.is_empty()
    }
}

impl View {
    /// The finish of every mesh under `styles`, in the order of [`View::meshes`]. The slots are
    /// those of the view.
    ///
    /// # Errors
    /// When a value of a style is not within 0 to 1.
    pub fn finishes(&self, styles: &PinStyles) -> Result<Vec<Finish>, Error> {
        styles.check()?;
        let styled = |m: &NamedMesh| Finish {
            color: styles.of(m).over(m.finish.color),
            ..m.finish
        };
        Ok(self.meshes.iter().map(styled).collect())
    }

    /// The meshes whose colour `styles` change, with their new one. They are counted as those of
    /// `View::scene_model`: from 0, without the ones that have no triangles.
    ///
    /// # Errors
    /// As [`View::finishes`].
    pub fn restyled(&self, styles: &PinStyles) -> Result<Vec<(usize, Rgba)>, Error> {
        let finishes = self.finishes(styles)?;
        let drawn = (self.meshes.iter().zip(finishes)).filter(|(m, _)| m.is_drawn());
        Ok((drawn.enumerate())
            .filter(|(_, (m, now))| m.finish != *now)
            .map(|(i, (_, now))| (i, now.color))
            .collect())
    }

    /// As [`View::pick`], for a view that stands in a scene by `transform`, a matrix in column order
    /// such as that of a mesh in the 3D viewers, and a ray in that scene. Nothing is hit when the
    /// matrix makes the part flat.
    pub fn pick_in(
        &self,
        styles: &PinStyles,
        transform: &[f32; 16],
        origin: P3,
        direction: P3,
    ) -> Option<&NamedMesh> {
        let column = |c: usize| [0, 1, 2].map(|k| f64::from(transform[4 * c + k]));
        let [x, y, z] = [column(0), column(1), column(2)];
        let volume = dot(x, cross(y, z));
        if !volume.is_normal() {
            return None;
        }
        let rows = [cross(y, z), cross(z, x), cross(x, y)];
        let local = |v: P3| rows.map(|row| dot(row, v) / volume);
        self.pick(styles, local(sub(origin, column(3))), local(direction))
    }

    /// The mesh that a ray meets first, whichever way its surface faces. Meshes that `styles` or
    /// their own colour make invisible are passed through.
    pub fn pick(
        &self,
        styles: &PinStyles,
        origin: [f64; 3],
        direction: [f64; 3],
    ) -> Option<&NamedMesh> {
        let seen = |m: &&NamedMesh| m.finish.color[3] * styles.of(m).opacity > 0.0;
        let mut first = None;
        let mut nearest = f64::INFINITY;
        for m in self.meshes.iter().filter(seen) {
            if !meets_box(m.bounds, origin, direction) {
                continue;
            }
            if let Some(at) = m.mesh.hit(origin, direction).filter(|at| *at < nearest) {
                nearest = at;
                first = Some(m);
            }
        }
        first
    }
}

/// Whether a ray meets a box, which is taken a little larger: its corners are rounded otherwise than
/// those of the mesh in it.
fn meets_box([lo, hi]: [[f64; 3]; 2], origin: [f64; 3], direction: [f64; 3]) -> bool {
    const ROOM: f64 = 1e-4;
    let (mut from, mut to) = (0.0_f64, f64::INFINITY);
    for k in 0..3 {
        let (a, b) = (lo[k] - ROOM - origin[k], hi[k] + ROOM - origin[k]);
        if direction[k] == 0.0 {
            if a > 0.0 || b < 0.0 {
                return false;
            }
            continue;
        }
        let (a, b) = (a / direction[k], b / direction[k]);
        from = from.max(a.min(b));
        to = to.min(a.max(b));
    }
    from <= to
}
