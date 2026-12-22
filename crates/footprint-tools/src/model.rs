//! The 3D model: body, leads, pin 1 mark and markings as named solids.

use std::collections::BTreeMap;

use ecad_draw::Anchor;
use ecad_draw::font::{self, Metrics, StrokeStyle};
use ecad_model::geometry::{HAlign, VAlign};

use crate::package::{Body, BodyKind, Lead, Outline, Package, Section, Shape, Side};
use crate::solid::{Material, Rgba, Solid};
use crate::spec::{Marking, Pin1Mark};

/// Default colours.
pub mod colors {
    use crate::solid::Rgba;
    /// Black epoxy mold compound.
    pub const MOLD: Rgba = [0.09, 0.09, 0.10, 1.0];
    /// Matte tin leads.
    pub const TIN: Rgba = [0.80, 0.80, 0.82, 1.0];
    /// Solder balls.
    pub const SOLDER: Rgba = [0.72, 0.73, 0.75, 1.0];
    /// BGA laminate.
    pub const LAMINATE: Rgba = [0.24, 0.30, 0.20, 1.0];
    /// Ceramic capacitor body.
    pub const CERAMIC: Rgba = [0.70, 0.60, 0.44, 1.0];
    /// Thick-film resistor body.
    pub const RESISTOR: Rgba = [0.07, 0.07, 0.07, 1.0];
    /// Laser marking.
    pub const MARK: Rgba = [0.82, 0.82, 0.80, 1.0];
    /// Aluminium and steel cans, and copper tabs with their plating.
    pub const CAN: Rgba = [0.76, 0.77, 0.79, 1.0];
    /// White ceramic of leadless carriers, oscillators and arrays.
    pub const WHITE: Rgba = [0.88, 0.87, 0.83, 1.0];
    /// Glass and lacquer of diodes and film resistors.
    pub const LACQUER: Rgba = [0.55, 0.68, 0.72, 1.0];
    /// Sleeve of an electrolytic capacitor.
    pub const SLEEVE: Rgba = [0.10, 0.12, 0.20, 1.0];
    /// Diffused lens of a light-emitting diode.
    pub const LENS: Rgba = [0.80, 0.16, 0.13, 1.0];
    /// Pin 1 dimple.
    pub const DIMPLE: Rgba = [0.30, 0.30, 0.32, 1.0];
}

/// Thickness of the pin 1 mark above the body top.
pub const MARK_THICKNESS: f64 = 0.01;

/// Height of the flat marking ink above the body top: enough that viewers draw it over the
/// body, small enough not to matter to a fit check.
pub const MARK_LIFT: f64 = 0.01;

/// A marking line as placed on the model.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedMarking {
    /// Name.
    pub name: String,
    /// Template as the spec writes it.
    pub template: String,
    /// Text after the parameters were filled in.
    pub text: String,
    /// Centre on the body top.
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
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for s in &self.solids {
            let (a, b) = s.bounds();
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
        }
        (lo, hi)
    }
}

/// Colours of one model.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Body.
    pub body: Rgba,
    /// Leads.
    pub lead: Rgba,
    /// Markings.
    pub mark: Rgba,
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

