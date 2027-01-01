//! STEP AP214 export: every solid as a manifold B-rep of exact flat, cylindrical and spherical
//! faces, named and coloured.
//!
//! Each connected shell of a [`Solid`] becomes a `MANIFOLD_SOLID_BREP`, or a `BREP_WITH_VOIDS` where
//! there are hollows in it, named after the solid
//! (`body`, `pin_1`, `marking_date_code`). Copies of a pin carry their names on assembly occurrences.
//! Colours are `STYLED_ITEM`s on the solids, which KiCad, `FreeCAD` and the MCAD tools read.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};

use ecad_model::sets::Sets;

use crate::area;
use crate::model::Model;
use crate::solid::{
    Curve, CurveShape, Exact, P3, Rgba, Solid, add, cross, dot, normalize, scale, sub,
};

mod pins;

/// Header information.
#[derive(Debug, Clone, Default)]
pub struct StepInfo {
    /// Product name.
    pub name: String,
    /// Description written to the header.
    pub description: String,
    /// Time stamp (ISO 8601) for `FILE_NAME`; a fixed epoch when empty, so output is
    /// reproducible.
    pub timestamp: String,
}

struct Writer {
    /// The ids of the products so far: programs that keep parts by their id need one each.
    products: HashSet<String>,
    out: String,
    next: usize,
}

impl Writer {
    fn add(&mut self, entity: fmt::Arguments) -> usize {
        let id = self.next;
        self.next += 1;
        let _ = writeln!(self.out, "#{id}={entity};");
        id
    }
}

/// A STEP real: always with a decimal point, no `-0.`.
fn real(v: f64) -> String {
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    let mut s = format!("{v:.6}");
    while s.ends_with('0') {
        s.pop();
    }
    s
}

/// A text between quotes. A character outside ASCII is written by its number, with four digits where
/// they are enough, as most programs read that form.
fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('\'');
    for c in s.chars() {
        match c {
            '\'' => o.push_str("''"),
            '\\' => o.push_str("\\\\"),
            ' '..='~' => o.push(c),
            '\0'..='\u{7f}' => o.push('_'),
            '\u{80}'..='\u{ffff}' => {
                let _ = write!(o, "\\X2\\{:04X}\\X0\\", u32::from(c));
            }
            _ => {
                let _ = write!(o, "\\X4\\{:08X}\\X0\\", u32::from(c));
            }
        }
    }
    o.push('\'');
    o
}

/// Splits a solid's faces into connected shells.
fn shells(s: &Solid) -> Vec<Vec<usize>> {
    let mut joined = Sets::new(s.vertices.len());
    let mut join = |a: u32, b: u32| joined.join(a as usize, b as usize);
    for (i, f) in s.faces.iter().enumerate() {
        for w in f.windows(2) {
            join(w[0], w[1]);
        }
        // A hole belongs to its face's shell.
        for h in s.face_holes(i) {
            if let (Some(&a), Some(&b)) = (f.first(), h.first()) {
                join(a, b);
            }
            for w in h.windows(2) {
                join(w[0], w[1]);
            }
        }
    }
    let mut shells: Vec<Vec<usize>> = Vec::new();
    let mut places: HashMap<usize, usize> = HashMap::new();
    for (i, f) in s.faces.iter().enumerate() {
        // A face without corners has nothing to write.
        if f.is_empty() {
            continue;
        }
        let next = shells.len();
        let place = *places.entry(joined.find(f[0] as usize)).or_insert(next);
        if place == next {
            shells.push(Vec::new());
        }
        shells[place].push(i);
    }
    shells
}

/// The outlines of some faces, then their holes.
fn loops<'a>(s: &'a Solid, faces: &'a [usize]) -> impl Iterator<Item = &'a Vec<u32>> {
    let holes = faces.iter().flat_map(|f| s.face_holes(*f));
    faces.iter().map(|f| &s.faces[*f]).chain(holes)
}

/// The shells of a solid, each with those around the hollows in it, which face inward.
fn hollows(s: &Solid, shells: Vec<Vec<usize>>) -> Vec<(Vec<usize>, Vec<Vec<usize>>)> {
    if shells.len() < 2 {
        return shells.into_iter().map(|f| (f, Vec::new())).collect();
    }
    let bounds = |faces: &[usize]| {
        let corners = loops(s, faces).flatten();
        area::bounds(corners.map(|k| s.vertices[*k as usize]))
    };
    let (outer, inner): (Vec<_>, Vec<_>) =
        (shells.into_iter()).partition(|faces| s.volume_in(loops(s, faces)) > 0.0);
    let mut all: Vec<_> = (outer.into_iter())
        .map(|f| (bounds(&f), f, Vec::new()))
        .collect();
    let mut alone = Vec::new();
    for hollow in inner {
        let [lo, hi] = bounds(&hollow);
        let mut around: Vec<usize> = (0..all.len())
            .filter(|&i| {
                let [a, b] = all[i].0;
                (0..3).all(|k| a[k] <= lo[k] && hi[k] <= b[k])
            })
            .collect();
        // The box of a frame is around what is in its opening too.
        if around.len() > 1
            && let Some(&corner) = hollow.first().and_then(|f| s.faces[*f].first())
        {
            let p = s.vertices[corner as usize];
            around.retain(|&i| turns_around(s, &all[i].1, p) > 0.5);
        }
        // Of pieces within each other's hollows, the innermost.
        let size = |i: usize| {
            let [a, b] = all[i].0;
            (0..3).map(|k| b[k] - a[k]).product::<f64>()
        };
        let holder = (around.into_iter()).min_by(|&i, &j| size(i).total_cmp(&size(j)));
        match holder {
            Some(i) => all[i].2.push(hollow),
            None => alone.push(hollow),
        }
    }
    let whole = all.into_iter().map(|(_, f, voids)| (f, voids));
    whole
        .chain(alone.into_iter().map(|f| (f, Vec::new())))
        .collect()
}

