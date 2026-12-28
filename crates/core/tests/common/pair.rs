//! People with copies of one project, who do things by turns and take in each other's files.
//! Commands are written as JSON in which `$joy` stands for the id of what is called so here.

use std::collections::BTreeMap;

use annotation_station_core::data::Data;
use annotation_station_core::format::coder::{CoderDoc, Comment};
use annotation_station_core::ids::{CommentId, NodeId};
use annotation_station_core::incoming::{Change, Incoming};
use annotation_station_core::model::Reg;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use serde_json::{Value, json};

use super::merging::{elsewhere, file, finish, incoming, opened, take_in, tell};
use super::{batch, entropy, project_from, run};

/// Copies of a project by whose they are, and what ids are called.
#[derive(Clone)]
pub struct Copies {
    pub of: BTreeMap<&'static str, Session>,
    names: BTreeMap<String, String>,
    now: u64,
}

impl Copies {
    /// Ana's and Bo's, which say the same. The groups Affect, with Joy and Fear, and Rest, with
    /// Other; on u1, Ana has Joy and Bo has Fear.
    pub fn new() -> Self {
        let rows = |n: u64, units: &[&str]| {
            let rows = units.iter().map(|u| {
                let values = vec![format!("{u} in {n}"), "x".to_owned()];
                ((*u).to_owned(), values)
            });
            batch(n, &["text", "topic"], rows)
        };
        let project = project_from(vec![rows(1, &["u1", "u2", "u3"]), rows(2, &["u3", "u4"])]);
        let mut out = Self {
            of: BTreeMap::new(),
            names: BTreeMap::new(),
            now: 100,
        };
        out.of.insert("ana", Session::new(project, 1));
        out.join("ana", "Ana");
        for (name, kind, parent) in [
            ("Affect", "group", None),
            ("Rest", "group", None),
            ("Joy", "code", Some("$affect")),
            ("Fear", "code", Some("$affect")),
            ("Other", "code", Some("$rest")),
        ] {
            let mut json = json!({"command": "create_node", "kind": kind, "name": name});
            json["as"] = json!(name.to_lowercase());
            if let Some(parent) = parent {
                json["parent"] = json!(parent);
            }
            out.act("ana", &json);
        }
        out.act("ana", &codes("u1", &["$joy"]));
        out.copy("ana", "bo");
        out.join("bo", "Bo");
        out.act("bo", &codes("u1", &["$fear"]));
        out.merge("ana", "bo");
        out
    }

    /// Lets time go by.
    pub fn wait(&mut self, ms: u64) {
        self.now += ms;
    }

    /// A stamp later than all before.
    fn later(&mut self) -> u64 {
        self.now += 1;
        self.now
    }

    pub fn s(&self, who: &str) -> &Session {
        &self.of[who]
    }

    /// Gives somebody a copy of somebody else's project, without being anybody in it yet.
    pub fn copy(&mut self, of: &str, to: &'static str) {
        let now = self.later();
        let project = self.s(of).project().clone();
        self.of.insert(to, Session::new(project, now));
    }

    /// Makes a copy that of somebody new, whose id is called like the copy.
    pub fn join(&mut self, who: &'static str, name: &str) {
        let now = self.later();
        let s = self.of.get_mut(who).unwrap();
        let name = Identity::New { name: name.into() };
        let id = s.set_identity(name, now, entropy(now)).unwrap();
        self.names.insert(format!("${who}"), id.to_string());
    }

    /// Another copy of the same person's.
    pub fn second(&mut self, of: &str, to: &'static str) {
        let now = self.later();
        let second = elsewhere(self.s(of), now);
        self.of.insert(to, second);
    }

    /// The same with the ids that names stand for.
    pub fn fill(&self, json: &Value) -> Value {
        match json {
            Value::String(name) if name.starts_with('$') => json!(self.names[name]),
            Value::Array(all) => all.iter().map(|v| self.fill(v)).collect(),
            Value::Object(all) => {
                let filled = all.iter().map(|(k, v)| (k.clone(), self.fill(v)));
                Value::Object(filled.collect())
            }
            _ => json.clone(),
        }
    }

    /// The other way round: names for the ids, and codes and groups only as they are called.
    pub fn read(&self, json: &Value) -> Value {
        match json {
            Value::String(id) => {
                let name = self.names.iter().find(|(_, known)| *known == id);
                json!(name.map_or(id, |(name, _)| name))
            }
            Value::Array(all) => all.iter().map(|v| self.read(v)).collect(),
            Value::Object(chip) if chip.contains_key("gone") => {
                let gone = if chip["gone"] == true { " (gone)" } else { "" };
                json!(format!("{}{gone}", chip["name"].as_str().unwrap()))
            }
            Value::Object(all) => {
                let named = all.iter().map(|(k, v)| (k.clone(), self.read(v)));
                Value::Object(named.collect())
            }
            _ => json.clone(),
        }
    }

