//! The footprint: lands, silkscreen, fabrication drawing and courtyard.

use ecad_model::Diagnostic;
use ecad_model::board::Graphic;
use ecad_model::geometry::{BBox, to_mm};
use ecad_model::plane2d::distance;
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::area::joined;
use crate::codes;
use crate::package::{Body, BodyKind, Key, Land, LandShape, Outline, Package};
use crate::shape::DrawingLayer;
use crate::spec::{Automatic, MountingHole, Settings};

/// A layer of footprint artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Layer {
    /// Top silkscreen.
    Silk,
    /// Top fabrication (assembly) drawing.
    Fab,
    /// Top courtyard.
    Courtyard,
}

/// A drawn item.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Draw {
    /// A line.
    Line {
        /// Layer.
        layer: Layer,
        /// Start.
        a: [f64; 2],
        /// End.
        b: [f64; 2],
        /// Width.
        width: f64,
    },
    /// A circle.
    Circle {
        /// Layer.
        layer: Layer,
        /// Centre.
        center: [f64; 2],
        /// Radius.
        radius: f64,
        /// Width (ignored when filled).
        width: f64,
        /// Filled.
        filled: bool,
    },
    /// A closed polygon.
    Polygon {
        /// Layer.
        layer: Layer,
        /// Corners.
        points: Vec<[f64; 2]>,
        /// Width.
        width: f64,
    },
}

/// Height and line of the designator on the silkscreen, unless the house style has another height.
const DESIGNATOR: [f64; 2] = [0.7, 0.1];
/// Height of the name on the fabrication layer, unless the house style has another, and the most of
/// the designator there.
const NAME_HEIGHT: f64 = 1.0;
/// Line of a text for its height.
const LINE: f64 = 0.15;

/// A text field.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Field {
    /// Layer.
    pub layer: Layer,
    /// Text (`REF**` for the designator).
    pub text: String,
    /// Position.
    pub at: [f64; 2],
    /// Cap height, which is also the width of a letter's box.
    pub height: f64,
    /// Width of the lines.
    pub line: f64,
    /// Role.
    pub role: FieldRole,
}

/// Role of a text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FieldRole {
    /// The reference designator.
    Reference,
    /// The value.
    Value,
    /// The designator again, on the fabrication layer.
    FabReference,
}

/// A generated footprint.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Footprint {
    /// Name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Keywords.
    pub tags: Vec<String>,
    /// Lands.
    pub lands: Vec<Land>,
    /// Unplated holes.
    pub holes: Vec<MountingHole>,
    /// Artwork made from the package.
    pub draws: Vec<Draw>,
    /// Lines and shapes that the spec draws, after the others.
    pub artwork: Vec<Graphic>,
    /// Text.
    pub fields: Vec<Field>,
    /// Courtyard bounds.
    pub courtyard: [[f64; 2]; 2],
    /// Height of the part at its largest (for the library's height property).
    pub height: f64,
}

impl Footprint {
    /// Adds the drawings of a spec and leaves out the automatic ones of `omit`. A courtyard that is
    /// drawn in place of the automatic one gives the bounds, and the texts beside the footprint
    /// move clear of the drawings.
    pub(crate) fn draw(&mut self, artwork: Vec<Graphic>, omit: &[Automatic]) {
        self.draws.retain(|d| {
            let (Draw::Line { layer, .. }
            | Draw::Circle { layer, .. }
            | Draw::Polygon { layer, .. }) = d;
            let automatic = match layer {
                Layer::Silk => Automatic::Silkscreen,
                Layer::Fab => Automatic::Fabrication,
                Layer::Courtyard => Automatic::Courtyard,
            };
            !omit.contains(&automatic)
        });
        let before = self.courtyard;
        let mm = |b: BBox| [b.min, b.max].map(|p| [to_mm(p.x), to_mm(p.y)]);
        if omit.contains(&Automatic::Courtyard) {
            let courtyard = DrawingLayer::TopCourtyard.board_layer();
            let own = artwork.iter().filter(|g| g.layer == courtyard);
            let own = own.fold(BBox::EMPTY, |mut all, g| {
                all.union(&g.shape.bbox());
                all
            });
            if !own.is_empty() {
                self.courtyard = mm(own);
            }
        }
        self.artwork = artwork;
        let room = self.bounds();
        for f in &mut self.fields {
            match f.role {
                FieldRole::Reference => f.at[1] += room[1][1] - before[1][1],
                FieldRole::Value => f.at[1] += room[0][1] - before[0][1],
                FieldRole::FabReference => continue,
            }
            f.at[0] = f64::midpoint(room[0][0], room[1][0]);
        }
    }

