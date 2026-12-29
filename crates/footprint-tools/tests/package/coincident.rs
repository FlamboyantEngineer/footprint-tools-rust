//! No two solids of another colour show a face in the same place: a viewer cannot tell which is in
//! front, so that the two flicker (spec FP-BODY-1.10).

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::outlines;
use footprint_tools::jedec::catalog::{self, Source};
use footprint_tools::solid::{Material, Solid, cross, dot, normalize, signed_area, sub};
use footprint_tools::{Pick, Spec, generate, jedec, lookup};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

type P2 = [f64; 2];
type P3 = [f64; 3];
type Bounds = (P3, P3);

/// Nearer than this, mm, two faces are in one place.
const NEAR: f64 = 0.0025;
/// Slivers up to this many square millimetres are nothing to see.
const SLIVER: f64 = 2e-4;
/// Points along each side of the grid that tells how much of a face is seen.
const GRID: usize = 10;

/// A face with axes in its plane, such that it is counter-clockwise.
struct Flat {
    normal: P3,
    axes: [P3; 2],
    /// Its distance from the origin along the normal.
    at: f64,
    bounds: Bounds,
    /// Its outline, then its holes.
    rings: Vec<Vec<P3>>,
}

impl Flat {
    fn of(s: &Solid, i: usize) -> Self {
        let normal = s.face_normal(&s.faces[i]);
        let across = if normal[2].abs() > 0.7 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u = normalize(cross(across, normal));
        let points = |ring: &Vec<u32>| ring.iter().map(|&k| s.vertices[k as usize]).collect();
        let outline: Vec<P3> = points(&s.faces[i]);
        let sum: f64 = outline.iter().map(|p| dot(*p, normal)).sum();
        Flat {
            normal,
            axes: [u, cross(normal, u)],
            at: sum / outline.len() as f64,
            bounds: bounds(&outline),
            rings: std::iter::once(outline)
                .chain(s.face_holes(i).iter().map(points))
                .collect(),
        }
    }

    fn all(s: &Solid) -> Vec<Self> {
        (0..s.faces.len()).map(|i| Flat::of(s, i)).collect()
    }

    /// Outlines seen along the normal.
    fn plan(&self, rings: &[Vec<P3>]) -> Vec<Vec<P2>> {
        let flat = |ring: &Vec<P3>| ring.iter().map(|p| self.axes.map(|a| dot(*p, a))).collect();
        rings.iter().map(flat).collect()
    }

    /// The place that is `over` the plane.
    fn lift(&self, [a, b]: P2, over: f64) -> P3 {
        let [u, v] = self.axes;
        [0, 1, 2].map(|k| u[k] * a + v[k] * b + self.normal[k] * (self.at + over))
    }
}

fn bounds(points: &[P3]) -> Bounds {
    let of = |pick: fn(f64, f64) -> f64, from: f64| {
        [0, 1, 2].map(|k| points.iter().map(|p| p[k]).fold(from, pick))
    };
    (of(f64::min, f64::INFINITY), of(f64::max, f64::NEG_INFINITY))
}

fn touch(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] + NEAR && b.0[k] <= a.1[k] + NEAR)
}

/// Whether a point is in a closed solid: a ray from it goes out once more than in.
fn holds(s: &Solid, p: P3) -> bool {
    let way = normalize([0.137, 0.291, 0.947]);
    let meets = |[a, b, c]: [P3; 3]| {
        let (e, f, d) = (sub(b, a), sub(c, a), sub(p, a));
        let (q, r) = (cross(way, f), cross(d, e));
        let det = dot(e, q);
        let (u, v) = (dot(d, q) / det, dot(way, r) / det);
        det.abs() > 1e-14 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dot(f, r) / det > 0.0
    };
    let hits = (0..s.faces.len()).flat_map(|i| s.face_triangles(i));
    let hits = hits.filter(|t| meets(t.map(|k| s.vertices[k as usize])));
    hits.count() % 2 == 1
}

