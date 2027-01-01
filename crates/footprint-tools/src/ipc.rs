//! IPC-7352 land pattern calculation.
//!
//! A land pair is sized from the package's toleranced dimensions and three solder fillet goals,
//! toe (`JT`), heel (`JH`) and side (`JS`), chosen by terminal type and density level (§3.1.4,
//! equations 3-5 to 3-7):
//!
//! ```text
//! Z = Lmax + 2 JT     outer edge to outer edge of the lands
//! G = Smin − 2 JH     inner edge to inner edge, or Smax − 2 JH
//! X = Wmax + 2 JS     land width
//! ```
//!
//! `L` is the lead span (tip to tip), `W` the lead width and `S` the span between heels,
//! `L − 2T`, with the statistical spread `sqrt(CL² + 2 CT²)` of its two tolerances around its
//! middle. Equation 3-6 has `Smax`, but then the lands of most parts end under the contact: the
//! heel goal `JH` is only met from `Smin`, which is also where IPC-7351B's equation ends up
//! without board tolerances. [`Heels`] chooses between them. Lands are rounded away from the
//! terminal: `Z` up, `G` down and `X` up.
//!
//! IPC-7351B added the board fabrication tolerance `F` and the placement accuracy `P` to the
//! tolerances; IPC-7352 does not. A spec that gives them ([`IpcOverrides`]) gets lands grown by
//! what they add to the root sum of squares.
//!
//! Each terminal type has its table of goals for the three density levels. Every value can be
//! overridden per spec.

use serde::{Deserialize, Serialize};

use crate::dim::Dim;

/// IPC-7352 density level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Density {
    /// Most material: largest lands, for hand soldering and low density.
    #[serde(alias = "most", alias = "M")]
    A,
    /// Nominal material.
    #[default]
    #[serde(alias = "nominal", alias = "N")]
    B,
    /// Least material: smallest lands, for high density.
    #[serde(alias = "least", alias = "L")]
    C,
}

impl Density {
    /// Every level, from the largest lands to the smallest.
    pub const ALL: [Density; 3] = [Density::A, Density::B, Density::C];

    /// What the level aims at: `most`, `nominal` or `least` material.
    pub fn name(self) -> &'static str {
        match self {
            Density::A => "most",
            Density::B => "nominal",
            Density::C => "least",
        }
    }

    /// The level called `A`, `B` or `C`, or by its [`Self::name`].
    pub fn parse(s: &str) -> Option<Density> {
        Density::ALL
            .into_iter()
            .find(|d| s.eq_ignore_ascii_case(d.name()) || s.eq_ignore_ascii_case(&format!("{d:?}")))
    }

    /// IPC name suffix: `M`, `N` or `L`.
    pub fn suffix(self) -> char {
        match self {
            Density::A => 'M',
            Density::B => 'N',
            Density::C => 'L',
        }
    }

    /// The letter that through-hole names have instead: A, B or C.
    pub fn letter(self) -> char {
        match self {
            Density::A => 'A',
            Density::B => 'B',
            Density::C => 'C',
        }
    }
}

/// Where the inner edges of a pair of lands are measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Heels {
    /// The least span between the heels, so that the lands reach past the heels of every part
    /// by the table's goal.
    #[default]
    Goals,
    /// The greatest span, as IPC-7352's equation 3-6 has it. The lands are shorter, and nominal
    /// contacts of chips, SOICs and QFNs stick out past them.
    Equation,
}

