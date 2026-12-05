//! Every command's preconditions and effects (`crates/core/ARCHITECTURE.md` §6).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use annotation_station_core::command::Command;
use annotation_station_core::error::ErrorCode;
use annotation_station_core::ids::{CodeId, NodeId};
use annotation_station_core::session::{Identity, Session};
use common::{Folder, coder, command, create, entropy, run, unit};

use serde_json::{Value, json};

/// A command that must be rejected, by its shape (as the WASM boundary reports a request
/// it cannot parse: `invalid_request`) or by the session.
fn rejected(s: &mut Session, json: Value) -> ErrorCode {
    let Ok(cmd) = serde_json::from_value::<Command>(json.clone()) else {
        return ErrorCode::InvalidRequest;
    };
    let revision = s.revision();
    let bytes = s.own_file_bytes();
    let err = s
        .execute(cmd, 10_000, entropy(1))
        .expect_err(&json.to_string());
    assert_eq!(
        s.revision(),
        revision,
        "a rejected command changes nothing: {json}"
    );
    assert_eq!(
        s.own_file_bytes(),
        bytes,
        "a rejected command writes nothing: {json}"
    );
    err.code
}

fn codes(s: &Session, u: &str) -> Vec<CodeId> {
    let me = s.identity().unwrap();
    s.effective().coders[me]
        .codes
        .get(&unit(u))
        .map(|c| c.iter().cloned().collect())
        .unwrap_or_default()
}

fn setup() -> (Session, NodeId, NodeId, NodeId) {
    let (mut s, _) = coder("Alex", &Folder::default(), 100);
    let g = create(&mut s, 110, "group", "Affect", None);
    let joy = create(&mut s, 111, "code", "Joy", Some(&g));
    let fear = create(&mut s, 112, "code", "Fear", Some(&g));
    (s, g, joy, fear)
}

#[test]
fn nothing_runs_without_an_identity() {
    let mut s = common::open();
    let err = s
        .execute(
            command(json!({"command": "set_name", "name": "X"})),
            1,
            entropy(1),
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidRequest);
}

#[test]
fn commands_reject_unknown_members() {
    assert!(
        serde_json::from_value::<Command>(
            json!({"command": "set_note", "unit": "u1", "text": "", "x": 1})
        )
        .is_err()
    );
    assert!(serde_json::from_value::<Command>(json!({"command": "nope"})).is_err());
}

#[test]
fn set_codes() {
    let (mut s, g, joy, fear) = setup();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_codes", "units": ["nope"], "add": [joy]})
        ),
        ErrorCode::UnknownUnit
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_codes", "units": ["u1"], "add": [g]})
        ),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_codes", "units": ["u1"], "add": ["c_0000000000"]})
        ),
        ErrorCode::NotLive
    );

    let e = run(
        &mut s,
        200,
        json!({"command": "set_codes", "units": ["u1", "u2", "u1"], "add": [joy, fear]}),
    );
    assert_eq!(e.affected, 2);
    assert_eq!(codes(&s, "u1").len(), 2);
    let revision = s.revision();
    let e = run(
        &mut s,
        201,
        json!({"command": "set_codes", "units": ["u1"], "add": [joy]}),
    );
    assert_eq!(
        (e.affected, s.revision()),
        (0, revision),
        "a no-op writes nothing"
    );

    // Removing a code also removes stored codes merged into it; deleted codes stay stored.
    run(
        &mut s,
        202,
        json!({"command": "merge_code", "from": fear, "into": joy}),
    );
    assert_eq!(codes(&s, "u1"), vec![joy.as_code().unwrap().clone()]);
    run(
        &mut s,
        203,
        json!({"command": "set_codes", "units": ["u2"], "remove": [joy]}),
    );
    assert!(codes(&s, "u2").is_empty());
    run(&mut s, 204, json!({"command": "unmerge_code", "id": fear}));
    assert!(
        codes(&s, "u2").is_empty(),
        "fear was removed from u2 as joy's merged code"
    );
    assert_eq!(codes(&s, "u1").len(), 2, "but stays on u1");
    run(&mut s, 205, json!({"command": "delete_node", "id": fear}));
    run(
        &mut s,
        206,
        json!({"command": "set_codes", "units": ["u1"], "remove": [joy]}),
    );
    run(&mut s, 207, json!({"command": "restore_node", "id": fear}));
    assert_eq!(
        codes(&s, "u1"),
        vec![fear.as_code().unwrap().clone()],
        "the deleted code was left alone"
    );
}

