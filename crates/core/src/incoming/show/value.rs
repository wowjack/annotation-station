//! What each copy says of what a change is about.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::Serialize;

use super::Chip;
use crate::codebooks::Part;
use crate::format::coder::{CoderDoc, UnitRegs};
use crate::ids::{BatchId, CodeId, CodebookId, CoderId, GroupId, NodeId, UnitId};
use crate::incoming::Incoming;
use crate::incoming::books::Differing;
use crate::incoming::decisions::{About, BookPart};
use crate::incoming::reading::{Reading, Values};
use crate::incoming::registers::{Docs, Two};
use crate::incoming::settings::PartOf;
use crate::incoming::work::{Seen, Sides};
use crate::merge::winner::Win;
use crate::merge::{Effective, default_name};
use crate::model::Color;
use crate::setup::Setup;
use crate::view::Filter;
use crate::view::engine::describe;

/// What one copy says of something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "value", rename_all = "snake_case")]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, rename = "MergeValue")
)]
pub enum Value {
    /// A name or a description.
    Text {
        text: String,
    },
    /// Whether it is deleted, locked or so.
    On {
        on: bool,
    },
    Color {
        color: Option<Color>,
    },
    /// The names of the groups it is in, from the top down.
    Place {
        groups: Vec<String>,
    },
    /// What it is merged into.
    Node {
        node: Option<Chip>,
    },
    /// The order of codes and groups.
    Nodes {
        nodes: Vec<Chip>,
    },
    /// Somebody's codes and flag on a unit, or what was agreed on.
    Codes {
        /// `None` if the unit is not coded, or nothing is agreed on.
        codes: Option<Vec<Chip>>,
        flag: bool,
        /// The codebook they are from, if it is not the one I code with.
        codebook: Option<String>,
    },
    /// `None` if there is no such comment.
    Comment {
        text: Option<String>,
    },
    /// The values of a unit by field; `None` if it does not count.
    Unit {
        fields: Option<BTreeMap<String, String>>,
    },
    Setup {
        setup: Setup,
        /// The filters it starts with, in words.
        filters: Vec<String>,
    },
    NewNode {
        description: String,
        color: Option<Color>,
        groups: Vec<String>,
    },
    NewCodebook {
        codes: usize,
        /// The codebooks it was made from.
        from: Vec<String>,
        locked: bool,
    },
    Coder {
        /// Whether anything they did counts.
        counts: bool,
        codings: usize,
        comments: usize,
    },
    Import {
        units: usize,
        /// How many of them my copy does not have.
        new: usize,
        counts: bool,
    },
    /// There is something, but it is withheld from me until I have coded the unit.
    Withheld {},
}

/// What both copies said last, if it is known; what mine says, and what the other one does.
pub(super) type Said = [Option<Value>; 3];

const NOTHING: Said = [None, None, None];

impl Value {
    /// That there is something, but not what.
    pub(super) fn withheld(self) -> Self {
        match self {
            Self::Comment { text: None }
            | Self::Codes {
                codes: None,
                flag: false,
                ..
            } => self,
            _ => Self::Withheld {},
        }
    }
}

fn text(text: &str) -> Value {
    Value::Text { text: text.into() }
}

fn on(on: Option<&bool>) -> Value {
    Value::On {
        on: on.is_some_and(|on| *on),
    }
}

