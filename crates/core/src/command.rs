//! Commands: one user action, one stamp (`crates/core/ARCHITECTURE.md` §6).
//!
//! A command is first turned into a [`Plan`] of register writes by a pure function of the
//! current state, which either rejects it or lists everything it will write. Only an
//! accepted plan is applied, so a command applies completely or not at all.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::codebooks::{self, MergeChoice, Part};
use crate::codes_column;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::codebook_file;
use crate::format::coder::{CodeSet, CoderDoc, Comment, NodeRegs};
use crate::format::json::double_option;
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId, nth};
use crate::merge::Effective;
use crate::model::{
    Color, Dataset, MAX_CODER_NAME, MAX_NODE_NAME, MAX_TEXT, NodeKind, PALETTE, Reg, check_text,
};
use crate::setup::{Setup, name_key};
use crate::view::{Scope, engine};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Command {
    /// For each unit: my codes become my stored set plus `add`, minus `remove` and minus
    /// stored codes that resolve to a removed code. Deleted codes are left alone.
    SetCodes {
        units: Vec<UnitId>,
        #[serde(default)]
        add: Vec<CodeId>,
        #[serde(default)]
        remove: Vec<CodeId>,
    },
    /// A new comment of mine on a unit, starting a thread or answering one. Returns its id.
    AddComment {
        unit: UnitId,
        text: String,
        /// The comment it answers; a reply to a reply answers that one's thread.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        reply_to: Option<CommentId>,
    },
    /// New text for a comment of mine.
    EditComment {
        unit: UnitId,
        comment: CommentId,
        text: String,
    },
    /// Takes a comment of mine away; its replies stay.
    DeleteComment {
        unit: UnitId,
        comment: CommentId,
    },
    /// My discuss flag on a unit.
    SetDiscuss {
        unit: UnitId,
        on: bool,
    },
    /// A new group or code at the end of `parent` (or the top level).
    CreateNode {
        kind: NodeKind,
        name: String,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        parent: Option<GroupId>,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        color: Option<Color>,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        description: Option<String>,
    },
    /// Changes the given members; `color: null` means inherit.
    EditNode {
        id: NodeId,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        name: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        description: Option<String>,
        #[serde(default, deserialize_with = "double_option")]
        #[cfg_attr(feature = "typegen", ts(optional))]
        color: Option<Option<Color>>,
    },
    /// Puts a node into `parent` (or the top level), before `before` or at the end.
    MoveNode {
        id: NodeId,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        parent: Option<GroupId>,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        before: Option<NodeId>,
    },
    /// Deletes a node, everything displayed beneath it, and every code merged into them.
    DeleteNode {
        id: NodeId,
    },
    /// Restores everything deleted by the action that deleted `id`.
    RestoreNode {
        id: NodeId,
    },
    /// From now on, `from`'s codings count as `into`'s.
    MergeCode {
        from: CodeId,
        into: CodeId,
    },
    UnmergeCode {
        id: CodeId,
    },
    /// What the columns of the data are for, for everybody.
    PutSetup {
        setup: Setup,
    },
    /// The consensus of each unit becomes `codes`; empty clears it.
    SetConsensus {
        units: Vec<UnitId>,
        codes: Vec<CodeId>,
    },
    /// The consensus of each of these units that `coder` has coded becomes their coding.
    AcceptCoder {
        units: Vec<UnitId>,
        coder: CoderId,
    },
    /// The consensus of each unit in scope that at least two coders have coded, all of
    /// them identically, becomes that coding.
    AcceptUnanimous {
        scope: Scope,
    },
    /// Adds the nodes of a codebook file (its text) as new nodes at the end of the top
    /// level. Nothing is matched by name.
    ImportCodebook {
        file: String,
    },
    /// My display name.
    SetName {
        name: String,
    },
    /// A new codebook: empty, or a copy of `from` with the same codes.
    CreateCodebook {
        name: String,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        from: Option<CodebookId>,
    },
    RenameCodebook {
        codebook: CodebookId,
        name: String,
    },
    /// A locked codebook cannot be changed, but can still be coded with.
    LockCodebook {
        codebook: CodebookId,
        locked: bool,
    },
    /// From now on I code with `codebook`. My codings made with another codebook move to it
    /// where it has every code they have; the others wait to be reviewed.
    UseCodebook {
        codebook: CodebookId,
    },
    /// A new codebook with what `a` and `b` changed; `choices` settle where both changed one
    /// thing in different ways.
    MergeCodebooks {
        a: CodebookId,
        b: CodebookId,
        name: String,
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional, as = "Option<Vec<MergeChoice>>"))]
        choices: Vec<MergeChoice>,
    },
}

