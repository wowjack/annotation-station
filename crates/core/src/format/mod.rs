//! Project files: strict parsers and writers (FORMATS §1–§4).

pub mod batch;
pub mod codebook_file;
pub mod coder;
pub mod export;
pub mod project;
pub mod version;

pub mod json;

use serde::Deserialize;

use crate::error::{CoreError, ErrorCode, Result};

pub use version::{FORMAT_VERSION, FormatVersion, OLDEST_PROJECT};

/// A file of a project and where it goes: a path relative to the project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Checks `format` and `version` before anything else (FORMATS §1.2). `oldest` is the first
/// version whose files of this kind have the shape they have now.
pub(crate) fn check_header(bytes: &[u8], kind: &str, oldest: FormatVersion) -> Result<()> {
    #[derive(Deserialize)]
    struct Header {
        format: Option<serde_json::Value>,
        version: Option<serde_json::Value>,
    }
    // serde also accepts a struct written as an array; a project file is always an object.
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err(CoreError::invalid_file(
            "not an Annotation Station file (expected a JSON object)",
        ));
    }
    let header: Header = serde_json::from_slice(bytes)
        .map_err(|e| CoreError::invalid_file(format!("not valid JSON: {e}")))?;
    let expected = format!("annotation-station/{kind}");
    match header.format.as_ref().and_then(|f| f.as_str()) {
        Some(f) if f == expected => {}
        Some(f) if f.starts_with("annotation-station/") => {
            return Err(CoreError::invalid_file(format!(
                "this is an Annotation Station file of kind {:?}, not {kind:?}",
                crate::ids::truncate(f.trim_start_matches("annotation-station/"))
            )));
        }
        _ => return Err(CoreError::invalid_file("not an Annotation Station file")),
    }
    let version = match header.version {
        // Apps before 2.0 counted the versions of each kind of file.
        Some(serde_json::Value::Number(n)) if n.as_u64().is_some_and(|n| n > 0) => {
            Some(FormatVersion { major: 1, minor: 0 })
        }
        Some(serde_json::Value::String(s)) => FormatVersion::parse(&s),
        _ => None,
    };
    match version {
        Some(v) if v > FORMAT_VERSION => Err(CoreError::new(
            ErrorCode::NewerVersion,
            format!(
                "saved by Annotation Station {v}, which is newer than this one ({}); reload \
                 the page to get the latest version",
                crate::VERSION
            ),
        )),
        Some(v) if v < oldest => Err(CoreError::new(
            ErrorCode::OlderVersion,
            format!(
                "saved by Annotation Station {}, whose files this version ({}) cannot open",
                if v.major == 1 {
                    "1.x".to_owned()
                } else {
                    v.to_string()
                },
                crate::VERSION
            ),
        )),
        Some(_) => Ok(()),
        None => Err(CoreError::invalid_file(format!(
            "the \"version\" member must be \"major.minor\", such as \"{FORMAT_VERSION}\""
        ))),
    }
}

/// Parses `bytes` as `T`, the shape of a kind of file, after the header check. Errors are
/// `invalid_file`, `newer_version` or `older_version`.
pub(crate) fn parse_versioned<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    kind: &str,
    oldest: FormatVersion,
) -> Result<T> {
    check_header(bytes, kind, oldest)?;
    serde_json::from_slice(bytes).map_err(|e| CoreError::invalid_file(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_checked_first() {
        let data = |version: &str| {
            format!(r#"{{"format":"annotation-station/data","version":{version},"x":0}}"#)
        };
        let check = |text: &str, oldest| check_header(text.as_bytes(), "data", oldest);
        check(&data(&format!("\"{FORMAT_VERSION}\"")), OLDEST_PROJECT).unwrap();

        let kind = |format: &str| format!(r#"{{"format":"{format}","version":"3.0"}}"#);
        let cases = [
            ("{".to_owned(), ErrorCode::InvalidFile, "not valid JSON"),
            (
                r#"["annotation-station/data", "3.0"]"#.to_owned(),
                ErrorCode::InvalidFile,
                "expected a JSON object",
            ),
            (
                r#"{"version":"3.0"}"#.to_owned(),
                ErrorCode::InvalidFile,
                "not an Annotation Station file",
            ),
            (kind("other"), ErrorCode::InvalidFile, "not an Annotation"),
            (
                kind("annotation-station/coder"),
                ErrorCode::InvalidFile,
                "of kind \"coder\"",
            ),
            (
                data("\"99.0\""),
                ErrorCode::NewerVersion,
                "saved by Annotation Station 99.0, which is newer",
            ),
            (data("1"), ErrorCode::OlderVersion, "Annotation Station 1.x"),
            (data("5"), ErrorCode::OlderVersion, "Annotation Station 1.x"),
            (
                data("\"2.0\""),
                ErrorCode::OlderVersion,
                "Annotation Station 2.0",
            ),
            (data("0"), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("-1"), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("3.0"), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("\"3\""), ErrorCode::InvalidFile, "\"major.minor\""),
            (data("null"), ErrorCode::InvalidFile, "\"major.minor\""),
        ];
        for (text, code, expected) in cases {
            let err = check(&text, OLDEST_PROJECT).unwrap_err();
            assert_eq!(err.code, code, "{text}");
            assert!(err.message.contains(expected), "{text} → {}", err.message);
        }
        // A kind of file that never changed is read from every version.
        let first = FormatVersion { major: 1, minor: 0 };
        for version in ["1", "\"2.0\"", "\"3.0\""] {
            check(&data(version), first).unwrap();
        }
    }
}
