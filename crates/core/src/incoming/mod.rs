//! Taking in another copy of the project (SPEC §3.8, FORMATS §5.14): what is new in it, what
//! becomes of each change by what I decide, and the project that comes out.
//!
//! Everything is worked out anew from the two copies and the decisions whenever one is made. What
//! does not depend on decisions is prepared once, when the copy is opened.

mod books;
mod decisions;
mod nodes;
mod reading;
mod registers;
mod same;
mod settings;
mod show;
mod units;
mod work;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::data::{Data, Rulings};
use crate::error::{CoreError, ErrorCode, Result};
use crate::export::bundle::{self, Bundle, MAX_CODERS};
use crate::format::coder::{self, CoderDoc, Comment, CommentedOn};
use crate::format::export::Origin;
use crate::format::project::ProjectJson;
use crate::ids::{BatchId, CodebookId, CoderId, CommentId, NodeId, UnitId, nth};
use crate::merge::Effective;
use crate::model::{CopyNumber, MAX_TEXT, Stamp, check_text, next_stamp};
use crate::project::Project;
use crate::recheck;
use crate::session::{Session, check_now};
use crate::setup::Setup;

pub use decisions::{
    About, Act, BookPart, Change, Choice, Decisions, Fate, Note, Section, SetupPart, Which, Why,
};
use decisions::{Choices, New};
use reading::Used;
use registers::{Copies, Docs};
pub use same::Alike;
use same::Likely;
use show::Tree;
pub use show::{
    Candidate, ChangeView, Chip, CodeUse, Counted, Listing, MergeCoder, MergeDetail, MergeFilter,
    MergeItem, MergeList, MergeOverview, PER_PAGE, Quote, SectionCount, TreeChip, UnitCodes,
    UnitLabel, Value,
};

/// Another copy of the project on its way into mine.
pub struct Incoming {
    me: CoderId,
    copy: CopyNumber,
    info: ProjectJson,
    origin: Option<Origin>,
    basis: Basis,
    decisions: Decisions,
    /// The latest stamp in my copy, and in both.
    my_clock: u64,
    clock: u64,
    outcome: Outcome,
    unseen: usize,
    /// How my copy is set up, and the codebook I code with.
    setup: Setup,
    my_codebook: CodebookId,
    /// The codes and groups of each codebook, for showing them in place.
    trees: BTreeMap<CodebookId, Tree>,
    /// What new codes and groups may be the same as, once anybody asks.
    likely: OnceCell<BTreeMap<(CodebookId, NodeId), Vec<Likely>>>,
}

/// The project that comes out of a merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub project: Project,
    /// The units that somebody's codes or flag came in on.
    pub coded: BTreeSet<UnitId>,
}

/// What is in the two copies, made ready for comparing.
struct Basis {
    /// Whose copy mine is; `None` when looking from one of which nobody knows that.
    me: Option<CoderId>,
    /// The units that they have coded: about the rest, what others said can be withheld.
    coded: BTreeSet<UnitId>,
    /// The document that decisions are written in, as both copies together have it.
    mine: CoderDoc,
    copies: Copies,
    /// Every batch of both.
    data: Data,
    batches_here: BTreeSet<BatchId>,
    batches_there: BTreeSet<BatchId>,
    /// The project's own setup.
    setup: Setup,
    /// What each copy did with codes and codebooks that the other does not know of.
    used_here: Used,
    used_there: Used,
    /// Each codebook as it is in either copy, without any codings.
    here: BTreeMap<CodebookId, Effective>,
    there: BTreeMap<CodebookId, Effective>,
    /// Where they differ.
    books: Vec<books::Differing>,
    consensus: Vec<(CodebookId, UnitId)>,
    units: Vec<UnitId>,
    work: work::Differing,
}

/// The stamp of what is written as long as nothing is taken in: later than anything there is.
const LAST: Stamp = Stamp {
    t: u64::MAX,
    copy: CopyNumber::FIRST,
};

