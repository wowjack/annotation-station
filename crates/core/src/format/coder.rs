//! Coder files, `coders/<coder-id>.json` (FORMATS §4): strict parse with every rule of
//! §4.4, the canonical writer of §1.5, and the join of §5.2.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;

use serde::{Deserialize, Deserializer, Serialize};

use super::json::{self, Layout, Lines, Strict, unique_map};
use super::registers::Registers;
use super::{ProjectFile, parse_versioned};
use crate::data::Data;
use crate::error::{CoreError, ErrorCode, Result};
use crate::ids::{
    BatchId, CodeId, CodebookId, CoderId, CommentId, NodeId, ProjectId, UnitId, truncate,
};
use crate::model::{
    CopyNumber, MAX_CODER_NAME, MAX_NODE_NAME, MAX_TEXT, MAX_TIME_MS, Reg, Stamp, check_text,
};
use crate::setup::Setup;

pub use super::registers::{
    CodeSet, CodebookRegs, Coding, Comment, CommentedOn, LeftOutRegs, NodeRegs, Part, RowVersion,
    Said, UnitRegs,
};

/// Coder file size (FORMATS §1.6): 20 MB, counted as 20 × 2^20 bytes.
pub const MAX_FILE_BYTES: usize = 20 * 1024 * 1024;
/// Nodes in a codebook (FORMATS §1.6).
pub const MAX_NODES: usize = 10_000;

/// One coder file: this coder's latest write to every register they ever wrote.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoderDoc {
    pub project: ProjectId,
    pub coder: CoderId,
    pub name: Reg<String>,
    /// Personal: the codebook this coder codes with; the original one if absent.
    #[serde(default, deserialize_with = "Strict::read")]
    pub uses: Option<Reg<CodebookId>>,
    /// Up to which stamp this version of the document has what they did in each of their copies of
    /// the project. Empty as long as there is only one: then it has all of it up to its last stamp.
    #[serde(default, deserialize_with = "Strict::read")]
    pub copies: BTreeMap<CopyNumber, u64>,
    /// Personal: this coder's work on each unit.
    #[serde(default, deserialize_with = "Strict::read")]
    pub units: BTreeMap<UnitId, UnitRegs>,
    /// Personal: their comments on codes and groups.
    #[serde(default, deserialize_with = "unique_maps")]
    pub code_comments: BTreeMap<NodeId, Comments>,
    /// Personal: when they learned of changes of codes: for each of its registers, a register of
    /// the stamp it had.
    #[serde(default, deserialize_with = "unique_maps")]
    pub noticed: BTreeMap<CodeId, NoticedRegs>,
    /// Shared: what the columns of the data are for.
    #[serde(default, deserialize_with = "Strict::read")]
    pub setup: Option<Reg<Setup>>,
    /// Shared: whether units are coded independently.
    #[serde(default, deserialize_with = "Strict::read")]
    pub independent: Option<Reg<bool>>,
    /// Shared: which version of a unit counts, if it does.
    #[serde(default, deserialize_with = "Strict::read")]
    pub rows: BTreeMap<UnitId, Reg<RowVersion>>,
    /// Shared: `false` leaves the batch out.
    #[serde(default, deserialize_with = "Strict::read")]
    pub batches: BTreeMap<BatchId, Reg<bool>>,
    /// Shared: what is left out of each coder's work.
    #[serde(default, deserialize_with = "Strict::read")]
    pub left_out: BTreeMap<CoderId, LeftOutRegs>,
    /// Shared: the codebooks this coder made or changed.
    #[serde(default, deserialize_with = "Strict::read")]
    pub codebooks: BTreeMap<CodebookId, CodebookRegs>,
}

/// The comments on one thing.
pub type Comments = BTreeMap<CommentId, Reg<Comment>>;

/// When a coder learned of a change of a code: for each of its registers that can be news, a register
/// of the stamp it had.
pub type NoticedRegs = BTreeMap<Part, Reg<u64>>;
const NOTICED: [Part; 5] = [
    Part::Deleted,
    Part::Description,
    Part::Made,
    Part::MergedInto,
    Part::Name,
];

