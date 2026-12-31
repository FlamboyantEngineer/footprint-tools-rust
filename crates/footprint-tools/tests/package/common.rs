//! What the tests of many areas need: packages made of the text of a spec, and their solids.

use std::collections::{BTreeMap, HashMap};

use footprint_tools::solid::{Mesh, P3, Solid, cross, dot, sub};
use footprint_tools::supplied::Triangle;
use footprint_tools::{Error, Generated, Pick, Settings, Spec, generate, generate_with};

/// IPC examples exercised both as family outlines and as names for lookup.
pub const IPC_NAMES: &[&str] = &[
    "RESMELF4520N",
    "CAPAE700X650N",
    "XTAL900X450X430N",
    "XTALDFN280X210X80N",
    "OSCDFN300P600X400X130-4N",
    "DIODFN140X90X50-2N",
    "TRXDFN120X80X50-3N",
    "OSCCC600X400X130N",
    "RESCAV70P180X280X60-8N",
    "RESCAXE70P180X280X60-8N",
    "CAPCAF70P180X280X60-8N",
    "LEDSC180X120X60-2N",
    "OSCJ508P900X1400X470-4N",
    "SOJ127P900X380-26N",
    "SOL127P900X380-26N",
    "CFP127P1000X240-14N",
    "DIPB254P900X500-8N",
    "PLCC127P1500X1500X440-36N",
    "PLCCS127P1700X1700X440-36N",
    "LCCS65P820X820X220-40N",
    "TO240P1050X240-3N",
    "CGA64C127P8X8_1100X1100X500N",
    "LGA64S80P8X8_700X700X90N",
    "BGAS50C80P10X10_900X900X120N",
    "PGA100P254C10R10L2700X2700H450B",
    "JUMP762W60B",
    "RESAD900W55L640D240B",
    "CAPPAD1500W70L1000D450B",
    "DIOADV300W55L640D240B",
    "RESAR900W55L640T240H240B",
    "CAPPRD250W50D650H1200C",
    "CAPRB500W50L620T300H900B",
    "XTALR500W43L1200T500H1300B",
    "DIP1000W48P254L1100H500Q8B",
    "DIPS762W48P254L1100H500Q8B",
    "OSC762W45P254L2100H560Q4B",
    "SIP300W48P254L2100H900Q8B",
    "HDRV10W64P254_2X5_1270X508X838B",
    "HDRV6W50P200_1X6_1200X200X600B",
    "TPCW60D250H500B",
    "TPRW60L250H500B",
];

pub fn try_make_with(text: &str, settings: &Settings) -> Result<Generated, Error> {
    generate_with(
        &Spec::from_toml(text)?,
        Pick::Nom,
        &BTreeMap::new(),
        settings,
    )
}

pub fn try_make_at(text: &str, pick: Pick) -> Result<Generated, Error> {
    generate(&Spec::from_toml(text)?, pick, &BTreeMap::new())
}

pub fn try_make(text: &str) -> Result<Generated, Error> {
    try_make_at(text, Pick::Nom)
}

pub fn make_at(text: &str, pick: Pick) -> Generated {
    try_make_at(text, pick).unwrap_or_else(|e| panic!("{text}: {e}"))
}

pub fn make(text: &str) -> Generated {
    make_at(text, Pick::Nom)
}

/// The built-in outline with this id.
pub fn outline(id: &str) -> Generated {
    outline_at(id, Pick::Nom)
}

pub fn outline_at(id: &str, pick: Pick) -> Generated {
    make_at(&format!("jedec = \"{id}\""), pick)
}

/// Why a spec that reads makes no package.
pub fn refused(text: &str) -> String {
    refused_at(text, Pick::Nom)
}

pub fn refused_at(text: &str, pick: Pick) -> String {
    match try_make_at(text, pick) {
        Err(Error::Invalid(m) | Error::Field { message: m, .. }) => m,
        Err(e) => panic!("{text}: {e}"),
        Ok(g) => panic!("{text}: made {}", g.footprint.name),
    }
}

/// A row of a pin map: a pad of 1 mm with these other keys.
pub fn extra_pad(number: &str, more: &str) -> String {
    format!("[[pins.extra]]\nnumber = \"{number}\"\nsize = [1.0, 1.0]\n{more}\n")
}

/// The first solid with this name.
pub fn solid<'a>(g: &'a Generated, name: &str) -> &'a Solid {
    let mut all = g.model.solids.iter();
    all.find(|s| s.name == name).unwrap_or_else(|| {
        let names: Vec<&str> = g.model.solids.iter().map(|s| s.name.as_str()).collect();
        panic!("no {name} in {names:?}")
    })
}

/// The only solid with this name.
pub fn one<'a>(solids: &'a [Solid], name: &str) -> &'a Solid {
    let mut found = solids.iter().filter(|s| s.name == name);
    let first = found.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(found.next().is_none(), "two of {name}");
    first
}

