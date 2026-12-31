//! What I should look at again, and why (SPEC §4.12).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::format::coder::{CodebookRegs, Said};
use crate::ids::{BatchId, CodeId, CoderId, NodeId, UnitId};
use crate::merge::{Effective, NodeRef};
use crate::model::Color;
use crate::recheck::{CodeChange, Learned, News, is_change};
use crate::session::Session;

/// What I learned of about a code, which is called and described as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodeNews {
    pub change: CodeChange,
    pub code: CodeId,
    pub name: String,
    pub description: String,
    pub color: Option<Color>,
    /// What it is merged into, if it is.
    pub into: Option<NodeRef>,
    /// Who changed it, if that is still known, and when, and when I learned of that.
    pub by: Option<CoderId>,
    pub t: u64,
    pub learned: u64,
}

/// Why I should look at a unit again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct UnitNews {
    /// Changes of its codes, and new codes. The last ones that I learned of come first.
    pub codes: Vec<CodeNews>,
    pub values: Option<NewValues>,
}

/// Other values that a unit has now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct NewValues {
    /// The import that they are from.
    pub batch: BatchId,
    /// What it would say without that import, for the fields that say something else now.
    pub before: BTreeMap<String, String>,
}

/// Everything that I should look at again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct RecheckInfo {
    pub units: Vec<UnitId>,
    /// What changed since I coded them. The last changes that I learned of come first.
    pub codes: Vec<CountedNews>,
    /// How many of them have other values.
    pub values: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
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
    let merged = learned.change == CodeChange::Merged;
    let into = merged.then(|| eff.node(eff.followed(&id))).flatten();
    let (said_of, t) = &learned.of;
    let said_of = NodeId::Code(said_of.clone());
    CodeNews {
        change: learned.change,
        code: learned.code.clone(),
        name: node.map_or_else(String::new, |n| n.name.clone()),
        description: node.map_or_else(String::new, |n| n.description.clone()),
        color: node.and_then(|n| n.color.clone().or_else(|| n.own_color.clone())),
        into: into.map(NodeRef::from),
        by: who_did(session, eff, &said_of, learned.change, *t),
        t: *t,
        learned: learned.t,
    }
}

/// Whose change it is, going by the stamp of its register. A copy of a codebook has the registers
/// of the other one with their stamps, but in the file of whoever copied it; whose they are is found
/// in the other one. `None` if they say something else there by now.
fn who_did(
    session: &Session,
    eff: &Effective,
    id: &NodeId,
    change: CodeChange,
    t: u64,
) -> Option<CoderId> {
    if let Said::Made(coder) = &eff.regs.get(id)?.get(&change.part())?.v {
        return Some(coder.clone());
    }
    let wrote = |book: &CodebookRegs| {
        let copied = book.from.as_ref().is_some_and(|from| t < from.t);
        let said = book
            .nodes
            .get(id)
            .and_then(|regs| regs.0.get(&change.part()));
        !copied && said.is_some_and(|reg| reg.t == t && is_change(&reg.v))
    };
    // Of equal stamps, that of the last coder counts.
    let docs = || session.project().coders.values().rev();
    let here = docs().find(|doc| doc.codebooks.get(&eff.codebook).is_some_and(wrote));
    let doc = here.or_else(|| docs().find(|doc| doc.codebooks.values().any(wrote)));
    doc.map(|doc| doc.coder.clone())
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
