//! `data/units.json` (FORMATS §3): written once at project creation.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::json::{push_string, push_string_list, unique_map};
use super::{FORMAT_VERSION, Read, migrate, parse_versioned};
use crate::error::{CoreError, Result};
use crate::ids::{ProjectId, UnitId, truncate};
use crate::model::{Dataset, Unit, check_fields};

/// Where it is in the project folder.
pub const PATH: &str = "data/units.json";

/// A parsed `data/units.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitsJson {
    pub project: ProjectId,
    pub dataset: Dataset,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: serde::de::IgnoredAny,
    project: ProjectId,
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

/// Strict parse: unknown members, repeated keys, missing or extra field values, repeated
/// unit ids and invalid ids are all errors.
pub fn parse(bytes: &[u8]) -> Result<UnitsJson> {
    read(bytes).map(|r| r.doc)
}

/// [`parse`], with the version the file was in.
pub fn read(bytes: &[u8]) -> Result<Read<UnitsJson>> {
    let Read {
        doc: raw,
        version,
        losses,
    } = parse_versioned::<Raw>(bytes, "units", &migrate::NONE)?;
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
    let doc = UnitsJson {
        project: raw.project,
        dataset: Dataset::new(raw.fields, units)?,
    };
    Ok(Read {
        doc,
        version,
        losses,
    })
}

/// The file's bytes: one member per line, one unit per line, each unit's values in the
/// order of `fields` (FORMATS §3).
pub fn write(project: &ProjectId, dataset: &Dataset) -> Vec<u8> {
    let mut out = String::new();
    out.push_str("{\n  \"format\": \"annotation-station/units\",\n");
    out.push_str(&format!("  \"version\": {},\n", FORMAT_VERSION.to_json()));
    out.push_str("  \"project\": ");
    push_string(&mut out, project.as_str());
    out.push_str(",\n  \"fields\": ");
    push_string_list(&mut out, dataset.fields());
    if dataset.is_empty() {
        out.push_str(",\n  \"units\": []\n}\n");
        return out.into_bytes();
    }
    out.push_str(",\n  \"units\": [\n");
    for (i, unit) in dataset.units().iter().enumerate() {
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
        if i + 1 < dataset.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use proptest::prelude::*;

    const EXAMPLE: &str = r#"{
  "format": "annotation-station/units",
  "version": "2.0",
  "project": "p_4f8k2m9x1q",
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
        assert_eq!(parsed.project.as_str(), "p_4f8k2m9x1q");
        assert_eq!(parsed.dataset.len(), 2);
        assert_eq!(
            String::from_utf8(write(&parsed.project, &parsed.dataset)).unwrap(),
            EXAMPLE
        );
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
    fn every_validation_rule_rejects() {
        let cases = [
            (
                r#""version": "2.0","#,
                r#""version": "2.0", "extra": 0,"#,
                "unknown field",
            ),
            (
                r#""project": "p_4f8k2m9x1q""#,
                r#""project": "x""#,
                "not a valid project id",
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

    proptest! {
        #[test]
        fn any_dataset_round_trips(dataset in dataset()) {
            let project = ProjectId::parse("p_0000000000").unwrap();
            let bytes = write(&project, &dataset);
            let parsed = parse(&bytes).unwrap();
            prop_assert_eq!(&parsed.dataset, &dataset);
            prop_assert_eq!(write(&parsed.project, &parsed.dataset), bytes);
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
