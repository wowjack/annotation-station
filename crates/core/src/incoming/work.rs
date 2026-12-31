//! What is new in the coders' work: whose there is, their codings and flags, and their comments.

use std::collections::{BTreeMap, BTreeSet};

use super::decisions::{About, Choices, Fate, New, Preset, Why};
use super::reading::{Compared, Used, Uses};
use super::registers::{Copies, Docs, Relation, Two};
use super::{Basis, Outcome};
use crate::format::coder::{CodeSet, CoderDoc, Coding, Comment, CommentedOn, UnitRegs};
use crate::ids::{CodebookId, CoderId, CommentId, UnitId};
use crate::merge::winner::Win;
use crate::merge::{Decision, coding_codebook};
use crate::model::Reg;

/// Codings and comments that may be new, and when each coder did what counts.
#[derive(Default)]
pub(super) struct Differing {
    codings: Vec<(CoderId, UnitId)>,
    comments: Vec<(CoderId, CommentId, CommentedOn)>,
    /// The stamps of everything each coder says, in both copies together, in order.
    stamps: BTreeMap<CoderId, Vec<u64>>,
}

impl Differing {
    /// What a comment that may be new is on.
    pub fn commented_on(&self, coder: &CoderId, comment: &CommentId) -> Option<&CommentedOn> {
        let mut all = self.comments.iter();
        let at = all.find(|(who, id, _)| (who, id) == (coder, comment));
        at.map(|(_, _, on)| on)
    }

    pub fn of(copies: &Copies, me: Option<&CoderId>) -> Self {
        let mut out = Self::default();
        for (coder, doc) in &*copies.joined {
            let mine = copies.mine.get(coder);
            let own = copies.theirs.get(coder).filter(|_| me == Some(coder));
            let mut stamps: Vec<u64> = doc.units.values().flat_map(UnitRegs::sayings).collect();
            let comments = doc.comments().filter(|(_, c)| !c.v.deleted);
            stamps.extend(comments.map(|(_, c)| c.t));
            stamps.sort_unstable();
            out.stamps.insert(coder.clone(), stamps);

            // Whoever's work they are about, what is left out of it is in anybody's document.
            let mut units = BTreeSet::new();
            let mut comments = BTreeSet::new();
            for (id, ruler) in &*copies.joined {
                let ruled = |docs: &Docs| docs.get(id).and_then(|d| d.left_out.get(coder)).cloned();
                let (here, there) = (ruled(&copies.mine), ruled(&copies.theirs));
                if here == there {
                    continue;
                }
                let regs = ruler.left_out.get(coder).into_iter();
                units.extend(regs.clone().flat_map(|r| r.units.keys()));
                comments.extend(regs.flat_map(|r| r.comments.keys()));
            }
            for (unit, regs) in &doc.units {
                let said = |regs: &UnitRegs| {
                    let UnitRegs {
                        checked: _,
                        codebook,
                        coded: _,
                        codes,
                        comments: _,
                        flag,
                        noticed: _,
                    } = regs;
                    (codebook.clone(), codes.clone(), flag.clone())
                };
                let in_copy = |doc: Option<&CoderDoc>| {
                    let regs = doc.and_then(|d| d.units.get(unit));
                    regs.map(said).unwrap_or_default()
                };
                let before = in_copy(mine);
                // Of my own work, what is later does not count by itself.
                let other = own.map(|theirs| in_copy(Some(theirs)));
                if units.contains(unit)
                    || before != said(regs)
                    || other.is_some_and(|other| other != before)
                {
                    out.codings.push((coder.clone(), unit.clone()));
                }
            }
            let mine: BTreeMap<_, _> = mine.iter().flat_map(|d| d.comments()).collect();
            for (on, there) in doc.comments_on() {
                for (id, comment) in there {
                    if comments.contains(id) || mine.get(id) != Some(&comment) {
                        out.comments.push((coder.clone(), id.clone(), on.clone()));
                    }
                }
            }
        }
        out
    }
}

