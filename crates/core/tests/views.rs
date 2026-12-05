//! Views through a session: every filter, pages and neighbors, and the workspace
//! queries (SPEC §4–§6; `crates/core/ARCHITECTURE.md` §7, §10).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::ids::NodeId;
use annotation_station_core::model::PALETTE;
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::Session;
use annotation_station_core::view::ViewDef;
use common::{Folder, coder, create, run};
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
            unit,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(l.page, None);

    let mut bad = view(json!([]));
    bad.group_by = Some("nope".into());
    assert!(
        alex.query(&Query::Page {
            view: bad,
            search: None,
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
