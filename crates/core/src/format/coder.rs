//! Coder files, `coders/<coder-id>.json` (FORMATS §4): strict parse with every rule of
//! §4.4, the canonical writer of §1.5, and the join of §5.2.

use std::collections::{BTreeMap, BTreeSet};

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::json::{canonical, present, push_string, unique_map};
use super::parse_strict;
use crate::error::{CoreError, Result};
use crate::ids::{CodeId, CoderId, GroupId, NodeId, ProjectId, UnitId, truncate};
use crate::model::{
    Color, Dataset, MAX_CODER_NAME, MAX_NODE_NAME, MAX_TEXT, MAX_TIME_MS, Reg, check_text,
};
use crate::setup::Setup;

/// The version this build writes; it also reads version 1, which had views instead of a
/// setup. Nothing of them is kept (FORMATS §4.1).
pub const VERSION: u64 = 2;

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

/// A coder's personal registers for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitRegs {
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
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub note: Option<Reg<String>>,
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

/// One coder file: this coder's latest write to every register they ever wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoderDoc {
    pub project: ProjectId,
    pub coder: CoderId,
    pub name: Reg<String>,
    /// Personal layer.
    pub units: BTreeMap<UnitId, UnitRegs>,
    /// Shared: codebook edits this coder made.
    pub codebook: BTreeMap<NodeId, NodeRegs>,
    /// Shared: order of the top-level nodes.
    pub root_children: Option<Reg<Vec<NodeId>>>,
    /// Shared: what the columns of the data are for.
    pub setup: Option<Reg<Setup>>,
    /// Shared: the team-agreed set for a unit; empty means cleared.
    pub consensus: BTreeMap<UnitId, Reg<CodeSet>>,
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
    #[serde(default, deserialize_with = "unique_map")]
    units: BTreeMap<UnitId, UnitRegs>,
    #[serde(default, deserialize_with = "unique_map")]
    codebook: BTreeMap<NodeId, NodeRegs>,
    #[serde(default, deserialize_with = "present")]
    root_children: Option<Reg<Vec<NodeId>>>,
    #[serde(default, deserialize_with = "present")]
    views: Option<IgnoredAny>,
    #[serde(default, deserialize_with = "present")]
    setup: Option<Reg<Setup>>,
    #[serde(default, deserialize_with = "unique_map")]
    consensus: BTreeMap<UnitId, Reg<CodeSet>>,
}

impl CoderDoc {
    /// A document with nothing but the coder's name.
    pub fn new(project: ProjectId, coder: CoderId, name: Reg<String>) -> Self {
        Self {
            project,
            coder,
            name,
            units: BTreeMap::new(),
            codebook: BTreeMap::new(),
            root_children: None,
            setup: None,
            consensus: BTreeMap::new(),
        }
    }