/// What my copy has of codings and consensuses, and of codebooks that somebody uses, that the
/// other one does not know of.
pub(super) fn used(copies: &Copies) -> Used {
    let mut out = Used::default();
    for (coder, doc) in &*copies.mine {
        let other = copies.theirs.get(coder);
        let uses = other.and_then(|d| d.uses.as_ref());
        if let Some(own) = &doc.uses
            && !copies.they_know(coder, Some(own), uses)
        {
            out.count_book(&own.v, own.t);
        }
        for (unit, regs) in &doc.units {
            let theirs = other.and_then(|d| d.units.get(unit)?.codes.as_ref());
            if let Some(codes) = &regs.codes
                && !copies.they_know(coder, Some(codes), theirs)
            {
                out.count(&coding_codebook(regs), codes);
            }
        }
        for (book, regs) in &doc.codebooks {
            let theirs = other.and_then(|d| d.codebooks.get(book));
            for (unit, reg) in &regs.consensus {
                let theirs = theirs.and_then(|b| b.consensus.get(unit));
                if !copies.they_know(coder, Some(reg), theirs) {
                    out.count(book, reg);
                }
            }
        }
    }
    out
}

impl Used {
    fn count(&mut self, book: &CodebookId, coding: &Reg<Coding>) {
        let Some(CodeSet(codes)) = &coding.v else {
            return;
        };
        self.count_book(book, coding.t);
        for code in codes {
            let uses = self.codes.entry((book.clone(), code.clone())).or_default();
            *uses = uses.and(Uses::once(coding.t));
        }
    }

    fn count_book(&mut self, book: &CodebookId, t: u64) {
        let uses = self.books.entry(book.clone()).or_default();
        *uses = uses.and(Uses::once(t));
    }
}

/// Up to which stamp something is left out.
struct Ruling {
    mine: u64,
    /// As it is unless I decide otherwise.
    natural: u64,
    joined: u64,
    /// Somebody decided about it, and my copy did not know.
    news: bool,
    by: Option<Decision>,
    since: u64,
}

impl Ruling {
    /// `effect` is what is left out up to a stamp.
    fn of<E: PartialEq>(two: &Two<u64>, effect: impl Fn(u64) -> E) -> Self {
        let until = |win: &Option<Win<u64>>| win.as_ref().map_or(0, |w| *w.v);
        let compared = Compared::new(two, |v| effect(v.copied().unwrap_or(0)));
        let news = compared.relation.is_news();
        Self {
            mine: until(&two.mine),
            natural: until(if news { &two.theirs } else { &two.mine }),
            joined: until(&two.joined),
            news,
            by: compared.by.filter(|_| news),
            since: compared.since,
        }
    }

    /// A change of the work that this is about, which is left out in my copy, or with the other
    /// one, or not. Whoever did it changed it, unless what is new is this ruling.
    fn change(
        &self,
        about: About,
        theirs: Decision,
        since: u64,
        changed: bool,
        [was_out, is_out]: [bool; 2],
    ) -> New {
        let ruler = self.by.clone().filter(|_| !changed || is_out);
        New {
            ruled: ruler.is_some(),
            why: (was_out && ruler.is_none()).then_some(Why::LeftOutBefore {}),
            ..New::of(about, Some(ruler.unwrap_or(theirs)), since.max(self.since))
        }
    }
}

pub(super) fn weigh(basis: &Basis, choices: &Choices, out: &mut Outcome) {
    for coder in basis.copies.joined.keys() {
        let until = whole(coder, basis, choices, out);
        out.whole.insert(coder.clone(), until);
    }
    for (coder, unit) in &basis.work.codings {
        let until = out.left_out_until(coder);
        if Some(coder) == basis.me.as_ref() {
            own_coding(coder, unit, until, basis, choices, out);
        } else {
            coding(coder, unit, until, basis, choices, out);
        }
    }
    for at in &basis.work.comments {
        comment(at, out.left_out_until(&at.0), basis, choices, out);
    }
}

