//! A new part drawn with all its checks (feature `symbols`; `models` for a manufacturer's 3D model).
//!
//! [`draw`] makes the symbol, the footprint and the 3D model that a proposal describes and says
//! what to check: what the symbol and the generator note, pins without pads, and a model that fits
//! more than one way around.

#[cfg(not(feature = "models"))]
use std::marker::PhantomData;

use ecad_model::Diagnostic;
#[cfg(feature = "models")]
use ecad_model::board::ModelFormat;
use ecad_model::board::{Board, Model3d};
use ecad_model::schematic::SchSymbol;
use schematic_tools::pads::pad_map_for_numbers;

use crate::codes;
#[cfg(feature = "models")]
use crate::parts::{self, Part};
use crate::spec::SuppliedModel;
#[cfg(feature = "models")]
use crate::supplied::{LEFT_OUT, ModelFile};
use crate::symbol::{SymbolSpec, build};
use crate::{Error, Generated, Pick, Settings, Spec, ecad, generate_with, resistance};

const FITS_SEVERAL_WAYS: &str = "The analysis model fits more than one way around. Check pin 1 and set \
                                 analysis.rotation if needed.";
const NOTHING_INSIDE: &str =
    "This package has no generated internals. Supply analysis.file for a detailed model.";

/// The files that a [`Spec`] names, which the caller has read. [`Default`] for none.
#[derive(Default)]
pub struct Files<'a> {
    /// The manufacturer's 3D model, `footprint.model.file`. It keeps what is read from it here, for
    /// [`Drawn::model_parts`].
    #[cfg(feature = "models")]
    pub model: Option<&'a mut ModelFile>,
    /// The detailed 3D model for analysis, `footprint.analysis.file`.
    #[cfg(feature = "models")]
    pub analysis: Option<&'a mut ModelFile>,
    /// Nothing: without the feature `models` no file is read.
    #[cfg(not(feature = "models"))]
    pub none: PhantomData<&'a ()>,
}

/// A part as [`draw`] made it.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// The symbol at the origin, with its first unit; [`SchSymbol::units`] gives each of them.
    pub symbol: Option<SchSymbol>,
    /// The footprint and its nominal 3D model.
    pub footprint: Option<Generated>,
    /// The manufacturer's 3D model on the footprint, in place of the generated one.
    pub model: Option<Model3d>,
    /// The detailed 3D model for analysis, when the footprint asks for one: its file on the footprint,
    /// or the generated model with its inside.
    pub analysis: Option<Model3d>,
    /// What to check, a sentence each. The codes of the symbol and of its pads are in
    /// [`schematic_tools::codes`], the others in [`codes`].
    pub warnings: Vec<Diagnostic>,
}

/// Draws a part in a house style, at the nominal size, with the files that the footprint names.
///
/// With a model for analysis, what is inside the package is in that one alone. A resistor whose
/// footprint gives no `resistance` is marked with the value of the symbol, where that is one.
///
/// ```
/// use footprint_tools::{Settings, Spec, part, symbol::SymbolSpec};
///
/// let symbol: SymbolSpec = serde_json::from_str(
///     r#"{"name":"LM358","pins":[{"numbers":["9"],"name":"EP","kind":"passive"}]}"#,
/// )?;
/// let footprint = Spec::from_toml("jedec = 'MS-012-AA'")?;
/// let house = Settings::default();
/// let drawn = part::draw(Some(&symbol), Some(&footprint), part::Files::default(), &house)?;
/// assert!(drawn.warnings.iter().any(|w| w.message.contains("no pad for pin 9")));
/// assert_eq!(drawn.library_board().unwrap().pads.len(), 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
/// When the symbol, the footprint or a model cannot be made. The text says which.
pub fn draw(
    symbol: Option<&SymbolSpec>,
    footprint: Option<&Spec>,
    files: Files<'_>,
    settings: &Settings,
) -> Result<Drawn, Error> {
    let mut warnings = Vec::new();
    let mut drawn = None;
    if let Some(spec) = symbol {
        let made = build(spec).map_err(|e| within("symbol", e.into()))?;
        warnings.extend(made.warnings);
        drawn = Some(made.symbol);
    }
    let mut made = None;
    let mut model = None;
    let mut analysis = None;
    if let Some(spec) = footprint {
        let simple = spec.analysis.as_ref().map(|_| spec.for_rendering());
        let g = made_for(simple.as_ref().unwrap_or(spec), symbol, settings)
            .map_err(|e| within("footprint", e))?;
        if let Some(symbol) = &drawn {
            // The other pads made by the library writer are unnumbered openings and holes.
            let numbers = g.footprint.lands.iter().map(|land| land.number.as_str());
            warnings.extend(pad_map_for_numbers(symbol, numbers).diagnostics());
        }
        warnings.extend(g.notes.iter().cloned());
        #[cfg(feature = "models")]
        let [shown, detailed] = [files.model, files.analysis];
        #[cfg(not(feature = "models"))]
        let ([shown, detailed], Files { .. }) = ([PhantomData; 2], files);
        if let Some(own) = spec.model.as_ref().filter(|m| !m.file.is_empty()) {
            let (placed, fits) = place(own, &g, shown, "3D model", &mut warnings)?;
            warnings.extend(fits.map(|why| Diagnostic::warning(codes::MODEL_FIT, why)));
            model = Some(placed);
        }
        if let Some(own) = &spec.analysis {
            if own.file.is_empty() {
                let detailed = generate_with(&spec.for_analysis(), Pick::Nom, &g.values, settings)
                    .map_err(|e| within("analysis model", e))?;
                analysis = ecad::analysis_model(&detailed);
                if analysis.is_none() {
                    warnings.push(Diagnostic::warning(codes::NO_ANALYSIS, NOTHING_INSIDE));
                }
            } else {
                let (placed, fits) = place(own, &g, detailed, "analysis model", &mut warnings)?;
                let note = |_| Diagnostic::warning(codes::ANALYSIS_FIT, FITS_SEVERAL_WAYS);
                warnings.extend(fits.map(note));
                analysis = Some(placed);
            }
        }
        made = Some(g);
    }
    Ok(Drawn {
        symbol: drawn,
        footprint: made,
        model,
        analysis,
        warnings,
    })
}

