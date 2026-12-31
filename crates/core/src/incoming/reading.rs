//! The codes and groups of one codebook as two copies have them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::decisions::Why;
use super::registers::{Copies, Docs, Relation, Two};
use crate::format::coder::{CodebookRegs, CoderDoc, NodeRegs, Part, Said};
use crate::ids::{CodeId, CodebookId, NodeId};
use crate::merge::winner::Win;
use crate::merge::{Decision, Effective};
use crate::model::Reg;

/// What one copy did with codes and codebooks that the other does not know of.
#[derive(Debug, Default)]
pub(super) struct Used {
    /// How many codings and consensuses have a code.
    pub codes: BTreeMap<(CodebookId, CodeId), Uses>,
    /// How many of them were made with a codebook, and how many coders began to use it.
    pub books: BTreeMap<CodebookId, Uses>,
}

/// How often something was used, and when last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Uses {
    pub times: usize,
    pub last: u64,
}

impl Uses {
    pub fn once(t: u64) -> Self {
        Self { times: 1, last: t }
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            times: self.times + other.times,
            last: self.last.max(other.last),
        }
    }
}

/// Nodes that a copy changed, and when it last did.
pub(super) type Changed = BTreeMap<NodeId, u64>;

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
    pub changed_here: Changed,
    pub changed_there: Changed,
    /// Nodes of my copy that their lock takes away or changes back, and whether they knew of all
    /// those changes.
    pub set_back: Changed,
    pub known: bool,
    /// It stays locked here, and whoever changed it did not know: changes are proposed to be left
    /// out.
    pub closed: bool,
    /// Moves and merges that cannot hold together with ones of my copy, those of these nodes.
    pub clashing: Clashing,
}

pub(super) type Clashing = BTreeMap<(NodeId, Part), Vec<NodeId>>;

/// What a node is, whether somebody said so or nobody said anything else. The order of what is in it
/// is dealt with on its own, and who made it never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Values(BTreeMap<Part, Said>);

pub(super) const PARTS: [Part; 6] = [
    Part::Name,
    Part::Description,
    Part::Color,
    Part::Parent,
    Part::MergedInto,
    Part::Deleted,
];

impl Values {
    fn new(said: impl Fn(Part) -> Option<Said>) -> Self {
        let value = |part| Some((part, said(part).or_else(|| Said::unsaid(part))?));
        Self(PARTS.into_iter().filter_map(value).collect())
    }

    /// In a copy that has it; otherwise as if nobody had written anything about it.
    pub fn of(state: &Effective, id: &NodeId) -> Self {
        let regs = state.regs.get(id);
        Self::new(|part| Some(regs?.get(&part)?.v.clone()))
    }

    pub fn get(&self, part: Part) -> Option<&Said> {
        self.0.get(&part)
    }

    pub fn put(&mut self, said: Said) {
        self.0.insert(said.part(), said);
    }

    pub fn deleted(&self) -> bool {
        self.get(Part::Deleted) == Some(&Said::Deleted(true))
    }

