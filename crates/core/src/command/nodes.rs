//! Changing the codebook's codes and groups. Every command here first refuses a locked
//! codebook.

use std::collections::BTreeSet;

use super::{BookWrite, Context, NodeWrite, Plan, Write, fresh, live_node, not_live, unlocked};
use crate::codes_column;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::codebook_file;
use crate::ids::{CodeId, GroupId, NodeId, nth};
use crate::merge::{Effective, Node};
use crate::model::{Color, MAX_NODE_NAME, MAX_TEXT, NodeKind, PALETTE, check_text};
use crate::recheck::CodeChange;
use crate::setup::name_key;

pub(super) struct NewNode<'a> {
    pub kind: NodeKind,
    pub name: &'a str,
    pub parent: Option<&'a GroupId>,
    pub color: Option<&'a Color>,
    pub description: Option<&'a str>,
}

pub(super) fn create(new: &NewNode, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    node_name(new.name)?;
    new.description.map(description).transpose()?;
    live_group(ctx, new.parent)?;
    let id = fresh(&ctx.entropy, |e| new_id(new.kind, e), |id| taken(ctx, id))?;
    p.node(&id, NodeWrite::Made);
    p.noticed(ctx, &id, CodeChange::Added);
    p.node(&id, NodeWrite::Name(new.name.to_owned()));
    p.node(&id, NodeWrite::Parent(new.parent.cloned()));
    let color = match (new.color, new.parent) {
        (Some(c), _) => Some(c.clone()),
        // A new top-level node gets the next palette color no top-level node uses.
        (None, None) => next_palette_color(eff),
        (None, Some(_)) => None,
    };
    if let Some(c) = color {
        p.node(&id, NodeWrite::Color(Some(c)));
    }
    if let Some(d) = new.description {
        p.node(&id, NodeWrite::Description(d.to_owned()));
    }
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

pub(super) fn import(file: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    let nodes = codebook_file::parse(file.as_bytes())?;
    let mut entropies = (0u64..).map(|n| nth(&ctx.entropy, n));
    // The groups around the current node, outermost first, with their children.
    let mut top: Vec<NodeId> = eff.roots.clone();
    let mut open: Vec<(GroupId, Vec<NodeId>)> = Vec::new();
    let close = |p: &mut Plan, open: &mut Vec<(GroupId, Vec<NodeId>)>, depth: usize| {
        while open.len() > depth
            && let Some((group, children)) = open.pop()
        {
            if !children.is_empty() {
                p.node(&NodeId::Group(group), NodeWrite::Children(children));
            }
        }
    };
    for node in nodes {
        close(p, &mut open, node.depth);
        let id = entropies
            .by_ref()
            .map(|e| new_id(node.kind, &e))
            .find(|id| !taken(ctx, id))
            .ok_or_else(|| CoreError::invalid_request("no new id is left"))?;
        let parent = open.last().map(|(group, _)| group.clone());
        match open.last_mut() {
            Some((_, siblings)) => siblings.push(id.clone()),
            None => top.push(id.clone()),
        }
        p.node(&id, NodeWrite::Made);
        p.noticed(ctx, &id, CodeChange::Added);
        p.node(&id, NodeWrite::Name(node.name));
        p.node(&id, NodeWrite::Parent(parent));
        if node.color.is_some() {
            p.node(&id, NodeWrite::Color(node.color));
        }
        if !node.description.is_empty() {
            p.node(&id, NodeWrite::Description(node.description));
        }
        p.created.push(id.to_string());
        if let NodeId::Group(group) = id {
            open.push((group, Vec::new()));
        }
    }
    close(p, &mut open, 0);
    // All these nodes get the same stamp, so only the lists give their order.
    if !p.created.is_empty() {
        p.book(BookWrite::RootChildren(top));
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

/// Whether a node of the codebook has this id already, also one that does not show.
fn taken(ctx: &Context, id: &NodeId) -> bool {
    let book = &ctx.effective.codebook;
    ctx.effective.nodes.contains_key(id)
        || (ctx.mine.codebooks.get(book)).is_some_and(|b| b.nodes.contains_key(id))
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

/// What to change of a node; `color` can be taken away with `Some(None)`.
pub(super) struct NodeChange<'a> {
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub color: Option<&'a Option<Color>>,
}

pub(super) fn edit(id: &NodeId, change: &NodeChange, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    live_node(ctx, id)?;
    let node = eff.node(id).ok_or_else(|| not_live(id))?;
    if let Some(n) = change.name {
        node_name(n)?;
        if n != node.name || node.placeholder {
            p.node(id, NodeWrite::Name(n.to_owned()));
            p.writes.extend(keep_name(ctx, id, &node.name));
        }
    }
    if let Some(d) = change.description {
        description(d)?;
        if d != node.description {
            p.node(id, NodeWrite::Description(d.to_owned()));
            // To describe a code for the first time says what it was taken for all along.
            if !d.is_empty() && !node.description.is_empty() {
                p.noticed(ctx, id, CodeChange::Described);
            }
        }
    }
    if let Some(c) = change.color
        && c != &node.own_color
    {
        p.node(id, NodeWrite::Color(c.clone()));
    }
    p.affected = usize::from(!p.writes.is_empty());
    Ok(())
}

/// When a code gets another name but the codes column lists it by the old one, the setup
/// has to say so.
fn keep_name(ctx: &Context, id: &NodeId, old: &str) -> Option<Write> {
    let (column, code) = (ctx.setup.codes.as_ref()?, id.as_code()?);
    let key = name_key(old);
    if column.names.keys().any(|name| name_key(name) == key)
        || !codes_column::lists(column, ctx.dataset, old)
    {
        return None;
    }
    let mut setup = ctx.setup.clone();
    setup
        .codes
        .as_mut()?
        .names
        .insert(old.to_owned(), code.clone());
    Some(Write::Setup(setup))
}

pub(super) fn move_to(
    id: &NodeId,
    parent: Option<&GroupId>,
    before: Option<&NodeId>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    live_node(ctx, id)?;
    live_group(ctx, parent)?;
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
        p.node(id, NodeWrite::Parent(parent.cloned()));
        let pinned = pin(eff, p, |n| &n.id == id, &[id]);
        if pinned && parent.is_some() {
            p.book(BookWrite::RootChildren(eff.roots.clone()));
        }
    }
    // Unlisted siblings are ordered by the stamp of their `parent` register, which
    // a new `parent` write changes: list the destination whenever `parent` changes.
    if parent_changes || order != eff.children(parent) {
        list(p, parent, order);
    }
    p.affected = usize::from(!p.writes.is_empty());
    Ok(())
}

/// Writes the order of what is in `container`, or at the top level.
fn list(p: &mut Plan, container: Option<&GroupId>, order: Vec<NodeId>) {
    match container {
        Some(g) => p.node(&NodeId::Group(g.clone()), NodeWrite::Children(order)),
        None => p.book(BookWrite::RootChildren(order)),
    }
}

/// Changing the parent links for which `changes` holds breaks the cycles they are part of, which
/// would bring back those cycles' cancelled links and move other nodes. Keeps these nodes at the
/// top level, where they are shown. Returns whether there are any; the order there has to be
/// written then. `but` are nodes the command puts somewhere itself.
fn pin(eff: &Effective, p: &mut Plan, changes: impl Fn(&Node) -> bool, but: &[&NodeId]) -> bool {
    let mut pinned = eff.cancelled_in_cycle_with(false, changes);
    pinned.retain(|id| !but.contains(&id));
    for id in &pinned {
        p.node(id, NodeWrite::Parent(None));
    }
    !pinned.is_empty()
}

/// Whether a node is in `group`, or in one that is merged into it: these show elsewhere once
/// `group` is merged or unmerged.
fn put_into<'a>(eff: &'a Effective, group: &'a NodeId) -> impl Fn(&Node) -> bool + 'a {
    move |node| {
        let parent = node.parent_value.clone().flatten().map(NodeId::Group);
        parent.is_some_and(|parent| eff.merge_chain(&parent).any(|id| id == group))
    }
}

pub(super) fn delete(id: &NodeId, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    live_node(ctx, id)?;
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
        p.node(target, NodeWrite::Deleted(true));
        p.noticed(ctx, target, CodeChange::Deleted);
    }
    Ok(())
}

pub(super) fn restore(id: &NodeId, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let mut deletions = ctx.effective.trash.iter();
    let deletion = deletions.find(|d| d.nodes.contains(id)).ok_or_else(|| {
        CoreError::invalid_request(format!("{id} is not deleted")).with("node", id)
    })?;
    for node in &deletion.nodes {
        p.node(node, NodeWrite::Deleted(false));
    }
    p.affected = deletion.nodes.len();
    Ok(())
}

pub(super) fn merge(from: &NodeId, into: &NodeId, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    live_node(ctx, from)?;
    live_node(ctx, into)?;
    if from == into || from.kind() != into.kind() {
        return Err(CoreError::invalid_request(
            "a code can only be merged into another code, and a group into another group",
        ));
    }
    p.node(from, NodeWrite::MergedInto(Some(into.clone())));
    p.noticed(ctx, from, CodeChange::Merged);
    if let (Some(from), Some(into)) = (from.as_group(), into.as_group()) {
        merge_groups(from, into, ctx.effective, p);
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
        p.node(&into_id, NodeWrite::Children(order));
    }
    let mut top_is_listed = false;
    if eff.beneath(&from_id).contains(&into_id) {
        let place = eff.node(&from_id).and_then(|n| n.displayed_parent.clone());
        p.node(&into_id, NodeWrite::Parent(place.clone()));
        // `from` stays in the list, so it finds its place again when it is unmerged.
        list_after(eff, p, place.as_ref(), &from_id, &into_id);
        top_is_listed = place.is_none();
    }
    let pinned = pin(eff, p, put_into(eff, &from_id), &[&from_id]);
    if pinned && !top_is_listed {
        p.book(BookWrite::RootChildren(eff.roots.clone()));
    }
}

/// Writes the order of what is in `container` with `new` right after `there`.
fn list_after(
    eff: &Effective,
    p: &mut Plan,
    container: Option<&GroupId>,
    there: &NodeId,
    new: &NodeId,
) {
    let mut order = eff.children(container).to_vec();
    let at = order.iter().position(|id| id == there);
    order.insert(at.map_or(order.len(), |at| at + 1), new.clone());
    list(p, container, order);
}

pub(super) fn unmerge(id: &NodeId, ctx: &Context, p: &mut Plan) -> Result<()> {
    unlocked(ctx, &ctx.effective.codebook)?;
    let eff = ctx.effective;
    if !eff.merged.contains_key(id) {
        return Err(CoreError::invalid_request(format!("{id} is not merged")).with("node", id));
    }
    p.node(id, NodeWrite::MergedInto(None));
    // Unmerging a node in a merge cycle would revive the cancelled merge.
    for other in eff.cancelled_in_cycle_with(true, |n| &n.id == id) {
        p.node(&other, NodeWrite::MergedInto(None));
    }
    let comes_back = put_into(eff, id);
    let mut from_here_up = eff.node(id).into_iter().chain(eff.ancestors(id));
    let mut top_is_listed = false;
    if from_here_up.any(&comes_back) {
        // Where the group was has meanwhile been moved into what comes back to it: it goes
        // beside the group it was merged into.
        let into = eff.followed(id);
        let place = eff.node(into).and_then(|n| n.displayed_parent.clone());
        p.node(id, NodeWrite::Parent(place.clone()));
        list_after(eff, p, place.as_ref(), into, id);
        top_is_listed = place.is_none();
    }
    let pinned = pin(eff, p, comes_back, &[id]);
    if pinned && !top_is_listed {
        p.book(BookWrite::RootChildren(eff.roots.clone()));
    }
    p.affected = 1;
    Ok(())
}

fn live_group(ctx: &Context, group: Option<&GroupId>) -> Result<()> {
    match group {
        Some(g) if !ctx.effective.is_live_group(g) => Err(not_live(g)),
        _ => Ok(()),
    }
}

fn node_name(name: &str) -> Result<()> {
    check_text("A name", name, 1, MAX_NODE_NAME, false)
}

fn description(text: &str) -> Result<()> {
    check_text("A description", text, 0, MAX_TEXT, true)
}
