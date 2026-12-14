//! The setup of a project (SPEC §6.1): what each column of the data is for. Which ones
//! group the units and put them in order, which are shown and how, and which one holds
//! codes. Everybody shares it; what a coder looks at right now is a [`crate::view::View`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::format::json::{exactly, unique_map};
use crate::ids::{CodeId, CodebookId};
use crate::model::{MAX_CODER_NAME, check_text};
use crate::options::Options;
use crate::view::{Filter, Order, View, check_field};

/// Characters in the separator of a codes column.
const MAX_SEPARATOR: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Setup {
    /// Up to five different fields, outermost first: units with the same values belong
    /// together.
    pub group_by: Vec<String>,
    /// Within a group, or overall without grouping.
    pub order: Order,
    /// At least one, and at least one in the table.
    pub show: Vec<ShownField>,
    #[serde(deserialize_with = "exactly")]
    pub codes: Option<CodesColumn>,
    /// The layout everybody starts with.
    pub layout: Layout,
    /// 10–500; used by `list` and `table`.
    pub page_size: u32,
    /// The filters everybody starts with, which each coder can remove. Since version 4.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typegen", ts(as = "Option<Vec<Filter>>", optional))]
    pub filters: Vec<Filter>,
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
pub struct ShownField {
    pub field: String,
    /// A renderer id. One this build does not know is drawn as text, not rejected.
    pub renderer: String,
    #[serde(deserialize_with = "unique_map")]
    pub options: Options,
    /// Also a column of tables, where long values are in the way.
    pub table: bool,
}

/// A field whose values list codes by name. They are shown like the codes of one more
/// coder, whom nobody can be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodesColumn {
    pub field: String,
    /// What stands between two codes.
    pub separator: String,
    /// What that coder is called.
    pub label: String,
    /// Names in the data of codes that are called something else by now. Renaming a code
    /// adds one, so the data keeps meaning the same code.
    #[serde(deserialize_with = "unique_map")]
    #[cfg_attr(feature = "typegen", ts(as = "BTreeMap<String, CodeId>"))]
    pub names: BTreeMap<String, CodeId>,
    /// The codebook whose codes the names are; the original one if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typegen", ts(optional))]
    pub codebook: Option<CodebookId>,
}

impl CodesColumn {
    /// The codebook whose codes the names are.
    pub fn codebook(&self) -> CodebookId {
        self.codebook.clone().unwrap_or_default()
    }
}

impl Setup {
    /// What a new project starts from (SPEC §6.6): every unit in source order, every field
    /// drawn as text, one unit at a time (50 per page in the other layouts).
    pub fn default_for(fields: &[String]) -> Self {
        Self {
            group_by: Vec::new(),
            order: Order::Source {},
            show: fields
                .iter()
                .map(|f| ShownField {
                    field: f.clone(),
                    renderer: "text".into(),
                    options: Options::new(),
                    table: true,
                })
                .collect(),
            codes: None,
            layout: Layout::Focus,
            page_size: 50,
            filters: Vec::new(),
        }
    }

    /// The rules of SPEC §6.1 beyond the shape of the JSON.
    pub fn validate(&self, fields: &[String]) -> Result<()> {
        if !(10..=500).contains(&self.page_size) {
            return Err(CoreError::invalid_request("the page size must be 10–500"));
        }
        // Grouping, order, filters and their fields are checked as those of a view.
        View {
            filters: self.filters.clone(),
            group_by: self.group_by.clone(),
            order: self.order.clone(),
            page_size: self.page_size,
        }
        .validate(fields)?;
        if !self.show.iter().any(|s| s.table) {
            return Err(CoreError::invalid_request(
                "at least one field is shown, and at least one in tables",
            ));
        }
        for shown in &self.show {
            check_field(&shown.field, fields)?;
            check_text("A renderer id", &shown.renderer, 1, 100, false)?;
        }
        if let Some(codes) = &self.codes {
            check_field(&codes.field, fields)?;
            if !(1..=MAX_SEPARATOR).contains(&codes.separator.chars().count()) {
                return Err(CoreError::invalid_request(format!(
                    "the separator must be 1–{MAX_SEPARATOR} characters"
                )));
            }
            check_text("The name", &codes.label, 1, MAX_CODER_NAME, false)?;
        }
        Ok(())
    }
}

