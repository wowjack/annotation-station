//! Several codebooks in one project (SPEC §5.7, FORMATS §5.9–§5.10): making, locking,
//! coding with, comparing and merging them.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use annotation_station_core::codebooks::Change;
use annotation_station_core::error::ErrorCode;
use annotation_station_core::ids::{CodebookId, NodeId};
use annotation_station_core::query::{
    BookInfo, CodebooksInfo, MergePreview, OutdatedInfo, Query, QueryResult,
};
use annotation_station_core::session::Session;
use common::{Pool, coder, command, create, entropy, run, unit};
use serde_json::{Value, json};

fn query(s: &Session, json: Value) -> QueryResult {
    let q: Query = serde_json::from_value(json.clone()).unwrap();
    s.query(&q).unwrap_or_else(|e| panic!("{json}: {e:?}"))
}

fn books(s: &Session) -> CodebooksInfo {
    match query(s, json!({"query": "codebooks"})) {
        QueryResult::Codebooks(b) => b,
        other => panic!("{other:?}"),
    }
}

fn book<'a>(info: &'a CodebooksInfo, name: &str) -> &'a BookInfo {
    info.books.iter().find(|b| b.name == name).unwrap()
}

fn rejected(s: &mut Session, json: Value) -> ErrorCode {
    let bytes = common::own_bytes(s);
    let err = s
        .execute(command(json.clone()), 50_000, entropy(7))
        .expect_err(&json.to_string());
    assert_eq!(common::own_bytes(s), bytes, "nothing written: {json}");
    err.code
}

/// Makes a codebook and returns its id.
fn make(s: &mut Session, now: u64, name: &str, from: Option<&CodebookId>) -> CodebookId {
    let mut json = json!({"command": "create_codebook", "name": name});
    if let Some(f) = from {
        json["from"] = json!(f);
    }
    CodebookId::parse(&run(s, now, json).created[0]).unwrap()
}

fn mine(s: &Session, u: &str) -> Vec<String> {
    let me = s.identity().unwrap();
    let eff = s.effective();
    let mut names: Vec<String> = (eff.coders[me].codes.get(&unit(u)))
        .into_iter()
        .flatten()
        .map(|c| eff.node(&NodeId::Code(c.clone())).unwrap().name.clone())
        .collect();
    names.sort();
    names
}

fn apply(s: &mut Session, now: u64, u: &str, codes: &[&NodeId]) {
    run(
        s,
        now,
        json!({"command": "set_codes", "units": [u], "add": codes}),
    );
}

/// Alex with an original codebook: Affect { Joy, Fear }, Other, and two coded units.
fn start() -> (Session, [NodeId; 4]) {
    let (mut s, _) = coder("Alex", &Pool::default(), 100);
    let g = create(&mut s, 110, "group", "Affect", None);
    let joy = create(&mut s, 111, "code", "Joy", Some(&g));
    let fear = create(&mut s, 112, "code", "Fear", Some(&g));
    let other = create(&mut s, 113, "code", "Other", None);
    apply(&mut s, 120, "u1", &[&joy]);
    apply(&mut s, 121, "u2", &[&fear, &other]);
    (s, [g, joy, fear, other])
}

#[test]
fn a_project_starts_with_one_codebook() {
    let (s, _) = start();
    let info = books(&s);
    assert_eq!(info.books.len(), 1);
    let original = &info.books[0];
    assert_eq!(original.id, CodebookId::original());
    assert_eq!((original.name.as_str(), original.codes), ("Codebook", 3));
    assert!(original.from.is_empty() && original.made_t.is_none() && !original.locked);
    assert_eq!(original.codings, 2);
    assert_eq!(original.users, vec![s.identity().unwrap().clone()]);
    assert_eq!(
        (info.mine.clone(), info.viewing.clone()),
        (original.id.clone(), original.id.clone())
    );
}

