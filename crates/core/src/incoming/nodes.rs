//! What is new in the codes and groups of one codebook, and what becomes of it (FORMATS §5.14).

use std::collections::{BTreeMap, BTreeSet};

use super::LAST;
use super::decisions::{About, Change, Choices, Decisions, Fate, New, Preset, Why};
use super::reading::{
    Clashing, PARTS, Reading, Used, Uses, Values, has, last_changed, link, since,
};
use super::registers::{Docs, Relation};
use crate::format::coder::{CodebookRegs, Part, Said};
use crate::format::registers::Registers;
use crate::ids::{CoderId, NodeId};
use crate::merge::{Decision, Effective, StateFlag};
use crate::model::NodeKind;
use crate::setup::name_key;

/// How often the changes are gone through again because moves and merges do not fit together. After
/// that, the rules of FORMATS §5.4 decide, which cancel those that cannot hold.
const MAX_ROUNDS: usize = 50;

/// What comes out of the nodes of a codebook.
#[derive(Debug)]
pub(super) struct Weighed {
    pub changes: Vec<Change>,
    /// The registers to write.
    pub writes: CodebookRegs,
    /// What comes out if the codebook is locked again, in case it is locked.
    pub state: Effective,
}

/// Finds out which moves and merges cannot hold together with ones of my copy.
pub(super) fn find_clashing(reading: &mut Reading, me: &CoderId) {
    let nothing = Decisions::default();
    let (choices, used) = (Choices::of(&nothing, LAST), Used::default());
    let (_, clashing) = settle(reading, [&used, &used], &choices, me);
    reading.clashing = clashing;
}

/// Goes through everything in which the copies differ, until all of it fits together. `me` is who
/// writes, and `used` what my copy and the other one did with codes that the other does not know.
pub(super) fn weigh(r: &Reading, used: [&Used; 2], choices: &Choices, me: &CoderId) -> Weighed {
    settle(r, used, choices, me).0
}

fn settle(r: &Reading, used: [&Used; 2], choices: &Choices, me: &CoderId) -> (Weighed, Clashing) {
    let mut fit = Fit {
        clashing: r.clashing.clone(),
        ..Fit::default()
    };
    for _ in 0..MAX_ROUNDS {
        let round = Round::run(r, used, choices, &fit);
        let Some(better) = fit.improved(&round, &round.state(me)) else {
            break;
        };
        fit = better;
    }
    let mut round = Round::run(r, used, choices, &fit);
    let mut state = round.state(me);
    for _ in 0..MAX_ROUNDS {
        if !round.break_circles(&state) {
            break;
        }
        state = round.state(me);
    }
    if round.put_in_order(&state) {
        state = round.state(me);
    }
    round.find_moot(&state);
    let weighed = Weighed {
        changes: round.changes,
        writes: round.writes,
        state,
    };
    (weighed, fit.clashing)
}

/// What follows from how the changes fit together, found out round by round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Fit {
    /// Moves and merges that cannot hold together with ones of my copy, those of these nodes.
    clashing: Clashing,
    /// Moves and merges of my copy that give way to ones I decided for.
    given_up: BTreeSet<(NodeId, Part)>,
    /// New nodes that do not show in the other copy but would here.
    buried: BTreeSet<NodeId>,
    /// Nodes that both copies show in the same place but that would not be there if they were
    /// written to be where the other copy says.
    stay: BTreeSet<NodeId>,
}

