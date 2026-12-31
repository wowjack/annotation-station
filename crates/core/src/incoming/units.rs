//! What is new in the data: imports, and units with other values, left out or brought back.

use std::collections::{BTreeMap, BTreeSet};

use super::decisions::{About, Choices, New, Why};
use super::registers::{Docs, Relation, Two};
use super::{Basis, Outcome};
use crate::data::Rulings;
use crate::format::batch::Batch;
use crate::format::coder::RowVersion;
use crate::ids::{BatchId, UnitId};
use crate::merge::winner::Win;
use crate::merge::{Decision, Won};

/// The units about which the copies may say different things, though both have them: somebody
/// decided about them, or they came with an import that only one copy has.
pub(super) fn differing(basis: &Basis) -> Vec<UnitId> {
    let docs = || basis.copies.joined.iter();
    let decided = docs().flat_map(|(_, doc)| doc.rows.keys());
    let decided = decided.filter(|unit| {
        docs().any(|(id, _)| {
            let ruling = |docs: &'_ Docs| docs.get(id).and_then(|d| d.rows.get(*unit)).cloned();
            ruling(&basis.copies.mine) != ruling(&basis.copies.theirs)
        })
    });
    let in_both = |batch: &&Batch| {
        basis.batches_here.contains(&batch.id) && basis.batches_there.contains(&batch.id)
    };
    let batches = basis.data.batches().iter();
    let imported = batches
        .filter(|b| !in_both(b))
        .flat_map(|b| b.dataset.units());
    let there = |has: &BTreeSet<BatchId>, unit: &UnitId| {
        let mut batches = basis.data.batches().iter().filter(|b| has.contains(&b.id));
        batches.any(|b| b.dataset.unit(unit).is_some())
    };
    let units: BTreeSet<&UnitId> = decided.chain(imported.map(|u| &u.id)).collect();
    let units = units.into_iter();
    let units = units.filter(|u| there(&basis.batches_here, u) && there(&basis.batches_there, u));
    units.cloned().collect()
}

pub(super) fn weigh(basis: &Basis, choices: &Choices, out: &mut Outcome) {
    let data = &basis.data;
    let counts = batches(basis, choices, out);
    // Who decided what in one copy, about the batches it has, as far as they count in the end.
    let rulings = |docs: &Docs, has: &dyn Fn(&BatchId) -> bool| {
        let docs: Vec<_> = docs.values().collect();
        let mut rulings = Rulings::of(&docs);
        for (id, counts) in &counts {
            let counts = *counts && has(id);
            rulings.batches.insert(id.clone(), ruling(basis, counts));
        }
        rulings
    };
    let (here, there) = (&basis.batches_here, &basis.batches_there);
    let mine = rulings(&basis.copies.mine, &|id| here.contains(id));
    let theirs = rulings(&basis.copies.theirs, &|id| there.contains(id));
    let mut before = rulings(&Docs::new(), &|id| here.contains(id) && there.contains(id));
    let now = as_it_is(basis);
    let as_here = Rulings::of(&basis.copies.mine.values().collect::<Vec<_>>());
    let mut all = rulings(&basis.copies.joined, &|_| true);

    for unit in &basis.units {
        let two = Two::of(&basis.copies, |d| d.rows.get(unit));
        if let Some(both) = &two.before {
            before.units.insert(unit.clone(), both.clone().cloned());
        }
        let version = |rulings: &Rulings| data.version(unit, rulings);
        let (m, t) = (version(&mine), version(&theirs));
        let values = |batch: Option<_>| batch.map(|b: &Batch| data.values(b, unit));
        let has = |batches: &BTreeSet<BatchId>, version: Option<&Batch>| {
            version.is_none_or(|b| batches.contains(&b.id))
        };
        let relation = Relation::of(
            (values(m), values(t), values(version(&before))),
            two.i_know_theirs && has(here, t),
            two.they_know_mine && has(there, m),
        );
        let mut wanted = m;
        if relation.is_news() {
            wanted = t;
            // What only shows as before because an import comes in that another gives way to is
            // not worth a word.
            if values(t) != values(version(&now)) {
                let ruled = two.theirs.as_ref().filter(|_| !two.i_know_theirs);
                let by = ruled.map(Win::decided).or_else(|| t.and_then(added));
                let about = About::Unit { unit: unit.clone() };
                let both = relation == Relation::Both;
                // My copy also changes it by adding units, or by leaving out such an import.
                let batches = data.batches().iter().filter(|b| here.contains(&b.id));
                let changed = batches.filter(|b| b.dataset.unit(unit).is_some()).map(|b| {
                    let ruled = as_here.batches.get(&b.id).map_or(0, |ruling| ruling.t);
                    ruled.max(b.added)
                });
                let new = New::of(about, by, two.mine.as_ref().map_or(0, |w| w.t))
                    .and_since(changed.max().unwrap_or(0))
                    .asking(both.then_some(Why::BothChanged {}));
                let ids = [version(&before), m, t].map(|b| b.map(|b| b.id.clone()));
                out.versions.insert(unit.clone(), ids);
                if !out.settle(choices, new).taken() {
                    wanted = m;
                }
            }
        }
        if values(version(&all)) != values(wanted) {
            // One that is left out comes back as the version it was.
            let batch = wanted
                .or_else(|| data.chosen(unit, &mine))
                .or(version(&all));
            let Some(batch) = batch else { continue };
            let version = RowVersion {
                batch: batch.id.clone(),
                counts: wanted.is_some(),
            };
            all.units
                .insert(unit.clone(), ruling(basis, version.clone()));
            out.mine.rows.insert(unit.clone(), choices.at.reg(version));
        }
    }
    let all_count = all.batches.values().all(|b| b.v) && all.units.values().all(|u| u.v.counts);
    if !all_count {
        let units = data.all().units().iter().map(|u| &u.id);
        let absent = units.filter(|id| data.version(id, &all).is_none());
        out.absent = absent.cloned().collect();
    }
    out.rulings = all;
}

