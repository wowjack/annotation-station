//! Commands: one user action, one stamp (`crates/core/ARCHITECTURE.md` §6).
//!
//! A command is first turned into a [`Plan`] of register writes by a pure function of the
//! current state, which either rejects it or lists everything it will write. Only an
//! accepted plan is applied, so a command applies completely or not at all.

mod books;
mod coding;
mod comments;
mod left_out;
mod nodes;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::codebooks::MergeChoice;
use crate::data::Rulings;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::coder::{
    CodeSet, CodebookRegs, CoderDoc, Coding, Comment, CommentedOn, NodeRegs, RowVersion,
};
use crate::format::json::{double_option, exactly};
use crate::ids::{
    BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId, other_half,
};
use crate::merge::{Effective, coding_codebook};
use crate::model::{Color, Dataset, MAX_CODER_NAME, NodeKind, Reg, Stamp, check_text};
use crate::project::Project;
use crate::recheck::{self, CodeChange, News, Says};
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
    /// I looked at each of these units and nothing applies, or take that back. Units with codes
    /// of mine are left alone.
    SetNothingApplies {
        units: Vec<UnitId>,
        on: bool,
    },
    /// I looked again at those of these units that are to re-check, and my codes of them are still
    /// right, or take that back.
    SetChecked {
        units: Vec<UnitId>,
        on: bool,
    },
    /// A new comment of mine, starting a thread or answering one. Returns its id.
    AddComment {
        on: CommentedOn,
        text: String,
        /// The comment it answers; a reply to a reply answers that one's thread.
        #[serde(default)]
        #[cfg_attr(feature = "typegen", ts(optional))]
        reply_to: Option<CommentId>,
    },
    /// New text for a comment of mine.
    EditComment {
        comment: CommentId,
        text: String,
    },
    /// Takes a comment of mine away; its replies stay.
    DeleteComment {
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
    /// Restores a deleted node with everything that was deleted along with it.
    RestoreNode {
        id: NodeId,
    },
    /// From now on, `from`'s codings count as `into`'s, or for groups, what is in `from` shows in
    /// `into`.
    MergeNode {
        from: NodeId,
        into: NodeId,
    },
    UnmergeNode {
        id: NodeId,
    },
    /// What the columns of the data are for, for everybody.
    PutSetup {
        setup: Setup,
    },
    /// Whether units are coded independently, for everybody.
    SetIndependent {
        on: bool,
    },
    /// The consensus of each unit becomes `codes`, none of them where nothing applies; `null`
    /// clears it.
    SetConsensus {
        units: Vec<UnitId>,
        #[serde(deserialize_with = "exactly")]
        codes: Option<Vec<CodeId>>,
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
    /// Work or data that does not count from now on, for everybody.
    LeaveOut {
        what: Work,
    },
    /// It counts again.
    BringBack {
        what: Work,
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
    /// Offers a codebook to nobody any more. Everything made with it stays.
    DeleteCodebook {
        codebook: CodebookId,
    },
    RestoreCodebook {
        codebook: CodebookId,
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

/// What can be left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Work {
    /// Everything a coder has done so far: codings, flags and comments.
    Coder { coder: CoderId },
    /// A coder's codes of these units, and their flags on them.
    Codings { coder: CoderId, units: Vec<UnitId> },
    Comments {
        coder: CoderId,
        comments: Vec<CommentId>,
    },
    /// Units with everything about them.
    Units { units: Vec<UnitId> },
    /// All units that were added together.
    Batch { batch: BatchId },
}

/// One register to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// My coding of a unit and the codebook it was made with.
    Codes(UnitId, CodebookId, Coding),
    /// I last looked at a unit then, though its codes are written now.
    Coded(UnitId, u64),
    /// I find my coding right as it is, or take that back.
    Checked(UnitId, bool),
    /// I learn that the unit is as this batch has it.
    NoticedUnit(UnitId, BatchId),
    /// I learn of a change of a code, which was written at this stamp, or is now.
    Noticed(CodeId, CodeChange, Option<u64>),
    /// A comment of mine posted now, with its text and thread.
    NewComment(CommentedOn, CommentId, String, Option<CommentId>),
    /// A comment of mine changed: edited or deleted.
    Comment(CommentedOn, CommentId, Comment),
    Discuss(UnitId, bool),
    Name(String),
    Uses(CodebookId),
    Setup(Setup),
    /// Whether units are coded independently.
    Independent(bool),
    /// Which version of a unit counts, if it does.
    Row(UnitId, RowVersion),
    /// Whether a batch counts.
    Batch(BatchId, bool),
    LeftOut(CoderId, LeftOutWrite),
    Book(CodebookId, BookWrite),
}

/// One register of what is left out of a coder's work, to write: up to which stamp, 0 for
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOutWrite {
    All(u64),
    Unit(UnitId, u64),
    Comment(CommentId, u64),
}

/// One register of a codebook to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookWrite {
    Name(String),
    From(Vec<CodebookId>),
    Deleted(bool),
    Locked(bool),
    RootChildren(Vec<NodeId>),
    Consensus(UnitId, Coding),
    Node(NodeId, NodeWrite),
    /// Registers copied from another codebook, with the stamps they had there.
    Copy(NodeId, Box<NodeRegs>),
    CopyRootChildren(Reg<Vec<NodeId>>),
}

/// One register of a node to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeWrite {
    /// I made it.
    Made,
    Name(String),
    Description(String),
    Color(Option<Color>),
    Parent(Option<GroupId>),
    Deleted(bool),
    MergedInto(Option<NodeId>),
    Children(Vec<NodeId>),
}

