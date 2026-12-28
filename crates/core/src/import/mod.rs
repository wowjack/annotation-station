//! Importers: how a source file becomes units (`crates/core/ARCHITECTURE.md` §11), and
//! the import job that makes a project of them, or adds them to one.

mod adding;
mod long_table;
mod sheet_per_group;
mod table;
pub mod tabular;
mod wide_table;

use std::sync::Arc;

use serde::Serialize;

use crate::error::{CoreError, Result};
use crate::format::ProjectFile;
use crate::format::batch::{self, Batch, ImportRecipe, SourceInfo};
use crate::format::project::{self, MAX_TIME_MS, ProjectJson};
use crate::ids::{BatchId, ProjectId, other_half};
use crate::model::{Dataset, Unit};
use crate::options::{OptionSpec, Options, Resolved, fitting, resolve};
use crate::session::Session;
use crate::setup::Setup;
use tabular::Tables;

pub use adding::{Adding, Addition, ChangedField, ChangedUnit};

/// Size of a source file (FORMATS §1.6): 50 MB, counted as 50 × 2^20 bytes.
pub const MAX_SOURCE_BYTES: usize = 50 * 1024 * 1024;
/// Units shown in a preview (SPEC §2.1).
pub const PREVIEW_UNITS: usize = 20;

/// The file that units are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub bytes: Vec<u8>,
    /// Last modification time, ms since the Unix epoch.
    pub modified: u64,
}

/// What an importer produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub dataset: Dataset,
    /// The options used, defaults included, as recorded in the data file.
    pub options: Options,
    /// Whether the units are only called by where they are in the file, for want of id columns.
    pub numbered: bool,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
}

/// Things left out of the units, and why: `{"reason": "empty rows", "count": 3}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Skipped {
    pub reason: String,
    pub count: u64,
}

/// A way to read units from a table (`crates/core/ARCHITECTURE.md` §11.4 says how to add one).
#[derive(Serialize)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", rename = "ImporterInfo")
)]
pub struct Importer {
    /// Stored in data files; never change once released.
    pub id: &'static str,
    pub label: &'static str,
    /// One sentence shown in the importer picker.
    pub description: &'static str,
    /// Lowercase file extensions this importer reads.
    pub accepts: &'static [&'static str],
    /// The options form for these tables, given what has been chosen so far. Called again after
    /// every change, so earlier answers can shape later questions. Must answer even when the answers
    /// so far are incomplete or do not fit together.
    #[serde(skip)]
    specs: fn(&Tables, &Options) -> Vec<OptionSpec>,
    /// Produces the units.
    #[serde(skip)]
    run: fn(&Tables, Resolved) -> Result<Imported>,
}

/// Every importer of this build.
pub static IMPORTERS: [Importer; 3] = [
    long_table::IMPORTER,
    wide_table::IMPORTER,
    sheet_per_group::IMPORTER,
];

/// The first units of an import, with counts and warnings (SPEC §2.1 step 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Preview {
    pub fields: Vec<String>,
    /// The first [`PREVIEW_UNITS`] units.
    pub units: Vec<PreviewUnit>,
    pub total: usize,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
    /// What to start from when saying what the columns are for (SPEC §6.6).
    pub default_setup: Setup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PreviewUnit {
    pub id: String,
    /// Aligned with the fields of the file.
    pub values: Vec<String>,
}

impl PreviewUnit {
    fn of(unit: &Unit) -> Self {
        Self {
            id: unit.id.to_string(),
            values: unit.values.clone(),
        }
    }
}

/// A source file, and what the user can choose to do with it.
#[derive(Debug)]
pub struct ImportJob(SourceFile);

impl ImportJob {
    /// Files over [`MAX_SOURCE_BYTES`] are refused here, unread.
    pub fn new(name: &str, bytes: Vec<u8>, modified: u64) -> Result<Self> {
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
        let name = name.to_owned();
        Ok(Self(SourceFile {
            name,
            bytes,
            modified,
        }))
    }

