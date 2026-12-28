//! The codes and groups of one codebook as two copies have them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::decisions::Why;
use super::registers::{Copies, Docs, Relation, Two};
use crate::codebooks::Part;
use crate::format::coder::{CodebookRegs, CoderDoc, NodeRegs};
use crate::ids::{CodeId, CodebookId, GroupId, NodeId};
use crate::merge::winner::Win;
use crate::merge::{Decision, Effective, UNNAMED};
use crate::model::{Color, Reg};

/// What one copy did with codes and codebooks that the other does not know of.
#[derive(Debug, Default)]
pub(super) struct Used {
    /// How many codings and consensuses have a code.
    pub codes: BTreeMap<(CodebookId, CodeId), usize>,
    /// How many of them were made with a codebook, and how many coders began to use it.
    pub books: BTreeMap<CodebookId, usize>,
}

/// A codebook as it reads if it is locked in the end, or if it is not.
#[derive(Debug)]
pub(super) struct Reading {
    pub book: CodebookId,
    /// The documents with nothing but the nodes of this codebook, as far as they count in each
    /// copy. Joined, all of it counts.
    pub copies: Copies,
    /// What each copy shows, and both together.
    pub here: Effective,
    pub there: Effective,
    pub together: Effective,
    /// Something was written after the lock. It counts for nothing unless the codebook is locked
    /// again.
    pub late: bool,
    /// Nodes that each copy changed, or put something into, without the other knowing.
    pub changed_here: BTreeSet<NodeId>,
    pub changed_there: BTreeSet<NodeId>,
    /// Nodes of my copy that their lock takes away or changes back, and whether they knew of all
    /// those changes.
    pub set_back: BTreeSet<NodeId>,
    pub known: bool,
    /// It stays locked here, and whoever changed it did not know: changes are proposed to be left
    /// out.
    pub closed: bool,
    /// Moves and merges that cannot hold together with ones of my copy, those of these nodes.
    pub clashing: Clashing,
}

pub(super) type Clashing = BTreeMap<(NodeId, Part), Vec<NodeId>>;

/// What a node is: the values of its registers. The order of what is in it is dealt with on its
/// own, and who made it never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Values {
    pub name: String,
    pub description: String,
    pub color: Option<Color>,
    pub parent: Option<GroupId>,
    pub merged_into: Option<NodeId>,
    pub deleted: bool,
}

impl Values {
    /// In a copy that has it; otherwise as if nobody had written anything about it.
    pub fn of(state: &Effective, id: &NodeId) -> Self {
        fn value<T: Clone>(reg: Option<&Reg<T>>) -> Option<T> {
            reg.map(|r| r.v.clone())
        }
        let regs = state.regs.get(id);
        let NodeRegs {
            children: _,
            color,
            deleted,
            description,
            made: _,
            merged_into,
            name,
            parent,
        } = regs.unwrap_or(&NOTHING);
        Self {
            name: value(name.as_ref()).unwrap_or_else(|| UNNAMED.to_owned()),
            description: value(description.as_ref()).unwrap_or_default(),
            color: value(color.as_ref()).unwrap_or_default(),
            parent: value(parent.as_ref()).unwrap_or_default(),
            merged_into: value(merged_into.as_ref()).unwrap_or_default(),
            deleted: value(deleted.as_ref()).unwrap_or_default(),
        }
    }

    fn differs_in(&self, other: &Self, part: Part) -> bool {
        match part {
            Part::Name => self.name != other.name,
            Part::Description => self.description != other.description,
            Part::Color => self.color != other.color,
            Part::Parent => self.parent != other.parent,
            Part::MergedInto => self.merged_into != other.merged_into,
            Part::Deleted => self.deleted != other.deleted,
        }
    }
}

const PARTS: [Part; 6] = [
    Part::Name,
    Part::Description,
    Part::Color,
    Part::Parent,
    Part::MergedInto,
    Part::Deleted,
];

const NOTHING: NodeRegs = NodeRegs {
    children: None,
    color: None,
    deleted: None,
    description: None,
    made: None,
    merged_into: None,
    name: None,
    parent: None,
};

