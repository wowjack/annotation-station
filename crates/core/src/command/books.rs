//! Codebooks as a whole: making, naming, locking, deleting, using and merging them.

use std::collections::{BTreeMap, BTreeSet};

use super::{Plan, nodes, unlocked};
use crate::codebooks::{self, MergeChoice};
use crate::error::{CoreError, Result};
use crate::format::coder::{CodeSet, Said};
use crate::ids::{CodebookId, GroupId, NodeId};
use crate::merge::Effective;
use crate::model::{MAX_NODE_NAME, Reg, check_text};
use crate::recheck;

pub(super) fn create(name: &str, from: Option<&CodebookId>, p: &mut Plan) -> Result<()> {
    codebook_name(name)?;
    let id = fresh_codebook(p)?;
    p.codebook = id.clone();
    p.book().name = p.now(name.to_owned());
    p.book().from = p.now(from.cloned().into_iter().collect());
    if let Some(from) = from {
        p.effective().kept_book(from)?;
        copy(&p.state(from), p);
    }
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

/// Writes a copy of every node of `from` that is not deleted, with the stamps of its
/// registers, so the copy shows what `from` shows and later merges can tell what changed.
fn copy(from: &Effective, p: &mut Plan) {
    let kept = |id: &NodeId| from.node(id).is_some_and(|n| !n.deleted && !n.placeholder);
    let mut put: BTreeSet<Option<GroupId>> = BTreeSet::new();
    for (id, regs) in from.regs.iter().filter(|(id, _)| kept(id)) {
        p.copy(id.clone(), codebooks::copied(regs));
        // A node whose parent is not copied, or does not count, is put where it is shown, and a
        // merge that does not count is none.
        for said in codebooks::loose_ends(from, id) {
            if let Said::Parent(group) = &said {
                put.insert(group.clone());
            }
            p.node(id, said);
        }
    }
    let c = p.at.copy;
    p.book().root_children = from.root_order.clone().map(|order| Reg { c, ..order });
    // By their new stamps these would come after everything else that is not in the order.
    for group in put {
        let shown = group.as_ref().map(|group| {
            let group = NodeId::Group(group.clone());
            from.followed(&group).clone()
        });
        let shown = shown.as_ref().and_then(NodeId::as_group);
        nodes::list(p, group.as_ref(), from.children(shown).to_vec());
    }
}

pub(super) fn rename(codebook: &CodebookId, name: &str, p: &mut Plan) -> Result<()> {
    let book = p.effective().kept_book(codebook)?;
    unlocked(p, codebook)?;
    codebook_name(name)?;
    if name != book.name {
        p.codebook = codebook.clone();
        p.book().name = p.now(name.to_owned());
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn lock(codebook: &CodebookId, locked: bool, p: &mut Plan) -> Result<()> {
    let book = p.effective().kept_book(codebook)?;
    if book.locked() != locked {
        p.codebook = codebook.clone();
        p.book().locked = p.now(locked);
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn delete(codebook: &CodebookId, p: &mut Plan) -> Result<()> {
    let refuse = |why: &str| Err(CoreError::invalid_request(why).with("codebook", codebook));
    if codebook == &CodebookId::original() {
        return refuse("the project's first codebook cannot be deleted");
    }
    if codebook == &p.before.uses() {
        return refuse("you code with this codebook; choose another one before you delete it");
    }
    unlocked(p, codebook)?;
    set_deleted(codebook, true, p)
}

pub(super) fn restore(codebook: &CodebookId, p: &mut Plan) -> Result<()> {
    set_deleted(codebook, false, p)
}

fn set_deleted(codebook: &CodebookId, deleted: bool, p: &mut Plan) -> Result<()> {
    if p.effective().known_book(codebook)?.deleted() != deleted {
        p.codebook = codebook.clone();
        p.book().deleted = p.now(deleted);
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn switch_to(codebook: &CodebookId, p: &mut Plan) -> Result<()> {
    p.effective().kept_book(codebook)?;
    if &p.before.uses() != codebook || p.before.uses.is_none() {
        p.mine.uses = p.now(codebook.clone());
    }
    let to = p.state(codebook);
    let mut written_with: BTreeMap<CodebookId, Vec<_>> = BTreeMap::new();
    for unit in p.session.dataset().units().iter().map(|unit| &unit.id) {
        if let Some((codes, written)) = p.my_coding(unit).filter(|(_, w)| w != codebook) {
            written_with.entry(written).or_default().push((unit, codes));
        }
    }
    for (written, codings) in written_with {
        let from = p.state(&written);
        let news = p.news(&from);
        for (unit, codes) in codings {
            let moved = codebooks::translate(codes, &from, &to);
            if !moved.dropped.is_empty() || (moved.codes.is_empty() && !codes.is_empty()) {
                continue;
            }
            let coding = Some(CodeSet(moved.codes));
            p.mine.code(unit, codebook, coding, p.at);
            // To write it with the other codebook is not to look at it.
            let seen = news.as_ref().and_then(|news| Some(news.seen(unit)?.1));
            let seen = seen.filter(|seen| recheck::learned_since(p.before, unit, *seen));
            if let Some(t) = seen {
                p.mine.unit_mut(unit).coded = p.now(t);
            }
            p.affected += 1;
        }
    }
    let from = p.state(&p.before.uses());
    let mut learned = recheck::learned(p.before, &from, &to);
    learned.extend(recheck::known(p.before, recheck::gone(&from, &to)));
    recheck::learn(&mut p.mine, learned, p.at);
    Ok(())
}

pub(super) fn merge(
    a: &CodebookId,
    b: &CodebookId,
    name: &str,
    choices: &[MergeChoice],
    p: &mut Plan,
) -> Result<()> {
    let since = codebooks::can_be_merged(p.effective(), a, b)?;
    codebook_name(name)?;
    let merged = codebooks::merge(&p.state(a), &p.state(b), since, choices)?;
    if !merged.conflicts.is_empty() {
        return Err(CoreError::invalid_request(format!(
            "{} differences between the two codebooks have no choice yet",
            merged.conflicts.len()
        )));
    }
    let id = fresh_codebook(p)?;
    p.codebook = id.clone();
    p.book().name = p.now(name.to_owned());
    p.book().from = p.now(vec![a.clone(), b.clone()]);
    for (node, regs) in merged.nodes {
        p.copy(node, regs);
    }
    let c = p.at.copy;
    p.book().root_children = merged.root_order.map(|order| Reg { c, ..order });
    for (node, text) in merged.texts {
        p.node(&node, text);
    }
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

fn codebook_name(name: &str) -> Result<()> {
    check_text("A codebook name", name, 1, MAX_NODE_NAME, false)
}

/// A codebook id no codebook has.
fn fresh_codebook(p: &Plan) -> Result<CodebookId> {
    p.fresh(CodebookId::generate, |id| {
        p.effective().books.contains_key(id) || p.before.codebooks.contains_key(id)
    })
}
