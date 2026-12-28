//! What two copies of a project know of each other (FORMATS §5.14).

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::Serialize;

use crate::error::Result;
use crate::format::coder::{self, CoderDoc};
use crate::ids::CoderId;
use crate::merge::winner::{Offer, Win};
use crate::model::{CopyNumber, Reg};

pub(super) type Docs = BTreeMap<CoderId, CoderDoc>;

/// Up to which stamp a copy has what each coder did in each of their copies.
type Known = BTreeMap<CoderId, BTreeMap<CopyNumber, u64>>;

/// The documents of two copies.
#[derive(Debug, Clone)]
pub(super) struct Copies {
    pub mine: Rc<Docs>,
    pub theirs: Rc<Docs>,
    /// Both, joined per coder.
    pub joined: Rc<Docs>,
    known_here: Rc<Known>,
    known_there: Rc<Known>,
}

impl Copies {
    pub fn of(mine: Docs, theirs: Docs) -> Result<Self> {
        let mut joined = mine.clone();
        for (id, doc) in &theirs {
            let both = match mine.get(id) {
                Some(own) if own == doc => continue,
                Some(own) => coder::join(own, doc)?,
                None => doc.clone(),
            };
            joined.insert(id.clone(), both);
        }
        coder::check_comment_ids(&joined)?;
        let known = |docs: &Docs| -> Known {
            let docs = docs.iter();
            docs.map(|(id, doc)| (id.clone(), doc.known())).collect()
        };
        Ok(Self {
            known_here: Rc::new(known(&mine)),
            known_there: Rc::new(known(&theirs)),
            mine: Rc::new(mine),
            theirs: Rc::new(theirs),
            joined: Rc::new(joined),
        })
    }

    /// The same, seen from the other copy.
    pub fn swapped(&self) -> Self {
        Self {
            mine: Rc::clone(&self.theirs),
            theirs: Rc::clone(&self.mine),
            joined: Rc::clone(&self.joined),
            known_here: Rc::clone(&self.known_there),
            known_there: Rc::clone(&self.known_here),
        }
    }

    /// The same copies with only some of what is in their documents.
    pub fn with(&self, mine: Docs, theirs: Docs, joined: Docs) -> Self {
        Self {
            mine: Rc::new(mine),
            theirs: Rc::new(theirs),
            joined: Rc::new(joined),
            ..self.clone()
        }
    }

    /// Whether my copy knows what the other one has in a register of this coder.
    pub fn i_know<T: Serialize + PartialEq>(
        &self,
        coder: &CoderId,
        mine: Option<&Reg<T>>,
        theirs: Option<&Reg<T>>,
    ) -> bool {
        knows(&self.known_here, coder, mine, theirs)
    }

    /// Whether the other copy knows what mine has.
    pub fn they_know<T: Serialize + PartialEq>(
        &self,
        coder: &CoderId,
        mine: Option<&Reg<T>>,
        theirs: Option<&Reg<T>>,
    ) -> bool {
        knows(&self.known_there, coder, theirs, mine)
    }

    /// How the two versions of a register of mine relate in what `value` reads from it.
    pub fn relation<T: Serialize + PartialEq, V: PartialEq>(
        &self,
        me: &CoderId,
        mine: Option<&Reg<T>>,
        theirs: Option<&Reg<T>>,
        value: impl Fn(Option<&Reg<T>>) -> V,
    ) -> Relation {
        if value(mine) == value(theirs) {
            Relation::Same
        } else if self.i_know(me, mine, theirs) {
            Relation::Mine
        } else if self.they_know(me, mine, theirs) {
            Relation::Theirs
        } else {
            Relation::Both
        }
    }
}

/// Whether a copy that has `own` in a register knows an entry that the same coder wrote there: it
/// has the same one, or a later one and what they did where they wrote it. What was never written
/// is known to everybody.
fn knows<T: Serialize + PartialEq>(
    known: &Known,
    coder: &CoderId,
    own: Option<&Reg<T>>,
    entry: Option<&Reg<T>>,
) -> bool {
    let Some(entry) = entry else { return true };
    let Some(own) = own else { return false };
    let until = known.get(coder).and_then(|copies| copies.get(&entry.c));
    own == entry || (own.counts_over(entry) && until.is_some_and(|until| entry.t <= *until))
}

