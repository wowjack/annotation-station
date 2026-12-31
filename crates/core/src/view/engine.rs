//! Turning a view into the sequence of units it shows (`crates/core/ARCHITECTURE.md` §10).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::natural::NaturalKey;
use super::{Filter, Order, Scope, View, Who};
use crate::error::{CoreError, Result};
use crate::hash::fnv1a64;
use crate::ids::{CodeId, CoderId, NodeId, UnitId};
use crate::merge::Effective;
use crate::model::{Dataset, Unit};

/// What a view is evaluated against.
pub struct Context<'a> {
    pub dataset: &'a Dataset,
    pub effective: &'a Effective,
    /// Whoever uses the view: what `me` means. Without one, `me` matches nothing.
    pub me: Option<&'a CoderId>,
    /// Each unit's field values, lowercased and joined by NUL (see [`search_text`]).
    pub search_text: &'a [String],
    /// The units that `me` should look at again.
    pub to_recheck: &'a BTreeSet<UnitId>,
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

/// A unit in view order, with its index in the dataset and its group key, one value per field
/// the view groups by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<'a> {
    pub index: usize,
    pub unit: &'a Unit,
    pub group: Vec<&'a str>,
}

/// The units a scope holds, by their index in the dataset.
pub type InScope<'a> = BTreeMap<usize, &'a Unit>;

/// The coder a `Who` names, if it names one.
pub fn who_coder<'a>(me: Option<&'a CoderId>, who: &'a Who) -> Option<&'a CoderId> {
    match who {
        Who::Me => me,
        Who::Coder(c) => Some(c),
        Who::Anyone | Who::Consensus => None,
    }
}

/// A filter with what is the same for every unit looked up once.
struct Prepared<'a> {
    filter: &'a Filter,
    /// For `has_code`: the codes that count, a merged one as its target.
    codes: BTreeSet<CodeId>,
    /// For `text`: what to look for; `None` if nothing can have it.
    needle: Option<String>,
}

fn prepare<'a>(filter: &'a Filter, eff: &Effective) -> Prepared<'a> {
    let codes = match filter {
        Filter::HasCode { code, .. } => match code {
            NodeId::Code(c) => eff.resolve(c).cloned().into_iter().collect(),
            // What is in a merged group shows in the other one.
            NodeId::Group(_) => eff
                .beneath(eff.followed(code))
                .iter()
                .filter_map(|n| n.as_code().cloned())
                .collect(),
        },
        _ => BTreeSet::new(),
    };
    let needle = match filter {
        Filter::Text { query } if !query.contains('\0') => Some(query.to_lowercase()),
        _ => None,
    };
    Prepared {
        filter,
        codes,
        needle,
    }
}

/// Whether one of the codings of `by` on a unit passes `test`; `None` if there is no such
/// coder, or if what they say is withheld from `me`.
fn any_coding(
    ctx: &Context,
    by: &Who,
    unit: &UnitId,
    test: impl Fn(&BTreeSet<CodeId>) -> bool,
) -> Option<bool> {
    let eff = ctx.effective;
    if withheld(ctx, by, unit) {
        return None;
    }
    Some(match by {
        Who::Anyone => eff
            .coders
            .values()
            .any(|s| s.codes.get(unit).is_some_and(&test)),
        Who::Consensus => eff.consensus.get(unit).is_some_and(|c| test(&c.v)),
        Who::Me | Who::Coder(_) => eff
            .coders
            .get(who_coder(ctx.me, by)?)?
            .codes
            .get(unit)
            .is_some_and(test),
    })
}

/// Whether what `by` said about a unit is withheld from `me`.
fn withheld(ctx: &Context, by: &Who, unit: &UnitId) -> bool {
    let mine = ctx.me.is_some() && who_coder(ctx.me, by) == ctx.me;
    !mine && ctx.effective.withholds(unit, ctx.me)
}

/// Whether `by` coded a unit, which is never withheld; `None` if there is no such coder.
fn coded(ctx: &Context, by: &Who, unit: &UnitId) -> Option<bool> {
    let eff = ctx.effective;
    Some(match by {
        Who::Anyone => eff.coders.values().any(|s| s.codes.contains_key(unit)),
        Who::Consensus => eff.consensus.contains_key(unit),
        Who::Me | Who::Coder(_) => {
            let state = eff.coders.get(who_coder(ctx.me, by)?)?;
            state.codes.contains_key(unit)
        }
    })
}