/// Terminal type, which selects the fillet goals (IPC-7352 tables 3-1 to 3-15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeadFamily {
    /// Gull-wing leads (table 3-1).
    GullWing,
    /// Gull-wing leads whose heels may reach under the body: the smallest span between heels
    /// is not above the largest body width (table 3-1, reduced heel).
    GullWingTucked,
    /// Rectangular end-cap chips, terminals 0.50 mm wide and up (table 3-3).
    Chip {
        /// Nominal height of the chip.
        height: f64,
    },
    /// Rectangular end-cap chips with narrower terminals (table 3-4).
    ChipNarrow {
        /// Nominal height of the chip.
        height: f64,
    },
    /// Flat terminals of a no-lead package that show on its side wall: QFN, SON, DFN
    /// (table 3-10).
    NoLead {
        /// Nominal height of the terminal on the side wall.
        wall: f64,
    },
    /// J-leads (table 3-2). The outer fillet, which the table calls the heel, is the toe here,
    /// as for every other type.
    /// They count from the outside of the bend and from where it touches the board.
    JLead,
    /// Flat leads of a molded body, such as SOD-123F (table 3-15).
    Flat,
    /// L-shaped leads folded inwards under a molded body: tantalum capacitors, molded
    /// inductors, SMA and SMB diodes (table 3-8). The outer fillet, which the table calls the
    /// heel, is the toe here.
    InwardL {
        /// Nominal height of the component.
        height: f64,
    },
    /// Cylindrical end caps (table 3-5).
    Melf {
        /// Nominal diameter.
        diameter: f64,
    },
    /// Concave or castellated terminals of a leadless ceramic part (table 3-6). The outer
    /// fillet, which the table calls the heel, is the toe here.
    Castellated {
        /// Nominal height of the component.
        height: f64,
    },
    /// Leads that stand on the board on their ends: butt or I leads (table 3-7).
    Butt,
    /// The metal tab under a power transistor (table 3-9).
    Lug,
    /// Terminals wholly under the body, or pulled back from its edge (table 3-12).
    Underbody,
    /// Concave corners (table 3-13). The heel is the edge beneath the body, the toe and the side
    /// are those outside it.
    CornerConcave,
    /// Leads under the base of an aluminium electrolytic capacitor or a two-pin crystal
    /// (table 3-14).
    Can {
        /// Nominal height of the component.
        height: f64,
    },
}

/// Toe, heel and side fillet goals and the courtyard excess at one density level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goals {
    /// Toe fillet `JT`.
    pub toe: f64,
    /// Heel fillet `JH`.
    pub heel: f64,
    /// Side fillet `JS`.
    pub side: f64,
    /// Courtyard excess around the lands and body.
    pub courtyard: f64,
}

