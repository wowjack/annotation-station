//! Leaving work and data out for everybody, and bringing it back (FORMATS §5.11 and §5.12).

use std::collections::BTreeSet;

use super::{Plan, Work, unit};
use crate::error::{CoreError, Result};
use crate::format::batch::Batch;
use crate::format::coder::{CoderDoc, Comment, CommentedOn, RowVersion, UnitRegs};
use crate::ids::{CoderId, CommentId, UnitId};
use crate::merge::{LeftOut, Out, Won};
use crate::model::Reg;
use crate::recheck;

/// Lets work or data count no more, or again if `out` is false.
pub(super) fn leave_out(what: &Work, out: bool, p: &mut Plan) -> Result<()> {
    let data = &p.session.project().data;
    let rulings = p.session.rulings();
    match what {
        Work::Coder { coder } => {
            let (doc, left_out) = work_of(coder, p)?;
            // What shows nowhere cannot be left out, nor does it come back.
            let counts = |unit: &UnitId| p.session.dataset().unit(unit).is_some();
            let comments = doc.comments_on().filter(|(on, _)| match on {
                CommentedOn::Unit { unit } => counts(unit),
                CommentedOn::Node { .. } => true,
            });
            let comments = comments.flat_map(|(_, comments)| comments);
            let comments = comments.filter(|(_, c)| !c.v.deleted);
            let units = (doc.units.iter()).filter(|(id, _)| counts(id));
            let (until, affected) = if out {
                let units = units.filter_map(|(id, regs)| Some((id, said(regs, p).max()?)));
                let on_units = units
                    .filter(|(id, t)| left_out.on_unit(id, *t).is_none())
                    .map(|(_, t)| t);
                let comments = comments
                    .filter(|(id, c)| left_out.comment(id, c.t).is_none())
                    .map(|(_, c)| c.t);
                let stamps: Vec<u64> = on_units.chain(comments).collect();
                // Up to the last thing that counts: what they did elsewhere and is not here yet is
                // for whoever sees it to decide.
                (stamps.iter().max().copied(), stamps.len())
            } else {
                let with_all = |out: &Option<Out>| matches!(out, Some(Out::WithAll(_)));
                let units = units.filter(|(id, regs)| {
                    let mut outs = said(regs, p).map(|t| left_out.on_unit(id, t));
                    outs.any(|out| with_all(&out))
                });
                let comments = comments.filter(|(id, c)| with_all(&left_out.comment(id, c.t)));
                let is_out = left_out.all.as_ref().is_some_and(|all| all.v > 0);
                (is_out.then_some(0), units.count() + comments.count())
            };
            if let Some(until) = until {
                p.mine.left_out_mut(coder).all = p.now(until);
                p.affected = affected;
            }
        }
        Work::Codings { coder, units } => {
            let (doc, left_out) = work_of(coder, p)?;
            for u in p.units(units)? {
                let regs = doc.units.get(u);
                let stamps = regs.into_iter().flat_map(|regs| said(regs, p));
                let until = if out {
                    stamps.max().filter(|t| left_out.on_unit(u, *t).is_none())
                } else {
                    comes_back(stamps.filter_map(|t| left_out.on_unit(u, t)), coder)?
                };
                if let Some(until) = until {
                    let left_out = p.mine.left_out_mut(coder);
                    left_out.units.insert(u.clone(), p.at.reg(until));
                    p.affected += 1;
                }
            }
        }
        Work::Comments { coder, comments } => {
            let (doc, left_out) = work_of(coder, p)?;
            for id in comments.iter().collect::<BTreeSet<_>>() {
                let t = comment_of(doc, id, p)?.t;
                let is_out = left_out.comment(id, t);
                let until = match out {
                    true => is_out.is_none().then_some(t),
                    false => comes_back(is_out.into_iter(), coder)?,
                };
                if let Some(until) = until {
                    let left_out = p.mine.left_out_mut(coder);
                    left_out.comments.insert(id.clone(), p.at.reg(until));
                    p.affected += 1;
                }
            }
        }
        Work::Units { units } => {
            units.iter().try_for_each(|u| known(p, u))?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                let batch = match (out, data.version(u, rulings)) {
                    // It comes back as the version it is now.
                    (true, Some(batch)) => batch.id.clone(),
                    (true, None) | (false, Some(_)) => continue,
                    (false, None) => {
                        let there = data.chosen(u, rulings).is_some();
                        let ruling = rulings.units.get(u).filter(|_| there);
                        let ruling = ruling.ok_or_else(|| {
                            CoreError::invalid_request(format!(
                                "the unit {u} came with an import that is left out; bring that back first"
                            ))
                        })?;
                        ruling.v.batch.clone()
                    }
                };
                let version = RowVersion {
                    batch,
                    counts: !out,
                };
                p.mine.rows.insert(u.clone(), p.at.reg(version));
                p.affected += 1;
            }
        }
        Work::Batch { batch: id } => {
            let batch = data.batch(id);
            let batch = batch
                .ok_or_else(|| CoreError::invalid_request(format!("there is no import {id}")))?;
            if rulings.counts(batch) == out {
                count_batch(batch, !out, p);
            }
        }
    }
    Ok(())
}

