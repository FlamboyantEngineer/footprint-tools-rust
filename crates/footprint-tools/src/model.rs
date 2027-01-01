//! The 3D model: body, leads, pin 1 mark and markings as named solids.

use std::collections::BTreeMap;

use ecad_draw::Anchor;
use ecad_draw::font::{self, Metrics, StrokeStyle};
use ecad_model::geometry::{HAlign, VAlign};

use crate::Error;
use crate::area::{Area, joined};
use crate::footprint::pin1_mirror;
use crate::package::{
    Body, BodyKind, Bore, Lead, Outline, Package, PlateAxis, Section, Shape, Side,
};
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Curve, CurveShape, Material, Plating, Rgba, Solid};
use crate::spec::{Face, Marking, Pin1Mark};
use crate::thread;

/// Default colours.
pub mod colors {
    use crate::solid::Rgba;
    /// Black epoxy mold compound.
    pub const MOLD: Rgba = [0.15, 0.15, 0.16, 1.0];
    /// Matte tin leads.
    pub const TIN: Rgba = [0.80, 0.80, 0.82, 1.0];
    /// Solder balls.
    pub const SOLDER: Rgba = [0.72, 0.73, 0.75, 1.0];
    /// BGA laminate.
    pub const LAMINATE: Rgba = [0.24, 0.30, 0.20, 1.0];
    /// The edge of a substrate under its solder mask.
    pub const CORE: Rgba = [0.80, 0.71, 0.53, 1.0];
    /// Solder mask on a substrate under a metal cover.
    pub const SOLDER_MASK: Rgba = [0.13, 0.33, 0.25, 1.0];
    /// Ceramic capacitor body.
    pub const CERAMIC: Rgba = [0.70, 0.60, 0.44, 1.0];
    /// Thick-film resistor body.
    pub const RESISTOR: Rgba = [0.07, 0.07, 0.07, 1.0];
    /// Laser marking.
    pub const MARK: Rgba = [0.82, 0.82, 0.80, 1.0];
    /// Aluminium and steel cans, and copper tabs with their plating.
    pub const CAN: Rgba = [0.76, 0.77, 0.79, 1.0];
    /// Case of a molded tantalum capacitor.
    pub const TANTALUM: Rgba = [0.87, 0.66, 0.25, 1.0];
    /// Dark print on a light case.
    pub const DARK_MARK: Rgba = [0.33, 0.16, 0.09, 1.0];
    /// White ceramic of leadless carriers, oscillators and arrays.
    pub const WHITE: Rgba = [0.88, 0.87, 0.83, 1.0];
    /// Text on light surfaces.
    pub const PRINT: Rgba = [0.09, 0.09, 0.10, 1.0];
    /// Glass and lacquer of diodes and film resistors.
    pub const LACQUER: Rgba = [0.55, 0.68, 0.72, 1.0];
    /// Sleeve of an electrolytic capacitor.
    pub const SLEEVE: Rgba = [0.07, 0.07, 0.09, 1.0];
    /// Lacquer of a carbon film resistor, whose tolerance is 5 % or more.
    pub const CARBON_FILM: Rgba = [0.84, 0.72, 0.53, 1.0];
    /// Lacquer of a metal film resistor.
    pub const METAL_FILM: Rgba = [0.27, 0.53, 0.72, 1.0];
    /// Clear glass.
    pub const GLASS: Rgba = [0.86, 0.90, 0.88, 0.36];
    /// Copper-clad studs in the glass of a diode.
    pub const STUD: Rgba = [0.78, 0.25, 0.10, 1.0];
    /// Water-clear epoxy.
    pub const CLEAR: Rgba = [0.92, 0.94, 0.96, 0.32];
    /// The stripe at the cathode of a chip LED.
    pub const CATHODE: Rgba = [0.10, 0.45, 0.22, 1.0];
    /// The chip of a lamp.
    pub const CHIP: Rgba = [0.93, 0.80, 0.30, 1.0];
    /// Stripe on the sleeve of an electrolytic capacitor.
    pub const STRIPE: Rgba = [0.58, 0.65, 0.70, 1.0];
    /// Score lines of a vent.
    pub const SCORE: Rgba = [0.52, 0.53, 0.55, 1.0];
    /// Case of a film capacitor.
    pub const FILM: Rgba = [0.10, 0.35, 0.66, 1.0];
    /// Coating of a varistor.
    pub const VARISTOR: Rgba = [0.12, 0.30, 0.62, 1.0];
    /// Coating of a resettable fuse.
    pub const POLYFUSE: Rgba = [0.90, 0.66, 0.12, 1.0];
    /// Dark ceramic of crystals, oscillators and carriers with a metal lid.
    pub const DARK_CERAMIC: Rgba = [0.25, 0.23, 0.22, 1.0];
    /// Black ceramic of crystals whose lid is ceramic too.
    pub const BLACK_CERAMIC: Rgba = [0.16, 0.17, 0.18, 1.0];
    /// The line of glass under a ceramic lid.
    pub const SEAL_GLASS: Rgba = [0.31, 0.32, 0.33, 1.0];
    /// Glass that seals the leads of a ceramic package.
    pub const GLAZE: Rgba = [0.50, 0.50, 0.47, 1.0];
    /// Housing of a surface-mount LED.
    pub const LED_HOUSING: Rgba = [0.95, 0.95, 0.93, 1.0];
    /// Resin with the phosphor of a white LED.
    pub const PHOSPHOR: Rgba = [0.96, 0.82, 0.22, 0.95];
    /// Housing of a header.
    pub const HOUSING: Rgba = [0.20, 0.20, 0.21, 1.0];
    /// Gold-plated contacts of a header.
    pub const GOLD: Rgba = [0.85, 0.68, 0.32, 1.0];
    /// Diffused lens of a light-emitting diode.
    pub const LENS: Rgba = [0.86, 0.09, 0.07, 0.82];
    /// Fiberglass laminate of fuses with a wire or a film in them.
    pub const BROWN_LAMINATE: Rgba = [0.33, 0.14, 0.09, 1.0];
    /// Enamelled copper wire.
    pub const COPPER: Rgba = [0.60, 0.30, 0.14, 1.0];
    /// Ferrite, as in the cores and the shields of inductors.
    pub const FERRITE: Rgba = [0.33, 0.33, 0.34, 1.0];
    /// Pressed metal powder, and the layers of chip inductors and beads.
    pub const POWDER: Rgba = [0.40, 0.38, 0.37, 1.0];
    /// Bare copper alloy of a lead frame inside a package.
    pub const LEADFRAME: Rgba = [0.80, 0.52, 0.34, 1.0];
    /// Quartz of a crystal, with its coat.
    pub const QUARTZ: Rgba = [0.70, 0.82, 0.90, 1.0];
    /// A silicon die.
    pub const SILICON: Rgba = [0.40, 0.44, 0.54, 1.0];
    /// Pin 1 dimple.
    pub const DIMPLE: Rgba = [0.30, 0.30, 0.32, 1.0];
}