/// A coder as a whole. Returns up to which stamp everything they did is left out.
fn whole(coder: &CoderId, basis: &Basis, choices: &Choices, out: &mut Outcome) -> u64 {
    let (mine, theirs) = (basis.copies.mine.get(coder), basis.copies.theirs.get(coder));
    let stamps = basis.work.stamps.get(coder).map_or(&[][..], Vec::as_slice);
    let covered = |until: u64| stamps.partition_point(|t| *t <= until);
    let two = Two::of(&basis.copies, |d| d.left_out.get(coder)?.all.as_ref());
    let ruling = Ruling::of(&two, covered);
    let last = stamps.last().copied().unwrap_or(0);
    let about = About::Coder {
        coder: coder.clone(),
    };
    let since = ruling.since;
    let joined = Decision {
        t: theirs.map_or(0, |d| d.name.t),
        by: coder.clone(),
    };
    // What I did in this copy was all left out.
    let done = mine.map_or(0, |d| {
        let units = d.units.values().flat_map(UnitRegs::sayings);
        let comments = d.comments().filter(|(_, c)| !c.v.deleted).map(|(_, c)| c.t);
        units.chain(comments).max().unwrap_or(0)
    });
    let was_out = ruling.mine > 0 && ruling.mine >= done;

    let (new, otherwise) = if mine.is_none() {
        // There is nothing to decide about somebody whose work is all left out there, if any.
        let preset = if covered(ruling.natural) == stamps.len() {
            Preset::Shown
        } else {
            Preset::Take
        };
        let new = New {
            preset,
            ..New::of(about, Some(joined), since)
        };
        (Some(new), last)
    } else if ruling.news {
        let otherwise = if was_out { last } else { ruling.mine };
        let new = New {
            ruled: true,
            ..New::of(about, ruling.by, since)
        };
        (Some(new), otherwise)
    } else if was_out && covered(ruling.mine) < stamps.len() {
        let new = New {
            out: !two.they_know_mine,
            ..New::of(
                about,
                Some(Decision {
                    t: last,
                    by: coder.clone(),
                }),
                since,
            )
        };
        (Some(new), last)
    } else {
        (None, 0)
    };
    let mut wanted = ruling.natural;
    if let Some(new) = new
        && out.settle(choices, new).keeps_out()
    {
        wanted = otherwise;
    }
    if covered(ruling.joined) != covered(wanted) {
        out.mine.left_out_mut(coder).all = Some(choices.at.reg(wanted));
    }

    let called = |doc: Option<&CoderDoc>| doc.map(|d| d.name.v.clone());
    let joined = basis.copies.joined.get(coder);
    if mine.is_some() && called(mine) != called(joined) {
        let about = About::CoderName {
            coder: coder.clone(),
        };
        let by = joined.map(|d| Decision {
            t: d.name.t,
            by: coder.clone(),
        });
        out.settle(
            choices,
            New {
                preset: Preset::Shown,
                ..New::of(about, by, 0)
            },
        );
    }
    wanted
}

/// What of somebody's codes and flag on a unit counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Seen {
    pub codes: Option<(CodebookId, CodeSet)>,
    pub flag: bool,
}

impl Seen {
    fn of(regs: &UnitRegs, out_until: u64) -> Self {
        let codes = regs.codes.as_ref().filter(|c| c.t > out_until);
        let flag = regs.flag.as_ref().filter(|d| d.t > out_until);
        Self {
            codes: codes.and_then(|c| Some((coding_codebook(regs), c.v.clone()?))),
            flag: flag.is_some_and(|d| d.v),
        }
    }

    fn is_nothing(&self) -> bool {
        self.codes.is_none() && !self.flag
    }

    /// Whether nothing of what was said counts.
    fn leaves_out(&self, regs: &UnitRegs) -> bool {
        self.is_nothing() && regs.said().is_some()
    }

    /// Whether it shows the same in the end: codes can be merged or deleted.
    fn shows_like(&self, other: &Self, basis: &Basis, out: &Outcome) -> bool {
        let codes = |seen: &Self| {
            let (book, set) = seen.codes.as_ref()?;
            Some((book.clone(), out.shown(basis, book, set)?))
        };
        self.flag == other.flag && codes(self) == codes(other)
    }
}

