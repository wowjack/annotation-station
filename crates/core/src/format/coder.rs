//! Coder files, `coders/<coder-id>.json` (FORMATS §4): strict parse with every rule of
//! §4.4, the canonical writer of §1.5, and the join of §5.2. Earlier versions are read into
//! the structure of the current one.

use std::collections::{BTreeMap, BTreeSet};

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::json::{canonical, present, present_unique_map, push_string, unique_map};
use super::parse_strict;
use crate::error::{CoreError, Result};
use crate::ids::{
    CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, ProjectId, UnitId, truncate,
};
use crate::model::{
    Color, Dataset, MAX_CODER_NAME, MAX_NODE_NAME, MAX_TEXT, MAX_TIME_MS, Reg, check_text,
};
use crate::setup::Setup;

/// The version this build writes. It also reads version 4, whose units have a note instead of
/// comments, version 3, whose setup has no filters either, version 2, whose one codebook is the
/// original codebook of version 3, and version 1, which had views instead of a setup; nothing
/// of them is kept (FORMATS §4.7).
pub const VERSION: u64 = 5;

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

/// One comment on a unit, by the coder whose file holds it (FORMATS §4.3).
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

/// A coder's personal registers for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitRegs {
    /// The codebook `codes` was written with; the original one if absent.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub codebook: Option<Reg<CodebookId>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub codes: Option<Reg<CodeSet>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub discuss: Option<Reg<bool>>,
    /// Versions 1–4 only: one note, read as a comment (FORMATS §4.7).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub note: Option<Reg<String>>,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "unique_map"
    )]
    pub comments: BTreeMap<CommentId, Reg<Comment>>,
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
    /// Codes only.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub merged_into: Option<Reg<Option<CodeId>>>,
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
    /// The team-agreed set for a unit; empty means cleared.
    #[serde(default, deserialize_with = "unique_map")]
    pub consensus: BTreeMap<UnitId, Reg<CodeSet>>,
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
    /// Personal layer.
    pub units: BTreeMap<UnitId, UnitRegs>,
    /// Shared: what the columns of the data are for.
    pub setup: Option<Reg<Setup>>,
    /// Shared: the codebooks this coder made or changed.
    pub codebooks: BTreeMap<CodebookId, CodebookRegs>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[allow(dead_code)] // checked by `check_header`
    format: String,
    version: u64,
    project: ProjectId,
    coder: CoderId,
    name: Reg<String>,
    #[serde(default, deserialize_with = "present")]
    uses: Option<Reg<CodebookId>>,
    #[serde(default, deserialize_with = "unique_map")]
    units: BTreeMap<UnitId, UnitRegs>,
    #[serde(default, deserialize_with = "present")]
    setup: Option<Reg<Setup>>,
    #[serde(default, deserialize_with = "present_unique_map")]
    codebooks: Option<BTreeMap<CodebookId, CodebookRegs>>,
    // Versions 1 and 2.
    #[serde(default, deserialize_with = "present_unique_map")]
    codebook: Option<BTreeMap<NodeId, NodeRegs>>,
    #[serde(default, deserialize_with = "present")]
    root_children: Option<Reg<Vec<NodeId>>>,
    #[serde(default, deserialize_with = "present_unique_map")]
    consensus: Option<BTreeMap<UnitId, Reg<CodeSet>>>,
    // Version 1.
    #[serde(default, deserialize_with = "present")]
    views: Option<IgnoredAny>,
}

