//! Building the effective state: one function per rule of FORMATS §5, in the order they
//! need each other.

use std::collections::{BTreeMap, BTreeSet};

use super::winner::{Won, winner, winners};
use super::{
    Book, CoderState, Decision, Deletion, Effective, LeftOut, Node, StateFlag, UNKNOWN_CODE,
    UNNAMED, coding_codebook, default_name,
};
use crate::format::coder::{CodeSet, CodebookRegs, CoderDoc, Coding, Part, Said};
use crate::ids::{CodeId, CodebookId, CoderId, GroupId, NodeId, UnitId};
use crate::model::{Color, Reg};

type Nodes = BTreeMap<NodeId, Node>;
type Links = BTreeMap<NodeId, NodeId>;
/// What counts of what is said about each node.
type Regs = BTreeMap<NodeId, BTreeMap<Part, Won<Said>>>;

pub(super) fn effective(
    docs: &[&CoderDoc],
    codebook: &CodebookId,
    absent: &BTreeSet<UnitId>,
) -> Effective {
    let books = books(docs);
    let until = until(&books, codebook);
    let all = || docs.iter().copied();
    let regs = node_regs(docs, codebook, until);
    let root_order = winner(all(), |doc| {
        let order = doc.codebooks.get(codebook)?.root_children.as_ref();
        order.filter(|order| order.t <= until)
    });
    let consensus = winners(docs, |doc| Some(&doc.codebooks.get(codebook)?.consensus));

    let mut flags = Vec::new();
    let mut nodes = defined_nodes(&regs);
    let agreed = consensus.values().map(|won| &won.v);
    let used = used_codes(docs, codebook, agreed);
    add_placeholders(&mut nodes, &used, &mut flags);
    let merged = link_merges(&mut nodes, &regs, &mut flags);
    link_parents(&mut nodes, &regs, &merged, &mut flags);
    let resolved = resolve_codes(&nodes, &merged);
    let roots = place(
        &mut nodes,
        &regs,
        root_order.as_ref().map_or(&[], |won| won.v),
    );
    color(&mut nodes, &roots);
    flag_duplicate_names(&nodes, &mut flags);
    flags.sort();

    let coded_with = docs.iter().flat_map(|doc| doc.units.values());
    let elsewhere: BTreeSet<CodebookId> = (coded_with.map(coding_codebook))
        .filter(|book| book != codebook)
        .collect();
    let resolved_elsewhere: BTreeMap<_, _> = (elsewhere.into_iter())
        .map(|book| {
            let resolved = resolved_in(docs, &books, &book);
            (book, resolved)
        })
        .collect();

    let coder_state = |doc: &CoderDoc| {
        let left_out = left_out(docs, &doc.coder);
        let resolved = (&resolved, &resolved_elsewhere);
        let state = coder_state(doc, resolved, absent, left_out);
        (doc.coder.clone(), state)
    };
    let agreed = |(unit, won): (UnitId, Won<Coding>)| {
        let Won { t, by, v } = won;
        let v = resolve_coding(&v, &resolved).filter(|_| !absent.contains(&unit))?;
        Some((unit, Won { t, by, v }))
    };
    Effective {
        codebook: codebook.clone(),
        books,
        coders: all().map(coder_state).collect(),
        trash: trash(&nodes),
        nodes,
        roots,
        merged,
        setup: winner(all(), |doc| doc.setup.as_ref()).map(Won::cloned),
        independent: winner(all(), |doc| doc.independent.as_ref()).map(Won::cloned),
        column: None,
        consensus: consensus.into_iter().filter_map(agreed).collect(),
        root_order: root_order.map(|won| Reg::new(won.t, won.v.clone())),
        resolved,
        resolved_elsewhere,
        flags,
        regs,
    }
}

/// Up to when what is written about the nodes of a codebook counts: a locked one is as it was when
/// it was locked (§5.9).
fn until(books: &BTreeMap<CodebookId, Book>, codebook: &CodebookId) -> u64 {
    let lock = books.get(codebook).and_then(|book| book.lock.as_ref());
    lock.filter(|lock| lock.v).map_or(u64::MAX, |lock| lock.t)
}

