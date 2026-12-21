//! Which versions a project's files are in, and what someone opening it should be told
//! before this app converts them (`docs/VERSIONING.md`, SPEC §2.6).

use serde::Serialize;

use crate::format::history;
use crate::format::version::{FORMAT_VERSION, FileVersion};

/// One readable file of the project and its version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct FileVersionInfo {
    /// Its path in the project folder, or the name it was read under.
    pub name: String,
    #[cfg_attr(feature = "typegen", ts(type = "string"))]
    pub version: FileVersion,
}

/// Something converting a file could not carry over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct FileLoss {
    pub name: String,
    pub what: String,
}

/// What a major release changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ReleaseNotes {
    #[cfg_attr(feature = "typegen", ts(type = "string"))]
    pub version: FileVersion,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Compatibility {
    /// This app's version.
    pub app: String,
    /// The version of the files this app writes.
    #[cfg_attr(feature = "typegen", ts(type = "string"))]
    pub current: FileVersion,
    /// The oldest version among the project's readable files.
    #[cfg_attr(feature = "typegen", ts(type = "string"))]
    pub oldest: FileVersion,
    /// The major version of `oldest`.
    pub oldest_major: u64,
    /// Some file is from an earlier major version: this app converts it, and what changed
    /// is in `notes`.
    pub converts: bool,
    pub files: Vec<FileVersionInfo>,
    /// Every major release after `oldest`, oldest first.
    pub notes: Vec<ReleaseNotes>,
    pub losses: Vec<FileLoss>,
}

/// The report for files of the given versions, each with what converting it lost.
pub fn report(files: Vec<(String, FileVersion, Vec<String>)>) -> Compatibility {
    let oldest = files
        .iter()
        .map(|(_, v, _)| *v)
        .min()
        .unwrap_or(FORMAT_VERSION);
    let losses = files
        .iter()
        .flat_map(|(name, _, lost)| {
            lost.iter().map(|what| FileLoss {
                name: name.clone(),
                what: what.clone(),
            })
        })
        .collect();
    Compatibility {
        app: crate::VERSION.to_owned(),
        current: FORMAT_VERSION,
        oldest,
        oldest_major: oldest.major(),
        converts: oldest.major() < FORMAT_VERSION.major(),
        files: files
            .into_iter()
            .map(|(name, version, _)| FileVersionInfo { name, version })
            .collect(),
        notes: history::breaking_since(oldest)
            .into_iter()
            .map(|r| ReleaseNotes {
                version: r.version,
                notes: r.notes.iter().map(|n| (*n).to_owned()).collect(),
            })
            .collect(),
        losses,
    }
}
