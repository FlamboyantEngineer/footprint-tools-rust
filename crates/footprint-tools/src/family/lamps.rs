//! LEDs on the board and those with four leads in a square: housings with a reflector, chips under
//! resin, and what their leads carry.

use super::castellated::{self, Bite};
use super::forms::{PARTS, bar, block, part};
use super::{Dims, Options, SHOWN, rounds};
use crate::dim::Pick;
use crate::model::colors;
use crate::package::{Body, Part, PlateAxis, Shape};
use crate::plan;
use crate::solid::{Material, Rgba};
use crate::spec::Finish;

/// The colour of a filling or resin: what the spec says, seen through as its finish says.
fn resin(o: &Options, usual: Rgba) -> Rgba {
    let alpha = match o.body.finish {
        Some(Finish::Clear) => 0.35,
        Some(Finish::Opaque) => return o.color().unwrap_or(colors::LED_HOUSING),
        Some(Finish::Diffused) | None => 0.75,
    };
    match o.color() {
        Some(c) => rounds::see_through(c, alpha),
        None => usual,
    }
}

/// A plate that lies between two heights.
fn plate(ring: Vec<[f64; 2]>, holes: Vec<([f64; 2], f64)>, [from, to]: [f64; 2]) -> Shape {
    Shape::Plate {
        ring,
        holes,
        from,
        to,
        facing: PlateAxis::Up,
    }
}

/// A rectangle whose corner at the first pin is cut.
fn marked(x: f64, y: f64, cut: f64) -> Vec<[f64; 2]> {
    let (x, y) = (x / 2.0, y / 2.0);
    let mut ring = vec![[-x, -y], [x, -y], [x, y]];
    if cut > 1e-6 {
        ring.extend([[cut - x, y], [-x, y - cut]]);
    } else {
        ring.push([-x, y]);
    }
    ring
}

/// An outline whose cut corner is at the first pin, turned so that it is at `corner`: 1 to 4,
/// counterclockwise from the first pin.
fn cut_at(corner: u8, ring: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let signs = match corner {
        2 => [1.0, -1.0],
        3 => [-1.0, -1.0],
        4 => [-1.0, 1.0],
        _ => return ring,
    };
    plan::mirrored(ring, signs)
}

/// The light in a housing: one chip, or one for each colour when there are leads for that.
fn chips(pins: usize, z: f64, reach: f64) -> Vec<Part> {
    const NAMES: [&str; 3] = ["chip_1", "chip_2", "chip_3"];
    let s = (0.12 * reach).clamp(0.06, 0.2);
    let count = if pins > 2 { 3 } else { 1 };
    (NAMES.into_iter().take(count).enumerate())
        .map(|(i, name)| {
            let y = (i as f64 - (count as f64 - 1.0) / 2.0) * 0.45 * reach;
            let shape = block([-s, y - s, z - 0.01], [s, y + s, z + 0.1]);
            part(name, Some(colors::CHIP), Material::Body, shape)
        })
        .collect()
}

/// The wall of a body, `x` by `y`, around a rectangular opening, in two halves. The corner that is
/// cut belongs to the left one.
pub(super) fn around_opening(
    [x, y]: [f64; 2],
    [across, along]: [f64; 2],
    cut: f64,
) -> [Vec<[f64; 2]>; 2] {
    let (hx, hy) = (across / 2.0, along / 2.0);
    let (ex, ey) = (x / 2.0, y / 2.0);
    let c = cut.min(ex - 0.01);
    let left = vec![
        [0.0, hy],
        [0.0, ey],
        [c - ex, ey],
        [-ex, ey - c],
        [-ex, -ey],
        [0.0, -ey],
        [0.0, -hy],
        [-hx, -hy],
        [-hx, hy],
    ];
    let right = vec![
        [0.0, -hy],
        [0.0, -ey],
        [ex, -ey],
        [ex, ey],
        [0.0, ey],
        [0.0, hy],
        [hx, hy],
        [hx, -hy],
    ];
    [left, right]
}