/// What is left out of codes and a flag up to a stamp.
fn effect(regs: &UnitRegs) -> impl Fn(u64) -> (bool, bool) {
    let codes = regs.codes.as_ref().filter(|c| c.v.is_some()).map(|c| c.t);
    let flag = regs.flag.as_ref().filter(|d| d.v).map(|d| d.t);
    move |until| {
        let out = |t: Option<u64>| t.is_some_and(|t| t <= until);
        (out(codes), out(flag))
    }
}

/// Of a unit that somebody has not touched.
static NOTHING: UnitRegs = UnitRegs {
    checked: None,
    codebook: None,
    coded: None,
    codes: None,
    comments: BTreeMap::new(),
    flag: None,
    noticed: None,
};

fn regs_of<'a>(docs: &'a Docs, coder: &CoderId, unit: &UnitId) -> &'a UnitRegs {
    let regs = docs.get(coder).and_then(|doc| doc.units.get(unit));
    regs.unwrap_or(&NOTHING)
}

/// The last time anything was written about a coding.
fn written(regs: &UnitRegs) -> u64 {
    let codes = regs.codes.as_ref().map(|c| c.t);
    codes.max(regs.flag.as_ref().map(|d| d.t)).unwrap_or(0)
}

/// What counts of somebody's codes and flag on a unit.
pub(super) struct Sides {
    /// In my copy.
    pub mine: Seen,
    /// With the other copy, unless I decide otherwise.
    pub theirs: Seen,
    /// If I leave out what is new.
    pub without: Seen,
}

impl Sides {
    /// If everything the coder did is left out up to `all`.
    pub fn of(coder: &CoderId, unit: &UnitId, all: u64, basis: &Basis) -> Self {
        if Some(coder) == basis.me.as_ref() {
            let own = Own::of(coder, unit, all, basis);
            return Self {
                mine: own.was.clone(),
                theirs: own.is,
                without: own.was,
            };
        }
        let coding = Others::of(coder, unit, all, basis);
        let until = coding.without();
        Self {
            mine: coding.was,
            theirs: coding.is,
            without: Seen::of(coding.regs, until.max(all)),
        }
    }
}

/// Somebody else's codes and flag on a unit.
struct Others<'a> {
    before: &'a UnitRegs,
    regs: &'a UnitRegs,
    ruling: Ruling,
    was: Seen,
    is: Seen,
}

impl<'a> Others<'a> {
    fn of(coder: &CoderId, unit: &UnitId, all: u64, basis: &'a Basis) -> Self {
        let before = regs_of(&basis.copies.mine, coder, unit);
        let regs = regs_of(&basis.copies.joined, coder, unit);
        let two = Two::of(&basis.copies, |d| d.left_out.get(coder)?.units.get(unit));
        let ruling = Ruling::of(&two, effect(regs));
        Self {
            was: Seen::of(before, ruling.mine.max(all)),
            is: Seen::of(regs, ruling.natural.max(all)),
            before,
            regs,
            ruling,
        }
    }

    /// Up to which stamp it is left out if I leave out what is new: everything of it, or if
    /// that is that somebody left it out, nothing.
    fn without(&self) -> u64 {
        if self.is.is_nothing() {
            0
        } else {
            self.regs.said().unwrap_or(0)
        }
    }
}

