//! Queries: pure reads of a session (`crates/core/ARCHITECTURE.md` §7).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::agreement::{AgreementInfo, PairAgreement, Tally};
use crate::codebooks::{self, Change, Conflict, MergeChoice};
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::coder::Comment;
use crate::format::json::unique_map;
use crate::format::project::ImportRecipe;
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, ProjectId, UnitId};
use crate::merge::{Book, Effective, StateFlag, coding_codebook};
use crate::model::{Color, NodeKind, Reg};
use crate::session::{FileReport, SavePlan, Session};
use crate::setup::Setup;
use crate::summary::{SummaryInfo, summarize};
use crate::view::engine::{Placed, describe, scope_units, walk};
use crate::view::place::{self, BesideInfo, PlaceInfo};
use crate::view::{Order, Scope, View, Who};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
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
    /// Which versions the project's files are in, and what converting them changes.
    Compatibility {},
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
    Compatibility(Box<crate::compat::Compatibility>),
}

/// A codebook by id and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct BookRef {
    pub id: CodebookId,
    pub name: String,
}

/// One codebook (SPEC §5.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct BookInfo {
    pub id: CodebookId,
    pub name: String,
    /// What it was made from: nothing, the codebook it is a copy of, or the two it merges.
    pub from: Vec<BookRef>,
    /// When and by whom it was made; `null` for the original codebook.
    pub made_t: Option<u64>,
    pub made_by: Option<CoderId>,
    pub locked: bool,
    /// The last time somebody locked or unlocked it, and who.
    pub lock_t: Option<u64>,
    pub lock_by: Option<CoderId>,
    /// Codes in it.
    pub codes: usize,
    /// Coders who code with it.
    pub users: Vec<CoderId>,
    /// Codings made with it: units, counted once per coder.
    pub codings: usize,
    /// Used, but defined in no available file.
    pub unknown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodebooksInfo {
    /// Oldest first, the original one first of all.
    pub books: Vec<BookInfo>,
    /// The one I code with.
    pub mine: CodebookId,
    /// The one the state is seen through now.
    pub viewing: CodebookId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodebookChanges {
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct MergePreview {
    /// Where both changed the same thing in different ways and nothing was chosen yet.
    pub conflicts: Vec<Conflict>,
    /// Codes and groups in the result.
    pub nodes: usize,
    /// Codes and groups only one side has (added there, or deleted on the other).
    pub only_a: usize,
    pub only_b: usize,
    /// Changes that only one side made.
    pub changed_a: usize,
    pub changed_b: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct OutdatedInfo {
    /// The codebook my codes of the unit were written with; `null` if it is the one I code
    /// with (or I have not coded the unit).
    pub codebook: Option<BookRef>,
    pub codes: Vec<OutdatedCode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct OutdatedCode {
    pub name: String,
    /// What it is in the codebook I code with; `null` if that one does not have it.
    pub becomes: Option<NodeRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PageInfo {
    /// The view's filters in words.
    pub filters: Vec<String>,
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
    /// The comments on it, thread by thread (SPEC §4.2).
    pub comments: Vec<CommentInfo>,
    /// Coders who flagged it for discussion.
    pub discuss: Vec<CoderId>,
    /// The adjacent units in its group, in view order (for renderers such as `diff-prev`).
    pub prev: Option<Neighbor>,
    pub next: Option<Neighbor>,
}

/// A comment as shown: threads in the order they were started, each one's replies after it in
/// the order they were posted. A deleted comment is listed only while it has replies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CommentInfo {
    pub id: CommentId,
    pub coder: CoderId,
    /// `""` if deleted.
    pub text: String,
    /// The comment whose thread this answers; `None` for one that starts a thread.
    pub reply_to: Option<CommentId>,
    /// When it was first posted (ms since the epoch).
    pub posted: u64,
    /// When it was last edited, if it was.
    pub edited: Option<u64>,
    pub deleted: bool,
}

/// The comments on a unit, as [`CommentInfo`] says.
fn comments_on(eff: &Effective, unit: &UnitId) -> Vec<CommentInfo> {
    let all: BTreeMap<&CommentId, (&CoderId, &Reg<Comment>)> = eff
        .coders
        .iter()
        .flat_map(|(coder, s)| {
            s.comments
                .get(unit)
                .into_iter()
                .flatten()
                .map(move |(id, c)| (id, (coder, c)))
        })
        .collect();
    // The thread of a comment: the one it answers, or that one's thread; itself if it answers
    // none that is here.
    let thread = |id: &CommentId| -> CommentId {
        let mut at = id.clone();
        for _ in 0..2 {
            match all.get(&at).and_then(|(_, c)| c.v.reply_to.as_ref()) {
                Some(up) if all.contains_key(up) => at = up.clone(),
                _ => break,
            }
        }
        at
    };
    let info = |id: &CommentId, coder: &CoderId, c: &Reg<Comment>, root: bool| CommentInfo {
        id: id.clone(),
        coder: coder.clone(),
        text: c.v.text.clone(),
        reply_to: (!root).then(|| thread(id)),
        posted: c.v.posted,
        edited: (c.t != c.v.posted && !c.v.deleted).then_some(c.t),
        deleted: c.v.deleted,
    };
    let mut entries: Vec<_> = all
        .iter()
        .map(|(id, (coder, c))| (*id, *coder, *c))
        .collect();
    entries.sort_by_key(|(id, _, c)| (c.v.posted, (*id).clone()));
    let mut out = Vec::new();
    for &(root, coder, c) in entries.iter().filter(|(id, ..)| thread(id) == **id) {
        let replies: Vec<_> = entries
            .iter()
            .filter(|(id, _, r)| *id != root && thread(id) == *root && !r.v.deleted)
            .collect();
        if c.v.deleted && replies.is_empty() {
            continue;
        }
        out.push(info(root, coder, c, true));
        out.extend(
            replies
                .iter()
                .map(|(id, coder, r)| info(id, coder, r, false)),
        );
    }
    out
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
    /// Units that at least one coder has coded, with any codebook.
    pub units_coded: usize,
    /// The codebook the state is seen through, and the one I code with.
    pub codebook: BookRef,
    pub my_codebook: CodebookId,
    /// Codings made with other codebooks than this one, which it leaves out.
    pub left_out: usize,
    /// My codings made with another codebook than the one I code with.
    pub outdated: usize,
    /// Codes in the codebook.
    pub codes: usize,
    pub me: Option<CoderId>,
    /// What the columns are for.
    pub setup: Setup,
    /// Who saved that, and when; `null` if it is what `project.json` says.
    pub setup_by: Option<CoderId>,
    pub setup_t: Option<u64>,
    /// Names in the codes column that no code has.
    pub unmatched_codes: Vec<String>,
    pub files: Vec<FileReport>,
    pub flags: Vec<StateFlag>,
    pub save: SavePlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CoderInfo {
    pub id: CoderId,
    pub name: String,
    /// For the codes column (SPEC §6.5), its field: nobody can be this coder.
    pub column: Option<String>,
    /// Units with at least one code, with any codebook.
    pub units_coded: usize,
    /// The codebook this coder codes with.
    pub uses: CodebookId,
}

/// The displayed codebook and its "Deleted / merged" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodebookInfo {
    pub codebook: BookRef,
    pub locked: bool,
    /// Whether I code with it.
    pub mine: bool,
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

pub fn run(session: &Session, query: &Query) -> Result<QueryResult> {
    Ok(match query {
        Query::Project {} => QueryResult::Project(Box::new(project(session))),
        Query::Codebook {} => QueryResult::Codebook(codebook(session)),
        Query::Page { view, keep, page } => QueryResult::Page(page_of(session, view, keep, *page)?),
        Query::Locate { view, keep, unit } => {
            QueryResult::Locate(locate(session, view, keep, unit)?)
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
        Query::Values { view, field } => QueryResult::Values(values(session, view, field)?),
        Query::Select { view, keep } => QueryResult::Select(SelectInfo {
            units: placed(session, view, keep)?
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
        Query::Codebooks {} => QueryResult::Codebooks(books(session)),
        Query::CompareCodebooks { old, new } => {
            let (old, new) = (state(session, old)?, state(session, new)?);
            QueryResult::CompareCodebooks(CodebookChanges {
                changes: codebooks::compare(&old, &new),
            })
        }
        Query::MergeCodebooks { a, b, choices } => {
            let since = codebooks::parted(&session.effective().books, a, b);
            let (x, y) = (state(session, a)?, state(session, b)?);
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
        Query::Outdated { unit } => QueryResult::Outdated(outdated(session, unit)?),
        Query::Compatibility {} => QueryResult::Compatibility(Box::new(session.compatibility())),
    })
}

/// The state seen through one of the project's codebooks.
fn state<'s>(session: &'s Session, id: &CodebookId) -> Result<std::borrow::Cow<'s, Effective>> {
    let eff = session.effective();
    if !eff.books.get(id).is_some_and(|b| !b.unknown) {
        return Err(
            CoreError::invalid_request(format!("there is no codebook {id}")).with("codebook", id),
        );
    }
    Ok(if &eff.codebook == id {
        std::borrow::Cow::Borrowed(eff)
    } else {
        std::borrow::Cow::Owned(session.effective_of(id))
    })
}

fn book_ref(eff: &Effective, id: &CodebookId) -> BookRef {
    BookRef {
        id: id.clone(),
        name: eff
            .books
            .get(id)
            .map_or_else(String::new, |b| b.name.clone()),
    }
}

fn books(session: &Session) -> CodebooksInfo {
    let eff = session.effective();
    let mut codings: BTreeMap<&CodebookId, usize> = BTreeMap::new();
    for state in eff.coders.values() {
        *codings.entry(&eff.codebook).or_default() += state.codes.len();
        for book in state.elsewhere.values() {
            *codings.entry(book).or_default() += 1;
        }
    }
    let mut list: Vec<&Book> = eff.books.values().collect();
    list.sort_by_key(|b| (b.made_at(), b.id.clone()));
    let books = list
        .into_iter()
        .map(|b| {
            let codes = |e: &Effective| {
                (e.displayed().iter())
                    .filter(|id| matches!(id, NodeId::Code(_)))
                    .count()
            };
            BookInfo {
                id: b.id.clone(),
                name: b.name.clone(),
                from: b.from.iter().map(|f| book_ref(eff, f)).collect(),
                made_t: b.made.as_ref().map(|m| m.0),
                made_by: b.made.as_ref().map(|m| m.1.clone()),
                locked: b.locked(),
                lock_t: b.lock.as_ref().map(|l| l.1),
                lock_by: b.lock.as_ref().map(|l| l.2.clone()),
                codes: if b.id == eff.codebook {
                    codes(eff)
                } else {
                    codes(&session.effective_of(&b.id))
                },
                users: (eff.coders.iter())
                    .filter(|(id, c)| {
                        c.uses == b.id && eff.column.as_ref().is_none_or(|col| &col.coder != *id)
                    })
                    .map(|(id, _)| id.clone())
                    .collect(),
                codings: codings.get(&b.id).copied().unwrap_or(0),
                unknown: b.unknown,
            }
        })
        .collect();
    CodebooksInfo {
        books,
        mine: session.my_codebook(),
        viewing: eff.codebook.clone(),
    }
}

fn outdated(session: &Session, unit: &UnitId) -> Result<OutdatedInfo> {
    if session.dataset().unit(unit).is_none() {
        return Err(CoreError::unknown_unit(unit));
    }
    let mine = session.my_codebook();
    let regs = session.own_document().and_then(|d| d.units.get(unit));
    let stored = regs.and_then(|r| r.codes.as_ref()).map(|r| &r.v.0);
    let written = regs.map(coding_codebook).unwrap_or_default();
    let (Some(stored), false) = (stored.filter(|c| !c.is_empty()), written == mine) else {
        return Ok(OutdatedInfo {
            codebook: None,
            codes: Vec::new(),
        });
    };
    let from = session.effective_of(&written);
    let to = state(session, &mine)?;
    let mut codes = Vec::new();
    for code in stored {
        let Some(shown) = from.resolve(code) else {
            continue;
        };
        let name = |eff: &Effective, c: &CodeId| {
            eff.node(&NodeId::Code(c.clone()))
                .map_or_else(String::new, |n| n.name.clone())
        };
        codes.push(OutdatedCode {
            name: name(&from, shown),
            becomes: to
                .resolve(shown)
                .filter(|c| to.is_live_code(c))
                .map(|c| NodeRef {
                    id: NodeId::Code(c.clone()),
                    name: name(&to, c),
                }),
        });
    }
    Ok(OutdatedInfo {
        codebook: Some(book_ref(&from, &written)),
        codes,
    })
}

/// The units a view shows, after checking it.
fn placed<'s>(session: &'s Session, view: &View, keep: &[UnitId]) -> Result<Vec<Placed<'s>>> {
    view.validate(session.dataset().fields())?;
    Ok(walk(view, keep, &session.view_context()))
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
        comments: comments_on(eff, id),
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

fn page_of(session: &Session, view: &View, keep: &[UnitId], page: usize) -> Result<PageInfo> {
    let all = placed(session, view, keep)?;
    let size = view.page_size as usize;
    let ctx = session.view_context();
    let units = (page.saturating_mul(size)..all.len())
        .take(size)
        .filter_map(|position| page_unit(session, &all, position))
        .collect();
    Ok(PageInfo {
        filters: view.filters.iter().map(|f| describe(f, &ctx)).collect(),
        total: all.len(),
        pages: all.len().div_ceil(size.max(1)),
        page,
        page_size: size,
        units,
    })
}

fn compare(
    session: &Session,
    view: &View,
    scope: &Scope,
    show: Show,
    page: usize,
) -> Result<CompareInfo> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let all = match scope {
        Scope::View { view } => placed(session, view, &[])?,
        Scope::All {} | Scope::Units { .. } => {
            let unfiltered = View {
                filters: Vec::new(),
                ..view.clone()
            };
            placed(session, &unfiltered, &[])?
        }
    };
    let size = (view.page_size as usize).max(1);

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

fn locate(session: &Session, view: &View, keep: &[UnitId], unit: &UnitId) -> Result<LocateInfo> {
    let all = placed(session, view, keep)?;
    let position = all.iter().position(|p| {
        session
            .dataset()
            .units()
            .get(p.index)
            .is_some_and(|u| &u.id == unit)
    });
    Ok(LocateInfo {
        page: position.map(|p| p / (view.page_size as usize).max(1)),
        position,
        total: all.len(),
    })
}

fn values(session: &Session, view: &View, field: &str) -> Result<ValuesInfo> {
    // Grouped by the field alone, its values come in order and equal ones together.
    let by_field = View {
        group_by: vec![field.to_owned()],
        order: Order::Source {},
        ..view.clone()
    };
    let mut values: Vec<ValueInfo> = Vec::new();
    for p in placed(session, &by_field, &[])? {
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
    let (setup, saved) = session.setup();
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
                column: eff
                    .column
                    .as_ref()
                    .filter(|column| column.coder == *id)
                    .and(setup.codes.as_ref())
                    .map(|codes| codes.field.clone()),
                units_coded: c.codes.len() + c.elsewhere.len(),
                uses: c.uses.clone(),
            })
            .collect(),
        units_coded: eff
            .coders
            .values()
            .flat_map(|c| c.codes.keys().chain(c.elsewhere.keys()))
            .collect::<BTreeSet<_>>()
            .len(),
        codebook: book_ref(eff, &eff.codebook),
        my_codebook: session.my_codebook(),
        left_out: eff.coders.values().map(|c| c.elsewhere.len()).sum(),
        outdated: session.own_document().map_or(0, |doc| {
            let mine = doc.uses();
            (doc.units.values())
                .filter(|u| u.codes.as_ref().is_some_and(|c| !c.v.0.is_empty()))
                .filter(|u| coding_codebook(u) != mine)
                .count()
        }),
        codes: eff
            .displayed()
            .iter()
            .filter(|id| matches!(id, NodeId::Code(_)))
            .count(),
        me: session.identity().cloned(),
        setup: setup.clone(),
        setup_by: saved.map(|s| s.by.clone()),
        setup_t: saved.map(|s| s.t),
        unmatched_codes: eff
            .column
            .as_ref()
            .map(|c| c.unmatched.clone())
            .unwrap_or_default(),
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
        codebook: book_ref(eff, &eff.codebook),
        locked: eff.book().is_some_and(Book::locked),
        mine: eff.codebook == session.my_codebook(),
        tree,
        trash,
        merged,
        palette: crate::model::PALETTE
            .iter()
            .map(|c| (*c).to_owned())
            .collect(),
    }
}
