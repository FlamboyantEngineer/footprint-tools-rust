//! Large SOP packages with metal for a heat sink: under the body, for the board to cool, or in its
//! top, for a cooler.

use super::{Outline, THIN_EXIT, bsc, max, n, outline, r, tol};
use crate::dim::Dim;
use crate::spec::Family;

/// Where the metal is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slug {
    Down,
    Up,
}

/// One package, or two when the metal can be on either side.
struct Sop {
    /// The variation, where another package has the same kind and pins.
    variation: &'static str,
    /// Kind of package, pins and pitch.
    kind: &'static str,
    pins: usize,
    e: f64,
    standard: &'static str,
    /// Names of the form with the metal below, and of the one with it on top.
    names: [&'static [&'static str]; 2],
    sides: &'static [Slug],
    /// Length along the leads, body width, span.
    body: [Dim; 3],
    /// Height, standoff.
    high: [Dim; 2],
    /// Lead width and thickness, foot.
    lead: [Dim; 3],
    /// The metal, across the package and along it.
    slug: [Dim; 2],
    /// The ends of a slug that reaches those of the body.
    ends: Option<Ends>,
}

/// The ends of a slug: their width, the depth of the notches in the body that show them, the
/// thickness of the slug, and the cut of the body's corner at pin 1.
#[derive(Clone, Copy)]
struct Ends {
    width: Dim,
    notch: Dim,
    thick: Dim,
    corner: f64,
}