/// What becomes of every change.
struct Outcome {
    changes: Vec<Change>,
    /// My document with everything that is to be written for that.
    mine: CoderDoc,
    /// Units are coded independently in my copy, or will be: the file that turns this on is not to
    /// tell either what others said.
    independent: bool,
    /// The codebooks that change, as they come out, without any codings.
    states: BTreeMap<CodebookId, Effective>,
    /// Those that differ and are locked in the end, and what those are called.
    locked_books: BTreeSet<CodebookId>,
    names: BTreeMap<CodebookId, String>,
    deleted_books: BTreeSet<CodebookId>,
    /// Which units count, as whose version, and the ones that do not.
    rulings: Rulings,
    absent: BTreeSet<UnitId>,
    /// The batches as whose versions the units about which there is a change count, if they do:
    /// as both copies had it last, in mine and in the other one.
    versions: BTreeMap<UnitId, [Option<BatchId>; 3]>,
    /// Up to which stamp everything a coder did is left out.
    whole: BTreeMap<CoderId, u64>,
}

impl Outcome {
    fn of(basis: &Basis, decisions: &Decisions, at: Stamp) -> Self {
        let choices = &Choices::of(decisions, at);
        let mut out = Self {
            changes: Vec::new(),
            mine: basis.mine.clone(),
            independent: false,
            states: BTreeMap::new(),
            locked_books: BTreeSet::new(),
            names: BTreeMap::new(),
            deleted_books: BTreeSet::new(),
            rulings: Rulings::default(),
            absent: BTreeSet::new(),
            versions: BTreeMap::new(),
            whole: BTreeMap::new(),
        };
        let setup = settings::weigh(basis, choices, &mut out);
        units::weigh(basis, choices, &mut out);
        for book in &basis.books {
            book.weigh(basis, choices, &mut out);
        }
        settings::write_setup(basis, choices, setup, &mut out);
        for at in &basis.consensus {
            books::consensus(at, basis, choices, &mut out);
        }
        work::uses(basis, choices, &mut out);
        work::weigh(basis, choices, &mut out);
        out
    }

    fn settle(&mut self, choices: &Choices, new: New) -> Fate {
        let change = choices.settle(new, |_| None);
        let fate = change.fate.clone();
        self.changes.push(change);
        fate
    }

    /// Marks the last change if it makes no difference.
    fn moot_if(&mut self, moot: bool) {
        if let Some(change) = self.changes.last_mut() {
            change.moot = moot;
        }
    }
}

impl Basis {
    fn of(
        me: Option<CoderId>,
        writer: CoderId,
        copies: Copies,
        data: Data,
        (batches_here, batches_there): (BTreeSet<BatchId>, BTreeSet<BatchId>),
        setup: Setup,
    ) -> Result<Self> {
        let mine = copies.joined.get(&writer).cloned();
        let mine = mine.ok_or_else(|| CoreError::invalid_request("choose who you are first"))?;
        let ids = copies.joined.values().flat_map(|d| d.codebooks.keys());
        let ids: BTreeSet<CodebookId> = ids.cloned().chain([CodebookId::original()]).collect();
        let states = |docs: &Docs| -> BTreeMap<CodebookId, Effective> {
            let bare: Vec<CoderDoc> = docs.values().map(without_work).collect();
            let bare: Vec<&CoderDoc> = bare.iter().collect();
            let there = ids.iter().filter(|id| {
                *id == &CodebookId::original() || bare.iter().any(|d| d.codebooks.contains_key(id))
            });
            let state = |id: &CodebookId| Effective::build(&bare, id, &BTreeSet::new());
            there.map(|id| (id.clone(), state(id))).collect()
        };
        let books = ids
            .iter()
            .filter_map(|id| books::Differing::of(&copies, id, &writer));
        let mut basis = Self {
            coded: BTreeSet::new(),
            books: books.collect(),
            here: states(&copies.mine),
            there: states(&copies.theirs),
            used_here: work::used(&copies),
            used_there: work::used(&copies.swapped()),
            consensus: books::differing_consensus(&copies),
            work: work::Differing::of(&copies, me.as_ref()),
            units: Vec::new(),
            setup,
            me,
            mine,
            copies,
            data,
            batches_here,
            batches_there,
        };
        basis.units = units::differing(&basis);
        basis.coded = basis.coded();
        Ok(basis)
    }

