//! Taking in other copies, deciding by chance.

use std::cell::RefCell;
use std::collections::BTreeSet;

use annotation_station_core::ids::NodeId;
use annotation_station_core::incoming::{About, Change, Choice, Decisions, Incoming, Which};
use annotation_station_core::model::CopyNumber;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::random::pick;
use super::{bundle_at, entropy, registers};

thread_local! {
    static STORY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Notes what happens in a test, to be told when it fails.
pub fn tell(what: impl Into<String>) {
    STORY.with_borrow_mut(|story| story.push(what.into()));
}

/// Begins a new story.
pub fn once_upon_a_time() {
    STORY.with_borrow_mut(Vec::clear);
}

pub fn story() -> String {
    STORY.with_borrow(|story| story.join("\n"))
}

/// The session's project as the file somebody passes on.
pub fn file(s: &Session) -> Vec<u8> {
    let request = serde_json::from_value(bundle_at(1)).unwrap();
    s.export(&request).unwrap().bytes
}

/// Another copy, about which nothing is decided yet.
pub fn incoming(s: &Session, file: &[u8]) -> Incoming {
    Incoming::open(s, file, Decisions::default()).unwrap()
}

/// What became of the project in this copy.
pub fn opened(project: Project, like: &Session, now: u64) -> Session {
    open_as(project, like, Some(like.copy()), now)
}

/// Another copy of the same person's, as on another computer.
pub fn elsewhere(like: &Session, now: u64) -> Session {
    open_as(like.project().clone(), like, None, now)
}

fn open_as(project: Project, like: &Session, copy: Option<CopyNumber>, now: u64) -> Session {
    let mut s = Session::new(project, now);
    let coder = like.identity().unwrap().clone();
    s.set_identity(Identity::Existing { coder, copy }, now, entropy(now))
        .unwrap();
    s
}

/// Finishes a merge and goes on with what comes out.
pub fn finish(s: &mut Session, incoming: &Incoming, now: u64) {
    let me = s.identity().unwrap();
    let kinds: Vec<_> = incoming
        .changes()
        .map(|c| serde_json::to_string(c).unwrap())
        .collect();
    tell(format!("{me} takes in at {now}:\n  {}", kinds.join("\n  ")));
    let merged = incoming.accept(now, entropy(now)).unwrap();
    *s = opened(merged.project, s, now);
}

/// Takes in everything as proposed; there must be nothing to decide.
pub fn take_in(s: &mut Session, other: &Session, now: u64) {
    let taken = incoming(s, &file(other));
    assert_nothing(taken.changes().filter(|c| c.is_open()), "open");
    finish(s, &taken, now);
}

pub fn assert_nothing<'a>(changes: impl Iterator<Item = &'a Change>, what: &str) {
    let changes: Vec<_> = changes.map(|c| serde_json::to_string(c).unwrap()).collect();
    let changes = changes.join("\n");
    assert!(changes.is_empty(), "{what}:\n{changes}\nafter\n{}", story());
}

pub fn assert_same(a: &Project, b: &Project, why: &str) {
    let mut different = String::new();
    for id in a.coders.keys().chain(b.coders.keys()) {
        let of = |p: &Project| p.coders.get(id).map(registers).unwrap_or_default();
        let (one, other) = (of(a), of(b));
        for path in one.keys().chain(other.keys()).collect::<BTreeSet<_>>() {
            let (x, y) = (one.get(path), other.get(path));
            if x != y {
                different += &format!("{id}{path}: {x:?}, not {y:?}\n");
            }
        }
    }
    assert!(a == b, "{why}:\n{different}after\n{}", story());
}

/// As `assert_eq`, with what happened.
pub fn assert_eq_told(is: &Value, should: &Value, why: &str) {
    fn compare(path: &str, a: &Value, b: &Value, out: &mut String) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for key in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                    let of = |m: &serde_json::Map<_, _>| m.get(key).cloned().unwrap_or_default();
                    compare(&format!("{path}/{key}"), &of(x), &of(y), out);
                }
            }
            _ if a != b => *out += &format!("{path}: {a}, not {b}\n"),
            _ => {}
        }
    }
    let mut different = String::new();
    compare("", is, should, &mut different);
    assert!(is == should, "{why}:\n{different}after\n{}", story());
}

