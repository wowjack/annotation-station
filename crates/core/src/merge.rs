//! The effective state: what a set of coder documents means (FORMATS §5). Rebuilt from
//! scratch whenever anything changes (`crates/core/ARCHITECTURE.md` §8).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::format::coder::{CodeSet, CoderDoc};
use crate::format::project::ProjectView;
use crate::ids::{CodeId, CoderId, GroupId, NodeId, UnitId, ViewId};
use crate::model::{Color, Reg};
use crate::view::ViewDef;

/// Name of a node nobody named (FORMATS §4.3).
pub const UNNAMED: &str = "(unnamed)";
/// Name of a code that is used but defined in no available file (FORMATS §5.4 rule 1).
pub const UNKNOWN_CODE: &str = "(unknown code)";

/// Everything the documents say, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effective {
    pub coders: BTreeMap<CoderId, CoderState>,
    /// Every node, including deleted, merged-away and placeholder ones.
    pub nodes: BTreeMap<NodeId, Node>,
    /// Displayed top-level nodes, in order.
    pub roots: Vec<NodeId>,
    /// `resolve` of every code: `None` if the code is deleted.
    pub resolved: BTreeMap<CodeId, Option<CodeId>>,
    /// Restorable deletions, newest first.
    pub trash: Vec<DeletionEvent>,
    /// Accepted merge links (rule 6).
    pub merged: BTreeMap<CodeId, CodeId>,
    pub views: BTreeMap<ViewId, ViewEntry>,
    /// Non-empty resolved consensus sets.
    pub consensus: BTreeMap<UnitId, ConsensusEntry>,
    pub flags: Vec<StateFlag>,
}

/// One coder's personal layer, resolved (FORMATS §5.5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoderState {
    pub name: String,
    /// Units this coder has coded: their non-empty resolved code sets.
    pub codes: BTreeMap<UnitId, BTreeSet<CodeId>>,
    /// Non-empty notes.
    pub notes: BTreeMap<UnitId, String>,
    /// Units this coder flagged for discussion.
    pub discuss: BTreeSet<UnitId>,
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
    pub deletion: Option<(u64, CoderId)>,
    /// The accepted merge link (rule 6).
    pub merged_into: Option<CodeId>,
    /// Not deleted, and a group or a code without a merge link (rule 7).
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
    pub merged_value: Option<Option<CodeId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewEntry {
    pub def: ViewDef,
    /// Who saved this definition, and when; `None` if it is the one in `project.json`.
    pub by: Option<(CoderId, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsensusEntry {
    pub codes: BTreeSet<CodeId>,
    pub by: CoderId,
    pub t: u64,
}

/// Nodes deleted by one action: the same `(stamp, coder)` on their `deleted` registers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct DeletionEvent {
    pub stamp: u64,
    pub coder: CoderId,
    pub nodes: Vec<NodeId>,
    /// The nodes of the event whose parent is not in it, which label the event.
    pub top: Vec<NodeId>,
}

/// Something someone may want to tidy up (`crates/core/ARCHITECTURE.md` §8).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum StateFlag {
    /// The node's move was cancelled to break a cycle; it shows at top level.
    ParentCycle { node: NodeId },
    /// The code's merge was cancelled to break a cycle.
    MergeCycle { code: CodeId },
    /// The node's parent is defined in no available file; it shows at top level.
    MissingParent { node: NodeId },
    /// The code is used but defined in no available file.
    UnknownCode { code: CodeId },
    /// Live nodes with the same name.
    DuplicateName { name: String, nodes: Vec<NodeId> },
    /// A coder's file holds stamps this far ahead of this machine's clock.
    ClockAhead { coder: CoderId, by_ms: u64 },
}

/// A winning register: its stamp, author and value.
struct Win<'a, T> {
    t: u64,
    coder: &'a CoderId,
    v: &'a T,
}

