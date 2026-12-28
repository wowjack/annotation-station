//! What is new in how the project is set up: what its columns are for, and whether units are coded
//! independently.

use super::decisions::{About, Choices, New, SetupPart, Why};
use super::reading::Compared;
use super::registers::{Relation, Two};
use super::{Basis, Outcome};
use crate::command::Write;
use crate::merge::winner::Win;
use crate::setup::{CodesColumn, Setup};

const PARTS: [SetupPart; 7] = [
    SetupPart::GroupBy,
    SetupPart::Order,
    SetupPart::Show,
    SetupPart::Codes,
    SetupPart::Layout,
    SetupPart::PageSize,
    SetupPart::Filters,
];

pub(super) fn weigh(basis: &Basis, choices: &Choices, out: &mut Outcome) {
    setup(basis, choices, out);
    let two = Two::of(&basis.copies, |d| d.independent.as_ref());
    let on = |win: &Option<Win<bool>>| win.as_ref().is_some_and(|w| *w.v);
    let compared = Compared::new(&two, |v| v.is_some_and(|v| *v));
    let now = on(&two.mine);
    let mut wanted = now;
    if compared.relation.is_news() {
        let new = New::of(About::Independent {}, compared.by, compared.since);
        if out.settle(choices, new).taken() {
            wanted = on(&two.theirs);
        }
    }
    if on(&two.joined) != wanted {
        out.writes.push(Write::Independent(wanted));
    }
    out.independent = now || wanted;
}

fn setup(basis: &Basis, choices: &Choices, out: &mut Outcome) {
    let two = Two::of(&basis.copies, |d| d.setup.as_ref());
    let or_own = |win: &Option<Win<'_, Setup>>| win.as_ref().map_or(&basis.setup, |w| w.v).clone();
    let (mine, theirs) = (or_own(&two.mine), or_own(&two.theirs));
    let mut wanted = mine.clone();
    for part in PARTS {
        let compared = Compared::new(&two, |v| PartOf(v.unwrap_or(&basis.setup), part));
        if !compared.relation.is_news() {
            continue;
        }
        let both = compared.relation == Relation::Both;
        let new = New::of(About::Setup { part }, compared.by, compared.since)
            .asking(both.then_some(Why::BothChanged {}));
        if out.settle(choices, new).taken() {
            take_part(&mut wanted, &theirs, part);
        }
    }
    // Which codes the names in the data stand for by now follows from renaming codes. All of it
    // counts.
    if let (Some(column), Some(theirs)) = (&mut wanted.codes, &theirs.codes)
        && same_column(column, theirs)
    {
        for (name, code) in &theirs.names {
            (column.names.entry(name.clone())).or_insert_with(|| code.clone());
        }
    }
    if or_own(&two.joined) != wanted {
        out.writes.push(Write::Setup(wanted));
    }
}

/// A part of a setup, to compare it.
pub(super) struct PartOf<'a>(pub &'a Setup, pub SetupPart);

impl PartialEq for PartOf<'_> {
    fn eq(&self, other: &Self) -> bool {
        let (Self(a, part), Self(b, _)) = (self, other);
        match part {
            SetupPart::GroupBy => a.group_by == b.group_by,
            SetupPart::Order => a.order == b.order,
            SetupPart::Show => a.show == b.show,
            SetupPart::Codes => match (&a.codes, &b.codes) {
                (Some(a), Some(b)) => same_column(a, b),
                (a, b) => a.is_none() && b.is_none(),
            },
            SetupPart::Layout => a.layout == b.layout,
            SetupPart::PageSize => a.page_size == b.page_size,
            SetupPart::Filters => a.filters == b.filters,
        }
    }
}

/// Whether two codes columns are the same but for what the names in them stand for.
fn same_column(a: &CodesColumn, b: &CodesColumn) -> bool {
    let CodesColumn {
        field,
        separator,
        label,
        names: _,
        codebook: _,
    } = a;
    (field, separator, label, a.codebook()) == (&b.field, &b.separator, &b.label, b.codebook())
}

fn take_part(into: &mut Setup, from: &Setup, part: SetupPart) {
    match part {
        SetupPart::GroupBy => into.group_by = from.group_by.clone(),
        SetupPart::Order => into.order = from.order.clone(),
        SetupPart::Show => into.show = from.show.clone(),
        SetupPart::Codes => into.codes = from.codes.clone(),
        SetupPart::Layout => into.layout = from.layout,
        SetupPart::PageSize => into.page_size = from.page_size,
        SetupPart::Filters => into.filters = from.filters.clone(),
    }
}
