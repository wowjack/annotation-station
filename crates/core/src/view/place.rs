//! Finding one's way through a view (SPEC §4.8): where a unit is in the groups, and what
//! comes before and after it at each level, so that one can go on by any of the fields that
//! organize the units.
//!
//! The *levels* are the fields the view groups by, outermost first, and below them the units
//! themselves. One can stay within the group of a level: the walk then holds only that group,
//! except for going on at that level itself, which leaves it for the next one.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::Serialize;

use super::engine::{Context, Placed, walk};
use super::{Filter, Order, View};
use crate::error::{CoreError, Result};
use crate::ids::UnitId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PlaceInfo {
    /// Units in the walk.
    pub total: usize,
    /// How many of them I have coded.
    pub coded: usize,
    /// Empty if the walk does not hold the unit.
    pub levels: Vec<Level>,
    /// The next unit I have not coded, from the start again after the last one.
    pub next_uncoded: Option<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Level {
    /// The field; for the units, the one they are sorted by first, if any.
    pub field: Option<String>,
    /// What one is in at this level.
    pub here: Step,
    /// Its place (0-based) among those beside it: the ones in the same outer groups.
    pub at: usize,
    pub of: usize,
    /// What comes before and after it, also beyond the outer groups.
    pub prev: Option<Step>,
    pub next: Option<Step>,
}

/// A group or a unit one can go to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Step {
    /// The unit to go to: in a group, the first one that is in the same inner groups as the
    /// unit one comes from, as far as there is one.
    pub unit: UnitId,
    /// The group's value; for a unit, what it is sorted by, else its id.
    pub value: String,
    pub units: usize,
    /// How many of its units I have coded.
    pub coded: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct BesideInfo {
    /// In the order of the walk, the unit's own among them.
    pub steps: Vec<Step>,
}

/// A walk with one unit of it looked at.
struct Walk<'a> {
    ctx: &'a Context<'a>,
    view: &'a View,
    units: Vec<Placed<'a>>,
    /// The unit's index in `units`.
    here: usize,
}

impl<'a> Walk<'a> {
    /// The walk through `view` within the groups given, except that of the field `leaving`.
    fn new(
        view: &'a View,
        within: &BTreeMap<String, String>,
        leaving: Option<&str>,
        keep: &[UnitId],
        unit: &UnitId,
        ctx: &'a Context<'a>,
    ) -> (usize, Option<Self>) {
        let mut inside = view.clone();
        for (field, value) in within.iter().filter(|(f, _)| Some(f.as_str()) != leaving) {
            inside.filters.push(Filter::FieldIs {
                field: field.clone(),
                values: vec![value.clone()],
            });
        }
        let units = walk(&inside, keep, ctx);
        let total = units.len();
        let index = ctx.dataset.units().iter().position(|u| &u.id == unit);
        let here = units.iter().position(|p| Some(p.index) == index);
        let walk = here.map(|here| Self {
            ctx,
            view,
            units,
            here,
        });
        (total, walk)
    }

    fn group(&self, at: usize) -> &[&'a str] {
        self.units.get(at).map_or(&[], |p| p.group.as_slice())
    }

    /// Whether two units are in the same group at `level` and in the same outer ones.
    fn together(&self, a: usize, b: usize, level: usize) -> bool {
        let (ga, gb) = (self.group(a), self.group(b));
        if level < self.view.group_by.len() {
            ga.get(..=level) == gb.get(..=level)
        } else {
            a == b
        }
    }

    /// What lies at `level` around the unit at `at`.
    fn block(&self, at: usize, level: usize) -> Range<usize> {
        if level >= self.view.group_by.len() {
            return at..at + 1;
        }
        let start = (0..at)
            .rev()
            .take_while(|i| self.together(*i, at, level))
            .last()
            .unwrap_or(at);
        let end = (at..self.units.len())
            .take_while(|i| self.together(*i, at, level))
            .last()
            .unwrap_or(at);
        start..end + 1
    }