/// The footprint of `spec`. A resistor without a value of its own has that of its symbol.
fn made_for(
    spec: &Spec,
    symbol: Option<&SymbolSpec>,
    settings: &Settings,
) -> Result<Generated, Error> {
    let plain = || generate_with(spec, Pick::Nom, &spec.values, settings);
    let value = symbol.map_or("", |s| s.value.trim());
    let resistor = (spec.resolved()?.0.prefix()).is_some_and(|p| p.starts_with("RES"));
    if !resistor || spec.values.contains_key("resistance") || resistance::parse(value).is_none() {
        return plain();
    }
    let mut values = spec.values.clone();
    values.insert("resistance".to_owned(), value.to_owned());
    // A value that no code or band stands for leaves the part blank.
    generate_with(spec, Pick::Nom, &values, settings).or_else(|_| plain())
}

/// A file on the pads, and what to say when it fits several ways. `what` it is, for an error. What of the
/// file could not be read goes to the warnings.
#[cfg(feature = "models")]
fn place(
    own: &SuppliedModel,
    made: &Generated,
    file: Option<&mut ModelFile>,
    what: &str,
    warnings: &mut Vec<Diagnostic>,
) -> Result<(Model3d, Option<&'static str>), Error> {
    let file = file.ok_or_else(|| unread(own, what))?;
    let lost = file.notes().iter().filter(|n| n.code == LEFT_OUT);
    warnings.extend(lost.cloned());
    let (placed, fit) = (file.place(own, &made.footprint)).map_err(|e| within(what, e.into()))?;
    Ok((placed, fit.and_then(|f| f.warning())))
}

/// Without the reader of 3D models no file is read.
#[cfg(not(feature = "models"))]
fn place(
    own: &SuppliedModel,
    _: &Generated,
    _: PhantomData<()>,
    what: &str,
    _: &mut Vec<Diagnostic>,
) -> Result<(Model3d, Option<&'static str>), Error> {
    Err(unread(own, what))
}

fn unread(own: &SuppliedModel, what: &str) -> Error {
    Error::Invalid(format!("{what}: {} was not read", own.file))
}

/// An error with what it is about. The other kinds speak of a package and nothing else.
fn within(what: &str, e: Error) -> Error {
    match e {
        Error::Invalid(s) => Error::Invalid(format!("{what}: {s}")),
        Error::Field { at, message } => Error::Field {
            at,
            message: format!("{what}: {message}"),
        },
        Error::Parse(s) => Error::Parse(format!("{what}: {s}")),
        Error::Model(mut e) => {
            e.detail.insert_str(0, &format!("{what}: "));
            Error::Model(e)
        }
        e @ (Error::MissingDimension(_)
        | Error::NoFamily
        | Error::UnknownOutline(_)
        | Error::UnknownName(_)) => e,
    }
}

impl Drawn {
    /// The footprint with its 3D models inside, ready for a library writer; `None` without a
    /// footprint.
    pub fn library_board(&self) -> Option<Board> {
        let made = self.footprint.as_ref()?;
        let mut board = match &self.model {
            Some(model) => ecad::to_board(&made.footprint, vec![model.clone()]),
            None => ecad::library_board(made),
        };
        for part in &mut board.components {
            part.analysis_models.extend(self.analysis.clone());
        }
        Some(board)
    }

    /// The same on a small board with `margin_mm` around the footprint and its printed artwork.
    pub fn mounted_board(&self, margin_mm: f64) -> Option<Board> {
        (self.library_board()).map(|board| ecad::mounted(board, margin_mm))
    }

    /// The parts of the 3D model (feature `models`), by whose ids colours are set. With the file that [`draw`] placed
    /// a STEP model is not read again. Empty for a format without parts, and without a footprint.
    ///
    /// # Errors
    /// When a STEP file cannot be read, or the feature `step` that reads it is off.
    #[cfg(feature = "models")]
    pub fn model_parts(&self, file: Option<&mut ModelFile>) -> Result<Vec<Part>, Error> {
        let Some(made) = &self.footprint else {
            return Ok(Vec::new());
        };
        let Some(model) = &self.model else {
            return Ok(parts::of_model(&made.model, &made.footprint));
        };
        let model = parts::identified(model)?;
        if model.format != ModelFormat::Step {
            return Ok(Vec::new());
        }
        match file {
            Some(file) => Ok(file.parts(&model, &made.footprint)?),
            None => supplied(&model, made),
        }
    }
}

#[cfg(feature = "step")]
fn supplied(model: &Model3d, made: &Generated) -> Result<Vec<Part>, Error> {
    Ok(parts::of_supplied(model, &made.footprint)?)
}

#[cfg(all(feature = "models", not(feature = "step")))]
fn supplied(_: &Model3d, _: &Generated) -> Result<Vec<Part>, Error> {
    Err(Error::Invalid(
        "this build reads no STEP or IGES models (feature `step`)".into(),
    ))
}
