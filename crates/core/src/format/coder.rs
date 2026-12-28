//! Coder files, `coders/<coder-id>.json` (FORMATS §4): strict parse with every rule of
//! §4.4, the canonical writer of §1.5, and the join of §5.2.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::json::{canonical, present, push_string, unique_map};
use super::{FORMAT_VERSION, OLDEST_PROJECT, ProjectFile, parse_versioned};
use crate::data::Data;
use crate::error::{CoreError, ErrorCode, Result};
use crate::ids::{
    BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, ProjectId, UnitId, truncate,
};
use crate::model::{
    Color, CopyNumber, MAX_CODER_NAME, MAX_NODE_NAME, MAX_TEXT, MAX_TIME_MS, Reg, Stamp, check_text,
};
use crate::setup::Setup;

/// Coder file size (FORMATS §1.6): 20 MB, counted as 20 × 2^20 bytes.
pub const MAX_FILE_BYTES: usize = 20 * 1024 * 1024;
/// Nodes in a codebook (FORMATS §1.6).
pub const MAX_NODES: usize = 10_000;

/// A set of codes, sorted. A code listed twice in a file is an error, not merged.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, as = "Vec<CodeId>"))]
pub struct CodeSet(pub BTreeSet<CodeId>);

impl<'de> Deserialize<'de> for CodeSet {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let list = Vec::<CodeId>::deserialize(d)?;
        let len = list.len();
        let set: BTreeSet<CodeId> = list.into_iter().collect();
        if set.len() != len {
            return Err(serde::de::Error::custom("a code appears twice in a set"));
        }
        Ok(Self(set))
    }
}

/// What a coder or the team says about a unit: its codes, none of them if nothing applies, or
/// `None` if they do not say anything (any more).
pub type Coding = Option<CodeSet>;

/// One comment, by the coder whose file holds it (FORMATS §4.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    /// What it says; `""` once deleted.
    pub text: String,
    /// The comment whose thread it answers; never a reply itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<CommentId>,
    /// The stamp of its first version, which edits keep.
    pub posted: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

/// What a comment is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum CommentedOn {
    Unit { unit: UnitId },
    Node { node: NodeId },
}

/// A coder's personal registers for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitRegs {
    /// They looked at their coding again and found it right, unless that is taken back.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub checked: Option<Reg<bool>>,
    /// The codebook `codes` was written with; the original one if absent.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub codebook: Option<Reg<CodebookId>>,
    /// When they had last looked at the unit, if they only carried `codes` over to another codebook
    /// with the same stamp.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub coded: Option<Reg<u64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub codes: Option<Reg<Coding>>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "unique_map"
    )]
    pub comments: BTreeMap<CommentId, Reg<Comment>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub discuss: Option<Reg<bool>>,
    /// As which batch has it they learned that the unit is.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub noticed: Option<Reg<BatchId>>,
}

impl UnitRegs {
    /// The stamps of the codes and of the flag, as far as they say anything.
    pub fn sayings(&self) -> impl Iterator<Item = u64> {
        let codes = self.codes.as_ref().filter(|c| c.v.is_some()).map(|c| c.t);
        let flag = self.discuss.as_ref().filter(|d| d.v).map(|d| d.t);
        codes.into_iter().chain(flag)
    }

    /// The stamp of whichever of them is later.
    pub fn said(&self) -> Option<u64> {
        self.sayings().max()
    }
}

/// When a coder learned of a change of a code (FORMATS §4.2): for each of its registers, a
/// register of the stamp it had.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticedRegs {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub deleted: Option<Reg<u64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub description: Option<Reg<u64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub made: Option<Reg<u64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub merged_into: Option<Reg<u64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub name: Option<Reg<u64>>,
}

/// How a unit counts (FORMATS §5.11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowVersion {
    /// The batch whose version it is.
    pub batch: BatchId,
    /// `false` leaves it out.
    pub counts: bool,
}

/// What of one coder's work is left out (FORMATS §5.12): up to which stamp, or 0 for nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOutRegs {
    /// Everything they did.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub all: Option<Reg<u64>>,
    /// Their codes and flag on a unit.
    #[serde(default, deserialize_with = "unique_map")]
    pub units: BTreeMap<UnitId, Reg<u64>>,
    #[serde(default, deserialize_with = "unique_map")]
    pub comments: BTreeMap<CommentId, Reg<u64>>,
}

/// The registers of one codebook node this coder wrote (FORMATS §4.3).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeRegs {
    /// Groups only.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub children: Option<Reg<Vec<NodeId>>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub color: Option<Reg<Option<Color>>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub deleted: Option<Reg<bool>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub description: Option<Reg<String>>,
    /// Who made it. Written once; its stamp is when that was.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub made: Option<Reg<CoderId>>,
    /// A node of the same kind.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub merged_into: Option<Reg<Option<NodeId>>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub name: Option<Reg<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub parent: Option<Reg<Option<GroupId>>>,
}

impl NodeRegs {
    /// Whether this coder wrote any register of the node.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// The same, as written in this copy of the project. The stamps stay.
    #[must_use]
    pub fn written_in(self, c: CopyNumber) -> Self {
        fn reg<T>(reg: Option<Reg<T>>, c: CopyNumber) -> Option<Reg<T>> {
            reg.map(|r| Reg { c, ..r })
        }
        let Self {
            children,
            color,
            deleted,
            description,
            made,
            merged_into,
            name,
            parent,
        } = self;
        Self {
            children: reg(children, c),
            color: reg(color, c),
            deleted: reg(deleted, c),
            description: reg(description, c),
            made: reg(made, c),
            merged_into: reg(merged_into, c),
            name: reg(name, c),
            parent: reg(parent, c),
        }
    }
}

/// The shared registers of one codebook this coder wrote (FORMATS §4.6).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodebookRegs {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub name: Option<Reg<String>>,
    /// The codebooks it was made from: none (empty), one (a copy) or two (a merge). Written
    /// once, when it is made; its stamp is when that was.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub from: Option<Reg<Vec<CodebookId>>>,
    /// Never on the original codebook.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub deleted: Option<Reg<bool>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub locked: Option<Reg<bool>>,
    /// Order of the top-level nodes.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub root_children: Option<Reg<Vec<NodeId>>>,
    #[serde(default, deserialize_with = "unique_map")]
    pub nodes: BTreeMap<NodeId, NodeRegs>,
    /// What the team agreed on for a unit; `None` means cleared.
    #[serde(default, deserialize_with = "unique_map")]
    pub consensus: BTreeMap<UnitId, Reg<Coding>>,
}