impl Incoming {
    pub(super) fn said(&self, about: &About) -> Said {
        let copies = &self.basis.copies;
        match about {
            About::Setup { part } => {
                let two = Two::of(copies, |d| d.setup.as_ref());
                let of = |win: &Option<Win<Setup>>| {
                    let setup = win.as_ref().map_or(&self.basis.setup, |w| w.v);
                    setup.clone()
                };
                let (before, mine, theirs) = (of(&two.before), of(&two.mine), of(&two.theirs));
                let changed = PartOf(&before, *part) != PartOf(&mine, *part);
                [changed.then_some(before), Some(mine), Some(theirs)].map(|setup| {
                    let setup = setup?;
                    let filters = setup.filters.iter().map(|f| self.in_words(f)).collect();
                    Some(Value::Setup { setup, filters })
                })
            }
            About::Independent {} => each(&Two::of(copies, |d| d.independent.as_ref()), on),
            About::Uses {} => {
                let of = |docs: &Docs| {
                    let doc = self.basis.me.as_ref().and_then(|me| docs.get(me));
                    let book = doc.map(CoderDoc::uses).unwrap_or_default();
                    Some(text(&self.book_name(&book)))
                };
                [None, of(&copies.mine), of(&copies.theirs)]
            }
            About::Coder { coder } => self.said_of_coder(coder),
            About::CoderName { coder } => {
                let name = |docs: &Docs| docs.get(coder).map(|d| text(&d.name.v));
                [None, name(&copies.mine), name(&copies.joined)]
            }
            About::Batch { batch } => self.said_of_import(batch),
            About::Unit { unit } => self.said_of_unit(unit),
            About::NewCodebook { codebook } => {
                let state = self.basis.there.get(codebook);
                let info = state.and_then(Effective::book);
                let value = info.zip(state).map(|(info, state)| Value::NewCodebook {
                    codes: state.displayed().iter().filter_map(NodeId::as_code).count(),
                    from: info.from.iter().map(|id| self.book_name(id)).collect(),
                    locked: info.locked(),
                });
                [None, None, value]
            }
            About::Codebook { codebook, part } => match part {
                BookPart::Name => {
                    let two = Two::of(copies, |d| d.codebooks.get(codebook)?.name.as_ref());
                    let default = default_name(codebook);
                    each(&two, |name| text(name.map_or(default, String::as_str)))
                }
                BookPart::Locked => {
                    let two = Two::of(copies, |d| d.codebooks.get(codebook)?.locked.as_ref());
                    each(&two, on)
                }
                BookPart::Deleted => {
                    let two = Two::of(copies, |d| d.codebooks.get(codebook)?.deleted.as_ref());
                    each(&two, on)
                }
            },
            About::NewNode { codebook, node } => {
                let state = self.basis.there.get(codebook);
                let value = state.and_then(|state| {
                    let node = state.node(node)?;
                    Some(Value::NewNode {
                        description: node.description.clone(),
                        color: node.color.clone(),
                        groups: groups(state, &node.id),
                    })
                });
                [None, None, value]
            }
            About::Node {
                codebook,
                node,
                part,
            } => self.said_of_node(codebook, node, *part),
            About::Order { codebook, group } => {
                let order = |state: Option<&Effective>| {
                    let nodes = state?.children(group.as_ref()).iter();
                    let nodes = nodes.map(|id| self.chip(codebook, id)).collect();
                    Some(Value::Nodes { nodes })
                };
                let (here, there) = (&self.basis.here, &self.basis.there);
                [None, order(here.get(codebook)), order(there.get(codebook))]
            }
            About::Coding { coder, unit } => {
                let until = self.outcome.left_out_until(coder);
                let Sides { mine, theirs, .. } = Sides::of(coder, unit, until, &self.basis);
                let of = |seen| Some(self.codes_of(&seen));
                [None, of(mine), of(theirs)]
            }
            About::Consensus { codebook, unit } => {
                let two = Two::of(copies, |d| d.codebooks.get(codebook)?.consensus.get(unit));
                each(&two, |coding| {
                    let codes = coding.cloned().flatten();
                    self.codes_of(&Seen {
                        codes: codes.map(|codes| (codebook.clone(), codes)),
                        flag: false,
                    })
                })
            }
            About::Comment { coder, comment } => {
                let of = |docs: &Docs| {
                    let mut all = docs.get(coder)?.comments();
                    let (_, found) = all.find(|(id, _)| *id == comment)?;
                    Some(Value::Comment {
                        text: (!found.v.deleted).then(|| found.v.text.clone()),
                    })
                };
                [None, of(&copies.mine), of(&copies.joined)]
            }
        }
    }

    /// What a filter lets through, with codes and coders called as they come out.
    fn in_words(&self, filter: &Filter) -> String {
        let states = self.states(&self.my_codebook).into_iter().flatten();
        let mut states = states.filter(|state| match filter {
            Filter::HasCode { code, .. } => state.node(code).is_some(),
            _ => true,
        });
        let state = states.next().map_or_else(Default::default, Cow::Borrowed);
        describe(filter, &state, Some(&self.me))
    }

    fn said_of_unit(&self, unit: &UnitId) -> Said {
        let versions = self.outcome.versions.get(unit).cloned();
        let of = |batch: Option<BatchId>| {
            let data = &self.basis.data;
            let values = data.values(data.batch(&batch?)?, unit).into_iter();
            let fields = data.all().fields().iter().cloned();
            Some(fields.zip(values.map(str::to_owned)).collect())
        };
        versions.map_or(NOTHING, |versions| {
            versions.map(|batch| Some(Value::Unit { fields: of(batch) }))
        })
    }

    fn said_of_node(&self, book: &CodebookId, id: &NodeId, part: Part) -> Said {
        let locked = self.outcome.locked_books.contains(book);
        let mut books = self.basis.books.iter();
        let Some(reading) = books.find_map(|b| b.reading(book, locked)) else {
            return NOTHING;
        };
        let name = |group: &GroupId| self.chip(book, &NodeId::Group(group.clone())).name;
        let value = |values: Values, state: Option<&Effective>| match part {
            Part::Name => Value::Text { text: values.name },
            Part::Description => Value::Text {
                text: values.description,
            },
            Part::Color => Value::Color {
                color: values.color,
            },
            Part::Parent => Value::Place {
                groups: match state.filter(|state| state.is_live(id)) {
                    Some(state) => groups(state, id),
                    None => values.parent.iter().map(name).collect(),
                },
            },
            Part::MergedInto => Value::Node {
                node: values.merged_into.map(|into| self.chip(book, &into)),
            },
            Part::Deleted => Value::On { on: values.deleted },
        };
        let (here, there) = (&reading.here, &reading.there);
        [
            Some(value(reading.before(id), None)),
            Some(value(Values::of(here, id), Some(here))),
            Some(value(Values::of(there, id), Some(there))),
        ]
    }