fn coding(
    coder: &CoderId,
    unit: &UnitId,
    all: u64,
    basis: &Basis,
    choices: &Choices,
    out: &mut Outcome,
) {
    let coding = Others::of(coder, unit, all, basis);
    let without = coding.without();
    let Others {
        before,
        regs,
        ruling,
        was,
        is,
    } = coding;
    let effect = effect(regs);
    let mut wanted = ruling.natural;
    if was != is {
        let about = About::Coding {
            coder: coder.clone(),
            unit: unit.clone(),
        };
        let changed = written(before) != written(regs);
        let theirs = Decision {
            t: written(regs),
            by: coder.clone(),
        };
        let out_of = [was.leaves_out(before), is.leaves_out(regs)];
        let new = New {
            preset: if regs.said().is_some() {
                Preset::Take
            } else {
                Preset::Shown
            },
            ..ruling.change(about, theirs, written(before), changed, out_of)
        };
        let fate = out.settle(choices, new);
        let withheld = out.independent && !basis.coded.contains(unit);
        // That codes of somebody else show the same is not said about a unit that I have not coded:
        // it depends on which codes they are.
        let same = !withheld && was.shows_like(&is, basis, out);
        let moot = out.absent.contains(unit) || same;
        out.moot_if(moot);
        // To leave it out can take away what shows in my copy, too. So nothing is left out that
        // was not to be seen as a change.
        if fate.keeps_out() && !moot {
            wanted = without;
        }
    }
    if effect(ruling.joined) != effect(wanted) {
        let units = &mut out.mine.left_out_mut(coder).units;
        units.insert(unit.clone(), choices.at.reg(wanted));
    }
}

/// My own codes and flag on a unit, from another copy of mine.
struct Own<'a> {
    mine: &'a UnitRegs,
    theirs: &'a UnitRegs,
    joined: &'a UnitRegs,
    /// How the copies relate in the codes and in the flag.
    relations: [Relation; 2],
    /// What I said, unless I decide otherwise.
    natural: UnitRegs,
    ruling: Ruling,
    was: Seen,
    is: Seen,
}

impl<'a> Own<'a> {
    fn of(me: &CoderId, unit: &UnitId, all: u64, basis: &'a Basis) -> Self {
        let copies = &basis.copies;
        let mine = regs_of(&copies.mine, me, unit);
        let theirs = regs_of(&copies.theirs, me, unit);
        let joined = regs_of(&copies.joined, me, unit);
        // The codes with the codebook they were written with, as one.
        let codes = |regs: &UnitRegs| {
            let codes = regs.codes.as_ref()?;
            let both = (coding_codebook(regs), codes.v.clone());
            Some(codes.stamp().reg(both))
        };
        let said = |reg: Option<&Reg<(CodebookId, Coding)>>| {
            let (book, coding) = reg.map(|r| r.v.clone())?;
            Some((book, coding?))
        };
        let (here, there) = (codes(mine), codes(theirs));
        let on_codes = copies.relation(me, here.as_ref(), there.as_ref(), said);
        let flag = |reg: Option<&Reg<bool>>| reg.is_some_and(|r| r.v);
        let (here, there) = (mine.flag.as_ref(), theirs.flag.as_ref());
        let on_flag = copies.relation(me, here, there, flag);
        // As it is unless I decide otherwise. Where both say the same, the later entry counts.
        let from = |relation| match relation {
            Relation::Same => joined,
            Relation::Mine => mine,
            Relation::Theirs | Relation::Both => theirs,
        };
        let natural = UnitRegs {
            codes: from(on_codes).codes.clone(),
            codebook: from(on_codes).codebook.clone(),
            flag: from(on_flag).flag.clone(),
            ..UnitRegs::default()
        };
        let two = Two::of(copies, |d| d.left_out.get(me)?.units.get(unit));
        let ruling = Ruling::of(&two, effect(&natural));
        Self {
            was: Seen::of(mine, ruling.mine.max(all)),
            is: Seen::of(&natural, ruling.natural.max(all)),
            relations: [on_codes, on_flag],
            natural,
            mine,
            theirs,
            joined,
            ruling,
        }
    }
}

