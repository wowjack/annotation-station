//! Queries: pure reads of a session (`crates/core/ARCHITECTURE.md` §7).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::agreement::{AgreementInfo, PairAgreement, Tally};
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::json::unique_map;
use crate::format::project::ImportRecipe;
use crate::ids::{CodeId, CoderId, GroupId, NodeId, ProjectId, UnitId, ViewId};
use crate::merge::StateFlag;
use crate::model::{Color, NodeKind};
use crate::session::{FileReport, SavePlan, Session};
use crate::summary::{SummaryInfo, summarize};
use crate::view::engine::{Placed, page_size, scope_units, walk};
use crate::view::{Grouping, Narrow, Order, Scope, ViewDef, Who};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Query {
    Project {},
    Codebook {},
    Views {},
    /// One page of a view (0-based). Takes a full definition, so a view can be previewed
    /// while it is edited.
    Page {
        view: ViewDef,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        search: Option<String>,
        #[serde(default, deserialize_with = "unique_map")]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Narrow>"))]
        narrow: Narrow,
        page: usize,
    },
    /// Where a unit is in a view.
    Locate {
        view: ViewDef,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        search: Option<String>,
        #[serde(default, deserialize_with = "unique_map")]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Narrow>"))]
        narrow: Narrow,
        unit: UnitId,
    },
    /// Every unit of a view, in order ("Select all N in this view").
    Select {
        view: ViewDef,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        search: Option<String>,
        #[serde(default, deserialize_with = "unique_map")]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Narrow>"))]
        narrow: Narrow,
    },
    /// The values of a field among the units of a view, to choose what to narrow it to.
    /// What `narrow` says about the field itself does not count.
    Values {
        view: ViewDef,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        search: Option<String>,
        #[serde(default, deserialize_with = "unique_map")]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Narrow>"))]
        narrow: Narrow,
        field: String,
    },
    /// One page (0-based) of the units in scope with everyone's coding and the consensus.
    /// A page past the end gives the last one: rows leave the list as they are resolved.
    Compare {
        /// Order, groups and page size for a scope that is not itself a view. Its filters
        /// are ignored.
        view: ViewDef,
        scope: Scope,
        show: Show,
        page: usize,
    },
    /// How far coders agree, code by code (§9).
    Agreement {
        scope: Scope,
        /// At least two; everyone who coded a unit in scope if left out.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        coders: Option<Vec<CoderId>>,
    },
    /// Cohen's κ of one code for every pair of those coders.
    AgreementPairs {
        scope: Scope,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        coders: Option<Vec<CoderId>>,
        code: CodeId,
    },
    /// How many units carry each code (§12).
    Summary {
        scope: Scope,
        /// `me`, a coder id or `consensus`.
        source: Who,
        /// Also count per value of this field.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        by_field: Option<String>,
    },
    /// How many of these units carry each code in my coding (for bulk apply).
    Selection {
        units: Vec<UnitId>,
    },
    /// What deleting or merging a node touches.
    Impact {
        id: NodeId,
    },
}