/// `resolve` of every code of another codebook.
fn resolved_in(
    docs: &[&CoderDoc],
    books: &BTreeMap<CodebookId, Book>,
    codebook: &CodebookId,
) -> Resolved {
    let regs = node_regs(docs, codebook, until(books, codebook));
    let mut nodes = defined_nodes(&regs);
    let merged = link_merges(&mut nodes, &regs, &mut Vec::new());
    resolve_codes(&nodes, &merged)
}

/// The winning registers of the nodes of a codebook, of those written no later than `until` (§5.3).
fn node_regs(docs: &[&CoderDoc], codebook: &CodebookId, until: u64) -> Regs {
    let mut regs = Regs::new();
    for doc in docs {
        let nodes = doc.codebooks.get(codebook).map(|book| &book.nodes);
        for (id, node) in nodes.into_iter().flatten() {
            for (part, reg) in node.0.iter().filter(|(_, reg)| reg.t <= until) {
                let of_node = regs.entry(id.clone()).or_default();
                let before = of_node.get(part).map(|won| (won.t, &won.by));
                if before.is_none_or(|before| before < (reg.t, &doc.coder)) {
                    let (by, v) = (doc.coder.clone(), reg.v.clone());
                    of_node.insert(*part, Won { t: reg.t, by, v });
                }
            }
        }
    }
    regs
}

/// What the coders say of one coder's work: up to which stamp it does not count.
pub(crate) fn left_out(docs: &[&CoderDoc], of: &CoderId) -> LeftOut {
    let all = winner(docs.iter().copied(), |doc| {
        doc.left_out.get(of)?.all.as_ref()
    });
    LeftOut {
        all: all.map(Won::cloned),
        units: winners(docs, |doc| Some(&doc.left_out.get(of)?.units)),
        comments: winners(docs, |doc| Some(&doc.left_out.get(of)?.comments)),
    }
}

