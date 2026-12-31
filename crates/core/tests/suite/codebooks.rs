//! Several codebooks in one project (SPEC §5.7, FORMATS §5.9–§5.10): making, locking,
//! coding with, comparing and merging them.

use crate::common;
use crate::common::{Pool, coder, command, create, entropy, run, unit};
use annotation_station_core::codebooks::Change;
use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::coder::CodeSet;
use annotation_station_core::ids::{CodebookId, CoderId, NodeId};
use annotation_station_core::model::Reg;
use annotation_station_core::query::{
    BookInfo, CodebooksInfo, MergePreview, OutdatedInfo, Query, QueryResult,
};
use annotation_station_core::session::Session;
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
        json!({"command": "import_codebook", "file": "{\"format\":\"annotation-station/codebook\",\"version\":\"1.0\",\"nodes\":[]}"}),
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

/// A code whose group is deleted shows in the group around that, in a merged codebook as in the one
/// that deleted it.
#[test]
fn merging_leaves_a_code_in_the_group_around_a_deleted_one() {
    let (mut s, [_, joy, ..]) = start();
    let topics = create(&mut s, 120, "group", "Topics", None);
    let loops = create(&mut s, 121, "group", "Loops", Some(&topics));
    let nested = create(&mut s, 122, "code", "Nested", Some(&loops));
    let merge = json!({"command": "merge_node", "from": nested, "into": joy});
    run(&mut s, 123, merge);
    let original = CodebookId::original();
    let v2 = make(&mut s, 130, "Version 2", Some(&original));
    s.set_viewing(Some(v2.clone())).unwrap();
    // Nobody sees the merged code when the group is deleted, so it stays, and can come back.
    run(&mut s, 131, json!({"command": "delete_node", "id": loops}));
    run(
        &mut s,
        132,
        json!({"command": "unmerge_node", "id": nested}),
    );
    let place = |s: &Session, book: &CodebookId| {
        let node = s.effective_of(book).node(&nested).unwrap().clone();
        node.displayed_parent.map(NodeId::Group)
    };
    assert_eq!(place(&s, &v2), Some(topics.clone()));
    for (a, b) in [(&original, &v2), (&v2, &original)] {
        let made = run(
            &mut s,
            140,
            json!({"command": "merge_codebooks", "a": a, "b": b, "name": "Version 3"}),
        );
        let both = CodebookId::parse(&made.created[0]).unwrap();
        assert_eq!(place(&s, &both), Some(topics.clone()));
    }
}