impl CodebookRegs {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// One coder file: this coder's latest write to every register they ever wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoderDoc {
    pub project: ProjectId,
    pub coder: CoderId,
    pub name: Reg<String>,
    /// Personal: the codebook this coder codes with; the original one if absent.
    pub uses: Option<Reg<CodebookId>>,
    /// Up to which stamp this version of the document has what they did in each of their copies of
    /// the project. Empty as long as there is only one: then it has all of it up to its last stamp.
    pub copies: BTreeMap<CopyNumber, u64>,
    /// Personal: this coder's work on each unit.
    pub units: BTreeMap<UnitId, UnitRegs>,
    /// Personal: their comments on codes and groups.
    pub code_comments: BTreeMap<NodeId, BTreeMap<CommentId, Reg<Comment>>>,
    /// Personal: when they learned of changes of codes.
    pub noticed: BTreeMap<CodeId, NoticedRegs>,
    /// Shared: what the columns of the data are for.
    pub setup: Option<Reg<Setup>>,
    /// Shared: whether units are coded independently.
    pub independent: Option<Reg<bool>>,
    /// Shared: which version of a unit counts, if it does.
    pub rows: BTreeMap<UnitId, Reg<RowVersion>>,
    /// Shared: `false` leaves the batch out.
    pub batches: BTreeMap<BatchId, Reg<bool>>,
    /// Shared: what is left out of each coder's work.
    pub left_out: BTreeMap<CoderId, LeftOutRegs>,
    /// Shared: the codebooks this coder made or changed.
    pub codebooks: BTreeMap<CodebookId, CodebookRegs>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    #[serde(rename = "version")]
    _version: IgnoredAny,
    project: ProjectId,
    coder: CoderId,
    name: Reg<String>,
    #[serde(default, deserialize_with = "present")]
    uses: Option<Reg<CodebookId>>,
    #[serde(default, deserialize_with = "unique_map")]
    copies: BTreeMap<CopyNumber, u64>,
    #[serde(default, deserialize_with = "unique_map")]
    units: BTreeMap<UnitId, UnitRegs>,
    #[serde(default, deserialize_with = "unique_map")]
    code_comments: BTreeMap<NodeId, Comments>,
    #[serde(default, deserialize_with = "unique_map")]
    noticed: BTreeMap<CodeId, NoticedRegs>,
    #[serde(default, deserialize_with = "present")]
    setup: Option<Reg<Setup>>,
    #[serde(default, deserialize_with = "present")]
    independent: Option<Reg<bool>>,
    #[serde(default, deserialize_with = "unique_map")]
    rows: BTreeMap<UnitId, Reg<RowVersion>>,
    #[serde(default, deserialize_with = "unique_map")]
    batches: BTreeMap<BatchId, Reg<bool>>,
    #[serde(default, deserialize_with = "unique_map")]
    left_out: BTreeMap<CoderId, LeftOutRegs>,
    #[serde(default, deserialize_with = "unique_map")]
    codebooks: BTreeMap<CodebookId, CodebookRegs>,
}

/// The comments on one code or group, no two with the same id.
#[derive(Deserialize)]
struct Comments(#[serde(deserialize_with = "unique_map")] BTreeMap<CommentId, Reg<Comment>>);

impl CoderDoc {
    /// A document with nothing but the coder's name.
    pub fn new(project: ProjectId, coder: CoderId, name: Reg<String>) -> Self {
        Self {
            project,
            coder,
            name,
            uses: None,
            copies: BTreeMap::new(),
            units: BTreeMap::new(),
            code_comments: BTreeMap::new(),
            noticed: BTreeMap::new(),
            setup: None,
            independent: None,
            rows: BTreeMap::new(),
            batches: BTreeMap::new(),
            left_out: BTreeMap::new(),
            codebooks: BTreeMap::new(),
        }
    }

    /// The codebook this coder codes with.
    pub fn uses(&self) -> CodebookId {
        self.uses
            .as_ref()
            .map_or_else(CodebookId::original, |r| r.v.clone())
    }

    /// The highest stamp in the document.
    pub fn max_stamp(&self) -> u64 {
        let mut max = 0;
        each_stamp(self, &mut |_, at| max = max.max(at.t));
        max
    }

    /// Up to which stamp this version has what the coder did in each of their copies.
    pub fn known(&self) -> BTreeMap<CopyNumber, u64> {
        if self.copies.is_empty() {
            BTreeMap::from([(CopyNumber::FIRST, self.max_stamp())])
        } else {
            self.copies.clone()
        }
    }

    /// Notes that the coder goes on in one of their copies, if there are several.
    pub fn goes_on(&mut self, at: Stamp) {
        if !self.copies.is_empty() || at.copy != CopyNumber::FIRST {
            self.copies = self.known();
            self.copies.insert(at.copy, at.t);
        }
    }

    /// Every comment, on units and on nodes.
    pub fn comments(&self) -> impl Iterator<Item = (&CommentId, &Reg<Comment>)> {
        let on_units = self.units.values().map(|u| &u.comments);
        on_units.chain(self.code_comments.values()).flatten()
    }

    /// The same by what they are on.
    pub fn comments_on(
        &self,
    ) -> impl Iterator<Item = (CommentedOn, &BTreeMap<CommentId, Reg<Comment>>)> {
        let on_units = (self.units.iter())
            .map(|(unit, regs)| (CommentedOn::Unit { unit: unit.clone() }, &regs.comments));
        let on_nodes = (self.code_comments.iter())
            .map(|(node, on)| (CommentedOn::Node { node: node.clone() }, on));
        on_units.chain(on_nodes)
    }

    /// One of them, and what it is on.
    pub fn comment(&self, id: &CommentId) -> Option<(CommentedOn, &Reg<Comment>)> {
        let mut all = self.comments_on();
        all.find_map(|(on, comments)| Some((on, comments.get(id)?)))
    }
}

/// Calls `see` with every stamp in the document and what it is on. Takes everything apart, so
/// that no register can be forgotten.
fn each_stamp(doc: &CoderDoc, see: &mut dyn FnMut(fmt::Arguments, Stamp)) {
    fn t<T>(reg: &Option<Reg<T>>) -> Option<Stamp> {
        reg.as_ref().map(Reg::stamp)
    }
    let mut all = |what: fmt::Arguments, stamps: &[Option<Stamp>]| {
        stamps.iter().flatten().for_each(|at| see(what, *at));
    };
    let CoderDoc {
        project: _,
        coder: _,
        name,
        uses,
        copies,
        units,
        code_comments: _,
        noticed,
        setup,
        independent,
        rows,
        batches,
        left_out,
        codebooks,
    } = doc;
    all(format_args!("the name"), &[Some(name.stamp())]);
    all(format_args!("\"uses\""), &[t(uses)]);
    for (copy, t) in copies {
        let at = Stamp { t: *t, copy: *copy };
        all(format_args!("copy {copy}"), &[Some(at)]);
    }
    all(format_args!("\"setup\""), &[t(setup)]);
    all(format_args!("\"independent\""), &[t(independent)]);
    for (id, regs) in units {
        let UnitRegs {
            checked,
            codebook,
            coded,
            codes,
            comments: _,
            discuss,
            noticed,
        } = regs;
        let stamps = [
            t(checked),
            t(codebook),
            t(coded),
            t(codes),
            t(discuss),
            t(noticed),
        ];
        all(format_args!("unit {:?}", truncate(id.as_str())), &stamps);
    }
    for (id, comment) in doc.comments() {
        all(format_args!("comment {id}"), &[Some(comment.stamp())]);
    }
    for (id, regs) in noticed {
        let NoticedRegs {
            deleted,
            description,
            made,
            merged_into,
            name,
        } = regs;
        let stamps = [t(deleted), t(description), t(made), t(merged_into), t(name)];
        all(format_args!("\"noticed\" of code {id}"), &stamps);
    }
    for (id, reg) in rows {
        let what = truncate(id.as_str());
        all(
            format_args!("\"rows\" of unit {what:?}"),
            &[Some(reg.stamp())],
        );
    }
    for (id, reg) in batches {
        all(format_args!("batch {id}"), &[Some(reg.stamp())]);
    }
    for (coder, regs) in left_out {
        let LeftOutRegs {
            all: everything,
            units,
            comments,
        } = regs;
        let stamps = (units.values().chain(comments.values())).map(|r| Some(r.stamp()));
        let stamps: Vec<_> = stamps.chain([t(everything)]).collect();
        all(format_args!("\"left_out\" of {coder}"), &stamps);
    }
    for (book, regs) in codebooks {
        let CodebookRegs {
            name,
            from,
            deleted,
            locked,
            root_children,
            nodes,
            consensus,
        } = regs;
        let stamps = [t(name), t(from), t(deleted), t(locked), t(root_children)];
        all(format_args!("codebook {book}"), &stamps);
        for (id, regs) in nodes {
            let NodeRegs {
                children,
                color,
                deleted,
                description,
                made,
                merged_into,
                name,
                parent,
            } = regs;
            let stamps = [
                t(children),
                t(color),
                t(deleted),
                t(description),
                t(made),
                t(merged_into),
                t(name),
                t(parent),
            ];
            all(format_args!("node {id} of codebook {book}"), &stamps);
        }
        for (id, reg) in consensus {
            let what = truncate(id.as_str());
            all(
                format_args!("the consensus for {what:?} in codebook {book}"),
                &[Some(reg.stamp())],
            );
        }
    }
}

fn check_counts(doc: &CoderDoc) -> Result<()> {
    if doc.codebooks.values().any(|b| b.nodes.len() > MAX_NODES) {
        return Err(CoreError::limit(format!(
            "a codebook has more than {MAX_NODES} nodes"
        )));
    }
    Ok(())
}

/// Whether every comment in all of these together has an id of its own. Comments go by their ids
/// alone, so one of two with the same would hide the other.
pub fn check_comment_ids(docs: &BTreeMap<CoderId, CoderDoc>) -> Result<()> {
    let mut known = BTreeSet::new();
    for (coder, doc) in docs {
        if let Some((id, _)) = doc.comments().find(|(id, _)| !known.insert(*id)) {
            return Err(CoreError::invalid_file(format!(
                "two comments have the id {id}, and one of them is by {coder}"
            )));
        }
    }
    Ok(())
}

/// Whether the file of `doc` would be within the limits [`parse`] enforces.
pub fn check_limits(doc: &CoderDoc) -> Result<()> {
    check_counts(doc)?;
    if write(doc).len() > MAX_FILE_BYTES {
        return Err(CoreError::limit(
            "your coder file would become larger than 20 MB",
        ));
    }
    Ok(())
}

/// Strict parse: every rule of FORMATS §4.4. Errors are `limit_exceeded` (the file is too
/// large), `newer_version`, `older_version`, `wrong_project` or `invalid_file`.
pub fn parse(bytes: &[u8], project: &ProjectId, data: &Data) -> Result<CoderDoc> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CoreError::limit(format!(
            "the file is {} bytes; a coder file can be at most 20 MB",
            bytes.len()
        )));
    }
    let raw: Raw = parse_versioned(bytes, "coder", OLDEST_PROJECT)?;
    if &raw.project != project {
        return Err(CoreError::new(
            ErrorCode::WrongProject,
            format!("the file belongs to project {}, not {project}", raw.project),
        ));
    }
    let on_nodes = raw.code_comments.into_iter();
    let doc = CoderDoc {
        project: raw.project,
        coder: raw.coder,
        name: raw.name,
        uses: raw.uses,
        copies: raw.copies,
        units: raw.units,
        code_comments: on_nodes.map(|(id, Comments(on))| (id, on)).collect(),
        noticed: raw.noticed,
        setup: raw.setup,
        independent: raw.independent,
        rows: raw.rows,
        batches: raw.batches,
        left_out: raw.left_out,
        codebooks: raw.codebooks,
    };
    validate(&doc, data).map_err(|e| CoreError::invalid_file(e.message))?;
    Ok(doc)
}

