//! What there is to see of a merge (SPEC §3.9): how much is new of what, the changes as they are
//! listed, and one of them in full.

mod detail;
mod tree;
mod value;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use detail::{Candidate, CodeUse, MergeDetail, Quote, TreeChip, UnitCodes};
pub(super) use tree::Tree;
pub use value::Value;

use super::Incoming;
use super::decisions::{About, Change, Fate, Section, Why};
use super::reading::has;
use super::same::{Likely, find};
use super::work::Sides;
use crate::format::batch::Batch;
use crate::format::coder::CommentedOn;
use crate::ids::{CodebookId, CoderId, NodeId, UnitId};
use crate::merge::{Effective, UNKNOWN_CODE, UNKNOWN_CODEBOOK, default_name};
use crate::model::Color;
use crate::session::CLOCK_AHEAD_MS;

/// How many things are listed at a time.
pub const PER_PAGE: usize = 50;
/// How much of a text stands for a unit in a list.
const LABEL: usize = 160;

/// How many changes there are, and what becomes of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Counted {
    pub changes: usize,
    /// Those that have to be decided, and how many of these are not.
    pub ask: usize,
    pub open: usize,
    pub left_out: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SectionCount {
    pub section: Section,
    pub counted: Counted,
}

/// Somebody in either copy, and how many of the changes are theirs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeCoder {
    pub id: CoderId,
    pub name: String,
    pub changes: usize,
}

/// How much there is to look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeOverview {
    /// Who made the file and when, if it says so.
    pub by: Option<CoderId>,
    pub exported: Option<u64>,
    pub all: Counted,
    /// Those of which there are any.
    pub sections: Vec<SectionCount>,
    /// Codings of units that I coded otherwise.
    pub unlike_mine: usize,
    pub coders: Vec<MergeCoder>,
    /// How many changes of my copy the file does not know of.
    pub unseen: usize,
    /// Coders whose clock was far ahead, unless mine is by now.
    pub ahead: Vec<CoderId>,
}

/// Which of the changes are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Listing {
    Everything,
    /// Those that have to be decided, also once they are.
    ToDecide,
    LeftOut,
    UnlikeMine,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeFilter {
    pub show: Listing,
    pub section: Option<Section>,
    pub by: Option<CoderId>,
}

/// A page of what is listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeList {
    pub total: usize,
    pub page: usize,
    pub pages: usize,
    pub items: Vec<MergeItem>,
}

/// Everything that is new about one thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct MergeItem {
    /// The same whatever changes about it: `new_node` for a code or group, `new_codebook` for a
    /// codebook, `coder` for a coder.
    pub about: About,
    /// The unit it is about, or the code or group with the names of the groups it is in, from the
    /// top down.
    pub unit: Option<UnitLabel>,
    pub node: Option<Chip>,
    pub place: Vec<String>,
    /// What a coder or codebook is called, or the files of an import.
    pub name: Option<String>,
    /// How deep it is in the tree of a codebook.
    pub depth: usize,
    /// None for a group that is only there because of what is in it.
    pub changes: Vec<ChangeView>,
    /// It is a coding of a unit that I coded otherwise.
    pub unlike_mine: bool,
    /// One of mine that a new code or group is likely to be the same as.
    pub like: Option<Chip>,
}

/// A code or group, called and colored as it comes out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Chip {
    pub id: NodeId,
    pub name: String,
    pub color: Option<Color>,
    /// It is deleted or left out in the end.
    pub gone: bool,
}

/// A unit in a few words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct UnitLabel {
    pub id: UnitId,
    /// Its values of the fields that units are grouped by.
    pub groups: Vec<String>,
    /// How the other fields shown begin, one after the other.
    pub text: String,
}

/// A change with what the copies say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ChangeView {
    #[serde(flatten)]
    pub change: Change,
    /// What both copies said last, if mine says something else.
    pub before: Option<Value>,
    pub mine: Option<Value>,
    pub theirs: Option<Value>,
    /// The codes and groups that `why` and `fate` name.
    pub nodes: Vec<Chip>,
}

/// Something that is listed.
struct Row<'a> {
    about: About,
    depth: usize,
    changes: Vec<&'a Change>,
}