/// The register that counts in a copy.
pub(super) fn winner<'a, T>(
    docs: &'a Docs,
    reg: impl Fn(&'a CoderDoc) -> Option<&'a Reg<T>>,
) -> Option<Win<'a, T>> {
    let mut win = None;
    for doc in docs.values() {
        Offer::of(&doc.coder).to(&mut win, reg(doc));
    }
    win
}

/// How the other copy relates to mine in one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Relation {
    /// Both say the same.
    Same,
    /// Only my copy changed it: nothing is new.
    Mine,
    /// Only the other copy changed it.
    Theirs,
    /// Both changed it, and neither knew of the other's change.
    Both,
}

impl Relation {
    /// How two different values relate, given the one that both copies know.
    pub fn of<V: PartialEq>(
        (mine, theirs, before): (V, V, V),
        i_know_theirs: bool,
        they_know_mine: bool,
    ) -> Self {
        if mine == theirs {
            Self::Same
        } else if i_know_theirs {
            Self::Mine
        } else if they_know_mine || mine == before {
            Self::Theirs
        } else if theirs == before {
            Self::Mine
        } else {
            Self::Both
        }
    }

    /// Whether there is something in it that my copy does not have.
    pub fn is_news(self) -> bool {
        matches!(self, Self::Theirs | Self::Both)
    }
}

/// One shared register in both copies.
pub(super) struct Two<'a, T> {
    pub mine: Option<Win<'a, T>>,
    pub theirs: Option<Win<'a, T>>,
    pub joined: Option<Win<'a, T>>,
    /// The latest one that both copies know.
    pub before: Option<Win<'a, T>>,
    pub i_know_theirs: bool,
    pub they_know_mine: bool,
}

