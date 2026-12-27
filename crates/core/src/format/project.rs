//! `project.json` (FORMATS §2): written once at project creation.

use serde::Deserialize;

use super::json::{present, push_string, spaced};
use super::{FORMAT_VERSION, OLDEST_PROJECT, parse_versioned};
use crate::error::{CoreError, Result};
use crate::ids::ProjectId;
use crate::setup::Setup;

pub use crate::model::MAX_TIME_MS;

/// Where it is in the project folder.
pub const PATH: &str = "project.json";

/// Project name length in characters (FORMATS §1.6).
pub const MAX_NAME_CHARS: usize = 200;

/// A parsed `project.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectJson {
    pub project: ProjectId,
    pub name: String,
    /// Creation time, ms since the Unix epoch.
    pub created: u64,
    /// App version that created the project.
    pub app: String,
    /// What each column of the data is for. Coders change it in their own files. `None`
    /// if the file does not say.
    pub setup: Option<Setup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: serde::de::IgnoredAny,
    project: ProjectId,
    name: String,
    created: u64,
    app: String,
    #[serde(default, deserialize_with = "present")]
    setup: Option<Setup>,
}

impl ProjectJson {
    /// The rules of FORMATS §2 beyond the shape of the JSON.
    pub fn validate(&self) -> Result<()> {
        check_name(&self.name).map_err(|e| CoreError::invalid_file(e.message))?;
        if !(1..=MAX_TIME_MS).contains(&self.created) {
            return Err(CoreError::invalid_file(format!(
                "\"created\" must be a time between 1 and {MAX_TIME_MS} ms"
            )));
        }
        if self.app.is_empty() {
            return Err(CoreError::invalid_file("\"app\" must not be empty"));
        }
        Ok(())
    }

    /// The rules of SPEC §6.1, which need the project's fields.
    pub fn validate_setup(&self, fields: &[String]) -> Result<()> {
        let checked = self.setup.as_ref().map_or(Ok(()), |s| s.validate(fields));
        checked.map_err(|e| CoreError::invalid_file(format!("\"setup\": {}", e.message)))
    }
}

