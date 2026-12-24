//! `project.json` (FORMATS §2): written once at project creation.

use serde::{Deserialize, Serialize};

use super::json::{present, push_string, push_string_list, spaced, unique_map};
use super::{FORMAT_VERSION, Read, migrate, parse_versioned};
use crate::error::{CoreError, ErrorCode, Result};
use crate::ids::ProjectId;
use crate::options::{OptionValue, Options};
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
    pub import: ImportRecipe,
    /// What each column of the data is for. Coders change it in their own files. `None`
    /// if the file does not say, as in version 1.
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
    import: ImportRecipe,
    #[serde(default, deserialize_with = "present")]
    setup: Option<Setup>,
}

/// Which importer, with which options, read which source files, producing how many units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ImportRecipe {
    pub importer: String,
    /// Every option with a value, defaults included.
    #[serde(deserialize_with = "unique_map")]
    pub options: Options,
    pub sources: Vec<SourceInfo>,
    pub units: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SourceInfo {
    pub name: String,
    pub size: u64,
    /// Last modification time of the source file, ms since the Unix epoch.
    pub modified: u64,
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
        if self.import.sources.is_empty() {
            return Err(CoreError::invalid_file(
                "\"import.sources\" must not be empty",
            ));
        }
        if self.import.sources.iter().any(|s| s.modified > MAX_TIME_MS) {
            return Err(CoreError::invalid_file(format!(
                "a source's \"modified\" must be at most {MAX_TIME_MS} ms"
            )));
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
    read(bytes).map(|r| r.doc)
}

/// [`parse`], with the version the file was in and what converting it lost.
pub fn read(bytes: &[u8]) -> Result<Read<ProjectJson>> {
    let Read {
        doc: raw,
        version,
        losses,
    } = parse_versioned::<Raw>(bytes, "project", &migrate::project::CONVERSION)?;
    let project = ProjectJson {
        project: raw.project,
        name: raw.name,
        created: raw.created,
        app: raw.app,
        import: raw.import,
        setup: raw.setup,
    };
    project.validate()?;
    Ok(Read {
        doc: project,
        version,
        losses,
    })
}

/// Whether `a` is in a newer version of the formats than `b`. A damaged file is older than
/// any other; one from an app newer than this one is an error, as when it is opened.
pub fn is_newer(a: &[u8], b: &[u8]) -> Result<bool> {
    let version = |bytes| match read(bytes) {
        Ok(read) => Ok(Some(read.version)),
        Err(e) if e.code == ErrorCode::NewerVersion => Err(e),
        Err(_) => Ok(None),
    };
    Ok(version(a)? > version(b)?)
}

/// The file's bytes: objects one member per line; lists, the entries of `sources` and the
/// parts of the setup on one line (FORMATS §2).
pub fn write(p: &ProjectJson) -> Vec<u8> {
    let mut out = String::new();
    out.push_str("{\n  \"format\": \"annotation-station/project\",\n");
    out.push_str(&format!("  \"version\": {},\n", FORMAT_VERSION.to_json()));
    out.push_str("  \"project\": ");
    push_string(&mut out, p.project.as_str());
    out.push_str(",\n  \"name\": ");
    push_string(&mut out, &p.name);
    out.push_str(&format!(",\n  \"created\": {},\n  \"app\": ", p.created));
    push_string(&mut out, &p.app);
    out.push_str(",\n  \"import\": {\n    \"importer\": ");
    push_string(&mut out, &p.import.importer);
    out.push_str(",\n    \"options\": ");
    if p.import.options.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{\n");
        for (i, (key, value)) in p.import.options.iter().enumerate() {
            out.push_str("      ");
            push_string(&mut out, key);
            out.push_str(": ");
            match value {
                OptionValue::Text(s) => push_string(&mut out, s),
                OptionValue::List(l) => push_string_list(&mut out, l),
                OptionValue::Integer(n) => out.push_str(&n.to_string()),
                OptionValue::Flag(b) => out.push_str(if *b { "true" } else { "false" }),
            }
            out.push_str(if i + 1 < p.import.options.len() {
                ",\n"
            } else {
                "\n"
            });
        }
        out.push_str("    }");
    }
    out.push_str(",\n    \"sources\": [");
    for (i, s) in p.import.sources.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str("{\"name\": ");
        push_string(&mut out, &s.name);
        out.push_str(&format!(
            ", \"size\": {}, \"modified\": {}}}",
            s.size, s.modified
        ));
    }
    out.push_str(&format!("],\n    \"units\": {}\n  }}", p.import.units));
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
    use proptest::prelude::*;

    const EXAMPLE: &str = r#"{
  "format": "annotation-station/project",
  "version": "2.0",
  "project": "p_4f8k2m9x1q",
  "name": "Intro CS reflections, Fall 2026",
  "created": 1796400000000,
  "app": "0.1.0",
  "import": {
    "importer": "wide-table",
    "options": {
      "first_data_row": 2,
      "header_row": 1,
      "id_columns": ["ResponseId"],
      "question_columns": ["Q1", "Q2"],
      "sheet": "Sheet1",
      "skip_empty": true
    },
    "sources": [{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}],
    "units": 412
  },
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

    /// The same project in an older version, with `rest` in place of the setup.
    fn older(version: u64, rest: &str) -> String {
        let (head, _) = EXAMPLE.split_once(",\n  \"setup\"").unwrap();
        let version = format!("\"version\": {version}");
        format!(
            "{}{rest}\n}}\n",
            head.replace("\"version\": \"2.0\"", &version)
        )
    }

    const VIEWS: &str = r#",
  "views": [{
    "id": "v_9m2x4k7pqq",
    "view": {
      "name": "By question",
      "group_by": "question",
      "order": {"kind": "sorted", "keys": [{"field": "ResponseId", "descending": false}]},
      "filters": [],
      "layout": "focus",
      "page_size": 20,
      "fields": [
        {"field": "condition", "renderer": "text", "options": {}},
        {"field": "response", "renderer": "code", "options": {"language": "rust"}}
      ]
    }
  }, {
    "id": "v_1a2b3c4d5e",
    "view": {
      "name": "Group A",
      "group_by": ["question", "ResponseId"],
      "order": {"kind": "source"},
      "filters": [{"kind": "field_is", "field": "condition", "values": ["A"]}],
      "layout": "table",
      "page_size": 50,
      "fields": [
        {"field": "condition", "renderer": "text", "options": {}}
      ]
    }
  }]"#;

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let p = parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(p.name, "Intro CS reflections, Fall 2026");
        assert_eq!(p.import.options["header_row"], OptionValue::Integer(1));
        assert_eq!(String::from_utf8(write(&p)).unwrap(), EXAMPLE);
    }

    #[test]
    fn older_versions_are_read() {
        let old = older(1, "");
        let p = parse(old.as_bytes()).unwrap();
        assert!(p.setup.is_none());
        // Written again, it is a file of the current version without a setup.
        let current = old.replace("\"version\": 1", "\"version\": \"2.0\"");
        assert_eq!(String::from_utf8(write(&p)).unwrap(), current);
        assert_eq!(parse(current.as_bytes()).unwrap(), p);

        // The first view says what the columns are for, and the table what tables show.
        let setup = |views: &str| parse(older(2, views).as_bytes()).unwrap().setup;
        let from_views = setup(VIEWS).unwrap();
        assert_eq!(from_views.group_by, ["question"]);
        assert_eq!(from_views.page_size, 20);
        assert_eq!(from_views.codes, None);
        let shown = |s: &Setup| -> Vec<(String, bool)> {
            s.show.iter().map(|f| (f.field.clone(), f.table)).collect()
        };
        let expected = |table| {
            [
                ("condition".to_owned(), true),
                ("response".to_owned(), table),
            ]
        };
        assert_eq!(shown(&from_views), expected(false));
        let only_focus = VIEWS.replace("\"layout\": \"table\"", "\"layout\": \"list\"");
        assert_eq!(shown(&setup(&only_focus).unwrap()), expected(true));
        assert!(setup(",\n  \"views\": []").is_none());

        let (_, setup) = EXAMPLE.split_once(",\n  \"setup\"").unwrap();
        let setup = format!(",\n  \"setup\"{}", setup.trim_end().trim_end_matches('}'));
        // Version 3 is version 4 without filters.
        let (unfiltered, _) = setup.split_once(",\n    \"filters\"").unwrap();
        let unfiltered = format!("{unfiltered}\n  }}");
        let p = parse(older(3, &unfiltered).as_bytes()).unwrap();
        assert!(p.setup.unwrap().filters.is_empty());
        for (version, rest, expected) in [
            (1, VIEWS, "neither"),
            (1, &setup, "neither"),
            (2, "", "`views`"),
            (2, &setup, "`views`"),
            (3, "", "a `setup`"),
            (3, VIEWS, "no `views`"),
            (3, &setup, "without `filters`"),
            (4, "", "a `setup`"),
        ] {
            let err = parse(older(version, rest).as_bytes()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidFile);
            assert!(err.message.contains(expected), "{}", err.message);
        }
        // No version 1 app wrote a version 5 of this file.
        assert_eq!(
            parse(older(5, "").as_bytes()).unwrap_err().code,
            ErrorCode::InvalidFile
        );
        let newer = EXAMPLE.replace("\"version\": \"2.0\"", "\"version\": \"99.0\"");
        assert_eq!(
            parse(newer.as_bytes()).unwrap_err().code,
            ErrorCode::NewerVersion
        );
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
    fn empty_options_are_written_inline() {
        let mut p = parse(EXAMPLE.as_bytes()).unwrap();
        p.import.options.clear();
        let text = String::from_utf8(write(&p)).unwrap();
        assert!(text.contains("\"options\": {},\n"));
        assert_eq!(parse(text.as_bytes()).unwrap(), p);
    }

    #[test]
    fn every_validation_rule_rejects() {
        let cases = [
            (
                r#""app": "0.1.0","#,
                r#""app": "0.1.0", "extra": 1,"#,
                "unknown field",
            ),
            (
                r#""units": 412"#,
                r#""units": 412, "x": 1"#,
                "unknown field",
            ),
            (
                r#""size": 48213,"#,
                r#""size": 48213, "x": 1,"#,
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
            (r#""app": "0.1.0""#, r#""app": """#, "\"app\""),
            (
                r#"[{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}]"#,
                "[]",
                "sources",
            ),
            (
                r#""header_row": 1,"#,
                r#""header_row": 1, "header_row": 2,"#,
                "appears twice",
            ),
            (
                r#""skip_empty": true"#,
                r#""skip_empty": null"#,
                "did not match any variant",
            ),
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
        fn arbitrary_names_and_options_round_trip(
            name in "[^\\p{Cc}]{1,200}",
            options in prop::collection::btree_map(
                ".*",
                prop_oneof![
                    any::<String>().prop_map(OptionValue::Text),
                    prop::collection::vec(any::<String>(), 0..3).prop_map(OptionValue::List),
                    any::<i64>().prop_map(OptionValue::Integer),
                    any::<bool>().prop_map(OptionValue::Flag),
                ],
                0..4,
            ),
        ) {
            prop_assume!(!name.trim().is_empty());
            let mut p = parse(EXAMPLE.as_bytes()).unwrap();
            p.name = name;
            p.import.options = options;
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
