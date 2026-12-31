//! What a coder should look at again (SPEC §4.12): units that they coded before they learned of a
//! change. How they keep what they learned, and when, is in FORMATS §5.13.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::data::{Data, Rulings};
use crate::format::batch::Batch;
use crate::format::coder::{CoderDoc, Coding, Part, Said, UnitRegs};
use crate::ids::{BatchId, CodeId, NodeId, UnitId};
use crate::merge::{CoderState, Effective, coding_codebook};
use crate::model::{Dataset, Reg, Stamp};

/// What of a code changed, so that one could code a unit otherwise. A register of the code says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum CodeChange {
    Added,
    Described,
    Renamed,
    Merged,
    Deleted,
}

impl CodeChange {
    /// The register that says so.
    pub fn part(self) -> Part {
        match self {
            Self::Added => Part::Made,
            Self::Described => Part::Description,
            Self::Renamed => Part::Name,
            Self::Merged => Part::MergedInto,
            Self::Deleted => Part::Deleted,
        }
    }
}

/// Whether what a register says makes a code another one than it was, unlike that it is not merged or
/// not deleted any more.
pub fn is_change(said: &Said) -> bool {
    !matches!(said, Said::MergedInto(None) | Said::Deleted(false))
}

/// A change of a code that a coder learned of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Learned {
    /// When they did.
    pub t: u64,
    pub code: CodeId,
    pub change: CodeChange,
    /// The code that it was then, which can be merged into this one by now, and the stamp of its
    /// register that says so.
    pub of: (CodeId, u64),
}

/// A change of a code, and the stamp of the register that says so.
pub type Says = (CodeId, CodeChange, u64);

/// Instead of the stamp that says that a code was added: they always knew it.
const ALWAYS: u64 = 0;

/// What the coder of `mine` learns of when the codebook that they code with comes to say what
/// `after` does instead of `before`. Nothing is learned twice.
pub fn learned(mine: &CoderDoc, before: &Effective, after: &Effective) -> Vec<Says> {
    let known = live(before);
    // What each code that was there has become, and of how many that is so.
    let mut comes_from: BTreeMap<&CodeId, usize> = BTreeMap::new();
    for code in known.iter().filter_map(|code| after.resolve(code)) {
        *comes_from.entry(code).or_default() += 1;
    }
    let mut out = Vec::new();
    let mut learn = |code: &CodeId, change: CodeChange, of: Option<u64>| {
        let noticed = noticed(mine, code, change).map(|reg| reg.v);
        let known = noticed.is_some_and(|v| v == ALWAYS || Some(v) == of);
        // What nobody wrote, like the name of an unknown code, is nothing to learn of.
        out.extend(of.filter(|_| !known).map(|t| (code.clone(), change, t)));
    };
    for code in live(after).iter().filter(|c| !comes_from.contains_key(c)) {
        learn(
            code,
            CodeChange::Added,
            stamp(after, code, CodeChange::Added),
        );
    }
    for code in &known {
        let now = match after.resolve(code) {
            None => {
                learn(
                    code,
                    CodeChange::Deleted,
                    stamp(after, code, CodeChange::Deleted),
                );
                continue;
            }
            Some(now) if now != code && comes_from.get(now).is_some_and(|n| *n > 1) => {
                learn(
                    code,
                    CodeChange::Merged,
                    stamp(after, code, CodeChange::Merged),
                );
                continue;
            }
            Some(now) => now,
        };
        let node = |eff: &Effective, code: &CodeId| eff.node(&NodeId::Code(code.clone())).cloned();
        let (Some(was), Some(is)) = (node(before, code), node(after, now)) else {
            continue;
        };
        let described = was.description != is.description;
        for (change, differs) in [
            (CodeChange::Added, false),
            (
                CodeChange::Described,
                described && !is.description.is_empty(),
            ),
            (CodeChange::Renamed, was.name != is.name),
        ] {
            if differs {
                learn(now, change, stamp(after, now, change));
            } else if now != code {
                // It goes by another id, and is as new to them as it was.
                let said = stamp(before, code, change);
                let known = noticed(mine, code, change).map(|reg| reg.v);
                learn(now, change, said.filter(|_| said == known));
            }
        }
    }
    out
}

/// What to keep of codes that go away, so that they are not new when they come back: that the coder
/// knew them, unless it is known since when.
pub fn known(mine: &CoderDoc, gone: impl Iterator<Item = CodeId>) -> Vec<Says> {
    let unsaid = gone.filter(|code| noticed(mine, code, CodeChange::Added).is_none());
    unsaid
        .map(|code| (code, CodeChange::Added, ALWAYS))
        .collect()
}

