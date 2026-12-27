//! Building the effective state: one function per rule of FORMATS §5, in the order they
//! need each other.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Book, CoderState, ConsensusEntry, DeletionEvent, Effective, Node, ORIGINAL_NAME, SetupEntry,
    StateFlag, UNKNOWN_CODE, UNKNOWN_CODEBOOK, UNNAMED, coding_codebook,
};
use crate::format::coder::{CodeSet, CoderDoc, NodeRegs};
use crate::ids::{CodeId, CodebookId, CoderId, GroupId, NodeId, UnitId};
use crate::model::{Color, Reg};
use crate::setup::Setup;

type Nodes = BTreeMap<NodeId, Node>;

pub(super) fn effective(docs: &[&CoderDoc], codebook: &CodebookId) -> Effective {
    let books = books(docs);
    // A locked codebook is as it was when it was locked (FORMATS §5.9).
    let until = (books.get(codebook))
        .and_then(|b| b.lock.as_ref())
        .filter(|l| l.0)
        .map_or(u64::MAX, |l| l.1);
    let wins = Winners::of(docs, codebook, until);

    let mut flags = Vec::new();
    let mut nodes = defined_nodes(&wins);
    add_placeholders(&mut nodes, &used_codes(docs, codebook, &wins), &mut flags);
    link_parents(&mut nodes, &wins, &mut flags);
    let merged = link_merges(&mut nodes, &wins, &mut flags);
    let resolved = resolve_codes(&nodes);
    let roots = place(&mut nodes, &wins);
    color(&mut nodes, &roots);
    flag_duplicate_names(&nodes, &mut flags);
    flags.sort();

    Effective {
        codebook: codebook.clone(),
        books,
        coders: docs
            .iter()
            .map(|doc| (doc.coder.clone(), coder_state(doc, codebook, &resolved)))
            .collect(),
        trash: trash(&nodes),
        nodes,
        roots,
        merged,
        setup: wins.setup.map(|w| SetupEntry {
            setup: w.v.clone(),
            by: w.coder.clone(),
            t: w.t,
        }),
        column: None,
        consensus: consensus(&wins.consensus, &resolved),
        resolved,
        flags,
        regs: (wins.nodes.iter())
            .map(|(id, w)| (id.clone(), w.regs()))
            .collect(),
        root_order: wins.root_children.map(|w| Reg::new(w.t, w.v.clone())),
    }
}

/// A winning register: its stamp, author and value.
struct Win<'a, T> {
    t: u64,
    coder: &'a CoderId,
    v: &'a T,
}

/// One coder's registers, leaving out what they wrote after `until`.
struct Offer<'a> {
    coder: &'a CoderId,
    until: u64,
}

impl<'a> Offer<'a> {
    /// Keeps the register with the highest `(t, coder id)`. Documents have distinct coders,
    /// so the value never has to break a tie (FORMATS §5.3).
    fn to<T>(&self, slot: &mut Option<Win<'a, T>>, reg: Option<&'a Reg<T>>) {
        if let Some(r) = reg.filter(|r| r.t <= self.until)
            && slot
                .as_ref()
                .is_none_or(|w| (r.t, self.coder) > (w.t, w.coder))
        {
            *slot = Some(Win {
                t: r.t,
                coder: self.coder,
                v: &r.v,
            });
        }
    }
}

#[derive(Default)]
struct NodeWins<'a> {
    name: Option<Win<'a, String>>,
    description: Option<Win<'a, String>>,
    color: Option<Win<'a, Option<Color>>>,
    parent: Option<Win<'a, Option<GroupId>>>,
    deleted: Option<Win<'a, bool>>,
    merged_into: Option<Win<'a, Option<CodeId>>>,
    children: Option<Win<'a, Vec<NodeId>>>,
}