/// One register to write. Node and consensus registers go to the plan's codebook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// My codes of a unit and the codebook they were written with.
    Codes(UnitId, CodebookId, CodeSet),
    /// A comment of mine posted now, with its text and thread.
    NewComment(UnitId, CommentId, String, Option<CommentId>),
    /// A comment of mine changed: edited or deleted.
    Comment(UnitId, CommentId, Comment),
    Discuss(UnitId, bool),
    NodeName(NodeId, String),
    Description(NodeId, String),
    Color(NodeId, Option<Color>),
    Parent(NodeId, Option<GroupId>),
    Deleted(NodeId, bool),
    MergedInto(CodeId, Option<CodeId>),
    Children(GroupId, Vec<NodeId>),
    RootChildren(Vec<NodeId>),
    Setup(Setup),
    Consensus(UnitId, CodeSet),
    Name(String),
    Uses(CodebookId),
    BookName(String),
    BookFrom(Vec<CodebookId>),
    BookLocked(bool),
    /// Registers copied from another codebook, with the stamps they had there.
    Copy(NodeId, NodeRegs),
    CopyRootChildren(Reg<Vec<NodeId>>),
}

/// What a command will do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The codebook whose registers it writes.
    pub codebook: CodebookId,
    pub writes: Vec<Write>,
    /// Ids of nodes the command creates.
    pub created: Vec<String>,
    /// How many units or nodes it changes; 1 for a name or the setup.
    pub affected: usize,
}

/// What the state looks like to a command.
pub struct Context<'a> {
    pub dataset: &'a Dataset,
    pub effective: &'a Effective,
    pub mine: &'a CoderDoc,
    /// The setup that counts now.
    pub setup: &'a Setup,
    /// See [`crate::view::engine::Context::search_text`].
    pub search_text: &'a [String],
    pub entropy: [u8; 16],
    /// The effective state seen through another codebook.
    pub through: &'a dyn Fn(&CodebookId) -> Effective,
}

impl Context<'_> {
    /// The state seen through `id`: the one at hand if it is that codebook.
    fn state(&self, id: &CodebookId) -> std::borrow::Cow<'_, Effective> {
        if &self.effective.codebook == id {
            std::borrow::Cow::Borrowed(self.effective)
        } else {
            std::borrow::Cow::Owned((self.through)(id))
        }
    }

    /// The codebook is one of the project's.
    fn book(&self, id: &CodebookId) -> Result<&crate::merge::Book> {
        (self.effective.books.get(id))
            .filter(|b| !b.unknown)
            .ok_or_else(|| {
                CoreError::invalid_request(format!("there is no codebook {id}"))
                    .with("codebook", id)
            })
    }
}

/// Refuses to change a locked codebook.
fn unlocked(ctx: &Context, id: &CodebookId) -> Result<()> {
    match ctx.effective.books.get(id) {
        Some(book) if book.locked() => Err(CoreError::new(
            ErrorCode::Locked,
            format!(
                "the codebook \"{}\" is locked; unlock it or make a copy to change it",
                book.name
            ),
        )
        .with("codebook", id)),
        _ => Ok(()),
    }
}

fn codebook_name(name: &str) -> Result<()> {
    check_text("A codebook name", name, 1, MAX_NODE_NAME, false)
}

/// A codebook id no codebook has.
fn fresh_codebook(ctx: &Context) -> Result<CodebookId> {
    fresh(&ctx.entropy, CodebookId::generate, |id| {
        ctx.effective.books.contains_key(id) || ctx.mine.codebooks.contains_key(id)
    })
}

