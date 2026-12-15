//! Helpers shared by the session tests: a small project, a fake project folder, and
//! commands written as JSON (which also exercises their JSON shape).

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use annotation_station_core::command::Command;
use annotation_station_core::format::project::{self, ImportRecipe, ProjectJson, SourceInfo};
use annotation_station_core::format::units;
use annotation_station_core::ids::{CoderId, NodeId, ProjectId, UnitId};
use annotation_station_core::model::{Dataset, Unit};
use annotation_station_core::session::{Executed, Identity, Session};
use serde_json::Value;

pub const UNITS: [&str; 4] = ["u1", "u2", "u3", "u4"];

pub fn project_id() -> ProjectId {
    ProjectId::parse("p_0000000001").unwrap()
}

/// `project.json` and `data/units.json` of a four-unit project with one field.
pub fn project_files() -> (Vec<u8>, Vec<u8>) {
    project_files_for(UNITS.iter().map(|u| (*u).to_owned()))
}

/// The same with these units.
pub fn project_files_for(ids: impl Iterator<Item = String>) -> (Vec<u8>, Vec<u8>) {
    let rows = ids.map(|u| {
        let text = format!("text of {u}");
        (u, vec![text])
    });
    project_files_with(&["text"], rows)
}

/// The same with these fields and units (an id and a value per field).
pub fn project_files_with(
    fields: &[&str],
    rows: impl Iterator<Item = (String, Vec<String>)>,
) -> (Vec<u8>, Vec<u8>) {
    let units = rows
        .map(|(id, values)| Unit {
            id: UnitId::parse(&id).unwrap(),
            values,
        })
        .collect();
    let dataset = Dataset::new(fields.iter().map(|f| (*f).to_owned()).collect(), units).unwrap();
    let p = ProjectJson {
        project: project_id(),
        name: "Test".into(),
        created: 1,
        app: "0.1.0".into(),
        import: ImportRecipe {
            importer: "long-table".into(),
            options: BTreeMap::new(),
            sources: vec![SourceInfo {
                name: "t.csv".into(),
                size: 1,
                modified: 1,
            }],
            units: dataset.len() as u64,
        },
        setup: None,
    };
    (project::write(&p), units::write(&project_id(), &dataset))
}

pub fn open() -> Session {
    let (p, u) = project_files();
    Session::open(&p, &u).unwrap()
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

/// A project folder's `coders/` directory.
#[derive(Debug, Clone, Default)]
pub struct Folder(pub BTreeMap<String, Vec<u8>>);

impl Folder {
    /// Reads every file into the session.
    pub fn load(&self, s: &mut Session, now: u64) {
        for (name, bytes) in &self.0 {
            s.put_file(name, bytes, now);
        }
    }

    /// One driver cycle: read everything, then write the own file if the plan says so.
    pub fn sync(&mut self, s: &mut Session, now: u64) {
        self.load(s, now);
        if s.save_plan().write {
            let name = s.own_file_name().unwrap();
            let bytes = s.own_file_bytes();
            self.0.insert(name.clone(), bytes.clone());
            s.put_file(&name, &bytes, now);
        }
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
pub fn coder(name: &str, folder: &Folder, now: u64) -> (Session, CoderId) {
    let mut s = open();
    folder.load(&mut s, now);
    let id = s
        .set_identity(Identity::New { name: name.into() }, now, entropy(now))
        .unwrap();
    (s, id)
}

pub fn command(json: Value) -> Command {
    serde_json::from_value(json).unwrap()
}

/// Runs a command that must be accepted.
pub fn run(s: &mut Session, now: u64, json: Value) -> Executed {
    s.execute(command(json.clone()), now, entropy(now))
        .unwrap_or_else(|e| panic!("{json}: {e:?}"))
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