    /// The box around the courtyard and the drawings of the spec.
    pub(crate) fn bounds(&self) -> [[f64; 2]; 2] {
        let mut all = self.courtyard;
        let drawn = crate::shape::bounds(&self.artwork);
        if !drawn.is_empty() {
            let (min, max) = (drawn.min, drawn.max);
            for (k, (low, high)) in [(min.x, max.x), (min.y, max.y)].into_iter().enumerate() {
                all[0][k] = all[0][k].min(to_mm(low));
                all[1][k] = all[1][k].max(to_mm(high));
            }
        }
        all
    }
}

/// Where the silkscreen outline goes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SilkOutline<'a> {
    /// A box around the lands and the body.
    Outer,
    /// Along the edge of the largest body.
    Edge,
    /// Under this body, the smallest one, which hides it.
    Under(&'a Body),
}

/// Silkscreen and other drawing parameters.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrawOptions<'a> {
    /// Where the silkscreen outline goes.
    pub silk: SilkOutline<'a>,
    /// Silkscreen width.
    pub silk_width: f64,
    /// Silkscreen to land clearance.
    pub silk_clearance: f64,
    /// Cut the outline's pin 1 corner at 45 degrees.
    pub pin1_corner: bool,
    /// Mark pin 1: without it the drawings are symmetric.
    pub polarized: bool,
    /// What marks it on the silkscreen besides the corner.
    pub mark: Pin1Silk,
    /// Line of the body on the fabrication layer.
    pub fab_width: f64,
    /// Line of the courtyard.
    pub courtyard_width: f64,
    /// Height of the designator and the name, instead of 0.7 and 1 mm.
    pub text_height: Option<f64>,
}

/// What marks pin 1 on the silkscreen, besides the angled corner of the outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pin1Silk {
    /// Nothing.
    Bare,
    /// A dot beside its land.
    Dot,
    /// Two lines around the outer corner of its land.
    Corner,
    /// A plus sign beside a round body, on the side of the first lead.
    Plus,
    /// The other half of a round body, filled.
    Half,
}

impl Default for DrawOptions<'_> {
    fn default() -> Self {
        DrawOptions {
            silk: SilkOutline::Edge,
            silk_width: Settings::SILK_WIDTH,
            silk_clearance: 0.2,
            pin1_corner: true,
            polarized: true,
            mark: Pin1Silk::Dot,
            fab_width: Settings::FAB_WIDTH,
            courtyard_width: Settings::COURTYARD_WIDTH,
            text_height: None,
        }
    }
}

/// Lowest and highest corner of a rectangle in plan.
type Bounds = [[f64; 2]; 2];

/// The next place on a grid at or above `v`.
fn round_up(v: f64, grid: f64) -> f64 {
    (v / grid - 1e-9).ceil() * grid
}

