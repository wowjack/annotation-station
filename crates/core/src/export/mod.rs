//! Exports (`crates/core/ARCHITECTURE.md` §13, FORMATS §7–§9): files a user downloads,
//! made from what is currently effective. The same request always yields the same bytes.

pub mod bundle;
mod csv;
mod xlsx;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::agreement::{AgreementInfo, Spread, Stat};
use crate::error::{CoreError, Result};
use crate::format::codebook_file::{self, FileNode};
use crate::ids::{CodeId, CoderId, NodeId, slug};
use crate::merge::{Effective, Node};
use crate::model::NodeKind;
use crate::query::{Query, QueryResult};
use crate::session::Session;
use crate::view::engine::who_coder;
use crate::view::{Scope, Who};

/// What to export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "export", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum ExportRequest {
    /// `codes.csv`: one row per applied code.
    Codes {},
    /// `annotations.xlsx`: those rows and the codebook.
    Workbook {
        /// Recorded in the file as its creation time, ms since the Unix epoch.
        created_ms: u64,
    },
    /// `codebook.json`, for `import_codebook` in another project.
    Codebook {},
    /// The whole project folder as a `.zip`.
    Bundle {},
    /// `agreement.csv`: the answer to the `agreement` query.
    Agreement {
        scope: Scope,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        coders: Option<Vec<CoderId>>,
    },
    /// `summary.csv`: the answer to the `summary` query.
    Summary {
        scope: Scope,
        source: Who,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        by_field: Option<String>,
    },
}

/// A file to download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

const CSV: &str = "text/csv;charset=utf-8";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// Names in a path are joined with this.
const PATH_SEPARATOR: &str = " / ";

type Row<'a> = Vec<Cow<'a, str>>;

pub fn run(session: &Session, request: &ExportRequest) -> Result<Exported> {
    let eff = session.effective();
    let (name, mime, bytes) = match request {
        ExportRequest::Codes {} => ("codes.csv".into(), CSV, csv::write(&code_rows(session))?),
        ExportRequest::Workbook { created_ms } => (
            "annotations.xlsx".into(),
            XLSX,
            xlsx::write(
                &[
                    ("codes", code_rows(session)),
                    ("codebook", codebook_rows(eff)),
                ],
                *created_ms,
            )?,
        ),
        ExportRequest::Codebook {} => (
            "codebook.json".into(),
            "application/json",
            codebook_file::write(&file_nodes(eff))?,
        ),
        ExportRequest::Bundle {} => (
            format!("{}.zip", slug(&session.project().name, "project")),
            "application/zip",
            bundle::pack(&session.project_files())?,
        ),
        ExportRequest::Agreement { scope, coders } => (
            "agreement.csv".into(),
            CSV,
            csv::write(&agreement_rows(session, scope, coders)?)?,
        ),
        ExportRequest::Summary {
            scope,
            source,
            by_field,
        } => (
            "summary.csv".into(),
            CSV,
            csv::write(&summary_rows(session, scope, source, by_field)?)?,
        ),
    };
    Ok(Exported { name, mime, bytes })
}

