//! Coding units and what comes with it: codes, whether they are still right, the consensus and
//! flags.

use std::collections::{BTreeMap, BTreeSet};

use super::{Plan, live_code, unit};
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
    p: &mut Plan,
) -> Result<()> {
    let eff = p.effective();
    let units = p.units(units)?;
    let book = coding_with(p)?;
    add.iter().try_for_each(|c| live_code(p, c))?;
    let removed: BTreeSet<&CodeId> = remove.iter().filter_map(|c| eff.resolve(c)).collect();
    let mut states: BTreeMap<CodebookId, Effective> = BTreeMap::new();
    for u in units {
        let (stored, written) = p.my_coding(u).unzip();
        let moves = written.as_ref().is_some_and(|w| w != &book);
        // Codes written with another codebook become those of mine first; codes mine
        // does not have are dropped (the coder was shown which).
        let mut set: BTreeSet<CodeId> = match (stored, written) {
            (Some(codes), Some(w)) if moves => {
                let from = states.entry(w);
                let from = from.or_insert_with_key(|id| p.session.effective_of(id));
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
            p.mine.code(u, &book, coding, p.at);
            p.affected += 1;
        }
    }
    Ok(())
}

/// The codebook I code with, unless another one is shown: a coding is made with what one sees.
fn coding_with(p: &Plan) -> Result<CodebookId> {
    let book = p.before.uses();
    if p.effective().codebook == book {
        Ok(book)
    } else {
        Err(
            CoreError::invalid_request("units can only be coded with the codebook you code with")
                .with("codebook", &p.effective().codebook),
        )
    }
}

pub(super) fn set_nothing_applies(units: &[UnitId], on: bool, p: &mut Plan) -> Result<()> {
    let units = p.units(units)?;
    let book = coding_with(p)?;
    let me = p.effective().coders.get(&p.before.coder);
    for u in units {
        let codes = me.and_then(|s| s.codes.get(u));
        let to_review = me.is_some_and(|s| s.elsewhere.contains_key(u));
        let changes = if on {
            codes.is_none() && !to_review
        } else {
            codes.is_some_and(BTreeSet::is_empty)
        };
        if changes {
            let coding = on.then(CodeSet::default);
            p.mine.code(u, &book, coding, p.at);
            p.affected += 1;
        }
    }
    Ok(())
}

pub(super) fn set_checked(units: &[UnitId], on: bool, p: &mut Plan) -> Result<()> {
    let units = p.units(units)?;
    let Some(news) = p.news(p.effective()) else {
        return Ok(());
    };
    for u in units {
        let Some((coded, seen)) = news.seen(u) else {
            continue;
        };
        let changes = if on {
            news.is_any(u, seen)
        } else {
            seen > coded && news.is_any(u, coded)
        };
        if changes {
            p.mine.unit_mut(u).checked = p.now(on);
            p.affected += 1;
        }
    }
    Ok(())
}

/// Refuses a unit about which others said what I am not to know yet: nobody can agree to that.
fn not_withheld(p: &Plan, id: &UnitId) -> Result<()> {
    unit(p, id)?;
    if p.effective().withholds(id, Some(&p.before.coder)) {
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
    p: &mut Plan,
) -> Result<()> {
    let eff = p.effective();
    units.iter().try_for_each(|u| not_withheld(p, u))?;
    let mut listed = codes.into_iter().flatten();
    listed.try_for_each(|c| live_code(p, c))?;
    let agreed: Option<BTreeSet<CodeId>> = codes.map(|c| c.iter().cloned().collect());
    for u in units.iter().collect::<BTreeSet<_>>() {
        agree(eff, u, agreed.as_ref(), p);
    }
    Ok(())
}

pub(super) fn accept_coder(units: &[UnitId], coder: &CoderId, p: &mut Plan) -> Result<()> {
    let eff = p.effective();
    units.iter().try_for_each(|u| not_withheld(p, u))?;
    let theirs = eff
        .coders
        .get(coder)
        .ok_or_else(|| CoreError::unknown_coder(coder))?;
    for u in units.iter().collect::<BTreeSet<_>>() {
        if let Some(set) = theirs.codes.get(u) {
            agree(eff, u, Some(set), p);
        }
    }
    Ok(())
}

pub(super) fn accept_unanimous(scope: &Scope, p: &mut Plan) -> Result<()> {
    let eff = p.effective();
    let in_scope = engine::scope_units(scope, &p.session.view_context())?;
    let shown = |u: &&&Unit| !eff.withholds(&u.id, Some(&p.before.coder));
    for u in in_scope.values().filter(shown) {
        if let Some(set) = eff.unanimous(&u.id) {
            agree(eff, &u.id, Some(set), p);
        }
    }
    Ok(())
}

/// Plans `codes` as the consensus of a unit, or none for `None`, unless that already is so.
fn agree(eff: &Effective, unit: &UnitId, codes: Option<&BTreeSet<CodeId>>, p: &mut Plan) {
    if eff.consensus.get(unit).map(|c| &c.v) != codes {
        let coding = codes.cloned().map(CodeSet);
        let coding = p.at.reg(coding);
        p.book().consensus.insert(unit.clone(), coding);
        p.affected += 1;
    }
}

pub(super) fn set_flag(u: &UnitId, on: bool, p: &mut Plan) -> Result<()> {
    unit(p, u)?;
    let me = p.effective().coders.get(&p.before.coder);
    if me.is_some_and(|s| s.discuss.contains(u)) != on {
        p.mine.unit_mut(u).discuss = p.now(on);
        p.affected = 1;
    }
    Ok(())
}
