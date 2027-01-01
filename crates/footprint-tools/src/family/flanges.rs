//! Transistors with a metal tab or back for a heat sink, and bridges and drivers in the same bodies.

use super::forms::{PARTS, bent, part, rod};
use super::through::{Pin, below, courtyard, invalid, row_of_pins, stepped_out};
use super::{Dims, Options, Raw, hundredths};
use crate::Error;
use crate::dim::{Dim, Pick};
use crate::model::{self, colors};
use crate::package::{Body, PlateAxis, Section, Shape};
use crate::panel::Panel;
use crate::plan;
use crate::solid::{Material, counter_clockwise, signed_area};
use crate::spec::{Face, Form, MountingHole};

/// Radius of the round edges of a metal case, as a share of its width.
const CASE_EDGE: f64 = 0.12;

/// How such a part is mounted.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mount {
    Standing,
    /// On its back, or on its face.
    Lying {
        face_down: bool,
    },
}

/// The space of the part itself: `s` from where its leads leave it to its other end, and `h` from
/// its back to its face, set on the board.
#[derive(Clone, Copy)]
struct Frame {
    mount: Mount,
    /// The height of the end with the leads, or its distance from the holes.
    start: f64,
    /// Standing: how far the back is behind the holes. Lying on its face: its thickness.
    back: f64,
}

impl Frame {
    /// A plate across the part between two of its depths.
    fn across(self, ring: Vec<[f64; 2]>, holes: Vec<([f64; 2], f64)>, h: [f64; 2]) -> Shape {
        let (ring, holes) = pierced(ring, holes);
        let up = |p: [f64; 2]| [p[0], p[1] + self.start];
        let (from, to, facing) = match self.mount {
            Mount::Standing => (self.back - h[1], self.back - h[0], PlateAxis::Front),
            Mount::Lying { face_down: false } => (h[0], h[1], PlateAxis::Up),
            Mount::Lying { face_down: true } => (self.back - h[1], self.back - h[0], PlateAxis::Up),
        };
        Shape::Plate {
            ring: ring.into_iter().map(up).collect(),
            holes: holes.into_iter().map(|(at, d)| (up(at), d)).collect(),
            from,
            to,
            facing,
        }
    }

    /// A bar along X between `x`, whose section is given by places along the part and depths.
    fn along_x(self, section: &[[f64; 2]], [from, to]: [f64; 2]) -> Shape {
        let mut ring: Vec<[f64; 2]> = (section.iter())
            .map(|[s, h]| match self.mount {
                Mount::Standing => [self.back - h, self.start + s],
                Mount::Lying { face_down: false } => [self.start + s, *h],
                Mount::Lying { face_down: true } => [self.start + s, self.back - h],
            })
            .collect();
        if self.mount == (Mount::Lying { face_down: true }) {
            ring.reverse();
        }
        Shape::Plate {
            ring,
            holes: Vec::new(),
            from,
            to,
            facing: PlateAxis::Side,
        }
    }
}

/// The place of a round hole and its diameter.
type Hole = ([f64; 2], f64);

/// The least wall that a hole leaves between it and the edge.
const LEAST_WALL: f64 = 0.05;

/// An outline with its round holes. One without a wall to the edge becomes a notch, and of what that parts
/// the largest piece is left.
fn pierced(mut ring: Vec<[f64; 2]>, holes: Vec<Hole>) -> (Vec<[f64; 2]>, Vec<Hole>) {
    let mut whole = Vec::new();
    for (at, across) in holes {
        let round = |wall: f64| {
            let ring = model::circle((across + 2.0 * wall).max(0.01)).into_iter();
            counter_clockwise(ring.map(|p| [p[0] + at[0], p[1] + at[1]]).collect())
        };
        if plan::common(&ring, &round(-LEAST_WALL)).is_empty() {
            continue;
        }
        let around = plan::without(&ring, &round(LEAST_WALL));
        if around.iter().any(|piece| piece.len() > 1) {
            whole.push((at, across));
            continue;
        }
        // A little wider, so that no sliver is left.
        let pieces = plan::without(&ring, &round(2.0 * LEAST_WALL));
        let outlines = pieces.into_iter().filter_map(|p| p.into_iter().next());
        let largest = outlines.max_by(|a, b| signed_area(a).total_cmp(&signed_area(b)));
        if let Some(left) = largest {
            ring = left;
        }
    }
    (ring, whole)
}