/// Keeps the register with the highest `(t, coder id)`. Documents have distinct coders,
/// so the value never has to break a tie (FORMATS §5.3).
fn take<'a, T>(slot: &mut Option<Win<'a, T>>, reg: Option<&'a Reg<T>>, coder: &'a CoderId) {
    if let Some(r) = reg
        && slot.as_ref().is_none_or(|w| (r.t, coder) > (w.t, w.coder))
    {
        *slot = Some(Win {
            t: r.t,
            coder,
            v: &r.v,
        });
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

impl Effective {
    /// The effective state of a project's own views and documents with distinct coders
    /// (join several documents of one coder first). Independent of the order of `docs`.
    pub fn build(project_views: &[ProjectView], docs: &[&CoderDoc]) -> Self {
        let mut wins: BTreeMap<NodeId, NodeWins> = BTreeMap::new();
        let mut root_children: Option<Win<Vec<NodeId>>> = None;
        let mut views: BTreeMap<&ViewId, Option<Win<Option<ViewDef>>>> = BTreeMap::new();
        let mut consensus: BTreeMap<&UnitId, Option<Win<CodeSet>>> = BTreeMap::new();
        for doc in docs {
            let c = &doc.coder;
            for (id, regs) in &doc.codebook {
                if regs.is_empty() {
                    continue;
                }
                let w = wins.entry(id.clone()).or_default();
                take(&mut w.name, regs.name.as_ref(), c);
                take(&mut w.description, regs.description.as_ref(), c);
                take(&mut w.color, regs.color.as_ref(), c);
                take(&mut w.parent, regs.parent.as_ref(), c);
                take(&mut w.deleted, regs.deleted.as_ref(), c);
                take(&mut w.merged_into, regs.merged_into.as_ref(), c);
                take(&mut w.children, regs.children.as_ref(), c);
            }
            take(&mut root_children, doc.root_children.as_ref(), c);
            for (id, reg) in &doc.views {
                take(views.entry(id).or_default(), Some(reg), c);
            }
            for (id, reg) in &doc.consensus {
                take(consensus.entry(id).or_default(), Some(reg), c);
            }
        }

        let mut flags = Vec::new();

        // Rule 1: placeholders for codes used but defined nowhere.
        let mut used: BTreeSet<&CodeId> = BTreeSet::new();
        for doc in docs {
            for regs in doc.units.values() {
                if let Some(codes) = &regs.codes {
                    used.extend(codes.v.0.iter());
                }
            }
        }
        for w in consensus.values().flatten() {
            used.extend(w.v.0.iter());
        }

        // Rules 2, 5: names, descriptions, colors, deletion.
        let mut nodes: BTreeMap<NodeId, Node> = BTreeMap::new();
        for (id, w) in &wins {
            let deleted = w.deleted.as_ref().is_some_and(|d| *d.v);
            nodes.insert(
                id.clone(),
                Node {
                    id: id.clone(),
                    name: w
                        .name
                        .as_ref()
                        .map_or_else(|| UNNAMED.to_owned(), |n| n.v.clone()),
                    description: w
                        .description
                        .as_ref()
                        .map(|d| d.v.clone())
                        .unwrap_or_default(),
                    own_color: w.color.as_ref().and_then(|c| c.v.clone()),
                    color: None,
                    deleted,
                    deletion: w
                        .deleted
                        .as_ref()
                        .filter(|_| deleted)
                        .map(|d| (d.t, d.coder.clone())),
                    merged_into: None,
                    live: false,
                    placeholder: false,
                    parent: None,
                    displayed_parent: None,
                    children: Vec::new(),
                    parent_stamp: w.parent.as_ref().map_or(0, |p| p.t),
                    parent_value: w.parent.as_ref().map(|p| p.v.clone()),
                    merged_value: w.merged_into.as_ref().map(|m| m.v.clone()),
                },
            );
        }
        for code in used {
            let id = NodeId::Code(code.clone());
            if !nodes.contains_key(&id) {
                flags.push(StateFlag::UnknownCode { code: code.clone() });
                nodes.insert(
                    id.clone(),
                    Node {
                        id,
                        name: UNKNOWN_CODE.to_owned(),
                        description: String::new(),
                        own_color: None,
                        color: None,
                        deleted: false,
                        deletion: None,
                        merged_into: None,
                        live: false,
                        placeholder: true,
                        parent: None,
                        displayed_parent: None,
                        children: Vec::new(),
                        parent_stamp: 0,
                        parent_value: None,
                        merged_value: None,
                    },
                );
            }
        }
        let is_group = |g: &GroupId| nodes.contains_key(&NodeId::Group(g.clone()));
        let is_code = |c: &CodeId| nodes.contains_key(&NodeId::Code(c.clone()));
        let deleted = |id: &NodeId| nodes.get(id).is_some_and(|n| n.deleted);

        // Rule 3: parent links. Only groups can be parents, so only groups form cycles.
        let mut parent_links: BTreeMap<NodeId, GroupId> = BTreeMap::new();
        let mut group_links: BTreeMap<GroupId, GroupId> = BTreeMap::new();
        for (id, w) in &wins {
            if let Some(Win { v: Some(g), .. }) = &w.parent {
                if !is_group(g) {
                    flags.push(StateFlag::MissingParent { node: id.clone() });
                } else if id.as_group() != Some(g) {
                    parent_links.insert(id.clone(), g.clone());
                    if let NodeId::Group(child) = id {
                        group_links.insert(child.clone(), g.clone());
                    }
                }
            }
        }
        // Rule 4: in every cycle the newest link is cancelled.
        // A link's rank is `(t, coder id, node id)` of the register that made it.
        for g in cycle_breakers(&group_links, |g| {
            let w = wins
                .get(&NodeId::Group(g.clone()))
                .and_then(|w| w.parent.as_ref());
            (w.map(|p| (p.t, p.coder.clone())), g.clone())
        }) {
            let id = NodeId::Group(g);
            parent_links.remove(&id);
            flags.push(StateFlag::ParentCycle { node: id });
        }

        // Rule 6: merge links between existing, non-deleted, distinct codes.
        let mut merge_links: BTreeMap<CodeId, CodeId> = BTreeMap::new();
        for (id, w) in &wins {
            if let (NodeId::Code(a), Some(Win { v: Some(b), .. })) = (id, &w.merged_into)
                && a != b
                && is_code(b)
                && !deleted(id)
                && !deleted(&NodeId::Code(b.clone()))
            {
                merge_links.insert(a.clone(), b.clone());
            }
        }
        for a in cycle_breakers(&merge_links, |a| {
            let w = wins
                .get(&NodeId::Code(a.clone()))
                .and_then(|w| w.merged_into.as_ref());
            (w.map(|m| (m.t, m.coder.clone())), a.clone())
        }) {
            merge_links.remove(&a);
            flags.push(StateFlag::MergeCycle { code: a });
        }

        // resolve: nothing for a deleted code, otherwise the end of its merge chain.
        let mut resolved: BTreeMap<CodeId, Option<CodeId>> = BTreeMap::new();
        for id in nodes.keys() {
            let NodeId::Code(start) = id else { continue };
            if resolved.contains_key(start) {
                continue;
            }
            let mut path = vec![start.clone()];
            let mut end = start.clone();
            let result = loop {
                if let Some(known) = resolved.get(&end) {
                    break known.clone();
                }
                if deleted(&NodeId::Code(end.clone())) {
                    break None;
                }
                match merge_links.get(&end) {
                    Some(next) if path.len() <= merge_links.len() => {
                        end = next.clone();
                        path.push(end.clone());
                    }
                    _ => break Some(end.clone()),
                }
            };
            for code in path {
                resolved.entry(code).or_insert_with(|| result.clone());
            }
        }

        // Rules 7–8: liveness and displayed parents.
        for (id, node) in nodes.iter_mut() {
            node.parent = parent_links.get(id).cloned();
            if let NodeId::Code(c) = id {
                node.merged_into = merge_links.get(c).cloned();
            }
            node.live =
                !node.deleted && (matches!(id, NodeId::Group(_)) || node.merged_into.is_none());
        }
        let parent_of = |g: &GroupId| parent_links.get(&NodeId::Group(g.clone()));
        let group_deleted = |g: &GroupId| {
            nodes
                .get(&NodeId::Group(g.clone()))
                .is_some_and(|n| n.deleted)
        };
        let mut displayed: BTreeMap<NodeId, Option<GroupId>> = BTreeMap::new();
        for (id, node) in &nodes {
            if !node.live {
                continue;
            }
            let mut at = node.parent.clone();
            let mut steps = 0;
            while let Some(g) = at.clone() {
                if !group_deleted(&g) || steps > nodes.len() {
                    break;
                }
                at = parent_of(&g).cloned();
                steps += 1;
            }
            displayed.insert(id.clone(), at);
        }

        // Rule 9: sibling order.
        let mut members: BTreeMap<Option<GroupId>, Vec<NodeId>> = BTreeMap::new();
        for (id, parent) in &displayed {
            members.entry(parent.clone()).or_default().push(id.clone());
        }
        let mut ordered: BTreeMap<Option<GroupId>, Vec<NodeId>> = BTreeMap::new();
        for (container, mut children) in members {
            let listed: Option<&Vec<NodeId>> = match &container {
                None => root_children.as_ref().map(|w| w.v),
                Some(g) => wins
                    .get(&NodeId::Group(g.clone()))
                    .and_then(|w| w.children.as_ref())
                    .map(|w| w.v),
            };
            let set: BTreeSet<NodeId> = children.iter().cloned().collect();
            let mut out: Vec<NodeId> = Vec::with_capacity(children.len());
            let mut placed: BTreeSet<NodeId> = BTreeSet::new();
            for id in listed.into_iter().flatten() {
                if set.contains(id) && placed.insert(id.clone()) {
                    out.push(id.clone());
                }
            }
            children.retain(|id| !placed.contains(id));
            children.sort_by_key(|id| (nodes.get(id).map_or(0, |n| n.parent_stamp), id.clone()));
            out.extend(children);
            ordered.insert(container, out);
        }
        let roots = ordered.remove(&None).unwrap_or_default();
        for (id, parent) in &displayed {
            if let Some(node) = nodes.get_mut(id) {
                node.displayed_parent = parent.clone();
                if let NodeId::Group(g) = id {
                    node.children = ordered.remove(&Some(g.clone())).unwrap_or_default();
                }
            }
        }

        // Rule 10: colors, from the top down.
        let mut stack: Vec<(NodeId, Option<Color>)> =
            roots.iter().rev().map(|id| (id.clone(), None)).collect();
        while let Some((id, inherited)) = stack.pop() {
            if let Some(node) = nodes.get_mut(&id) {
                let color = node.own_color.clone().or(inherited);
                node.color = color.clone();
                for child in node.children.iter().rev() {
                    stack.push((child.clone(), color.clone()));
                }
            }
        }

        // FORMATS §5.5: codings, notes and flags of every coder, resolved.
        let resolve_set = |set: &CodeSet| -> BTreeSet<CodeId> {
            set.0
                .iter()
                .filter_map(|c| resolved.get(c).cloned().flatten())
                .collect()
        };
        let mut coders = BTreeMap::new();
        for doc in docs {
            let mut state = CoderState {
                name: doc.name.v.clone(),
                ..CoderState::default()
            };
            for (unit, regs) in &doc.units {
                if let Some(codes) = &regs.codes {
                    let set = resolve_set(&codes.v);
                    if !set.is_empty() {
                        state.codes.insert(unit.clone(), set);
                    }
                }
                if let Some(note) = regs.note.as_ref().filter(|n| !n.v.is_empty()) {
                    state.notes.insert(unit.clone(), note.v.clone());
                }
                if regs.discuss.as_ref().is_some_and(|d| d.v) {
                    state.discuss.insert(unit.clone());
                }
            }
            coders.insert(doc.coder.clone(), state);
        }
        let consensus = consensus
            .into_iter()
            .filter_map(|(unit, w)| {
                let w = w?;
                let codes = resolve_set(w.v);
                (!codes.is_empty()).then(|| {
                    (
                        unit.clone(),
                        ConsensusEntry {
                            codes,
                            by: w.coder.clone(),
                            t: w.t,
                        },
                    )
                })
            })
            .collect();
        // What any coder wrote about a view counts over the project's own definition.
        let mut effective_views: BTreeMap<ViewId, ViewEntry> = project_views
            .iter()
            .filter(|v| !views.contains_key(&v.id))
            .map(|v| {
                let entry = ViewEntry {
                    def: v.view.clone(),
                    by: None,
                };
                (v.id.clone(), entry)
            })
            .collect();
        effective_views.extend(views.into_iter().filter_map(|(id, w)| {
            let w = w?;
            let entry = ViewEntry {
                def: w.v.clone()?,
                by: Some((w.coder.clone(), w.t)),
            };
            Some((id.clone(), entry))
        }));

        // The trash: deleted nodes grouped by the stamp and author of their deletion.
        let mut events: BTreeMap<(u64, CoderId), Vec<NodeId>> = BTreeMap::new();
        for (id, node) in &nodes {
            if let Some(key) = &node.deletion {
                events.entry(key.clone()).or_default().push(id.clone());
            }
        }
        let trash = events
            .into_iter()
            .rev()
            .map(|((stamp, coder), ids)| {
                let set: BTreeSet<&NodeId> = ids.iter().collect();
                let top = ids
                    .iter()
                    .filter(|id| {
                        nodes
                            .get(*id)
                            .and_then(|n| n.parent.clone())
                            .is_none_or(|p| !set.contains(&NodeId::Group(p)))
                    })
                    .cloned()
                    .collect();
                DeletionEvent {
                    stamp,
                    coder,
                    nodes: ids,
                    top,
                }
            })
            .collect();

        let mut by_name: BTreeMap<&str, Vec<NodeId>> = BTreeMap::new();
        for (id, node) in &nodes {
            if node.live {
                by_name
                    .entry(node.name.as_str())
                    .or_default()
                    .push(id.clone());
            }
        }
        for (name, ids) in by_name {
            if ids.len() > 1 {
                flags.push(StateFlag::DuplicateName {
                    name: name.to_owned(),
                    nodes: ids,
                });
            }
        }
        flags.sort();

        Effective {
            coders,
            nodes,
            roots,
            resolved,
            trash,
            merged: merge_links,
            views: effective_views,
            consensus,
            flags,
        }
    }

    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    pub fn is_live(&self, id: &NodeId) -> bool {
        self.nodes.get(id).is_some_and(|n| n.live)
    }

    pub fn is_live_code(&self, code: &CodeId) -> bool {
        self.is_live(&NodeId::Code(code.clone()))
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

    /// Nodes whose link was cancelled to break a cycle that also runs through `id`'s
    /// link (rule 4 for parents, rule 6 for merges). Changing `id`'s link breaks that
    /// cycle and would bring the cancelled link back into effect.
    pub fn cancelled_in_cycle_with(&self, id: &NodeId, merge: bool) -> Vec<NodeId> {
        let link = |n: &NodeId| -> Option<NodeId> {
            let node = self.nodes.get(n)?;
            if merge {
                node.merged_value.clone().flatten().map(NodeId::Code)
            } else {
                node.parent_value.clone().flatten().map(NodeId::Group)
            }
        };
        self.flags
            .iter()
            .filter_map(|f| match f {
                StateFlag::ParentCycle { node } if !merge => Some(node.clone()),
                StateFlag::MergeCycle { code } if merge => Some(NodeId::Code(code.clone())),
                _ => None,
            })
            .filter(|flagged| flagged != id)
            .filter(|flagged| {
                let mut at = link(flagged);
                for _ in 0..self.nodes.len() {
                    match at {
                        Some(n) if &n == id => return true,
                        Some(n) if &n == flagged => return false,
                        Some(n) => at = link(&n),
                        None => return false,
                    }
                }
                false
            })
            .collect()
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
