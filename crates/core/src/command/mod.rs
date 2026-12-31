//! Commands: one user action, one stamp (`crates/core/ARCHITECTURE.md` §6).
//!
//! A command is worked out as a [`Plan`], which has a copy of my document with everything written in
//! it. Only that of an accepted command takes the place of my document, so a command applies
//! completely or not at all.

mod books;
mod coding;
mod comments;
mod left_out;
mod nodes;

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::codebooks::{MergeChoice, NodeSays};
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::coder::{CodeSet, CodebookRegs, CoderDoc, Comment, CommentedOn, Said};
use crate::format::json::{double_option, exactly};
use crate::ids::{BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId, fresh};
use crate::merge::{Effective, Won, coding_codebook};
use crate::model::{Color, MAX_CODER_NAME, NodeKind, Reg, Stamp, check_text};
use crate::recheck::{self, CodeChange, News};
use crate::session::Session;
use crate::setup::Setup;
use crate::view::Scope;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[cfg_attr(feature = "typegen", ts(optional_fields))]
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
    /// My flag on a unit.
    SetFlag {
        unit: UnitId,
        on: bool,
    },
    /// A new group or code at the end of `parent` (or the top level).
    CreateNode {
        kind: NodeKind,
        name: String,
        parent: Option<GroupId>,
        color: Option<Color>,
        description: Option<String>,
    },
    /// Changes the given members; `color: null` means inherit.
    EditNode {
        id: NodeId,
        name: Option<String>,
        description: Option<String>,
        #[serde(default, deserialize_with = "double_option")]
        color: Option<Option<Color>>,
    },
    /// Puts a node into `parent` (or the top level), before `before` or at the end.
    MoveNode {
        id: NodeId,
        parent: Option<GroupId>,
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
        #[cfg_attr(feature = "typegen", ts(optional = false))]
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
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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

/// A command as it is worked out.
pub struct Plan<'a> {
    /// The project as it is.
    session: &'a Session,
    /// My document as it is.
    before: &'a CoderDoc,
    /// My document with everything written in it.
    pub mine: CoderDoc,
    /// The stamp of all of that.
    at: Stamp,
    entropy: [u8; 16],
    /// The codebook that [`Plan::book`] and [`Plan::node`] write to.
    codebook: CodebookId,
    /// Ids of nodes the command creates.
    pub created: Vec<String>,
    /// How many units or nodes it changes; 1 for a name or the setup.
    pub affected: usize,
}

impl<'a> Plan<'a> {
    fn effective(&self) -> &'a Effective {
        self.session.effective()
    }

    /// Whether anything is written.
    pub fn changes(&self) -> bool {
        &self.mine != self.before
    }

    fn now<T>(&self, v: T) -> Option<Reg<T>> {
        Some(self.at.reg(v))
    }

    fn book(&mut self) -> &mut CodebookRegs {
        self.mine.book_mut(&self.codebook)
    }

    fn node(&mut self, id: &NodeId, says: Said) {
        let says = self.at.reg(says);
        self.book().nodes.entry(id.clone()).or_default().put(says);
    }

    /// Writes what another codebook says about a node, with the stamps that has there.
    fn copy(&mut self, id: NodeId, says: NodeSays) {
        let c = self.at.copy;
        let says = says.into_values().map(|Won { t, v, .. }| Reg { c, t, v });
        self.book().nodes.insert(id, says.collect());
    }

    fn comment(&mut self, on: &CommentedOn, id: &CommentId, comment: Comment) {
        let comment = self.at.reg(comment);
        self.mine.comments_mut(on).insert(id.clone(), comment);
        self.affected = 1;
    }

    /// I know of a change of a code as I make it, but it is news about what I coded before.
    fn noticed(&mut self, id: &NodeId, change: CodeChange) {
        if let Some(code) = id.as_code()
            && self.codebook == self.before.uses()
        {
            let mut learned = Vec::new();
            if matches!(change, CodeChange::Merged | CodeChange::Deleted) {
                learned = recheck::known(self.before, [code.clone()].into_iter());
            }
            learned.push((code.clone(), change, self.at.t));
            recheck::learn(&mut self.mine, learned, self.at);
        }
    }

    /// A fresh id from either half of the entropy that nothing uses yet.
    fn fresh<T>(&self, make: impl Fn(&[u8; 16]) -> T, taken: impl Fn(&T) -> bool) -> Result<T> {
        fresh(&self.entropy, make, taken)
    }

    /// Each of these units once; an error if one of them does not count.
    fn units<'b>(&self, units: &'b [UnitId]) -> Result<BTreeSet<&'b UnitId>> {
        units.iter().try_for_each(|id| unit(self, id))?;
        Ok(units.iter().collect())
    }

    /// The state seen through `id`: the one at hand if it is that codebook.
    fn state(&self, id: &CodebookId) -> Cow<'a, Effective> {
        if &self.effective().codebook == id {
            Cow::Borrowed(self.effective())
        } else {
            Cow::Owned(self.session.effective_of(id))
        }
    }

    /// The codes I last gave a unit, as stored, and the codebook that was with; `None` if I have
    /// not coded it or my coding is left out.
    fn my_coding(&self, unit: &UnitId) -> Option<(&'a BTreeSet<CodeId>, CodebookId)> {
        let regs = self.before.units.get(unit)?;
        let coding = regs.codes.as_ref()?;
        let me = self.effective().coders.get(&self.before.coder)?;
        if me.left_out.on_unit(unit, coding.t).is_some() {
            return None;
        }
        let CodeSet(codes) = coding.v.as_ref()?;
        Some((codes, coding_codebook(regs)))
    }

    /// What I learned of, for what I coded with the codebook that `state` is seen through.
    fn news<'b>(&self, state: &'b Effective) -> Option<News<'b>>
    where
        'a: 'b,
    {
        let (session, data) = (self.session, &self.session.project().data);
        News::of(
            self.before,
            state,
            session.dataset(),
            data,
            session.rulings(),
        )
    }
}

