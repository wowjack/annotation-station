//! The comments on a unit, as threads one level deep (SPEC §4.2): every reply belongs to the
//! comment that started its thread.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::format::coder::Comment;
use crate::ids::{CoderId, CommentId, UnitId};
use crate::merge::Effective;
use crate::model::Reg;

/// A comment as shown: threads in the order they were started, each one's replies after it in
/// the order they were posted. A comment that is deleted or left out is listed only while it has
/// replies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CommentInfo {
    pub id: CommentId,
    pub coder: CoderId,
    /// `""` if deleted or left out.
    pub text: String,
    /// The comment whose thread this answers; `None` for one that starts a thread.
    pub reply_to: Option<CommentId>,
    /// When it was first posted (ms since the epoch).
    pub posted: u64,
    /// When it was last edited, if it was.
    pub edited: Option<u64>,
    pub deleted: bool,
    pub left_out: bool,
}

/// Everybody's comments on one unit, deleted ones and those left out too.
pub struct UnitComments<'a>(BTreeMap<&'a CommentId, Entry<'a>>);

struct Entry<'a> {
    coder: &'a CoderId,
    comment: &'a Reg<Comment>,
    left_out: bool,
}

impl Entry<'_> {
    fn shown(&self) -> bool {
        !self.comment.v.deleted && !self.left_out
    }
}

impl<'a> UnitComments<'a> {
    pub fn new(eff: &'a Effective, unit: &UnitId) -> Self {
        let of = |(coder, state): (&'a CoderId, &'a crate::merge::CoderState)| {
            let comments = state.comments.get(unit).into_iter().flatten();
            comments.map(move |(id, comment)| {
                let left_out = state.left_out.comment(id, comment.t).is_some();
                let entry = Entry {
                    coder,
                    comment,
                    left_out,
                };
                (id, entry)
            })
        };
        Self(eff.coders.iter().flat_map(of).collect())
    }

    /// The comment that starts the thread `id` is in: the one it answers, or the one that one
    /// answers; itself if it answers none that is here.
    fn thread<'b>(&'b self, id: &'b CommentId) -> &'b CommentId {
        let mut at = id;
        for _ in 0..2 {
            match (self.0.get(at)).and_then(|e| e.comment.v.reply_to.as_ref()) {
                Some(up) if self.0.contains_key(up) => at = up,
                _ => break,
            }
        }
        at
    }

    /// The thread that a reply to `id` belongs to; `None` if there is no such comment to
    /// answer any more.
    pub fn thread_of_reply_to(&self, id: &CommentId) -> Option<CommentId> {
        self.0.get(id)?.shown().then(|| self.thread(id).clone())
    }

    /// The comments as [`CommentInfo`] says.
    pub fn list(&self) -> Vec<CommentInfo> {
        let mut by_time: Vec<_> = self.0.iter().map(|(id, entry)| (*id, entry)).collect();
        by_time.sort_by_key(|(id, entry)| (entry.comment.v.posted, *id));

        let mut starts = Vec::new();
        let mut replies: BTreeMap<&CommentId, Vec<CommentInfo>> = BTreeMap::new();
        for (id, entry) in by_time {
            let thread = self.thread(id);
            let (c, shown) = (entry.comment, entry.shown());
            let info = CommentInfo {
                id: id.clone(),
                coder: entry.coder.clone(),
                text: (if shown { c.v.text.as_str() } else { "" }).to_owned(),
                reply_to: (thread != id).then(|| thread.clone()),
                posted: c.v.posted,
                edited: (c.t != c.v.posted && shown).then_some(c.t),
                deleted: c.v.deleted,
                left_out: entry.left_out,
            };
            if thread == id {
                starts.push((id, shown, info));
            } else if shown {
                replies.entry(thread).or_default().push(info);
            }
        }
        let mut out = Vec::new();
        for (id, shown, start) in starts {
            let answers = replies.remove(id).unwrap_or_default();
            if shown || !answers.is_empty() {
                out.push(start);
                out.extend(answers);
            }
        }
        out
    }
}