/// How many times a closed shell goes around a point: 1 inside and 0 outside, by the angle that its
/// triangles take as seen from there.
fn turns_around(s: &Solid, faces: &[usize], p: P3) -> f64 {
    let length = |v: P3| dot(v, v).sqrt();
    let angle = |t: [u32; 3]| {
        let [a, b, c] = t.map(|k| sub(s.vertices[k as usize], p));
        let [l, m, n] = [a, b, c].map(length);
        let over = dot(a, cross(b, c));
        let under = l * m * n + dot(a, b) * n + dot(b, c) * l + dot(c, a) * m;
        2.0 * over.atan2(under)
    };
    let triangles = faces.iter().flat_map(|f| s.face_triangles(*f));
    triangles.map(angle).sum::<f64>() / (4.0 * std::f64::consts::PI)
}

/// Writes the model as a STEP file. Repeated pins share a solid, with a named placement for
/// each copy. The colour of a [`Plating`](crate::solid::Plating) carries its id as its name.
pub fn write(model: &Model, info: &StepInfo) -> String {
    let (body, pins) = pins::group(&model.solids);
    file(body, pins, info, |_| "")
}

/// Writes separate solids in model order, for readers that edit each pin by its solid id.
pub fn write_flat(model: &Model, info: &StepInfo) -> String {
    write_named(model, info, |_| "")
}

/// Like [`write_flat`], with a name for each colour, by which `pcb-scene3d` knows its finish.
pub(crate) fn write_named(
    model: &Model,
    info: &StepInfo,
    name_of: impl Fn(Rgba) -> &'static str,
) -> String {
    file(model.solids.iter().collect(), Vec::new(), info, name_of)
}

