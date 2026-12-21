//! Project files: strict parsers and writers (FORMATS §1–§4).

pub mod codebook_file;
pub mod coder;
pub mod history;
pub mod migrate;
pub mod project;
pub mod units;
pub mod version;

pub mod json;

use serde::Deserialize;

use crate::error::{CoreError, ErrorCode, Result};

pub use version::{FORMAT_VERSION, FileVersion};

/// A file of a project and where it goes: a path relative to the project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// A file read, with the version it was in and what converting it lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read<T> {
    pub doc: T,
    pub version: FileVersion,
    /// What could not be carried over from an older version, in plain words.
    pub losses: Vec<String>,
}

/// Checks `format` and `version` before anything else (FORMATS §1.2). `last_legacy` is the
/// highest number this kind of file had before 2.0.
pub(crate) fn check_header(bytes: &[u8], kind: &str, last_legacy: u64) -> Result<FileVersion> {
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
    let version = match header.version {
        Some(serde_json::Value::Number(n)) => n
            .as_u64()
            .filter(|n| (1..=last_legacy).contains(n))
            .map(FileVersion::Legacy),
        Some(serde_json::Value::String(s)) => FileVersion::parse_release(&s),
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
        Some(v) => Ok(v),
        None => Err(CoreError::invalid_file(format!(
            "the \"version\" member must be \"major.minor\", such as {}, or a number from \
             1 to {last_legacy}",
            FORMAT_VERSION.to_json()
        ))),
    }
}

/// Parses `bytes` as `T`, the current shape of a kind of file, after the header check and
/// any conversion from an older version (FORMATS §1.2). Errors are `invalid_file`, or
/// `newer_version`.
pub(crate) fn parse_versioned<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    kind: &str,
    conversion: &migrate::Conversion,
) -> Result<Read<T>> {
    let version = check_header(bytes, kind, conversion.last_legacy)?;
    let invalid = |e: serde_json::Error| CoreError::invalid_file(e.to_string());
    if !conversion.applies(version) {
        let doc = serde_json::from_slice(bytes).map_err(invalid)?;
        return Ok(Read {
            doc,
            version,
            losses: Vec::new(),
        });
    }
    let (value, losses) = conversion.run(bytes, version)?;
    let doc = serde_json::from_value(value).map_err(invalid)?;
    Ok(Read {
        doc,
        version,
        losses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_checked_first() {
        let ok = br#"{"format":"annotation-station/units","version":1}"#;
        assert_eq!(
            check_header(ok, "units", 1).unwrap(),
            FileVersion::Legacy(1)
        );
        let ok = br#"{"format":"annotation-station/units","version":"2.0"}"#;
        assert_eq!(check_header(ok, "units", 1).unwrap(), FORMAT_VERSION);

        let cases: [(&[u8], ErrorCode, &str); 10] = [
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
                br#"{"format":"annotation-station/units","version":"2.9","x":0}"#,
                ErrorCode::NewerVersion,
                "saved by Annotation Station 2.9, which is newer",
            ),
            (
                br#"{"format":"annotation-station/units","version":"3.0"}"#,
                ErrorCode::NewerVersion,
                "newer",
            ),
            // A number that no version 1 app wrote for this kind of file.
            (
                br#"{"format":"annotation-station/units","version":2}"#,
                ErrorCode::InvalidFile,
                "\"major.minor\"",
            ),
            (
                br#"{"format":"annotation-station/units","version":0}"#,
                ErrorCode::InvalidFile,
                "a number from 1 to 1",
            ),
            (
                br#"{"format":"annotation-station/units","version":"1.0"}"#,
                ErrorCode::InvalidFile,
                "\"major.minor\"",
            ),
        ];
        for (bytes, code, text) in cases {
            let err = check_header(bytes, "units", 1).unwrap_err();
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