/// Thickness of the pin 1 mark above the body top.
pub const MARK_THICKNESS: f64 = 0.01;

/// Height of the flat marking ink above the body top: enough that viewers draw it over the
/// body and over the pin 1 mark, small enough not to matter to a fit check.
pub const MARK_LIFT: f64 = 0.012;

/// A marking line as placed on the model.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMarking {
    /// Name.
    pub name: String,
    /// Template as the spec writes it.
    pub template: String,
    /// Text after the parameters were filled in.
    pub text: String,
    /// The side of the body it is on.
    pub face: Face,
    /// Its centre: from the footprint's origin on the top, from the middle of any other side.
    pub at: [f64; 2],
    /// Cap height.
    pub height: f64,
    /// Reading direction, degrees.
    pub rotation: f64,
    /// Parameters the template uses.
    pub parameters: Vec<String>,
}

/// A 3D model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    /// Named solids.
    pub solids: Vec<Solid>,
    /// Markings placed on the body.
    pub markings: Vec<PlacedMarking>,
}

impl Model {
    /// Bounds of every solid.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        joined(self.solids.iter().map(|s| s.bounds().into())).into()
    }

    /// The model moved by this much, with its markings.
    #[must_use]
    pub fn moved(mut self, by: [f64; 3]) -> Self {
        self.solids = (self.solids.into_iter()).map(|s| s.moved(by)).collect();
        for m in &mut self.markings {
            // On the other sides they count from the middle of the side.
            if m.face == Face::Top {
                m.at = [m.at[0] + by[0], m.at[1] + by[1]];
            }
        }
        self
    }
}

/// Colours of one model.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Body.
    pub body: Rgba,
    /// Leads.
    pub lead: Rgba,
    /// What formed leads are plated with, where they do not shine as the usual ones.
    pub plating: Option<Plating>,
    /// The polarity band and, where it shows on the surface, text.
    pub mark: Rgba,
    /// Text, where the spec gives a color.
    pub ink: Option<Rgba>,
}

/// Fills `{name}` fields from `values`; unknown fields stay as written.
pub fn fill(template: &str, values: &BTreeMap<String, String>) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut params = Vec::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let Some(j) = tail.find('}') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let key = &tail[..j];
        params.push(key.to_owned());
        match values.get(key) {
            Some(v) => out.push_str(v),
            None => out.push_str(&rest[i..=i + 1 + j]),
        }
        rest = &tail[j + 1..];
    }
    out.push_str(rest);
    (out, params)
}

/// Builds the model. A lead that cannot be drawn is left out: [`check`] says which.
pub fn build(
    pkg: &Package,
    pin1: &Pin1Mark,
    markings: &[Marking],
    values: &BTreeMap<String, String>,
    palette: Palette,
) -> Model {
    let leads = pkg.leads();
    let leads = leads.map(|(number, lead)| own_solid(number, lead, &pkg.body, palette));
    let mirror = pin1_mirror(pkg, &pkg.body);
    build_on(
        pkg,
        leads.collect(),
        pin1,
        mirror,
        markings,
        values,
        palette,
    )
}

/// Builds the model with the solids that [`leads`] made. `mirror` is the corner of pin 1 as [`pin1_mirror`]
/// gives it.
pub(crate) fn build_on(
    pkg: &Package,
    leads: Vec<Option<Solid>>,
    pin1: &Pin1Mark,
    mirror: [f64; 2],
    markings: &[Marking],
    values: &BTreeMap<String, String>,
    palette: Palette,
) -> Model {
    let b = &pkg.body;
    let mut solids = body_solids(b, palette, mirror);
    for ((number, lead), own) in pkg.leads().zip(leads) {
        if let Lead::Formed { shapes, .. } = lead {
            let (name, color) = (format!("pin_{number}"), palette.lead);
            let made = shapes
                .iter()
                .map(|s| shape_solid(&name, color, Material::Metal, s, b.sides.map(|s| s[0])))
                .map(|s| Solid {
                    plating: palette.plating,
                    ..s
                });
            solids.extend(made.filter(|s| !s.faces.is_empty()));
        } else {
            solids.extend(own);
        }
    }
    // The flat that text goes on, which a terminal over the top can stand above.
    let top = (b.panels().iter())
        .find(|p| p.face == Face::Top && p.round.is_none())
        .map_or(b.z1, |p| p.center[2]);
    // What slopes or curves down around the flat of the top.
    let rim = match b.kind {
        BodyKind::Chip { radius, .. } => radius,
        _ => b.inset(),
    };
    let usual = matches!(
        pin1,
        Pin1Mark::Dot {
            diameter: None,
            at: None
        }
    );
    if let (true, Some([from, to])) = (usual, b.band) {
        let half = b.y / 2.0 - rim;
        solids.push(Solid::cuboid(
            "pin1_mark",
            palette.mark,
            Material::Marking,
            [b.at[0] + from, b.at[1] - half, top],
            [b.at[0] + to, b.at[1] + half, top + MARK_THICKNESS],
        ));
    } else if let (true, Some([x, z, d])) = (usual, b.front_mark) {
        let front = b.y / 2.0 - b.at[1];
        let dot: Vec<[f64; 2]> = (circle(d).into_iter())
            .map(|p| [x + p[0], z + p[1]])
            .collect();
        let (name, by) = ("pin1_mark", front + MARK_THICKNESS);
        let mark = Solid::prism(name, palette.mark, Material::Marking, &dot, front, by);
        solids.push(mark.upright());
    } else if let Pin1Mark::Dot { diameter, at } = pin1 {
        let short = b.x.min(b.y);
        // On a stamped cover it is down on the brim, unless it is asked for within the slope.
        let brim = match b.kind {
            BodyKind::Covered { substrate, cover } => (cover.raised)
                .filter(|r| {
                    let out = |c: [f64; 2]| {
                        (0..2).any(|k| (c[k] - b.at[k]).abs() > r.top[k] / 2.0 + r.slope)
                    };
                    at.or(b.mark).is_some_and(out)
                })
                .map(|_| (b.z0 + substrate + cover.brim, 0.8 * cover.brim_width())),
            _ => None,
        };
        let top = brim.map_or(top, |(z, _)| z);
        // Where the brim is too narrow it is in the corner of the raised flat.
        let flat = match b.kind {
            BodyKind::Covered { cover, .. } => cover.raised.map(|r| r.top),
            _ => None,
        };
        let sides = flat.unwrap_or([b.x, b.y]);
        let d = diameter.unwrap_or_else(|| {
            let most = 0.6 * (sides[0].min(sides[1]) - 2.0 * rim);
            let usual = (0.12 * short).clamp(0.25, 1.0);
            usual.min(brim.map_or(most, |(_, free)| free))
        });
        let inset = 0.5 * d + 0.08 * short + b.pin1_chamfer * 0.5 + rim;
        let from = |side: f64| side / 2.0 - inset.min(side / 2.0);
        let c = at.or(b.mark).unwrap_or_else(|| {
            let [x, y] = match b.outline {
                Outline::Rect => sides.map(from),
                // Within the round part.
                _ => [0.25 * b.x, 0.2 * b.y],
            };
            [b.at[0] - x * mirror[0], b.at[1] + y * mirror[1]]
        });
        solids.push(Solid::cylinder(
            "pin1_mark",
            colors::DIMPLE,
            Material::Marking,
            [c[0], c[1], top],
            d / 2.0,
            MARK_THICKNESS,
            32,
        ));
    }
    let placed = place_markings(pkg, markings, values);
    for (m, spec) in placed
        .iter()
        .zip(markings.iter().filter(|m| b.takes(m.face)))
    {
        let Some(panel) = b.panels().into_iter().find(|p| p.face == m.face) else {
            continue;
        };
        let asked = spec.color.as_ref().and_then(crate::spec::Color::rgba);
        let color = asked
            .or(palette.ink)
            .unwrap_or_else(|| panel.ink_color(palette.mark, &solids));
        let name = format!("marking_{}", m.name);
        solids.extend(panel.ink(&name, color, &marking_outline(m, spec.bold)));
    }
    Model {
        solids,
        markings: placed,
    }
}

