//! The units of a view: a page of them, where one is, and the values they have.

use std::collections::BTreeMap;

use serde::Serialize;

use super::left_out::{self, OwnLeftOut};
use crate::comments::{CommentInfo, UnitComments};
use crate::error::Result;
use crate::ids::{CodeId, CoderId, UnitId};
use crate::model::{Dataset, Unit};
use crate::session::Session;
use crate::view::engine::{Placed, describe, walk};
use crate::view::{Order, View};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PageInfo {
    /// The view's filters in words.
    pub filters: Vec<String>,
    /// Units in the view.
    pub total: usize,
    pub pages: usize,
    /// The page shown (0-based).
    pub page: usize,
    pub page_size: usize,
    pub units: Vec<PageUnit>,
}

/// One unit as the workspace shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct PageUnit {
    pub id: UnitId,
    /// Position in the view (0-based).
    pub position: usize,
    /// The group key: one value per field the view groups by, so empty without grouping.
    pub group: Vec<String>,
    /// Every field's value.
    pub fields: BTreeMap<String, String>,
    /// Every coder's resolved codes, for coders who coded it.
    pub codes: BTreeMap<CoderId, Vec<CodeId>>,
    /// My codes, if they are left out.
    pub left_out: Option<OwnLeftOut>,
    pub consensus: Option<ConsensusInfo>,
    /// The comments on it, thread by thread (SPEC §4.2).
    pub comments: Vec<CommentInfo>,
    /// Coders who flagged it for discussion.
    pub discuss: Vec<CoderId>,
    /// The adjacent units in its group, in view order (for renderers such as `diff-prev`).
    pub prev: Option<Neighbor>,
    pub next: Option<Neighbor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Neighbor {
    pub id: UnitId,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ConsensusInfo {
    pub codes: Vec<CodeId>,
    pub by: CoderId,
    pub t: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct LocateInfo {
    /// `null` when the view does not show the unit.
    pub page: Option<usize>,
    pub position: Option<usize>,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SelectInfo {
    pub units: Vec<UnitId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ValuesInfo {
    /// In natural order, empty ones last.
    pub values: Vec<ValueInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ValueInfo {
    pub value: String,
    /// How many units have it.
    pub units: usize,
}

/// The units a view shows, after checking it.
pub(super) fn placed<'s>(
    session: &'s Session,
    view: &View,
    keep: &[UnitId],
) -> Result<Vec<Placed<'s>>> {
    view.validate(session.dataset().fields())?;
    Ok(walk(view, keep, &session.view_context()))
}

pub(super) fn fields_of(dataset: &Dataset, unit: &Unit) -> BTreeMap<String, String> {
    let fields = dataset.fields().iter().cloned();
    fields.zip(unit.values.iter().cloned()).collect()
}

/// The unit at `position` of a walk, with everyone's work on it.
pub(super) fn page_unit(session: &Session, all: &[Placed], position: usize) -> Option<PageUnit> {
    let eff = session.effective();
    let p = all.get(position)?;
    let id = &p.unit.id;
    let neighbor = |at: Option<usize>| {
        at.and_then(|i| all.get(i))
            .filter(|other| other.group == p.group)
            .map(|p| Neighbor {
                id: p.unit.id.clone(),
                fields: fields_of(session.dataset(), p.unit),
            })
    };
    Some(PageUnit {
        id: id.clone(),
        position,
        group: p.group.iter().map(|g| (*g).to_owned()).collect(),
        fields: fields_of(session.dataset(), p.unit),
        left_out: left_out::mine(session, id),
        codes: eff
            .coders
            .iter()
            .filter_map(|(c, s)| {
                s.codes
                    .get(id)
                    .map(|set| (c.clone(), set.iter().cloned().collect()))
            })
            .collect(),
        consensus: eff.consensus.get(id).map(|c| ConsensusInfo {
            codes: c.codes.iter().cloned().collect(),
            by: c.by.clone(),
            t: c.t,
        }),
        comments: UnitComments::new(eff, id).list(),
        discuss: eff
            .coders
            .iter()
            .filter(|(_, s)| s.discuss.contains(id))
            .map(|(c, _)| c.clone())
            .collect(),
        prev: neighbor(position.checked_sub(1)),
        next: neighbor(position.checked_add(1)),
    })
}

pub(super) fn page_of(
    session: &Session,
    view: &View,
    keep: &[UnitId],
    page: usize,
) -> Result<PageInfo> {
    let all = placed(session, view, keep)?;
    let size = view.page_size as usize;
    let (state, me) = (session.effective(), session.identity());
    let filters = view.filters.iter().map(|f| describe(f, state, me));
    let units = (page.saturating_mul(size)..all.len())
        .take(size)
        .filter_map(|position| page_unit(session, &all, position))
        .collect();
    Ok(PageInfo {
        filters: filters.collect(),
        total: all.len(),
        pages: all.len().div_ceil(size.max(1)),
        page,
        page_size: size,
        units,
    })
}

pub(super) fn locate(
    session: &Session,
    view: &View,
    keep: &[UnitId],
    unit: &UnitId,
) -> Result<LocateInfo> {
    let all = placed(session, view, keep)?;
    let position = all.iter().position(|p| &p.unit.id == unit);
    Ok(LocateInfo {
        page: position.map(|p| p / (view.page_size as usize).max(1)),
        position,
        total: all.len(),
    })
}

pub(super) fn values(session: &Session, view: &View, field: &str) -> Result<ValuesInfo> {
    // Grouped by the field alone, its values come in order and equal ones together.
    let by_field = View {
        group_by: vec![field.to_owned()],
        order: Order::Source {},
        ..view.clone()
    };
    let mut values: Vec<ValueInfo> = Vec::new();
    for p in placed(session, &by_field, &[])? {
        let value = p.group.first().copied().unwrap_or_default();
        match values.last_mut() {
            Some(last) if last.value == value => last.units += 1,
            _ => values.push(ValueInfo {
                value: value.to_owned(),
                units: 1,
            }),
        }
    }
    Ok(ValuesInfo { values })
}