    /// The units that whoever has my copy coded with the codebook they use.
    fn coded(&self) -> BTreeSet<UnitId> {
        let docs = &self.copies.mine;
        let Some(doc) = self.me.as_ref().and_then(|me| docs.get(me)) else {
            return BTreeSet::new();
        };
        let units = self.data.all().units().iter().map(|unit| &unit.id);
        let rulings = units::as_it_is(self);
        let absent = units.filter(|id| self.data.version(id, &rulings).is_none());
        let absent: BTreeSet<UnitId> = absent.cloned().collect();
        let docs: Vec<&CoderDoc> = docs.values().collect();
        let mut state = Effective::build(&docs, &doc.uses(), &absent);
        let state = state.coders.remove(&doc.coder);
        state.map_or_else(BTreeSet::new, |state| state.codes.into_keys().collect())
    }

    /// Every codebook that either copy has.
    fn books(&self) -> impl Iterator<Item = &CodebookId> {
        let only_there = self.there.keys().filter(|id| !self.here.contains_key(id));
        self.here.keys().chain(only_there)
    }

    /// How many changes the other copy does not know of. It is that of `whose`, as far as it says
    /// so, and `writer` is in it.
    fn count_unseen(&self, whose: Option<CoderId>, writer: CoderId) -> Result<usize> {
        let there = Self::of(
            whose,
            writer,
            self.copies.swapped(),
            self.data.clone(),
            (self.batches_there.clone(), self.batches_here.clone()),
            self.setup.clone(),
        )?;
        let out = Outcome::of(&there, &Decisions::default(), LAST);
        Ok(out.changes.iter().filter(|c| !c.moot).count())
    }
}

/// A document with nothing but the codebooks, and without what was agreed on.
fn without_work(doc: &CoderDoc) -> CoderDoc {
    let mut bare = CoderDoc::new(doc.project.clone(), doc.coder.clone(), doc.name.clone());
    bare.codebooks.clone_from(&doc.codebooks);
    for book in bare.codebooks.values_mut() {
        book.consensus.clear();
    }
    bare
}

impl Incoming {
    /// Compares another copy, a project `.zip`, with the one in `session`, which stays as it is.
    /// `decisions` are those made earlier about the same file.
    pub fn open(session: &Session, zip: &[u8], decisions: Decisions) -> Result<Self> {
        let me = session
            .identity()
            .ok_or_else(|| CoreError::invalid_request("choose who you are first"))?;
        let Bundle { project, origin } = bundle::unpack(zip)?;
        let mine = session.project();
        same_project(&mine.info, &project.info)?;
        let ids = |project: &Project| {
            let batches = project.data.batches().iter();
            batches.map(|b| b.id.clone()).collect::<BTreeSet<_>>()
        };
        let batches = (ids(mine), ids(&project));
        let mut all = mine.data.batches().to_vec();
        for batch in project.data.batches() {
            match mine.data.batch(&batch.id) {
                Some(own) if own != batch => {
                    return Err(CoreError::invalid_file(format!(
                        "the import {} is not the same in both copies",
                        batch.id
                    )));
                }
                Some(_) => {}
                None => all.push(batch.clone()),
            }
        }
        let data = Data::new(all)?;
        let last = |docs: &Docs| docs.values().map(CoderDoc::max_stamp).max().unwrap_or(0);
        let added = data.batches().iter().map(|b| b.added).max().unwrap_or(0);
        let my_clock = session.clock();
        let clock = my_clock.max(last(&project.coders)).max(added);
        let copies = Copies::of(mine.coders.clone(), project.coders)?;
        if copies.joined.len() > MAX_CODERS {
            return Err(CoreError::limit(format!(
                "together, the copies have {} coders; at most {MAX_CODERS} are possible",
                copies.joined.len()
            )));
        }
        let whose = origin.as_ref().and_then(|o| o.by.clone());
        let whose = whose.filter(|id| copies.theirs.contains_key(id));
        let writer = whose
            .clone()
            .or_else(|| copies.theirs.keys().next().cloned());
        let setup = mine.info.setup.clone();
        let basis = Basis::of(Some(me.clone()), me.clone(), copies, data, batches, setup)?;
        let unseen = basis.count_unseen(whose, writer.unwrap_or_else(|| me.clone()))?;
        let tree = |id: &CodebookId| Tree::of(basis.here.get(id), basis.there.get(id));
        let mut out = Self {
            trees: basis.books().map(|id| (id.clone(), tree(id))).collect(),
            likely: OnceCell::new(),
            setup: session.setup().0.clone(),
            my_codebook: session.my_codebook(),
            outcome: Outcome::of(&basis, &decisions, LAST),
            me: me.clone(),
            copy: session.copy(),
            info: mine.info.clone(),
            origin,
            basis,
            decisions,
            my_clock,
            clock,
            unseen,
        };
        // What was kept can have been damaged, and one bad note would stand in the way of merging.
        for note in std::mem::take(&mut out.decisions.notes) {
            drop(out.note(note.on, note.text));
        }
        Ok(out)
    }