/// Lets a batch count, or not. Units that I have coded can have other values then.
fn count_batch(batch: &Batch, counts: bool, p: &mut Plan) {
    p.mine.batches.insert(batch.id.clone(), p.at.reg(counts));
    p.affected = batch.dataset.len();
    let mut after = p.session.rulings().clone();
    let ruling = Won {
        t: u64::MAX,
        by: p.before.coder.clone(),
        v: counts,
    };
    after.batches.insert(batch.id.clone(), ruling);
    let data = &p.session.project().data;
    let before = |unit: &UnitId| data.last_chosen(unit, p.session.rulings());
    let changed = recheck::changed_values(p.before, data, before, &after);
    for (unit, batch) in changed {
        p.mine.unit_mut(&unit).noticed = p.now(batch);
    }
}

/// Up to when something is left out to bring it back, if it is left out alone; an error if everything
/// else would have to come back.
fn comes_back(outs: impl Iterator<Item = Out>, coder: &CoderId) -> Result<Option<u64>> {
    let outs: Vec<Out> = outs.collect();
    let alone = outs.iter().any(|out| matches!(out, Out::Alone(_)));
    if alone || outs.is_empty() {
        return Ok(alone.then_some(0));
    }
    Err(CoreError::invalid_request(format!(
        "everything {coder} had done is left out; bring back all of it"
    ))
    .with("coder", coder))
}

/// A coder's document, and what of it is left out.
fn work_of<'a>(coder: &CoderId, p: &Plan<'a>) -> Result<(&'a CoderDoc, &'a LeftOut)> {
    let doc = p.session.project().coders.get(coder);
    let state = p.effective().coders.get(coder);
    doc.zip(state)
        .map(|(doc, state)| (doc, &state.left_out))
        .ok_or_else(|| CoreError::unknown_coder(coder))
}

/// A comment that is not deleted, on something that counts.
fn comment_of<'a>(doc: &'a CoderDoc, id: &CommentId, p: &Plan) -> Result<&'a Reg<Comment>> {
    let there = doc.comment(id).filter(|(_, c)| !c.v.deleted);
    let (on, comment) = there.ok_or_else(|| {
        CoreError::invalid_request(format!("there is no comment {id} by {}", doc.coder))
    })?;
    if let CommentedOn::Unit { unit: u } = &on {
        unit(p, u)?;
    }
    Ok(comment)
}

/// The stamps of the codes and of the flag of a unit, as far as they say anything.
fn said<'a>(regs: &'a UnitRegs, p: &Plan) -> impl Iterator<Item = u64> + use<'a> {
    let codes = regs.codes.as_ref().filter(|_| p.effective().is_coded(regs));
    let flag = regs.flag.as_ref().filter(|flag| flag.v);
    codes.map(|c| c.t).into_iter().chain(flag.map(|f| f.t))
}

/// A unit of the data, whether it counts or not.
fn known(p: &Plan, id: &UnitId) -> Result<()> {
    if p.session.project().data.all().unit(id).is_some() {
        Ok(())
    } else {
        Err(CoreError::unknown_unit(id))
    }
}