fn matches(prepared: &Prepared, index: usize, unit: &Unit, ctx: &Context) -> bool {
    let id = &unit.id;
    let eff = ctx.effective;
    match prepared.filter {
        Filter::FieldIs { field, values } => (ctx.dataset.field_index(field))
            .is_some_and(|f| values.iter().any(|v| v == unit.value(f))),
        Filter::Text { .. } => (prepared.needle.as_ref().zip(ctx.search_text.get(index)))
            .is_some_and(|(needle, text)| text.contains(needle)),
        Filter::Coded { by, coded: wanted } => coded(ctx, by, id) == Some(*wanted),
        Filter::NothingApplies { by } => any_coding(ctx, by, id, BTreeSet::is_empty) == Some(true),
        Filter::HasCode { by, has, .. } => {
            any_coding(ctx, by, id, |set| !set.is_disjoint(&prepared.codes)) == Some(*has)
        }
        Filter::Flagged { by } => {
            let flagged = |coder: Option<&CoderId>| {
                let state = coder.and_then(|coder| eff.coders.get(coder));
                state.is_some_and(|state| state.flagged.contains(id))
            };
            match by {
                // My own flag is no secret.
                Who::Anyone if withheld(ctx, by, id) => flagged(ctx.me),
                Who::Anyone => eff.coders.values().any(|s| s.flagged.contains(id)),
                _ => !withheld(ctx, by, id) && flagged(who_coder(ctx.me, by)),
            }
        }
        Filter::Disagreement {} => !eff.withholds(id, ctx.me) && eff.disagreement(id),
        Filter::OtherCodebook { by } => match by {
            Who::Anyone => eff.coders.values().any(|s| s.elsewhere.contains_key(id)),
            _ => who_coder(ctx.me, by)
                .and_then(|c| eff.coders.get(c))
                .is_some_and(|s| s.elsewhere.contains_key(id)),
        },
        Filter::ToRecheck {} => ctx.to_recheck.contains(id),
    }
}

