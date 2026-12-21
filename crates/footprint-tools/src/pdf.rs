//! Positioned words and coloured lines from PDF pages (feature `pdf`), for
//! [`crate::table::extract`] and [`crate::drawing::read`].
//!
//! Pages are interpreted with `hayro-interpret`; every glyph with a Unicode value becomes a
//! character at its origin, and characters on one baseline are joined into words where the
//! gap is no wider than the previous character's estimated advance. Rotated text is left out
//! (dimension tables are upright).

use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{Affine, BezPath, ParamCurve, PathSeg, Point, Rect, Vec2};
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, Paint, SoftMask, interpret_page,
};

use crate::table::{Page, Stroke, Word};

/// A character at its origin, y from the top.
#[derive(Debug, Clone)]
struct Char {
    c: String,
    x: f64,
    y: f64,
    size: f64,
}

struct Collector {
    chars: Vec<Char>,
    strokes: Vec<Stroke>,
}

/// Straight pieces of a flattened curve.
const PIECES: usize = 8;

impl Device<'_> for Collector {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'_>, mode: &DrawMode) {
        let (DrawMode::Stroke(pen) | DrawMode::FillAndStroke(_, pen)) = mode else {
            return;
        };
        let Paint::Color(color) = &props.paint else {
            return;
        };
        let [r, g, b, _] = color.to_rgba().to_rgba8();
        // Black lines are dimensions and frames, by far the most of a drawing.
        if r.max(g).max(b) - r.min(g).min(b) < 60 {
            return;
        }
        let place = |p: Point| {
            let p = props.transform * p;
            [p.x, p.y]
        };
        let mut points: Vec<[f64; 2]> = Vec::new();
        let mut lines = Vec::new();
        for segment in path.segments() {
            let start = place(segment.eval(0.0));
            if points.last() != Some(&start) {
                lines.push(std::mem::replace(&mut points, vec![start]));
            }
            let pieces = if matches!(segment, PathSeg::Line(_)) {
                1
            } else {
                PIECES
            };
            points.extend((1..=pieces).map(|k| place(segment.eval(k as f64 / pieces as f64))));
        }
        lines.push(points);
        let scale = props.transform.determinant().abs().sqrt();
        self.strokes.extend(
            lines
                .into_iter()
                .filter(|l| l.len() > 1)
                .map(|points| Stroke {
                    points,
                    color: [r, g, b],
                    width: f64::from(pen.line_width) * scale,
                    dashed: !pen.dash_array.is_empty(),
                }),
        );
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'_>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let Some(u) = glyph.as_unicode() else {
                continue;
            };
            let t: Affine = props.transform * glyph.transform();
            let [a, b, c, d, _, _] = t.as_coeffs();
            // Glyph space has 1000 units per em.
            let size = Vec2::new(c, d).hypot() * 1000.0;
            let across = Vec2::new(a, b);
            if size <= 0.0 || b.abs() > 0.1 * across.hypot() || a <= 0.0 {
                continue;
            }
            let origin = t * Point::ZERO;
            self.chars.push(Char {
                c: match u {
                    BfString::Char(c) => c.to_string(),
                    BfString::String(s) => s,
                },
                x: origin.x,
                y: origin.y,
                size,
            });
        }
    }
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// An estimate of a character's advance, in ems (Helvetica-like widths).
fn advance(c: &str) -> f64 {
    match c.chars().next().unwrap_or(' ') {
        'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | 'I' | 'f' | 't' | '('
        | ')' => 0.3,
        'm' | 'w' | 'M' | 'W' => 0.9,
        c if c.is_ascii_uppercase() => 0.72,
        _ => 0.58,
    }
}

fn words(mut chars: Vec<Char>) -> Vec<Word> {
    chars.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Vec<Char>> = Vec::new();
    for ch in chars {
        match lines.last_mut() {
            Some(line) if (line[0].y - ch.y).abs() <= 0.3 * line[0].size.min(ch.size) => {
                line.push(ch);
            }
            _ => lines.push(vec![ch]),
        }
    }
    let mut out = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut current: Option<Word> = None;
        let mut last: Option<Char> = None;
        for ch in line {
            let space = ch.c.trim().is_empty();
            let joins = last.as_ref().is_some_and(|p| {
                let gap = ch.x - p.x;
                gap <= (advance(&p.c) + 0.15) * p.size && gap >= -0.2 * p.size
            });
            if (space || !joins)
                && let Some(w) = current.take()
            {
                out.push(w);
            }
            if !space {
                let end = ch.x + advance(&ch.c) * ch.size;
                match &mut current {
                    Some(w) => {
                        w.text.push_str(&ch.c);
                        w.x1 = end;
                    }
                    None => {
                        current = Some(Word {
                            text: ch.c.clone(),
                            x0: ch.x,
                            x1: end,
                            y: ch.y,
                            size: ch.size,
                        });
                    }
                }
            }
            last = (!space).then_some(ch);
        }
        if let Some(w) = current {
            out.push(w);
        }
    }
    out
}

/// The words of every page of a PDF.
///
/// # Errors
///
/// Fails when the bytes are not a PDF this reader can open (encrypted files included).
pub fn pages(bytes: Vec<u8>) -> Result<Vec<Page>, crate::Error> {
    let pdf = Pdf::new(bytes).map_err(|e| crate::Error::Parse(format!("PDF: {e:?}")))?;
    let cache = InterpreterCache::new();
    let mut out = Vec::new();
    for (i, page) in pdf.pages().iter().enumerate() {
        // The initial transform puts the page's top left at the origin, y down.
        let mut context = Context::new(
            Affine::new(page.initial_transform(true).as_coeffs()),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        let mut collector = Collector {
            chars: Vec::new(),
            strokes: Vec::new(),
        };
        interpret_page(page, &mut context, &mut collector);
        out.push(Page {
            number: i as u32 + 1,
            words: words(collector.chars),
            strokes: collector.strokes,
        });
    }
    Ok(out)
}
