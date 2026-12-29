//! Drawings with impossible scales and lines.

use footprint_tools::drawing;
use footprint_tools::table::{Page, Stroke, Word};

fn page(number: u32, lines: &[&str], strokes: Vec<Stroke>) -> Page {
    let mut p = Page {
        number,
        strokes,
        ..Page::default()
    };
    for (i, line) in lines.iter().enumerate() {
        let mut x = 60.0;
        for text in line.split(' ') {
            let width = 4.0 * text.len() as f64;
            p.words.push(Word {
                text: text.into(),
                x0: x,
                x1: x + width,
                y: 500.0 + 12.0 * i as f64,
                size: 7.0,
            });
            x += width + 4.0;
        }
    }
    p
}

fn blue(points: Vec<[f64; 2]>) -> Stroke {
    Stroke {
        points,
        color: [0, 0, 255],
        width: 0.6,
        dashed: false,
    }
}

fn square(x: f64, y: f64, s: f64) -> Vec<Stroke> {
    let c = [[x, y], [x + s, y], [x + s, y + s], [x, y + s], [x, y]];
    c.windows(2).map(|w| blue(w.to_vec())).collect()
}

fn read(scale: &str, extra: &[Stroke]) -> String {
    let with = |strokes: Vec<Stroke>| [strokes, extra.to_vec()].concat();
    let scale = format!("SCALE: {scale}");
    let pads = [square(200.0, 200.0, 20.0), square(260.0, 200.0, 20.0)].concat();
    let pages = [
        page(
            1,
            &["ABC0002A SON", "PACKAGE OUTLINE"],
            with(square(200.0, 200.0, 60.0)),
        ),
        page(
            2,
            &["ABC0002A SON", "LAND PATTERN EXAMPLE", &scale],
            with(pads),
        ),
    ];
    drawing::draft(&pages, "a.pdf")
        .expect_err("not a whole drawing")
        .to_string()
}

/// FP-PDF-4.1: such a scale is none, and nothing panics on it.
#[test]
fn an_impossible_scale_is_none() {
    for scale in [
        "0X", "0.0X", "nanX", "NANX", "infX", "-15X", "+15X", "1e-300X", "1e300X", "0.0001X",
        "5000X", "X", ".X",
    ] {
        let e = read(scale, &[]);
        assert!(e.contains("gives no scale"), "{scale}: {e}");
    }
    let e = read("15X", &[]);
    assert!(e.contains("bottom view"), "{e}");
}

#[test]
fn impossible_strokes_are_left_out() {
    let bad = [
        blue(Vec::new()),
        blue(vec![[1.0, 1.0]]),
        blue(vec![[f64::NAN, 1.0], [2.0, 2.0]]),
        blue(vec![[f64::INFINITY, 1.0], [2.0, 2.0]]),
        blue(vec![[-1e300, 1.0], [2.0, 2.0]]),
    ];
    assert_eq!(read("15X", &bad), read("15X", &[]));
}