/// Leaves out whatever can be, step by step, as leaving something out can show something else.
pub fn leave_everything(incoming: &mut Incoming) {
    let everything = Which::All {
        section: None,
        by: None,
    };
    incoming.decide(everything, Some(Choice::Leave {}));
}

/// Leaves out what is still to be decided.
pub fn leave_open(incoming: &mut Incoming) {
    loop {
        let open = incoming.changes().find(|c| c.is_open());
        let Some(change) = open.map(|c| c.change.clone()) else {
            break;
        };
        incoming.decide(Which::One { change }, Some(Choice::Leave {}));
    }
}

/// What is deleted, merged into something else or left out, which shows only when it is looked for.
pub fn put_away(s: &Session) -> Value {
    let mut out = json!({});
    for (coder, doc) in &s.project().coders {
        let left_out = &s.effective().coders[coder].left_out;
        for (unit, regs) in &doc.units {
            let out_there = regs.sayings().map(|t| left_out.on_unit(unit, t).is_some());
            out[coder.as_str()][unit.as_str()] = json!(out_there.collect::<Vec<_>>());
        }
        for (id, comment) in doc.comments() {
            out[coder.as_str()][id.as_str()] = json!(left_out.comment(id, comment.t).is_some());
        }
    }
    for id in s.effective().books.keys() {
        let eff = s.effective_of(id);
        let away = eff.nodes.iter().filter(|(_, n)| !n.live);
        for (node, n) in away {
            out[id.as_str()][node.to_string()] = json!([n.deleted, n.merged_into, n.name]);
        }
    }
    out
}

/// What a person sees of a project, but for the trash and for whose work there is that says
/// nothing.
pub fn seen(s: &Session) -> Value {
    let eff = s.effective();
    let mut out = json!({
        "setup": s.setup().0,
        "independent": eff.independent.as_ref().is_some_and(|w| w.v),
        "uses": s.my_codebook(),
    });
    for unit in s.dataset().units() {
        out["units"][unit.id.as_str()] = json!(unit.values);
    }
    for (id, book) in &eff.books {
        if book.deleted() || book.unknown {
            continue;
        }
        let eff = s.effective_of(id);
        let mut seen = json!({"name": book.name, "locked": book.locked(), "roots": eff.roots});
        for id in eff.displayed() {
            let node = &eff.nodes[&id];
            seen["nodes"][id.to_string()] = json!({
                "name": node.name,
                "description": node.description,
                "color": [&node.color, &node.own_color],
                "children": node.children,
            });
        }
        for (unit, agreed) in &eff.consensus {
            seen["consensus"][unit.as_str()] = json!(agreed.codes);
        }
        for (coder, state) in &eff.coders {
            for (unit, codes) in &state.codes {
                out["work"][coder.as_str()][format!("codes on {unit}")] = json!([id, codes]);
            }
        }
        out["books"][id.to_string()] = seen;
    }
    for (coder, state) in &eff.coders {
        for unit in &state.discuss {
            out["work"][coder.as_str()][format!("flag on {unit}")] = json!(true);
        }
        let on_units = state
            .comments
            .iter()
            .map(|(unit, on)| (unit.to_string(), on));
        let on_nodes = (state.code_comments.iter()).map(|(node, on)| (node.to_string(), on));
        for (on, comments) in on_units.chain(on_nodes) {
            for (id, comment) in comments.iter().filter(|(_, c)| !c.v.deleted) {
                if state.left_out.comment(id, comment.t).is_none() {
                    let what = format!("comment {id} on {on}");
                    out["work"][coder.as_str()][what] = json!(comment.v.text);
                }
            }
        }
    }
    out
}

