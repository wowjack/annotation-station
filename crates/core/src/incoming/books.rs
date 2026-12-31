//! What is new in the codebooks as a whole, and in what was agreed on with them.

use std::collections::BTreeSet;

use super::decisions::{About, BookPart, Choices, Fate, New, Why};
use super::nodes;
use super::reading::{Compared, Reading, Used, Uses, lock_in, since};
use super::registers::{Copies, Docs, Relation, Two};
use super::{Basis, Outcome};
use crate::format::coder::{CodeSet, CodebookRegs, Coding};
use crate::format::registers::Registers;
use crate::ids::{CodeId, CodebookId, CoderId, UnitId};
use crate::merge::winner::Win;
use crate::merge::{Effective, default_name};

/// A codebook in which the copies differ, other than in what was agreed on.
pub(super) enum Differing {
    New(CodebookId),
    /// How it reads if it is locked in the end, and if it is not, as far as either can come out.
    Known {
        book: CodebookId,
        locked: Option<Box<Reading>>,
        unlocked: Option<Box<Reading>>,
    },
}

impl Differing {
    /// `None` if the copies say the same of the codebook, or if only mine has it.
    pub fn of(copies: &Copies, book: &CodebookId, me: &CoderId) -> Option<Self> {
        let regs = |docs: &Docs| -> Vec<(CoderId, CodebookRegs)> {
            let of = docs
                .iter()
                .filter_map(|(id, d)| Some((id, d.codebooks.get(book)?)));
            let but_agreed = |regs: &CodebookRegs| CodebookRegs {
                consensus: Default::default(),
                ..regs.clone()
            };
            of.map(|(id, regs)| (id.clone(), but_agreed(regs)))
                .filter(|(_, regs)| regs != &CodebookRegs::default())
                .collect()
        };
        let (mine, theirs) = (regs(&copies.mine), regs(&copies.theirs));
        if theirs.is_empty() || mine == theirs {
            return None;
        }
        if mine.is_empty() && book != &CodebookId::original() {
            return Some(Self::New(book.clone()));
        }
        let reading = |locked| {
            let mut reading = Reading::of(copies, book, locked)?;
            nodes::find_clashing(&mut reading, me);
            Some(Box::new(reading))
        };
        Some(Self::Known {
            book: book.clone(),
            locked: reading(true),
            unlocked: reading(false),
        })
    }

    pub fn weigh(&self, basis: &Basis, choices: &Choices, out: &mut Outcome) {
        match self {
            Self::New(book) => new(book, basis, choices, out),
            Self::Known {
                book,
                locked,
                unlocked,
            } => known(book, [locked, unlocked], basis, choices, out),
        }
    }
}

fn new(book: &CodebookId, basis: &Basis, choices: &Choices, out: &mut Outcome) {
    let books = basis.there.get(book).map(|state| &state.books);
    let Some(info) = books.and_then(|books| books.get(book)) else {
        return;
    };
    if info.deleted() {
        return; // it comes in as one of the deleted ones
    }
    let about = About::NewCodebook {
        codebook: book.clone(),
    };
    if out.settle(choices, New::of(about, info.made.clone(), 0)) == (Fate::Leave {}) {
        out.deleted_books.insert(book.clone());
        out.mine.book_mut(book).deleted = Some(choices.at.reg(true));
    }
}

