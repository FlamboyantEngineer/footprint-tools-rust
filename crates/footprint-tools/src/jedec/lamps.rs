//! LEDs: lamps through the board, and housings on it.

use super::{Names, Outline, bsc, n, outline, tol};
use crate::dim::Dim;
use crate::spec::{Family, Form};

pub(super) fn all() -> Vec<Outline> {
    let mut out = through_the_board();
    out.extend(on_the_board());
    out
}

/// Lamps with a round or a rectangular lens.
fn through_the_board() -> Vec<Outline> {
    let lamp = |id: &'static str, what: &str, round: bool, pins, rows: Vec<(&'static str, Dim)>| {
        let mut all = vec![
            ("A1", bsc(1.5)),
            ("b", n(0.40, 0.50, 0.65)),
            ("b1", tol(0.70, 0.05)),
            ("c", n(0.40, 0.50, 0.65)),
            ("e", bsc(2.54)),
        ];
        all.extend(rows);
        let prefix = if round { "LEDRD" } else { "LEDRR" }.into();
        let family = Family::Radial { prefix, pins };
        outline(id, "Common use (typical)", what, family, all).typical(&["*"])
    };
    // Lens and flange diameters, and the height above the leads' shoulders.
    let domed = |d: f64, flange: f64, high: f64| {
        let low = if d < 6.0 { 1.0 } else { 2.0 };
        vec![
            ("A", tol(high + 1.5, 0.30)),
            ("A2", tol(low, 0.10)),
            ("D", tol(d, 0.20)),
            ("D1", tol(flange, 0.20)),
        ]
    };
    let block = |d: f64, x: f64, y: f64, low: f64, high: f64| {
        vec![
            ("A", tol(high + 1.5, 0.30)),
            ("A2", tol(low, 0.20)),
            ("D", tol(d, 0.20)),
            ("L", tol(x, 0.20)),
            ("W", tol(y, 0.20)),
        ]
    };
    let boxed = |x: f64, y: f64, high: f64| {
        vec![
            ("A", tol(high + 1.5, 0.30)),
            ("L", tol(x, 0.20)),
            ("W", tol(y, 0.20)),
        ]
    };
    // Four flat leads in a square under a block, which stops hold off the board.
    let square = |id: &'static str, d: f64, high: f64| {
        let mut o = lamp(
            id,
            "Lamp for much light, four leads in a square",
            true,
            4,
            vec![
                ("A", tol(high + 1.9, 0.30)),
                ("A2", tol(2.50, 0.30)),
                ("D", tol(d, 0.20)),
                ("e1", tol(5.08, 0.20)),
                ("L", tol(7.62, 0.30)),
                ("W", tol(7.62, 0.30)),
            ],
        );
        for (symbol, v) in &mut o.rows {
            match *symbol {
                "A1" => *v = tol(1.90, 0.20),
                "b" => *v = tol(0.76, 0.10),
                "b1" => *v = tol(1.55, 0.20),
                "c" => *v = tol(0.40, 0.10),
                "e" => *v = tol(5.08, 0.20),
                _ => {}
            }
        }
        o.numbers = vec!["1", "2", "3", "4"];
        o
    };
    vec![
        lamp(
            "LED-1.8MM",
            "Round lamp, 1.8 mm, on a block",
            true,
            2,
            block(1.8, 3.3, 2.4, 1.6, 3.4),
        )
        .names(&["LED_D1.8MM", "LED_D1.8MM_W3.3MM_H2.4MM", "T-3/4"]),
        lamp(
            "LED-2MM-TOWER",
            "Tower lamp, 2 mm, flat on top",
            true,
            2,
            block(2.0, 4.0, 2.8, 1.6, 5.0),
        )
        .names(&["LED_D2.0MM_W4.0MM_H2.8MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp("LED-3MM", "Round lamp, 3 mm", true, 2, domed(3.0, 3.8, 5.3))
            .names(&["LED_D3.0MM", "T-1"]),
        lamp(
            "LED-3MM-FLAT",
            "Round lamp, 3 mm, flat on top",
            true,
            2,
            domed(3.0, 3.8, 4.8),
        )
        .names(&["LED_D3.0MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp(
            "LED-3MM-3",
            "Round lamp of two colors, 3 mm, three leads",
            true,
            3,
            domed(3.0, 3.8, 5.3),
        )
        .names(&["LED_D3.0MM-3"]),
        lamp("LED-5MM", "Round lamp, 5 mm", true, 2, domed(5.0, 5.9, 8.6))
            .names(&["LED_D5.0MM", "T-1-3/4"]),
        lamp(
            "LED-5MM-FLAT",
            "Round lamp, 5 mm, flat on top",
            true,
            2,
            domed(5.0, 5.9, 7.0),
        )
        .names(&["LED_D5.0MM_FLATTOP"])
        .form(Form::FlatTop),
        lamp(
            "LED-5MM-3",
            "Round lamp of two colors, 5 mm, three leads",
            true,
            3,
            domed(5.0, 5.9, 8.6),
        )
        .names(&["LED_D5.0MM-3"]),
        lamp(
            "LED-5MM-4",
            "Round lamp of three colors, 5 mm, four leads",
            true,
            4,
            domed(5.0, 5.9, 8.6),
        )
        .names(&["LED_D5.0MM-4_RGB_WIDE_PINS", "LED_D5.0MM-4_RGB"]),
        lamp(
            "LED-8MM",
            "Round lamp, 8 mm",
            true,
            2,
            domed(8.0, 9.0, 11.0),
        )
        .names(&["LED_D8.0MM"]),
        lamp(
            "LED-10MM",
            "Round lamp, 10 mm",
            true,
            2,
            domed(10.0, 11.0, 13.5),
        )
        .names(&["LED_D10.0MM"]),
        lamp(
            "LED-RECT-5X2",
            "Rectangular lamp, 5 x 2 mm",
            false,
            2,
            boxed(5.0, 2.0, 7.1),
        )
        .names(&["LED_RECTANGULAR_W5.0MM_H2.0MM"]),
        lamp(
            "LED-SIDE-4.5X1.6",
            "Side-viewing lamp, 4.5 x 1.6 mm",
            false,
            2,
            boxed(4.5, 1.6, 5.7),
        )
        .names(&["LED_SIDEEMITTER_RECTANGULAR_W4.5MM_H1.6MM"])
        .form(Form::SideView),
        square("LED-SUPERFLUX-3MM", 3.0, 4.4),
        square("LED-SUPERFLUX-5MM", 5.0, 4.8),
    ]
}

/// One LED on the board.
struct Surface {
    id: &'static str,
    what: &'static str,
    names: Names,
    /// Flat leads, instead of ones bent under the body.
    flat: bool,
    pins: usize,
    e: f64,
    /// Span, body across the leads and along them, height.
    size: [f64; 4],
    /// Lead width and foot, and the foot of the first side if it is another.
    lead: [f64; 2],
    first: Option<f64>,
    opening: Opening,
    /// The corner that is cut.
    corner: u8,
}

#[derive(Clone, Copy)]
enum Opening {
    Round(f64),
    Rect(f64, f64),
}

/// LEDs in white housings on the board.
fn on_the_board() -> Vec<Outline> {
    use Opening::{Rect, Round};
    let plcc = |id, what, names, pins, e, size, lead, opening| Surface {
        id,
        what,
        names,
        flat: false,
        pins,
        e,
        size,
        lead,
        first: None,
        opening,
        corner: 1,
    };
    let flat = |id, what, names, pins, e, size, lead, first, opening| Surface {
        id,
        what,
        names,
        flat: true,
        pins,
        e,
        size,
        lead,
        first,
        opening,
        corner: 1,
    };
    let mut intelligent = plcc(
        "LED-5050-4",
        "5 x 5 mm with a driver, as the WS2812B, 3.2 mm between its leads",
        &[
            "WS2812B",
            "SK6812",
            "LED_WS2812B_PLCC4_5.0X5.0MM_P3.2MM",
            "LED_SK6812_PLCC4_5.0X5.0MM_P3.2MM",
        ],
        4,
        3.20,
        [5.40, 5.00, 5.00, 1.60],
        [0.90, 0.90],
        Round(4.00),
    );
    intelligent.corner = 3;
    let mut mini = plcc(
        "LED-3535-4",
        "3.5 x 3.5 mm with a driver, 1.75 mm between its leads",
        &[
            "WS2812B-MINI",
            "SK6812MINI",
            "LED_SK6812MINI_PLCC4_3.5X3.5MM_P1.75MM",
            "LED_WS2812B-MINI_PLCC4_3.5X3.5MM",
        ],
        4,
        1.75,
        [3.90, 3.50, 3.50, 1.90],
        [0.85, 0.60],
        Round(2.80),
    );
    mini.corner = 3;
    [
        plcc(
            "LED-3528-2",
            "PLCC-2, 3.2 x 2.8 mm",
            &[
                "LED-PLCC-2",
                "PLCC-2-LED",
                "LED_PLCC-2",
                "TOPLED",
                "LED_EVERLIGHT-SMD3528_3.5X2.8MM_67-21ST",
                "LED_FOSHAN-NTD3528_3.5X2.8MM",
            ],
            2,
            2.80,
            [3.50, 3.10, 2.80, 1.80],
            [2.20, 0.80],
            Round(2.40),
        ),
        plcc(
            "LED-3528-4",
            "PLCC-4 of several colors, 3.2 x 2.8 mm",
            &[
                "LED-PLCC-4",
                "LED_RGB_WUERTH-PLCC4_3.2X2.8MM_150141M173100",
                "LED_CREE-PLCC4_3.2X2.8MM_CCW",
                "LED_AVAGO_PLCC4_3.2X2.8MM_CW",
            ],
            4,
            1.40,
            [3.50, 3.20, 2.80, 1.90],
            [0.80, 0.80],
            Round(2.40),
        ),
        plcc(
            "LED-3528-6",
            "PLCC-6 of three colors, 3.4 x 2.8 mm",
            &["LED-PLCC-6", "LED_RGB_PLCC-6", "LED_AVAGO_PLCC6_3X2.8MM"],
            6,
            0.90,
            [3.50, 3.20, 2.80, 1.80],
            [0.50, 0.80],
            Round(2.40),
        ),
        plcc(
            "LED-5050-6",
            "PLCC-6 of three colors, 5 x 5 mm",
            &[
                "LED_RGB_5050-6",
                "LED_WS2812_PLCC6_5.0X5.0MM_P1.6MM",
                "LED-5050",
            ],
            6,
            1.70,
            [5.40, 5.00, 5.00, 1.50],
            [1.00, 0.90],
            Round(4.00),
        ),
        intelligent,
        mini,
        flat(
            "LED-2020-4",
            "2 x 2 mm of three colors",
            &[
                "WS2812B-2020",
                "LED-APA102-2020",
                "LED_WS2812B-2020_PLCC4_2.0X2.0MM",
                "LED_CREE-PLCC4_2X2MM_CW",
            ],
            4,
            1.10,
            [2.20, 2.00, 2.00, 0.84],
            [0.70, 0.50],
            None,
            Rect(1.70, 1.70),
        ),
        flat(
            "LED-2835",
            "2.8 x 3.5 mm for lighting",
            &["LED_PLCC_2835", "SMD2835"],
            2,
            2.80,
            [3.70, 3.50, 2.80, 0.80],
            [2.10, 0.95],
            Some(1.95),
            Rect(2.90, 2.20),
        ),
        flat(
            "LED-3014",
            "3 x 1.4 mm for lighting",
            &["SMD3014"],
            2,
            1.40,
            [3.10, 3.00, 1.40, 0.80],
            [1.00, 0.50],
            Some(1.50),
            Rect(2.50, 1.00),
        ),
        flat(
            "LED-3030",
            "3 x 3 mm for lighting",
            &["SMD3030", "LED_LUMINUS_MP-3030-1100_3.0X3.0MM"],
            2,
            3.00,
            [3.00, 3.00, 3.00, 0.65],
            [2.40, 0.60],
            Some(1.60),
            Rect(2.50, 2.50),
        ),
        flat(
            "LED-5730",
            "5.7 x 3 mm for lighting",
            &["LED-5630", "SMD5730", "SMD5630", "LED_YUJI_5730"],
            2,
            3.00,
            [5.70, 5.00, 3.00, 0.90],
            [2.20, 0.90],
            None,
            Rect(4.00, 2.40),
        ),
    ]
    .iter()
    .map(Surface::outline)
    .collect()
}

impl Surface {
    fn outline(&self) -> Outline {
        let [e, e1, d, a] = self.size;
        let [b, l] = self.lead;
        let mut rows = vec![
            ("A", tol(a, 0.10)),
            ("A1", n(0.0, 0.02, 0.05)),
            ("b", tol(b, 0.10)),
            ("c", n(0.10, 0.13, 0.20)),
            ("D", tol(d, 0.15)),
            ("E", tol(e, 0.15)),
            ("E1", tol(e1, 0.15)),
            ("e", bsc(self.e)),
            ("L", tol(l, 0.15)),
        ];
        rows.extend(self.first.map(|v| ("L1", tol(v, 0.15))));
        match self.opening {
            Opening::Round(across) => rows.push(("D1", tol(across, 0.10))),
            Opening::Rect(across, along) => {
                rows.extend([("E3", tol(across, 0.10)), ("D3", tol(along, 0.10))]);
            }
        }
        let family = Family::SmallOutline {
            prefix: if self.flat { "LEDSOFL" } else { "LEDSOL" }.into(),
            pins: self.pins,
        };
        let what = format!("LED on the board, {}", self.what);
        let mut o = outline(self.id, "Common use (typical)", what, family, rows)
            .names(self.names)
            .typical(&["*"]);
        o.cut_corner = (self.corner != 1).then_some(self.corner);
        o
    }
}