impl<'a, T: Serialize + PartialEq> Two<'a, T> {
    pub fn of(copies: &'a Copies, reg: impl Fn(&'a CoderDoc) -> Option<&'a Reg<T>>) -> Self {
        let (mine, theirs) = (&*copies.mine, &*copies.theirs);
        let of = |docs: &'a Docs, coder: &CoderId| docs.get(coder).and_then(&reg);
        let i_know = |coder| copies.i_know(coder, of(mine, coder), of(theirs, coder));
        let they_know = |coder| copies.they_know(coder, of(mine, coder), of(theirs, coder));
        let mut before = None;
        for coder in mine.keys() {
            let known = if i_know(coder) {
                of(theirs, coder)
            } else {
                of(mine, coder).filter(|_| they_know(coder))
            };
            Offer::of(coder).to(&mut before, known);
        }
        let (m, t) = (winner(mine, &reg), winner(theirs, &reg));
        Self {
            i_know_theirs: t.as_ref().is_none_or(|w| i_know(w.by)),
            they_know_mine: m.as_ref().is_none_or(|w| they_know(w.by)),
            joined: winner(&copies.joined, &reg),
            mine: m,
            theirs: t,
            before,
        }
    }

    /// How the two relate in what `value` reads from a register, or from there being none.
    pub fn relation<V: PartialEq>(&self, value: impl Fn(Option<&'a T>) -> V) -> Relation {
        let of = |win: &Option<Win<'a, T>>| value(win.as_ref().map(|w| w.v));
        Relation::of(
            (of(&self.mine), of(&self.theirs), of(&self.before)),
            self.i_know_theirs,
            self.they_know_mine,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ProjectId;
    use crate::model::Stamp;

    fn doc(coder: &str, name: (u64, &str), independent: Option<(u64, bool)>) -> CoderDoc {
        let mut doc = CoderDoc::new(
            ProjectId::parse("p_0000000001").unwrap(),
            CoderId::parse(coder).unwrap(),
            Reg::new(name.0, name.1.into()),
        );
        doc.independent = independent.map(|(t, v)| Reg::new(t, v));
        doc
    }

    fn docs(entries: &[(&str, Option<(u64, bool)>)]) -> Docs {
        let docs = entries.iter().map(|(c, r)| doc(c, (1, "x"), *r));
        docs.map(|d| (d.coder.clone(), d)).collect()
    }

    fn relation(mine: &Docs, theirs: &Docs) -> Relation {
        let copies = Copies::of(mine.clone(), theirs.clone()).unwrap();
        let two = Two::of(&copies, |d| d.independent.as_ref());
        two.relation(|v| v.copied().unwrap_or(false))
    }

    #[test]
    fn a_change_is_new_only_to_whoever_did_not_know_it() {
        let nobody = docs(&[("ann-0001", None), ("bob-0002", None)]);
        let bob = docs(&[("ann-0001", None), ("bob-0002", Some((5, true)))]);
        // Ann took Bob's change back, having seen it.
        let ann = docs(&[
            ("ann-0001", Some((7, false))),
            ("bob-0002", Some((5, true))),
        ]);
        assert_eq!(relation(&nobody, &nobody), Relation::Same);
        assert_eq!(relation(&nobody, &bob), Relation::Theirs);
        assert_eq!(relation(&bob, &nobody), Relation::Mine);
        assert_eq!(relation(&bob, &ann), Relation::Theirs);
        assert_eq!(relation(&ann, &bob), Relation::Mine);
        // Whoever only wrote again what it was before has not changed anything.
        let kept = docs(&[("ann-0001", Some((9, false))), ("bob-0002", None)]);
        assert_eq!(relation(&bob, &kept), Relation::Mine);
        assert_eq!(relation(&kept, &bob), Relation::Theirs);
    }

    #[test]
    fn two_changes_without_knowing_of_each_other_are_a_conflict() {
        let named = |t, name| {
            let mut docs = docs(&[("ann-0001", None), ("bob-0002", None)]);
            let coder = CoderId::parse(if t == 5 { "ann-0001" } else { "bob-0002" }).unwrap();
            docs.get_mut(&coder).unwrap().name = Reg::new(t, String::from(name));
            docs
        };
        let copies = Copies::of(named(5, "A"), named(9, "B")).unwrap();
        let two = Two::of(&copies, |d| Some(&d.name));
        assert_eq!(two.before.as_ref().map(|w| w.v.as_str()), Some("x"));
        assert_eq!(two.joined.as_ref().map(|w| w.v.as_str()), Some("B"));
        assert_eq!(two.relation(|v| v.cloned()), Relation::Both);
    }

    #[test]
    fn two_copies_of_one_person_know_what_was_done_in_them() {
        let me = CoderId::parse("ann-0001").unwrap();
        let laptop = CopyNumber::try_from(100_000_001).unwrap();
        let as_docs = |doc: &CoderDoc| Docs::from([(me.clone(), doc.clone())]);
        let relation = |mine: &CoderDoc, theirs: &CoderDoc| {
            let copies = Copies::of(as_docs(mine), as_docs(theirs)).unwrap();
            let [a, b] = [mine, theirs].map(|d| Some(&d.name));
            let own = copies.relation(&me, a, b, |r| r.map(|r| r.v.clone()));
            let shared = Two::of(&copies, |d| Some(&d.name)).relation(|v| v.cloned());
            assert_eq!(own, shared);
            own
        };
        let name = |doc: &CoderDoc, t, copy, name: &str| {
            let mut doc = doc.clone();
            let at = Stamp { t, copy };
            doc.goes_on(at);
            doc.name = at.reg(name.to_owned());
            doc
        };
        // The last thing done at the desk before the laptop got a copy was the name.
        let desk = doc("ann-0001", (5, "Ann"), None);
        let there = name(&desk, 9, laptop, "Anna");
        assert_eq!(relation(&desk, &there), Relation::Theirs);
        assert_eq!(relation(&there, &desk), Relation::Mine);

        // Then both went on.
        let desk = name(&desk, 7, CopyNumber::FIRST, "Annie");
        assert_eq!(relation(&desk, &there), Relation::Both);
        assert_eq!(relation(&there, &desk), Relation::Both);

        // Until the desk took in what was done on the laptop, which does not know that.
        let both = coder::join(&desk, &there).unwrap();
        assert_eq!(both, coder::join(&there, &desk).unwrap());
        let desk = name(&both, 12, CopyNumber::FIRST, "Annie");
        assert_eq!(relation(&desk, &there), Relation::Mine);
        let there = name(&there, 13, laptop, "Ann-Marie");
        assert_eq!(relation(&desk, &there), Relation::Both);
    }
}