/// Every codebook that the coders' files tell of: the original one, every one a file has registers
/// for, and every one a coder uses or coded with, or that their setup names if it is the one that
/// counts (FORMATS §5.9).
fn books(docs: &[&CoderDoc]) -> BTreeMap<CodebookId, Book> {
    let mut ids: BTreeSet<CodebookId> = BTreeSet::from([CodebookId::original()]);
    for doc in docs {
        ids.insert(doc.uses());
        let known = doc.codebooks.iter().filter(|(_, regs)| !regs.is_empty());
        ids.extend(known.map(|(id, _)| id.clone()));
        let coded_with = doc.units.values().filter_map(|regs| regs.codebook.as_ref());
        ids.extend(coded_with.map(|reg| reg.v.clone()));
    }
    let setup = winner(docs.iter().copied(), |doc| doc.setup.as_ref());
    let column = setup.and_then(|won| won.v.codes.as_ref());
    ids.extend(column.map(|column| column.codebook()));
    let book = |id: CodebookId| {
        fn won<'a, T>(
            docs: &[&'a CoderDoc],
            id: &CodebookId,
            reg: impl Fn(&'a CodebookRegs) -> &'a Option<Reg<T>>,
        ) -> Option<Won<&'a T>> {
            winner(docs.iter().copied(), |doc| {
                reg(doc.codebooks.get(id)?).as_ref()
            })
        }
        let mut regs = docs.iter().filter_map(|doc| doc.codebooks.get(&id));
        if id != CodebookId::original() && regs.all(CodebookRegs::is_empty) {
            return (id.clone(), Book::unknown(id));
        }
        let from = won(docs, &id, |book| &book.from);
        let book = Book {
            name: won(docs, &id, |book| &book.name)
                .map_or(default_name(&id), |name| name.v)
                .to_owned(),
            made: from.as_ref().map(Won::decided),
            from: from.map(|from| from.v.clone()).unwrap_or_default(),
            lock: won(docs, &id, |book| &book.locked).map(Won::cloned),
            deletion: won(docs, &id, |book| &book.deleted).map(Won::cloned),
            unknown: false,
            id: id.clone(),
        };
        (id, book)
    };
    ids.into_iter().map(book).collect()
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
fn defined_nodes(regs: &Regs) -> Nodes {
    let defined = regs.iter().map(|(id, regs)| {
        let mut node = node(id.clone(), UNNAMED);
        for won in regs.values() {
            match won.v.clone() {
                Said::Name(name) => node.name = name,
                Said::Description(text) => node.description = text,
                Said::Color(color) => node.own_color = color,
                Said::Deleted(deleted) => node.deletion = deleted.then(|| won.decided()),
                Said::Parent(group) => {
                    node.parent_stamp = won.t;
                    node.parent_value = Some(group);
                }
                Said::MergedInto(into) => node.merged_value = Some(into),
                Said::Made(_) | Said::Children(_) => {}
            }
        }
        node.deleted = node.deletion.is_some();
        (id.clone(), node)
    });
    defined.collect()
}

/// Every code some coding made with the codebook, or some winning consensus, has.
fn used_codes<'a>(
    docs: &[&'a CoderDoc],
    codebook: &CodebookId,
    agreed: impl Iterator<Item = &'a Coding>,
) -> BTreeSet<&'a CodeId> {
    let coded = (docs.iter())
        .flat_map(|doc| doc.units.values())
        .filter(|regs| &coding_codebook(regs) == codebook)
        .filter_map(|regs| Some(&regs.codes.as_ref()?.v));
    coded
        .chain(agreed)
        .flatten()
        .flat_map(|set| &set.0)
        .collect()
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

/// Rule 6 and, since it depends on the merge links alone, rule 7: which nodes are merged into
/// which, and which are live. Returns the links.
fn link_merges(nodes: &mut Nodes, regs: &Regs, flags: &mut Vec<StateFlag>) -> Links {
    let there = |id: &NodeId| nodes.get(id).is_some_and(|n| !n.deleted);
    let mut links = Links::new();
    for (a, node) in &*nodes {
        if let Some(Some(b)) = &node.merged_value
            && a != b
            && a.kind() == b.kind()
            && there(a)
            && there(b)
        {
            links.insert(a.clone(), b.clone());
        }
    }
    let rank = |id: &NodeId| rank(regs, id, Part::MergedInto);
    for node in cycle_breakers(&links, rank) {
        links.remove(&node);
        flags.push(StateFlag::MergeCycle { node });
    }
    for (id, node) in nodes {
        node.merged_into = links.get(id).cloned();
        node.live = !node.deleted && node.merged_into.is_none();
    }
    links
}

/// The rank of a link: `(t, coder id, node id)` of the register that made it.
fn rank<'a>(regs: &'a Regs, id: &NodeId, part: Part) -> (Option<(u64, &'a CoderId)>, NodeId) {
    let won = regs.get(id).and_then(|regs| regs.get(&part));
    (won.map(|won| (won.t, &won.by)), id.clone())
}

/// `id`, what it is merged into, what that is merged into, and so on.
pub(super) fn merge_chain<'a>(
    merged: &'a Links,
    id: &'a NodeId,
) -> impl Iterator<Item = &'a NodeId> {
    // The links have no cycles, so a chain never has more steps than there are links.
    std::iter::successors(Some(id), |at| merged.get(*at)).take(merged.len() + 1)
}

/// The end of the chain of merge links from `id`.
fn followed<'a>(merged: &'a Links, id: &'a NodeId) -> &'a NodeId {
    merge_chain(merged, id).last().unwrap_or(id)
}