impl CoderDoc {
    /// A document with nothing but the coder's name.
    pub fn new(project: ProjectId, coder: CoderId, name: Reg<String>) -> Self {
        Self {
            project,
            coder,
            name,
            uses: None,
            units: BTreeMap::new(),
            setup: None,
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
        let mut max = self.name.t;
        let mut see = |t: u64| max = max.max(t);
        self.uses.iter().for_each(|r| see(r.t));
        for u in self.units.values() {
            u.codebook.iter().for_each(|r| see(r.t));
            u.codes.iter().for_each(|r| see(r.t));
            u.discuss.iter().for_each(|r| see(r.t));
            u.note.iter().for_each(|r| see(r.t));
            u.comments.values().for_each(|r| see(r.t));
        }
        self.setup.iter().for_each(|r| see(r.t));
        for b in self.codebooks.values() {
            b.name.iter().for_each(|r| see(r.t));
            b.from.iter().for_each(|r| see(r.t));
            b.locked.iter().for_each(|r| see(r.t));
            b.root_children.iter().for_each(|r| see(r.t));
            for n in b.nodes.values() {
                for_each_stamp(n, &mut see);
            }
            b.consensus.values().for_each(|r| see(r.t));
        }
        max
    }
}

fn for_each_stamp(n: &NodeRegs, see: &mut impl FnMut(u64)) {
    n.children.iter().for_each(|r| see(r.t));
    n.color.iter().for_each(|r| see(r.t));
    n.deleted.iter().for_each(|r| see(r.t));
    n.description.iter().for_each(|r| see(r.t));
    n.merged_into.iter().for_each(|r| see(r.t));
    n.name.iter().for_each(|r| see(r.t));
    n.parent.iter().for_each(|r| see(r.t));
}

fn check_counts(doc: &CoderDoc) -> Result<()> {
    if doc.codebooks.values().any(|b| b.nodes.len() > MAX_NODES) {
        return Err(CoreError::limit(format!(
            "a codebook has more than {MAX_NODES} nodes"
        )));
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

/// Strict parse: every rule of FORMATS §4.4. Errors carry `detail.problem` =
/// `too_large`, `newer_version`, `wrong_project` or `invalid`.
pub fn parse(bytes: &[u8], project: &ProjectId, dataset: &Dataset) -> Result<CoderDoc> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CoreError::limit(format!(
            "the file is {} bytes; a coder file can be at most 20 MB",
            bytes.len()
        ))
        .with("problem", "too_large"));
    }
    let raw: Raw = parse_strict(bytes, "coder", VERSION).map_err(|e| {
        let p = if e.code == crate::error::ErrorCode::NewerVersion {
            "newer_version"
        } else {
            "invalid"
        };
        e.with("problem", p)
    })?;
    let v = raw.version;
    let members = [
        ("setup", raw.setup.is_some(), v >= 2),
        ("views", raw.views.is_some(), v == 1),
        ("codebook", raw.codebook.is_some(), v <= 2),
        ("root_children", raw.root_children.is_some(), v <= 2),
        ("consensus", raw.consensus.is_some(), v <= 2),
        ("uses", raw.uses.is_some(), v >= 3),
        ("codebooks", raw.codebooks.is_some(), v >= 3),
        (
            "setup.filters",
            raw.setup.as_ref().is_some_and(|s| !s.v.filters.is_empty()),
            v >= 4,
        ),
        (
            "units[…].codebook",
            raw.units.values().any(|u| u.codebook.is_some()),
            v >= 3,
        ),
        (
            "units[…].note",
            raw.units.values().any(|u| u.note.is_some()),
            v <= 4,
        ),
        (
            "units[…].comments",
            raw.units.values().any(|u| !u.comments.is_empty()),
            v >= 5,
        ),
    ];
    let foreign = members
        .iter()
        .find(|(_, present, allowed)| *present && !allowed);
    if let Some((member, ..)) = foreign {
        return Err(CoreError::invalid_file(format!(
            "unknown field `{member}` in version {} of this file",
            raw.version
        ))
        .with("problem", "invalid"));
    }
    if &raw.project != project {
        return Err(CoreError::invalid_file(format!(
            "the file belongs to project {}, not {project}",
            raw.project
        ))
        .with("problem", "wrong_project"));
    }
    let mut codebooks = raw.codebooks.unwrap_or_default();
    // Before version 3 the one codebook was the original one.
    let original = CodebookRegs {
        root_children: raw.root_children,
        nodes: raw.codebook.unwrap_or_default(),
        consensus: raw.consensus.unwrap_or_default(),
        ..CodebookRegs::default()
    };
    if !original.is_empty() {
        codebooks.insert(CodebookId::original(), original);
    }
    let mut units = raw.units;
    // Before version 5 a coder had one note on a unit; it is their comment there. A note
    // emptied is that comment deleted, so a copy of the file from before it was emptied does
    // not bring it back.
    for (unit, regs) in &mut units {
        if let Some(note) = regs.note.take() {
            let comment = Comment {
                deleted: note.v.is_empty(),
                text: note.v,
                reply_to: None,
                posted: note.t,
            };
            regs.comments
                .insert(note_comment(&raw.coder, unit), Reg::new(note.t, comment));
        }
    }
    let doc = CoderDoc {
        project: raw.project,
        coder: raw.coder,
        name: raw.name,
        uses: raw.uses,
        units,
        setup: raw.setup,
        codebooks,
    };
    validate(&doc, dataset)
        .map_err(|e| CoreError::invalid_file(e.message).with("problem", "invalid"))?;
    Ok(doc)
}

