//! What is left out, by whom and when (SPEC §3.7).

use std::collections::BTreeMap;

use serde::Serialize;

use super::codebook::{BookRef, book_ref};
use super::page::fields_of;
use crate::error::Result;
use crate::format::coder::{Coding, CommentedOn, UnitRegs};
use crate::ids::{BatchId, CodeId, CoderId, CommentId, UnitId};
use crate::merge::{Decision, Effective, LeftOut, NodeRef, Out, coding_codebook};
use crate::session::Session;
use crate::view::Scope;
use crate::view::engine::scope_units;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutInfo {
    /// Newest first. What only comes back with something else in the list is not listed itself.
    pub entries: Vec<LeftOutEntry>,
}

/// What one action left out, as far as it can be brought back with one, too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutEntry {
    pub decided: Decision,
    pub what: LeftOutWork,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum LeftOutWork {
    /// Everything a coder had done by then.
    Coder {
        coder: CoderId,
        /// Units with codes or a flag of theirs.
        units: usize,
        comments: usize,
    },
    Codings {
        coder: CoderId,
        units: Vec<LeftOutCoding>,
    },
    Comments {
        coder: CoderId,
        comments: Vec<LeftOutComment>,
    },
    Units {
        units: Vec<LeftOutUnit>,
    },
    Batch {
        batch: BatchId,
        units: usize,
    },
}