impl About {
    /// What it is about as a whole, whatever changes about it.
    fn whole(&self) -> Self {
        let of_book = |codebook: &CodebookId, node: Option<NodeId>| match node {
            Some(node) => Self::NewNode {
                codebook: codebook.clone(),
                node,
            },
            None => Self::NewCodebook {
                codebook: codebook.clone(),
            },
        };
        match self {
            Self::CoderName { coder } => Self::Coder {
                coder: coder.clone(),
            },
            Self::Node { codebook, node, .. } => of_book(codebook, Some(node.clone())),
            Self::Order { codebook, group } => of_book(codebook, group.clone().map(NodeId::Group)),
            Self::Codebook { codebook, .. } => of_book(codebook, None),
            other => other.clone(),
        }
    }
}

impl Incoming {
    /// How much there is to look at. `now_ms` is to find clocks that were far ahead.
    pub fn overview(&self, now_ms: u64) -> MergeOverview {
        let mut all = Counted::default();
        let mut sections: BTreeMap<Section, Counted> = BTreeMap::new();
        let mut by: BTreeMap<&CoderId, usize> = BTreeMap::new();
        let mut unlike_mine = 0;
        for change in self.changes() {
            let section = sections.entry(change.change.section()).or_default();
            for counted in [&mut all, section] {
                counted.changes += 1;
                counted.ask += usize::from(change.ask);
                counted.open += usize::from(change.is_open());
                counted.left_out += usize::from(change.fate == Fate::Leave {});
            }
            if let Some(who) = &change.by {
                *by.entry(&who.by).or_default() += 1;
            }
            unlike_mine += usize::from(self.is_unlike_mine(&change.change));
        }
        let copies = &self.basis.copies;
        let coders = copies.joined.iter().map(|(id, doc)| MergeCoder {
            id: id.clone(),
            name: doc.name.v.clone(),
            changes: by.get(id).copied().unwrap_or(0),
        });
        let sections = sections.into_iter();
        let latest = now_ms.saturating_add(CLOCK_AHEAD_MS).max(self.my_clock);
        let ahead = copies.theirs.iter().filter(|(_, d)| d.max_stamp() > latest);
        MergeOverview {
            by: self.origin.as_ref().and_then(|o| o.by.clone()),
            exported: self.origin.as_ref().map(|o| o.exported),
            all,
            sections: sections
                .map(|(section, counted)| SectionCount { section, counted })
                .collect(),
            unlike_mine,
            coders: coders.collect(),
            unseen: self.unseen,
            ahead: ahead.map(|(id, _)| id.clone()).collect(),
        }
    }

    /// A page of the changes that `filter` lets through, or the last one there is.
    pub fn list(&self, filter: &MergeFilter, page: usize) -> MergeList {
        let rows = self.rows(filter);
        let pages = rows.len().div_ceil(PER_PAGE).max(1);
        let page = page.min(pages - 1);
        let shown = rows.iter().skip(page * PER_PAGE).take(PER_PAGE);
        MergeList {
            total: rows.len(),
            page,
            pages,
            items: shown.map(|row| self.item(row)).collect(),
        }
    }

    fn shows(&self, filter: &MergeFilter, change: &Change) -> bool {
        let by = change.by.as_ref().map(|d| &d.by);
        (filter.section).is_none_or(|section| section == change.change.section())
            && filter.by.as_ref().is_none_or(|who| by == Some(who))
            && match filter.show {
                Listing::Everything => true,
                Listing::ToDecide => change.ask,
                Listing::LeftOut => change.fate == Fate::Leave {},
                Listing::UnlikeMine => self.is_unlike_mine(&change.change),
            }
    }

