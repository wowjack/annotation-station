//! Leaving work and data out for everybody, and bringing it back (FORMATS §5.11 and §5.12).

use std::collections::BTreeSet;

use super::{Context, LeftOutWrite, Plan, Work, Write, unit};
use crate::error::{CoreError, Result};
use crate::format::batch::Batch;
use crate::format::coder::{CoderDoc, Comment, RowVersion, UnitRegs};
use crate::ids::{CoderId, CommentId, UnitId};
use crate::merge::{LeftOut, Out, Won};
use crate::model::Reg;
use crate::recheck;

pub(super) fn leave_out(what: &Work, ctx: &Context, p: &mut Plan) -> Result<()> {
    let data = &ctx.project.data;
    match what {
        Work::Coder { coder } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            let units = (doc.units.iter()).filter_map(|(id, regs)| Some((id, regs.said()?)));
            let on_units: Vec<u64> = units
                .filter(|(id, t)| left_out.on_unit(id, *t).is_none())
                .map(|(_, t)| t)
                .collect();
            let comments: Vec<u64> = (doc.comments())
                .filter(|(id, c)| !c.v.deleted && left_out.comment(id, c.t).is_none())
                .map(|(_, c)| c.t)
                .collect();
            // Up to the last thing that counts: what they did elsewhere and is not here yet is
            // for whoever sees it to decide.
            if let Some(last) = on_units.iter().chain(&comments).max() {
                p.left_out(coder, LeftOutWrite::All(*last));
                p.affected = on_units.len() + comments.len();
            }
        }
        Work::Codings { coder, units } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            units.iter().try_for_each(|u| unit(ctx, u))?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                let said = doc.units.get(u).and_then(|regs| regs.said());
                if let Some(t) = said.filter(|t| left_out.on_unit(u, *t).is_none()) {
                    p.left_out(coder, LeftOutWrite::Unit(u.clone(), t));
                    p.affected += 1;
                }
            }
        }
        Work::Comments { coder, comments } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            for id in comments.iter().collect::<BTreeSet<_>>() {
                let t = comment_of(doc, id)?.t;
                if left_out.comment(id, t).is_none() {
                    p.left_out(coder, LeftOutWrite::Comment(id.clone(), t));
                    p.affected += 1;
                }
            }
        }
        Work::Units { units } => {
            units.iter().try_for_each(|u| known(ctx, u))?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                // It comes back as the version it is now.
                if let Some(batch) = data.version(u, ctx.rulings) {
                    let batch = batch.id.clone();
                    let version = RowVersion {
                        batch,
                        counts: false,
                    };
                    p.writes.push(Write::Row(u.clone(), version));
                    p.affected += 1;
                }
            }
        }
        Work::Batch { batch } => {
            let batch = data.batch(batch).ok_or_else(|| no_batch(batch))?;
            if ctx.rulings.counts(batch) {
                count_batch(batch, false, ctx, p);
            }
        }
    }
    Ok(())
}