/// How the copies relate in one part of a node.
pub(super) struct Compared {
    pub relation: Relation,
    /// Who wrote what the other copy says, and when.
    pub by: Option<Decision>,
    /// When what my copy says was written.
    pub since: u64,
    pub i_know_theirs: bool,
    pub they_know_mine: bool,
}

impl Compared {
    pub fn new<'a, T: Serialize + PartialEq, V: PartialEq>(
        two: &Two<'a, T>,
        value: impl Fn(Option<&'a T>) -> V,
    ) -> Self {
        Self {
            relation: two.relation(value),
            by: two.theirs.as_ref().map(Win::decided),
            since: two.mine.as_ref().map_or(0, |w| w.t),
            i_know_theirs: two.i_know_theirs,
            they_know_mine: two.they_know_mine,
        }
    }
}

impl Reading {
    /// How a codebook reads if it is `locked` in the end; `None` if that cannot come out.
    pub fn of(copies: &Copies, book: &CodebookId, locked: bool) -> Option<Self> {
        let Copies {
            mine,
            theirs,
            joined,
            ..
        } = copies;
        let lock = Two::of(copies, |d| lock_in(d, book));
        let on = |win: &Option<Win<bool>>| win.as_ref().filter(|w| *w.v).map(|w| w.t);
        let (m, t) = (on(&lock.mine), on(&lock.theirs));
        if m.is_some() != locked && t.is_some() != locked {
            return None;
        }
        let closed = locked && m.is_some() && !(t.is_some() && lock.they_know_mine);
        let no_limit = u64::MAX;
        let shape = |docs: &Docs, until| shape(docs, book, until, None);
        let state = |docs: &Docs| {
            let docs: Vec<&CoderDoc> = docs.values().collect();
            Effective::build(&docs, book, &BTreeSet::new())
        };
        let of_mine = match (m, t) {
            _ if !locked => shape(mine, no_limit),
            (Some(until), _) => shape(mine, until),
            // What was written here after their lock does not count. Before, it was as they
            // know it.
            (None, until) => self::shape(mine, book, until.unwrap_or(no_limit), Some(theirs)),
        };
        let of_theirs = shape(theirs, t.filter(|_| locked).unwrap_or(no_limit));
        let all = shape(joined, no_limit);
        let until = on(&lock.joined).filter(|_| locked);
        let late = until.is_some_and(|until| shape(joined, until) != all);
        let mut reading = Self {
            book: book.clone(),
            here: state(&of_mine),
            there: state(&of_theirs),
            together: state(&all),
            late,
            copies: copies.with(of_mine, of_theirs, all),
            changed_here: BTreeSet::new(),
            changed_there: BTreeSet::new(),
            set_back: BTreeSet::new(),
            known: true,
            closed,
            clashing: Clashing::new(),
        };
        reading.find_changed();
        if locked && m.is_none() {
            let now = state(&shape(mine, no_limit));
            for id in now.regs.keys() {
                let values = Values::of(&now, id);
                if !values.deleted && values != Values::of(&reading.here, id) {
                    reading.set_back.insert(id.clone());
                }
            }
            reading.known = reading.set_back.iter().all(|id| {
                let (now, then) = (Values::of(&now, id), Values::of(&reading.here, id));
                let mut changed = PARTS.iter().filter(|part| now.differs_in(&then, **part));
                changed.all(|part| compare(copies, book, id, *part).they_know_mine)
            });
        }
        Some(reading)
    }

    /// How the copies relate in a part of a node.
    pub fn compare(&self, id: &NodeId, part: Part) -> Compared {
        compare(&self.copies, &self.book, id, part)
    }

    /// What both copies said last of a node.
    pub fn before(&self, id: &NodeId) -> Values {
        fn last<'a, T: Serialize + PartialEq + Clone>(
            reading: &'a Reading,
            id: &NodeId,
            get: fn(&'a NodeRegs) -> Option<&'a Reg<T>>,
        ) -> Option<T> {
            let two = two(&reading.copies, (&reading.book, id), get);
            two.before.map(|w| w.v.clone())
        }
        Values {
            name: last(self, id, |r| r.name.as_ref()).unwrap_or_else(|| UNNAMED.to_owned()),
            description: last(self, id, |r| r.description.as_ref()).unwrap_or_default(),
            color: last(self, id, |r| r.color.as_ref()).unwrap_or_default(),
            parent: last(self, id, |r| r.parent.as_ref()).unwrap_or_default(),
            merged_into: last(self, id, |r| r.merged_into.as_ref()).unwrap_or_default(),
            deleted: last(self, id, |r| r.deleted.as_ref()).unwrap_or_default(),
        }
    }