    fn rows(&self, filter: &MergeFilter) -> Vec<Row<'_>> {
        let mut rows: Vec<Row> = Vec::new();
        let mut places: BTreeMap<About, usize> = BTreeMap::new();
        for change in self.changes().filter(|c| self.shows(filter, c)) {
            let about = change.change.whole();
            // Of anything else there is only one.
            if matches!(about.section(), Section::Codebooks | Section::Coders) {
                if let Some(row) = places.get(&about).and_then(|at| rows.get_mut(*at)) {
                    row.changes.push(change);
                    continue;
                }
                places.insert(about.clone(), rows.len());
            }
            rows.push(Row {
                about,
                depth: 0,
                changes: vec![change],
            });
        }
        rows.sort_by_cached_key(|row| (row.about.section(), self.place(&row.about)));
        if filter.show == Listing::Everything && filter.section == Some(Section::Codebooks) {
            rows = self.in_trees(rows);
        }
        rows
    }

    /// Where something is in its section: what is about my codebook first and in the order of its
    /// tree, codings coder by coder, and units as in the data.
    fn place(&self, about: &About) -> (bool, Option<CodebookId>, Option<CoderId>, usize) {
        let unit = |unit: &UnitId| {
            let place = self.basis.data.all().place(unit);
            place.map_or(usize::MAX, |place| place + 1)
        };
        let of_book = |book: &CodebookId, place| {
            let other = book != &self.my_codebook;
            (other, Some(book.clone()), None, place)
        };
        let node = |book: &CodebookId, node: &NodeId| {
            let place = self.trees.get(book).map(|tree| tree.place(node));
            of_book(book, place.unwrap_or(usize::MAX).saturating_add(1))
        };
        match about {
            About::NewCodebook { codebook } => of_book(codebook, 0),
            About::NewNode { codebook, node: id } => node(codebook, id),
            About::Coding { coder, unit: id } => (false, None, Some(coder.clone()), unit(id)),
            About::Consensus { codebook, unit: id } => of_book(codebook, unit(id)),
            About::Unit { unit: id } => (false, None, None, unit(id)),
            About::Comment { coder, comment } => {
                match self.basis.work.commented_on(coder, comment) {
                    Some(CommentedOn::Unit { unit: id }) => (false, None, None, unit(id)),
                    Some(CommentedOn::Node { node: id }) => match self.book_of(id) {
                        Some(book) => node(book, id),
                        None => (true, None, None, 0),
                    },
                    None => (true, None, None, 0),
                }
            }
            _ => (false, None, None, 0),
        }
    }

    /// The same rows, with the groups that things are in, and how deep they are.
    fn in_trees<'a>(&self, rows: Vec<Row<'a>>) -> Vec<Row<'a>> {
        let mut out = Vec::new();
        // The groups around the last one, from the top down, and it.
        let mut path: Vec<NodeId> = Vec::new();
        let mut last = None;
        for row in rows {
            let About::NewNode { codebook, node } = &row.about else {
                last = None;
                out.push(row);
                continue;
            };
            let groups = (self.trees.get(codebook)).map(|tree| tree.groups(node));
            let groups = groups.unwrap_or_default();
            if last.as_ref() != Some(codebook) {
                path.clear();
                last = Some(codebook.clone());
            }
            for (depth, id) in groups.iter().enumerate() {
                if path.get(depth) != Some(*id) {
                    path.truncate(depth);
                    path.push((*id).clone());
                    out.push(Row {
                        about: About::NewNode {
                            codebook: codebook.clone(),
                            node: (*id).clone(),
                        },
                        depth,
                        changes: Vec::new(),
                    });
                }
            }
            let depth = groups.len();
            path.truncate(depth);
            path.push(node.clone());
            out.push(Row { depth, ..row });
        }
        out
    }

    fn item(&self, row: &Row) -> MergeItem {
        let about = &row.about;
        let mut item = MergeItem {
            about: about.clone(),
            unit: None,
            node: None,
            place: Vec::new(),
            name: match about {
                About::Coder { coder } => {
                    let doc = self.basis.copies.joined.get(coder);
                    doc.map(|d| d.name.v.clone())
                }
                About::NewCodebook { codebook } => Some(self.book_name(codebook)),
                About::Batch { batch } => self.basis.data.batch(batch).map(files),
                _ => None,
            },
            depth: row.depth,
            changes: row.changes.iter().map(|c| self.view(c)).collect(),
            unlike_mine: self.is_unlike_mine(about),
            like: None,
        };
        match self.commented_on(about) {
            Some(CommentedOn::Unit { unit }) => item.unit = Some(self.label(&unit)),
            Some(CommentedOn::Node { node }) => {
                if let Some(book) = self.book_about(about, &node) {
                    item.place = self.place_of(book, &node);
                    item.node = Some(self.chip(book, &node));
                    let new = row.changes.iter().find(|c| &c.change == about);
                    let new = new.filter(|c| !matches!(c.fate, Fate::Same { .. }));
                    let like = new.and_then(|_| self.alike(book, &node).first());
                    item.like = like.map(|like| self.chip(book, &like.node));
                }
            }
            None => {}
        }
        item
    }

    fn view(&self, change: &Change) -> ChangeView {
        let mut said = self.said(&change.change);
        if self.is_withheld(change) {
            said = said.map(|value| value.map(Value::withheld));
        }
        let [before, mine, theirs] = said;
        let mut named: Vec<&NodeId> = match &change.why {
            Some(
                Why::ChangedSince { nodes, .. }
                | Why::SameName { nodes }
                | Why::CannotBothHold { nodes },
            ) => nodes.iter().collect(),
            Some(Why::OtherDescription { node }) => vec![node],
            Some(Why::BothChanged {} | Why::LeftOutBefore {}) | None => Vec::new(),
        };
        if let Fate::Same { node, .. } = &change.fate
            && !named.contains(&node)
        {
            named.push(node);
        }
        let book = match &change.change {
            About::Node { codebook, .. }
            | About::NewNode { codebook, .. }
            | About::Codebook { codebook, .. } => codebook,
            _ => &self.my_codebook,
        };
        ChangeView {
            change: change.clone(),
            before: before.filter(|before| Some(before) != mine.as_ref()),
            mine,
            theirs,
            nodes: named.into_iter().map(|id| self.chip(book, id)).collect(),
        }
    }

    /// Whether what others said about a unit is withheld from me (SPEC §4.11).
    fn withholds(&self, unit: &UnitId) -> bool {
        self.outcome.independent && !self.basis.coded.contains(unit)
    }

    /// Whether what a change is about is withheld: what others said, unless I have to decide
    /// about it.
    fn is_withheld(&self, change: &Change) -> bool {
        let theirs = match &change.change {
            About::Coding { coder, .. } | About::Comment { coder, .. } => coder != &self.me,
            About::Consensus { .. } => !change.ask,
            _ => false,
        };
        let on = || self.commented_on(&change.change);
        theirs && matches!(on(), Some(CommentedOn::Unit { unit }) if self.withholds(&unit))
    }

    /// What a note about something is on.
    fn commented_on(&self, about: &About) -> Option<CommentedOn> {
        match about {
            About::Unit { unit } | About::Coding { unit, .. } | About::Consensus { unit, .. } => {
                Some(CommentedOn::Unit { unit: unit.clone() })
            }
            About::NewNode { node, .. } => Some(CommentedOn::Node { node: node.clone() }),
            About::Comment { coder, comment } => {
                self.basis.work.commented_on(coder, comment).cloned()
            }
            _ => None,
        }
    }

    /// What becomes of a change; `None` if there is no such change.
    fn fate(&self, about: &About) -> Option<&Fate> {
        let change = self.changes().find(|c| &c.change == about);
        change.map(|c| &c.fate)
    }

    /// Whether it is somebody's coding of a unit that I coded otherwise, with the same codebook.
    fn is_unlike_mine(&self, about: &About) -> bool {
        let About::Coding { coder, unit } = about else {
            return false;
        };
        if coder == &self.me || self.withholds(unit) {
            return false;
        }
        let of = |coder| Sides::of(coder, unit, self.outcome.left_out_until(coder), &self.basis);
        let (mine, theirs) = (of(&self.me).mine.codes, of(coder).theirs.codes);
        let (Some((book, mine)), Some((other, theirs))) = (mine, theirs) else {
            return false;
        };
        let shown = |set| self.outcome.shown(&self.basis, &book, set);
        let both = shown(&mine).zip(shown(&theirs));
        book == other && both.is_some_and(|(mine, theirs)| mine != theirs)
    }

    /// What of mine a new code or group is likely to be the same as.
    fn alike(&self, book: &CodebookId, new: &NodeId) -> &[Likely] {
        let all = self.likely.get_or_init(|| find(&self.basis));
        let of_new = all.get(&(book.clone(), new.clone()));
        of_new.map_or(&[], Vec::as_slice)
    }

    /// The codebook in which a change is about a code or group.
    fn book_about<'a>(&'a self, about: &'a About, node: &NodeId) -> Option<&'a CodebookId> {
        match about {
            About::NewNode { codebook, .. } => Some(codebook),
            _ => self.book_of(node),
        }
    }

    /// A codebook that has a code or group: mine, if it does.
    fn book_of(&self, node: &NodeId) -> Option<&CodebookId> {
        let knows = |book: &&CodebookId| {
            let copies = [self.basis.here.get(*book), self.basis.there.get(*book)];
            copies.into_iter().flatten().any(|state| has(state, node))
        };
        let mine = Some(&self.my_codebook).filter(knows);
        mine.or_else(|| self.basis.books().find(knows))
    }

    /// What a codebook is called as it comes out.
    fn book_name(&self, book: &CodebookId) -> String {
        let named = |state: &Effective| Some(state.book()?.name.clone());
        let copies = [self.basis.here.get(book), self.basis.there.get(book)];
        let name = self.outcome.names.get(book).cloned();
        let name = name.or_else(|| copies.into_iter().flatten().find_map(named));
        name.unwrap_or_else(|| {
            let undefined = *book != CodebookId::original();
            let name = if undefined {
                UNKNOWN_CODEBOOK
            } else {
                default_name(book)
            };
            name.to_owned()
        })
    }

    /// The states of a codebook in which to look for how something is called: as it comes out,
    /// there and here.
    fn states(&self, book: &CodebookId) -> [Option<&Effective>; 3] {
        [
            self.outcome.state(&self.basis, book),
            self.basis.there.get(book),
            self.basis.here.get(book),
        ]
    }

    fn chip(&self, book: &CodebookId, id: &NodeId) -> Chip {
        let states = self.states(book);
        let nodes = || states.into_iter().flatten().filter_map(|s| s.node(id));
        let shown = nodes().find(|n| n.live);
        let known = shown.or_else(|| nodes().next());
        // Before it is among the codes, one that nobody defined is not deleted either.
        let gone = nodes().next().is_some_and(|comes_out| comes_out.deleted);
        Chip {
            id: id.clone(),
            name: known.map_or(UNKNOWN_CODE, |n| n.name.as_str()).to_owned(),
            color: known.and_then(|n| n.color.clone()),
            gone: gone || self.outcome.deleted_books.contains(book),
        }
    }

    /// The names of the groups a code or group is in, where it shows.
    fn place_of(&self, book: &CodebookId, id: &NodeId) -> Vec<String> {
        let mut states = self.states(book).into_iter().flatten();
        let shown = states.find(|state| state.is_live(id));
        shown.map_or_else(Vec::new, |state| value::groups(state, id))
    }

    /// The values of a unit as it comes out, or as it would be if it counted, for every field.
    fn unit_values(&self, unit: &UnitId) -> Option<Vec<&str>> {
        let data = &self.basis.data;
        let batch = data.chosen(unit, &self.outcome.rulings);
        let batch = batch.or_else(|| {
            let mut batches = data.batches().iter().rev();
            batches.find(|b| b.dataset.unit(unit).is_some())
        });
        batch.map(|batch| data.values(batch, unit))
    }

    fn label(&self, unit: &UnitId) -> UnitLabel {
        let values = self.unit_values(unit).unwrap_or_default();
        let value = |field: &String| {
            let place = self.basis.data.all().field_index(field);
            place.and_then(|at| values.get(at)).copied().unwrap_or("")
        };
        let grouped = &self.setup.group_by;
        let shown = self.setup.show.iter().map(|s| &s.field);
        let texts = shown.filter(|field| !grouped.contains(field)).map(value);
        let texts: Vec<_> = texts.filter(|text| !text.trim().is_empty()).collect();
        UnitLabel {
            id: unit.clone(),
            groups: grouped.iter().map(|f| value(f).to_owned()).collect(),
            text: beginning(&texts.join(" · ")),
        }
    }
}

/// The first words of a text, in one line.
fn beginning(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.chars().count() + word.chars().count() > LABEL {
            let room = LABEL.saturating_sub(out.chars().count());
            out.extend(word.chars().take(if out.is_empty() { room } else { 0 }));
            return out.trim_end().to_owned() + "…";
        }
        out.push_str(word);
        out.push(' ');
    }
    out.trim_end().to_owned()
}

/// The files that an import was made from.
fn files(batch: &Batch) -> String {
    let names = batch.import.sources.iter().map(|s| s.name.as_str());
    names.collect::<Vec<_>>().join(", ")
}
