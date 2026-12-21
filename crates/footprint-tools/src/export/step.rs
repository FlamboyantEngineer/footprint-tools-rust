//! STEP AP214 export: every solid as a manifold B-rep of exact planar faces, named and
//! coloured.
//!
//! Each connected shell of a [`Solid`] becomes a `MANIFOLD_SOLID_BREP` named after the solid
//! (`body`, `pin_1`, `marking_date_code`), so CAD tools list the parts and markings by name.
//! Colours are `STYLED_ITEM`s on the solids, which KiCad, `FreeCAD` and the MCAD tools read.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::model::Model;
use crate::solid::{Exact, Rgba, Solid, normalize, sub};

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
    out: String,
    next: usize,
}

impl Writer {
    fn add(&mut self, entity: &str) -> usize {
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

fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('\'');
    for c in s.chars() {
        match c {
            '\'' => o.push_str("''"),
            '\\' => o.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            _ => o.push('_'),
        }
    }
    o.push('\'');
    o
}

/// Splits a solid's faces into connected shells.
fn shells(s: &Solid) -> Vec<Vec<usize>> {
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    let n = s.vertices.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let mut join = |a: u32, b: u32| {
        let (a, b) = (find(&mut parent, a as usize), find(&mut parent, b as usize));
        parent[a] = b;
    };
    for (i, f) in s.faces.iter().enumerate() {
        for w in f.windows(2) {
            join(w[0], w[1]);
        }
        // A hole belongs to its face's shell.
        for h in s.face_holes(i) {
            join(f[0], h[0]);
            for w in h.windows(2) {
                join(w[0], w[1]);
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut order = Vec::new();
    for (i, f) in s.faces.iter().enumerate() {
        let r = find(&mut parent, f[0] as usize);
        groups
            .entry(r)
            .or_insert_with(|| {
                order.push(r);
                Vec::new()
            })
            .push(i);
    }
    order
        .into_iter()
        .filter_map(|r| groups.remove(&r))
        .collect()
}

/// Writes the model as a STEP file.
pub fn write(model: &Model, info: &StepInfo) -> String {
    let mut w = Writer {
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

    let app = w.add("APPLICATION_CONTEXT('automotive design')");
    w.add(&format!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"
    ));
    let pctx = w.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let product = w.add(&format!("PRODUCT({0},{0},'',(#{pctx}))", text(name)));
    w.add(&format!(
        "PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"
    ));
    let pdf = w.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let pdctx = w.add(&format!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let pd = w.add(&format!("PRODUCT_DEFINITION('design','',#{pdf},#{pdctx})"));
    let pds = w.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    let len = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let ang = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let sol = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let unc = w.add(&format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-06),#{len},'distance_accuracy_value','confusion accuracy')"
    ));
    let ctx = w.add(&format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{unc}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{len},#{ang},#{sol}))REPRESENTATION_CONTEXT('Context #1','3D Context with UNIT and UNCERTAINTY'))"
    ));
    let o = w.add("CARTESIAN_POINT('',(0.,0.,0.))");
    let z = w.add("DIRECTION('',(0.,0.,1.))");
    let x = w.add("DIRECTION('',(1.,0.,0.))");
    let origin = w.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"));

    let mut items = vec![origin];
    let mut styled: Vec<(usize, Rgba)> = Vec::new();
    // Flat marking ink: surface models, in a surface representation tied to the solids'.
    let mut surfaces = Vec::new();
    for s in &model.solids {
        if s.sheet {
            let shells: Vec<String> = shells(s)
                .iter()
                .map(|f| format!("#{}", write_shell(&mut w, s, f)))
                .collect();
            if !shells.is_empty() {
                let model = w.add(&format!(
                    "SHELL_BASED_SURFACE_MODEL({},({}))",
                    text(&s.name),
                    shells.join(",")
                ));
                surfaces.push(model);
                styled.push((model, s.color));
            }
            continue;
        }
        if let Some(exact) = s.exact {
            let brep = write_exact(&mut w, &s.name, exact);
            items.push(brep);
            styled.push((brep, s.color));
            continue;
        }
        for shell in shells(s) {
            let brep = write_shell(&mut w, s, &shell);
            items.push(brep);
            styled.push((brep, s.color));
        }
    }
    let list = items
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let rep = w.add(&format!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION({},({list}),#{ctx})",
        text(name)
    ));
    w.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"));
    if !surfaces.is_empty() {
        let list = std::iter::once(origin)
            .chain(surfaces)
            .map(|i| format!("#{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let msr = w.add(&format!(
            "MANIFOLD_SURFACE_SHAPE_REPRESENTATION({},({list}),#{ctx})",
            text(name)
        ));
        w.add(&format!(
            "SHAPE_REPRESENTATION_RELATIONSHIP('','',#{rep},#{msr})"
        ));
    }

    // Colours, one style per distinct colour.
    let mut styles: HashMap<[u32; 4], usize> = HashMap::new();
    let mut styled_items = Vec::new();
    for (brep, c) in styled {
        let key = c.map(f32::to_bits);
        let psa = if let Some(&p) = styles.get(&key) {
            p
        } else {
            let col = w.add(&format!(
                "COLOUR_RGB('',{},{},{})",
                real(f64::from(c[0])),
                real(f64::from(c[1])),
                real(f64::from(c[2]))
            ));
            let fac = w.add(&format!("FILL_AREA_STYLE_COLOUR('',#{col})"));
            let fa = w.add(&format!("FILL_AREA_STYLE('',(#{fac}))"));
            let ssfa = w.add(&format!("SURFACE_STYLE_FILL_AREA(#{fa})"));
            let sss = w.add(&format!("SURFACE_SIDE_STYLE('',(#{ssfa}))"));
            let ssu = w.add(&format!("SURFACE_STYLE_USAGE(.BOTH.,#{sss})"));
            let p = w.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{ssu}))"));
            styles.insert(key, p);
            p
        };
        styled_items.push(w.add(&format!("STYLED_ITEM('color',(#{psa}),#{brep})")));
    }
    let list = styled_items
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    w.add(&format!(
        "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({list}),#{ctx})"
    ));
    format!("{head}{}ENDSEC;\nEND-ISO-10303-21;\n", w.out)
}