    /// Who made the file and when, if it says so.
    pub fn origin(&self) -> Option<&Origin> {
        self.origin.as_ref()
    }

    /// Decides the same about each of these; `None` takes decisions back. What cannot be chosen
    /// changes nothing.
    pub fn decide(&mut self, which: impl IntoIterator<Item = Which>, choice: Option<Choice>) {
        for which in which {
            if let Which::One { change } = &which
                && let About::NewNode { codebook, .. } = change
                && let Some(Choice::SameAs { node, .. }) = &choice
                && !(self.basis.here.get(codebook)).is_some_and(|mine| mine.is_live(node))
            {
                continue;
            }
            self.decisions.add(Act {
                which,
                choice: choice.clone(),
                at: self.my_clock,
            });
        }
        self.outcome = Outcome::of(&self.basis, &self.decisions, LAST);
    }

    /// Says something about a unit, code or group; an empty text takes it back.
    pub fn note(&mut self, on: CommentedOn, text: String) -> Result<()> {
        check_text("A note", &text, 0, MAX_TEXT, true)?;
        if !self.can_be_commented_on(&on) {
            return Err(CoreError::invalid_request("there is nothing to comment on"));
        }
        self.decisions.put_note(Note { on, text });
        Ok(())
    }

    fn can_be_commented_on(&self, on: &CommentedOn) -> bool {
        match on {
            CommentedOn::Unit { unit } => self.basis.data.all().unit(unit).is_some(),
            CommentedOn::Node { node } => {
                let states = self.basis.here.values().chain(self.basis.there.values());
                states
                    .into_iter()
                    .any(|state| state.regs.contains_key(node))
            }
        }
    }

    /// What was decided so far, to open the file again with.
    pub fn decisions(&self) -> &Decisions {
        &self.decisions
    }

    /// Every change that is new and makes a difference, and what becomes of it.
    pub fn changes(&self) -> impl Iterator<Item = &Change> {
        self.outcome.changes.iter().filter(|c| !c.moot)
    }

    /// How many changes of my copy the other one does not know of.
    pub fn unseen(&self) -> usize {
        self.unseen
    }

    /// My copy with everything from the other one and my decisions about it, all with one stamp.
    pub fn accept(&self, now_ms: u64, entropy: [u8; 16]) -> Result<Merged> {
        check_now(now_ms)?;
        if self.changes().any(Change::is_open) {
            return Err(CoreError::invalid_request(
                "there is still something to decide",
            ));
        }
        let at = Stamp {
            t: next_stamp(self.clock, now_ms)?,
            copy: self.copy,
        };
        let mut mine = Outcome::of(&self.basis, &self.decisions, at).mine;
        self.write_notes(&mut mine, at, &entropy)?;
        let mut coders = Docs::clone(&self.basis.copies.joined);
        coders.insert(self.me.clone(), mine.clone());
        self.learn(&mut mine, at, &coders);
        mine.went_on(&self.basis.mine, at);
        coder::check_limits(&mine)?;
        coders.insert(self.me.clone(), mine);
        let project = Project {
            info: self.info.clone(),
            data: self.basis.data.clone(),
            coders,
        };
        // Never hand out what could not be opened again.
        Project::read(&project.files())?;
        let coded = self.changes().filter_map(|c| match &c.change {
            About::Coding { unit, .. } if c.fate == Fate::Take {} => Some(unit.clone()),
            _ => None,
        });
        Ok(Merged {
            project,
            coded: coded.collect(),
        })
    }

