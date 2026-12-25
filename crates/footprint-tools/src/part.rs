//! A new part drawn with all its checks (features `symbols` and `models`).
//!
//! [`draw`] makes the symbol, the footprint and the 3D model that a proposal describes and says
//! what to check: what the symbol and the generator note, pins without pads, and a model that fits
//! more than one way around.

use ecad_model::board::{Board, Model3d};
use ecad_model::schematic::SchSymbol;
use schematic_tools::symbol::compare_pads;

use crate::parts::Part;
use crate::supplied::ModelFile;
use crate::symbol::SymbolSpec;
use crate::{Error, Generated, Pick, Settings, Spec, ecad, generate_with, parts};

/// A part as [`draw`] made it.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// The symbol at the origin, with its first unit; [`SchSymbol::units`] gives each of them.
    pub symbol: Option<SchSymbol>,
    /// The footprint and its nominal 3D model.
    pub footprint: Option<Generated>,
    /// The manufacturer's 3D model on the footprint, in place of the generated one.
    pub model: Option<Model3d>,
    /// What to check, a sentence each.
    pub warnings: Vec<String>,
}

/// Draws a part in the default settings, at the nominal size. `file` is the model file that
/// `footprint.model.file` names, which the caller has read; it keeps what is read from it here,
/// for [`Drawn::model_parts`].
///
/// ```
/// use footprint_tools::{Spec, part, symbol::SymbolSpec};
///
/// let symbol: SymbolSpec = serde_json::from_str(
///     r#"{"name":"LM358","pins":[{"numbers":["9"],"name":"EP","kind":"passive"}]}"#,
/// )?;
/// let footprint = Spec::from_toml("jedec = 'MS-012-AA'")?;
/// let drawn = part::draw(Some(&symbol), Some(&footprint), None)?;
/// assert!(drawn.warnings.iter().any(|w| w.contains("no pad for pin 9")));
/// assert_eq!(drawn.library_board().unwrap().pads.len(), 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
/// When the symbol, the footprint or the model cannot be made. The text says which.
pub fn draw(
    symbol: Option<&SymbolSpec>,
    footprint: Option<&Spec>,
    file: Option<&mut ModelFile>,
) -> Result<Drawn, Error> {
    let mut warnings = Vec::new();
    let mut drawn = None;
    if let Some(spec) = symbol {
        let made = spec.build().map_err(|e| within("symbol", e))?;
        warnings.extend(made.warnings);
        drawn = Some(made.symbol);
    }
    let mut made = None;
    let mut model = None;
    if let Some(spec) = footprint {
        let g = generate_with(spec, Pick::Nom, &spec.values, &Settings::default())
            .map_err(|e| within("footprint", e))?;
        if let Some(symbol) = symbol {
            let pads = ecad::to_board(&g.footprint, Vec::new());
            warnings.extend(compare_pads(symbol, &pads));
        }
        warnings.extend(g.notes.iter().cloned());
        if let Some(own) = spec.model.as_ref().filter(|m| !m.file.is_empty()) {
            let file =
                file.ok_or_else(|| Error::Invalid(format!("3D model: {} was not read", own.file)))?;
            let (placed, fit) = file
                .place(own, &g.footprint)
                .map_err(|e| within("3D model", e))?;
            warnings.extend(fit.and_then(|f| f.warning()).map(str::to_owned));
            model = Some(placed);
        }
        made = Some(g);
    }
    Ok(Drawn {
        symbol: drawn,
        footprint: made,
        model,
        warnings,
    })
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

    /// The parts of the 3D model, by whose ids colours are set. With the file that [`draw`] placed
    /// a STEP model is not read again. Empty for a format without parts.
    pub fn model_parts(&self, file: Option<&mut ModelFile>) -> Vec<Part> {
        let Some(made) = &self.footprint else {
            return Vec::new();
        };
        match (&self.model, file) {
            (None, _) => parts::of_model(&made.model, &made.footprint),
            (Some(model), Some(file)) => file.parts(model, &made.footprint).unwrap_or_default(),
            (Some(model), None) => supplied(model, made),
        }
    }
}

#[cfg(feature = "step")]
fn supplied(model: &Model3d, made: &Generated) -> Vec<Part> {
    parts::of_supplied(model, &made.footprint).unwrap_or_default()
}

/// Without the STEP reader no model has parts.
#[cfg(not(feature = "step"))]
fn supplied(_: &Model3d, _: &Generated) -> Vec<Part> {
    Vec::new()
}