fn file(
    body: Vec<&Solid>,
    pins: Vec<pins::Pin<'_>>,
    info: &StepInfo,
    name_of: impl Fn(Rgba) -> &'static str,
) -> String {
    let mut w = Writer {
        products: HashSet::new(),
        out: String::new(),
        next: 1,
    };
    let stamp = if info.timestamp.is_empty() {
        "2000-01-01T00:00:00"
    } else {
        info.timestamp.as_str()
    };
    let name = if info.name.is_empty() {
        "package"
    } else {
        &info.name
    };
    let mut head = String::new();
    let _ = writeln!(head, "ISO-10303-21;\nHEADER;");
    let _ = writeln!(
        head,
        "FILE_DESCRIPTION(({}),'2;1');",
        text(if info.description.is_empty() {
            name
        } else {
            &info.description
        })
    );
    let _ = writeln!(
        head,
        "FILE_NAME({},{},(''),(''),'footprint-tools','footprint-tools','');",
        text(&format!("{name}.step")),
        text(stamp)
    );
    let _ = writeln!(
        head,
        "FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;"
    );

    let app = w.add(format_args!("APPLICATION_CONTEXT('automotive design')"));
    w.add(format_args!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"
    ));
    let pctx = w.add(format_args!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let root = product(&mut w, name, app, pctx);
    let len = w.add(format_args!(
        "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))"
    ));
    let ang = w.add(format_args!(
        "(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))"
    ));
    let sol = w.add(format_args!(
        "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())"
    ));
    let unc = w.add(format_args!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-06),#{len},'distance_accuracy_value','confusion accuracy')"
    ));
    let ctx = w.add(format_args!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{unc}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{len},#{ang},#{sol}))REPRESENTATION_CONTEXT('Context #1','3D Context with UNIT and UNCERTAINTY'))"
    ));
    let o = w.add(format_args!("CARTESIAN_POINT('',(0.,0.,0.))"));
    let z = w.add(format_args!("DIRECTION('',(0.,0.,1.))"));
    let x = w.add(format_args!("DIRECTION('',(1.,0.,0.))"));
    let origin = w.add(format_args!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"));

    let mut styled = Vec::new();
    if pins.is_empty() {
        representation(&mut w, name, root, body, ctx, origin, &mut styled);
    } else {
        let mut children = Vec::new();
        if !body.is_empty() {
            let base = product(&mut w, "body", app, pctx);
            let shape = representation(&mut w, "body", base, body, ctx, origin, &mut styled);
            let place = placement(&mut w, [0.0; 3], [0.0, 0.0, 1.0]);
            children.push(("body", base, shape, place));
        }
        let mut axes = [Some(x), None, None, None];
        for pin in pins {
            let name = &pin.solid.name;
            let part = product(&mut w, name, app, pctx);
            let shape = representation(&mut w, name, part, [pin.solid], ctx, origin, &mut styled);
            for p in pin.places {
                let across = axes[p.quarters].get_or_insert_with(|| {
                    direction(&mut w, pins::turn([1.0, 0.0, 0.0], p.quarters))
                });
                let at = point(&mut w, p.at);
                let place = w.add(format_args!("AXIS2_PLACEMENT_3D('',#{at},#{z},#{across})"));
                children.push((p.name, part, shape, place));
            }
        }
        let mut places = vec![origin];
        places.extend(children.iter().map(|c| c.3));
        let rep = w.add(format_args!(
            "SHAPE_REPRESENTATION({},({}),#{ctx})",
            text(name),
            list(&places)
        ));
        root.link(&mut w, rep);
        for (i, (name, child, shape, place)) in children.into_iter().enumerate() {
            let usage = w.add(format_args!(
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE('{}',{},'',#{},#{},$)",
                i + 1,
                text(name),
                root.definition,
                child.definition
            ));
            let of = w.add(format_args!("PRODUCT_DEFINITION_SHAPE('','',#{usage})"));
            let from = w.add(format_args!(
                "ITEM_DEFINED_TRANSFORMATION('','',#{origin},#{place})"
            ));
            let relation = w.add(format_args!(
                "(REPRESENTATION_RELATIONSHIP('','',#{shape},#{rep})\
                 REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{from})\
                 SHAPE_REPRESENTATION_RELATIONSHIP())"
            ));
            w.add(format_args!(
                "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{relation},#{of})"
            ));
        }
    }
    colors(&mut w, ctx, styled, name_of);
    format!("{head}{}ENDSEC;\nEND-ISO-10303-21;\n", w.out)
}

#[derive(Clone, Copy)]
struct Product {
    definition: usize,
    shape: usize,
}

impl Product {
    fn link(self, w: &mut Writer, rep: usize) {
        w.add(format_args!(
            "SHAPE_DEFINITION_REPRESENTATION(#{},#{rep})",
            self.shape
        ));
    }
}

fn product(w: &mut Writer, name: &str, app: usize, pctx: usize) -> Product {
    let mut id = name.to_owned();
    let mut n = 2;
    while !w.products.insert(id.clone()) {
        id = format!("{name}_{n}");
        n += 1;
    }
    let product = w.add(format_args!(
        "PRODUCT({},{},'',(#{pctx}))",
        text(&id),
        text(name)
    ));
    w.add(format_args!(
        "PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"
    ));
    let pdf = w.add(format_args!(
        "PRODUCT_DEFINITION_FORMATION('','',#{product})"
    ));
    let pdctx = w.add(format_args!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let definition = w.add(format_args!(
        "PRODUCT_DEFINITION('design','',#{pdf},#{pdctx})"
    ));
    let shape = w.add(format_args!(
        "PRODUCT_DEFINITION_SHAPE('','',#{definition})"
    ));
    Product { definition, shape }
}

fn representation<'a>(
    w: &mut Writer,
    name: &str,
    product: Product,
    solids: impl IntoIterator<Item = &'a Solid>,
    ctx: usize,
    origin: usize,
    styled: &mut Vec<(usize, &'a Solid)>,
) -> usize {
    let mut items = vec![origin];
    // Flat marking ink: surface models, in a surface representation tied to the solids'.
    let mut surfaces = Vec::new();
    for s in solids {
        if s.sheet {
            let shells: Vec<String> = shells(s)
                .iter()
                .map(|f| format!("#{}", write_shell(w, s, f)))
                .collect();
            if !shells.is_empty() {
                let model = w.add(format_args!(
                    "SHELL_BASED_SURFACE_MODEL({},({}))",
                    text(&s.name),
                    shells.join(",")
                ));
                surfaces.push(model);
                styled.push((model, s));
            }
            continue;
        }
        if let Some(exact) = s.exact {
            let brep = write_exact(w, &s.name, exact);
            items.push(brep);
            styled.push((brep, s));
            continue;
        }
        for (outer, voids) in hollows(s, shells(s)) {
            let shell = write_shell(w, s, &outer);
            let name = text(&s.name);
            let brep = if voids.is_empty() {
                w.add(format_args!("MANIFOLD_SOLID_BREP({name},#{shell})"))
            } else {
                let mut within = Vec::with_capacity(voids.len());
                for faces in voids {
                    let shell = write_shell(w, s, &faces);
                    within.push(w.add(format_args!("ORIENTED_CLOSED_SHELL('',*,#{shell},.T.)")));
                }
                let within = list(&within);
                w.add(format_args!("BREP_WITH_VOIDS({name},#{shell},({within}))"))
            };
            items.push(brep);
            styled.push((brep, s));
        }
    }
    let rep = w.add(format_args!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION({},({}),#{ctx})",
        text(name),
        list(&items)
    ));
    product.link(w, rep);
    if !surfaces.is_empty() {
        surfaces.insert(0, origin);
        let msr = w.add(format_args!(
            "MANIFOLD_SURFACE_SHAPE_REPRESENTATION({},({}),#{ctx})",
            text(name),
            list(&surfaces)
        ));
        w.add(format_args!(
            "SHAPE_REPRESENTATION_RELATIONSHIP('','',#{rep},#{msr})"
        ));
    }

    rep
}

fn colors(
    w: &mut Writer,
    ctx: usize,
    styled: Vec<(usize, &Solid)>,
    name_of: impl Fn(Rgba) -> &'static str,
) {
    // Colours, one style per distinct colour and plating.
    let mut styles: HashMap<([u32; 4], Option<&str>), usize> = HashMap::new();
    let mut styled_items = Vec::new();
    for (brep, solid) in styled {
        let (c, plating) = (solid.color, solid.plating.map(|p| p.id));
        let key = (c.map(f32::to_bits), plating);
        let psa = if let Some(&p) = styles.get(&key) {
            p
        } else {
            let col = w.add(format_args!(
                "COLOUR_RGB('{}',{},{},{})",
                plating.unwrap_or_else(|| name_of(c)),
                real(f64::from(c[0])),
                real(f64::from(c[1])),
                real(f64::from(c[2]))
            ));
            let fac = w.add(format_args!("FILL_AREA_STYLE_COLOUR('',#{col})"));
            let fa = w.add(format_args!("FILL_AREA_STYLE('',(#{fac}))"));
            let ssfa = w.add(format_args!("SURFACE_STYLE_FILL_AREA(#{fa})"));
            let mut look = vec![ssfa];
            if c[3] < 1.0 {
                let clear = w.add(format_args!(
                    "SURFACE_STYLE_TRANSPARENT({})",
                    real(1.0 - f64::from(c[3]))
                ));
                look.push(w.add(format_args!(
                    "SURFACE_STYLE_RENDERING_WITH_PROPERTIES(.NORMAL_SHADING.,#{col},(#{clear}))"
                )));
            }
            let sss = w.add(format_args!("SURFACE_SIDE_STYLE('',({}))", list(&look)));
            let ssu = w.add(format_args!("SURFACE_STYLE_USAGE(.BOTH.,#{sss})"));
            let p = w.add(format_args!("PRESENTATION_STYLE_ASSIGNMENT((#{ssu}))"));
            styles.insert(key, p);
            p
        };
        styled_items.push(w.add(format_args!("STYLED_ITEM('color',(#{psa}),#{brep})")));
    }
    // A representation has at least one item.
    if !styled_items.is_empty() {
        w.add(format_args!(
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({}),#{ctx})",
            list(&styled_items)
        ));
    }
}

fn point(w: &mut Writer, p: [f64; 3]) -> usize {
    w.add(format_args!(
        "CARTESIAN_POINT('',({},{},{}))",
        real(p[0]),
        real(p[1]),
        real(p[2])
    ))
}

/// A placement whose reference direction is along X.
fn placement(w: &mut Writer, at: [f64; 3], z: [f64; 3]) -> usize {
    frame(w, at, z, [1.0, 0.0, 0.0])
}

/// A horizontal circle edge (counter-clockwise from above), closed on one vertex.
fn circle_edge(w: &mut Writer, c: [f64; 3], r: f64) -> usize {
    let ax = placement(w, c, [0.0, 0.0, 1.0]);
    let circle = w.add(format_args!("CIRCLE('',#{ax},{})", real(r)));
    let p = point(w, [c[0] + r, c[1], c[2]]);
    let v = w.add(format_args!("VERTEX_POINT('',#{p})"));
    w.add(format_args!("EDGE_CURVE('',#{v},#{v},#{circle},.T.)"))
}

fn disc_face(w: &mut Writer, c: [f64; 3], edge: usize, up: bool) -> usize {
    let sense = if up { ".T." } else { ".F." };
    let oe = w.add(format_args!("ORIENTED_EDGE('',*,*,#{edge},{sense})"));
    let lp = w.add(format_args!("EDGE_LOOP('',(#{oe}))"));
    let b = w.add(format_args!("FACE_OUTER_BOUND('',#{lp},.T.)"));
    let ax = placement(w, c, [0.0, 0.0, if up { 1.0 } else { -1.0 }]);
    let pl = w.add(format_args!("PLANE('',#{ax})"));
    w.add(format_args!("ADVANCED_FACE('',(#{b}),#{pl},.T.)"))
}

/// A curved side face between a lower and an upper circle edge.
fn band_face(w: &mut Writer, surface: usize, lower: usize, upper: usize) -> usize {
    let a = w.add(format_args!("ORIENTED_EDGE('',*,*,#{lower},.T.)"));
    let la = w.add(format_args!("EDGE_LOOP('',(#{a}))"));
    let ba = w.add(format_args!("FACE_BOUND('',#{la},.T.)"));
    let b = w.add(format_args!("ORIENTED_EDGE('',*,*,#{upper},.F.)"));
    let lb = w.add(format_args!("EDGE_LOOP('',(#{b}))"));
    let bb = w.add(format_args!("FACE_BOUND('',#{lb},.T.)"));
    w.add(format_args!(
        "ADVANCED_FACE('',(#{ba},#{bb}),#{surface},.T.)"
    ))
}

fn write_exact(w: &mut Writer, name: &str, e: Exact) -> usize {
    let (bottom_c, r0, top_c, r1, surface) = match e {
        Exact::Sphere { center, radius } => return write_sphere(w, name, center, radius),
        Exact::TruncatedSphere {
            center,
            radius,
            z0,
            z1,
        } => {
            let r = |z: f64| (radius * radius - (z - center[2]).powi(2)).max(0.0).sqrt();
            let ax = placement(w, center, [0.0, 0.0, 1.0]);
            let surf = w.add(format_args!("SPHERICAL_SURFACE('',#{ax},{})", real(radius)));
            (
                [center[0], center[1], z0],
                r(z0),
                [center[0], center[1], z1],
                r(z1),
                surf,
            )
        }
        Exact::Cylinder {
            center,
            radius,
            height,
        } => {
            let ax = placement(w, center, [0.0, 0.0, 1.0]);
            let surf = w.add(format_args!(
                "CYLINDRICAL_SURFACE('',#{ax},{})",
                real(radius)
            ));
            (
                center,
                radius,
                [center[0], center[1], center[2] + height],
                radius,
                surf,
            )
        }
    };
    let lower = circle_edge(w, bottom_c, r0);
    let upper = circle_edge(w, top_c, r1);
    let f0 = disc_face(w, bottom_c, lower, false);
    let f1 = disc_face(w, top_c, upper, true);
    let side = band_face(w, surface, lower, upper);
    let shell = w.add(format_args!("CLOSED_SHELL('',(#{f0},#{f1},#{side}))"));
    w.add(format_args!("MANIFOLD_SOLID_BREP({},#{shell})", text(name)))
}

/// A full sphere as eight equal faces between vertices on the axes, so that both poles are
/// vertices and no face holds a seam or a pole of its surface.
fn write_sphere(w: &mut Writer, name: &str, center: [f64; 3], radius: f64) -> usize {
    const SIGNS: [f64; 2] = [1.0, -1.0];
    let unit = |axis: usize, sign: usize| {
        let mut u = [0.0; 3];
        u[axis] = SIGNS[sign];
        u
    };
    let vertices = [0, 1, 2].map(|axis| {
        [0, 1].map(|sign| {
            let p = point(w, add(center, scale(unit(axis, sign), radius)));
            w.add(format_args!("VERTEX_POINT('',#{p})"))
        })
    });
    // Quarter circles from each axis to the next, by the axis and the signs at both ends.
    let edges = [0, 1, 2].map(|axis| {
        let next = (axis + 1) % 3;
        [0, 1].map(|s| {
            [0, 1].map(|t| {
                let (from, to) = (unit(axis, s), unit(next, t));
                let ax = frame(w, center, cross(from, to), from);
                let circle = w.add(format_args!("CIRCLE('',#{ax},{})", real(radius)));
                let (a, b) = (vertices[axis][s], vertices[next][t]);
                w.add(format_args!("EDGE_CURVE('',#{a},#{b},#{circle},.T.)"))
            })
        })
    });
    let mut faces = Vec::with_capacity(8);
    for corner in 0..8 {
        let sign = [0, 1, 2].map(|axis| corner >> axis & 1);
        // Seen from outside, X to Y to Z turns to the left in every other octant.
        let left = sign.iter().sum::<usize>() % 2 == 0;
        let mut side = [0, 1, 2].map(|axis| {
            let edge = edges[axis][sign[axis]][sign[(axis + 1) % 3]];
            let sense = if left { ".T." } else { ".F." };
            w.add(format_args!("ORIENTED_EDGE('',*,*,#{edge},{sense})"))
        });
        if !left {
            side.reverse();
        }
        let lp = w.add(format_args!("EDGE_LOOP('',({}))", list(&side)));
        let bound = w.add(format_args!("FACE_OUTER_BOUND('',#{lp},.T.)"));
        let back = normalize(sign.map(|s| -SIGNS[s]));
        let ax = frame(w, center, normalize(cross(back, [1.0, 0.0, 0.0])), back);
        let surface = w.add(format_args!("SPHERICAL_SURFACE('',#{ax},{})", real(radius)));
        faces.push(w.add(format_args!("ADVANCED_FACE('',(#{bound}),#{surface},.T.)")));
    }
    let shell = w.add(format_args!("CLOSED_SHELL('',({}))", list(&faces)));
    w.add(format_args!("MANIFOLD_SOLID_BREP({},#{shell})", text(name)))
}

fn direction(w: &mut Writer, d: [f64; 3]) -> usize {
    w.add(format_args!(
        "DIRECTION('',({},{},{}))",
        real(d[0]),
        real(d[1]),
        real(d[2])
    ))
}

/// A placement with its own reference direction.
fn frame(w: &mut Writer, at: [f64; 3], z: [f64; 3], x: [f64; 3]) -> usize {
    let (p, z, x) = (point(w, at), direction(w, z), direction(w, x));
    w.add(format_args!("AXIS2_PLACEMENT_3D('',#{p},#{z},#{x})"))
}

/// A face as STEP gets it: one flat face of the solid, or all facets of one curved surface.
struct Patch {
    face: usize,
    curve: Option<Curve>,
    /// Vertex loops, counter-clockwise seen from outside, the outline first.
    loops: Vec<Vec<u32>>,
}

/// Joins the facets of each curved surface; also gives the patch on the left of every
/// directed edge between two patches.
fn patches(s: &Solid, faces: &[usize]) -> (Vec<Patch>, HashMap<(u32, u32), usize>) {
    let sides = |l: &[u32]| -> Vec<(u32, u32)> {
        (0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()])).collect()
    };
    // The facets of a thread stay: its surface has no exact form in STEP.
    let exact = |c: &usize| !matches!(s.curves[*c].shape, CurveShape::Thread { .. });
    let curves: HashMap<usize, usize> = faces
        .iter()
        .filter_map(|&f| Some((f, s.face_curve(f).filter(exact)?)))
        .collect();
    let owner: HashMap<(u32, u32), usize> = curves
        .keys()
        .flat_map(|&f| sides(&s.faces[f]).into_iter().map(move |e| (e, f)))
        .collect();
    let mut out: Vec<Patch> = Vec::new();
    let mut done = HashSet::new();
    for &face in faces {
        let own = || {
            std::iter::once(&s.faces[face])
                .chain(s.face_holes(face))
                .cloned()
                .collect::<Vec<_>>()
        };
        let Some(&curve) = curves.get(&face) else {
            out.push(Patch {
                face,
                curve: None,
                loops: own(),
            });
            continue;
        };
        if !done.insert(face) {
            continue;
        }
        let mut group = vec![face];
        let mut next = HashMap::new();
        let mut at = 0;
        while let Some(&f) = group.get(at) {
            at += 1;
            for (a, b) in sides(&s.faces[f]) {
                match owner.get(&(b, a)) {
                    Some(o) if curves[o] == curve => {
                        if done.insert(*o) {
                            group.push(*o);
                        }
                    }
                    _ => {
                        next.insert(a, b);
                    }
                }
            }
        }
        // Around the patch. A surface that closes on itself has no single outline: a surface
        // of revolution becomes two halves, and any other keeps its facets.
        let curved = |face, outline| Patch {
            face,
            curve: Some(s.curves[curve]),
            loops: vec![outline],
        };
        if let Some(outline) = around(next) {
            out.push(curved(face, outline));
        } else if let Some(halves) = halves(s, &group, s.curves[curve]) {
            out.extend(halves.map(|(face, outline)| curved(face, outline)));
        } else {
            out.extend(group.into_iter().map(|face| Patch {
                face,
                curve: None,
                loops: vec![s.faces[face].clone()],
            }));
        }
    }
    let mut left = HashMap::new();
    for (i, p) in out.iter().enumerate() {
        for l in &p.loops {
            left.extend(sides(l).into_iter().map(|e| (e, i)));
        }
    }
    (out, left)
}

