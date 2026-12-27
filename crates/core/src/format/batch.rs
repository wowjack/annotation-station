//! `data/<batch-id>.json` (FORMATS §3): rows that were added to the project together, from one
//! import. Written once.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::json::{present, push_string, push_string_list, unique_map};
use super::{FORMAT_VERSION, OLDEST_PROJECT, ProjectFile, parse_versioned};
use crate::error::{CoreError, Result};
use crate::ids::{BatchId, CoderId, ProjectId, UnitId, truncate};
use crate::model::{Dataset, MAX_TIME_MS, Unit, check_fields};
use crate::options::{OptionValue, Options};

/// A parsed `data/<batch-id>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub project: ProjectId,
    pub id: BatchId,
    /// The stamp of when it was added.
    pub added: u64,
    /// Who added it; `None` for the one the project was created with.
    pub by: Option<CoderId>,
    pub import: ImportRecipe,
    pub dataset: Arc<Dataset>,
}

/// Which importer, with which options, read which source files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ImportRecipe {
    pub importer: String,
    /// Every option with a value, defaults included.
    #[serde(deserialize_with = "unique_map")]
    pub options: Options,
    pub sources: Vec<SourceInfo>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: serde::de::IgnoredAny,
    project: ProjectId,
    batch: BatchId,
    added: u64,
    #[serde(default, deserialize_with = "present")]
    by: Option<CoderId>,
    import: ImportRecipe,
    fields: Vec<String>,
    units: Vec<RawUnit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUnit {
    id: UnitId,
    #[serde(deserialize_with = "unique_map")]
    fields: BTreeMap<String, String>,
}

/// The batch whose file `path` is: `data/<batch id>.json`.
pub fn of_path(path: &str) -> Option<BatchId> {
    let id = path.strip_prefix("data/")?.strip_suffix(".json")?;
    BatchId::parse(id).ok()
}

/// The batch's file: where it is in the project, and its bytes.
pub fn file(batch: &Batch) -> ProjectFile {
    ProjectFile {
        path: format!("data/{}.json", batch.id),
        bytes: write(batch),
    }
}

/// Strict parse: unknown members, repeated keys, missing or extra field values, repeated
/// unit ids and invalid ids are all errors.
pub fn parse(bytes: &[u8]) -> Result<Batch> {
    let raw: Raw = parse_versioned(bytes, "data", OLDEST_PROJECT)?;
    if !(1..=MAX_TIME_MS).contains(&raw.added) {
        return Err(CoreError::invalid_file(format!(
            "\"added\" must be a time between 1 and {MAX_TIME_MS} ms"
        )));
    }
    if raw.import.sources.is_empty() {
        return Err(CoreError::invalid_file(
            "\"import.sources\" must not be empty",
        ));
    }
    if raw.import.sources.iter().any(|s| s.modified > MAX_TIME_MS) {
        return Err(CoreError::invalid_file(format!(
            "a source's \"modified\" must be at most {MAX_TIME_MS} ms"
        )));
    }
    check_fields(&raw.fields)?;
    let mut units = Vec::with_capacity(raw.units.len());
    for mut unit in raw.units {
        let mut values = Vec::with_capacity(raw.fields.len());
        for field in &raw.fields {
            let value = unit.fields.remove(field).ok_or_else(|| {
                CoreError::invalid_file(format!(
                    "unit {:?} has no value for the field {:?}",
                    truncate(unit.id.as_str()),
                    truncate(field)
                ))
            })?;
            values.push(value);
        }
        if let Some(extra) = unit.fields.keys().next() {
            return Err(CoreError::invalid_file(format!(
                "unit {:?} has a value for {:?}, which is not in \"fields\"",
                truncate(unit.id.as_str()),
                truncate(extra)
            )));
        }
        units.push(Unit {
            id: unit.id,
            values,
        });
    }
    Ok(Batch {
        project: raw.project,
        id: raw.batch,
        added: raw.added,
        by: raw.by,
        import: raw.import,
        dataset: Arc::new(Dataset::new(raw.fields, units)?),
    })
}

