//! Helpers shared by the session tests: a small project, passing work around, and
//! commands written as JSON (which also exercises their JSON shape).

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

pub mod merging;
pub mod pair;
pub mod random;

use std::collections::BTreeMap;
use std::sync::Arc;

use annotation_station_core::command::Command;
use annotation_station_core::data::Data;
use annotation_station_core::format::batch::{Batch, ImportRecipe, SourceInfo};
use annotation_station_core::format::coder::{self, CoderDoc};
use annotation_station_core::format::project::ProjectJson;
use annotation_station_core::ids::{BatchId, CoderId, NodeId, ProjectId, UnitId};
use annotation_station_core::model::{CopyNumber, Dataset, Reg, Unit};
use annotation_station_core::project::Project;
use annotation_station_core::query::Query;
use annotation_station_core::session::{Executed, Identity, Session};
use serde_json::{Value, json};

pub const UNITS: [&str; 4] = ["u1", "u2", "u3", "u4"];

pub fn project_id() -> ProjectId {
    ProjectId::parse("p_0000000001").unwrap()
}

/// A project with four units, one field and no coders.
pub fn project() -> Project {
    project_of(UNITS.iter().map(|u| (*u).to_owned()))
}

/// The same with these units.
pub fn project_of(ids: impl Iterator<Item = String>) -> Project {
    let rows = ids.map(|u| {
        let text = format!("text of {u}");
        (u, vec![text])
    });
    project_with(&["text"], rows)
}

/// The same with these fields and units (an id and a value per field).
pub fn project_with(fields: &[&str], rows: impl Iterator<Item = (String, Vec<String>)>) -> Project {
    project_from(vec![batch(1, fields, rows)])
}

/// A project with these batches and no coders.
pub fn project_from(batches: Vec<Batch>) -> Project {
    let info = ProjectJson {
        project: project_id(),
        name: "Test".into(),
        created: 1,
        app: "3.0.0".into(),
        setup: None,
    };
    Project {
        info,
        data: Data::new(batches).unwrap(),
        coders: BTreeMap::new(),
    }
}

pub fn batch_id(n: u64) -> BatchId {
    BatchId::parse(&format!("d_{n:010}")).unwrap()
}

/// The `n`th batch, added at the stamp `n`.
pub fn batch(n: u64, fields: &[&str], rows: impl Iterator<Item = (String, Vec<String>)>) -> Batch {
    let units = rows
        .map(|(id, values)| Unit {
            id: UnitId::parse(&id).unwrap(),
            values,
        })
        .collect();
    let fields = fields.iter().map(|f| (*f).to_owned()).collect();
    Batch {
        project: project_id(),
        id: batch_id(n),
        added: n,
        by: None,
        import: ImportRecipe {
            importer: "long-table".into(),
            options: BTreeMap::new(),
            sources: vec![SourceInfo {
                name: format!("{n}.csv"),
                size: 1,
                modified: 1,
            }],
        },
        dataset: Arc::new(Dataset::new(fields, units).unwrap()),
    }
}

/// The four-unit project, before anybody has joined it.
pub fn open() -> Session {
    Session::new(project(), 1)
}

/// The bytes of the current coder's file.
pub fn own_bytes(s: &Session) -> Vec<u8> {
    s.own_file().unwrap().bytes
}

/// Entropy that differs for every `n`.
pub fn entropy(n: u64) -> [u8; 16] {
    let mut x = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut out = [0u8; 16];
    for chunk in out.chunks_mut(8) {
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        chunk.copy_from_slice(&x.to_le_bytes());
    }
    out
}

/// What has been passed around so far: everything of each coder's work that has left their
/// computer, as if everybody took in everybody's files.
#[derive(Debug, Clone, Default)]
pub struct Pool(pub BTreeMap<CoderId, CoderDoc>);

impl Pool {
    /// Takes in what a session knows of anybody's work.
    fn add(&mut self, s: &Session) {
        for doc in s.project().coders.values() {
            let joined = match self.0.get(&doc.coder) {
                Some(known) => coder::join(known, doc).unwrap(),
                None => doc.clone(),
            };
            self.0.insert(doc.coder.clone(), joined);
        }
    }