impl NodeWins<'_> {
    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.description.is_none()
            && self.color.is_none()
            && self.parent.is_none()
            && self.deleted.is_none()
            && self.merged_into.is_none()
            && self.children.is_none()
    }

    fn regs(&self) -> NodeRegs {
        fn own<T: Clone>(w: &Option<Win<'_, T>>) -> Option<Reg<T>> {
            w.as_ref().map(|w| Reg::new(w.t, w.v.clone()))
        }
        NodeRegs {
            children: own(&self.children),
            color: own(&self.color),
            deleted: own(&self.deleted),
            description: own(&self.description),
            merged_into: own(&self.merged_into),
            name: own(&self.name),
            parent: own(&self.parent),
        }
    }
}

/// The winning registers of the setup and of one codebook (§5.3).
#[derive(Default)]
struct Winners<'a> {
    nodes: BTreeMap<NodeId, NodeWins<'a>>,
    root_children: Option<Win<'a, Vec<NodeId>>>,
    setup: Option<Win<'a, Setup>>,
    consensus: BTreeMap<&'a UnitId, Option<Win<'a, CodeSet>>>,
}

impl<'a> Winners<'a> {
    /// Nodes and their order count only if written no later than `until`.
    fn of(docs: &[&'a CoderDoc], codebook: &CodebookId, until: u64) -> Self {
        let mut wins = Self::default();
        for doc in docs {
            let coder = &doc.coder;
            let nodes = Offer { coder, until };
            let always = Offer {
                coder,
                until: u64::MAX,
            };
            always.to(&mut wins.setup, doc.setup.as_ref());
            let Some(book) = doc.codebooks.get(codebook) else {
                continue;
            };
            for (id, regs) in &book.nodes {
                let w = wins.nodes.entry(id.clone()).or_default();
                nodes.to(&mut w.name, regs.name.as_ref());
                nodes.to(&mut w.description, regs.description.as_ref());
                nodes.to(&mut w.color, regs.color.as_ref());
                nodes.to(&mut w.parent, regs.parent.as_ref());
                nodes.to(&mut w.deleted, regs.deleted.as_ref());
                nodes.to(&mut w.merged_into, regs.merged_into.as_ref());
                nodes.to(&mut w.children, regs.children.as_ref());
            }
            nodes.to(&mut wins.root_children, book.root_children.as_ref());
            for (id, reg) in &book.consensus {
                always.to(wins.consensus.entry(id).or_default(), Some(reg));
            }
        }
        wins.nodes.retain(|_, w| !w.is_empty());
        wins
    }
}

/// Every codebook of the project: the original one, every one a file has registers for,
/// and every one a coder uses or coded with (FORMATS §5.9).
fn books(docs: &[&CoderDoc]) -> BTreeMap<CodebookId, Book> {
    #[derive(Default)]
    struct Wins<'a> {
        name: Option<Win<'a, String>>,
        from: Option<Win<'a, Vec<CodebookId>>>,
        locked: Option<Win<'a, bool>>,
    }
    let mut wins: BTreeMap<&CodebookId, Wins> = BTreeMap::new();
    let mut used: BTreeSet<CodebookId> = BTreeSet::from([CodebookId::original()]);
    for doc in docs {
        let offer = Offer {
            coder: &doc.coder,
            until: u64::MAX,
        };
        for (id, book) in &doc.codebooks {
            let w = wins.entry(id).or_default();
            offer.to(&mut w.name, book.name.as_ref());
            offer.to(&mut w.from, book.from.as_ref());
            offer.to(&mut w.locked, book.locked.as_ref());
        }
        used.insert(doc.uses());
        used.extend(
            doc.units
                .values()
                .filter_map(|u| u.codebook.as_ref().map(|r| r.v.clone())),
        );
        if let Some(column) = doc.setup.as_ref().and_then(|s| s.v.codes.as_ref()) {
            used.extend(column.codebook.clone());
        }
    }
    let original = CodebookId::original();
    let mut out: BTreeMap<CodebookId, Book> = BTreeMap::new();
    for (id, w) in &wins {
        let default = if **id == original {
            ORIGINAL_NAME
        } else {
            UNNAMED
        };
        out.insert(
            (*id).clone(),
            Book {
                id: (*id).clone(),
                name: w.name.as_ref().map_or(default, |n| n.v.as_str()).to_owned(),
                from: w.from.as_ref().map(|f| f.v.clone()).unwrap_or_default(),
                made: w.from.as_ref().map(|f| (f.t, f.coder.clone())),
                lock: w.locked.as_ref().map(|l| (*l.v, l.t, l.coder.clone())),
                unknown: false,
            },
        );
    }
    for id in used {
        out.entry(id.clone()).or_insert_with(|| Book {
            name: if id == original {
                ORIGINAL_NAME
            } else {
                UNKNOWN_CODEBOOK
            }
            .to_owned(),
            unknown: id != original,
            id,
            from: Vec::new(),
            made: None,
            lock: None,
        });
    }
    out
}

