//! Code frequencies (`crates/core/ARCHITECTURE.md` §12): how many units carry each code
//! in one layer of the work, with group roll-ups and an optional breakdown by a field.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::error::{CoreError, Result};
use crate::ids::{CodeId, NodeId, UnitId, truncate};
use crate::merge::Effective;
use crate::model::{Dataset, Unit};
use crate::view::Who;
use crate::view::engine::{Context, InScope, natural_groups, who_coder};

/// A field with more distinct values than this cannot break a summary down.
pub const MAX_VALUES: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SummaryInfo {
    pub in_scope: usize,
    /// Units in scope the source has coded: what percentages are of.
    pub coded: usize,
    /// The chosen field's values in scope, in natural order, an empty one last.
    pub values: Vec<String>,
    /// Every live node, in codebook order; then the units on which nothing applies.
    pub rows: Vec<SummaryRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SummaryRow {
    /// `null` for the units on which nothing applies.
    pub id: Option<NodeId>,
    /// Units carrying the code; for a group, any code beneath it, each unit once.
    pub total: usize,
    /// The same for each of `values`.
    pub by_value: Vec<usize>,
}

/// The set of codes `source` gave each unit it coded.
fn layer<'a>(
    source: &'a Who,
    ctx: &Context<'a>,
) -> Result<BTreeMap<&'a UnitId, &'a BTreeSet<CodeId>>> {
    let eff: &'a Effective = ctx.effective;
    match source {
        Who::Consensus => Ok(eff.consensus.iter().map(|(u, c)| (u, &c.v)).collect()),
        Who::Anyone => Err(CoreError::invalid_request(
            "a summary is of one coder or the consensus",
        )),
        Who::Me | Who::Coder(_) => who_coder(ctx.me, source)
            .and_then(|c| eff.coders.get(c))
            .map(|state| state.codes.iter().collect())
            .ok_or_else(|| CoreError::invalid_request(format!("there is no coder {source}"))),
    }
}

/// Counts `units` in the layer `source`.
pub fn summarize<'a>(
    units: &InScope<'a>,
    source: &'a Who,
    by_field: Option<&str>,
    ctx: &Context<'a>,
) -> Result<SummaryInfo> {
    let codings = layer(source, ctx)?;
    let dataset: &'a Dataset = ctx.dataset;
    let field = by_field
        .map(|name| {
            dataset.field_index(name).ok_or_else(|| {
                CoreError::invalid_request(format!("there is no field {:?}", truncate(name)))
                    .with("field", name)
            })
        })
        .transpose()?;
    let value = |unit: &'a Unit| field.map(|f| unit.value(f));

    let values = natural_groups(units.values().copied().filter_map(value));
    if values.len() > MAX_VALUES {
        return Err(CoreError::invalid_request(format!(
            "{:?} has {} different values here; choose a field with at most {MAX_VALUES}",
            truncate(by_field.unwrap_or_default()),
            values.len()
        )));
    }
    let column: BTreeMap<&str, usize> = values.iter().enumerate().map(|(i, v)| (*v, i)).collect();

    let mut coded = 0;
    let mut counts: BTreeMap<Option<NodeId>, (usize, Vec<usize>)> = BTreeMap::new();
    for unit in units.values().copied() {
        let Some(codes) = codings.get(&unit.id) else {
            continue;
        };
        coded += 1;
        let at = value(unit).and_then(|v| column.get(v)).copied();
        let carried = ctx.effective.carried(codes).into_iter().map(Some);
        for node in carried.chain(codes.is_empty().then_some(None)) {
            let (total, by_value) = counts
                .entry(node)
                .or_insert_with(|| (0, vec![0; values.len()]));
            *total += 1;
            if let Some(n) = at.and_then(|i| by_value.get_mut(i)) {
                *n += 1;
            }
        }
    }
    Ok(SummaryInfo {
        in_scope: units.len(),
        coded,
        rows: ctx
            .effective
            .displayed()
            .into_iter()
            .map(Some)
            .chain([None])
            .map(|id| {
                let (total, by_value) = counts
                    .remove(&id)
                    .unwrap_or_else(|| (0, vec![0; values.len()]));
                SummaryRow {
                    id,
                    total,
                    by_value,
                }
            })
            .collect(),
        values: values.into_iter().map(str::to_owned).collect(),
    })
}