pub(super) fn all() -> Vec<Outline> {
    let power_so = |pins, e, b, names| Sop {
        variation: "",
        kind: "HSOP",
        pins,
        e,
        standard: "JEDEC MO-166",
        names,
        sides: &[Slug::Down, Slug::Up],
        body: [tol(15.90, 0.10), tol(11.00, 0.10), n(13.90, 14.20, 14.50)],
        high: [r(3.10, 3.60), r(0.10, 0.30)],
        lead: [b, r(0.23, 0.32), r(0.80, 1.10)],
        slug: [tol(6.00, 0.20), tol(9.60, 0.20)],
        ends: Some(Ends {
            width: max(2.90),
            notch: max(1.10),
            thick: n(0.80, 0.90, 1.00),
            corner: 1.0,
        }),
    };
    let power_sso = |pins, e, b, names| Sop {
        variation: "",
        kind: "PowerSSO",
        pins,
        e,
        standard: "Common use (typical)",
        names,
        sides: &[Slug::Down, Slug::Up],
        body: [tol(10.30, 0.20), tol(7.50, 0.10), tol(10.30, 0.20)],
        high: [r(2.15, 2.47), r(0.00, 0.10)],
        lead: [b, r(0.23, 0.32), r(0.60, 1.00)],
        slug: [tol(4.40, 0.30), tol(6.80, 0.30)],
        ends: None,
    };
    let all = [
        power_so(
            20,
            1.27,
            r(0.40, 0.53),
            [
                &[
                    "POWERSO-20",
                    "PSOP-20",
                    "HSOP-20-1EP_11.0X15.9MM_P1.27MM_SLUGDOWN",
                ],
                &["POWERSO-20-UP", "HSOP-20-1EP_11.0X15.9MM_P1.27MM_SLUGUP"],
            ],
        ),
        Sop {
            sides: &[Slug::Down],
            ..power_so(24, 1.00, r(0.40, 0.53), [&["POWERSO-24"], &[]])
        },
        Sop {
            sides: &[Slug::Down],
            ..power_so(44, 0.65, r(0.25, 0.38), [&["POWERSO-44"], &[]])
        },
        power_so(
            30,
            0.80,
            r(0.35, 0.48),
            [&["POWERSO-30"], &["POWERSO-30-UP"]],
        ),
        power_so(
            36,
            0.65,
            r(0.25, 0.38),
            [
                &[
                    "POWERSO-36",
                    "PSOP-36",
                    "HSOP-36-1EP_11.0X15.9MM_P0.65MM_SLUGDOWN",
                ],
                &["POWERSO-36-UP", "HSOP-36-1EP_11.0X15.9MM_P0.65MM_SLUGUP"],
            ],
        ),
        Sop {
            kind: "HSSOP",
            sides: &[Slug::Up],
            standard: "Common use (typical)",
            slug: [tol(5.85, 0.20), tol(12.65, 0.20)],
            ends: None,
            ..power_so(
                36,
                0.65,
                r(0.22, 0.38),
                [&[], &["HSSOP-36_11X15.9MM_P0.65MM_TOPEP5.85X12.65MM"]],
            )
        },
        power_sso(
            24,
            0.80,
            r(0.33, 0.51),
            [&["PSSO-24", "HSSOP-24"], &["POWERSSO-24-UP"]],
        ),
        power_sso(36, 0.50, r(0.18, 0.36), [&["PSSO-36"], &["POWERSSO-36-UP"]]),
        Sop {
            variation: "",
            kind: "HTSSOP",
            pins: 32,
            e: 0.65,
            standard: "Common use (typical)",
            names: [&[], &["HTSSOP-32_6.1X11MM_P0.65MM_TOPEP3.71X3.81MM"]],
            sides: &[Slug::Up],
            body: [tol(11.00, 0.10), tol(6.10, 0.10), tol(8.10, 0.20)],
            high: [r(1.00, 1.20), r(0.05, 0.15)],
            lead: [r(0.19, 0.30), r(0.09, 0.20), r(0.50, 0.75)],
            slug: [tol(3.71, 0.35), tol(3.81, 0.35)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HTSSOP",
            pins: 44,
            e: 0.635,
            standard: "Common use (typical)",
            names: [&[], &["HTSSOP-44_6.1X14MM_P0.635MM_TOPEP4.14X7.01MM"]],
            sides: &[Slug::Up],
            body: [tol(14.00, 0.10), tol(6.10, 0.10), tol(8.10, 0.20)],
            high: [r(1.00, 1.20), r(0.05, 0.15)],
            lead: [r(0.17, 0.27), r(0.09, 0.20), r(0.50, 0.75)],
            slug: [r(3.85, 4.43), r(6.72, 7.30)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HSOP",
            pins: 8,
            e: 1.27,
            standard: "JEDEC MS-012-BA",
            names: [
                &[
                    "MS-012-BA",
                    "SO-8-EP",
                    "SOIC-8-EP",
                    "SOP-8-EP",
                    "PSOP-8",
                    "ESOP-8",
                ],
                &[],
            ],
            sides: &[Slug::Down],
            body: [tol(4.90, 0.10), tol(3.90, 0.10), tol(6.00, 0.20)],
            high: [r(1.35, 1.70), r(0.00, 0.15)],
            lead: [r(0.31, 0.51), r(0.17, 0.25), r(0.40, 1.27)],
            slug: [r(2.00, 2.41), r(2.60, 3.10)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HSOP",
            pins: 32,
            e: 0.65,
            standard: "Common use (typical)",
            names: [&["HSOP-32-1EP_7.5X11MM_P0.65MM"], &[]],
            sides: &[Slug::Down],
            body: [tol(11.00, 0.10), tol(7.50, 0.10), tol(10.30, 0.20)],
            high: [r(2.35, 2.65), r(0.00, 0.10)],
            lead: [r(0.22, 0.38), r(0.23, 0.32), r(0.40, 1.27)],
            slug: [tol(4.70, 0.20), tol(4.70, 0.20)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HSOP",
            pins: 54,
            e: 0.65,
            standard: "Common use (typical)",
            names: [&["HSOP-54-1EP_7.5X17.9MM_P0.65MM"], &[]],
            sides: &[Slug::Down],
            body: [tol(17.90, 0.10), tol(7.50, 0.10), tol(10.30, 0.20)],
            high: [r(2.35, 2.65), r(0.00, 0.10)],
            lead: [r(0.22, 0.38), r(0.23, 0.32), r(0.40, 1.27)],
            slug: [tol(4.60, 0.20), tol(4.60, 0.20)],
            ends: None,
        },
        // Power transistors cooled from the top.
        Sop {
            variation: "",
            kind: "HDSOP",
            pins: 10,
            e: 1.14,
            standard: "JEDEC MO-354",
            names: [&[], &["DDPAK-10", "PG-HDSOP-10-1", "MO-354-AA"]],
            sides: &[Slug::Up],
            body: [tol(6.50, 0.10), tol(15.40, 0.10), tol(20.96, 0.15)],
            high: [n(2.20, 2.30, 2.35), r(0.00, 0.15)],
            lead: [r(0.50, 0.70), n(0.46, 0.50, 0.58), r(1.20, 1.40)],
            slug: [tol(10.60, 0.10), tol(5.32, 0.10)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HDSOP",
            pins: 22,
            e: 1.14,
            standard: "JEDEC MO-354",
            names: [&[], &["QDPAK", "PG-HDSOP-22-1", "MO-354-AB"]],
            sides: &[Slug::Up],
            body: [tol(15.00, 0.10), tol(15.40, 0.10), tol(20.96, 0.15)],
            high: [n(2.20, 2.30, 2.35), r(0.00, 0.15)],
            lead: [r(0.50, 0.70), n(0.46, 0.50, 0.58), r(1.20, 1.40)],
            slug: [tol(9.33, 0.10), tol(13.20, 0.10)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HDSOP",
            pins: 16,
            e: 1.20,
            standard: "JEDEC MO-332",
            names: [&[], &["TOLT", "TOLT-16", "PG-HDSOP-16", "MO-332"]],
            sides: &[Slug::Up],
            body: [tol(9.90, 0.20), n(10.00, 10.10, 10.30), tol(15.00, 0.20)],
            high: [n(2.20, 2.30, 2.35), r(0.01, 0.16)],
            lead: [n(0.60, 0.70, 0.85), n(0.45, 0.50, 0.65), r(1.40, 1.60)],
            slug: [tol(5.67, 0.10), tol(9.46, 0.10)],
            ends: None,
        },
        Sop {
            variation: "AC",
            kind: "HDSOP",
            pins: 22,
            e: 1.14,
            standard: "JEDEC MO-354",
            names: [&[], &["MO-354-AC"]],
            sides: &[Slug::Up],
            body: [tol(15.00, 0.10), tol(15.40, 0.10), tol(20.96, 0.15)],
            high: [n(2.20, 2.30, 2.35), r(0.00, 0.15)],
            lead: [r(0.50, 0.70), n(0.46, 0.50, 0.58), r(1.20, 1.40)],
            slug: [tol(10.33, 0.10), tol(13.20, 0.10)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HDSOP",
            pins: 22,
            e: 1.14,
            standard: "JEDEC MO-354",
            names: [&["MO-354-BA"], &[]],
            sides: &[Slug::Down],
            body: [tol(15.00, 0.10), tol(15.40, 0.10), tol(20.96, 0.15)],
            high: [n(2.20, 2.30, 2.35), r(0.00, 0.15)],
            lead: [r(0.50, 0.70), n(0.46, 0.50, 0.58), r(1.20, 1.40)],
            slug: [tol(10.33, 0.10), tol(13.20, 0.10)],
            ends: None,
        },
        Sop {
            variation: "",
            kind: "HSSOP",
            pins: 10,
            e: 1.00,
            standard: "JEDEC MO-351",
            names: [&[], &["MO-351"]],
            sides: &[Slug::Up],
            body: [tol(5.15, 0.10), tol(5.48, 0.10), tol(7.68, 0.20)],
            high: [tol(1.35, 0.05), r(0.00, 0.06)],
            lead: [r(0.40, 0.46), r(0.25, 0.27), tol(0.65, 0.10)],
            slug: [tol(3.86, 0.10), tol(4.55, 0.10)],
            ends: None,
        },
    ];
    all.iter().flat_map(Sop::outlines).collect()
}

impl Sop {
    fn outlines(&self) -> impl Iterator<Item = Outline> {
        self.sides.iter().map(|side| self.outline(*side))
    }

    fn outline(&self, side: Slug) -> Outline {
        let mut id = format!("{}-{}", self.kind, self.pins);
        if !self.variation.is_empty() {
            id = format!("{id}-{}", self.variation);
        }
        let ([d, e1, e], [across, along]) = (self.body, self.slug);
        let (words, names, metal) = match side {
            Slug::Down => (
                "metal below",
                self.names[0],
                [("E2", across), ("D2", along)],
            ),
            Slug::Up => (
                "metal on top",
                self.names[1],
                [("E3", across), ("D3", along)],
            ),
        };
        let mut rows = vec![
            ("A", self.high[0]),
            ("A1", self.high[1]),
            ("b", self.lead[0]),
            ("c", self.lead[1]),
            ("D", d),
            ("E", e),
            ("E1", e1),
            ("e", bsc(self.e)),
            ("L", self.lead[2]),
        ];
        rows.extend(metal);
        if let Some(ends) = self.ends {
            rows.extend([("E4", ends.width), ("D4", ends.notch), ("A4", ends.thick)]);
        }
        // The standards register the metal below only.
        let typical = side == Slug::Up || self.standard.contains("typical");
        let what = format!(
            "{id}, {} mm body, {} mm pitch, {words}",
            e1.nominal(),
            self.e
        );
        let id = match side {
            Slug::Down => id,
            Slug::Up => format!("{id}-UP"),
        };
        let mut made = outline(
            id,
            if typical {
                "Common use (typical)"
            } else {
                self.standard
            },
            what,
            Family::GullWingDual { pins: self.pins },
            rows,
        )
        .names(names)
        .classes(match self.kind {
            "PowerSSO" => &["POWERSSO", "PSSO"],
            "HSSOP" => &["HSSOP"],
            "HTSSOP" => &["HTSSOP"],
            "HDSOP" => &["HDSOP"],
            _ => &["HSOP", "PSOP", "POWERSO"],
        })
        .typical(if typical {
            &["*"]
        } else {
            &["D2", "E2", "D3", "E3"]
        });
        made.chamfer = self.ends.map(|e| e.corner);
        // The leads of thin bodies, and of those with a thick slug, leave at half the height, and
        // where the metal in the top is thick, in the upper half.
        let exit = match (self.kind, self.pins) {
            ("HDSOP", 16) => Some(0.56),
            ("HDSOP", _) => Some(0.53),
            ("HSSOP", 10) => Some(0.60),
            ("HTSSOP", _) => Some(THIN_EXIT),
            _ => self.ends.map(|_| THIN_EXIT),
        };
        match exit {
            Some(share) => made.lead_exit(share),
            None => made,
        }
    }
}