impl LeadFamily {
    /// The IPC-7352 fillet goals.
    pub fn goals(self, d: Density) -> Goals {
        const USUAL: [f64; 3] = [0.50, 0.25, 0.10];
        const SMALL: [f64; 3] = [0.20, 0.15, 0.10];
        const NONE: [f64; 3] = [0.0; 3];
        // The same margin all around.
        let even = |all: [f64; 3], courtyard: [f64; 3]| [all, all, all, courtyard];
        // Toe, heel, side and courtyard, each for A, B, C.
        let [toe, heel, side, courtyard] = match self {
            LeadFamily::GullWing => [
                [0.55, 0.35, 0.15],
                [0.45, 0.35, 0.25],
                [0.05, 0.03, 0.00],
                USUAL,
            ],
            LeadFamily::GullWingTucked => [
                [0.55, 0.35, 0.15],
                [0.25, 0.15, 0.05],
                [0.05, 0.03, 0.00],
                USUAL,
            ],
            LeadFamily::Chip { height } => {
                // A chip under 0.60 mm tall would get less at the nominal level than at the
                // least one: the least level's toe is the floor.
                let least = 0.15;
                let nominal = (0.25 * height).clamp(least, 0.50);
                [[0.55, nominal, least], NONE, [0.05, 0.00, 0.00], USUAL]
            }
            LeadFamily::ChipNarrow { height } => {
                // The table rounds these toes to 0.005 mm.
                let toe = [1.0, 0.5, 0.25].map(|k| (k * height / 0.005).round() * 0.005);
                [toe, NONE, NONE, SMALL]
            }
            LeadFamily::NoLead { wall } => [[1.2, 1.1, 1.0].map(|k| k * wall), NONE, NONE, USUAL],
            LeadFamily::JLead => [
                [0.55, 0.35, 0.15],
                [0.10, 0.00, 0.00],
                [0.05, 0.03, 0.01],
                USUAL,
            ],
            LeadFamily::Flat => [[0.30, 0.20, 0.10], NONE, [0.05, 0.00, 0.00], SMALL],
            LeadFamily::InwardL { height } => {
                let quarter = 0.25 * height;
                [
                    [quarter.max(0.80), quarter.max(0.50), 0.20],
                    [0.25, 0.15, 0.07],
                    [0.01, 0.00, 0.00],
                    USUAL,
                ]
            }
            LeadFamily::Melf { diameter } => [
                [diameter.min(1.00), 0.40, 0.20],
                [0.20, 0.10, 0.02],
                [0.55, 0.35, 0.15],
                USUAL,
            ],
            LeadFamily::Castellated { height } => [
                [(0.5 * height).max(0.65), (0.25 * height).max(0.45), 0.45],
                [0.25, 0.15, 0.05],
                [0.05, 0.00, 0.00],
                USUAL,
            ],
            LeadFamily::Butt => even([1.00, 0.80, 0.60], [1.50, 0.80, 0.20]),
            LeadFamily::Lug => even([0.05, 0.03, 0.01], USUAL),
            LeadFamily::Underbody => even([0.05, 0.00, 0.00], USUAL),
            LeadFamily::CornerConcave => [
                [0.45, 0.35, 0.35],
                [0.10, 0.00, 0.00],
                [0.45, 0.35, 0.35],
                USUAL,
            ],
            LeadFamily::Can { height } if height < 10.0 => [
                [0.70, 0.50, 0.30],
                NONE,
                [0.50, 0.40, 0.30],
                [1.00, 0.50, 0.25],
            ],
            LeadFamily::Can { .. } => [
                [1.00, 0.70, 0.40],
                NONE,
                [0.60, 0.50, 0.40],
                [1.00, 0.50, 0.25],
            ],
        };
        // The columns of the table are in the order of the levels.
        let i = d as usize;
        Goals {
            toe: toe[i],
            heel: heel[i],
            side: side[i],
            courtyard: courtyard[i],
        }
    }

    /// The land rounding step the table suggests.
    fn step(self) -> f64 {
        match self {
            LeadFamily::Flat | LeadFamily::CornerConcave | LeadFamily::Can { .. } => 0.05,
            _ => 0.01,
        }
    }
}

/// Per-spec overrides of the IPC parameters.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IpcOverrides {
    /// Density level; the house style's ([`crate::Settings::density`]) when absent.
    pub density: Option<Density>,
    /// What the inner edges are measured from; the house style's
    /// ([`crate::Settings::heels`]) when absent.
    pub heels: Option<Heels>,
    /// Toe fillet override.
    pub toe: Option<f64>,
    /// Heel fillet override.
    pub heel: Option<f64>,
    /// Side fillet override.
    pub side: Option<f64>,
    /// Courtyard excess override.
    pub courtyard: Option<f64>,
    /// Board fabrication tolerance `F`, which IPC-7352 leaves out (none by default).
    pub fabrication: Option<f64>,
    /// Placement accuracy `P`, which IPC-7352 leaves out (none by default).
    pub placement: Option<f64>,
    /// Land round-off grid (default 0.01 mm; 0.05 mm for flat leads and 0.001 mm for gull
    /// wings under 0.40 mm pitch).
    pub round_off: Option<f64>,
    /// Balls that keep their shape in reflow (high-lead, copper core): their lands are larger
    /// than the ball instead of smaller.
    pub non_collapsible_balls: bool,
    /// BGA land diameter as a fraction of the nominal ball (default by density: 0.85, 0.80,
    /// 0.75, or 1.15, 1.10, 1.05 for non-collapsible balls).
    pub ball_land_ratio: Option<f64>,
}

