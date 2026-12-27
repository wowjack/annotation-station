//! `export.json` (FORMATS §9): whose copy of a project a `.zip` is, and from when. It is in the
//! `.zip` only, not part of the project.

use serde::Deserialize;

use super::json::{present, push_string};
use super::{FORMAT_VERSION, OLDEST_PROJECT, parse_versioned};
use crate::error::{CoreError, Result};
use crate::ids::{CoderId, ProjectId};
use crate::model::MAX_TIME_MS;

/// Where it is in the `.zip`.
pub const PATH: &str = "export.json";

/// Who made a copy of a project, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub project: ProjectId,
    /// `None` if nobody had said who they are.
    pub by: Option<CoderId>,
    /// ms since the Unix epoch, by the clock of the computer it was made on.
    pub exported: u64,
    /// App version that made it.
    pub app: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: serde::de::IgnoredAny,
    project: ProjectId,
    #[serde(default, deserialize_with = "present")]
    by: Option<CoderId>,
    exported: u64,
    app: String,
}

/// Strict parse.
pub fn parse(bytes: &[u8]) -> Result<Origin> {
    let raw: Raw = parse_versioned(bytes, "export", OLDEST_PROJECT)?;
    if !(1..=MAX_TIME_MS).contains(&raw.exported) {
        return Err(CoreError::invalid_file(format!(
            "\"exported\" must be a time between 1 and {MAX_TIME_MS} ms"
        )));
    }
    if raw.app.is_empty() {
        return Err(CoreError::invalid_file("\"app\" must not be empty"));
    }
    Ok(Origin {
        project: raw.project,
        by: raw.by,
        exported: raw.exported,
        app: raw.app,
    })
}

/// The file's bytes, one member per line.
pub fn write(origin: &Origin) -> Vec<u8> {
    let mut out = format!(
        "{{\n  \"format\": \"annotation-station/export\",\n  \"version\": \"{FORMAT_VERSION}\",\n  \"project\": "
    );
    push_string(&mut out, origin.project.as_str());
    if let Some(by) = &origin.by {
        out.push_str(",\n  \"by\": ");
        push_string(&mut out, by.as_str());
    }
    out.push_str(&format!(
        ",\n  \"exported\": {},\n  \"app\": ",
        origin.exported
    ));
    push_string(&mut out, &origin.app);
    out.push_str("\n}\n");
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    const EXAMPLE: &str = r#"{
  "format": "annotation-station/export",
  "version": "3.0",
  "project": "p_4f8k2m9x1q",
  "by": "alex-7f3a",
  "exported": 1796401400000,
  "app": "3.0.0"
}
"#;

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let origin = parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(origin.exported, 1_796_401_400_000);
        assert_eq!(String::from_utf8(write(&origin)).unwrap(), EXAMPLE);

        let nobody = EXAMPLE.replace("  \"by\": \"alex-7f3a\",\n", "");
        let origin = parse(nobody.as_bytes()).unwrap();
        assert_eq!(origin.by, None);
        assert_eq!(String::from_utf8(write(&origin)).unwrap(), nobody);
    }

    #[test]
    fn every_validation_rule_rejects() {
        for (from, to, expected) in [
            (r#""app": "3.0.0""#, r#""app": """#, "\"app\""),
            (
                r#""app": "3.0.0""#,
                r#""app": "3.0.0", "x": 1"#,
                "unknown field",
            ),
            ("1796401400000", "0", "\"exported\""),
            ("1796401400000", "-1", "invalid value"),
            ("alex-7f3a", "Alex", "not a valid coder id"),
            (r#""alex-7f3a""#, "null", "invalid type"),
            ("p_4f8k2m9x1q", "p_1", "not a valid project id"),
            ("/export", "/project", "of kind"),
        ] {
            assert!(EXAMPLE.contains(from), "{from}");
            let err = parse(EXAMPLE.replacen(from, to, 1).as_bytes()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidFile, "{to}");
            assert!(err.message.contains(expected), "{}", err.message);
        }
    }

    #[test]
    fn every_truncation_and_changed_byte_is_read_or_refused() {
        for end in 0..EXAMPLE.len() - 1 {
            assert!(parse(&EXAMPLE.as_bytes()[..end]).is_err(), "{end} bytes");
        }
        for at in 0..EXAMPLE.len() {
            let mut bytes = EXAMPLE.as_bytes().to_vec();
            for byte in [0, b'"', b'9', 0xff] {
                bytes[at] = byte;
                let _ = parse(&bytes);
            }
        }
    }
}