/// Refuses to change a locked codebook.
fn unlocked(p: &Plan, id: &CodebookId) -> Result<()> {
    match p.effective().books.get(id) {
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

fn unit(p: &Plan, id: &UnitId) -> Result<()> {
    if p.session.dataset().unit(id).is_some() {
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

fn live_code(p: &Plan, code: &CodeId) -> Result<()> {
    if p.effective().is_live_code(code) {
        Ok(())
    } else {
        Err(not_live(code))
    }
}

fn live_node(p: &Plan, id: &NodeId) -> Result<()> {
    if p.effective().is_live(id) {
        Ok(())
    } else {
        Err(not_live(id))
    }
}

/// What `command` of the coder of `before` comes to, or why it is rejected.
pub fn plan<'a>(
    command: &Command,
    session: &'a Session,
    before: &'a CoderDoc,
    at: Stamp,
    entropy: [u8; 16],
) -> Result<Plan<'a>> {
    let mut plan = Plan {
        session,
        before,
        mine: before.clone(),
        at,
        entropy,
        codebook: session.effective().codebook.clone(),
        created: Vec::new(),
        affected: 0,
    };
    let p = &mut plan;
    match command {
        Command::SetCodes { units, add, remove } => coding::set_codes(units, add, remove, p),
        Command::SetNothingApplies { units, on } => coding::set_nothing_applies(units, *on, p),
        Command::SetChecked { units, on } => coding::set_checked(units, *on, p),
        Command::SetConsensus { units, codes } => coding::set_consensus(units, codes.as_deref(), p),
        Command::AcceptCoder { units, coder } => coding::accept_coder(units, coder, p),
        Command::AcceptUnanimous { scope } => coding::accept_unanimous(scope, p),
        Command::AddComment { on, text, reply_to } => comments::add(on, text, reply_to.as_ref(), p),
        Command::EditComment { comment, text } => comments::edit(comment, text, p),
        Command::DeleteComment { comment } => comments::delete(comment, p),
        Command::SetFlag { unit, on } => coding::set_flag(unit, *on, p),
        Command::LeaveOut { what } => left_out::leave_out(what, true, p),
        Command::BringBack { what } => left_out::leave_out(what, false, p),

        Command::CreateNode {
            kind,
            name,
            parent,
            color,
            description,
        } => {
            let (parent, color) = (parent.as_ref(), color.as_ref());
            nodes::create(*kind, name, parent, color, description.as_deref(), p)
        }
        Command::EditNode {
            id,
            name,
            description,
            color,
        } => {
            let (name, description) = (name.as_deref(), description.as_deref());
            nodes::edit(id, name, description, color.as_ref(), p)
        }
        Command::MoveNode { id, parent, before } => {
            nodes::move_to(id, parent.as_ref(), before.as_ref(), p)
        }
        Command::DeleteNode { id } => nodes::delete(id, p),
        Command::RestoreNode { id } => nodes::restore(id, p),
        Command::MergeNode { from, into } => nodes::merge(from, into, p),
        Command::UnmergeNode { id } => nodes::unmerge(id, p),
        Command::ImportCodebook { file } => nodes::import(file, p),

        Command::CreateCodebook { name, from } => books::create(name, from.as_ref(), p),
        Command::RenameCodebook { codebook, name } => books::rename(codebook, name, p),
        Command::LockCodebook { codebook, locked } => books::lock(codebook, *locked, p),
        Command::DeleteCodebook { codebook } => books::delete(codebook, p),
        Command::RestoreCodebook { codebook } => books::restore(codebook, p),
        Command::UseCodebook { codebook } => books::switch_to(codebook, p),
        Command::MergeCodebooks {
            a,
            b,
            name,
            choices,
        } => books::merge(a, b, name, choices, p),

        Command::PutSetup { setup } => {
            setup.validate(session.dataset().fields())?;
            let book = |setup: &Setup| Some(setup.codes.as_ref()?.codebook());
            let (before, now) = (book(session.setup().0), book(setup));
            if let Some(now) = now.filter(|now| before.as_ref() != Some(now)) {
                p.effective().known_book(&now)?;
            }
            if setup != session.setup().0 {
                p.mine.setup = p.now(setup.clone());
                p.affected = 1;
            }
            Ok(())
        }
        Command::SetIndependent { on } => {
            if *on != p.effective().is_independent() {
                p.mine.independent = p.now(*on);
                p.affected = 1;
            }
            Ok(())
        }
        Command::SetName { name } => {
            check_text("A coder name", name, 1, MAX_CODER_NAME, false)?;
            if name != &before.name.v {
                p.mine.name = at.reg(name.clone());
                p.affected = 1;
            }
            Ok(())
        }
    }?;
    Ok(plan)
}