/// Resolved IPC parameters for one land calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ipc {
    /// Fillet goals.
    pub goals: Goals,
    /// Fabrication tolerance.
    pub f: f64,
    /// Placement accuracy.
    pub p: f64,
    /// Round-off grid.
    pub round: f64,
    /// Density.
    pub density: Density,
    /// What the inner edges are measured from.
    pub heels: Heels,
}

impl Ipc {
    /// Parameters for a lead family under the spec's overrides.
    pub fn new(family: LeadFamily, o: &IpcOverrides) -> Self {
        let density = o.density.unwrap_or_default();
        let g = family.goals(density);
        Ipc {
            goals: Goals {
                toe: o.toe.unwrap_or(g.toe),
                heel: o.heel.unwrap_or(g.heel),
                side: o.side.unwrap_or(g.side),
                courtyard: o.courtyard.unwrap_or(g.courtyard),
            },
            f: o.fabrication.unwrap_or(0.0),
            p: o.placement.unwrap_or(0.0),
            round: o.round_off.unwrap_or(family.step()).max(1e-6),
            density,
            heels: o.heels.unwrap_or_default(),
        }
    }

    /// Parameters for gull-wing leads of a package whose body is `body` wide between them.
    pub fn gull_wing(span: &Dim, foot: &Dim, body: &Dim, pitch: f64, o: &IpcOverrides) -> Self {
        let (tightest, _) = heel_span(span, foot);
        let mut ipc = if tightest <= body.maximum() {
            Ipc::new(LeadFamily::GullWingTucked, o)
        } else {
            Ipc::new(LeadFamily::GullWing, o)
        };
        if pitch < 0.40 && o.round_off.is_none() {
            ipc.round = 0.001;
        }
        ipc
    }

    /// Parameters for a rectangular chip: its terminals' width picks the table.
    pub fn chip(width: &Dim, height: &Dim, o: &IpcOverrides) -> Self {
        let height = height.nominal();
        let family = if width.nominal() < 0.5 - 1e-9 {
            LeadFamily::ChipNarrow { height }
        } else {
            LeadFamily::Chip { height }
        };
        Ipc::new(family, o)
    }

    /// What the fabrication and placement tolerances add to a tolerance `c`.
    pub(crate) fn extra(&self, c: f64) -> f64 {
        (c * c + self.f * self.f + self.p * self.p).sqrt() - c
    }

    fn up(&self, v: f64) -> f64 {
        (v / self.round - 1e-9).ceil() * self.round
    }

    fn down(&self, v: f64) -> f64 {
        (v / self.round + 1e-9).floor() * self.round
    }

    /// A pair of lands across a lead span.
    ///
    /// `span` is the tip-to-tip lead span (`E` of an SOIC, `L` of a chip), `term` the
    /// terminal length measured from the tip inward (`L` of an SOIC, the end band of a chip)
    /// and `width` the lead width (`b`).
    ///
    /// ```
    /// use footprint_tools::Dim;
    /// use footprint_tools::ipc::{Ipc, IpcOverrides};
    ///
    /// // An SOIC: span, foot, body width and lead width.
    /// let (e, l) = (Dim::range(5.8, 6.2), Dim::range(0.4, 1.27));
    /// let (e1, b) = (Dim::range(3.8, 4.0), Dim::range(0.31, 0.51));
    /// let ipc = Ipc::gull_wing(&e, &l, &e1, 1.27, &IpcOverrides::default());
    /// let pair = ipc.pair(&e, &l, &b);
    /// // Z = 6.2 + 2 x 0.35, X = 0.51 + 2 x 0.03.
    /// assert!((pair.z - 6.9).abs() < 1e-9 && (pair.x - 0.57).abs() < 1e-9);
    /// ```
    pub fn pair(&self, span: &Dim, term: &Dim, width: &Dim) -> LandPair {
        let (s_min, s_max) = heel_span(span, term);
        let g = &self.goals;
        let z = self.up(span.maximum() + 2.0 * g.toe + self.extra(span.tolerance()));
        let inner = match self.heels {
            Heels::Goals => s_min,
            Heels::Equation => s_max,
        };
        let gap = self.down((inner - 2.0 * g.heel - self.extra(s_max - s_min)).max(0.0));
        let x = self.up(width.maximum() + 2.0 * g.side + self.extra(width.tolerance()));
        LandPair {
            z,
            g: gap,
            x,
            courtyard: g.courtyard,
        }
    }