/// The id of the comment a note of version 1–4 becomes: the same for every copy of the file,
/// so that copies read apart still join (FORMATS §4.7).
pub fn note_comment(coder: &CoderId, unit: &UnitId) -> CommentId {
    // 64-bit FNV-1a over the coder id, a 0 byte and the unit id; an id takes its first 50 bits.
    let bytes = coder
        .as_str()
        .bytes()
        .chain([0])
        .chain(unit.as_str().bytes());
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let mut entropy = [0; 16];
    entropy[..8].copy_from_slice(&hash.to_be_bytes());
    CommentId::generate(&entropy)
}

/// The rules of FORMATS §4.4 that the types do not already enforce.
pub fn validate(doc: &CoderDoc, dataset: &Dataset) -> Result<()> {
    let bad = |m: String| Err(CoreError::invalid_file(m));
    let stamp = |what: &str, t: u64| -> Result<()> {
        if (1..=MAX_TIME_MS).contains(&t) {
            Ok(())
        } else {
            Err(CoreError::invalid_file(format!(
                "{what} has the stamp {t}, outside 1–{MAX_TIME_MS}"
            )))
        }
    };
    let unit = |id: &UnitId| -> Result<()> {
        if dataset.unit(id).is_some() {
            Ok(())
        } else {
            Err(CoreError::invalid_file(format!(
                "the unit {:?} is not in data/units.json",
                truncate(id.as_str())
            )))
        }
    };
    let distinct = |what: &str, ids: &[NodeId]| -> Result<()> {
        let set: BTreeSet<&NodeId> = ids.iter().collect();
        if set.len() == ids.len() {
            Ok(())
        } else {
            Err(CoreError::invalid_file(format!(
                "{what} lists a node twice"
            )))
        }
    };
    let text = |what: String, s: &str, min, max, multiline| {
        check_text(&what, s, min, max, multiline).map_err(|e| CoreError::invalid_file(e.message))
    };

    stamp("the name", doc.name.t)?;
    text(
        "the coder name".into(),
        &doc.name.v,
        1,
        MAX_CODER_NAME,
        false,
    )?;
    doc.uses.iter().try_for_each(|r| stamp("\"uses\"", r.t))?;
    for (id, regs) in &doc.units {
        unit(id)?;
        let what = format!("unit {:?}", truncate(id.as_str()));
        regs.codebook.iter().try_for_each(|r| stamp(&what, r.t))?;
        regs.codes.iter().try_for_each(|r| stamp(&what, r.t))?;
        regs.discuss.iter().try_for_each(|r| stamp(&what, r.t))?;
        if let Some(note) = &regs.note {
            stamp(&what, note.t)?;
            text(format!("the note on {what}"), &note.v, 0, MAX_TEXT, true)?;
        }
        for (id, comment) in &regs.comments {
            let of = format!("comment {id} on {what}");
            stamp(&of, comment.t)?;
            let c = &comment.v;
            if !(1..=comment.t).contains(&c.posted) {
                return bad(format!(
                    "{of} was posted at {}, after it was last written",
                    c.posted
                ));
            }
            if c.reply_to.as_ref() == Some(id) {
                return bad(format!("{of} answers itself"));
            }
            if c.deleted {
                if !c.text.is_empty() {
                    return bad(format!("{of} is deleted but still has text"));
                }
            } else {
                text(format!("the text of {of}"), &c.text, 1, MAX_TEXT, true)?;
            }
        }
    }
    check_counts(doc).or_else(|e| bad(e.message))?;
    if let Some(setup) = &doc.setup {
        stamp("\"setup\"", setup.t)?;
        (setup.v.validate(dataset.fields()))
            .map_err(|e| CoreError::invalid_file(format!("\"setup\": {}", e.message)))?;
    }
    for (book, regs) in &doc.codebooks {
        let of = format!("codebook {book}");
        if let Some(name) = &regs.name {
            stamp(&of, name.t)?;
            text(
                format!("the name of {of}"),
                &name.v,
                1,
                MAX_NODE_NAME,
                false,
            )?;
        }
        if let Some(from) = &regs.from {
            stamp(&of, from.t)?;
            let set: BTreeSet<&CodebookId> = from.v.iter().collect();
            if set.len() != from.v.len() || set.contains(book) {
                return bad(format!(
                    "\"from\" of {of} lists a codebook twice, or the codebook itself"
                ));
            }
        }
        regs.locked.iter().try_for_each(|r| stamp(&of, r.t))?;
        if let Some(root) = &regs.root_children {
            stamp(&of, root.t)?;
            distinct(&format!("\"root_children\" of {of}"), &root.v)?;
        }
        for (id, node) in &regs.nodes {
            validate_node(id, node, &of)?;
        }
        for (id, set) in &regs.consensus {
            unit(id)?;
            stamp(
                &format!("the consensus for {:?} in {of}", truncate(id.as_str())),
                set.t,
            )?;
        }
    }
    Ok(())
}