#[test]
fn a_copy_has_the_same_codes_and_an_empty_one_none() {
    let (mut s, [g, joy, fear, _]) = start();
    run(&mut s, 130, json!({"command": "delete_node", "id": fear}));
    let v2 = make(&mut s, 140, "Version 2", Some(&CodebookId::original()));
    let empty = make(&mut s, 141, "Fresh", None);
    let info = books(&s);
    let copy = book(&info, "Version 2");
    assert_eq!(copy.from[0].id, CodebookId::original());
    assert_eq!((copy.codes, copy.made_t), (2, Some(140)));
    assert_eq!(copy.made_by.as_ref(), s.identity());
    assert_eq!(book(&info, "Fresh").codes, 0);
    assert!(book(&info, "Fresh").from.is_empty());

    // The copy shows what the original shows, deleted codes left out.
    let copied = s.effective_of(&v2);
    assert_eq!(copied.displayed(), s.effective().displayed());
    assert_eq!(
        copied.node(&joy).unwrap().displayed_parent,
        g.as_group().cloned()
    );
    assert!(copied.node(&fear).is_none());
    assert!(copied.trash.is_empty());
    assert!(s.effective_of(&empty).displayed().is_empty());

    // Changing the copy leaves the original alone.
    s.set_viewing(Some(v2.clone())).unwrap();
    run(
        &mut s,
        150,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    assert_eq!(s.effective_of(&v2).node(&joy).unwrap().name, "Delight");
    assert_eq!(
        s.effective_of(&CodebookId::original())
            .node(&joy)
            .unwrap()
            .name,
        "Joy"
    );
}

#[test]
fn a_locked_codebook_can_be_coded_with_but_not_changed() {
    let (mut s, [g, joy, fear, _]) = start();
    let original = CodebookId::original();
    run(
        &mut s,
        130,
        json!({"command": "lock_codebook", "codebook": original, "locked": true}),
    );
    let info = books(&s);
    assert!(info.books[0].locked);
    assert_eq!(
        (info.books[0].lock_t, info.books[0].lock_by.as_ref()),
        (Some(130), s.identity())
    );
    for edit in [
        json!({"command": "create_node", "kind": "code", "name": "New"}),
        json!({"command": "edit_node", "id": joy, "name": "Renamed"}),
        json!({"command": "move_node", "id": joy}),
        json!({"command": "delete_node", "id": g}),
        json!({"command": "merge_node", "from": joy, "into": fear}),
        json!({"command": "import_codebook", "file": "{\"format\":\"annotation-station/codebook\",\"version\":1,\"nodes\":[]}"}),
        json!({"command": "rename_codebook", "codebook": original, "name": "Other name"}),
    ] {
        assert_eq!(rejected(&mut s, edit), ErrorCode::Locked);
    }
    apply(&mut s, 140, "u3", &[&joy]);
    assert_eq!(mine(&s, "u3"), ["Joy"]);
    run(
        &mut s,
        150,
        json!({"command": "lock_codebook", "codebook": original, "locked": false}),
    );
    run(
        &mut s,
        151,
        json!({"command": "edit_node", "id": joy, "name": "Renamed"}),
    );
}

#[test]
fn a_deleted_codebook_is_good_for_nothing_but_restoring() {
    let (mut s, [_, joy, _, _]) = start();
    let v2 = make(&mut s, 130, "Version 2", Some(&CodebookId::original()));
    let v3 = make(&mut s, 131, "Version 3", Some(&v2));
    let on = |name: &str, codebook: &CodebookId| json!({"command": name, "codebook": codebook});
    // Neither the first one, nor mine, nor a locked one.
    assert_eq!(
        rejected(&mut s, on("delete_codebook", &CodebookId::original())),
        ErrorCode::InvalidRequest
    );
    run(&mut s, 140, on("use_codebook", &v3));
    assert_eq!(
        rejected(&mut s, on("delete_codebook", &v3)),
        ErrorCode::InvalidRequest
    );
    let lock = |locked: bool| json!({"command": "lock_codebook", "codebook": v2, "locked": locked});
    run(&mut s, 141, lock(true));
    assert_eq!(
        rejected(&mut s, on("delete_codebook", &v2)),
        ErrorCode::Locked
    );
    run(&mut s, 142, lock(false));

    run(&mut s, 150, on("delete_codebook", &v2));
    let info = books(&s);
    let gone = book(&info, "Version 2").deleted.clone().unwrap();
    assert_eq!((gone.t, Some(&gone.by)), (150, s.identity()));
    assert!(book(&info, "Version 3").deleted.is_none());
    for refused in [
        on("use_codebook", &v2),
        json!({"command": "rename_codebook", "codebook": v2, "name": "Other name"}),
        lock(true),
        json!({"command": "create_codebook", "name": "Copy", "from": v2}),
        json!({"command": "merge_codebooks", "a": v2, "b": v3, "name": "Both"}),
    ] {
        assert_eq!(rejected(&mut s, refused), ErrorCode::InvalidRequest);
    }
    let before = common::own_bytes(&s);
    run(&mut s, 151, on("delete_codebook", &v2));
    assert_eq!(common::own_bytes(&s), before, "it is deleted already");

    run(&mut s, 160, on("restore_codebook", &v2));
    assert!(book(&books(&s), "Version 2").deleted.is_none());
    run(&mut s, 161, on("use_codebook", &v2));
    assert!(s.effective().is_live(&joy));
}

#[test]
fn whoever_codes_with_a_deleted_codebook_goes_on() {
    let (mut alex, [_, joy, _, _]) = start();
    let v2 = make(&mut alex, 130, "Version 2", Some(&CodebookId::original()));
    let mut f = Pool::default();
    f.sync(&mut alex, 135);
    let (mut bo, _) = coder("Bo", &f, 136);
    run(
        &mut bo,
        140,
        json!({"command": "use_codebook", "codebook": v2}),
    );
    apply(&mut bo, 141, "u1", &[&joy]);
    run(
        &mut alex,
        150,
        json!({"command": "delete_codebook", "codebook": v2}),
    );
    f.sync(&mut alex, 160);
    f.sync(&mut bo, 161);

    assert_eq!(bo.my_codebook(), v2);
    assert_eq!(mine(&bo, "u1"), ["Joy"]);
    assert!(book(&books(&bo), "Version 2").deleted.is_some());
    apply(&mut bo, 170, "u2", &[&joy]);
    let new = create(&mut bo, 171, "code", "Surprise", None);
    assert!(bo.effective().is_live(&new));
    assert_eq!(book(&books(&bo), "Version 2").codings, 2);
}

#[test]
fn an_edit_made_after_the_lock_waits_for_the_unlock() {
    let (mut alex, [_, joy, _, _]) = start();
    let mut f = Pool::default();
    f.sync(&mut alex, 125);
    let (mut bo, _) = coder("Bo", &f, 126);
    // Bo renames Joy without having seen Alex lock the codebook.
    let original = CodebookId::original();
    run(
        &mut alex,
        130,
        json!({"command": "lock_codebook", "codebook": original, "locked": true}),
    );
    run(
        &mut bo,
        140,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    f.sync(&mut bo, 141);
    f.sync(&mut alex, 142);
    f.sync(&mut bo, 143);
    for s in [&alex, &bo] {
        assert_eq!(
            s.effective().node(&joy).unwrap().name,
            "Joy",
            "frozen as locked"
        );
    }
    run(
        &mut alex,
        150,
        json!({"command": "lock_codebook", "codebook": original, "locked": false}),
    );
    assert_eq!(alex.effective().node(&joy).unwrap().name, "Delight");
}

#[test]
fn switching_codebooks_moves_codings_that_keep_every_code() {
    let (mut s, [g, joy, fear, other]) = start();
    apply(&mut s, 122, "u3", &[&joy, &other]);
    let v2 = make(&mut s, 130, "Version 2", Some(&CodebookId::original()));
    // In Version 2: Joy renamed, Fear merged into a new code, Other deleted.
    s.set_viewing(Some(v2.clone())).unwrap();
    let bad = create(&mut s, 132, "code", "Bad feeling", Some(&g));
    run(
        &mut s,
        133,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    run(
        &mut s,
        134,
        json!({"command": "merge_node", "from": fear, "into": bad}),
    );
    run(&mut s, 135, json!({"command": "delete_node", "id": other}));
    // Seen through Version 2, the codings made with the original wait.
    assert_eq!(
        s.effective().coders[s.identity().unwrap()].elsewhere.len(),
        3
    );
    assert!(mine(&s, "u1").is_empty());

    // Switching moves those it can: u1 (Joy) only.
    s.set_viewing(None).unwrap();
    let moved = run(
        &mut s,
        140,
        json!({"command": "use_codebook", "codebook": v2}),
    );
    assert_eq!(moved.affected, 1);
    assert_eq!(mine(&s, "u1"), ["Delight"]);
    let project = match query(&s, json!({"query": "project"})) {
        QueryResult::Project(p) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        (project.outdated, project.elsewhere, project.units_coded),
        (2, 2, 3)
    );

    // What waits for review, and what each code becomes.
    let outdated = |s: &Session, u: &str| match query(s, json!({"query": "outdated", "unit": u})) {
        QueryResult::Outdated(o) => o,
        other => panic!("{other:?}"),
    };
    let OutdatedInfo { codebook, codes } = outdated(&s, "u2");
    assert_eq!(codebook.unwrap().name, "Codebook");
    let said: Vec<(String, Option<String>)> = codes
        .into_iter()
        .map(|c| (c.name, c.becomes.map(|b| b.name)))
        .collect();
    assert_eq!(
        said,
        [
            ("Fear".into(), Some("Bad feeling".into())),
            ("Other".into(), None)
        ]
    );
    assert!(outdated(&s, "u1").codebook.is_none());

    // The filter finds them; coding one moves it and drops the code that is gone.
    let view = json!({"filters": [{"kind": "other_codebook", "by": "me"}], "group_by": [], "order": {"kind": "source"}, "page_size": 50});
    let QueryResult::Select(sel) = query(&s, json!({"query": "select", "view": view})) else {
        panic!()
    };
    assert_eq!(sel.units, [unit("u2"), unit("u3")]);
    run(
        &mut s,
        150,
        json!({"command": "set_codes", "units": ["u2"]}),
    );
    assert_eq!(mine(&s, "u2"), ["Bad feeling"]);
    apply(&mut s, 151, "u3", &[&bad]);
    assert_eq!(mine(&s, "u3"), ["Bad feeling", "Delight"]);
    assert_eq!(
        s.effective().coders[s.identity().unwrap()].elsewhere.len(),
        0
    );
}

#[test]
fn codes_are_applied_only_with_the_codebook_one_codes_with() {
    let (mut s, [_, joy, _, _]) = start();
    let v2 = make(&mut s, 130, "Version 2", Some(&CodebookId::original()));
    s.set_viewing(Some(v2.clone())).unwrap();
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "set_codes", "units": ["u3"], "add": [joy]})
        ),
        ErrorCode::InvalidRequest
    );
    // Seen through Version 2, the codings made with the original are left out.
    assert!(s.effective().coders.values().all(|c| c.codes.is_empty()));
    s.set_viewing(None).unwrap();
    assert_eq!(mine(&s, "u1"), ["Joy"]);
    assert!(
        s.set_viewing(Some(CodebookId::parse("b_zzzzzzzzzz").unwrap()))
            .is_err()
    );
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "use_codebook", "codebook": "b_zzzzzzzzzz"})
        ),
        ErrorCode::InvalidRequest
    );
}