/// The single loop that directed edges, by their start, make up.
fn around(mut next: HashMap<u32, u32>) -> Option<Vec<u32>> {
    let start = next.keys().copied().min()?;
    let mut outline = Vec::with_capacity(next.len());
    let mut v = start;
    while let Some(b) = next.remove(&v) {
        outline.push(b);
        v = b;
    }
    (next.is_empty() && v == start).then_some(outline)
}

/// The two halves of a surface of revolution that is closed around and cut square, each as one
/// of its facets and an outline.
fn halves(s: &Solid, group: &[usize], c: Curve) -> Option<[(usize, Vec<u32>); 2]> {
    let axis = match c.shape {
        CurveShape::Cylinder(axis)
        | CurveShape::Torus { axis, .. }
        | CurveShape::Thread { axis, .. } => axis,
        // Part of a solid of revolution, whose other surfaces know the axis.
        CurveShape::Sphere => s.curves.iter().find_map(|c| match c.shape {
            CurveShape::Cylinder(axis) | CurveShape::Torus { axis, .. } => Some(axis),
            CurveShape::Sphere | CurveShape::Thread { .. } => None,
        })?,
    };
    // A whole ball has no border to write.
    let sides: HashSet<(u32, u32)> = (group.iter().map(|&f| &s.faces[f]))
        .flat_map(|l| (0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()])))
        .collect();
    if sides.iter().all(|(a, b)| sides.contains(&(*b, *a))) {
        return None;
    }
    let away = |p: [f64; 3]| {
        let d = sub(p, c.center);
        sub(d, scale(axis, dot(d, axis)))
    };
    let along = |v: u32| dot(sub(s.vertices[v as usize], c.center), axis);
    let ends: Vec<f64> = (group.iter().flat_map(|&f| &s.faces[f]))
        .map(|&v| along(v))
        .collect();
    let lo = ends.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = ends.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let straight = matches!(c.shape, CurveShape::Cylinder(_));
    if straight && (ends.iter()).any(|e| (e - lo).abs() > 1e-6 && (e - hi).abs() > 1e-6) {
        return None;
    }
    // From facet to facet around the axis.
    let turn = |f: usize| {
        let middle = (s.faces[f].iter()).fold([0.0; 3], |m, &v| add(m, s.vertices[v as usize]));
        let r = away(scale(middle, 1.0 / s.faces[f].len() as f64));
        let first = away(s.vertices[s.faces[group[0]][0] as usize]);
        dot(cross(first, r), axis).atan2(dot(first, r))
    };
    let mut sorted: Vec<(f64, usize)> = group.iter().map(|&f| (turn(f), f)).collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (one, two) = sorted.split_at(sorted.len() / 2);
    let half = |part: &[(f64, usize)]| {
        let edges: HashSet<(u32, u32)> = (part.iter())
            .flat_map(|(_, f)| {
                let l = &s.faces[*f];
                (0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()]))
            })
            .collect();
        // An edge between two facets of the half runs both ways.
        let border = (edges.iter())
            .filter(|(a, b)| !edges.contains(&(*b, *a)))
            .copied()
            .collect();
        Some((part.first()?.1, around(border)?))
    };
    Some([half(one)?, half(two)?])
}