/// A project name: 1–200 characters, no control characters.
pub fn check_name(name: &str) -> Result<()> {
    let chars = name.chars().count();
    if chars == 0 || chars > MAX_NAME_CHARS || name.trim().is_empty() {
        return Err(CoreError::invalid_request(format!(
            "a project name must be 1–{MAX_NAME_CHARS} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(CoreError::invalid_request(
            "a project name must not contain line breaks, tabs or other control characters",
        ));
    }
    Ok(())
}

/// Strict parse.
pub fn parse(bytes: &[u8]) -> Result<ProjectJson> {
    let raw: Raw = parse_versioned(bytes, "project", OLDEST_PROJECT)?;
    let project = ProjectJson {
        project: raw.project,
        name: raw.name,
        created: raw.created,
        app: raw.app,
        setup: raw.setup,
    };
    project.validate()?;
    Ok(project)
}

/// The file's bytes: objects one member per line; lists and the parts of the setup on one line
/// (FORMATS §2).
pub fn write(p: &ProjectJson) -> Vec<u8> {
    let mut out = String::new();
    out.push_str("{\n  \"format\": \"annotation-station/project\",\n");
    out.push_str(&format!("  \"version\": \"{FORMAT_VERSION}\",\n"));
    out.push_str("  \"project\": ");
    push_string(&mut out, p.project.as_str());
    out.push_str(",\n  \"name\": ");
    push_string(&mut out, &p.name);
    out.push_str(&format!(",\n  \"created\": {},\n  \"app\": ", p.created));
    push_string(&mut out, &p.app);
    if let Some(setup) = &p.setup {
        push_setup(&mut out, setup);
    }
    out.push_str("\n}\n");
    out.into_bytes()
}

fn push_setup(out: &mut String, setup: &Setup) {
    let Setup {
        group_by,
        order,
        show,
        codes,
        layout,
        page_size,
        filters,
    } = setup;
    let show: Vec<String> = show
        .iter()
        .map(|f| format!("      {}", spaced(f)))
        .collect();
    out.push_str(&format!(
        ",\n  \"setup\": {{\n    \"group_by\": {},\n    \"order\": {},\n    \"show\": [\n{}\n    ],\n",
        spaced(group_by),
        spaced(order),
        show.join(",\n")
    ));
    out.push_str(&format!(
        "    \"codes\": {},\n    \"layout\": {},\n    \"page_size\": {}",
        spaced(codes),
        spaced(layout),
        spaced(page_size)
    ));
    if !filters.is_empty() {
        out.push_str(&format!(",\n    \"filters\": {}", spaced(filters)));
    }
    out.push_str("\n  }");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use proptest::prelude::*;

    const EXAMPLE: &str = r#"{
  "format": "annotation-station/project",
  "version": "3.0",
  "project": "p_4f8k2m9x1q",
  "name": "Intro CS reflections, Fall 2026",
  "created": 1796400000000,
  "app": "3.0.0",
  "setup": {
    "group_by": ["question", "ResponseId"],
    "order": {"kind": "sorted", "keys": [{"field": "ResponseId", "descending": false}]},
    "show": [
      {"field": "condition", "renderer": "text", "options": {}, "table": true},
      {"field": "response", "renderer": "code", "options": {"language": "rust"}, "table": false}
    ],
    "codes": {"field": "labels", "separator": ",", "label": "Suggested", "names": {}},
    "layout": "focus",
    "page_size": 50,
    "filters": [{"kind": "disagreement"}, {"kind": "coded", "by": "consensus", "coded": false}]
  }
}
"#;

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let p = parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(p.name, "Intro CS reflections, Fall 2026");
        assert_eq!(String::from_utf8(write(&p)).unwrap(), EXAMPLE);
    }

    #[test]
    fn the_setup_is_checked_against_the_fields_of_the_data() {
        let p = parse(EXAMPLE.as_bytes()).unwrap();
        let mut fields: Vec<String> = ["ResponseId", "condition", "question", "response", "labels"]
            .map(String::from)
            .to_vec();
        p.validate_setup(&fields).unwrap();
        fields.retain(|f| f != "question");
        let err = p.validate_setup(&fields).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidFile);
        assert!(
            err.message.starts_with("\"setup\": ") && err.message.contains("question"),
            "{}",
            err.message
        );
    }

    #[test]
    fn a_project_without_a_setup_round_trips() {
        let mut p = parse(EXAMPLE.as_bytes()).unwrap();
        p.setup = None;
        let text = String::from_utf8(write(&p)).unwrap();
        assert!(text.ends_with("  \"app\": \"3.0.0\"\n}\n"), "{text}");
        assert_eq!(parse(text.as_bytes()).unwrap(), p);
    }

    #[test]
    fn every_validation_rule_rejects() {
        let cases = [
            (
                r#""app": "3.0.0","#,
                r#""app": "3.0.0", "extra": 1,"#,
                "unknown field",
            ),
            (
                r#""project": "p_4f8k2m9x1q""#,
                r#""project": "p_4F8K2M9X1Q""#,
                "not a valid project id",
            ),
            (
                r#""name": "Intro CS reflections, Fall 2026""#,
                r#""name": """#,
                "project name",
            ),
            (
                r#""name": "Intro CS reflections, Fall 2026""#,
                r#""name": "a\nb""#,
                "control characters",
            ),
            (
                r#""created": 1796400000000"#,
                r#""created": 0"#,
                "\"created\"",
            ),
            (r#""app": "3.0.0""#, r#""app": """#, "\"app\""),
            (
                r#""created": 1796400000000"#,
                r#""created": -1"#,
                "invalid value",
            ),
            (
                r#""codes": {"field": "labels", "separator": ",", "label": "Suggested", "names": {}},"#,
                "",
                "missing field",
            ),
            (
                r#""names": {}"#,
                r#""names": {"Joy": "g_2b7d9k3mzz"}"#,
                "not a valid code id",
            ),
            (
                r#""table": true"#,
                r#""table": true, "x": 1"#,
                "unknown field",
            ),
            (
                r#""layout": "focus""#,
                r#""layout": "grid""#,
                "unknown variant",
            ),
        ];
        for (from, to, expected) in cases {
            assert!(EXAMPLE.contains(from), "{from}");
            let bad = EXAMPLE.replacen(from, to, 1);
            let err = parse(bad.as_bytes()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidFile, "{bad}");
            assert!(
                err.message.contains(expected),
                "{expected:?} not in {:?}",
                err.message
            );
        }
    }

    #[test]
    fn every_truncation_is_rejected() {
        for end in 0..EXAMPLE.len() - 1 {
            assert!(
                parse(&EXAMPLE.as_bytes()[..end]).is_err(),
                "prefix of {end} bytes"
            );
        }
    }

    proptest! {
        #[test]
        fn arbitrary_names_round_trip(name in "[^\\p{Cc}]{1,200}") {
            prop_assume!(!name.trim().is_empty());
            let mut p = parse(EXAMPLE.as_bytes()).unwrap();
            p.name = name;
            let bytes = write(&p);
            prop_assert_eq!(parse(&bytes).unwrap(), p);
        }

        #[test]
        fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
            let _ = parse(&bytes);
        }

        #[test]
        fn mutated_files_never_panic(at in 0usize..EXAMPLE.len(), byte in any::<u8>()) {
            let mut bytes = EXAMPLE.as_bytes().to_vec();
            bytes[at] = byte;
            let _ = parse(&bytes);
        }
    }
}
