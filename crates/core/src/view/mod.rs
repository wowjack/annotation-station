//! Views (SPEC §6.2–§6.3): which units, in what order. A view is what one coder asks for
//! right now, made from the project's setup and their own choices; it is never stored. The
//! engine (`engine`) turns it into the units it shows.

pub mod engine;
pub mod natural;
pub mod place;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::ids::{CoderId, NodeId, UnitId, is_its_text, truncate};

/// Fields to group or to sort by.
pub const MAX_KEYS: usize = 5;

/// Which units, in what order, how many at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct View {
    /// A unit must match all of them.
    pub filters: Vec<Filter>,
    /// Up to five different fields, outermost first.
    pub group_by: Vec<String>,
    pub order: Order,
    /// 1–500.
    pub page_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SortKey {
    pub field: String,
    pub descending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Filter {
    /// The field's value equals one of the values exactly.
    FieldIs { field: String, values: Vec<String> },
    /// Any field contains the query (literal, case-insensitive).
    Text { query: String },
    /// `by` has coded the unit, or has not.
    Coded { by: Who, coded: bool },
    /// `by` says that nothing applies to the unit.
    NothingApplies { by: Who },
    /// The code, or for a group any code beneath it, is (`has`) or is not among the codes
    /// of `by` on the unit.
    HasCode { code: NodeId, by: Who, has: bool },
    /// `by` (`me`, a coder id or `anyone`) flagged the unit.
    Flagged { by: Who },
    /// At least two coders coded the unit and their codings are not all identical.
    Disagreement {},
    /// `by` (`me`, a coder id or `anyone`) coded the unit with another codebook than the
    /// one the state is seen through.
    OtherCodebook { by: Who },
    /// I should look at the unit again: I coded it before I learned of a change.
    ToRecheck {},
}

/// The units something is done to or computed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Scope {
    /// Every unit of the project.
    All {},
    /// The units a view shows.
    View { view: View },
    /// These units.
    Units { ids: Vec<UnitId> },
}

/// Whose work a filter looks at. `anyone` is every coder together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", type = "string")
)]
pub enum Who {
    Me,
    Anyone,
    Consensus,
    Coder(CoderId),
}

impl Who {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "me" => Self::Me,
            "anyone" => Self::Anyone,
            "consensus" => Self::Consensus,
            other => Self::Coder(CoderId::parse(other)?),
        })
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Me => "me",
            Self::Anyone => "anyone",
            Self::Consensus => "consensus",
            Self::Coder(coder) => coder.as_str(),
        }
    }
}

is_its_text!(Who);

/// Refuses a field the project does not have.
pub(crate) fn check_field(name: &str, fields: &[String]) -> Result<()> {
    if fields.iter().any(|f| f == name) {
        Ok(())
    } else {
        Err(
            CoreError::invalid_request(format!("this project has no field {:?}", truncate(name)))
                .with("field", name),
        )
    }
}

impl View {
    /// The rules beyond the shape of the JSON. Filters naming unknown codes or coders are
    /// valid: nobody has such a code, and an unknown coder matches nothing.
    pub fn validate(&self, fields: &[String]) -> Result<()> {
        if self.group_by.len() > MAX_KEYS
            || self.group_by.iter().collect::<BTreeSet<_>>().len() != self.group_by.len()
        {
            return Err(CoreError::invalid_request(format!(
                "units are grouped by at most {MAX_KEYS} fields, each once"
            )));
        }
        for field in &self.group_by {
            check_field(field, fields)?;
        }
        if let Order::Sorted { keys } = &self.order {
            if !(1..=MAX_KEYS).contains(&keys.len()) {
                return Err(CoreError::invalid_request(format!(
                    "a sorted order has 1–{MAX_KEYS} keys"
                )));
            }
            for key in keys {
                check_field(&key.field, fields)?;
            }
        }
        if !(1..=500).contains(&self.page_size) {
            return Err(CoreError::invalid_request("a page has 1–500 units"));
        }
        for filter in &self.filters {
            match filter {
                Filter::FieldIs { field, .. } => check_field(field, fields)?,
                Filter::Flagged { by: Who::Consensus } => {
                    return Err(CoreError::invalid_request(
                        "a \"flagged\" filter names a coder, \"me\" or \"anyone\"",
                    ));
                }
                Filter::OtherCodebook { by: Who::Consensus } => {
                    return Err(CoreError::invalid_request(
                        "an \"other_codebook\" filter names a coder, \"me\" or \"anyone\"",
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

    const EXAMPLE: &str = r#"{"filters":[],"group_by":["question","ResponseId"],"order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50}"#;

    fn fields() -> Vec<String> {
        ["ResponseId", "question", "response"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn every_filter_parses() {
        let filters = r#"[
            {"kind":"field_is","field":"question","values":["Q1"]},
            {"kind":"text","query":"loop"},
            {"kind":"coded","by":"me","coded":false},
            {"kind":"coded","by":"consensus","coded":false},
            {"kind":"has_code","code":"c_5k2m9x1qab","by":"consensus","has":true},
            {"kind":"has_code","code":"g_5k2m9x1qab","by":"alex-7f3a","has":false},
            {"kind":"flagged","by":"anyone"},
            {"kind":"disagreement"}
        ]"#;
        let parsed: Vec<Filter> = serde_json::from_str(filters).unwrap();
        assert_eq!(parsed.len(), 8);
        let round: Vec<Filter> =
            serde_json::from_str(&serde_json::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(round, parsed);
    }

    #[test]
    fn malformed_views_are_rejected_by_shape() {
        for bad in [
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
        ] {
            assert!(serde_json::from_str::<View>(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn invalid_views_are_rejected_by_rule() {
        let base: View = serde_json::from_str(EXAMPLE).unwrap();
        base.validate(&fields()).unwrap();
        let change = |f: &dyn Fn(&mut View)| {
            let mut v = base.clone();
            f(&mut v);
            v
        };
        for bad in [
            change(&|v| v.group_by = vec!["nope".into()]),
            change(&|v| v.group_by = vec!["question".into(), "question".into()]),
            change(&|v| v.page_size = 0),
            change(&|v| v.page_size = 501),
            change(&|v| v.order = Order::Sorted { keys: vec![] }),
            change(&|v| {
                v.filters.push(Filter::FieldIs {
                    field: "nope".into(),
                    values: vec![],
                });
            }),
            change(&|v| v.filters.push(Filter::Flagged { by: Who::Consensus })),
        ] {
            assert!(bad.validate(&fields()).is_err(), "{bad:?}");
        }
        for size in [1, 500] {
            let view = change(&|v| v.page_size = size);
            view.validate(&fields()).unwrap();
        }
    }

    #[test]
    fn units_are_grouped_and_put_in_order_by_five_fields_at_most() {
        let base: View = serde_json::from_str(EXAMPLE).unwrap();
        let fields: Vec<String> = (0..=MAX_KEYS).map(|i| format!("f{i}")).collect();
        let base = View {
            order: Order::Source {},
            group_by: Vec::new(),
            filters: Vec::new(),
            ..base
        };
        for n in [MAX_KEYS, MAX_KEYS + 1] {
            let some = fields.iter().take(n);
            let grouped = View {
                group_by: some.clone().cloned().collect(),
                ..base.clone()
            };
            let keys = some.map(|field| SortKey {
                field: field.clone(),
                descending: false,
            });
            let sorted = View {
                order: Order::Sorted {
                    keys: keys.collect(),
                },
                ..base.clone()
            };
            for view in [grouped, sorted] {
                assert_eq!(view.validate(&fields).is_ok(), n == MAX_KEYS, "{view:?}");
            }
        }
    }
}
