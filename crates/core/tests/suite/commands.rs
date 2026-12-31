//! Every command's preconditions and effects (`crates/core/ARCHITECTURE.md` §6).

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use crate::common::{Pool, coder, command, create, entropy, run, unit};
use annotation_station_core::command::Command;
use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::coder::Said;
use annotation_station_core::ids::{CodeId, NodeId};
use annotation_station_core::model::{CopyNumber, Reg};
use annotation_station_core::session::{Identity, Session};

use serde_json::{Value, json};

/// A command that must be rejected, by its shape (as the WASM boundary reports a request
/// it cannot parse: `invalid_request`) or by the session.
fn rejected(s: &mut Session, json: Value) -> ErrorCode {
    let Ok(cmd) = serde_json::from_value::<Command>(json.clone()) else {
        return ErrorCode::InvalidRequest;
    };
    let revision = s.revision();
    let bytes = common::own_bytes(s);
    let err = s
        .execute(cmd, 10_000, entropy(1))
        .expect_err(&json.to_string());
    assert_eq!(
        s.revision(),
        revision,
        "a rejected command changes nothing: {json}"
    );
    assert_eq!(
        common::own_bytes(s),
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
    let (mut s, _) = coder("Alex", &Pool::default(), 100);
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
            json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "x", "x": 1})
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
        json!({"command": "merge_node", "from": fear, "into": joy}),
    );
    assert_eq!(codes(&s, "u1"), vec![joy.as_code().unwrap().clone()]);
    run(
        &mut s,
        203,
        json!({"command": "set_codes", "units": ["u2"], "remove": [joy]}),
    );
    assert!(codes(&s, "u2").is_empty());
    run(&mut s, 204, json!({"command": "unmerge_node", "id": fear}));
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
fn flags_and_name() {
    let (mut s, ..) = setup();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_flag", "unit": "u9", "on": true})
        ),
        ErrorCode::UnknownUnit
    );
    run(
        &mut s,
        201,
        json!({"command": "set_flag", "unit": "u1", "on": true}),
    );
    let me = s.identity().unwrap().clone();
    assert!(s.effective().coders[&me].flagged.contains(&unit("u1")));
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

/// A merge deletes everything it leaves out with one stamp. Each node comes back with what was in
/// it or merged into it, and with nothing else.
#[test]
fn what_one_stamp_deleted_comes_back_node_by_node() {
    let (mut s, g, joy, fear) = setup();
    let other = create(&mut s, 200, "code", "Other", None);
    let into_other = create(&mut s, 201, "code", "Another", None);
    let circle = ["One", "Two"].map(|name| create(&mut s, 202, "code", name, None));
    let mut project = s.project().clone();
    let me = s.identity().unwrap().clone();
    let doc = project.coders.get_mut(&me).unwrap();
    let nodes = &mut doc.codebooks.values_mut().next().unwrap().nodes;
    for node in nodes.values_mut() {
        node.put(Reg::new(300, Said::Deleted(true)));
    }
    let links = [
        (&into_other, &other),
        (&circle[0], &circle[1]),
        (&circle[1], &circle[0]),
    ];
    for (from, into) in links {
        let into = Said::MergedInto(Some(into.clone()));
        nodes.get_mut(from).unwrap().put(Reg::new(250, into));
    }
    let mut s = Session::new(project, 400);
    s.set_identity(
        Identity::Existing {
            coder: me,
            copy: Some(CopyNumber::FIRST),
        },
        400,
        entropy(1),
    )
    .unwrap();

    let trash = |s: &Session| -> BTreeMap<NodeId, BTreeSet<NodeId>> {
        let trash = s.effective().trash.iter();
        trash
            .map(|d| (d.top.clone(), d.nodes.iter().cloned().collect()))
            .collect()
    };
    let last = circle.iter().max().unwrap().clone();
    let expected = BTreeMap::from([
        (g.clone(), BTreeSet::from([g.clone(), joy, fear.clone()])),
        (other.clone(), BTreeSet::from([other.clone(), into_other])),
        (last.clone(), circle.into_iter().collect()),
    ]);
    assert_eq!(trash(&s), expected);

    run(&mut s, 401, json!({"command": "restore_node", "id": fear}));
    assert_eq!(s.effective().roots, [g]);
    assert_eq!(trash(&s).len(), 2);
    run(&mut s, 402, json!({"command": "restore_node", "id": other}));
    assert_eq!(trash(&s).into_keys().collect::<Vec<_>>(), [last]);
}

