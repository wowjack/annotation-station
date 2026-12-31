//! What is new in how the project is set up: what its columns are for, and whether units are coded
//! independently.

use std::collections::BTreeMap;

use super::decisions::{About, Choices, New, SetupPart, Why};
use super::reading::Compared;
use super::registers::{Relation, Two};
use super::{Basis, Outcome};
use crate::format::coder::Part;
use crate::ids::{CodeId, CodebookId};
use crate::merge::winner::Win;
use crate::setup::{CodesColumn, Setup, name_key};

const PARTS: [SetupPart; 7] = [
    SetupPart::GroupBy,
    SetupPart::Order,
    SetupPart::Show,
    SetupPart::Codes,
    SetupPart::Layout,
    SetupPart::PageSize,
    SetupPart::Filters,
];

/// Returns the setup that comes out, for [`write_setup`].
pub(super) fn weigh(basis: &Basis, choices: &Choices, out: &mut Outcome) -> Setup {
    let setup = setup(basis, choices, out);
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
        out.mine.independent = Some(choices.at.reg(wanted));
    }
    out.independent = now || wanted;
    setup
}

/// The setup that counts in a copy, or the project's own.
fn or_own<'a>(basis: &'a Basis, win: &Option<Win<'a, Setup>>) -> &'a Setup {
    win.as_ref().map_or(&basis.setup, |w| w.v)
}

fn setup(basis: &Basis, choices: &Choices, out: &mut Outcome) -> Setup {
    let two = Two::of(&basis.copies, |d| d.setup.as_ref());
    let (mine, theirs) = (or_own(basis, &two.mine), or_own(basis, &two.theirs));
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
            take_part(&mut wanted, theirs, part);
        }
    }
    wanted
}

/// Writes the setup that comes out, if both copies together would not have it. Which codes the
/// names in the data stand for by now follows from renaming codes, so there is nothing to decide
/// about it: all of that counts, but for codes and names that are left out. Where the copies
/// contradict each other, the later setup counts in both of them.
pub(super) fn write_setup(basis: &Basis, choices: &Choices, mut wanted: Setup, out: &mut Outcome) {
    let two = Two::of(&basis.copies, |d| d.setup.as_ref());
    let (mine, theirs) = (or_own(basis, &two.mine), or_own(basis, &two.theirs));
    let joined = or_own(basis, &two.joined);
    if let Some(column) = &mut wanted.codes {
        let of = |setup: &Setup| {
            let same = setup
                .codes
                .as_ref()
                .filter(|codes| same_column(codes, column));
            same.map(names)
        };
        let (ours, theirs) = (of(mine), of(theirs));
        // Without any of mine, it is the column of the other copy that comes in.
        let compared = Compared::new(&two, |v| {
            v.unwrap_or(&basis.setup).codes.as_ref().map(names)
        });
        let news = compared.relation.is_news() || ours.is_none();
        let both = compared.relation == Relation::Both;
        let later = of(joined) == theirs;
        let codebook = column.codebook();
        let mut ours = ours.unwrap_or_default();
        let mut all = BTreeMap::new();
        for (key, (name, code)) in theirs.filter(|_| news).into_iter().flatten() {
            let mine = ours.remove(&key);
            let left_out = out.leaves_name_out(&codebook, &code);
            let mine = mine.filter(|_| left_out || (both && !later));
            let new = (!left_out).then_some((name, code));
            all.extend(mine.or(new).map(|name| (key, name)));
        }
        // Whoever wrote theirs after mine has decided about mine already.
        if both || !news {
            all.append(&mut ours);
        }
        column.names = all.into_values().collect();
    }
    let same_names = joined.codes.as_ref().map(names) == wanted.codes.as_ref().map(names);
    let same = |part| PartOf(joined, part) == PartOf(&wanted, part);
    if !same_names || !PARTS.into_iter().all(same) {
        out.mine.setup = Some(choices.at.reg(wanted));
    }
}

/// Which codes the names in the data stand for, by what makes two names the same.
fn names(column: &CodesColumn) -> BTreeMap<String, (String, CodeId)> {
    let names = column.names.iter();
    names
        .map(|(name, code)| (name_key(name), (name.clone(), code.clone())))
        .collect()
}

impl Outcome {
    /// Whether a code of the other copy, or what it is called there, does not come in.
    fn leaves_name_out(&self, book: &CodebookId, code: &CodeId) -> bool {
        self.changes.iter().any(|change| {
            let is_name = match &change.change {
                About::NewNode { codebook, node }
                | About::Node {
                    codebook,
                    node,
                    part: Part::Name,
                } => codebook == book && node.as_code() == Some(code),
                _ => false,
            };
            is_name && change.fate.keeps_out()
        })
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
