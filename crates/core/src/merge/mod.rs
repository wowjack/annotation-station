//! The effective state: what a set of coder documents means (FORMATS §5), seen through one
//! of the project's codebooks. Rebuilt from scratch whenever anything changes
//! (`crates/core/ARCHITECTURE.md` §8).

mod build;
pub(crate) mod winner;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::codes_column::ColumnState;
use crate::error::{CoreError, Result};
use crate::format::coder::{CoderDoc, Coding, Comment, Part, Said, UnitRegs};
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId};
use crate::model::{Color, Reg};
use crate::setup::Setup;

pub(crate) use build::left_out;
pub use winner::Won;

/// Name of a node nobody named (FORMATS §4.3).
pub const UNNAMED: &str = "(unnamed)";
/// Name of a code that is used but defined in no available file (FORMATS §5.4 rule 1).
pub const UNKNOWN_CODE: &str = "(unknown code)";
/// Name of the original codebook until somebody names it (FORMATS §4.6).
pub const ORIGINAL_NAME: &str = "Codebook";
/// Name of a codebook that is used but defined in no available file.
pub const UNKNOWN_CODEBOOK: &str = "(unknown codebook)";

/// What a codebook is called that nobody named.
pub(crate) fn default_name(book: &CodebookId) -> &'static str {
    if book == &CodebookId::original() {
        ORIGINAL_NAME
    } else {
        UNNAMED
    }
}

/// Everything the documents say, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effective {
    /// The codebook this state is seen through: its nodes, the codings made with it, its
    /// consensus.
    pub codebook: CodebookId,
    /// Every codebook of the project.
    pub books: BTreeMap<CodebookId, Book>,
    pub coders: BTreeMap<CoderId, CoderState>,
    /// Every node, including deleted, merged-away and placeholder ones.
    pub nodes: BTreeMap<NodeId, Node>,
    /// Displayed top-level nodes, in order.
    pub roots: Vec<NodeId>,
    /// `resolve` of every code: `None` if the code is deleted.
    pub resolved: BTreeMap<CodeId, Option<CodeId>>,
    /// The same in each other codebook that somebody coded with.
    pub resolved_elsewhere: BTreeMap<CodebookId, BTreeMap<CodeId, Option<CodeId>>>,
    /// Restorable deletions, newest first.
    pub trash: Vec<Deletion>,
    /// Accepted merge links (rule 6), between nodes of the same kind.
    pub merged: BTreeMap<NodeId, NodeId>,
    /// The setup a coder saved last; `None` if the project's own one counts.
    pub setup: Option<Won<Setup>>,
    /// Whether units are coded independently, if a coder said so.
    pub independent: Option<Won<bool>>,
    /// The codes column, once added (`codes_column`).
    pub column: Option<ColumnState>,
    /// The consensus of every unit that has one: no codes if the team agreed that nothing applies.
    pub consensus: BTreeMap<UnitId, Won<BTreeSet<CodeId>>>,
    pub flags: Vec<StateFlag>,
    /// The winning registers of every node that has one.
    pub regs: BTreeMap<NodeId, BTreeMap<Part, Won<Said>>>,
    /// The winning `root_children` register.
    pub root_order: Option<Reg<Vec<NodeId>>>,
}

/// One codebook of the project (FORMATS §5.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub id: CodebookId,
    pub name: String,
    /// What it was made from.
    pub from: Vec<CodebookId>,
    /// When and by whom it was made; `None` for the original codebook.
    pub made: Option<Decision>,
    /// The winning `locked` register.
    pub lock: Option<Won<bool>>,
    /// The winning `deleted` register.
    pub deletion: Option<Won<bool>>,
    /// Used, but defined in no available file.
    pub unknown: bool,
}

impl Book {
    /// One that is used, but defined in no available file.
    fn unknown(id: CodebookId) -> Self {
        Self {
            id,
            name: UNKNOWN_CODEBOOK.to_owned(),
            from: Vec::new(),
            made: None,
            lock: None,
            deletion: None,
            unknown: true,
        }
    }