/// Builds the footprint of a package, with notes on what is left out of it.
pub(crate) fn build(
    name: &str,
    description: &str,
    tags: &[String],
    pkg: &Package,
    holes: &[MountingHole],
    body_max: &Body,
    opt: DrawOptions<'_>,
) -> (Footprint, Vec<Diagnostic>) {
    let mut notes = Vec::new();
    // The drawing keeps clear of holes as it does of lands.
    let boxes: Vec<Bounds> = (pkg.lands().map(Land::bounds))
        .chain(holes.iter().map(|h| hole_area(h).bounds()))
        .collect();
    let copper = (!boxes.is_empty()).then(|| joined(boxes.iter().copied()));
    let (bx, by) = (body_max.x / 2.0, body_max.y / 2.0);
    let mid = body_max.at;
    let mut draws = Vec::new();
    let first = pin1_land(pkg).filter(|_| pkg.removed_pin1.is_none());
    // The body corner that marks pin 1: the top left one, unless pin 1 is elsewhere. The corner
    // is drawn at the top left and mirrored to its place.
    let mirror = pin1_mirror(pkg, body_max);
    let place = |p: [f64; 2]| [mid[0] + p[0] * mirror[0], mid[1] + p[1] * mirror[1]];

    // Fabrication outline: the body with the pin 1 corner chamfered.
    let ch = (0.25 * body_max.x.min(body_max.y)).min(1.0);
    // A chip's end caps belong to its outline.
    let fx = match body_max.kind {
        BodyKind::Chip { cap, .. } => bx + cap,
        _ => bx,
    };
    let mut outline = vec![[fx, by], [fx, -by], [-fx, -by]];
    if opt.polarized {
        outline.extend([[-fx, by - ch], [-fx + ch, by]]);
    } else {
        outline.push([-fx, by]);
    }
    draws.push(match &body_max.outline {
        Outline::Rect => Draw::Polygon {
            layer: Layer::Fab,
            points: outline.into_iter().map(place).collect(),
            width: opt.fab_width,
        },
        Outline::Circle => Draw::Circle {
            layer: Layer::Fab,
            center: mid,
            radius: bx,
            width: opt.fab_width,
            filled: false,
        },
        Outline::Ring(ring) => Draw::Polygon {
            layer: Layer::Fab,
            points: (ring.iter())
                .map(|p| [mid[0] + p[0], mid[1] + p[1]])
                .collect(),
            width: opt.fab_width,
        },
    });

    // What the courtyard goes around. Marks of pin 1 can be outside of it.
    let ex = pkg.courtyard_excess;
    let all = std::iter::once(body_max.envelope()).chain(boxes.iter().copied());
    let [mut lo, mut hi] = joined(all);

    // Silkscreen: the outline of a body or a box around everything, cut where it would come within
    // the clearance of a land.
    let w = opt.silk_width;
    let keep = opt.silk_clearance + w / 2.0;
    let mut drawn = silk_outline(body_max, copper, [lo, hi], ex, &opt);
    if let Some(key) = &body_max.key {
        drawn.shape = Some(keyed(key, &drawn, &boxes, &opt));
    }
    let (mid, [sx, sy]) = (drawn.middle, drawn.half);
    let place = |p: [f64; 2]| [mid[0] + p[0] * mirror[0], mid[1] + p[1] * mirror[1]];
    let boxed = matches!(opt.silk, SilkOutline::Outer);
    if boxed {
        // Parts side by side share the line between them.
        for k in 0..2 {
            lo[k] = lo[k].min(mid[k] - drawn.half[k] + ex);
            hi[k] = hi[k].max(mid[k] + drawn.half[k] - ex);
        }
    }
    let mut line = |a, b| {
        draws.push(Draw::Line {
            layer: Layer::Silk,
            a,
            b,
            width: w,
        });
    };
    // The angled pin 1 corner: as large as the fabrication outline's, or as the lands leave
    // room for.
    let square = drawn.shape.is_none();
    // Lines around the land are its corner already, unless a box goes around everything.
    let cornered = opt.polarized && opt.mark == Pin1Silk::Corner && !boxed;
    let leg = if opt.pin1_corner && opt.polarized && square && !cornered {
        pin1_leg(place([-sx, sy]), ch, &boxes, keep)
    } else {
        0.0
    };
    let (left, top) = ([-sx, sy - leg], [-sx + leg, sy]);
    if leg > 0.0 {
        line(place(left), place(top));
    }
    let sides = [
        (top, [sx, sy]),
        ([sx, sy], [sx, -sy]),
        ([sx, -sy], [-sx, -sy]),
        ([-sx, -sy], left),
    ];
    // The box is clear of them already.
    let mut around = if boxed { Vec::new() } else { boxes.clone() };
    if let (true, Some(land)) = (cornered, first) {
        // The outline keeps clear of the lines around that land, too.
        let mut wide = land.clone();
        wide.size = wide.size.map(|s| s + 2.0 * keep);
        around.push(wide.bounds());
    }
    for (a, b) in sides.into_iter().filter(|_| square) {
        for (p, q) in clip_segment(place(a), place(b), &around, keep) {
            // A stub that joins the angled corner is part of it, however short.
            let joined =
                leg > 0.0 && (same(p, place(top)) || same(q, place(left))) && distance(p, q) > 0.02;
            if joined || distance(p, q) > 0.4f64.max(2.0 * w) {
                line(p, q);
            }
        }
    }
    if let Some(ring) = drawn.shape.filter(|ring| !ring.is_empty()) {
        draws.extend(curved_silk(&ring, mid, w, &boxes, keep));
    }
    if let Some(band) = body_max.cathode {
        let half = if boxed { body_max.y / 2.0 } else { sy };
        let ends = band.map(|x| body_max.at[0] + x);
        draws.extend(filled(ends, w, |_| half, body_max.at[1], &boxes, keep));
    }
    match opt.mark {
        _ if !opt.polarized => {}
        Pin1Silk::Plus => {
            let sign = plus(body_max, boxed.then_some(sx), w, opt.silk_clearance, &boxes);
            if sign.is_none() {
                let text = "the plus sign of the silkscreen is left out: lands or holes are all \
                            around the side of pin 1";
                notes.push(Diagnostic::warning(codes::POLARITY_LEFT_OUT, text));
            }
            draws.extend(sign.into_iter().flatten());
        }
        Pin1Silk::Half => {
            let [x, y] = body_max.at;
            let r = body_max.x / 2.0;
            // A wider pen on a large one, for fewer lines.
            let pen = w.max(r / 25.0);
            let half = |to: f64| (r * r - (to - x).powi(2)).max(0.0).sqrt();
            let keep = opt.silk_clearance + pen / 2.0;
            draws.extend(filled([x, x + r], pen, half, y, &boxes, keep));
        }
        Pin1Silk::Bare | Pin1Silk::Dot | Pin1Silk::Corner => {}
    }
    if let (true, Some(corner)) = (cornered, first.map(Land::bounds).or(copper)) {
        for (a, b) in land_corner(corner, mirror, keep) {
            for (p, q) in clip_segment(a, b, &boxes, keep) {
                draws.push(Draw::Line {
                    layer: Layer::Silk,
                    a: p,
                    b: q,
                    width: w,
                });
            }
        }
    }
    // Pin 1 mark: a dot beyond the toe of pin 1's land, or past the body corner when pin 1
    // has no row land or something is in the way there.
    let dot_r = (w * 1.2).max(0.1);
    let toe = first
        .and_then(|l| Some((l, l.side?)))
        .map(|(l, side)| {
            let o = side.out();
            let b = l.bounds();
            // Toe end of the land, then outward by the clearance.
            let toe = [
                if o[0] < 0.0 {
                    b[0][0]
                } else if o[0] > 0.0 {
                    b[1][0]
                } else {
                    l.center[0]
                },
                if o[1] < 0.0 {
                    b[0][1]
                } else if o[1] > 0.0 {
                    b[1][1]
                } else {
                    l.center[1]
                },
            ];
            if boxed {
                // Beside the box.
                let s = 1.5 * w + dot_r;
                return [0, 1].map(|k| {
                    if o[k] == 0.0 {
                        toe[k]
                    } else {
                        mid[k] + o[k] * (drawn.half[k] + s)
                    }
                });
            }
            let s = opt.silk_clearance + dot_r;
            [toe[0] + o[0] * s, toe[1] + o[1] * s]
        })
        .filter(|at| {
            let clear = opt.silk_clearance + dot_r - 1e-9;
            boxes.iter().all(|b| to_box(*at, *b) >= clear)
        });
    let dot = toe.unwrap_or_else(|| {
        if boxed {
            return place([-sx - 1.5 * w - dot_r, sy - dot_r]);
        }
        let lb = copper.unwrap_or([[mid[0] - bx, mid[1] - by], [mid[0] + bx, mid[1] + by]]);
        let s = opt.silk_clearance + dot_r;
        let x = if mirror[0] > 0.0 {
            lb[0][0].min(mid[0] - sx) - s
        } else {
            lb[1][0].max(mid[0] + sx) + s
        };
        let y = if mirror[1] > 0.0 {
            lb[1][1].max(mid[1] + sy) + s
        } else {
            lb[0][1].min(mid[1] - sy) - s
        };
        [x, y]
    });
    if opt.polarized && opt.mark == Pin1Silk::Dot {
        draws.push(Draw::Circle {
            layer: Layer::Silk,
            center: dot,
            radius: dot_r,
            width: 0.0,
            filled: true,
        });
    }

    // Courtyard: lands and body, plus the excess, on a 0.01 mm grid.
    let cy = [
        lo.map(|v| 0.0 - round_up(ex - v, 0.01)),
        hi.map(|v| round_up(v + ex, 0.01)),
    ];
    draws.push(Draw::Polygon {
        layer: Layer::Courtyard,
        points: vec![
            [cy[0][0], cy[0][1]],
            [cy[1][0], cy[0][1]],
            [cy[1][0], cy[1][1]],
            [cy[0][0], cy[1][1]],
        ],
        width: opt.courtyard_width,
    });

    let [designator, designator_line] = opt.text_height.map_or(DESIGNATOR, |h| [h, LINE * h]);
    let name_height = opt.text_height.unwrap_or(NAME_HEIGHT);
    let fab_h = (0.25 * body_max.x.min(body_max.y))
        .max(0.2)
        .min(name_height);
    let fields = vec![
        Field {
            layer: Layer::Silk,
            text: "REF**".into(),
            at: [
                f64::midpoint(cy[0][0], cy[1][0]),
                cy[1][1] + designator / 2.0 + 0.1,
            ],
            height: designator,
            line: designator_line,
            role: FieldRole::Reference,
        },
        Field {
            layer: Layer::Fab,
            text: name.into(),
            at: [
                f64::midpoint(cy[0][0], cy[1][0]),
                cy[0][1] - (name_height / 2.0 + 0.1),
            ],
            height: name_height,
            line: LINE * name_height,
            role: FieldRole::Value,
        },
        Field {
            layer: Layer::Fab,
            text: "${REFERENCE}".into(),
            at: body_max.at,
            height: fab_h,
            line: LINE * fab_h,
            role: FieldRole::FabReference,
        },
    ];
    let footprint = Footprint {
        name: name.into(),
        description: description.into(),
        tags: tags.to_vec(),
        lands: pkg.lands().cloned().collect(),
        holes: holes.to_vec(),
        draws,
        artwork: Vec::new(),
        fields,
        courtyard: cy,
        height: body_max.z1,
    };
    (footprint, notes)
}