    /// The same for the order in which both show what is in a group, or at the top level. It
    /// follows from what was written about it, and from when each thing was put there.
    pub fn compare_order(&self, group: Option<&NodeId>) -> Compared {
        let book = &self.book;
        let two = Two::of(&self.copies, |d| {
            let regs = d.codebooks.get(book)?;
            match group {
                Some(id) => regs.nodes.get(id)?.children.as_ref(),
                None => regs.root_children.as_ref(),
            }
        });
        let mut out = Compared::new(&two, |_| ());
        let shown = |state: &Effective, other: &Effective| -> Vec<NodeId> {
            let inside =
                |state: &Effective| state.children(group.and_then(NodeId::as_group)).to_vec();
            let there: BTreeSet<NodeId> = inside(other).into_iter().collect();
            let common = inside(state).into_iter().filter(|id| there.contains(id));
            common.collect()
        };
        let (mine, theirs) = (
            shown(&self.here, &self.there),
            shown(&self.there, &self.here),
        );
        if mine == theirs {
            return out;
        }
        let mut i_know = two.i_know_theirs;
        out.by = out.by.filter(|_| !i_know);
        for id in &mine {
            let put = compare(&self.copies, book, id, Part::Parent);
            if !put.i_know_theirs {
                out.by = out.by.into_iter().chain(put.by).max_by_key(|by| by.t);
            }
            i_know &= put.i_know_theirs;
            out.they_know_mine &= put.they_know_mine;
        }
        out.relation = match (i_know, out.they_know_mine) {
            (true, _) => Relation::Mine,
            (false, true) => Relation::Theirs,
            (false, false) => Relation::Both,
        };
        out
    }

    fn find_changed(&mut self) {
        let (here, there) = (&self.here.regs, &self.there.regs);
        let ids: BTreeSet<&NodeId> = here.keys().chain(there.keys()).collect();
        let (mut mine, mut theirs) = (BTreeSet::new(), BTreeSet::new());
        for id in ids.into_iter().filter(|id| here.get(id) != there.get(id)) {
            for part in PARTS.into_iter().filter(|part| *part != Part::Deleted) {
                let (by_me, by_them) = match self.compare(id, part).relation {
                    Relation::Same => continue,
                    Relation::Mine => (true, false),
                    Relation::Theirs => (false, true),
                    Relation::Both => (true, true),
                };
                let note = |changed: &mut BTreeSet<NodeId>, state: &Effective| {
                    changed.insert(id.clone());
                    let there_still = state.node(id).is_some_and(|n| !n.deleted);
                    if there_still && matches!(part, Part::Parent | Part::MergedInto) {
                        changed.extend(link(state, id, part));
                    }
                };
                if by_me {
                    note(&mut mine, &self.here);
                }
                if by_them {
                    note(&mut theirs, &self.there);
                }
            }
        }
        self.changed_here = mine;
        self.changed_there = theirs;
    }
}

/// One register of a node in both copies.
fn two<'a, T: Serialize + PartialEq>(
    copies: &'a Copies,
    (book, id): (&CodebookId, &NodeId),
    get: fn(&'a NodeRegs) -> Option<&'a Reg<T>>,
) -> Two<'a, T> {
    Two::of(copies, |d| get(d.codebooks.get(book)?.nodes.get(id)?))
}