#[test]
fn delete_restore_merge() {
    let (mut s, g, joy, fear) = setup();
    let other = create(&mut s, 200, "code", "Other", None);
    run(
        &mut s,
        201,
        json!({"command": "merge_node", "from": other, "into": fear}),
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
            json!({"command": "merge_node", "from": joy, "into": joy})
        ),
        ErrorCode::InvalidRequest
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "merge_node", "from": other, "into": joy})
        ),
        ErrorCode::NotLive,
        "already merged away"
    );
    assert_eq!(
        rejected(&mut s, json!({"command": "unmerge_node", "id": joy})),
        ErrorCode::InvalidRequest
    );
    run(&mut s, 205, json!({"command": "unmerge_node", "id": other}));
    assert!(s.effective().node(&other).unwrap().live);
}

/// What is in each group, and at the top level, by name.
fn tree(s: &Session) -> String {
    let eff = s.effective();
    let mut out = String::new();
    let mut stack: Vec<(&NodeId, usize)> = eff.roots.iter().rev().map(|id| (id, 0)).collect();
    while let Some((id, depth)) = stack.pop() {
        let node = eff.node(id).unwrap();
        out += &format!("{}{} ", ">".repeat(depth), node.name);
        stack.extend(node.children.iter().rev().map(|c| (c, depth + 1)));
    }
    out.trim_end().to_owned()
}

/// The groups and codes of `names`, as [`tree`] writes them.
fn planted(names: &str) -> (Session, impl Fn(&str) -> NodeId + use<>) {
    let (mut s, _) = coder("Alex", &Pool::default(), 100);
    let mut ids: Vec<(String, NodeId)> = Vec::new();
    let mut open: Vec<NodeId> = Vec::new();
    for (now, entry) in (110..).zip(names.split(' ')) {
        let name = entry.trim_start_matches('>');
        open.truncate(entry.len() - name.len());
        let group = name.starts_with(char::is_uppercase);
        let kind = if group { "group" } else { "code" };
        let id = create(&mut s, now, kind, name, open.last());
        ids.push((name.to_owned(), id.clone()));
        if group {
            open.push(id);
        }
    }
    assert_eq!(tree(&s), names);
    let id_of = move |name: &str| ids.iter().find(|(n, _)| n == name).unwrap().1.clone();
    (s, id_of)
}

fn merge(s: &mut Session, now: u64, from: &NodeId, into: &NodeId) {
    let command = json!({"command": "merge_node", "from": from, "into": into});
    assert_eq!(run(s, now, command).affected, 1);
}

fn unmerge(s: &mut Session, now: u64, id: &NodeId) {
    let command = json!({"command": "unmerge_node", "id": id});
    assert_eq!(run(s, now, command).affected, 1);
}

#[test]
fn a_merged_group_brings_along_what_is_in_it() {
    let before = "A >x >B >>y >z C >u >v";
    let (mut s, id) = planted(before);
    merge(&mut s, 200, &id("A"), &id("C"));
    assert_eq!(tree(&s), "C >u >v >x >B >>y >z");
    // It goes where the merged group is merged into.
    let late = create(&mut s, 201, "group", "D", None);
    merge(&mut s, 202, &id("C"), &late);
    assert_eq!(tree(&s), "D >u >v >x >B >>y >z");
    unmerge(&mut s, 203, &id("C"));
    assert_eq!(tree(&s), "C >u >v >x >B >>y >z D");
    unmerge(&mut s, 204, &id("A"));
    assert_eq!(tree(&s), format!("{before} D"));

    // What somebody moved meanwhile stays where they put it.
    merge(&mut s, 300, &id("A"), &id("C"));
    run(
        &mut s,
        301,
        json!({"command": "move_node", "id": id("x"), "parent": id("C"), "before": id("u")}),
    );
    unmerge(&mut s, 302, &id("A"));
    assert_eq!(tree(&s), "A >B >>y >z C >x >u >v D");

    for (from, into) in [("x", "C"), ("C", "x"), ("C", "C")] {
        let command = json!({"command": "merge_node", "from": id(from), "into": id(into)});
        assert_eq!(rejected(&mut s, command), ErrorCode::InvalidRequest);
    }
}

#[test]
fn a_group_merged_into_one_inside_it_gives_it_its_place() {
    let (mut s, id) = planted("First A >x >B >>C >>>y >z Last");
    merge(&mut s, 200, &id("A"), &id("C"));
    assert_eq!(tree(&s), "First C >y >x >B >z Last");
    unmerge(&mut s, 201, &id("A"));
    assert_eq!(tree(&s), "First A >x >B >z C >y Last");
}