fn point(w: &mut Writer, p: [f64; 3]) -> usize {
    w.add(&format!(
        "CARTESIAN_POINT('',({},{},{}))",
        real(p[0]),
        real(p[1]),
        real(p[2])
    ))
}

fn placement(w: &mut Writer, at: [f64; 3], z: [f64; 3]) -> usize {
    let p = point(w, at);
    let d = w.add(&format!(
        "DIRECTION('',({},{},{}))",
        real(z[0]),
        real(z[1]),
        real(z[2])
    ));
    let x = w.add("DIRECTION('',(1.,0.,0.))");
    w.add(&format!("AXIS2_PLACEMENT_3D('',#{p},#{d},#{x})"))
}

/// A horizontal circle edge (counter-clockwise from above), closed on one vertex.
fn circle_edge(w: &mut Writer, c: [f64; 3], r: f64) -> usize {
    let ax = placement(w, c, [0.0, 0.0, 1.0]);
    let circle = w.add(&format!("CIRCLE('',#{ax},{})", real(r)));
    let p = point(w, [c[0] + r, c[1], c[2]]);
    let v = w.add(&format!("VERTEX_POINT('',#{p})"));
    w.add(&format!("EDGE_CURVE('',#{v},#{v},#{circle},.T.)"))
}

fn disc_face(w: &mut Writer, c: [f64; 3], edge: usize, up: bool) -> usize {
    let sense = if up { ".T." } else { ".F." };
    let oe = w.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{sense})"));
    let lp = w.add(&format!("EDGE_LOOP('',(#{oe}))"));
    let b = w.add(&format!("FACE_OUTER_BOUND('',#{lp},.T.)"));
    let ax = placement(w, c, [0.0, 0.0, if up { 1.0 } else { -1.0 }]);
    let pl = w.add(&format!("PLANE('',#{ax})"));
    w.add(&format!("ADVANCED_FACE('',(#{b}),#{pl},.T.)"))
}

/// A curved side face between a lower and an upper circle edge.
fn band_face(w: &mut Writer, surface: usize, lower: usize, upper: usize) -> usize {
    let a = w.add(&format!("ORIENTED_EDGE('',*,*,#{lower},.T.)"));
    let la = w.add(&format!("EDGE_LOOP('',(#{a}))"));
    let ba = w.add(&format!("FACE_BOUND('',#{la},.T.)"));
    let b = w.add(&format!("ORIENTED_EDGE('',*,*,#{upper},.F.)"));
    let lb = w.add(&format!("EDGE_LOOP('',(#{b}))"));
    let bb = w.add(&format!("FACE_BOUND('',#{lb},.T.)"));
    w.add(&format!("ADVANCED_FACE('',(#{ba},#{bb}),#{surface},.T.)"))
}

