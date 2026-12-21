//! IPC-7352 land pattern calculation (the successor of IPC-7351B, with the same equations).
//!
//! A land pair is sized from the package's toleranced dimensions and three solder fillet goals,
//! toe (`Jt`), heel (`Jh`) and side (`Js`), chosen by lead type and density level:
//!
//! ```text
//! Zmax = Lmin + 2 Jt + sqrt(CL² + F² + P²)     outer edge to outer edge of the lands
//! Gmin = Smax − 2 Jh − sqrt(CS² + F² + P²)     inner edge to inner edge
//! Xmax = Wmin + 2 Js + sqrt(CW² + F² + P²)     land width
//! ```
//!
//! `L` is the lead span (tip to tip), `S` the span between heels (`L − 2T`, with its
//! tolerance taken as the RMS `sqrt(CL² + 2 CT²)`), `W` the lead width; `C` are tolerances,
//! `F` the board fabrication tolerance and `P` the placement accuracy. Lands are rounded:
//! `Z` up, `G` down and `X` up to the round-off grid.
//!
//! Each lead family has its table of fillet goals for the three density levels. Every value
//! can be overridden per spec ([`IpcOverrides`]).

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

    fn idx(self) -> usize {
        match self {
            Density::A => 0,
            Density::B => 1,
            Density::C => 2,
        }
    }
}

/// Lead family, which selects the fillet goals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadFamily {
    /// Gull-wing leads, pitch above 0.625 mm.
    GullWing,
    /// Gull-wing leads, pitch 0.625 mm or less.
    GullWingFine,
    /// Rectangular end-cap chips 1608 (0603) and larger.
    Chip,
    /// Rectangular end-cap chips below 1608 (0603).
    ChipSmall,
    /// Bottom-only terminations (QFN, SON, DFN).
    NoLead,
    /// J-leads.
    JLead,
    /// Flat leads of a molded body, such as SOD-123F.
    Flat,
    /// L-shaped leads folded inwards under a molded body: tantalum capacitors, molded
    /// inductors, SMA and SMB diodes. The fillet that counts is on the outer face, which the
    /// IPC table calls the heel; here it is the toe, as for every other family.
    InwardL,
}

/// Toe, heel and side fillet goals and the courtyard excess, per density A, B, C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goals {
    /// Toe fillet `Jt`.
    pub toe: f64,
    /// Heel fillet `Jh`.
    pub heel: f64,
    /// Side fillet `Js`.
    pub side: f64,
    /// Courtyard excess around the lands and body.
    pub courtyard: f64,
}

impl LeadFamily {
    /// The IPC-7352 fillet goals.
    pub fn goals(self, d: Density) -> Goals {
        // [toe, heel, side, courtyard] for A, B, C.
        let t: [[f64; 4]; 3] = match self {
            LeadFamily::GullWing => [
                [0.55, 0.45, 0.05, 0.50],
                [0.35, 0.35, 0.03, 0.25],
                [0.15, 0.25, 0.01, 0.10],
            ],
            LeadFamily::GullWingFine => [
                [0.55, 0.45, 0.01, 0.50],
                [0.35, 0.35, -0.02, 0.25],
                [0.15, 0.25, -0.04, 0.10],
            ],
            LeadFamily::Chip => [
                [0.55, 0.00, 0.05, 0.50],
                [0.35, 0.00, 0.00, 0.25],
                [0.15, 0.00, -0.05, 0.10],
            ],
            LeadFamily::ChipSmall => [
                [0.30, 0.00, 0.05, 0.20],
                [0.20, 0.00, 0.00, 0.15],
                [0.10, 0.00, -0.05, 0.10],
            ],
            LeadFamily::NoLead => [
                [0.40, 0.00, -0.04, 0.50],
                [0.30, 0.00, -0.04, 0.25],
                [0.20, 0.00, -0.04, 0.10],
            ],
            LeadFamily::JLead => [
                [0.55, 0.10, 0.05, 0.50],
                [0.35, 0.00, 0.03, 0.25],
                [0.15, -0.10, 0.01, 0.10],
            ],
            LeadFamily::Flat => [
                [0.30, 0.00, 0.05, 0.20],
                [0.20, 0.00, 0.00, 0.15],
                [0.10, 0.00, 0.00, 0.10],
            ],
            LeadFamily::InwardL => [
                [0.55, 0.10, 0.05, 0.50],
                [0.35, 0.00, 0.03, 0.25],
                [0.15, 0.00, 0.01, 0.10],
            ],
        };
        let r = t[d.idx()];
        Goals {
            toe: r[0],
            heel: r[1],
            side: r[2],
            courtyard: r[3],
        }
    }
}