/// A filter in words, for people and for exports.
pub fn describe(filter: &Filter, state: &Effective, me: Option<&CoderId>) -> String {
    let name = |by: &Who| match who_coder(me, by) {
        Some(c) => {
            let known = state.coders.get(c);
            known.map_or_else(|| c.to_string(), |s| s.name.clone())
        }
        None => by.to_string(),
    };
    match filter {
        Filter::FieldIs { field, values } => {
            let values: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
            format!("{field} is {}", values.join(" or "))
        }
        Filter::Text { query } => format!("contains \"{query}\""),
        Filter::Coded {
            by: Who::Consensus,
            coded,
        } => if *coded {
            "has a consensus"
        } else {
            "no consensus"
        }
        .into(),
        Filter::Coded { by, coded } => {
            let what = if *coded { "coded" } else { "not coded" };
            format!("{what} by {}", name(by))
        }
        Filter::NothingApplies { by: Who::Consensus } => "nothing applies by consensus".into(),
        Filter::NothingApplies { by } => format!("nothing applies, says {}", name(by)),
        Filter::HasCode { code, by, has } => {
            let node = state.node(code);
            let code = node.map_or_else(|| code.to_string(), |n| n.name.clone());
            let what = if *has { "has" } else { "does not have" };
            match by {
                Who::Consensus => format!("{what} \"{code}\" in the consensus"),
                _ => format!("{what} \"{code}\" from {}", name(by)),
            }
        }
        Filter::Flagged { by } => format!("flagged by {}", name(by)),
        Filter::Disagreement {} => "coders disagree".into(),
        Filter::OtherCodebook { by } => format!("coded by {} with another codebook", name(by)),
        Filter::ToRecheck {} => "to re-check".into(),
    }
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

/// Every unit the view shows, in order, with its group key. The units in `keep` stay even
/// if they do not match the filters any more.
pub fn walk<'a>(view: &View, keep: &[UnitId], ctx: &Context<'a>) -> Vec<Placed<'a>> {
    let filters: Vec<Prepared> = view
        .filters
        .iter()
        .map(|f| prepare(f, ctx.effective))
        .collect();
    let keep: BTreeSet<&UnitId> = keep.iter().collect();
    let group_fields: Vec<usize> = view
        .group_by
        .iter()
        .filter_map(|g| ctx.dataset.field_index(g))
        .collect();
    let keys: Vec<(usize, bool)> = match &view.order {
        Order::Sorted { keys } => keys
            .iter()
            .filter_map(|k| Some((ctx.dataset.field_index(&k.field)?, k.descending)))
            .collect(),
        _ => Vec::new(),
    };

    let mut kept: Vec<(Placed<'a>, OrderKey)> = Vec::new();
    for (index, unit) in ctx.dataset.units().iter().enumerate() {
        if !filters.iter().all(|f| matches(f, index, unit, ctx)) && !keep.contains(&unit.id) {
            continue;
        }
        let group = group_fields.iter().map(|f| unit.value(*f)).collect();
        let key = match &view.order {
            Order::Source {} => OrderKey::Source,
            Order::Sorted { .. } => OrderKey::Sorted(
                keys.iter()
                    .map(|(f, d)| (NaturalKey::new(unit.value(*f)), *d))
                    .collect(),
            ),
            Order::Shuffled { seed } => {
                let mut bytes = u64::from(*seed).to_le_bytes().to_vec();
                bytes.extend_from_slice(unit.id.as_str().as_bytes());
                OrderKey::Shuffled(fnv1a64(&bytes))
            }
        };
        kept.push((Placed { index, unit, group }, key));
    }

    // Groups in natural order of their values, field by field, empty values last.
    let ranks: Vec<BTreeMap<&str, usize>> = (0..group_fields.len())
        .map(|level| {
            natural_groups(kept.iter().filter_map(|(p, _)| p.group.get(level).copied()))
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

    kept.sort_by(|(pa, ka), (pb, kb)| {
        by_group(&pa.group, &pb.group).then_with(|| match (ka, kb) {
            (OrderKey::Sorted(a), OrderKey::Sorted(b)) => a
                .iter()
                .zip(b)
                .map(|((x, desc), (y, _))| if *desc { y.cmp(x) } else { x.cmp(y) })
                .find(|o| *o != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
                .then(pa.index.cmp(&pb.index)),
            (OrderKey::Shuffled(a), OrderKey::Shuffled(b)) => {
                a.cmp(b).then_with(|| pa.unit.id.cmp(&pb.unit.id))
            }
            _ => pa.index.cmp(&pb.index),
        })
    });
    kept.into_iter().map(|(placed, _)| placed).collect()
}

/// The units a scope holds. Rejects an invalid view and unknown units.
pub fn scope_units<'a>(scope: &Scope, ctx: &Context<'a>) -> Result<InScope<'a>> {
    let all = ctx.dataset.units().iter().enumerate();
    match scope {
        Scope::All {} => Ok(all.collect()),
        Scope::View { view } => {
            view.validate(ctx.dataset.fields())?;
            Ok((walk(view, &[], ctx).into_iter())
                .map(|p| (p.index, p.unit))
                .collect())
        }
        Scope::Units { ids } => {
            let wanted: BTreeSet<&UnitId> = ids.iter().collect();
            if let Some(unknown) = wanted.iter().find(|id| ctx.dataset.unit(id).is_none()) {
                return Err(CoreError::unknown_unit(unknown));
            }
            Ok(all.filter(|(_, u)| wanted.contains(&u.id)).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitId;
    use crate::model::Unit;
    use crate::view::SortKey;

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

    fn view(order: Order, group_by: Option<&str>) -> View {
        View {
            filters: vec![],
            group_by: group_by.map(String::from).into_iter().collect(),
            order,
            page_size: 10,
        }
    }

    fn ids(view: &View, search: Option<&str>, d: &Dataset, eff: &Effective) -> Vec<String> {
        let text = search_text(d);
        let ctx = Context {
            dataset: d,
            effective: eff,
            me: None,
            search_text: &text,
            to_recheck: &BTreeSet::new(),
        };
        let mut view = view.clone();
        view.filters
            .extend(search.map(|q| Filter::Text { query: q.into() }));
        walk(&view, &[], &ctx)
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
            def.group_by = fields.map(String::from).to_vec();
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
            let mut view = by_question.clone();
            view.filters
                .extend(pairs.iter().map(|(f, v)| Filter::FieldIs {
                    field: (*f).into(),
                    values: vec![(*v).into()],
                }));
            ids(&view, None, &d, &eff)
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
}
