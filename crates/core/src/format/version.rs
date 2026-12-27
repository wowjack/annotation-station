//! The version of the formats a file is in (FORMATS §1.2, `docs/VERSIONING.md`).

use std::fmt;

/// The app release that last changed the formats, as `major.minor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FormatVersion {
    pub major: u64,
    pub minor: u64,
}

/// The version this build writes. It is never above the app's own version, and its major
/// is always the app's major.
pub const FORMAT_VERSION: FormatVersion = FormatVersion { major: 2, minor: 0 };

/// The oldest version of a project this build opens.
pub const OLDEST_PROJECT: FormatVersion = FormatVersion { major: 2, minor: 0 };

impl FormatVersion {
    /// Reads `"major.minor"`: digits only, no leading zeros. `None` if it is anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let number = |s: &str| -> Option<u64> {
            let plain = !s.is_empty()
                && s.bytes().all(|b| b.is_ascii_digit())
                && (s == "0" || !s.starts_with('0'));
            if plain { s.parse().ok() } else { None }
        };
        let (major, minor) = text.split_once('.')?;
        Some(Self {
            major: number(major)?,
            minor: number(minor)?,
        })
    }
}

impl fmt::Display for FormatVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_in_release_order() {
        let r = |major, minor| FormatVersion { major, minor };
        let order = [r(2, 0), r(2, 1), r(2, 10), r(3, 0)];
        assert!(order.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(r(2, 10).to_string(), "2.10");
    }

    #[test]
    fn version_strings_are_strict() {
        let expected = FormatVersion {
            major: 2,
            minor: 10,
        };
        assert_eq!(FormatVersion::parse("2.10"), Some(expected));
        for bad in [
            "2", "2.", ".1", "02.0", "2.01", "2.0.0", "2.x", " 2.0", "2.-1", "",
        ] {
            assert_eq!(FormatVersion::parse(bad), None, "{bad}");
        }
    }

    /// The release checklist of `docs/VERSIONING.md`: the format version follows the app's.
    #[test]
    fn format_version_belongs_to_this_release() {
        let app: Vec<u64> = crate::VERSION
            .split('.')
            .map(|p| p.parse().unwrap())
            .collect();
        let FormatVersion { major, minor } = FORMAT_VERSION;
        assert_eq!(major, app[0], "the format's major must be the app's major");
        assert!(
            minor <= app[1],
            "the format version must not be above the app's"
        );
    }
}