    /// A pair of lands for J-leads, from the outer span of the leads and the span between the lines
    /// on which they touch the board. The toe of a J-lead is its tip under the body, so that its
    /// fillet is the inner one.
    pub fn pair_within(&self, outer: &Dim, inner: &Dim, width: &Dim) -> LandPair {
        let g = &self.goals;
        let gap = inner.minimum() - 2.0 * g.toe - self.extra(inner.tolerance());
        LandPair {
            z: self.up(outer.maximum() + 2.0 * g.heel + self.extra(outer.tolerance())),
            g: self.down(gap.max(0.0)),
            x: self.up(width.maximum() + 2.0 * g.side + self.extra(width.tolerance())),
            courtyard: g.courtyard,
        }
    }

    /// The size of a land around a terminal of this size, with the same margin on every side.
    pub fn around(&self, size: &Dim) -> f64 {
        self.up(size.maximum() + 2.0 * self.goals.toe + self.extra(size.tolerance()))
    }

    /// Land diameter for a BGA ball.
    pub fn ball_land(&self, ball: &Dim, o: &IpcOverrides) -> f64 {
        let k = o
            .ball_land_ratio
            .unwrap_or(match (self.density, o.non_collapsible_balls) {
                (Density::A, false) => 0.85,
                (Density::B, false) => 0.80,
                (Density::C, false) => 0.75,
                (Density::A, true) => 1.15,
                (Density::B, true) => 1.10,
                (Density::C, true) => 1.05,
            });
        self.round_near(ball.nominal() * k)
    }

    fn round_near(&self, v: f64) -> f64 {
        (v / self.round).round() * self.round
    }
}

/// Least and greatest span between the heels of two terminals, from the tip-to-tip span and
/// the terminal length: the worst cases drawn in to the statistical spread.
fn heel_span(span: &Dim, term: &Dim) -> (f64, f64) {
    let (cl, ct) = (span.tolerance(), term.tolerance());
    let mid = f64::midpoint(
        span.minimum() - 2.0 * term.maximum(),
        span.maximum() - 2.0 * term.minimum(),
    );
    let half = (cl * cl + 2.0 * ct * ct).sqrt() / 2.0;
    (mid - half, mid + half)
}

/// Diameter of the plated hole for a lead soldered by hand, by wave or in a pot: 0.40 mm over
/// the largest measure across a round or square lead, 0.35 mm over a flat one's (IPC-7352 table
/// 4-2, boards of 1.00 to 2.35 mm).
pub fn hole_for_lead(across: f64, flat: bool) -> f64 {
    across + if flat { 0.35 } else { 0.40 }
}

/// Diameter of the plated hole for a lead soldered with a fixed amount of solder, such as paste in
/// the hole: 0.15 mm over the largest measure across a round or square lead, 0.10 mm over a flat
/// one's (IPC-7352 table 4-1).
pub fn hole_for_paste(across: f64, flat: bool) -> f64 {
    across + if flat { 0.10 } else { 0.15 }
}

/// What a board of this thickness adds to the hole of [`hole_for_lead`] (IPC-7352 table 4-3).
pub fn hole_for_board(thickness: f64) -> f64 {
    match thickness {
        t if t < 0.80 => -0.20,
        t if t < 1.00 => -0.10,
        t if t <= 2.35 => 0.0,
        t if t <= 4.00 => 0.10,
        _ => 0.20,
    }
}