/// Thickness of the plastic between the screw and the metal in the back of a body, mm.
const LINING: f64 = 0.2;
/// Smaller notches are not drawn.
const MIN_NOTCH: f64 = 0.01;

/// The sizes of the body at one pick.
struct Case {
    form: Form,
    width: f64,
    thickness: f64,
    /// Length with the tab, and of the part of the tab outside the plastic.
    length: f64,
    bare: f64,
    /// Thickness of the tab, or of the thin part of a full pack.
    metal: f64,
    /// Cut of the corners at the end of the tab.
    cut: f64,
    /// Place of the hole along the part, and its diameter.
    hole: Option<(f64, f64)>,
    /// Width of the metal, when it is not the usual one.
    tab: Option<f64>,
    /// Places along the part and radii of the round notches in its sides.
    notches: Vec<(f64, f64)>,
}

/// A rectangle from the leads' end to `end`, `w` wide, with its far corners cut by `[x, s]`.
fn slab(w: f64, [from, end]: [f64; 2], [cx, cs]: [f64; 2]) -> Vec<[f64; 2]> {
    let x = w / 2.0;
    let (cx, cs) = (cx.min(0.45 * w), cs.min(0.9 * (end - from)));
    if cx < 1e-6 || cs < 1e-6 {
        return vec![[-x, from], [x, from], [x, end], [-x, end]];
    }
    vec![
        [-x, from],
        [x, from],
        [x, end - cs],
        [x - cx, end],
        [cx - x, end],
        [-x, end - cs],
    ]
}

impl Case {
    fn of(d: &Dims, pick: Pick, o: &Options) -> Result<Self, Error> {
        let (w, a, h) = (d.need("D")?, d.need("A")?, d.need("H")?);
        let bare = d.or("H1", Dim::basic(0.0)).pick(pick);
        let (thickness, length) = (a.pick(pick), h.pick(pick));
        let form = o.form.unwrap_or(if bare > 0.0 {
            Form::OpenTab
        } else {
            Form::MetalBack
        });
        let from_end = d
            .get("Q1")
            .map_or(0.5 * d.or("H1", h).nominal(), |v| v.nominal());
        let width = w.pick(pick);
        let usual_metal = match form {
            Form::FullPack => 0.6 * thickness,
            _ => (0.28 * thickness).min(1.4),
        };
        let metal = d.get("A2").map_or(usual_metal, |v| v.pick(pick));
        if bare >= length || metal >= thickness {
            return invalid("the tab, H1 long and A2 thick, leaves no room for the plastic");
        }
        let usual_cut = if form == Form::OpenTab && d.get("P").is_some() {
            0.1 * width
        } else {
            0.0
        };
        let cut = d
            .get("S")
            .map_or(usual_cut, |v| v.pick(pick))
            .min(0.4 * width)
            .min(0.4 * length);
        let hole = d
            .get("P")
            .map(|p| (length - from_end, p.pick(pick)))
            .filter(|(s, p)| p + 0.02 < width && s + p / 2.0 < length && *s > p / 2.0);
        // A clip goes into the notches beside the hole. The large packages have them.
        let large = |_: &(f64, f64)| width > 12.0;
        let mut notches = Vec::new();
        if form == Form::MetalBack
            && let Some((s, p)) = hole.filter(|h| d.get("R").is_some() || large(h))
        {
            let r = d.get("R").map_or(0.16 * width, |v| v.pick(pick));
            // Beside the hole there is plastic left.
            let beside = 0.45 * (width - p);
            let r = (r.min(0.9 * (length - s)).min(0.9 * s))
                .min(0.4 * width)
                .min(beside);
            if r > MIN_NOTCH {
                notches.push((s, r));
            }
            if let (Some(r1), Some(q2)) = (d.get("R1"), d.get("Q2")) {
                let at = s - q2.nominal();
                let r1 = r1.pick(pick).min(0.9 * at).min(0.4 * width);
                if r1 > MIN_NOTCH && at + r1 < s - r {
                    notches.push((at, r1));
                }
            }
        }
        // From the leads up.
        notches.reverse();
        Ok(Case {
            tab: d.get("D2").map(|v| v.pick(pick).min(width)),
            notches,
            form,
            width,
            thickness,
            length,
            bare,
            metal,
            cut,
            hole,
        })
    }