pub(super) fn bring_back(what: &Work, ctx: &Context, p: &mut Plan) -> Result<()> {
    let data = &ctx.project.data;
    match what {
        Work::Coder { coder } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            if left_out.all.as_ref().is_some_and(|all| all.v > 0) {
                let with_all = |out: &Option<Out>| matches!(out, Some(Out::WithAll(_)));
                let units = (doc.units.iter()).map(|(id, regs)| {
                    let mut outs = regs.sayings().map(|t| left_out.on_unit(id, t));
                    outs.any(|out| with_all(&out))
                });
                let comments = (doc.comments())
                    .map(|(id, c)| !c.v.deleted && with_all(&left_out.comment(id, c.t)));
                p.left_out(coder, LeftOutWrite::All(0));
                p.affected = units.chain(comments).filter(|back| *back).count();
            }
        }
        Work::Codings { coder, units } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            units.iter().try_for_each(|u| unit(ctx, u))?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                let regs = doc.units.get(u).into_iter();
                let stamps = regs.flat_map(UnitRegs::sayings);
                let outs = stamps.filter_map(|t| left_out.on_unit(u, t));
                if comes_back(outs, coder)? {
                    p.left_out(coder, LeftOutWrite::Unit(u.clone(), 0));
                    p.affected += 1;
                }
            }
        }
        Work::Comments { coder, comments } => {
            let (doc, left_out) = work_of(coder, ctx)?;
            for id in comments.iter().collect::<BTreeSet<_>>() {
                let out = left_out.comment(id, comment_of(doc, id)?.t);
                if comes_back(out.into_iter(), coder)? {
                    p.left_out(coder, LeftOutWrite::Comment(id.clone(), 0));
                    p.affected += 1;
                }
            }
        }
        Work::Units { units } => {
            units.iter().try_for_each(|u| known(ctx, u))?;
            for u in units.iter().collect::<BTreeSet<_>>() {
                if ctx.dataset.unit(u).is_some() {
                    continue;
                }
                let there = data.chosen(u, ctx.rulings).is_some();
                let Some(ruling) = ctx.rulings.units.get(u).filter(|_| there) else {
                    return Err(CoreError::invalid_request(format!(
                        "the unit {u} came with an import that is left out; bring that back first"
                    )));
                };
                let version = RowVersion {
                    counts: true,
                    ..ruling.v.clone()
                };
                p.writes.push(Write::Row(u.clone(), version));
                p.affected += 1;
            }
        }
        Work::Batch { batch } => {
            let batch = data.batch(batch).ok_or_else(|| no_batch(batch))?;
            if !ctx.rulings.counts(batch) {
                count_batch(batch, true, ctx, p);
            }
        }
    }
    Ok(())
}

/// Lets a batch count, or not. Units that I have coded can have other values then.
fn count_batch(batch: &Batch, counts: bool, ctx: &Context, p: &mut Plan) {
    p.writes.push(Write::Batch(batch.id.clone(), counts));
    p.affected = batch.dataset.len();
    let mut after = ctx.rulings.clone();
    let ruling = Won {
        t: u64::MAX,
        by: ctx.mine.coder.clone(),
        v: counts,
    };
    after.batches.insert(batch.id.clone(), ruling);
    let changed = recheck::changed_values(ctx.mine, &ctx.project.data, ctx.rulings, &after);
    let news = changed.into_iter();
    p.writes
        .extend(news.map(|(unit, batch)| Write::NoticedUnit(unit, batch)));
}

/// Whether something comes back when what is left out alone is brought back; an error if
/// everything else would have to.
fn comes_back(outs: impl Iterator<Item = Out>, coder: &CoderId) -> Result<bool> {
    let outs: Vec<Out> = outs.collect();
    let alone = outs.iter().any(|out| matches!(out, Out::Alone(_)));
    if alone || outs.is_empty() {
        return Ok(alone);
    }
    Err(CoreError::invalid_request(format!(
        "everything {coder} had done is left out; bring back all of it"
    ))
    .with("coder", coder))
}

/// A coder's document, and what of it is left out.
fn work_of<'a>(coder: &CoderId, ctx: &'a Context) -> Result<(&'a CoderDoc, &'a LeftOut)> {
    let doc = ctx.project.coders.get(coder);
    let state = ctx.effective.coders.get(coder);
    doc.zip(state)
        .map(|(doc, state)| (doc, &state.left_out))
        .ok_or_else(|| {
            CoreError::invalid_request(format!("there is no coder {coder}")).with("coder", coder)
        })
}

fn comment_of<'a>(doc: &'a CoderDoc, id: &CommentId) -> Result<&'a Reg<Comment>> {
    (doc.comments())
        .find(|(there, c)| *there == id && !c.v.deleted)
        .map(|(_, c)| c)
        .ok_or_else(|| {
            CoreError::invalid_request(format!("there is no comment {id} by {}", doc.coder))
        })
}

/// A unit of the data, whether it counts or not.
fn known(ctx: &Context, id: &UnitId) -> Result<()> {
    if ctx.project.data.all().unit(id).is_some() {
        Ok(())
    } else {
        Err(CoreError::unknown_unit(id))
    }
}

fn no_batch(id: &crate::ids::BatchId) -> CoreError {
    CoreError::invalid_request(format!("there is no import {id}"))
}