/// Splits a loop into edges, as vertex runs that share their ends: all of a curved patch's
/// border with one neighbour is one edge, unless one of `ends` is on it.
fn runs(
    l: &[u32],
    own: usize,
    all: &[Patch],
    left: &HashMap<(u32, u32), usize>,
    ends: &HashSet<u32>,
) -> Vec<Vec<u32>> {
    let n = l.len();
    let beside = |k: usize| left.get(&(l[(k + 1) % n], l[k % n])).copied();
    // Whether the edge that ends in vertex `k` goes on after it.
    let goes_on = |k: usize| {
        let (a, b) = (beside(k + n - 1), beside(k));
        let round = |p: usize| all[p].curve.is_some();
        let ends = ends.contains(&l[k % n]);
        !ends && a == b && a.is_some_and(|p| round(p) || round(own))
    };
    let Some(first) = (0..n).find(|k| !goes_on(*k)) else {
        return (0..n).map(|k| vec![l[k], l[(k + 1) % n]]).collect();
    };
    let mut out: Vec<Vec<u32>> = Vec::new();
    for k in first..first + n {
        let end = l[(k + 1) % n];
        match out.last_mut() {
            Some(run) if goes_on(k % n) => run.push(end),
            _ => out.push(vec![l[k % n], end]),
        }
    }
    out
}

