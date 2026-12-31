//! Changing the codebook's codes and groups. Every command here first refuses a locked
//! codebook.

use std::collections::BTreeSet;

use super::{Plan, live_node, not_live, unlocked};
use crate::codes_column;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::codebook_file;
use crate::format::coder::Said;
use crate::ids::{CodeId, GroupId, NodeId, nth};
use crate::merge::{Effective, Node};
use crate::model::{Color, MAX_NODE_NAME, MAX_TEXT, NodeKind, PALETTE, check_text};
use crate::recheck::CodeChange;
use crate::setup::{Setup, name_key};

pub(super) fn create(
    kind: NodeKind,
    name: &str,
    parent: Option<&GroupId>,
    color: Option<&Color>,
    text: Option<&str>,
    p: &mut Plan,
) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    node_name(name)?;
    text.map(description).transpose()?;
    live_group(p, parent)?;
    let id = p.fresh(|e| new_id(kind, e), |id| taken(p, id))?;
    // A new top-level node gets the next palette color no top-level node uses.
    let next = || (parent.is_none().then(|| next_palette_color(p.effective()))).flatten();
    let color = color.cloned().or_else(next);
    let parent = parent.cloned();
    make(
        &id,
        name.to_owned(),
        parent,
        color,
        text.map(str::to_owned),
        p,
    );
    p.affected = 1;
    Ok(())
}

/// Writes a new node, and what is said about it.
fn make(
    id: &NodeId,
    name: String,
    parent: Option<GroupId>,
    color: Option<Color>,
    description: Option<String>,
    p: &mut Plan,
) {
    p.node(id, Said::Made(p.before.coder.clone()));
    p.noticed(id, CodeChange::Added);
    p.node(id, Said::Name(name));
    p.node(id, Said::Parent(parent));
    if color.is_some() {
        p.node(id, Said::Color(color));
    }
    if let Some(description) = description {
        p.node(id, Said::Description(description));
    }
    p.created.push(id.to_string());
}

pub(super) fn import(file: &str, p: &mut Plan) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let eff = p.effective();
    let nodes = codebook_file::parse(file.as_bytes())?;
    let entropy = p.entropy;
    let mut entropies = (0u64..).map(|n| nth(&entropy, n));
    // The groups around the current node, outermost first, with their children.
    let mut top: Vec<NodeId> = eff.roots.clone();
    let mut open: Vec<(GroupId, Vec<NodeId>)> = Vec::new();
    let close = |p: &mut Plan, open: &mut Vec<(GroupId, Vec<NodeId>)>, depth: usize| {
        while open.len() > depth
            && let Some((group, children)) = open.pop()
        {
            if !children.is_empty() {
                p.node(&NodeId::Group(group), Said::Children(children));
            }
        }
    };
    for node in nodes {
        close(p, &mut open, node.depth);
        let id = entropies
            .by_ref()
            .map(|e| new_id(node.kind, &e))
            .find(|id| !taken(p, id))
            .ok_or_else(|| CoreError::invalid_request("no new id is left"))?;
        let parent = open.last().map(|(group, _)| group.clone());
        match open.last_mut() {
            Some((_, siblings)) => siblings.push(id.clone()),
            None => top.push(id.clone()),
        }
        let text = Some(node.description).filter(|text| !text.is_empty());
        make(&id, node.name, parent, node.color, text, p);
        if let NodeId::Group(group) = id {
            open.push((group, Vec::new()));
        }
    }
    close(p, &mut open, 0);
    // All these nodes get the same stamp, so only the lists give their order.
    if !p.created.is_empty() {
        p.book().root_children = p.now(top);
    }
    p.affected = p.created.len();
    Ok(())
}

fn new_id(kind: NodeKind, entropy: &[u8; 16]) -> NodeId {
    match kind {
        NodeKind::Group => NodeId::Group(GroupId::generate(entropy)),
        NodeKind::Code => NodeId::Code(CodeId::generate(entropy)),
    }
}

/// Whether a node of any codebook has this id already, also one that does not show or that this
/// command makes: a node is the same one in every codebook that has its id.
fn taken(p: &Plan, id: &NodeId) -> bool {
    let docs = p.session.project().coders.values().chain([&p.mine]);
    let mut books = docs.flat_map(|doc| doc.codebooks.values());
    p.effective().nodes.contains_key(id) || books.any(|book| book.nodes.contains_key(id))
}

/// The first palette color that no displayed top-level node has as its own color; when
/// all are taken, they are reused in turn.
fn next_palette_color(eff: &Effective) -> Option<Color> {
    let used: BTreeSet<&str> = eff
        .roots
        .iter()
        .filter_map(|id| {
            eff.node(id)
                .and_then(|n| n.own_color.as_ref())
                .map(Color::as_str)
        })
        .collect();
    let pick = PALETTE
        .iter()
        .find(|c| !used.contains(**c))
        .or_else(|| PALETTE.get(eff.roots.len() % PALETTE.len()))?;
    Color::parse(pick).ok()
}