/// Rules 3 and 4: every node's parent link, which goes to what the parent is merged into,
/// without missing parents and without the newest link of every cycle.
fn link_parents(nodes: &mut Nodes, regs: &Regs, merged: &Links, flags: &mut Vec<StateFlag>) {
    let mut links = Links::new();
    let mut cancelled = Vec::new();
    for (id, node) in &*nodes {
        if let Some(Some(g)) = &node.parent_value {
            let named = NodeId::Group(g.clone());
            let parent = followed(merged, &named);
            if !nodes.contains_key(&named) {
                flags.push(StateFlag::MissingParent { node: id.clone() });
            } else if parent != id {
                links.insert(id.clone(), parent.clone());
            } else if parent != &named {
                cancelled.push(id.clone());
            }
        }
    }
    let rank = |id: &NodeId| rank(regs, id, Part::Parent);
    cancelled.extend(cycle_breakers(&links, rank));
    for node in cancelled {
        links.remove(&node);
        flags.push(StateFlag::ParentCycle { node });
    }
    for (id, node) in nodes {
        node.parent = links.get(id).and_then(NodeId::as_group).cloned();
    }
}

/// Rule 6, `resolve`: nothing for a deleted code, otherwise the end of its merge chain.
fn resolve_codes(nodes: &Nodes, merged: &Links) -> BTreeMap<CodeId, Option<CodeId>> {
    let codes = nodes
        .iter()
        .filter_map(|(id, n)| Some((id, id.as_code()?, n)));
    codes
        .map(|(id, code, node)| {
            // Nothing is merged into a deleted node, so the end of a chain is never one.
            let end = (!node.deleted).then(|| followed(merged, id));
            (code.clone(), end.and_then(NodeId::as_code).cloned())
        })
        .collect()
}

/// Rule 8: for each group, itself, or its nearest ancestor that is not deleted if it is. Goes up from
/// each only as far as nobody went before, however deep they are in one another.
fn shown_groups(nodes: &Nodes) -> BTreeMap<GroupId, Option<GroupId>> {
    let mut shown: BTreeMap<GroupId, Option<GroupId>> = BTreeMap::new();
    for id in nodes.keys().filter_map(NodeId::as_group) {
        let mut path = Vec::new();
        let mut at = Some(id.clone());
        // The links have no cycles, so this ends at a group that is there, or at the top.
        let found = loop {
            let Some(group) = at else { break None };
            if let Some(known) = shown.get(&group) {
                break known.clone();
            }
            let Some(node) = nodes.get(&NodeId::Group(group.clone())) else {
                break None;
            };
            path.push(group.clone());
            if !node.deleted {
                break Some(group);
            }
            at = node.parent.clone();
        };
        shown.extend(path.into_iter().map(|id| (id, found.clone())));
    }
    shown
}