#[test]
fn comparing_two_codebooks_lists_what_changed() {
    let (mut s, [g, joy, fear, other]) = start();
    let v2 = make(&mut s, 130, "Version 2", Some(&CodebookId::original()));
    s.set_viewing(Some(v2.clone())).unwrap();
    let new = create(&mut s, 131, "code", "Surprise", None);
    run(
        &mut s,
        132,
        json!({"command": "edit_node", "id": joy, "name": "Delight", "description": "Happy", "color": "#1c71d8"}),
    );
    run(
        &mut s,
        133,
        json!({"command": "merge_node", "from": fear, "into": joy}),
    );
    run(
        &mut s,
        134,
        json!({"command": "move_node", "id": other, "parent": g}),
    );
    let original = CodebookId::original();
    let QueryResult::CompareCodebooks(diff) = query(
        &s,
        json!({"query": "compare_codebooks", "old": original, "new": v2}),
    ) else {
        panic!()
    };
    let kinds: Vec<String> = diff
        .changes
        .iter()
        .map(|c| {
            serde_json::to_value(c).unwrap()["kind"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "renamed",
            "described",
            "recolored",
            "moved",
            "added",
            "merged"
        ]
    );
    assert!(diff.changes.contains(&Change::Added {
        node: new,
        name: "Surprise".into()
    }));
    assert!(diff.changes.contains(&Change::Merged {
        node: fear.clone(),
        name: "Fear".into(),
        into: "Delight".into()
    }));
    assert!(diff.changes.contains(&Change::Moved {
        node: other,
        name: "Other".into(),
        from: None,
        to: Some("Affect".into())
    }));
    // The other way round, the added code is deleted.
    let QueryResult::CompareCodebooks(back) = query(
        &s,
        json!({"query": "compare_codebooks", "old": v2, "new": original}),
    ) else {
        panic!()
    };
    assert!(
        back.changes
            .iter()
            .any(|c| matches!(c, Change::Deleted { name, .. } if name == "Surprise"))
    );
    assert!(
        back.changes
            .iter()
            .any(|c| matches!(c, Change::Unmerged { node, .. } if *node == fear))
    );
}

fn preview(s: &Session, a: &CodebookId, b: &CodebookId, choices: Value) -> MergePreview {
    match query(
        s,
        json!({"query": "merge_codebooks", "a": a, "b": b, "choices": choices}),
    ) {
        QueryResult::MergeCodebooks(p) => p,
        other => panic!("{other:?}"),
    }
}

/// Two reviewers' copies of one locked codebook.
fn two_copies() -> (Session, Session, Pool, [NodeId; 4], CodebookId, CodebookId) {
    let (mut alex, nodes) = start();
    let original = CodebookId::original();
    run(
        &mut alex,
        125,
        json!({"command": "lock_codebook", "codebook": original, "locked": true}),
    );
    let mut f = Pool::default();
    f.sync(&mut alex, 126);
    let (mut bo, _) = coder("Bo", &f, 127);
    let a = make(&mut alex, 130, "Alex's", Some(&original));
    let b = make(&mut bo, 131, "Bo's", Some(&original));
    alex.set_viewing(Some(a.clone())).unwrap();
    bo.set_viewing(Some(b.clone())).unwrap();
    (alex, bo, f, nodes, a, b)
}

#[test]
fn merging_takes_what_one_side_changed_and_asks_about_the_rest() {
    let (mut alex, mut bo, mut f, [g, joy, fear, other], a, b) = two_copies();
    // Alex: renames Joy, describes Fear, adds Calm. Bo: renames Joy too, recolors Fear,
    // adds Anger, deletes Other.
    run(
        &mut alex,
        140,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    run(
        &mut alex,
        141,
        json!({"command": "edit_node", "id": fear, "description": "Afraid"}),
    );
    let calm = create(&mut alex, 142, "code", "Calm", Some(&g));
    run(
        &mut bo,
        143,
        json!({"command": "edit_node", "id": joy, "name": "Happiness"}),
    );
    run(
        &mut bo,
        144,
        json!({"command": "edit_node", "id": fear, "color": "#1c71d8"}),
    );
    let anger = create(&mut bo, 145, "code", "Anger", Some(&g));
    run(&mut bo, 146, json!({"command": "delete_node", "id": other}));
    f.sync(&mut alex, 150);
    f.sync(&mut bo, 151);
    f.sync(&mut alex, 152);

    let p = preview(&alex, &a, &b, json!([]));
    assert_eq!(p.conflicts.len(), 1, "{:?}", p.conflicts);
    let c = &p.conflicts[0];
    assert_eq!(
        (c.node.clone(), c.a.as_str(), c.b.as_str()),
        (joy.clone(), "Delight", "Happiness")
    );
    assert_eq!((p.only_a, p.only_b, p.changed_a, p.changed_b), (1, 1, 1, 1));
    let unresolved = json!({"command": "merge_codebooks", "a": a, "b": b, "name": "Version 2"});
    assert_eq!(rejected(&mut alex, unresolved), ErrorCode::InvalidRequest);

    let choices = json!([{"node": joy, "part": "name", "take": "text", "text": "Joy and delight"}]);
    assert!(preview(&alex, &a, &b, choices.clone()).conflicts.is_empty());
    let made = run(
        &mut alex,
        160,
        json!({"command": "merge_codebooks", "a": a, "b": b, "name": "Version 2", "choices": choices}),
    );
    let v2 = CodebookId::parse(&made.created[0]).unwrap();
    let info = books(&alex);
    let merged = book(&info, "Version 2");
    assert_eq!(
        merged.from.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        [a, b]
    );
    let eff = alex.effective_of(&v2);
    let name = |id: &NodeId| eff.node(id).map(|n| n.name.clone());
    assert_eq!(name(&joy).unwrap(), "Joy and delight");
    assert_eq!(eff.node(&fear).unwrap().description, "Afraid");
    assert_eq!(
        eff.node(&fear)
            .unwrap()
            .own_color
            .as_ref()
            .unwrap()
            .as_str(),
        "#1c71d8"
    );
    assert!(eff.is_live(&calm) && eff.is_live(&anger));
    assert!(
        !eff.nodes.contains_key(&other),
        "Bo deleted it and Alex did not change it"
    );
    assert!(eff.flags.is_empty(), "{:?}", eff.flags);
}

#[test]
fn deleting_what_the_other_side_changed_is_a_conflict() {
    let (mut alex, mut bo, mut f, [_, joy, _, _], a, b) = two_copies();
    run(
        &mut alex,
        140,
        json!({"command": "edit_node", "id": joy, "description": "Glad"}),
    );
    run(&mut bo, 141, json!({"command": "delete_node", "id": joy}));
    f.sync(&mut alex, 150);
    f.sync(&mut bo, 151);
    f.sync(&mut alex, 152);
    let p = preview(&alex, &a, &b, json!([]));
    assert_eq!(p.conflicts.len(), 1);
    assert_eq!(
        (p.conflicts[0].a.as_str(), p.conflicts[0].b.as_str()),
        ("kept, and changed", "deleted")
    );
    for (take, kept) in [("a", true), ("b", false)] {
        let choices = json!([{"node": joy, "part": "deleted", "take": take}]);
        assert!(preview(&alex, &a, &b, choices.clone()).conflicts.is_empty());
        let made = run(
            &mut alex,
            160,
            json!({"command": "merge_codebooks", "a": a, "b": b, "name": format!("Merged {take}"), "choices": choices}),
        );
        let eff = alex.effective_of(&CodebookId::parse(&made.created[0]).unwrap());
        assert_eq!(eff.is_live(&joy), kept);
    }
}

#[test]
fn merging_a_copy_back_takes_what_changed_in_it() {
    // Version 2 is a copy of the original; the original was not changed since, so
    // everything Version 2 changed comes through, and what it deleted stays deleted.
    let (mut s, [_, joy, fear, other]) = start();
    let original = CodebookId::original();
    let v2 = make(&mut s, 130, "Version 2", Some(&original));
    s.set_viewing(Some(v2.clone())).unwrap();
    run(
        &mut s,
        131,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    run(&mut s, 132, json!({"command": "delete_node", "id": other}));
    let p = preview(&s, &original, &v2, json!([]));
    assert!(p.conflicts.is_empty(), "{:?}", p.conflicts);
    let made = run(
        &mut s,
        140,
        json!({"command": "merge_codebooks", "a": original, "b": v2, "name": "Version 3"}),
    );
    let eff = s.effective_of(&CodebookId::parse(&made.created[0]).unwrap());
    assert_eq!(eff.node(&joy).unwrap().name, "Delight");
    assert!(eff.is_live(&fear) && !eff.nodes.contains_key(&other));
    assert_eq!(
        rejected(
            &mut s,
            json!({"command": "merge_codebooks", "a": v2, "b": v2, "name": "Same"})
        ),
        ErrorCode::InvalidRequest
    );
}

#[test]
fn the_codes_column_counts_in_its_own_codebook() {
    use annotation_station_core::setup::{CodesColumn, Setup};
    use std::collections::BTreeMap;
    let rows = [("u1", "Joy"), ("u2", "Joy")]
        .iter()
        .map(|(id, labels)| ((*id).to_owned(), vec![(*labels).to_owned()]));
    let mut project = common::project_with(&["labels"], rows);
    project.info.setup = Some(Setup {
        codes: Some(CodesColumn {
            field: "labels".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: BTreeMap::new(),
            codebook: None,
        }),
        ..Setup::default_for(&["labels".into()])
    });
    let mut s = Session::new(project, 1);
    s.set_identity(
        annotation_station_core::session::Identity::New {
            name: "Alex".into(),
        },
        100,
        entropy(1),
    )
    .unwrap();
    create(&mut s, 110, "code", "Joy", None);
    let suggested = |s: &Session| {
        let eff = s.effective();
        let column = eff.column.as_ref().unwrap().coder.clone();
        (
            eff.coders[&column].codes.len(),
            eff.coders[&column].elsewhere.len(),
        )
    };
    assert_eq!(suggested(&s), (2, 0));
    let v2 = make(&mut s, 120, "Version 2", Some(&CodebookId::original()));
    s.set_viewing(Some(v2)).unwrap();
    assert_eq!(
        suggested(&s),
        (0, 2),
        "left out, made with the original codebook"
    );
}
