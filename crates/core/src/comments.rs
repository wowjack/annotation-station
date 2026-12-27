//! The comments on a unit, as threads one level deep (SPEC §4.2): every reply belongs to the
//! comment that started its thread.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::format::coder::Comment;
use crate::ids::{CoderId, CommentId, UnitId};
use crate::merge::Effective;
use crate::model::Reg;

/// A comment as shown: threads in the order they were started, each one's replies after it in
/// the order they were posted. A deleted comment is listed only while it has replies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CommentInfo {
    pub id: CommentId,
    pub coder: CoderId,
    /// `""` if deleted.
    pub text: String,
    /// The comment whose thread this answers; `None` for one that starts a thread.
    pub reply_to: Option<CommentId>,
    /// When it was first posted (ms since the epoch).
    pub posted: u64,
    /// When it was last edited, if it was.
    pub edited: Option<u64>,
    pub deleted: bool,
}

/// Everybody's comments on one unit, deleted ones too.
pub struct UnitComments<'a>(BTreeMap<&'a CommentId, (&'a CoderId, &'a Reg<Comment>)>);

impl<'a> UnitComments<'a> {
    pub fn new(eff: &'a Effective, unit: &UnitId) -> Self {
        let of = |(coder, state): (&'a CoderId, &'a crate::merge::CoderState)| {
            let comments = state.comments.get(unit).into_iter().flatten();
            comments.map(move |(id, c)| (id, (coder, c)))
        };
        Self(eff.coders.iter().flat_map(of).collect())
    }

    /// The comment that starts the thread `id` is in: the one it answers, or the one that one
    /// answers; itself if it answers none that is here.
    fn thread<'b>(&'b self, id: &'b CommentId) -> &'b CommentId {
        let mut at = id;
        for _ in 0..2 {
            match self.0.get(at).and_then(|(_, c)| c.v.reply_to.as_ref()) {
                Some(up) if self.0.contains_key(up) => at = up,
                _ => break,
            }
        }
        at
    }

    /// The thread that a reply to `id` belongs to; `None` if there is no such comment to
    /// answer any more.
    pub fn thread_of_reply_to(&self, id: &CommentId) -> Option<CommentId> {
        let (_, comment) = self.0.get(id)?;
        (!comment.v.deleted).then(|| self.thread(id).clone())
    }

    /// The comments as [`CommentInfo`] says.
    pub fn list(&self) -> Vec<CommentInfo> {
        let mut by_time: Vec<_> = self
            .0
            .iter()
            .map(|(id, (coder, c))| (*id, *coder, *c))
            .collect();
        by_time.sort_by_key(|(id, _, c)| (c.v.posted, *id));

        let mut starts = Vec::new();
        let mut replies: BTreeMap<&CommentId, Vec<CommentInfo>> = BTreeMap::new();
        for (id, coder, c) in by_time {
            let thread = self.thread(id);
            let info = CommentInfo {
                id: id.clone(),
                coder: coder.clone(),
                text: c.v.text.clone(),
                reply_to: (thread != id).then(|| thread.clone()),
                posted: c.v.posted,
                edited: (c.t != c.v.posted && !c.v.deleted).then_some(c.t),
                deleted: c.v.deleted,
            };
            if thread == id {
                starts.push((id, info));
            } else if !c.v.deleted {
                replies.entry(thread).or_default().push(info);
            }
        }
        let mut out = Vec::new();
        for (id, start) in starts {
            let answers = replies.remove(id).unwrap_or_default();
            if !start.deleted || !answers.is_empty() {
                out.push(start);
                out.extend(answers);
            }
        }
        out
    }
}
