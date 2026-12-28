//! Coding units and what comes with it: codes, whether they are still right, the consensus and
//! flags.

use std::collections::{BTreeMap, BTreeSet};

use super::{BookWrite, Context, Plan, Write, live_code, unit};
use crate::codebooks;
use crate::error::{CoreError, Result};
use crate::format::coder::CodeSet;
use crate::ids::{CodeId, CodebookId, CoderId, UnitId};
use crate::merge::Effective;
use crate::model::Unit;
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

pub(super) fn set_checked(units: &[UnitId], on: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    units.iter().try_for_each(|u| unit(ctx, u))?;
    let Some(news) = ctx.news(ctx.effective) else {
        return Ok(());
    };
    for u in units.iter().collect::<BTreeSet<_>>() {
        let Some((coded, seen)) = news.seen(u) else {
            continue;
        };
        let changes = if on {
            news.is_any(u, seen)
        } else {
            seen > coded && news.is_any(u, coded)
        };
        if changes {
            p.writes.push(Write::Checked(u.clone(), on));
            p.affected += 1;
        }
    }
    Ok(())
}

/// Refuses a unit about which others said what I am not to know yet: nobody can agree to that.
fn not_withheld(ctx: &Context, id: &UnitId) -> Result<()> {
    unit(ctx, id)?;
    if ctx.effective.withholds(id, Some(&ctx.mine.coder)) {
        return Err(CoreError::invalid_request(format!(
            "units are coded independently; code {id} before you decide on its consensus"
        ))
        .with("unit", id));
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
    units.iter().try_for_each(|u| not_withheld(ctx, u))?;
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
    units.iter().try_for_each(|u| not_withheld(ctx, u))?;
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
        to_recheck: ctx.to_recheck,
    };
    let in_scope = engine::scope_units(scope, &view_context)?;
    let shown = |u: &&&Unit| !eff.withholds(&u.id, Some(&ctx.mine.coder));
    for u in in_scope.values().filter(shown) {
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

pub(super) fn set_flag(u: &UnitId, on: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    unit(ctx, u)?;
    let me = ctx.effective.coders.get(&ctx.mine.coder);
    if me.is_some_and(|s| s.discuss.contains(u)) != on {
        p.writes.push(Write::Discuss(u.clone(), on));
        p.affected = 1;
    }
    Ok(())
}