    fn holes(&self) -> Vec<([f64; 2], f64)> {
        self.hole.map(|(s, p)| ([0.0, s], p)).into_iter().collect()
    }

    /// The place for markings: the plastic next to the leads as far as the hole or the slope to the
    /// tab, or the metal of one that lies on its face.
    fn panel(&self, f: Frame) -> Panel {
        let face_down = f.mount == Mount::Lying { face_down: true };
        let plastic = self.length - self.bare;
        let mut end = match self.form {
            _ if face_down => self.length,
            Form::OpenTab => plastic - (0.14 * plastic).min(1.3),
            _ => plastic,
        };
        if let Some((s, p)) = self.hole {
            end = end.min(s - p / 2.0);
        }
        let middle = f.start + end / 2.0;
        let size = [self.width, end];
        match f.mount {
            Mount::Standing => {
                let face = f.back - self.thickness;
                Panel::flat(Face::Front, [0.0, face, middle], size)
            }
            // The metal stands a little out of the plastic.
            Mount::Lying { .. } => {
                let up = if face_down { 0.01 } else { 0.0 };
                Panel::flat(Face::Top, [0.0, middle, self.thickness + up], size)
            }
        }
    }

    fn parts(&self, f: Frame, o: &Options) -> Vec<crate::package::Part> {
        match self.form {
            Form::OpenTab => self.open_tab(f),
            Form::FullPack => self.full_pack(f, o),
            Form::MetalCase => self.metal_case(f, o),
            _ => self.metal_back(f),
        }
    }

    /// Plastic on a metal plate that sticks out of it: TO-220, TO-218, TO-251 and TO-262.
    fn open_tab(&self, f: Frame) -> Vec<crate::package::Part> {
        let half = self.width / 2.0;
        let high = self.length - self.bare;
        let cut = self.cut;
        let wide = self.tab.unwrap_or(self.width);
        let tab = f.across(
            slab(wide, [0.0, self.length], [cut, cut]),
            self.holes(),
            [0.0, self.metal],
        );
        let plastic = if self.hole.is_some_and(|(s, p)| s - p / 2.0 < high) {
            // The plastic reaches around the hole.
            f.across(
                slab(self.width, [0.0, high], [1.6 * cut, 1.6 * cut]),
                self.holes(),
                [self.metal, self.thickness],
            )
        } else {
            // Its face slopes back towards the tab.
            let deep = self.thickness - self.metal;
            let (back, run) = (0.22 * deep, (0.14 * high).min(1.3));
            let section = [
                [0.0, self.metal],
                [high, self.metal],
                [high, self.thickness - back],
                [high - run, self.thickness],
                [0.0, self.thickness],
            ];
            f.along_x(&section, [-half, half])
        };
        let mut parts = vec![
            part("body", None, Material::Body, plastic),
            part("flange", Some(colors::CAN), Material::Metal, tab),
        ];
        // Plastic closes the back beside a narrower tab.
        if wide < self.width - 0.02 {
            for (name, k) in [("side_1", -1.0), ("side_2", 1.0)] {
                let across = [k * wide / 2.0, k * half];
                let from = across[0].min(across[1]);
                let ring = vec![
                    [from, 0.0],
                    [from + (self.width - wide) / 2.0, 0.0],
                    [from + (self.width - wide) / 2.0, high],
                    [from, high],
                ];
                let shape = f.across(ring, Vec::new(), [0.0, self.metal]);
                parts.push(part(name, None, Material::Body, shape));
            }
        }
        parts
    }