/// The middle of the pen's way around a package.
struct Outlined {
    middle: [f64; 2],
    /// Half its size.
    half: [f64; 2],
    /// Its corners about the middle, when it is not a rectangle.
    shape: Option<Vec<[f64; 2]>>,
}

/// Where the silkscreen outline goes, before the lands cut it. `copper` is the box around the lands. They
/// and the body are within `lo` and `hi`, and the courtyard is `excess` around those.
fn silk_outline(
    largest: &Body,
    copper: Option<Bounds>,
    [lo, hi]: Bounds,
    excess: f64,
    opt: &DrawOptions<'_>,
) -> Outlined {
    let pen = opt.silk_width / 2.0;
    let (body, out) = match opt.silk {
        SilkOutline::Outer => {
            let [mut lo, mut hi] = largest.envelope();
            if let Some(b) = copper {
                for k in 0..2 {
                    lo[k] = lo[k].min(b[0][k] - opt.silk_clearance);
                    hi[k] = hi[k].max(b[1][k] + opt.silk_clearance);
                }
            }
            return Outlined {
                middle: [0, 1].map(|k| f64::midpoint(lo[k], hi[k])),
                half: [0, 1].map(|k| (hi[k] - lo[k]) / 2.0 + pen),
                shape: None,
            };
        }
        SilkOutline::Edge => (largest, pen),
        SilkOutline::Under(smallest) => (smallest, -pen),
    };
    if let (SilkOutline::Under(_), Outline::Rect) = (opt.silk, &body.outline) {
        // The middle of a body can move with its size: only where both are.
        let [low, high] = body.overlap(largest);
        return Outlined {
            middle: [0, 1].map(|k| f64::midpoint(low[k], high[k])),
            half: [0, 1].map(|k| ((high[k] - low[k]) / 2.0 - pen).max(0.0)),
            shape: None,
        };
    }
    let middle = body.at;
    // As far out as the courtyard leaves room for, and nothing where the pen is wider than the body.
    let half = [(body.x / 2.0, 0), (body.y / 2.0, 1)].map(|(half, k)| {
        let room = (hi[k] - middle[k]).min(middle[k] - lo[k]) + excess - pen;
        (half + out).min(room).max(0.0)
    });
    let out = (half[0] - body.x / 2.0).min(half[1] - body.y / 2.0);
    let most = [body.x, body.y].map(|side| (side / 2.0 + out).max(0.0));
    let shape = match &body.outline {
        Outline::Rect => None,
        Outline::Circle => Some(
            (0..64)
                .map(|k| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(k) / 64.0).sin_cos();
                    [most[0] * c, most[0] * s]
                })
                .collect(),
        ),
        // The pen is wider than the body.
        Outline::Ring(_) if most.contains(&0.0) => Some(Vec::new()),
        // Its corners would stand out further than its sides.
        Outline::Ring(ring) => Some(
            (crate::plan::grow(ring, out).iter())
                .map(|p| [0, 1].map(|k| p[k].clamp(-most[k], most[k])))
                .collect(),
        ),
    };
    Outlined {
        middle,
        half,
        shape,
    }
}

