//! One thing that is new, with what one needs to know to decide about it.

use std::collections::BTreeMap;

use serde::Serialize;

use super::value::groups;
use super::{Chip, MergeItem, Row, UnitLabel};
use crate::comments::{CommentInfo, Comments, Entry};
use crate::format::coder::Part;
use crate::format::coder::{CoderDoc, Comment, CommentedOn};
use crate::ids::{CodebookId, CoderId, CommentId, NodeId, UnitId};
use crate::incoming::Incoming;
use crate::incoming::decisions::{About, Change, Fate};
use crate::incoming::reading::has;
use crate::incoming::registers::Two;
use crate::incoming::same::Alike;
use crate::incoming::work::{Sides, is_left_out};
use crate::merge::{Node, coding_codebook, left_out};
use crate::model::Reg;

/// How many units of an import, and how many codes, are shown at most.
const SAMPLE: usize = 20;
const MAX_NODES: usize = 500;

/// Everything about one thing that is new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeDetail {
    pub item: MergeItem,
    /// The values of the unit it is about, by field.
    pub fields: Option<BTreeMap<String, String>>,
    /// Everybody's codes on the unit as they come out, and what is agreed on.
    pub codings: Vec<UnitCodes>,
    pub consensus: Option<Vec<Chip>>,
    /// The comments on the unit, code or group as they come out.
    pub comments: Vec<CommentInfo>,
    /// What others said about the unit is withheld from me, so it is not among these.
    pub withheld: bool,
    /// The comment that a comment replies to.
    pub reply_to: Option<Quote>,
    /// Who has the code on how many units.
    pub uses: Vec<CodeUse>,
    /// What is deleted or restored with it, or what is in a new codebook, up to 500 of them.
    pub nodes: Vec<TreeChip>,
    /// What a new code or group can be the same as, the likely ones first.
    pub candidates: Vec<Candidate>,
    /// Some of the units of an import.
    pub units: Vec<UnitLabel>,
    /// What a note would be on, and what I noted there.
    pub on: Option<CommentedOn>,
    pub note: String,
}

/// Somebody's codes on a unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct UnitCodes {
    pub coder: CoderId,
    pub codes: Option<Vec<Chip>>,
    pub flag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Quote {
    pub by: CoderId,
    pub text: String,
}

/// On how many units a coder has a code, or one in a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodeUse {
    pub coder: CoderId,
    pub units: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct TreeChip {
    pub node: Chip,
    pub depth: usize,
}

/// One of my codes or groups that a new one can be the same as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Candidate {
    pub node: Chip,
    /// The names of the groups it is in, from the top down.
    pub place: Vec<String>,
    pub description: String,
    /// Why it is likely, if it is.
    pub alike: Option<Alike>,
}

impl Incoming {
    /// Everything about one thing that is new; `None` if nothing is.
    pub fn detail(&self, about: &About) -> Option<MergeDetail> {
        let about = about.whole();
        let all = self.changes().filter(|c| c.change.whole() == about);
        let changes: Vec<&Change> = all.collect();
        if changes.is_empty() {
            return None;
        }
        let row = Row {
            about,
            depth: 0,
            changes,
        };
        let on = self.commented_on(&row.about);
        let mut notes = self.decisions.notes.iter();
        let note = notes.find(|note| Some(&note.on) == on.as_ref());
        let mut out = MergeDetail {
            item: self.item(&row),
            fields: None,
            codings: Vec::new(),
            consensus: None,
            comments: Vec::new(),
            withheld: false,
            reply_to: None,
            uses: Vec::new(),
            nodes: Vec::new(),
            candidates: Vec::new(),
            units: Vec::new(),
            note: note.map(|n| n.text.clone()).unwrap_or_default(),
            on,
        };
        if let Some(on) = &out.on {
            if let CommentedOn::Unit { unit } = on {
                out.withheld = self.withholds(unit);
                out.fields = self.fields(unit);
                out.codings = self.codings(unit);
                out.consensus = self.agreed(unit);
            }
            out.comments = self.comments(&row.about, on);
        }
        match &row.about {
            About::NewNode { codebook, node } => {
                out.uses = self.uses(codebook, node);
                out.nodes = self.along(&row.changes, codebook, node);
                if row.changes.iter().any(|c| c.change == row.about) {
                    out.candidates = self.candidates(codebook, node);
                }
            }
            About::NewCodebook { codebook } => {
                if row.changes.iter().any(|c| c.change == row.about) {
                    out.nodes = self.content(codebook);
                }
            }
            About::Batch { batch } => {
                let batch = self.basis.data.batch(batch);
                let units = batch.into_iter().flat_map(|b| b.dataset.units());
                out.units = units.take(SAMPLE).map(|u| self.label(&u.id)).collect();
            }
            About::Comment { coder, comment } => out.reply_to = self.reply_to(coder, comment),
            _ => {}
        }
        Some(out)
    }

