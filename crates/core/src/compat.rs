//! Which versions a project's files are in, and what someone opening it should be told
//! before this app converts them (`docs/VERSIONING.md`, SPEC §3.8).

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
    /// A coder file from an earlier major version.
    pub converts: bool,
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
    pub current_major: u64,
    /// The oldest version among the project's readable files.
    #[cfg_attr(feature = "typegen", ts(type = "string"))]
    pub oldest: FileVersion,
    /// The major version of `oldest`.
    pub oldest_major: u64,
    /// A coder file is from an earlier major version: this app converts it when it writes
    /// it, and what changed is in `notes`. `project.json` and `data/units.json` are never
    /// written, so they alone convert nothing.
    pub converts: bool,
    pub files: Vec<FileVersionInfo>,
    /// If it converts: every major release after the oldest coder file's, oldest first.
    pub notes: Vec<ReleaseNotes>,
    pub losses: Vec<FileLoss>,
}

/// A file's name, version and what converting it lost.
pub type FileRead = (String, FileVersion, Vec<String>);

/// The report for the project's own files (`project.json`, `data/units.json`) and its coder
/// files.
pub fn report(project: Vec<FileRead>, coders: Vec<FileRead>) -> Compatibility {
    let oldest_coder = coders
        .iter()
        .map(|(_, v, _)| *v)
        .min()
        .unwrap_or(FORMAT_VERSION);
    let earlier = |version: FileVersion| version.major() < FORMAT_VERSION.major();
    let converts = earlier(oldest_coder);
    let mut files = Vec::new();
    let mut losses = Vec::new();
    let own = project.into_iter().map(|file| (file, false));
    for ((name, version, lost), coder) in own.chain(coders.into_iter().map(|file| (file, true))) {
        losses.extend(lost.into_iter().map(|what| FileLoss {
            name: name.clone(),
            what,
        }));
        files.push(FileVersionInfo {
            name,
            version,
            converts: coder && earlier(version),
        });
    }
    let oldest = files.iter().map(|f| f.version).min();
    let oldest = oldest.unwrap_or(FORMAT_VERSION);
    Compatibility {
        app: crate::VERSION.to_owned(),
        current: FORMAT_VERSION,
        current_major: FORMAT_VERSION.major(),
        oldest,
        oldest_major: oldest.major(),
        converts,
        files,
        notes: (if converts {
            history::breaking_since(oldest_coder)
        } else {
            Vec::new()
        })
        .into_iter()
        .map(|r| ReleaseNotes {
            version: r.version,
            notes: r.notes.iter().map(|n| (*n).to_owned()).collect(),
        })
        .collect(),
        losses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, version: FileVersion) -> FileRead {
        (name.to_owned(), version, Vec::new())
    }

    #[test]
    fn only_coder_files_of_an_earlier_major_convert() {
        let old = FileVersion::Legacy(4);
        let none = report(Vec::new(), Vec::new());
        assert!(!none.converts && none.notes.is_empty());
        assert_eq!(none.oldest, FORMAT_VERSION);

        // Made with 1.x, every coder file since saved by this version: nothing to convert.
        let saved = report(
            vec![
                file("project.json", old),
                file("data/units.json", FileVersion::Legacy(1)),
            ],
            vec![file("coders/a.json", FORMAT_VERSION)],
        );
        assert_eq!(
            (saved.oldest, saved.oldest_major),
            (FileVersion::Legacy(1), 1)
        );
        assert!(!saved.converts && saved.notes.is_empty());
        assert!(saved.files.iter().all(|f| !f.converts));

        // No coder file yet: nothing to convert either.
        assert!(!report(vec![file("project.json", old)], Vec::new()).converts);

        // A coder file is one wherever it was read from, such as a file being imported.
        let one_old = report(
            vec![file("project.json", FORMAT_VERSION)],
            vec![
                file("coders/a.json", FORMAT_VERSION),
                (
                    "imported/coders/b.json".into(),
                    FileVersion::Legacy(5),
                    vec!["x".into()],
                ),
            ],
        );
        assert!(one_old.converts);
        assert_eq!(one_old.notes.len(), 1);
        assert_eq!(one_old.losses[0].name, "imported/coders/b.json");
        let converted: Vec<bool> = one_old.files.iter().map(|f| f.converts).collect();
        assert_eq!(converted, [false, false, true]);
    }
}
