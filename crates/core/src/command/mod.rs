//! Commands: one user action, one stamp (`crates/core/ARCHITECTURE.md` §6).
//!
//! A command is first turned into a [`Plan`] of register writes by a pure function of the
//! current state, which either rejects it or lists everything it will write. Only an
//! accepted plan is applied, so a command applies completely or not at all.

mod books;
mod coding;
mod nodes;

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::codebooks::MergeChoice;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::coder::{CodeSet, CodebookRegs, CoderDoc, Comment, NodeRegs};
use crate::format::json::double_option;
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId};
use crate::merge::Effective;
use crate::model::{Color, Dataset, MAX_CODER_NAME, NodeKind, Reg, check_text};
use crate::setup::Setup;
use crate::view::Scope;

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
    fn state(&self, id: &CodebookId) -> Cow<'_, Effective> {
        if &self.effective.codebook == id {
            Cow::Borrowed(self.effective)
        } else {
            Cow::Owned((self.through)(id))
        }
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

/// The writes `command` makes, or why it is rejected.
pub fn plan(command: &Command, ctx: &Context) -> Result<Plan> {
    let mut plan = Plan {
        codebook: ctx.effective.codebook.clone(),
        ..Plan::default()
    };
    let p = &mut plan;
    match command {
        Command::SetCodes { units, add, remove } => coding::set_codes(units, add, remove, ctx, p),
        Command::SetConsensus { units, codes } => coding::set_consensus(units, codes, ctx, p),
        Command::AcceptCoder { units, coder } => coding::accept_coder(units, coder, ctx, p),
        Command::AcceptUnanimous { scope } => coding::accept_unanimous(scope, ctx, p),
        Command::AddComment {
            unit,
            text,
            reply_to,
        } => coding::add_comment(unit, text, reply_to.as_ref(), ctx, p),
        Command::EditComment {
            unit,
            comment,
            text,
        } => coding::edit_comment(unit, comment, text, ctx, p),
        Command::DeleteComment { unit, comment } => coding::delete_comment(unit, comment, ctx, p),
        Command::SetDiscuss { unit, on } => coding::set_flag(unit, *on, ctx, p),

        Command::CreateNode {
            kind,
            name,
            parent,
            color,
            description,
        } => {
            let new = nodes::NewNode {
                kind: *kind,
                name,
                parent: parent.as_ref(),
                color: color.as_ref(),
                description: description.as_deref(),
            };
            nodes::create(&new, ctx, p)
        }
        Command::EditNode {
            id,
            name,
            description,
            color,
        } => {
            let change = nodes::NodeChange {
                name: name.as_deref(),
                description: description.as_deref(),
                color: color.as_ref(),
            };
            nodes::edit(id, &change, ctx, p)
        }
        Command::MoveNode { id, parent, before } => {
            nodes::move_to(id, parent.as_ref(), before.as_ref(), ctx, p)
        }
        Command::DeleteNode { id } => nodes::delete(id, ctx, p),
        Command::RestoreNode { id } => nodes::restore(id, ctx, p),
        Command::MergeCode { from, into } => nodes::merge(from, into, ctx, p),
        Command::UnmergeCode { id } => nodes::unmerge(id, ctx, p),
        Command::ImportCodebook { file } => nodes::import(file, ctx, p),

        Command::CreateCodebook { name, from } => books::create(name, from.as_ref(), ctx, p),
        Command::RenameCodebook { codebook, name } => books::rename(codebook, name, ctx, p),
        Command::LockCodebook { codebook, locked } => books::lock(codebook, *locked, ctx, p),
        Command::UseCodebook { codebook } => books::switch_to(codebook, ctx, p),
        Command::MergeCodebooks {
            a,
            b,
            name,
            choices,
        } => books::merge(a, b, name, choices, ctx, p),

        Command::PutSetup { setup } => put_setup(setup, ctx, p),
        Command::SetName { name } => set_name(name, ctx, p),
    }?;
    Ok(plan)
}

fn put_setup(setup: &Setup, ctx: &Context, p: &mut Plan) -> Result<()> {
    setup.validate(ctx.dataset.fields())?;
    if setup != ctx.setup {
        p.writes.push(Write::Setup(setup.clone()));
        p.affected = 1;
    }
    Ok(())
}

fn set_name(name: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    check_text("A coder name", name, 1, MAX_CODER_NAME, false)?;
    if name != ctx.mine.name.v {
        p.writes.push(Write::Name(name.to_owned()));
        p.affected = 1;
    }
    Ok(())
}

fn node(book: &mut CodebookRegs, n: NodeId) -> &mut NodeRegs {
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
