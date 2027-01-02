//! The files of a KiCad or an Altium library with generated parts (features `kicad` and `altium`).
//!
//! Nothing is written: [`Files`] has every file with its path in the folder of the library, for a
//! program that writes them, packs them or sends them.
//!
//! ```
//! # #[cfg(feature = "kicad")] {
//! use std::collections::BTreeMap;
//! use footprint_tools::library::{self, KicadOptions, Part};
//! use footprint_tools::{Pick, Spec, generate};
//!
//! let spec = Spec { jedec: Some("SOT-23".into()), ..Spec::default() };
//! let made = generate(&spec, Pick::Nom, &BTreeMap::new())?;
//! let mut options = KicadOptions::new("house");
//! options.model_dir = "${HOUSE_LIBRARY}/house.3dshapes".into();
//! let files = library::kicad(&[Part::new(vec![made])], &options).expect("a library");
//! let footprint = std::path::Path::new("house.pretty/SOT95P237X112-3N.kicad_mod");
//! assert_eq!(files.entries[2].0, footprint);
//! # }
//! # Ok::<(), footprint_tools::Error>(())
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use ecad_model::Diagnostic;
use ecad_model::board::{Model3d, ModelFormat, ModelSource};

use crate::export::{self, safe_name};
use crate::footprint::Footprint;
use crate::{Generated, Pick, ecad};

/// The code of the note that the models for analysis are not in an Altium library.
pub const ANALYSIS_LEFT_OUT: &str = "footprint.library.analysis-left-out";
/// The code of the note that a supplied model was turned into a STEP file.
pub const MODEL_CONVERTED: &str = "footprint.library.model-converted";

/// The files of a library.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Files {
    /// The path of each file in the folder of the library, and its contents. No two paths are the
    /// same, whatever their case.
    pub entries: Vec<(PathBuf, Arc<[u8]>)>,
    /// What the library does not hold or has in another form; `file` is the footprint's or the model's.
    pub diagnostics: Vec<Diagnostic>,
}

/// Why a library cannot be made.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// Two parts need different files of one path, as with one name, whatever its case.
    SameFile {
        /// The path of the second one.
        path: PathBuf,
    },
    /// A part has neither its nominal pick nor a supplied model.
    NoNominal {
        /// The name of its footprint; empty for a part of no picks.
        footprint: String,
    },
    /// A supplied model is not in the part itself, but only named by its path.
    NotEmbedded {
        /// The name of its footprint.
        footprint: String,
    },
    /// A supplied model cannot be turned into a STEP file.
    Model {
        /// The name of its file.
        file: String,
        /// Why.
        source: crate::supplied::ModelError,
    },
    /// KiCad has no form for something of the footprint.
    #[cfg(feature = "kicad")]
    Footprint {
        /// Its name.
        footprint: String,
        /// Why.
        source: kicad_tools::write::WriteError,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameFile { path } => write!(
                f,
                "two different files would be written to {}: give one of the specs another \
                 `name`, or its model another file name",
                path.display()
            ),
            Self::NoNominal { footprint } => {
                write!(f, "{footprint}: no nominal model was made")
            }
            Self::NotEmbedded { footprint } => {
                write!(f, "{footprint}: the supplied model is not embedded")
            }
            Self::Model { file, source } => write!(f, "{file}: {source}"),
            #[cfg(feature = "kicad")]
            Self::Footprint { footprint, source } => write!(f, "{footprint}: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SameFile { .. } | Self::NoNominal { .. } | Self::NotEmbedded { .. } => None,
            Self::Model { source, .. } => Some(source),
            #[cfg(feature = "kicad")]
            Self::Footprint { source, .. } => Some(source),
        }
    }
}

/// A part of a library: a footprint with its 3D models.
#[derive(Debug)]
pub struct Part {
    /// The picks, each with its STEP file, which is written when it is first asked for.
    made: Vec<(Generated, OnceLock<Arc<[u8]>>)>,
    supplied: Option<Model3d>,
    analysis: Option<Model3d>,
}

impl Part {
    /// A part from the picks of one spec. The footprint is that of the first and points at the
    /// nominal model; the others become files beside it, with `_min` and `_max` at the end of
    /// their names.
    pub fn new(picks: Vec<Generated>) -> Self {
        Self {
            made: picks.into_iter().map(|g| (g, OnceLock::new())).collect(),
            supplied: None,
            analysis: None,
        }
    }

    /// Takes a supplied model, as [`supplied::place`](crate::supplied) gives it, in place of the
    /// generated ones.
    #[must_use]
    pub fn with_model(mut self, model: Model3d) -> Self {
        self.supplied = Some(model);
        self
    }

    /// Adds a detailed model for analysis, which only KiCad footprints hold.
    #[must_use]
    pub fn with_analysis(mut self, model: Model3d) -> Self {
        self.analysis = Some(model);
        self
    }

    /// The picks it was made from.
    pub fn picks(&self) -> impl Iterator<Item = &Generated> {
        self.made.iter().map(|(g, _)| g)
    }