/// A coder's codes and flag on a unit, as far as they are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutCoding {
    pub unit: UnitId,
    /// The codes, none where nothing applies; `null` if there is only a flag, or if it was coded
    /// with another codebook.
    pub codes: Option<Vec<CodeId>>,
    /// That other codebook.
    pub codebook: Option<BookRef>,
    pub flagged: bool,
    /// None of this is told while units are coded independently and I have not coded this one.
    pub withheld: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutComment {
    pub id: CommentId,
    pub on: CommentedOn,
    /// The code or group it is on, if the codebook has it.
    pub node: Option<NodeRef>,
    /// `null` if it is withheld.
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutUnit {
    pub id: UnitId,
    /// Its values, as it would come back.
    pub fields: BTreeMap<String, String>,
}

/// My coding of a unit, if it is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OwnLeftOut {
    pub decided: Decision,
    /// With everything I had done by then, so it only comes back with all of it.
    pub with_all: bool,
    pub coding: LeftOutCoding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct LeftOutCounts {
    /// Units whose codes are left out, for every coder with any.
    pub codings: BTreeMap<CoderId, usize>,
}

/// What a coder said on a unit: the codes, as far as they still say anything, and the flag, each
/// with how it is left out if it is.
struct Said<'a> {
    codes: Option<(&'a Coding, Option<Out>)>,
    flag: Option<Option<Out>>,
}

impl<'a> Said<'a> {
    fn on(eff: &Effective, left_out: &LeftOut, unit: &UnitId, regs: &'a UnitRegs) -> Self {
        let with_another = coding_codebook(regs) != eff.codebook;
        let codes = (regs.codes.as_ref())
            .filter(|c| c.v.is_some() && (with_another || eff.coding(&c.v).is_some()));
        let flag = regs.discuss.as_ref().filter(|d| d.v);
        Self {
            codes: codes.map(|c| (&c.v, left_out.on_unit(unit, c.t))),
            flag: flag.map(|d| left_out.on_unit(unit, d.t)),
        }
    }

    fn outs(&self) -> impl Iterator<Item = &Out> {
        let codes = self.codes.iter().filter_map(|(_, out)| out.as_ref());
        codes.chain(self.flag.iter().flatten())
    }

    /// The codes and the flag for which `which` holds.
    fn coding(
        &self,
        eff: &Effective,
        unit: &UnitId,
        regs: &UnitRegs,
        which: impl Fn(&Out) -> bool,
    ) -> LeftOutCoding {
        let codes = (self.codes.as_ref())
            .filter(|(_, out)| out.as_ref().is_some_and(&which))
            .map(|(coding, _)| *coding);
        let book = coding_codebook(regs);
        let here = book == eff.codebook;
        LeftOutCoding {
            unit: unit.clone(),
            codes: codes
                .filter(|_| here)
                .and_then(|coding| eff.coding(coding))
                .map(|set| set.into_iter().collect()),
            codebook: (codes.is_some() && !here).then(|| book_ref(eff, &book)),
            flagged: self.flag.iter().flatten().any(which),
            withheld: false,
        }
    }
}

fn alone(out: &Out) -> Option<&Decision> {
    match out {
        Out::Alone(decided) => Some(decided),
        Out::WithAll(_) => None,
    }
}

/// Everything that is left out, newest first.
pub(super) fn left_out(session: &Session) -> LeftOutInfo {
    let mut entries = of_the_data(session);
    let eff = session.effective();
    for (coder, doc) in &session.project().coders {
        let Some(left_out) = eff.coders.get(coder).map(|s| &s.left_out) else {
            continue;
        };
        let mut codings: BTreeMap<Decision, Vec<LeftOutCoding>> = BTreeMap::new();
        let mut comments: BTreeMap<Decision, Vec<LeftOutComment>> = BTreeMap::new();
        let mut with_all: Option<(Decision, usize, usize)> = None;
        let counting = |unit: &UnitId| session.dataset().unit(unit).is_some();
        let me = session.identity();
        let withheld = |unit: &UnitId| Some(coder) != me && eff.withholds(unit, me);

        for (unit, regs) in doc.units.iter().filter(|(id, _)| counting(id)) {
            let said = Said::on(eff, left_out, unit, regs);
            if let Some(decided) = said.outs().find_map(alone) {
                let coding = if withheld(unit) {
                    LeftOutCoding {
                        unit: unit.clone(),
                        codes: None,
                        codebook: None,
                        flagged: false,
                        withheld: true,
                    }
                } else {
                    said.coding(eff, unit, regs, |out| alone(out).is_some())
                };
                codings.entry(decided.clone()).or_default().push(coding);
            }
            for out in said.outs() {
                if let Out::WithAll(decided) = out {
                    with_all.get_or_insert((decided.clone(), 0, 0)).1 += 1;
                    break;
                }
            }
        }
        let on_what_counts = doc.comments_on().filter(|(on, _)| match on {
            CommentedOn::Unit { unit } => counting(unit),
            CommentedOn::Node { .. } => true,
        });
        let comments_on =
            on_what_counts.flat_map(|(on, comments)| comments.iter().map(move |c| (on.clone(), c)));
        for (on, (id, comment)) in comments_on {
            if comment.v.deleted {
                continue;
            }
            match left_out.comment(id, comment.t) {
                Some(Out::Alone(decided)) => {
                    let (node, told) = match &on {
                        CommentedOn::Unit { unit } => (None, !withheld(unit)),
                        CommentedOn::Node { node } => (eff.node(node), true),
                    };
                    comments.entry(decided).or_default().push(LeftOutComment {
                        id: id.clone(),
                        node: node.map(NodeRef::from),
                        on,
                        text: told.then(|| comment.v.text.clone()),
                    });
                }
                Some(Out::WithAll(decided)) => with_all.get_or_insert((decided, 0, 0)).2 += 1,
                None => {}
            }
        }

        let coder = || coder.clone();
        entries.extend(with_all.map(|(decided, units, comments)| LeftOutEntry {
            decided,
            what: LeftOutWork::Coder {
                coder: coder(),
                units,
                comments,
            },
        }));
        entries.extend(codings.into_iter().map(|(decided, units)| LeftOutEntry {
            decided,
            what: LeftOutWork::Codings {
                coder: coder(),
                units,
            },
        }));
        entries.extend(
            comments
                .into_iter()
                .map(|(decided, comments)| LeftOutEntry {
                    decided,
                    what: LeftOutWork::Comments {
                        coder: coder(),
                        comments,
                    },
                }),
        );
    }
    entries.sort_by(|a, b| b.decided.cmp(&a.decided));
    LeftOutInfo { entries }
}

/// Who left out a batch, and when; `None` if it counts.
pub(super) fn of_batch(session: &Session, batch: &BatchId) -> Option<Decision> {
    let ruling = session.rulings().batches.get(batch).filter(|r| !r.v)?;
    Some(ruling.decided())
}

/// The batches that are left out, and the units that are while a batch that has them counts.
fn of_the_data(session: &Session) -> Vec<LeftOutEntry> {
    let (data, rulings) = (&session.project().data, session.rulings());
    let mut entries = Vec::new();
    for batch in data.batches() {
        if let Some(decided) = of_batch(session, &batch.id) {
            entries.push(LeftOutEntry {
                decided,
                what: LeftOutWork::Batch {
                    batch: batch.id.clone(),
                    units: batch.dataset.len(),
                },
            });
        }
    }
    let mut units: BTreeMap<Decision, Vec<LeftOutUnit>> = BTreeMap::new();
    for (id, ruling) in rulings.units.iter().filter(|(_, r)| !r.v.counts) {
        let version = data.chosen(id, rulings).map(|b| &b.dataset);
        if let Some((dataset, unit)) = version.and_then(|d| Some((d, d.unit(id)?))) {
            let entry = units.entry(ruling.decided()).or_default();
            entry.push(LeftOutUnit {
                id: id.clone(),
                fields: fields_of(dataset, unit),
            });
        }
    }
    entries.extend(units.into_iter().map(|(decided, units)| LeftOutEntry {
        decided,
        what: LeftOutWork::Units { units },
    }));
    entries
}

/// How many codings made with the codebook the state is seen through are left out, of the units
/// in `scope`.
pub(super) fn counts(session: &Session, scope: &Scope) -> Result<LeftOutCounts> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let mut codings = BTreeMap::new();
    for (coder, doc) in &session.project().coders {
        let Some(left_out) = eff.coders.get(coder).map(|s| &s.left_out) else {
            continue;
        };
        if left_out == &LeftOut::default() {
            continue;
        }
        let out = |unit: &UnitId| {
            let regs = doc.units.get(unit)?;
            let coding = Said::on(eff, left_out, unit, regs).coding(eff, unit, regs, |_| true);
            coding.codes
        };
        let left_out = in_scope.values().filter_map(|u| out(&u.id)).count();
        if left_out > 0 {
            codings.insert(coder.clone(), left_out);
        }
    }
    Ok(LeftOutCounts { codings })
}