/// The outline of a box header with the opening for the key of its plug, about the middle of `drawn`.
/// Where lands lie in the opening it reaches in past them, so that its end is seen.
fn keyed(key: &Key, drawn: &Outlined, lands: &[Bounds], opt: &DrawOptions<'_>) -> Vec<[f64; 2]> {
    /// How much of its sides is seen past the lands.
    const PAST: f64 = 0.5;
    let out = key.side.out()[0];
    let [x, y] = drawn.half;
    // The pen is beside the edge of the wall here as it is around the body.
    let pen = match opt.silk {
        SilkOutline::Outer | SilkOutline::Edge => opt.silk_width / 2.0,
        SilkOutline::Under(_) => -opt.silk_width / 2.0,
    };
    let half = (key.width / 2.0 - pen).clamp(0.0, y);
    let depth = key.depth.min(2.0 * x);
    let keep = opt.silk_clearance + opt.silk_width / 2.0;
    // Distances from the middle towards the side it is open to.
    let past = (lands.iter())
        .filter(|b| {
            b[0][1] - keep < drawn.middle[1] + half && b[1][1] + keep > drawn.middle[1] - half
        })
        .map(|b| [0, 1].map(|k| out * (b[k][0] - drawn.middle[0])))
        .map(|[a, b]| [a.min(b) - keep, a.max(b) + keep])
        .filter(|[near, far]| *near < x && *far > x - depth)
        .map(|[near, _]| near - PAST)
        .fold(x - depth, f64::min);
    // Not over the middle, where the pins of the other rows are.
    let end = if past > 0.0 { past } else { x - depth };
    // Counter-clockwise when the opening is on the right, and turned half around for the left.
    [
        [x, half],
        [x, y],
        [-x, y],
        [-x, -y],
        [x, -y],
        [x, -half],
        [end, -half],
        [end, half],
    ]
    .map(|p| p.map(|v| out * v))
    .to_vec()
}