    fn fields(&self, unit: &UnitId) -> Option<BTreeMap<String, String>> {
        let values = self.unit_values(unit)?.into_iter().map(str::to_owned);
        let fields = self.basis.data.all().fields().iter().cloned();
        Some(fields.zip(values).collect())
    }

    /// Whose work on a unit is shown.
    fn shown(&self, unit: &UnitId) -> impl Iterator<Item = (&CoderId, &CoderDoc)> {
        let withheld = self.withholds(unit);
        let docs = self.basis.copies.joined.iter();
        docs.filter(move |(coder, _)| !withheld || *coder == &self.me)
    }

    fn codings(&self, unit: &UnitId) -> Vec<UnitCodes> {
        let mut out = Vec::new();
        for (coder, _) in self.shown(unit) {
            let about = About::Coding {
                coder: coder.clone(),
                unit: unit.clone(),
            };
            let until = self.outcome.left_out_until(coder);
            let sides = Sides::of(coder, unit, until, &self.basis);
            let stays_out = self.fate(&about).is_some_and(Fate::keeps_out);
            let seen = if stays_out {
                sides.without
            } else {
                sides.theirs
            };
            let codes = seen.codes.as_ref();
            let codes = codes.map(|(book, set)| self.codes(book, set.0.iter()));
            if codes.is_some() || seen.flag {
                out.push(UnitCodes {
                    coder: coder.clone(),
                    codes,
                    flag: seen.flag,
                });
            }
        }
        out
    }

    /// What is agreed on for a unit, with the codebook I code with.
    fn agreed(&self, unit: &UnitId) -> Option<Vec<Chip>> {
        let book = &self.my_codebook;
        if self.withholds(unit) {
            return None;
        }
        let about = About::Consensus {
            codebook: book.clone(),
            unit: unit.clone(),
        };
        let two = Two::of(&self.basis.copies, |d| {
            d.codebooks.get(book)?.consensus.get(unit)
        });
        let taken = self.fate(&about).is_some_and(Fate::taken);
        let win = if taken { two.theirs } else { two.mine };
        let codes = win?.v.as_ref()?;
        Some(self.codes(book, codes.0.iter()))
    }

    /// The comments on a unit, or on a code or group and what comes out as merged into it.
    fn comments(&self, about: &About, on: &CommentedOn) -> Vec<CommentInfo> {
        let comments: Comments = match on {
            CommentedOn::Unit { unit } => {
                let there = self.shown(unit).filter_map(|(coder, doc)| {
                    let comments = &doc.units.get(unit)?.comments;
                    Some((coder, None, comments))
                });
                there
                    .flat_map(|there| self.as_they_come_out(there))
                    .collect()
            }
            CommentedOn::Node { node } => {
                let book = self.book_about(about, node);
                let state = book.and_then(|book| self.outcome.state(&self.basis, book));
                let into = |other| state.is_some_and(|s| s.merge_chain(other).any(|id| id == node));
                let named = |id| state.and_then(|s| s.node(id));
                let docs = self.basis.copies.joined.iter();
                let there = docs.flat_map(|(coder, doc)| {
                    let there = doc.code_comments.iter();
                    let there = there.filter(|(id, _)| *id == node || into(id));
                    there.map(move |(id, comments)| {
                        let other = (id != node).then(|| named(id)).flatten();
                        (coder, other, comments)
                    })
                });
                there
                    .flat_map(|there| self.as_they_come_out(there))
                    .collect()
            }
        };
        comments.list()
    }