    /// Plastic all over but for the back: TO-247, TO-264 and TO-126. The large ones have a
    /// half-round recess for a clip beside the hole on both sides.
    fn metal_back(&self, f: Frame) -> Vec<crate::package::Part> {
        let (x, end) = (self.width / 2.0, self.length);
        let middle = 0.45 * self.thickness;
        let mut parts = Vec::new();
        let whole = slab(self.width, [0.0, end], [self.cut; 2]);
        if self.notches.is_empty() {
            let shape = f.across(whole, self.holes(), [0.0, self.thickness]);
            parts.push(part("body", None, Material::Body, shape));
        } else {
            // Up the right side and down the left one.
            let arc = |(s, r): (f64, f64)| {
                (0..=12).map(move |k| {
                    let (sin, cos) = (f64::from(k) / 12.0 * std::f64::consts::PI).sin_cos();
                    [x - r * sin, s - r * cos]
                })
            };
            let right: Vec<[f64; 2]> = self.notches.iter().copied().flat_map(arc).collect();
            let mut ring = vec![[-x, 0.0], [x, 0.0]];
            ring.extend(&right);
            ring.extend([[x, end], [-x, end]]);
            ring.extend(right.iter().rev().map(|p| [-p[0], p[1]]));
            let face = f.across(ring, self.holes(), [middle, self.thickness]);
            let back = f.across(whole, self.holes(), [0.0, middle]);
            parts.push(part("body", None, Material::Body, face));
            parts.push(part("back", None, Material::Body, back));
        }
        // The metal ends short of the plastic on all sides.
        let (inset, below) = (0.08 * self.width, 0.18 * end);
        let plate = slab(
            (self.tab).map_or(self.width - 2.0 * inset, |w| w.min(self.width - 0.1)),
            [below, end - 0.06 * end],
            [0.12 * self.width; 2],
        );
        // Plastic lines the hole.
        let mut holes = self.holes();
        for (_, across) in &mut holes {
            *across += 2.0 * LINING;
        }
        let plate = f.across(plate, holes, [-0.01, 0.2]);
        parts.push(part("flange", Some(colors::CAN), Material::Metal, plate));
        parts
    }

    /// A metal case that is closed on all sides, on a metal plate that sticks out of it: TO-254,
    /// TO-257, TO-258 and TO-267. The four edges of the case that go away from the plate are round.
    fn metal_case(&self, f: Frame, o: &Options) -> Vec<crate::package::Part> {
        let whole = slab(self.width, [0.0, self.length], [self.cut; 2]);
        let plate = f.across(whole, self.holes(), [0.0, self.metal]);
        let high = self.length - self.bare;
        let radius = CASE_EDGE * self.width;
        let case = slab(self.width, [0.0, high], [0.0; 2]);
        let case = plan::round(&case, &[radius; 4]);
        let reaches = |(s, p): &(f64, f64)| s - p / 2.0 < high;
        let around = if self.hole.as_ref().is_some_and(reaches) {
            self.holes()
        } else {
            Vec::new()
        };
        let case = f.across(case, around, [self.metal, self.thickness]);
        let color = o.body.color.is_none().then_some(colors::GOLD);
        vec![
            part("body", color, Material::Metal, case),
            part("flange", color, Material::Metal, plate),
        ]
    }