/// Builds the model.
pub fn build(
    pkg: &Package,
    pin1: &Pin1Mark,
    markings: &[Marking],
    values: &BTreeMap<String, String>,
    palette: Palette,
) -> Model {
    let mut solids = body_solids(&pkg.body, palette);
    for (number, lead) in pkg.leads() {
        let name = format!("pin_{number}");
        let color = if matches!(lead, Lead::Ball { .. }) {
            colors::SOLDER
        } else {
            palette.lead
        };
        if let Lead::Formed { shapes, .. } = lead {
            let made = shapes
                .iter()
                .map(|s| shape_solid(&name, color, Material::Metal, s));
            solids.extend(made.filter(|s| !s.faces.is_empty()));
        } else if let Some(s) = lead_solid(&name, color, lead) {
            solids.push(s);
        }
    }
    let b = &pkg.body;
    let top = b.z1;
    if let Pin1Mark::Dot { diameter, at } = pin1 {
        let d = diameter.unwrap_or_else(|| (0.12 * b.x.min(b.y)).clamp(0.25, 1.0));
        let inset = 0.5 * d + 0.08 * b.x.min(b.y) + b.pin1_chamfer * 0.5 + draft_of(b);
        let c = at.or(b.mark).unwrap_or(match b.outline {
            Outline::Rect => [b.at[0] - b.x / 2.0 + inset, b.at[1] + b.y / 2.0 - inset],
            // Within the round part.
            _ => [b.at[0] - 0.25 * b.x, b.at[1] + 0.2 * b.y],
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
    for (m, spec) in placed.iter().zip(markings) {
        let color = spec
            .color
            .as_ref()
            .and_then(crate::spec::Color::rgba)
            .unwrap_or(palette.mark);
        if let Some(s) = marking_solid(m, spec.bold, color, top) {
            solids.push(s);
        }
    }
    Model {
        solids,
        markings: placed,
    }
}

fn draft_of(b: &Body) -> f64 {
    match b.kind {
        BodyKind::Molded { draft, .. } => draft,
        _ => 0.0,
    }
}

fn place_markings(
    pkg: &Package,
    markings: &[Marking],
    values: &BTreeMap<String, String>,
) -> Vec<PlacedMarking> {
    let b = &pkg.body;
    let default_rot = if pkg.reads_down { 270.0 } else { 0.0 };
    let filled: Vec<(String, Vec<String>)> =
        markings.iter().map(|m| fill(&m.text, values)).collect();
    let n = markings.len().max(1) as f64;
    // The room along the text and across the lines, in the direction the markings read.
    let rotation = markings
        .iter()
        .find_map(|m| m.rotation)
        .unwrap_or(default_rot);
    let (run, across) = if rotation.to_radians().sin().abs() > 0.5 {
        (b.y, b.x)
    } else {
        (b.x, b.y)
    };
    let usable_run = (run - 2.0 * draft_of(b)) * 0.8;
    let widest = filled
        .iter()
        .map(|(t, _)| f64::from(font::line_width(t, &style(1.0, 0.0, false))))
        .fold(0.0, f64::max)
        .max(0.5);
    // A chip's single line is printed large; molded bodies leave room around theirs.
    let fill = if matches!(b.kind, BodyKind::Chip { .. }) {
        0.8
    } else {
        0.55
    };
    let auto_h = (across * fill / (n * 1.6))
        .min(usable_run / widest)
        .clamp(0.1, 1.2);
    let pitch = auto_h * 1.6;
    markings
        .iter()
        .zip(filled)
        .enumerate()
        .map(|(i, (m, (text, parameters)))| {
            let rotation = m.rotation.unwrap_or(default_rot);
            let local = m.at.unwrap_or([0.0, ((n - 1.0) / 2.0 - i as f64) * pitch]);
            let (s, c) = rotation.to_radians().sin_cos();
            let at = if m.at.is_some() {
                local
            } else {
                [
                    b.at[0] + local[0] * c - local[1] * s,
                    b.at[1] + local[0] * s + local[1] * c,
                ]
            };
            PlacedMarking {
                name: if m.name.is_empty() {
                    format!("line_{}", i + 1)
                } else {
                    m.name.clone()
                },
                template: m.text.clone(),
                text,
                at,
                height: m.height.unwrap_or(auto_h),
                rotation,
                parameters,
            }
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

fn marking_solid(m: &PlacedMarking, bold: bool, color: Rgba, top: f64) -> Option<Solid> {
    let polygons = marking_outline(m, bold);
    if polygons.is_empty() {
        return None;
    }
    let name = format!("marking_{}", m.name);
    Some(Solid::region_face(
        &name,
        color,
        Material::Marking,
        &polygons,
        top + MARK_LIFT,
    ))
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

/// Adds the shells of `b` to `a` (a solid may hold several disjoint shells).
pub fn append(a: &mut Solid, b: Solid) {
    let base = a.vertices.len() as u32;
    a.vertices.extend(b.vertices);
    a.curves.extend(b.curves);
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
fn circle(diameter: f64) -> Vec<[f64; 2]> {
    let n = if diameter > 2.0 { 32 } else { 16 };
    (0..n)
        .map(|k| {
            let (s, c) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
            [c * diameter / 2.0, s * diameter / 2.0]
        })
        .collect()
}

fn shape_solid(name: &str, color: Rgba, material: Material, shape: &Shape) -> Solid {
    match shape {
        Shape::Prism { ring, z0, z1 } => Solid::prism(name, color, material, ring, *z0, *z1),
        Shape::Rod {
            path,
            across,
            section,
        } => {
            let (ring, round) = match section {
                Section::Round(d) => (circle(*d), Some(d / 2.0)),
                Section::Flat { width, thickness } => (
                    crate::plan::rect([
                        -width / 2.0,
                        -thickness / 2.0,
                        width / 2.0,
                        thickness / 2.0,
                    ]),
                    None,
                ),
            };
            let across = [across[0], across[1], 0.0];
            Solid::tube(name, color, material, path, across, &ring, round)
        }
        Shape::Plate {
            ring,
            holes,
            from,
            to,
            standing,
        } => {
            let holes: Vec<Vec<[f64; 2]>> = (holes.iter())
                .map(|(at, d)| {
                    let ring = circle(*d).into_iter();
                    ring.map(|p| [p[0] + at[0], p[1] + at[1]]).collect()
                })
                .collect();
            if *standing {
                Solid::plate(name, color, material, ring, &holes, -to, -from).upright()
            } else {
                Solid::plate(name, color, material, ring, &holes, *from, *to)
            }
        }
    }
}

fn body_solids(b: &Body, palette: Palette) -> Vec<Solid> {
    let color = palette.body;
    let ring: Vec<[f64; 2]> = rect_ring(b.x, b.y, b.pin1_chamfer)
        .into_iter()
        .map(|p| [p[0] + b.at[0], p[1] + b.at[1]])
        .collect();
    match b.kind {
        BodyKind::Molded { parting, draft } => {
            let small = crate::plan::grow(&ring, -draft);
            let mut sections: Vec<(&[[f64; 2]], f64)> = Vec::new();
            if parting > b.z0 + 1e-6 {
                sections.push((&small, b.z0));
                sections.push((&ring, parting));
            } else {
                sections.push((&ring, b.z0));
            }
            sections.push((&small, b.z1));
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
        BodyKind::Bga { substrate } => {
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
                Solid::prism("body", color, Material::Body, &ring, mid, b.z1),
            ]
        }
        BodyKind::Parts => (b.parts.iter())
            .map(|p| shape_solid(p.name, p.color.unwrap_or(color), p.material, &p.shape))
            .filter(|s| !s.faces.is_empty())
            .collect(),
    }
}

fn plan_box(
    side_out: [f64; 2],
    along_v: [f64; 2],
    s0: f64,
    s1: f64,
    along: f64,
    width: f64,
) -> ([f64; 2], [f64; 2]) {
    let pts = [
        [
            side_out[0] * s0 + along_v[0] * (along - width / 2.0),
            side_out[1] * s0 + along_v[1] * (along - width / 2.0),
        ],
        [
            side_out[0] * s1 + along_v[0] * (along + width / 2.0),
            side_out[1] * s1 + along_v[1] * (along + width / 2.0),
        ],
    ];
    (
        [pts[0][0].min(pts[1][0]), pts[0][1].min(pts[1][1])],
        [pts[0][0].max(pts[1][0]), pts[0][1].max(pts[1][1])],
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
    if slope.abs() < 1e-3 {
        line.push(([tip, b[1]], None));
        return line;
    }
    // The bends meet halfway down the slope at most, and leave some of the level parts.
    let room = (0.48 * run.hypot(drop))
        .min(0.9 * (a[0] - start))
        .min(0.6 * (tip - b[0]));
    let half = (slope.abs() / 2.0).tan();
    let radius = (1.25 * t).min(room / half);
    // A tighter bend than this would fold the inner face over: keep the plain corner.
    let bends = if radius > 0.55 * t {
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

fn lead_solid(name: &str, color: Rgba, lead: &Lead) -> Option<Solid> {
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
        } => {
            let t = *thickness;
            let start = edge - (0.25f64).min(edge * 0.2);
            let heel = (tip - foot).max(*edge + 2.0 * t);
            let mut shoulder = edge + (heel - edge) * 0.3;
            shoulder = shoulder.min(heel - t).max(*edge + 0.01);
            let line = lead_line(start, [shoulder, *exit_z], [heel, t / 2.0], *tip, t);
            let profile = thicken(&line, t / 2.0);
            let o = side.out();
            let a = side.along();
            let origin = [
                a[0] * (along + width / 2.0),
                a[1] * (along + width / 2.0),
                0.0,
            ];
            Solid::sweep(
                name,
                color,
                m,
                &profile,
                origin,
                [o[0], o[1], 0.0],
                [0.0, 0.0, 1.0],
                *width,
            )
        }
        Lead::Flat {
            side,
            along,
            width,
            tip,
            foot,
            thickness,
            edge,
            ..
        } => {
            let s0 = (tip - foot).min(edge - 0.2 * edge.min(*foot));
            let (lo, hi) = plan_box(side.out(), side.along(), s0, *tip, *along, *width);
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
            let (lo, hi) = plan_box(
                side.out(),
                side.along(),
                edge - length,
                edge + 0.005,
                *along,
                *width,
            );
            Solid::cuboid(
                name,
                color,
                m,
                [lo[0], lo[1], 0.0],
                [hi[0], hi[1], *thickness],
            )
        }
        Lead::Ball {
            at,
            diameter,
            height,
        } => {
            // The ball sits on the board, flattened a little where it was reflowed onto the
            // package land, and reaches up to the substrate at `height`.
            let r = diameter / 2.0;
            let top = height.min(diameter * 0.95);
            let center = [at[0], at[1], top - r * 0.94];
            Solid::truncated_sphere(name, color, m, center, r, (0.0, top), 16, 6)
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
        let solid = marking_solid(&m, false, [1.0; 4], 1.0).expect("ink");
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
        let mut ring = lead.clone();
        ring.reverse();
        let arcs = crate::plan::arcs(&ring);
        assert_eq!(arcs.len(), 4, "{arcs:?}");
        assert_eq!(arcs.iter().filter(|a| a.concave).count(), 2);
        // No room for a bend: plain corners.
        assert_eq!(lead_line(1.7, [1.71, 0.3], [2.4, 0.1], 3.0, 0.2).len(), 4);
    }

    #[test]
    fn inset_square() {
        let r = crate::plan::grow(&rect_ring(2.0, 2.0, 0.0), -0.1);
        assert!((r[0][0] + 0.9).abs() < 1e-12 && (r[0][1] + 0.9).abs() < 1e-12);
    }
}