#[test]
fn a_group_merged_into_the_one_it_is_in_is_dissolved() {
    let before = "A >B >>x >>y >z";
    let (mut s, id) = planted(before);
    merge(&mut s, 200, &id("B"), &id("A"));
    assert_eq!(tree(&s), "A >z >x >y");
    unmerge(&mut s, 201, &id("B"));
    assert_eq!(tree(&s), before);
}

/// A group that is unmerged cannot go back to a place that was moved into it meanwhile.
#[test]
fn an_unmerged_group_goes_beside_the_other_if_its_place_is_in_it() {
    let (mut s, id) = planted("Place >A >>B >>x Other >y Last");
    merge(&mut s, 200, &id("A"), &id("Other"));
    assert_eq!(tree(&s), "Place Other >y >B >x Last");
    run(
        &mut s,
        201,
        json!({"command": "move_node", "id": id("Place"), "parent": id("B")}),
    );
    assert_eq!(tree(&s), "Other >y >B >>Place >x Last");
    unmerge(&mut s, 202, &id("A"));
    assert_eq!(tree(&s), "Other >y A >B >>Place >x Last");
    assert!(s.effective().flags.is_empty(), "{:?}", s.effective().flags);

    // If its place was merged into the same group, it goes back to it there.
    let (mut s, id) = planted("Place >A >>x >y Other Last");
    merge(&mut s, 200, &id("A"), &id("Other"));
    merge(&mut s, 201, &id("Place"), &id("Other"));
    unmerge(&mut s, 202, &id("A"));
    assert_eq!(tree(&s), "Other >y >A >>x Last");
}

#[test]
fn the_setup() {
    let (mut s, ..) = setup();
    let default = serde_json::to_value(s.setup().0).unwrap();
    let mut grouped = default.clone();
    grouped["group_by"] = json!(["text"]);
    let mut bad = default.clone();
    bad["group_by"] = json!(["nope"]);
    let put = |setup: &serde_json::Value| json!({"command": "put_setup", "setup": setup});
    assert_eq!(rejected(&mut s, put(&bad)), ErrorCode::InvalidRequest);
    // What already counts is not written.
    assert_eq!(run(&mut s, 200, put(&default)).affected, 0);
    assert!(s.setup().1.is_none());
    assert_eq!(run(&mut s, 201, put(&grouped)).affected, 1);
    let (setup, saved) = s.setup();
    assert_eq!(setup.group_by, ["text"]);
    assert_eq!(saved.unwrap().t, 201);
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
    assert_eq!(eff.consensus[&unit("u1")].v.iter().next(), joy.as_code());
    assert_eq!(
        codes(&s, "u1"),
        vec![fear.as_code().unwrap().clone()],
        "my own coding is unchanged"
    );
    run(
        &mut s,
        202,
        json!({"command": "set_consensus", "units": ["u1"], "codes": null}),
    );
    assert!(!s.effective().consensus.contains_key(&unit("u1")));
    assert!(s.effective().consensus.contains_key(&unit("u2")));
    // One can agree that nothing applies, and what is to be agreed on has to be said.
    run(
        &mut s,
        203,
        json!({"command": "set_consensus", "units": ["u1"], "codes": []}),
    );
    assert!(s.effective().consensus[&unit("u1")].v.is_empty());
    assert_eq!(
        rejected(&mut s, json!({"command": "set_consensus", "units": ["u1"]})),
        ErrorCode::InvalidRequest
    );
}

