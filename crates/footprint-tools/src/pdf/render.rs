//! Pictures of pages.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use super::budget::{Budget, LIMITS, Limits};
use super::{Document, PdfError};

/// The longest side of a page's picture, pixels.
pub const MAX_SIDE: u32 = 4096;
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
    /// side, up to [`MAX_SIDE`].
    ///
    /// # Errors
    /// [`PdfError::NoPage`], [`PdfError::View`] for a region or a size that cannot be drawn, and
    /// [`PdfError::TooMuch`] when the page draws more than any document would, or has an image that
    /// says it is larger than memory allows.
    pub fn render(
        &self,
        page: usize,
        region: [f64; 4],
        longest_side: u32,
    ) -> Result<Picture, PdfError> {
        self.render_within(page, region, longest_side, LIMITS)
    }

    pub(super) fn render_within(
        &self,
        page: usize,
        region: [f64; 4],
        longest_side: u32,
        limits: Limits,
    ) -> Result<Picture, PdfError> {
        let sheet = self.page(page)?;
        let [x, y, w, h] = region;
        let inside = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 1.0 && y + h <= 1.0;
        if !inside || !(1..=MAX_SIDE).contains(&longest_side) {
            return Err(PdfError::View(format!(
                "a region is [left, top, width, height] within 0 to 1, and a page at most \
                 {MAX_SIDE} pixels long"
            )));
        }
        let (across, down) = sheet.render_dimensions();
        let (short, long) = (across.min(down), across.max(down));
        if !(short >= 1.0 && long.is_finite() && long <= MAX_ASPECT * short) {
            return Err(PdfError::View(format!(
                "page {page} of {across} x {down} points cannot be drawn"
            )));
        }
        (Budget::picture(limits).page(sheet)).ok_or(PdfError::TooMuch { page })?;
        let scale = longest_side as f32 / long;
        let whole = hayro::render(
            sheet,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let size = [whole.width(), whole.height()].map(usize::from);
        let span = |from: f64, length: f64, size: usize| {
            let first = (from * size as f64).floor() as usize;
            first..(((from + length) * size as f64).ceil() as usize).min(size)
        };
        let (columns, rows) = (span(x, w, size[0]), span(y, h, size[1]));
        if columns.is_empty() || rows.is_empty() {
            return Err(PdfError::View("the region holds no pixel".to_owned()));
        }
        let (width, height) = (columns.len() as u32, rows.len() as u32);
        let pixels = whole.data_as_u8_slice();
        let rgba = rows
            .flat_map(|row| {
                let start = row * size[0];
                &pixels[(start + columns.start) * 4..(start + columns.end) * 4]
            })
            .copied()
            .collect();
        Ok(Picture {
            width,
            height,
            rgba,
        })
    }
}
