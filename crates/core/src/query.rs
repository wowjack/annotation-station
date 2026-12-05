//! Queries: pure reads of a session (`crates/core/ARCHITECTURE.md` §7). Milestone M2
//! provides `Project`, `Codebook` and `Views`; the others come with the screens that
//! need them.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::command::NodeKind;
use crate::error::Result;
use crate::format::project::ImportRecipe;
use crate::ids::{CodeId, CoderId, GroupId, NodeId, ProjectId, ViewId};
use crate::merge::StateFlag;
use crate::model::Color;
use crate::session::{FileReport, SavePlan, Session};
use crate::view::ViewDef;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Query {
    Project {},
    Codebook {},
    Views {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "query", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum QueryResult {
    Project(Box<ProjectInfo>),
    Codebook(CodebookInfo),
    Views(ViewsInfo),
}

/// The project, its coders, its files and anything that needs attention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ProjectInfo {
    pub project: ProjectId,
    pub name: String,
    pub created: u64,
    pub app: String,
    pub import: ImportRecipe,
    pub fields: Vec<String>,
    pub units: usize,
    pub coders: Vec<CoderInfo>,
    pub me: Option<CoderId>,
    pub files: Vec<FileReport>,
    pub flags: Vec<StateFlag>,
    pub save: SavePlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CoderInfo {
    pub id: CoderId,
    pub name: String,
    /// Units with at least one code.
    pub units_coded: usize,
}

/// The displayed codebook and its "Deleted / merged" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodebookInfo {
    /// Every live node, depth first in display order.
    pub tree: Vec<TreeNode>,
    /// Restorable deletions, newest first.
    pub trash: Vec<TrashEntry>,
    /// Codes merged into others.
    pub merged: Vec<MergedEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct TreeNode {
    pub id: NodeId,
    pub kind: NodeKind,
    pub name: String,
    pub description: String,
    /// The color shown (own or inherited).
    pub color: Option<Color>,
    /// The node's own color; `None` means inherit.
    pub own_color: Option<Color>,
    /// The displayed parent.
    pub parent: Option<GroupId>,
    /// 0 for top-level nodes.
    pub depth: usize,
    /// Units carrying this code (for a group: any code beneath it), per coder.
    pub counts: BTreeMap<CoderId, usize>,
    /// Another live node has the same name.
    pub duplicate_name: bool,
    /// Used but defined in no available file.
    pub unknown: bool,
    /// Its move was cancelled to break a cycle.
    pub cycle_cancelled: bool,
    /// Its parent is defined in no available file.
    pub missing_parent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct NodeRef {
    pub id: NodeId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct TrashEntry {
    pub stamp: u64,
    pub by: CoderId,
    /// The topmost deleted nodes, which name the deletion.
    pub top: Vec<NodeRef>,
    /// All nodes the deletion removed.
    pub nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct MergedEntry {
    pub code: NodeRef,
    pub into: NodeRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ViewsInfo {
    /// By name, then id.
    pub views: Vec<ViewInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ViewInfo {
    pub id: ViewId,
    pub def: ViewDef,
    /// Who saved the current definition, and when.
    pub by: CoderId,
    pub t: u64,
}

pub fn run(session: &Session, query: &Query) -> Result<QueryResult> {
    Ok(match query {
        Query::Project {} => QueryResult::Project(Box::new(project(session))),
        Query::Codebook {} => QueryResult::Codebook(codebook(session)),
        Query::Views {} => QueryResult::Views(views(session)),
    })
}

fn project(session: &Session) -> ProjectInfo {
    let p = session.project();
    let eff = session.effective();
    let mut flags = eff.flags.clone();
    flags.extend(session.file_flags());
    flags.sort();
    ProjectInfo {
        project: p.project.clone(),
        name: p.name.clone(),
        created: p.created,
        app: p.app.clone(),
        import: p.import.clone(),
        fields: session.dataset().fields().to_vec(),
        units: session.dataset().len(),
        coders: eff
            .coders
            .iter()
            .map(|(id, c)| CoderInfo {
                id: id.clone(),
                name: c.name.clone(),
                units_coded: c.codes.len(),
            })
            .collect(),
        me: session.identity().cloned(),
        files: session.file_reports(),
        flags,
        save: session.save_plan(),
    }
}

fn node_ref(session: &Session, id: &NodeId) -> NodeRef {
    NodeRef {
        id: id.clone(),
        name: session
            .effective()
            .node(id)
            .map(|n| n.name.clone())
            .unwrap_or_default(),
    }
}

fn codebook(session: &Session) -> CodebookInfo {
    let eff = session.effective();

    // Units per code and per group (any code beneath, each unit once), per coder.
    let mut counts: BTreeMap<NodeId, BTreeMap<CoderId, usize>> = BTreeMap::new();
    for (coder, state) in &eff.coders {
        for codes in state.codes.values() {
            let mut groups: BTreeSet<GroupId> = BTreeSet::new();
            for code in codes {
                let id = NodeId::Code(code.clone());
                *counts
                    .entry(id.clone())
                    .or_default()
                    .entry(coder.clone())
                    .or_default() += 1;
                let mut at = eff.node(&id).and_then(|n| n.displayed_parent.clone());
                while let Some(g) = at {
                    if !groups.insert(g.clone()) {
                        break; // the rest of the chain is already counted for this unit
                    }
                    at = eff
                        .node(&NodeId::Group(g))
                        .and_then(|n| n.displayed_parent.clone());
                }
            }
            for g in groups {
                *counts
                    .entry(NodeId::Group(g))
                    .or_default()
                    .entry(coder.clone())
                    .or_default() += 1;
            }
        }
    }

    let flagged = |pick: fn(&StateFlag) -> Option<&NodeId>| -> BTreeSet<&NodeId> {
        eff.flags.iter().filter_map(pick).collect()
    };
    let cycles = flagged(|f| {
        if let StateFlag::ParentCycle { node } = f {
            Some(node)
        } else {
            None
        }
    });
    let missing = flagged(|f| {
        if let StateFlag::MissingParent { node } = f {
            Some(node)
        } else {
            None
        }
    });
    let duplicates: BTreeSet<&NodeId> = eff
        .flags
        .iter()
        .filter_map(|f| {
            if let StateFlag::DuplicateName { nodes, .. } = f {
                Some(nodes)
            } else {
                None
            }
        })
        .flatten()
        .collect();

    let mut tree = Vec::new();
    let mut stack: Vec<(&NodeId, usize)> = eff.roots.iter().rev().map(|id| (id, 0)).collect();
    while let Some((id, depth)) = stack.pop() {
        let Some(node) = eff.node(id) else { continue };
        tree.push(TreeNode {
            id: id.clone(),
            kind: match id {
                NodeId::Group(_) => NodeKind::Group,
                NodeId::Code(_) => NodeKind::Code,
            },
            name: node.name.clone(),
            description: node.description.clone(),
            color: node.color.clone(),
            own_color: node.own_color.clone(),
            parent: node.displayed_parent.clone(),
            depth,
            counts: counts.remove(id).unwrap_or_default(),
            duplicate_name: duplicates.contains(id),
            unknown: node.placeholder,
            cycle_cancelled: cycles.contains(id),
            missing_parent: missing.contains(id),
        });
        stack.extend(node.children.iter().rev().map(|c| (c, depth + 1)));
    }

    let trash = eff
        .trash
        .iter()
        .map(|e| TrashEntry {
            stamp: e.stamp,
            by: e.coder.clone(),
            top: e.top.iter().map(|id| node_ref(session, id)).collect(),
            nodes: e.nodes.len(),
        })
        .collect();
    let merged = eff
        .merged
        .iter()
        .map(|(from, into): (&CodeId, &CodeId)| MergedEntry {
            code: node_ref(session, &NodeId::Code(from.clone())),
            into: node_ref(session, &NodeId::Code(into.clone())),
        })
        .collect();
    CodebookInfo {
        tree,
        trash,
        merged,
    }
}

fn views(session: &Session) -> ViewsInfo {
    let mut views: Vec<ViewInfo> = session
        .effective()
        .views
        .iter()
        .map(|(id, v)| ViewInfo {
            id: id.clone(),
            def: v.def.clone(),
            by: v.by.clone(),
            t: v.t,
        })
        .collect();
    views.sort_by(|a, b| (&a.def.name, &a.id).cmp(&(&b.def.name, &b.id)));
    ViewsInfo { views }
}
