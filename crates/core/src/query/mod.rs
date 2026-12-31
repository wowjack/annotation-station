//! Queries: pure reads of a session (`crates/core/ARCHITECTURE.md` §7).

mod codebook;
mod compare;
mod left_out;
mod page;
mod project;
mod recheck;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use codebook::{
    BookInfo, BookRef, CodebookChanges, CodebookInfo, CodebooksInfo, ImpactInfo, MergePreview,
    MergedEntry, NodeCommentsInfo, OutdatedCode, OutdatedInfo, SelectionInfo, TrashEntry, TreeNode,
};
pub(crate) use compare::agreement;
pub use compare::{AgreementPairsInfo, CompareInfo, CompareUnit, Show};
pub use left_out::{
    LeftOutCoding, LeftOutComment, LeftOutCounts, LeftOutEntry, LeftOutInfo, LeftOutUnit,
    LeftOutWork, OwnLeftOut,
};
pub use page::{
    ConsensusInfo, LocateInfo, Neighbor, PageInfo, PageUnit, SelectInfo, ValueInfo, ValuesInfo,
    Withheld,
};
pub use project::{CoderInfo, ProjectInfo};
pub use recheck::{CodeNews, CountedNews, NewValues, RecheckInfo, UnitNews};

use crate::agreement::AgreementInfo;
use crate::codebooks::{self, MergeChoice};
use crate::error::{CoreError, Result};
use crate::format::json::unique_map;
use crate::ids::{CodeId, CodebookId, CoderId, NodeId, UnitId};
use crate::session::Session;
use crate::summary::{SummaryInfo, summarize};
use crate::view::engine::scope_units;
use crate::view::place::{self, BesideInfo, PlaceInfo};
use crate::view::{Scope, View, Who};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Query {
    Project {},
    Codebook {},
    /// One page of a view (0-based).
    Page {
        view: View,
        /// Units of the view that stay in it even if they no longer match its filters: the
        /// ones on the screen, so that coding a unit does not take it away.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Vec<UnitId>>"))]
        keep: Vec<UnitId>,
        page: usize,
    },
    /// Where a unit is in a view, with the units kept in it as for `Page`.
    Locate {
        view: View,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Vec<UnitId>>"))]
        keep: Vec<UnitId>,
        unit: UnitId,
    },
    /// Where a unit is among the groups of a view, and where one can go from there.
    Place {
        /// Without the groups one stays in.
        view: View,
        /// The groups one stays in: a value for some of the fields the view groups by.
        #[serde(deserialize_with = "unique_map")]
        within: BTreeMap<String, String>,
        /// As for `page`.
        keep: Vec<UnitId>,
        unit: UnitId,
    },
    /// What there is to choose from at one level of a place: the groups beside the unit's
    /// own, or the units of its innermost group.
    Beside {
        view: View,
        #[serde(deserialize_with = "unique_map")]
        within: BTreeMap<String, String>,
        keep: Vec<UnitId>,
        unit: UnitId,
        level: usize,
    },
    /// Every unit of a view, in order ("Select all N shown").
    Select {
        view: View,
        /// As for `page`.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Vec<UnitId>>"))]
        keep: Vec<UnitId>,
    },
    /// The values of a field among the units of a view, to choose from.
    Values {
        view: View,
        field: String,
    },
    /// One page (0-based) of the units in scope with everyone's coding and the consensus.
    /// A page past the end gives the last one: rows leave the list as they are resolved.
    Compare {
        /// The page size, and the order and groups for a scope that is not itself a view.
        /// Its filters are ignored.
        view: View,
        scope: Scope,
        show: Show,
        page: usize,
    },
    /// How far coders agree, code by code (§9).
    Agreement {
        scope: Scope,
        /// At least two; everyone who coded a unit in scope if left out.
        #[cfg_attr(feature = "typegen", ts(optional))]
        coders: Option<Vec<CoderId>>,
    },
    /// Cohen's κ of one code for every pair of those coders.
    AgreementPairs {
        scope: Scope,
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
    /// Every codebook of the project.
    Codebooks {},
    /// What changed from codebook `old` to codebook `new`.
    CompareCodebooks {
        old: CodebookId,
        new: CodebookId,
    },
    /// What merging two codebooks takes from each, and what is still to be chosen.
    MergeCodebooks {
        a: CodebookId,
        b: CodebookId,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Vec<MergeChoice>>"))]
        choices: Vec<MergeChoice>,
    },
    /// My codes of a unit that I coded with another codebook, and what each becomes in mine.
    Outdated {
        unit: UnitId,
    },
    /// The comments on a code or group.
    NodeComments {
        id: NodeId,
    },
    /// What I should look at again, and what changed since I coded it.
    Recheck {},
    /// Everything that is left out, by whom and when.
    LeftOut {},
    /// How many codings in scope are left out, and whose.
    LeftOutIn {
        scope: Scope,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "query", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum QueryResult {
    Project(Box<ProjectInfo>),
    Codebook(CodebookInfo),
    Page(PageInfo),
    Locate(LocateInfo),
    Place(PlaceInfo),
    Beside(BesideInfo),
    Select(SelectInfo),
    Values(ValuesInfo),
    Compare(CompareInfo),
    Agreement(AgreementInfo),
    AgreementPairs(AgreementPairsInfo),
    Summary(SummaryInfo),
    Selection(SelectionInfo),
    Impact(ImpactInfo),
    Codebooks(CodebooksInfo),
    CompareCodebooks(CodebookChanges),
    MergeCodebooks(MergePreview),
    Outdated(OutdatedInfo),
    NodeComments(NodeCommentsInfo),
    Recheck(RecheckInfo),
    LeftOut(LeftOutInfo),
    LeftOutIn(LeftOutCounts),
}

pub fn run(session: &Session, query: &Query) -> Result<QueryResult> {
    Ok(match query {
        Query::Project {} => QueryResult::Project(Box::new(project::project(session))),
        Query::Codebook {} => QueryResult::Codebook(codebook::codebook(session)),
        Query::Page { view, keep, page } => {
            QueryResult::Page(page::page_of(session, view, keep, *page)?)
        }
        Query::Locate { view, keep, unit } => {
            QueryResult::Locate(page::locate(session, view, keep, unit)?)
        }
        Query::Place {
            view,
            within,
            keep,
            unit,
        } => QueryResult::Place(place::of(
            view,
            within,
            keep,
            unit,
            &session.view_context(),
        )?),
        Query::Beside {
            view,
            within,
            keep,
            unit,
            level,
        } => QueryResult::Beside(BesideInfo {
            steps: place::beside(view, within, keep, unit, *level, &session.view_context())?,
        }),
        Query::Values { view, field } => QueryResult::Values(page::values(session, view, field)?),
        Query::Select { view, keep } => QueryResult::Select(SelectInfo {
            units: page::placed(session, view, keep)?
                .into_iter()
                .map(|p| p.unit.id.clone())
                .collect(),
        }),
        Query::Compare {
            view,
            scope,
            show,
            page,
        } => QueryResult::Compare(compare::compare(session, view, scope, *show, *page)?),
        Query::Agreement { scope, coders } => {
            QueryResult::Agreement(agreement(session, scope, coders.as_deref())?)
        }
        Query::AgreementPairs {
            scope,
            coders,
            code,
        } => {
            // A merged code counts as the other one, and a deleted one as nothing.
            let shown = session.effective().resolve(code).ok_or_else(|| {
                CoreError::invalid_request(format!("there is no code {code}")).with("code", code)
            })?;
            QueryResult::AgreementPairs(AgreementPairsInfo {
                pairs: compare::tally(session, scope, coders.as_deref())?.pairs(shown),
            })
        }
        Query::Summary {
            scope,
            source,
            by_field,
        } => QueryResult::Summary(summary(session, scope, source, by_field.as_deref())?),
        Query::Selection { units } => QueryResult::Selection(codebook::selection(session, units)),
        Query::Impact { id } => QueryResult::Impact(codebook::impact(session, id)?),
        Query::Codebooks {} => QueryResult::Codebooks(codebook::books(session)),
        Query::CompareCodebooks { old, new } => {
            let (old, new) = (session.seen_through(old)?, session.seen_through(new)?);
            QueryResult::CompareCodebooks(CodebookChanges {
                changes: codebooks::compare(&old, &new),
            })
        }
        Query::MergeCodebooks { a, b, choices } => {
            let since = codebooks::can_be_merged(session.effective(), a, b)?;
            let (x, y) = (session.seen_through(a)?, session.seen_through(b)?);
            let merged = codebooks::merge(&x, &y, since, choices)?;
            QueryResult::MergeCodebooks(MergePreview {
                nodes: merged.nodes.len(),
                conflicts: merged.conflicts,
                only_a: merged.only_a,
                only_b: merged.only_b,
                changed_a: merged.changed_a,
                changed_b: merged.changed_b,
            })
        }
        Query::Outdated { unit } => QueryResult::Outdated(codebook::outdated(session, unit)?),
        Query::NodeComments { id } => {
            QueryResult::NodeComments(codebook::node_comments(session, id)?)
        }
        Query::Recheck {} => QueryResult::Recheck(recheck::recheck(session)),
        Query::LeftOut {} => QueryResult::LeftOut(left_out::left_out(session)),
        Query::LeftOutIn { scope } => QueryResult::LeftOutIn(left_out::counts(session, scope)?),
    })
}

/// How many of the units in `scope` carry each code in the layer `source`.
pub(crate) fn summary(
    session: &Session,
    scope: &Scope,
    source: &Who,
    by_field: Option<&str>,
) -> Result<SummaryInfo> {
    let ctx = session.view_context();
    summarize(&scope_units(scope, &ctx)?, source, by_field, &ctx)
}