/// The rules of FORMATS §4.4 for one node of a codebook.
fn validate_node(id: &NodeId, regs: &NodeRegs, of: &str) -> Result<()> {
    let bad = |m: String| Err(CoreError::invalid_file(m));
    let what = format!("node {id} of {of}");
    let mut result = Ok(());
    for_each_stamp(regs, &mut |t| {
        if result.is_ok() && !(1..=MAX_TIME_MS).contains(&t) {
            result = bad(format!("{what} has the stamp {t}, outside 1–{MAX_TIME_MS}"));
        }
    });
    result?;
    match id {
        NodeId::Group(_) if regs.merged_into.is_some() => {
            return bad(format!("{what} is a group but has \"merged_into\""));
        }
        NodeId::Code(_) if regs.children.is_some() => {
            return bad(format!("{what} is a code but has \"children\""));
        }
        _ => {}
    }
    if let Some(children) = &regs.children {
        let set: BTreeSet<&NodeId> = children.v.iter().collect();
        if set.len() != children.v.len() {
            return bad(format!("\"children\" of {what} lists a node twice"));
        }
    }
    let text = |what: String, s: &str, min, max, multiline| {
        check_text(&what, s, min, max, multiline).map_err(|e| CoreError::invalid_file(e.message))
    };
    if let Some(name) = &regs.name {
        text(
            format!("the name of {what}"),
            &name.v,
            1,
            MAX_NODE_NAME,
            false,
        )?;
    }
    if let Some(description) = &regs.description {
        text(
            format!("the description of {what}"),
            &description.v,
            0,
            MAX_TEXT,
            true,
        )?;
    }
    Ok(())
}

/// The coder id of a file this build cannot parse (a newer version), if it names one.
pub fn peek_coder(bytes: &[u8]) -> Option<CoderId> {
    #[derive(Deserialize)]
    struct Peek {
        coder: Option<String>,
    }
    let peek: Peek = serde_json::from_slice(bytes).ok()?;
    CoderId::parse(&peek.coder?).ok()
}