/// A node with nothing known about it but its name.
fn node(id: NodeId, name: &str) -> Node {
    Node {
        id,
        name: name.to_owned(),
        description: String::new(),
        own_color: None,
        color: None,
        deleted: false,
        deletion: None,
        merged_into: None,
        live: false,
        placeholder: false,
        parent: None,
        displayed_parent: None,
        children: Vec::new(),
        parent_stamp: 0,
        parent_value: None,
        merged_value: None,
    }
}

/// Rules 1, 2 and 5: every node with a register, with its name, description, own color and
/// deletion, or their defaults.
fn defined_nodes(wins: &Winners) -> Nodes {
    let defined = wins.nodes.iter().map(|(id, w)| {
        let deletion = w.deleted.as_ref().filter(|d| *d.v);
        let node = Node {
            description: (w.description.as_ref())
                .map(|d| d.v.clone())
                .unwrap_or_default(),
            own_color: w.color.as_ref().and_then(|c| c.v.clone()),
            deleted: deletion.is_some(),
            deletion: deletion.map(|d| (d.t, d.coder.clone())),
            parent_stamp: w.parent.as_ref().map_or(0, |p| p.t),
            parent_value: w.parent.as_ref().map(|p| p.v.clone()),
            merged_value: w.merged_into.as_ref().map(|m| m.v.clone()),
            ..node(id.clone(), w.name.as_ref().map_or(UNNAMED, |n| n.v))
        };
        (id.clone(), node)
    });
    defined.collect()
}

/// Every code some coding made with the codebook, or some winning consensus, has.
fn used_codes<'a>(
    docs: &[&'a CoderDoc],
    codebook: &CodebookId,
    wins: &Winners<'a>,
) -> BTreeSet<&'a CodeId> {
    let coded = (docs.iter())
        .flat_map(|doc| doc.units.values())
        .filter(|regs| &coding_codebook(regs) == codebook)
        .filter_map(|regs| regs.codes.as_ref().map(|codes| &codes.v));
    let agreed = wins.consensus.values().flatten().map(|w| w.v);
    coded.chain(agreed).flat_map(|set| &set.0).collect()
}

/// Rule 1: placeholders for codes used but defined nowhere.
fn add_placeholders(nodes: &mut Nodes, used: &BTreeSet<&CodeId>, flags: &mut Vec<StateFlag>) {
    for &code in used {
        let id = NodeId::Code(code.clone());
        nodes.entry(id).or_insert_with_key(|id| {
            flags.push(StateFlag::UnknownCode { code: code.clone() });
            Node {
                placeholder: true,
                ..node(id.clone(), UNKNOWN_CODE)
            }
        });
    }
}

