//! What each release changed in the formats, as told to someone opening an older project
//! (`docs/VERSIONING.md`).

#[cfg(doc)]
use super::version::FORMAT_VERSION;
use super::version::FileVersion;

/// A release that changed the formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    pub version: FileVersion,
    /// What changed, in plain words, for the people using the app. A major release lists
    /// everything that may look or work differently in a project made before it.
    pub notes: &'static [&'static str],
}

/// Every release that changed the formats, oldest first. The last one is
/// [`FORMAT_VERSION`].
pub const HISTORY: &[Release] = &[Release {
    version: FileVersion::Release { major: 2, minor: 0 },
    notes: &[
        "Project files now say which version of Annotation Station saved them.",
        "Annotation Station 1.x cannot open a file once version 2 has saved it, so \
         everyone working on this project needs version 2 or later. Reloading the page \
         gets the latest version.",
    ],
}];

/// The releases with a higher major than `version`'s: what someone opening a file of that
/// version should be told.
pub fn breaking_since(version: FileVersion) -> Vec<Release> {
    HISTORY
        .iter()
        .filter(|r| r.version.major() > version.major() && r.version.major() > 1)
        .filter(|r| matches!(r.version, FileVersion::Release { minor: 0, .. }))
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::version::FORMAT_VERSION;

    #[test]
    fn history_ends_at_the_current_version() {
        assert_eq!(HISTORY.last().map(|r| r.version), Some(FORMAT_VERSION));
        assert!(HISTORY.windows(2).all(|w| w[0].version < w[1].version));
        assert!(HISTORY.iter().all(|r| !r.notes.is_empty()));
        // Every major version has a release note of its own.
        for major in 2..=FORMAT_VERSION.major() {
            assert!(
                HISTORY
                    .iter()
                    .any(|r| r.version == FileVersion::Release { major, minor: 0 }),
                "no notes for {major}.0"
            );
        }
    }

    #[test]
    fn only_later_majors_are_told() {
        assert_eq!(breaking_since(FileVersion::Legacy(5)).len(), 1);
        assert!(breaking_since(FORMAT_VERSION).is_empty());
    }
}