/// How many sides the round parts of a body have.
pub(crate) fn sides(diameter: f64) -> usize {
    circle(diameter).len()
}

fn place_markings(
    pkg: &Package,
    markings: &[Marking],
    values: &BTreeMap<String, String>,
) -> Vec<PlacedMarking> {
    let mut placed: Vec<Option<PlacedMarking>> = vec![None; markings.len()];
    for (k, panel) in pkg.body.panels().iter().enumerate() {
        let on_it = |m: &Marking| m.face.map_or(k == 0, |f| f == panel.face);
        let own: Vec<(usize, &Marking)> = (markings.iter().enumerate())
            .filter(|(_, m)| on_it(m))
            .collect();
        for (i, m) in place_on(pkg, panel, &own, values) {
            placed[i] = Some(m);
        }
    }
    placed.into_iter().flatten().collect()
}

/// Places the lines of one side, given with their numbers.
fn place_on(
    pkg: &Package,
    panel: &Panel,
    own: &[(usize, &Marking)],
    values: &BTreeMap<String, String>,
) -> Vec<(usize, PlacedMarking)> {
    let usual = if pkg.reads_down && panel.face == Face::Top {
        270.0
    } else {
        panel.turn
    };
    let filled: Vec<(String, Vec<String>)> =
        own.iter().map(|(_, m)| fill(&m.text, values)).collect();
    // Lines with a place of their own take no part in the stack.
    let n = own.iter().filter(|(_, m)| m.at.is_none()).count().max(1) as f64;
    // The room along the text and across the lines, in the direction the markings read.
    let rotation = own.iter().find_map(|(_, m)| m.rotation).unwrap_or(usual);
    let [wide, high] = panel.size;
    let (run, across) = if rotation.to_radians().sin().abs() > 0.5 {
        (high, wide)
    } else {
        (wide, high)
    };
    let widest = filled
        .iter()
        .zip(own)
        .filter(|(_, (_, m))| m.height.is_none())
        .map(|((t, _), _)| f64::from(font::line_width(t, &style(1.0, 0.0, false))))
        .fold(0.0, f64::max)
        .max(0.5);
    // A chip's single line is printed large; molded bodies leave room around theirs.
    let fill = if matches!(pkg.body.kind, BodyKind::Chip { .. }) {
        0.8
    } else {
        0.55
    };
    let auto_h = (across * fill / (n * 1.6))
        .min(0.8 * run / widest)
        .clamp(0.1, 1.2);
    // The stack, down from the centre of its first line: 1.6 heights from line to line, the mean
    // of two that differ.
    let stacked: Vec<f64> = (own.iter())
        .filter(|(_, m)| m.at.is_none())
        .map(|(_, m)| m.height.unwrap_or(auto_h))
        .collect();
    let mut down = vec![0.0];
    for pair in stacked.windows(2) {
        down.push(down[down.len() - 1] + 1.6 * f64::midpoint(pair[0], pair[1]));
    }
    // The middle of the stack, from the top of its first line to the bottom of its last.
    let ends = stacked.last().unwrap_or(&0.0) - stacked.first().unwrap_or(&0.0);
    let middle = down[down.len() - 1] / 2.0 + ends / 4.0;
    let mut free = down.into_iter().map(|d| middle - d);
    let origin = panel.origin();
    own.iter()
        .zip(filled)
        .map(|((i, m), (text, parameters))| {
            let rotation = m.rotation.unwrap_or(usual);
            let (s, c) = rotation.to_radians().sin_cos();
            let at = m.at.unwrap_or_else(|| {
                let y = free.next().unwrap_or(0.0);
                [origin[0] - y * s, origin[1] + y * c]
            });
            let placed = PlacedMarking {
                name: if m.name.is_empty() {
                    format!("line_{}", i + 1)
                } else {
                    m.name.clone()
                },
                template: m.text.clone(),
                text,
                face: panel.face,
                at,
                height: m.height.unwrap_or(auto_h),
                rotation,
                parameters,
            };
            (*i, placed)
        })
        .collect()
}

fn style(height: f32, rotation: f32, bold: bool) -> StrokeStyle {
    StrokeStyle {
        height,
        width: 0.0,
        thickness: if bold { height * 0.2 } else { height * 0.14 },
        bold,
        italic: false,
        mirrored: false,
        rotation,
        anchor: Anchor {
            h: HAlign::Center,
            v: VAlign::Middle,
        },
        metrics: Metrics::KiCad,
        fit: 0.0,
        line_spacing: 1.0,
    }
}

/// The strokes of a placed marking, as polylines on the body top, and the pen width.
pub fn marking_strokes(m: &PlacedMarking, bold: bool) -> (Vec<Vec<[f64; 2]>>, f64) {
    let st = style(m.height as f32, m.rotation as f32, bold);
    let laid = font::layout(&m.text, [m.at[0] as f32, m.at[1] as f32], &st);
    let strokes = laid
        .strokes
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| [f64::from(p[0]), f64::from(p[1])])
                .collect()
        })
        .collect();
    (strokes, f64::from(laid.pen))
}

/// The ink of a placed marking as clean polygons (outline then holes): every stroke drawn
/// with round caps and joins and all of them merged, the way board text is built in 3D.
pub fn marking_outline(m: &PlacedMarking, bold: bool) -> Vec<Vec<Vec<[f64; 2]>>> {
    use i_overlay::mesh::float::stroke::offset::StrokeOffset;
    use i_overlay::mesh::float::style::{LineCap, LineJoin, StrokeStyle};
    let (strokes, pen) = marking_strokes(m, bold);
    // Round ends and joins: 16 segments per full circle keeps the polygon count low.
    let arc = std::f64::consts::TAU / 16.0;
    let style = StrokeStyle::new(pen)
        .line_join(LineJoin::Round(arc))
        .start_cap(LineCap::Round(arc))
        .end_cap(LineCap::Round(arc));
    let paths: Vec<Vec<[f64; 2]>> = strokes.into_iter().filter(|s| !s.is_empty()).collect();
    if paths.is_empty() {
        return Vec::new();
    }
    paths.stroke(style, false)
}