/// Whether each batch counts in the end.
fn batches(basis: &Basis, choices: &Choices, out: &mut Outcome) -> BTreeMap<BatchId, bool> {
    let mut all = BTreeMap::new();
    for batch in basis.data.batches() {
        let id = &batch.id;
        let two = Two::of(&basis.copies, |d| d.batches.get(id));
        let counts = |win: &Option<Win<bool>>| win.as_ref().is_none_or(|w| *w.v);
        let (mut wanted, theirs) = (counts(&two.mine), counts(&two.theirs));
        let about = About::Batch { batch: id.clone() };
        let relation = two.relation(|v| v.is_none_or(|v| *v));
        let new = if !basis.batches_here.contains(id) {
            wanted = false;
            theirs.then(|| New::of(about, added(batch), 0))
        } else {
            let by = two.theirs.as_ref().map(Win::decided);
            let since = two.mine.as_ref().map_or(0, |w| w.t);
            relation.is_news().then(|| New::of(about, by, since))
        };
        if new.is_some_and(|new| out.settle(choices, new).taken()) {
            wanted = theirs;
        }
        if counts(&two.joined) != wanted {
            out.mine.batches.insert(id.clone(), choices.at.reg(wanted));
        }
        all.insert(id.clone(), wanted);
    }
    all
}

/// What counts in my copy, where the batches that only the other one has do not.
pub(super) fn as_it_is(basis: &Basis) -> Rulings {
    let only_there = basis.batches_there.difference(&basis.batches_here);
    without(basis, &basis.copies.mine, only_there)
}

/// The same in the other copy.
pub(super) fn as_it_is_there(basis: &Basis) -> Rulings {
    let only_here = basis.batches_here.difference(&basis.batches_there);
    without(basis, &basis.copies.theirs, only_here)
}

/// What these documents say counts, if there are none of some batches.
fn without<'a>(basis: &Basis, docs: &Docs, batches: impl Iterator<Item = &'a BatchId>) -> Rulings {
    let mut rulings = Rulings::of(&docs.values().collect::<Vec<_>>());
    for id in batches {
        // They never counted, so they were not left out after others.
        let never = Won {
            t: 0,
            ..ruling(basis, false)
        };
        rulings.batches.insert(id.clone(), never);
    }
    rulings
}

fn ruling<T>(basis: &Basis, v: T) -> Won<T> {
    Won {
        t: u64::MAX,
        by: basis.mine.coder.clone(),
        v,
    }
}

fn added(batch: &Batch) -> Option<Decision> {
    let by = batch.by.clone()?;
    Some(Decision { t: batch.added, by })
}