    /// Notes what I learn of when these documents take the place of mine: changes of the codes that
    /// I code with, and other values of units that I have coded (FORMATS §5.13).
    fn learn(&self, mine: &mut CoderDoc, at: Stamp, coders: &Docs) {
        let basis = &self.basis;
        let mut learned = Vec::new();
        // A codebook that nobody has defined has no codes that could change.
        if let Some(before) = basis.here.get(&self.my_codebook) {
            let bare: Vec<CoderDoc> = coders.values().map(without_work).collect();
            let bare: Vec<&CoderDoc> = bare.iter().collect();
            let after = Effective::build(&bare, &mine.uses(), &BTreeSet::new());
            learned = recheck::learned(mine, before, &after);
            learned.extend(recheck::known(mine, recheck::gone(before, &after)));
        }

        let rulings = Rulings::of(&coders.values().collect::<Vec<_>>());
        let (here, there) = (units::as_it_is(basis), units::as_it_is_there(basis));
        // What I had before me when I last looked at a unit, which can have been in the other copy.
        let before = |unit: &UnitId| {
            let looked = |docs: &Docs| {
                let then = docs.get(&self.me).and_then(|doc| doc.units.get(unit));
                then.zip(mine.units.get(unit))
                    .is_some_and(|(then, now)| recheck::last_seen(then) == recheck::last_seen(now))
            };
            let in_other = !looked(&basis.copies.mine) && looked(&basis.copies.theirs);
            let rulings = if in_other { &there } else { &here };
            basis.data.last_chosen(unit, rulings)
        };
        let values = recheck::changed_values(mine, &basis.data, before, &rulings);
        recheck::learn(mine, learned, at);
        for (unit, batch) in values {
            mine.unit_mut(&unit).noticed = Some(at.reg(batch));
        }
    }

    fn write_notes(&self, mine: &mut CoderDoc, at: Stamp, entropy: &[u8; 16]) -> Result<()> {
        let taken: BTreeSet<&CommentId> = (self.basis.copies.joined.values())
            .flat_map(|d| d.comments().map(|(id, _)| id))
            .collect();
        let mut ids = (0..).map(|n| CommentId::generate(&nth(entropy, n)));
        for Note { on, text } in &self.decisions.notes {
            check_text("A note", text, 1, MAX_TEXT, true)?;
            if !self.can_be_commented_on(on) {
                return Err(CoreError::invalid_request("there is nothing to comment on"));
            }
            let id = ids.find(|id| !taken.contains(id));
            let id = id.ok_or_else(|| CoreError::invalid_request("no new id is left"))?;
            let note = Comment {
                text: text.clone(),
                reply_to: None,
                posted: at.t,
                deleted: false,
            };
            mine.comments_mut(on).insert(id, at.reg(note));
        }
        Ok(())
    }
}