/// Which units of its scope a comparison lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Show {
    All,
    /// As the `disagreement` filter.
    Disagreements,
    /// Units without a consensus.
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "query", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum QueryResult {
    Project(Box<ProjectInfo>),
    Codebook(CodebookInfo),
    Views(ViewsInfo),
    Page(PageInfo),
    Locate(LocateInfo),
    Select(SelectInfo),
    Values(ValuesInfo),
    Compare(CompareInfo),
    Agreement(AgreementInfo),
    AgreementPairs(AgreementPairsInfo),
    Summary(SummaryInfo),
    Selection(SelectionInfo),
    Impact(ImpactInfo),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PageInfo {
    /// Units in the view.
    pub total: usize,
    pub pages: usize,
    /// The page shown (0-based).
    pub page: usize,
    pub page_size: usize,
    pub units: Vec<PageUnit>,
}

/// One unit as the workspace shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PageUnit {
    pub id: UnitId,
    /// Position in the view (0-based).
    pub position: usize,
    /// The group key: one value per field the view groups by, so empty without grouping.
    pub group: Vec<String>,
    /// Every field's value.
    pub fields: BTreeMap<String, String>,
    /// Every coder's resolved codes, for coders who coded it.
    pub codes: BTreeMap<CoderId, Vec<CodeId>>,
    pub consensus: Option<ConsensusInfo>,
    /// Non-empty notes, by coder.
    pub notes: BTreeMap<CoderId, String>,
    /// Coders who flagged it for discussion.
    pub discuss: Vec<CoderId>,
    /// The adjacent units in its group, in view order (for renderers such as `diff-prev`).
    pub prev: Option<Neighbor>,
    pub next: Option<Neighbor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Neighbor {
    pub id: UnitId,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ConsensusInfo {
    pub codes: Vec<CodeId>,
    pub by: CoderId,
    pub t: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct AgreementPairsInfo {
    pub pairs: Vec<PairAgreement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CompareInfo {
    /// Units in scope.
    pub in_scope: usize,
    /// Units listed, over all pages.
    pub total: usize,
    pub pages: usize,
    /// The page shown (0-based).
    pub page: usize,
    pub units: Vec<CompareUnit>,
    /// Units whose consensus `accept_unanimous` would set in this scope.
    pub unanimous: usize,
    /// Those of them that have a different consensus now.
    pub unanimous_replacing: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CompareUnit {
    /// Its position and neighbors are those in the scope's view, or in `view` unfiltered.
    pub unit: PageUnit,
    pub disagreement: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct LocateInfo {
    /// `null` when the view does not show the unit.
    pub page: Option<usize>,
    pub position: Option<usize>,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SelectInfo {
    pub units: Vec<UnitId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ValuesInfo {
    /// In natural order, empty ones last.
    pub values: Vec<ValueInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ValueInfo {
    pub value: String,
    /// How many units have it.
    pub units: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SelectionInfo {
    /// Distinct known units among those asked about.
    pub units: usize,
    /// For each live code, how many of them carry it in my coding.
    pub codes: BTreeMap<CodeId, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ImpactInfo {
    /// Codes that would go: the node itself if a code, every code beneath it, and the
    /// codes merged into them.
    pub codes: usize,
    /// Codings of those codes, counted per coder and unit, across all coders.
    pub codings: usize,
    /// Consensus sets that contain one of them.
    pub consensus: usize,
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
    /// The colors offered for nodes, in the order new top-level nodes get them.
    pub palette: Vec<String>,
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
    /// The project's own views in the order of `project.json`, then the others by name,
    /// then id.
    pub views: Vec<ViewInfo>,
    /// What to show if there is no view (SPEC §6.6), for this project's fields.
    pub default_view: ViewDef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ViewInfo {
    pub id: ViewId,
    pub def: ViewDef,
    /// Who saved the current definition, and when; `null` if it is the one in
    /// `project.json`.
    pub by: Option<CoderId>,
    pub t: Option<u64>,
}

pub fn run(session: &Session, query: &Query) -> Result<QueryResult> {
    Ok(match query {
        Query::Project {} => QueryResult::Project(Box::new(project(session))),
        Query::Codebook {} => QueryResult::Codebook(codebook(session)),
        Query::Views {} => QueryResult::Views(views(session)),
        Query::Page {
            view,
            search,
            narrow,
            page,
        } => QueryResult::Page(page_of(
            session,
            &view.narrowed(narrow),
            search.as_deref(),
            *page,
        )?),
        Query::Locate {
            view,
            search,
            narrow,
            unit,
        } => QueryResult::Locate(locate(
            session,
            &view.narrowed(narrow),
            search.as_deref(),
            unit,
        )?),
        Query::Values {
            view,
            search,
            narrow,
            field,
        } => QueryResult::Values(values(session, view, search.as_deref(), narrow, field)?),
        Query::Select {
            view,
            search,
            narrow,
        } => QueryResult::Select(SelectInfo {
            units: placed(session, &view.narrowed(narrow), search.as_deref())?
                .into_iter()
                .filter_map(|p| session.dataset().units().get(p.index).map(|u| u.id.clone()))
                .collect(),
        }),
        Query::Compare {
            view,
            scope,
            show,
            page,
        } => QueryResult::Compare(compare(session, view, scope, *show, *page)?),
        Query::Agreement { scope, coders } => {
            let live = session.effective().displayed();
            QueryResult::Agreement(
                tally(session, scope, coders.as_deref())?
                    .info(live.iter().filter_map(NodeId::as_code)),
            )
        }
        Query::AgreementPairs {
            scope,
            coders,
            code,
        } => QueryResult::AgreementPairs(AgreementPairsInfo {
            pairs: tally(session, scope, coders.as_deref())?.pairs(code),
        }),
        Query::Summary {
            scope,
            source,
            by_field,
        } => {
            let ctx = session.view_context();
            QueryResult::Summary(summarize(
                &scope_units(scope, &ctx)?,
                source,
                by_field.as_deref(),
                &ctx,
            )?)
        }
        Query::Selection { units } => QueryResult::Selection(selection(session, units)),
        Query::Impact { id } => QueryResult::Impact(impact(session, id)?),
    })
}

/// The units a view shows, after checking the definition.
fn placed<'s>(
    session: &'s Session,
    view: &ViewDef,
    search: Option<&str>,
) -> Result<Vec<Placed<'s>>> {
    view.validate(session.dataset().fields())?;
    Ok(walk(view, search, &session.view_context()))
}

fn fields_of(session: &Session, index: usize) -> BTreeMap<String, String> {
    let fields = session.dataset().fields();
    session
        .dataset()
        .units()
        .get(index)
        .map(|u| {
            fields
                .iter()
                .cloned()
                .zip(u.values.iter().cloned())
                .collect()
        })
        .unwrap_or_default()
}

/// The unit at `position` of a walk, with everyone's work on it.
fn page_unit(session: &Session, all: &[Placed], position: usize) -> Option<PageUnit> {
    let eff = session.effective();
    let p = all.get(position)?;
    let id = &session.dataset().units().get(p.index)?.id;
    let neighbor = |at: Option<usize>| {
        at.and_then(|i| all.get(i))
            .filter(|other| other.group == p.group)
            .and_then(|p| {
                let id = session.dataset().units().get(p.index)?.id.clone();
                Some(Neighbor {
                    id,
                    fields: fields_of(session, p.index),
                })
            })
    };
    Some(PageUnit {
        id: id.clone(),
        position,
        group: p.group.iter().map(|g| (*g).to_owned()).collect(),
        fields: fields_of(session, p.index),
        codes: eff
            .coders
            .iter()
            .filter_map(|(c, s)| {
                s.codes
                    .get(id)
                    .map(|set| (c.clone(), set.iter().cloned().collect()))
            })
            .collect(),
        consensus: eff.consensus.get(id).map(|c| ConsensusInfo {
            codes: c.codes.iter().cloned().collect(),
            by: c.by.clone(),
            t: c.t,
        }),
        notes: eff
            .coders
            .iter()
            .filter_map(|(c, s)| s.notes.get(id).map(|n| (c.clone(), n.clone())))
            .collect(),
        discuss: eff
            .coders
            .iter()
            .filter(|(_, s)| s.discuss.contains(id))
            .map(|(c, _)| c.clone())
            .collect(),
        prev: neighbor(position.checked_sub(1)),
        next: neighbor(position.checked_add(1)),
    })
}

fn page_of(
    session: &Session,
    view: &ViewDef,
    search: Option<&str>,
    page: usize,
) -> Result<PageInfo> {
    let all = placed(session, view, search)?;
    let size = page_size(view);
    let units = (page.saturating_mul(size)..all.len())
        .take(size)
        .filter_map(|position| page_unit(session, &all, position))
        .collect();
    Ok(PageInfo {
        total: all.len(),
        pages: all.len().div_ceil(size.max(1)),
        page,
        page_size: size,
        units,
    })
}

fn compare(
    session: &Session,
    view: &ViewDef,
    scope: &Scope,
    show: Show,
    page: usize,
) -> Result<CompareInfo> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let (all, size) = match scope {
        Scope::View {
            view,
            search,
            narrow,
        } => (
            placed(session, &view.narrowed(narrow), search.as_deref())?,
            view.page_size,
        ),
        Scope::All {} | Scope::Units { .. } => {
            let unfiltered = ViewDef {
                filters: Vec::new(),
                ..view.clone()
            };
            (placed(session, &unfiltered, None)?, view.page_size)
        }
    };
    let size = (size as usize).max(1);

    let mut listed = Vec::new();
    let (mut unanimous, mut unanimous_replacing) = (0, 0);
    for (position, p) in all.iter().enumerate() {
        let Some(unit) = session.dataset().units().get(p.index) else {
            continue;
        };
        if !in_scope.contains(&p.index) {
            continue;
        }
        let current = eff.consensus.get(&unit.id);
        if let Some(set) = eff.unanimous(&unit.id)
            && current.is_none_or(|c| &c.codes != set)
        {
            unanimous += 1;
            unanimous_replacing += usize::from(current.is_some());
        }
        let disagreement = eff.disagreement(&unit.id);
        if match show {
            Show::All => true,
            Show::Disagreements => disagreement,
            Show::Unresolved => current.is_none(),
        } {
            listed.push((position, disagreement));
        }
    }
    let pages = listed.len().div_ceil(size);
    let page = page.min(pages.saturating_sub(1));
    Ok(CompareInfo {
        in_scope: in_scope.len(),
        total: listed.len(),
        pages,
        page,
        units: listed
            .iter()
            .skip(page * size)
            .take(size)
            .filter_map(|(position, disagreement)| {
                Some(CompareUnit {
                    unit: page_unit(session, &all, *position)?,
                    disagreement: *disagreement,
                })
            })
            .collect(),
        unanimous,
        unanimous_replacing,
    })
}

/// Counts the codings of `coders`, or of everyone who coded a unit in scope.
fn tally(session: &Session, scope: &Scope, coders: Option<&[CoderId]>) -> Result<Tally> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let units = || {
        in_scope
            .iter()
            .filter_map(|i| session.dataset().units().get(*i))
            .map(|u| &u.id)
    };
    let coders: BTreeSet<CoderId> = match coders {
        Some(chosen) => chosen.iter().cloned().collect(),
        None => eff
            .coders
            .iter()
            .filter(|(_, s)| units().any(|u| s.codes.contains_key(u)))
            .map(|(id, _)| id.clone())
            .collect(),
    };
    if let Some(unknown) = coders.iter().find(|c| !eff.coders.contains_key(*c)) {
        return Err(CoreError::invalid_request(format!(
            "there is no coder {unknown}"
        )));
    }
    if coders.len() < 2 {
        return Err(CoreError::invalid_request(
            "agreement needs at least two coders",
        ));
    }
    Ok(Tally::new(eff, &coders, units()))
}

fn locate(
    session: &Session,
    view: &ViewDef,
    search: Option<&str>,
    unit: &UnitId,
) -> Result<LocateInfo> {
    let all = placed(session, view, search)?;
    let position = all.iter().position(|p| {
        session
            .dataset()
            .units()
            .get(p.index)
            .is_some_and(|u| &u.id == unit)
    });
    Ok(LocateInfo {
        page: position.map(|p| p / page_size(view).max(1)),
        position,
        total: all.len(),
    })
}

fn values(
    session: &Session,
    view: &ViewDef,
    search: Option<&str>,
    narrow: &Narrow,
    field: &str,
) -> Result<ValuesInfo> {
    let others: Narrow = narrow
        .iter()
        .filter(|(f, _)| *f != field)
        .map(|(f, v)| (f.clone(), v.clone()))
        .collect();
    // Grouped by the field alone, its values come in order and equal ones together.
    let by_field = ViewDef {
        group_by: Some(Grouping::One(field.to_owned())),
        order: Order::Source {},
        ..view.narrowed(&others).into_owned()
    };
    let mut values: Vec<ValueInfo> = Vec::new();
    for p in placed(session, &by_field, search)? {
        let value = p.group.first().copied().unwrap_or_default();
        match values.last_mut() {
            Some(last) if last.value == value => last.units += 1,
            _ => values.push(ValueInfo {
                value: value.to_owned(),
                units: 1,
            }),
        }
    }
    Ok(ValuesInfo { values })
}

fn selection(session: &Session, units: &[UnitId]) -> SelectionInfo {
    let eff = session.effective();
    let mine = session.identity().and_then(|me| eff.coders.get(me));
    let known: BTreeSet<&UnitId> = units
        .iter()
        .filter(|u| session.dataset().unit(u).is_some())
        .collect();
    let mut codes: BTreeMap<CodeId, usize> = BTreeMap::new();
    for unit in &known {
        for code in mine.and_then(|m| m.codes.get(*unit)).into_iter().flatten() {
            *codes.entry(code.clone()).or_default() += 1;
        }
    }
    SelectionInfo {
        units: known.len(),
        codes,
    }
}

fn impact(session: &Session, id: &NodeId) -> Result<ImpactInfo> {
    let eff = session.effective();
    if !eff.is_live(id) {
        return Err(
            CoreError::new(ErrorCode::NotLive, format!("{id} is not in the codebook"))
                .with("node", id),
        );
    }
    let mut nodes: Vec<NodeId> = eff.beneath(id);
    nodes.push(id.clone());
    let targets: BTreeSet<CodeId> = nodes.iter().filter_map(|n| n.as_code().cloned()).collect();
    // Codes merged into a target resolve to it, so they count as it.
    let merged = eff
        .resolved
        .iter()
        .filter(|(c, r)| !targets.contains(*c) && r.as_ref().is_some_and(|r| targets.contains(r)))
        .count();
    let codings = eff
        .coders
        .values()
        .flat_map(|s| s.codes.values())
        .map(|set| set.iter().filter(|c| targets.contains(*c)).count())
        .sum();
    let consensus = eff
        .consensus
        .values()
        .filter(|c| c.codes.iter().any(|x| targets.contains(x)))
        .count();
    Ok(ImpactInfo {
        codes: targets.len() + merged,
        codings,
        consensus,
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
        for (node, units) in eff.tally(state.codes.values()) {
            counts.entry(node).or_default().insert(coder.clone(), units);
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
        palette: crate::model::PALETTE
            .iter()
            .map(|c| (*c).to_owned())
            .collect(),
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
            by: v.by.as_ref().map(|(coder, _)| coder.clone()),
            t: v.by.as_ref().map(|(_, t)| *t),
        })
        .collect();
    let project = &session.project().views;
    let place = |id: &ViewId| {
        project
            .iter()
            .position(|v| v.id == *id)
            .unwrap_or(usize::MAX)
    };
    views.sort_by_cached_key(|v| (place(&v.id), v.def.name.clone(), v.id.clone()));
    ViewsInfo {
        views,
        default_view: ViewDef::default_for(session.dataset().fields()),
    }
}
