//! Importers: how a source file becomes units (`crates/core/ARCHITECTURE.md` §11), and
//! the import job that turns the result into a new project's files.

mod long_table;
mod sheet_per_group;
mod table;
pub mod tabular;
mod wide_table;

use serde::Serialize;

use crate::error::{CoreError, Result};
use crate::format::project::{
    self, ImportRecipe, MAX_TIME_MS, ProjectJson, ProjectView, SourceInfo,
};
use crate::format::{ProjectFile, units};
use crate::ids::{ProjectId, ViewId, nth};
use crate::model::Dataset;
use crate::options::{OptionSpec, Options};
use crate::view::ViewDef;

pub use table::MAX_VALUES;

/// Size of a source file (FORMATS §1.6): 50 MB, counted as 50 × 2^20 bytes.
pub const MAX_SOURCE_BYTES: usize = 50 * 1024 * 1024;
/// Units shown in a preview (SPEC §2.1).
pub const PREVIEW_UNITS: usize = 20;

/// A source file as handed over by the embedder.
#[derive(Debug, Clone, Copy)]
pub struct SourceFile<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
    /// Last modification time, ms since the Unix epoch.
    pub modified: u64,
}

/// What an importer produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub dataset: Dataset,
    /// The options used, defaults included, as recorded in `project.json`.
    pub options: Options,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
}

/// Things left out of the units, and why: `{"reason": "empty rows", "count": 3}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Skipped {
    pub reason: String,
    pub count: u64,
}

/// The plugin interface (`crates/core/ARCHITECTURE.md` §11.4 says how to add one).
pub trait Importer: Sync {
    /// Stored in `project.json`; never change once released.
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// One sentence shown in the importer picker.
    fn description(&self) -> &'static str;
    /// Lowercase file extensions this importer reads.
    fn accepts(&self) -> &'static [&'static str];

    /// The options form for these files, given what has been chosen so far. Called again
    /// after every change, so earlier answers can shape later questions. Must answer
    /// even when the answers so far are incomplete or do not fit together.
    fn options(&self, files: &[SourceFile], chosen: &Options) -> Result<Vec<OptionSpec>>;

    /// Produce the units. Checks `chosen` itself.
    fn import(&self, files: &[SourceFile], chosen: &Options) -> Result<Imported>;
}

static IMPORTERS: [&dyn Importer; 3] = [
    &long_table::LongTable,
    &wide_table::WideTable,
    &sheet_per_group::SheetPerGroup,
];

/// Every importer of this build.
pub fn importers() -> &'static [&'static dyn Importer] {
    &IMPORTERS
}

pub fn importer(id: &str) -> Result<&'static dyn Importer> {
    IMPORTERS
        .iter()
        .copied()
        .find(|i| i.id() == id)
        .ok_or_else(|| {
            CoreError::invalid_request(format!("there is no importer {id:?}")).with("importer", id)
        })
}

/// An importer as listed for the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ImporterInfo {
    pub id: String,
    pub label: String,
    pub description: String,
    pub accepts: Vec<String>,
}

pub fn importer_infos() -> Vec<ImporterInfo> {
    IMPORTERS
        .iter()
        .map(|i| ImporterInfo {
            id: i.id().to_owned(),
            label: i.label().to_owned(),
            description: i.description().to_owned(),
            accepts: i.accepts().iter().map(|e| (*e).to_owned()).collect(),
        })
        .collect()
}

/// The first units of an import, with counts and warnings (SPEC §2.1 step 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Preview {
    pub fields: Vec<String>,
    /// The first [`PREVIEW_UNITS`] units.
    pub units: Vec<PreviewUnit>,
    pub total: usize,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
    /// A view to start from when saying what the project shows (SPEC §6.6).
    pub default_view: ViewDef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PreviewUnit {
    pub id: String,
    /// Aligned with [`Preview::fields`].
    pub values: Vec<String>,
}

/// The source files of a new project and what the user chose to do with them.
#[derive(Debug, Default)]
pub struct ImportJob {
    files: Vec<OwnedFile>,
}

#[derive(Debug)]
struct OwnedFile {
    name: String,
    bytes: Vec<u8>,
    modified: u64,
}