fn header(names: &[&'static str]) -> Row<'static> {
    names.iter().map(|n| Cow::Borrowed(*n)).collect()
}

/// Every displayed node with the names of its groups, in codebook order.
fn displayed(eff: &Effective) -> Vec<(&Node, String)> {
    let mut paths: BTreeMap<NodeId, String> = BTreeMap::new();
    let mut out = Vec::new();
    for node in eff.displayed().iter().filter_map(|id| eff.node(id)) {
        let path = node
            .displayed_parent
            .as_ref()
            .map(|g| NodeId::Group(g.clone()))
            .and_then(|g| {
                // Groups come before what is in them, so the path above is known.
                let above = paths.get(&g)?;
                let name = &eff.node(&g)?.name;
                Some(if above.is_empty() {
                    name.clone()
                } else {
                    format!("{above}{PATH_SEPARATOR}{name}")
                })
            })
            .unwrap_or_default();
        paths.insert(node.id.clone(), path.clone());
        out.push((node, path));
    }
    out
}

fn kind(node: &Node) -> NodeKind {
    match node.id {
        NodeId::Group(_) => NodeKind::Group,
        NodeId::Code(_) => NodeKind::Code,
    }
}

fn kind_name(node: &Node) -> &'static str {
    match kind(node) {
        NodeKind::Group => "group",
        NodeKind::Code => "code",
    }
}

/// `codes.csv` (FORMATS §8.1).
fn code_rows(session: &Session) -> Vec<Row<'_>> {
    let eff = session.effective();
    let order: Vec<(&Node, String)> = displayed(eff);
    let position: BTreeMap<&CodeId, usize> = order
        .iter()
        .enumerate()
        .filter_map(|(i, (n, _))| n.id.as_code().map(|c| (c, i)))
        .collect();
    let mut rows = vec![header(&["unit_id", "coder", "code", "group_path"])];
    for unit in session.dataset().units() {
        let id = &unit.id;
        let coded = eff
            .coders
            .iter()
            .filter_map(|(coder, state)| Some((coder.as_str(), state.codes.get(id)?)));
        let agreed = eff.consensus.get(id).map(|c| ("consensus", &c.codes));
        for (coder, codes) in coded.chain(agreed) {
            let places: BTreeSet<usize> = codes
                .iter()
                .filter_map(|c| position.get(c).copied())
                .collect();
            for (node, path) in places.iter().filter_map(|i| order.get(*i)) {
                rows.push(vec![
                    id.as_str().into(),
                    coder.into(),
                    node.name.as_str().into(),
                    path.clone().into(),
                ]);
            }
        }
    }
    rows
}

/// The `codebook` sheet (FORMATS §8.2).
fn codebook_rows(eff: &Effective) -> Vec<Row<'_>> {
    let mut rows = vec![header(&[
        "kind",
        "name",
        "group_path",
        "description",
        "color",
    ])];
    rows.extend(displayed(eff).into_iter().map(|(node, path)| {
        vec![
            kind_name(node).into(),
            node.name.as_str().into(),
            path.into(),
            node.description.as_str().into(),
            node.own_color.as_ref().map_or("", |c| c.as_str()).into(),
        ]
    }));
    rows
}

/// The codebook file's nodes (FORMATS §7). Codes that are used but defined in no
/// available coder file have nothing to carry and are left out.
fn file_nodes(eff: &Effective) -> Vec<FileNode> {
    let mut depths: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for node in eff.displayed().iter().filter_map(|id| eff.node(id)) {
        let depth = node
            .displayed_parent
            .as_ref()
            .and_then(|g| depths.get(&NodeId::Group(g.clone())))
            .map_or(0, |d| d + 1);
        depths.insert(node.id.clone(), depth);
        if !node.placeholder {
            out.push(FileNode {
                depth,
                kind: kind(node),
                name: node.name.clone(),
                description: node.description.clone(),
                color: node.own_color.clone(),
            });
        }
    }
    out
}

/// A scope in words, for the `scope` column.
fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::All {} => "all units".into(),
        Scope::View {
            view,
            search,
            narrow,
        } => {
            let mut text = format!("view \"{}\"", view.name);
            for (i, (field, value)) in narrow.iter().enumerate() {
                let word = if i == 0 { "where" } else { "and" };
                text.push_str(&format!(" {word} {field} is \"{value}\""));
            }
            if let Some(search) = search.as_deref().filter(|s| !s.is_empty()) {
                text.push_str(&format!(" matching \"{search}\""));
            }
            text
        }
        Scope::Units { ids } => {
            let n = ids.iter().collect::<BTreeSet<_>>().len();
            format!("{n} selected unit{}", if n == 1 { "" } else { "s" })
        }
    }
}