#[test]
fn notes_flags_and_name() {
    let (mut s, ..) = setup();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_note", "unit": "u9", "text": "x"})
        ),
        ErrorCode::UnknownUnit
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_note", "unit": "u1", "text": "x".repeat(10_001)})
        ),
        ErrorCode::InvalidRequest
    );
    run(
        &mut s,
        200,
        json!({"command": "set_note", "unit": "u1", "text": "line one\nline two"}),
    );
    run(
        &mut s,
        201,
        json!({"command": "set_discuss", "unit": "u1", "on": true}),
    );
    let me = s.identity().unwrap().clone();
    assert_eq!(
        s.effective().coders[&me].notes[&unit("u1")],
        "line one\nline two"
    );
    assert!(s.effective().coders[&me].discuss.contains(&unit("u1")));
    run(
        &mut s,
        202,
        json!({"command": "set_note", "unit": "u1", "text": ""}),
    );
    assert!(!s.effective().coders[&me].notes.contains_key(&unit("u1")));
    assert_eq!(
        rejected(&mut s, json!({"command": "set_name", "name": ""})),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_name", "name": "x".repeat(81)})
        ),
        ErrorCode::InvalidRequest
    );
    run(
        &mut s,
        203,
        json!({"command": "set_name", "name": "Alexandra"}),
    );
    assert_eq!(s.effective().coders[&me].name, "Alexandra");
}

#[test]
fn create_and_edit_nodes() {
    let (mut s, g, joy, _) = setup();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "create_node", "kind": "code", "name": "X", "parent": "g_0000000000"})
        ),
        ErrorCode::NotLive
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "create_node", "kind": "code", "name": " "})
        ),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "create_node", "kind": "code", "name": "x".repeat(201)})
        ),
        ErrorCode::InvalidRequest
    );
    let e = run(
        &mut s,
        200,
        json!({"command": "create_node", "kind": "group", "name": "Mood", "color": "#e5a50a", "description": "How it felt"}),
    );
    let mood = NodeId::parse(&e.created[0]).unwrap();
    assert!(mood.as_group().is_some());
    let node = s.effective().node(&mood).unwrap();
    assert_eq!(
        (
            node.color.as_ref().unwrap().as_str(),
            node.description.as_str()
        ),
        ("#e5a50a", "How it felt")
    );
    assert_eq!(
        s.effective().roots.last(),
        Some(&mood),
        "appended at the end"
    );

    let sub = create(&mut s, 201, "code", "Calm", Some(&mood));
    assert_eq!(
        s.effective()
            .node(&sub)
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .as_str(),
        "#e5a50a",
        "inherited"
    );
    run(
        &mut s,
        202,
        json!({"command": "edit_node", "id": sub, "color": "#1c71d8", "name": "Calmness"}),
    );
    assert_eq!(
        s.effective()
            .node(&sub)
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .as_str(),
        "#1c71d8"
    );
    run(
        &mut s,
        203,
        json!({"command": "edit_node", "id": sub, "color": null}),
    );
    assert_eq!(
        s.effective()
            .node(&sub)
            .unwrap()
            .color
            .as_ref()
            .unwrap()
            .as_str(),
        "#e5a50a",
        "null means inherit"
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "edit_node", "id": sub, "color": "red"})
        ),
        ErrorCode::InvalidRequest
    );
    run(&mut s, 204, json!({"command": "delete_node", "id": joy}));
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "edit_node", "id": joy, "name": "X"})
        ),
        ErrorCode::NotLive
    );
    let _ = g;
}

#[test]
fn move_nodes() {
    let (mut s, g, joy, fear) = setup();
    let inner = create(&mut s, 200, "group", "Inner", Some(&g));
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "move_node", "id": g, "parent": g})
        ),
        ErrorCode::WouldCycle
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "move_node", "id": g, "parent": inner})
        ),
        ErrorCode::WouldCycle
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "move_node", "id": joy, "parent": joy})
        )
        .clone(),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "move_node", "id": joy, "before": fear})
        ),
        ErrorCode::InvalidRequest,
        "fear is not at top level"
    );
    run(
        &mut s,
        201,
        json!({"command": "move_node", "id": fear, "parent": g, "before": joy}),
    );
    assert_eq!(
        s.effective().children(g.as_group()),
        [fear.clone(), joy.clone(), inner.clone()]
    );
    run(
        &mut s,
        202,
        json!({"command": "move_node", "id": joy, "parent": inner}),
    );
    assert_eq!(
        s.effective().children(inner.as_group()),
        std::slice::from_ref(&joy)
    );
    run(&mut s, 203, json!({"command": "move_node", "id": joy}));
    assert_eq!(s.effective().roots, [g.clone(), joy.clone()]);
    run(
        &mut s,
        204,
        json!({"command": "move_node", "id": joy, "before": g}),
    );
    assert_eq!(s.effective().roots, [joy, g]);
}

