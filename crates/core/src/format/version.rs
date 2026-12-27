//! Which version of the formats a file is in (FORMATS §1.2, `docs/VERSIONING.md`).

use std::fmt;

use serde::{Serialize, Serializer};

/// The version of the formats a file is written in.
///
/// The variants are in release order, so the derived order is the order of versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileVersion {
    /// Written by an app before 2.0: a number counted per kind of file.
    Legacy(u64),
    /// From 2.0 on: the app release that last changed the formats, `major.minor`.
    Release { major: u64, minor: u64 },
}

/// The version this build writes. It is never above the app's own version, and its major
/// is always the app's major.
pub const FORMAT_VERSION: FileVersion = FileVersion::Release { major: 2, minor: 0 };

impl FileVersion {
    /// The app's major version this file belongs to.
    pub fn major(self) -> u64 {
        match self {
            Self::Legacy(_) => 1,
            Self::Release { major, .. } => major,
        }
    }

    /// The `version` member as written: a number before 2.0, `"major.minor"` from then on.
    pub fn to_json(self) -> String {
        match self {
            Self::Legacy(n) => n.to_string(),
            Self::Release { major, minor } => format!("\"{major}.{minor}\""),
        }
    }

    /// Reads `"major.minor"`: digits only, no leading zeros, major at least 2. `None` if it
    /// is anything else.
    pub fn parse_release(text: &str) -> Option<Self> {
        let number = |s: &str| -> Option<u64> {
            let plain = !s.is_empty()
                && s.bytes().all(|b| b.is_ascii_digit())
                && (s == "0" || !s.starts_with('0'));
            if plain { s.parse().ok() } else { None }
        };
        let (major, minor) = text.split_once('.')?;
        let (major, minor) = (number(major)?, number(minor)?);
        (major >= 2).then_some(Self::Release { major, minor })
    }
}

/// `1.x` for every version before 2.0, else `major.minor`: the app versions that wrote it.
impl fmt::Display for FileVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Legacy(_) => f.write_str("1.x"),
            Self::Release { major, minor } => write!(f, "{major}.{minor}"),
        }
    }
}

/// As it is shown: see [`fmt::Display`].
impl Serialize for FileVersion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// The major of an app version such as `"2.0.0"`.
pub fn app_major(version: &str) -> Option<u64> {
    version.split('.').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_in_release_order() {
        let r = |major, minor| FileVersion::Release { major, minor };
        let order = [
            FileVersion::Legacy(1),
            FileVersion::Legacy(5),
            r(2, 0),
            r(2, 1),
            r(2, 10),
            r(3, 0),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(FileVersion::Legacy(4).to_string(), "1.x");
        assert_eq!(r(2, 10).to_string(), "2.10");
        assert_eq!(r(2, 1).to_json(), "\"2.1\"");
        assert_eq!(FileVersion::Legacy(3).major(), 1);
    }

    #[test]
    fn release_strings_are_strict() {
        assert_eq!(
            FileVersion::parse_release("2.10"),
            Some(FileVersion::Release {
                major: 2,
                minor: 10
            })
        );
        for bad in [
            "1.0", "0.3", "2", "2.", ".1", "02.0", "2.01", "2.0.0", "2.x", " 2.0", "2.-1",
        ] {
            assert_eq!(FileVersion::parse_release(bad), None, "{bad}");
        }
    }

    /// The release checklist of `docs/VERSIONING.md`: the format version follows the app's.
    #[test]
    fn format_version_belongs_to_this_release() {
        let app: Vec<u64> = crate::VERSION
            .split('.')
            .map(|p| p.parse().unwrap())
            .collect();
        let FileVersion::Release { major, minor } = FORMAT_VERSION else {
            panic!("the format version must be a release");
        };
        assert_eq!(major, app[0], "the format's major must be the app's major");
        assert!(
            minor <= app[1],
            "the format version must not be above the app's"
        );
    }
}