/// The silkscreen of a body that is not a rectangle: the edges of `ring`, about `mid`, that stay
/// `keep` away from the lands.
fn curved_silk(
    ring: &[[f64; 2]],
    mid: [f64; 2],
    width: f64,
    lands: &[Bounds],
    keep: f64,
) -> Vec<Draw> {
    let radius = ring.first().map_or(0.0, |p| p[0]);
    let circle = (ring.iter()).all(|p| (p[0].hypot(p[1]) - radius).abs() < 1e-9);
    let ring: Vec<[f64; 2]> = (ring.iter())
        .map(|p| [mid[0] + p[0], mid[1] + p[1]])
        .collect();
    let mut kept = Vec::new();
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        kept.extend(clip_segment(*a, b, lands, keep));
    }
    let whole = kept.len() == ring.len()
        && (kept.iter().zip(&ring)).all(|((p, q), a)| same(*p, *a) && distance(*p, *q) > 0.0);
    if whole && circle {
        return vec![Draw::Circle {
            layer: Layer::Silk,
            center: mid,
            radius,
            width,
            filled: false,
        }];
    }
    // Runs of edges, of which short ones are left out like the short pieces of a straight side.
    let mut runs: Vec<Vec<([f64; 2], [f64; 2])>> = Vec::new();
    for edge in kept {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|last| same(last.1, edge.0)) => run.push(edge),
            _ => runs.push(vec![edge]),
        }
    }
    // The last one may go on in the first.
    if runs.len() > 1
        && let (Some(first), Some(last)) = (runs.first(), runs.last())
        && let (Some(start), Some(end)) = (first.first(), last.last())
        && same(start.0, end.1)
        && let Some(last) = runs.pop()
        && let Some(first) = runs.first_mut()
    {
        first.splice(0..0, last);
    }
    let long = |run: &Vec<_>| run.iter().map(|(a, b)| distance(*a, *b)).sum::<f64>();
    (runs.into_iter())
        .filter(|run| long(run) > 0.4f64.max(2.0 * width))
        .flatten()
        .filter(|(a, b)| !same(*a, *b))
        .map(|(a, b)| Draw::Line {
            layer: Layer::Silk,
            a,
            b,
            width,
        })
        .collect()
}