    pub fn locked(&self) -> bool {
        self.lock.as_ref().is_some_and(|l| l.v)
    }

    pub fn deleted(&self) -> bool {
        self.deletion.as_ref().is_some_and(|d| d.v)
    }

    /// When it was made: 0 for the original codebook.
    pub fn made_at(&self) -> u64 {
        self.made.as_ref().map_or(0, |made| made.t)
    }
}

/// One coder's personal layer, resolved (FORMATS §5.5), on units that count. Codings and flags
/// that are left out are not in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoderState {
    pub name: String,
    /// The codebook this coder codes with.
    pub uses: CodebookId,
    /// Units this coder has coded with this codebook: their resolved codes, none where nothing
    /// applies.
    pub codes: BTreeMap<UnitId, BTreeSet<CodeId>>,
    /// Units this coder coded with another codebook, and which. Not those whose codes are all
    /// deleted there.
    pub elsewhere: BTreeMap<UnitId, CodebookId>,
    /// Their comments on each unit, deleted ones and those left out too.
    pub comments: BTreeMap<UnitId, BTreeMap<CommentId, Reg<Comment>>>,
    /// Their comments on each code and group, deleted ones and those left out too.
    pub code_comments: BTreeMap<NodeId, BTreeMap<CommentId, Reg<Comment>>>,
    /// Units this coder flagged.
    pub flagged: BTreeSet<UnitId>,
    pub left_out: LeftOut,
}

/// What of a coder's work is left out (FORMATS §5.12): the registers that count.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LeftOut {
    /// Up to which stamp everything they did is.
    pub all: Option<Won<u64>>,
    /// Up to which stamp their codes and flag on a unit are.
    pub units: BTreeMap<UnitId, Won<u64>>,
    pub comments: BTreeMap<CommentId, Won<u64>>,
}

impl LeftOut {
    /// How the codes or the flag of a unit, written at `t`, are left out; `None` if they count.
    pub fn on_unit(&self, unit: &UnitId, t: u64) -> Option<Out> {
        self.out(self.units.get(unit), t)
    }

    /// How a comment last written at `t` is left out; `None` if it counts.
    pub fn comment(&self, id: &CommentId, t: u64) -> Option<Out> {
        self.out(self.comments.get(id), t)
    }

    fn out(&self, alone: Option<&Won<u64>>, t: u64) -> Option<Out> {
        let covers = |ruling: Option<&Won<u64>>| ruling.filter(|r| r.v >= t).map(Won::decided);
        covers(self.all.as_ref())
            .map(Out::WithAll)
            .or_else(|| covers(alone).map(Out::Alone))
    }
}

/// How a piece of work is left out, by whom and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Alone(Decision),
    /// With everything its coder had done by then, whether or not it also is alone.
    WithAll(Decision),
}

/// Who decided something for everybody, and when.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Decision {
    pub t: u64,
    pub by: CoderId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub description: String,
    /// The node's own color; `None` means inherit.
    pub own_color: Option<Color>,
    /// The color shown: own, else the displayed parent's (rule 10). Live nodes only.
    pub color: Option<Color>,
    pub deleted: bool,
    /// Stamp and author of the winning `deleted` register, when deleted.
    pub deletion: Option<Decision>,
    /// The accepted merge link (rule 6), to a node of the same kind.
    pub merged_into: Option<NodeId>,
    /// Neither deleted nor merged into another node (rule 7).
    pub live: bool,
    /// Used in codings but defined nowhere (rule 1).
    pub placeholder: bool,
    /// The parent link after rules 3–4.
    pub parent: Option<GroupId>,
    /// The nearest non-deleted ancestor (rule 8). Live nodes only.
    pub displayed_parent: Option<GroupId>,
    /// Displayed children, in order (rule 9). Live groups only.
    pub children: Vec<NodeId>,
    /// Stamp of the winning `parent` register, or 0 (rule 9).
    pub parent_stamp: u64,
    /// The winning `parent` value as written; `None` if nobody wrote one.
    pub parent_value: Option<Option<GroupId>>,
    /// The winning `merged_into` value as written; `None` if nobody wrote one.
    pub merged_value: Option<Option<NodeId>>,
}