/// The circle through the first, the middle and the last of a run of vertices on one.
fn circle_through(w: &mut Writer, run: &[[f64; 3]]) -> Option<usize> {
    let (p, m, q) = (run[0], *run.get(run.len() / 2)?, *run.last()?);
    let (a, b) = (sub(m, p), sub(q, p));
    let n = cross(a, b);
    let size = dot(n, n);
    if run.len() < 3 || size < 1e-18 {
        return None;
    }
    // From the first point to the middle of the circle around the triangle.
    let to = scale(
        add(scale(cross(n, a), dot(b, b)), scale(cross(b, n), dot(a, a))),
        0.5 / size,
    );
    let ax = frame(w, add(p, to), normalize(n), normalize(scale(to, -1.0)));
    Some(w.add(format_args!(
        "CIRCLE('',#{ax},{})",
        real(dot(to, to).sqrt())
    )))
}

/// The line or circle through a run of vertices on the border of `curves`.
fn edge_geometry(w: &mut Writer, run: &[[f64; 3]], curves: impl Iterator<Item = Curve>) -> usize {
    let d = sub(run[run.len() - 1], run[0]);
    for c in curves {
        let CurveShape::Cylinder(axis) = c.shape else {
            if let Some(circle) = circle_through(w, run) {
                return circle;
            }
            continue;
        };
        if dot(d, axis).abs() > 1e-6 {
            continue;
        }
        let from = c.radial(run[0]);
        let turn = cross(from, c.radial(run[1]));
        let axis = if dot(turn, axis) < 0.0 {
            scale(axis, -1.0)
        } else {
            axis
        };
        let ax = frame(w, sub(run[0], from), axis, normalize(from));
        return w.add(format_args!("CIRCLE('',#{ax},{})", real(c.radius)));
    }
    let (p, u) = (point(w, run[0]), direction(w, normalize(d)));
    let vec = w.add(format_args!("VECTOR('',#{u},{})", real(dot(d, d).sqrt())));
    w.add(format_args!("LINE('',#{p},#{vec})"))
}

/// The surface of a patch and whether its normal points out of the solid.
fn surface(w: &mut Writer, s: &Solid, p: &Patch) -> (usize, bool) {
    let f = &s.faces[p.face];
    let p0 = s.vertices[f[0] as usize];
    let exact = |c: &Curve| !matches!(c.shape, CurveShape::Thread { .. });
    let Some(c) = p.curve.filter(exact) else {
        let along = normalize(sub(s.vertices[f[1] as usize], p0));
        let ax = frame(w, p0, s.face_normal(f), along);
        return (w.add(format_args!("PLANE('',#{ax})")), true);
    };
    // The seam goes on the far side, and a sphere's poles beside the patch.
    let mean = p.loops[0].iter().fold([0.0; 3], |m, v| {
        let r = c.radial(s.vertices[*v as usize]);
        // The seam of a torus is on the far side of its axis.
        let r = match c.shape {
            CurveShape::Torus { axis, .. } => {
                let d = sub(s.vertices[*v as usize], c.center);
                sub(d, scale(axis, dot(d, axis)))
            }
            _ => r,
        };
        add(m, normalize(r))
    });
    let back = scale(normalize(mean), -1.0);
    let (axis, kind) = match c.shape {
        CurveShape::Cylinder(axis) | CurveShape::Thread { axis, .. } => {
            (axis, "CYLINDRICAL_SURFACE")
        }
        CurveShape::Torus { axis, major } => {
            let ax = frame(w, c.center, axis, back);
            let (major, minor) = (real(major), real(c.radius));
            let id = w.add(format_args!("TOROIDAL_SURFACE('',#{ax},{major},{minor})"));
            return (id, !c.concave);
        }
        CurveShape::Sphere => {
            let least = (0..3)
                .min_by(|a, b| back[*a].abs().total_cmp(&back[*b].abs()))
                .unwrap_or(0);
            let mut e = [0.0; 3];
            e[least] = 1.0;
            (normalize(cross(back, e)), "SPHERICAL_SURFACE")
        }
    };
    let ax = frame(w, c.center, axis, back);
    let id = w.add(format_args!("{kind}('',#{ax},{})", real(c.radius)));
    (id, !c.concave)
}