/// The coder whose file `path` is: `coders/<coder id>.json`.
pub fn of_path(path: &str) -> Option<CoderId> {
    let id = path.strip_prefix("coders/")?.strip_suffix(".json")?;
    CoderId::parse(id).ok()
}

/// The coder's file: where it is in the project, and its canonical bytes.
pub fn file(doc: &CoderDoc) -> ProjectFile {
    ProjectFile {
        path: format!("coders/{}.json", doc.coder),
        bytes: write(doc),
    }
}

/// The rules of FORMATS §4.4 that the types do not already enforce.
fn validate(doc: &CoderDoc, data: &Data) -> Result<()> {
    check_text("the coder name", &doc.name.v, 1, MAX_CODER_NAME, false)?;
    let mut wrong = None;
    let known = doc.known();
    each_stamp(doc, &mut |what, Stamp { t, copy }| {
        if wrong.is_some() {
        } else if !(1..=MAX_TIME_MS).contains(&t) {
            wrong = Some(format!("{what} has the stamp {t}, outside 1–{MAX_TIME_MS}"));
        } else if known.get(&copy).is_none_or(|until| t > *until) {
            wrong = Some(format!(
                "{what} has the stamp {t} of the copy {copy}, which \"copies\" does not cover"
            ));
        }
    });
    if let Some(message) = wrong {
        return Err(CoreError::invalid_file(message));
    }
    validate_units(doc, data)?;
    for (id, regs) in &doc.units {
        if (regs.coded.as_ref()).is_some_and(|r| !(1..=r.t).contains(&r.v)) {
            return Err(CoreError::invalid_file(format!(
                "\"coded\" of unit {:?} names a stamp later than its own",
                truncate(id.as_str())
            )));
        }
    }
    validate_comments(doc)?;
    if let Some(setup) = &doc.setup {
        (setup.v.validate(data.all().fields()))
            .map_err(|e| CoreError::invalid_file(format!("\"setup\": {}", e.message)))?;
    }
    for (id, regs) in &doc.noticed {
        let NoticedRegs {
            deleted,
            description,
            made,
            merged_into,
            name,
        } = regs;
        let regs = [deleted, description, merged_into, name].into_iter();
        let made = made.iter().filter(|r| r.v != 0);
        if (regs.flatten().chain(made)).any(|r| !(1..=r.t).contains(&r.v)) {
            return Err(CoreError::invalid_file(format!(
                "\"noticed\" of code {id} names a stamp later than its own"
            )));
        }
    }
    for (coder, regs) in &doc.left_out {
        let mut all = (regs.all.iter())
            .chain(regs.units.values())
            .chain(regs.comments.values());
        if all.any(|r| r.v > r.t) {
            return Err(CoreError::invalid_file(format!(
                "\"left_out\" of {coder} names a stamp later than its own"
            )));
        }
    }
    check_counts(doc)?;
    for (id, regs) in &doc.codebooks {
        validate_codebook(id, regs)?;
    }
    Ok(())
}