/// Copies of one project have the same `project.json`: it is never written again.
fn same_project(mine: &ProjectJson, theirs: &ProjectJson) -> Result<()> {
    if mine.project != theirs.project {
        return Err(CoreError::new(
            ErrorCode::WrongProject,
            format!(
                "the file is of another project, \"{}\", not of \"{}\"",
                theirs.name, mine.name
            ),
        ));
    }
    if mine != theirs {
        return Err(CoreError::invalid_file(
            "its project.json is not the one of this project",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::format::coder::tests::{EXAMPLE, data, project};
    use crate::session::Identity;

    /// What is not shown when it is new, and why that is so.
    const SILENT: [&str; 7] = [
        // What somebody works with and has looked at concerns nobody else.
        "uses",
        "units/checked",
        "units/coded",
        "units/noticed",
        "noticed/description",
        // It comes with the codebook or node that it is about.
        "codebooks/from",
        "codebooks/nodes/made",
    ];

    /// Alex's document from the documentation, changed so that each register makes a difference.
    fn alex() -> CoderDoc {
        let mut text = EXAMPLE.to_owned();
        for (from, to) in [
            (
                r#""all": {"t":1796400970000,"v":0}"#,
                r#""all": {"t":1796400970000,"v":1796400700000}"#,
            ),
            (
                r#""d_6p8r0s2t4v": {"t":1796401250000,"v":true}"#,
                r#""d_6p8r0s2t4v": {"t":1796401250000,"v":false}"#,
            ),
            (
                r#""root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]}"#,
                r#""root_children": {"t":1796400500000,"v":["c_9f2h5k8n1r","g_2b7d9k3mzz"]}"#,
            ),
            (
                r#""g_2b7d9k3mzz": {"children""#,
                r#""c_9f2h5k8n1r": {"name":{"t":1796400450000,"v":"Rest"},"parent":{"t":1796400450000,"v":null}},
                "g_2b7d9k3mzz": {"children""#,
            ),
            (
                r#""deleted": {"t":1796401260000,"v":true}"#,
                r#""deleted": {"t":1796401260000,"v":true},"name": {"t":1796401255000,"v":"Old"}"#,
            ),
        ] {
            assert!(text.contains(from), "{from}");
            text = text.replacen(from, to, 1);
        }
        coder::parse(text.as_bytes(), &project(), &data()).unwrap()
    }

    /// Bo has done everything that Alex left out.
    fn bo() -> CoderDoc {
        let text = r#"{"format":"annotation-station/coder","version":"1.0","project":"p_4f8k2m9x1q",
            "coder":"bo-91be","name":{"t":1796400100000,"v":"Bo"},"units":{
            "R_1a2b|Q1":{"codes":{"t":1796400800000,"v":["c_5k2m9x1qab"]},"comments":{"m_2b7d9k3mzz":
            {"t":1796400940000,"v":{"posted":1796400940000,"text":"Joy?"}}}},
            "R_1a2b|Q2":{"codes":{"t":1796400600000,"v":["c_5k2m9x1qab"]}}}}"#;
        coder::parse(text.as_bytes(), &project(), &data()).unwrap()
    }

    fn with(alex: CoderDoc) -> Project {
        let docs = [alex, bo()];
        Project {
            info: ProjectJson {
                project: project(),
                name: "Study".into(),
                created: 1,
                app: "1.0.0".into(),
                setup: Setup::default_for(data().all().fields()),
            },
            data: data(),
            coders: docs.map(|d| (d.coder.clone(), d)).into(),
        }
    }

    /// Where the registers of a document are in its file.
    fn registers(at: &[String], value: &Value, out: &mut Vec<Vec<String>>) {
        let Some(members) = value.as_object() else {
            return;
        };
        if members.contains_key("t") {
            return out.push(at.to_vec());
        }
        for (key, value) in members {
            registers(&[at, std::slice::from_ref(key)].concat(), value, out);
        }
    }

    #[test]
    fn every_register_that_is_new_is_a_change_or_silent_for_a_reason() {
        let theirs = with(alex());
        let origin = Origin {
            project: project(),
            by: None,
            exported: 1,
            app: "1.0.0".into(),
        };
        let zip = bundle::pack(&theirs, &origin).unwrap();
        let file: Value = serde_json::from_slice(&coder::write(&alex())).unwrap();
        let mut all = Vec::new();
        registers(&[], &file, &mut all);
        let (mut telling, mut kinds) = (BTreeSet::new(), BTreeSet::new());
        for path in &all {
            // My copy is the same but for this one.
            let mut file = file.clone();
            let (last, around) = path.split_last().unwrap();
            let inside = around.iter().fold(&mut file, |at, key| &mut at[key]);
            if path == &["name"] {
                inside[last] = serde_json::json!({"t": 1, "v": "Al"});
            } else {
                inside.as_object_mut().unwrap().remove(last);
            }
            let alex = coder::parse(file.to_string().as_bytes(), &project(), &data()).unwrap();
            let mut mine = Session::new(with(alex), 1);
            let me = Identity::New { name: "Cy".into() };
            mine.set_identity(me, 1, [7; 16]).unwrap();
            let taken = Incoming::open(&mine, &zip, Decisions::default()).unwrap();
            // Ids have digits, names of members do not.
            let named = path
                .iter()
                .filter(|key| !key.contains(|c: char| c.is_ascii_digit()));
            let kind = named.cloned().collect::<Vec<_>>().join("/");
            if taken.changes().next().is_some() {
                telling.insert(kind.clone());
            }
            kinds.insert(kind);
        }
        for silent in SILENT {
            assert!(kinds.remove(silent), "{silent} is not in the example");
        }
        assert_eq!(telling, kinds);
    }
}
