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
use schematic_tools::pads::pad_map;

#[cfg(feature = "models")]
use crate::parts::{self, Part};
#[cfg(feature = "models")]
use crate::supplied::ModelFile;
use crate::symbol::{SymbolSpec, build};
use crate::{Error, Generated, Pick, Settings, Spec, ecad, generate_with};

/// The code of what the generator notes about a footprint.
pub const GENERATOR_NOTE: &str = "footprint.generator.note";
/// The code of a 3D model that fits more than one way around.
pub const MODEL_FIT: &str = "footprint.model.several-fits";

/// The files that a [`Spec`] names, which the caller has read. [`Default`] for none.
#[derive(Default)]
pub struct Files<'a> {
    /// The manufacturer's 3D model, `footprint.model.file`. It keeps what is read from it here, for
    /// [`Drawn::model_parts`].
    #[cfg(feature = "models")]
    pub model: Option<&'a mut ModelFile>,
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
    /// What to check, a sentence each. The codes of the symbol and of its pads are in
    /// [`codes`](schematic_tools::codes), the others are [`GENERATOR_NOTE`] and [`MODEL_FIT`].
    pub warnings: Vec<Diagnostic>,
}

/// Draws a part in the default settings, at the nominal size, with the files that the footprint names.
///
/// ```
/// use footprint_tools::{Spec, part, symbol::SymbolSpec};
///
/// let symbol: SymbolSpec = serde_json::from_str(
///     r#"{"name":"LM358","pins":[{"numbers":["9"],"name":"EP","kind":"passive"}]}"#,
/// )?;
/// let footprint = Spec::from_toml("jedec = 'MS-012-AA'")?;
/// let drawn = part::draw(Some(&symbol), Some(&footprint), part::Files::default())?;
/// assert!(drawn.warnings.iter().any(|w| w.message.contains("no pad for pin 9")));
/// assert_eq!(drawn.library_board().unwrap().pads.len(), 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
/// When the symbol, the footprint or the model cannot be made. The text says which.
pub fn draw(
    symbol: Option<&SymbolSpec>,
    footprint: Option<&Spec>,
    files: Files<'_>,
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
    if let Some(spec) = footprint {
        let g = generate_with(spec, Pick::Nom, &spec.values, &Settings::default())
            .map_err(|e| within("footprint", e))?;
        if let Some(symbol) = &drawn {
            let pads = ecad::to_board(&g.footprint, Vec::new());
            warnings.extend(pad_map(symbol, &pads).diagnostics());
        }
        let notes = g.notes.iter();
        warnings.extend(notes.map(|n| Diagnostic::warning(GENERATOR_NOTE, n.clone())));
        model = place(spec, &g, files, &mut warnings)?;
        made = Some(g);
    }
    Ok(Drawn {
        symbol: drawn,
        footprint: made,
        model,
        warnings,
    })
}

/// Puts the manufacturer's model on the pads, if the footprint names one.
fn place(
    spec: &Spec,
    made: &Generated,
    files: Files<'_>,
    warnings: &mut Vec<Diagnostic>,
) -> Result<Option<Model3d>, Error> {
    let Some(own) = spec.model.as_ref().filter(|m| !m.file.is_empty()) else {
        return Ok(None);
    };
    #[cfg(feature = "models")]
    if let Some(file) = files.model {
        let placed = file.place(own, &made.footprint);
        let (placed, fit) = placed.map_err(|e| within("3D model", e))?;
        let fit = fit.and_then(|f| f.warning());
        warnings.extend(fit.map(|why| Diagnostic::warning(MODEL_FIT, why)));
        return Ok(Some(placed));
    }
    #[cfg(not(feature = "models"))]
    // Only the reader of 3D models needs these.
    let _ = (made, files, warnings);
    Err(Error::Invalid(format!(
        "3D model: {} was not read",
        own.file
    )))
}

/// An error with what it is about. The other kinds speak of a package and nothing else.
fn within(what: &str, e: Error) -> Error {
    match e {
        Error::Invalid(s) => Error::Invalid(format!("{what}: {s}")),
        Error::Parse(s) => Error::Parse(format!("{what}: {s}")),
        e @ (Error::MissingDimension(_) | Error::UnknownOutline(_) | Error::UnknownName(_)) => e,
    }
}

impl Drawn {
    /// The footprint with its 3D model inside, ready for a library writer; `None` without a
    /// footprint.
    pub fn library_board(&self) -> Option<Board> {
        let made = self.footprint.as_ref()?;
        Some(match &self.model {
            Some(model) => ecad::to_board(&made.footprint, vec![model.clone()]),
            None => ecad::library_board(made),
        })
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
        match (&self.model, file) {
            (None, _) => Ok(parts::of_model(&made.model, &made.footprint)),
            (Some(model), _) if model.format != ModelFormat::Step => Ok(Vec::new()),
            (Some(model), Some(file)) => file.parts(model, &made.footprint),
            (Some(model), None) => supplied(model, made),
        }
    }
}

#[cfg(feature = "step")]
fn supplied(model: &Model3d, made: &Generated) -> Result<Vec<Part>, Error> {
    parts::of_supplied(model, &made.footprint)
}

#[cfg(all(feature = "models", not(feature = "step")))]
fn supplied(_: &Model3d, _: &Generated) -> Result<Vec<Part>, Error> {
    Err(Error::Invalid(
        "this build reads no STEP models (feature `step`)".into(),
    ))
}
