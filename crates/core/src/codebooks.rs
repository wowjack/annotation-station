//! Several codebooks in one project (SPEC §5.7, FORMATS §5.9): moving codings from one
//! codebook to another, what changed between two codebooks, and merging two into a new one.
//! A code is the same code in every codebook that has its id: copies keep the ids.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::format::coder::NodeRegs;
use crate::ids::{CodeId, CodebookId, GroupId, NodeId};
use crate::merge::{Book, Effective};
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
        let is_there = to.resolve(shown).is_some_and(|c| to.is_live_code(c));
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

/// A part of a node that can differ between two codebooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Part {
    Name,
    Description,
    Color,
    /// Where it is.
    Parent,
    /// What it is merged into.
    MergedInto,
    /// Whether it is there at all.
    Deleted,
}

// ---------------------------------------------------------------------------------------
// Comparing two codebooks

/// What happened to one node between an older and a newer codebook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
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
                // A node that only shows elsewhere because its group was merged or unmerged is
                // where it was.
                if a.parent != b.parent && a.parent_value != b.parent_value {
                    out.push(Change::Moved {
                        node: id,
                        name,
                        from: group_name(old, &a.parent),
                        to: group_name(new, &b.parent),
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Take {
    A,
    B,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct MergeChoice {
    pub node: NodeId,
    pub part: Part,
    pub take: Take,
    /// With `take: "text"`: the name or description to write.
    #[serde(default)]
    #[cfg_attr(feature = "typegen", ts(optional))]
    pub text: Option<String>,
}

/// The merged codebook, or what is still to be chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Merged {
    /// Registers of every node of the result, with the stamps they had.
    pub nodes: BTreeMap<NodeId, NodeRegs>,
    pub root_order: Option<Reg<Vec<NodeId>>>,
    /// Texts chosen for conflicts, to be written with the merge's own stamp.
    pub texts: Vec<(NodeId, Part, String)>,
    /// Conflicts nobody chose for yet.
    pub conflicts: Vec<Conflict>,
    /// Nodes taken from only one side: added there, or deleted on the other.
    pub only_a: usize,
    pub only_b: usize,
    /// Parts taken from one side because only it changed them.
    pub changed_a: usize,
    pub changed_b: usize,
}

/// One part of a node in one codebook: its value as canonical JSON, and its stamp (0 if
/// nobody wrote it).
fn part_of(regs: &NodeRegs, part: Part) -> (String, u64) {
    fn reg<T: Serialize>(r: &Option<Reg<T>>, default: &str) -> (String, u64) {
        r.as_ref().map_or_else(
            || (default.to_owned(), 0),
            |r| (serde_json::to_string(&r.v).unwrap_or_default(), r.t),
        )
    }
    match part {
        Part::Name => reg(&regs.name, "\"(unnamed)\""),
        Part::Description => reg(&regs.description, "\"\""),
        Part::Color => reg(&regs.color, "null"),
        Part::Parent => reg(&regs.parent, "null"),
        Part::MergedInto => reg(&regs.merged_into, "null"),
        Part::Deleted => reg(&regs.deleted, "false"),
    }
}

fn set_part(into: &mut NodeRegs, from: &NodeRegs, part: Part) {
    match part {
        Part::Name => into.name = from.name.clone(),
        Part::Description => into.description = from.description.clone(),
        Part::Color => into.color = from.color.clone(),
        Part::Parent => into.parent = from.parent.clone(),
        Part::MergedInto => into.merged_into = from.merged_into.clone(),
        Part::Deleted => into.deleted = from.deleted.clone(),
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
fn words(eff: &Effective, regs: &NodeRegs, part: Part) -> String {
    match part {
        Part::Name => regs.name.as_ref().map_or_else(String::new, |r| r.v.clone()),
        Part::Description => (regs.description.as_ref()).map_or_else(String::new, |r| r.v.clone()),
        Part::Color => (regs.color.as_ref())
            .and_then(|r| r.v.as_ref())
            .map_or_else(|| "inherited".to_owned(), |c| c.as_str().to_owned()),
        Part::Parent => match regs.parent.as_ref().and_then(|r| r.v.clone()) {
            Some(g) => format!("in \"{}\"", group_name(eff, &Some(g)).unwrap_or_default()),
            None => "at the top level".to_owned(),
        },
        Part::MergedInto => match regs.merged_into.as_ref().and_then(|r| r.v.as_ref()) {
            Some(into) => format!("merged into \"{}\"", name_of(eff, into)),
            None => "not merged".to_owned(),
        },
        Part::Deleted => "deleted".to_owned(),
    }
}

/// Whether a node is in a codebook's registers and not deleted.
fn kept(regs: Option<&NodeRegs>) -> bool {
    regs.is_some_and(|r| !r.deleted.as_ref().is_some_and(|d| d.v))
}

/// Whether any part of a node, or its being deleted or restored, was written after `since`.
fn changed(regs: &NodeRegs, since: u64) -> bool {
    PARTS
        .iter()
        .chain([&Part::Deleted])
        .any(|p| part_of(regs, *p).1 > since)
}

/// Whether the side with registers `gone` (`None`: it never had the node) took away a node
/// the other side has as `there`, after the histories parted. A side that never had it
/// removed it if the node was made before that: it was deleted before that side was copied.
fn removed(gone: Option<&NodeRegs>, there: &NodeRegs, since: u64) -> bool {
    match gone {
        Some(r) => r.deleted.as_ref().is_some_and(|d| d.v && d.t > since),
        None => there.made.as_ref().is_some_and(|m| m.t <= since),
    }
}

/// An order of children: the side that changed it since the histories parted, else `a`'s.
fn later_order(
    a: Option<&Reg<Vec<NodeId>>>,
    b: Option<&Reg<Vec<NodeId>>>,
    since: u64,
) -> Option<Reg<Vec<NodeId>>> {
    match (a, b) {
        (Some(p), Some(q)) if q.t > since && p.t <= since => Some(q.clone()),
        (Some(p), _) => Some(p.clone()),
        (None, q) => q.cloned(),
    }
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
        chosen.insert((&choice.node, choice.part), (choice.take, text));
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
            let name = |eff: &Effective, r: Option<&NodeRegs>| {
                r.and_then(|r| r.name.as_ref())
                    .map(|n| n.v.clone())
                    .or_else(|| eff.node(id).map(|n| n.name.clone()))
                    .unwrap_or_default()
            };
            let say = |eff: &Effective, r: Option<&NodeRegs>| match r {
                Some(r) if kept(Some(r)) && part == Part::Deleted => "kept, and changed".to_owned(),
                Some(r) if kept(Some(r)) => words(eff, r, part),
                _ => "deleted".to_owned(),
            };
            out.conflicts.push(Conflict {
                node: id.clone(),
                part,
                name_a: name(a, x),
                name_b: name(b, y),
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
                        match chosen.get(&(id, Part::Deleted)) {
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
                let mut regs = regs.clone();
                regs.deleted = None;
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
        let mut regs = NodeRegs {
            made: x.made.clone().or_else(|| y.made.clone()),
            ..NodeRegs::default()
        };
        for part in PARTS {
            let ((va, ta), (vb, tb)) = (part_of(x, part), part_of(y, part));
            let side = if va == vb {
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
                    _ => match chosen.get(&(id, part)) {
                        Some((Take::A, _)) => Some(true),
                        Some((Take::B, _)) => Some(false),
                        Some((Take::Text, text)) => {
                            out.texts.push((id.clone(), part, (*text).to_owned()));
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
                set_part(&mut regs, if from_a { x } else { y }, part);
            }
        }
        // Order is never a conflict: the side that changed it, else the first.
        regs.children = later_order(x.children.as_ref(), y.children.as_ref(), since);
        out.nodes.insert(id.clone(), regs);
    }
    out.root_order = later_order(a.root_order.as_ref(), b.root_order.as_ref(), since);
    // A node can only be in a group of the result, and merged into a node of it.
    let present: BTreeSet<NodeId> = out.nodes.keys().cloned().collect();
    for regs in out.nodes.values_mut() {
        if let Some(r) = regs.parent.as_mut()
            && r.v
                .as_ref()
                .is_some_and(|g| !present.contains(&NodeId::Group(g.clone())))
        {
            r.v = None;
        }
        if let Some(r) = regs.merged_into.as_mut()
            && r.v.as_ref().is_some_and(|into| !present.contains(into))
        {
            r.v = None;
        }
    }
    Ok(out)
}