/// A map whose values are maps, for `deserialize_with`: in none of them a key appears twice.
fn unique_maps<'de, D, K, V>(d: D) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Ord + Deserialize<'de> + Display,
    V: Strict<'de>,
{
    #[derive(Deserialize)]
    #[serde(bound = "V: Strict<'de>")]
    struct Inner<V>(#[serde(deserialize_with = "Strict::read")] V);
    let outer = unique_map(d)?.into_iter();
    Ok(outer.map(|(key, Inner(map))| (key, map)).collect())
}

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
        self.stamps(&"", &mut |_, at| max = max.max(at.t));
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

    /// Notes that the coder went on from `before` in one of their copies, if there are several.
    pub fn went_on(&mut self, before: &Self, at: Stamp) {
        let several = !before.copies.is_empty() || at.copy != CopyNumber::FIRST;
        if several && self != before {
            self.copies = before.known();
            self.copies.insert(at.copy, at.t);
        }
    }

    pub fn unit_mut(&mut self, id: &UnitId) -> &mut UnitRegs {
        self.units.entry(id.clone()).or_default()
    }

    pub fn book_mut(&mut self, id: &CodebookId) -> &mut CodebookRegs {
        self.codebooks.entry(id.clone()).or_default()
    }

    pub fn left_out_mut(&mut self, coder: &CoderId) -> &mut LeftOutRegs {
        self.left_out.entry(coder.clone()).or_default()
    }

    pub fn comments_mut(&mut self, on: &CommentedOn) -> &mut Comments {
        match on {
            CommentedOn::Unit { unit } => &mut self.unit_mut(unit).comments,
            CommentedOn::Node { node } => self.code_comments.entry(node.clone()).or_default(),
        }
    }

    /// Writes what they say about a unit with a codebook.
    pub fn code(&mut self, unit: &UnitId, book: &CodebookId, coding: Coding, at: Stamp) {
        let regs = self.unit_mut(unit);
        regs.codes = Some(at.reg(coding));
        regs.codebook = Some(at.reg(book.clone()));
    }

    /// Every comment, on units and on nodes.
    pub fn comments(&self) -> impl Iterator<Item = (&CommentId, &Reg<Comment>)> {
        let on_units = self.units.values().map(|u| &u.comments);
        on_units.chain(self.code_comments.values()).flatten()
    }

    /// The same by what they are on.
    pub fn comments_on(&self) -> impl Iterator<Item = (CommentedOn, &Comments)> {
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

impl Registers for CoderDoc {
    fn join(&mut self, other: &Self) {
        if !self.copies.is_empty() || !other.copies.is_empty() {
            self.copies = self.known();
            for (copy, t) in other.known() {
                let until = self.copies.entry(copy).or_default();
                *until = t.max(*until);
            }
        }
        self.name.join(&other.name);
        self.uses.join(&other.uses);
        self.units.join(&other.units);
        self.code_comments.join(&other.code_comments);
        self.noticed.join(&other.noticed);
        self.setup.join(&other.setup);
        self.independent.join(&other.independent);
        self.rows.join(&other.rows);
        self.batches.join(&other.batches);
        self.left_out.join(&other.left_out);
        self.codebooks.join(&other.codebooks);
    }

    fn stamps(&self, _: &dyn Display, see: &mut dyn FnMut(&dyn Display, Stamp)) {
        for (copy, t) in &self.copies {
            see(&format_args!("copy {copy}"), Stamp { t: *t, copy: *copy });
        }
        self.name.stamps(&"name", see);
        self.uses.stamps(&"uses", see);
        self.units.stamps(&"units", see);
        self.code_comments.stamps(&"code_comments", see);
        self.noticed.stamps(&"noticed", see);
        self.setup.stamps(&"setup", see);
        self.independent.stamps(&"independent", see);
        self.rows.stamps(&"rows", see);
        self.batches.stamps(&"batches", see);
        self.left_out.stamps(&"left_out", see);
        self.codebooks.stamps(&"codebooks", see);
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
    (docs.values()).try_for_each(|doc| check_own_comment_ids(doc, &mut known))
}

/// The same for one more document, after those with the ids that are `known`.
fn check_own_comment_ids<'a>(doc: &'a CoderDoc, known: &mut BTreeSet<&'a CommentId>) -> Result<()> {
    match doc.comments().find(|(id, _)| !known.insert(*id)) {
        Some((id, _)) => Err(CoreError::invalid_file(format!(
            "two comments have the id {id}, and one of them is by {}",
            doc.coder
        ))),
        None => Ok(()),
    }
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
/// large), `newer_version`, `wrong_project` or `invalid_file`.
pub fn parse(bytes: &[u8], project: &ProjectId, data: &Data) -> Result<CoderDoc> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CoreError::limit(format!(
            "the file is {} bytes; a coder file can be at most 20 MB",
            bytes.len()
        )));
    }
    let doc: CoderDoc = parse_versioned(bytes, "coder")?;
    if &doc.project != project {
        return Err(CoreError::new(
            ErrorCode::WrongProject,
            format!("the file belongs to project {}, not {project}", doc.project),
        ));
    }
    validate(&doc, data).map_err(|e| match e.code {
        ErrorCode::LimitExceeded => e,
        _ => CoreError::invalid_file(e.message),
    })?;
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
    doc.stamps(&"", &mut |place, Stamp { t, copy }| {
        let what = || truncate(&place.to_string());
        if wrong.is_some() {
        } else if !(1..=MAX_TIME_MS).contains(&t) {
            wrong = Some(format!(
                "{} has the stamp {t}, outside 1–{MAX_TIME_MS}",
                what()
            ));
        } else if known.get(&copy).is_none_or(|until| t > *until) {
            wrong = Some(format!(
                "{} has the stamp {t} of the copy {copy}, which \"copies\" does not cover",
                what()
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
        for (part, reg) in regs {
            let least = u64::from(*part != Part::Made);
            if !NOTICED.contains(part) || !(least..=reg.t).contains(&reg.v) {
                return Err(CoreError::invalid_file(format!(
                    "\"noticed\" of code {id} names a stamp later than its own, or none"
                )));
            }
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
        for Reg { v, .. } in node.0.values() {
            match v {
                Said::Children(_) if id.as_code().is_some() => {
                    return bad(format!("{what} is a code but has \"children\""));
                }
                Said::Children(order) if repeats(order) => {
                    return bad(format!("\"children\" of {what} lists a node twice"));
                }
                Said::MergedInto(Some(into)) if into.kind() != id.kind() => {
                    return bad(format!(
                        "{what} is merged into {into}, which is not of the same kind"
                    ));
                }
                Said::Name(name) => {
                    check_text(
                        &format!("the name of {what}"),
                        name,
                        1,
                        MAX_NODE_NAME,
                        false,
                    )?;
                }
                Said::Description(text) => {
                    check_text(
                        &format!("the description of {what}"),
                        text,
                        0,
                        MAX_TEXT,
                        true,
                    )?;
                }
                _ => {}
            }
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
    fn some<K: Display, V: Serialize>(lines: &mut Lines, name: &str, map: &BTreeMap<K, V>) {
        if !map.is_empty() {
            lines.map(name, map);
        }
    }
    json::file("coder", Layout::Canonical, |file| {
        file.member("project", &doc.project);
        file.member("coder", &doc.coder);
        file.member("name", &doc.name);
        file.some("uses", &doc.uses);
        some(file, "copies", &doc.copies);
        file.map("units", &doc.units);
        some(file, "code_comments", &doc.code_comments);
        some(file, "noticed", &doc.noticed);
        file.some("setup", &doc.setup);
        file.some("independent", &doc.independent);
        some(file, "rows", &doc.rows);
        some(file, "batches", &doc.batches);
        if !doc.left_out.is_empty() {
            file.object("left_out", |coders| {
                for (coder, regs) in &doc.left_out {
                    coders.object(coder.as_str(), |lines| {
                        lines.some("all", &regs.all);
                        some(lines, "units", &regs.units);
                        some(lines, "comments", &regs.comments);
                    });
                }
            });
        }
        file.object("codebooks", |books| {
            for (id, book) in &doc.codebooks {
                books.object(id.as_str(), |lines| {
                    lines.some("name", &book.name);
                    lines.some("from", &book.from);
                    lines.some("deleted", &book.deleted);
                    lines.some("locked", &book.locked);
                    lines.some("root_children", &book.root_children);
                    lines.map("nodes", &book.nodes);
                    lines.map("consensus", &book.consensus);
                });
            }
        });
    })
}

/// Two documents of the same project and coder combined: for every register, the entry
/// with the highest `(t, c, canonical bytes of v)`. Commutative, associative, idempotent.
/// Refused if a comment is on something else in each.
pub fn join(a: &CoderDoc, b: &CoderDoc) -> Result<CoderDoc> {
    if a.project != b.project || a.coder != b.coder {
        return Err(CoreError::invalid_request(
            "only documents of the same project and coder can be joined",
        ));
    }
    let mut both = a.clone();
    Registers::join(&mut both, b);
    check_own_comment_ids(&both, &mut BTreeSet::new())?;
    Ok(both)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const PROJECT: &str = "p_4f8k2m9x1q";

    /// Three batches with the units of the example, each with other responses.
    pub(crate) fn data() -> Data {
        let batch = |id: &str, added: u64| {
            let text = format!(
                r#"{{"format":"annotation-station/data","version":"1.0","project":"{PROJECT}",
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
"version": "1.0",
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
"R_1a2b|Q2": {"checked":{"t":1796401300000,"v":true},"codebook":{"t":1796401100000,"v":"b_7q2w4e6r8t"},"coded":{"t":1796401100000,"v":1796400950000},"codes":{"t":1796401100000,"v":[]},"comments":{"m_5k2m9x1qab":{"c":281637405,"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}},"flag":{"c":281637405,"t":1796400900001,"v":true},"noticed":{"t":1796401200000,"v":"d_6p8r0s2t4v"}}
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
        assert!(units().any(|u| u.flag.is_some()));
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
        let there = |part: &Part| nodes().any(|n| n.0.contains_key(part));
        assert!(Part::ALL.iter().all(there));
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
            "{\n\"format\": \"annotation-station/coder\",\n\"version\": \"1.0\",\n\"project\": \"p_4f8k2m9x1q\",\n\"coder\": \"bo-91be\",\n\"name\": {\"t\":5,\"v\":\"Bo\"},\n\"units\": {},\n\"codebooks\": {}\n}\n"
        );
        assert_eq!(parse(text.as_bytes(), &project(), &data()).unwrap(), doc);
        let bare = r#"{"format":"annotation-station/coder","version":"1.0","project":"p_4f8k2m9x1q","coder":"bo-91be","name":{"t":5,"v":"Bo"}}"#;
        assert_eq!(parse(bare.as_bytes(), &project(), &data()).unwrap(), doc);
    }

    #[test]
    fn a_codebook_with_too_many_nodes_exceeds_a_limit() {
        let with = |n: usize| {
            let nodes = (0..n).map(|i| format!(r#""c_{i:010}": {{}}"#));
            let nodes = nodes.collect::<Vec<_>>().join(",");
            let text = format!(
                r#"{{"format":"annotation-station/coder","version":"1.0","project":"{PROJECT}",
                "coder":"bo-91be","name":{{"t":5,"v":"Bo"}},
                "codebooks":{{"b_0000000000":{{"nodes":{{{nodes}}}}}}}}}"#
            );
            parse(text.as_bytes(), &project(), &data())
        };
        assert!(with(MAX_NODES).is_ok());
        let e = with(MAX_NODES + 1).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert!(e.message.contains("more than 10000 nodes"), "{}", e.message);
    }

    /// Bytes around the JSON, and more of it after the end, are not passed over.
    #[test]
    fn a_file_is_one_json_value_and_nothing_else() {
        let read = |bytes: &[u8]| parse(bytes, &project(), &data());
        assert!(read(&[b" \n", EXAMPLE.as_bytes(), b"\n "].concat()).is_ok());
        for bytes in [
            [b"\xEF\xBB\xBF", EXAMPLE.as_bytes()].concat(),
            [EXAMPLE.as_bytes(), b"{}"].concat(),
            [EXAMPLE.as_bytes(), b"\0"].concat(),
        ] {
            assert_eq!(read(&bytes).unwrap_err().code, ErrorCode::InvalidFile);
        }
    }

    #[test]
    fn a_file_can_be_as_large_as_the_limit() {
        let padded = |bytes: usize| {
            let mut file = EXAMPLE.as_bytes().to_vec();
            file.resize(bytes, b' ');
            parse(&file, &project(), &data())
        };
        assert!(padded(MAX_FILE_BYTES).is_ok());
        let e = padded(MAX_FILE_BYTES + 1).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
    }

    /// FORMATS §4.4: every rule has a rejecting case (the example is the accepting one).
    #[test]
    fn every_validation_rule_rejects() {
        let cases: &[(&str, &str, &str)] = &[
            (
                r#"{"description":{"t":1796401200000,"v":1796400700000}}"#,
                r#"{"description":{"t":1796401200000,"v":1796400700000},"description":{"t":1796401200000,"v":1}}"#,
                "appears twice",
            ),
            (
                r#""reply_to":"m_2b7d9k3mzz""#,
                r#""reply_to":null"#,
                "invalid type: null",
            ),
            (
                r#""codes":{"field":"response","#,
                r#""codes":{"codebook":null,"field":"response","#,
                "invalid type: null",
            ),
            (r#""units": {"#, r#""units": null, "x": {"#, "invalid type"),
            (
                r#""version": "1.0","#,
                r#""version": "1.0", "extra": 0,"#,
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
                "comments m_5k2m9x1qab has the stamp 1796400912345 of the copy 281637405, which \"copies\" does not cover",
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
                r#""flag":{"c":281637405"#,
                r#""flag":{"c":0"#,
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
                r#""flag":{"c":281637405,"t":1796400900001,"v":true}"#,
                r#""flag":{"c":281637405,"t":1796400900001,"v":true,"x":1}"#,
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
                "names a stamp later than its own, or none",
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
                "left_out bo-91be all has the stamp 0",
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
                r#""flag":{"c":281637405,"t":1796400900001,"v":true}"#,
                r#""flag":{"c":281637405,"t":1796400900001}"#,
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
        let newer = EXAMPLE.replace(r#""version": "1.0""#, r#""version": "99.0""#);
        let code = |bytes: &[u8]| parse(bytes, &project(), &data()).unwrap_err().code;
        assert_eq!(code(newer.as_bytes()), ErrorCode::NewerVersion);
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
    fn a_comment_is_on_one_thing_in_both_documents() {
        let doc = example();
        let (on, comment) = (doc.units.iter())
            .find_map(|(unit, regs)| Some((unit.clone(), regs.comments.first_key_value()?)))
            .map(|(unit, (id, comment))| (unit, (id.clone(), comment.clone())))
            .unwrap();
        let elsewhere = doc.units.keys().find(|unit| **unit != on).unwrap().clone();
        let mut moved = doc.clone();
        moved.units.get_mut(&on).unwrap().comments.clear();
        let regs = moved.units.get_mut(&elsewhere).unwrap();
        regs.comments.insert(comment.0.clone(), comment.1);
        for (a, b) in [(&doc, &moved), (&moved, &doc)] {
            let refused = join(a, b).unwrap_err();
            assert!(refused.message.contains(comment.0.as_str()), "{refused}");
        }
        assert!(join(&moved, &moved).is_ok());
    }

    #[test]
    fn a_document_says_what_it_has_from_each_copy() {
        let [desk, laptop] = [0, 281_637_405].map(|n| CopyNumber::try_from(n).unwrap());
        let bo = CoderId::parse("bo-91be").unwrap();
        // As long as there is only one copy, there is nothing to say.
        let mut a = CoderDoc::new(project(), bo.clone(), Reg::new(5, "Bo".into()));
        let before = CoderDoc::new(project(), bo, Reg::new(4, "B".into()));
        a.went_on(&before, Stamp { t: 5, copy: desk });
        assert!(a.copies.is_empty());
        assert_eq!(a.known(), BTreeMap::from([(desk, 5)]));
        // Then they work in another one, and in both.
        let mut b = a.clone();
        let there = Stamp { t: 9, copy: laptop };
        b.name = there.reg("Bob".into());
        b.went_on(&a, there);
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