    fn name(&self) -> &str {
        self.picks().next().map_or("", |g| &g.footprint.name)
    }

    /// Adds the STEP file of every pick, and gives those files with their names.
    fn steps(&self, files: &mut Builder, shapes: &Path) -> Result<Vec<Step<'_>>, Error> {
        let each = self.made.iter().map(|(g, step)| {
            let end = match g.pick {
                Pick::Nom => String::new(),
                pick => format!("_{}", pick.name()),
            };
            let write = || {
                let info = export::step::StepInfo {
                    name: format!("{}{end}", g.footprint.name),
                    description: g.footprint.description.clone(),
                    timestamp: String::new(),
                };
                export::step::write(&g.model, &info).into_bytes().into()
            };
            let data = step.get_or_init(write).clone();
            let file = format!("{}{end}.step", safe_name(&g.footprint.name));
            let file = files.model(shapes, &file, data.clone())?;
            Ok(Step { of: g, file, data })
        });
        each.collect()
    }

    fn no_nominal(&self) -> Error {
        Error::NoNominal {
            footprint: self.name().to_owned(),
        }
    }

    /// The name and the contents of the file of a supplied model.
    fn embedded<'a>(&self, model: &'a Model3d) -> Result<(&'a String, &'a Arc<[u8]>), Error> {
        let ModelSource::Embedded { name, data } = &model.source else {
            return Err(Error::NotEmbedded {
                footprint: self.name().to_owned(),
            });
        };
        Ok((name, data))
    }

    /// The nominal one of its [`Self::steps`].
    fn nominal<'a>(&self, steps: Vec<Step<'a>>) -> Result<Step<'a>, Error> {
        let nominal = steps.into_iter().find(|s| s.of.pick == Pick::Nom);
        nominal.ok_or_else(|| self.no_nominal())
    }

    /// Decide whether conversion is needed only after identifying the embedded file.
    fn own_model(&self) -> Result<Option<(&Footprint, Model3d, &str)>, Error> {
        let Some(model) = &self.supplied else {
            return Ok(None);
        };
        let first = self.picks().next().ok_or_else(|| self.no_nominal())?;
        let (name, _) = self.embedded(model)?;
        let own = crate::supplied::plain_model(model).map_err(|source| Error::Model {
            file: name.clone(),
            source,
        })?;
        Ok(Some((&first.footprint, own, name)))
    }
}

/// A supplied model as a STEP file, for a library that cannot have it as it is, and what to say about
/// that.
fn as_step(
    own: Model3d,
    file: &str,
    why: &str,
    said: &mut Vec<Diagnostic>,
) -> Result<Model3d, Error> {
    if own.format == ModelFormat::Step {
        return Ok(own);
    }
    let message = format!("{file}: written as STEP surfaces, {why}");
    said.push(Diagnostic::info(MODEL_CONVERTED, message).in_file(file));
    let (step, notes) = crate::supplied::to_step(&own).map_err(|source| Error::Model {
        file: file.to_owned(),
        source,
    })?;
    let lost = notes.into_iter();
    said.extend(lost.filter(|n| n.code == crate::supplied::LEFT_OUT));
    Ok(step)
}

/// The STEP file of a pick.
struct Step<'a> {
    of: &'a Generated,
    file: String,
    data: Arc<[u8]>,
}

/// Collects files, each path once.
#[derive(Default)]
struct Builder {
    files: Files,
    /// The places of the files by their path in lower case.
    places: BTreeMap<String, usize>,
}

impl Builder {
    fn add(&mut self, path: PathBuf, data: impl Into<Arc<[u8]>>) -> Result<&Path, Error> {
        let data = data.into();
        let key = path.to_string_lossy().to_lowercase();
        let place = *self.places.entry(key).or_insert(self.files.entries.len());
        if let Some((_, before)) = self.files.entries.get(place) {
            if *before != data {
                return Err(Error::SameFile { path });
            }
        } else {
            self.files.entries.push((path, data));
        }
        Ok(&self.files.entries[place].0)
    }

    /// Models shared under different spellings must resolve on case-sensitive systems too.
    fn model(&mut self, shapes: &Path, name: &str, data: Arc<[u8]>) -> Result<String, Error> {
        let path = self.add(shapes.join(name), data)?;
        Ok(path
            .strip_prefix(shapes)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned())
    }
}

/// How a KiCad library is made.
#[cfg(feature = "kicad")]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct KicadOptions {
    /// The name of the library: `<name>.pretty` and `<name>.3dshapes` are its folders.
    pub name: String,
    /// Where the footprints look for their models, without a slash at the end. The usual place
    /// is `${KIPRJMOD}/<name>.3dshapes`, in the folder of the project. A library that several
    /// projects share has a path variable of its own.
    pub model_dir: String,
    /// Whether the nominal model is stored inside the footprint as well.
    pub embed: bool,
}