#[test]
fn nothing_applies() {
    let (mut s, _, joy, fear) = setup();
    let mark = |units: &[&str], on: bool| json!({"command": "set_nothing_applies", "units": units, "on": on});
    let coded = |s: &Session| -> Vec<(String, usize)> {
        let mine = &s.effective().coders[s.identity().unwrap()];
        let codes = mine.codes.iter();
        codes.map(|(u, c)| (u.to_string(), c.len())).collect()
    };
    let is = |expected: &[(&str, usize)]| -> Vec<(String, usize)> {
        expected.iter().map(|(u, n)| ((*u).into(), *n)).collect()
    };
    assert_eq!(
        rejected(&mut s, mark(&["u1", "nope"], true)),
        ErrorCode::UnknownUnit
    );

    // Units with codes stay as they are, marked ones too: no new stamp.
    let add =
        |code: &NodeId, unit: &str| json!({"command": "set_codes", "units": [unit], "add": [code]});
    run(&mut s, 200, add(&joy, "u1"));
    assert_eq!(
        run(&mut s, 201, mark(&["u1", "u2", "u3"], true)).affected,
        2
    );
    assert_eq!(coded(&s), is(&[("u1", 1), ("u2", 0), ("u3", 0)]));
    let revision = s.revision();
    assert_eq!(run(&mut s, 202, mark(&["u1", "u2"], true)).affected, 0);
    assert_eq!(s.revision(), revision);

    // The mark goes with the first code, and does not come back with taking that away.
    run(&mut s, 203, add(&fear, "u2"));
    assert_eq!(coded(&s), is(&[("u1", 1), ("u2", 1), ("u3", 0)]));
    let command = json!({"command": "set_codes", "units": ["u2"], "remove": [fear]});
    run(&mut s, 204, command);
    assert_eq!(coded(&s), is(&[("u1", 1), ("u3", 0)]));

    // Taking marks away leaves codes alone.
    assert_eq!(run(&mut s, 205, mark(&["u1", "u3"], false)).affected, 1);
    assert_eq!(coded(&s), is(&[("u1", 1)]));

    // A unit whose only code was deleted is not coded: nothing may apply to it now.
    let command = json!({"command": "delete_node", "id": joy});
    run(&mut s, 206, command);
    assert_eq!(coded(&s), []);
    assert_eq!(run(&mut s, 207, mark(&["u1"], true)).affected, 1);
    assert_eq!(coded(&s), is(&[("u1", 0)]));
}

#[test]
fn identity_rules() {
    let mut f = Pool::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    f.sync(&mut alex, 110);
    let mut s = common::open();
    f.load(&mut s, 120);
    assert!(
        s.set_identity(
            Identity::Existing {
                coder: "zed-0000".parse_coder(),
                copy: None,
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
        s.set_identity(
            Identity::Existing {
                coder: a.clone(),
                copy: Some(CopyNumber::FIRST)
            },
            120,
            entropy(1)
        )
        .unwrap(),
        a
    );
    assert!(
        s.set_identity(
            Identity::Existing {
                coder: a,
                copy: Some(CopyNumber::FIRST)
            },
            120,
            entropy(1)
        )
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

/// A file over the limit could be written, but not read again.
#[test]
fn nothing_is_kept_that_would_make_the_file_too_large() {
    let units: Vec<String> = (0..20_000).map(|i| format!("unit-{i:05}")).collect();
    let mut s = Session::new(common::project_of(units.iter().cloned()), 1);
    let me = Identity::New { name: "Al".into() };
    s.set_identity(me, 2, entropy(2)).unwrap();
    let codes: Vec<NodeId> = (0..70)
        .map(|i| create(&mut s, 10 + i, "code", &format!("Code {i}"), None))
        .collect();
    let before = common::own_bytes(&s);
    let (revision, clock) = (s.revision(), s.clock());
    let everywhere = json!({"command": "set_codes", "units": units, "add": codes});
    let e = s.execute(command(everywhere), 100, entropy(100));
    assert_eq!(e.unwrap_err().code, ErrorCode::LimitExceeded);
    assert_eq!(common::own_bytes(&s), before);
    assert_eq!((s.revision(), s.clock()), (revision, clock));
    // Half of them fit.
    run(
        &mut s,
        110,
        json!({"command": "set_codes", "units": units, "add": codes[..35]}),
    );
}

/// Ids are those of the whole project: a code is the same one in every codebook that has it.
#[test]
fn a_new_node_gets_an_id_that_no_codebook_has() {
    let (mut s, ..) = setup();
    let new = |name: &str| json!({"command": "create_node", "kind": "code", "name": name});
    let same = |s: &mut Session, now: u64, json: Value| {
        s.execute(command(json), now, entropy(77))
            .unwrap()
            .created
            .remove(0)
    };
    let first = same(&mut s, 1000, new("First"));
    let two = json!({"command": "create_codebook", "name": "Two"});
    let two = run(&mut s, 1010, two).created.remove(0);
    s.set_viewing(Some(
        annotation_station_core::ids::CodebookId::parse(&two).unwrap(),
    ))
    .unwrap();
    let second = same(&mut s, 1020, new("Second"));
    assert_ne!(first, second);
    let node = r#"{"kind":"code","name":"N","description":"","color":null}"#;
    let file = format!(
        r#"{{"format":"annotation-station/codebook","version":"1.0","nodes":[{node},{node}]}}"#
    );
    let import = json!({"command": "import_codebook", "file": file});
    let created = s
        .execute(command(import), 1030, entropy(77))
        .unwrap()
        .created;
    let all: std::collections::BTreeSet<_> = created.iter().chain([&first, &second]).collect();
    assert_eq!(all.len(), 4);
}