#[test]
fn the_codes_column_counts_in_its_own_codebook() {
    use annotation_station_core::setup::{CodesColumn, Setup};
    use std::collections::BTreeMap;
    let rows = [("u1", "Joy"), ("u2", "Joy")]
        .iter()
        .map(|(id, labels)| ((*id).to_owned(), vec![(*labels).to_owned()]));
    let mut project = common::project_with(&["labels"], rows);
    project.info.setup = Setup {
        codes: Some(CodesColumn {
            field: "labels".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: BTreeMap::new(),
            codebook: None,
        }),
        ..Setup::default_for(&["labels".into()])
    };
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

/// Units that a coder coded, and those that count as coded with another codebook.
fn counted(s: &Session) -> [usize; 2] {
    let me = &s.effective().coders[s.identity().unwrap()];
    [me.codes.len(), me.elsewhere.len()]
}

/// A coding whose codes are all deleted says nothing, whichever codebook one looks through.
#[test]
fn codes_that_are_deleted_count_nowhere() {
    let (mut s, [_, joy, fear, other]) = start();
    let original = CodebookId::original();
    let v2 = make(&mut s, 200, "Version 2", None);
    let through_v2 = |s: &mut Session| {
        s.set_viewing(Some(v2.clone())).unwrap();
        let seen = (
            counted(s),
            books(s).books.iter().map(|b| b.codings).sum::<usize>(),
        );
        s.set_viewing(None).unwrap();
        seen
    };
    assert_eq!(through_v2(&mut s), ([0, 2], 2));
    run(&mut s, 210, json!({"command": "delete_node", "id": joy}));
    assert_eq!(counted(&s), [1, 0]);
    assert_eq!(through_v2(&mut s), ([0, 1], 1));
    // One of the codes of u2 is still there.
    run(&mut s, 220, json!({"command": "delete_node", "id": fear}));
    assert_eq!(through_v2(&mut s), ([0, 1], 1));
    run(&mut s, 230, json!({"command": "delete_node", "id": other}));
    assert_eq!(through_v2(&mut s), ([0, 0], 0));
    let nothing = json!({"command": "set_nothing_applies", "units": ["u1"], "on": true});
    run(
        &mut s,
        240,
        json!({"command": "use_codebook", "codebook": v2}),
    );
    assert_eq!(
        run(&mut s, 250, nothing).affected,
        1,
        "nothing is in its way"
    );
    assert_eq!(counted(&s), [1, 0]);
    let first = json!({"command": "use_codebook", "codebook": original});
    run(&mut s, 260, first);
    run(&mut s, 270, json!({"command": "restore_node", "id": fear}));
    assert_eq!(counted(&s), [2, 0], "u2 has a code again");
}

/// Alex's codebook with a group that is deleted while a code is in it, as only two people can do.
/// Another code is merged into that one.
fn with_loose_ends() -> (Session, [NodeId; 4], NodeId) {
    let (mut alex, nodes) = start();
    let [affect, _, _, other] = &nodes;
    let mut f = Pool::default();
    f.sync(&mut alex, 130);
    let (mut bo, _) = coder("Bo", &f, 140);
    let merge =
        |from: &NodeId, into: &NodeId| json!({"command": "merge_node", "from": from, "into": into});
    run(
        &mut alex,
        150,
        json!({"command": "delete_node", "id": affect}),
    );
    let late = create(&mut bo, 151, "code", "Late", Some(affect));
    run(&mut bo, 152, merge(other, &late));
    f.sync(&mut bo, 160);
    f.sync(&mut alex, 170);
    (alex, nodes, late)
}

#[test]
fn a_copy_that_nobody_changed_is_not_different() {
    let (mut s, _, late) = with_loose_ends();
    let original = CodebookId::original();
    let copy = make(&mut s, 200, "Copy", Some(&original));
    let changes = |s: &Session, old: &CodebookId, new: &CodebookId| {
        let q = json!({"query": "compare_codebooks", "old": old, "new": new});
        match query(s, q) {
            QueryResult::CompareCodebooks(c) => c.changes,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(changes(&s, &original, &copy), []);
    assert_eq!(changes(&s, &copy, &original), []);
    let merged = preview(&s, &original, &copy, json!([]));
    assert_eq!(merged.conflicts, []);
    assert_eq!((merged.changed_a, merged.changed_b), (0, 0));
    let shown = |s: &mut Session, book: &CodebookId| {
        s.set_viewing(Some(book.clone())).unwrap();
        s.effective().displayed()
    };
    let before = shown(&mut s, &original);
    assert!(before.contains(&late));
    assert_eq!(shown(&mut s, &copy), before);
    s.set_viewing(None).unwrap();
    let merge = json!({"command": "merge_codebooks", "a": original, "b": copy, "name": "Both"});
    let mut merge = merge;
    merge["choices"] = json!([]);
    let both = CodebookId::parse(&run(&mut s, 210, merge).created[0]).unwrap();
    assert_eq!(shown(&mut s, &both), before);
}

/// The nodes that a copy puts elsewhere keep their place among the others there.
#[test]
fn a_copy_shows_everything_in_the_same_order() {
    let (mut alex, _) = coder("Alex", &Pool::default(), 100);
    let group = create(&mut alex, 110, "group", "Gone", None);
    let mut f = Pool::default();
    f.sync(&mut alex, 111);
    let (mut bo, _) = coder("Bo", &f, 112);
    run(
        &mut alex,
        113,
        json!({"command": "delete_node", "id": group}),
    );
    create(&mut bo, 114, "code", "First", Some(&group));
    f.sync(&mut bo, 115);
    f.sync(&mut alex, 116);
    // Nobody said in which order these are: by when they were put there.
    create(&mut alex, 117, "code", "Second", None);
    create(&mut alex, 118, "code", "Third", None);
    let names = |s: &Session| -> Vec<String> {
        let eff = s.effective();
        let all = eff.displayed();
        all.iter()
            .map(|id| eff.node(id).unwrap().name.clone())
            .collect()
    };
    assert_eq!(names(&alex), ["First", "Second", "Third"]);
    let copy = make(&mut alex, 200, "Copy", Some(&CodebookId::original()));
    alex.set_viewing(Some(copy)).unwrap();
    assert_eq!(names(&alex), ["First", "Second", "Third"]);
}

/// A merge that did not count, as two people merged two codes into each other, does not come to
/// count in a copy.
#[test]
fn a_copy_has_no_merge_that_does_not_count() {
    let (mut alex, [_, joy, fear, _]) = start();
    let mut f = Pool::default();
    f.sync(&mut alex, 130);
    let (mut bo, _) = coder("Bo", &f, 140);
    let merge =
        |from: &NodeId, into: &NodeId| json!({"command": "merge_node", "from": from, "into": into});
    run(&mut alex, 150, merge(&joy, &fear));
    run(&mut bo, 151, merge(&fear, &joy));
    f.sync(&mut bo, 160);
    f.sync(&mut alex, 170);
    let live = |s: &Session| [&joy, &fear].map(|id| s.effective().is_live(id));
    assert_eq!(live(&alex), [false, true]);
    let copy = make(&mut alex, 200, "Copy", Some(&CodebookId::original()));
    alex.set_viewing(Some(copy)).unwrap();
    assert_eq!(live(&alex), [false, true]);
    assert_eq!(alex.effective().flags, []);
    run(
        &mut alex,
        210,
        json!({"command": "unmerge_node", "id": joy}),
    );
    assert_eq!(live(&alex), [true, true]);
}

/// A code that is only used in a codebook, and defined in none of its files, is none of it.
#[test]
fn codes_do_not_move_to_where_they_are_unknown() {
    let (mut s, [_, joy, ..]) = start();
    let v2 = make(&mut s, 200, "Version 2", None);
    let (mut bo, bo_id) = coder("Bo", &Pool::default(), 210);
    apply_unknown(&mut bo, &bo_id, &v2, &joy);
    let mut f = Pool::default();
    f.sync(&mut bo, 220);
    f.sync(&mut s, 230);
    run(
        &mut s,
        240,
        json!({"command": "use_codebook", "codebook": v2}),
    );
    assert_eq!(counted(&s), [0, 2], "both stay with the first codebook");
}

/// Writes into a coder's file that they coded u3 with a codebook that they do not have.
fn apply_unknown(s: &mut Session, who: &CoderId, book: &CodebookId, code: &NodeId) {
    let NodeId::Code(code) = code else { panic!() };
    let mut doc = s.own_document().unwrap().clone();
    let regs = doc.units.entry(unit("u3")).or_default();
    regs.codebook = Some(Reg::new(215, book.clone()));
    regs.codes = Some(Reg::new(215, Some(CodeSet([code.clone()].into()))));
    Pool([(who.clone(), doc)].into()).load(s, 216);
}

/// The codebooks there are, by id and what they are called.
fn listed(s: &Session) -> Vec<(String, String)> {
    let all = s.effective().books.values();
    all.map(|b| (b.id.to_string(), b.name.clone())).collect()
}

#[test]
fn a_codebook_nobody_knows_is_only_there_if_somebody_refers_to_it() {
    use annotation_station_core::format::coder::CodebookRegs;
    use annotation_station_core::setup::{CodesColumn, Setup};
    let of = |book: &str| Setup {
        codes: Some(CodesColumn {
            field: "text".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: Default::default(),
            codebook: Some(CodebookId::parse(book).unwrap()),
        }),
        ..Setup::default_for(&["text".into()])
    };
    let first = ("b_0000000000".to_owned(), "Codebook".to_owned());
    let unknown = |id: &str| (id.to_owned(), "(unknown codebook)".to_owned());
    let with = |own: Option<&str>, docs: &[(u64, &str)]| {
        let mut project = common::project();
        if let Some(book) = own {
            project.info.setup = of(book);
        }
        for (t, book) in docs {
            let (s, id) = coder(&format!("C{t}"), &Pool::default(), *t);
            let mut doc = s.own_document().unwrap().clone();
            doc.setup = Some(Reg::new(*t, of(book)));
            project.coders.insert(id, doc);
        }
        listed(&Session::new(project, 1))
    };
    // That of the project itself, as long as nobody changed it.
    let own = Some("b_0000000001");
    assert_eq!(with(own, &[]), [first.clone(), unknown("b_0000000001")]);
    assert_eq!(
        with(own, &[(5, "b_0000000002"), (6, "b_0000000003")]),
        [first.clone(), unknown("b_0000000003")]
    );

    // One without a single register is as unknown as one that is not in the file at all.
    let (s, id) = coder("Alex", &Pool::default(), 100);
    let mut doc = s.own_document().unwrap().clone();
    let empty = CodebookId::parse("b_0000000004").unwrap();
    doc.codebooks.insert(empty.clone(), CodebookRegs::default());
    let mut project = common::project();
    project.coders.insert(id.clone(), doc.clone());
    assert_eq!(
        listed(&Session::new(project.clone(), 1)),
        std::slice::from_ref(&first)
    );
    doc.uses = Some(Reg::new(110, empty));
    project.coders.insert(id, doc);
    assert_eq!(
        listed(&Session::new(project, 1)),
        [first, unknown("b_0000000004")]
    );
}

/// In the older codebook two codes of the unit were one by then.
#[test]
fn a_code_that_two_were_merged_into_is_listed_once() {
    let (mut s, [_, joy, fear, other]) = start();
    apply(&mut s, 130, "u2", &[&joy]);
    let merge = json!({"command": "merge_node", "from": joy, "into": fear});
    run(&mut s, 140, merge);
    let v2 = make(&mut s, 200, "Version 2", Some(&CodebookId::original()));
    s.set_viewing(Some(v2.clone())).unwrap();
    run(&mut s, 210, json!({"command": "delete_node", "id": other}));
    s.set_viewing(None).unwrap();
    run(
        &mut s,
        220,
        json!({"command": "use_codebook", "codebook": v2}),
    );
    let outdated = common::ask(&s, json!({"query": "outdated", "unit": "u2"}));
    let names: Vec<_> = (outdated["codes"].as_array().unwrap().iter())
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Fear", "Other"]);
}

#[test]
fn choices_for_a_merge_are_checked() {
    let (mut alex, mut bo, mut f, [_, joy, fear, _], a, b) = two_copies();
    let name = |s: &mut Session, now: u64, name: &str| {
        run(
            s,
            now,
            json!({"command": "edit_node", "id": joy, "name": name}),
        );
    };
    name(&mut alex, 200, "Delight");
    name(&mut bo, 201, "Gladness");
    f.sync(&mut bo, 210);
    f.sync(&mut alex, 220);
    let take =
        |node: &NodeId, part: &str, take: &str| json!({"node": node, "part": part, "take": take});
    let right = take(&joy, "name", "a");
    assert_eq!(preview(&alex, &a, &b, json!([right])).conflicts, []);
    let wrong = |a: &CodebookId, b: &CodebookId, choices: Value| {
        let q = json!({"query": "merge_codebooks", "a": a, "b": b, "choices": choices});
        let refused = alex.query(&serde_json::from_value(q).unwrap()).unwrap_err();
        let mut s = alex.clone();
        let command = json!({"command": "merge_codebooks", "a": a, "b": b, "name": "Both", "choices": choices});
        rejected(&mut s, command);
        refused.message
    };
    let twice = json!([right, take(&joy, "name", "b")]);
    assert!(wrong(&a, &b, twice).contains("twice"));
    for nothing in [take(&fear, "name", "a"), take(&joy, "color", "b")] {
        let choices = json!([right, nothing]);
        assert!(wrong(&a, &b, choices).contains("nothing to choose"));
    }
    assert!(wrong(&a, &a, json!([])).contains("with itself"));
    run(
        &mut alex,
        230,
        json!({"command": "delete_codebook", "codebook": b}),
    );
    let q = json!({"query": "merge_codebooks", "a": a, "b": b, "choices": []});
    let e = alex.query(&serde_json::from_value(q).unwrap()).unwrap_err();
    assert!(e.message.contains("is deleted"), "{e}");
}

/// A copy says anew where a node shows whose group is deleted. That is no change of it, so nobody
/// has to choose if the group is restored later, on one side only.
#[test]
fn where_a_copy_puts_a_node_is_not_a_change() {
    let (mut s, [affect, ..], late) = with_loose_ends();
    let original = CodebookId::original();
    let copy = make(&mut s, 200, "Copy", Some(&original));
    run(
        &mut s,
        201,
        json!({"command": "restore_node", "id": affect}),
    );
    let within = |s: &Session, book: &CodebookId| s.effective_of(book).nodes[&late].parent.clone();
    assert_eq!(within(&s, &original).as_ref(), affect.as_group());
    assert_eq!(within(&s, &copy), None);
    for (a, b) in [(&original, &copy), (&copy, &original)] {
        let about_late = |p: &MergePreview| {
            let json = serde_json::to_string(&p.conflicts).unwrap();
            json.contains(late.as_str())
        };
        assert!(!about_late(&preview(&s, a, b, json!([]))));
    }
}