    fn as_they_come_out<'a>(
        &'a self,
        (coder, node, comments): (
            &'a CoderId,
            Option<&'a Node>,
            &'a BTreeMap<CommentId, Reg<Comment>>,
        ),
    ) -> impl Iterator<Item = (&'a CommentId, Entry<'a>)> {
        comments.iter().map(move |(id, comment)| {
            let entry = Entry {
                coder,
                comment,
                node,
                left_out: self.comes_out_left_out(coder, id, comment),
            };
            (id, entry)
        })
    }

    fn reply_to(&self, coder: &CoderId, comment: &CommentId) -> Option<Quote> {
        let docs = &self.basis.copies.joined;
        let (_, reply) = docs.get(coder)?.comment(comment)?;
        let to = reply.v.reply_to.as_ref()?;
        let mut all = docs.iter();
        let (by, (on, answered)) = all.find_map(|(by, doc)| Some((by, doc.comment(to)?)))?;
        let withheld = matches!(&on, CommentedOn::Unit { unit } if self.withholds(unit));
        let shows = (by == &self.me || !withheld)
            && !answered.v.deleted
            && !self.comes_out_left_out(by, to, answered);
        shows.then(|| Quote {
            by: by.clone(),
            text: answered.v.text.clone(),
        })
    }

    fn comes_out_left_out(&self, by: &CoderId, id: &CommentId, comment: &Reg<Comment>) -> bool {
        let about = About::Comment {
            coder: by.clone(),
            comment: id.clone(),
        };
        let all = self.outcome.left_out_until(by);
        is_left_out(by, id, comment, all, self.fate(&about), &self.basis)
    }

    /// In both copies together, as far as it counts there.
    fn uses(&self, book: &CodebookId, id: &NodeId) -> Vec<CodeUse> {
        let copies = [self.basis.here.get(book), self.basis.there.get(book)];
        let mut copies = copies.into_iter().flatten();
        let Some(state) = copies.find(|state| state.is_live(id)) else {
            return Vec::new();
        };
        let docs: Vec<&CoderDoc> = self.basis.copies.joined.values().collect();
        let uses = self.basis.copies.joined.iter().filter_map(|(coder, doc)| {
            let left_out = left_out(&docs, coder);
            let codings = doc.units.iter().filter(|(unit, regs)| {
                &coding_codebook(regs) == book && !self.outcome.absent.contains(*unit)
            });
            let codings = codings.filter_map(|(unit, regs)| {
                let codes = regs.codes.as_ref()?;
                let counts = left_out.on_unit(unit, codes.t).is_none();
                counts.then(|| state.coding(&codes.v)).flatten()
            });
            let codings: Vec<_> = codings.collect();
            Some(CodeUse {
                coder: coder.clone(),
                units: state.tally(codings.iter()).remove(id)?,
            })
        });
        uses.collect()
    }

    /// What was deleted or restored together with a node, if it was.
    fn along(&self, changes: &[&Change], book: &CodebookId, id: &NodeId) -> Vec<TreeChip> {
        let is_deletion = |change: &&Change| {
            let part = Part::Deleted;
            matches!(&change.change, About::Node { part: p, .. } if *p == part)
        };
        if !changes.iter().any(is_deletion) {
            return Vec::new();
        }
        let copies = [self.basis.there.get(book), self.basis.here.get(book)];
        let gone = |id: &NodeId| {
            copies.map(|state| {
                state
                    .and_then(|state| state.node(id))
                    .is_some_and(|n| n.deleted)
            })
        };
        let mut trash = copies.into_iter().flatten().flat_map(|state| &state.trash);
        let together = trash.find(|d| d.nodes.contains(id)).map(|d| &d.nodes);
        let others = together.into_iter().flatten().filter(|other| {
            let [there, here] = gone(other);
            *other != id && there != here
        });
        let others = others.take(MAX_NODES).map(|id| TreeChip {
            node: self.chip(book, id),
            depth: 0,
        });
        others.collect()
    }

    /// What is in a codebook that my copy does not have.
    fn content(&self, book: &CodebookId) -> Vec<TreeChip> {
        let rows = self.trees.get(book).into_iter().flat_map(|t| &t.rows);
        let rows = rows.take(MAX_NODES).map(|(id, depth)| TreeChip {
            node: self.chip(book, id),
            depth: *depth,
        });
        rows.collect()
    }

    fn candidates(&self, book: &CodebookId, new: &NodeId) -> Vec<Candidate> {
        let Some(here) = self.basis.here.get(book) else {
            return Vec::new();
        };
        let likely = self.alike(book, new);
        let rank = |id: &NodeId| likely.iter().position(|l| &l.node == id);
        let mine = here.displayed().into_iter();
        let mine = mine.filter(|id| id.kind() == new.kind() && has(here, id));
        let mine = mine.filter_map(|id| Some((self.chip(book, &id), here.node(&id)?)));
        let mut mine: Vec<(Chip, &Node)> = mine.filter(|(chip, _)| !chip.gone).collect();
        mine.sort_by_cached_key(|(chip, _)| rank(&chip.id).unwrap_or(usize::MAX));
        let mine = mine.into_iter().map(|(chip, node)| Candidate {
            place: groups(here, &node.id),
            description: node.description.clone(),
            alike: (rank(&chip.id).and_then(|at| likely.get(at))).map(|l| l.alike.clone()),
            node: chip,
        });
        mine.collect()
    }
}
