//! Several codebooks in one project (SPEC §5.7, FORMATS §5.9): moving codings from one
//! codebook to another, what changed between two codebooks, and merging two into a new one.
//! A code is the same code in every codebook that has its id: copies keep the ids.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::format::coder::{Part, Said};
use crate::ids::{CodeId, CodebookId, GroupId, NodeId};
use crate::merge::{Book, Effective, Won};
use crate::model::{Color, Reg};

/// What becomes of codes written with one codebook in another.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Translated {
    /// The codes it has, as the first codebook showed them. In the second one they can be merged
    /// into others.
    pub codes: BTreeSet<CodeId>,
    /// Codes shown with the first codebook that the second does not have (deleted there, or
    /// never added).
    pub dropped: BTreeSet<CodeId>,
}

/// Codes as stored with `from`, in `to`. A code counts as what it is shown as in `from` (codes
/// deleted there count for nothing, merged ones as their target), and then as that code
/// resolves in `to`.
pub fn translate<'a>(
    stored: impl IntoIterator<Item = &'a CodeId>,
    from: &Effective,
    to: &Effective,
) -> Translated {
    let mut out = Translated::default();
    for code in stored {
        let Some(shown) = from.resolve(code) else {
            continue;
        };
        let is_there = to.resolve(shown).is_some_and(|c| to.has_code(c));
        let codes = if is_there {
            &mut out.codes
        } else {
            &mut out.dropped
        };
        codes.insert(shown.clone());
    }
    out
}

/// One codebook's ancestors and itself, following `from`.
fn lineage(books: &BTreeMap<CodebookId, Book>, id: &CodebookId) -> BTreeSet<CodebookId> {
    let mut out = BTreeSet::new();
    let mut stack = vec![id.clone()];
    while let Some(next) = stack.pop() {
        if out.insert(next.clone())
            && let Some(book) = books.get(&next)
        {
            stack.extend(book.from.iter().cloned());
        }
    }
    out
}

/// When the histories of two codebooks went apart: the earliest time a codebook was made
/// that is in the history of one of them but not of the other (FORMATS §5.10). Registers
/// written later are changes one side made since then.
pub fn parted(books: &BTreeMap<CodebookId, Book>, a: &CodebookId, b: &CodebookId) -> u64 {
    let (x, y) = (lineage(books, a), lineage(books, b));
    x.symmetric_difference(&y)
        .map(|id| books.get(id).map_or(0, Book::made_at))
        .min()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------------------
// Comparing two codebooks

/// What happened to one node between an older and a newer codebook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Change {
    Added {
        node: NodeId,
        name: String,
    },
    Deleted {
        node: NodeId,
        name: String,
    },
    /// A node that is merged into another in the newer codebook.
    Merged {
        node: NodeId,
        name: String,
        into: String,
    },
    /// A merged node that is one of its own again.
    Unmerged {
        node: NodeId,
        name: String,
    },
    Renamed {
        node: NodeId,
        from: String,
        to: String,
    },
    Described {
        node: NodeId,
        name: String,
        from: String,
        to: String,
    },
    Recolored {
        node: NodeId,
        name: String,
        #[cfg_attr(feature = "typegen", ts(type = "string | null"))]
        from: Option<Color>,
        #[cfg_attr(feature = "typegen", ts(type = "string | null"))]
        to: Option<Color>,
    },
    /// Now in another group (`null`: at the top level).
    Moved {
        node: NodeId,
        name: String,
        from: Option<String>,
        to: Option<String>,
    },
}

/// Whether a node is in the codebook: live, or merged into another.
fn present(eff: &Effective, id: &NodeId) -> bool {
    eff.node(id).is_some_and(|n| !n.deleted && !n.placeholder)
}

fn group_name(eff: &Effective, g: &Option<GroupId>) -> Option<String> {
    g.as_ref().map(|g| {
        eff.node(&NodeId::Group(g.clone()))
            .map_or_else(String::new, |n| n.name.clone())
    })
}

fn name_of(eff: &Effective, id: &NodeId) -> String {
    eff.node(id).map_or_else(String::new, |n| n.name.clone())
}