#[test]
fn delete_restore_merge() {
    let (mut s, g, joy, fear) = setup();
    let other = create(&mut s, 200, "code", "Other", None);
    run(
        &mut s,
        201,
        json!({"command": "merge_code", "from": other, "into": fear}),
    );
    run(
        &mut s,
        202,
        json!({"command": "set_codes", "units": ["u1"], "add": [joy, fear]}),
    );
    let e = run(&mut s, 203, json!({"command": "delete_node", "id": g}));
    assert_eq!(
        e.affected, 4,
        "the group, both codes, and the code merged into one of them"
    );
    assert!(s.effective().roots.is_empty());
    assert!(codes(&s, "u1").is_empty());
    assert_eq!(s.effective().trash.len(), 1);
    assert_eq!(
        rejected(&mut s, json!({"command": "delete_node", "id": g})),
        ErrorCode::NotLive
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "restore_node", "id": "c_0000000000"})
        ),
        ErrorCode::InvalidRequest
    );
    run(&mut s, 204, json!({"command": "restore_node", "id": joy}));
    assert_eq!(s.effective().roots, std::slice::from_ref(&g));
    assert_eq!(codes(&s, "u1").len(), 2, "codings return exactly");
    assert_eq!(
        s.effective().resolve(other.as_code().unwrap()),
        fear.as_code(),
        "the merge returns too"
    );
    assert!(s.effective().trash.is_empty());

    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "merge_code", "from": joy, "into": joy})
        ),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "merge_code", "from": other, "into": joy})
        ),
        ErrorCode::NotLive,
        "already merged away"
    );
    assert_eq!(
        rejected(&mut s, json!({"command": "unmerge_code", "id": joy})),
        ErrorCode::InvalidRequest
    );
    run(&mut s, 205, json!({"command": "unmerge_code", "id": other}));
    assert!(s.effective().node(&other).unwrap().live);
}

#[test]
fn views() {
    let (mut s, ..) = setup();
    let def = json!({"name": "All units", "filters": [], "group_by": null, "order": {"kind": "source"},
                     "layout": "table", "page_size": 50, "fields": [{"field": "text", "renderer": "text", "options": {}}]});
    let mut bad = def.clone();
    bad["fields"][0]["field"] = json!("nope");
    assert_eq!(
        rejected(&mut s, json!({"command": "put_view", "def": bad})),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "put_view", "id": "v_0000000000", "def": def})
        ),
        ErrorCode::InvalidRequest
    );
    let id = run(&mut s, 200, json!({"command": "put_view", "def": def})).created[0].clone();
    let mut renamed = def.clone();
    renamed["name"] = json!("Everything");
    run(
        &mut s,
        201,
        json!({"command": "put_view", "id": id, "def": renamed}),
    );
    assert_eq!(
        s.effective().views.values().next().unwrap().def.name,
        "Everything"
    );
    run(&mut s, 202, json!({"command": "delete_view", "id": id}));
    assert!(s.effective().views.is_empty());
    assert_eq!(
        rejected(&mut s, json!({"command": "delete_view", "id": id})),
        ErrorCode::InvalidRequest
    );
}

#[test]
fn consensus() {
    let (mut s, g, joy, fear) = setup();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_consensus", "units": ["u1"], "codes": [g]})
        ),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_consensus", "units": ["u9"], "codes": [joy]})
        ),
        ErrorCode::UnknownUnit
    );
    run(
        &mut s,
        200,
        json!({"command": "set_codes", "units": ["u1"], "add": [fear]}),
    );
    run(
        &mut s,
        201,
        json!({"command": "set_consensus", "units": ["u1", "u2"], "codes": [joy]}),
    );
    let eff = s.effective();
    assert_eq!(
        eff.consensus[&unit("u1")].codes.iter().next(),
        joy.as_code()
    );
    assert_eq!(
        codes(&s, "u1"),
        vec![fear.as_code().unwrap().clone()],
        "my own coding is unchanged"
    );
    run(
        &mut s,
        202,
        json!({"command": "set_consensus", "units": ["u1"], "codes": []}),
    );
    assert!(!s.effective().consensus.contains_key(&unit("u1")));
    assert!(s.effective().consensus.contains_key(&unit("u2")));
}

#[test]
fn identity_rules() {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    f.sync(&mut alex, 110);
    let mut s = common::open();
    f.load(&mut s, 120);
    assert!(
        s.set_identity(
            Identity::Existing {
                coder: "zed-0000".parse_coder()
            },
            120,
            entropy(1)
        )
        .is_err()
    );
    assert!(
        s.set_identity(
            Identity::New {
                name: String::new()
            },
            120,
            entropy(1)
        )
        .is_err()
    );
    // A new coder never gets an id that is taken, even with the same entropy.
    let mut twin = common::open();
    f.load(&mut twin, 120);
    let b = twin
        .set_identity(
            Identity::New {
                name: "Alex".into(),
            },
            120,
            entropy(100),
        )
        .unwrap();
    assert_ne!(b, a);
    assert_eq!(
        s.set_identity(Identity::Existing { coder: a.clone() }, 120, entropy(1))
            .unwrap(),
        a
    );
    assert!(
        s.set_identity(Identity::Existing { coder: a }, 120, entropy(1))
            .is_err(),
        "only once"
    );
}

trait ParseCoder {
    fn parse_coder(&self) -> annotation_station_core::ids::CoderId;
}

impl ParseCoder for str {
    fn parse_coder(&self) -> annotation_station_core::ids::CoderId {
        annotation_station_core::ids::CoderId::parse(self).unwrap()
    }
}