fn list(ids: &[usize]) -> String {
    ids.iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Writes a connected set of faces: a `CLOSED_SHELL` for a solid, an `OPEN_SHELL` for a sheet.
fn write_shell(w: &mut Writer, s: &Solid, faces: &[usize]) -> usize {
    let (all, left) = patches(s, faces);
    let at = |v: u32| s.vertices[v as usize];
    let mut vertices: HashMap<u32, usize> = HashMap::new();
    // By the patches on both sides and the end vertices, with the vertex it starts from.
    let mut edges: HashMap<[usize; 4], (usize, u32)> = HashMap::new();
    let mut face_ids = Vec::new();
    // Where a round leg touches the edge of its plate, an edge ends for the plate and would go on for the leg.
    let none = HashSet::new();
    let loops = (all.iter().enumerate()).flat_map(|(own, p)| p.loops.iter().map(move |l| (own, l)));
    let ends: HashSet<u32> = loops
        .flat_map(|(own, l)| runs(l, own, &all, &left, &none))
        .filter_map(|run| run.first().copied())
        .collect();
    for (own, patch) in all.iter().enumerate() {
        let mut bounds = Vec::new();
        for (li, l) in patch.loops.iter().enumerate() {
            let mut oriented = Vec::with_capacity(l.len());
            for run in runs(l, own, &all, &left, &ends) {
                let (a, b) = (run[0], run[run.len() - 1]);
                let other = left.get(&(run[1], run[0])).copied().unwrap_or(own);
                let key = [
                    own.min(other),
                    own.max(other),
                    a.min(b) as usize,
                    a.max(b) as usize,
                ];
                let (edge, from) = *edges.entry(key).or_insert_with(|| {
                    let [va, vb] = [a, b].map(|v| {
                        *vertices.entry(v).or_insert_with(|| {
                            let p = point(w, at(v));
                            w.add(format_args!("VERTEX_POINT('',#{p})"))
                        })
                    });
                    let points: Vec<[f64; 3]> = run.iter().map(|v| at(*v)).collect();
                    let curves = [own, other].into_iter().filter_map(|p| all[p].curve);
                    let g = edge_geometry(w, &points, curves);
                    (
                        w.add(format_args!("EDGE_CURVE('',#{va},#{vb},#{g},.T.)")),
                        a,
                    )
                });
                let sense = if a == from { ".T." } else { ".F." };
                oriented.push(w.add(format_args!("ORIENTED_EDGE('',*,*,#{edge},{sense})")));
            }
            let lp = w.add(format_args!("EDGE_LOOP('',({}))", list(&oriented)));
            let kind = if li == 0 {
                "FACE_OUTER_BOUND"
            } else {
                "FACE_BOUND"
            };
            bounds.push(w.add(format_args!("{kind}('',#{lp},.T.)")));
        }
        let (surface, out) = surface(w, s, patch);
        let sense = if out { ".T." } else { ".F." };
        face_ids.push(w.add(format_args!(
            "ADVANCED_FACE('',({}),#{surface},{sense})",
            list(&bounds)
        )));
    }
    let faces = list(&face_ids);
    if s.sheet {
        return w.add(format_args!("OPEN_SHELL('',({faces}))"));
    }
    w.add(format_args!("CLOSED_SHELL('',({faces}))"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::Material;

    #[test]
    fn writes_a_box() {
        let m = Model {
            solids: vec![Solid::cuboid(
                "body",
                [0.1, 0.1, 0.1, 1.0],
                Material::Body,
                [0.0; 3],
                [1.0; 3],
            )],
            markings: Vec::new(),
        };
        let s = write(
            &m,
            &StepInfo {
                name: "box".into(),
                ..StepInfo::default()
            },
        );
        assert_eq!(s.matches("ADVANCED_FACE(").count(), 6);
        assert_eq!(s.matches("EDGE_CURVE(").count(), 12);
        assert_eq!(s.matches("VERTEX_POINT(").count(), 8);
        assert!(s.contains("MANIFOLD_SOLID_BREP('body'"));
        assert_eq!(real(1.0), "1.");
        assert_eq!(real(-0.0), "0.");
        assert_eq!(real(0.125), "0.125");
    }

    /// FP-FILE-1.3: names keep the letters of every language, and a reader gets them back.
    #[cfg(feature = "step")]
    #[test]
    fn names_keep_letters_outside_ascii() {
        let names = [
            ("body", "body"),
            ("a \\ b", "a \\\\ b"),
            (
                "Gehäuse 10 µm",
                "Geh\\X2\\00E4\\X0\\use 10 \\X2\\00B5\\X0\\m",
            ),
            ("ÿĀ", "\\X2\\00FF\\X0\\\\X2\\0100\\X0\\"),
            ("抵抗", "\\X2\\62B5\\X0\\\\X2\\6297\\X0\\"),
            ("a😀b", "a\\X4\\0001F600\\X0\\b"),
        ];
        let block = |(k, (name, _)): (usize, &(&str, &str))| {
            let x = 2.0 * k as f64;
            let (lo, hi) = ([x, 0.0, 0.0], [x + 1.0, 1.0, 1.0]);
            Solid::cuboid(name, [0.5; 4], Material::Body, lo, hi)
        };
        let model = Model {
            solids: names.iter().enumerate().map(block).collect(),
            markings: Vec::new(),
        };
        let info = StepInfo {
            name: "Gerät\n1".into(),
            ..StepInfo::default()
        };
        let file = write(&model, &info);
        assert!(file.is_ascii());
        assert!(file.contains("PRODUCT('Ger\\X2\\00E4\\X0\\t_1',"));
        for (_, written) in names {
            assert!(file.contains(&format!("BREP('{written}',")), "{written}");
        }
        let read = pcb_scene3d::step::parts(file.as_bytes()).unwrap();
        let read: Vec<&str> = read.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(read, names.map(|(name, _)| name));
    }

    #[test]
    fn rounded_edges_are_exact() {
        let bar = Solid::rounded_bar(
            "cap",
            [0.8, 0.8, 0.8, 1.0],
            Material::Metal,
            [0.0; 3],
            [1.0, 2.0, 1.0],
            0.1,
            [true, false],
        );
        let m = Model {
            solids: vec![bar],
            markings: Vec::new(),
        };
        let s = write(&m, &StepInfo::default());
        // Six sides, eight rounded edges and four corners.
        assert_eq!(s.matches("PLANE(").count(), 6);
        assert_eq!(s.matches("CYLINDRICAL_SURFACE(").count(), 8);
        assert_eq!(s.matches("SPHERICAL_SURFACE(").count(), 4);
        assert_eq!(s.matches("ADVANCED_FACE(").count(), 18);
    }

    /// FP-FILE-1.1: a turned or moved solid keeps the exact surfaces it had.
    #[test]
    fn turned_and_moved_solids_keep_their_curves() {
        let kinds = |s: Solid| {
            let model = Model {
                solids: vec![s],
                markings: Vec::new(),
            };
            let text = write(&model, &StepInfo::default());
            [
                "PLANE(",
                "CYLINDRICAL_SURFACE(",
                "SPHERICAL_SURFACE(",
                "TOROIDAL_SURFACE(",
                "ADVANCED_FACE(",
            ]
            .map(|kind| text.matches(kind).count())
        };
        // A rounded rectangle with corners of 0.8 mm and edges of 0.5 mm.
        let ring: Vec<[f64; 2]> = [
            (1.2, 0.7, 0),
            (-1.2, 0.7, 1),
            (-1.2, -0.7, 2),
            (1.2, -0.7, 3),
        ]
        .into_iter()
        .flat_map(|(x, y, quarter)| {
            (0..=6).map(move |k| {
                let turn = f64::from(quarter * 6 + k) * std::f64::consts::FRAC_PI_2 / 6.0;
                [x + 0.8 * turn.cos(), y + 0.8 * turn.sin()]
            })
        })
        .collect();
        let body = Material::Body;
        let cushion = Solid::cushion("a", [0.5; 4], body, &ring, [0.0, 2.0], 0.5, false);
        let own = kinds(cushion.clone());
        assert_eq!(own[3], 8, "{own:?}");
        assert_eq!(kinds(cushion.clone().upright()), own);
        assert_eq!(kinds(cushion.clone().sideways()), own);
        assert_eq!(kinds(cushion.moved([1.0, -2.0, 0.3])), own);

        let post = Solid::cylinder("a", [0.5; 4], body, [1.0, 0.0, 0.0], 0.5, 2.0, 24);
        // A cylinder that lies down is written where it is.
        let model = Model {
            solids: vec![post.upright()],
            markings: Vec::new(),
        };
        let text = write(&model, &StepInfo::default());
        assert!(text.contains("(1.,-2.,0.)"), "{text}");
    }

    /// FP-FILE-1.1: the box of a frame is also around a block in its opening, whose hollow is the block's.
    #[test]
    fn a_hollow_is_in_the_piece_that_is_around_it() {
        use crate::model::append;

        let ring = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [8.0, 10.0],
            [8.0, 2.0],
            [2.0, 2.0],
            [2.0, 10.0],
            [0.0, 10.0],
        ];
        let body = Material::Body;
        let cube = |lo: f64, hi: f64, z: f64| {
            let min = [lo, lo, z];
            Solid::cuboid(
                "body",
                [0.1, 0.1, 0.1, 1.0],
                body,
                min,
                [hi, hi, z + hi - lo],
            )
        };
        let mut hollow = cube(5.0, 6.0, 2.0);
        for f in &mut hollow.faces {
            f.reverse();
        }
        let mut solid = Solid::prism("body", [0.1, 0.1, 0.1, 1.0], body, &ring, 0.0, 5.0);
        append(&mut solid, cube(4.0, 7.0, 1.0));
        append(&mut solid, hollow.clone());
        let sorted = |s: &Solid| {
            let found = hollows(s, shells(s));
            let volume = |faces: &[usize]| s.volume_in(loops(s, faces)).round();
            let mut all: Vec<(f64, usize)> = (found.iter())
                .map(|(outer, voids)| (volume(outer), voids.len()))
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all
        };
        assert_eq!(sorted(&solid), [(27.0, 1), (260.0, 0)]);
        // One that is in nothing is not lost.
        let mut loose = cube(20.0, 22.0, 0.0);
        append(&mut loose, hollow);
        assert_eq!(sorted(&loose), [(-1.0, 0), (8.0, 0)]);
    }

    /// FP-FILE-1.9
    #[test]
    fn products_have_ids_of_their_own() {
        use crate::{Pick, Spec, generate};

        for (id, name) in [
            ("XTAL-5032-2", ""),
            ("XTAL-5032-2", "body"),
            ("SOT-23", "pin_1"),
        ] {
            let spec = Spec {
                jedec: Some(id.to_owned()),
                ..Spec::default()
            };
            let made = generate(&spec, Pick::Nom, &std::collections::BTreeMap::new());
            let info = StepInfo {
                name: name.to_owned(),
                ..StepInfo::default()
            };
            let text = write(&made.expect("generates").model, &info);
            let ids: Vec<&str> = (text.split("PRODUCT('").skip(1))
                .filter_map(|p| p.split('\'').next())
                .collect();
            let different: HashSet<&&str> = ids.iter().collect();
            assert!(ids.len() > 2, "{ids:?}");
            assert_eq!(different.len(), ids.len(), "{id} {name}: {ids:?}");
        }
    }
}
