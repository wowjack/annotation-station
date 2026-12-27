//! A project as its files hold it (FORMATS §5.1): all of them read, checked and kept together.

use std::collections::BTreeMap;

use crate::error::{CoreError, Result};
use crate::format::coder::{self, CoderDoc};
use crate::format::project::{self, ProjectJson};
use crate::format::{ProjectFile, units};
use crate::ids::{CoderId, truncate};
use crate::model::Dataset;

/// Every file of a project. It is only read from valid files, so the files it gives can be
/// read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// `project.json`.
    pub info: ProjectJson,
    /// `data/units.json`.
    pub dataset: Dataset,
    /// Each coder's file.
    pub coders: BTreeMap<CoderId, CoderDoc>,
}

fn missing(path: &str) -> CoreError {
    CoreError::invalid_file(format!("the project has no {path}"))
}

impl Project {
    /// Reads every file of a project. Any problem with any of them refuses all of it.
    pub fn read(files: &[ProjectFile]) -> Result<Self> {
        let mut by_path = BTreeMap::new();
        for file in files {
            if by_path.insert(file.path.as_str(), &file.bytes).is_some() {
                return Err(CoreError::invalid_file("the file is there twice").in_file(&file.path));
            }
        }
        let bytes = by_path
            .remove(project::PATH)
            .ok_or_else(|| missing(project::PATH))?;
        let info = project::parse(bytes).map_err(|e| e.in_file(project::PATH))?;

        let bytes = by_path
            .remove(units::PATH)
            .ok_or_else(|| missing(units::PATH))?;
        let units = units::parse(bytes).map_err(|e| e.in_file(units::PATH))?;
        if units.project != info.project {
            return Err(CoreError::invalid_file(format!(
                "belongs to the project {}, not {}",
                units.project, info.project
            ))
            .in_file(units::PATH));
        }
        info.validate_setup(units.dataset.fields())
            .map_err(|e| e.in_file(project::PATH))?;

        let mut coders = BTreeMap::new();
        for (path, bytes) in by_path {
            let id = coder::of_path(path).ok_or_else(|| {
                CoreError::invalid_file(format!("{:?} is not part of a project", truncate(path)))
            })?;
            let doc =
                coder::parse(bytes, &info.project, &units.dataset).map_err(|e| e.in_file(path))?;
            if doc.coder != id {
                return Err(
                    CoreError::invalid_file(format!("holds the work of {}", doc.coder))
                        .in_file(path),
                );
            }
            coders.insert(id, doc);
        }
        Ok(Self {
            info,
            dataset: units.dataset,
            coders,
        })
    }

    /// The files, `project.json` first. The same project always gives the same bytes.
    pub fn files(&self) -> Vec<ProjectFile> {
        let mut files = vec![
            ProjectFile {
                path: project::PATH.to_owned(),
                bytes: project::write(&self.info),
            },
            ProjectFile {
                path: units::PATH.to_owned(),
                bytes: units::write(&self.info.project, &self.dataset),
            },
        ];
        files.extend(self.coders.values().map(coder::file));
        files
    }
}