/// How many codings of a coder are left out, made with any codebook.
pub(super) fn codings(session: &Session, coder: &CoderId, left_out: &LeftOut) -> usize {
    let doc = session.project().coders.get(coder);
    let Some(doc) = doc.filter(|_| left_out != &LeftOut::default()) else {
        return 0;
    };
    let out = |(unit, regs): &(&UnitId, &UnitRegs)| {
        let said = Said::on(session.effective(), left_out, unit, regs);
        matches!(said.codes, Some((_, Some(_)))) && session.dataset().unit(unit).is_some()
    };
    doc.units.iter().filter(out).count()
}

/// The current coder's codes of a unit, if they are left out.
pub(super) fn mine(session: &Session, unit: &UnitId) -> Option<OwnLeftOut> {
    let eff = session.effective();
    let left_out = &eff.coders.get(session.identity()?)?.left_out;
    let regs = session.own_document()?.units.get(unit)?;
    let said = Said::on(eff, left_out, unit, regs);
    let (_, Some(out)) = said.codes.as_ref()? else {
        return None;
    };
    let (Out::Alone(decided) | Out::WithAll(decided)) = out;
    Some(OwnLeftOut {
        decided: decided.clone(),
        with_all: alone(out).is_none(),
        coding: said.coding(eff, unit, regs, |_| true),
    })
}