/// The file's bytes: objects one member per line, lists on one line, one unit per line with its
/// values in the order of `fields` (FORMATS §3).
pub fn write(batch: &Batch) -> Vec<u8> {
    let Batch {
        project,
        id,
        added,
        by,
        import,
        dataset,
    } = batch;
    let mut out = String::new();
    out.push_str("{\n  \"format\": \"annotation-station/data\",\n");
    out.push_str(&format!("  \"version\": \"{FORMAT_VERSION}\",\n"));
    out.push_str("  \"project\": ");
    push_string(&mut out, project.as_str());
    out.push_str(",\n  \"batch\": ");
    push_string(&mut out, id.as_str());
    out.push_str(&format!(",\n  \"added\": {added}"));
    if let Some(by) = by {
        out.push_str(",\n  \"by\": ");
        push_string(&mut out, by.as_str());
    }
    push_import(&mut out, import);
    out.push_str(",\n  \"fields\": ");
    push_string_list(&mut out, dataset.fields());
    out.push_str(",\n  \"units\": [");
    for (i, unit) in dataset.units().iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str("    {\"id\": ");
        push_string(&mut out, unit.id.as_str());
        out.push_str(", \"fields\": {");
        for (j, (field, value)) in dataset.fields().iter().zip(&unit.values).enumerate() {
            if j > 0 {
                out.push_str(", ");
            }
            push_string(&mut out, field);
            out.push_str(": ");
            push_string(&mut out, value);
        }
        out.push_str("}}");
    }
    out.push_str(if dataset.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out.into_bytes()
}