    /// What is not so in the other ones.
    pub fn unlike<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = &'a Said> {
        let mine = self.0.values();
        mine.filter(|said| other.get(said.part()) != Some(said))
    }
}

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
            changed_here: Changed::new(),
            changed_there: Changed::new(),
            set_back: Changed::new(),
            known: true,
            closed,
            clashing: Clashing::new(),
        };
        reading.find_changed();
        if locked && m.is_none() {
            let now = state(&shape(mine, no_limit));
            for id in now.regs.keys() {
                let values = Values::of(&now, id);
                // One that was made and deleted since is not missed.
                let there = !values.deleted() || has(&reading.here, id);
                if there && values != Values::of(&reading.here, id) {
                    reading.set_back.insert(id.clone(), last_changed(&now, id));
                }
            }
            reading.known = reading.set_back.keys().all(|id| {
                let (now, then) = (Values::of(&now, id), Values::of(&reading.here, id));
                let mut changed = now.unlike(&then).map(Said::part);
                changed.all(|part| compare(copies, book, id, part).they_know_mine)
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
        let two = |part| two(&self.copies, &self.book, id, part);
        Values::new(|part| Some(two(part).before?.v.clone()))
    }

    /// The same for the order in which both show what is in a group, or at the top level. It
    /// follows from what was written about it, and from when each thing was put there.
    pub fn compare_order(&self, group: Option<&NodeId>) -> Compared {
        let book = &self.book;
        let mut out = match group {
            Some(id) => Compared::new(&two(&self.copies, book, id, Part::Children), |_| ()),
            None => Compared::new(
                &Two::of(&self.copies, |d| {
                    d.codebooks.get(book)?.root_children.as_ref()
                }),
                |_| (),
            ),
        };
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
        let mut i_know = out.i_know_theirs;
        out.by = out.by.filter(|_| !i_know);
        for id in &mine {
            let put = compare(&self.copies, book, id, Part::Parent);
            if !put.i_know_theirs {
                out.by = out.by.into_iter().chain(put.by).max_by_key(|by| by.t);
            }
            out.since = out.since.max(put.since);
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
        let (mut mine, mut theirs) = (Changed::new(), Changed::new());
        for id in ids.into_iter().filter(|id| here.get(id) != there.get(id)) {
            for part in PARTS.into_iter().filter(|part| *part != Part::Deleted) {
                let (by_me, by_them) = match self.compare(id, part).relation {
                    Relation::Same => continue,
                    Relation::Mine => (true, false),
                    Relation::Theirs => (false, true),
                    Relation::Both => (true, true),
                };
                let note = |changed: &mut Changed, state: &Effective| {
                    let written = state.regs.get(id).and_then(|regs| regs.get(&part));
                    let t = written.map_or(0, |won| won.t);
                    let there_still = state.node(id).is_some_and(|n| !n.deleted);
                    let into = there_still && matches!(part, Part::Parent | Part::MergedInto);
                    let into = into.then(|| link(state, id, part)).flatten();
                    for id in [id.clone()].into_iter().chain(into) {
                        let last = changed.entry(id).or_default();
                        *last = t.max(*last);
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
fn two<'a>(copies: &'a Copies, book: &CodebookId, id: &NodeId, part: Part) -> Two<'a, Said> {
    Two::of(copies, |d| {
        d.codebooks.get(book)?.nodes.get(id)?.0.get(&part)
    })
}

fn compare(copies: &Copies, book: &CodebookId, id: &NodeId, part: Part) -> Compared {
    let unsaid = Said::unsaid(part);
    let two = two(copies, book, id, part);
    Compared::new(&two, |said| said.or(unsaid.as_ref()))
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

/// When anything was last written about a node, other than who made it and the order of what is in
/// it.
pub(super) fn last_changed(state: &Effective, id: &NodeId) -> u64 {
    let regs = state.regs.get(id);
    let written = PARTS.iter().filter_map(|part| regs?.get(part));
    written.map(|won| won.t).max().unwrap_or(0)
}

/// What a copy did that whoever deleted or locked something did not know, and when.
pub(super) fn since<'a>(
    changed: impl Iterator<Item = (&'a NodeId, &'a u64)>,
    uses: Uses,
) -> (Option<Why>, u64) {
    let (mut nodes, mut last) = (Vec::new(), uses.last);
    for (id, t) in changed {
        nodes.push(id.clone());
        last = last.max(*t);
    }
    let uses = uses.times;
    let why = (uses > 0 || !nodes.is_empty()).then_some(Why::ChangedSince { nodes, uses });
    (why, last)
}

pub(super) fn lock_in<'a>(doc: &'a CoderDoc, book: &CodebookId) -> Option<&'a Reg<bool>> {
    doc.codebooks.get(book)?.locked.as_ref()
}

/// The documents with nothing but the nodes of a codebook and their order, as written no later than
/// `until`. What a coder wrote later is as they had written it in `instead`.
fn shape(docs: &Docs, book: &CodebookId, until: u64, instead: Option<&Docs>) -> Docs {
    fn early<T: Clone>(reg: &Reg<T>, instead: Option<&Reg<T>>, until: u64) -> Option<Reg<T>> {
        let mut versions = [Some(reg), instead].into_iter().flatten();
        versions.find(|reg| reg.t <= until).cloned()
    }
    let shaped = docs.iter().map(|(id, doc)| {
        let mut out = CoderDoc::new(doc.project.clone(), id.clone(), doc.name.clone());
        let other = instead.and_then(|docs| docs.get(id)?.codebooks.get(book));
        if let Some(regs) = doc.codebooks.get(book) {
            let nodes = regs.nodes.iter().map(|(id, regs)| {
                let other = other.and_then(|o| o.nodes.get(id));
                let instead = |part| other.and_then(|o| o.0.get(part));
                let regs = regs.0.iter();
                let regs = regs.filter_map(|(part, reg)| early(reg, instead(part), until));
                (id.clone(), regs.collect::<NodeRegs>())
            });
            let order = regs.root_children.as_ref();
            let instead = other.and_then(|o| o.root_children.as_ref());
            let regs = CodebookRegs {
                nodes: nodes.filter(|(_, regs)| !regs.0.is_empty()).collect(),
                root_children: order.and_then(|order| early(order, instead, until)),
                ..CodebookRegs::default()
            };
            out.codebooks.insert(book.clone(), regs);
        }
        (id.clone(), out)
    });
    shaped.collect()
}