/// A comment of mine on the unit that is not deleted: only those can be changed.
fn my_comment<'a>(ctx: &'a Context, u: &UnitId, id: &CommentId) -> Result<&'a Comment> {
    (ctx.mine.units.get(u))
        .and_then(|r| r.comments.get(id))
        .map(|c| &c.v)
        .filter(|c| !c.deleted)
        .ok_or_else(|| {
            CoreError::invalid_request(format!(
                "{id} is not a comment of yours on this unit; only your own can be changed"
            ))
        })
}

fn unit(ctx: &Context, id: &UnitId) -> Result<()> {
    if ctx.dataset.unit(id).is_some() {
        Ok(())
    } else {
        Err(CoreError::unknown_unit(id))
    }
}

fn not_live(id: &dyn std::fmt::Display) -> CoreError {
    CoreError::new(
        ErrorCode::NotLive,
        format!("{id} is not in the codebook (deleted, merged or unknown)"),
    )
    .with("node", id)
}

fn live_code(ctx: &Context, code: &CodeId) -> Result<()> {
    if ctx.effective.is_live_code(code) {
        Ok(())
    } else {
        Err(not_live(code))
    }
}

fn live_node(ctx: &Context, id: &NodeId) -> Result<()> {
    if ctx.effective.is_live(id) {
        Ok(())
    } else {
        Err(not_live(id))
    }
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

/// A fresh id from either half of the entropy that no node uses yet.
fn fresh<T>(
    entropy: &[u8; 16],
    make: impl Fn(&[u8; 16]) -> T,
    taken: impl Fn(&T) -> bool,
) -> Result<T> {
    let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p] = *entropy;
    [
        entropy.to_owned(),
        [i, j, k, l, m, n, o, p, a, b, c, d, e, f, g, h],
    ]
    .iter()
    .map(make)
    .find(|id| !taken(id))
    .ok_or_else(|| CoreError::invalid_request("the new id is already in use; try again"))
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

/// Plans `set` as the consensus of a unit, unless it already is.
fn agree(eff: &Effective, unit: &UnitId, set: &BTreeSet<CodeId>, p: &mut Plan) {
    let unchanged = match eff.consensus.get(unit) {
        Some(current) => &current.codes == set,
        None => set.is_empty(),
    };
    if !unchanged {
        p.writes
            .push(Write::Consensus(unit.clone(), CodeSet(set.clone())));
        p.affected += 1;
    }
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

/// The writes `command` makes, or why it is rejected.
pub fn plan(command: &Command, ctx: &Context) -> Result<Plan> {
    let eff = ctx.effective;
    let mut p = Plan {
        codebook: eff.codebook.clone(),
        ..Plan::default()
    };
    let edits = matches!(
        command,
        Command::CreateNode { .. }
            | Command::EditNode { .. }
            | Command::MoveNode { .. }
            | Command::DeleteNode { .. }
            | Command::RestoreNode { .. }
            | Command::MergeCode { .. }
            | Command::UnmergeCode { .. }
            | Command::ImportCodebook { .. }
    );
    if edits {
        unlocked(ctx, &eff.codebook)?;
    }
    match command {
        Command::SetCodes { units, add, remove } => {
            units.iter().try_for_each(|u| unit(ctx, u))?;
            let book = ctx.mine.uses();
            if eff.codebook != book {
                return Err(CoreError::invalid_request(
                    "codes can only be applied with the codebook you code with",
                )
                .with("codebook", &eff.codebook));
            }
            add.iter().try_for_each(|c| live_code(ctx, c))?;
            let removed: BTreeSet<&CodeId> = remove.iter().filter_map(|c| eff.resolve(c)).collect();
            let mut states: BTreeMap<CodebookId, Effective> = BTreeMap::new();
            let mut seen = BTreeSet::new();
            for u in units.iter().filter(|u| seen.insert(*u)) {
                let regs = ctx.mine.units.get(u);
                let stored = regs.and_then(|r| r.codes.as_ref()).map(|r| &r.v.0);
                let written = regs.map(crate::merge::coding_codebook);
                // Codes written with another codebook become those of mine first; codes mine
                // does not have are dropped (the coder was shown which).
                let mut set: BTreeSet<CodeId> = match (&written, stored) {
                    (Some(w), Some(codes)) if w != &book && !codes.is_empty() => {
                        let from = states.entry(w.clone()).or_insert_with(|| (ctx.through)(w));
                        codebooks::translate(codes, from, eff).codes
                    }
                    _ => stored.cloned().unwrap_or_default(),
                };
                set.extend(add.iter().cloned());
                set.retain(|c| {
                    !remove.contains(c) && eff.resolve(c).is_none_or(|r| !removed.contains(r))
                });
                let moves = written.as_ref().is_some_and(|w| w != &book)
                    && stored.is_some_and(|c| !c.is_empty());
                if moves || (Some(&set) != stored && !(stored.is_none() && set.is_empty())) {
                    p.writes
                        .push(Write::Codes(u.clone(), book.clone(), CodeSet(set)));
                    p.affected += 1;
                }
            }
        }
        Command::AddComment {
            unit: u,
            text,
            reply_to,
        } => {
            unit(ctx, u)?;
            check_text("A comment", text, 1, MAX_TEXT, true)?;
            let on_unit = |id: &CommentId| {
                eff.coders
                    .values()
                    .find_map(|s| s.comments.get(u).and_then(|c| c.get(id)))
            };
            let thread = match reply_to {
                None => None,
                Some(id) => match on_unit(id) {
                    Some(c) if !c.v.deleted => Some(
                        c.v.reply_to
                            .clone()
                            .filter(|up| on_unit(up).is_some())
                            .unwrap_or_else(|| id.clone()),
                    ),
                    _ => {
                        return Err(CoreError::invalid_request(format!(
                            "there is no comment {id} on this unit to answer"
                        )));
                    }
                },
            };
            let taken = |id: &CommentId| {
                eff.coders
                    .values()
                    .any(|s| s.comments.values().any(|c| c.contains_key(id)))
                    || ctx.mine.units.values().any(|r| r.comments.contains_key(id))
            };
            let id = fresh(&ctx.entropy, CommentId::generate, taken)?;
            p.writes.push(Write::NewComment(
                u.clone(),
                id.clone(),
                text.clone(),
                thread,
            ));
            p.created.push(id.to_string());
            p.affected = 1;
        }
        Command::EditComment {
            unit: u,
            comment,
            text,
        } => {
            unit(ctx, u)?;
            check_text("A comment", text, 1, MAX_TEXT, true)?;
            let c = my_comment(ctx, u, comment)?;
            if &c.text != text {
                let edited = Comment {
                    text: text.clone(),
                    ..c.clone()
                };
                p.writes
                    .push(Write::Comment(u.clone(), comment.clone(), edited));
                p.affected = 1;
            }
        }
        Command::DeleteComment { unit: u, comment } => {
            unit(ctx, u)?;
            let c = my_comment(ctx, u, comment)?;
            let deleted = Comment {
                text: String::new(),
                deleted: true,
                ..c.clone()
            };
            p.writes
                .push(Write::Comment(u.clone(), comment.clone(), deleted));
            p.affected = 1;
        }
        Command::SetDiscuss { unit: u, on } => {
            unit(ctx, u)?;
            let current = ctx
                .mine
                .units
                .get(u)
                .and_then(|r| r.discuss.as_ref())
                .is_some_and(|r| r.v);
            if current != *on {
                p.writes.push(Write::Discuss(u.clone(), *on));
                p.affected = 1;
            }
        }
        Command::CreateNode {
            kind,
            name,
            parent,
            color,
            description: desc,
        } => {
            node_name(name)?;
            desc.as_deref().map(description).transpose()?;
            live_group(ctx, parent.as_ref())?;
            let taken = |id: &NodeId| {
                eff.nodes.contains_key(id)
                    || (ctx.mine.codebooks.get(&eff.codebook))
                        .is_some_and(|b| b.nodes.contains_key(id))
            };
            let id = match kind {
                NodeKind::Group => {
                    fresh(&ctx.entropy, |e| NodeId::Group(GroupId::generate(e)), taken)?
                }
                NodeKind::Code => {
                    fresh(&ctx.entropy, |e| NodeId::Code(CodeId::generate(e)), taken)?
                }
            };
            p.writes.push(Write::NodeName(id.clone(), name.clone()));
            p.writes.push(Write::Parent(id.clone(), parent.clone()));
            let color = match (color, parent) {
                (Some(c), _) => Some(c.clone()),
                // A new top-level node gets the next palette color no top-level node uses.
                (None, None) => next_palette_color(eff),
                (None, Some(_)) => None,
            };
            if let Some(c) = color {
                p.writes.push(Write::Color(id.clone(), Some(c)));
            }
            if let Some(d) = desc {
                p.writes.push(Write::Description(id.clone(), d.clone()));
            }
            p.created.push(id.to_string());
            p.affected = 1;
        }
        Command::ImportCodebook { file } => {
            let nodes = codebook_file::parse(file.as_bytes())?;
            let taken = |id: &NodeId| {
                eff.nodes.contains_key(id)
                    || (ctx.mine.codebooks.get(&eff.codebook))
                        .is_some_and(|b| b.nodes.contains_key(id))
            };
            let mut entropies = (0u64..).map(|n| nth(&ctx.entropy, n));
            // The groups around the current node, outermost first, with their children.
            let mut top: Vec<NodeId> = eff.roots.clone();
            let mut open: Vec<(GroupId, Vec<NodeId>)> = Vec::new();
            let close = |p: &mut Plan, open: &mut Vec<(GroupId, Vec<NodeId>)>, depth: usize| {
                while open.len() > depth
                    && let Some((group, children)) = open.pop()
                {
                    if !children.is_empty() {
                        p.writes.push(Write::Children(group, children));
                    }
                }
            };
            for node in nodes {
                close(&mut p, &mut open, node.depth);
                let id = entropies
                    .by_ref()
                    .map(|e| match node.kind {
                        NodeKind::Group => NodeId::Group(GroupId::generate(&e)),
                        NodeKind::Code => NodeId::Code(CodeId::generate(&e)),
                    })
                    .find(|id| !taken(id))
                    .ok_or_else(|| CoreError::invalid_request("no new id is left"))?;
                let parent = open.last().map(|(group, _)| group.clone());
                match open.last_mut() {
                    Some((_, siblings)) => siblings.push(id.clone()),
                    None => top.push(id.clone()),
                }
                p.writes.push(Write::NodeName(id.clone(), node.name));
                p.writes.push(Write::Parent(id.clone(), parent));
                if node.color.is_some() {
                    p.writes.push(Write::Color(id.clone(), node.color));
                }
                if !node.description.is_empty() {
                    p.writes
                        .push(Write::Description(id.clone(), node.description));
                }
                p.created.push(id.to_string());
                if let NodeId::Group(group) = id {
                    open.push((group, Vec::new()));
                }
            }
            close(&mut p, &mut open, 0);
            // All these nodes get the same stamp, so only the lists give their order.
            if !p.created.is_empty() {
                p.writes.push(Write::RootChildren(top));
            }
            p.affected = p.created.len();
        }
        Command::EditNode {
            id,
            name,
            description: desc,
            color,
        } => {
            live_node(ctx, id)?;
            let node = eff.node(id).ok_or_else(|| not_live(id))?;
            if let Some(n) = name {
                node_name(n)?;
                if n != &node.name || node.placeholder {
                    p.writes.push(Write::NodeName(id.clone(), n.clone()));
                    p.writes.extend(keep_name(ctx, id, &node.name));
                }
            }
            if let Some(d) = desc {
                description(d)?;
                if d != &node.description {
                    p.writes.push(Write::Description(id.clone(), d.clone()));
                }
            }
            if let Some(c) = color
                && c != &node.own_color
            {
                p.writes.push(Write::Color(id.clone(), c.clone()));
            }
            p.affected = usize::from(!p.writes.is_empty());
        }
        Command::MoveNode { id, parent, before } => {
            live_node(ctx, id)?;
            live_group(ctx, parent.as_ref())?;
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
                .children(parent.as_ref())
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
            let parent_changes = node.parent_value.as_ref() != Some(parent);
            if parent_changes {
                p.writes.push(Write::Parent(id.clone(), parent.clone()));
                // Moving a node out of a cycle would revive the cycle's cancelled link
                // and move another node; keep that node at top level, where it is shown.
                let pinned = eff.cancelled_in_cycle_with(id, false);
                for other in &pinned {
                    p.writes.push(Write::Parent(other.clone(), None));
                }
                if !pinned.is_empty() && parent.is_some() {
                    p.writes.push(Write::RootChildren(eff.roots.clone()));
                }
            }
            // Unlisted siblings are ordered by the stamp of their `parent` register, which
            // a new `parent` write changes: list the destination whenever `parent` changes.
            if parent_changes || order != eff.children(parent.as_ref()) {
                p.writes.push(match parent {
                    Some(g) => Write::Children(g.clone(), order),
                    None => Write::RootChildren(order),
                });
            }
            p.affected = usize::from(!p.writes.is_empty());
        }
        Command::DeleteNode { id } => {
            live_node(ctx, id)?;
            let mut targets: BTreeSet<NodeId> = eff.beneath(id).into_iter().collect();
            targets.insert(id.clone());
            // Codes merged into a deleted code would otherwise come back as themselves.
            for (code, resolved) in &eff.resolved {
                let node = NodeId::Code(code.clone());
                if let Some(r) = resolved
                    && r != code
                    && targets.contains(&NodeId::Code(r.clone()))
                    && !eff.node(&node).is_some_and(|n| n.deleted)
                {
                    targets.insert(node);
                }
            }
            p.affected = targets.len();
            p.writes
                .extend(targets.into_iter().map(|t| Write::Deleted(t, true)));
        }
        Command::RestoreNode { id } => {
            let deletion = eff
                .node(id)
                .and_then(|n| n.deletion.clone())
                .ok_or_else(|| {
                    CoreError::invalid_request(format!("{id} is not deleted")).with("node", id)
                })?;
            for (other, node) in &eff.nodes {
                if node.deletion.as_ref() == Some(&deletion) {
                    p.writes.push(Write::Deleted(other.clone(), false));
                }
            }
            p.affected = p.writes.len();
        }
        Command::MergeCode { from, into } => {
            live_code(ctx, from)?;
            live_code(ctx, into)?;
            if from == into {
                return Err(CoreError::invalid_request(
                    "a code cannot be merged into itself",
                ));
            }
            p.writes
                .push(Write::MergedInto(from.clone(), Some(into.clone())));
            p.affected = 1;
        }
        Command::UnmergeCode { id } => {
            if !eff.merged.contains_key(id) {
                return Err(
                    CoreError::invalid_request(format!("{id} is not merged")).with("node", id)
                );
            }
            p.writes.push(Write::MergedInto(id.clone(), None));
            // Unmerging a code in a merge cycle would revive the cancelled merge.
            for other in eff.cancelled_in_cycle_with(&NodeId::Code(id.clone()), true) {
                if let NodeId::Code(c) = other {
                    p.writes.push(Write::MergedInto(c, None));
                }
            }
            p.affected = 1;
        }
        Command::PutSetup { setup } => {
            setup.validate(ctx.dataset.fields())?;
            if setup != ctx.setup {
                p.writes.push(Write::Setup(setup.clone()));
                p.affected = 1;
            }
        }
        Command::SetConsensus { units, codes } => {
            units.iter().try_for_each(|u| unit(ctx, u))?;
            codes.iter().try_for_each(|c| live_code(ctx, c))?;
            let set: BTreeSet<CodeId> = codes.iter().cloned().collect();
            for u in units.iter().collect::<BTreeSet<_>>() {
                agree(eff, u, &set, &mut p);
            }
        }
        Command::AcceptCoder { units, coder } => {
            units.iter().try_for_each(|u| unit(ctx, u))?;
            let theirs = eff.coders.get(coder).ok_or_else(|| {
                CoreError::invalid_request(format!("there is no coder {coder}"))
                    .with("coder", coder)
            })?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                if let Some(set) = theirs.codes.get(u) {
                    agree(eff, u, set, &mut p);
                }
            }
        }
        Command::AcceptUnanimous { scope } => {
            let view_context = engine::Context {
                dataset: ctx.dataset,
                effective: eff,
                me: Some(&ctx.mine.coder),
                search_text: ctx.search_text,
            };
            for index in engine::scope_units(scope, &view_context)? {
                let Some(u) = ctx.dataset.units().get(index) else {
                    continue;
                };
                if let Some(set) = eff.unanimous(&u.id) {
                    agree(eff, &u.id, set, &mut p);
                }
            }
        }
        Command::SetName { name } => {
            check_text("A coder name", name, 1, MAX_CODER_NAME, false)?;
            if name != &ctx.mine.name.v {
                p.writes.push(Write::Name(name.clone()));
                p.affected = 1;
            }
        }
        Command::CreateCodebook { name, from } => {
            codebook_name(name)?;
            let id = fresh_codebook(ctx)?;
            p.codebook = id.clone();
            p.writes.push(Write::BookName(name.clone()));
            p.writes
                .push(Write::BookFrom(from.iter().cloned().collect()));
            if let Some(from) = from {
                ctx.book(from)?;
                copy(&ctx.state(from), &mut p);
            }
            p.created.push(id.to_string());
            p.affected = 1;
        }
        Command::RenameCodebook { codebook, name } => {
            let book = ctx.book(codebook)?;
            unlocked(ctx, codebook)?;
            codebook_name(name)?;
            if name != &book.name {
                p.codebook = codebook.clone();
                p.writes.push(Write::BookName(name.clone()));
                p.affected = 1;
            }
        }
        Command::LockCodebook { codebook, locked } => {
            let book = ctx.book(codebook)?;
            if book.locked() != *locked {
                p.codebook = codebook.clone();
                p.writes.push(Write::BookLocked(*locked));
                p.affected = 1;
            }
        }
        Command::UseCodebook { codebook } => {
            ctx.book(codebook)?;
            if &ctx.mine.uses() != codebook || ctx.mine.uses.is_none() {
                p.writes.push(Write::Uses(codebook.clone()));
            }
            let to = ctx.state(codebook);
            let mut states: BTreeMap<CodebookId, Effective> = BTreeMap::new();
            for (u, regs) in &ctx.mine.units {
                let written = crate::merge::coding_codebook(regs);
                let Some(codes) = regs.codes.as_ref().filter(|c| !c.v.0.is_empty()) else {
                    continue;
                };
                if &written == codebook {
                    continue;
                }
                let from = states
                    .entry(written.clone())
                    .or_insert_with(|| (ctx.through)(&written));
                let moved = codebooks::translate(&codes.v.0, from, &to);
                if moved.dropped.is_empty() && !moved.codes.is_empty() {
                    p.writes.push(Write::Codes(
                        u.clone(),
                        codebook.clone(),
                        CodeSet(moved.codes),
                    ));
                    p.affected += 1;
                }
            }
        }
        Command::MergeCodebooks {
            a,
            b,
            name,
            choices,
        } => {
            ctx.book(a)?;
            ctx.book(b)?;
            if a == b {
                return Err(CoreError::invalid_request(
                    "a codebook cannot be merged with itself",
                ));
            }
            codebook_name(name)?;
            let since = codebooks::parted(&eff.books, a, b);
            let merged = codebooks::merge(&ctx.state(a), &ctx.state(b), since, choices)?;
            if !merged.conflicts.is_empty() {
                return Err(CoreError::invalid_request(format!(
                    "{} differences between the two codebooks have no choice yet",
                    merged.conflicts.len()
                )));
            }
            let id = fresh_codebook(ctx)?;
            p.codebook = id.clone();
            p.writes.push(Write::BookName(name.clone()));
            p.writes.push(Write::BookFrom(vec![a.clone(), b.clone()]));
            for (node, regs) in merged.nodes {
                p.writes.push(Write::Copy(node, regs));
            }
            p.writes
                .extend(merged.root_order.map(Write::CopyRootChildren));
            for (node, part, text) in merged.texts {
                p.writes.push(match part {
                    Part::Name => Write::NodeName(node, text),
                    _ => Write::Description(node, text),
                });
            }
            p.created.push(id.to_string());
            p.affected = 1;
        }
    }
    Ok(p)
}

/// Writes a copy of every node of `from` that is not deleted, with the stamps of its
/// registers, so the copy shows what `from` shows and later merges can tell what changed.
fn copy(from: &Effective, p: &mut Plan) {
    let kept = |id: &NodeId| from.node(id).is_some_and(|n| !n.deleted && !n.placeholder);
    for (id, regs) in from.regs.iter().filter(|(id, _)| kept(id)) {
        let mut regs = regs.clone();
        regs.deleted = None;
        p.writes.push(Write::Copy(id.clone(), regs));
        // A node shown above a deleted group's place is put where it is shown.
        let parent = from.node(id).and_then(|n| n.parent.clone());
        let written = from.node(id).and_then(|n| n.parent_value.clone()).flatten();
        if written != parent
            || parent
                .as_ref()
                .is_some_and(|g| !kept(&NodeId::Group(g.clone())))
        {
            let shown = from.node(id).and_then(|n| n.displayed_parent.clone());
            p.writes.push(Write::Parent(id.clone(), shown));
        }
    }
    p.writes
        .extend(from.root_order.clone().map(Write::CopyRootChildren));
}

fn node(book: &mut crate::format::coder::CodebookRegs, n: NodeId) -> &mut NodeRegs {
    book.nodes.entry(n).or_default()
}

/// Applies planned writes to the current coder's document, all with stamp `t`; node,
/// consensus and codebook registers go to `codebook`.
pub fn apply(writes: Vec<Write>, codebook: &CodebookId, t: u64, doc: &mut CoderDoc) {
    for write in writes {
        let book = doc.codebooks.entry(codebook.clone()).or_default();
        match write {
            Write::Codes(u, b, set) => {
                let regs = doc.units.entry(u).or_default();
                regs.codes = Some(Reg::new(t, set));
                regs.codebook = Some(Reg::new(t, b));
            }
            Write::NewComment(u, id, text, reply_to) => {
                let comment = Comment {
                    text,
                    reply_to,
                    posted: t,
                    deleted: false,
                };
                (doc.units.entry(u).or_default().comments).insert(id, Reg::new(t, comment));
            }
            Write::Comment(u, id, comment) => {
                (doc.units.entry(u).or_default().comments).insert(id, Reg::new(t, comment));
            }
            Write::Discuss(u, on) => {
                doc.units.entry(u).or_default().discuss = Some(Reg::new(t, on))
            }
            Write::NodeName(n, name) => node(book, n).name = Some(Reg::new(t, name)),
            Write::Description(n, d) => node(book, n).description = Some(Reg::new(t, d)),
            Write::Color(n, c) => node(book, n).color = Some(Reg::new(t, c)),
            Write::Parent(n, g) => node(book, n).parent = Some(Reg::new(t, g)),
            Write::Deleted(n, d) => node(book, n).deleted = Some(Reg::new(t, d)),
            Write::MergedInto(c, into) => {
                node(book, NodeId::Code(c)).merged_into = Some(Reg::new(t, into));
            }
            Write::Children(g, order) => {
                node(book, NodeId::Group(g)).children = Some(Reg::new(t, order));
            }
            Write::RootChildren(order) => book.root_children = Some(Reg::new(t, order)),
            Write::Setup(setup) => doc.setup = Some(Reg::new(t, setup)),
            Write::Consensus(u, set) => {
                book.consensus.insert(u, Reg::new(t, set));
            }
            Write::Name(name) => doc.name = Reg::new(t, name),
            Write::Uses(b) => doc.uses = Some(Reg::new(t, b)),
            Write::BookName(name) => book.name = Some(Reg::new(t, name)),
            Write::BookFrom(from) => book.from = Some(Reg::new(t, from)),
            Write::BookLocked(on) => book.locked = Some(Reg::new(t, on)),
            Write::Copy(n, regs) => drop(book.nodes.insert(n, regs)),
            Write::CopyRootChildren(order) => book.root_children = Some(order),
        }
        // A codebook entry nobody wrote to stays out of the file.
        if doc.codebooks.get(codebook).is_some_and(|b| b.is_empty()) {
            doc.codebooks.remove(codebook);
        }
    }
}