fn own_coding(
    me: &CoderId,
    unit: &UnitId,
    all: u64,
    basis: &Basis,
    choices: &Choices,
    out: &mut Outcome,
) {
    let Own {
        mine,
        theirs,
        joined,
        relations,
        natural,
        ruling,
        was,
        is,
    } = Own::of(me, unit, all, basis);
    let mut wanted = is.clone();
    if was != is {
        let news = relations.iter().any(|relation| relation.is_news());
        let theirs = Decision {
            t: written(theirs),
            by: me.clone(),
        };
        let both = relations.contains(&Relation::Both);
        let about = About::Coding {
            coder: me.clone(),
            unit: unit.clone(),
        };
        let out_of = [was.leaves_out(mine), is.leaves_out(&natural)];
        let mut new = ruling.change(about, theirs, written(mine), news, out_of);
        if both {
            new = new.asking(Some(Why::BothChanged {}));
        }
        let fate = out.settle(choices, new);
        out.moot_if(out.absent.contains(unit) || was.shows_like(&is, basis, out));
        if fate.keeps_out() {
            wanted = was;
        }
    }

    // What does not count is left out, if that will do. Otherwise it is written anew.
    let shows = |until: u64| Seen::of(joined, until.max(all));
    let stamps = [
        joined.codes.as_ref().map(|c| c.t),
        joined.flag.as_ref().map(|d| d.t),
    ];
    let mut untils = [ruling.joined, 0]
        .into_iter()
        .chain(stamps.into_iter().flatten());
    if let Some(until) = untils.find(|until| shows(*until) == wanted) {
        if until != ruling.joined {
            let units = &mut out.mine.left_out_mut(me).units;
            units.insert(unit.clone(), choices.at.reg(until));
        }
        return;
    }
    let shown = shows(ruling.joined);
    if shown.codes != wanted.codes {
        let (book, set) = match wanted.codes {
            Some((book, set)) => (book, Some(set)),
            None => (coding_codebook(joined), None),
        };
        out.mine.code(unit, &book, set, choices.at);
    }
    if shown.flag != wanted.flag {
        out.mine.unit_mut(unit).flag = Some(choices.at.reg(wanted.flag));
    }
}

/// Whether a comment is left out up to a stamp.
fn hides(comment: &Reg<Comment>) -> impl Fn(u64) -> bool {
    let written = comment.t;
    move |until| written <= until
}

/// Up to which stamp a comment, as it is in both copies together, is left out.
fn ruling_on(coder: &CoderId, id: &CommentId, comment: &Reg<Comment>, basis: &Basis) -> Ruling {
    let two = Two::of(&basis.copies, |d| d.left_out.get(coder)?.comments.get(id));
    Ruling::of(&two, hides(comment))
}

/// What a comment says that is left out up to a stamp; `None` if it does not count.
fn text_of(comment: &Reg<Comment>, until: u64) -> Option<String> {
    let counts = !comment.v.deleted && comment.t > until;
    counts.then(|| comment.v.text.clone())
}

/// Whether a comment is left out as it comes out, if everything of its coder is up to `all`.
pub(super) fn is_left_out(
    coder: &CoderId,
    id: &CommentId,
    comment: &Reg<Comment>,
    all: u64,
    fate: Option<&Fate>,
    basis: &Basis,
) -> bool {
    let natural = comment.t <= ruling_on(coder, id, comment, basis).natural.max(all);
    // To leave out that it is left out is to have it back.
    natural != fate.is_some_and(Fate::keeps_out)
}

/// What a comment says in my copy, and with the other one unless I decide otherwise, if everything
/// of its coder is left out up to `all`. The outer `None` is for a copy without the comment.
pub(super) fn said_in_comment(
    coder: &CoderId,
    id: &CommentId,
    all: u64,
    basis: &Basis,
) -> [Option<Option<String>>; 2] {
    let of = |docs: &Docs| {
        let mut comments = docs.get(coder)?.comments();
        comments
            .find(|(other, _)| *other == id)
            .map(|(_, c)| c.clone())
    };
    let (before, Some(now)) = (of(&basis.copies.mine), of(&basis.copies.joined)) else {
        return [None, None];
    };
    let ruling = ruling_on(coder, id, &now, basis);
    let was = before.map(|before| text_of(&before, ruling.mine.max(all)));
    [was, Some(text_of(&now, ruling.natural.max(all)))]
}

