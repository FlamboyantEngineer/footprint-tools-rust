//! What a page may cost, counted before the interpreter runs: that one cannot be stopped on its
//! way, and a file of a few kilobytes can ask for any amount of work.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use hayro_interpret::hayro_syntax::content::TypedIter;
use hayro_interpret::hayro_syntax::content::ops::TypedInstruction;
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, Object, ObjectIdentifier, Stream};
use hayro_interpret::hayro_syntax::page::{Page, Resources};

/// What one call may ask for, over all the pages it reads. The defaults are for a program on the
/// computer of the person who opens the file, and far above real documents: a manual of a thousand
/// pages draws some thousand forms, and has a few million characters. A server lowers them.
///
/// Whatever they are, one page may unpack to 64 MB, have 1 MB of text and state images of 268
/// million pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// Bytes of the pages' own contents.
    pub page_bytes: usize,
    /// Forms (pieces of drawing with a name) drawn, those inside others included. For a picture
    /// also the tiles, masks and glyphs that are drawings.
    pub forms: usize,
    /// Bytes of the drawn forms' contents, each counted as often as it is drawn.
    pub form_bytes: usize,
    /// Characters and points of coloured lines kept.
    pub items: usize,
    /// Colour values of the images drawn, by the size each one states, for a picture.
    pub samples: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            page_bytes: 1 << 29,
            forms: 100_000,
            form_bytes: 200_000_000,
            items: 20_000_000,
            samples: 1 << 30,
        }
    }
}

/// The most bytes that one page's own contents may unpack to. A page of a map has some million.
const MAX_PAGE_BYTES: usize = 1 << 26;
/// The most pixels one image may say it has, 16,384 by 16,384: the renderer makes room for the
/// stated size before it reads any data.
const MAX_IMAGE_PIXELS: u64 = 1 << 28;
/// A tile or a mask is drawn on a canvas of its own, which costs about as much as this many forms.
const CANVAS: usize = 20;
/// The interpreter does not go deeper into forms than this.
const MAX_DEPTH: usize = 50;

/// What a form contains.
struct Form<'a> {
    content: Cow<'a, [u8]>,
    /// Its own, when it has any.
    resources: Option<Resources<'a>>,
}

/// What the drawing instructions set for those behind them, as far as it costs work.
#[derive(Clone, Default)]
struct State<'a> {
    /// The tiles that fill and stroke.
    fill: Option<Stream<'a>>,
    stroke: Option<Stream<'a>>,
    /// The font, when its glyphs are drawings.
    font: Option<Dict<'a>>,
}

/// Counts what pages draw.
pub(super) struct Budget<'a> {
    left: Limits,
    /// Counts what only a picture needs as well.
    picture: bool,
    /// The forms of the page being counted.
    forms: HashMap<ObjectIdentifier, Option<Rc<Form<'a>>>>,
    /// The most that one glyph of a font costs with those tiles.
    glyphs: HashMap<[Option<ObjectIdentifier>; 3], Cost>,
}

/// Forms, bytes of their contents and colour values.
#[derive(Clone, Copy, Default)]
struct Cost {
    forms: usize,
    bytes: usize,
    samples: u64,
}

impl<'a> Budget<'a> {
    /// For reading words and lines.
    pub(super) fn new(limits: Limits) -> Self {
        Self {
            left: limits,
            picture: false,
            forms: HashMap::new(),
            glyphs: HashMap::new(),
        }
    }

    /// For drawing.
    pub(super) fn picture(limits: Limits) -> Self {
        Self {
            picture: true,
            ..Self::new(limits)
        }
    }