impl ImportJob {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a source file. Files over [`MAX_SOURCE_BYTES`] are refused here, unread.
    pub fn add_file(&mut self, name: &str, bytes: Vec<u8>, modified: u64) -> Result<()> {
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err(CoreError::limit(format!(
                "{name} is {:.1} MB; source files can be at most 50 MB",
                bytes.len() as f64 / (1024.0 * 1024.0)
            ))
            .with("file", name));
        }
        if name.is_empty() {
            return Err(CoreError::invalid_request("a source file needs a name"));
        }
        if modified > MAX_TIME_MS {
            return Err(CoreError::invalid_request(format!(
                "the modification time of {name} is out of range"
            )));
        }
        self.files.push(OwnedFile {
            name: name.to_owned(),
            bytes,
            modified,
        });
        Ok(())
    }

    /// The files, checked against what the importer accepts.
    fn sources(&self, importer: &dyn Importer) -> Result<Vec<SourceFile<'_>>> {
        self.files
            .iter()
            .map(|f| {
                let ext = tabular::extension(&f.name);
                if importer.accepts().contains(&ext.as_str()) {
                    Ok(SourceFile {
                        name: &f.name,
                        bytes: &f.bytes,
                        modified: f.modified,
                    })
                } else {
                    Err(CoreError::import(format!(
                        "{} cannot read {}: it reads .{} files",
                        importer.label(),
                        f.name,
                        importer.accepts().join(", .")
                    ))
                    .with("file", &f.name))
                }
            })
            .collect()
    }

    pub fn options(&self, importer: &str, chosen: &Options) -> Result<Vec<OptionSpec>> {
        let importer = self::importer(importer)?;
        importer.options(&self.sources(importer)?, chosen)
    }

    pub fn preview(&self, importer: &str, chosen: &Options) -> Result<Preview> {
        let importer = self::importer(importer)?;
        let imported = importer.import(&self.sources(importer)?, chosen)?;
        let dataset = &imported.dataset;
        Ok(Preview {
            default_view: ViewDef::default_for(dataset.fields()),
            fields: dataset.fields().to_vec(),
            units: dataset
                .units()
                .iter()
                .take(PREVIEW_UNITS)
                .map(|u| PreviewUnit {
                    id: u.id.to_string(),
                    values: u.values.clone(),
                })
                .collect(),
            total: dataset.len(),
            skipped: imported.skipped,
            warnings: imported.warnings,
        })
    }

    /// The bytes of `project.json` and `data/units.json` for a new project that comes with
    /// these views, in this order. The name is stored without surrounding whitespace.
    pub fn create_project(
        &self,
        importer: &str,
        chosen: &Options,
        name: &str,
        views: &[ViewDef],
        now_ms: u64,
        entropy: [u8; 16],
    ) -> Result<Vec<ProjectFile>> {
        let name = name.trim();
        project::check_name(name)?;
        if !(1..=MAX_TIME_MS).contains(&now_ms) {
            return Err(CoreError::invalid_request(
                "the current time is out of range",
            ));
        }
        let importer_ref = self::importer(importer)?;
        let sources = self.sources(importer_ref)?;
        let imported = importer_ref.import(&sources, chosen)?;
        for view in views {
            view.validate(imported.dataset.fields()).map_err(|e| {
                let message = format!("the view {:?}: {}", view.name, e.message);
                CoreError { message, ..e }
            })?;
        }
        let project = ProjectJson {
            project: ProjectId::generate(&entropy),
            name: name.to_owned(),
            created: now_ms,
            app: crate::VERSION.to_owned(),
            import: ImportRecipe {
                importer: importer.to_owned(),
                options: imported.options,
                sources: sources
                    .iter()
                    .map(|s| SourceInfo {
                        name: s.name.to_owned(),
                        size: s.bytes.len() as u64,
                        modified: s.modified,
                    })
                    .collect(),
                units: imported.dataset.len() as u64,
            },
            views: (0..)
                .zip(views)
                .map(|(n, view)| ProjectView {
                    id: ViewId::generate(&nth(&entropy, n)),
                    view: view.clone(),
                })
                .collect(),
        };
        project.validate()?;
        Ok(vec![
            ProjectFile {
                path: project::PATH.to_owned(),
                bytes: project::write(&project),
            },
            ProjectFile {
                path: units::PATH.to_owned(),
                bytes: units::write(&project.project, &imported.dataset),
            },
        ])
    }
}
