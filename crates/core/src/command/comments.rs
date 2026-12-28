//! Comments on units, codes and groups. Their threads are in [`crate::comments`].

use super::{Context, Plan, Write, fresh, unit};
use crate::comments::Comments;
use crate::error::{CoreError, Result};
use crate::format::coder::{Comment, CommentedOn};
use crate::ids::CommentId;
use crate::model::{MAX_TEXT, check_text};

pub(super) fn add(
    on: &CommentedOn,
    text: &str,
    reply_to: Option<&CommentId>,
    ctx: &Context,
    p: &mut Plan,
) -> Result<()> {
    let eff = ctx.effective;
    match on {
        CommentedOn::Unit { unit: u } => unit(ctx, u)?,
        CommentedOn::Node { node } => {
            if eff.node(node).is_none() {
                let what = format!("there is no {node} in this codebook");
                return Err(CoreError::invalid_request(what).with("node", node));
            }
        }
    }
    check_text("A comment", text, 1, MAX_TEXT, true)?;
    // An answer belongs to what the thread is on, which can be a code that is merged into this one.
    let (on, thread) = match reply_to {
        None => (on.clone(), None),
        Some(id) => {
            let answered = Comments::on(eff, on).answered_by_reply_to(id);
            let (node, thread) = answered.ok_or_else(|| {
                CoreError::invalid_request(format!("there is no comment {id} here to answer"))
            })?;
            let on = node.map_or_else(
                || on.clone(),
                |node| CommentedOn::Node { node: node.clone() },
            );
            (on, Some(thread))
        }
    };
    let taken = |id: &CommentId| {
        let mut docs = ctx.project.coders.values();
        docs.any(|doc| doc.comments().any(|(there, _)| there == id))
    };
    let id = fresh(&ctx.entropy, CommentId::generate, taken)?;
    p.writes
        .push(Write::NewComment(on, id.clone(), text.to_owned(), thread));
    p.created.push(id.to_string());
    p.affected = 1;
    Ok(())
}

pub(super) fn edit(comment: &CommentId, text: &str, ctx: &Context, p: &mut Plan) -> Result<()> {
    check_text("A comment", text, 1, MAX_TEXT, true)?;
    let (on, c) = mine(ctx, comment)?;
    if c.text != text {
        let edited = Comment {
            text: text.to_owned(),
            ..c.clone()
        };
        p.writes.push(Write::Comment(on, comment.clone(), edited));
        p.affected = 1;
    }
    Ok(())
}

pub(super) fn delete(comment: &CommentId, ctx: &Context, p: &mut Plan) -> Result<()> {
    let (on, c) = mine(ctx, comment)?;
    let deleted = Comment {
        text: String::new(),
        deleted: true,
        ..c.clone()
    };
    p.writes.push(Write::Comment(on, comment.clone(), deleted));
    p.affected = 1;
    Ok(())
}

/// A comment of mine that is not deleted, and what it is on: only those can be changed.
fn mine<'a>(ctx: &'a Context, id: &CommentId) -> Result<(CommentedOn, &'a Comment)> {
    let (on, comment) = (ctx.mine.comment(id))
        .filter(|(_, comment)| !comment.v.deleted)
        .ok_or_else(|| {
            CoreError::invalid_request(format!(
                "{id} is not a comment of yours; only your own can be changed"
            ))
        })?;
    if let CommentedOn::Unit { unit: u } = &on {
        unit(ctx, u)?;
    }
    Ok((on, &comment.v))
}