fn push_import(out: &mut String, import: &ImportRecipe) {
    let ImportRecipe {
        importer,
        options,
        sources,
    } = import;
    out.push_str(",\n  \"import\": {\n    \"importer\": ");
    push_string(out, importer);
    out.push_str(",\n    \"options\": {");
    for (i, (key, value)) in options.iter().enumerate() {
        out.push_str(if i == 0 { "\n      " } else { ",\n      " });
        push_string(out, key);
        out.push_str(": ");
        match value {
            OptionValue::Text(s) => push_string(out, s),
            OptionValue::List(l) => push_string_list(out, l),
            OptionValue::Integer(n) => out.push_str(&n.to_string()),
            OptionValue::Flag(b) => out.push_str(if *b { "true" } else { "false" }),
        }
    }
    out.push_str(if options.is_empty() { "}" } else { "\n    }" });
    out.push_str(",\n    \"sources\": [");
    for (i, s) in sources.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str("{\"name\": ");
        push_string(out, &s.name);
        out.push_str(&format!(
            ", \"size\": {}, \"modified\": {}}}",
            s.size, s.modified
        ));
    }
    out.push_str("]\n  }");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use proptest::prelude::*;

    /// FORMATS §3, verbatim.
    const EXAMPLE: &str = r#"{
  "format": "annotation-station/data",
  "version": "3.0",
  "project": "p_4f8k2m9x1q",
  "batch": "d_6p8r0s2t4v",
  "added": 1796401150000,
  "by": "bo-91be",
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
    "sources": [{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}]
  },
  "fields": ["ResponseId", "condition", "question", "response"],
  "units": [
    {"id": "R_1a2b|Q1", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q1", "response": "I was confused by the loop."}},
    {"id": "R_1a2b|Q2", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q2", "response": "More worked examples."}}
  ]
}
"#;

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let parsed = parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(parsed.id.as_str(), "d_6p8r0s2t4v");
        assert_eq!(parsed.dataset.len(), 2);
        assert_eq!(parsed.import.options["header_row"], OptionValue::Integer(1));
        let file = file(&parsed);
        assert_eq!(file.path, "data/d_6p8r0s2t4v.json");
        assert_eq!(of_path(&file.path), Some(parsed.id));
        assert_eq!(String::from_utf8(file.bytes).unwrap(), EXAMPLE);
    }

    #[test]
    fn the_first_batch_says_nobody_added_it() {
        let first = EXAMPLE.replace("  \"by\": \"bo-91be\",\n", "");
        let parsed = parse(first.as_bytes()).unwrap();
        assert_eq!(parsed.by, None);
        assert_eq!(String::from_utf8(write(&parsed)).unwrap(), first);
    }

    #[test]
    fn values_are_read_by_name_whatever_their_order() {
        let reordered = EXAMPLE.replace(
            r#"{"ResponseId": "R_1a2b", "condition": "A", "question": "Q2""#,
            r#"{"question": "Q2", "condition": "A", "ResponseId": "R_1a2b""#,
        );
        let parsed = parse(reordered.as_bytes()).unwrap();
        assert_eq!(parsed.dataset.units()[1].values[2], "Q2");
    }

    #[test]
    fn only_the_name_of_a_batch_is_a_path() {
        for bad in [
            "data/units.json",
            "data/d_6p8r0s2t4v.JSON",
            "data/d_6p8r0s2t4.json",
            "data/x/d_6p8r0s2t4v.json",
            "d_6p8r0s2t4v.json",
        ] {
            assert_eq!(of_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_validation_rule_rejects() {
        let cases = [
            (
                r#""version": "3.0","#,
                r#""version": "3.0", "extra": 0,"#,
                "unknown field",
            ),
            (
                r#""project": "p_4f8k2m9x1q""#,
                r#""project": "x""#,
                "not a valid project id",
            ),
            (
                r#""batch": "d_6p8r0s2t4v""#,
                r#""batch": "b_6p8r0s2t4v""#,
                "not a valid batch id",
            ),
            (r#""added": 1796401150000"#, r#""added": 0"#, "\"added\""),
            (r#""by": "bo-91be""#, r#""by": "Bo""#, "coder id"),
            (r#""by": "bo-91be""#, r#""by": null"#, "invalid type"),
            (
                r#""size": 48213,"#,
                r#""size": 48213, "x": 1,"#,
                "unknown field",
            ),
            (
                r#"[{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}]"#,
                "[]",
                "sources",
            ),
            (
                r#""modified": 1796300000000"#,
                r#""modified": 8640000000000001"#,
                "\"modified\"",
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
            (r#""question": "Q1", "#, "", "no value for the field"),
            (
                r#""response": "More"#,
                r#""other": "", "response": "More"#,
                "not in \"fields\"",
            ),
            (
                r#""condition": "A", "question": "Q1""#,
                r#""condition": "A", "condition": "B", "question": "Q1""#,
                "appears twice",
            ),
            (r#""R_1a2b|Q2""#, r#""R_1a2b|Q1""#, "appears twice"),
            (r#""R_1a2b|Q2""#, r#""""#, "unit id must be"),
            (
                r#""condition", "question""#,
                r#""condition", "condition", "question""#,
                "appears twice",
            ),
            (
                r#"{"id": "R_1a2b|Q1", "#,
                r#"{"id": "R_1a2b|Q1", "x": 1, "#,
                "unknown field",
            ),
            (
                r#""response": "More worked examples.""#,
                r#""response": 5"#,
                "invalid type",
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
            if EXAMPLE.is_char_boundary(end) {
                assert!(
                    parse(&EXAMPLE.as_bytes()[..end]).is_err(),
                    "prefix of {end} bytes"
                );
            }
        }
    }

    fn dataset() -> impl Strategy<Value = Dataset> {
        (1usize..4, 0usize..6).prop_flat_map(|(nfields, nunits)| {
            (
                prop::collection::btree_set(".+", nfields),
                prop::collection::btree_set("[^\\p{Cc}]{1,20}", nunits),
                prop::collection::vec(prop::collection::vec(any::<String>(), nfields), nunits),
            )
                .prop_map(|(fields, ids, values)| {
                    let units = ids
                        .into_iter()
                        .zip(values)
                        .map(|(id, values)| Unit {
                            id: UnitId::parse(&id).unwrap(),
                            values,
                        })
                        .collect();
                    Dataset::new(fields.into_iter().collect(), units).unwrap()
                })
        })
    }

    fn options() -> impl Strategy<Value = Options> {
        prop::collection::btree_map(
            ".*",
            prop_oneof![
                any::<String>().prop_map(OptionValue::Text),
                prop::collection::vec(any::<String>(), 0..3).prop_map(OptionValue::List),
                any::<i64>().prop_map(OptionValue::Integer),
                any::<bool>().prop_map(OptionValue::Flag),
            ],
            0..4,
        )
    }

    proptest! {
        #[test]
        fn any_batch_round_trips(dataset in dataset(), options in options()) {
            let mut batch = parse(EXAMPLE.as_bytes()).unwrap();
            batch.dataset = Arc::new(dataset);
            batch.import.options = options;
            let bytes = write(&batch);
            let parsed = parse(&bytes).unwrap();
            prop_assert_eq!(&parsed, &batch);
            prop_assert_eq!(write(&parsed), bytes);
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