    fn said_of_coder(&self, coder: &CoderId) -> Said {
        let copies = &self.basis.copies;
        let two = Two::of(copies, |d| d.left_out.get(coder)?.all.as_ref());
        let of = |docs: &Docs, all: &Option<Win<u64>>| {
            let doc = docs.get(coder)?;
            let until = all.as_ref().map_or(0, |w| *w.v);
            let comments = doc.comments().filter(|(_, c)| !c.v.deleted);
            let comments: Vec<u64> = comments.map(|(_, c)| c.t).collect();
            let coded = |regs: &&UnitRegs| regs.codes.as_ref().is_some_and(|c| c.v.is_some());
            let mut said = doc.units.values().flat_map(UnitRegs::sayings);
            let counts = said.any(|t| t > until) || comments.iter().any(|t| *t > until);
            Some(Value::Coder {
                counts: counts || until == 0,
                codings: doc.units.values().filter(coded).count(),
                comments: comments.len(),
            })
        };
        let theirs = of(&copies.joined, &two.theirs);
        [None, of(&copies.mine, &two.mine), theirs]
    }

    fn said_of_import(&self, id: &BatchId) -> Said {
        let basis = &self.basis;
        let Some(batch) = basis.data.batch(id) else {
            return NOTHING;
        };
        let known = |id: &BatchId| basis.batches_here.contains(id);
        let is_here = |unit: &UnitId| {
            let mut batches = basis.data.batches().iter().filter(|b| known(&b.id));
            batches.any(|b| b.dataset.unit(unit).is_some())
        };
        let units = batch.dataset.units().iter();
        let new = units.filter(|u| !is_here(&u.id)).count();
        let two = Two::of(&basis.copies, |d| d.batches.get(id));
        let of = |win: &Option<Win<bool>>| Value::Import {
            units: batch.dataset.len(),
            new,
            counts: win.as_ref().is_none_or(|w| *w.v),
        };
        let mine = known(id).then(|| of(&two.mine));
        [None, mine, Some(of(&two.theirs))]
    }

    fn codes_of(&self, seen: &Seen) -> Value {
        let (book, codes) = match &seen.codes {
            Some((book, set)) => (Some(book), Some(self.codes(book, set.0.iter()))),
            None => (None, None),
        };
        let other = book.filter(|book| *book != &self.my_codebook);
        Value::Codes {
            codes,
            flag: seen.flag,
            codebook: other.map(|book| self.book_name(book)),
        }
    }

    /// Codes as what they count for in the end, and those that are left out too, in the order of
    /// the codebook.
    pub(super) fn codes<'a>(
        &self,
        book: &CodebookId,
        codes: impl Iterator<Item = &'a CodeId>,
    ) -> Vec<Chip> {
        let state = self.outcome.state(&self.basis, book);
        let counts_as = |code: &CodeId| {
            let counts = state.and_then(|state| state.resolve(code));
            NodeId::Code(counts.unwrap_or(code).clone())
        };
        let mut ids: Vec<NodeId> = codes.map(counts_as).collect();
        let tree = self.trees.get(book);
        ids.sort_by_cached_key(|id| (tree.map(|tree| tree.place(id)), id.clone()));
        ids.dedup();
        ids.iter().map(|id| self.chip(book, id)).collect()
    }
}

impl Differing {
    /// How a codebook reads if it is `locked` in the end.
    fn reading(&self, of: &CodebookId, is_locked: bool) -> Option<&Reading> {
        match self {
            Self::Known {
                book,
                locked,
                unlocked,
            } if book == of => (if is_locked { locked } else { unlocked }).as_deref(),
            _ => None,
        }
    }
}

fn each<'a, T>(two: &Two<'a, T>, value: impl Fn(Option<&'a T>) -> Value) -> Said {
    [&two.before, &two.mine, &two.theirs].map(|win| Some(value(win.as_ref().map(|w| w.v))))
}

/// The names of the groups that a node shows in, from the top down.
pub(super) fn groups(state: &Effective, id: &NodeId) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = state.node(id).and_then(|n| n.displayed_parent.clone());
    // The links have no cycles, so there are never more steps than nodes.
    for _ in 0..state.nodes.len() {
        let Some(group) = at.and_then(|group| state.node(&NodeId::Group(group))) else {
            break;
        };
        out.push(group.name.clone());
        at = group.displayed_parent.clone();
    }
    out.reverse();
    out
}