/// The lowest and the highest corner of all solids with this name.
pub fn bounds(g: &Generated, name: &str) -> [P3; 2] {
    let mut all = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for s in g.model.solids.iter().filter(|s| s.name == name) {
        let (lo, hi) = s.bounds();
        for k in 0..3 {
            all[0][k] = all[0][k].min(lo[k]);
            all[1][k] = all[1][k].max(hi[k]);
        }
    }
    assert!(all[0][0] < all[1][0], "no {name} in {}", g.package.ipc_name);
    all
}

pub fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Whether points are in a closed solid. Its faces are cut into triangles for the first point that is
/// within its bounds, and once.
pub struct Filled<'a> {
    pub solid: &'a Solid,
    bounds: (P3, P3),
    triangles: std::cell::OnceCell<Vec<Triangle>>,
}

impl<'a> Filled<'a> {
    pub fn new(solid: &'a Solid) -> Self {
        Self {
            solid,
            bounds: solid.bounds(),
            triangles: std::cell::OnceCell::new(),
        }
    }

    /// A ray from a point inside leaves the solid one time more than it enters.
    pub fn holds(&self, p: P3) -> bool {
        let (lo, hi) = self.bounds;
        if (0..3).any(|k| p[k] < lo[k] || p[k] > hi[k]) {
            return false;
        }
        let way = [0.2137, 0.5311, 0.8197];
        let triangles = self.triangles.get_or_init(|| {
            let all = (0..self.solid.faces.len()).flat_map(|i| self.solid.face_triangles(i));
            all.map(|t| t.map(|i| self.solid.vertices[i as usize]))
                .collect()
        });
        let crossed = triangles.iter().filter(|[a, b, c]| {
            let (e, f) = (sub(*b, *a), sub(*c, *a));
            let h = cross(way, f);
            let det = dot(e, h);
            let from = sub(p, *a);
            let u = dot(from, h) / det;
            let q = cross(from, e);
            let v = dot(way, q) / det;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dot(f, q) / det > 0.0
        });
        crossed.count() % 2 == 1
    }
}

/// Whether a point is in a closed solid; [`Filled`] is for many points of one.
pub fn holds(solid: &Solid, p: P3) -> bool {
    Filled::new(solid).holds(p)
}

/// Points all over a box, none of them on a plane that a part may have.
pub fn points((lo, hi): (P3, P3), count: u32) -> impl Iterator<Item = P3> {
    (1..=count).map(move |i| {
        let share = [0.754_877_666, 0.569_840_291, 0.430_159_709];
        [0, 1, 2].map(|k| lo[k] + (f64::from(i) * share[k]).fract() * (hi[k] - lo[k]))
    })
}

/// The twelve triangles of a box, its top moved sideways by `lean`.
pub fn block(lo: P3, hi: P3, lean: f64) -> Vec<Triangle> {
    let p = |i: usize| {
        let pick = |k: usize| if i >> k & 1 == 1 { hi[k] } else { lo[k] };
        [
            pick(0),
            pick(1) + if i & 4 == 4 { lean } else { 0.0 },
            pick(2),
        ]
    };
    [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ]
    .iter()
    .flat_map(|q| [[p(q[0]), p(q[1]), p(q[2])], [p(q[0]), p(q[2]), p(q[3])]])
    .collect()
}

/// The surface supplied to a model fitter, in millimetres.
pub fn triangles(g: &Generated) -> Vec<Triangle> {
    let mut t = Vec::new();
    for mesh in (g.model.solids.iter()).map(Solid::mesh) {
        let at = |i: u32| mesh.positions[i as usize].map(f64::from);
        t.extend(mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(at)));
    }
    t
}

/// Six times the signed volume between the origin and a triangle.
pub fn determinant([a, b, c]: Triangle) -> f64 {
    a[0] * (b[1] * c[2] - b[2] * c[1])
        + a[1] * (b[2] * c[0] - b[0] * c[2])
        + a[2] * (b[0] * c[1] - b[1] * c[0])
}

/// How many edges lack a unique reverse, and the signed volume.
pub fn mesh_stats(mesh: &Mesh) -> (usize, f64) {
    let at = |i: u32| mesh.positions[i as usize];
    let mut edges: HashMap<_, i32> = HashMap::new();
    let mut volume = 0.0;
    for t in mesh.indices.as_chunks::<3>().0 {
        volume += determinant(t.map(|i| at(i).map(f64::from))) / 6.0;
        for k in 0..3 {
            let [p, q] = [t[k], t[(k + 1) % 3]].map(|i| at(i).map(|v| (v + 0.0).to_bits()));
            *edges.entry((p, q)).or_default() += 1;
        }
    }
    let open = (edges.iter())
        .filter(|((a, b), n)| **n != 1 || edges.get(&(*b, *a)) != Some(&1))
        .count();
    (open, volume)
}
