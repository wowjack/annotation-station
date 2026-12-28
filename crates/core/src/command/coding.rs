//! Coding units and what comes with it: codes, the consensus, comments and flags. The
//! comments' threads are in [`crate::comments`].

use std::collections::{BTreeMap, BTreeSet};

use super::{BookWrite, Context, Plan, Write, fresh, live_code, unit};
use crate::codebooks;
use crate::comments::UnitComments;
use crate::error::{CoreError, Result};
use crate::format::coder::{CodeSet, Comment};
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, UnitId};
use crate::merge::{CommentedOn, Effective};
use crate::model::{MAX_TEXT, check_text};
use crate::view::{Scope, engine};

pub(super) fn set_codes(
    units: &[UnitId],
    add: &[CodeId],
    remove: &[CodeId],
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    units.iter().try_for_each(|u| unit(ctx, u))?;
    let book = coding_with(ctx)?;
    add.iter().try_for_each(|c| live_code(ctx, c))?;
    let removed: BTreeSet<&CodeId> = remove.iter().filter_map(|c| eff.resolve(c)).collect();
    let mut states: BTreeMap<CodebookId, Effective> = BTreeMap::new();
    for u in units.iter().collect::<BTreeSet<_>>() {
        let (stored, written) = ctx.my_coding(u).unzip();
        let moves = written.as_ref().is_some_and(|w| w != &book);
        // Codes written with another codebook become those of mine first; codes mine
        // does not have are dropped (the coder was shown which).
        let mut set: BTreeSet<CodeId> = match (stored, written) {
            (Some(codes), Some(w)) if moves => {
                let from = states.entry(w).or_insert_with_key(ctx.through);
                codebooks::translate(codes, from, eff).codes
            }
            _ => stored.cloned().unwrap_or_default(),
        };
        set.extend(add.iter().cloned());
        set.retain(|c| !remove.contains(c) && eff.resolve(c).is_none_or(|r| !removed.contains(r)));
        // Without its last code a unit is not coded any more; where nothing applied before, it
        // still does not.
        let nothing_applied = stored.is_some_and(BTreeSet::is_empty);
        let coding = (nothing_applied || !set.is_empty()).then_some(set);
        if moves || coding.as_ref() != stored {
            let coding = coding.map(CodeSet);
            p.writes.push(Write::Codes(u.clone(), book.clone(), coding));
            p.affected += 1;
        }
    }
    Ok(())
}

/// The codebook I code with, unless another one is shown: a coding is made with what one sees.
fn coding_with(ctx: &Context) -> Result<CodebookId> {
    let book = ctx.mine.uses();
    if ctx.effective.codebook == book {
        Ok(book)
    } else {
        Err(
            CoreError::invalid_request("units can only be coded with the codebook you code with")
                .with("codebook", &ctx.effective.codebook),
        )
    }
}

pub(super) fn set_nothing_applies(
    units: &[UnitId],
    on: bool,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    units.iter().try_for_each(|u| unit(ctx, u))?;
    let book = coding_with(ctx)?;
    let me = ctx.effective.coders.get(&ctx.mine.coder);
    for u in units.iter().collect::<BTreeSet<_>>() {
        let codes = me.and_then(|s| s.codes.get(u));
        let to_review = me.is_some_and(|s| s.elsewhere.contains_key(u));
        let changes = if on {
            codes.is_none() && !to_review
        } else {
            codes.is_some_and(BTreeSet::is_empty)
        };
        if changes {
            let coding = on.then(CodeSet::default);
            p.writes.push(Write::Codes(u.clone(), book.clone(), coding));
            p.affected += 1;
        }
    }
    Ok(())
}

pub(super) fn set_consensus(
    units: &[UnitId],
    codes: Option<&[CodeId]>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    units.iter().try_for_each(|u| unit(ctx, u))?;
    let mut listed = codes.into_iter().flatten();
    listed.try_for_each(|c| live_code(ctx, c))?;
    let agreed: Option<BTreeSet<CodeId>> = codes.map(|c| c.iter().cloned().collect());
    for u in units.iter().collect::<BTreeSet<_>>() {
        agree(eff, u, agreed.as_ref(), p);
    }
    Ok(())
}