    /// The importer called `id`, and the file's tables, if it accepts the file.
    fn read(&self, id: &str) -> Result<(&'static Importer, Tables)> {
        let importer = IMPORTERS.iter().find(|i| i.id == id).ok_or_else(|| {
            CoreError::invalid_request(format!("there is no importer {id:?}")).with("importer", id)
        })?;
        let name = &self.0.name;
        if !(importer.accepts).contains(&tabular::extension(name).as_str()) {
            return Err(CoreError::import(format!(
                "{} cannot read {name}: it reads .{} files",
                importer.label,
                importer.accepts.join(", .")
            ))
            .with("file", name));
        }
        Ok((importer, tabular::read(&self.0)?))
    }

    pub fn options(&self, importer: &str, chosen: &Options) -> Result<Vec<OptionSpec>> {
        let (importer, tables) = self.read(importer)?;
        Ok((importer.specs)(&tables, chosen))
    }

    /// Those of the answers given for another file that can be given for this one, too.
    pub fn options_like(&self, importer: &str, answers: &Options) -> Result<Options> {
        Ok(fitting(&self.options(importer, answers)?, answers))
    }

    fn import(&self, importer: &str, chosen: &Options) -> Result<Imported> {
        let (importer, tables) = self.read(importer)?;
        let resolved = resolve(&(importer.specs)(&tables, chosen), chosen)?;
        (importer.run)(&tables, resolved)
    }

    /// Where units come from that were read with these options.
    fn recipe(&self, importer: &str, options: &Options) -> ImportRecipe {
        let SourceFile {
            name,
            bytes,
            modified,
        } = &self.0;
        ImportRecipe {
            importer: importer.to_owned(),
            options: options.clone(),
            sources: vec![SourceInfo {
                name: name.clone(),
                size: bytes.len() as u64,
                modified: *modified,
            }],
        }
    }

    pub fn preview(&self, importer: &str, chosen: &Options) -> Result<Preview> {
        let imported = self.import(importer, chosen)?;
        let dataset = &imported.dataset;
        Ok(Preview {
            default_setup: Setup::default_for(dataset.fields()),
            fields: dataset.fields().to_vec(),
            units: (dataset.units().iter().take(PREVIEW_UNITS))
                .map(PreviewUnit::of)
                .collect(),
            total: dataset.len(),
            skipped: imported.skipped,
            warnings: imported.warnings,
        })
    }

    /// The files of a new project whose columns are for what `setup` says: `project.json` and
    /// its first batch. The name is stored without surrounding whitespace.
    pub fn create_project(
        &self,
        importer: &str,
        chosen: &Options,
        name: &str,
        setup: &Setup,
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
        let imported = self.import(importer, chosen)?;
        setup.validate(imported.dataset.fields())?;
        let project = ProjectJson {
            project: ProjectId::generate(&entropy),
            name: name.to_owned(),
            created: now_ms,
            app: crate::VERSION.to_owned(),
            setup: Some(setup.clone()),
        };
        project.validate()?;
        let batch = Batch {
            project: project.project.clone(),
            id: BatchId::generate(&other_half(&entropy)),
            added: now_ms,
            by: None,
            import: self.recipe(importer, &imported.options),
            dataset: Arc::new(imported.dataset),
        };
        Ok(vec![
            ProjectFile {
                path: project::PATH.to_owned(),
                bytes: project::write(&project),
            },
            batch::file(&batch),
        ])
    }

    /// The units as they are called when they are added to a project.
    fn import_more(&self, importer: &str, chosen: &Options) -> Result<Imported> {
        let mut imported = self.import(importer, chosen)?;
        if imported.numbered {
            imported.dataset = adding::told_apart(&imported.dataset)?;
        }
        Ok(imported)
    }

    /// What of the file is new to the session's project (SPEC §2.7).
    pub fn compare(&self, session: &Session, importer: &str, chosen: &Options) -> Result<Addition> {
        Ok(adding::preview(
            session,
            self.import_more(importer, chosen)?,
        ))
    }

    /// Every file of the session's project with these units added by its coder. The session does
    /// not change.
    pub fn add_to(
        &self,
        session: &Session,
        importer: &str,
        chosen: &Options,
        how: Adding,
        now_ms: u64,
        entropy: [u8; 16],
    ) -> Result<Vec<ProjectFile>> {
        let imported = self.import_more(importer, chosen)?;
        let recipe = self.recipe(importer, &imported.options);
        adding::add(session, &imported, recipe, how, now_ms, &entropy)
    }
}