    /// Plastic all over, thinner where the hole is: TO-220F, and bridges, which are as thick all
    /// over.
    fn full_pack(&self, f: Frame, o: &Options) -> Vec<crate::package::Part> {
        let mut parts = Vec::new();
        let corner = o.body.pin1_chamfer.unwrap_or(0.0);
        let (x, end) = (self.width / 2.0, self.length);
        let mut ring = slab(self.width, [0.0, end], [self.cut; 2]);
        if corner > 0.0 && self.cut < 1e-6 {
            // The corner over the first lead.
            let corner = corner.min(0.45 * self.width).min(0.9 * end);
            ring.truncate(3);
            ring.extend([[corner - x, end], [-x, end - corner]]);
        }
        if self.bare < 1e-6 {
            let shape = f.across(ring, self.holes(), [0.0, self.thickness]);
            parts.push(part("body", None, Material::Body, shape));
            return parts;
        }
        let high = end - self.bare;
        let slope = (0.5 * (self.thickness - self.metal)).min(0.3 * self.bare);
        let section = [
            [0.0, self.metal],
            [high + slope, self.metal],
            [high, self.thickness],
            [0.0, self.thickness],
        ];
        let under = |(s, p): &(f64, f64)| s - p / 2.0 < high + slope;
        let face = if self.hole.as_ref().is_some_and(under) {
            // The thick part reaches around the hole.
            let ring = slab(self.width, [0.0, high], [0.0; 2]);
            f.across(ring, self.holes(), [self.metal, self.thickness])
        } else {
            f.along_x(&section, [-x, x])
        };
        let back = f.across(ring, self.holes(), [0.0, self.metal]);
        parts.push(part("body", None, Material::Body, face));
        parts.push(part("back", None, Material::Body, back));
        parts
    }
}

pub(super) fn flange(
    d: &Dims,
    pick: Pick,
    o: &Options,
    prefix: &str,
    pins: usize,
    mount: Mount,
) -> Result<Raw, Error> {
    if pins == 0 {
        return invalid("a package needs pins");
    }
    let (e, b) = (d.need("e")?.nominal(), d.need("b")?);
    let (w, a, h) = (d.need("D")?, d.need("A")?, d.need("H")?);
    let case = Case::of(d, pick, o)?;
    // Leads go through the glass of a metal case as wires.
    let wire = case.form == Form::MetalCase && d.get("c").is_none();
    let c = if wire {
        b
    } else {
        d.or("c", Dim::range(0.4, 0.6))
    };
    // To the faces of the leads that are nearer to the back, and from those to their middle.
    let near = d.or("Q", Dim::basic(0.55 * a.nominal() - 0.5 * c.nominal()));
    let lying = mount != Mount::Standing;
    super::apart::not_zero(d, "L1")?;
    let lead = d.or("L1", Dim::basic(if lying { 3.8 } else { 2.5 }));
    let stagger = ["e2", "e1"].map(|s| -d.get(s).map_or(0.0, |v| v.nominal()));
    let frame = Frame {
        mount,
        start: if lying {
            lead.nominal()
        } else {
            lead.pick(pick)
        },
        back: if lying {
            case.thickness
        } else {
            near.nominal() + c.nominal() / 2.0
        },
    };
    let middle = near.pick(pick) + c.pick(pick) / 2.0;
    let leads = Leads {
        pin: if wire { Pin::Round(b) } else { Pin::Flat(b, c) },
        width: b.pick(pick),
        thick: c.pick(pick),
        down: -below(d, pick),
        // Wider next to the body, the middle one of three more so on the large ones.
        shoulder: d.get("b1").map_or(b.pick(pick), |v| v.pick(pick)),
        middle: d.get("b2").map(|v| v.pick(pick)),
        frame,
        height: match mount {
            Mount::Lying { face_down: true } => case.thickness - middle,
            _ => middle,
        },
    };
    let mut notes = Vec::new();
    let row = (pins, e, stagger);
    let slots = row_of_pins(o, pick, leads.pin, row, &mut notes, |i, at| {
        let wide = match leads.middle {
            Some(v) if pins == 3 && i == 1 => v,
            _ => leads.shoulder,
        };
        leads.shapes(at, wide.max(leads.width))
    });
    let parts = case.parts(frame, o);
    let (start, long, t) = (frame.start, case.length, case.thickness);
    let panels = Some(vec![case.panel(frame)]);
    let mut package = if lying {
        let plastic = long - case.bare;
        Body {
            at: [0.0, start + long / 2.0],
            parts,
            panels,
            mark: Some([-0.38 * case.width, start + 0.12 * plastic]),
            ..Body::new([case.width, long], 0.0, t, PARTS)
        }
    } else {
        Body {
            at: [0.0, frame.back - t / 2.0],
            parts,
            panels,
            ..Body::new([case.width, t], start, start + long, PARTS)
        }
    };
    // The shoulders of the outer leads can be wider than the body.
    let outer = (pins - 1) as f64 / 2.0 * e + leads.shoulder.max(leads.width) / 2.0;
    package.reach_to([[-outer, package.at[1]], [outer, package.at[1]]]);
    let holes = match (case.hole, d.get("P")) {
        (Some((s, _)), Some(p)) if lying => vec![MountingHole {
            at: [0.0, start + s],
            diameter: p.nominal(),
            ..MountingHole::default()
        }],
        _ => Vec::new(),
    };
    let [l, b, high] = if lying {
        [lead.nominal() + h.nominal(), w.nominal(), a.maximum()]
    } else {
        [w.nominal(), a.nominal(), lead.maximum() + h.maximum()]
    };
    let stem = format!(
        "{prefix}{}P{}X{}X{}-{{n}}{{f}}",
        hundredths(e),
        hundredths(l),
        hundredths(b),
        hundredths(high)
    );
    Ok(Raw {
        pitch: Some(e),
        holes,
        notes,
        ..Raw::new(slots, package, courtyard(o), stem)
    })
}