/// Checks that whoever is `me` sees nothing new after leaving everything out: only what others
/// have taken back or replaced is gone, and what the other copy had left out can be there.
pub fn assert_nothing_came_in(mut before: Value, mut after: Value, other: &Value, me: &str) {
    let others_work = |seen: &mut Value| {
        let mut work = seen["work"].take();
        let mut mine = work[me].take();
        // What I wrote on another computer comes in, whatever I decide about the rest.
        if let Some(mine) = mine.as_object_mut() {
            mine.retain(|what, _| !what.starts_with("comment"));
        }
        let mine = mine.as_object().filter(|mine| !mine.is_empty());
        (json!(mine), work)
    };
    let (mine, was) = others_work(&mut before);
    let (still_mine, is) = others_work(&mut after);
    assert_eq_told(&still_mine, &mine, "my own work changed");
    for (coder, work) in is.as_object().into_iter().flatten() {
        for (what, piece) in work.as_object().into_iter().flatten() {
            let left_out_there = other["work"][coder][what].is_null();
            let same = was[coder][what] == *piece;
            assert!(
                same || left_out_there,
                "{what} by {coder} came in after\n{}",
                story()
            );
        }
    }
    assert_eq_told(&after, &before, "something came in");
}

/// Decisions by chance: about some changes, then about all that are still open.
#[derive(Debug, Clone)]
pub struct Decided {
    some: Vec<(u8, u8, u8)>,
    open: Vec<bool>,
}

pub fn decided() -> impl Strategy<Value = Decided> {
    let i = any::<u8>;
    (
        prop::collection::vec((i(), i(), i()), 0..6),
        prop::collection::vec(any::<bool>(), 1..4),
    )
        .prop_map(|(some, open)| Decided { some, open })
}

/// Decides so that nothing is open in the end. Codes can be made the same as `nodes`.
pub fn decide(incoming: &mut Incoming, nodes: &[NodeId], decided: &Decided) {
    for (which, choice, detail) in &decided.some {
        let changes: Vec<About> = incoming.changes().map(|c| c.change.clone()).collect();
        let Some(change) = pick(&changes, *which) else {
            break;
        };
        let which = match detail % 8 {
            0 => Which::All {
                section: Some(change.section()),
                by: None,
            },
            1 => Which::All {
                section: None,
                by: None,
            },
            _ => Which::One { change },
        };
        let choice = match choice % 5 {
            0 | 1 => Some(Choice::Take {}),
            2 => Some(Choice::Leave {}),
            3 => Some(Choice::Write {
                text: "Mine".to_owned(),
            }),
            _ => pick(nodes, *detail).map(|node| Choice::SameAs {
                node,
                description: (detail % 2 == 0).then(|| "Both".to_owned()),
            }),
        };
        incoming.decide(which, choice);
    }
    for round in 0.. {
        assert!(round < 200, "there is always something left to decide");
        let open = incoming.changes().find(|c| c.is_open());
        let Some(change) = open.map(|c| c.change.clone()) else {
            break;
        };
        let choice = if decided.open[round % decided.open.len()] {
            Choice::Take {}
        } else {
            Choice::Leave {}
        };
        incoming.decide(Which::One { change }, Some(choice));
    }
}

/// Every node of every codebook.
pub fn nodes(s: &Session) -> Vec<NodeId> {
    let books = s.effective().books.keys();
    let nodes = books.flat_map(|book| s.effective_of(book).nodes.into_keys());
    nodes.collect()
}

/// What there is to decide, in words, to count it.
pub fn kinds(incoming: &Incoming) -> Vec<String> {
    let kind = |c: &Change| {
        let json = serde_json::to_value(c).unwrap();
        let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        [
            word(&json["change"]["about"]),
            word(&json["change"]["part"]),
            word(&json["fate"]["fate"]),
            word(&json["why"]["why"]),
        ]
        .join(" ")
    };
    incoming.changes().map(kind).collect()
}
