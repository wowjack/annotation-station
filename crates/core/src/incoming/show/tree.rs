//! The codes and groups that either copy shows in a codebook, in one tree.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{GroupId, NodeId};
use crate::merge::Effective;

/// Mine in their places, and among them what only the other copy shows. It is the same whatever is
/// decided, so that nothing jumps while deciding.
#[derive(Debug, Default)]
pub(in crate::incoming) struct Tree {
    /// From the top down, with how deep each is.
    pub(super) rows: Vec<(NodeId, usize)>,
    places: BTreeMap<NodeId, usize>,
}

impl Tree {
    pub fn of(here: Option<&Effective>, there: Option<&Effective>) -> Self {
        let nothing = Effective::default();
        let (here, there) = (here.unwrap_or(&nothing), there.unwrap_or(&nothing));
        let mine: BTreeSet<NodeId> = here.displayed().into_iter().collect();
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        let top = inside(here, there, &mine, None).into_iter().rev();
        let mut stack: Vec<(NodeId, usize)> = top.map(|id| (id, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(group) = id.as_group() {
                let within = inside(here, there, &mine, Some(group)).into_iter().rev();
                stack.extend(within.map(|id| (id, depth + 1)));
            }
            rows.push((id, depth));
        }
        let places = rows.iter().enumerate();
        Self {
            places: places.map(|(at, (id, _))| (id.clone(), at)).collect(),
            rows,
        }
    }

    /// Where a node is, or behind everything.
    pub fn place(&self, id: &NodeId) -> usize {
        self.places.get(id).copied().unwrap_or(usize::MAX)
    }

    /// The groups a node is in, from the top down.
    pub(super) fn groups(&self, id: &NodeId) -> Vec<&NodeId> {
        let at = self.places.get(id).copied().unwrap_or(0);
        let mut depth = self.rows.get(at).map_or(0, |(_, depth)| *depth);
        let mut groups = Vec::new();
        for (id, above) in self.rows.iter().take(at).rev() {
            if depth == 0 {
                break;
            }
            if *above < depth {
                groups.push(id);
                depth = *above;
            }
        }
        groups.reverse();
        groups
    }
}

/// What is in a group, or at the top level: mine, with what is only in the other copy after what
/// it follows there.
fn inside(
    here: &Effective,
    there: &Effective,
    mine: &BTreeSet<NodeId>,
    group: Option<&GroupId>,
) -> Vec<NodeId> {
    let own = here.children(group);
    let places: BTreeMap<&NodeId, usize> = own.iter().zip(1..).collect();
    let mut after: BTreeMap<usize, Vec<NodeId>> = BTreeMap::new();
    let mut at = 0;
    for id in there.children(group) {
        match places.get(id) {
            Some(place) => at = *place,
            None if mine.contains(id) => {} // it is somewhere else in my copy
            None => after.entry(at).or_default().push(id.clone()),
        }
    }
    let mut out = after.remove(&0).unwrap_or_default();
    for (id, place) in own.iter().zip(1..) {
        out.push(id.clone());
        out.extend(after.remove(&place).into_iter().flatten());
    }
    out
}
