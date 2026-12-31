//! Comments on units, codes and groups. Their threads are in [`crate::comments`].

use super::{Plan, unit};
use crate::comments::Comments;
use crate::error::{CoreError, Result};
use crate::format::coder::{Comment, CommentedOn};
use crate::ids::CommentId;
use crate::model::{MAX_TEXT, check_text};

pub(super) fn add(
    on: &CommentedOn,
    text: &str,
    reply_to: Option<&CommentId>,
    p: &mut Plan,
) -> Result<()> {
    let eff = p.effective();
    match on {
        CommentedOn::Unit { unit: u } => unit(p, u)?,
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
            let me = &p.before.coder;
            let comments = match on {
                // Nor is it said that there is something to answer.
                CommentedOn::Unit { unit } if eff.withholds(unit, Some(me)) => {
                    Comments::on_unit(eff, unit, |coder| coder == me)
                }
                _ => Comments::on(eff, on),
            };
            let answered = comments.answered_by_reply_to(id);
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
        let mut docs = p.session.project().coders.values();
        docs.any(|doc| doc.comments().any(|(there, _)| there == id))
    };
    let id = p.fresh(CommentId::generate, taken)?;
    let new = Comment {
        text: text.to_owned(),
        reply_to: thread,
        posted: p.at.t,
        deleted: false,
    };
    p.comment(&on, &id, new);
    p.created.push(id.to_string());
    Ok(())
}

pub(super) fn edit(comment: &CommentId, text: &str, p: &mut Plan) -> Result<()> {
    check_text("A comment", text, 1, MAX_TEXT, true)?;
    let (on, c) = mine(p, comment)?;
    if c.text != text {
        let edited = Comment {
            text: text.to_owned(),
            ..c.clone()
        };
        p.comment(&on, comment, edited);
    }
    Ok(())
}

pub(super) fn delete(comment: &CommentId, p: &mut Plan) -> Result<()> {
    let (on, c) = mine(p, comment)?;
    let deleted = Comment {
        text: String::new(),
        deleted: true,
        ..c.clone()
    };
    p.comment(&on, comment, deleted);
    Ok(())
}

/// A comment of mine that is not deleted, and what it is on: only those can be changed.
fn mine<'a>(p: &Plan<'a>, id: &CommentId) -> Result<(CommentedOn, &'a Comment)> {
    let (on, comment) = (p.before.comment(id))
        .filter(|(_, comment)| !comment.v.deleted)
        .ok_or_else(|| {
            CoreError::invalid_request(format!(
                "{id} is not a comment of yours; only your own can be changed"
            ))
        })?;
    if let CommentedOn::Unit { unit: u } = &on {
        unit(p, u)?;
    }
    Ok((on, &comment.v))
}
