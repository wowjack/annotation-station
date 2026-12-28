//! Option forms: what an importer (and, later, a renderer) can be asked, and the
//! checking of answers against those questions (`crates/core/ARCHITECTURE.md` §11.1).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum OptionValue {
    Text(String),
    List(Vec<String>),
    Integer(i64),
    Flag(bool),
}

/// Answers by option key.
pub type Options = BTreeMap<String, OptionValue>;

/// One question of a form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OptionSpec {
    pub key: String,
    pub label: String,
    pub help: String,
    pub required: bool,
    #[serde(flatten)]
    pub kind: OptionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum OptionKind {
    Choice {
        choices: Vec<Choice>,
        default: Option<String>,
    },
    MultiChoice {
        choices: Vec<Choice>,
        default: Vec<String>,
    },
    Text {
        default: String,
    },
    Integer {
        min: i64,
        max: i64,
        default: Option<i64>,
    },
    Flag {
        default: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    /// A choice whose label is its value.
    pub fn plain(value: &str) -> Self {
        Self {
            value: value.to_owned(),
            label: value.to_owned(),
        }
    }
}

/// Answers checked against their questions, with defaults filled in. Options that are
/// optional and unanswered are absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved(Options);

impl Resolved {
    pub fn text(&self, key: &str) -> &str {
        match self.0.get(key) {
            Some(OptionValue::Text(s)) => s,
            _ => "",
        }
    }

    pub fn list(&self, key: &str) -> &[String] {
        match self.0.get(key) {
            Some(OptionValue::List(l)) => l,
            _ => &[],
        }
    }

    pub fn integer(&self, key: &str) -> Option<i64> {
        match self.0.get(key) {
            Some(OptionValue::Integer(i)) => Some(*i),
            _ => None,
        }
    }

    pub fn flag(&self, key: &str) -> bool {
        matches!(self.0.get(key), Some(OptionValue::Flag(true)))
    }

    /// The answers as recorded in `project.json`.
    pub fn into_options(self) -> Options {
        self.0
    }
}

/// Checks every answer against `specs`: no unknown keys, the right kind of value, choices
/// among the offered ones, integers in range, required options answered. Text answers
/// lose surrounding whitespace.
pub fn resolve(specs: &[OptionSpec], chosen: &Options) -> Result<Resolved> {
    if let Some(unknown) = chosen.keys().find(|k| !specs.iter().any(|s| &s.key == *k)) {
        return Err(
            CoreError::invalid_request(format!("there is no option {unknown:?}"))
                .with("option", unknown),
        );
    }
    let mut out = Options::new();
    for spec in specs {
        if let Some(value) = resolve_one(spec, chosen.get(&spec.key))? {
            out.insert(spec.key.clone(), value);
        }
    }
    Ok(Resolved(out))
}

/// Those of the answers to an earlier form of this kind that can be given again. Where everything
/// is chosen unless one says otherwise, that is so again, for what there is to choose from now.
pub fn fitting(specs: &[OptionSpec], answers: &Options) -> Options {
    let all_by_default = |kind: &OptionKind| matches!(kind, OptionKind::MultiChoice { default, .. } if !default.is_empty());
    let fits = |key: &str, value: &OptionValue| {
        let mut specs = specs.iter().filter(|spec| spec.key == key);
        specs.any(|spec| !all_by_default(&spec.kind) && resolve_one(spec, Some(value)).is_ok())
    };
    let answers = answers.iter().filter(|(key, value)| fits(key, value));
    answers.map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn resolve_one(spec: &OptionSpec, value: Option<&OptionValue>) -> Result<Option<OptionValue>> {
    let fail = |message: String| Err(CoreError::invalid_request(message).with("option", &spec.key));
    let label = &spec.label;
    let resolved = match (&spec.kind, value) {
        (OptionKind::Choice { choices, .. }, Some(OptionValue::Text(v))) => {
            if !choices.iter().any(|c| &c.value == v) {
                return fail(format!("{label}: {v:?} is not one of the choices"));
            }
            Some(OptionValue::Text(v.clone()))
        }
        (OptionKind::Choice { default, .. }, None) => default.clone().map(OptionValue::Text),
        (OptionKind::MultiChoice { choices, .. }, Some(OptionValue::List(vs))) => {
            let mut seen = BTreeSet::new();
            for v in vs {
                if !choices.iter().any(|c| &c.value == v) {
                    return fail(format!("{label}: {v:?} is not one of the choices"));
                }
                if !seen.insert(v) {
                    return fail(format!("{label}: {v:?} is chosen twice"));
                }
            }
            Some(OptionValue::List(vs.clone()))
        }
        (OptionKind::MultiChoice { default, .. }, None) => Some(OptionValue::List(default.clone())),
        (OptionKind::Text { .. }, Some(OptionValue::Text(v))) => {
            Some(OptionValue::Text(v.trim().to_owned()))
        }
        (OptionKind::Text { default }, None) => Some(OptionValue::Text(default.clone())),
        (OptionKind::Integer { min, max, .. }, Some(OptionValue::Integer(v))) => {
            if v < min || v > max {
                return fail(format!(
                    "{label} must be between {min} and {max}; it is {v}"
                ));
            }
            Some(OptionValue::Integer(*v))
        }
        (OptionKind::Integer { default, .. }, None) => default.map(OptionValue::Integer),
        (OptionKind::Flag { .. }, Some(OptionValue::Flag(v))) => Some(OptionValue::Flag(*v)),
        (OptionKind::Flag { default }, None) => Some(OptionValue::Flag(*default)),
        (_, Some(_)) => return fail(format!("{label}: wrong kind of value")),
    };
    if spec.required {
        let answered = match &resolved {
            None => false,
            Some(OptionValue::Text(s)) => !s.trim().is_empty(),
            Some(OptionValue::List(l)) => !l.is_empty(),
            Some(_) => true,
        };
        if !answered {
            return fail(format!("{label} is required"));
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn spec(key: &str, required: bool, kind: OptionKind) -> OptionSpec {
        OptionSpec {
            key: key.into(),
            label: key.into(),
            help: String::new(),
            required,
            kind,
        }
    }

    fn specs() -> Vec<OptionSpec> {
        let choices = vec![Choice::plain("a"), Choice::plain("b")];
        vec![
            spec(
                "sheet",
                true,
                OptionKind::Choice {
                    choices: choices.clone(),
                    default: Some("a".into()),
                },
            ),
            spec(
                "ids",
                false,
                OptionKind::MultiChoice {
                    choices: choices.clone(),
                    default: vec![],
                },
            ),
            spec(
                "questions",
                true,
                OptionKind::MultiChoice {
                    choices,
                    default: vec![],
                },
            ),
            spec(
                "field",
                true,
                OptionKind::Text {
                    default: "participant".into(),
                },
            ),
            spec(
                "row",
                false,
                OptionKind::Integer {
                    min: 1,
                    max: 10,
                    default: Some(1),
                },
            ),
            spec(
                "label_row",
                false,
                OptionKind::Integer {
                    min: 1,
                    max: 10,
                    default: None,
                },
            ),
            spec("skip", false, OptionKind::Flag { default: true }),
        ]
    }

    fn chosen(pairs: &[(&str, OptionValue)]) -> Options {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn list(items: &[&str]) -> OptionValue {
        OptionValue::List(items.iter().map(|s| (*s).to_owned()).collect())
    }

    #[test]
    fn defaults_fill_unanswered_options() {
        let r = resolve(&specs(), &chosen(&[("questions", list(&["b"]))])).unwrap();
        assert_eq!(r.text("sheet"), "a");
        assert_eq!(r.list("ids"), [] as [String; 0]);
        assert_eq!(r.text("field"), "participant");
        let trimmed = resolve(
            &specs(),
            &chosen(&[
                ("questions", list(&["b"])),
                ("field", OptionValue::Text(" g ".into())),
            ]),
        );
        assert_eq!(trimmed.unwrap().text("field"), "g");
        assert_eq!(r.integer("row"), Some(1));
        assert_eq!(r.integer("label_row"), None);
        assert!(r.flag("skip"));
        let recorded = r.into_options();
        assert!(!recorded.contains_key("label_row"));
        assert_eq!(recorded.len(), 6);
    }

    #[test]
    fn answers_are_checked() {
        let q = ("questions", list(&["a"]));
        let bad: Vec<Options> = vec![
            chosen(&[q.clone(), ("nope", OptionValue::Flag(true))]),
            chosen(&[q.clone(), ("sheet", OptionValue::Text("c".into()))]),
            chosen(&[q.clone(), ("ids", list(&["a", "a"]))]),
            chosen(&[q.clone(), ("ids", list(&["z"]))]),
            chosen(&[("questions", list(&[]))]),
            chosen(&[]),
            chosen(&[q.clone(), ("field", OptionValue::Text("  ".into()))]),
            chosen(&[q.clone(), ("row", OptionValue::Integer(0))]),
            chosen(&[q.clone(), ("row", OptionValue::Integer(11))]),
            chosen(&[q.clone(), ("row", OptionValue::Text("1".into()))]),
            chosen(&[q, ("skip", OptionValue::Integer(1))]),
        ];
        for options in bad {
            let err = resolve(&specs(), &options).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidRequest, "{options:?}");
        }
    }

    #[test]
    fn earlier_answers_are_given_again_where_they_fit() {
        let mut specs = specs();
        let row = ("row", OptionValue::Integer(3));
        let ids = ("ids", list(&["b"]));
        let earlier = chosen(&[
            row.clone(),
            ids.clone(),
            ("questions", list(&["a", "z"])),
            ("sheet", OptionValue::Text("c".into())),
            ("nope", OptionValue::Flag(true)),
        ]);
        assert_eq!(fitting(&specs, &earlier), chosen(&[row.clone(), ids]));
        // Where all are chosen to begin with, those that are there now are.
        for spec in specs.iter_mut().filter(|s| s.key == "ids") {
            if let OptionKind::MultiChoice { default, .. } = &mut spec.kind {
                *default = vec!["a".into(), "b".into()];
            }
        }
        assert_eq!(fitting(&specs, &earlier), chosen(&[row]));
    }

    #[test]
    fn values_parse_from_json_by_shape() {
        let options: Options =
            serde_json::from_str(r#"{"a": "text", "b": ["x", "y"], "c": 3, "d": false}"#).unwrap();
        assert_eq!(options["a"], OptionValue::Text("text".into()));
        assert_eq!(options["b"], list(&["x", "y"]));
        assert_eq!(options["c"], OptionValue::Integer(3));
        assert_eq!(options["d"], OptionValue::Flag(false));
        assert!(serde_json::from_str::<Options>(r#"{"a": 1.5}"#).is_err());
        assert!(serde_json::from_str::<Options>(r#"{"a": null}"#).is_err());
    }

    #[test]
    fn specs_serialize_flat() {
        let s = spec(
            "row",
            false,
            OptionKind::Integer {
                min: 1,
                max: 3,
                default: None,
            },
        );
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"key":"row","label":"row","help":"","required":false,"kind":"integer","min":1,"max":3,"default":null}"#
        );
    }
}