/// A white housing, `x` by `y`, open at the top over a reflector that is filled with resin: the
/// opening is round (`D1`) or a rectangle (`E3` by `D3`).
pub(super) fn housing(
    d: &Dims,
    pick: Pick,
    o: &Options,
    [x, y]: [f64; 2],
    [z0, top]: [f64; 2],
    pins: usize,
) -> Body {
    let small = x.min(y);
    let rectangle = d.get("E3").zip(d.get("D3")).map(|(across, along)| {
        let within = |v: f64, size: f64| v.min(size - 0.1).max(0.1);
        [within(across.pick(pick), x), within(along.pick(pick), y)]
    });
    // The cut of the corner leaves some of the wall around a wide opening.
    let wall = rectangle.map_or(x + y, |[across, along]| (x - across + y - along) / 2.0);
    let cut = (o.body.pin1_chamfer.unwrap_or(0.1 * small).min(0.4 * small)).min(0.8 * wall);
    let white = |name, shape| part(name, Some(colors::LED_HOUSING), Material::Body, shape);
    let high = top - z0;
    let (floor, ledge, full) = (z0 + 0.45 * high, z0 + 0.72 * high, top - 0.04 * high);
    let corner = o.body.cut_corner.unwrap_or(1);
    let outline = cut_at(corner, marked(x, y, cut));
    let mut parts = vec![white(
        "body",
        plate(outline.clone(), Vec::new(), [z0, floor]),
    )];
    let glass = resin(o, colors::PHOSPHOR);
    let reach = if let Some([across, along]) = rectangle {
        let (hx, hy) = (across / 2.0, along / 2.0);
        let walls = around_opening([x, y], [across, along], cut);
        for (name, ring) in ["wall_1", "wall_2"].into_iter().zip(walls) {
            let shape = plate(cut_at(corner, ring), Vec::new(), [floor, top]);
            parts.push(white(name, shape));
        }
        let filling = block([-hx, -hy, floor], [hx, hy, full]);
        parts.push(part("window", Some(glass), Material::Body, filling));
        0.5 * across.min(along)
    } else {
        // The reflector widens to the top.
        let wide = d.get("D1").map_or(0.82 * small, |v| v.pick(pick));
        let wide = wide.min(small - 0.1).max(0.1);
        let narrow = 0.78 * wide;
        let ring = |wide| vec![([0.0; 2], wide)];
        parts.push(white(
            "wall_1",
            plate(outline.clone(), ring(narrow), [floor, ledge]),
        ));
        parts.push(white("wall_2", plate(outline, ring(wide), [ledge, top])));
        let disc = |from: f64, to: f64, wide| bar([0.0, 0.0, from], [0.0, 0.0, to], wide);
        for (name, shape) in [
            ("filling", disc(floor, ledge, narrow)),
            ("window", disc(ledge, full, wide)),
        ] {
            parts.push(part(name, Some(glass), Material::Body, shape));
        }
        0.5 * narrow
    };
    if glass[3] < 1.0 {
        parts.extend(chips(pins, floor, reach));
    }
    Body {
        parts,
        pin1_chamfer: if corner == 1 { cut } else { 0.0 },
        panels: Some(Vec::new()),
        ..Body::new([x, y], z0, top, PARTS)
    }
}

/// How high the board under the resin of a chip LED `high` high is, which its terminals wrap.
pub(super) fn chip_base(high: f64) -> f64 {
    0.4 * high
}

/// A chip LED: a small board, the resin over its middle, and a green stripe at the cathode.
pub(super) fn chip([l, w, high]: [f64; 3], band: f64, o: &Options) -> Body {
    let base = chip_base(high);
    let (x, y) = (l / 2.0 - band, w / 2.0 - EDGE);
    on_board(
        block([-x, -y, EDGE], [x, y, base]),
        [l, w, high],
        band,
        2,
        o,
    )
}

/// A chip LED with terminals in rows, `length` long, and recesses in the sides of its board.
pub(super) fn array(
    [x, y]: [f64; 2],
    high: f64,
    length: f64,
    pins: usize,
    recesses: &[Bite],
    o: &Options,
) -> Body {
    let base = chip_base(high);
    let metal = castellated::metal(base);
    let board = Shape::Prism {
        ring: castellated::outline([x, y], recesses, [0.0; 4]),
        z0: metal,
        z1: base - metal,
    };
    on_board(board, [x, y, high], length, pins, o)
}