/// Diameter of the pad around a finished plated hole (IPC-7352 table 4-4).
pub fn pad_for_hole(hole: f64) -> f64 {
    let ring = [(1.00, 0.50), (1.25, 0.75), (1.75, 1.00), (2.25, 1.25)];
    hole + ring
        .into_iter()
        .find(|(up_to, _)| hole <= up_to + 1e-9)
        .map_or(1.50, |(_, more)| more)
}

/// Result of [`Ipc::pair`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandPair {
    /// Outer edge to outer edge.
    pub z: f64,
    /// Inner edge to inner edge.
    pub g: f64,
    /// Land width (across the lead).
    pub x: f64,
    /// Courtyard excess.
    pub courtyard: f64,
}

impl LandPair {
    /// Least clearance between lead lands and an exposed pad's land, as in the KiCad
    /// libraries, unless [`Settings::exposed_clearance`](field@crate::Settings::exposed_clearance)
    /// says otherwise.
    pub const EXPOSED_CLEARANCE: f64 = 0.2;

    /// Least clearance between the lands of neighbouring leads, so that a mask web and separate
    /// paste deposits remain possible, unless [`Settings::least_gap`](field@crate::Settings::least_gap)
    /// says otherwise.
    pub const LEAST_GAP: f64 = 0.125;

    /// Pulls the inner ends of the lands back to keep `clearance` from an exposed pad
    /// that reaches `half` from the package centre.
    pub fn keep_heels_from(&mut self, half: f64, clearance: f64) {
        self.g = self.g.max(2.0 * (half + clearance));
    }

    /// Land length along the lead.
    pub fn length(&self) -> f64 {
        (self.z - self.g) / 2.0
    }

    /// Distance between the two land centres.
    pub fn pitch(&self) -> f64 {
        f64::midpoint(self.z, self.g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} is not {b}");
    }

    #[test]
    fn heel_span_of_the_so16_example() {
        // IPC-7352 §3.1.1: 3.68 to 4.98.
        let (lo, hi) = heel_span(&Dim::range(5.8, 6.2), &Dim::range(0.4, 1.27));
        assert!((lo - 3.68).abs() < 0.005 && (hi - 4.98).abs() < 0.005);
    }

    #[test]
    fn so16_lands() {
        let (span, foot) = (Dim::range(5.8, 6.2), Dim::range(0.4, 1.27));
        let width = Dim::range(0.31, 0.51);
        let o = IpcOverrides::default();
        let p = Ipc::new(LeadFamily::GullWing, &o).pair(&span, &foot, &width);
        close(p.z, 6.90);
        close(p.g, 2.98); // 3.683 - 0.70, rounded down
        close(p.x, 0.57);
        let printed = IpcOverrides {
            heels: Some(Heels::Equation),
            ..o
        };
        let p = Ipc::new(LeadFamily::GullWing, &printed).pair(&span, &foot, &width);
        close(p.z, 6.90);
        close(p.g, 4.27); // 4.977 - 0.70, rounded down
        // Its heels can reach under the 4.00 mm body, which takes 0.15 mm off to each side.
        let p = Ipc::gull_wing(&span, &foot, &Dim::range(3.8, 4.0), 1.27, &o);
        close(p.pair(&span, &foot, &width).g, 3.38);
    }

    #[test]
    fn lands_reach_past_every_nominal_contact() {
        let o = IpcOverrides::default();
        let width = Dim::range(0.2, 0.3);
        for (family, span, term) in [
            (
                LeadFamily::GullWing,
                Dim::range(5.8, 6.2),
                Dim::range(0.4, 1.27),
            ),
            (
                LeadFamily::Chip { height: 0.45 },
                Dim::range(1.45, 1.75),
                Dim::range(0.15, 0.45),
            ),
            (
                LeadFamily::NoLead { wall: 0.2 },
                Dim::basic(5.0),
                Dim::range(0.3, 0.5),
            ),
        ] {
            let p = Ipc::new(family, &o).pair(&span, &term, &width);
            assert!(p.g < span.nominal() - 2.0 * term.nominal(), "{family:?}");
            assert!(p.z >= span.maximum(), "{family:?}");
        }
    }

