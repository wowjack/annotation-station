//! Codebooks as a whole: making, naming, locking, deleting, using and merging them.

use std::collections::BTreeMap;

use super::{BookWrite, Context, NodeWrite, Plan, Write, fresh, unlocked};
use crate::codebooks::{self, MergeChoice, Part};
use crate::error::{CoreError, Result};
use crate::format::coder::CodeSet;
use crate::ids::{CodebookId, NodeId};
use crate::merge::Effective;
use crate::model::{MAX_NODE_NAME, check_text};
use crate::recheck;

pub(super) fn create(
    name: &str,
    from: Option<&CodebookId>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    codebook_name(name)?;
    let id = fresh_codebook(ctx)?;
    p.codebook = id.clone();
    p.book(BookWrite::Name(name.to_owned()));
    p.book(BookWrite::From(from.cloned().into_iter().collect()));
    if let Some(from) = from {
        ctx.effective.kept_book(from)?;
        copy(&ctx.state(from), p);
    }
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

/// Writes a copy of every node of `from` that is not deleted, with the stamps of its
/// registers, so the copy shows what `from` shows and later merges can tell what changed.
fn copy(from: &Effective, p: &mut Plan) {
    let kept = |id: &NodeId| from.node(id).is_some_and(|n| !n.deleted && !n.placeholder);
    for (id, regs) in from.regs.iter().filter(|(id, _)| kept(id)) {
        let mut regs = regs.clone();
        regs.deleted = None;
        p.book(BookWrite::Copy(id.clone(), Box::new(regs)));
        // A node whose parent is not copied, or does not count, is put where it is shown.
        let Some(node) = from.node(id) else { continue };
        if let Some(Some(group)) = &node.parent_value {
            let written = NodeId::Group(group.clone());
            let counts = from.followed(&written).as_group() == node.parent.as_ref();
            if !counts || !kept(&written) {
                p.node(id, NodeWrite::Parent(node.displayed_parent.clone()));
            }
        }
    }
    if let Some(order) = &from.root_order {
        p.book(BookWrite::CopyRootChildren(order.clone()));
    }
}

pub(super) fn rename(codebook: &CodebookId, name: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    let book = ctx.effective.kept_book(codebook)?;
    unlocked(ctx, codebook)?;
    codebook_name(name)?;
    if name != book.name {
        p.codebook = codebook.clone();
        p.book(BookWrite::Name(name.to_owned()));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn lock(codebook: &CodebookId, locked: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    let book = ctx.effective.kept_book(codebook)?;
    if book.locked() != locked {
        p.codebook = codebook.clone();
        p.book(BookWrite::Locked(locked));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn delete(codebook: &CodebookId, ctx: &Context, p: &mut Plan) -> Result<()> {
    let refuse = |why: &str| Err(CoreError::invalid_request(why).with("codebook", codebook));
    if codebook == &CodebookId::original() {
        return refuse("the project's first codebook cannot be deleted");
    }
    if codebook == &ctx.mine.uses() {
        return refuse("you code with this codebook; choose another one before you delete it");
    }
    unlocked(ctx, codebook)?;
    set_deleted(codebook, true, ctx, p)
}

pub(super) fn restore(codebook: &CodebookId, ctx: &Context, p: &mut Plan) -> Result<()> {
    set_deleted(codebook, false, ctx, p)
}

fn set_deleted(codebook: &CodebookId, deleted: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    if ctx.effective.known_book(codebook)?.deleted() != deleted {
        p.codebook = codebook.clone();
        p.book(BookWrite::Deleted(deleted));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn switch_to(codebook: &CodebookId, ctx: &Context, p: &mut Plan) -> Result<()> {
    ctx.effective.kept_book(codebook)?;
    if &ctx.mine.uses() != codebook || ctx.mine.uses.is_none() {
        p.writes.push(Write::Uses(codebook.clone()));
    }
    let to = ctx.state(codebook);
    let mut written_with: BTreeMap<CodebookId, Vec<_>> = BTreeMap::new();
    for unit in ctx.dataset.units().iter().map(|unit| &unit.id) {
        if let Some((codes, written)) = ctx.my_coding(unit).filter(|(_, w)| w != codebook) {
            written_with.entry(written).or_default().push((unit, codes));
        }
    }
    for (written, codings) in written_with {
        let from = ctx.state(&written);
        let news = ctx.news(&from);
        for (unit, codes) in codings {
            let moved = codebooks::translate(codes, &from, &to);
            if !moved.dropped.is_empty() || (moved.codes.is_empty() && !codes.is_empty()) {
                continue;
            }
            let coding = Some(CodeSet(moved.codes));
            let write = Write::Codes(unit.clone(), codebook.clone(), coding);
            p.writes.push(write);
            // To write it with the other codebook is not to look at it.
            let seen = news.as_ref().and_then(|news| {
                let (_, seen) = news.seen(unit)?;
                news.is_any(unit, seen).then_some(seen)
            });
            p.writes.extend(seen.map(|t| Write::Coded(unit.clone(), t)));
            p.affected += 1;
        }
    }
    let from = ctx.state(&ctx.mine.uses());
    p.learned(recheck::learned(ctx.mine, &from, &to));
    p.learned(recheck::known(ctx.mine, recheck::gone(&from, &to)));
    Ok(())
}

pub(super) fn merge(
    a: &CodebookId,
    b: &CodebookId,
    name: &str,
    choices: &[MergeChoice],
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    ctx.effective.kept_book(a)?;
    ctx.effective.kept_book(b)?;
    if a == b {
        return Err(CoreError::invalid_request(
            "a codebook cannot be merged with itself",
        ));
    }
    codebook_name(name)?;
    let since = codebooks::parted(&ctx.effective.books, a, b);
    let merged = codebooks::merge(&ctx.state(a), &ctx.state(b), since, choices)?;
    if !merged.conflicts.is_empty() {
        return Err(CoreError::invalid_request(format!(
            "{} differences between the two codebooks have no choice yet",
            merged.conflicts.len()
        )));
    }
    let id = fresh_codebook(ctx)?;
    p.codebook = id.clone();
    p.book(BookWrite::Name(name.to_owned()));
    p.book(BookWrite::From(vec![a.clone(), b.clone()]));
    for (node, regs) in merged.nodes {
        p.book(BookWrite::Copy(node, Box::new(regs)));
    }
    if let Some(order) = merged.root_order {
        p.book(BookWrite::CopyRootChildren(order));
    }
    for (node, part, text) in merged.texts {
        let write = match part {
            Part::Name => NodeWrite::Name(text),
            _ => NodeWrite::Description(text),
        };
        p.node(&node, write);
    }
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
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