fn write_exact(w: &mut Writer, name: &str, e: Exact) -> usize {
    let (bottom_c, r0, top_c, r1, surface) = match e {
        Exact::TruncatedSphere {
            center,
            radius,
            z0,
            z1,
        } => {
            let r = |z: f64| (radius * radius - (z - center[2]).powi(2)).max(0.0).sqrt();
            let ax = placement(w, center, [0.0, 0.0, 1.0]);
            let surf = w.add(&format!("SPHERICAL_SURFACE('',#{ax},{})", real(radius)));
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
            let surf = w.add(&format!("CYLINDRICAL_SURFACE('',#{ax},{})", real(radius)));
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
    let shell = w.add(&format!("CLOSED_SHELL('',(#{f0},#{f1},#{side}))"));
    w.add(&format!("MANIFOLD_SOLID_BREP({},#{shell})", text(name)))
}

/// Writes a connected set of faces: a `MANIFOLD_SOLID_BREP` for a solid, an `OPEN_SHELL`
/// for a sheet.
fn write_shell(w: &mut Writer, s: &Solid, faces: &[usize]) -> usize {
    let mut vert: HashMap<u32, usize> = HashMap::new();
    let mut point: HashMap<u32, usize> = HashMap::new();
    let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
    let mut face_ids = Vec::new();
    for &fi in faces {
        let f = &s.faces[fi];
        let mut bounds = Vec::new();
        for (li, f) in std::iter::once(f).chain(s.face_holes(fi)).enumerate() {
            let mut oriented = Vec::with_capacity(f.len());
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                for v in [a, b] {
                    vert.entry(v).or_insert_with(|| {
                        let p = s.vertices[v as usize];
                        let cp = w.add(&format!(
                            "CARTESIAN_POINT('',({},{},{}))",
                            real(p[0]),
                            real(p[1]),
                            real(p[2])
                        ));
                        point.insert(v, cp);

                        w.add(&format!("VERTEX_POINT('',#{cp})"))
                    });
                }
                let key = (a.min(b), a.max(b));
                let edge = if let Some(&e) = edges.get(&key) {
                    e
                } else {
                    let (p, q) = (s.vertices[key.0 as usize], s.vertices[key.1 as usize]);
                    let d = sub(q, p);
                    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let u = normalize(d);
                    let dir = w.add(&format!(
                        "DIRECTION('',({},{},{}))",
                        real(u[0]),
                        real(u[1]),
                        real(u[2])
                    ));
                    let vec = w.add(&format!("VECTOR('',#{dir},{})", real(l)));
                    let line = w.add(&format!("LINE('',#{},#{vec})", point[&key.0]));
                    let e = w.add(&format!(
                        "EDGE_CURVE('',#{},#{},#{line},.T.)",
                        vert[&key.0], vert[&key.1]
                    ));
                    edges.insert(key, e);
                    e
                };
                let sense = if a == key.0 { ".T." } else { ".F." };
                oriented.push(w.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{sense})")));
            }
            let list = oriented
                .iter()
                .map(|i| format!("#{i}"))
                .collect::<Vec<_>>()
                .join(",");
            let lp = w.add(&format!("EDGE_LOOP('',({list}))"));
            let kind = if li == 0 {
                "FACE_OUTER_BOUND"
            } else {
                "FACE_BOUND"
            };
            bounds.push(format!("#{}", w.add(&format!("{kind}('',#{lp},.T.)"))));
        }
        let bound = bounds.join(",");
        let n = s.face_normal(f);
        let p0 = s.vertices[f[0] as usize];
        let r = normalize(sub(s.vertices[f[1] as usize], p0));
        let loc = w.add(&format!(
            "CARTESIAN_POINT('',({},{},{}))",
            real(p0[0]),
            real(p0[1]),
            real(p0[2])
        ));
        let nd = w.add(&format!(
            "DIRECTION('',({},{},{}))",
            real(n[0]),
            real(n[1]),
            real(n[2])
        ));
        let rd = w.add(&format!(
            "DIRECTION('',({},{},{}))",
            real(r[0]),
            real(r[1]),
            real(r[2])
        ));
        let ax = w.add(&format!("AXIS2_PLACEMENT_3D('',#{loc},#{nd},#{rd})"));
        let plane = w.add(&format!("PLANE('',#{ax})"));
        face_ids.push(w.add(&format!("ADVANCED_FACE('',({bound}),#{plane},.T.)")));
    }
    let list = face_ids
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    if s.sheet {
        return w.add(&format!("OPEN_SHELL('',({list}))"));
    }
    let shell = w.add(&format!("CLOSED_SHELL('',({list}))"));
    w.add(&format!("MANIFOLD_SOLID_BREP({},#{shell})", text(&s.name)))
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
}