impl CodesColumn {
    /// The names a value lists, each once, without the space around them.
    pub fn split<'a>(&self, value: &'a str) -> BTreeSet<&'a str> {
        value
            .split(self.separator.as_str())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect()
    }
}

/// How names are compared: without regard to case.
pub(crate) fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Version 2 of `project.json` had named views instead of a setup. The first one, where
/// everybody started, says what the columns are for; its filters and the other views are
/// left behind, except that the first table says which fields tables show.
pub(crate) mod version_2 {
    use super::{Layout, Setup, ShownField};
    use crate::format::json::{exactly, unique_map};
    use crate::options::Options;
    use crate::view::Order;
    use serde::Deserialize;
    use serde::de::IgnoredAny;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct ProjectView {
        #[serde(rename = "id")]
        _id: IgnoredAny,
        view: ViewDef,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ViewDef {
        #[serde(rename = "name")]
        _name: IgnoredAny,
        #[serde(rename = "filters")]
        _filters: IgnoredAny,
        #[serde(deserialize_with = "exactly")]
        group_by: Option<Grouping>,
        order: Order,
        layout: Layout,
        page_size: u32,
        fields: Vec<ViewField>,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Grouping {
        One(String),
        Nested(Vec<String>),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ViewField {
        field: String,
        renderer: String,
        #[serde(deserialize_with = "unique_map")]
        options: Options,
    }

    pub(crate) fn setup(views: Vec<ProjectView>) -> Option<Setup> {
        let table: Option<Vec<String>> = views
            .iter()
            .find(|v| v.view.layout == Layout::Table)
            .map(|v| v.view.fields.iter().map(|f| f.field.clone()).collect());
        let first = views.into_iter().next()?.view;
        let mut show: Vec<ShownField> = first
            .fields
            .into_iter()
            .map(|f| ShownField {
                table: table.as_ref().is_none_or(|t| t.contains(&f.field)),
                field: f.field,
                renderer: f.renderer,
                options: f.options,
            })
            .collect();
        if !show.iter().any(|s| s.table) {
            show.iter_mut().for_each(|s| s.table = true);
        }
        Some(Setup {
            group_by: match first.group_by {
                None => Vec::new(),
                Some(Grouping::One(field)) => vec![field],
                Some(Grouping::Nested(fields)) => fields,
            },
            order: first.order,
            show,
            codes: None,
            layout: first.layout,
            page_size: first.page_size,
            filters: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Vec<String> {
        ["who", "text", "labels"].map(String::from).to_vec()
    }

    #[test]
    fn the_default_shows_every_field() {
        let setup = Setup::default_for(&fields());
        setup.validate(&fields()).unwrap();
        let shown: Vec<&str> = setup.show.iter().map(|s| s.field.as_str()).collect();
        assert_eq!(shown, ["who", "text", "labels"]);
        assert!(setup.codes.is_none() && setup.group_by.is_empty());
    }

    #[test]
    fn invalid_setups_are_rejected_by_rule() {
        let mut base = Setup::default_for(&fields());
        base.codes = Some(CodesColumn {
            field: "labels".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: BTreeMap::new(),
            codebook: None,
        });
        base.validate(&fields()).unwrap();
        fn codes(s: &mut Setup) -> &mut CodesColumn {
            s.codes.as_mut().unwrap()
        }
        let changes: [fn(&mut Setup); 10] = [
            |s| s.group_by = vec!["nope".into()],
            |s| s.group_by = vec!["who".into(), "who".into()],
            |s| s.order = Order::Sorted { keys: vec![] },
            |s| s.page_size = 9,
            |s| s.show.clear(),
            |s| s.show.iter_mut().for_each(|f| f.table = false),
            |s| s.show[0].field = "nope".into(),
            |s| codes(s).field = "nope".into(),
            |s| codes(s).separator.clear(),
            |s| codes(s).label.clear(),
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut bad = base.clone();
            change(&mut bad);
            assert!(bad.validate(&fields()).is_err(), "change {i}");
        }
    }

    #[test]
    fn a_codes_column_is_split_into_names() {
        let mut column = CodesColumn {
            field: "labels".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: BTreeMap::new(),
            codebook: None,
        };
        let names =
            |c: &CodesColumn, v| c.split(v).into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(names(&column, " b, a,,b "), ["a", "b"]);
        assert!(names(&column, "").is_empty());
        column.separator = "\n".into();
        assert_eq!(names(&column, "a, b\r\nc"), ["a, b", "c"]);
    }
}
