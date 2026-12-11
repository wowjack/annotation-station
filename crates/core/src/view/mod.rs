//! View definitions (SPEC §6.1–§6.2), their validation, and the engine that turns a view
//! into the units it shows (`engine`).

pub mod engine;
pub mod natural;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::format::json::{exactly, unique_map};
use crate::ids::{CodeId, CoderId, UnitId, truncate};
use crate::model::check_text;
use crate::options::Options;

/// Views a project can hold (FORMATS §1.6).
pub const MAX_VIEWS: usize = 1_000;

/// Which units, in what order, shown how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ViewDef {
    /// 1–80 characters.
    pub name: String,
    /// A unit must match all of them.
    pub filters: Vec<Filter>,
    /// `null`, a field name, or 2–5 field names.
    #[serde(deserialize_with = "exactly")]
    pub group_by: Option<Grouping>,
    pub order: Order,
    pub layout: Layout,
    /// 10–500; used by `list` and `table`.
    pub page_size: u32,
    /// At least one.
    pub fields: Vec<ViewField>,
}

/// The fields whose values make a group, outermost first. One field is written as a plain
/// string, so every grouping has exactly one form on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Grouping {
    One(String),
    Nested(Vec<String>),
}

impl Grouping {
    pub fn fields(&self) -> &[String] {
        match self {
            Self::One(field) => std::slice::from_ref(field),
            Self::Nested(fields) => fields,
        }
    }
}