/// Every unit and batch that is named is in the data.
fn validate_units(doc: &CoderDoc, data: &Data) -> Result<()> {
    let named = (doc.units.keys())
        .chain(doc.rows.keys())
        .chain(doc.left_out.values().flat_map(|l| l.units.keys()))
        .chain(doc.codebooks.values().flat_map(|b| b.consensus.keys()));
    for id in named {
        if data.all().unit(id).is_none() {
            return Err(CoreError::invalid_file(format!(
                "the unit {:?} is not in the project's data",
                truncate(id.as_str())
            )));
        }
    }
    if let Some(id) = doc.batches.keys().find(|id| data.batch(id).is_none()) {
        return Err(CoreError::invalid_file(format!(
            "the batch {id} is not in the project's data"
        )));
    }
    let chosen = doc.rows.iter().map(|(id, r)| (id, &r.v.batch));
    let noticed = (doc.units.iter()).filter_map(|(id, u)| Some((id, &u.noticed.as_ref()?.v)));
    for (unit, batch) in chosen.chain(noticed) {
        if (data.batch(batch)).is_none_or(|b| b.dataset.unit(unit).is_none()) {
            return Err(CoreError::invalid_file(format!(
                "there is no unit {:?} in the batch {batch}",
                truncate(unit.as_str())
            )));
        }
    }
    Ok(())
}

fn validate_comments(doc: &CoderDoc) -> Result<()> {
    let bad = |m: String| Err(CoreError::invalid_file(m));
    let mut ids = BTreeSet::new();
    for (id, comment) in doc.comments() {
        let what = format!("comment {id}");
        if !ids.insert(id) {
            return bad(format!("{what} is there twice"));
        }
        let c = &comment.v;
        if !(1..=comment.t).contains(&c.posted) {
            return bad(format!(
                "{what} was posted at {}, after it was last written",
                c.posted
            ));
        }
        if c.reply_to.as_ref() == Some(id) {
            return bad(format!("{what} answers itself"));
        }
        if !c.deleted {
            check_text(&format!("the text of {what}"), &c.text, 1, MAX_TEXT, true)?;
        } else if !c.text.is_empty() {
            return bad(format!("{what} is deleted but still has text"));
        }
    }
    Ok(())
}

/// The rules of FORMATS §4.4 for one codebook.
fn validate_codebook(id: &CodebookId, regs: &CodebookRegs) -> Result<()> {
    let bad = |m: String| Err(CoreError::invalid_file(m));
    let of = format!("codebook {id}");
    if let Some(name) = &regs.name {
        let what = format!("the name of {of}");
        check_text(&what, &name.v, 1, MAX_NODE_NAME, false)?;
    }
    if let Some(from) = &regs.from
        && (repeats(&from.v) || from.v.contains(id))
    {
        return bad(format!(
            "\"from\" of {of} lists a codebook twice, or the codebook itself"
        ));
    }
    if *id == CodebookId::original() && regs.deleted.is_some() {
        return bad(format!("{of} is the first one, which cannot be deleted"));
    }
    if regs.root_children.as_ref().is_some_and(|r| repeats(&r.v)) {
        return bad(format!("\"root_children\" of {of} lists a node twice"));
    }
    for (id, node) in &regs.nodes {
        let what = format!("node {id} of {of}");
        if let (NodeId::Code(_), Some(_)) = (id, &node.children) {
            return bad(format!("{what} is a code but has \"children\""));
        }
        if let Some(Some(into)) = node.merged_into.as_ref().map(|r| &r.v)
            && into.kind() != id.kind()
        {
            return bad(format!(
                "{what} is merged into {into}, which is not of the same kind"
            ));
        }
        if node.children.as_ref().is_some_and(|r| repeats(&r.v)) {
            return bad(format!("\"children\" of {what} lists a node twice"));
        }
        if let Some(name) = &node.name {
            let what = format!("the name of {what}");
            check_text(&what, &name.v, 1, MAX_NODE_NAME, false)?;
        }
        if let Some(description) = &node.description {
            let what = format!("the description of {what}");
            check_text(&what, &description.v, 0, MAX_TEXT, true)?;
        }
    }
    Ok(())
}

fn repeats<T: Ord>(ids: &[T]) -> bool {
    ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
}

/// The canonical bytes of a document (FORMATS §1.5, laid out as in §4.1): members one per
/// line in the order of §4.1, each map entry on its own line, everything else compact with object
/// members in byte order.
pub fn write(doc: &CoderDoc) -> Vec<u8> {
    let nodes: usize = doc.codebooks.values().map(|b| b.nodes.len()).sum();
    let mut out = String::with_capacity(64 * (doc.units.len() + nodes + 8));
    lines(&mut out, |file| {
        file.text("format", "annotation-station/coder");
        file.text("version", &FORMAT_VERSION.to_string());
        file.text("project", doc.project.as_str());
        file.text("coder", doc.coder.as_str());
        file.reg("name", Some(&doc.name));
        file.reg("uses", doc.uses.as_ref());
        file.some("copies", &doc.copies, u64::to_string);
        file.map("units", &doc.units, canonical);
        file.some("code_comments", &doc.code_comments, canonical);
        file.some("noticed", &doc.noticed, canonical);
        file.reg("setup", doc.setup.as_ref());
        file.reg("independent", doc.independent.as_ref());
        file.some("rows", &doc.rows, canonical);
        file.some("batches", &doc.batches, canonical);
        file.some("left_out", &doc.left_out, |regs| {
            let mut out = String::new();
            lines(&mut out, |entry| {
                entry.reg("all", regs.all.as_ref());
                entry.some("units", &regs.units, canonical);
                entry.some("comments", &regs.comments, canonical);
            });
            out
        });
        file.map("codebooks", &doc.codebooks, |book| {
            let mut out = String::new();
            lines(&mut out, |entry| {
                entry.reg("name", book.name.as_ref());
                entry.reg("from", book.from.as_ref());
                entry.reg("deleted", book.deleted.as_ref());
                entry.reg("locked", book.locked.as_ref());
                entry.reg("root_children", book.root_children.as_ref());
                entry.map("nodes", &book.nodes, canonical);
                entry.map("consensus", &book.consensus, canonical);
            });
            out
        });
    });
    out.push('\n');
    out.into_bytes()
}

/// Writes an object with each member on its own line, or `{}` if it has none.
fn lines(out: &mut String, members: impl FnOnce(&mut Lines)) {
    out.push('{');
    let mut lines = Lines { out, any: false };
    members(&mut lines);
    let end = if lines.any { "\n}" } else { "}" };
    out.push_str(end);
}

struct Lines<'a> {
    out: &'a mut String,
    any: bool,
}

impl Lines<'_> {
    fn member(&mut self, name: &str, value: &str) {
        self.out.push_str(if self.any { ",\n" } else { "\n" });
        self.any = true;
        push_string(self.out, name);
        self.out.push_str(": ");
        self.out.push_str(value);
    }

    fn text(&mut self, name: &str, value: &str) {
        self.member(name, &canonical(&value));
    }

    /// A register, if there is one.
    fn reg<T: Serialize>(&mut self, name: &str, reg: Option<&Reg<T>>) {
        if let Some(reg) = reg {
            self.member(name, &canonical(reg));
        }
    }

    fn map<K: fmt::Display, V>(
        &mut self,
        name: &str,
        map: &BTreeMap<K, V>,
        value: impl Fn(&V) -> String,
    ) {
        let mut entries = String::new();
        lines(&mut entries, |lines| {
            for (key, v) in map {
                lines.member(&key.to_string(), &value(v));
            }
        });
        self.member(name, &entries);
    }

    /// A map, unless it is empty.
    fn some<K: fmt::Display, V>(
        &mut self,
        name: &str,
        map: &BTreeMap<K, V>,
        value: impl Fn(&V) -> String,
    ) {
        if !map.is_empty() {
            self.map(name, map, value);
        }
    }
}