    /// The highest stamp in the document.
    pub fn max_stamp(&self) -> u64 {
        let mut max = self.name.t;
        let mut see = |t: u64| max = max.max(t);
        for u in self.units.values() {
            u.codes.iter().for_each(|r| see(r.t));
            u.discuss.iter().for_each(|r| see(r.t));
            u.note.iter().for_each(|r| see(r.t));
        }
        for n in self.codebook.values() {
            for_each_stamp(n, &mut see);
        }
        self.root_children.iter().for_each(|r| see(r.t));
        self.setup.iter().for_each(|r| see(r.t));
        self.consensus.values().for_each(|r| see(r.t));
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
    if doc.codebook.len() > MAX_NODES {
        return Err(CoreError::limit(format!(
            "the codebook has more than {MAX_NODES} nodes"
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
    let foreign = match raw.version {
        1 => raw.setup.is_some().then_some("setup"),
        _ => raw.views.is_some().then_some("views"),
    };
    if let Some(member) = foreign {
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
    let doc = CoderDoc {
        project: raw.project,
        coder: raw.coder,
        name: raw.name,
        units: raw.units,
        codebook: raw.codebook,
        root_children: raw.root_children,
        setup: raw.setup,
        consensus: raw.consensus,
    };
    validate(&doc, dataset)
        .map_err(|e| CoreError::invalid_file(e.message).with("problem", "invalid"))?;
    Ok(doc)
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
    for (id, regs) in &doc.units {
        unit(id)?;
        let what = format!("unit {:?}", truncate(id.as_str()));
        regs.codes.iter().try_for_each(|r| stamp(&what, r.t))?;
        regs.discuss.iter().try_for_each(|r| stamp(&what, r.t))?;
        if let Some(note) = &regs.note {
            stamp(&what, note.t)?;
            text(format!("the note on {what}"), &note.v, 0, MAX_TEXT, true)?;
        }
    }
    check_counts(doc).or_else(|e| bad(e.message))?;
    for (id, regs) in &doc.codebook {
        let what = format!("node {id}");
        let mut result = Ok(());
        for_each_stamp(regs, &mut |t| {
            if result.is_ok() {
                result = stamp(&what, t);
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
            distinct(&format!("\"children\" of {what}"), &children.v)?;
        }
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
    }
    if let Some(root) = &doc.root_children {
        stamp("\"root_children\"", root.t)?;
        distinct("\"root_children\"", &root.v)?;
    }
    if let Some(setup) = &doc.setup {
        stamp("\"setup\"", setup.t)?;
        (setup.v.validate(dataset.fields()))
            .map_err(|e| CoreError::invalid_file(format!("\"setup\": {}", e.message)))?;
    }
    for (id, set) in &doc.consensus {
        unit(id)?;
        stamp(
            &format!("the consensus for {:?}", truncate(id.as_str())),
            set.t,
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
/// line in the order of §4.1, each map entry on its own line, everything else compact
/// with object members in byte order. Empty maps are written as `{}`; an absent
/// `root_children` or `setup` is left out.
pub fn write(doc: &CoderDoc) -> Vec<u8> {
    let mut out = String::with_capacity(64 * (doc.units.len() + doc.codebook.len() + 8));
    out.push_str("{\n\"format\": \"annotation-station/coder\",\n");
    out.push_str(&format!("\"version\": {VERSION},\n\"project\": "));
    push_string(&mut out, doc.project.as_str());
    out.push_str(",\n\"coder\": ");
    push_string(&mut out, doc.coder.as_str());
    out.push_str(",\n\"name\": ");
    out.push_str(&canonical(&doc.name));
    out.push_str(",\n");
    push_map(
        &mut out,
        "units",
        doc.units.iter().map(|(k, v)| (k.as_str(), canonical(v))),
    );
    out.push_str(",\n");
    push_map(
        &mut out,
        "codebook",
        doc.codebook.iter().map(|(k, v)| (k.as_str(), canonical(v))),
    );
    out.push_str(",\n");
    if let Some(root) = &doc.root_children {
        out.push_str("\"root_children\": ");
        out.push_str(&canonical(root));
        out.push_str(",\n");
    }
    if let Some(setup) = &doc.setup {
        out.push_str("\"setup\": ");
        out.push_str(&canonical(setup));
        out.push_str(",\n");
    }
    push_map(
        &mut out,
        "consensus",
        doc.consensus
            .iter()
            .map(|(k, v)| (k.as_str(), canonical(v))),
    );
    out.push_str("\n}\n");
    out.into_bytes()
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
    Ok(CoderDoc {
        project: a.project.clone(),
        coder: a.coder.clone(),
        name: later(&a.name, &b.name),
        units: join_maps(&a.units, &b.units, |x, y| UnitRegs {
            codes: join_opt(&x.codes, &y.codes),
            discuss: join_opt(&x.discuss, &y.discuss),
            note: join_opt(&x.note, &y.note),
        }),
        codebook: join_maps(&a.codebook, &b.codebook, |x, y| NodeRegs {
            children: join_opt(&x.children, &y.children),
            color: join_opt(&x.color, &y.color),
            deleted: join_opt(&x.deleted, &y.deleted),
            description: join_opt(&x.description, &y.description),
            merged_into: join_opt(&x.merged_into, &y.merged_into),
            name: join_opt(&x.name, &y.name),
            parent: join_opt(&x.parent, &y.parent),
        }),
        root_children: join_opt(&a.root_children, &b.root_children),
        setup: join_opt(&a.setup, &b.setup),
        consensus: join_maps(&a.consensus, &b.consensus, later),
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
        assert_eq!(doc.codebook.len(), 3);
        assert_eq!(String::from_utf8(write(&doc)).unwrap(), EXAMPLE);
        assert_eq!(doc.max_stamp(), 1796400999000);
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
            "{\n\"format\": \"annotation-station/coder\",\n\"version\": 2,\n\"project\": \"p_4f8k2m9x1q\",\n\"coder\": \"bo-91be\",\n\"name\": {\"t\":5,\"v\":\"Bo\"},\n\"units\": {},\n\"codebook\": {},\n\"consensus\": {}\n}\n"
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
                EXAMPLE.replace("\"version\": 2", "\"version\": 1"),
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
                r#""version": 2,"#,
                r#""version": 2, "extra": 0,"#,
                "unknown field",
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
                r#""R_1a2b|Q2": {"codes""#,
                r#""R_9|Q2": {"codes""#,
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
                r#""v":"sarcasm?""#,
                &format!(r#""v":"{}""#, "x".repeat(10_001)),
                "must be 0–10000",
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
    fn problems_are_classified() {
        let newer = EXAMPLE.replace(r#""version": 2"#, r#""version": 3"#);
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
        b.units
            .get_mut(&UnitId::parse("R_1a2b|Q2").unwrap())
            .unwrap()
            .note = Some(Reg::new(1, "older".into()));
        let j = join(&a, &b).unwrap();
        assert_eq!(j.name.v, "Alexandra");
        assert_eq!(
            j.units[&UnitId::parse("R_1a2b|Q2").unwrap()]
                .note
                .as_ref()
                .unwrap()
                .v,
            "sarcasm?"
        );
        let mut c = example();
        c.name = Reg::new(a.name.t, "Zed".into()); // same stamp: higher bytes win
        assert_eq!(join(&a, &c).unwrap().name.v, "Zed");
        assert_eq!(join(&c, &a).unwrap().name.v, "Zed");
        let mut d = example();
        d.coder = CoderId::parse("bo-91be").unwrap();
        assert!(join(&a, &d).is_err());
    }
}
