//! Summaries through a session (SPEC §9; `crates/core/ARCHITECTURE.md` §12).

use std::collections::BTreeMap;

use crate::common;
use crate::common::{Pool, create, entropy, run};
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::ids::NodeId;
use annotation_station_core::query::QueryResult;
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::summary::SummaryInfo;
use serde_json::{Value, json};

struct Project {
    s: Session,
    bo: String,
    names: BTreeMap<NodeId, &'static str>,
}

/// Week is W10, W2, W2, W10, (empty), W2 for u1–u6. The codebook is
/// Feelings > (Joy, Bad > (Fear, Anger)), Other. Alex coded u1 Joy+Fear, u2 Fear+Anger,
/// u3 Other, u5 Joy, and nothing applies to u6; Bo coded u1 Other. The consensus of u2 is Fear,
/// of u6 Joy.
fn project() -> Project {
    let weeks = ["W10", "W2", "W2", "W10", "", "W2"];
    let project = common::project_with(
        &["week", "text"],
        weeks.iter().enumerate().map(|(i, w)| {
            (
                format!("u{}", i + 1),
                vec![(*w).to_owned(), format!("text {i}")],
            )
        }),
    );
    let join = |folder: &Pool, name: &str, t: u64| {
        let mut s = Session::new(project.clone(), t);
        folder.load(&mut s, t);
        let identity = Identity::New { name: name.into() };
        let id = s.set_identity(identity, t, entropy(t)).unwrap().to_string();
        (s, id)
    };
    let mut folder = Pool::default();
    let (mut s, _) = join(&folder, "Alex", 100);
    let feelings = create(&mut s, 101, "group", "Feelings", None);
    let joy = create(&mut s, 102, "code", "Joy", Some(&feelings));
    let bad = create(&mut s, 103, "group", "Bad", Some(&feelings));
    let fear = create(&mut s, 104, "code", "Fear", Some(&bad));
    let anger = create(&mut s, 105, "code", "Anger", Some(&bad));
    let other = create(&mut s, 106, "code", "Other", None);
    for (i, (unit, codes)) in [
        ("u1", vec![&joy, &fear]),
        ("u2", vec![&fear, &anger]),
        ("u3", vec![&other]),
        ("u5", vec![&joy]),
    ]
    .into_iter()
    .enumerate()
    {
        let command = json!({"command": "set_codes", "units": [unit], "add": codes});
        run(&mut s, 110 + i as u64, command);
    }
    let command = json!({"command": "set_nothing_applies", "units": ["u6"], "on": true});
    run(&mut s, 119, command);
    for (t, unit, code) in [(120, "u2", &fear), (121, "u6", &joy)] {
        let command = json!({"command": "set_consensus", "units": [unit], "codes": [code]});
        run(&mut s, t, command);
    }
    folder.sync(&mut s, 130);
    let (mut b, bo) = join(&folder, "Bo", 140);
    run(
        &mut b,
        141,
        json!({"command": "set_codes", "units": ["u1"], "add": [other]}),
    );
    folder.sync(&mut b, 150);
    folder.sync(&mut s, 160);
    let names = BTreeMap::from([
        (feelings, "Feelings"),
        (joy, "Joy"),
        (bad, "Bad"),
        (fear, "Fear"),
        (anger, "Anger"),
        (other, "Other"),
    ]);
    Project { s, bo, names }
}

fn try_summary(p: &Project, request: Value) -> Result<SummaryInfo, CoreError> {
    let mut query = json!({"query": "summary", "scope": {"kind": "all"}});
    query
        .as_object_mut()
        .unwrap()
        .extend(request.as_object().unwrap().clone());
    match p.s.query(&serde_json::from_value(query).unwrap())? {
        QueryResult::Summary(s) => Ok(s),
        other => panic!("{other:?}"),
    }
}

fn summary(p: &Project, request: Value) -> SummaryInfo {
    try_summary(p, request).unwrap()
}

fn rows(p: &Project, s: &SummaryInfo) -> Vec<(&'static str, usize, Vec<usize>)> {
    s.rows
        .iter()
        .map(|r| {
            let name = r.id.as_ref().map_or("nothing applies", |id| p.names[id]);
            (name, r.total, r.by_value.clone())
        })
        .collect()
}

#[test]
fn counts_equal_a_manual_count() {
    let p = project();
    let s = summary(&p, json!({"source": "me", "by_field": "week"}));
    assert_eq!((s.in_scope, s.coded), (6, 5));
    assert_eq!(s.values, ["W2", "W10", ""], "natural order, empty last");
    // Codebook order; a group counts a unit once however many of its codes it has.
    assert_eq!(
        rows(&p, &s),
        [
            ("Feelings", 3, vec![1, 1, 1]),
            ("Joy", 2, vec![0, 1, 1]),
            ("Bad", 2, vec![1, 1, 0]),
            ("Fear", 2, vec![1, 1, 0]),
            ("Anger", 1, vec![1, 0, 0]),
            ("Other", 1, vec![1, 0, 0]),
            ("nothing applies", 1, vec![1, 0, 0]),
        ]
    );
    assert!(s.rows.iter().all(|r| r.total <= s.coded));
}