/// What a command will do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The codebook whose registers [`Plan::book`] and [`Plan::node`] write.
    codebook: CodebookId,
    pub writes: Vec<Write>,
    /// Ids of nodes the command creates.
    pub created: Vec<String>,
    /// How many units or nodes it changes; 1 for a name or the setup.
    pub affected: usize,
}

impl Plan {
    fn book(&mut self, write: BookWrite) {
        self.writes.push(Write::Book(self.codebook.clone(), write));
    }

    fn node(&mut self, id: &NodeId, write: NodeWrite) {
        self.book(BookWrite::Node(id.clone(), write));
    }

    /// I know of a change of a code as I make it, but it is news about what I coded before.
    fn noticed(&mut self, ctx: &Context, id: &NodeId, change: CodeChange) {
        if let Some(code) = id.as_code()
            && self.codebook == ctx.mine.uses()
        {
            if matches!(change, CodeChange::Merged | CodeChange::Deleted) {
                self.learned(recheck::known(ctx.mine, [code.clone()].into_iter()));
            }
            self.writes.push(Write::Noticed(code.clone(), change, None));
        }
    }

    fn learned(&mut self, of: Vec<Says>) {
        let of = of.into_iter();
        self.writes
            .extend(of.map(|(code, change, t)| Write::Noticed(code, change, Some(t))));
    }

    fn left_out(&mut self, coder: &CoderId, write: LeftOutWrite) {
        self.writes.push(Write::LeftOut(coder.clone(), write));
    }
}