impl Fit {
    /// With what does not fit in what comes out of a round, if anything.
    fn improved(&self, round: &Round, state: &Effective) -> Option<Self> {
        let r = round.r;
        let mut better = self.clone();
        for id in &round.unmoved {
            let place = |state: &Effective| {
                let parent = state.node(id)?.parent.clone()?;
                Some(NodeId::Group(parent))
            };
            let leads_to = |place: Option<NodeId>| Some(state.followed(&place?).clone());
            let (was, mine) = (place(&r.here), link(&r.here, id, Part::Parent));
            if place(state) != leads_to(was.clone()) && leads_to(mine) == leads_to(was) {
                better.stay.insert(id.clone());
            }
        }
        let hidden = |id: &NodeId| has(&r.there, id) && !r.there.is_live(id) && !has(&r.here, id);
        let live = state.nodes.iter().filter(|(_, n)| n.live);
        let shows: Vec<&NodeId> = live.map(|(id, _)| id).filter(|id| hidden(id)).collect();
        if !shows.is_empty() {
            // What was merged into one of them would be the next to show, and so on.
            let mut merged: BTreeMap<&NodeId, Vec<&NodeId>> = BTreeMap::new();
            for (id, into) in &r.there.merged {
                merged.entry(into).or_default().push(id);
            }
            let mut next = shows;
            while let Some(id) = next.pop() {
                if better.buried.insert(id.clone()) {
                    let into = merged.get(id).into_iter().flatten().copied();
                    next.extend(into.filter(|id| hidden(id)));
                }
            }
        }
        for flag in &state.flags {
            if let Some((node, merges)) = in_a_circle(flag) {
                better.untangle(round, state, &circle(state, node, merges));
            }
        }
        (&better != self).then_some(better)
    }

    /// Moves or merges go round in a circle. Unless they did in one of the copies, changes of both
    /// cannot all hold: it has to be decided about each of the other copy's, and then mine give way
    /// to the ones I decided for.
    fn untangle(&mut self, round: &Round, state: &Effective, links: &[(NodeId, Part)]) {
        let r = round.r;
        let written = |copy: &Effective, (id, part): &(NodeId, Part)| link(copy, id, *part);
        let was_in = |copy: &Effective| {
            let mut links = links.iter();
            links.all(|l| written(copy, l) == written(state, l))
        };
        if was_in(&r.here) || was_in(&r.there) {
            return;
        }
        let (mut theirs, mut mine, mut nodes) = (Vec::new(), Vec::new(), Vec::new());
        for at in links {
            let change = round.changes.iter().find(|c| {
                matches!(&c.change, About::Node { node, part, .. } if (node, part) == (&at.0, &at.1))
            });
            if change.is_some_and(|change| change.fate == (Fate::Take {})) {
                theirs.push(at.clone());
            } else if written(&r.here, at) != written(&r.there, at) {
                nodes.push(at.0.clone());
                if change.is_none() {
                    mine.push(at.clone());
                }
            }
        }
        let known = theirs.iter().all(|at| self.clashing.contains_key(at));
        if known && !theirs.is_empty() {
            self.given_up.extend(mine);
        }
        for at in theirs {
            self.clashing.entry(at).or_insert_with(|| nodes.clone());
        }
    }
}

/// The node whose move, or merge, was cancelled as it closes a circle.
fn in_a_circle(flag: &StateFlag) -> Option<(&NodeId, bool)> {
    match flag {
        StateFlag::ParentCycle { node } => Some((node, false)),
        StateFlag::MergeCycle { node } => Some((node, true)),
        _ => None,
    }
}

/// The group in which `node` shows if it was put into `parent`.
fn place(state: &Effective, node: &NodeId, parent: Option<NodeId>) -> Option<NodeId> {
    let mut at = state.followed(&parent?).clone();
    // The links have no cycles, so there are never more steps than nodes.
    for _ in 0..state.nodes.len() {
        let group = state.node(&at).filter(|_| &at != node)?;
        if !group.deleted {
            return Some(at);
        }
        at = NodeId::Group(group.parent.clone()?);
    }
    None
}

/// The moves or merges that make the circle in which the one of `node` was cancelled.
fn circle(state: &Effective, node: &NodeId, merges: bool) -> Vec<(NodeId, Part)> {
    let mut out = Vec::new();
    for node in state.cycle_of(node, merges) {
        if merges {
            out.push((node.id.clone(), Part::MergedInto));
            continue;
        }
        out.push((node.id.clone(), Part::Parent));
        // It is in what its group is merged into.
        if let Some(parent) = link(state, &node.id, Part::Parent) {
            let merged = state.merge_chain(&parent);
            let merged = merged.filter(|id| state.merged.contains_key(*id));
            out.extend(merged.map(|id| (id.clone(), Part::MergedInto)));
        }
    }
    out
}