#[test]
fn sources_and_scopes() {
    let p = project();
    let totals = |s: &SummaryInfo| s.rows.iter().map(|r| r.total).collect::<Vec<_>>();
    let consensus = summary(&p, json!({"source": "consensus"}));
    assert_eq!((consensus.coded, consensus.values.len()), (2, 0));
    assert_eq!(totals(&consensus), [2, 1, 1, 1, 0, 0, 0]);
    let bo = summary(&p, json!({"source": p.bo}));
    assert_eq!(bo.coded, 1);
    assert_eq!(totals(&bo), [0, 0, 0, 0, 0, 1, 0]);
    let some = summary(
        &p,
        json!({"source": "me", "by_field": "week", "scope": {"kind": "units", "ids": ["u1", "u4"]}}),
    );
    assert_eq!((some.in_scope, some.coded), (2, 1));
    assert_eq!(some.values, ["W10"], "only the values in scope");
    assert_eq!(totals(&some), [1, 1, 1, 1, 0, 0, 0]);
}

#[test]
fn requests_are_checked() {
    let p = project();
    for request in [
        json!({"source": "anyone"}),
        json!({"source": "zed-0000"}),
        json!({"source": "me", "by_field": "nothing"}),
    ] {
        let e = try_summary(&p, request.clone()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidRequest, "{request}");
    }
}

#[test]
fn a_field_with_more_than_50_values_is_refused() {
    for (units, refused) in [(50, false), (51, true)] {
        let project = common::project_of((0..units).map(|i| format!("u{i}")));
        let mut s = Session::new(project, 1);
        let identity = Identity::New { name: "A".into() };
        s.set_identity(identity, 1, entropy(1)).unwrap();
        let query = json!({"query": "summary", "scope": {"kind": "all"}, "source": "me", "by_field": "text"});
        let result = s.query(&serde_json::from_value(query).unwrap());
        assert_eq!(result.is_err(), refused, "{units} values");
        if let Err(e) = result {
            assert!(e.message.contains("51 different values"), "{}", e.message);
        }
    }
}

#[test]
fn a_summary_of_a_view_or_of_nothing() {
    let p = project();
    let view = |filters: Value| {
        let view = json!({"filters": filters, "group_by": [], "order": {"kind": "source"},
            "page_size": 50});
        json!({"source": "me", "by_field": "week", "scope": {"kind": "view", "view": view}})
    };
    let coded = summary(
        &p,
        view(json!([{"kind": "coded", "by": "me", "coded": true}])),
    );
    assert_eq!((coded.in_scope, coded.coded), (5, 5));
    let all = summary(&p, json!({"source": "me", "by_field": "week"}));
    assert_eq!(rows(&p, &coded), rows(&p, &all));

    let left = summary(
        &p,
        view(json!([{"kind": "coded", "by": "me", "coded": false}])),
    );
    assert_eq!((left.in_scope, left.coded), (1, 0));
    assert!(left.rows.iter().all(|row| row.total == 0));
    let none = json!({"source": "me", "by_field": "week", "scope": {"kind": "units", "ids": []}});
    let none = summary(&p, none);
    assert_eq!((none.in_scope, none.coded, none.values.len()), (0, 0, 0));
    assert_eq!(none.rows.len(), all.rows.len());
}

#[test]
fn a_summary_has_the_codes_that_are_there_and_the_units_that_count() {
    let mut p = project();
    let id = |p: &Project, name: &str| {
        let (id, _) = p.names.iter().find(|(_, n)| **n == name).unwrap();
        id.clone()
    };
    let (joy, fear, anger) = (id(&p, "Joy"), id(&p, "Fear"), id(&p, "Anger"));
    let merge = json!({"command": "merge_node", "from": anger, "into": fear});
    let delete = json!({"command": "delete_node", "id": joy});
    let leave_out = json!({"command": "leave_out", "what": {"kind": "units", "units": ["u6"]}});
    for (command, t) in [merge, delete, leave_out].into_iter().zip(1_000..) {
        run(&mut p.s, t, command);
    }
    let s = summary(&p, json!({"source": "me"}));
    let listed: Vec<_> = rows(&p, &s)
        .into_iter()
        .map(|(name, total, _)| (name, total))
        .collect();
    let expected = [
        ("Feelings", 2),
        ("Bad", 2),
        ("Fear", 2),
        ("Other", 1),
        ("nothing applies", 0),
    ];
    assert_eq!(listed, expected);
    assert_eq!(s.in_scope, 5);
}
