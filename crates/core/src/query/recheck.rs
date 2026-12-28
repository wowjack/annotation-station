//! What I should look at again, and why (SPEC §4.12).

use std::collections::BTreeMap;

use serde::Serialize;

use super::codebook::NodeRef;
use crate::ids::{BatchId, CodeId, CoderId, NodeId, UnitId};
use crate::merge::Effective;
use crate::model::Color;
use crate::recheck::{CodeChange, Learned, News};
use crate::session::Session;

/// What I learned of about a code, which is called and described as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CodeNews {
    pub change: CodeChange,
    pub code: CodeId,
    pub name: String,
    pub description: String,
    pub color: Option<Color>,
    /// What it is merged into, if it is.
    pub into: Option<NodeRef>,
    /// Who changed it and when, and when I learned of that.
    pub by: Option<CoderId>,
    pub t: u64,
    pub learned: u64,
}

/// Why I should look at a unit again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct UnitNews {
    /// Changes of its codes, and new codes. The last ones that I learned of come first.
    pub codes: Vec<CodeNews>,
    pub values: Option<NewValues>,
}

/// Other values that a unit has now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct NewValues {
    /// The import that they are from.
    pub batch: BatchId,
    /// What it would say without that import, for the fields that say something else now.
    pub before: BTreeMap<String, String>,
}

/// Everything that I should look at again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct RecheckInfo {
    pub units: Vec<UnitId>,
    /// What changed since I coded them. The last changes that I learned of come first.
    pub codes: Vec<CountedNews>,
    /// How many of them have other values.
    pub values: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CountedNews {
    #[serde(flatten)]
    pub news: CodeNews,
    /// How many units it is a reason to look at again.
    pub units: usize,
}

fn code_news(session: &Session, learned: &Learned) -> CodeNews {
    let eff = session.effective();
    let id = NodeId::Code(learned.code.clone());
    let node = eff.node(&id);
    let into = (learned.change == CodeChange::Merged).then(|| eff.followed(&id));
    let regs = eff.regs.get(&id);
    let t = regs
        .and_then(|regs| learned.change.stamp(regs))
        .unwrap_or(learned.t);
    CodeNews {
        change: learned.change,
        code: learned.code.clone(),
        name: node.map_or_else(String::new, |n| n.name.clone()),
        description: node.map_or_else(String::new, |n| n.description.clone()),
        color: node.and_then(|n| n.color.clone().or_else(|| n.own_color.clone())),
        into: into.map(|into| NodeRef {
            id: into.clone(),
            name: eff.node(into).map_or_else(String::new, |n| n.name.clone()),
        }),
        by: who_wrote(session, eff, &id, learned.change, t),
        t,
        learned: learned.t,
    }
}

/// Whose register it is that says so, going by its stamp.
fn who_wrote(
    session: &Session,
    eff: &Effective,
    id: &NodeId,
    change: CodeChange,
    t: u64,
) -> Option<CoderId> {
    let docs = session.project().coders.values();
    let mut wrote = docs.filter(|doc| {
        let regs = doc
            .codebooks
            .get(&eff.codebook)
            .and_then(|b| b.nodes.get(id));
        regs.and_then(|regs| change.stamp(regs)) == Some(t)
    });
    // Of equal stamps, that of the last coder counts.
    wrote.next_back().map(|doc| doc.coder.clone())
}

/// Why I should look at a unit again; `None` if I need not.
pub(super) fn of_unit(session: &Session, news: &News, unit: &UnitId) -> Option<UnitNews> {
    if !session.to_recheck().contains(unit) {
        return None;
    }
    let (_, seen) = news.seen(unit)?;
    let added = news.added().iter().filter(|learned| learned.t >= seen);
    let mut codes: Vec<&Learned> = added.chain(news.codes(unit, seen)).collect();
    sort(session, &mut codes);
    let data = &session.project().data;
    let values = news.values(unit, seen).map(|batch| {
        let is = data.values(batch, unit);
        let was = data.version_without(unit, session.rulings(), &batch.id);
        let was = was.map(|was| data.values(was, unit)).unwrap_or_default();
        let fields = data.all().fields().iter().zip(was.into_iter().zip(is));
        let changed = fields.filter(|(_, (was, is))| was != is);
        NewValues {
            batch: batch.id.clone(),
            before: changed
                .map(|(f, (was, _))| (f.clone(), was.to_owned()))
                .collect(),
        }
    });
    Some(UnitNews {
        codes: codes.into_iter().map(|l| code_news(session, l)).collect(),
        values,
    })
}

/// The last ones first; of those learned of at once, in the order of the codebook.
fn sort(session: &Session, news: &mut [&Learned]) {
    let order = session.effective().displayed();
    let place: BTreeMap<&NodeId, usize> = order.iter().zip(0..).collect();
    news.sort_by_cached_key(|learned| {
        let node = NodeId::Code(learned.code.clone());
        let place = place.get(&node).copied().unwrap_or(usize::MAX);
        (std::cmp::Reverse(learned.t), place, (*learned).clone())
    });
}

pub(super) fn recheck(session: &Session) -> RecheckInfo {
    let units = session.to_recheck();
    let mut info = RecheckInfo {
        units: units.iter().cloned().collect(),
        codes: Vec::new(),
        values: 0,
    };
    let Some(news) = session.news() else {
        return info;
    };
    let mut seen = Vec::new();
    let mut counts: BTreeMap<&Learned, usize> = BTreeMap::new();
    for unit in units {
        let Some((_, since)) = news.seen(unit) else {
            continue;
        };
        seen.push(since);
        info.values += usize::from(news.values(unit, since).is_some());
        for learned in news.codes(unit, since) {
            *counts.entry(learned).or_default() += 1;
        }
    }
    seen.sort_unstable();
    for learned in news.added() {
        // A new code is a reason for every unit that was last looked at before.
        counts.insert(learned, seen.partition_point(|since| *since <= learned.t));
    }
    counts.retain(|_, units| *units > 0);
    let mut order: Vec<&Learned> = counts.keys().copied().collect();
    sort(session, &mut order);
    let counted = order.into_iter().filter_map(|learned| {
        Some(CountedNews {
            news: code_news(session, learned),
            units: *counts.get(learned)?,
        })
    });
    info.codes = counted.collect();
    info
}