#[cfg(feature = "kicad")]
impl KicadOptions {
    /// A library in the folder of a project, with its models in files only.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            model_dir: format!("${{KIPRJMOD}}/{name}.3dshapes"),
            name,
            embed: false,
        }
    }
}

/// The files of a KiCad library: a footprint for each part, and for each of its picks a STEP and a
/// VRML model. A supplied model is there as it was given, but for an STL file, which KiCad does not read:
/// it is written as STEP surfaces, with a note. A part with a model for analysis has both
/// of its models inside the footprint.
///
/// # Errors
/// When two parts need one path, a footprint cannot be written, or an STL model does not become a STEP
/// file.
#[cfg(feature = "kicad")]
pub fn kicad(parts: &[Part], options: &KicadOptions) -> Result<Files, Error> {
    let mut files = Builder::default();
    let pretty = PathBuf::from(format!("{}.pretty", options.name));
    let shapes = PathBuf::from(format!("{}.3dshapes", options.name));
    for part in parts {
        // A detailed model can only be inside the footprint, and the other goes with it.
        let embed = options.embed || part.analysis.is_some();
        let (footprint, model, file) = if let Some((footprint, own, name)) = part.own_model()? {
            let own = if own.format == ModelFormat::Stl {
                let why = "as KiCad reads no STL";
                as_step(own, name, why, &mut files.files.diagnostics)?
            } else {
                own
            };
            let (name, data) = part.embedded(&own)?;
            let file = files.model(&shapes, name, data.clone())?;
            (footprint, own, file)
        } else {
            let steps = part.steps(&mut files, &shapes)?;
            for step in &steps {
                let path = shapes.join(&step.file).with_extension("wrl");
                files.add(path, export::wrl::write(&step.of.model).into_bytes())?;
            }
            let Step { of, file, data } = part.nominal(steps)?;
            let data = if embed { data } else { Arc::default() };
            let model = Model3d::embedded(&file, ModelFormat::Step, data);
            (&of.footprint, model, file)
        };
        let mut board = ecad::to_board(footprint, vec![model]);
        if let (Some(analysis), Some(component)) = (&part.analysis, board.components.first_mut()) {
            component.analysis_models.push(analysis.clone());
        }
        let form = kicad_tools::write::FootprintOptions {
            model_paths: vec![format!("{}/{file}", options.model_dir)],
            embed_models: embed,
            ..kicad_tools::write::FootprintOptions::default()
        };
        let written = kicad_tools::write::footprint(&board, &form);
        let written = written.map_err(|source| Error::Footprint {
            footprint: footprint.name.clone(),
            source,
        })?;
        let path = pretty.join(format!("{}.kicad_mod", safe_name(&footprint.name)));
        let said = written.diagnostics.into_iter();
        let said = said.map(|d| d.in_file(path.to_string_lossy()));
        files.files.diagnostics.extend(said);
        files.add(path, written.text.into_bytes())?;
    }
    Ok(files.files)
}

/// The files of an Altium library `<name>.PcbLib`: every footprint with its nominal STEP model
/// inside, and the STEP files of all picks in `<name>.3dshapes`. A supplied model of another format is
/// written as STEP surfaces. Models for analysis are left out. The library knows footprints by their
/// names: of two with one name the second gets another, such as `name~1`, which a note says
/// (`altium.lib.name-changed`).
///
/// # Errors
/// When two parts need one path, or a supplied model does not become a STEP file.
#[cfg(feature = "altium")]
pub fn altium(parts: &[Part], name: &str) -> Result<Files, Error> {
    let mut files = Builder::default();
    let shapes = PathBuf::from(format!("{name}.3dshapes"));
    let mut boards: Vec<ecad_model::Board> = Vec::new();
    let detailed = parts.iter().filter(|p| p.analysis.is_some());
    let detailed: Vec<&str> = detailed.map(Part::name).collect();
    if !detailed.is_empty() {
        let message = "left out: the models for analysis";
        let mut said = Diagnostic::warning(ANALYSIS_LEFT_OUT, message);
        for footprint in detailed {
            said = said.about(footprint);
        }
        files.files.diagnostics.push(said);
    }
    for part in parts {
        let (footprint, model) = if let Some((footprint, own, file)) = part.own_model()? {
            let why = "the format of Altium libraries";
            let step = as_step(own, file, why, &mut files.files.diagnostics)?;
            (footprint, step)
        } else {
            let steps = part.steps(&mut files, &shapes)?;
            let Step { of, file, data } = part.nominal(steps)?;
            let model = Model3d::embedded(file, ModelFormat::Step, data);
            (&of.footprint, model)
        };
        boards.push(ecad::to_board(footprint, vec![model]));
    }
    let file = format!("{name}.PcbLib");
    let options = altium_tools::write::LibraryOptions {
        file_name: file.clone(),
    };
    let written = altium_tools::write::pcblib(&boards, &options);
    files.files.diagnostics.extend(written.diagnostics);
    files.add(PathBuf::from(file), written.bytes)?;
    Ok(files.files)
}