/// The land of pin 1: that of pad `1`, else of `A1`, else the first one listed. `None` for a grid,
/// whose ball A1 is always at the top left, whether it is there or not.
fn pin1_land(pkg: &Package) -> Option<&Land> {
    if matches!(
        pkg.body.kind,
        BodyKind::Bga { .. } | BodyKind::Ceramic { .. } | BodyKind::Covered { .. }
    ) {
        return None;
    }
    let named = |number: &str| pkg.lands().find(|l| l.number.trim() == number);
    named("1")
        .or_else(|| named("A1"))
        .or_else(|| pkg.lands().next())
}

/// What the top left corner is multiplied by to get the corner of the body where pin 1 is. The middle of
/// a body beside its leads moves with its size: `body` is the largest one for the footprint and for the
/// model on it, whatever its size.
pub(crate) fn pin1_mirror(pkg: &Package, body: &Body) -> [f64; 2] {
    let at = pkg.removed_pin1;
    match at.or_else(|| pin1_land(pkg).map(|l| l.center)) {
        Some(at) => [
            if at[0] - body.at[0] > 1e-6 { -1.0 } else { 1.0 },
            if at[1] - body.at[1] < -1e-6 {
                -1.0
            } else {
                1.0
            },
        ],
        None => [1.0; 2],
    }
}

/// Distance from a point to a box, 0 inside it.
fn to_box(p: [f64; 2], [lo, hi]: [[f64; 2]; 2]) -> f64 {
    let d = [0, 1].map(|k| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0));
    d[0].hypot(d[1])
}

/// The area of a hole, as a land the drawing can keep clear of.
fn hole_area(h: &MountingHole) -> Land {
    let size = [h.slot_length.unwrap_or(h.diameter), h.diameter];
    let shape = h.slot_length.map_or(LandShape::Circle, |_| LandShape::Oval);
    Land {
        rotation: h.slot_length.map_or(0.0, |_| h.slot_rotation),
        drill: Some(h.diameter),
        paste: Some(Vec::new()),
        ..Land::new("", h.at, size, shape)
    }
}

/// The largest leg up to `most` of a 45 degree cut at a corner of the outline that
/// stays `keep` away from the lands; 0 when even a small one does not.
fn pin1_leg([x, y]: [f64; 2], most: f64, lands: &[Bounds], keep: f64) -> f64 {
    let mut leg = most;
    while leg >= 0.2 {
        let (a, b) = ([x, y - leg * y.signum()], [x - leg * x.signum(), y]);
        if let [(p, q)] = clip_segment(a, b, lands, keep).as_slice()
            && same(*p, a)
            && same(*q, b)
        {
            return leg;
        }
        leg -= 0.05;
    }
    0.0
}

/// The two lines around the outer corner of a box, that of the land of pin 1 or of all lands, from the
/// middle of its sides: `keep` away from it, on the side of the body where pin 1 is.
fn land_corner([lo, hi]: Bounds, mirror: [f64; 2], keep: f64) -> [([f64; 2], [f64; 2]); 2] {
    // Not less than the clearance once it is rounded.
    let keep = keep + 1e-6;
    let x = if mirror[0] > 0.0 {
        lo[0] - keep
    } else {
        hi[0] + keep
    };
    let y = if mirror[1] > 0.0 {
        hi[1] + keep
    } else {
        lo[1] - keep
    };
    let middle = [0, 1].map(|k| f64::midpoint(lo[k], hi[k]));
    [([x, middle[1]], [x, y]), ([x, y], [middle[0], y])]
}