    /// Opens the session's project again, with everything passed around so far.
    pub fn load(&self, s: &mut Session, now: u64) {
        let mut known = self.clone();
        known.add(s);
        let mut project = s.project().clone();
        project.coders = known.0;
        let me = s.identity().cloned();
        *s = Session::new(project, now);
        if let Some(coder) = me {
            // Tests with a pool are about people with one copy each.
            let copy = Some(CopyNumber::FIRST);
            s.set_identity(Identity::Existing { coder, copy }, now, entropy(now))
                .unwrap();
        }
    }

    /// Passes on what the session knows, and gives it everything passed around so far.
    pub fn sync(&mut self, s: &mut Session, now: u64) {
        self.add(s);
        self.load(s, now);
    }
}

/// A coder's comments on a unit that are not deleted, in the order they were posted.
pub fn comments(s: &Session, coder: &CoderId, u: &str) -> Vec<String> {
    let mut all: Vec<_> = s.effective().coders[coder]
        .comments
        .get(&unit(u))
        .into_iter()
        .flatten()
        .filter(|(_, c)| !c.v.deleted)
        .map(|(id, c)| (c.v.posted, id.clone(), c.v.text.clone()))
        .collect();
    all.sort();
    all.into_iter().map(|(.., text)| text).collect()
}

/// A session joined as a new coder called `name`.
pub fn coder(name: &str, pool: &Pool, now: u64) -> (Session, CoderId) {
    let mut s = open();
    pool.load(&mut s, now);
    let id = s
        .set_identity(Identity::New { name: name.into() }, now, entropy(now))
        .unwrap();
    (s, id)
}

/// The request for the whole project as a `.zip`.
pub fn bundle_at(now: u64) -> Value {
    json!({"export": "bundle", "exported_ms": now, "date": "2026-12-28"})
}

pub fn command(json: Value) -> Command {
    serde_json::from_value(json).unwrap()
}

/// Runs a command that must be accepted.
pub fn run(s: &mut Session, now: u64, json: Value) -> Executed {
    s.execute(command(json.clone()), now, entropy(now))
        .unwrap_or_else(|e| panic!("{json}: {e:?}"))
}

/// The answer to a query, as the interface gets it.
pub fn ask(s: &Session, query: Value) -> Value {
    let query: Query = serde_json::from_value(query).unwrap();
    serde_json::to_value(s.query(&query).unwrap()).unwrap()
}

/// A view of all units that pass the filters, in the order of the data.
pub fn view(filters: Value) -> Value {
    json!({"filters": filters, "group_by": [], "order": {"kind": "source"}, "page_size": 50})
}

/// Every unit as the workspace shows it.
pub fn page(s: &Session) -> Vec<Value> {
    let query = json!({"query": "page", "view": view(json!([])), "page": 0});
    ask(s, query)["units"].as_array().unwrap().clone()
}

/// The units that pass a filter.
pub fn found(s: &Session, filter: &Value) -> Vec<String> {
    let query = json!({"query": "page", "view": view(json!([filter])), "page": 0});
    let units = ask(s, query)["units"].as_array().unwrap().clone();
    let ids = units
        .iter()
        .map(|unit| unit["id"].as_str().unwrap().to_owned());
    ids.collect()
}

/// Creates a node and returns its id.
pub fn create(
    s: &mut Session,
    now: u64,
    kind: &str,
    name: &str,
    parent: Option<&NodeId>,
) -> NodeId {
    let mut json = serde_json::json!({"command": "create_node", "kind": kind, "name": name});
    if let Some(p) = parent {
        json["parent"] = Value::String(p.to_string());
    }
    NodeId::parse(&run(s, now, json).created[0]).unwrap()
}

pub fn unit(id: &str) -> UnitId {
    UnitId::parse(id).unwrap()
}

/// Every register of a document by its path in the file, and which copies it has seen what of.
pub fn registers(doc: &CoderDoc) -> BTreeMap<String, Reg<Value>> {
    fn walk(path: &str, value: &Value, out: &mut BTreeMap<String, Reg<Value>>) {
        let Some(members) = value.as_object() else {
            return;
        };
        match serde_json::from_value(value.clone()) {
            Ok(reg) => drop(out.insert(path.to_owned(), reg)),
            Err(_) => members
                .iter()
                .for_each(|(k, v)| walk(&format!("{path}/{k}"), v, out)),
        }
    }
    let mut out = BTreeMap::new();
    let file = serde_json::from_slice(&coder::write(doc)).unwrap();
    walk("", &file, &mut out);
    for (copy, t) in &doc.copies {
        out.insert(format!("/copies/{copy}"), Reg::new(*t, json!("seen")));
    }
    out
}