/// The codes of `before` that `after` does not have.
pub fn gone<'a>(before: &Effective, after: &'a Effective) -> impl Iterator<Item = CodeId> + 'a {
    let codes = live(before).into_iter();
    codes.filter(|code| !after.is_live_code(code))
}

fn live(eff: &Effective) -> BTreeSet<CodeId> {
    let codes = eff.nodes.values().filter(|node| node.live);
    codes
        .filter_map(|node| node.id.as_code().cloned())
        .collect()
}

/// The stamp of the register of a code that says so, if one does.
pub fn stamp(eff: &Effective, code: &CodeId, change: CodeChange) -> Option<u64> {
    let said = eff.regs.get(&NodeId::Code(code.clone()))?;
    let won = said.get(&change.part())?;
    is_change(&won.v).then_some(won.t)
}

/// When a coder learned of a change of a code, and of which register.
fn noticed<'a>(mine: &'a CoderDoc, code: &CodeId, change: CodeChange) -> Option<&'a Reg<u64>> {
    mine.noticed.get(code)?.get(&change.part())
}

/// Notes in a coder's document that they know of these changes now.
pub fn learn(mine: &mut CoderDoc, of: Vec<Says>, at: Stamp) {
    for (code, change, t) in of {
        let noticed = mine.noticed.entry(code).or_default();
        noticed.insert(change.part(), at.reg(t));
    }
}

/// The units that a coder has coded and that have other values now, with the batches that have
/// these, when `after` counts instead of what `before` says of each. Nothing is learned twice.
pub fn changed_values<'a>(
    mine: &CoderDoc,
    data: &'a Data,
    before: impl Fn(&UnitId) -> Option<&'a Batch>,
    after: &Rulings,
) -> Vec<(UnitId, BatchId)> {
    let changed = mine.units.iter().filter_map(|(id, regs)| {
        let (_, seen) = last_seen(regs)?;
        let (was, is) = (before(id)?, data.version(id, after)?);
        let changes = was.id != is.id && data.values(was, id) != data.values(is, id);
        let known = (regs.noticed.as_ref()).is_some_and(|reg| reg.v == is.id && reg.t >= seen);
        (changes && !known).then(|| (id.clone(), is.id.clone()))
    });
    changed.collect()
}

/// When a coder coded a unit, and when they last looked at it, going by what they wrote about it.
/// `None` if it has no codes.
pub fn last_seen(regs: &UnitRegs) -> Option<(u64, u64)> {
    let codes = regs.codes.as_ref().filter(|codes| codes.v.is_some())?;
    let carried_over = (regs.coded.as_ref()).filter(|coded| coded.stamp() == codes.stamp());
    let coded = carried_over.map_or(codes.t, |coded| coded.v);
    let right = regs.checked.as_ref().filter(|c| c.v && c.t >= codes.t);
    Some((coded, right.map_or(coded, |checked| checked.t)))
}

/// Whether a coder learned of anything since then that can concern a unit in some codebook.
pub fn learned_since(mine: &CoderDoc, unit: &UnitId, since: u64) -> bool {
    let of_codes = mine.noticed.values().flat_map(BTreeMap::values);
    let of_unit = mine.units.get(unit).and_then(|regs| regs.noticed.as_ref());
    of_unit.is_some_and(|reg| reg.t >= since) || of_codes.into_iter().any(|reg| reg.t >= since)
}

/// What a coder learned of, ready to be asked about each unit.
pub struct News<'a> {
    mine: &'a CoderDoc,
    state: &'a CoderState,
    codebook: &'a Effective,
    dataset: &'a Dataset,
    data: &'a Data,
    rulings: &'a Rulings,
    /// Which other codes count as a code.
    others: BTreeMap<&'a CodeId, Vec<&'a CodeId>>,
    /// New codes, and when they learned of the last one, or 0.
    added: Vec<Learned>,
    last_added: u64,
    /// By code: what is news to those who gave it to a unit.
    changed: BTreeMap<&'a CodeId, Vec<Learned>>,
}

impl<'a> News<'a> {
    /// What is news to the coder of `mine` about what they coded with the codebook that
    /// `effective` is seen through. `None` if they are not one of its coders.
    pub fn of(
        mine: &'a CoderDoc,
        effective: &'a Effective,
        dataset: &'a Dataset,
        data: &'a Data,
        rulings: &'a Rulings,
    ) -> Option<Self> {
        let mut news = Self {
            mine,
            state: effective.coders.get(&mine.coder)?,
            codebook: effective,
            dataset,
            data,
            rulings,
            others: BTreeMap::new(),
            added: Vec::new(),
            last_added: 0,
            changed: BTreeMap::new(),
        };
        if mine.noticed.is_empty() {
            return Some(news);
        }
        for (code, counts_as) in &effective.resolved {
            if let Some(counts_as) = counts_as.as_ref().filter(|other| *other != code) {
                news.others.entry(counts_as).or_default().push(code);
            }
        }
        let live = mine.noticed.keys().filter(|c| effective.is_live_code(c));
        news.added = live
            .filter_map(|c| news.learned(c, CodeChange::Added))
            .collect();
        news.last_added = news.added.iter().map(|l| l.t).max().unwrap_or(0);
        for (code, counts_as) in &effective.resolved {
            let about = news.of_code(code, counts_as.as_ref());
            if !about.is_empty() {
                news.changed.insert(code, about);
            }
        }
        Some(news)
    }

