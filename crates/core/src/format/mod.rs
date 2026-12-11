//! Project files: strict parsers and writers (FORMATS §1–§4).

pub mod codebook_file;
pub mod coder;
pub mod project;
pub mod units;

pub mod json;

use serde::Deserialize;

use crate::error::{CoreError, ErrorCode, Result};

/// The version of every format that has not changed since the first one. `project.json`
/// and coder files have their own ([`project::VERSION`], [`coder::VERSION`]).
pub const VERSION: u64 = 1;

/// A file of a project and where it goes: a path relative to the project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Checks `format` and `version` before anything else (FORMATS §1.2). `newest` is the
/// highest version of this kind of file that this build reads.
pub(crate) fn check_header(bytes: &[u8], kind: &str, newest: u64) -> Result<()> {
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
                f.trim_start_matches("annotation-station/")
            )));
        }
        _ => return Err(CoreError::invalid_file("not an Annotation Station file")),
    }
    match header.version.as_ref().and_then(|v| v.as_u64()) {
        Some(v) if (1..=newest).contains(&v) => Ok(()),
        Some(v) if v > newest => Err(CoreError::new(
            ErrorCode::NewerVersion,
            format!("written by a newer version of the app (format version {v}); reload the app"),
        )),
        _ => Err(CoreError::invalid_file(
            "the \"version\" member must be a positive integer",
        )),
    }
}

/// Parses `bytes` as `T` after the header check, mapping errors to `invalid_file`.
pub(crate) fn parse_strict<'a, T: Deserialize<'a>>(
    bytes: &'a [u8],
    kind: &str,
    newest: u64,
) -> Result<T> {
    check_header(bytes, kind, newest)?;
    serde_json::from_slice(bytes).map_err(|e| CoreError::invalid_file(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_checked_first() {
        let ok = br#"{"format":"annotation-station/units","version":1}"#;
        assert!(check_header(ok, "units", VERSION).is_ok());

        let cases: [(&[u8], ErrorCode, &str); 7] = [
            (b"{", ErrorCode::InvalidFile, "not valid JSON"),
            (
                br#"["annotation-station/units", 1]"#,
                ErrorCode::InvalidFile,
                "expected a JSON object",
            ),
            (
                br#"{"version":1}"#,
                ErrorCode::InvalidFile,
                "not an Annotation Station file",
            ),
            (
                br#"{"format":"other","version":1}"#,
                ErrorCode::InvalidFile,
                "not an Annotation",
            ),
            (
                br#"{"format":"annotation-station/coder","version":1}"#,
                ErrorCode::InvalidFile,
                "of kind \"coder\"",
            ),
            (
                br#"{"format":"annotation-station/units","version":2,"x":0}"#,
                ErrorCode::NewerVersion,
                "newer version",
            ),
            (
                br#"{"format":"annotation-station/units","version":0}"#,
                ErrorCode::InvalidFile,
                "positive integer",
            ),
        ];
        for (bytes, code, text) in cases {
            let err = check_header(bytes, "units", VERSION).unwrap_err();
            assert_eq!(err.code, code, "{}", String::from_utf8_lossy(bytes));
            assert!(
                err.message.contains(text),
                "{} → {}",
                String::from_utf8_lossy(bytes),
                err.message
            );
        }
    }
}
