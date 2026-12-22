//! Positioned words and coloured lines from PDF pages (feature `pdf`), for
//! [`crate::table::extract`] and [`crate::drawing::read`].
//!
//! Pages are interpreted with `hayro-interpret`; every glyph with a Unicode value becomes a
//! character at its origin, and characters on one baseline are joined into words where the
//! gap is no wider than the previous character's estimated advance. Rotated text is left out
//! (dimension tables are upright).

use std::collections::HashMap;
use std::rc::Rc;

use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::content::TypedIter;
use hayro_interpret::hayro_syntax::content::ops::TypedInstruction;
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, Object, ObjectIdentifier, Stream};
use hayro_interpret::hayro_syntax::page::{Page as PdfPage, Resources};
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

/// What one document may cost to read. A form (a piece of drawing with a name) can be drawn many
/// times, and can draw others, so a file of a few kilobytes can ask for any amount of work.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// Forms drawn, those inside others included.
    forms: usize,
    /// Bytes of the drawn forms' contents, each counted as often as it is drawn.
    form_bytes: usize,
    /// Characters and points of coloured lines kept.
    items: usize,
}

/// Far above real documents: a manual of a thousand pages draws some thousand forms, and has a few
/// million characters.
const LIMITS: Limits = Limits {
    forms: 100_000,
    form_bytes: 200_000_000,
    items: 20_000_000,
};

/// The interpreter does not go deeper into forms than this.
const MAX_DEPTH: usize = 50;

/// The content of a form.
struct Form<'a> {
    bytes: usize,
    /// The names it draws, in order.
    draws: Vec<Vec<u8>>,
    resources: Option<Resources<'a>>,
}

/// Counts what the pages of a document draw, before the interpreter draws it: that one cannot be
/// stopped on its way.
struct Budget<'a> {
    forms: HashMap<ObjectIdentifier, Option<Rc<Form<'a>>>>,
    left: Limits,
}