/// `agreement.csv` (FORMATS §8.3), from the same answer the screen shows.
fn agreement_rows<'s>(
    session: &'s Session,
    scope: &Scope,
    coders: &Option<Vec<CoderId>>,
) -> Result<Vec<Row<'s>>> {
    let query = Query::Agreement {
        scope: scope.clone(),
        coders: coders.clone(),
    };
    let QueryResult::Agreement(info) = session.query(&query)? else {
        return Err(wrong_answer());
    };
    let AgreementInfo {
        coders,
        in_scope,
        one_coder,
        no_coder,
        codes,
        overall,
        exact_set,
    } = info;
    let about = [
        scope_text(scope),
        coders
            .iter()
            .map(CoderId::as_str)
            .collect::<Vec<_>>()
            .join(";"),
        in_scope.to_string(),
        one_coder.to_string(),
        no_coder.to_string(),
    ];
    let row = |kind: &'static str, code: &'s str, path: String, figures: Vec<String>| -> Row<'s> {
        let mut row: Row = vec![kind.into(), code.into(), path.into()];
        row.extend(about.iter().cloned().map(Cow::Owned));
        row.extend(figures.into_iter().map(Cow::Owned));
        row
    };
    let number = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
    let stat = |s: &Stat| [number(s.value), s.n.to_string()];

    let mut rows = vec![header(&[
        "row",
        "code",
        "group_path",
        "scope",
        "coders",
        "units_in_scope",
        "units_excluded_one_coder",
        "units_excluded_no_coder",
        "percent_agreement",
        "pa_comparisons",
        "cohen_kappa",
        "cohen_pairs",
        "fleiss_kappa",
        "fleiss_units",
        "krippendorff_alpha",
        "alpha_units",
    ])];
    let nodes: BTreeMap<&NodeId, (&'s Node, String)> = displayed(session.effective())
        .into_iter()
        .map(|(n, path)| (&n.id, (n, path)))
        .collect();
    for code in &codes {
        let id = NodeId::Code(code.code.clone());
        let (name, path) = nodes
            .get(&id)
            .map(|(n, path)| (n.name.as_str(), path.clone()))
            .unwrap_or_default();
        let figures = [&code.percent, &code.cohen, &code.fleiss, &code.krippendorff];
        rows.push(row(
            "code",
            name,
            path,
            figures.into_iter().flat_map(stat).collect(),
        ));
    }
    for kind in ["mean", "min", "max"] {
        let value = |s: &Spread| match kind {
            "mean" => s.mean,
            "min" => s.min,
            _ => s.max,
        };
        let figures = [
            &overall.percent,
            &overall.cohen,
            &overall.fleiss,
            &overall.krippendorff,
        ];
        rows.push(row(
            kind,
            "",
            String::new(),
            figures
                .into_iter()
                .flat_map(|s| [number(s.as_ref().map(value)), String::new()])
                .collect(),
        ));
    }
    let mut exact: Vec<String> = stat(&exact_set).into();
    exact.resize(8, String::new());
    rows.push(row("exact_set", "", String::new(), exact));
    Ok(rows)
}

/// `summary.csv` (FORMATS §8.4), from the same answer the screen shows.
fn summary_rows<'s>(
    session: &'s Session,
    scope: &Scope,
    source: &Who,
    by_field: &Option<String>,
) -> Result<Vec<Row<'s>>> {
    let query = Query::Summary {
        scope: scope.clone(),
        source: source.clone(),
        by_field: by_field.clone(),
    };
    let QueryResult::Summary(info) = session.query(&query)? else {
        return Err(wrong_answer());
    };
    let source = who_coder(&session.view_context(), source)
        .map_or_else(|| source.to_string(), CoderId::to_string);
    let mut head = header(&[
        "kind",
        "name",
        "group_path",
        "source",
        "scope",
        "units_in_scope",
        "units_coded",
        "total",
    ]);
    let field = by_field.as_deref().unwrap_or_default();
    head.extend(info.values.iter().map(|v| format!("{field}={v}").into()));
    let mut rows = vec![head];
    let counts: BTreeMap<&NodeId, _> = info.rows.iter().map(|r| (&r.id, r)).collect();
    for (node, path) in displayed(session.effective()) {
        let Some(count) = counts.get(&node.id) else {
            continue;
        };
        let mut row: Row = vec![
            kind_name(node).into(),
            node.name.as_str().into(),
            path.into(),
            source.clone().into(),
            scope_text(scope).into(),
            info.in_scope.to_string().into(),
            info.coded.to_string().into(),
            count.total.to_string().into(),
        ];
        row.extend(count.by_value.iter().map(|n| n.to_string().into()));
        rows.push(row);
    }
    Ok(rows)
}

/// A query answered with another query's result: a bug, reported rather than a panic.
fn wrong_answer() -> CoreError {
    CoreError::invalid_request("the query was answered with another query's result")
}
