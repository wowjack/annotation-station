//! Older versions of `project.json` (FORMATS §2, "Earlier versions").
//!
//! - Version 1 said nothing about the columns: the default setup applies.
//! - Version 2 had named views instead of a setup; the first one gives the setup.
//! - Version 3 is version 4 without the setup's `filters`.
//! - Version 4 is 2.0 with a number for its version.

use super::{Conversion, Members, Step, take, typed};
use crate::error::{CoreError, Result};
use crate::format::version::FileVersion;

pub(crate) const CONVERSION: Conversion = Conversion {
    last_legacy: 4,
    check: Some(check),
    steps: &[Step {
        to: FileVersion::Legacy(3),
        run: views_to_setup,
    }],
};

/// Each version has exactly its own members.
fn check(members: &Members, version: FileVersion) -> Result<()> {
    let FileVersion::Legacy(version) = version else {
        return Ok(());
    };
    let views = members.contains_key("views");
    let setup = members.get("setup");
    let filters = setup
        .and_then(|s| s.get("filters"))
        .is_some_and(|f| f.as_array().is_none_or(|l| !l.is_empty()));
    let expected = match version {
        1 if views || setup.is_some() => "neither `views` nor `setup`",
        2 if !views || setup.is_some() => "`views` and no `setup`",
        3.. if views => "no `views`",
        3 if setup.is_none() || filters => "a `setup` without `filters`",
        4 if setup.is_none() => "a `setup`",
        _ => return Ok(()),
    };
    Err(CoreError::invalid_file(format!(
        "version {version} of this file must have {expected}"
    )))
}

/// Version 2 → 3: the first view becomes the setup.
fn views_to_setup(members: &mut Members, losses: &mut Vec<String>) -> Result<()> {
    let Some(views) = take(members, "views")? else {
        return Ok(());
    };
    let count = views.as_array().map_or(0, Vec::len);
    let filtered = views
        .get(0)
        .and_then(|v| v.get("view"))
        .and_then(|v| v.get("filters"))
        .is_some_and(|f| f.as_array().is_none_or(|l| !l.is_empty()));
    let views: Vec<version_2::ProjectView> = typed("views", views)?;
    if let Some(setup) = version_2::setup(views) {
        let value = serde_json::to_value(setup)
            .map_err(|e| CoreError::invalid_file(format!("views: {e}")))?;
        members.insert("setup".to_owned(), value);
    }
    if count > 1 {
        losses.push(format!(
            "The project had {count} views. The first one became its setup; the others are \
             not kept."
        ));
    }
    if filtered {
        losses.push("The filters of the project's first view are not kept.".to_owned());
    }
    Ok(())
}

/// Version 2 of `project.json` had named views instead of a setup. The first one, where
/// everybody started, says what the columns are for; its filters and the other views are
/// left behind, except that the first table says which fields tables show.
mod version_2 {
    use crate::format::json::{exactly, unique_map};
    use crate::options::Options;
    use crate::setup::{Layout, Setup, ShownField};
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
    use serde_json::Value;

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn losses_are_told() {
        let view = |filters: &str| {
            format!(
                r#"{{"id":"v","view":{{"name":"A","filters":{filters},"group_by":null,
                "order":{{"kind":"source"}},"layout":"list","page_size":50,
                "fields":[{{"field":"text","renderer":"text","options":{{}}}}]}}}}"#
            )
        };
        let mut members = Members::new();
        members.insert(
            "views".into(),
            value(&format!(
                "[{},{}]",
                view(r#"[{"kind":"disagreement"}]"#),
                view("[]")
            )),
        );
        let mut losses = Vec::new();
        views_to_setup(&mut members, &mut losses).unwrap();
        assert!(members.contains_key("setup") && !members.contains_key("views"));
        assert_eq!(losses.len(), 2, "{losses:?}");
    }
}