/// Show only units with these values (field → value). Unlike a filter this is not part of
/// the shared view: it is how one coder walks through it, group by group.
pub type Narrow = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Order {
    /// The order of the imported data.
    Source {},
    /// By 1–5 fields in natural order.
    Sorted { keys: Vec<SortKey> },
    /// A repeatable random order: the same for every coder, every time.
    Shuffled { seed: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SortKey {
    pub field: String,
    pub descending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Layout {
    Focus,
    List,
    Table,
}

/// A field shown by a renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ViewField {
    pub field: String,
    /// A renderer id. One this build does not know is drawn as text, not rejected.
    pub renderer: String,
    #[serde(deserialize_with = "unique_map")]
    pub options: Options,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Filter {
    /// The field's value equals one of the values exactly.
    FieldIs { field: String, values: Vec<String> },
    /// Any field contains the query (literal, case-insensitive).
    Text { query: String },
    /// The coder (`me` or a coder id) has or has not coded the unit.
    Coded { by: Who, coded: bool },
    /// The code is in the coding of `by` (`me`, a coder id, `anyone` or `consensus`).
    HasCode { code: CodeId, by: Who },
    /// `by` (`me`, a coder id or `anyone`) flagged the unit for discussion.
    Discuss { by: Who },
    /// At least two coders coded the unit and their codings are not all identical.
    Disagreement {},
    /// The unit has no consensus.
    NoConsensus {},
}

/// The units something is done to or computed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Scope {
    /// Every unit of the project.
    All {},
    /// The units a view shows.
    View {
        view: ViewDef,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        search: Option<String>,
        #[serde(default, deserialize_with = "unique_map")]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Narrow>"))]
        narrow: Narrow,
    },
    /// These units.
    Units { ids: Vec<UnitId> },
}

/// Whose work a filter looks at. `me` is whoever uses the view, so one shared view such
/// as "Uncoded by me" works for everybody.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, type = "string"))]
pub enum Who {
    Me,
    Anyone,
    Consensus,
    Coder(CoderId),
}

impl TryFrom<String> for Who {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self> {
        Ok(match s.as_str() {
            "me" => Self::Me,
            "anyone" => Self::Anyone,
            "consensus" => Self::Consensus,
            other => Self::Coder(CoderId::parse(other)?),
        })
    }
}

impl From<Who> for String {
    fn from(w: Who) -> String {
        w.to_string()
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Me => f.write_str("me"),
            Self::Anyone => f.write_str("anyone"),
            Self::Consensus => f.write_str("consensus"),
            Self::Coder(c) => f.write_str(c.as_str()),
        }
    }
}

impl ViewDef {
    /// The view a new project gets (SPEC §6.6): every unit in source order, as a table of
    /// every field drawn as text, 50 per page.
    pub fn default_for(fields: &[String]) -> Self {
        Self {
            name: "All units".into(),
            filters: Vec::new(),
            group_by: None,
            order: Order::Source {},
            layout: Layout::Table,
            page_size: 50,
            fields: fields
                .iter()
                .map(|f| ViewField {
                    field: f.clone(),
                    renderer: "text".into(),
                    options: Options::new(),
                })
                .collect(),
        }
    }

    /// The fields it groups by, outermost first; none without grouping.
    pub fn group_fields(&self) -> &[String] {
        self.group_by.as_ref().map_or(&[], Grouping::fields)
    }

    /// This view showing only the units `narrow` asks for.
    pub fn narrowed(&self, narrow: &Narrow) -> Cow<'_, Self> {
        if narrow.is_empty() {
            return Cow::Borrowed(self);
        }
        let mut def = self.clone();
        def.filters
            .extend(narrow.iter().map(|(field, value)| Filter::FieldIs {
                field: field.clone(),
                values: vec![value.clone()],
            }));
        Cow::Owned(def)
    }

    /// The rules of SPEC §6.1 beyond the shape of the JSON. Filters naming unknown codes
    /// or coders are valid: they match nothing and are marked in the editor.
    pub fn validate(&self, fields: &[String]) -> Result<()> {
        let field = |name: &str| -> Result<()> {
            if fields.iter().any(|f| f == name) {
                Ok(())
            } else {
                Err(CoreError::invalid_request(format!(
                    "the view names the field {:?}, which this project does not have",
                    truncate(name)
                ))
                .with("field", name))
            }
        };
        check_text("A view name", &self.name, 1, 80, false)?;
        let groups = self.group_fields();
        for g in groups {
            field(g)?;
        }
        if let Some(Grouping::Nested(nested)) = &self.group_by
            && !(2..=5).contains(&nested.len())
        {
            return Err(CoreError::invalid_request(
                "a list of fields to group by has 2–5 fields",
            ));
        }
        if groups.iter().collect::<BTreeSet<_>>().len() != groups.len() {
            return Err(CoreError::invalid_request(
                "a view groups by each field once",
            ));
        }
        if let Order::Sorted { keys } = &self.order {
            if keys.is_empty() || keys.len() > 5 {
                return Err(CoreError::invalid_request("a sorted order has 1–5 keys"));
            }
            for key in keys {
                field(&key.field)?;
            }
        }
        if !(10..=500).contains(&self.page_size) {
            return Err(CoreError::invalid_request("the page size must be 10–500"));
        }
        if self.fields.is_empty() {
            return Err(CoreError::invalid_request(
                "a view shows at least one field",
            ));
        }
        for shown in &self.fields {
            field(&shown.field)?;
            check_text("A renderer id", &shown.renderer, 1, 100, false)?;
        }
        for filter in &self.filters {
            match filter {
                Filter::FieldIs { field: f, .. } => field(f)?,
                Filter::Coded {
                    by: Who::Anyone | Who::Consensus,
                    ..
                } => {
                    return Err(CoreError::invalid_request(
                        "a \"coded\" filter names one coder or \"me\"",
                    ));
                }
                Filter::Discuss { by: Who::Consensus } => {
                    return Err(CoreError::invalid_request(
                        "a \"discuss\" filter names a coder, \"me\" or \"anyone\"",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"{"fields":[{"field":"response","options":{},"renderer":"text"}],"filters":[],"group_by":"question","layout":"focus","name":"By question","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50}"#;

    fn fields() -> Vec<String> {
        ["ResponseId", "question", "response"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn the_documented_example_is_valid_and_canonical() {
        let v: ViewDef = serde_json::from_str(EXAMPLE).unwrap();
        v.validate(&fields()).unwrap();
        assert_eq!(crate::format::json::canonical(&v), EXAMPLE);
    }

    #[test]
    fn grouping_by_several_fields_is_valid_and_canonical() {
        let nested = EXAMPLE.replace(
            r#""group_by":"question""#,
            r#""group_by":["question","ResponseId"]"#,
        );
        let v: ViewDef = serde_json::from_str(&nested).unwrap();
        v.validate(&fields()).unwrap();
        assert_eq!(v.group_fields(), ["question", "ResponseId"]);
        assert_eq!(crate::format::json::canonical(&v), nested);
    }

    #[test]
    fn every_filter_parses() {
        let filters = r#"[
            {"kind":"field_is","field":"question","values":["Q1"]},
            {"kind":"text","query":"loop"},
            {"kind":"coded","by":"me","coded":false},
            {"kind":"has_code","code":"c_5k2m9x1qab","by":"consensus"},
            {"kind":"has_code","code":"c_5k2m9x1qab","by":"alex-7f3a"},
            {"kind":"discuss","by":"anyone"},
            {"kind":"disagreement"},
            {"kind":"no_consensus"}
        ]"#;
        let parsed: Vec<Filter> = serde_json::from_str(filters).unwrap();
        assert_eq!(parsed.len(), 8);
        let round: Vec<Filter> =
            serde_json::from_str(&serde_json::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(round, parsed);
    }

    #[test]
    fn malformed_definitions_are_rejected_by_shape() {
        for bad in [
            EXAMPLE.replace(r#""group_by":"question","#, ""),
            EXAMPLE.replace(r#""layout":"focus""#, r#""layout":"grid""#),
            EXAMPLE.replace(r#""page_size":50"#, r#""page_size":50,"x":1"#),
            EXAMPLE.replace(
                r#""filters":[]"#,
                r#""filters":[{"kind":"disagreement","x":1}]"#,
            ),
            EXAMPLE.replace(
                r#""filters":[]"#,
                r#""filters":[{"kind":"coded","by":"Bob","coded":true}]"#,
            ),
            EXAMPLE.replace(r#""kind":"sorted""#, r#""kind":"sorted","seed":1"#),
            EXAMPLE.replace(r#""options":{}"#, r#""options":{"a":1,"a":2}"#),
        ] {
            assert!(serde_json::from_str::<ViewDef>(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn invalid_definitions_are_rejected_by_rule() {
        let base: ViewDef = serde_json::from_str(EXAMPLE).unwrap();
        let mut cases = Vec::new();
        let mut v = base.clone();
        v.name = String::new();
        cases.push(v);
        let mut v = base.clone();
        v.group_by = Some(Grouping::One("nope".into()));
        cases.push(v);
        for nested in [
            &[][..],
            &["question"],
            &["question", "question"],
            &["question", "nope"],
        ] {
            let mut v = base.clone();
            v.group_by = Some(Grouping::Nested(
                nested.iter().map(|f| (*f).to_owned()).collect(),
            ));
            cases.push(v);
        }
        let mut v = base.clone();
        v.page_size = 9;
        cases.push(v);
        let mut v = base.clone();
        v.fields.clear();
        cases.push(v);
        let mut v = base.clone();
        v.order = Order::Sorted { keys: vec![] };
        cases.push(v);
        let mut v = base.clone();
        v.filters.push(Filter::FieldIs {
            field: "nope".into(),
            values: vec![],
        });
        cases.push(v);
        let mut v = base.clone();
        v.filters.push(Filter::Coded {
            by: Who::Anyone,
            coded: true,
        });
        cases.push(v);
        let mut v = base;
        v.filters.push(Filter::Discuss { by: Who::Consensus });
        cases.push(v);
        for v in cases {
            assert!(v.validate(&fields()).is_err(), "{v:?}");
        }
    }
}