/// Adds the shells of `b` to `a` (a solid may hold several disjoint shells). The sum is no
/// longer one exact sphere or cylinder: STEP gets the faces.
pub fn append(a: &mut Solid, b: Solid) {
    let base = a.vertices.len() as u32;
    a.exact = None;
    if !b.holes.is_empty() {
        a.holes.resize(a.faces.len(), Vec::new());
        a.holes.extend(b.holes.into_iter().map(|face| {
            face.into_iter()
                .map(|l| l.into_iter().map(|i| i + base).collect())
                .collect()
        }));
    }
    a.vertices.extend(b.vertices);
    a.curves.extend(b.curves);
    a.blends.extend(b.blends);
    a.faces.extend(
        b.faces
            .into_iter()
            .map(|f| f.into_iter().map(|i| i + base).collect()),
    );
}

fn rect_ring(x: f64, y: f64, chamfer: f64) -> Vec<[f64; 2]> {
    let (hx, hy) = (x / 2.0, y / 2.0);
    if chamfer > 0.0 {
        vec![
            [-hx, -hy],
            [hx, -hy],
            [hx, hy],
            [-hx + chamfer, hy],
            [-hx, hy - chamfer],
        ]
    } else {
        vec![[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
    }
}

/// Segments of a round section: those of a body, large and seen from close, are finer.
pub(crate) fn circle(diameter: f64) -> Vec<[f64; 2]> {
    circle_of(diameter, if diameter > 2.0 { 32 } else { 16 })
}

fn circle_of(diameter: f64, n: usize) -> Vec<[f64; 2]> {
    plan::circle([0.0; 2], diameter / 2.0, n)
}

/// The solid of a shape, whose round parts have `around` sides or the usual count for their size.
pub(crate) fn shape_solid(
    name: &str,
    color: Rgba,
    material: Material,
    shape: &Shape,
    around: Option<usize>,
) -> Solid {
    match shape {
        Shape::Prism { ring, z0, z1 } => Solid::prism(name, color, material, ring, *z0, *z1),
        Shape::Rod {
            path,
            across,
            section,
            tips,
        } => {
            let (ring, round) = match section {
                Section::Round(d) => {
                    let n = around.unwrap_or_else(|| sides(*d));
                    (circle_of(*d, n), Some(d / 2.0))
                }
                Section::Flat { width, thickness } => (
                    plan::rect([-width / 2.0, -thickness / 2.0, width / 2.0, thickness / 2.0]),
                    None,
                ),
            };
            let across = [across[0], across[1], 0.0];
            Solid::tube(name, color, material, path, across, &ring, round).tipped(
                *tips,
                across,
                ring.len(),
            )
        }
        Shape::Plate {
            ring,
            holes,
            from,
            to,
            facing,
        } => {
            let holes: Vec<Vec<[f64; 2]>> = (holes.iter())
                .map(|(at, d)| {
                    let ring = circle(*d).into_iter();
                    ring.map(|p| [p[0] + at[0], p[1] + at[1]]).collect()
                })
                .collect();
            let plate = |from, to| Solid::plate(name, color, material, ring, &holes, from, to);
            match facing {
                PlateAxis::Up => plate(*from, *to),
                PlateAxis::Front => plate(-to, -from).upright(),
                PlateAxis::Side => plate(*from, *to).sideways(),
            }
        }
        Shape::Frame { ring, hole, z } => {
            let holes = std::slice::from_ref(hole);
            Solid::plate(name, color, material, ring, holes, z[0], z[1])
        }
        Shape::Cushion { ring, y, radius } => {
            let z = [-y[1], -y[0]];
            Solid::cushion(name, color, material, ring, z, *radius, false).upright()
        }
        Shape::Can { ring, z, radius } => {
            Solid::cushion(name, color, material, ring, *z, *radius, true)
        }
        Shape::Waist {
            at,
            z,
            radius,
            rise,
            ends,
        } => Solid::waist(name, color, material, *at, *z, *radius, *rise, *ends),
        Shape::Socket {
            min,
            max,
            front,
            openings,
            wide,
            deep,
            ..
        } => Solid::socket(
            name, color, material, *min, *max, *front, openings, *wide, *deep,
        ),
        Shape::Joined(shapes) => {
            let parts: Vec<Solid> = (shapes.iter())
                .map(|s| shape_solid(name, color, material, s, around))
                .collect();
            Solid::joined(&parts.iter().collect::<Vec<_>>())
                .or_else(|| parts.into_iter().next())
                .unwrap_or_else(|| Solid::prism(name, color, material, &[], 0.0, 0.0))
        }
        Shape::Bored { blank, bore } => {
            let whole = shape_solid(name, color, material, blank, around);
            let sides = around.unwrap_or_else(|| sides(2.0 * bore.radius));
            let plain = Bore {
                drawn: false,
                ..*bore
            };
            // A thread that does not close, which none of the usual ones do, gives way to a smooth hole.
            (thread::cut(&whole, bore, sides))
                .or_else(|| thread::cut(&whole, &plain, sides))
                .unwrap_or(whole)
        }
        Shape::Turned {
            base,
            axis,
            from,
            outline,
            skin,
            on,
        } => {
            if let Some(k) = skin {
                return Solid::turned_skin(
                    name,
                    color,
                    material,
                    *base,
                    *axis,
                    k.zero,
                    *from,
                    outline,
                    k.layer,
                    k.angles,
                    around.unwrap_or(32),
                );
            }
            let widest = (outline.iter()).fold(from[1], |m, t| m.max(t.end()[1]));
            let sides = around.unwrap_or_else(|| sides(on.unwrap_or(2.0 * widest)));
            let mut made =
                Solid::turned(name, color, material, *base, *axis, *from, outline, sides);
            if on.is_some() {
                // Ink: only what is seen of it, without its ends.
                made.retain_faces(|f| f.len() <= 4);
                made.drop_unused();
                made.sheet = true;
            }
            made
        }
    }
}

/// What is left of a cut corner when every side is moved in by `draft`.
fn left_of(chamfer: f64, draft: f64) -> f64 {
    chamfer - (2.0 - std::f64::consts::SQRT_2) * draft
}

/// The ring of [`rect_ring`] with every side moved in by `draft`. That shortens the cut corner;
/// one that would shrink to less than nothing is a sharp corner, still of two points.
fn inset(x: f64, y: f64, chamfer: f64, draft: f64) -> Vec<[f64; 2]> {
    let (x, y) = (x - 2.0 * draft, y - 2.0 * draft);
    if chamfer <= 0.0 {
        return rect_ring(x, y, 0.0);
    }
    let left = left_of(chamfer, draft);
    if left > 1e-6 {
        return rect_ring(x, y, left);
    }
    let mut ring = rect_ring(x, y, 0.0);
    ring.push(ring[3]);
    ring
}

/// A ring about the origin with a notch in the middle of each end along Y, `half` as wide as that
/// from the middle and down to `floor` from it.
fn notched(ring: &[[f64; 2]], half: f64, floor: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(ring.len() + 8);
    for (i, p) in ring.iter().enumerate() {
        let q = ring[(i + 1) % ring.len()];
        out.push(*p);
        // The two sides along X that reach over the middle.
        if (p[1] - q[1]).abs() < 1e-9 && p[0].min(q[0]) < -half && p[0].max(q[0]) > half {
            let (x, y) = (half.copysign(q[0] - p[0]), floor.copysign(p[1]));
            out.extend([[-x, p[1]], [-x, y], [x, y], [x, p[1]]]);
        }
    }
    out
}

fn body_solids(b: &Body, palette: Palette, mirror: [f64; 2]) -> Vec<Solid> {
    let color = palette.body;
    // A cut of less than a nanometre is no cut.
    let chamfer = if b.pin1_chamfer < 1e-6 {
        0.0
    } else {
        b.pin1_chamfer
    };
    let mirror = if chamfer > 0.0 { mirror } else { [1.0; 2] };
    let placed = |ring: Vec<[f64; 2]>| -> Vec<[f64; 2]> {
        (plan::mirrored(ring, mirror).into_iter())
            .map(|p| [p[0] + b.at[0], p[1] + b.at[1]])
            .collect()
    };
    let ring = placed(rect_ring(b.x, b.y, chamfer));
    let mut solids = match b.kind {
        BodyKind::Molded { parting, draft } => {
            let mut small = inset(b.x, b.y, chamfer, draft);
            let mut low = inset(b.x, b.y, chamfer, b.inset_below());
            let mut ring = rect_ring(b.x, b.y, chamfer);
            // A notch that the draft takes away is none.
            if let Some([width, depth]) = b.notches.filter(|n| n[1] > draft + 0.01) {
                let floor = b.y / 2.0 - depth;
                small = notched(&small, width / 2.0, floor);
                low = notched(&low, width / 2.0, floor);
                ring = notched(&ring, width / 2.0, floor);
            }
            let (small, low, ring) = (placed(small), placed(low), placed(ring));
            let mut sections: Vec<(&[[f64; 2]], f64)> = Vec::new();
            if parting > b.z0 + 1e-6 {
                sections.push((&low, b.z0));
                sections.push((&ring, parting));
            } else {
                sections.push((&ring, b.z0));
            }
            // The bevel is as wide and as high as what is left of the cut corner at the top.
            let room = b.z1 - parting.max(b.z0);
            let bevel = left_of(chamfer, draft);
            let below = placed(inset(b.x, b.y, chamfer, draft * (1.0 - bevel / room)));
            let mut top = inset(b.x, b.y, chamfer, draft);
            if let (true, [.., back, first, last]) = (b.beveled, &mut top[..]) {
                back[1] -= bevel;
                *first = *last;
            }
            let top = placed(top);
            if b.beveled && bevel > 1e-6 && bevel < room {
                sections.push((&below, b.z1 - bevel));
                sections.push((&top, b.z1));
            } else {
                sections.push((&small, b.z1));
            }
            vec![Solid::loft("body", color, Material::Body, &sections)]
        }
        BodyKind::Chip { radius, .. } => vec![Solid::rounded_bar(
            "body",
            color,
            Material::Body,
            [-b.x / 2.0, -b.y / 2.0, b.z0],
            [b.x / 2.0, b.y / 2.0, b.z1],
            radius,
            [false, false],
        )],
        BodyKind::Bga { substrate, ledge } => {
            let mid = b.z0 + substrate;
            vec![
                Solid::prism(
                    "substrate",
                    colors::LAMINATE,
                    Material::Substrate,
                    &ring,
                    b.z0,
                    mid,
                ),
                if ledge > 0.0 {
                    let foot = placed(inset(b.x, b.y, chamfer, ledge));
                    let slant = ledge + 0.5 * (b.z1 - mid);
                    let top = placed(inset(b.x, b.y, chamfer, slant));
                    let sections: [(&[[f64; 2]], f64); 2] = [(&foot, mid), (&top, b.z1)];
                    Solid::loft("body", color, Material::Body, &sections)
                } else {
                    Solid::prism("body", color, Material::Body, &ring, mid, b.z1)
                },
            ]
        }
        BodyKind::Capped {
            frame,
            ledge: [lx, ly],
            draft,
        } => {
            let foot = placed(rect_ring(b.x - 2.0 * lx, b.y - 2.0 * ly, 0.0));
            let (x, y) = (b.x - 2.0 * (lx + draft), b.y - 2.0 * (ly + draft));
            let top = placed(rect_ring(x, y, 0.0));
            let sections: [(&[[f64; 2]], f64); 2] = [(&foot, frame), (&top, b.z1)];
            vec![
                Solid::prism("base", color, Material::Body, &ring, b.z0, frame),
                Solid::loft("body", color, Material::Body, &sections),
            ]
        }
        BodyKind::Ceramic { lid, rim } => {
            let edge = b.z1 - lid;
            let [x, y] = [b.x / 2.0 - rim, b.y / 2.0 - rim];
            let cover = placed(plan::rect([-x, -y, x, y]));
            vec![
                Solid::prism("body", color, Material::Body, &ring, b.z0, edge),
                Solid::prism("lid", colors::CAN, Material::Metal, &cover, edge, b.z1),
            ]
        }
        BodyKind::Covered { substrate, cover } => {
            cover.solids(&ring, [b.z0, b.z0 + substrate, b.z1], color)
        }
        BodyKind::Parts => Vec::new(),
    };
    solids.extend(
        (b.parts.iter())
            .map(|p| {
                let color = p.color.unwrap_or(color);
                shape_solid(p.name, color, p.material, &p.shape, b.sides.map(|s| s[1]))
            })
            .filter(|s| !s.faces.is_empty()),
    );
    solids
}

/// What a part of a lead between two distances from the centre covers.
fn plan_box(side: Side, [from, to]: [f64; 2], along: f64, width: f64) -> Area {
    Area::between(
        side.at(from, along - width / 2.0),
        side.at(to, along + width / 2.0),
    )
}

/// A point of a lead's centre line and, on a bend, the line's direction there: how far it
/// points down from level, radians.
type LinePoint = ([f64; 2], Option<f64>);

/// Offsets a line both ways by `half`: square to its direction on a bend, so that both sides
/// are arcs too, and with mitred joints elsewhere. Returns the closed outline.
fn thicken(points: &[LinePoint], half: f64) -> Vec<[f64; 2]> {
    let line: Vec<[f64; 2]> = points.iter().map(|p| p.0).collect();
    let n = line.len();
    let normal = |i: usize| {
        let (a, b) = (line[i], line[i + 1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        [-dy / l, dx / l]
    };
    let offset = |k: f64| -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| {
                let m = if let Some(down) = points[i].1 {
                    [down.sin(), down.cos()]
                } else if i == 0 {
                    normal(0)
                } else if i == n - 1 {
                    normal(n - 2)
                } else {
                    let (a, b) = (normal(i - 1), normal(i));
                    let s = [a[0] + b[0], a[1] + b[1]];
                    let l = s[0].hypot(s[1]);
                    let u = [s[0] / l, s[1] / l];
                    let c = u[0] * b[0] + u[1] * b[1];
                    [u[0] / c, u[1] / c]
                };
                [line[i][0] + m[0] * half * k, line[i][1] + m[1] * half * k]
            })
            .collect()
    };
    let mut ring = offset(1.0);
    let mut lower = offset(-1.0);
    lower.reverse();
    ring.extend(lower);
    ring
}

/// The centre line of a gull-wing lead in its own plane: level out of the body, down from the
/// corner `a` to the corner `b`, and along the board to the tip, each bend an arc of a
/// 16-sided circle.
fn lead_line(start: f64, a: [f64; 2], b: [f64; 2], tip: f64, t: f64) -> Vec<LinePoint> {
    let (run, drop) = (b[0] - a[0], a[1] - b[1]);
    let slope = drop.atan2(run);
    let mut line = vec![([start, a[1]], None)];
    if run.hypot(drop) < 1e-9 {
        line.push(([tip, b[1]], None));
        return line;
    }
    // The bends meet halfway down the slope at most, and leave some of the level parts.
    let room = (0.48 * run.hypot(drop))
        .min(0.9 * (a[0] - start))
        .min(0.6 * (tip - b[0]));
    let half = (slope.abs() / 2.0).tan();
    let radius = (1.25 * t).min(room / half);
    // A tighter bend than this would fold the inner face over, and one of less than a degree
    // has facets too short to matter: keep the plain corner.
    let bends = if radius > 0.55 * t && slope.abs() > 0.02 {
        ((slope.abs() / (std::f64::consts::TAU / 16.0)).ceil() as usize).max(2)
    } else {
        0
    };
    let cut = radius * half;
    // Both arcs turn between level and the slope; the lower one mirrors the upper.
    let arc: Vec<LinePoint> = (0..=bends)
        .map(|k| {
            let turn = slope * k as f64 / bends.max(1) as f64;
            let across = radius * turn.abs().sin() - cut;
            let down = -radius * (1.0 - turn.cos()) * slope.signum();
            ([across, down], Some(turn))
        })
        .collect();
    if bends == 0 {
        line.extend([(a, None), (b, None)]);
    } else {
        line.extend(arc.iter().map(|(p, d)| ([a[0] + p[0], a[1] + p[1]], *d)));
        line.extend(
            arc.iter()
                .rev()
                .map(|(p, d)| ([b[0] - p[0], b[1] - p[1]], *d)),
        );
    }
    line.push(([tip, b[1]], None));
    line
}

/// Least that a gull-wing lead stands out of the body, 1 um.
const LEAST_LEAD: f64 = 0.001;

/// Checks that every lead of a package can be drawn, before [`build`] leaves out those that
/// cannot.
///
/// # Errors
/// [`Error::Invalid`] when a gull-wing lead does not reach beyond the body, or a size of a lead
/// or of the body is not a finite number.
pub fn check(pkg: &Package) -> Result<(), Error> {
    let palette = Palette {
        body: colors::TIN,
        lead: colors::TIN,
        plating: None,
        mark: colors::TIN,
        ink: None,
    };
    leads(pkg, palette).map(drop)
}

/// The solid of a lead with its name and colour. `None` when it cannot be drawn, and for a lead of
/// [shapes](Lead::Formed), which has more than one.
fn own_solid(number: &str, lead: &Lead, body: &Body, palette: Palette) -> Option<Solid> {
    let color = if matches!(lead, Lead::Ball { .. }) {
        colors::SOLDER
    } else {
        palette.lead
    };
    lead_solid(&format!("pin_{number}"), color, lead, body)
}

/// The solids of the leads for [`build_on`], after what [`check`] checks.
pub(crate) fn leads(pkg: &Package, palette: Palette) -> Result<Vec<Option<Solid>>, Error> {
    let mut solids = Vec::new();
    for (number, lead) in pkg.leads() {
        if let Lead::GullWing {
            side, tip, edge, ..
        } = lead
            && *tip - *edge < LEAST_LEAD
        {
            let [span, body] = if matches!(side, Side::Left | Side::Right) {
                ["E", "E1"]
            } else {
                ["D", "D1"]
            };
            return Err(Error::Invalid(format!(
                "lead {number} does not reach out of the body: {span} is {:.3} mm and {body} is {:.3} mm",
                2.0 * tip,
                2.0 * edge
            )));
        }
        let own = own_solid(number, lead, &pkg.body, palette);
        if let Some(s) = &own
            && s.vertices.iter().flatten().any(|v| !v.is_finite())
        {
            return Err(Error::Invalid(format!(
                "lead {number} has a size that is not a finite number"
            )));
        }
        solids.push(own);
    }
    Ok(solids)
}

/// How far from the centre a gull-wing lead starts, inside the body whose side is at `edge`.
pub(crate) fn lead_start(edge: f64) -> f64 {
    edge - 0.25_f64.min(edge * 0.2)
}

/// The outline of a gull-wing lead in its own plane, distances from the package's centre and
/// heights: level out of the body's side at `edge` with its centre at `exit_z`, down, and along
/// the board to `tip`. It never leaves that span.
///
/// The foot, from the corner where the undersides of slope and foot meet to the tip, is `foot`
/// long. It is shorter only where that is more than stands out of the body, and longer, up to
/// 1.12 thicknesses, only where that is too short to bend the lead in the room there is. A lead
/// that stands out by less than that is a wall down the body's side, as thick as it stands out.
///
/// The slope is steep, so that the foot is as long at the gauge plane, 0.25 mm up, where the
/// standards measure it, and the rest of the room is level. It leans more only where the foot is
/// too short for the bend.
fn lead_profile(edge: f64, tip: f64, foot: f64, t: f64, exit_z: f64) -> Vec<[f64; 2]> {
    // The part of the foot that the bend takes from its top at most, so that the tip has an end.
    const BEND: f64 = 0.9;
    // Sideways for each millimetre down: 8 degrees from upright.
    const LEAN: f64 = 0.14;
    let start = lead_start(edge);
    let (out, drop) = (tip - edge, exit_z - t / 2.0);
    // The top corner of the bend lies this much further out than the lower one.
    let bend = |run: f64| t * (drop.atan2(run) / 2.0).tan();
    let fits = |run: f64, foot: f64| bend(run) <= BEND * foot + 1e-9;
    let line = |run: f64, foot: f64| {
        let heel = tip - foot + bend(run) / 2.0;
        let line = lead_line(start, [heel - run, exit_z], [heel, t / 2.0], tip, t);
        thicken(&line, t / 2.0)
    };
    for foot in [foot.min(out), (t / BEND).min(out)] {
        // A little stays level.
        let room = out - foot;
        let most = room - (0.1 * room).min(0.01);
        for run in [(LEAN * drop).min(most), (0.7 * room).max(t).min(most), most] {
            if fits(run, foot) {
                return line(run, foot);
            }
        }
    }
    vec![
        [start, drop + t],
        [tip, drop + t],
        [tip, 0.0],
        [edge, 0.0],
        [edge, drop],
        [start, drop],
    ]
}

/// A metal lead of a constant `width` from its outline, distances from the package's centre and
/// heights.
fn plan_sweep(
    name: &str,
    color: Rgba,
    side: Side,
    along: f64,
    width: f64,
    profile: &[[f64; 2]],
) -> Solid {
    let (o, a) = (side.out(), side.along());
    let end = along + width / 2.0;
    Solid::sweep(
        name,
        color,
        Material::Metal,
        profile,
        [a[0] * end, a[1] * end, 0.0],
        [o[0], o[1], 0.0],
        [0.0, 0.0, 1.0],
        width,
    )
}

/// How far a lead goes into the bottom of a body that stands higher than the lead is thick.
pub(crate) fn overlap(body: &Body) -> f64 {
    (0.5 * (body.z1 - body.z0)).min(0.05)
}

/// Height of a ball for each millimetre of its diameter from which it is drawn as a column. Up to
/// there a ball that is higher than wide is drawn larger.
const MOST_BALL: f64 = 1.15;

/// How balls are faceted: around, and in bands from the board to the body. A package can have
/// thousands of them, and they shade smoothly.
const BALL: (usize, usize) = (8, 3);

fn lead_solid(name: &str, color: Rgba, lead: &Lead, body: &Body) -> Option<Solid> {
    let m = Material::Metal;
    Some(match lead {
        Lead::GullWing {
            side,
            along,
            width,
            tip,
            foot,
            thickness,
            exit_z,
            edge,
            shoulder,
        } => {
            if tip - edge < LEAST_LEAD {
                return None;
            }
            let profile = lead_profile(*edge, *tip, *foot, *thickness, *exit_z);
            let lead = plan_sweep(name, color, *side, *along, *width, &profile);
            match shoulder {
                Some([wide, long]) if wide > width && *long > 0.0 => {
                    let (o, a) = (side.out(), side.along());
                    lead.widened(
                        [o[0], o[1], 0.0],
                        [a[0], a[1], 0.0],
                        (wide - width) / 2.0,
                        [*edge, edge + long],
                    )
                }
                _ => lead,
            }
        }
        Lead::Flat {
            side,
            along,
            width,
            tip,
            foot,
            thickness,
            edge,
            body_bottom,
        } => {
            let s0 = body.flat_end(*edge, *tip, *foot);
            // The bottom of the body, which its draft makes smaller, ends here.
            let rise = tip.min(edge - body.inset_below());
            if body_bottom > thickness && rise > 0.0 {
                // The body stands higher: the lead goes up to it, just inside its side.
                let top = body_bottom + overlap(body);
                let back = (rise - thickness).max(0.0);
                let s0 = s0.min(back);
                let mut profile = vec![[s0, 0.0], [*tip, 0.0], [*tip, *thickness]];
                profile.extend([[rise, *thickness], [rise, top], [back, top]]);
                if s0 < back {
                    profile.extend([[back, *thickness], [s0, *thickness]]);
                }
                return Some(plan_sweep(name, color, *side, *along, *width, &profile));
            }
            let Area { lo, hi } = plan_box(*side, [s0, *tip], *along, *width);
            Solid::cuboid(
                name,
                color,
                m,
                [lo[0], lo[1], 0.0],
                [hi[0], hi[1], *thickness],
            )
        }
        Lead::NoLead {
            side,
            along,
            width,
            length,
            thickness,
            edge,
        } => {
            let ends = [edge - length, edge + 0.005];
            let Area { lo, hi } = plan_box(*side, ends, *along, *width);
            let top = if *thickness > body.z0 {
                *thickness
            } else {
                body.z0 + overlap(body)
            };
            Solid::cuboid(name, color, m, [lo[0], lo[1], 0.0], [hi[0], hi[1], top])
        }
        Lead::Ball {
            at,
            diameter,
            height,
        } => {
            // The ball touches the board with its round end and is cut by the substrate at
            // `height`, where it was reflowed onto the package land.
            if *height > MOST_BALL * diameter {
                // Higher than a ball can be: a column.
                let foot = [at[0], at[1], 0.0];
                let r = diameter / 2.0;
                let mut column = Solid::cylinder(name, color, m, foot, r, *height, BALL.0);
                column.curves.push(Curve {
                    shape: CurveShape::Cylinder([0.0, 0.0, 1.0]),
                    center: foot,
                    radius: r,
                    concave: false,
                });
                return Some(column);
            }
            // One that is hardly flattened is a little larger, so that it reaches the body.
            let r = (diameter / 2.0).max(height / 1.97);
            let center = [at[0], at[1], 0.999 * r];
            Solid::truncated_sphere(name, color, m, center, r, (0.0, *height), BALL.0, BALL.1)
        }
        Lead::Box { min, max } => {
            if (0..3).any(|k| max[k] - min[k] <= 0.0) {
                return None;
            }
            Solid::cuboid(name, color, m, *min, *max)
        }
        Lead::EndCap {
            side,
            min,
            max,
            radius,
        } => {
            if (0..3).any(|k| max[k] - min[k] <= 0.0) {
                return None;
            }
            let left = *side == Side::Left;
            Solid::rounded_bar(name, color, m, *min, *max, *radius, [left, !left])
        }
        Lead::Prism { ring, z0, z1 } => Solid::prism(name, color, m, ring, *z0, *z1),
        // Its shapes are solids of their own.
        Lead::Formed { .. } => return None,
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn marking_ink_is_merged_outlines() {
        let m = PlacedMarking {
            name: "part".into(),
            template: "O8".into(),
            text: "O8".into(),
            face: Face::Top,
            at: [0.0, 0.0],
            height: 1.0,
            rotation: 0.0,
            parameters: Vec::new(),
        };
        let ink = marking_outline(&m, false);
        // One piece per letter: "O" with one hole, "8" with two.
        assert_eq!(ink.len(), 2, "{ink:?}");
        let mut holes: Vec<usize> = ink.iter().map(|p| p.len() - 1).collect();
        holes.sort_unstable();
        assert_eq!(holes, [1, 2]);
        let panel = Panel::flat(Face::Top, [0.0, 0.0, 1.0], [2.0, 2.0]);
        let solid = panel.ink("marking_part", [1.0; 4], &ink).expect("ink");
        assert!(solid.sheet);
        assert_eq!(solid.faces.len(), 2);
        // A pen end is a half circle: 8 segments, 16 to the full circle.
        let ends = ink[0][0].len();
        assert!(ends < 80, "{ends} corners on the O");
    }
    use super::*;

    #[test]
    fn fills_known_fields_and_keeps_placeholders() {
        let mut v = BTreeMap::new();
        v.insert("part".to_owned(), "AB123".to_owned());
        let (t, p) = fill("{part}-{YYWW}", &v);
        assert_eq!(t, "AB123-{YYWW}");
        assert_eq!(p, vec!["part", "YYWW"]);
    }

    #[test]
    fn gull_wing_bends_are_sixteenths_of_a_circle() {
        // An SOIC lead: level, down a slope, level.
        let line = lead_line(1.7, [2.05, 0.85], [2.4, 0.1], 3.0, 0.2);
        let turn: Vec<f64> = line
            .windows(3)
            .map(|w| {
                let d = |a: [f64; 2], b: [f64; 2]| (b[1] - a[1]).atan2(b[0] - a[0]);
                (d(w[1].0, w[2].0) - d(w[0].0, w[1].0)).abs().to_degrees()
            })
            .collect();
        assert!(turn.len() >= 8, "{turn:?}");
        assert!(turn.iter().all(|t| *t <= 22.5 + 1e-9), "{turn:?}");
        // Down and back to level.
        let slope = (0.75f64).atan2(0.35).to_degrees();
        assert!((turn.iter().sum::<f64>() - 2.0 * slope).abs() < 1e-9);
        // Both faces of both bends are arcs, the inner ones hollow.
        let lead = thicken(&line, 0.1);
        let mut ring = lead;
        ring.reverse();
        let arcs = plan::arcs(&ring);
        assert_eq!(arcs.len(), 4, "{arcs:?}");
        assert_eq!(arcs.iter().filter(|a| a.concave).count(), 2);
        // No room for a bend: plain corners.
        assert_eq!(lead_line(1.7, [1.71, 0.3], [2.4, 0.1], 3.0, 0.2).len(), 4);
    }

    /// The length of the foot of a lead's outline: from where its underside, drawn on, meets the
    /// underside of its steepest part.
    fn foot_of(profile: &[[f64; 2]], tip: f64) -> f64 {
        // The undersides: the points from the last back to the tip on the board.
        let end = (profile.iter())
            .position(|p| (p[0] - tip).abs() < 1e-9 && p[1].abs() < 1e-9)
            .expect("a corner at the tip on the board");
        let steepest = profile[end..]
            .windows(2)
            .filter(|w| (w[1][1] - w[0][1]).abs() > 1e-9)
            .max_by(|a, b| {
                let s = |w: &[[f64; 2]]| (w[1][1] - w[0][1]).atan2(w[0][0] - w[1][0]);
                s(a).total_cmp(&s(b))
            })
            .expect("a slope");
        let [a, b] = [steepest[0], steepest[1]];
        tip - (a[0] - a[1] * (b[0] - a[0]) / (b[1] - a[1]))
    }

    fn crosses(p: &[[f64; 2]]) -> bool {
        let n = p.len();
        let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        (0..n).any(|i| {
            (i + 2..n).any(|j| {
                let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
                (j + 1) % n != i
                    && turn(a, b, c) * turn(a, b, d) < -1e-18
                    && turn(c, d, a) * turn(c, d, b) < -1e-18
            })
        })
    }

    #[test]
    fn gull_wing_leads_stay_in_their_span_with_the_foot_asked_for() {
        let mut seen = [0; 3];
        for edge in [0.3, 1.95, 14.0] {
            for out in [
                0.001, 0.05, 0.1, 0.12, 0.2, 0.21, 0.3, 0.42, 0.6, 1.05, 3.0, 30.0,
            ] {
                for t in [0.001, 0.08, 0.1, 0.12, 0.15, 0.2, 0.25, 0.5] {
                    for foot in [0.001, 0.05, 0.1, 0.2, 0.3, 0.45, 0.835, 1.27, 4.0] {
                        for drop in [0.01, 0.03, 0.1, 0.4, 1.5, 10.0] {
                            let tip = edge + out;
                            let p = lead_profile(edge, tip, foot, t, drop + t / 2.0);
                            let what = format!("edge {edge} out {out} c {t} L {foot} z {drop}");
                            for q in &p {
                                assert!(q[0].is_finite() && q[1].is_finite(), "{what}: {p:?}");
                                assert!(q[0] <= tip + 1e-9 && q[0] > 0.0, "{what}: {p:?}");
                                assert!(q[1] > -1e-9 && q[1] < drop + t + 1e-9, "{what}: {p:?}");
                            }
                            // It starts inside the body and stands on the board only outside.
                            let start = p.iter().map(|q| q[0]).fold(f64::MAX, f64::min);
                            assert!(start < edge, "{what}");
                            assert!(!crosses(&p), "{what}: {p:?}");
                            assert!(crate::solid::signed_area(&p).abs() > 1e-9, "{what}");
                            let made = foot_of(&p, tip);
                            assert!(made <= out + 1e-6, "{what}: foot {made}");
                            let asked = foot.min(out);
                            if (made - asked).abs() < 1e-6 {
                                seen[0] += 1;
                            } else if (made - out).abs() < 1e-6 {
                                // No room to bend it.
                                assert!(asked < made && made < 1.12 * t, "{what}: foot {made}");
                                seen[1] += 1;
                            } else {
                                assert!((made - t / 0.9).abs() < 1e-6, "{what}: foot {made}");
                                assert!(asked < made, "{what}: foot {made}");
                                seen[2] += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(seen.iter().all(|n| *n > 100), "{seen:?}");
    }

    #[test]
    fn inset_square() {
        // The same as moving the sides in, where the cut is long enough for that.
        for (chamfer, draft) in [(0.0, 0.1), (0.3, 0.1), (0.3, 0.0), (0.2, 0.3), (1.0, 0.2)] {
            let grown = plan::grow(&rect_ring(2.0, 3.0, chamfer), -draft);
            let r = inset(2.0, 3.0, chamfer, draft);
            assert_eq!(r.len(), grown.len());
            for (p, q) in r.iter().zip(&grown) {
                assert!((p[0] - q[0]).abs() < 1e-12 && (p[1] - q[1]).abs() < 1e-12);
            }
        }
        // Where it is not, no side turns around.
        let r = inset(2.0, 3.0, 0.05, 0.2);
        assert!((r[3][0] - r[4][0]).abs() < 1e-12 && (r[3][1] - r[4][1]).abs() < 1e-12);
        assert!((r[3][0] + 0.8).abs() < 1e-12 && (r[3][1] - 1.3).abs() < 1e-12);
    }
}