fn known(
    book: &CodebookId,
    [locked, unlocked]: [&Option<Box<Reading>>; 2],
    basis: &Basis,
    choices: &Choices,
    out: &mut Outcome,
) {
    let first = out.changes.len();
    let about = |part| About::Codebook {
        codebook: book.clone(),
        part,
    };
    let on = |win: &Option<Win<bool>>| win.as_ref().is_some_and(|w| *w.v);
    let as_flag = |v: Option<&bool>| v.is_some_and(|v| *v);

    let lock = Two::of(&basis.copies, |d| lock_in(d, book));
    let compared = Compared::new(&lock, as_flag);
    let mut is_locked = on(&lock.mine);
    if compared.relation.is_news() {
        let mut new = New::of(about(BookPart::Locked), compared.by, compared.since);
        if let Some(reading) = locked.as_ref().filter(|_| !is_locked) {
            // It sets back what my copy changed since.
            let (why, last) = since(reading.set_back.iter(), Uses::default());
            new = new.and_since(last);
            new = if reading.known {
                New { why, ..new }
            } else {
                new.asking(why)
            };
        }
        if out.settle(choices, new).taken() {
            is_locked = !is_locked;
        }
    }
    let Some(reading) = (if is_locked { locked } else { unlocked }) else {
        return; // it cannot come out like that
    };
    if is_locked {
        out.locked_books.insert(book.clone());
    }

    let deletion = Two::of(&basis.copies, |d| d.codebooks.get(book)?.deleted.as_ref());
    let compared = Compared::new(&deletion, as_flag);
    let mut is_deleted = on(&deletion.mine);
    let made_with = |used: &Used| used.books.get(book).copied().unwrap_or_default();
    let (news, why, last) = match (is_deleted, on(&deletion.theirs)) {
        (false, true) => {
            let (why, last) = since(reading.changed_here.iter(), made_with(&basis.used_here));
            (compared.relation.is_news(), why, last)
        }
        (true, false) if !compared.relation.is_news() && !compared.they_know_mine => {
            let (why, _) = since(reading.changed_there.iter(), made_with(&basis.used_there));
            (why.is_some(), why, 0)
        }
        _ => (compared.relation.is_news(), None, 0),
    };
    if news {
        let new = New {
            out: reading.closed,
            ..New::of(about(BookPart::Deleted), compared.by, compared.since)
                .and_since(last)
                .asking(why)
        };
        if out.settle(choices, new).taken() {
            is_deleted = !is_deleted;
        }
    }
    if on(&deletion.joined) != is_deleted {
        out.mine.book_mut(book).deleted = Some(choices.at.reg(is_deleted));
    }
    let default = default_name(book);
    let name = Two::of(&basis.copies, |d| d.codebooks.get(book)?.name.as_ref());
    let called = |win: &Option<Win<String>>| win.as_ref().map_or(default, |w| w.v).to_owned();
    let compared = Compared::new(&name, |v| v.map_or(default, String::as_str));
    let mut wanted = called(&name.mine);
    if compared.relation.is_news() {
        let both = compared.relation == Relation::Both;
        let new = New {
            out: reading.closed,
            ..New::of(about(BookPart::Name), compared.by, compared.since)
                .asking(both.then_some(Why::BothChanged {}))
        };
        match out.settle(choices, new) {
            Fate::Take {} => wanted = called(&name.theirs),
            Fate::Write { text } => wanted = text,
            _ => {}
        }
    }
    if called(&name.joined) != wanted {
        out.mine.book_mut(book).name = Some(choices.at.reg(wanted.clone()));
    }
    out.names.insert(book.clone(), wanted);

    let used = [&basis.used_here, &basis.used_there];
    let weighed = nodes::weigh(reading, used, choices, &basis.mine.coder);
    // Nothing in a locked codebook is later than its lock. So it is locked again if anything was
    // written since, or is now.
    let writes = weighed.writes != CodebookRegs::default();
    let late = reading.late || writes;
    if on(&lock.joined) != is_locked || (is_locked && late) {
        out.mine.book_mut(book).locked = Some(choices.at.reg(is_locked));
    }
    if writes {
        out.mine.book_mut(book).join(&weighed.writes);
    }
    out.changes.extend(weighed.changes);
    out.states.insert(book.clone(), weighed.state);
    if is_deleted {
        out.deleted_books.insert(book.clone());
        for change in out.changes.iter_mut().skip(first) {
            // Nobody is asked about what is in it. But if it is brought back, either the lock or
            // what was changed since is gone for good.
            let locks = change.change == about(BookPart::Locked) && change.fate == Fate::Open {};
            change.moot = change.change != about(BookPart::Deleted) && !locks;
        }
    }
}