fn comment(
    (coder, id, on): &(CoderId, CommentId, CommentedOn),
    all: u64,
    basis: &Basis,
    choices: &Choices,
    out: &mut Outcome,
) {
    let of = |docs: &Docs| -> Option<Reg<Comment>> {
        let doc = docs.get(coder)?;
        let there = match on {
            CommentedOn::Unit { unit } => &doc.units.get(unit)?.comments,
            CommentedOn::Node { node } => doc.code_comments.get(node)?,
        };
        there.get(id).cloned()
    };
    let (before, Some(now)) = (of(&basis.copies.mine), of(&basis.copies.joined)) else {
        return;
    };
    let effect = hides(&now);
    let ruling = ruling_on(coder, id, &now, basis);
    let was = (before.as_ref()).and_then(|before| text_of(before, ruling.mine.max(all)));
    let is = text_of(&now, ruling.natural.max(all));
    let mut wanted = ruling.natural;
    if was != is {
        let since = before.as_ref().map_or(0, |c| c.t);
        let changed = since != now.t;
        let theirs = Decision {
            t: now.t,
            by: coder.clone(),
        };
        let was_out = was.is_none() && before.is_some_and(|c| !c.v.deleted);
        let is_out = is.is_none() && !now.v.deleted;
        // Nobody leaves out what they wrote themselves on another computer.
        let own = changed && basis.me.as_ref() == Some(coder);
        let about = About::Comment {
            coder: coder.clone(),
            comment: id.clone(),
        };
        let new = New {
            preset: if now.v.deleted || own {
                Preset::Shown
            } else {
                Preset::Take
            },
            ..ruling.change(about, theirs, since, changed, [was_out, is_out])
        };
        let fate = out.settle(choices, new);
        // Those on a deleted code can be read, too: they can say why it was deleted.
        let there = match on {
            CommentedOn::Unit { unit } => !out.absent.contains(unit),
            CommentedOn::Node { node } => basis.books().any(|book| {
                let state = out.state(basis, book);
                state.is_some_and(|s| s.node(node).is_some()) && !out.deleted_books.contains(book)
            }),
        };
        out.moot_if(!there);
        if fate.keeps_out() && there {
            wanted = if is.is_none() { 0 } else { now.t };
        }
    }
    if !now.v.deleted && effect(ruling.joined) != effect(wanted) {
        let comments = &mut out.mine.left_out_mut(coder).comments;
        comments.insert(id.clone(), choices.at.reg(wanted));
    }
}

/// Which codebook I code with.
pub(super) fn uses(basis: &Basis, choices: &Choices, out: &mut Outcome) {
    let Some(me) = &basis.me else { return };
    let of = |docs: &Docs| docs.get(me).and_then(|d| d.uses.clone());
    let (mine, theirs) = (of(&basis.copies.mine), of(&basis.copies.theirs));
    let book = |reg: Option<&Reg<CodebookId>>| reg.map(|r| r.v.clone()).unwrap_or_default();
    let relation = (basis.copies).relation(me, mine.as_ref(), theirs.as_ref(), book);
    let mut wanted = book(mine.as_ref());
    if relation.is_news() {
        let by = theirs.as_ref().map(|r| Decision {
            t: r.t,
            by: me.clone(),
        });
        let both = relation == Relation::Both;
        let new = New::of(About::Uses {}, by, mine.as_ref().map_or(0, |r| r.t))
            .asking(both.then_some(Why::BothChanged {}));
        // I can go on with one that is deleted there, too: somebody else did that.
        let there = book(theirs.as_ref());
        let state = basis.there.get(&there);
        let info = state.and_then(|state| state.books.get(&there));
        let deleted_there = info.is_some_and(|info| info.deleted());
        let gone = out.deleted_books.contains(&there) && !deleted_there;
        let taken = out.settle(choices, new).taken();
        out.moot_if(gone);
        if taken && !gone {
            wanted = there;
        }
    }
    if book(of(&basis.copies.joined).as_ref()) != wanted {
        out.mine.uses = Some(choices.at.reg(wanted));
    }
}

impl Outcome {
    /// Up to which stamp everything a coder did is left out in the end.
    pub fn left_out_until(&self, coder: &CoderId) -> u64 {
        self.whole.get(coder).copied().unwrap_or(0)
    }
}