/// The canonical bytes of a document (FORMATS §1.5, laid out as in §4.1): members one per
/// line in the order of §4.1, each map entry on its own line, a codebook's members and the
/// entries of its maps too, everything else compact with object members in byte order. Empty
/// maps are written as `{}`; absent registers are left out.
pub fn write(doc: &CoderDoc) -> Vec<u8> {
    let nodes: usize = doc.codebooks.values().map(|b| b.nodes.len()).sum();
    let mut out = String::with_capacity(64 * (doc.units.len() + nodes + 8));
    out.push_str("{\n\"format\": \"annotation-station/coder\",\n");
    out.push_str(&format!("\"version\": {VERSION},\n\"project\": "));
    push_string(&mut out, doc.project.as_str());
    out.push_str(",\n\"coder\": ");
    push_string(&mut out, doc.coder.as_str());
    out.push_str(",\n");
    push_reg(&mut out, "name", Some(&doc.name));
    push_reg(&mut out, "uses", doc.uses.as_ref());
    push_map(
        &mut out,
        "units",
        doc.units.iter().map(|(k, v)| (k.as_str(), canonical(v))),
    );
    out.push_str(",\n");
    push_reg(&mut out, "setup", doc.setup.as_ref());
    out.push_str("\"codebooks\": {");
    for (i, (id, book)) in doc.codebooks.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        push_string(&mut out, id.as_str());
        out.push_str(": {\n");
        push_reg(&mut out, "name", book.name.as_ref());
        push_reg(&mut out, "from", book.from.as_ref());
        push_reg(&mut out, "locked", book.locked.as_ref());
        push_reg(&mut out, "root_children", book.root_children.as_ref());
        push_map(
            &mut out,
            "nodes",
            book.nodes.iter().map(|(k, v)| (k.as_str(), canonical(v))),
        );
        out.push_str(",\n");
        push_map(
            &mut out,
            "consensus",
            book.consensus
                .iter()
                .map(|(k, v)| (k.as_str(), canonical(v))),
        );
        out.push_str("\n}");
    }
    out.push_str(if doc.codebooks.is_empty() { "}" } else { "\n}" });
    out.push_str("\n}\n");
    out.into_bytes()
}

/// `"member": <register>,` and a line break, if there is a register.
fn push_reg<T: Serialize>(out: &mut String, member: &str, reg: Option<&Reg<T>>) {
    if let Some(reg) = reg {
        push_string(out, member);
        out.push_str(": ");
        out.push_str(&canonical(reg));
        out.push_str(",\n");
    }
}

fn push_map<'a>(out: &mut String, member: &str, entries: impl Iterator<Item = (&'a str, String)>) {
    out.push('"');
    out.push_str(member);
    out.push_str("\": {");
    let mut any = false;
    for (key, value) in entries {
        out.push_str(if any { ",\n" } else { "\n" });
        push_string(out, key);
        out.push_str(": ");
        out.push_str(&value);
        any = true;
    }
    out.push_str(if any { "\n}" } else { "}" });
}