    fn id(&self, at: usize) -> Option<&'a UnitId> {
        let units = self.ctx.dataset.units();
        self.units
            .get(at)
            .and_then(|p| units.get(p.index))
            .map(|u| &u.id)
    }

    /// Whether I coded it; for the consensus coder, whether it has a consensus.
    fn coded(&self, at: usize) -> bool {
        let Some(id) = self.id(at) else { return false };
        let eff = self.ctx.effective;
        match self.ctx.me {
            Some(me) if me.is_consensus() => eff.consensus.contains_key(id),
            Some(me) => eff.coders.get(me).is_some_and(|m| m.codes.contains_key(id)),
            None => false,
        }
    }

    /// The field that tells the units of a group apart.
    fn unit_field(&self) -> Option<&'a str> {
        match &self.view.order {
            Order::Sorted { keys } => keys.first().map(|k| k.field.as_str()),
            _ => None,
        }
    }

    fn value(&self, at: usize, level: usize) -> String {
        if let Some(value) = self.group(at).get(level) {
            return (*value).to_owned();
        }
        let by_field = self.unit_field().and_then(|field| {
            let dataset = self.ctx.dataset;
            let field = dataset.fields().iter().position(|f| f == field)?;
            let unit = dataset.units().get(self.units.get(at)?.index)?;
            unit.values.get(field).cloned()
        });
        by_field
            .or_else(|| self.id(at).map(ToString::to_string))
            .unwrap_or_default()
    }

    fn step(&self, block: Range<usize>, level: usize) -> Option<Step> {
        let inner = self.group(self.here).get(level + 1..).unwrap_or(&[]);
        let shared = |at: usize| {
            let there = self.group(at).get(level + 1..).unwrap_or(&[]);
            inner.iter().zip(there).take_while(|(a, b)| a == b).count()
        };
        let (mut to, mut best) = (block.start, 0);
        for at in block.clone() {
            let n = shared(at);
            if n > best {
                (to, best) = (at, n);
            }
        }
        // Coming to one's own group is staying on the unit.
        if block.contains(&self.here) {
            to = self.here;
        }
        Some(Step {
            unit: self.id(to)?.clone(),
            value: self.value(block.start, level),
            units: block.len(),
            coded: block.filter(|at| self.coded(*at)).count(),
        })
    }

    /// The groups, or units, beside the unit's own at `level`.
    fn beside(&self, level: usize) -> Vec<Range<usize>> {
        let outer = match level.checked_sub(1) {
            Some(outer) => self.block(self.here, outer),
            None => 0..self.units.len(),
        };
        let mut out = Vec::new();
        let mut at = outer.start;
        while at < outer.end {
            let block = self.block(at, level);
            at = block.end;
            out.push(block);
        }
        out
    }

    fn level(&self, level: usize) -> Option<Level> {
        let own = self.block(self.here, level);
        let beside = self.beside(level);
        let before = own.start.checked_sub(1);
        let after = Some(own.end).filter(|at| *at < self.units.len());
        let to = |at: Option<usize>| at.and_then(|at| self.step(self.block(at, level), level));
        Some(Level {
            field: match self.view.group_by.get(level) {
                Some(field) => Some(field.clone()),
                None => self.unit_field().map(String::from),
            },
            at: beside.iter().position(|b| *b == own)?,
            of: beside.len(),
            prev: to(before),
            next: to(after),
            here: self.step(own, level)?,
        })
    }
}

fn check(view: &View, within: &BTreeMap<String, String>, ctx: &Context) -> Result<()> {
    view.validate(ctx.dataset.fields())?;
    match within.keys().find(|f| !view.group_by.contains(f)) {
        Some(field) => Err(CoreError::invalid_request(format!(
            "the units are not grouped by \"{field}\""
        ))),
        None => Ok(()),
    }
}

/// Where `unit` is in `view` within the groups given.
pub fn of(
    view: &View,
    within: &BTreeMap<String, String>,
    keep: &[UnitId],
    unit: &UnitId,
    ctx: &Context,
) -> Result<PlaceInfo> {
    check(view, within, ctx)?;
    let (total, Some(walk)) = Walk::new(view, within, None, keep, unit, ctx) else {
        return Ok(PlaceInfo {
            total: 0,
            coded: 0,
            levels: Vec::new(),
            next_uncoded: None,
        });
    };
    let units = view.group_by.len();
    let mut levels = Vec::new();
    for level in 0..=units {
        let field = view.group_by.get(level).filter(|f| within.contains_key(*f));
        // Going on at a level one stays in leaves its group.
        let leaving = field.and_then(|f| Walk::new(view, within, Some(f), keep, unit, ctx).1);
        levels.extend(leaving.as_ref().unwrap_or(&walk).level(level));
    }
    let after = (walk.here + 1..total).chain(0..walk.here);
    let uncoded = after.into_iter().find(|at| !walk.coded(*at));
    Ok(PlaceInfo {
        total,
        coded: (0..total).filter(|at| walk.coded(*at)).count(),
        levels,
        next_uncoded: uncoded.and_then(|at| walk.step(at..at + 1, units)),
    })
}

/// What there is to choose from at `level` of the place of `unit`.
pub fn beside(
    view: &View,
    within: &BTreeMap<String, String>,
    keep: &[UnitId],
    unit: &UnitId,
    level: usize,
    ctx: &Context,
) -> Result<Vec<Step>> {
    check(view, within, ctx)?;
    let field = view.group_by.get(level).map(String::as_str);
    if level > view.group_by.len() {
        return Err(CoreError::invalid_request("there is no such level"));
    }
    let Some(walk) = Walk::new(view, within, field, keep, unit, ctx).1 else {
        return Ok(Vec::new());
    };
    let beside = walk.beside(level);
    Ok(beside
        .into_iter()
        .filter_map(|block| walk.step(block, level))
        .collect())
}