impl<'a> Budget<'a> {
    /// Counts a page, with its annotations; `None` when it asks for more than is left.
    fn page(&mut self, page: &PdfPage<'a>) -> Option<()> {
        let resources = page.resources();
        if resources.x_objects.keys().next().is_some() {
            let mut ops = page.typed_operations();
            while let Some(op) = ops.next() {
                if let TypedInstruction::XObject(x) = op {
                    self.named(x.0.as_ref(), resources, 0)?;
                }
            }
        }
        if let Some(annotations) = page.raw().get::<Array<'a>>("Annots") {
            for a in annotations.filter_iter::<Dict<'a>>() {
                let normal = a
                    .get::<Dict<'a>>("AP")
                    .and_then(|ap| ap.get::<Object<'a>>("N"));
                match normal {
                    Some(Object::Stream(s)) => self.form(&s, resources, 0)?,
                    // One of its states is drawn: count them all.
                    Some(Object::Dict(states)) => {
                        for key in states.keys() {
                            if let Some(s) = states.get::<Stream<'a>>(&key) {
                                self.form(&s, resources, 0)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(())
    }

    fn named(&mut self, name: &[u8], resources: &Resources<'a>, depth: usize) -> Option<()> {
        match resources.x_objects.get::<Stream<'a>>(name) {
            Some(stream) => self.form(&stream, resources, depth),
            None => Some(()),
        }
    }

    /// Counts a form and what it draws. One without resources of its own uses `resources`.
    fn form(&mut self, stream: &Stream<'a>, resources: &Resources<'a>, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return Some(());
        }
        let read = || {
            let dict = stream.dict();
            // Pictures are not drawn here. An appearance may leave its kind out.
            let kind = dict.get::<Name<'_>>("Subtype");
            if kind.is_some_and(|k| k.as_ref() == b"Image") {
                return None;
            }
            let content = stream.decoded_data().ok()?;
            let mut draws = Vec::new();
            let mut ops = TypedIter::new(content.as_ref());
            while let Some(op) = ops.next() {
                if let TypedInstruction::XObject(x) = op {
                    draws.push(x.0.as_ref().to_vec());
                }
            }
            Some(Rc::new(Form {
                bytes: content.len(),
                draws,
                resources: dict.get::<Dict<'a>>("Resources").map(Resources::new),
            }))
        };
        let form = self.forms.entry(stream.obj_id()).or_insert_with(read);
        let Some(form) = form.clone() else {
            return Some(());
        };
        self.left.forms = self.left.forms.checked_sub(1)?;
        self.left.form_bytes = self.left.form_bytes.checked_sub(form.bytes)?;
        let resources = form.resources.as_ref().unwrap_or(resources);
        for name in &form.draws {
            self.named(name, resources, depth + 1)?;
        }
        Some(())
    }
}

struct Collector {
    chars: Vec<Char>,
    strokes: Vec<Stroke>,
    /// Characters and points it may still keep; `None` when it had to leave some out.
    room: Option<usize>,
}

impl Collector {
    /// Takes room for `n` more characters or points.
    fn take(&mut self, n: usize) -> bool {
        self.room = self.room.and_then(|room| room.checked_sub(n));
        self.room.is_some()
    }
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
        if !self.take(path.segments().count()) {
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
            if !self.take(1) {
                return;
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
/// Fails when the bytes are not a PDF this reader can open (encrypted files included), or when its
/// pages draw far more than those of any datasheet: a small file can repeat a drawing without end.
pub fn pages(bytes: Vec<u8>) -> Result<Vec<Page>, crate::Error> {
    pages_within(bytes, LIMITS)
}

fn pages_within(bytes: Vec<u8>, limits: Limits) -> Result<Vec<Page>, crate::Error> {
    let pdf = Pdf::new(bytes).map_err(|e| crate::Error::Parse(format!("PDF: {e:?}")))?;
    let too_much = |page: usize| {
        crate::Error::Parse(format!("PDF: page {} draws too much to be read", page + 1))
    };
    let mut budget = Budget {
        forms: HashMap::new(),
        left: limits,
    };
    let mut room = limits.items;
    let cache = InterpreterCache::new();
    let mut out = Vec::new();
    for (i, page) in pdf.pages().iter().enumerate() {
        budget.page(page).ok_or_else(|| too_much(i))?;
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
            room: Some(room),
        };
        interpret_page(page, &mut context, &mut collector);
        room = collector.room.ok_or_else(|| too_much(i))?;
        out.push(Page {
            number: i as u32 + 1,
            words: words(collector.chars),
            strokes: collector.strokes,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// A document of one page that writes `ABC` and draws a red line, both in a form drawn twice at
    /// one place.
    fn small() -> Vec<u8> {
        let form = "1 0 0 RG 0 0 m 9 9 l S BT /F 10 Tf 20 20 Td (ABC) Tj ET";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R \
             /Resources << /XObject << /X 5 0 R >> /Font << /F 6 0 R >> >> >>"
                .to_owned(),
            "<< /Length 11 >>\nstream\n/X Do /X Do\nendstream".to_owned(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 600 800] /Length {} >>\nstream\n{form}\nendstream",
                form.len()
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ];
        let mut out = "%PDF-1.7\n".to_owned();
        let mut at = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            at.push(out.len());
            let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
        }
        let table = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
        for a in &at {
            let _ = writeln!(out, "{a:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            at.len() + 1
        );
        out.into_bytes()
    }

    #[test]
    fn every_limit_is_an_error() {
        let read = |limits| pages_within(small(), limits);
        let page = &read(LIMITS).unwrap()[0];
        assert_eq!(page.strokes.len(), 2);
        assert_eq!(page.words[0].text, "AABBCC");
        for limits in [
            Limits { forms: 1, ..LIMITS },
            Limits {
                form_bytes: 60,
                ..LIMITS
            },
            // Two lines and six characters.
            Limits { items: 7, ..LIMITS },
        ] {
            assert!(
                matches!(read(limits), Err(crate::Error::Parse(_))),
                "{limits:?}"
            );
        }
        let exact = Limits {
            forms: 2,
            form_bytes: 120,
            items: 8,
        };
        assert!(read(exact).is_ok());
    }
}
