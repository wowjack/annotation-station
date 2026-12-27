//! Coding units and what comes with it: codes, the consensus, comments and flags. The
//! comments' threads are in [`crate::comments`].

use std::collections::{BTreeMap, BTreeSet};

use super::{Context, Plan, Write, fresh, live_code, unit};
use crate::codebooks;
use crate::comments::UnitComments;
use crate::error::{CoreError, Result};
use crate::format::coder::{CodeSet, Comment};
use crate::ids::{CodeId, CodebookId, CoderId, CommentId, UnitId};
use crate::merge::{Effective, coding_codebook};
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
        let written = regs.map(coding_codebook);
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
        set.retain(|c| !remove.contains(c) && eff.resolve(c).is_none_or(|r| !removed.contains(r)));
        let moves =
            written.as_ref().is_some_and(|w| w != &book) && stored.is_some_and(|c| !c.is_empty());
        if moves || (Some(&set) != stored && !(stored.is_none() && set.is_empty())) {
            p.writes
                .push(Write::Codes(u.clone(), book.clone(), CodeSet(set)));
            p.affected += 1;
        }
    }
    Ok(())
}

pub(super) fn set_consensus(
    units: &[UnitId],
    codes: &[CodeId],
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    units.iter().try_for_each(|u| unit(ctx, u))?;
    codes.iter().try_for_each(|c| live_code(ctx, c))?;
    let set: BTreeSet<CodeId> = codes.iter().cloned().collect();
    for u in units.iter().collect::<BTreeSet<_>>() {
        agree(eff, u, &set, p);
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
            agree(eff, u, set, p);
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
            agree(eff, &u.id, set, p);
        }
    }
    Ok(())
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
            || ctx.mine.units.values().any(|r| r.comments.contains_key(id))
    };
    let id = fresh(&ctx.entropy, CommentId::generate, taken)?;
    p.writes.push(Write::NewComment(
        u.clone(),
        id.clone(),
        text.to_owned(),
        thread,
    ));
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
        p.writes
            .push(Write::Comment(u.clone(), comment.clone(), edited));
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
    p.writes
        .push(Write::Comment(u.clone(), comment.clone(), deleted));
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
    let current = ctx
        .mine
        .units
        .get(u)
        .and_then(|r| r.discuss.as_ref())
        .is_some_and(|r| r.v);
    if current != on {
        p.writes.push(Write::Discuss(u.clone(), on));
        p.affected = 1;
    }
    Ok(())
}