/// Rules 3 and 4: every node's parent link, without missing parents and without the newest
/// link of every cycle.
fn link_parents(nodes: &mut Nodes, wins: &Winners, flags: &mut Vec<StateFlag>) {
    let mut links: BTreeMap<NodeId, GroupId> = BTreeMap::new();
    // Only groups can be parents, so only groups form cycles.
    let mut group_links: BTreeMap<GroupId, GroupId> = BTreeMap::new();
    for (id, w) in &wins.nodes {
        if let Some(Win { v: Some(g), .. }) = &w.parent {
            if !nodes.contains_key(&NodeId::Group(g.clone())) {
                flags.push(StateFlag::MissingParent { node: id.clone() });
            } else if id.as_group() != Some(g) {
                links.insert(id.clone(), g.clone());
                if let NodeId::Group(child) = id {
                    group_links.insert(child.clone(), g.clone());
                }
            }
        }
    }
    // A link's rank is `(t, coder id, node id)` of the register that made it.
    let rank = |g: &GroupId| {
        let w = wins.nodes.get(&NodeId::Group(g.clone()));
        let w = w.and_then(|w| w.parent.as_ref());
        (w.map(|p| (p.t, p.coder)), g.clone())
    };
    for g in cycle_breakers(&group_links, rank) {
        let id = NodeId::Group(g);
        links.remove(&id);
        flags.push(StateFlag::ParentCycle { node: id });
    }
    for (id, node) in nodes {
        node.parent = links.remove(id);
    }
}

/// Rule 6 and, since it depends on the merge links alone, rule 7: which codes are merged into
/// which, and which nodes are live. Returns the links.
fn link_merges(
    nodes: &mut Nodes,
    wins: &Winners,
    flags: &mut Vec<StateFlag>,
) -> BTreeMap<CodeId, CodeId> {
    let there = |code: &CodeId| {
        let node = nodes.get(&NodeId::Code(code.clone()));
        node.is_some_and(|n| !n.deleted)
    };
    let mut links: BTreeMap<CodeId, CodeId> = BTreeMap::new();
    for (id, w) in &wins.nodes {
        if let (NodeId::Code(a), Some(Win { v: Some(b), .. })) = (id, &w.merged_into)
            && a != b
            && there(a)
            && there(b)
        {
            links.insert(a.clone(), b.clone());
        }
    }
    let rank = |a: &CodeId| {
        let w = wins.nodes.get(&NodeId::Code(a.clone()));
        let w = w.and_then(|w| w.merged_into.as_ref());
        (w.map(|m| (m.t, m.coder)), a.clone())
    };
    for a in cycle_breakers(&links, rank) {
        links.remove(&a);
        flags.push(StateFlag::MergeCycle { code: a });
    }
    for (id, node) in nodes {
        node.merged_into = id.as_code().and_then(|c| links.get(c)).cloned();
        node.live = !node.deleted && node.merged_into.is_none();
    }
    links
}

/// Rule 6, `resolve`: nothing for a deleted code, otherwise the end of its merge chain.
fn resolve_codes(nodes: &Nodes) -> BTreeMap<CodeId, Option<CodeId>> {
    let mut resolved: BTreeMap<CodeId, Option<CodeId>> = BTreeMap::new();
    for start in nodes.keys().filter_map(NodeId::as_code) {
        let mut path = Vec::new();
        let mut at = start;
        let end = loop {
            if let Some(known) = resolved.get(at) {
                break known.clone();
            }
            path.push(at);
            match nodes.get(&NodeId::Code(at.clone())) {
                Some(n) if n.deleted => break None,
                // The links have no cycles, so a chain is never longer than the codebook.
                Some(Node {
                    merged_into: Some(next),
                    ..
                }) if path.len() <= nodes.len() => at = next,
                _ => break Some(at.clone()),
            }
        };
        for code in path {
            resolved.insert(code.clone(), end.clone());
        }
    }
    resolved
}