    /// When the coder learned of a change, if that is what the codebook still says.
    fn learned(&self, code: &CodeId, change: CodeChange) -> Option<Learned> {
        let of = noticed(self.mine, code, change)?.v;
        let when = |code: &CodeId| {
            let noticed = noticed(self.mine, code, change).filter(|reg| reg.v == of);
            noticed.filter(|_| stamp(self.codebook, code, change) == Some(of))
        };
        // Or if they learned of it when it went by another id, which can be longer ago.
        let others = self.others.get(code).into_iter().flatten();
        let known = [code].into_iter().chain(others.copied());
        let known = known.filter_map(|code| Some((when(code)?.t, code)));
        let (t, as_code) = known.min_by_key(|(t, _)| *t)?;
        Some(Learned {
            t,
            code: code.clone(),
            change,
            of: (as_code.clone(), of),
        })
    }

    /// What is news about a code to whoever gave it to a unit.
    fn of_code(&self, code: &CodeId, counts_as: Option<&CodeId>) -> Vec<Learned> {
        let Some(counts_as) = counts_as else {
            return self
                .learned(code, CodeChange::Deleted)
                .into_iter()
                .collect();
        };
        let node = NodeId::Code(code.clone());
        let on_the_way = self.codebook.merge_chain(&node).filter_map(NodeId::as_code);
        let merged = on_the_way.filter(|at| *at != counts_as);
        (merged.filter_map(|at| self.learned(at, CodeChange::Merged)))
            .chain(self.learned(counts_as, CodeChange::Described))
            .chain(self.learned(counts_as, CodeChange::Renamed))
            .collect()
    }

    /// The registers of a unit that the coder has coded with this codebook, if that counts, and
    /// the one of the codes.
    fn coded(&self, unit: &UnitId) -> Option<(&'a UnitRegs, &'a Reg<Coding>)> {
        let regs = self.mine.units.get(unit)?;
        let codes = regs.codes.as_ref().filter(|codes| codes.v.is_some())?;
        let counts = self.dataset.unit(unit).is_some()
            && coding_codebook(regs) == self.codebook.codebook
            && self.state.left_out.on_unit(unit, codes.t).is_none();
        counts.then_some((regs, codes))
    }

    /// When the coder coded a unit, and when they last looked at it, which can be later. They knew
    /// what they had learned up to then. `None` if they have not coded it.
    pub fn seen(&self, unit: &UnitId) -> Option<(u64, u64)> {
        last_seen(self.coded(unit)?.0)
    }

    /// Whether anything about a unit is news since then.
    pub fn is_any(&self, unit: &UnitId, since: u64) -> bool {
        self.last_added >= since
            || self.of_its_codes(unit).any(|learned| learned.t >= since)
            || self.values(unit, since).is_some()
    }

    fn of_its_codes(&self, unit: &UnitId) -> impl Iterator<Item = &Learned> {
        let codes = self.coded(unit).and_then(|(_, codes)| codes.v.as_ref());
        let codes = codes.into_iter().flat_map(|set| &set.0);
        codes.filter_map(|code| self.changed.get(code)).flatten()
    }

    /// What of a code of the unit is news since then, each once.
    pub fn codes(&self, unit: &UnitId, since: u64) -> BTreeSet<&Learned> {
        let news = self.of_its_codes(unit);
        news.filter(|learned| learned.t >= since).collect()
    }

    /// The codes that are new.
    pub fn added(&self) -> &[Learned] {
        &self.added
    }

    /// The batch as which the unit counts, if it is news since then that it does.
    pub fn values(&self, unit: &UnitId, since: u64) -> Option<&'a Batch> {
        let noticed = self.mine.units.get(unit)?.noticed.as_ref()?;
        let batch = self.data.version(unit, self.rulings)?;
        (noticed.t >= since && noticed.v == batch.id).then_some(batch)
    }

    /// Every unit that they should look at again.
    pub fn units(&self) -> BTreeSet<UnitId> {
        let units = self.mine.units.keys();
        let concerned = units.filter(|unit| {
            let seen = self.seen(unit);
            seen.is_some_and(|(_, since)| self.is_any(unit, since))
        });
        concerned.cloned().collect()
    }
}
