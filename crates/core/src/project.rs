//! A project as its files hold it (FORMATS §5.1): all of them read, checked and kept together.

use std::collections::BTreeMap;

use crate::data::Data;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::ProjectFile;
use crate::format::batch;
use crate::format::coder::{self, CoderDoc};
use crate::format::project::{self, ProjectJson};
use crate::ids::{CoderId, truncate};

/// Every file of a project. It is only read from valid files, so the files it gives can be
/// read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// `project.json`.
    pub info: ProjectJson,
    /// `data/`: every batch of units.
    pub data: Data,
    /// Each coder's file.
    pub coders: BTreeMap<CoderId, CoderDoc>,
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
        let bytes = by_path.remove(project::PATH).ok_or_else(|| {
            CoreError::invalid_file(format!("the project has no {}", project::PATH))
        })?;
        let info = project::parse(bytes).map_err(|e| e.in_file(project::PATH))?;

        let mut batches = Vec::new();
        let mut of_coders = Vec::new();
        for (path, bytes) in by_path {
            if let Some(id) = batch::of_path(path) {
                let batch = batch::parse(bytes).map_err(|e| e.in_file(path))?;
                if batch.project != info.project {
                    let why = format!(
                        "belongs to the project {}, not {}",
                        batch.project, info.project
                    );
                    return Err(CoreError::new(ErrorCode::WrongProject, why).in_file(path));
                }
                if batch.id != id {
                    return Err(
                        CoreError::invalid_file(format!("holds the batch {}", batch.id))
                            .in_file(path),
                    );
                }
                batches.push(batch);
            } else if let Some(id) = coder::of_path(path) {
                of_coders.push((path, id, bytes));
            } else {
                return Err(CoreError::invalid_file(format!(
                    "{:?} is not part of a project",
                    truncate(path)
                )));
            }
        }
        let data = Data::new(batches)?;
        info.validate_setup(data.all().fields())
            .map_err(|e| e.in_file(project::PATH))?;

        let mut coders = BTreeMap::new();
        for (path, id, bytes) in of_coders {
            let doc = coder::parse(bytes, &info.project, &data).map_err(|e| e.in_file(path))?;
            if doc.coder != id {
                return Err(
                    CoreError::invalid_file(format!("holds the work of {}", doc.coder))
                        .in_file(path),
                );
            }
            coders.insert(id, doc);
        }
        coder::check_comment_ids(&coders)?;
        Ok(Self { info, data, coders })
    }

    /// The files, `project.json` first. The same project always gives the same bytes.
    pub fn files(&self) -> Vec<ProjectFile> {
        let mut files = vec![ProjectFile {
            path: project::PATH.to_owned(),
            bytes: project::write(&self.info),
        }];
        files.extend(self.data.batches().iter().map(batch::file));
        files.extend(self.coders.values().map(coder::file));
        files
    }
}