/// A code or group by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct NodeRef {
    pub id: NodeId,
    pub name: String,
}

impl From<&Node> for NodeRef {
    fn from(node: &Node) -> Self {
        Self {
            id: node.id.clone(),
            name: node.name.clone(),
        }
    }
}

/// A deleted node and all that was deleted along with it: by the same decision, and inside it or
/// merged into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deletion {
    pub decided: Decision,
    /// The node that the others went with.
    pub top: NodeId,
    /// All of them, `top` too.
    pub nodes: Vec<NodeId>,
}

/// Something someone may want to tidy up (`crates/core/ARCHITECTURE.md` §8).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum StateFlag {
    /// The node's move was cancelled to break a cycle; it shows at top level.
    ParentCycle { node: NodeId },
    /// The node's merge was cancelled to break a cycle.
    MergeCycle { node: NodeId },
    /// The node's parent is defined in no available file; it shows at top level.
    MissingParent { node: NodeId },
    /// The code is used but defined in no available file.
    UnknownCode { code: CodeId },
    /// Live nodes with the same name.
    DuplicateName { name: String, nodes: Vec<NodeId> },
    /// A coder's file holds stamps this far ahead of this machine's clock.
    ClockAhead { coder: CoderId, by_ms: u64 },
}

/// The codebook a unit's codes were written with.
pub fn coding_codebook(regs: &UnitRegs) -> CodebookId {
    regs.codebook
        .as_ref()
        .map_or_else(CodebookId::original, |r| r.v.clone())
}

impl Effective {
    /// The effective state of documents with distinct coders (join several documents of one
    /// coder first), seen through `codebook`, without everything about the units in `absent`.
    /// Independent of the order of the documents.
    pub fn build(docs: &[&CoderDoc], codebook: &CodebookId, absent: &BTreeSet<UnitId>) -> Self {
        build::effective(docs, codebook, absent)
    }

    /// The codebook this state is seen through.
    pub fn book(&self) -> Option<&Book> {
        self.books.get(&self.codebook)
    }

    /// Adds a codebook that the project's setup names, if nothing else does.
    pub(crate) fn refer_to(&mut self, id: &CodebookId) {
        let book = || Book::unknown(id.clone());
        self.books.entry(id.clone()).or_insert_with(book);
    }

    /// One of the project's codebooks, or an error if there is none with this id.
    pub fn known_book(&self, id: &CodebookId) -> Result<&Book> {
        (self.books.get(id)).filter(|b| !b.unknown).ok_or_else(|| {
            CoreError::invalid_request(format!("there is no codebook {id}")).with("codebook", id)
        })
    }

    /// One of them that is not deleted: a deleted one is good for nothing but restoring it.
    pub fn kept_book(&self, id: &CodebookId) -> Result<&Book> {
        let book = self.known_book(id)?;
        if book.deleted() {
            let why = format!(
                "the codebook \"{}\" is deleted; restore it first",
                book.name
            );
            return Err(CoreError::invalid_request(why).with("codebook", id));
        }
        Ok(book)
    }

    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// Whether the units of the project are coded independently (SPEC §4.11).
    pub fn is_independent(&self) -> bool {
        self.independent.as_ref().is_some_and(|on| on.v)
    }

    /// Whether what others said about a unit is withheld from a coder, or from somebody who is
    /// none: units are coded independently, and they have not coded this one.
    pub fn withholds(&self, unit: &UnitId, from: Option<&CoderId>) -> bool {
        let state = from.and_then(|coder| self.coders.get(coder));
        self.is_independent() && !state.is_some_and(|state| state.codes.contains_key(unit))
    }

    pub fn is_live(&self, id: &NodeId) -> bool {
        self.nodes.get(id).is_some_and(|n| n.live)
    }

