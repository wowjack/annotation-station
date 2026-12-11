//! Turning a view into the sequence of units it shows (`crates/core/ARCHITECTURE.md` §10).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::natural::{NaturalKey, fnv1a64};
use super::{Filter, Layout, Order, Scope, ViewDef, Who};
use crate::error::{CoreError, Result};
use crate::ids::{CoderId, UnitId};
use crate::merge::Effective;
use crate::model::Dataset;

/// What a view is evaluated against.
pub struct Context<'a> {
    pub dataset: &'a Dataset,
    pub effective: &'a Effective,
    /// Whoever uses the view: what `me` means. Without one, `me` matches nothing.
    pub me: Option<&'a CoderId>,
    /// Each unit's field values, lowercased and joined by NUL (see [`search_text`]).
    pub search_text: &'a [String],
}

/// The text searched for each unit: its values lowercased, joined by NUL, which no query
/// can contain, so a match never spans two fields.
pub fn search_text(dataset: &Dataset) -> Vec<String> {
    dataset
        .units()
        .iter()
        .map(|u| {
            u.values
                .iter()
                .map(|v| v.to_lowercase())
                .collect::<Vec<_>>()
                .join("\0")
        })
        .collect()
}

/// A unit in view order: its index in the dataset and its group key, one value per field
/// the view groups by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<'a> {
    pub index: usize,
    pub group: Vec<&'a str>,
}

/// Units per page: one in `focus`, `page_size` otherwise.
pub fn page_size(def: &ViewDef) -> usize {
    if def.layout == Layout::Focus {
        1
    } else {
        def.page_size as usize
    }
}

fn value<'a>(ctx: &Context<'a>, unit: usize, field: usize) -> &'a str {
    ctx.dataset
        .units()
        .get(unit)
        .and_then(|u| u.values.get(field))
        .map_or("", String::as_str)
}

fn field_index(ctx: &Context, name: &str) -> Option<usize> {
    ctx.dataset.fields().iter().position(|f| f == name)
}

/// The coder a `Who` names, if it names one.
pub fn who_coder<'a>(ctx: &Context<'a>, who: &'a Who) -> Option<&'a CoderId> {
    match who {
        Who::Me => ctx.me,
        Who::Coder(c) => Some(c),
        Who::Anyone | Who::Consensus => None,
    }
}

fn matches(filter: &Filter, unit: usize, ctx: &Context) -> bool {
    let Some(id) = ctx.dataset.units().get(unit).map(|u| &u.id) else {
        return false;
    };
    let eff = ctx.effective;
    match filter {
        Filter::FieldIs { field, values } => {
            field_index(ctx, field).is_some_and(|f| values.iter().any(|v| v == value(ctx, unit, f)))
        }
        Filter::Text { query } => contains(ctx, unit, query),
        Filter::Coded { by, coded } => who_coder(ctx, by)
            .and_then(|c| eff.coders.get(c))
            .is_some_and(|state| state.codes.contains_key(id) == *coded),
        Filter::HasCode { code, by } => {
            // A merged code stands for its target; a deleted or unknown one matches nothing.
            let Some(target) = eff.resolve(code) else {
                return false;
            };
            match by {
                Who::Anyone => eff
                    .coders
                    .values()
                    .any(|s| s.codes.get(id).is_some_and(|c| c.contains(target))),
                Who::Consensus => eff
                    .consensus
                    .get(id)
                    .is_some_and(|c| c.codes.contains(target)),
                _ => who_coder(ctx, by)
                    .and_then(|c| eff.coders.get(c))
                    .is_some_and(|s| s.codes.get(id).is_some_and(|c| c.contains(target))),
            }
        }
        Filter::Discuss { by } => match by {
            Who::Anyone => eff.coders.values().any(|s| s.discuss.contains(id)),
            _ => who_coder(ctx, by)
                .and_then(|c| eff.coders.get(c))
                .is_some_and(|s| s.discuss.contains(id)),
        },
        Filter::Disagreement {} => eff.disagreement(id),
        Filter::NoConsensus {} => !eff.consensus.contains_key(id),
    }
}

fn contains(ctx: &Context, unit: usize, query: &str) -> bool {
    if query.contains('\0') {
        return false;
    }
    let needle = query.to_lowercase();
    ctx.search_text
        .get(unit)
        .is_some_and(|text| text.contains(&needle))
}

enum OrderKey {
    Source,
    Sorted(Vec<(NaturalKey, bool)>),
    Shuffled(u64),
}

/// The distinct values in natural order, empty ones last.
pub fn natural_groups<'a>(values: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let distinct: BTreeSet<&str> = values.collect();
    let mut keyed: Vec<(bool, NaturalKey, &str)> = distinct
        .into_iter()
        .map(|v| (v.trim().is_empty(), NaturalKey::new(v), v))
        .collect();
    keyed.sort();
    keyed.into_iter().map(|(_, _, v)| v).collect()
}