    pub fn id(&self, name: &str) -> &str {
        &self.names[name]
    }

    pub fn node(&self, name: &str) -> NodeId {
        NodeId::parse(self.id(name)).unwrap()
    }

    /// Runs a command, or something for which there is none. `as` names what it creates.
    pub fn act(&mut self, who: &str, json: &Value) {
        let now = self.later();
        let mut json = self.fill(json);
        tell(format!("{who} at {now}: {json}"));
        let name = json.as_object_mut().unwrap().remove("as");
        let s = self.of.get_mut(who).unwrap();
        let created = match json["act"].as_str() {
            Some(act) => {
                let done = special(s, now, act, &json);
                *s = done.0;
                done.1
            }
            None => {
                let done = run(s, now, json.clone());
                assert!(done.affected > 0, "{json} does nothing");
                done.created.first().cloned()
            }
        };
        if let Some(name) = name {
            let name = format!("${}", name.as_str().unwrap());
            self.names.insert(name, created.unwrap());
        }
    }

    pub fn all_act(&mut self, who: &str, acts: &[Value]) {
        for act in acts {
            self.act(who, act);
        }
    }

    /// The file of one copy, about to be taken into another.
    pub fn open(&self, into: &str, from: &str) -> Incoming {
        incoming(self.s(into), &file(self.s(from)))
    }

    /// Takes in a file, about which there must be nothing to decide.
    pub fn merge(&mut self, into: &str, from: &str) {
        let now = self.later();
        let other = self.s(from).clone();
        take_in(self.of.get_mut(into).unwrap(), &other, now);
    }

    /// Finishes a merge that was decided about.
    pub fn finish(&mut self, into: &str, taken: &Incoming) {
        let now = self.later();
        finish(self.of.get_mut(into).unwrap(), taken, now);
    }

    /// What both say of everything is the same.
    pub fn in_step(&mut self, a: &str, b: &str) {
        self.merge(a, b);
        self.merge(b, a);
    }
}

/// What there will be commands for: a new import, comments on codes, coding independently.
fn special(s: &Session, now: u64, act: &str, json: &Value) -> (Session, Option<String>) {
    let mut project = s.project().clone();
    let me = s.identity().unwrap().clone();
    let mut created = None;
    let change = |project: &mut Project, change: &mut dyn FnMut(&mut CoderDoc)| {
        change(project.coders.get_mut(&me).unwrap());
    };
    match act {
        "add" => {
            let n = json["batch"].as_u64().unwrap();
            let rows = json["units"].as_object().unwrap().iter().map(|(id, text)| {
                let text = text.as_str().unwrap().to_owned();
                (id.clone(), vec![text, "x".to_owned()])
            });
            let mut batch = batch(n, &["text", "topic"], rows);
            batch.added = now;
            batch.by = s.identity().cloned();
            created = Some(batch.id.to_string());
            let batches = project.data.batches().iter().cloned().chain([batch]);
            project.data = Data::new(batches.collect()).unwrap();
        }
        "independent" => change(&mut project, &mut |doc| {
            doc.independent = Some(Reg::new(now, json["on"].as_bool().unwrap()));
        }),
        "comment" => {
            let id = CommentId::generate(&entropy(now));
            created = Some(id.to_string());
            let node = NodeId::parse(json["node"].as_str().unwrap()).unwrap();
            let comment = Comment {
                posted: now,
                text: json["text"].as_str().unwrap().to_owned(),
                reply_to: None,
                deleted: false,
            };
            change(&mut project, &mut |doc| {
                let on = doc.code_comments.entry(node.clone()).or_default();
                on.insert(id.clone(), Reg::new(now, comment.clone()));
            });
        }
        other => panic!("{other}"),
    }
    (opened(project, s, now), created)
}

/// Applies codes to a unit.
pub fn codes(unit: &str, add: &[&str]) -> Value {
    json!({"command": "set_codes", "units": [unit], "add": add})
}

/// Changes a code or group.
pub fn edit(id: &str, part: &str, value: &str) -> Value {
    json!({"command": "edit_node", "id": id, part: value})
}

/// What changes are about, in order.
pub fn abouts<'a>(changes: impl Iterator<Item = &'a Change>) -> Vec<Value> {
    changes
        .map(|c| serde_json::to_value(&c.change).unwrap())
        .collect()
}