/// The register with the higher `(t, canonical bytes of v)` (FORMATS §5.2).
fn later<T: Serialize + Clone>(a: &Reg<T>, b: &Reg<T>) -> Reg<T> {
    let a_wins = match a.t.cmp(&b.t) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => canonical(&a.v) >= canonical(&b.v),
    };
    if a_wins { a.clone() } else { b.clone() }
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
/// with the highest `(t, canonical bytes of v)`. Commutative, associative, idempotent.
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
        merged_into: join_opt(&x.merged_into, &y.merged_into),
        name: join_opt(&x.name, &y.name),
        parent: join_opt(&x.parent, &y.parent),
    };
    Ok(CoderDoc {
        project: a.project.clone(),
        coder: a.coder.clone(),
        name: later(&a.name, &b.name),
        uses: join_opt(&a.uses, &b.uses),
        units: join_maps(&a.units, &b.units, |x, y| UnitRegs {
            codebook: join_opt(&x.codebook, &y.codebook),
            codes: join_opt(&x.codes, &y.codes),
            discuss: join_opt(&x.discuss, &y.discuss),
            note: join_opt(&x.note, &y.note),
            comments: join_maps(&x.comments, &y.comments, later),
        }),
        setup: join_opt(&a.setup, &b.setup),
        codebooks: join_maps(&a.codebooks, &b.codebooks, |x, y| CodebookRegs {
            name: join_opt(&x.name, &y.name),
            from: join_opt(&x.from, &y.from),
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
    use crate::model::Unit;

    pub(crate) const PROJECT: &str = "p_4f8k2m9x1q";

    pub(crate) fn dataset() -> Dataset {
        let fields = ["ResponseId", "condition", "question", "response"]
            .map(String::from)
            .to_vec();
        let units = ["R_1a2b|Q1", "R_1a2b|Q2"]
            .iter()
            .map(|id| Unit {
                id: UnitId::parse(id).unwrap(),
                values: vec![String::new(); 4],
            })
            .collect();
        Dataset::new(fields, units).unwrap()
    }

    /// FORMATS §4.1, verbatim.
    pub(crate) const EXAMPLE: &str = r##"{
"format": "annotation-station/coder",
"version": 5,
"project": "p_4f8k2m9x1q",
"coder": "alex-7f3a",
"name": {"t":1796400000000,"v":"Alex"},
"uses": {"t":1796401000000,"v":"b_7q2w4e6r8t"},
"units": {
"R_1a2b|Q1": {"codebook":{"t":1796400845123,"v":"b_0000000000"},"codes":{"t":1796400845123,"v":["c_5k2m9x1qab","c_8h3n4p7rcd"]},"comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}},
"R_1a2b|Q2": {"codebook":{"t":1796401100000,"v":"b_7q2w4e6r8t"},"codes":{"t":1796401100000,"v":[]},"comments":{"m_5k2m9x1qab":{"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}},"discuss":{"t":1796400900001,"v":true}}
},
"setup": {"t":1796400300000,"v":{"codes":{"field":"response","label":"Suggested","names":{"Delight":"c_5k2m9x1qab"},"separator":","},"filters":[{"kind":"disagreement"}],"group_by":["question"],"layout":"focus","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50,"show":[{"field":"response","options":{},"renderer":"text","table":true}]}},
"codebooks": {
"b_0000000000": {
"locked": {"t":1796400990000,"v":true},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"name":{"t":1796400100000,"v":"Joy"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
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
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"name":{"t":1796401050000,"v":"Delight"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {}
}
}
}
"##;

    /// A version 2 file: one codebook, the original one.
    const EXAMPLE_V2: &str = r##"{
"format": "annotation-station/coder",
"version": 2,
"project": "p_4f8k2m9x1q",
"coder": "alex-7f3a",
"name": {"t":1796400000000,"v":"Alex"},
"units": {
"R_1a2b|Q1": {"codes":{"t":1796400845123,"v":["c_5k2m9x1qab","c_8h3n4p7rcd"]}},
"R_1a2b|Q2": {"codes":{"t":1796400900001,"v":[]},"discuss":{"t":1796400900001,"v":true},"note":{"t":1796400912345,"v":"sarcasm?"}}
},
"codebook": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"name":{"t":1796400100000,"v":"Joy"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"setup": {"t":1796400300000,"v":{"codes":{"field":"response","label":"Suggested","names":{"Delight":"c_5k2m9x1qab"},"separator":","},"group_by":["question"],"layout":"focus","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50,"show":[{"field":"response","options":{},"renderer":"text","table":true}]}},
"consensus": {
"R_1a2b|Q1": {"t":1796400999000,"v":["c_8h3n4p7rcd"]}
}
}
"##;

    pub(crate) fn project() -> ProjectId {
        ProjectId::parse(PROJECT).unwrap()
    }

    pub(crate) fn example() -> CoderDoc {
        parse(EXAMPLE.as_bytes(), &project(), &dataset()).unwrap()
    }

    #[test]
    fn the_documented_example_round_trips_byte_for_byte() {
        let doc = example();
        assert_eq!(doc.units.len(), 2);
        assert_eq!(doc.codebooks.len(), 2);
        assert_eq!(doc.codebooks[&CodebookId::original()].nodes.len(), 3);
        assert_eq!(doc.uses().as_str(), "b_7q2w4e6r8t");
        assert_eq!(String::from_utf8(write(&doc)).unwrap(), EXAMPLE);
        assert_eq!(doc.max_stamp(), 1796401100000);
    }

    #[test]
    fn version_2_is_read_as_the_original_codebook() {
        let doc = parse(EXAMPLE_V2.as_bytes(), &project(), &dataset()).unwrap();
        assert_eq!(doc.uses(), CodebookId::original());
        assert_eq!(doc.codebooks.len(), 1);
        let book = &doc.codebooks[&CodebookId::original()];
        assert_eq!((book.nodes.len(), book.consensus.len()), (3, 1));
        assert!(book.root_children.is_some() && book.name.is_none() && book.from.is_none());
        assert!(doc.units.values().all(|u| u.codebook.is_none()));
        // Written back as version 5, it means the same.
        let text = String::from_utf8(write(&doc)).unwrap();
        assert!(text.contains("\"version\": 5,") && text.contains("\"b_0000000000\": {"));
        assert_eq!(parse(text.as_bytes(), &project(), &dataset()).unwrap(), doc);
        // Members of version 3 are not in version 2, and the reverse.
        for (from, to, member) in [
            (
                r#""units": {"#,
                r#""uses": {"t":1,"v":"b_0000000000"},"units": {"#,
                "uses",
            ),
            (
                r#""discuss""#,
                r#""codebook":{"t":1,"v":"b_0000000000"},"discuss""#,
                "units[…].codebook",
            ),
            (
                r#""consensus": {"#,
                r#""codebooks": {},"consensus": {"#,
                "codebooks",
            ),
        ] {
            let bad = EXAMPLE_V2.replacen(from, to, 1);
            let err = parse(bad.as_bytes(), &project(), &dataset()).unwrap_err();
            assert!(
                err.message.contains(&format!("`{member}`")),
                "{}",
                err.message
            );
        }
        for member in ["codebook", "consensus"] {
            let bad = EXAMPLE.replacen(
                "\"units\": {",
                &format!("\"{member}\": {{}},\n\"units\": {{"),
                1,
            );
            let err = parse(bad.as_bytes(), &project(), &dataset()).unwrap_err();
            assert!(
                err.message.contains(&format!("`{member}`")),
                "{}",
                err.message
            );
        }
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
            "{\n\"format\": \"annotation-station/coder\",\n\"version\": 5,\n\"project\": \"p_4f8k2m9x1q\",\n\"coder\": \"bo-91be\",\n\"name\": {\"t\":5,\"v\":\"Bo\"},\n\"units\": {},\n\"codebooks\": {}\n}\n"
        );
        assert_eq!(parse(text.as_bytes(), &project(), &dataset()).unwrap(), doc);
        let bare = r#"{"format":"annotation-station/coder","version":1,"project":"p_4f8k2m9x1q","coder":"bo-91be","name":{"t":5,"v":"Bo"}}"#;
        assert_eq!(parse(bare.as_bytes(), &project(), &dataset()).unwrap(), doc);
    }

    #[test]
    fn version_1_is_read_without_its_views() {
        let old = r#"{"format":"annotation-station/coder","version":1,"project":"p_4f8k2m9x1q","coder":"bo-91be","name":{"t":5,"v":"Bo"},"views":{"v_1a2b3c4d5e":{"t":9,"v":null}}}"#;
        let read = |text: &str| parse(text.as_bytes(), &project(), &dataset());
        let doc = read(old).unwrap();
        assert!(doc.setup.is_none());
        assert_eq!(doc.max_stamp(), 5);
        assert_eq!(
            read(std::str::from_utf8(&write(&doc)).unwrap()).unwrap(),
            doc
        );
        // Each version has its own member.
        for (bad, member) in [
            (old.replace("\"version\":1", "\"version\":2"), "`views`"),
            (
                EXAMPLE_V2.replace("\"version\": 2", "\"version\": 1"),
                "`setup`",
            ),
        ] {
            let err = read(&bad).unwrap_err();
            assert_eq!(err.detail["problem"], "invalid");
            assert!(err.message.contains(member), "{}", err.message);
        }
    }

    /// FORMATS §4.4: every rule has a rejecting case (the example is the accepting one).
    #[test]
    fn every_validation_rule_rejects() {
        let cases: &[(&str, &str, &str)] = &[
            (
                r#""version": 5,"#,
                r#""version": 5, "extra": 0,"#,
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
                r#""discuss":{"t":1796400900001,"v":true}"#,
                r#""discuss":{"t":1796400900001,"v":true,"x":1}"#,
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
                r#""R_1a2b|Q2": {"codebook""#,
                r#""R_9|Q2": {"codebook""#,
                "not in data/units.json",
            ),
            (
                r#""R_1a2b|Q1": {"t":1796400999000"#,
                r#""R_9|Q1": {"t":1796400999000"#,
                "not in data/units.json",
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
                r#""name":{"t":1796400050000,"v":"Affect"},"merged_into":{"t":1,"v":null}"#,
                "has \"merged_into\"",
            ),
            (
                r#""name":{"t":1796400100000,"v":"Joy"}"#,
                r#""name":{"t":1796400100000,"v":"Joy"},"merged_into":{"t":1,"v":"g_2b7d9k3mzz"}"#,
                "not a valid code id",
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
                r#""discuss":{"t":1796400900001,"v":true}"#,
                r#""discuss":{"t":1796400900001}"#,
                "missing field `v`",
            ),
        ];
        for (from, to, expected) in cases {
            assert!(EXAMPLE.contains(from), "{from}");
            let bad = EXAMPLE.replacen(from, to, 1);
            let err = parse(bad.as_bytes(), &project(), &dataset()).unwrap_err();
            assert!(
                err.message.contains(expected),
                "{expected:?} not in {:?}",
                err.message
            );
        }
    }

    #[test]
    fn version_4_is_read_and_has_a_note_instead_of_comments() {
        let v4 = EXAMPLE.replace(r#""version": 5"#, r#""version": 4"#);
        let err = parse(v4.as_bytes(), &project(), &dataset()).unwrap_err();
        assert!(
            err.message.contains("`units[…].comments`"),
            "{}",
            err.message
        );
        let v4 = v4
            .replace(r#","comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}"#, "")
            .replace(r#""comments":{"m_5k2m9x1qab":{"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}}"#, r#""note":{"t":1796400912345,"v":"sarcasm?"}"#);
        let doc = parse(v4.as_bytes(), &project(), &dataset()).unwrap();
        let unit = UnitId::parse("R_1a2b|Q2").unwrap();
        let regs = &doc.units[&unit];
        assert!(regs.note.is_none());
        let id = note_comment(&doc.coder, &unit);
        assert_eq!(regs.comments[&id].v.text, "sarcasm?");
        assert_eq!(regs.comments[&id].v.posted, 1796400912345);
        // Written again, the note is a comment.
        let again = String::from_utf8(write(&doc)).unwrap();
        assert!(
            again.contains(&format!("\"{id}\":{{\"t\":1796400912345,")),
            "{again}"
        );
        assert!(!again.contains("\"note\""), "{again}");
    }

    #[test]
    fn version_3_is_read_and_has_no_filters() {
        let v3 = EXAMPLE
            .replace(r#""version": 5"#, r#""version": 3"#)
            .replace(r#","comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}"#, "")
            .replace(r#""comments":{"m_5k2m9x1qab":{"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}}"#, r#""note":{"t":1796400912345,"v":"sarcasm?"}"#);
        let err = parse(v3.as_bytes(), &project(), &dataset()).unwrap_err();
        assert!(err.message.contains("`setup.filters`"), "{}", err.message);
        let v3 = v3.replace(r#""filters":[{"kind":"disagreement"}],"#, "");
        let doc = parse(v3.as_bytes(), &project(), &dataset()).unwrap();
        assert!(doc.setup.unwrap().v.filters.is_empty());
    }

    #[test]
    fn problems_are_classified() {
        let newer = EXAMPLE.replace(r#""version": 5"#, r#""version": 6"#);
        let err = parse(newer.as_bytes(), &project(), &dataset()).unwrap_err();
        assert_eq!(err.detail["problem"], "newer_version");
        assert_eq!(peek_coder(newer.as_bytes()).unwrap().as_str(), "alex-7f3a");
        let other = EXAMPLE.replace(PROJECT, "p_0000000000");
        assert_eq!(
            parse(other.as_bytes(), &project(), &dataset())
                .unwrap_err()
                .detail["problem"],
            "wrong_project"
        );
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(
            parse(&big, &project(), &dataset()).unwrap_err().detail["problem"],
            "too_large"
        );
        assert_eq!(
            parse(b"{", &project(), &dataset()).unwrap_err().detail["problem"],
            "invalid"
        );
    }

    #[test]
    fn every_proper_prefix_is_rejected() {
        for end in 0..EXAMPLE.len() - 1 {
            assert!(
                parse(&EXAMPLE.as_bytes()[..end], &project(), &dataset()).is_err(),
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
}