    /// Counts a page, with its annotations; `None` when it asks for more than is left.
    pub(super) fn page(&mut self, page: &Page<'a>) -> Option<()> {
        self.forms.clear();
        let bytes = page.page_stream().map_or(0, <[u8]>::len);
        if bytes > MAX_PAGE_BYTES {
            return None;
        }
        self.left.page_bytes = self.left.page_bytes.checked_sub(bytes)?;
        let resources = page.resources();
        if self.picture || !resources.x_objects.is_empty() {
            self.content(page.typed_operations(), resources, State::default(), 0)?;
        }
        if let Some(annotations) = page.raw().get::<Array<'a>>("Annots") {
            for a in annotations.filter_iter::<Dict<'a>>() {
                let normal = a
                    .get::<Dict<'a>>("AP")
                    .and_then(|ap| ap.get::<Object<'a>>("N"));
                match normal {
                    Some(Object::Stream(s)) => self.form(&s, resources, State::default(), 0)?,
                    // One of its states is drawn: count them all.
                    Some(Object::Dict(states)) => {
                        for key in states.keys() {
                            if let Some(s) = states.get::<Stream<'a>>(&key) {
                                self.form(&s, resources, State::default(), 0)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(())
    }

    /// Counts what a content stream draws.
    fn content(
        &mut self,
        mut ops: TypedIter<'_>,
        resources: &Resources<'a>,
        state: State<'a>,
        depth: usize,
    ) -> Option<()> {
        let mut picture = picture::Content::new(resources, state, depth);
        while let Some(op) = ops.next() {
            if let TypedInstruction::XObject(x) = &op
                && let Some(stream) = resources.x_objects.get::<Stream<'a>>(x.0)
            {
                if !is_image(&stream) {
                    self.form(&stream, resources, picture.state.clone(), depth + 1)?;
                } else if self.picture {
                    self.image(stream.dict())?;
                }
            }
            if self.picture {
                picture.count(&op, self)?;
            }
        }
        Some(())
    }

    /// Counts a form and what it draws. One without resources of its own uses `resources`.
    fn form(
        &mut self,
        stream: &Stream<'a>,
        resources: &Resources<'a>,
        state: State<'a>,
        depth: usize,
    ) -> Option<()> {
        if depth > MAX_DEPTH {
            return Some(());
        }
        let read = || {
            // An appearance may leave its kind out.
            if is_image(stream) {
                return None;
            }
            Some(Rc::new(Form {
                content: stream.decoded_data().ok()?,
                resources: stream
                    .dict()
                    .get::<Dict<'a>>("Resources")
                    .map(Resources::new),
            }))
        };
        let form = self.forms.entry(stream.obj_id()).or_insert_with(read);
        let Some(form) = form.clone() else {
            return Some(());
        };
        self.left.forms = self.left.forms.checked_sub(1)?;
        self.left.form_bytes = self.left.form_bytes.checked_sub(form.content.len())?;
        let resources = form.resources.as_ref().unwrap_or(resources);
        self.content(TypedIter::new(&form.content), resources, state, depth)
    }
}

fn is_image(stream: &Stream<'_>) -> bool {
    let kind = stream.dict().get::<Name<'_>>("Subtype");
    kind.is_some_and(|k| k.as_ref() == b"Image")
}

/// What drawing a page costs beside its forms: tiles that fill paths, glyphs that are drawings,
/// soft masks and images.
mod picture {
    use super::{
        Array, Budget, CANVAS, Cost, Dict, MAX_IMAGE_PIXELS, Name, Object, Resources, State,
        Stream, TypedInstruction,
    };

    /// Where the counting of a content stream is.
    pub(super) struct Content<'r, 'a> {
        resources: &'r Resources<'a>,
        pub(super) state: State<'a>,
        saved: Vec<State<'a>>,
        depth: usize,
    }

    impl<'r, 'a> Content<'r, 'a> {
        pub(super) fn new(resources: &'r Resources<'a>, state: State<'a>, depth: usize) -> Self {
            Self {
                resources,
                state,
                saved: Vec::new(),
                depth,
            }
        }

        /// The tile of a pattern's name; `None` for a shading.
        fn tile(&self, name: Option<&Name<'_>>) -> Option<Stream<'a>> {
            self.resources.patterns.get::<Stream<'a>>(name?)
        }

        pub(super) fn count(
            &mut self,
            op: &TypedInstruction<'_, '_>,
            budget: &mut Budget<'a>,
        ) -> Option<()> {
            use TypedInstruction as Op;
            match op {
                Op::SaveState(_) => self.saved.push(self.state.clone()),
                Op::RestoreState(_) => {
                    if let Some(state) = self.saved.pop() {
                        self.state = state;
                    }
                }
                Op::NonStrokeColorNamed(c) => self.state.fill = self.tile(c.1),
                Op::StrokeColorNamed(c) => self.state.stroke = self.tile(c.1),
                Op::NonStrokeColor(_)
                | Op::NonStrokeColorDeviceGray(_)
                | Op::NonStrokeColorDeviceRgb(_)
                | Op::NonStrokeColorCmyk(_) => self.state.fill = None,
                Op::StrokeColor(_)
                | Op::StrokeColorDeviceGray(_)
                | Op::StrokeColorDeviceRgb(_)
                | Op::StrokeColorCmyk(_) => self.state.stroke = None,
                Op::FillPathNonZero(_)
                | Op::FillPathNonZeroCompatibility(_)
                | Op::FillPathEvenOdd(_) => self.fill(budget)?,
                Op::StrokePath(_) | Op::CloseAndStrokePath(_) => self.stroke(budget)?,
                Op::FillAndStrokeNonZero(_)
                | Op::FillAndStrokeEvenOdd(_)
                | Op::CloseFillAndStrokeNonZero(_)
                | Op::CloseFillAndStrokeEvenOdd(_) => {
                    self.fill(budget)?;
                    self.stroke(budget)?;
                }
                Op::TextFont(font) => {
                    self.state.font = (self.resources.fonts.get::<Dict<'a>>(font.0))
                        .filter(|f| f.contains_key("CharProcs"));
                }
                Op::ShowText(s) => self.text(s.0.as_bytes().len(), budget)?,
                Op::NextLineAndShowText(s) => self.text(s.0.as_bytes().len(), budget)?,
                Op::ShowTextWithParameters(s) => self.text(s.2.as_bytes().len(), budget)?,
                Op::ShowTexts(texts) => {
                    let length = |o: Object<'_>| match o {
                        Object::String(s) => s.as_bytes().len(),
                        _ => 0,
                    };
                    self.text(texts.0.iter::<Object<'_>>().map(length).sum(), budget)?;
                }
                Op::SetGraphicsState(name) => {
                    let states = &self.resources.ext_g_states;
                    let mask = (states.get::<Dict<'a>>(name.0))
                        .and_then(|state| state.get::<Dict<'a>>("SMask"))
                        .and_then(|mask| mask.get::<Stream<'a>>("G"));
                    if let Some(mask) = mask {
                        budget.canvas()?;
                        budget.form(&mask, self.resources, State::default(), self.depth + 1)?;
                    }
                }
                Op::InlineImage(image) => budget.image(image.0.dict())?,
                _ => {}
            }
            Some(())
        }

        fn fill(&self, budget: &mut Budget<'a>) -> Option<()> {
            self.tiles(self.state.fill.as_ref(), budget)
        }

        fn stroke(&self, budget: &mut Budget<'a>) -> Option<()> {
            self.tiles(self.state.stroke.as_ref(), budget)
        }

        /// A tile larger than its step is drawn over itself.
        fn tiles(&self, tile: Option<&Stream<'a>>, budget: &mut Budget<'a>) -> Option<()> {
            let Some(tile) = tile else {
                return Some(());
            };
            budget.canvas()?;
            let dict = tile.dict();
            let bounds = dict.get::<[f64; 4]>("BBox")?;
            let copies = |k: usize, step: &str| {
                let step = dict.get::<f64>(step).unwrap_or_default().abs();
                ((bounds[k + 2] - bounds[k]).abs() / step).ceil().max(1.0)
            };
            let copies = copies(0, "XStep") * copies(1, "YStep");
            // A step of 0 draws nothing.
            if !copies.is_finite() {
                return Some(());
            }
            if copies > budget.left.forms as f64 {
                return None;
            }
            for _ in 0..copies as usize {
                budget.form(tile, self.resources, State::default(), self.depth + 1)?;
            }
            Some(())
        }

        /// Counts text of so many bytes, a glyph each in a font of drawings.
        fn text(&self, glyphs: usize, budget: &mut Budget<'a>) -> Option<()> {
            let Some(font) = &self.state.font else {
                self.fill(budget)?;
                return self.stroke(budget);
            };
            let one = self.glyph(font, budget)?;
            let left = &mut budget.left;
            left.forms = (left.forms).checked_sub(one.forms.checked_mul(glyphs)?)?;
            left.form_bytes = (left.form_bytes).checked_sub(one.bytes.checked_mul(glyphs)?)?;
            let samples = one.samples.checked_mul(glyphs as u64)?;
            left.samples = left.samples.checked_sub(samples)?;
            Some(())
        }

        /// The most that a glyph of the font costs. Finding it counts every glyph once.
        fn glyph(&self, font: &Dict<'a>, budget: &mut Budget<'a>) -> Option<Cost> {
            let id = |tile: &Option<Stream<'a>>| tile.as_ref().map(Stream::obj_id);
            let key = [font.obj_id(), id(&self.state.fill), id(&self.state.stroke)];
            // A font written into the resources has no number to know it by.
            if let Some(cost) = budget.glyphs.get(&key).filter(|_| key[0].is_some()) {
                return Some(*cost);
            }
            let own = font.get::<Dict<'a>>("Resources").map(Resources::new);
            let resources = own.as_ref().unwrap_or(self.resources);
            let state = State {
                font: None,
                ..self.state.clone()
            };
            let mut most = Cost::default();
            if let Some(glyphs) = font.get::<Dict<'a>>("CharProcs") {
                for name in glyphs.keys() {
                    let Some(glyph) = glyphs.get::<Stream<'a>>(&name) else {
                        continue;
                    };
                    let before = budget.left;
                    budget.form(&glyph, resources, state.clone(), self.depth + 1)?;
                    let after = budget.left;
                    most.forms = most.forms.max(before.forms - after.forms);
                    most.bytes = most.bytes.max(before.form_bytes - after.form_bytes);
                    most.samples = most.samples.max(before.samples - after.samples);
                }
            }
            budget.glyphs.insert(key, most);
            Some(most)
        }
    }

    impl Budget<'_> {
        fn canvas(&mut self) -> Option<()> {
            self.left.forms = self.left.forms.checked_sub(CANVAS)?;
            Some(())
        }

        /// Counts an image and its mask by their stated sizes.
        pub(super) fn image(&mut self, dict: &Dict<'_>) -> Option<()> {
            self.stated(dict)?;
            for key in ["SMask", "Mask"] {
                if let Some(mask) = dict.get::<Stream<'_>>(key) {
                    self.stated(mask.dict())?;
                }
            }
            Some(())
        }

        fn stated(&mut self, dict: &Dict<'_>) -> Option<()> {
            let side = |long: &str, short: &str| {
                dict.get::<i64>(long)
                    .or_else(|| dict.get::<i64>(short))
                    .map_or(0, i64::unsigned_abs)
            };
            let pixels = side("Width", "W").saturating_mul(side("Height", "H"));
            // `[/DeviceN [/Ink …] …]` has a value for every ink.
            let inks = (["ColorSpace", "CS"].iter())
                .find_map(|key| dict.get::<Array<'_>>(key))
                .and_then(|space| space.iter::<Object<'_>>().nth(1))
                .map_or(1, |second| match second {
                    Object::Array(names) => names.raw_iter().count().max(1) as u64,
                    _ => 1,
                });
            if pixels > MAX_IMAGE_PIXELS {
                return None;
            }
            self.left.samples = self.left.samples.checked_sub(pixels.saturating_mul(inks))?;
            Some(())
        }
    }
}
