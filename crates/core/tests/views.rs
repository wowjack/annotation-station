//! Views through a session: every filter, pages and neighbors, and the workspace
//! queries (SPEC §4–§6; `crates/core/ARCHITECTURE.md` §7, §10).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;

use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::project::{self, ProjectView};
use annotation_station_core::ids::{CoderId, NodeId, ViewId};
use annotation_station_core::model::PALETTE;
use annotation_station_core::query::{CompareInfo, Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::view::ViewDef;
use common::{Folder, coder, command, create, entropy, run};
use serde_json::{Value, json};

fn view(filters: Value) -> ViewDef {
    serde_json::from_value(json!({"name": "V", "filters": filters, "group_by": null, "order": {"kind": "source"},
        "layout": "list", "page_size": 10, "fields": [{"field": "text", "renderer": "text", "options": {}}]}))
    .unwrap()
}

fn ids(s: &Session, filters: Value) -> Vec<String> {
    match s
        .query(&Query::Select {
            view: view(filters),
            search: None,
            narrow: Default::default(),
        })
        .unwrap()
    {
        QueryResult::Select(r) => r.units.iter().map(ToString::to_string).collect(),
        other => panic!("{other:?}"),
    }
}

/// Alex codes u1 with Joy and u2 with Joy+Fear and flags u3; Bo codes u2 with Joy only and
/// flags u4; the consensus of u1 is Joy.
fn two_coders() -> (Session, NodeId, NodeId, String, String) {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    let joy = create(&mut alex, 110, "code", "Joy", None);
    let fear = create(&mut alex, 111, "code", "Fear", None);
    run(
        &mut alex,
        112,
        json!({"command": "set_codes", "units": ["u1", "u2"], "add": [joy]}),
    );
    run(
        &mut alex,
        113,
        json!({"command": "set_codes", "units": ["u2"], "add": [fear]}),
    );
    run(
        &mut alex,
        114,
        json!({"command": "set_discuss", "unit": "u3", "on": true}),
    );
    run(
        &mut alex,
        115,
        json!({"command": "set_consensus", "units": ["u1"], "codes": [joy]}),
    );
    f.sync(&mut alex, 120);
    let (mut bo, b) = coder("Bo", &f, 130);
    run(
        &mut bo,
        140,
        json!({"command": "set_codes", "units": ["u2"], "add": [joy]}),
    );
    run(
        &mut bo,
        141,
        json!({"command": "set_discuss", "unit": "u4", "on": true}),
    );
    f.sync(&mut bo, 150);
    f.sync(&mut alex, 160);
    (alex, joy, fear, a.to_string(), b.to_string())
}

#[test]
fn every_filter() {
    let (alex, joy, fear, a, b) = two_coders();
    assert_eq!(ids(&alex, json!([])), ["u1", "u2", "u3", "u4"]);
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "field_is", "field": "text", "values": ["text of u3", "x"]}])
        ),
        ["u3"]
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "text", "query": "OF U4"}])),
        ["u4"]
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "coded", "by": "me", "coded": true}])),
        ["u1", "u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "coded", "by": "me", "coded": false}])
        ),
        ["u3", "u4"]
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "coded", "by": b, "coded": true}])),
        ["u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": fear, "by": "me"}])
        ),
        ["u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": joy, "by": "anyone"}])
        ),
        ["u1", "u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": joy, "by": "consensus"}])
        ),
        ["u1"]
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "discuss", "by": "anyone"}])),
        ["u3", "u4"]
    );
    assert_eq!(ids(&alex, json!([{"kind": "discuss", "by": a}])), ["u3"]);
    assert_eq!(
        ids(&alex, json!([{"kind": "disagreement"}])),
        ["u2"],
        "Alex {{Joy, Fear}} vs Bo {{Joy}}"
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "no_consensus"}])),
        ["u2", "u3", "u4"]
    );
    // Filters combine with "and"; an unknown coder or code matches nothing.
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "coded", "by": "me", "coded": true}, {"kind": "no_consensus"}])
        ),
        ["u2"]
    );
    assert!(
        ids(
            &alex,
            json!([{"kind": "coded", "by": "zed-0000", "coded": true}])
        )
        .is_empty()
    );
    assert!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": "c_0000000000", "by": "anyone"}])
        )
        .is_empty()
    );
    // Without an identity, "me" matches nothing.
    let mut nobody = common::open();
    nobody.put_file("x.json", &alex.own_file_bytes(), 200);
    assert!(
        ids(
            &nobody,
            json!([{"kind": "coded", "by": "me", "coded": true}])
        )
        .is_empty()
    );
}