/// Rules 8 and 9: puts every live node under its displayed parent, in order. Returns the
/// top level.
fn place(nodes: &mut Nodes, regs: &Regs, root_order: &[NodeId]) -> Vec<NodeId> {
    let mut members: BTreeMap<Option<GroupId>, Vec<NodeId>> = BTreeMap::new();
    let shown = shown_groups(nodes);
    for (id, node) in nodes.iter().filter(|(_, n)| n.live) {
        let parent = node
            .parent
            .as_ref()
            .and_then(|group| shown.get(group)?.clone());
        members.entry(parent).or_default().push(id.clone());
    }
    let mut roots = Vec::new();
    for (container, children) in members {
        let group = container.clone().map(NodeId::Group);
        let order = |id| match regs.get(id)?.get(&Part::Children) {
            Some(Won {
                v: Said::Children(order),
                ..
            }) => Some(order.as_slice()),
            _ => None,
        };
        let listed = group.as_ref().map_or(Some(root_order), order);
        let ordered = in_order(children, listed.unwrap_or_default(), nodes);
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

type Resolved = BTreeMap<CodeId, Option<CodeId>>;

/// §5.5: the codes a coding says apply, none if nothing does; `None` if it says nothing (any
/// more), as when all of its codes are deleted. A code that `resolved` knows nothing of, as nobody
/// defined it, counts as itself.
pub(super) fn resolve_coding(coding: &Coding, resolved: &Resolved) -> Option<BTreeSet<CodeId>> {
    let CodeSet(set) = coding.as_ref()?;
    let counts_as = |code: &CodeId| match resolved.get(code) {
        Some(resolved) => resolved.clone(),
        None => Some(code.clone()),
    };
    let codes: BTreeSet<CodeId> = set.iter().filter_map(counts_as).collect();
    (set.is_empty() || !codes.is_empty()).then_some(codes)
}

/// §5.5 and §5.12: a coder's codings, comments and flags, without the codings and flags that are
/// left out.
fn coder_state(
    doc: &CoderDoc,
    (resolved, elsewhere): (&Resolved, &BTreeMap<CodebookId, Resolved>),
    absent: &BTreeSet<UnitId>,
    left_out: LeftOut,
) -> CoderState {
    let mut state = CoderState {
        name: doc.name.v.clone(),
        uses: doc.uses(),
        code_comments: doc.code_comments.clone(),
        left_out,
        ..CoderState::default()
    };
    for (unit, regs) in doc.units.iter().filter(|(id, _)| !absent.contains(*id)) {
        let counts = |t: u64| state.left_out.on_unit(unit, t).is_none();
        if let Some(coding) = regs.codes.as_ref().filter(|c| c.v.is_some() && counts(c.t)) {
            let book = coding_codebook(regs);
            if let Some(resolved) = elsewhere.get(&book) {
                if resolve_coding(&coding.v, resolved).is_some() {
                    state.elsewhere.insert(unit.clone(), book);
                }
            } else if let Some(codes) = resolve_coding(&coding.v, resolved) {
                state.codes.insert(unit.clone(), codes);
            }
        }
        if regs.flag.as_ref().is_some_and(|d| d.v && counts(d.t)) {
            state.flagged.insert(unit.clone());
        }
        if !regs.comments.is_empty() {
            state.comments.insert(unit.clone(), regs.comments.clone());
        }
    }
    state
}

/// The trash: what was deleted together, newest first. A merge can delete nodes that have nothing
/// to do with each other with one stamp, so that alone does not make them one deletion.
fn trash(nodes: &Nodes) -> Vec<Deletion> {
    let mut by_stamp: BTreeMap<&Decision, BTreeSet<&NodeId>> = BTreeMap::new();
    for (id, node) in nodes {
        if let Some(key) = &node.deletion {
            by_stamp.entry(key).or_default().insert(id);
        }
    }
    let mut out = Vec::new();
    for (decided, ids) in by_stamp.into_iter().rev() {
        let mut went_with: BTreeMap<&NodeId, &NodeId> = BTreeMap::new();
        for id in &ids {
            went_with.extend(holder(nodes, &ids, id).map(|holder| (*id, holder)));
        }
        // Merges can be written in a circle. One of those nodes then stands for all of them.
        for id in cycle_breakers(&went_with, |id| *id) {
            went_with.remove(id);
        }
        let mut deletions: BTreeMap<&NodeId, Vec<NodeId>> = BTreeMap::new();
        for id in &ids {
            let top = std::iter::successors(Some(*id), |at| went_with.get(at).copied()).last();
            deletions
                .entry(top.unwrap_or(id))
                .or_default()
                .push((*id).clone());
        }
        out.extend(deletions.into_iter().map(|(top, nodes)| Deletion {
            decided: decided.clone(),
            top: top.clone(),
            nodes,
        }));
    }
    out
}

/// The node among `deleted` that `id` was deleted with: the nearest one it is in, or else the one
/// it is merged into.
fn holder<'a>(nodes: &'a Nodes, deleted: &BTreeSet<&'a NodeId>, id: &NodeId) -> Option<&'a NodeId> {
    let node = nodes.get(id)?;
    let above = |node: &'a Node| nodes.get(&NodeId::Group(node.parent.clone()?));
    // The links have no cycles, so there are never more steps than nodes.
    let around = std::iter::successors(above(node), |group| above(group)).take(nodes.len());
    let mut around = around.map(|group| &group.id);
    let into = || node.merged_value.as_ref()?.as_ref();
    around
        .find(|group| deleted.contains(group))
        .or_else(|| into().filter(|into| deleted.contains(into)))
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