/// Changes what is given of a node; `color` can be taken away with `Some(None)`.
pub(super) fn edit(
    id: &NodeId,
    name: Option<&str>,
    text: Option<&str>,
    color: Option<&Option<Color>>,
    p: &mut Plan,
) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let eff = p.effective();
    live_node(p, id)?;
    let node = eff.node(id).ok_or_else(|| not_live(id))?;
    if let Some(n) = name {
        node_name(n)?;
        if n != node.name || node.placeholder {
            p.node(id, Said::Name(n.to_owned()));
            if let Some(setup) = keep_name(p, node) {
                p.mine.setup = p.now(setup);
            }
        }
    }
    if let Some(d) = text {
        description(d)?;
        if d != node.description {
            p.node(id, Said::Description(d.to_owned()));
            // To describe a code for the first time says what it was taken for all along.
            if !d.is_empty() && !node.description.is_empty() {
                p.noticed(id, CodeChange::Described);
            }
        }
    }
    if let Some(c) = color
        && c != &node.own_color
    {
        p.node(id, Said::Color(c.clone()));
    }
    p.affected = usize::from(p.changes());
    Ok(())
}

/// When a code of the codes column's codebook gets another name but the column lists it by the old
/// one, the setup has to say so.
fn keep_name(p: &Plan, node: &Node) -> Option<Setup> {
    let (column, code) = (p.session.setup().0.codes.as_ref()?, node.id.as_code()?);
    let old = node.name.as_str();
    let key = name_key(old);
    if node.placeholder
        || column.codebook() != p.effective().codebook
        || column.names.keys().any(|name| name_key(name) == key)
        || !codes_column::lists(column, p.session.dataset(), old)
    {
        return None;
    }
    let mut setup = p.session.setup().0.clone();
    setup
        .codes
        .as_mut()?
        .names
        .insert(old.to_owned(), code.clone());
    Some(setup)
}

pub(super) fn move_to(
    id: &NodeId,
    parent: Option<&GroupId>,
    before: Option<&NodeId>,
    p: &mut Plan,
) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let eff = p.effective();
    live_node(p, id)?;
    live_group(p, parent)?;
    if let Some(g) = parent {
        let g_node = NodeId::Group(g.clone());
        if &g_node == id || eff.beneath(id).contains(&g_node) {
            return Err(CoreError::new(
                ErrorCode::WouldCycle,
                "a group cannot be moved into itself or anything beneath it",
            )
            .with("node", id));
        }
    }
    let mut order: Vec<NodeId> = eff
        .children(parent)
        .iter()
        .filter(|n| *n != id)
        .cloned()
        .collect();
    let at = match before {
        None => order.len(),
        Some(b) => order.iter().position(|n| n == b).ok_or_else(|| {
            CoreError::invalid_request(format!("{b} is not displayed in the destination"))
                .with("node", b)
        })?,
    };
    order.insert(at, id.clone());
    let node = eff.node(id).ok_or_else(|| not_live(id))?;
    let parent_changes = node.parent_value.as_ref().map(Option::as_ref) != Some(parent);
    if parent_changes {
        p.node(id, Said::Parent(parent.cloned()));
        pin(eff, p, |n| &n.id == id, &[id], parent.is_none());
    }
    // Unlisted siblings are ordered by the stamp of their `parent` register, which
    // a new `parent` write changes: list the destination whenever `parent` changes.
    if parent_changes || order != eff.children(parent) {
        list(p, parent, order);
    }
    p.affected = usize::from(p.changes());
    Ok(())
}

/// Writes the order of what is in `container`, or at the top level.
pub(super) fn list(p: &mut Plan, container: Option<&GroupId>, order: Vec<NodeId>) {
    match container {
        Some(g) => p.node(&NodeId::Group(g.clone()), Said::Children(order)),
        None => p.book().root_children = p.now(order),
    }
}

/// Changing the parent links for which `changes` holds breaks the cycles they are part of, which
/// would bring back those cycles' cancelled links and move other nodes. Keeps these nodes at the
/// top level, where they are shown, and lists them there unless that is `listed` anyway. `but` are
/// nodes the command puts somewhere itself.
fn pin(
    eff: &Effective,
    p: &mut Plan,
    changes: impl Fn(&Node) -> bool,
    but: &[&NodeId],
    listed: bool,
) {
    let mut pinned = eff.cancelled_in_cycle_with(false, changes);
    pinned.retain(|id| !but.contains(&id));
    for id in &pinned {
        p.node(id, Said::Parent(None));
    }
    if !pinned.is_empty() && !listed {
        p.book().root_children = p.now(eff.roots.clone());
    }
}