fn later<T: Serialize + Clone>(a: &Reg<T>, b: &Reg<T>) -> Reg<T> {
    if a.counts_over(b) { a } else { b }.clone()
}

fn join_opt<T: Serialize + Clone>(a: &Option<Reg<T>>, b: &Option<Reg<T>>) -> Option<Reg<T>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(later(a, b)),
        (Some(r), None) | (None, Some(r)) => Some(r.clone()),
        (None, None) => None,
    }
}

fn join_maps<K: Ord + Clone, V: Clone>(
    a: &BTreeMap<K, V>,
    b: &BTreeMap<K, V>,
    join: impl Fn(&V, &V) -> V,
) -> BTreeMap<K, V> {
    let mut out = a.clone();
    for (k, v) in b {
        let joined = match out.get(k) {
            Some(mine) => join(mine, v),
            None => v.clone(),
        };
        out.insert(k.clone(), joined);
    }
    out
}

/// Two documents of the same project and coder combined: for every register, the entry
/// with the highest `(t, c, canonical bytes of v)`. Commutative, associative, idempotent.
pub fn join(a: &CoderDoc, b: &CoderDoc) -> Result<CoderDoc> {
    if a.project != b.project || a.coder != b.coder {
        return Err(CoreError::invalid_request(
            "only documents of the same project and coder can be joined",
        ));
    }
    let nodes = |x: &NodeRegs, y: &NodeRegs| NodeRegs {
        children: join_opt(&x.children, &y.children),
        color: join_opt(&x.color, &y.color),
        deleted: join_opt(&x.deleted, &y.deleted),
        description: join_opt(&x.description, &y.description),
        made: join_opt(&x.made, &y.made),
        merged_into: join_opt(&x.merged_into, &y.merged_into),
        name: join_opt(&x.name, &y.name),
        parent: join_opt(&x.parent, &y.parent),
    };
    let comments = |x: &BTreeMap<_, _>, y: &BTreeMap<_, _>| join_maps(x, y, later);
    let copies = if a.copies.is_empty() && b.copies.is_empty() {
        BTreeMap::new()
    } else {
        join_maps(&a.known(), &b.known(), |x, y| *x.max(y))
    };
    Ok(CoderDoc {
        project: a.project.clone(),
        coder: a.coder.clone(),
        name: later(&a.name, &b.name),
        uses: join_opt(&a.uses, &b.uses),
        copies,
        units: join_maps(&a.units, &b.units, |x, y| UnitRegs {
            checked: join_opt(&x.checked, &y.checked),
            codebook: join_opt(&x.codebook, &y.codebook),
            coded: join_opt(&x.coded, &y.coded),
            codes: join_opt(&x.codes, &y.codes),
            comments: comments(&x.comments, &y.comments),
            discuss: join_opt(&x.discuss, &y.discuss),
            noticed: join_opt(&x.noticed, &y.noticed),
        }),
        code_comments: join_maps(&a.code_comments, &b.code_comments, comments),
        noticed: join_maps(&a.noticed, &b.noticed, |x, y| NoticedRegs {
            deleted: join_opt(&x.deleted, &y.deleted),
            description: join_opt(&x.description, &y.description),
            made: join_opt(&x.made, &y.made),
            merged_into: join_opt(&x.merged_into, &y.merged_into),
            name: join_opt(&x.name, &y.name),
        }),
        setup: join_opt(&a.setup, &b.setup),
        independent: join_opt(&a.independent, &b.independent),
        rows: join_maps(&a.rows, &b.rows, later),
        batches: join_maps(&a.batches, &b.batches, later),
        left_out: join_maps(&a.left_out, &b.left_out, |x, y| LeftOutRegs {
            all: join_opt(&x.all, &y.all),
            units: join_maps(&x.units, &y.units, later),
            comments: join_maps(&x.comments, &y.comments, later),
        }),
        codebooks: join_maps(&a.codebooks, &b.codebooks, |x, y| CodebookRegs {
            name: join_opt(&x.name, &y.name),
            from: join_opt(&x.from, &y.from),
            deleted: join_opt(&x.deleted, &y.deleted),
            locked: join_opt(&x.locked, &y.locked),
            root_children: join_opt(&x.root_children, &y.root_children),
            nodes: join_maps(&x.nodes, &y.nodes, nodes),
            consensus: join_maps(&x.consensus, &y.consensus, later),
        }),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const PROJECT: &str = "p_4f8k2m9x1q";

    /// Three batches with the units of the example, each with other responses.
    pub(crate) fn data() -> Data {
        let batch = |id: &str, added: u64| {
            let text = format!(
                r#"{{"format":"annotation-station/data","version":"3.0","project":"{PROJECT}",
                "batch":"{id}","added":{added},"import":{{"importer":"json","options":{{}},
                "sources":[{{"name":"a.json","size":1,"modified":1}}]}},
                "fields":["ResponseId","condition","question","response"],"units":[
                {{"id":"R_1a2b|Q1","fields":{{"ResponseId":"","condition":"","question":"","response":"{added}"}}}},
                {{"id":"R_1a2b|Q2","fields":{{"ResponseId":"","condition":"","question":"","response":"{added}"}}}}]}}"#
            );
            crate::format::batch::parse(text.as_bytes()).unwrap()
        };
        let ids = ["d_2m9x1q4f8k", "d_1x3z5b7d9f", "d_6p8r0s2t4v"];
        let batches = ids.into_iter().zip(1..).map(|(id, added)| batch(id, added));
        Data::new(batches.collect()).unwrap()
    }

    /// FORMATS §4.1, verbatim.
    pub(crate) const EXAMPLE: &str = r##"{
"format": "annotation-station/coder",
"version": "3.0",
"project": "p_4f8k2m9x1q",
"coder": "alex-7f3a",
"name": {"t":1796400000000,"v":"Alex"},
"uses": {"t":1796401000000,"v":"b_7q2w4e6r8t"},
"copies": {
"0": 1796401300000,
"281637405": 1796400912345
},
"units": {
"R_1a2b|Q1": {"codebook":{"t":1796400845123,"v":"b_0000000000"},"codes":{"t":1796400845123,"v":["c_5k2m9x1qab","c_8h3n4p7rcd"]},"comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}},
"R_1a2b|Q2": {"checked":{"t":1796401300000,"v":true},"codebook":{"t":1796401100000,"v":"b_7q2w4e6r8t"},"coded":{"t":1796401100000,"v":1796400950000},"codes":{"t":1796401100000,"v":[]},"comments":{"m_5k2m9x1qab":{"c":281637405,"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}},"discuss":{"c":281637405,"t":1796400900001,"v":true},"noticed":{"t":1796401200000,"v":"d_6p8r0s2t4v"}}
},
"code_comments": {
"c_5k2m9x1qab": {"m_3c8e0k4n7q":{"t":1796400930000,"v":{"posted":1796400930000,"text":"Does relief count?"}}}
},
"noticed": {
"c_8h3n4p7rcd": {"description":{"t":1796401200000,"v":1796400700000}}
},
"setup": {"t":1796400300000,"v":{"codes":{"field":"response","label":"Suggested","names":{"Delight":"c_5k2m9x1qab"},"separator":","},"filters":[{"kind":"disagreement"}],"group_by":["question"],"layout":"focus","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50,"show":[{"field":"response","options":{},"renderer":"text","table":true}]}},
"independent": {"t":1796400310000,"v":true},
"rows": {
"R_1a2b|Q1": {"t":1796401200000,"v":{"batch":"d_2m9x1q4f8k","counts":true}}
},
"batches": {
"d_6p8r0s2t4v": {"t":1796401250000,"v":true}
},
"left_out": {
"bo-91be": {
"all": {"t":1796400970000,"v":0},
"units": {
"R_1a2b|Q1": {"t":1796401200000,"v":1796400800000}
},
"comments": {
"m_2b7d9k3mzz": {"t":1796401210000,"v":1796400940000}
}
}
},
"codebooks": {
"b_0000000000": {
"locked": {"t":1796400990000,"v":true},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"made":{"t":1796400100000,"v":"alex-7f3a"},"name":{"t":1796400100000,"v":"Joy"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"made":{"t":1796400150000,"v":"alex-7f3a"},"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"made":{"t":1796400050000,"v":"alex-7f3a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {
"R_1a2b|Q1": {"t":1796400999000,"v":["c_8h3n4p7rcd"]}
}
},
"b_7q2w4e6r8t": {
"name": {"t":1796401000000,"v":"Version 2"},
"from": {"t":1796401000000,"v":["b_0000000000"]},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_1n6s0v3w8y": {"made":{"t":1796401060000,"v":"alex-7f3a"},"merged_into":{"t":1796401070000,"v":"c_8h3n4p7rcd"},"name":{"t":1796401060000,"v":"Annoyed"},"parent":{"t":1796401060000,"v":"g_2b7d9k3mzz"}},
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"made":{"t":1796400100000,"v":"alex-7f3a"},"name":{"t":1796401050000,"v":"Delight"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_6t9w2y5b8e": {"deleted":{"t":1796401090000,"v":true},"made":{"t":1796401080000,"v":"alex-7f3a"},"name":{"t":1796401080000,"v":"Calm"},"parent":{"t":1796401080000,"v":null}},
"c_8h3n4p7rcd": {"description":{"t":1796401055000,"v":"Blocked by the task."},"made":{"t":1796400150000,"v":"alex-7f3a"},"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"made":{"t":1796400050000,"v":"alex-7f3a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {}
},
"b_9m1q4f8k2x": {
"deleted": {"t":1796401260000,"v":true},
"nodes": {},
"consensus": {}
}
}
}
"##;

    pub(crate) fn project() -> ProjectId {
        ProjectId::parse(PROJECT).unwrap()
    }

    pub(crate) fn example() -> CoderDoc {
        parse(EXAMPLE.as_bytes(), &project(), &data()).unwrap()
    }

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let doc = example();
        assert_eq!(doc.units.len(), 2);
        assert_eq!(doc.codebooks.len(), 3);
        assert_eq!(doc.comments().count(), 3);
        assert_eq!(doc.codebooks[&CodebookId::original()].nodes.len(), 3);
        assert_eq!(doc.uses().as_str(), "b_7q2w4e6r8t");
        assert_eq!(String::from_utf8(write(&doc)).unwrap(), EXAMPLE);
        assert_eq!(doc.max_stamp(), 1796401300000);
    }

    /// Every register of the format is in the example, so that the tests below cover them all.
    #[test]
    fn the_documented_example_has_every_register() {
        let doc = example();
        let units = || doc.units.values();
        assert!(units().any(|u| u.checked.is_some() && u.coded.is_some()));
        assert!(units().any(|u| u.noticed.is_some()));
        assert!(units().any(|u| u.discuss.is_some()));
        assert!(doc.independent.is_some() && doc.setup.is_some());
        assert!(doc.uses.is_some() && doc.copies.len() == 2);
        assert!(!doc.code_comments.is_empty() && !doc.noticed.is_empty());
        assert!(!doc.rows.is_empty() && !doc.batches.is_empty());
        let left_out = doc.left_out.values().next().unwrap();
        assert!(left_out.all.is_some() && !left_out.units.is_empty());
        assert!(!left_out.comments.is_empty());
        let books = || doc.codebooks.values();
        assert!(books().any(|b| b.deleted.is_some()) && books().any(|b| b.locked.is_some()));
        assert!(books().any(|b| b.from.is_some()) && books().any(|b| b.name.is_some()));
        let nodes = || books().flat_map(|b| b.nodes.values());
        assert!(nodes().any(|n| n.children.is_some()) && nodes().any(|n| n.color.is_some()));
        assert!(nodes().any(|n| n.deleted.is_some()) && nodes().any(|n| n.description.is_some()));
        assert!(nodes().any(|n| n.merged_into.is_some()) && nodes().any(|n| n.made.is_some()));
    }

    #[test]
    fn a_minimal_document_writes_empty_maps() {
        let doc = CoderDoc::new(
            project(),
            CoderId::parse("bo-91be").unwrap(),
            Reg::new(5, "Bo".into()),
        );
        let text = String::from_utf8(write(&doc)).unwrap();
        assert_eq!(
            text,
            "{\n\"format\": \"annotation-station/coder\",\n\"version\": \"3.0\",\n\"project\": \"p_4f8k2m9x1q\",\n\"coder\": \"bo-91be\",\n\"name\": {\"t\":5,\"v\":\"Bo\"},\n\"units\": {},\n\"codebooks\": {}\n}\n"
        );
        assert_eq!(parse(text.as_bytes(), &project(), &data()).unwrap(), doc);
        let bare = r#"{"format":"annotation-station/coder","version":"3.0","project":"p_4f8k2m9x1q","coder":"bo-91be","name":{"t":5,"v":"Bo"}}"#;
        assert_eq!(parse(bare.as_bytes(), &project(), &data()).unwrap(), doc);
    }

    /// FORMATS §4.4: every rule has a rejecting case (the example is the accepting one).
    #[test]
    fn every_validation_rule_rejects() {
        let cases: &[(&str, &str, &str)] = &[
            (
                r#""version": "3.0","#,
                r#""version": "3.0", "extra": 0,"#,
                "unknown field",
            ),
            (
                r#""b_7q2w4e6r8t": {"#,
                r#""x_7q2w4e6r8t": {"#,
                "not a valid codebook id",
            ),
            (
                r#""uses": {"t":1796401000000,"v":"b_7q2w4e6r8t"}"#,
                r#""uses": {"t":1796401000000,"v":"c_7q2w4e6r8t"}"#,
                "not a valid codebook id",
            ),
            (
                r#""281637405": 1796400912345"#,
                r#""281637405": 1796400912344"#,
                "comment m_5k2m9x1qab has the stamp 1796400912345 of the copy 281637405, which \"copies\" does not cover",
            ),
            (
                r#""0": 1796401300000"#,
                r#""0": 1796401299999"#,
                "of the copy 0, which \"copies\" does not cover",
            ),
            (
                r#""281637405": 1796400912345"#,
                r#""281637406": 1796400912345"#,
                "of the copy 281637405, which \"copies\" does not cover",
            ),
            (
                r#""281637405": 1796400912345"#,
                r#""0": 1796400912345"#,
                "the key \"0\" appears twice",
            ),
            (
                r#""281637405": 1796400912345"#,
                r#""281637405": 0"#,
                "copy 281637405 has the stamp 0",
            ),
            (
                r#""281637405": 1796400912345"#,
                r#""28163740": 1796400912345"#,
                "28163740 is not the number of a copy",
            ),
            (
                r#""discuss":{"c":281637405"#,
                r#""discuss":{"c":0"#,
                "\"c\" is left out for the first copy",
            ),
            (
                r#""v":["b_0000000000"]"#,
                r#""v":["b_7q2w4e6r8t"]"#,
                "or the codebook itself",
            ),
            (
                r#""v":["b_0000000000"]"#,
                r#""v":["b_0000000000","b_0000000000"]"#,
                "lists a codebook twice",
            ),
            (r#""v":"Version 2""#, r#""v":"""#, "must be 1–200"),
            (
                r#""locked": {"t":1796400990000,"v":true}"#,
                r#""locked": {"t":1796400990000,"v":1}"#,
                "invalid type",
            ),
            (
                r#""nodes": {"#,
                r#""nodes": {"c_5k2m9x1qab": {},"#,
                "appears twice",
            ),
            (
                r#""discuss":{"c":281637405,"t":1796400900001,"v":true}"#,
                r#""discuss":{"c":281637405,"t":1796400900001,"v":true,"x":1}"#,
                "unknown field",
            ),
            (
                r#""project": "p_4f8k2m9x1q""#,
                r#""project": "p_0000000000""#,
                "belongs to project",
            ),
            (r#""coder": "alex-7f3a""#, r#""coder": "Alex""#, "coder id"),
            (
                r#""c_5k2m9x1qab": {"color""#,
                r#""x_5k2m9x1qab": {"color""#,
                "not a valid code id",
            ),
            (
                r#""c_5k2m9x1qab": {"m_3c8e0k4n7q""#,
                r#""c_5k2m9x1qab": {"m_5k2m9x1qab""#,
                "comment m_5k2m9x1qab is there twice",
            ),
            (
                r#""posted":1796400930000"#,
                r#""posted":1796400930001"#,
                "after it was last written",
            ),
            (
                r#"{"description":{"t":1796401200000,"v":1796400700000}}"#,
                r#"{"color":{"t":1796401200000,"v":1796400700000}}"#,
                "unknown field `color`",
            ),
            (
                r#"{"description":{"t":1796401200000,"v":1796400700000}}"#,
                r#"{"description":{"t":1796401200000,"v":1796401200001}}"#,
                "names a stamp later than its own",
            ),
            (
                r#""c_8h3n4p7rcd": {"description":{"t":1796401200000"#,
                r#""g_2b7d9k3mzz": {"description":{"t":1796401200000"#,
                "code id",
            ),
            (
                r#""coded":{"t":1796401100000,"v":1796400950000}"#,
                r#""coded":{"t":1796401100000,"v":1796401100001}"#,
                "\"coded\" of unit \"R_1a2b|Q2\" names a stamp later",
            ),
            (
                r#""noticed":{"t":1796401200000,"v":"d_6p8r0s2t4v"}"#,
                r#""noticed":{"t":1796401200000,"v":"d_0000000000"}"#,
                "there is no unit",
            ),
            (
                r#""independent": {"t":1796400310000,"v":true}"#,
                r#""independent": {"t":1796400310000,"v":null}"#,
                "invalid type: null",
            ),
            (
                r#"{"batch":"d_2m9x1q4f8k","counts":true}"#,
                r#"{"batch":"d_0000000000","counts":true}"#,
                "there is no unit",
            ),
            (
                r#""R_1a2b|Q1": {"t":1796401200000,"v":{"batch":"#,
                r#""R_9|Q1": {"t":1796401200000,"v":{"batch":"#,
                "not in the project's data",
            ),
            (
                r#"{"batch":"d_2m9x1q4f8k","counts":true}"#,
                r#"{"batch":"d_2m9x1q4f8k"}"#,
                "missing field `counts`",
            ),
            (
                r#""d_6p8r0s2t4v": {"t":1796401250000,"v":true}"#,
                r#""d_0000000000": {"t":1796401250000,"v":true}"#,
                "the batch d_0000000000 is not in the project's data",
            ),
            (
                r#""R_1a2b|Q1": {"t":1796401200000,"v":1796400800000}"#,
                r#""R_9|Q1": {"t":1796401200000,"v":1796400800000}"#,
                "not in the project's data",
            ),
            (
                r#"{"t":1796401210000,"v":1796400940000}"#,
                r#"{"t":1796401210000,"v":1796401210001}"#,
                "names a stamp later than its own",
            ),
            (
                r#""all": {"t":1796400970000,"v":0}"#,
                r#""all": {"t":0,"v":0}"#,
                "\"left_out\" of bo-91be has the stamp 0",
            ),
            (
                r#""b_9m1q4f8k2x": {"#,
                r#""b_0000000001": {"deleted": {"t":1,"v":true}, "extra": 1,"#,
                "unknown field `extra`",
            ),
            (
                r#""locked": {"t":1796400990000,"v":true}"#,
                r#""deleted": {"t":1796400990000,"v":false}"#,
                "cannot be deleted",
            ),
            (
                r#""made":{"t":1796400100000,"v":"alex-7f3a"}"#,
                r#""made":{"t":1796400100000,"v":"Alex"}"#,
                "coder id",
            ),
            (
                r#""R_1a2b|Q2": {"checked""#,
                r#""R_9|Q2": {"checked""#,
                "not in the project's data",
            ),
            (
                r#""R_1a2b|Q1": {"t":1796400999000"#,
                r#""R_9|Q1": {"t":1796400999000"#,
                "not in the project's data",
            ),
            (
                r#"{"t":1796400000000,"v":"Alex"}"#,
                r#"{"t":0,"v":"Alex"}"#,
                "stamp 0",
            ),
            (
                r#"{"t":1796400000000,"v":"Alex"}"#,
                r#"{"t":8640000000000001,"v":"Alex"}"#,
                "outside",
            ),
            (
                r#"{"t":1796400000000,"v":"Alex"}"#,
                r#"{"t":1.5,"v":"Alex"}"#,
                "invalid type",
            ),
            (
                r#"["c_5k2m9x1qab","c_8h3n4p7rcd"]"#,
                r#"["c_5k2m9x1qab","g_8h3n4p7rcd"]"#,
                "not a valid code id",
            ),
            (
                r#"["c_5k2m9x1qab","c_8h3n4p7rcd"]"#,
                r#"["c_5k2m9x1qab","c_5k2m9x1qab"]"#,
                "appears twice",
            ),
            (
                r#""v":["c_8h3n4p7rcd"]}"#,
                r#""v":["c_8h3n4p7rcd","c_8h3n4p7rcd"]}"#,
                "appears twice",
            ),
            (
                r#""parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}"#,
                r#""parent":{"t":1796400100000,"v":"c_2b7d9k3mzz"}"#,
                "not a valid group id",
            ),
            (
                r#""name":{"t":1796400050000,"v":"Affect"}"#,
                r#""name":{"t":1796400050000,"v":"Affect"},"merged_into":{"t":1,"v":"c_5k2m9x1qab"}"#,
                "not of the same kind",
            ),
            (
                r#""name":{"t":1796400100000,"v":"Joy"}"#,
                r#""name":{"t":1796400100000,"v":"Joy"},"merged_into":{"t":1,"v":"g_2b7d9k3mzz"}"#,
                "not of the same kind",
            ),
            (
                r#""name":{"t":1796400100000,"v":"Joy"}"#,
                r#""children":{"t":1,"v":[]},"name":{"t":1796400100000,"v":"Joy"}"#,
                "has \"children\"",
            ),
            (
                r#"["c_8h3n4p7rcd","c_5k2m9x1qab"]"#,
                r#"["c_8h3n4p7rcd","c_8h3n4p7rcd"]"#,
                "lists a node twice",
            ),
            (
                r#""v":["g_2b7d9k3mzz"]}"#,
                r#""v":["g_2b7d9k3mzz","g_2b7d9k3mzz"]}"#,
                "lists a node twice",
            ),
            (r##""v":"#e5a50a""##, r##""v":"#E5A50A""##, "not a color"),
            (r##""v":"#e5a50a""##, r#""v":"red""#, "not a color"),
            (r#""v":"Joy""#, r#""v":"""#, "must be 1–200"),
            (
                r#""text":"sarcasm?""#,
                &format!(r#""text":"{}""#, "x".repeat(10_001)),
                "must be 1–10000",
            ),
            (r#""text":"sarcasm?""#, r#""text":" ""#, "must be 1–10000"),
            (
                r#""posted":1796400912345"#,
                r#""posted":1796400912346"#,
                "after it was last written",
            ),
            (
                r#""text":"sarcasm?""#,
                r#""deleted":true,"text":"sarcasm?""#,
                "deleted but still has text",
            ),
            (
                r#""reply_to":"m_2b7d9k3mzz""#,
                r#""reply_to":"m_8h3n4p7rcd""#,
                "answers itself",
            ),
            (
                r#""reply_to":"m_2b7d9k3mzz""#,
                r#""reply_to":"c_2b7d9k3mzz""#,
                "comment id",
            ),
            (
                r#""text":"sarcasm?""#,
                r#""text":"sarcasm?","x":1"#,
                "unknown field `x`",
            ),
            (
                r#""v":"Alex""#,
                &format!(r#""v":"{}""#, "x".repeat(81)),
                "must be 1–80",
            ),
            (r#""v":"Joy""#, r#""v":"J\toy""#, "control characters"),
            (r#""field":"response""#, r#""field":"nope""#, "has no field"),
            (r#""page_size":50"#, r#""page_size":5"#, "page size"),
            (
                r#""units": {"#,
                r#""units": {"R_1a2b|Q1": {},"#,
                "appears twice",
            ),
            (
                r#""name": {"t":1796400000000,"v":"Alex"},"#,
                "",
                "missing field `name`",
            ),
            (
                r#""root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]}"#,
                r#""root_children": null"#,
                "invalid type: null",
            ),
            (
                r#""discuss":{"c":281637405,"t":1796400900001,"v":true}"#,
                r#""discuss":{"c":281637405,"t":1796400900001}"#,
                "missing field `v`",
            ),
        ];
        for (from, to, expected) in cases {
            assert!(EXAMPLE.contains(from), "{from}");
            let bad = EXAMPLE.replacen(from, to, 1);
            let err = parse(bad.as_bytes(), &project(), &data()).unwrap_err();
            assert!(
                err.message.contains(expected),
                "{expected:?} not in {:?}",
                err.message
            );
        }
    }

    #[test]
    fn problems_are_classified() {
        let newer = EXAMPLE.replace(r#""version": "3.0""#, r#""version": "99.0""#);
        let code = |bytes: &[u8]| parse(bytes, &project(), &data()).unwrap_err().code;
        assert_eq!(code(newer.as_bytes()), ErrorCode::NewerVersion);
        let older = EXAMPLE.replace(r#""version": "3.0""#, r#""version": "2.0""#);
        assert_eq!(code(older.as_bytes()), ErrorCode::OlderVersion);
        let other = EXAMPLE.replace(PROJECT, "p_0000000000");
        assert_eq!(code(other.as_bytes()), ErrorCode::WrongProject);
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(code(&big), ErrorCode::LimitExceeded);
        assert_eq!(code(b"{"), ErrorCode::InvalidFile);
    }

    #[test]
    fn every_proper_prefix_is_rejected() {
        let data = data();
        for end in 0..EXAMPLE.len() - 1 {
            assert!(
                parse(&EXAMPLE.as_bytes()[..end], &project(), &data).is_err(),
                "prefix {end}"
            );
        }
    }

    #[test]
    fn join_keeps_the_later_register_and_breaks_ties_by_value() {
        let a = example();
        let mut b = example();
        b.name = Reg::new(a.name.t + 1, "Alexandra".into());
        let q2 = UnitId::parse("R_1a2b|Q2").unwrap();
        let id = CommentId::parse("m_5k2m9x1qab").unwrap();
        let comments = &mut b.units.get_mut(&q2).unwrap().comments;
        let mut older = comments[&id].clone();
        older.t = 1;
        older.v.text = "older".into();
        let mut added = comments[&id].clone();
        added.v.text = "only in b".into();
        comments.insert(id.clone(), older);
        let other = CommentId::parse("m_0000000001").unwrap();
        comments.insert(other.clone(), added);
        let j = join(&a, &b).unwrap();
        assert_eq!(j.name.v, "Alexandra");
        assert_eq!(j.units[&q2].comments[&id].v.text, "sarcasm?");
        assert_eq!(j.units[&q2].comments[&other].v.text, "only in b");
        let mut c = example();
        c.name = Reg::new(a.name.t, "Zed".into()); // same stamp: higher bytes win
        assert_eq!(join(&a, &c).unwrap().name.v, "Zed");
        assert_eq!(join(&c, &a).unwrap().name.v, "Zed");
        let mut d = example();
        d.coder = CoderId::parse("bo-91be").unwrap();
        assert!(join(&a, &d).is_err());
    }

    #[test]
    fn a_document_says_what_it_has_from_each_copy() {
        let [desk, laptop] = [0, 281_637_405].map(|n| CopyNumber::try_from(n).unwrap());
        let bo = CoderId::parse("bo-91be").unwrap();
        // As long as there is only one copy, there is nothing to say.
        let mut a = CoderDoc::new(project(), bo, Reg::new(5, "Bo".into()));
        a.goes_on(Stamp { t: 5, copy: desk });
        assert!(a.copies.is_empty());
        assert_eq!(a.known(), BTreeMap::from([(desk, 5)]));
        // Then they work in another one, and in both.
        let mut b = a.clone();
        let there = Stamp { t: 9, copy: laptop };
        b.goes_on(there);
        b.name = there.reg("Bob".into());
        assert_eq!(b.copies, BTreeMap::from([(desk, 5), (laptop, 9)]));
        a.name = Reg::new(9, "Boris".into());
        assert_eq!(a.known(), BTreeMap::from([(desk, 9)]));
        // Both have what comes of it, and at the same stamp the higher number counts.
        let both = join(&a, &b).unwrap();
        assert_eq!(both, join(&b, &a).unwrap());
        assert_eq!(both.copies, BTreeMap::from([(desk, 9), (laptop, 9)]));
        assert_eq!(both.name, b.name);
        assert_eq!(parse(&write(&both), &project(), &data()).unwrap(), both);
    }
}