    #[test]
    fn a_wide_foot_span_keeps_the_heel() {
        // MO-153: 4.91 mm between the heels at the least, over a 4.50 mm body.
        let ipc = Ipc::gull_wing(
            &Dim::range(6.2, 6.6),
            &Dim::range(0.45, 0.75),
            &Dim::range(4.3, 4.5),
            0.65,
            &IpcOverrides::default(),
        );
        close(ipc.goals.heel, 0.35);
        close(ipc.round, 0.01);
    }

    #[test]
    fn fine_gull_wings_round_finer() {
        let round = |pitch| {
            let d = Dim::range(1.0, 1.1);
            Ipc::gull_wing(&d, &d, &d, pitch, &IpcOverrides::default()).round
        };
        close(round(0.40), 0.01);
        close(round(0.35), 0.001);
    }

    #[test]
    fn chip_goals_follow_width_and_height() {
        let toe = |w: f64, h: f64| {
            let (w, h) = (Dim::basic(w), Dim::basic(h));
            Density::ALL.map(|d| {
                let o = IpcOverrides {
                    density: Some(d),
                    ..IpcOverrides::default()
                };
                Ipc::chip(&w, &h, &o).goals.toe
            })
        };
        for (got, want) in [
            (toe(1.25, 0.80), [0.55, 0.20, 0.15]),
            (toe(2.50, 2.50), [0.55, 0.50, 0.15]),
            // The nominal toe does not fall below the least one.
            (toe(0.50, 0.35), [0.55, 0.15, 0.15]),
            (toe(0.30, 0.23), [0.23, 0.115, 0.06]),
        ] {
            for (g, w) in got.into_iter().zip(want) {
                close(g, w);
            }
        }
    }

    #[test]
    fn heights_set_the_toes_of_the_other_types() {
        let toe = |f: LeadFamily| Density::ALL.map(|d| f.goals(d).toe);
        for (got, want) in [
            (toe(LeadFamily::NoLead { wall: 0.2 }), [0.24, 0.22, 0.20]),
            (
                toe(LeadFamily::InwardL { height: 2.3 }),
                [0.80, 0.575, 0.20],
            ),
            (toe(LeadFamily::InwardL { height: 4.0 }), [1.00, 1.00, 0.20]),
        ] {
            for (g, w) in got.into_iter().zip(want) {
                close(g, w);
            }
        }
    }

    #[test]
    fn board_tolerances_only_count_when_given() {
        let (span, foot) = (Dim::range(5.8, 6.2), Dim::range(0.4, 1.27));
        let lands = |o: &IpcOverrides| {
            Ipc::new(LeadFamily::GullWing, o).pair(&span, &foot, &Dim::range(0.31, 0.51))
        };
        let with = lands(&IpcOverrides {
            fabrication: Some(0.10),
            placement: Some(0.20),
            ..IpcOverrides::default()
        });
        // IPC-7351B's own example: 5.80 + 0.70 + sqrt(0.40² + 0.10² + 0.20²) = 6.958.
        close(with.z, 6.96);
        assert!(with.g < lands(&IpcOverrides::default()).g);
    }

    #[test]
    fn plated_holes_and_their_pads() {
        close(hole_for_lead(0.64 * 2f64.sqrt(), false), 1.305_096_7);
        for (hole, pad) in [
            (0.80, 1.30),
            (1.00, 1.50),
            (1.02, 1.77),
            (1.25, 2.00),
            (1.30, 2.30),
            (2.00, 3.25),
            (3.00, 4.50),
        ] {
            close(pad_for_hole(hole), pad);
        }
    }
}
