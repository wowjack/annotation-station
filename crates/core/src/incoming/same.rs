//! Codes and groups of mine that a new one is likely to be the same as (SPEC §3.8). They are only
//! suggested: what is the same is decided by whoever merges.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::Basis;
use super::reading::has;
use super::registers::{Docs, Two};
use super::units::{as_it_is, as_it_is_there};
use crate::format::coder::{CoderDoc, Part};
use crate::ids::{CodebookId, CoderId, NodeId, UnitId};
use crate::merge::{Effective, coding_codebook, left_out};
use crate::setup::name_key;

/// How much of two names, or of the units with either code, has to be the same.
const ENOUGH: usize = 500;
const ENOUGH_LETTERS: usize = 600;
const ALL: usize = 1000;
/// On fewer units, two codes meet by chance.
const MIN_UNITS: usize = 3;
/// How many are suggested for a node.
const SUGGESTED: usize = 3;
/// How many pairs of names are looked at. Nobody goes through suggestions for more.
const MAX_PAIRS: usize = 1_000_000;

/// Why two nodes are likely to be the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "alike", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Alike {
    /// They are called alike.
    Name {},
    /// Of the units that users of both coded, `either` have one of the codes and `both` have both.
    Units { both: usize, either: usize },
}

/// One of my nodes that a new one may be the same as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Likely {
    pub node: NodeId,
    pub alike: Alike,
}

/// The likely ones for each new node, the likeliest first.
pub(super) fn find(basis: &Basis) -> BTreeMap<(CodebookId, NodeId), Vec<Likely>> {
    let mut out = BTreeMap::new();
    let (rulings_here, rulings_there) = (as_it_is(basis), as_it_is_there(basis));
    for (book, there) in &basis.there {
        let Some(here) = basis.here.get(book) else {
            continue;
        };
        let new = there.displayed().into_iter().filter(|id| !has(here, id));
        let new: Vec<NodeId> = new.filter(|id| has(there, id)).collect();
        // Whoever knew of mine and made another one meant another one.
        let unknown = |id: &NodeId| {
            let two = Two::of(&basis.copies, |d| {
                d.codebooks.get(book)?.nodes.get(id)?.0.get(&Part::Name)
            });
            !two.they_know_mine
        };
        let mine = here.displayed().into_iter().filter(|id| has(here, id));
        let mine: Vec<NodeId> = mine.filter(unknown).collect();
        if new.is_empty() || mine.is_empty() {
            continue;
        }
        let mut likely: BTreeMap<&NodeId, Vec<(usize, Likely)>> = BTreeMap::new();
        let mut found = |new, mine: &NodeId, share, alike| {
            let node = mine.clone();
            let entry = (share, Likely { node, alike });
            likely.entry(new).or_default().push(entry);
        };
        if new.len().saturating_mul(mine.len()) <= MAX_PAIRS {
            let called = |state: &Effective, ids: &[NodeId]| -> Vec<Name> {
                let name = |id| Name::of(state.node(id).map_or("", |n| n.name.as_str()));
                ids.iter().map(name).collect()
            };
            let (theirs, ours) = (called(there, &new), called(here, &mine));
            for (id, name) in new.iter().zip(&theirs) {
                for (other, own) in mine.iter().zip(&ours) {
                    let share = name.shares_with(own);
                    if share >= ENOUGH_LETTERS && id.kind() == other.kind() {
                        found(id, other, share, Alike::Name {});
                    }
                }
            }
        }
        let copies = &basis.copies;
        let there_counts = |unit: &UnitId| basis.data.version(unit, &rulings_there).is_some();
        let here_counts = |unit: &UnitId| basis.data.version(unit, &rulings_here).is_some();
        let theirs = Used::of(&copies.theirs, book, there, there_counts);
        let ours = Used::of(&copies.mine, book, here, here_counts);
        for ((id, other), both) in theirs.together(&ours) {
            let pair = new.iter().find(|new| *new == id);
            let Some(id) = pair.filter(|_| mine.contains(other)) else {
                continue;
            };
            let either = theirs.besides(id, &ours, other) + ours.besides(other, &theirs, id) - both;
            let share = both * ALL / either.max(1);
            if both >= MIN_UNITS && share >= ENOUGH {
                found(id, other, share, Alike::Units { both, either });
            }
        }
        for (id, mut all) in likely {
            all.sort_by_key(|(share, l)| (Reverse(*share), l.node.clone()));
            let mut seen = BTreeSet::new();
            let once = all.into_iter().map(|(_, likely)| likely);
            let once = once.filter(|l| seen.insert(l.node.clone()));
            let key = (book.clone(), id.clone());
            out.insert(key, once.take(SUGGESTED).collect());
        }
    }
    out
}