/// How far the board of a chip LED is inside its terminals.
const EDGE: f64 = 0.01;

/// The resin over a small board between terminals `band` long, with the light in it.
fn on_board(board: Shape, [l, w, high]: [f64; 3], band: f64, pins: usize, o: &Options) -> Body {
    let base = chip_base(high);
    let (x, y) = (l / 2.0, w / 2.0);
    let inner = (x - band - 0.06 * l).max(0.2 * l);
    // The resin is moulded with a draft at both ends.
    let run = (0.4 * (high - base)).min(0.25 * inner);
    let section = vec![
        [-inner, base],
        [inner, base],
        [inner - run, high],
        [run - inner, high],
    ];
    let lens = Shape::Plate {
        ring: section,
        holes: Vec::new(),
        from: -0.98 * y,
        to: 0.98 * y,
        facing: PlateAxis::Front,
    };
    let glass = resin(o, colors::CLEAR);
    let mut parts = vec![
        part("base", Some(colors::LED_HOUSING), Material::Body, board),
        part("body", Some(glass), Material::Body, lens),
    ];
    // It stands out of the board at its sides too, and goes on under the resin.
    let mark = |to: f64| {
        block(
            [(band - x).min(-inner - 0.02), to, base - 0.02],
            [SHOWN - inner, y - EDGE / 2.0, base + 0.01],
        )
    };
    // All along the cathode, or at the first of several terminals.
    let stripe = mark(if pins == 2 { EDGE / 2.0 - y } else { 0.5 * y });
    parts.push(part(
        "cathode_mark",
        Some(colors::CATHODE),
        Material::Body,
        stripe,
    ));
    if glass[3] < 1.0 {
        parts.extend(chips(pins, base, 0.5 * w));
    }
    Body {
        parts,
        panels: Some(Vec::new()),
        ..Body::new([l, w], 0.0, high, PARTS)
    }
}

/// The block under the lens of a lamp with four leads in a square: the corner at the first lead is
/// cut, and two sides have a notch.
pub(super) fn square_foot([x, y]: [f64; 2]) -> Vec<[f64; 2]> {
    let ring = marked(x, y, 0.16 * x);
    let r = 0.09 * x;
    // Along the lower side, for `side` -1, or back along the upper one.
    let notch = |side: f64| {
        (0..=8).map(move |k| {
            let (s, c) = (f64::from(k) / 8.0 * std::f64::consts::PI).sin_cos();
            [side * r * c, side * (y / 2.0 - r * s)]
        })
    };
    let mut out = vec![ring[0]];
    out.extend(notch(-1.0));
    out.extend([ring[1], ring[2]]);
    out.extend(notch(1.0));
    out.extend(&ring[3..]);
    out
}

/// The metal of such a lamp: a plate over the two leads of either side, and the chip.
pub(super) fn square_frame([e, across]: [f64; 2], [low, high]: [f64; 2]) -> Vec<Part> {
    let y = across / 2.0 + 0.4;
    let metal = |name, from: f64, to: f64| {
        let shape = block([from, -y, low], [to, y, high]);
        part(name, Some(colors::TIN), Material::Metal, shape)
    };
    // The cup is in the plate of the first lead, which goes beyond the middle.
    let wide = 0.2 * e;
    let s = 0.2 * wide;
    let floor = high + 0.03;
    let cup = rounds::cup(
        rounds::Axis::standing([0.0; 2], high - 0.15),
        [0.18, 0.18 + 0.7 * wide],
        wide,
    );
    vec![
        cup,
        metal("frame_1", -e / 2.0 - 0.4, 0.12 * e),
        metal("frame_2", 0.2 * e, e / 2.0 + 0.4),
        part(
            "chip",
            Some(colors::CHIP),
            Material::Body,
            block([-s, -s, floor], [s, s, floor + s]),
        ),
    ]
}