/// Rule 8: the nearest ancestor of a node that is not deleted.
fn displayed_parent(nodes: &Nodes, node: &Node) -> Option<GroupId> {
    let mut at = node.parent.as_ref();
    // The links have no cycles, so there are never more steps than nodes.
    for _ in 0..nodes.len() {
        let group = nodes.get(&NodeId::Group(at?.clone()))?;
        if !group.deleted {
            break;
        }
        at = group.parent.as_ref();
    }
    at.cloned()
}

/// Rules 8 and 9: puts every live node under its displayed parent, in order. Returns the
/// top level.
fn place(nodes: &mut Nodes, wins: &Winners) -> Vec<NodeId> {
    let mut members: BTreeMap<Option<GroupId>, Vec<NodeId>> = BTreeMap::new();
    for (id, node) in nodes.iter().filter(|(_, n)| n.live) {
        let parent = displayed_parent(nodes, node);
        members.entry(parent).or_default().push(id.clone());
    }
    let mut roots = Vec::new();
    for (container, children) in members {
        let group = container.clone().map(NodeId::Group);
        let listed = match &group {
            None => wins.root_children.as_ref(),
            Some(id) => wins.nodes.get(id).and_then(|w| w.children.as_ref()),
        };
        let ordered = in_order(children, listed.map_or(&[], |w| w.v), nodes);
        for id in &ordered {
            if let Some(node) = nodes.get_mut(id) {
                node.displayed_parent = container.clone();
            }
        }
        match group {
            None => roots = ordered,
            Some(id) => {
                if let Some(node) = nodes.get_mut(&id) {
                    node.children = ordered;
                }
            }
        }
    }
    roots
}

/// Rule 9: first the children that are listed, in that order, then the others by when they
/// were put there.
fn in_order(children: Vec<NodeId>, listed: &[NodeId], nodes: &Nodes) -> Vec<NodeId> {
    let mut left: BTreeSet<NodeId> = children.into_iter().collect();
    let listed = listed.iter().filter(|id| left.remove(*id));
    let mut out: Vec<NodeId> = listed.cloned().collect();
    let mut rest: Vec<NodeId> = left.into_iter().collect();
    // The sort is stable, so nodes with the same stamp stay in the order of their ids.
    rest.sort_by_key(|id| nodes.get(id).map_or(0, |n| n.parent_stamp));
    out.extend(rest);
    out
}

/// Rule 10: colors, from the top down.
fn color(nodes: &mut Nodes, roots: &[NodeId]) {
    let mut stack: Vec<(NodeId, Option<Color>)> =
        roots.iter().map(|id| (id.clone(), None)).collect();
    while let Some((id, inherited)) = stack.pop() {
        if let Some(node) = nodes.get_mut(&id) {
            node.color = node.own_color.clone().or(inherited);
            let below = node.children.iter();
            stack.extend(below.map(|child| (child.clone(), node.color.clone())));
        }
    }
}

fn resolve_set(set: &CodeSet, resolved: &BTreeMap<CodeId, Option<CodeId>>) -> BTreeSet<CodeId> {
    let found = set.0.iter().filter_map(|c| resolved.get(c)?.as_ref());
    found.cloned().collect()
}

/// §5.5: a coder's codings, comments and flags.
fn coder_state(
    doc: &CoderDoc,
    codebook: &CodebookId,
    resolved: &BTreeMap<CodeId, Option<CodeId>>,
) -> CoderState {
    let mut state = CoderState {
        name: doc.name.v.clone(),
        uses: doc.uses(),
        ..CoderState::default()
    };
    for (unit, regs) in &doc.units {
        if let Some(codes) = regs.codes.as_ref().filter(|c| !c.v.0.is_empty()) {
            let book = coding_codebook(regs);
            if &book == codebook {
                let set = resolve_set(&codes.v, resolved);
                if !set.is_empty() {
                    state.codes.insert(unit.clone(), set);
                }
            } else {
                state.elsewhere.insert(unit.clone(), book);
            }
        }
        if !regs.comments.is_empty() {
            state.comments.insert(unit.clone(), regs.comments.clone());
        }
        if regs.discuss.as_ref().is_some_and(|d| d.v) {
            state.discuss.insert(unit.clone());
        }
    }
    state
}

