//! Pictures of pages.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_interpret::util::TransformExt as _;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings};

use super::budget::Budget;
use super::{Document, PdfError, guarded};

/// The longest side of a picture, pixels.
pub const MAX_SIDE: u32 = 4096;
/// The longest side of the whole page that a part is drawn of, pixels.
pub const MAX_PAGE_SIDE: u32 = 65_536;
/// The longest side of a page as a multiple of the shortest: more is a broken file.
const MAX_ASPECT: f32 = 100.0;

/// A picture of a page or a part of it, on white.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Red, green, blue and alpha of every pixel, row by row from the top left; alpha is 255.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({} x {})", self.width, self.height)
    }
}

impl Document {
    /// Draws a page as it is shown, turned upright. `region` is the left, top, width and height of
    /// a part as fractions of the page, and `longest_side` the pixels of the whole page's longest
    /// side, up to [`MAX_PAGE_SIDE`]. The picture of the part has at most [`MAX_SIDE`] pixels on a
    /// side, and nothing else of the page is drawn: a small part of a large drawing can be as sharp
    /// as it has to be.
    ///
    /// # Errors
    /// [`PdfError::NoPage`], [`PdfError::View`] for a region or a size that cannot be drawn,
    /// [`PdfError::Damaged`], and [`PdfError::TooMuch`] when the page draws more than any document
    /// would, or has an image that says it is larger than memory allows.
    pub fn render(
        &self,
        page: usize,
        region: [f64; 4],
        longest_side: u32,
    ) -> Result<Picture, PdfError> {
        let sheet = self.page(page)?;
        let [x, y, w, h] = region;
        let inside = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 1.0 && y + h <= 1.0;
        if !inside || !(1..=MAX_PAGE_SIDE).contains(&longest_side) {
            return Err(PdfError::View(format!(
                "a region is [left, top, width, height] within 0 to 1, and a page at most \
                 {MAX_PAGE_SIDE} pixels long"
            )));
        }
        let (across, down) = sheet.render_dimensions();
        let (short, long) = (across.min(down), across.max(down));
        if !(short >= 1.0 && long.is_finite() && long <= MAX_ASPECT * short) {
            return Err(PdfError::View(format!(
                "page {page} of {across} x {down} points cannot be drawn"
            )));
        }
        let scale = longest_side as f32 / long;
        // The whole page in pixels, and the rows and columns of the part.
        let size = [across, down].map(|v| (v * scale) as usize);
        let span = |from: f64, length: f64, size: usize| {
            let first = (from * size as f64).floor() as usize;
            first..(((from + length) * size as f64).ceil() as usize).min(size)
        };
        let (columns, rows) = (span(x, w, size[0]), span(y, h, size[1]));
        if columns.is_empty() || rows.is_empty() {
            return Err(PdfError::View("the region holds no pixel".to_owned()));
        }
        let [Some(width), Some(height)] = [&columns, &rows].map(|r| {
            let length = u16::try_from(r.len()).ok();
            length.filter(|v| u32::from(*v) <= MAX_SIDE)
        }) else {
            return Err(PdfError::View(format!(
                "a picture of {} x {} pixels is longer than {MAX_SIDE}: ask for a smaller part or \
                 fewer pixels",
                columns.len(),
                rows.len()
            )));
        };
        let transform = Affine::translate((-(columns.start as f64), -(rows.start as f64)))
            * Affine::scale(f64::from(scale))
            * sheet.initial_transform(true).to_kurbo();
        let drawn = guarded(|| {
            (Budget::picture(self.limits).page(sheet)).ok_or(PdfError::TooMuch { page })?;
            #[cfg(test)]
            super::tests::panic_if_asked();
            let mut context = RenderContext::new(width, height);
            hayro::render_into(
                sheet,
                &RenderCache::new(),
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &mut context,
                transform,
            );
            context.flush();
            let mut picture = Pixmap::new(width, height);
            context.render_with(
                &mut picture,
                &mut Resources::default(),
                RasterizerSettings {
                    target_init: TargetInit::Clear(WHITE),
                    ..RasterizerSettings::default()
                },
            );
            Ok(picture)
        });
        let picture = drawn.unwrap_or(Err(PdfError::Damaged { page }))?;
        Ok(Picture {
            width: u32::from(width),
            height: u32::from(height),
            rgba: picture.data_as_u8_slice().to_vec(),
        })
    }
}