pub(super) fn accept_coder(
    units: &[UnitId],
    coder: &CoderId,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    units.iter().try_for_each(|u| unit(ctx, u))?;
    let theirs = eff.coders.get(coder).ok_or_else(|| {
        CoreError::invalid_request(format!("there is no coder {coder}")).with("coder", coder)
    })?;
    for u in units.iter().collect::<BTreeSet<_>>() {
        if let Some(set) = theirs.codes.get(u) {
            agree(eff, u, Some(set), p);
        }
    }
    Ok(())
}

pub(super) fn accept_unanimous(scope: &Scope, ctx: &Context, p: &mut Plan) -> Result<()> {
    let eff = ctx.effective;
    let view_context = engine::Context {
        dataset: ctx.dataset,
        effective: eff,
        me: Some(&ctx.mine.coder),
        search_text: ctx.search_text,
    };
    for u in engine::scope_units(scope, &view_context)?.values() {
        if let Some(set) = eff.unanimous(&u.id) {
            agree(eff, &u.id, Some(set), p);
        }
    }
    Ok(())
}

/// Plans `codes` as the consensus of a unit, or none for `None`, unless that already is so.
fn agree(eff: &Effective, unit: &UnitId, codes: Option<&BTreeSet<CodeId>>, p: &mut Plan) {
    if eff.consensus.get(unit).map(|c| &c.codes) != codes {
        let coding = codes.cloned().map(CodeSet);
        p.book(BookWrite::Consensus(unit.clone(), coding));
        p.affected += 1;
    }
}

pub(super) fn add_comment(
    u: &UnitId,
    text: &str,
    reply_to: Option<&CommentId>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    unit(ctx, u)?;
    check_text("A comment", text, 1, MAX_TEXT, true)?;
    let on_unit = UnitComments::new(eff, u);
    let thread = reply_to
        .map(|id| {
            on_unit.thread_of_reply_to(id).ok_or_else(|| {
                CoreError::invalid_request(format!(
                    "there is no comment {id} on this unit to answer"
                ))
            })
        })
        .transpose()?;
    let taken = |id: &CommentId| {
        eff.coders
            .values()
            .any(|s| s.comments.values().any(|c| c.contains_key(id)))
            || ctx.mine.comments().any(|(mine, _)| mine == id)
    };
    let id = fresh(&ctx.entropy, CommentId::generate, taken)?;
    let on = CommentedOn::Unit { unit: u.clone() };
    p.writes
        .push(Write::NewComment(on, id.clone(), text.to_owned(), thread));
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

pub(super) fn edit_comment(
    u: &UnitId,
    comment: &CommentId,
    text: &str,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    unit(ctx, u)?;
    check_text("A comment", text, 1, MAX_TEXT, true)?;
    let c = my_comment(ctx, u, comment)?;
    if c.text != text {
        let edited = Comment {
            text: text.to_owned(),
            ..c.clone()
        };
        let on = CommentedOn::Unit { unit: u.clone() };
        p.writes.push(Write::Comment(on, comment.clone(), edited));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn delete_comment(
    u: &UnitId,
    comment: &CommentId,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    unit(ctx, u)?;
    let c = my_comment(ctx, u, comment)?;
    let deleted = Comment {
        text: String::new(),
        deleted: true,
        ..c.clone()
    };
    let on = CommentedOn::Unit { unit: u.clone() };
    p.writes.push(Write::Comment(on, comment.clone(), deleted));
    p.affected = 1;
    Ok(())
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

pub(super) fn set_flag(u: &UnitId, on: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    unit(ctx, u)?;
    let me = ctx.effective.coders.get(&ctx.mine.coder);
    if me.is_some_and(|s| s.discuss.contains(u)) != on {
        p.writes.push(Write::Discuss(u.clone(), on));
        p.affected = 1;
    }
    Ok(())
}