/// §5.5: the consensus of every unit that has one.
fn consensus(
    wins: &BTreeMap<&UnitId, Option<Win<CodeSet>>>,
    resolved: &BTreeMap<CodeId, Option<CodeId>>,
) -> BTreeMap<UnitId, ConsensusEntry> {
    let entry = |(unit, w): (&&UnitId, &Option<Win<CodeSet>>)| {
        let w = w.as_ref()?;
        let entry = ConsensusEntry {
            codes: resolve_set(w.v, resolved),
            by: w.coder.clone(),
            t: w.t,
        };
        (!entry.codes.is_empty()).then(|| ((*unit).clone(), entry))
    };
    wins.iter().filter_map(entry).collect()
}

/// The trash: deleted nodes grouped by the stamp and author of their deletion, newest first.
fn trash(nodes: &Nodes) -> Vec<DeletionEvent> {
    let mut events: BTreeMap<&(u64, CoderId), BTreeSet<&NodeId>> = BTreeMap::new();
    for (id, node) in nodes {
        if let Some(key) = &node.deletion {
            events.entry(key).or_default().insert(id);
        }
    }
    let event = |((stamp, coder), ids): (&(u64, CoderId), BTreeSet<&NodeId>)| {
        let on_top = |id: &NodeId| {
            let parent = nodes.get(id).and_then(|n| n.parent.clone());
            parent.is_none_or(|p| !ids.contains(&NodeId::Group(p)))
        };
        DeletionEvent {
            stamp: *stamp,
            coder: coder.clone(),
            nodes: ids.iter().copied().cloned().collect(),
            top: ids
                .iter()
                .copied()
                .filter(|id| on_top(id))
                .cloned()
                .collect(),
        }
    };
    events.into_iter().rev().map(event).collect()
}

fn flag_duplicate_names(nodes: &Nodes, flags: &mut Vec<StateFlag>) {
    let mut by_name: BTreeMap<&str, Vec<NodeId>> = BTreeMap::new();
    for (id, node) in nodes.iter().filter(|(_, n)| n.live) {
        by_name.entry(&node.name).or_default().push(id.clone());
    }
    for (name, nodes) in by_name.into_iter().filter(|(_, ids)| ids.len() > 1) {
        flags.push(StateFlag::DuplicateName {
            name: name.to_owned(),
            nodes,
        });
    }
}

/// In a functional graph (each node at most one outgoing link), the nodes whose link
/// closes a cycle once the newest link of every cycle, by `rank`, is cancelled.
fn cycle_breakers<K: Ord + Clone, R: Ord>(
    links: &BTreeMap<K, K>,
    rank: impl Fn(&K) -> R,
) -> Vec<K> {
    let mut state: BTreeMap<&K, u8> = BTreeMap::new(); // 1 = on the current path, 2 = done
    let mut cancelled = Vec::new();
    for start in links.keys() {
        if state.contains_key(start) {
            continue;
        }
        let mut path: Vec<&K> = Vec::new();
        let mut at = Some(start);
        while let Some(node) = at {
            match state.get(node) {
                Some(1) => {
                    // `node` is on the current path: the path from it onwards is a cycle.
                    let from = path.iter().position(|n| *n == node).unwrap_or(0);
                    if let Some(newest) = path
                        .get(from..)
                        .and_then(|c| c.iter().max_by_key(|n| rank(n)))
                    {
                        cancelled.push((*newest).clone());
                    }
                    break;
                }
                Some(_) => break,
                None => {
                    state.insert(node, 1);
                    path.push(node);
                    at = links.get(node);
                }
            }
        }
        for node in path {
            state.insert(node, 2);
        }
    }
    cancelled
}