/// Per-spec overrides of the IPC parameters.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IpcOverrides {
    /// Density level; the house style's ([`crate::Settings::density`]) when absent.
    pub density: Option<Density>,
    /// Toe fillet override.
    pub toe: Option<f64>,
    /// Heel fillet override.
    pub heel: Option<f64>,
    /// Side fillet override.
    pub side: Option<f64>,
    /// Courtyard excess override.
    pub courtyard: Option<f64>,
    /// Board fabrication tolerance `F` (default 0.05 mm).
    pub fabrication: Option<f64>,
    /// Placement accuracy `P` (default 0.025 mm).
    pub placement: Option<f64>,
    /// Land round-off grid (default 0.01 mm).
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
}

impl Ipc {
    /// Parameters for a lead family under the spec's overrides.
    pub fn new(family: LeadFamily, o: &IpcOverrides) -> Self {
        let density = o.density.unwrap_or_default();
        let mut g = family.goals(density);
        if let Some(v) = o.toe {
            g.toe = v;
        }
        if let Some(v) = o.heel {
            g.heel = v;
        }
        if let Some(v) = o.side {
            g.side = v;
        }
        if let Some(v) = o.courtyard {
            g.courtyard = v;
        }
        Ipc {
            goals: g,
            f: o.fabrication.unwrap_or(0.05),
            p: o.placement.unwrap_or(0.025),
            round: o.round_off.unwrap_or(0.01).max(1e-6),
            density,
        }
    }

    fn rss(&self, c: f64) -> f64 {
        (c * c + self.f * self.f + self.p * self.p).sqrt()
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
    pub fn pair(&self, span: &Dim, term: &Dim, width: &Dim) -> LandPair {
        let (l_min, l_max) = (span.minimum(), span.maximum());
        let (t_min, t_max) = (term.minimum(), term.maximum());
        let cl = l_max - l_min;
        let ct = t_max - t_min;
        let s_min_raw = l_min - 2.0 * t_max;
        let s_max_raw = l_max - 2.0 * t_min;
        let cs = (cl * cl + 2.0 * ct * ct).sqrt();
        let s_mid = f64::midpoint(s_min_raw, s_max_raw);
        let s_max = s_mid + cs / 2.0;
        let g = &self.goals;
        let z = self.up(l_min + 2.0 * g.toe + self.rss(cl));
        let gap = self.down((s_max - 2.0 * g.heel - self.rss(cs)).max(0.0));
        let x = self.up(width.minimum() + 2.0 * g.side + self.rss(width.tolerance()));
        LandPair {
            z,
            g: gap,
            x,
            courtyard: g.courtyard,
        }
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
    /// libraries.
    pub const EXPOSED_CLEARANCE: f64 = 0.2;

    /// Pulls the inner ends of the lands back to keep [`Self::EXPOSED_CLEARANCE`] from an
    /// exposed pad that reaches `half` from the package centre.
    pub fn keep_heels_from(&mut self, half: f64) {
        self.g = self.g.max(2.0 * (half + Self::EXPOSED_CLEARANCE));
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

    #[test]
    fn soic8_nominal_lands() {
        // MS-012-AA: E 5.80-6.20, L 0.40-1.27, b 0.31-0.51.
        let ipc = Ipc::new(LeadFamily::GullWing, &IpcOverrides::default());
        let p = ipc.pair(
            &Dim::range(5.8, 6.2),
            &Dim::range(0.4, 1.27),
            &Dim::range(0.31, 0.51),
        );
        // KiCad's IPC-7351B generated SOIC-8_3.9x4.9mm_P1.27mm: 1.95 x 0.6 lands at x = ±2.475.
        assert!((p.length() - 1.95).abs() < 0.03, "length {}", p.length());
        assert!((p.x - 0.6).abs() < 0.03, "width {}", p.x);
        assert!(
            (p.pitch() / 2.0 - 2.475).abs() < 0.02,
            "pitch {}",
            p.pitch()
        );
    }

    #[test]
    fn chip_0603_lands() {
        // 0603 (1608): L 1.45-1.75, terminal 0.15-0.45, W 0.65-0.95.
        let ipc = Ipc::new(LeadFamily::Chip, &IpcOverrides::default());
        let p = ipc.pair(
            &Dim::range(1.45, 1.75),
            &Dim::range(0.15, 0.45),
            &Dim::range(0.65, 0.95),
        );
        assert!(p.z > 2.2 && p.z < 2.6, "z {}", p.z);
        assert!(p.g > 0.3 && p.g < 0.9, "g {}", p.g);
    }
}