fn compare(copies: &Copies, book: &CodebookId, id: &NodeId, part: Part) -> Compared {
    let at = (book, id);
    match part {
        Part::Name => {
            let two = two(copies, at, |r| r.name.as_ref());
            Compared::new(&two, |v| v.map_or(UNNAMED, String::as_str))
        }
        Part::Description => {
            let two = two(copies, at, |r| r.description.as_ref());
            Compared::new(&two, |v| v.map_or("", String::as_str))
        }
        Part::Color => {
            let two = two(copies, at, |r| r.color.as_ref());
            Compared::new(&two, |v| v.and_then(Option::as_ref))
        }
        Part::Parent => {
            let two = two(copies, at, |r| r.parent.as_ref());
            Compared::new(&two, |v| v.and_then(Option::as_ref))
        }
        Part::MergedInto => {
            let two = two(copies, at, |r| r.merged_into.as_ref());
            Compared::new(&two, |v| v.and_then(Option::as_ref))
        }
        Part::Deleted => {
            let two = two(copies, at, |r| r.deleted.as_ref());
            Compared::new(&two, |v| v.is_some_and(|v| *v))
        }
    }
}

/// Whether anybody wrote anything about a node, as far as `state` goes.
pub(super) fn has(state: &Effective, id: &NodeId) -> bool {
    state.regs.contains_key(id)
}

/// What a node was moved into or merged into, as written.
pub(super) fn link(state: &Effective, id: &NodeId, part: Part) -> Option<NodeId> {
    let node = state.node(id)?;
    match part {
        Part::MergedInto => node.merged_value.clone().flatten(),
        _ => node.parent_value.clone().flatten().map(NodeId::Group),
    }
}

/// What a copy did that whoever deleted or locked something did not know.
pub(super) fn since(nodes: Vec<NodeId>, uses: usize) -> Option<Why> {
    (uses > 0 || !nodes.is_empty()).then_some(Why::ChangedSince { nodes, uses })
}

pub(super) fn lock_in<'a>(doc: &'a CoderDoc, book: &CodebookId) -> Option<&'a Reg<bool>> {
    doc.codebooks.get(book)?.locked.as_ref()
}

/// The documents with nothing but the nodes of a codebook and their order, as written no later than
/// `until`. What a coder wrote later is as they had written it in `instead`.
fn shape(docs: &Docs, book: &CodebookId, until: u64, instead: Option<&Docs>) -> Docs {
    fn early<T: Clone>(
        reg: &Option<Reg<T>>,
        instead: Option<&Option<Reg<T>>>,
        until: u64,
    ) -> Option<Reg<T>> {
        let counts = |r: &&Reg<T>| r.t <= until;
        let reg = reg.as_ref()?;
        let instead = || instead?.as_ref().filter(counts);
        Some(reg).filter(counts).or_else(instead).cloned()
    }
    let node = |regs: &NodeRegs, other: Option<&NodeRegs>| {
        let NodeRegs {
            children,
            color,
            deleted,
            description,
            made,
            merged_into,
            name,
            parent,
        } = regs;
        NodeRegs {
            children: early(children, other.map(|o| &o.children), until),
            color: early(color, other.map(|o| &o.color), until),
            deleted: early(deleted, other.map(|o| &o.deleted), until),
            description: early(description, other.map(|o| &o.description), until),
            made: early(made, other.map(|o| &o.made), until),
            merged_into: early(merged_into, other.map(|o| &o.merged_into), until),
            name: early(name, other.map(|o| &o.name), until),
            parent: early(parent, other.map(|o| &o.parent), until),
        }
    };
    let shaped = docs.iter().map(|(id, doc)| {
        let mut out = CoderDoc::new(doc.project.clone(), id.clone(), doc.name.clone());
        let other = instead.and_then(|docs| docs.get(id)?.codebooks.get(book));
        if let Some(regs) = doc.codebooks.get(book) {
            let nodes = regs.nodes.iter().map(|(id, regs)| {
                let other = other.and_then(|o| o.nodes.get(id));
                (id.clone(), node(regs, other))
            });
            let order = other.map(|o| &o.root_children);
            let regs = CodebookRegs {
                nodes: nodes.filter(|(_, regs)| !regs.is_empty()).collect(),
                root_children: early(&regs.root_children, order, until),
                ..CodebookRegs::default()
            };
            out.codebooks.insert(book.clone(), regs);
        }
        (id.clone(), out)
    });
    shaped.collect()
}