/// Every unit the view shows, in order, with its group key. `search` narrows it like a
/// `text` filter.
pub fn walk<'a>(def: &ViewDef, search: Option<&str>, ctx: &Context<'a>) -> Vec<Placed<'a>> {
    let search = search.filter(|s| !s.is_empty());
    let group_fields: Vec<usize> = def
        .group_fields()
        .iter()
        .filter_map(|g| field_index(ctx, g))
        .collect();
    let keys: Vec<(usize, bool)> = match &def.order {
        Order::Sorted { keys } => keys
            .iter()
            .filter_map(|k| field_index(ctx, &k.field).map(|f| (f, k.descending)))
            .collect(),
        _ => Vec::new(),
    };

    let mut kept: Vec<(usize, Vec<&'a str>, OrderKey)> = Vec::new();
    for unit in 0..ctx.dataset.len() {
        if !def.filters.iter().all(|f| matches(f, unit, ctx))
            || search.is_some_and(|q| !contains(ctx, unit, q))
        {
            continue;
        }
        let group = group_fields.iter().map(|f| value(ctx, unit, *f)).collect();
        let key = match &def.order {
            Order::Source {} => OrderKey::Source,
            Order::Sorted { .. } => OrderKey::Sorted(
                keys.iter()
                    .map(|(f, d)| (NaturalKey::new(value(ctx, unit, *f)), *d))
                    .collect(),
            ),
            Order::Shuffled { seed } => {
                let id = ctx.dataset.units().get(unit).map_or("", |u| u.id.as_str());
                let mut bytes = u64::from(*seed).to_le_bytes().to_vec();
                bytes.extend_from_slice(id.as_bytes());
                OrderKey::Shuffled(fnv1a64(&bytes))
            }
        };
        kept.push((unit, group, key));
    }

    // Groups in natural order of their values, field by field, empty values last.
    let ranks: Vec<BTreeMap<&str, usize>> = (0..group_fields.len())
        .map(|level| {
            natural_groups(kept.iter().filter_map(|(_, g, _)| g.get(level).copied()))
                .into_iter()
                .enumerate()
                .map(|(rank, g)| (g, rank))
                .collect()
        })
        .collect();
    let by_group = |a: &[&str], b: &[&str]| {
        a.iter()
            .zip(b)
            .zip(&ranks)
            .map(|((a, b), ranks)| ranks.get(a).cmp(&ranks.get(b)))
            .find(|o| *o != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    };
    let id = |unit: usize| ctx.dataset.units().get(unit).map_or("", |u| u.id.as_str());

    kept.sort_by(|(ua, ga, ka), (ub, gb, kb)| {
        by_group(ga, gb).then_with(|| match (ka, kb) {
            (OrderKey::Sorted(a), OrderKey::Sorted(b)) => a
                .iter()
                .zip(b)
                .map(|((x, desc), (y, _))| if *desc { y.cmp(x) } else { x.cmp(y) })
                .find(|o| *o != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
                .then(ua.cmp(ub)),
            (OrderKey::Shuffled(a), OrderKey::Shuffled(b)) => {
                a.cmp(b).then_with(|| id(*ua).cmp(id(*ub)))
            }
            _ => ua.cmp(ub),
        })
    });
    kept.into_iter()
        .map(|(index, group, _)| Placed { index, group })
        .collect()
}

/// The units a scope holds, by their index in the dataset, each once. Rejects an invalid
/// view and unknown units.
pub fn scope_units(scope: &Scope, ctx: &Context) -> Result<BTreeSet<usize>> {
    match scope {
        Scope::All {} => Ok((0..ctx.dataset.len()).collect()),
        Scope::View {
            view,
            search,
            narrow,
        } => {
            let view = view.narrowed(narrow);
            view.validate(ctx.dataset.fields())?;
            Ok(walk(&view, search.as_deref(), ctx)
                .into_iter()
                .map(|p| p.index)
                .collect())
        }
        Scope::Units { ids } => {
            let wanted: BTreeSet<&UnitId> = ids.iter().collect();
            if let Some(unknown) = wanted.iter().find(|id| ctx.dataset.unit(id).is_none()) {
                return Err(CoreError::unknown_unit(unknown));
            }
            Ok(ctx
                .dataset
                .units()
                .iter()
                .enumerate()
                .filter(|(_, u)| wanted.contains(&u.id))
                .map(|(i, _)| i)
                .collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitId;
    use crate::model::Unit;
    use crate::view::{Grouping, SortKey, ViewField};

    fn dataset() -> Dataset {
        let rows = [
            ("u1", "P10", "Q1", "2026-03-02", "loops are hard"),
            ("u2", "P2", "Q1", "2026-03-01", "LOOPS again"),
            ("u3", "P2", "Q2", "2026-03-03", "fine"),
            ("u4", "", "Q2", "2026-03-04", "nothing"),
            ("u5", "P10", "Q2", "2026-03-01", "recursion"),
        ];
        Dataset::new(
            ["participant", "question", "time", "response"]
                .map(String::from)
                .to_vec(),
            rows.iter()
                .map(|(id, p, q, t, r)| Unit {
                    id: UnitId::parse(id).unwrap(),
                    values: [p, q, t, r].map(|s| (*s).to_owned()).to_vec(),
                })
                .collect(),
        )
        .unwrap()
    }

    fn view(order: Order, group_by: Option<&str>) -> ViewDef {
        ViewDef {
            name: "v".into(),
            filters: vec![],
            group_by: group_by.map(|g| Grouping::One(g.into())),
            order,
            layout: Layout::List,
            page_size: 10,
            fields: vec![ViewField {
                field: "response".into(),
                renderer: "text".into(),
                options: Default::default(),
            }],
        }
    }

    fn ids(def: &ViewDef, search: Option<&str>, d: &Dataset, eff: &Effective) -> Vec<String> {
        let text = search_text(d);
        let ctx = Context {
            dataset: d,
            effective: eff,
            me: None,
            search_text: &text,
        };
        walk(def, search, &ctx)
            .iter()
            .map(|p| d.units()[p.index].id.to_string())
            .collect()
    }

    #[test]
    fn source_order_grouping_and_search() {
        let (d, eff) = (dataset(), Effective::default());
        assert_eq!(
            ids(&view(Order::Source {}, None), None, &d, &eff),
            ["u1", "u2", "u3", "u4", "u5"]
        );
        // Groups in natural order (P2 before P10), the empty key last; source order inside.
        assert_eq!(
            ids(&view(Order::Source {}, Some("participant")), None, &d, &eff),
            ["u2", "u3", "u1", "u5", "u4"]
        );
        assert_eq!(
            ids(&view(Order::Source {}, None), Some("loops"), &d, &eff),
            ["u1", "u2"]
        );
        assert_eq!(
            ids(&view(Order::Source {}, None), Some("P10\0"), &d, &eff),
            Vec::<String>::new()
        );
        assert_eq!(
            ids(&view(Order::Source {}, None), Some("q2loop"), &d, &eff),
            Vec::<String>::new(),
            "no match across fields"
        );
    }

    #[test]
    fn groups_within_groups() {
        let (d, eff) = (dataset(), Effective::default());
        let nested = |fields: [&str; 2]| {
            let mut def = view(Order::Source {}, None);
            def.group_by = Some(Grouping::Nested(fields.map(String::from).to_vec()));
            def
        };
        // Q1: P2, P10. Q2: P2, P10, then the one without a participant.
        let by_question = nested(["question", "participant"]);
        assert_eq!(
            ids(&by_question, None, &d, &eff),
            ["u2", "u1", "u3", "u5", "u4"]
        );
        assert_eq!(
            ids(&nested(["participant", "question"]), None, &d, &eff),
            ["u2", "u3", "u1", "u5", "u4"]
        );
        let narrow = |pairs: &[(&str, &str)]| {
            let narrow = pairs
                .iter()
                .map(|(f, v)| ((*f).into(), (*v).into()))
                .collect();
            ids(&by_question.narrowed(&narrow), None, &d, &eff)
        };
        assert_eq!(narrow(&[]), ["u2", "u1", "u3", "u5", "u4"]);
        assert_eq!(narrow(&[("question", "Q2")]), ["u3", "u5", "u4"]);
        assert_eq!(narrow(&[("participant", "P10")]), ["u1", "u5"]);
        assert_eq!(
            narrow(&[("participant", "P10"), ("question", "Q2")]),
            ["u5"]
        );
        assert_eq!(narrow(&[("participant", "")]), ["u4"]);
    }

    #[test]
    fn sorted_order_per_group() {
        let (d, eff) = (dataset(), Effective::default());
        let by_time = Order::Sorted {
            keys: vec![SortKey {
                field: "time".into(),
                descending: false,
            }],
        };
        assert_eq!(
            ids(&view(by_time.clone(), Some("participant")), None, &d, &eff),
            ["u2", "u3", "u5", "u1", "u4"]
        );
        let desc = Order::Sorted {
            keys: vec![SortKey {
                field: "time".into(),
                descending: true,
            }],
        };
        assert_eq!(
            ids(&view(desc, None), None, &d, &eff),
            ["u4", "u3", "u1", "u2", "u5"],
            "ties keep source order"
        );
    }

    #[test]
    fn shuffled_order_is_fixed_by_the_seed() {
        let (d, eff) = (dataset(), Effective::default());
        let a = ids(&view(Order::Shuffled { seed: 7 }, None), None, &d, &eff);
        assert_eq!(
            a,
            ids(&view(Order::Shuffled { seed: 7 }, None), None, &d, &eff)
        );
        let mut sorted = a.clone();
        sorted.sort();
        assert_eq!(sorted, ["u1", "u2", "u3", "u4", "u5"]);
        let seeds: std::collections::BTreeSet<Vec<String>> = (0..20)
            .map(|s| ids(&view(Order::Shuffled { seed: s }, None), None, &d, &eff))
            .collect();
        assert!(seeds.len() > 5, "different seeds give different orders");
    }

    #[test]
    fn focus_shows_one_unit_per_page() {
        let mut v = view(Order::Source {}, None);
        assert_eq!(page_size(&v), 10);
        v.layout = Layout::Focus;
        assert_eq!(page_size(&v), 1);
    }
}