#[test]
fn merged_codes_stand_for_their_target_and_deleted_ones_match_nothing() {
    let (mut alex, joy, fear, ..) = two_coders();
    run(
        &mut alex,
        300,
        json!({"command": "merge_code", "from": fear, "into": joy}),
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": fear, "by": "me"}])
        ),
        ["u1", "u2"]
    );
    run(
        &mut alex,
        301,
        json!({"command": "unmerge_code", "id": fear}),
    );
    run(
        &mut alex,
        302,
        json!({"command": "delete_node", "id": fear}),
    );
    assert!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": fear, "by": "anyone"}])
        )
        .is_empty()
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "disagreement"}])),
        Vec::<String>::new(),
        "u2 now agrees"
    );
}

#[test]
fn pages_neighbors_and_locate() {
    let (alex, ..) = two_coders();
    let mut focus = view(json!([]));
    focus.layout = annotation_station_core::view::Layout::Focus;
    let QueryResult::Page(p) = alex
        .query(&Query::Page {
            view: focus.clone(),
            search: None,
            narrow: Default::default(),
            page: 2,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!((p.total, p.pages, p.page_size, p.units.len()), (4, 4, 1, 1));
    let u = &p.units[0];
    assert_eq!((u.id.as_str(), u.position), ("u3", 2));
    assert_eq!(
        u.prev.as_ref().unwrap().id.as_str(),
        "u2",
        "neighbors ignore page breaks"
    );
    assert_eq!(u.next.as_ref().unwrap().fields["text"], "text of u4");
    assert_eq!(u.discuss.len(), 1);

    let QueryResult::Page(p) = alex
        .query(&Query::Page {
            view: view(json!([])),
            search: Some("u2".into()),
            narrow: Default::default(),
            page: 0,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(p.total, 1);
    let u2 = &p.units[0];
    assert_eq!(u2.codes.len(), 2, "both coders' codes");
    assert!(u2.prev.is_none() && u2.next.is_none());

    let unit = annotation_station_core::ids::UnitId::parse("u4").unwrap();
    let QueryResult::Locate(l) = alex
        .query(&Query::Locate {
            view: focus,
            search: None,
            narrow: Default::default(),
            unit: unit.clone(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!((l.page, l.position, l.total), (Some(3), Some(3), 4));
    let QueryResult::Locate(l) = alex
        .query(&Query::Locate {
            view: view(json!([])),
            search: Some("u1".into()),
            narrow: Default::default(),
            unit,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(l.page, None);

    let mut bad = view(json!([]));
    bad.group_by = Some(annotation_station_core::view::Grouping::One("nope".into()));
    assert!(
        alex.query(&Query::Page {
            view: bad,
            search: None,
            narrow: Default::default(),
            page: 0
        })
        .is_err()
    );
}

#[test]
fn selection_and_impact() {
    let (mut alex, joy, fear, ..) = two_coders();
    let units = ["u1", "u2", "u3", "nope"]
        .iter()
        .filter_map(|u| annotation_station_core::ids::UnitId::parse(u).ok())
        .collect();
    let QueryResult::Selection(s) = alex.query(&Query::Selection { units }).unwrap() else {
        panic!()
    };
    assert_eq!(s.units, 3);
    assert_eq!(s.codes[joy.as_code().unwrap()], 2);
    assert_eq!(s.codes[fear.as_code().unwrap()], 1);

    let g = create(&mut alex, 400, "group", "Feelings", None);
    run(
        &mut alex,
        401,
        json!({"command": "move_node", "id": joy, "parent": g}),
    );
    let other = create(&mut alex, 402, "code", "Glee", None);
    run(
        &mut alex,
        403,
        json!({"command": "merge_code", "from": other, "into": joy}),
    );
    let QueryResult::Impact(i) = alex.query(&Query::Impact { id: g.clone() }).unwrap() else {
        panic!()
    };
    // Joy and Glee (merged into it); Joy is on u1, u2 for Alex and u2 for Bo; one consensus.
    assert_eq!((i.codes, i.codings, i.consensus), (2, 3, 1));
    assert!(
        alex.query(&Query::Impact { id: other }).is_err(),
        "merged away: not live"
    );
}

#[test]
fn new_top_level_nodes_get_the_next_unused_palette_color() {
    let (mut s, _) = coder("Alex", &Folder::default(), 100);
    let first = create(&mut s, 110, "group", "A", None);
    let second = create(&mut s, 111, "code", "B", None);
    let inner = create(&mut s, 112, "code", "C", Some(&first));
    let color = |s: &Session, id: &NodeId| {
        s.effective()
            .node(id)
            .unwrap()
            .own_color
            .as_ref()
            .map(|c| c.as_str().to_owned())
    };
    assert_eq!(color(&s, &first).as_deref(), Some(PALETTE[0]));
    assert_eq!(color(&s, &second).as_deref(), Some(PALETTE[1]));
    assert_eq!(color(&s, &inner), None, "nested nodes inherit");
    run(
        &mut s,
        113,
        json!({"command": "edit_node", "id": first, "color": PALETTE[2]}),
    );
    let third = create(&mut s, 114, "code", "D", None);
    assert_eq!(
        color(&s, &third).as_deref(),
        Some(PALETTE[0]),
        "the first free one"
    );
}

#[test]
fn the_default_view_shows_every_field() {
    let s = common::open();
    let QueryResult::Views(v) = s.query(&Query::Views {}).unwrap() else {
        panic!()
    };
    assert!(v.views.is_empty());
    assert_eq!(v.default_view.name, "All units");
    assert_eq!(v.default_view.fields.len(), 1);
    v.default_view.validate(s.dataset().fields()).unwrap();
}

/// The names of the views in the order the app lists them, and who saved each.
fn listed_views(s: &Session) -> Vec<(String, Option<String>)> {
    let QueryResult::Views(v) = s.query(&Query::Views {}).unwrap() else {
        panic!()
    };
    v.views
        .into_iter()
        .map(|v| (v.def.name, v.by.map(|c| c.to_string())))
        .collect()
}

#[test]
fn a_projects_own_views_come_first_and_coders_can_change_them() {
    let (project, units) = common::project_files();
    let mut project = project::parse(&project).unwrap();
    let named = |name: &str| ViewDef {
        name: name.into(),
        ..view(json!([]))
    };
    project.views = [("v_0000000002", "Walk"), ("v_0000000001", "Overview")]
        .map(|(id, name)| ProjectView {
            id: ViewId::parse(id).unwrap(),
            view: named(name),
        })
        .to_vec();
    let bytes = project::write(&project);
    let open = |folder: &Folder| {
        let mut s = Session::open(&bytes, &units).unwrap();
        folder.load(&mut s, 100);
        s
    };
    let own = |name: &str| (name.to_owned(), None);

    // Before anybody has joined, in the order of the file.
    let mut folder = Folder::default();
    let mut alex = open(&folder);
    assert_eq!(listed_views(&alex), [own("Walk"), own("Overview")]);

    // A view made in the app comes after them; a changed one keeps its place. Neither
    // touches `project.json`, and the change counts however old its stamp is.
    let new = Identity::New {
        name: "Alex".into(),
    };
    let a = alex.set_identity(new, 1, entropy(1)).unwrap().to_string();
    run(
        &mut alex,
        2,
        json!({"command": "put_view", "def": named("A")}),
    );
    run(
        &mut alex,
        3,
        json!({"command": "put_view", "id": "v_0000000002", "def": named("Walk 2")}),
    );
    folder.sync(&mut alex, 4);
    let by_alex = |name: &str| (name.to_owned(), Some(a.clone()));
    let expected = [by_alex("Walk 2"), own("Overview"), by_alex("A")];
    assert_eq!(listed_views(&alex), expected);
    assert_eq!(listed_views(&open(&folder)), expected);
    assert_eq!(alex.project_files()[0].bytes, bytes);

    // Deleting one hides it for everybody; without Alex's file, the project's are back.
    run(
        &mut alex,
        5,
        json!({"command": "delete_view", "id": "v_0000000001"}),
    );
    folder.sync(&mut alex, 6);
    assert_eq!(
        listed_views(&open(&folder)),
        [by_alex("Walk 2"), by_alex("A")]
    );
    assert_eq!(
        listed_views(&open(&Folder::default())),
        [own("Walk"), own("Overview")]
    );
}

#[test]
fn a_project_whose_views_do_not_fit_its_data_is_refused() {
    let (project, units) = common::project_files();
    let mut project = project::parse(&project).unwrap();
    let mut def = view(json!([]));
    def.fields[0].field = "nope".into();
    project.views = vec![ProjectView {
        id: ViewId::parse("v_0000000001").unwrap(),
        view: def,
    }];
    let err = Session::open(&project::write(&project), &units).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidFile);
    assert_eq!(err.detail["file"], "project.json");
    assert!(
        err.message.contains("v_0000000001") && err.message.contains("nope"),
        "{}",
        err.message
    );
}

/// Three coders. u1: Alex and Bo agree on Joy. u2: they differ. u3: all three agree on
/// Joy+Fear, but the consensus is Fear. u4: only Alex coded it.
fn three_coders() -> (Session, [String; 3], String, String) {
    let mut f = Folder::default();
    let (mut alex, a) = coder("Alex", &f, 100);
    let joy = create(&mut alex, 110, "code", "Joy", None).to_string();
    let fear = create(&mut alex, 111, "code", "Fear", None).to_string();
    let code = |s: &mut Session, now: u64, units: Value, add: Value| {
        run(
            s,
            now,
            json!({"command": "set_codes", "units": units, "add": add}),
        );
    };
    code(
        &mut alex,
        112,
        json!(["u1", "u2", "u3", "u4"]),
        json!([joy]),
    );
    code(&mut alex, 113, json!(["u3"]), json!([fear]));
    run(
        &mut alex,
        114,
        json!({"command": "set_consensus", "units": ["u3"], "codes": [fear]}),
    );
    f.sync(&mut alex, 120);
    let (mut bo, b) = coder("Bo", &f, 130);
    code(&mut bo, 131, json!(["u1", "u3"]), json!([joy]));
    code(&mut bo, 132, json!(["u2", "u3"]), json!([fear]));
    f.sync(&mut bo, 140);
    let (mut cy, c) = coder("Cy", &f, 150);
    code(&mut cy, 151, json!(["u3"]), json!([joy, fear]));
    f.sync(&mut cy, 160);
    f.sync(&mut alex, 170);
    let ids = [a, b, c].map(|c| c.to_string());
    (alex, ids, joy, fear)
}

fn compare(s: &Session, scope: Value, show: &str, page: usize) -> CompareInfo {
    let query = json!({"query": "compare", "view": view(json!([{"kind": "no_consensus"}])),
        "scope": scope, "show": show, "page": page});
    match s.query(&serde_json::from_value(query).unwrap()).unwrap() {
        QueryResult::Compare(c) => c,
        other => panic!("{other:?}"),
    }
}

fn listed(c: &CompareInfo) -> Vec<(&str, bool)> {
    c.units
        .iter()
        .map(|u| (u.unit.id.as_str(), u.disagreement))
        .collect()
}

#[test]
fn compare_lists_the_scope_and_marks_disagreements() {
    let (s, [a, b, c], joy, fear) = three_coders();
    let all = compare(&s, json!({"kind": "all"}), "all", 0);
    assert_eq!(
        listed(&all),
        [("u1", false), ("u2", true), ("u3", false), ("u4", false)],
        "the filters of `view` do not narrow the scope"
    );
    assert_eq!((all.in_scope, all.total, all.pages), (4, 4, 1));
    let u3 = &all.units[2].unit;
    assert_eq!(u3.codes.len(), 3);
    for coder in [&a, &b, &c] {
        let codes: Vec<String> = u3.codes[&CoderId::parse(coder).unwrap()]
            .iter()
            .map(ToString::to_string)
            .collect();
        let mut expected = [joy.clone(), fear.clone()];
        expected.sort();
        assert_eq!(codes, expected);
    }
    let consensus = u3.consensus.as_ref().unwrap();
    assert_eq!(
        (consensus.by.to_string(), consensus.t),
        (a.clone(), 114),
        "who set it and when"
    );
    assert_eq!(consensus.codes[0].to_string(), fear);

    let some = compare(&s, json!({"kind": "all"}), "disagreements", 0);
    assert_eq!(listed(&some), [("u2", true)]);
    assert_eq!((some.in_scope, some.total), (4, 1));
    let open = compare(&s, json!({"kind": "all"}), "unresolved", 0);
    assert_eq!(listed(&open), [("u1", false), ("u2", true), ("u4", false)]);
    assert_eq!(
        (open.unanimous, open.unanimous_replacing),
        (2, 1),
        "counted over the scope, whatever is listed"
    );
}

#[test]
fn compare_scopes_neighbors_and_pages() {
    let (s, _, _, fear) = three_coders();
    let units = compare(
        &s,
        json!({"kind": "units", "ids": ["u4", "u2", "u4"]}),
        "all",
        0,
    );
    assert_eq!(listed(&units), [("u2", true), ("u4", false)]);
    assert_eq!(
        units.units[0].unit.prev.as_ref().unwrap().id.as_str(),
        "u1",
        "a selected unit keeps its neighbors outside the selection"
    );
    let filtered = view(json!([{"kind": "has_code", "code": fear, "by": "anyone"}]));
    let by_view = compare(&s, json!({"kind": "view", "view": filtered}), "all", 0);
    assert_eq!(listed(&by_view), [("u2", true), ("u3", false)]);
    assert!(by_view.units[0].unit.prev.is_none(), "as the view shows it");
    let searched = compare(
        &s,
        json!({"kind": "view", "view": filtered, "search": "u3"}),
        "all",
        0,
    );
    assert_eq!(listed(&searched), [("u3", false)]);
    assert_eq!(
        compare(&s, json!({"kind": "all"}), "all", 7).page,
        0,
        "a page past the end gives the last one"
    );
    let empty = compare(&s, json!({"kind": "units", "ids": []}), "all", 3);
    assert_eq!((empty.page, empty.pages, empty.total), (0, 0, 0));
    let unknown = json!({"query": "compare", "view": view(json!([])),
        "scope": {"kind": "units", "ids": ["u9"]}, "show": "all", "page": 0});
    assert_eq!(
        s.query(&serde_json::from_value(unknown).unwrap())
            .unwrap_err()
            .code,
        ErrorCode::UnknownUnit
    );
}

/// Consensus by unit, as sorted code ids.
fn agreed(s: &Session) -> BTreeMap<String, Vec<String>> {
    s.effective()
        .consensus
        .iter()
        .map(|(u, c)| {
            (
                u.to_string(),
                c.codes.iter().map(ToString::to_string).collect(),
            )
        })
        .collect()
}

#[test]
fn accept_unanimous_sets_exactly_the_units_meeting_its_rule() {
    let (mut s, _, joy, fear) = three_coders();
    let coders = s.effective().coders.clone();
    let sorted = |codes: &[&String]| {
        let mut v: Vec<String> = codes.iter().map(|c| (*c).clone()).collect();
        v.sort();
        v
    };
    // Outside the scope nothing is set.
    let done = run(
        &mut s,
        200,
        json!({"command": "accept_unanimous", "scope": {"kind": "units", "ids": ["u2", "u4"]}}),
    );
    assert_eq!(done.affected, 0);
    let revision = s.revision();
    let done = run(
        &mut s,
        201,
        json!({"command": "accept_unanimous", "scope": {"kind": "view",
            "view": view(json!([{"kind": "no_consensus"}]))}}),
    );
    assert_eq!(done.affected, 1);
    assert!(done.revision > revision);
    assert_eq!(
        agreed(&s),
        BTreeMap::from([
            ("u1".to_owned(), vec![joy.clone()]),
            ("u3".to_owned(), vec![fear.clone()]),
        ])
    );
    let done = run(
        &mut s,
        202,
        json!({"command": "accept_unanimous", "scope": {"kind": "all"}}),
    );
    assert_eq!(done.affected, 1, "u1 already has it");
    assert_eq!(
        agreed(&s),
        BTreeMap::from([
            ("u1".to_owned(), vec![joy.clone()]),
            ("u3".to_owned(), sorted(&[&joy, &fear])),
        ])
    );
    let again = run(
        &mut s,
        203,
        json!({"command": "accept_unanimous", "scope": {"kind": "all"}}),
    );
    assert_eq!((again.affected, again.revision), (0, done.revision));
    assert_eq!(s.effective().coders, coders, "nobody's coding changed");
}

#[test]
fn accept_coder_copies_one_coding() {
    let (mut s, [_, b, _], joy, fear) = three_coders();
    let coders = s.effective().coders.clone();
    let done = run(
        &mut s,
        200,
        json!({"command": "accept_coder", "units": ["u1", "u2", "u4", "u2"], "coder": b}),
    );
    assert_eq!(done.affected, 2, "Bo did not code u4");
    assert_eq!(
        agreed(&s),
        BTreeMap::from([
            ("u1".to_owned(), vec![joy]),
            ("u2".to_owned(), vec![fear.clone()]),
            ("u3".to_owned(), vec![fear]),
        ])
    );
    assert_eq!(s.effective().coders, coders, "nobody's coding changed");
    for (request, code) in [
        (
            json!({"command": "accept_coder", "units": ["u9"], "coder": b}),
            ErrorCode::UnknownUnit,
        ),
        (
            json!({"command": "accept_coder", "units": ["u1"], "coder": "nobody-0000"}),
            ErrorCode::InvalidRequest,
        ),
    ] {
        let e = s.execute(command(request), 201, entropy(201)).unwrap_err();
        assert_eq!(e.code, code);
    }
}

#[test]
fn the_later_consensus_wins_as_a_whole() {
    let mut f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let joy = create(&mut alex, 110, "code", "Joy", None).to_string();
    let fear = create(&mut alex, 111, "code", "Fear", None).to_string();
    f.sync(&mut alex, 120);
    let (mut bo, b) = coder("Bo", &f, 130);
    let set = |s: &mut Session, now: u64, code: &String| {
        run(
            s,
            now,
            json!({"command": "set_consensus", "units": ["u1"], "codes": [code]}),
        )
    };
    set(&mut alex, 200, &joy);
    set(&mut bo, 201, &fear);
    f.sync(&mut alex, 210);
    f.sync(&mut bo, 211);
    f.sync(&mut alex, 212);
    for s in [&alex, &bo] {
        assert_eq!(
            agreed(s),
            BTreeMap::from([("u1".to_owned(), vec![fear.clone()])])
        );
        assert_eq!(s.effective().consensus.values().next().unwrap().by, b);
    }
    // Setting what is already agreed writes nothing, so the author stays.
    assert_eq!(set(&mut alex, 220, &fear).affected, 0);
}

/// Two people's attempts at two tasks, the rows out of order.
fn attempts() -> Session {
    let rows = [
        ("a", "P10", "1", "0"),
        ("b", "P2", "1", "10"),
        ("c", "P2", "2", "0"),
        ("d", "P2", "1", "9"),
        ("e", "P10", "1", "1"),
    ];
    let rows = rows.iter().map(|(id, p, t, n)| {
        (
            (*id).to_owned(),
            [p, t, n].map(|v| (*v).to_owned()).to_vec(),
        )
    });
    let (project, units) = common::project_files_with(&["person", "task", "try"], rows);
    Session::open(&project, &units).unwrap()
}

fn ask(s: &Session, query: Value) -> Value {
    let query: Query = serde_json::from_value(query).unwrap();
    serde_json::to_value(s.query(&query).unwrap()).unwrap()
}

#[test]
fn walking_group_by_group() {
    let s = attempts();
    let view = json!({"name": "Attempts", "filters": [], "group_by": ["task", "person"],
        "order": {"kind": "sorted", "keys": [{"field": "try", "descending": false}]},
        "layout": "list", "page_size": 10,
        "fields": [{"field": "try", "renderer": "text", "options": {}}]});
    // Each unit with the one before it in its group.
    let walk = |narrow: Value| -> Vec<(String, Option<String>)> {
        let page = ask(
            &s,
            json!({"query": "page", "view": view, "narrow": narrow, "page": 0}),
        );
        page["units"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| {
                let id = |v: &Value| v["id"].as_str().map(String::from);
                (id(u).unwrap(), id(&u["prev"]))
            })
            .collect()
    };
    let expect = |units: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> {
        units
            .iter()
            .map(|(u, p)| ((*u).into(), p.map(String::from)))
            .collect()
    };
    // Nothing carries over from one person, or from one task, to the next.
    assert_eq!(
        walk(json!({})),
        expect(&[
            ("d", None),
            ("b", Some("d")),
            ("a", None),
            ("e", Some("a")),
            ("c", None)
        ])
    );
    // Everyone on a task; a person's tasks; one person on one task.
    assert_eq!(
        walk(json!({"task": "1"})),
        expect(&[("d", None), ("b", Some("d")), ("a", None), ("e", Some("a"))])
    );
    assert_eq!(
        walk(json!({"person": "P2"})),
        expect(&[("d", None), ("b", Some("d")), ("c", None)])
    );
    assert_eq!(
        walk(json!({"person": "P10", "task": "1"})),
        expect(&[("a", None), ("e", Some("a"))])
    );

    // What there is to choose: the field's own choice does not count, the others do.
    let values = |field: &str, narrow: Value, search: &str| {
        let answer = ask(
            &s,
            json!({"query": "values", "view": view, "field": field, "narrow": narrow,
                "search": search}),
        );
        answer["values"].clone()
    };
    assert_eq!(
        values("person", json!({"person": "P10"}), ""),
        json!([{"value": "P2", "units": 3}, {"value": "P10", "units": 2}])
    );
    assert_eq!(
        values("person", json!({"task": "2", "person": "P2"}), ""),
        json!([{"value": "P2", "units": 1}])
    );
    assert_eq!(
        values("task", json!({}), "p10"),
        json!([{"value": "1", "units": 2}])
    );

    // The same units for "select all", and the unit's place in both walks.
    let narrow = json!({"person": "P10"});
    assert_eq!(
        ask(
            &s,
            json!({"query": "select", "view": view, "narrow": narrow})
        )["units"],
        json!(["a", "e"])
    );
    for (narrow, position) in [(json!({}), 3), (narrow, 1)] {
        let found = ask(
            &s,
            json!({"query": "locate", "view": view, "narrow": narrow, "unit": "e"}),
        );
        assert_eq!(found["position"], position);
    }
    let unknown: Query =
        serde_json::from_value(json!({"query": "select", "view": view, "narrow": {"nope": "x"}}))
            .unwrap();
    assert!(s.query(&unknown).is_err());
}
