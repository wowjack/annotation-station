//! Codebooks as a whole: making, naming, locking, using and merging them.

use std::collections::BTreeMap;

use super::{Context, Plan, Write, fresh, unlocked};
use crate::codebooks::{self, MergeChoice, Part};
use crate::error::{CoreError, Result};
use crate::format::coder::CodeSet;
use crate::ids::{CodebookId, NodeId};
use crate::merge::{Effective, coding_codebook};
use crate::model::{MAX_NODE_NAME, check_text};

pub(super) fn create(
    name: &str,
    from: Option<&CodebookId>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    codebook_name(name)?;
    let id = fresh_codebook(ctx)?;
    p.codebook = id.clone();
    p.writes.push(Write::BookName(name.to_owned()));
    p.writes
        .push(Write::BookFrom(from.cloned().into_iter().collect()));
    if let Some(from) = from {
        ctx.effective.known_book(from)?;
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
        p.writes.push(Write::Copy(id.clone(), regs));
        // A node shown above a deleted group's place is put where it is shown.
        let parent = from.node(id).and_then(|n| n.parent.clone());
        let written = from.node(id).and_then(|n| n.parent_value.clone()).flatten();
        if written != parent
            || parent
                .as_ref()
                .is_some_and(|g| !kept(&NodeId::Group(g.clone())))
        {
            let shown = from.node(id).and_then(|n| n.displayed_parent.clone());
            p.writes.push(Write::Parent(id.clone(), shown));
        }
    }
    p.writes
        .extend(from.root_order.clone().map(Write::CopyRootChildren));
}

pub(super) fn rename(codebook: &CodebookId, name: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    let book = ctx.effective.known_book(codebook)?;
    unlocked(ctx, codebook)?;
    codebook_name(name)?;
    if name != book.name {
        p.codebook = codebook.clone();
        p.writes.push(Write::BookName(name.to_owned()));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn lock(codebook: &CodebookId, locked: bool, ctx: &Context, p: &mut Plan) -> Result<()> {
    let book = ctx.effective.known_book(codebook)?;
    if book.locked() != locked {
        p.codebook = codebook.clone();
        p.writes.push(Write::BookLocked(locked));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn switch_to(codebook: &CodebookId, ctx: &Context, p: &mut Plan) -> Result<()> {
    ctx.effective.known_book(codebook)?;
    if &ctx.mine.uses() != codebook || ctx.mine.uses.is_none() {
        p.writes.push(Write::Uses(codebook.clone()));
    }
    let to = ctx.state(codebook);
    let mut states: BTreeMap<CodebookId, Effective> = BTreeMap::new();
    for (u, regs) in &ctx.mine.units {
        let written = coding_codebook(regs);
        let Some(codes) = regs.codes.as_ref().filter(|c| !c.v.0.is_empty()) else {
            continue;
        };
        if &written == codebook {
            continue;
        }
        let from = states
            .entry(written.clone())
            .or_insert_with(|| (ctx.through)(&written));
        let moved = codebooks::translate(&codes.v.0, from, &to);
        if moved.dropped.is_empty() && !moved.codes.is_empty() {
            p.writes.push(Write::Codes(
                u.clone(),
                codebook.clone(),
                CodeSet(moved.codes),
            ));
            p.affected += 1;
        }
    }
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
    ctx.effective.known_book(a)?;
    ctx.effective.known_book(b)?;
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
    p.writes.push(Write::BookName(name.to_owned()));
    p.writes.push(Write::BookFrom(vec![a.clone(), b.clone()]));
    for (node, regs) in merged.nodes {
        p.writes.push(Write::Copy(node, regs));
    }
    p.writes
        .extend(merged.root_order.map(Write::CopyRootChildren));
    for (node, part, text) in merged.texts {
        p.writes.push(match part {
            Part::Name => Write::NodeName(node, text),
            _ => Write::Description(node, text),
        });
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
