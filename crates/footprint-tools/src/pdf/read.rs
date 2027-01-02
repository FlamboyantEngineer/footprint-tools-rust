//! Characters, words and coloured lines of a page.

use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::kurbo::{BezPath, ParamCurve, PathSeg, Point, Vec2};
use hayro_interpret::{
    BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, Paint, SoftMask,
};

use crate::table::{Page, Stroke, Word};

/// A character on its line: `x` along the direction of reading and `y` across it, from the top of
/// the page for upright text.
#[derive(Debug, Clone)]
pub(super) struct Char {
    c: String,
    x: f64,
    /// Where its advance ends.
    end: f64,
    y: f64,
    size: f64,
    turn: Turn,
}

impl Char {
    /// Half way up the letter. The mark of a footnote is raised, but its middle is near the line's.
    fn middle(&self) -> f64 {
        self.y - 0.3 * self.size
    }
}

/// The direction of reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Upright,
    Up,
    Down,
    UpsideDown,
    Slanted,
}

/// How far off its direction text may lean, as a slope.
const LEAN: f64 = 0.1;
/// The smallest gap that separates words, as a part of the type size.
const GAP: f64 = 0.15;
/// The smallest gap that separates what stands side by side in a page's header.
const COLUMN: f64 = 1.5;
/// The most bytes of text on a page, some hundred times a full one.
const MAX_PAGE_TEXT: usize = 1_000_000;

impl Turn {
    /// The direction and its unit vector, for a vector along the text, y down.
    fn of(u: Vec2) -> (Self, Vec2) {
        if u.y.abs() <= LEAN {
            if u.x > 0.0 {
                (Self::Upright, Vec2::new(1.0, 0.0))
            } else {
                (Self::UpsideDown, Vec2::new(-1.0, 0.0))
            }
        } else if u.x.abs() <= LEAN {
            if u.y < 0.0 {
                (Self::Up, Vec2::new(0.0, -1.0))
            } else {
                (Self::Down, Vec2::new(0.0, 1.0))
            }
        } else {
            (Self::Slanted, u)
        }
    }
}

pub(super) struct Collector {
    /// In drawing order.
    pub(super) chars: Vec<Char>,
    pub(super) strokes: Vec<Stroke>,
    /// Characters and points it may still keep; `None` when it had to leave some out.
    pub(super) room: Option<usize>,
    /// Bytes of the characters.
    text: usize,
    /// Where the characters of the last text begin, when it was filled: an outline over them
    /// comes as the same text again.
    filled: Option<usize>,
}

impl Collector {
    pub(super) fn new(room: usize) -> Self {
        Self {
            chars: Vec::new(),
            strokes: Vec::new(),
            room: Some(room),
            text: 0,
            filled: None,
        }
    }

    /// Takes room for `n` more characters or points.
    fn take(&mut self, n: usize) -> bool {
        self.room = self.room.and_then(|room| room.checked_sub(n));
        self.room.is_some()
    }

    /// Takes room for a character, which a font can make a text of any length.
    fn take_char(&mut self, c: &str) -> bool {
        self.text += c.len();
        if self.text > MAX_PAGE_TEXT {
            self.room = None;
        }
        self.take(1)
    }

    /// The upright words and the coloured lines.
    pub(super) fn page(self, number: u32) -> Page {
        Page {
            number,
            words: words(&self.chars, Turn::Upright),
            strokes: self.strokes,
        }
    }

    /// The text line by line: the upright text, then what is turned.
    pub(super) fn rows(&self) -> String {
        let turns = [Turn::Upright, Turn::Up, Turn::Down, Turn::UpsideDown];
        let mut text = String::new();
        for turn in turns {
            let page = Page {
                words: words(&self.chars, turn),
                ..Page::default()
            };
            if text.is_empty() {
                text = page.text();
            } else if !page.words.is_empty() {
                text.push('\n');
                text.push_str(&page.text());
            }
        }
        text
    }

    /// The text in the order the file draws it.
    pub(super) fn drawn(&self) -> String {
        let mut out = String::new();
        let mut last: Option<&Char> = None;
        for ch in &self.chars {
            if let Some(p) = last {
                let size = ch.size.max(p.size);
                if ch.turn != p.turn
                    || (ch.middle() - p.middle()).abs() >= size / 2.0
                    || ch.x < p.x - size
                {
                    out.push('\n');
                } else if ch.x - p.end > GAP * size && !out.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
            }
            out.extend(ch.c.chars().filter(|c| !c.is_control()));
            last = Some(ch);
        }
        out
    }

    /// The upright text above `bottom`; what stands far apart on a line is on lines of its own.
    pub(super) fn header(self, bottom: f64) -> String {
        let mut page = self.page(1);
        page.words.retain(|w| w.y - 0.3 * w.size <= bottom);
        let mut out = String::new();
        for line in page.lines() {
            let mut last: Option<&Word> = None;
            for word in line {
                if let Some(p) = last {
                    let apart = word.x0 - p.x1 > COLUMN * word.size.max(p.size);
                    out.push(if apart { '\n' } else { ' ' });
                }
                out.push_str(&word.text);
                last = Some(word);
            }
            out.push('\n');
        }
        out
    }
}