/// The leads of a flange-mounted part at one pick.
struct Leads {
    pin: Pin,
    width: f64,
    thick: f64,
    down: f64,
    shoulder: f64,
    middle: Option<f64>,
    frame: Frame,
    /// Lying: the height at which they leave the body.
    height: f64,
}

impl Leads {
    /// The lead into the hole at `at`, `wide` next to the body.
    fn shapes(&self, at: [f64; 2], wide: f64) -> Vec<Shape> {
        let wire = matches!(self.pin, Pin::Round(_));
        let section = |width: f64| {
            if wire {
                Section::Round(self.width)
            } else {
                Section::Flat {
                    width,
                    thickness: self.thick,
                }
            }
        };
        let (start, down) = (self.frame.start, self.down);
        if self.frame.mount != Mount::Standing {
            let z = self.height;
            let far = start - at[1];
            // The wide part ends well before the bend.
            let neck = if wide > self.width + 0.01 {
                far - (0.35 * start).min(1.5)
            } else {
                far
            };
            let line = bent(&[[neck, z], [0.0, z], [0.0, down]], 1.5 * self.thick);
            let mut shapes = vec![rod(at, [0.0, 1.0], &line, section(self.width))];
            shapes.push(rod(
                at,
                [0.0, 1.0],
                &[[neck, z], [far + 0.2, z]],
                section(wide),
            ));
            return shapes;
        }
        if at[1].abs() > 1e-9 {
            // Bent out from the row of the body to its own hole.
            let way = -at[1].signum();
            let heights = [down, 0.35 * start, 0.85 * start, start];
            let line = stepped_out(heights, at[1].abs(), self.thick / 2.0);
            return vec![rod(at, [0.0, way], &line, section(self.width))];
        }
        if wire {
            let line = [[0.0, down], [0.0, start + 0.05]];
            return vec![rod(at, [0.0, 1.0], &line, section(self.width))];
        }
        // Straight down: wide until the board, narrow below, with a tapered tip.
        let (n, w) = (self.width / 2.0, wide / 2.0);
        let x = at[0];
        let tip = (1.2 * self.width).min(-0.4 * down);
        let neck = (w - n).min(0.15);
        let mut ring = vec![
            [x - 0.5 * n, down],
            [x + 0.5 * n, down],
            [x + n, down + tip],
        ];
        let mut left = vec![[x - n, down + tip]];
        if w > n + 0.005 {
            ring.extend([[x + n, 0.0], [x + w, neck]]);
            left.extend([[x - n, 0.0], [x - w, neck]]);
        }
        ring.extend([[x + w, start + 0.05], [x - w, start + 0.05]]);
        ring.extend(left.into_iter().rev());
        let half = self.thick / 2.0;
        vec![Shape::Plate {
            ring,
            holes: Vec::new(),
            from: at[1] - half,
            to: at[1] + half,
            facing: PlateAxis::Front,
        }]
    }
}
