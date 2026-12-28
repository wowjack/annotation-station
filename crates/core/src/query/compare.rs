//! Coders beside each other: the units they coded differently, and how far they agree.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::page::{PageUnit, Whose, page_unit, placed};
use crate::agreement::{AgreementInfo, PairAgreement, Tally};
use crate::error::{CoreError, Result};
use crate::ids::{CoderId, NodeId};
use crate::session::Session;
use crate::view::engine::scope_units;
use crate::view::{Scope, View};

/// Which units of its scope a comparison lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Show {
    All,
    /// As the `disagreement` filter.
    Disagreements,
    /// Units without a consensus.
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CompareInfo {
    /// Units in scope.
    pub in_scope: usize,
    /// Those of them that are not listed because I have not coded them, while units are coded
    /// independently.
    pub withheld: usize,
    /// Units listed, over all pages.
    pub total: usize,
    pub pages: usize,
    /// The page shown (0-based).
    pub page: usize,
    pub units: Vec<CompareUnit>,
    /// Units whose consensus `accept_unanimous` would set in this scope.
    pub unanimous: usize,
    /// Those of them that have a different consensus now.
    pub unanimous_replacing: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CompareUnit {
    /// Its position and neighbors are those in the scope's view, or in `view` unfiltered.
    pub unit: PageUnit,
    pub disagreement: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct AgreementPairsInfo {
    pub pairs: Vec<PairAgreement>,
}

pub(super) fn compare(
    session: &Session,
    view: &View,
    scope: &Scope,
    show: Show,
    page: usize,
) -> Result<CompareInfo> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let all = match scope {
        Scope::View { view } => placed(session, view, &[])?,
        Scope::All {} | Scope::Units { .. } => {
            let unfiltered = View {
                filters: Vec::new(),
                ..view.clone()
            };
            placed(session, &unfiltered, &[])?
        }
    };
    let size = (view.page_size as usize).max(1);

    let mut listed = Vec::new();
    let (mut withheld, mut unanimous, mut unanimous_replacing) = (0, 0, 0);
    for (position, p) in all.iter().enumerate() {
        if !in_scope.contains_key(&p.index) {
            continue;
        }
        let unit = p.unit;
        if eff.withholds(&unit.id, session.identity()) {
            withheld += 1;
            continue;
        }
        let current = eff.consensus.get(&unit.id);
        if let Some(set) = eff.unanimous(&unit.id)
            && current.is_none_or(|c| &c.v != set)
        {
            unanimous += 1;
            unanimous_replacing += usize::from(current.is_some());
        }
        let disagreement = eff.disagreement(&unit.id);
        if match show {
            Show::All => true,
            Show::Disagreements => disagreement,
            Show::Unresolved => current.is_none(),
        } {
            listed.push((position, disagreement));
        }
    }
    let pages = listed.len().div_ceil(size);
    let page = page.min(pages.saturating_sub(1));
    Ok(CompareInfo {
        in_scope: in_scope.len(),
        withheld,
        total: listed.len(),
        pages,
        page,
        units: listed
            .iter()
            .skip(page * size)
            .take(size)
            .filter_map(|(position, disagreement)| {
                Some(CompareUnit {
                    unit: page_unit(session, &all, *position, Whose::Everyones, None)?,
                    disagreement: *disagreement,
                })
            })
            .collect(),
        unanimous,
        unanimous_replacing,
    })
}

/// Counts the codings of `coders`, or of everyone who coded a unit in scope.
pub(super) fn tally(session: &Session, scope: &Scope, coders: Option<&[CoderId]>) -> Result<Tally> {
    let eff = session.effective();
    let in_scope = scope_units(scope, &session.view_context())?;
    let units = || in_scope.values().map(|u| &u.id);
    let coders: BTreeSet<CoderId> = match coders {
        Some(chosen) => chosen.iter().cloned().collect(),
        None => eff
            .coders
            .iter()
            .filter(|(_, s)| units().any(|u| s.codes.contains_key(u)))
            .map(|(id, _)| id.clone())
            .collect(),
    };
    if let Some(unknown) = coders.iter().find(|c| !eff.coders.contains_key(*c)) {
        return Err(CoreError::invalid_request(format!(
            "there is no coder {unknown}"
        )));
    }
    if coders.len() < 2 {
        return Err(CoreError::invalid_request(
            "agreement needs at least two coders",
        ));
    }
    Ok(Tally::new(eff, &coders, units()))
}

/// The agreement of `coders`, code by code.
pub(crate) fn agreement(
    session: &Session,
    scope: &Scope,
    coders: Option<&[CoderId]>,
) -> Result<AgreementInfo> {
    let live = session.effective().displayed();
    Ok(tally(session, scope, coders)?.info(live.iter().filter_map(NodeId::as_code)))
}