/// What changed from codebook `old` to codebook `new`, node by node, in the order the newer
/// codebook shows them, then the nodes that are gone.
pub fn compare(old: &Effective, new: &Effective) -> Vec<Change> {
    let mut order: Vec<NodeId> = new.displayed();
    let shown: BTreeSet<NodeId> = order.iter().cloned().collect();
    order.extend(new.nodes.keys().filter(|id| !shown.contains(*id)).cloned());
    let listed: BTreeSet<NodeId> = order.iter().cloned().collect();
    order.extend(
        old.displayed()
            .into_iter()
            .filter(|id| !listed.contains(id)),
    );
    order.extend(old.nodes.keys().filter(|id| !listed.contains(*id)).cloned());
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for id in order.into_iter().filter(|id| seen.insert(id.clone())) {
        let (was, is) = (present(old, &id), present(new, &id));
        let (Some(a), Some(b)) = (old.node(&id), new.node(&id)) else {
            if is && let Some(b) = new.node(&id) {
                out.push(Change::Added {
                    node: id,
                    name: b.name.clone(),
                });
            } else if was && let Some(a) = old.node(&id) {
                out.push(Change::Deleted {
                    node: id,
                    name: a.name.clone(),
                });
            }
            continue;
        };
        match (was, is) {
            (false, true) => out.push(Change::Added {
                node: id,
                name: b.name.clone(),
            }),
            (true, false) => out.push(Change::Deleted {
                node: id,
                name: a.name.clone(),
            }),
            (false, false) => {}
            (true, true) => {
                let name = b.name.clone();
                match (&a.merged_into, &b.merged_into) {
                    (None, Some(into)) => out.push(Change::Merged {
                        node: id.clone(),
                        name: name.clone(),
                        into: name_of(new, into),
                    }),
                    (Some(_), None) => out.push(Change::Unmerged {
                        node: id.clone(),
                        name: name.clone(),
                    }),
                    (Some(x), Some(y)) if x != y => out.push(Change::Merged {
                        node: id.clone(),
                        name: name.clone(),
                        into: name_of(new, y),
                    }),
                    _ => {}
                }
                if a.name != b.name {
                    out.push(Change::Renamed {
                        node: id.clone(),
                        from: a.name.clone(),
                        to: b.name.clone(),
                    });
                }
                if a.description != b.description {
                    out.push(Change::Described {
                        node: id.clone(),
                        name: name.clone(),
                        from: a.description.clone(),
                        to: b.description.clone(),
                    });
                }
                if a.own_color != b.own_color {
                    out.push(Change::Recolored {
                        node: id.clone(),
                        name: name.clone(),
                        from: a.own_color.clone(),
                        to: b.own_color.clone(),
                    });
                }
                // A node that only shows elsewhere because its group was merged, unmerged or
                // deleted is where it was.
                let (was_in, is_in) = (&a.displayed_parent, &b.displayed_parent);
                if (a.live && b.live) && was_in != is_in && a.parent_value != b.parent_value {
                    out.push(Change::Moved {
                        node: id,
                        name,
                        from: group_name(old, was_in),
                        to: group_name(new, is_in),
                    });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// Merging two codebooks

/// Where both codebooks changed one part of a node, each in its own way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Conflict {
    pub node: NodeId,
    pub part: Part,
    /// The node's name in each codebook ("" where it has none).
    pub name_a: String,
    pub name_b: String,
    /// The part in each codebook, in words.
    pub a: String,
    pub b: String,
}

/// Which side a conflict takes, or for names and descriptions, a text of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Take {
    A,
    B,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeChoice {
    pub node: NodeId,
    pub part: Part,
    pub take: Take,
    /// With `take: "text"`: the name or description to write.
    #[cfg_attr(feature = "typegen", ts(optional))]
    pub text: Option<String>,
}

/// The merged codebook, or what is still to be chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Merged {
    /// Registers of every node of the result, with the stamps they had.
    pub nodes: BTreeMap<NodeId, NodeSays>,
    pub root_order: Option<Reg<Vec<NodeId>>>,
    /// Texts chosen for conflicts, to be written with the merge's own stamp.
    pub texts: Vec<(NodeId, Said)>,
    /// Conflicts nobody chose for yet.
    pub conflicts: Vec<Conflict>,
    /// Nodes taken from only one side: added there, or deleted on the other.
    pub only_a: usize,
    pub only_b: usize,
    /// Parts taken from one side because only it changed them.
    pub changed_a: usize,
    pub changed_b: usize,
}

/// What a codebook says about a node.
pub type NodeSays = BTreeMap<Part, Won<Said>>;

/// What a copy of a node that is not deleted says: that somebody restored it is only worth keeping
/// if nothing else is known, or the copy would not have the node.
pub(crate) fn copied(says: &NodeSays) -> NodeSays {
    let mut out = says.clone();
    if out.len() > 1 {
        out.remove(&Part::Deleted);
    }
    out
}

/// One part of a node in one codebook, and its stamp (0 if nobody wrote it).
fn part_of(says: &NodeSays, part: Part) -> (Option<Said>, u64) {
    match says.get(&part) {
        Some(won) => (Some(won.v.clone()), won.t),
        None => (Said::unsaid(part), 0),
    }
}

const PARTS: [Part; 5] = [
    Part::Name,
    Part::Description,
    Part::Color,
    Part::Parent,
    Part::MergedInto,
];

/// A part in words, for choosing between two.
fn words(eff: &Effective, says: &NodeSays, part: Part) -> String {
    match part_of(says, part).0 {
        Some(Said::Name(text) | Said::Description(text)) => text,
        Some(Said::Color(Some(color))) => color.to_string(),
        Some(Said::Color(None)) => "inherited".to_owned(),
        Some(Said::Parent(Some(group))) => {
            format!(
                "in \"{}\"",
                group_name(eff, &Some(group)).unwrap_or_default()
            )
        }
        Some(Said::Parent(None)) => "at the top level".to_owned(),
        Some(Said::MergedInto(Some(into))) => format!("merged into \"{}\"", name_of(eff, &into)),
        Some(Said::MergedInto(None)) => "not merged".to_owned(),
        _ => "deleted".to_owned(),
    }
}

/// What a node of a codebook would have to say to show where it does, for a link that does not count
/// or goes to a deleted node (FORMATS §5.4); `None` for any other.
fn shown_instead(eff: &Effective, id: &NodeId, part: Part) -> Option<Said> {
    let node = eff.node(id)?;
    match part {
        Part::Parent => {
            let written = NodeId::Group(node.parent_value.clone().flatten()?);
            let counts = eff.followed(&written).as_group() == node.parent.as_ref();
            if counts && present(eff, &written) {
                return None;
            }
            let around = eff.ancestors(id).find(|group| !group.deleted);
            let group = around.and_then(|group| group.id.as_group());
            Some(Said::Parent(group.cloned()))
        }
        Part::MergedInto => {
            node.merged_value.as_ref()?.as_ref()?;
            (node.merged_into.is_none()).then_some(Said::MergedInto(None))
        }
        _ => None,
    }
}

/// Every link of a node that [`shown_instead`] says something else for.
pub fn loose_ends(eff: &Effective, id: &NodeId) -> impl Iterator<Item = Said> {
    let links = [Part::Parent, Part::MergedInto];
    links
        .into_iter()
        .filter_map(move |part| shown_instead(eff, id, part))
}

/// Whether a node is in a codebook's registers and not deleted.
fn kept(says: Option<&NodeSays>) -> bool {
    says.is_some_and(|says| part_of(says, Part::Deleted).0 != Some(Said::Deleted(true)))
}

/// Whether any part of a node, or its being deleted or restored, was written after `since`.
fn changed(says: &NodeSays, since: u64) -> bool {
    let mut parts = PARTS.iter().chain([&Part::Deleted]);
    parts.any(|part| part_of(says, *part).1 > since)
}

/// Whether the side with registers `gone` (`None`: it never had the node) took away a node
/// the other side has as `there`, after the histories parted. A side that never had it
/// removed it if the node was made before that: it was deleted before that side was copied.
fn removed(gone: Option<&NodeSays>, there: &NodeSays, since: u64) -> bool {
    match gone {
        Some(says) => !kept(Some(says)) && part_of(says, Part::Deleted).1 > since,
        None => there.get(&Part::Made).is_some_and(|made| made.t <= since),
    }
}

/// An order of children: the side that changed it since the histories parted, else `a`'s.
fn later_order<T: Clone>(a: Option<&T>, b: Option<&T>, t: fn(&T) -> u64, since: u64) -> Option<T> {
    match (a, b) {
        (Some(p), Some(q)) if t(q) > since && t(p) <= since => Some(q.clone()),
        (a, b) => a.or(b).cloned(),
    }
}

/// Where a merge puts what was in a group that it leaves out: in the nearest group around it that is
/// `present`, as the side says that moved each of them last.
fn around(
    sides: [&Effective; 2],
    left_out: &GroupId,
    present: &BTreeSet<NodeId>,
) -> Option<GroupId> {
    let mut seen = BTreeSet::new();
    let mut at = left_out.clone();
    while seen.insert(at.clone()) {
        let id = NodeId::Group(at);
        let nodes = sides.iter().filter_map(|eff| eff.node(&id));
        let moved_last = nodes.max_by_key(|node| (node.parent_stamp, &node.parent))?;
        at = moved_last.parent.clone()?;
        if present.contains(&NodeId::Group(at.clone())) {
            return Some(at);
        }
    }
    None
}

/// Checks that two codebooks can be merged. Returns when their histories went apart.
pub fn can_be_merged(eff: &Effective, a: &CodebookId, b: &CodebookId) -> Result<u64> {
    eff.kept_book(a)?;
    eff.kept_book(b)?;
    if a == b {
        return Err(CoreError::invalid_request(
            "a codebook cannot be merged with itself",
        ));
    }
    Ok(parted(&eff.books, a, b))
}

/// Merges codebooks `a` and `b`, whose histories went apart at `since` (see [`parted`]).
/// A part that only one side changed after that is taken from it; where both changed it
/// differently, `choices` decides, and without a choice it is a conflict. A node one side
/// deleted is left out, unless the other changed it too: then that is a conflict.
pub fn merge(a: &Effective, b: &Effective, since: u64, choices: &[MergeChoice]) -> Result<Merged> {
    let mut chosen: BTreeMap<(&NodeId, Part), (Take, &str)> = BTreeMap::new();
    for choice in choices {
        let text = choice.text.as_deref().unwrap_or_default();
        if (choice.take == Take::Text) != choice.text.is_some() {
            return Err(CoreError::invalid_request(
                "a choice has a text exactly when it takes a text",
            ));
        }
        let about = (&choice.node, choice.part);
        if chosen.insert(about, (choice.take, text)).is_some() {
            let why = format!("something about {} is chosen twice", choice.node);
            return Err(CoreError::invalid_request(why).with("node", &choice.node));
        }
        if choice.take == Take::Text {
            match choice.part {
                Part::Name => {
                    crate::model::check_text("A name", text, 1, crate::model::MAX_NODE_NAME, false)?
                }
                Part::Description => crate::model::check_text(
                    "A description",
                    text,
                    0,
                    crate::model::MAX_TEXT,
                    true,
                )?,
                _ => {
                    return Err(CoreError::invalid_request(
                        "only a name or a description can be written in",
                    ));
                }
            }
        }
    }
    let mut out = Merged::default();
    let ids: BTreeSet<&NodeId> = a.regs.keys().chain(b.regs.keys()).collect();
    for id in ids {
        let (x, y) = (a.regs.get(id), b.regs.get(id));
        let conflict = |part: Part, out: &mut Merged| {
            let say = |eff: &Effective, r: Option<&NodeSays>| match r {
                Some(r) if kept(Some(r)) && part == Part::Deleted => "kept, and changed".to_owned(),
                Some(r) if kept(Some(r)) => words(eff, r, part),
                _ => "deleted".to_owned(),
            };
            out.conflicts.push(Conflict {
                node: id.clone(),
                part,
                name_a: name_of(a, id),
                name_b: name_of(b, id),
                a: say(a, x),
                b: say(b, y),
            });
        };
        match (kept(x), kept(y)) {
            (false, false) => continue,
            (true, true) => {}
            (in_a, _) => {
                let (regs, gone) = match (in_a, x, y) {
                    (true, Some(x), y) => (x, y),
                    (false, x, Some(y)) => (y, x),
                    _ => continue,
                };
                if removed(gone, regs, since) {
                    let keep = if changed(regs, since) {
                        match chosen.remove(&(id, Part::Deleted)) {
                            Some((Take::A, _)) => in_a,
                            Some((Take::B, _)) => !in_a,
                            _ => {
                                conflict(Part::Deleted, &mut out);
                                false
                            }
                        }
                    } else {
                        false
                    };
                    if !keep {
                        continue;
                    }
                }
                let mut regs = copied(regs);
                for said in loose_ends(if in_a { a } else { b }, id) {
                    if let Some(won) = regs.get_mut(&said.part()) {
                        won.v = said;
                    }
                }
                out.nodes.insert(id.clone(), regs);
                if in_a {
                    out.only_a += 1;
                } else {
                    out.only_b += 1;
                }
                continue;
            }
        }
        let (Some(x), Some(y)) = (x, y) else { continue };
        let mut regs = NodeSays::new();
        let mut take = |won: Option<&Won<Said>>| {
            regs.extend(won.map(|won| (won.v.part(), won.clone())));
        };
        take(x.get(&Part::Made).or_else(|| y.get(&Part::Made)));
        for part in PARTS {
            let ((va, ta), (vb, tb)) = (part_of(x, part), part_of(y, part));
            // A link that does not count is the same as what shows instead.
            let instead = [shown_instead(a, id, part), shown_instead(b, id, part)];
            let [sa, sb] = &instead;
            let shows_same = sa.as_ref().or(va.as_ref()) == sb.as_ref().or(vb.as_ref());
            let side = if va == vb || shows_same {
                Some(ta >= tb)
            } else {
                match (ta > since, tb > since) {
                    (true, false) => {
                        out.changed_a += 1;
                        Some(true)
                    }
                    (false, true) => {
                        out.changed_b += 1;
                        Some(false)
                    }
                    // A copy says of some nodes anew where they show, when it is made.
                    (false, false) if ta != tb => Some(ta > tb),
                    _ => match chosen.remove(&(id, part)) {
                        Some((Take::A, _)) => Some(true),
                        Some((Take::B, _)) => Some(false),
                        Some((Take::Text, text)) => {
                            let text = (*text).to_owned();
                            out.texts.push((
                                id.clone(),
                                match part {
                                    Part::Name => Said::Name(text),
                                    _ => Said::Description(text),
                                },
                            ));
                            Some(ta >= tb)
                        }
                        None => {
                            conflict(part, &mut out);
                            None
                        }
                    },
                }
            };
            if let Some(from_a) = side {
                let [sa, sb] = instead;
                let (says, shown) = if from_a { (x, sa) } else { (y, sb) };
                let won = says.get(&part).map(|won| match shown.filter(|_| va != vb) {
                    Some(v) => Won { v, ..won.clone() },
                    None => won.clone(),
                });
                take(won.as_ref());
            }
        }
        // Order is never a conflict: the side that changed it, else the first.
        let order = |says: &'_ NodeSays| says.get(&Part::Children).cloned();
        take(later_order(order(x).as_ref(), order(y).as_ref(), |won| won.t, since).as_ref());
        // Something has to say that it is there.
        if regs.is_empty() {
            let restored = x.get(&Part::Deleted).or_else(|| y.get(&Part::Deleted));
            regs.extend(restored.map(|won| (Part::Deleted, won.clone())));
        }
        out.nodes.insert(id.clone(), regs);
    }
    if let Some((node, _)) = chosen.keys().next() {
        let why = format!("there is nothing to choose about that part of {node}");
        return Err(CoreError::invalid_request(why).with("node", node));
    }
    out.root_order = later_order(
        a.root_order.as_ref(),
        b.root_order.as_ref(),
        |reg| reg.t,
        since,
    );
    // A node can only be in a group of the result, and merged into a node of it.
    let present: BTreeSet<NodeId> = out.nodes.keys().cloned().collect();
    for won in out.nodes.values_mut().flat_map(BTreeMap::values_mut) {
        match &mut won.v {
            Said::Parent(Some(group)) if !present.contains(&NodeId::Group(group.clone())) => {
                won.v = Said::Parent(around([a, b], group, &present));
            }
            Said::MergedInto(into) => {
                into.take_if(|into| !present.contains(into));
            }
            _ => {}
        }
    }
    Ok(out)
}