/// Nodes that are the same as one of mine.
struct Twins {
    /// The one with the smallest id. The others, one of which can be mine, are merged into it.
    stays: NodeId,
    others: Vec<NodeId>,
    description: Option<String>,
}

/// Everything in which the copies differ, gone through once.
struct Round<'a> {
    r: &'a Reading,
    used: [&'a Used; 2],
    choices: &'a Choices<'a>,
    fit: &'a Fit,
    changes: Vec<Change>,
    writes: CodebookRegs,
    /// What becomes of each new node. While that is not decided, it shows as if it came in.
    fates: BTreeMap<NodeId, Fate>,
    /// Whether nodes are to be deleted, where a copy changed that.
    deleted: BTreeMap<NodeId, bool>,
    /// By the node of mine.
    twins: BTreeMap<NodeId, Twins>,
    /// What the copies show in each group and at the top level, in the order it is to have.
    orders: Vec<(Option<NodeId>, Vec<NodeId>)>,
    /// Nodes that both copies show in the same place, though they were moved.
    unmoved: Vec<NodeId>,
}

impl<'a> Round<'a> {
    fn run(r: &'a Reading, used: [&'a Used; 2], choices: &'a Choices<'a>, fit: &'a Fit) -> Self {
        let mut round = Self {
            r,
            used,
            choices,
            fit,
            changes: Vec::new(),
            writes: CodebookRegs::default(),
            fates: BTreeMap::new(),
            deleted: BTreeMap::new(),
            twins: BTreeMap::new(),
            orders: Vec::new(),
            unmoved: Vec::new(),
        };
        round.deletions();
        round.new_nodes();
        round.find_twins();
        let ids = r.together.regs.keys();
        let mut wanted: BTreeMap<&NodeId, Option<Values>> = BTreeMap::new();
        for id in ids {
            wanted.insert(id, round.values(id));
        }
        round.unite(&mut wanted);
        for (id, values) in wanted {
            round.want(id, values);
        }
        let groups = r.together.regs.keys().filter(|id| id.as_group().is_some());
        for group in groups.map(Some).chain([None]) {
            let order = round.order(group);
            round.orders.push((group.cloned(), order));
        }
        round
    }

    /// What comes out, written by `me`.
    fn state(&self, me: &CoderId) -> Effective {
        if self.writes == CodebookRegs::default() {
            return self.r.together.clone();
        }
        let mut docs = Docs::clone(&self.r.copies.joined);
        if let Some(mine) = docs.get_mut(me) {
            mine.book_mut(&self.r.book).join(&self.writes);
        }
        let docs: Vec<_> = docs.values().collect();
        Effective::build(&docs, &self.r.book, &BTreeSet::new())
    }

    /// Marks the changes that make no difference in what comes out.
    fn find_moot(&mut self, state: &Effective) {
        let moot = self.changes.iter().map(|c| self.is_moot(&c.change, state));
        let moot: Vec<bool> = moot.collect();
        for (change, moot) in self.changes.iter_mut().zip(moot) {
            change.moot = moot;
        }
    }

    fn is_moot(&self, about: &About, state: &Effective) -> bool {
        let (here, there) = (&self.r.here, &self.r.there);
        let exists = |id: &NodeId| state.node(id).is_some_and(|n| !n.deleted);
        let live = |id: &NodeId| state.is_live(id) || self.twins.contains_key(id);
        match about {
            About::Node { node, part, .. } => match part {
                Part::Deleted => false,
                Part::MergedInto => {
                    let into = |copy| {
                        let into = link(copy, node, Part::MergedInto).filter(exists)?;
                        let into = self.stands_for(&into);
                        (into != self.stands_for(node)).then(|| into.clone())
                    };
                    !exists(node) || into(here) == into(there)
                }
                Part::Parent => {
                    let place = |copy| place(state, node, link(copy, node, Part::Parent));
                    !live(node) || place(here) == place(there)
                }
                Part::Description => {
                    let twins = self.twins.get(node);
                    !live(node) || twins.is_some_and(|t| t.description.is_some())
                }
                _ => !live(node),
            },
            About::Order { group, .. } => {
                // Only what both have there and is there in the end has an order to speak of.
                let inside = |copy: &Effective| {
                    self.one_of_each(copy.children(group.as_ref()).iter().cloned())
                };
                let (mine, theirs) = (inside(here), inside(there));
                let stays: BTreeSet<&NodeId> = state.children(group.as_ref()).iter().collect();
                let both: BTreeSet<&NodeId> = mine.iter().filter(|id| stays.contains(id)).collect();
                let both: BTreeSet<&NodeId> =
                    theirs.iter().filter(|id| both.contains(id)).collect();
                let of_both = |ids: &'_ [NodeId]| -> Vec<NodeId> {
                    ids.iter().filter(|id| both.contains(id)).cloned().collect()
                };
                of_both(&mine) == of_both(&theirs)
            }
            _ => false,
        }
    }

    fn settle(&mut self, new: New) -> Fate {
        let change = self.choices.settle(new, |_| None);
        let fate = change.fate.clone();
        self.changes.push(change);
        fate
    }

    fn about(&self, node: &NodeId, part: Part) -> About {
        About::Node {
            codebook: self.r.book.clone(),
            node: node.clone(),
            part,
        }
    }

    /// What was deleted or restored, action by action.
    fn deletions(&mut self) {
        let r = self.r;
        let deleted = |state: &Effective, id: &NodeId| state.node(id).is_some_and(|n| n.deleted);
        for d in &r.there.trash {
            let nodes = d
                .nodes
                .iter()
                .filter(|id| has(&r.here, id) && !deleted(&r.here, id));
            let news = |id: &&NodeId| r.compare(id, Part::Deleted).relation.is_news();
            let nodes: Vec<&NodeId> = nodes.filter(news).collect();
            let by = Some(d.decided.clone());
            let why = self.since(&nodes, true);
            self.deletion(&d.top, &nodes, by, why);
        }
        for d in &r.here.trash {
            let nodes = d
                .nodes
                .iter()
                .filter(|id| has(&r.there, id) && !deleted(&r.there, id));
            let compared = nodes.map(|id| (id, r.compare(id, Part::Deleted)));
            let (restored, kept): (Vec<_>, Vec<_>) =
                compared.partition(|(_, c)| c.relation.is_news());
            if let Some((_, first)) = restored.first() {
                let nodes: Vec<&NodeId> = restored.iter().map(|(id, _)| *id).collect();
                self.deletion(&d.top, &nodes, first.by.clone(), (None, 0));
                continue;
            }
            // Only my copy deleted it. If the other one went on with it, not knowing, that has to
            // be decided again.
            let nodes = kept.iter().filter(|(_, c)| !c.they_know_mine);
            let nodes: Vec<&NodeId> = nodes.map(|(id, _)| *id).collect();
            let (why, _) = self.since(&nodes, false);
            if why.is_some() {
                self.deletion(&d.top, &nodes, None, (why, 0));
            }
        }
    }

    /// What one copy did with nodes that the other deleted without knowing it, and when.
    fn since(&self, nodes: &[&NodeId], here: bool) -> (Option<Why>, u64) {
        let [mine, theirs] = self.used;
        let (changed, used) = if here {
            (&self.r.changed_here, mine)
        } else {
            (&self.r.changed_there, theirs)
        };
        let codes = nodes.iter().filter_map(|id| id.as_code());
        let uses = codes.filter_map(|c| used.codes.get(&(self.r.book.clone(), c.clone())));
        let changed = nodes.iter().filter_map(|id| changed.get_key_value(*id));
        since(changed, uses.copied().fold(Uses::default(), Uses::and))
    }

    /// Nodes that one copy has deleted and the other has not. It has to be decided if there is a
    /// reason `why`, and again if my copy changed that since.
    fn deletion(
        &mut self,
        top: &NodeId,
        nodes: &[&NodeId],
        by: Option<Decision>,
        (why, last): (Option<Why>, u64),
    ) {
        let first = nodes.iter().find(|id| **id == top).or(nodes.first());
        let Some(first) = first else { return };
        let was = self.r.here.node(first).is_some_and(|n| n.deleted);
        let since = self.r.compare(first, Part::Deleted).since;
        let fate = self.settle(New {
            out: self.r.closed,
            ..New::of(self.about(first, Part::Deleted), by, since)
                .and_since(last)
                .asking(why)
        });
        for id in nodes {
            self.deleted.insert((*id).clone(), was != fate.taken());
        }
    }

    /// New codes and groups, from the top down.
    fn new_nodes(&mut self) {
        let (r, here, there) = (self.r, &self.r.here, &self.r.there);
        let new = there.displayed().into_iter();
        let new: Vec<NodeId> = new.filter(|id| has(there, id) && !has(here, id)).collect();
        if new.is_empty() {
            return;
        }
        // My nodes by name, but for those whose name was known to whoever made the new ones.
        let mut named: BTreeMap<(NodeKind, String), Vec<NodeId>> = BTreeMap::new();
        for id in here.displayed() {
            if self.can_be_joined(&id) && !r.compare(&id, Part::Name).they_know_mine {
                let name = here.node(&id).map_or("", |n| n.name.as_str());
                named
                    .entry((id.kind(), name_key(name)))
                    .or_default()
                    .push(id);
            }
        }
        let mut matched: BTreeSet<NodeId> = BTreeSet::new();
        // How mine are described as far as others that are the same say something else.
        let mut described: BTreeMap<NodeId, String> = BTreeMap::new();
        for id in new {
            let Some(node) = there.node(&id) else {
                continue;
            };
            let around = node.displayed_parent.clone().map(NodeId::Group);
            let fate_around = around.as_ref().and_then(|group| self.fates.get(group));
            let stays_out = fate_around == Some(&Fate::Leave {});
            // A group that is the same as one of mine is the same place.
            let place = match fate_around {
                Some(Fate::Same { node, .. }) => Some(node.clone()),
                _ => around,
            };
            let same_name = named.get(&(id.kind(), name_key(&node.name)));
            let same_name = same_name.into_iter().flatten();
            let same_name: Vec<&NodeId> = same_name.filter(|id| !matched.contains(*id)).collect();
            let place_of = |id: &NodeId| here.node(id)?.displayed_parent.clone().map(NodeId::Group);
            let twin = same_name.iter().find(|id| place_of(id) == place).copied();
            let theirs = &node.description;
            let described_differently = |mine: &NodeId| {
                let text = here.node(mine).map_or("", |n| n.description.as_str());
                let mine = described.get(mine).map_or(text, String::as_str);
                !mine.is_empty() && !theirs.is_empty() && mine != theirs
            };
            let changed = same_name.iter().map(|mine| last_changed(here, mine));
            let last = changed.max().unwrap_or(0);
            let (preset, why) = match twin {
                Some(twin) if described_differently(twin) => (
                    Preset::Describe(twin.clone(), theirs.clone()),
                    Some(Why::OtherDescription { node: twin.clone() }),
                ),
                Some(twin) => (Preset::Same(twin.clone()), None),
                None if same_name.is_empty() => (Preset::Take, None),
                None => {
                    let nodes = same_name.into_iter().cloned().collect();
                    (Preset::Ask, Some(Why::SameName { nodes }))
                }
            };
            let made = there.regs.get(&id).and_then(|regs| regs.get(&Part::Made));
            let by = made.and_then(|made| match &made.v {
                Said::Made(by) => Some(Decision {
                    t: made.t,
                    by: by.clone(),
                }),
                _ => None,
            });
            let about = About::NewNode {
                codebook: r.book.clone(),
                node: id.clone(),
            };
            let new = New {
                preset,
                out: r.closed || stays_out,
                why,
                ..New::of(about, by, last)
            };
            let can_be = |mine: &NodeId| mine.kind() == id.kind() && self.can_be_joined(mine);
            let mut change =
                (self.choices).settle(new, |mine| can_be(mine).then(|| last_changed(here, mine)));
            if let Fate::Same { node, description } = &change.fate {
                if description.is_none() && described_differently(node) {
                    change.why = Some(Why::OtherDescription { node: node.clone() });
                    change.ask = true;
                    change.fate = Fate::Open {};
                } else {
                    let text = description.as_ref().unwrap_or(theirs);
                    if description.is_some() || !(text.is_empty() || described.contains_key(node)) {
                        described.insert(node.clone(), text.clone());
                    }
                    matched.insert(node.clone());
                }
            }
            self.fates.insert(id, change.fate.clone());
            self.changes.push(change);
        }
    }

    /// Whether a new node can be the same as this one of mine.
    fn can_be_joined(&self, mine: &NodeId) -> bool {
        let here = &self.r.here;
        here.is_live(mine) && has(here, mine) && self.deleted.get(mine) != Some(&true)
    }

    fn find_twins(&mut self) {
        // The description that was decided last counts, if several were.
        type Same<'a> = (BTreeSet<&'a NodeId>, Option<(Option<usize>, &'a String)>);
        let mut same: BTreeMap<&NodeId, Same> = BTreeMap::new();
        for (new, fate) in &self.fates {
            if let Fate::Same { node, description } = fate {
                let (all, text) = same.entry(node).or_default();
                all.extend([node, new]);
                let decided = self.choices.place(&About::NewNode {
                    codebook: self.r.book.clone(),
                    node: new.clone(),
                });
                let this = description.as_ref().map(|text| (decided, text));
                *text = this
                    .filter(|(at, _)| text.is_none_or(|(last, _)| *at > last))
                    .or(*text);
            }
        }
        let twins = same.into_iter().filter_map(|(mine, (all, text))| {
            let description = text.map(|(_, text)| text);
            let mut all = all.into_iter().cloned();
            let twins = Twins {
                stays: all.next()?,
                others: all.collect(),
                description: description.cloned(),
            };
            Some((mine.clone(), twins))
        });
        self.twins = twins.collect();
    }

    /// What a node is to be; `None` if neither copy shows that anybody made it.
    fn values(&mut self, id: &NodeId) -> Option<Values> {
        let (here, there) = (&self.r.here, &self.r.there);
        if has(here, id) {
            let (mine, theirs) = (Values::of(here, id), Values::of(there, id));
            return Some(self.known(id, mine, theirs));
        }
        has(there, id).then(|| {
            let mut values = Values::of(there, id);
            if self.fates.get(id) == Some(&Fate::Leave {}) || self.fit.buried.contains(id) {
                values.put(Said::Deleted(true));
            }
            values
        })
    }

    /// What a node of my copy is to be.
    fn known(&mut self, id: &NodeId, mine: Values, theirs: Values) -> Values {
        let mut wanted = mine.clone();
        for part in PARTS.into_iter().filter(|part| *part != Part::Deleted) {
            if mine.get(part) != theirs.get(part)
                && let Some(said) = self.part(id, part, &theirs)
            {
                wanted.put(said);
            }
        }
        if let Some(deleted) = self.deleted.get(id) {
            wanted.put(Said::Deleted(*deleted));
        }
        wanted
    }

    /// What a part of such a node that is not the same in both copies is to be instead of what it is
    /// in mine.
    fn part(&mut self, id: &NodeId, part: Part, theirs: &Values) -> Option<Said> {
        let theirs = || theirs.get(part).cloned();
        let (r, key) = (self.r, (id.clone(), part));
        let compared = r.compare(id, part);
        if !compared.relation.is_news() {
            return self.fit.given_up.contains(&key).then(theirs).flatten();
        }
        let parent = |state: &'a Effective| state.node(id).and_then(|n| n.parent.as_ref());
        if part == Part::Parent && parent(&r.here) == parent(&r.there) {
            // It is where it was. Only its group was merged into another, or is not any more.
            if compared.relation == Relation::Both || self.fit.stay.contains(id) {
                return None;
            }
            self.unmoved.push(id.clone());
            return theirs();
        }
        let is_link = matches!(part, Part::Parent | Part::MergedInto);
        let into = is_link.then(|| link(&r.there, id, part)).flatten();
        let stays_out = into.is_some_and(|into| self.fates.get(&into) == Some(&Fate::Leave {}));
        let why = match (self.fit.clashing.get(&key), compared.relation) {
            (Some(nodes), _) => Some(Why::CannotBothHold {
                nodes: nodes.clone(),
            }),
            (None, Relation::Both) => Some(Why::BothChanged {}),
            _ => None,
        };
        let clashing = self.fit.clashing.get(&key).into_iter().flatten();
        let moved = clashing.map(|other| last_changed(&r.here, other)).max();
        let fate = self.settle(New {
            out: r.closed || stays_out,
            ..New::of(self.about(id, part), compared.by, compared.since)
                .and_since(moved.unwrap_or(0))
                .asking(why)
        });
        match (fate, part) {
            (Fate::Take {}, _) => theirs(),
            (Fate::Write { text }, Part::Name) => Some(Said::Name(text)),
            (Fate::Write { text }, Part::Description) => Some(Said::Description(text)),
            _ => None,
        }
    }

    /// Makes one node of those that are the same. The one that stays is called like mine, looks
    /// like it and is where it is.
    fn unite(&self, wanted: &mut BTreeMap<&NodeId, Option<Values>>) {
        for (mine, twins) in &self.twins {
            let all: Vec<&NodeId> = twins.others.iter().chain([&twins.stays]).collect();
            let described = |id: &NodeId| match wanted.get(id)?.as_ref()?.get(Part::Description) {
                Some(Said::Description(text)) if !text.is_empty() => Some(text.clone()),
                _ => None,
            };
            let first = described(mine).or_else(|| all.iter().find_map(|id| described(id)));
            let description = twins.description.clone().or(first).unwrap_or_default();
            let Some(Some(mine)) = wanted.get(mine).cloned() else {
                continue;
            };
            for id in &all {
                let Some(Some(values)) = wanted.get_mut(*id) else {
                    continue;
                };
                values.put(Said::Deleted(false));
                values.put(Said::MergedInto(Some(twins.stays.clone())));
            }
            if let Some(stays) = wanted.get_mut(&twins.stays) {
                let mut values = mine;
                values.put(Said::Description(description));
                values.put(Said::Deleted(false));
                if let Some(Said::MergedInto(Some(into))) = values.get(Part::MergedInto)
                    && all.contains(&into)
                {
                    values.put(Said::MergedInto(None));
                }
                *stays = Some(values);
            }
        }
    }

    /// Writes what is needed for a node to be so, or not to be there.
    fn want(&mut self, id: &NodeId, wanted: Option<Values>) {
        let together = Values::of(&self.r.together, id);
        let wanted = wanted.unwrap_or_else(|| {
            // It was made after the codebook was locked.
            let mut gone = together.clone();
            gone.put(Said::Deleted(true));
            gone
        });
        for said in wanted.unlike(&together) {
            self.write(id, said.clone());
        }
    }

    fn write(&mut self, id: &NodeId, says: Said) {
        let regs = self.writes.nodes.entry(id.clone()).or_default();
        regs.put(self.choices.at.reg(says));
    }

    /// What the copies show in a group, or at the top level, in the order it is to have.
    fn order(&mut self, group: Option<&'a NodeId>) -> Vec<NodeId> {
        let r = self.r;
        let inside = |state: &'a Effective, group: Option<&NodeId>| {
            state.children(group.and_then(NodeId::as_group)).to_vec()
        };
        let united = self.twins.iter().find(|(_, t)| Some(&t.stays) == group);
        if let Some((mine, twins)) = united {
            // What was in mine comes first.
            let others = twins.others.iter().chain([&twins.stays]);
            let others = others.filter(|id| *id != mine);
            let theirs = others.flat_map(|id| inside(&r.there, Some(id)));
            return self.one_of_each(inside(&r.here, Some(mine)).into_iter().chain(theirs));
        }
        let shows = |state: &Effective| group.is_none_or(|id| state.is_live(id));
        let theirs = match (shows(&r.here), shows(&r.there)) {
            (true, true) => self.takes_their_order(group),
            (mine, theirs) => theirs && !mine,
        };
        let order = inside(if theirs { &r.there } else { &r.here }, group);
        self.one_of_each(order.into_iter())
    }

    fn takes_their_order(&mut self, group: Option<&NodeId>) -> bool {
        let compared = self.r.compare_order(group);
        if !compared.relation.is_news() {
            return false;
        }
        let about = About::Order {
            codebook: self.r.book.clone(),
            group: group.and_then(NodeId::as_group).cloned(),
        };
        let fate = self.settle(New {
            out: self.r.closed || compared.relation == Relation::Both,
            ..New::of(about, compared.by, compared.since)
        });
        fate.taken()
    }

    /// The node that stays if this one is the same as another.
    fn stands_for<'b>(&'b self, id: &'b NodeId) -> &'b NodeId {
        let twins = self.twins.values().find(|twins| twins.others.contains(id));
        twins.map_or(id, |twins| &twins.stays)
    }

    fn one_of_each(&self, ids: impl Iterator<Item = NodeId>) -> Vec<NodeId> {
        let mut seen = BTreeSet::new();
        let ids = ids.map(|id| self.stands_for(&id).clone());
        ids.filter(|id| seen.insert(id.clone())).collect()
    }

    /// Moves or merges can still go round in a circle, if I decided so. The one that gives way is
    /// taken back, so that it stays the same one whatever is written later. Returns whether there
    /// was any.
    fn break_circles(&mut self, state: &Effective) -> bool {
        let r = self.r;
        let mut any = false;
        for flag in &state.flags {
            let Some((node, merges)) = in_a_circle(flag) else {
                continue;
            };
            if r.here.flags.contains(flag) || r.there.flags.contains(flag) {
                continue; // it was the same one there
            }
            let gave_way = |id: &NodeId| {
                let mut before = r.here.flags.iter().filter_map(in_a_circle);
                before.any(|at| at == (id, merges))
            };
            let circle = state.cycle_of(node, merges);
            let mut circle = circle.into_iter().map(|n| &n.id);
            let node = circle.find(|id| gave_way(id)).unwrap_or(node);
            let nowhere = match merges {
                true => Said::MergedInto(None),
                false => Said::Parent(None),
            };
            self.write(node, nowhere);
            any = true;
        }
        any
    }

    /// Writes the order of what is in a group where another would come out. Returns whether that
    /// was needed anywhere.
    fn put_in_order(&mut self, state: &Effective) -> bool {
        let mut any = false;
        for (group, wanted) in std::mem::take(&mut self.orders) {
            let there = state.children(group.as_ref().and_then(NodeId::as_group));
            let known: BTreeSet<&NodeId> = wanted.iter().collect();
            let inside: BTreeSet<&NodeId> = there.iter().collect();
            let mut wanted = wanted.iter().filter(|id| inside.contains(id));
            if (there.iter().filter(|id| known.contains(id))).eq(wanted.clone()) {
                continue;
            }
            // Whatever else is there keeps its place.
            let order = there.iter().map(|id| match known.contains(id) {
                true => wanted.next().unwrap_or(id),
                false => id,
            });
            let order: Vec<NodeId> = order.cloned().collect();
            match group {
                Some(id) => self.write(&id, Said::Children(order)),
                None => self.writes.root_children = Some(self.choices.at.reg(order)),
            }
            any = true;
        }
        any
    }
}