/// A plus sign at the upper left of a round body, or beside the box around it, `out` from its middle. Where
/// it would come within the clearance of a land it is further along the left of the body. `None` when
/// there is no place.
fn plus(
    body: &Body,
    out: Option<f64>,
    pen: f64,
    clearance: f64,
    lands: &[Bounds],
) -> Option<[Draw; 2]> {
    /// Half its size, mm.
    const ARM: f64 = 0.5;
    /// The places around the body, degrees from the upper left.
    const PLACES: [f64; 11] = [
        0.0, 15.0, -15.0, 30.0, -30.0, 45.0, 60.0, 75.0, 90.0, 105.0, 120.0,
    ];
    let far = ARM + pen + clearance;
    let round = || {
        PLACES.into_iter().map(|turn| {
            let (s, c) = turn.to_radians().sin_cos();
            let r = (body.x / 2.0 + far) * std::f64::consts::FRAC_1_SQRT_2;
            [-r * (c + s), r * (c - s)]
        })
    };
    let beside = out.map(|half| [-half - far, 0.0]);
    let clear = clearance + pen / 2.0 - 1e-9;
    let lines = |[x, y]: [f64; 2]| {
        let at = [body.at[0] + x, body.at[1] + y];
        [[ARM, 0.0], [0.0, ARM]].map(|[u, v]| ([at[0] - u, at[1] - v], [at[0] + u, at[1] + v]))
    };
    let is_free = |sign: &[([f64; 2], [f64; 2]); 2]| {
        sign.iter().all(|(a, b)| {
            let left = clip_segment(*a, *b, lands, clear);
            matches!(left.as_slice(), [(p, q)] if same(*p, *a) && same(*q, *b))
        })
    };
    let places = beside
        .into_iter()
        .chain(round().filter(|_| beside.is_none()));
    let sign = places.map(lines).find(is_free)?;
    Some(sign.map(|(a, b)| Draw::Line {
        layer: Layer::Silk,
        a,
        b,
        width: pen,
    }))
}

/// Lines along Y side by side that fill an area from one place along X to another. It reaches as far
/// up and down from `middle` as `half` says for the farther side of a line. The lands cut it.
fn filled(
    [from, to]: [f64; 2],
    pen: f64,
    half: impl Fn(f64) -> f64,
    middle: f64,
    lands: &[Bounds],
    keep: f64,
) -> Vec<Draw> {
    let room = (to - from - pen).max(0.0);
    let count = (room / (0.8 * pen)).ceil();
    let step = if count > 0.0 { room / count } else { 0.0 };
    let mut out = Vec::new();
    for k in 0..=count as usize {
        let x = from + pen / 2.0 + k as f64 * step;
        let y = half(x + pen / 2.0) - pen / 2.0;
        if y <= 0.0 {
            continue;
        }
        let pieces = clip_segment([x, middle - y], [x, middle + y], lands, keep);
        out.extend(pieces.into_iter().map(|(a, b)| Draw::Line {
            layer: Layer::Silk,
            a,
            b,
            width: pen,
        }));
    }
    out
}

/// Whether two points are the same place.
fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    distance(a, b) < 1e-9
}

/// Bounds of the lands.
pub fn bbox(lands: &[Land]) -> Option<[[f64; 2]; 2]> {
    (!lands.is_empty()).then(|| joined(lands.iter().map(Land::bounds)))
}

/// The pieces of segment `a`–`b` that stay `keep` away from every land's bounds.
fn clip_segment(
    a: [f64; 2],
    b: [f64; 2],
    lands: &[Bounds],
    keep: f64,
) -> Vec<([f64; 2], [f64; 2])> {
    // Parameter intervals [t0, t1] removed by each grown land box (Liang–Barsky).
    let mut cuts: Vec<(f64, f64)> = Vec::new();
    let d = [b[0] - a[0], b[1] - a[1]];
    for bb in lands {
        let lo = [bb[0][0] - keep, bb[0][1] - keep];
        let hi = [bb[1][0] + keep, bb[1][1] + keep];
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let mut inside = true;
        for k in 0..2 {
            if d[k].abs() < 1e-12 {
                if a[k] < lo[k] || a[k] > hi[k] {
                    inside = false;
                }
            } else {
                let (mut u, mut v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
                if u > v {
                    std::mem::swap(&mut u, &mut v);
                }
                t0 = t0.max(u);
                t1 = t1.min(v);
            }
        }
        if inside && t0 < t1 {
            cuts.push((t0, t1));
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let mut t = 0.0;
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    for (c0, c1) in cuts {
        if c0 > t {
            out.push((at(t), at(c0)));
        }
        t = t.max(c1);
    }
    if t < 1.0 {
        out.push((at(t), at(1.0)));
    }
    out
}
