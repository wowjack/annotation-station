//! Comments on a unit, or on a code or group, as threads one level deep (SPEC §4.2, §5.8): every
//! reply belongs to the comment that started its thread.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::format::coder::{Comment, CommentedOn};
use crate::ids::{CoderId, CommentId, NodeId, UnitId};
use crate::merge::{CoderState, Effective, Node, NodeRef};
use crate::model::Reg;

/// A comment as shown: threads in the order they were started, each one's replies after it in
/// the order they were posted. A comment that is deleted or left out is listed only while it has
/// replies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
    /// Left out, and not deleted anyway.
    pub left_out: bool,
    /// The code or group it was written about, if that is merged into the one asked about.
    pub about: Option<NodeRef>,
}

/// Comments on one thing, deleted ones and those left out too.
pub struct Comments<'a>(BTreeMap<&'a CommentId, Entry<'a>>);

pub struct Entry<'a> {
    pub coder: &'a CoderId,
    pub comment: &'a Reg<Comment>,
    /// The code or group it is on, if that is not what was asked about but merged into it.
    pub node: Option<&'a Node>,
    pub left_out: bool,
}

impl<'a> Entry<'a> {
    fn of(
        coder: &'a CoderId,
        state: &CoderState,
        node: Option<&'a Node>,
        (id, comment): (&'a CommentId, &'a Reg<Comment>),
    ) -> (&'a CommentId, Self) {
        let left_out = state.left_out.comment(id, comment.t).is_some();
        let entry = Self {
            coder,
            comment,
            node,
            left_out,
        };
        (id, entry)
    }

    fn shown(&self) -> bool {
        !self.comment.v.deleted && !self.left_out
    }
}

impl<'a> FromIterator<(&'a CommentId, Entry<'a>)> for Comments<'a> {
    fn from_iter<T: IntoIterator<Item = (&'a CommentId, Entry<'a>)>>(entries: T) -> Self {
        Self(entries.into_iter().collect())
    }
}

impl<'a> Comments<'a> {
    /// Everybody's comments on a unit, or on a code or group and what is merged into it.
    pub fn on(eff: &'a Effective, on: &CommentedOn) -> Self {
        match on {
            CommentedOn::Unit { unit } => Self::on_unit(eff, unit, |_| true),
            CommentedOn::Node { node } => Self::on_node(eff, node),
        }
    }

    /// The comments of some of the coders on a unit.
    pub fn on_unit(eff: &'a Effective, unit: &UnitId, by: impl Fn(&CoderId) -> bool) -> Self {
        let coders = eff.coders.iter().filter(|(coder, _)| by(coder));
        let comments = coders.flat_map(|(coder, state)| {
            let comments = state.comments.get(unit).into_iter().flatten();
            comments.map(move |comment| Entry::of(coder, state, None, comment))
        });
        comments.collect()
    }

    fn on_node(eff: &'a Effective, node: &NodeId) -> Self {
        let belongs = |other: &NodeId| eff.merge_chain(other).any(|id| id == node);
        let comments = eff.coders.iter().flat_map(|(coder, state)| {
            let there = state.code_comments.iter().filter(|(id, _)| belongs(id));
            there.flat_map(move |(id, comments)| {
                let other = (id != node).then(|| eff.node(id)).flatten();
                let comments = comments.iter();
                comments.map(move |comment| Entry::of(coder, state, other, comment))
            })
        });
        comments.collect()
    }

    /// For each comment the one that starts its thread: going from each to the one it answers, the
    /// first that answers none that is here. If they answer each other in a circle, the earliest of
    /// those starts it.
    fn threads(&self) -> BTreeMap<&'a CommentId, &'a CommentId> {
        let mut threads: BTreeMap<&CommentId, &CommentId> = BTreeMap::new();
        for id in self.0.keys() {
            // Goes only as far as nobody went before, however long the chain.
            let (mut path, mut places) = (Vec::new(), BTreeMap::new());
            let mut at = *id;
            let start = loop {
                if let Some(known) = threads.get(at) {
                    break *known;
                }
                if let Some(place) = places.insert(at, path.len()) {
                    let circle = path.iter().skip(place).copied();
                    let posted = |id: &&CommentId| self.0.get(*id).map(|e| e.comment.v.posted);
                    break circle.min_by_key(|id| (posted(id), *id)).unwrap_or(at);
                }
                path.push(at);
                let answers = (self.0.get(at)).and_then(|e| e.comment.v.reply_to.as_ref());
                match answers.filter(|up| self.0.contains_key(up)) {
                    Some(up) => at = up,
                    None => break at,
                }
            };
            threads.extend(path.into_iter().map(|id| (id, start)));
        }
        threads
    }

    /// The thread that a reply to `id` belongs to, and the node that this is on if it is not on
    /// what was asked about; `None` if there is no such comment to answer any more.
    pub fn answered_by_reply_to(&self, id: &CommentId) -> Option<(Option<&'a NodeId>, CommentId)> {
        self.0.get(id).filter(|entry| entry.shown())?;
        let thread = *self.threads().get(id)?;
        let on = self.0.get(thread)?.node;
        Some((on.map(|node| &node.id), thread.clone()))
    }

    /// How many of them there are to see.
    pub fn count(&self) -> usize {
        self.0.values().filter(|entry| entry.shown()).count()
    }

    /// The comments as [`CommentInfo`] says.
    pub fn list(&self) -> Vec<CommentInfo> {
        let mut by_time: Vec<_> = self.0.iter().map(|(id, entry)| (*id, entry)).collect();
        by_time.sort_by_key(|(id, entry)| (entry.comment.v.posted, *id));

        let threads = self.threads();
        let mut starts = Vec::new();
        let mut replies: BTreeMap<&CommentId, Vec<CommentInfo>> = BTreeMap::new();
        for (id, entry) in by_time {
            let thread = threads.get(id).copied().unwrap_or(id);
            let (c, shown) = (entry.comment, entry.shown());
            let info = CommentInfo {
                id: id.clone(),
                coder: entry.coder.clone(),
                text: (if shown { c.v.text.as_str() } else { "" }).to_owned(),
                reply_to: (thread != id).then(|| thread.clone()),
                posted: c.v.posted,
                edited: (c.t != c.v.posted && shown).then_some(c.t),
                deleted: c.v.deleted,
                left_out: entry.left_out && !c.v.deleted,
                about: entry.node.map(NodeRef::from),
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
