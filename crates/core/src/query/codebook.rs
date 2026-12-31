//! Codebooks: the one the state is seen through, as a tree, and all of the project's; and what
//! a node or a selection of units is coded with.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::left_out;
use crate::codebooks::{Change, Conflict};
use crate::comments::{CommentInfo, Comments};
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::coder::{CodeSet, CommentedOn};
use crate::ids::{CodeId, CodebookId, CoderId, GroupId, NodeId, UnitId};
use crate::merge::{Book, Decision, Effective, NodeRef, StateFlag, Won, coding_codebook};
use crate::model::{Color, NodeKind};
use crate::session::Session;

/// A codebook by id and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct BookRef {
    pub id: CodebookId,
    pub name: String,
}

/// One codebook (SPEC §5.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
    /// Who deleted it and when, if it is deleted.
    pub deleted: Option<Decision>,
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodebooksInfo {
    /// Oldest first, the original one first of all.
    pub books: Vec<BookInfo>,
    /// The one I code with.
    pub mine: CodebookId,
    /// The one the state is seen through now.
    pub viewing: CodebookId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodebookChanges {
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OutdatedInfo {
    /// The codebook my codes of the unit were written with; `null` if it is the one I code
    /// with (or I have not coded the unit).
    pub codebook: Option<BookRef>,
    pub codes: Vec<OutdatedCode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OutdatedCode {
    pub name: String,
    /// What it is in the codebook I code with; `null` if that one does not have it.
    pub becomes: Option<NodeRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SelectionInfo {
    /// Distinct known units among those asked about.
    pub units: usize,
    /// For each live code, how many of them carry it in my coding.
    pub codes: BTreeMap<CodeId, usize>,
    /// How many of them have codes of mine, be they of another codebook.
    pub with_codes: usize,
    /// On how many of them I said that nothing applies.
    pub nothing_applies: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ImpactInfo {
    /// Codes that would go: the node itself if a code, every code beneath it, and the
    /// codes merged into them.
    pub codes: usize,
    /// Codings of those codes, counted per coder and unit, across all coders.
    pub codings: usize,
    /// Consensus sets that contain one of them.
    pub consensus: usize,
}

/// The displayed codebook and its "Deleted / merged" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodebookInfo {
    pub codebook: BookRef,
    pub locked: bool,
    /// Whether I code with it.
    pub mine: bool,
    /// Every live node, depth first in display order.
    pub tree: Vec<TreeNode>,
    /// Units on which nothing applies, per coder.
    pub nothing_applies: BTreeMap<CoderId, usize>,
    /// Restorable deletions, newest first.
    pub trash: Vec<TrashEntry>,
    /// Codes and groups merged into others.
    pub merged: Vec<MergedEntry>,
    /// The colors offered for nodes, in the order new top-level nodes get them.
    pub palette: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
    /// Comments on it and on what is merged into it.
    pub comments: usize,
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct TrashEntry {
    pub stamp: u64,
    pub by: CoderId,
    /// The node that was deleted.
    pub node: NodeRef,
    /// How many others went with it: what was in it, or merged into it.
    pub others: usize,
    /// Comments on it.
    pub comments: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergedEntry {
    pub node: NodeRef,
    pub into: NodeRef,
    /// Comments on it and on what is merged into it in turn.
    pub comments: usize,
}

/// The comments on a code or group (SPEC §5.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct NodeCommentsInfo {
    pub node: NodeRef,
    pub color: Option<Color>,
    /// Thread by thread, as on a unit.
    pub comments: Vec<CommentInfo>,
}

pub(super) fn book_ref(eff: &Effective, id: &CodebookId) -> BookRef {
    BookRef {
        id: id.clone(),
        name: eff
            .books
            .get(id)
            .map_or_else(String::new, |b| b.name.clone()),
    }
}

/// How many codes the codebook has.
pub(super) fn codes_in(eff: &Effective) -> usize {
    let displayed = eff.displayed();
    displayed.iter().filter_map(NodeId::as_code).count()
}

fn node_ref(eff: &Effective, id: &NodeId) -> NodeRef {
    let unnamed = || NodeRef {
        id: id.clone(),
        name: String::new(),
    };
    eff.node(id).map_or_else(unnamed, NodeRef::from)
}

fn comments_on<'a>(eff: &'a Effective, id: &NodeId) -> Comments<'a> {
    Comments::on(eff, &CommentedOn::Node { node: id.clone() })
}

/// The comments on a code or group, be it deleted or merged into another one.
pub(super) fn node_comments(session: &Session, id: &NodeId) -> Result<NodeCommentsInfo> {
    let eff = session.effective();
    let node = eff.node(id).ok_or_else(|| {
        CoreError::invalid_request(format!("there is no {id} in this codebook")).with("node", id)
    })?;
    Ok(NodeCommentsInfo {
        node: node.into(),
        color: node.color.clone().or_else(|| node.own_color.clone()),
        comments: comments_on(eff, id).list(),
    })
}

pub(super) fn codebook(session: &Session) -> CodebookInfo {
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
            kind: id.kind(),
            name: node.name.clone(),
            description: node.description.clone(),
            color: node.color.clone(),
            own_color: node.own_color.clone(),
            parent: node.displayed_parent.clone(),
            depth,
            counts: counts.remove(id).unwrap_or_default(),
            comments: comments_on(eff, id).count(),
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
            stamp: e.decided.t,
            by: e.decided.by.clone(),
            node: node_ref(eff, &e.top),
            others: e.nodes.len().saturating_sub(1),
            comments: comments_on(eff, &e.top).count(),
        })
        .collect();
    let merged = eff
        .merged
        .iter()
        .map(|(from, into)| MergedEntry {
            node: node_ref(eff, from),
            into: node_ref(eff, into),
            comments: comments_on(eff, from).count(),
        })
        .collect();
    let nothing_applies = eff.coders.iter().filter_map(|(coder, state)| {
        let units = state.codes.values().filter(|c| c.is_empty()).count();
        (units > 0).then(|| (coder.clone(), units))
    });
    CodebookInfo {
        codebook: book_ref(eff, &eff.codebook),
        locked: eff.book().is_some_and(Book::locked),
        mine: eff.codebook == session.my_codebook(),
        tree,
        nothing_applies: nothing_applies.collect(),
        trash,
        merged,
        palette: crate::model::PALETTE
            .iter()
            .map(|c| (*c).to_owned())
            .collect(),
    }
}

pub(super) fn books(session: &Session) -> CodebooksInfo {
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
        .map(|b| BookInfo {
            id: b.id.clone(),
            name: b.name.clone(),
            from: b.from.iter().map(|f| book_ref(eff, f)).collect(),
            made_t: b.made.as_ref().map(|m| m.t),
            made_by: b.made.as_ref().map(|m| m.by.clone()),
            locked: b.locked(),
            lock_t: b.lock.as_ref().map(|l| l.t),
            lock_by: b.lock.as_ref().map(|l| l.by.clone()),
            deleted: (b.deletion.as_ref()).filter(|d| d.v).map(Won::decided),
            codes: if b.id == eff.codebook {
                codes_in(eff)
            } else {
                codes_in(&session.effective_of(&b.id))
            },
            users: (eff.coders.iter())
                .filter(|(id, c)| {
                    c.uses == b.id && eff.column.as_ref().is_none_or(|col| &col.coder != *id)
                })
                .map(|(id, _)| id.clone())
                .collect(),
            codings: codings.get(&b.id).copied().unwrap_or(0),
            unknown: b.unknown,
        })
        .collect();
    CodebooksInfo {
        books,
        mine: session.my_codebook(),
        viewing: eff.codebook.clone(),
    }
}

pub(super) fn outdated(session: &Session, unit: &UnitId) -> Result<OutdatedInfo> {
    if session.dataset().unit(unit).is_none() {
        return Err(CoreError::unknown_unit(unit));
    }
    let mine = session.my_codebook();
    let regs = session.own_document().and_then(|d| d.units.get(unit));
    let coding = regs.and_then(|r| Some((r.codes.as_ref()?.v.as_ref()?, coding_codebook(r))));
    let coding = coding.filter(|_| left_out::mine(session, unit).is_none());
    let Some((CodeSet(stored), written)) = coding.filter(|(_, written)| *written != mine) else {
        return Ok(OutdatedInfo {
            codebook: None,
            codes: Vec::new(),
        });
    };
    let from = session.effective_of(&written);
    let to = session.seen_through(&mine)?;
    let mut codes = Vec::new();
    let mut listed = BTreeSet::new();
    for code in stored {
        let Some(shown) = from.resolve(code).filter(|code| listed.insert(*code)) else {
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
                .filter(|c| to.has_code(c))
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

pub(super) fn impact(session: &Session, id: &NodeId) -> Result<ImpactInfo> {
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
        .filter(|c| c.v.iter().any(|x| targets.contains(x)))
        .count();
    Ok(ImpactInfo {
        codes: targets.len() + merged,
        codings,
        consensus,
    })
}

pub(super) fn selection(session: &Session, units: &[UnitId]) -> SelectionInfo {
    let eff = session.effective();
    let mine = session.identity().and_then(|me| eff.coders.get(me));
    let known: BTreeSet<&UnitId> = units
        .iter()
        .filter(|u| session.dataset().unit(u).is_some())
        .collect();
    let mut info = SelectionInfo {
        units: known.len(),
        codes: BTreeMap::new(),
        with_codes: 0,
        nothing_applies: 0,
    };
    for unit in known {
        let codes = mine.and_then(|m| m.codes.get(unit));
        if codes.is_some_and(BTreeSet::is_empty) {
            info.nothing_applies += 1;
        } else if codes.is_some() || mine.is_some_and(|m| m.elsewhere.contains_key(unit)) {
            info.with_codes += 1;
        }
        for code in codes.into_iter().flatten() {
            *info.codes.entry(code.clone()).or_default() += 1;
        }
    }
    info
}