/// Whether a node is in `group`, or in one that is merged into it: these show elsewhere once
/// `group` is merged or unmerged.
fn put_into<'a>(eff: &'a Effective, group: &'a NodeId) -> impl Fn(&Node) -> bool + 'a {
    move |node| {
        let parent = node.parent_value.clone().flatten().map(NodeId::Group);
        parent.is_some_and(|parent| eff.merge_chain(&parent).any(|id| id == group))
    }
}

pub(super) fn delete(id: &NodeId, p: &mut Plan) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let eff = p.effective();
    live_node(p, id)?;
    let mut targets: BTreeSet<NodeId> = eff.beneath(id).into_iter().collect();
    targets.insert(id.clone());
    // What is merged into a deleted node would otherwise come back as itself.
    let merged = eff.merged.keys();
    let merged: Vec<_> = merged
        .filter(|m| targets.contains(eff.followed(m)))
        .collect();
    targets.extend(merged.into_iter().cloned());
    p.affected = targets.len();
    for target in &targets {
        p.node(target, Said::Deleted(true));
        p.noticed(target, CodeChange::Deleted);
    }
    Ok(())
}

pub(super) fn restore(id: &NodeId, p: &mut Plan) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let mut deletions = p.effective().trash.iter();
    let deletion = deletions.find(|d| d.nodes.contains(id)).ok_or_else(|| {
        CoreError::invalid_request(format!("{id} is not deleted")).with("node", id)
    })?;
    for node in &deletion.nodes {
        p.node(node, Said::Deleted(false));
    }
    p.affected = deletion.nodes.len();
    Ok(())
}

pub(super) fn merge(from: &NodeId, into: &NodeId, p: &mut Plan) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    live_node(p, from)?;
    live_node(p, into)?;
    if from == into || from.kind() != into.kind() {
        return Err(CoreError::invalid_request(
            "a code can only be merged into another code, and a group into another group",
        ));
    }
    p.node(from, Said::MergedInto(Some(into.clone())));
    p.noticed(from, CodeChange::Merged);
    if let (Some(from), Some(into)) = (from.as_group(), into.as_group()) {
        merge_groups(from, into, p.effective(), p);
    }
    p.affected = 1;
    Ok(())
}

/// What is in `from` shows in `into`, after what is there. If `into` is inside `from`, it takes
/// the place of `from`.
fn merge_groups(from: &GroupId, into: &GroupId, eff: &Effective, p: &mut Plan) {
    let (from_id, into_id) = (NodeId::Group(from.clone()), NodeId::Group(into.clone()));
    let coming = eff.children(Some(from)).iter().filter(|id| **id != into_id);
    let coming: Vec<NodeId> = coming.cloned().collect();
    if !coming.is_empty() {
        let order = [eff.children(Some(into)), &coming].concat();
        p.node(&into_id, Said::Children(order));
    }
    // `from` stays in the list, so it finds its place again when it is unmerged.
    let listed = eff.beneath(&from_id).contains(&into_id) && put_after(eff, p, &from_id, &into_id);
    pin(eff, p, put_into(eff, &from_id), &[&from_id], listed);
}

/// Puts a node right after another one. Returns whether that is at the top level.
fn put_after(eff: &Effective, p: &mut Plan, there: &NodeId, new: &NodeId) -> bool {
    let place = eff.node(there).and_then(|n| n.displayed_parent.clone());
    let mut order = eff.children(place.as_ref()).to_vec();
    let at = order.iter().position(|id| id == there);
    order.insert(at.map_or(order.len(), |at| at + 1), new.clone());
    p.node(new, Said::Parent(place.clone()));
    list(p, place.as_ref(), order);
    place.is_none()
}

pub(super) fn unmerge(id: &NodeId, p: &mut Plan) -> Result<()> {
    unlocked(p, &p.effective().codebook)?;
    let eff = p.effective();
    if !eff.merged.contains_key(id) {
        return Err(CoreError::invalid_request(format!("{id} is not merged")).with("node", id));
    }
    p.node(id, Said::MergedInto(None));
    // Unmerging a node in a merge cycle would revive the cancelled merge.
    for other in eff.cancelled_in_cycle_with(true, |n| &n.id == id) {
        p.node(&other, Said::MergedInto(None));
    }
    let comes_back = put_into(eff, id);
    let mut from_here_up = eff.node(id).into_iter().chain(eff.ancestors(id));
    // Where the group was can have been moved into what comes back to it: then it goes beside the
    // group it was merged into.
    let listed = from_here_up.any(&comes_back) && put_after(eff, p, eff.followed(id), id);
    pin(eff, p, comes_back, &[id], listed);
    p.affected = 1;
    Ok(())
}

fn live_group(p: &Plan, group: Option<&GroupId>) -> Result<()> {
    match group {
        Some(g) if !p.effective().is_live_group(g) => Err(not_live(g)),
        _ => Ok(()),
    }
}

fn node_name(name: &str) -> Result<()> {
    check_text("A name", name, 1, MAX_NODE_NAME, false)
}

fn description(text: &str) -> Result<()> {
    check_text("A description", text, 0, MAX_TEXT, true)
}