/// A name as the pairs of letters in it, in alphabetical order.
struct Name {
    key: String,
    pairs: Vec<(char, char)>,
}

impl Name {
    fn of(name: &str) -> Self {
        let key = name_key(name);
        let mut pairs: Vec<_> = key.chars().zip(key.chars().skip(1)).collect();
        pairs.sort_unstable();
        Self { key, pairs }
    }

    /// How many of the pairs of both names are in both of them, per mille.
    fn shares_with(&self, other: &Self) -> usize {
        if self.key == other.key {
            return ALL;
        }
        let mut theirs = other.pairs.iter().peekable();
        let mut common = 0;
        for pair in &self.pairs {
            while theirs.next_if(|other| *other < pair).is_some() {}
            common += usize::from(theirs.next_if_eq(&pair).is_some());
        }
        2 * common * ALL / (self.pairs.len() + other.pairs.len()).max(1)
    }
}

/// What the codes of a codebook are used on in one copy, as far as that counts.
#[derive(Default)]
struct Used<'a> {
    /// The units that have each code, whoever coded them.
    units: BTreeMap<NodeId, BTreeSet<&'a UnitId>>,
    /// Who has used each code.
    by: BTreeMap<NodeId, BTreeSet<&'a CoderId>>,
    /// The units that each of them coded.
    coded: BTreeMap<&'a CoderId, BTreeSet<&'a UnitId>>,
}

impl<'a> Used<'a> {
    fn of(
        docs: &'a Docs,
        book: &CodebookId,
        state: &Effective,
        there: impl Fn(&UnitId) -> bool,
    ) -> Self {
        let mut out = Self::default();
        let all: Vec<&CoderDoc> = docs.values().collect();
        for (coder, doc) in docs {
            let left_out = left_out(&all, coder);
            for (unit, regs) in &doc.units {
                if &coding_codebook(regs) != book || !there(unit) {
                    continue;
                }
                let codes = regs.codes.as_ref();
                let codes = codes.filter(|c| left_out.on_unit(unit, c.t).is_none());
                let coding = codes.and_then(|c| state.coding(&c.v));
                let Some(codes) = coding else { continue };
                out.coded.entry(coder).or_default().insert(unit);
                for code in codes {
                    let id = NodeId::Code(code);
                    out.by.entry(id.clone()).or_default().insert(coder);
                    out.units.entry(id).or_default().insert(unit);
                }
            }
        }
        out
    }

    /// On how many units a code of this copy and one of the other meet.
    fn together<'b>(&'b self, other: &'b Self) -> BTreeMap<(&'b NodeId, &'b NodeId), usize> {
        let mut there: BTreeMap<&UnitId, Vec<&NodeId>> = BTreeMap::new();
        for (id, units) in &other.units {
            for unit in units {
                there.entry(unit).or_default().push(id);
            }
        }
        let mut out = BTreeMap::new();
        for (id, units) in &self.units {
            for other in units.iter().filter_map(|unit| there.get(unit)).flatten() {
                *out.entry((id, *other)).or_default() += 1;
            }
        }
        out
    }

    /// How many units with a code were coded by somebody who uses the other copy's code, too.
    fn besides(&self, code: &NodeId, other: &Self, theirs: &NodeId) -> usize {
        let users = other.by.get(theirs);
        let coded = |unit: &&&UnitId| {
            let mut users = users.into_iter().flatten();
            users.any(|user| {
                other
                    .coded
                    .get(user)
                    .is_some_and(|all| all.contains(**unit))
            })
        };
        let units = self.units.get(code).into_iter().flatten();
        units.filter(coded).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_alike_if_they_share_most_letters() {
        let share = |a, b| Name::of(a).shares_with(&Name::of(b));
        assert_eq!(share("Joy", "joy "), ALL);
        assert_eq!(share("A", "a"), ALL);
        assert_eq!(share("A", "b"), 0);
        for (a, b) in [
            ("Frustration", "Frustrated"),
            ("Tool failure", "Tool failures"),
            ("Time pressure", "Pressure of time"),
        ] {
            assert!(share(a, b) >= ENOUGH_LETTERS, "{a}, {b}: {}", share(a, b));
            assert_eq!(share(a, b), share(b, a));
        }
        for (a, b) in [("Joy", "Fear"), ("Positive", "Negative"), ("", "Joy")] {
            assert!(share(a, b) < ENOUGH_LETTERS, "{a}, {b}: {}", share(a, b));
        }
    }
}