/// What the state looks like to a command.
pub struct Context<'a> {
    pub project: &'a Project,
    /// What the coders decided about units and batches.
    pub rulings: &'a Rulings,
    /// The units that count by that.
    pub dataset: &'a Dataset,
    pub effective: &'a Effective,
    pub mine: &'a CoderDoc,
    /// The setup that counts now.
    pub setup: &'a Setup,
    /// See [`crate::view::engine::Context::search_text`].
    pub search_text: &'a [String],
    pub to_recheck: &'a BTreeSet<UnitId>,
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

    /// The codes I last gave a unit, as stored, and the codebook that was with; `None` if I have
    /// not coded it or my coding is left out.
    fn my_coding(&self, unit: &UnitId) -> Option<(&BTreeSet<CodeId>, CodebookId)> {
        let regs = self.mine.units.get(unit)?;
        let coding = regs.codes.as_ref()?;
        let me = self.effective.coders.get(&self.mine.coder)?;
        if me.left_out.on_unit(unit, coding.t).is_some() {
            return None;
        }
        let CodeSet(codes) = coding.v.as_ref()?;
        Some((codes, coding_codebook(regs)))
    }

    /// What I learned of, for what I coded with the codebook that `state` is seen through.
    fn news<'b>(&'b self, state: &'b Effective) -> Option<News<'b>> {
        let data = &self.project.data;
        News::of(self.mine, state, self.dataset, data, self.rulings)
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
    [entropy.to_owned(), other_half(entropy)]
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
        Command::SetNothingApplies { units, on } => coding::set_nothing_applies(units, *on, ctx, p),
        Command::SetChecked { units, on } => coding::set_checked(units, *on, ctx, p),
        Command::SetConsensus { units, codes } => {
            coding::set_consensus(units, codes.as_deref(), ctx, p)
        }
        Command::AcceptCoder { units, coder } => coding::accept_coder(units, coder, ctx, p),
        Command::AcceptUnanimous { scope } => coding::accept_unanimous(scope, ctx, p),
        Command::AddComment { on, text, reply_to } => {
            comments::add(on, text, reply_to.as_ref(), ctx, p)
        }
        Command::EditComment { comment, text } => comments::edit(comment, text, ctx, p),
        Command::DeleteComment { comment } => comments::delete(comment, ctx, p),
        Command::SetDiscuss { unit, on } => coding::set_flag(unit, *on, ctx, p),
        Command::LeaveOut { what } => left_out::leave_out(what, ctx, p),
        Command::BringBack { what } => left_out::bring_back(what, ctx, p),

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
        Command::MergeNode { from, into } => nodes::merge(from, into, ctx, p),
        Command::UnmergeNode { id } => nodes::unmerge(id, ctx, p),
        Command::ImportCodebook { file } => nodes::import(file, ctx, p),

        Command::CreateCodebook { name, from } => books::create(name, from.as_ref(), ctx, p),
        Command::RenameCodebook { codebook, name } => books::rename(codebook, name, ctx, p),
        Command::LockCodebook { codebook, locked } => books::lock(codebook, *locked, ctx, p),
        Command::DeleteCodebook { codebook } => books::delete(codebook, ctx, p),
        Command::RestoreCodebook { codebook } => books::restore(codebook, ctx, p),
        Command::UseCodebook { codebook } => books::switch_to(codebook, ctx, p),
        Command::MergeCodebooks {
            a,
            b,
            name,
            choices,
        } => books::merge(a, b, name, choices, ctx, p),

        Command::PutSetup { setup } => put_setup(setup, ctx, p),
        Command::SetIndependent { on } => {
            set_independent(*on, ctx, p);
            Ok(())
        }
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

fn set_independent(on: bool, ctx: &Context, p: &mut Plan) {
    if on != ctx.effective.is_independent() {
        p.writes.push(Write::Independent(on));
        p.affected = 1;
    }
}

fn set_name(name: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    check_text("A coder name", name, 1, MAX_CODER_NAME, false)?;
    if name != ctx.mine.name.v {
        p.writes.push(Write::Name(name.to_owned()));
        p.affected = 1;
    }
    Ok(())
}

/// Applies planned writes to the current coder's document, all with one stamp.
pub fn apply(writes: Vec<Write>, at: Stamp, doc: &mut CoderDoc) {
    if !writes.is_empty() {
        doc.goes_on(at);
    }
    for write in writes {
        match write {
            Write::Codes(unit, book, coding) => {
                let regs = doc.units.entry(unit).or_default();
                regs.codes = Some(at.reg(coding));
                regs.codebook = Some(at.reg(book));
            }
            Write::Coded(unit, t) => {
                doc.units.entry(unit).or_default().coded = Some(at.reg(t));
            }
            Write::Checked(unit, right) => {
                doc.units.entry(unit).or_default().checked = Some(at.reg(right));
            }
            Write::NoticedUnit(unit, batch) => {
                doc.units.entry(unit).or_default().noticed = Some(at.reg(batch));
            }
            Write::Noticed(code, change, of) => {
                let regs = doc.noticed.entry(code).or_default();
                change.notice(regs, at.reg(of.unwrap_or(at.t)));
            }
            Write::NewComment(on, id, text, reply_to) => {
                let comment = Comment {
                    text,
                    reply_to,
                    posted: at.t,
                    deleted: false,
                };
                comments_on(doc, on).insert(id, at.reg(comment));
            }
            Write::Comment(on, id, comment) => {
                comments_on(doc, on).insert(id, at.reg(comment));
            }
            Write::Discuss(unit, on) => {
                doc.units.entry(unit).or_default().discuss = Some(at.reg(on));
            }
            Write::Name(name) => doc.name = at.reg(name),
            Write::Uses(book) => doc.uses = Some(at.reg(book)),
            Write::Setup(setup) => doc.setup = Some(at.reg(setup)),
            Write::Independent(on) => doc.independent = Some(at.reg(on)),
            Write::Row(unit, version) => {
                doc.rows.insert(unit, at.reg(version));
            }
            Write::Batch(batch, counts) => {
                doc.batches.insert(batch, at.reg(counts));
            }
            Write::LeftOut(coder, write) => {
                let regs = doc.left_out.entry(coder).or_default();
                match write {
                    LeftOutWrite::All(until) => regs.all = Some(at.reg(until)),
                    LeftOutWrite::Unit(unit, until) => {
                        regs.units.insert(unit, at.reg(until));
                    }
                    LeftOutWrite::Comment(id, until) => {
                        regs.comments.insert(id, at.reg(until));
                    }
                }
            }
            Write::Book(id, write) => {
                let book = doc.codebooks.entry(id).or_default();
                apply_to_book(write, at, &doc.coder, book);
            }
        }
    }
}

fn comments_on(doc: &mut CoderDoc, on: CommentedOn) -> &mut BTreeMap<CommentId, Reg<Comment>> {
    match on {
        CommentedOn::Unit { unit } => &mut doc.units.entry(unit).or_default().comments,
        CommentedOn::Node { node } => doc.code_comments.entry(node).or_default(),
    }
}

fn apply_to_book(write: BookWrite, at: Stamp, me: &CoderId, book: &mut CodebookRegs) {
    match write {
        BookWrite::Name(name) => book.name = Some(at.reg(name)),
        BookWrite::From(from) => book.from = Some(at.reg(from)),
        BookWrite::Deleted(on) => book.deleted = Some(at.reg(on)),
        BookWrite::Locked(on) => book.locked = Some(at.reg(on)),
        BookWrite::RootChildren(order) => book.root_children = Some(at.reg(order)),
        BookWrite::Consensus(unit, coding) => {
            book.consensus.insert(unit, at.reg(coding));
        }
        BookWrite::Copy(id, regs) => {
            book.nodes.insert(id, regs.written_in(at.copy));
        }
        BookWrite::CopyRootChildren(order) => {
            book.root_children = Some(Reg {
                c: at.copy,
                ..order
            });
        }
        BookWrite::Node(id, write) => {
            let node = book.nodes.entry(id).or_default();
            match write {
                NodeWrite::Made => node.made = Some(at.reg(me.clone())),
                NodeWrite::Name(name) => node.name = Some(at.reg(name)),
                NodeWrite::Description(text) => node.description = Some(at.reg(text)),
                NodeWrite::Color(color) => node.color = Some(at.reg(color)),
                NodeWrite::Parent(group) => node.parent = Some(at.reg(group)),
                NodeWrite::Deleted(on) => node.deleted = Some(at.reg(on)),
                NodeWrite::MergedInto(into) => node.merged_into = Some(at.reg(into)),
                NodeWrite::Children(order) => node.children = Some(at.reg(order)),
            }
        }
    }
}