/// Whether a point is within a ring.
fn encloses(ring: &[P2], q: P2) -> bool {
    let next = ring.iter().cycle().skip(1);
    let crossed = ring.iter().zip(next).filter(|(a, b)| {
        (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
    });
    crossed.count() % 2 == 1
}

/// How much of a part of a face, an outline with its holes, no opaque solid covers.
fn seen(face: &Flat, shape: &[Vec<P2>], near: &[(&Solid, Bounds)]) -> f64 {
    let end = |k: usize, pick: fn(f64, f64) -> f64, from: f64| {
        shape.iter().flatten().map(|p| p[k]).fold(from, pick)
    };
    let lo = [0, 1].map(|k| end(k, f64::min, f64::INFINITY));
    let hi = [0, 1].map(|k| end(k, f64::max, f64::NEG_INFINITY));
    let share = |n: usize| (n as f64 + 0.487) / GRID as f64;
    let (mut all, mut free) = (0, 0);
    for n in 0..GRID * GRID {
        let part = [share(n % GRID), share(n / GRID)];
        let q = [0, 1].map(|k| lo[k] + (hi[k] - lo[k]) * part[k]);
        if shape.iter().filter(|ring| encloses(ring, q)).count() % 2 == 0 {
            continue;
        }
        all += 1;
        let p = face.lift(q, 1.5 * NEAR);
        let covers = |(s, own): &(&Solid, Bounds)| touch(*own, (p, p)) && holds(s, p);
        if !near.iter().any(covers) {
            free += 1;
        }
    }
    let area: f64 = shape.iter().map(|ring| signed_area(ring)).sum();
    area * f64::from(free) / f64::from(all.max(1))
}

fn look(s: &Solid) -> ([u32; 4], Material) {
    (s.color.map(f32::to_bits), s.material)
}

/// The pairs of solids of another colour that show a face in one place, with the area in mm².
fn coincident(solids: &[Solid]) -> BTreeMap<(String, String), f64> {
    let boxes: Vec<Bounds> = solids.iter().map(Solid::bounds).collect();
    let mut flats: Vec<Option<Vec<Flat>>> = solids.iter().map(|_| None).collect();
    let covers: Vec<(&Solid, Bounds)> = (solids.iter().zip(boxes.iter().copied()))
        .filter(|(s, _)| s.color[3] >= 1.0 && !s.sheet)
        .collect();
    let mut found = BTreeMap::new();
    for (a, s) in solids.iter().enumerate() {
        for (b, t) in solids.iter().enumerate().skip(a + 1) {
            let same = look(s) == look(t);
            if same || !touch(boxes[a], boxes[b]) {
                continue;
            }
            for k in [a, b] {
                flats[k].get_or_insert_with(|| Flat::all(&solids[k]));
            }
            let own = |k: usize, other: usize| -> Vec<&Flat> {
                let all = flats[k].iter().flatten();
                all.filter(|f| touch(f.bounds, boxes[other])).collect()
            };
            let others = own(b, a);
            for f in own(a, b) {
                for g in &others {
                    // Faces against each other hide the place where they meet.
                    if dot(f.normal, g.normal) < 0.99999
                        || (f.at - g.at).abs() > NEAR
                        || !touch(f.bounds, g.bounds)
                    {
                        continue;
                    }
                    let (one, two) = (f.plan(&f.rings), f.plan(&g.rings));
                    let both = one.overlay(&two, OverlayRule::Intersect, FillRule::EvenOdd);
                    let area: f64 = both.iter().map(|shape| seen(f, shape, &covers)).sum();
                    if area > SLIVER {
                        *found.entry((s.name.clone(), t.name.clone())).or_insert(0.0) += area;
                    }
                }
            }
        }
    }
    found
}

/// Every built-in outline, and what the catalogue has besides them.
fn specs() -> Vec<(String, Spec)> {
    let outline = |o: &jedec::Outline| {
        let spec = Spec {
            jedec: Some(o.id.clone()),
            ..Spec::default()
        };
        (o.id.clone(), spec)
    };
    let mut all: Vec<(String, Spec)> = jedec::outlines().iter().map(outline).collect();
    let types = catalog::groups().iter().flat_map(|g| &g.types);
    for entry in types.flat_map(|t| &t.packages) {
        let name = entry.source.text().to_owned();
        match &entry.source {
            Source::Name(n) => all.push((name, lookup::find(n).expect(n).swap_remove(0).spec)),
            Source::Toml(text) => all.push((name, Spec::from_toml(text).expect(text))),
            _ => {}
        }
    }
    all
}

/// FP-BODY-1.10
#[test]
fn no_package_has_two_faces_in_one_place() {
    let wrong = Mutex::new(Vec::new());
    outlines::each(&specs(), |(name, spec)| {
        let inside = Spec {
            inside: Some(footprint_tools::spec::Inside::default()),
            ..spec.clone()
        };
        for (spec, pick) in [
            (spec, Pick::Min),
            (spec, Pick::Nom),
            (spec, Pick::Max),
            (&inside, Pick::Nom),
        ] {
            // A pick that a standard's extremes leave no room for is refused elsewhere.
            let Ok(made) = generate(spec, pick, &BTreeMap::new()) else {
                assert_ne!(pick, Pick::Nom, "{name}");
                continue;
            };
            let found = coincident(&made.model.solids);
            if let Some(((a, b), area)) = found.iter().next() {
                let what = if spec.inside.is_some() { " inside" } else { "" };
                let line = format!("{name} {pick:?}{what}: {a} and {b}, {area:.4} mm²");
                wrong.lock().expect("no panic").push(line);
            }
        }
    });
    let wrong = wrong.into_inner().expect("no panic");
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

/// The check finds what flickers, and only that.
#[test]
fn faces_in_one_place_are_found() {
    let block = |name: &str, shade: f32, lo: P3, hi: P3| {
        Solid::cuboid(name, [shade, shade, shade, 1.0], Material::Body, lo, hi)
    };
    let body = block("body", 0.1, [0.0; 3], [4.0, 4.0, 1.0]);
    let pair = |lead: Solid| coincident(&[body.clone(), lead]).into_values().next();
    // Flush with the side, over 1 by 0.5.
    let flush = pair(block("lead", 0.9, [3.0, 1.0, 0.2], [4.0, 2.0, 0.7])).expect("found");
    assert!((flush - 0.5).abs() < 1e-6, "{flush}");
    let out = block("lead", 0.9, [3.0, 1.0, 0.2], [4.005, 2.0, 0.7]);
    assert_eq!(pair(out), None);
    // Against the side, and of the same colour.
    let beside = block("lead", 0.9, [4.0, 1.0, 0.2], [5.0, 2.0, 0.7]);
    assert_eq!(pair(beside), None);
    let same = block("lead", 0.1, [3.0, 1.0, 0.2], [4.0, 2.0, 0.7]);
    assert_eq!(pair(same), None);
    // Under something else.
    let lead = block("lead", 0.9, [3.0, 1.0, 0.2], [4.0, 2.0, 0.7]);
    let over = block("over", 0.5, [3.5, -1.0, 0.1], [4.5, 5.0, 0.9]);
    assert_eq!(coincident(&[body.clone(), lead, over]), BTreeMap::new());
}
