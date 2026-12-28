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
use crate::format::export::Origin;
use crate::ids::{CodeId, CoderId, NodeId, slug};
use crate::merge::{Effective, Node};
use crate::model::NodeKind;
use crate::query;
use crate::session::{Session, check_now};
use crate::view::engine::{describe, who_coder};
use crate::view::{Scope, Who};

/// What to export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "export", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
    /// The whole project as a `.zip`, which says who made it and when.
    Bundle {
        /// Now, in ms since the Unix epoch.
        exported_ms: u64,
        /// The day it is there, as `YYYY-MM-DD`, for the file's name.
        date: String,
    },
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
        ExportRequest::Bundle { exported_ms, date } => {
            check_now(*exported_ms)?;
            let origin = Origin {
                project: session.project().info.project.clone(),
                by: session.identity().cloned(),
                exported: *exported_ms,
                app: crate::VERSION.to_owned(),
            };
            (
                bundle_name(session, date)?,
                "application/zip",
                bundle::pack(session.project(), &origin)?,
            )
        }
        ExportRequest::Agreement { scope, coders } => (
            "agreement.csv".into(),
            CSV,
            csv::write(&agreement_rows(session, scope, coders.as_deref())?)?,
        ),
        ExportRequest::Summary {
            scope,
            source,
            by_field,
        } => (
            "summary.csv".into(),
            CSV,
            csv::write(&summary_rows(session, scope, source, by_field.as_deref())?)?,
        ),
    };
    Ok(Exported { name, mime, bytes })
}

/// `<project>-<coder>-<day>.zip`, so that several people's files can lie side by side.
fn bundle_name(session: &Session, day: &str) -> Result<String> {
    let is_day = |(i, b): (usize, u8)| match i {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    };
    if day.len() != 10 || !day.bytes().enumerate().all(is_day) {
        return Err(CoreError::invalid_request("the day must be YYYY-MM-DD"));
    }
    let project = slug(&session.project().info.name, "project");
    let me = session.own_document().map(|d| slug(&d.name.v, "coder"));
    let parts = [Some(project.as_str()), me.as_deref(), Some(day)];
    let parts: Vec<&str> = parts.into_iter().flatten().collect();
    Ok(format!("{}.zip", parts.join("-")))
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

fn displayed_by_id(eff: &Effective) -> BTreeMap<&NodeId, (&Node, String)> {
    let nodes = displayed(eff).into_iter();
    nodes.map(|(node, path)| (&node.id, (node, path))).collect()
}

fn kind_name(node: &Node) -> &'static str {
    match node.id.kind() {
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
        let agreed = eff.consensus.get(id).map(|c| ("consensus", &c.v));
        for (coder, codes) in coded.chain(agreed) {
            if codes.is_empty() {
                // Nothing applies.
                rows.push(vec![id.as_str().into(), coder.into(), "".into(), "".into()]);
            }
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
                kind: node.id.kind(),
                name: node.name.clone(),
                description: node.description.clone(),
                color: node.own_color.clone(),
            });
        }
    }
    out
}

/// A scope in words, for the `scope` column.
fn scope_text(session: &Session, scope: &Scope) -> String {
    match scope {
        Scope::All {} => "all units".into(),
        Scope::View { view } if view.filters.is_empty() => "all units".into(),
        Scope::View { view } => {
            let (state, me) = (session.effective(), session.identity());
            let filters = view.filters.iter().map(|f| describe(f, state, me));
            let filters: Vec<String> = filters.collect();
            format!("units where: {}", filters.join("; "))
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
    coders: Option<&[CoderId]>,
) -> Result<Vec<Row<'s>>> {
    let AgreementInfo {
        coders,
        in_scope,
        one_coder,
        no_coder,
        codes,
        overall,
        exact_set,
    } = query::agreement(session, scope, coders)?;
    let about = [
        scope_text(session, scope),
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
    let nodes = displayed_by_id(session.effective());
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
    by_field: Option<&str>,
) -> Result<Vec<Row<'s>>> {
    let info = query::summary(session, scope, source, by_field)?;
    let source = who_coder(session.identity(), source)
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
    let field = by_field.unwrap_or_default();
    head.extend(info.values.iter().map(|v| format!("{field}={v}").into()));
    let mut rows = vec![head];
    let nodes = displayed_by_id(session.effective());
    for count in &info.rows {
        let (kind, name, path) = match &count.id {
            None => ("nothing", "", String::new()),
            Some(id) => match nodes.get(id) {
                Some((node, path)) => (kind_name(node), node.name.as_str(), path.clone()),
                None => continue,
            },
        };
        let mut row: Row = vec![
            kind.into(),
            name.into(),
            path.into(),
            source.clone().into(),
            scope_text(session, scope).into(),
            info.in_scope.to_string().into(),
            info.coded.to_string().into(),
            count.total.to_string().into(),
        ];
        row.extend(count.by_value.iter().map(|n| n.to_string().into()));
        rows.push(row);
    }
    Ok(rows)
}