    pub fn is_live_code(&self, code: &CodeId) -> bool {
        self.is_live(&NodeId::Code(code.clone()))
    }

    /// Whether the codebook has a code: it is live, and more than an id that somebody used.
    pub fn has_code(&self, code: &CodeId) -> bool {
        let node = self.node(&NodeId::Code(code.clone()));
        node.is_some_and(|node| node.live && !node.placeholder)
    }

    pub fn is_live_group(&self, group: &GroupId) -> bool {
        self.is_live(&NodeId::Group(group.clone()))
    }

    /// The codings of a unit, one per coder who coded it.
    fn codings<'a, 'u>(
        &'a self,
        unit: &'u UnitId,
    ) -> impl Iterator<Item = &'a BTreeSet<CodeId>> + use<'a, 'u> {
        self.coders.values().filter_map(|s| s.codes.get(unit))
    }

    /// What a unit with these codes counts for: the codes and every group above one of
    /// them, each once.
    pub fn carried(&self, codes: &BTreeSet<CodeId>) -> BTreeSet<NodeId> {
        let mut out: BTreeSet<NodeId> = BTreeSet::new();
        for code in codes {
            let mut at = Some(NodeId::Code(code.clone()));
            while let Some(id) = at {
                let parent = self.node(&id).and_then(|n| n.displayed_parent.clone());
                if !out.insert(id) {
                    break; // the groups above are already in
                }
                at = parent.map(NodeId::Group);
            }
        }
        out
    }

    /// For how many of these codings each node counts, as `carried` has it. The nodes above
    /// a code are looked up once per code, not once per coding.
    pub fn tally<'a>(
        &self,
        codings: impl Iterator<Item = &'a BTreeSet<CodeId>>,
    ) -> BTreeMap<NodeId, usize> {
        struct Tally {
            count: usize,
            /// The last coding counted, so that each counts once.
            last: usize,
        }
        let mut index: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut tallies: Vec<Tally> = Vec::new();
        let mut paths: BTreeMap<&CodeId, Vec<usize>> = BTreeMap::new();
        for (i, codes) in (1..).zip(codings) {
            for code in codes {
                let path = paths.entry(code).or_insert_with(|| {
                    self.carried(&BTreeSet::from([code.clone()]))
                        .into_iter()
                        .map(|node| {
                            *index.entry(node).or_insert_with(|| {
                                tallies.push(Tally { count: 0, last: 0 });
                                tallies.len() - 1
                            })
                        })
                        .collect()
                });
                for &at in path.iter() {
                    if let Some(tally) = tallies.get_mut(at)
                        && tally.last != i
                    {
                        tally.last = i;
                        tally.count += 1;
                    }
                }
            }
        }
        index
            .into_iter()
            .filter_map(|(node, at)| tallies.get(at).map(|t| (node, t.count)))
            .collect()
    }

    /// At least two coders coded the unit and their codings are not all identical.
    pub fn disagreement(&self, unit: &UnitId) -> bool {
        let mut sets = self.codings(unit);
        sets.next().is_some_and(|first| sets.any(|s| s != first))
    }

    /// The coding shared by everyone who coded the unit, if at least two coders did.
    pub fn unanimous(&self, unit: &UnitId) -> Option<&BTreeSet<CodeId>> {
        let first = self.codings(unit).next()?;
        (self.codings(unit).count() >= 2 && !self.disagreement(unit)).then_some(first)
    }

    /// `resolve(code)` (FORMATS §5.4 rule 6); `None` for deleted and unknown ids.
    pub fn resolve(&self, code: &CodeId) -> Option<&CodeId> {
        self.resolved.get(code).and_then(Option::as_ref)
    }

    /// The codes a coding made with this codebook says apply, none if nothing does; `None` if it
    /// says nothing (any more), as when all of its codes are deleted.
    pub fn coding(&self, coding: &Coding) -> Option<BTreeSet<CodeId>> {
        build::resolve_coding(coding, &self.resolved)
    }

    /// The displayed children of a group, or the top level for `None`.
    pub fn children(&self, container: Option<&GroupId>) -> &[NodeId] {
        match container {
            None => &self.roots,
            Some(g) => self
                .nodes
                .get(&NodeId::Group(g.clone()))
                .map_or(&[], |n| &n.children),
        }
    }

    /// Every node displayed beneath `id`, depth first, `id` excluded.
    pub fn beneath(&self, id: &NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack: Vec<&NodeId> = self
            .nodes
            .get(id)
            .map(|n| n.children.iter().rev().collect())
            .unwrap_or_default();
        while let Some(next) = stack.pop() {
            out.push(next.clone());
            if let Some(n) = self.nodes.get(next) {
                stack.extend(n.children.iter().rev());
            }
        }
        out
    }

    /// `id`, what it is merged into, what that is merged into, and so on.
    pub fn merge_chain<'a>(&'a self, id: &'a NodeId) -> impl Iterator<Item = &'a NodeId> {
        build::merge_chain(&self.merged, id)
    }

    /// The end of the chain of merge links from `id`: itself if it is not merged into another.
    pub fn followed<'a>(&'a self, id: &'a NodeId) -> &'a NodeId {
        self.merge_chain(id).last().unwrap_or(id)
    }

    /// The groups a node is in, deleted ones too, from the inside out.
    pub fn ancestors(&self, id: &NodeId) -> impl Iterator<Item = &Node> {
        let above = |node: &Node| self.node(&NodeId::Group(node.parent.clone()?));
        let first = self.node(id).and_then(above);
        // The links have no cycles, so there are never more steps than nodes.
        std::iter::successors(first, move |node| above(node)).take(self.nodes.len())
    }

    /// Nodes whose link was cancelled to break a cycle (rule 4 for parents, rule 6 for merges) in
    /// which the link of some node changes, going by `changes`. That breaks the cycle and would
    /// bring the cancelled link back into effect.
    pub fn cancelled_in_cycle_with(
        &self,
        merge: bool,
        changes: impl Fn(&Node) -> bool,
    ) -> Vec<NodeId> {
        let cancelled = self.flags.iter().filter_map(|f| match f {
            StateFlag::ParentCycle { node } if !merge => Some(node),
            StateFlag::MergeCycle { node } if merge => Some(node),
            _ => None,
        });
        cancelled
            .filter(|id| self.cycle_of(id, merge).into_iter().any(&changes))
            .cloned()
            .collect()
    }

    /// The nodes whose links, as written, are the cycle in which the one of `flagged` was
    /// cancelled, beginning with `flagged`.
    pub(crate) fn cycle_of(&self, flagged: &NodeId, merge: bool) -> Vec<&Node> {
        let link = |node: &Node| -> Option<NodeId> {
            if merge {
                node.merged_value.clone().flatten()
            } else {
                let parent = NodeId::Group(node.parent_value.clone().flatten()?);
                Some(self.followed(&parent).clone())
            }
        };
        let mut out = Vec::new();
        let mut at = flagged.clone();
        for _ in 0..self.nodes.len() {
            let Some(node) = self.node(&at) else { break };
            out.push(node);
            match link(node) {
                Some(next) if &next != flagged => at = next,
                _ => break,
            }
        }
        out
    }

    /// Whether what a coder wrote about a unit says that they coded it, with whichever codebook
    /// (FORMATS §5.5).
    pub fn is_coded(&self, regs: &UnitRegs) -> bool {
        let book = coding_codebook(regs);
        let resolved = if book == self.codebook {
            Some(&self.resolved)
        } else {
            self.resolved_elsewhere.get(&book)
        };
        let says = |coding: &Reg<Coding>| {
            build::resolve_coding(&coding.v, resolved.unwrap_or(&BTreeMap::new())).is_some()
        };
        regs.codes.as_ref().is_some_and(says)
    }

    /// The displayed tree, depth first: every live node exactly once.
    pub fn displayed(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        for root in &self.roots {
            out.push(root.clone());
            out.extend(self.beneath(root));
        }
        out
    }
}