/// How far an outline may stand from the text under it, in type sizes.
const SAME: f64 = 0.01;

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
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, mode: &DrawMode) {
        // Bold made of an outline over the filled text: each character is kept once.
        let mut under = match mode {
            DrawMode::Stroke(_) => self.filled,
            DrawMode::Fill(_) | DrawMode::FillAndStroke(..) | DrawMode::Invisible => None,
        };
        self.filled = matches!(mode, DrawMode::Fill(_)).then_some(self.chars.len());
        for glyph in run.glyphs() {
            let Some(u) = glyph.as_unicode() else {
                continue;
            };
            let c = match u {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            };
            let t = props.transform * glyph.transform();
            let [a, b, across_x, across_y, _, _] = t.as_coeffs();
            // Glyph space has 1000 units per em.
            let size = Vec2::new(across_x, across_y).hypot() * 1000.0;
            let along = Vec2::new(a, b);
            let scale = along.hypot();
            let origin = t * Point::ZERO;
            if !(size > 0.0
                && scale > 0.0
                && scale.is_finite()
                && size.is_finite()
                && origin.is_finite())
            {
                continue;
            }
            let width = match &**glyph {
                Glyph::Outline(g) => g.advance_width(),
                Glyph::Type3(g) => g.advance_width(),
            };
            // Some fonts leave their widths out.
            let width = width
                .filter(|w| *w > 0.0 && w.is_finite())
                .map_or_else(|| advance(&c) * size, |w| f64::from(w) * scale);
            let (turn, u) = Turn::of(along / scale);
            let x = origin.x * u.x + origin.y * u.y;
            let y = origin.y * u.x - origin.x * u.y;
            if let Some(k) = under {
                let near = |a: f64, b: f64| (a - b).abs() <= SAME * size;
                if (self.chars.get(k))
                    .is_some_and(|o| o.c == c && o.turn == turn && near(o.x, x) && near(o.y, y))
                {
                    under = Some(k + 1);
                    continue;
                }
                under = None;
            }
            if !self.take_char(&c) {
                return;
            }
            self.chars.push(Char {
                c,
                x,
                end: x + width,
                y,
                size,
                turn,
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

/// How much smaller the characters of an index or of a footnote's mark are.
const SMALLER: f64 = 0.85;
/// How many lines above an index its line is looked for: those of other columns can be between.
const LINES_ABOVE: usize = 8;

/// Whether `ch` stands right behind `before`, without a gap between them.
fn touches(before: &Char, ch: &Char) -> bool {
    ch.x - before.end <= GAP * before.size && ch.x - before.x >= -0.2 * before.size
}

/// Moves lowered indexes, as in `D2` with a small 2, from lines of their own to the characters they
/// stand behind. Every line is in the order of reading, and the lines go down the page.
fn join_indexes(lines: &mut [Vec<&Char>]) {
    for at in 1..lines.len() {
        let (above, rest) = lines.split_at_mut(at);
        let Some(line) = rest.first_mut() else {
            return;
        };
        let near = above.len().saturating_sub(LINES_ABOVE);
        let above = above.get_mut(near..).unwrap_or_default();
        // Where the last character went, which the next one of an index follows.
        let mut last: Option<(&Char, usize)> = None;
        let mut moved: Vec<(usize, &Char)> = Vec::new();
        line.retain(|ch| {
            let with_last = last.filter(|(l, _)| touches(l, ch)).map(|(_, k)| k);
            let place = with_last.or_else(|| {
                (0..above.len()).rev().find(|&k| {
                    let behind = above[k].partition_point(|p| p.x < ch.x);
                    behind.checked_sub(1).is_some_and(|b| {
                        let p = above[k][b];
                        ch.size <= SMALLER * p.size
                            && ch.y > p.y
                            && (ch.middle() - p.middle()).abs() < p.size / 2.0
                            && !p.c.trim().is_empty()
                            && touches(p, ch)
                    })
                })
            });
            let place = place.filter(|_| !ch.c.trim().is_empty());
            last = place.map(|k| (*ch, k));
            moved.extend(last.map(|(ch, k)| (k, ch)));
            place.is_none()
        });
        let mut changed = [false; LINES_ABOVE];
        for (k, ch) in moved {
            above[k].push(ch);
            changed[k] = true;
        }
        for (line, changed) in above.iter_mut().zip(changed) {
            if changed {
                line.sort_by(|a, b| a.x.total_cmp(&b.x));
            }
        }
    }
}

/// Whether `ch` is the raised mark of a footnote behind the digit `before`, and not another digit.
fn is_mark(before: &Char, ch: &Char) -> bool {
    let is_digit = |c: &Char| c.c.chars().all(|c| c.is_ascii_digit());
    is_digit(before)
        && is_digit(ch)
        && ch.size <= SMALLER * before.size
        && before.y - ch.y > 0.05 * before.size
}

/// The words of the text that runs in one direction.
fn words(chars: &[Char], turn: Turn) -> Vec<Word> {
    let mut chars: Vec<&Char> = chars.iter().filter(|c| c.turn == turn).collect();
    chars.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Vec<&Char>> = Vec::new();
    for ch in chars {
        match lines.last_mut() {
            Some(line) if (line[0].y - ch.y).abs() <= 0.3 * line[0].size.min(ch.size) => {
                line.push(ch);
            }
            _ => lines.push(vec![ch]),
        }
    }
    for line in &mut lines {
        line.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    join_indexes(&mut lines);
    let mut out = Vec::new();
    for line in lines {
        let mut current: Option<Word> = None;
        let mut last: Option<&Char> = None;
        for ch in line {
            let space = ch.c.trim().is_empty();
            let joins = last.is_some_and(|p| touches(p, ch) && !is_mark(p, ch));
            if (space || !joins)
                && let Some(w) = current.take()
            {
                out.push(w);
            }
            if !space {
                match &mut current {
                    Some(w) => {
                        w.text.push_str(&ch.c);
                        w.x1 = ch.end;
                    }
                    None => {
                        current = Some(Word {
                            text: ch.c.clone(),
                            x0: ch.x,
                            x1: ch.end,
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