/// The units for which the copies may not agree on the same, but not those of new codebooks.
pub(super) fn differing_consensus(copies: &Copies) -> Vec<(CodebookId, UnitId)> {
    let known = |book: &CodebookId| {
        let mut mine = copies.mine.values();
        book == &CodebookId::original() || mine.any(|d| d.codebooks.contains_key(book))
    };
    let mut out = BTreeSet::new();
    for (coder, doc) in &*copies.theirs {
        let mine = copies.mine.get(coder);
        for (book, regs) in doc.codebooks.iter().filter(|(book, _)| known(book)) {
            let mine = mine.and_then(|d| d.codebooks.get(book));
            for (unit, reg) in &regs.consensus {
                if mine.and_then(|b| b.consensus.get(unit)) != Some(reg) {
                    out.insert((book.clone(), unit.clone()));
                }
            }
        }
    }
    out.into_iter().collect()
}

/// What was agreed on for a unit.
pub(super) fn consensus(
    (book, unit): &(CodebookId, UnitId),
    basis: &Basis,
    choices: &Choices,
    out: &mut Outcome,
) {
    let two = Two::of(&basis.copies, |d| {
        d.codebooks.get(book)?.consensus.get(unit)
    });
    let coding = |win: &Option<Win<Coding>>| win.as_ref().and_then(|w| w.v.clone());
    let compared = Compared::new(&two, |v| v.and_then(Option::as_ref));
    let mut wanted = coding(&two.mine);
    if compared.relation.is_news() {
        let theirs = coding(&two.theirs);
        let resolves = |state: Option<&Effective>, code| state?.resolve(code).cloned();
        let state = out.state(basis, book);
        let shown = |coding: &Coding| out.shown(basis, book, coding.as_ref()?);
        // What it says about a unit that I have not coded is not to be found out by what becomes
        // of codes.
        let withheld = out.independent && !basis.coded.contains(unit);
        let same = if withheld {
            wanted == theirs
        } else {
            shown(&wanted) == shown(&theirs)
        };
        // It has a code that I leave out.
        let mut codes = theirs.iter().flat_map(|set| &set.0);
        let there = basis.there.get(book);
        let lacks = !withheld
            && codes.any(|c| resolves(there, c).is_some() && resolves(state, c).is_none());
        let both = compared.relation == Relation::Both;
        let about = About::Consensus {
            codebook: book.clone(),
            unit: unit.clone(),
        };
        let new = New {
            out: lacks && !both,
            ..New::of(about, compared.by, compared.since)
                .asking(both.then_some(Why::BothChanged {}))
        };
        if out.settle(choices, new).taken() {
            wanted = theirs;
        }
        out.moot_if(same || out.absent.contains(unit) || out.deleted_books.contains(book));
    }
    if coding(&two.joined) != wanted {
        let agreed = choices.at.reg(wanted);
        out.mine
            .book_mut(book)
            .consensus
            .insert(unit.clone(), agreed);
    }
}

impl Outcome {
    /// What codes of a codebook show as in the end; `None` if all of them are deleted. Codes that
    /// nobody defined show, too.
    pub fn shown(
        &self,
        basis: &Basis,
        book: &CodebookId,
        codes: &CodeSet,
    ) -> Option<BTreeSet<CodeId>> {
        let state = self.state(basis, book);
        let shown = codes.0.iter().filter_map(|code| {
            let known = state.and_then(|state| state.resolved.get(code));
            known.map_or_else(|| Some(code.clone()), Clone::clone)
        });
        let shown: BTreeSet<CodeId> = shown.collect();
        (codes.0.is_empty() || !shown.is_empty()).then_some(shown)
    }

    /// What a codebook comes out as.
    pub fn state<'a>(&'a self, basis: &'a Basis, book: &CodebookId) -> Option<&'a Effective> {
        let unchanged = || basis.here.get(book).or_else(|| basis.there.get(book));
        self.states.get(book).or_else(unchanged)
    }
}
