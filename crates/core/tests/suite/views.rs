//! Views through a session: every filter, pages and neighbors, and the workspace
//! queries (SPEC §4–§6; `crates/core/ARCHITECTURE.md` §7, §10).

use std::collections::BTreeMap;

use crate::common;
use crate::common::{Pool, ask, coder, command, create, entropy, run};
use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::coder::CoderDoc;
use annotation_station_core::ids::{CodebookId, CoderId, NodeId, UnitId};
use annotation_station_core::model::PALETTE;
use annotation_station_core::project::Project;
use annotation_station_core::query::{CompareInfo, Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::{CodesColumn, Layout, Setup};
use annotation_station_core::view::View;
use serde_json::{Value, json};

fn view(filters: Value) -> View {
    serde_json::from_value(json!({"filters": filters, "group_by": [],
        "order": {"kind": "source"}, "page_size": 10}))
    .unwrap()
}

fn ids(s: &Session, filters: Value) -> Vec<String> {
    let answer = ask(s, json!({"query": "select", "view": view(filters)}));
    serde_json::from_value(answer["units"].clone()).unwrap()
}

/// Alex codes u1 with Joy and u2 with Joy+Fear and flags u3; Bo codes u2 with Joy only and
/// flags u4; the consensus of u1 is Joy.
fn two_coders() -> (Session, NodeId, NodeId, String, String) {
    let mut f = Pool::default();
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
        json!({"command": "set_flag", "unit": "u3", "on": true}),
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
        json!({"command": "set_flag", "unit": "u4", "on": true}),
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
            json!([{"kind": "has_code", "code": fear, "by": "me", "has": true}])
        ),
        ["u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": joy, "by": "anyone", "has": true}])
        ),
        ["u1", "u2"]
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": joy, "by": "consensus", "has": true}])
        ),
        ["u1"]
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "flagged", "by": "anyone"}])),
        ["u3", "u4"]
    );
    assert_eq!(ids(&alex, json!([{"kind": "flagged", "by": a}])), ["u3"]);
    assert_eq!(
        ids(&alex, json!([{"kind": "disagreement"}])),
        ["u2"],
        "Alex {{Joy, Fear}} vs Bo {{Joy}}"
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "coded", "by": "consensus", "coded": false}])
        ),
        ["u2", "u3", "u4"]
    );
    // Units nobody coded, or lacking a code, whoever it is from.
    for (filter, expected) in [
        (
            json!({"kind": "coded", "by": "anyone", "coded": false}),
            &["u3", "u4"][..],
        ),
        (
            json!({"kind": "coded", "by": "anyone", "coded": true}),
            &["u1", "u2"],
        ),
        (
            json!({"kind": "coded", "by": "consensus", "coded": true}),
            &["u1"],
        ),
        (
            json!({"kind": "has_code", "code": fear, "by": "me", "has": false}),
            &["u1", "u3", "u4"],
        ),
        (
            json!({"kind": "has_code", "code": joy, "by": "anyone", "has": false}),
            &["u3", "u4"],
        ),
        (
            json!({"kind": "has_code", "code": joy, "by": "consensus", "has": false}),
            &["u2", "u3", "u4"],
        ),
        // Nobody has an unknown code; what an unknown coder lacks is not known.
        (
            json!({"kind": "has_code", "code": "c_0000000000", "by": "me", "has": false}),
            &["u1", "u2", "u3", "u4"],
        ),
        (
            json!({"kind": "coded", "by": "zed-0000", "coded": false}),
            &[],
        ),
        (
            json!({"kind": "has_code", "code": joy, "by": "zed-0000", "has": false}),
            &[],
        ),
    ] {
        assert_eq!(ids(&alex, json!([filter])), expected, "{filter}");
    }
    // Filters combine with "and"; an unknown coder or code matches nothing.
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "coded", "by": "me", "coded": true}, {"kind": "coded", "by": "consensus", "coded": false}])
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
            json!([{"kind": "has_code", "code": "c_0000000000", "by": "anyone", "has": true}])
        )
        .is_empty()
    );
    // Without an identity, "me" matches nothing.
    let nobody = Session::new(alex.project().clone(), 200);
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
        json!({"command": "merge_node", "from": fear, "into": joy}),
    );
    assert_eq!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": fear, "by": "me", "has": true}])
        ),
        ["u1", "u2"]
    );
    run(
        &mut alex,
        301,
        json!({"command": "unmerge_node", "id": fear}),
    );
    run(
        &mut alex,
        302,
        json!({"command": "delete_node", "id": fear}),
    );
    assert!(
        ids(
            &alex,
            json!([{"kind": "has_code", "code": fear, "by": "anyone", "has": true}])
        )
        .is_empty()
    );
    assert_eq!(
        ids(&alex, json!([{"kind": "disagreement"}])),
        Vec::<String>::new(),
        "u2 now agrees"
    );
}

/// Alex: nothing applies to u3 and u4; Bo: nothing applies to u4, and u3 is Joy.
#[test]
fn nothing_applies_is_a_coding_like_any_other() {
    let (mut alex, joy, _, _, bo) = two_coders();
    let mut other = Session::new(alex.project().clone(), 300);
    let coder = CoderId::parse(&bo).unwrap();
    other
        .set_identity(Identity::Existing { coder, copy: None }, 300, entropy(300))
        .unwrap();
    let (alex, other, mut f) = (&mut alex, &mut other, Pool::default());
    let nothing =
        |units: Value| json!({"command": "set_nothing_applies", "units": units, "on": true});
    run(alex, 301, nothing(json!(["u1", "u3", "u4"])));
    run(other, 302, nothing(json!(["u4"])));
    run(
        other,
        303,
        json!({"command": "set_codes", "units": ["u3"], "add": [joy]}),
    );
    f.sync(other, 310);
    f.sync(alex, 311);

    for (filter, expected) in [
        (
            json!({"kind": "nothing_applies", "by": "me"}),
            &["u3", "u4"][..],
        ),
        (json!({"kind": "nothing_applies", "by": bo}), &["u4"]),
        (
            json!({"kind": "nothing_applies", "by": "anyone"}),
            &["u3", "u4"],
        ),
        (json!({"kind": "nothing_applies", "by": "consensus"}), &[]),
        (json!({"kind": "nothing_applies", "by": "zed-0000"}), &[]),
        (
            json!({"kind": "coded", "by": "me", "coded": true}),
            &["u1", "u2", "u3", "u4"],
        ),
        (
            json!({"kind": "has_code", "code": joy, "by": "me", "has": false}),
            &["u3", "u4"],
        ),
        (json!({"kind": "disagreement"}), &["u2", "u3"]),
    ] {
        assert_eq!(ids(alex, json!([filter])), expected, "{filter}");
    }

    // Both say so of u4, which is as good as the same codes.
    let rows = compare(alex, json!({"kind": "all"}), "all", 0);
    assert_eq!(rows.unanimous, 1);
    let codes = &rows.units[3].unit.codes;
    assert!(codes.len() == 2 && codes.values().all(Vec::is_empty));
    run(
        alex,
        320,
        json!({"command": "accept_unanimous", "scope": {"kind": "all"}}),
    );
    assert_eq!(
        ids(
            alex,
            json!([{"kind": "nothing_applies", "by": "consensus"}])
        ),
        ["u4"]
    );
    assert_eq!(
        compare(alex, json!({"kind": "all"}), "unresolved", 0).total,
        2,
        "u1 and u4 have a consensus"
    );
}

#[test]
fn a_group_stands_for_the_codes_beneath_it() {
    let (mut alex, joy, fear, ..) = two_coders();
    let outer = create(&mut alex, 300, "group", "Feelings", None);
    let inner = create(&mut alex, 301, "group", "Bad ones", Some(&outer));
    run(
        &mut alex,
        302,
        json!({"command": "move_node", "id": fear, "parent": inner}),
    );
    let has = |s: &Session, code: &NodeId, has: bool| {
        ids(
            s,
            json!([{"kind": "has_code", "code": code, "by": "me", "has": has}]),
        )
    };
    assert_eq!(has(&alex, &outer, true), ["u2"]);
    assert_eq!(has(&alex, &outer, false), ["u1", "u3", "u4"]);
    run(
        &mut alex,
        303,
        json!({"command": "move_node", "id": joy, "parent": outer}),
    );
    assert_eq!(has(&alex, &outer, true), ["u1", "u2"]);
    assert_eq!(has(&alex, &inner, true), ["u2"]);
}

#[test]
fn units_on_the_screen_stay_until_one_moves_on() {
    let (mut alex, joy, ..) = two_coders();
    let uncoded = json!({"filters": [{"kind": "coded", "by": "me", "coded": false}],
        "group_by": [], "order": {"kind": "source"}, "page_size": 1});
    let shown = |s: &Session, keep: Value| {
        let page = ask(
            s,
            json!({"query": "page", "view": uncoded, "keep": keep, "page": 0}),
        );
        (page["units"][0]["id"].clone(), page["total"].clone())
    };
    assert_eq!(shown(&alex, json!([])), (json!("u3"), json!(2)));
    run(
        &mut alex,
        300,
        json!({"command": "set_codes", "units": ["u3"], "add": [joy]}),
    );
    assert_eq!(shown(&alex, json!(["u3"])), (json!("u3"), json!(2)));
    assert_eq!(shown(&alex, json!([])), (json!("u4"), json!(1)));
    let all = ask(
        &alex,
        json!({"query": "select", "view": uncoded, "keep": ["u3"]}),
    );
    assert_eq!(all["units"], json!(["u3", "u4"]));
    // A kept unit is found where it is shown, though it no longer matches.
    let at = |keep: Value| {
        ask(
            &alex,
            json!({"query": "locate", "view": uncoded, "keep": keep, "unit": "u3"}),
        )["position"]
            .clone()
    };
    assert_eq!(at(json!(["u3"])), json!(0));
    assert_eq!(at(json!([])), Value::Null);
}

#[test]
fn pages_neighbors_and_locate() {
    let (alex, ..) = two_coders();
    let page = |view: &View, page: usize| {
        let view = view.clone();
        let keep = Vec::new();
        match alex.query(&Query::Page { view, keep, page }) {
            Ok(QueryResult::Page(p)) => Ok(p),
            Ok(other) => panic!("{other:?}"),
            Err(e) => Err(e),
        }
    };
    let mut focus = view(json!([]));
    focus.page_size = 1;
    let p = page(&focus, 2).unwrap();
    assert_eq!((p.total, p.pages, p.page_size, p.units.len()), (4, 4, 1, 1));
    let u = &p.units[0];
    assert_eq!((u.id.as_str(), u.position), ("u3", 2));
    assert_eq!(
        u.prev.as_ref().unwrap().id.as_str(),
        "u2",
        "neighbors ignore page breaks"
    );
    assert_eq!(u.next.as_ref().unwrap().fields["text"], "text of u4");
    assert_eq!(u.flagged_by.len(), 1);

    let searched = |q: &str| view(json!([{"kind": "text", "query": q}]));
    let p = page(&searched("u2"), 0).unwrap();
    assert_eq!(
        (p.total, &p.filters[..]),
        (1, &["contains \"u2\"".to_owned()][..])
    );
    let u2 = &p.units[0];
    assert_eq!(u2.codes.len(), 2, "both coders' codes");
    assert!(u2.prev.is_none() && u2.next.is_none());

    let locate = |view: View| {
        let unit = UnitId::parse("u4").unwrap();
        match alex
            .query(&Query::Locate {
                view,
                keep: Vec::new(),
                unit,
            })
            .unwrap()
        {
            QueryResult::Locate(l) => (l.page, l.position, l.total),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(locate(focus), (Some(3), Some(3), 4));
    assert_eq!(locate(searched("u1")).0, None);

    let mut bad = view(json!([]));
    bad.group_by = vec!["nope".into()];
    assert!(page(&bad, 0).is_err());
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
    assert_eq!((s.with_codes, s.nothing_applies), (2, 0));
    run(
        &mut alex,
        399,
        json!({"command": "set_nothing_applies", "units": ["u3", "u4"], "on": true}),
    );
    let units = ["u2", "u3"].map(common::unit).to_vec();
    let QueryResult::Selection(s) = alex.query(&Query::Selection { units }).unwrap() else {
        panic!()
    };
    assert_eq!((s.with_codes, s.nothing_applies), (1, 1));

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
        json!({"command": "merge_node", "from": other, "into": joy}),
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
    let (mut s, _) = coder("Alex", &Pool::default(), 100);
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

/// The project of `common` with this setup in `project.json`.
fn project_with_setup(setup: Setup) -> Project {
    let mut project = common::project();
    project.info.setup = setup;
    project
}

#[test]
fn coders_can_change_the_projects_setup() {
    let grouped = |page_size| Setup {
        group_by: vec!["text".into()],
        layout: Layout::Focus,
        page_size,
        ..Setup::default_for(&["text".into()])
    };
    let project = project_with_setup(grouped(50));
    let open = |folder: &Pool| {
        let mut s = Session::new(project.clone(), 1);
        folder.load(&mut s, 100);
        s
    };
    let info = |s: &Session| match s.query(&Query::Project {}).unwrap() {
        QueryResult::Project(p) => (p.setup, p.setup_by.map(|c| c.to_string()), p.setup_t),
        other => panic!("{other:?}"),
    };

    // Before anybody has joined it is the project's.
    let mut folder = Pool::default();
    let mut alex = open(&folder);
    assert_eq!(info(&alex), (grouped(50), None, None));

    // A change counts for everybody, however old its stamp is, and leaves `project.json`.
    let new = Identity::New {
        name: "Alex".into(),
    };
    let a = alex.set_identity(new, 2, entropy(1)).unwrap().to_string();
    run(
        &mut alex,
        3,
        json!({"command": "put_setup", "setup": grouped(20)}),
    );
    folder.sync(&mut alex, 4);
    assert_eq!(info(&open(&folder)), (grouped(20), Some(a), Some(3)));
    assert_eq!(alex.project().info, project.info);
    // Without Alex's file, the project's is back.
    assert_eq!(info(&open(&Pool::default())).0, grouped(50));
}

#[test]
fn a_project_whose_setup_does_not_fit_its_data_is_refused() {
    let project = project_with_setup(Setup {
        group_by: vec!["nope".into()],
        ..Setup::default_for(&["text".into()])
    });
    let err = Session::open(&project.files(), 1).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidFile);
    assert_eq!(err.detail["file"], "project.json");
    assert!(err.message.contains("nope"), "{}", err.message);
}

/// Units with a column that lists codes, opened by Alex.
fn with_codes_column() -> Session {
    let rows = [
        ("u1", "Joy, fear"),
        ("u2", "Joy"),
        ("u3", "Gone, Joy"),
        ("u4", ""),
    ];
    let rows = rows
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
    let new = Identity::New {
        name: "Alex".into(),
    };
    s.set_identity(new, 1, entropy(1)).unwrap();
    s
}

const SUGGESTED: &str = "suggested-0000";

/// The names of the codes the column gives each unit, and those that match nothing.
fn suggested(s: &Session) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let eff = s.effective();
    let state = &eff.coders[&CoderId::parse(SUGGESTED).unwrap()];
    assert_eq!(state.name, "Suggested");
    let units = state.codes.iter().map(|(u, set)| {
        let name = |c: &_| {
            eff.node(&NodeId::Code(Clone::clone(c)))
                .unwrap()
                .name
                .clone()
        };
        (u.to_string(), set.iter().map(name).collect())
    });
    (
        units.collect(),
        eff.column.as_ref().unwrap().unmatched.clone(),
    )
}

#[test]
fn a_column_of_codes_is_shown_as_one_more_coder() {
    let mut s = with_codes_column();
    assert_eq!(
        suggested(&s),
        (vec![], ["Gone", "Joy", "fear"].map(String::from).to_vec())
    );
    let joy = create(&mut s, 10, "code", "Joy", None);
    let fear = create(&mut s, 11, "code", "Fear", None);
    let named = |rows: &[(&str, &[&str])]| -> Vec<(String, Vec<String>)> {
        rows.iter()
            .map(|(u, names)| ((*u).into(), names.iter().map(|n| (*n).into()).collect()))
            .collect()
    };
    let (units, unmatched) = suggested(&s);
    assert_eq!(units[1..], named(&[("u2", &["Joy"]), ("u3", &["Joy"])]));
    assert_eq!(units[0].1.len(), 2, "whatever the case of the name");
    assert_eq!(unmatched, ["Gone"]);

    // Filters, comparisons and the codebook treat it like a coder; it is in no file.
    assert_eq!(
        ids(
            &s,
            json!([{"kind": "has_code", "code": fear, "by": SUGGESTED, "has": true}])
        ),
        ["u1"]
    );
    run(
        &mut s,
        12,
        json!({"command": "set_codes", "units": ["u1", "u2"], "add": [joy]}),
    );
    assert_eq!(ids(&s, json!([{"kind": "disagreement"}])), ["u1"]);
    let info = ask(&s, json!({"query": "project"}));
    assert_eq!(info["coders"][1]["id"], SUGGESTED);
    assert_eq!(info["coders"][1]["column"], "labels");
    assert_eq!(info["coders"][0]["column"], Value::Null);
    assert_eq!(info["unmatched_codes"], json!(["Gone"]));
    // Its codes count like anybody's: Alex coded two units, the column three, one of them alone.
    assert_eq!(info["coders"][0]["units_coded"], 2);
    assert_eq!(info["units_coded"], 3);
    assert_eq!(s.project().files().len(), 3);
    assert!(
        !String::from_utf8(common::own_bytes(&s))
            .unwrap()
            .contains(SUGGESTED)
    );

    // A renamed code is still the one the data means, even if another takes its old name.
    run(
        &mut s,
        13,
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
    );
    create(&mut s, 14, "code", "Joy", None);
    assert_eq!(
        suggested(&s).0[1..],
        named(&[("u2", &["Delight"]), ("u3", &["Delight"])])
    );
    assert_eq!(s.setup().0.codes.as_ref().unwrap().names.len(), 1);
    // A name that is not in the data needs no note.
    run(
        &mut s,
        15,
        json!({"command": "edit_node", "id": joy, "name": "Bliss"}),
    );
    assert_eq!(s.setup().0.codes.as_ref().unwrap().names.len(), 1);

    // A merged code counts as its target, a deleted one not at all.
    run(
        &mut s,
        16,
        json!({"command": "merge_node", "from": joy, "into": fear}),
    );
    assert_eq!(
        suggested(&s).0[1..],
        named(&[("u2", &["Fear"]), ("u3", &["Fear"])])
    );
    run(&mut s, 17, json!({"command": "delete_node", "id": fear}));
    assert_eq!(suggested(&s), (vec![], vec!["Gone".into()]));
}

/// The project with one more coder, who did what its only coder did, changed by `change`.
fn joined_by(
    mut project: Project,
    id: &str,
    name: &str,
    change: impl Fn(&mut CoderDoc),
) -> Session {
    let mut doc = project.coders.values().next().unwrap().clone();
    doc.coder = CoderId::parse(id).unwrap();
    doc.name.v = name.into();
    change(&mut doc);
    project.coders.insert(doc.coder.clone(), doc);
    Session::new(project, 12)
}

#[test]
fn nobody_can_be_the_codes_column() {
    let project = with_codes_column().project().clone();
    let mut s = Session::new(project.clone(), 1);
    let who = Identity::Existing {
        coder: CoderId::parse(SUGGESTED).unwrap(),
        copy: None,
    };
    assert!(s.set_identity(who, 2, entropy(2)).is_err());
    // A coder file with that id keeps it: the column gets the next one.
    let again = joined_by(project, SUGGESTED, "Sue", |_| {});
    let names: BTreeMap<&str, &str> = again
        .effective()
        .coders
        .iter()
        .map(|(id, c)| (id.as_str(), c.name.as_str()))
        .collect();
    assert_eq!(names[SUGGESTED], "Sue");
    assert_eq!(names["suggested-0001"], "Suggested");
}

#[test]
fn a_coder_called_like_the_column_takes_its_place() {
    let mut s = with_codes_column();
    let joy = create(&mut s, 10, "code", "Joy", None);
    run(
        &mut s,
        11,
        json!({"command": "set_codes", "units": ["u2"], "add": [joy]}),
    );
    let project = s.project().clone();
    let s = joined_by(project.clone(), "suggested-0001", "suggested", |_| {});
    let names = |s: &Session| -> Vec<String> {
        let coders = s.effective().coders.values();
        coders.map(|c| c.name.clone()).collect()
    };
    assert_eq!(names(&s), ["Alex", "suggested"]);
    // Not if they have coded nothing.
    let other = joined_by(project, "suggested-0002", "suggested", |doc| {
        doc.units.clear();
    });
    assert_eq!(names(&other), ["Alex", "Suggested", "suggested"]);
}

/// Three coders. u1: Alex and Bo agree on Joy. u2: they differ. u3: all three agree on
/// Joy+Fear, but the consensus is Fear. u4: only Alex coded it.
fn three_coders() -> (Session, [String; 3], String, String) {
    let mut f = Pool::default();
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
    let query = json!({"query": "compare", "view": view(json!([{"kind": "coded", "by": "consensus", "coded": false}])),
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
    let filtered = view(json!([{"kind": "has_code", "code": fear, "by": "anyone", "has": true}]));
    let by_view = compare(&s, json!({"kind": "view", "view": filtered}), "all", 0);
    assert_eq!(listed(&by_view), [("u2", true), ("u3", false)]);
    assert!(by_view.units[0].unit.prev.is_none(), "as the view shows it");
    let mut narrower = filtered;
    (narrower.filters).extend(view(json!([{"kind": "text", "query": "u3"}])).filters);
    let searched = compare(&s, json!({"kind": "view", "view": narrower}), "all", 0);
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
        .map(|(u, c)| (u.to_string(), c.v.iter().map(ToString::to_string).collect()))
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
            "view": view(json!([{"kind": "coded", "by": "consensus", "coded": false}]))}}),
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
    let mut f = Pool::default();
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
    Session::new(common::project_with(&["person", "task", "try"], rows), 1)
}

#[test]
fn walking_group_by_group() {
    let s = attempts();
    // The setup's grouping, with the groups picked and what is searched as filters.
    let view = |groups: [&str; 2], picked: &[(&str, &str)], search: &str| {
        let mut filters: Vec<Value> = picked
            .iter()
            .map(|(f, v)| json!({"kind": "field_is", "field": f, "values": [v]}))
            .collect();
        filters.push(json!({"kind": "text", "query": search}));
        json!({"filters": filters, "group_by": groups, "page_size": 10,
            "order": {"kind": "sorted", "keys": [{"field": "try", "descending": false}]}})
    };
    let by_task = ["task", "person"];
    // Each unit with the one before it in its group.
    let walk = |groups, picked: &[(&str, &str)]| -> Vec<(String, Option<String>)> {
        let view = view(groups, picked, "");
        let page = ask(&s, json!({"query": "page", "view": view, "page": 0}));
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
        walk(by_task, &[]),
        expect(&[
            ("d", None),
            ("b", Some("d")),
            ("a", None),
            ("e", Some("a")),
            ("c", None)
        ])
    );
    // The same groups, person by person.
    assert_eq!(
        walk(["person", "task"], &[]),
        expect(&[
            ("d", None),
            ("b", Some("d")),
            ("c", None),
            ("a", None),
            ("e", Some("a"))
        ])
    );
    // Everyone on a task; a person's tasks; one person on one task.
    assert_eq!(
        walk(by_task, &[("task", "1")]),
        expect(&[("d", None), ("b", Some("d")), ("a", None), ("e", Some("a"))])
    );
    assert_eq!(
        walk(by_task, &[("person", "P2")]),
        expect(&[("d", None), ("b", Some("d")), ("c", None)])
    );
    assert_eq!(
        walk(by_task, &[("person", "P10"), ("task", "1")]),
        expect(&[("a", None), ("e", Some("a"))])
    );

    // What there is to choose, and how many units each has.
    let values = |field: &str, picked: &[(&str, &str)], search: &str| {
        let view = view(by_task, picked, search);
        ask(&s, json!({"query": "values", "view": view, "field": field}))["values"].clone()
    };
    assert_eq!(
        values("person", &[], ""),
        json!([{"value": "P2", "units": 3}, {"value": "P10", "units": 2}])
    );
    assert_eq!(
        values("person", &[("task", "2")], ""),
        json!([{"value": "P2", "units": 1}])
    );
    assert_eq!(
        values("task", &[], "p10"),
        json!([{"value": "1", "units": 2}])
    );

    // The same units for "select all", and the unit's place in both walks.
    let picked = view(by_task, &[("person", "P10")], "");
    let all = ask(&s, json!({"query": "select", "view": picked}));
    assert_eq!(all["units"], json!(["a", "e"]));
    for (view, position) in [(view(by_task, &[], ""), 3), (picked, 1)] {
        let found = ask(&s, json!({"query": "locate", "view": view, "unit": "e"}));
        assert_eq!(found["position"], position);
    }
    let unknown = view(by_task, &[("nope", "x")], "");
    let unknown: Query =
        serde_json::from_value(json!({"query": "select", "view": unknown})).unwrap();
    assert!(s.query(&unknown).is_err());
}

/// `unit`'s place in short: per level, where one is and what comes before and after.
fn place(s: &Session, groups: [&str; 2], within: Value, unit: &str) -> Vec<String> {
    let view = json!({"filters": [], "group_by": groups, "page_size": 1,
        "order": {"kind": "sorted", "keys": [{"field": "try", "descending": false}]}});
    let info = ask(
        s,
        json!({"query": "place", "view": view, "within": within, "keep": [], "unit": unit}),
    );
    let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    info["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            format!(
                "{} {} {}/{} <{} >{}",
                text(&l["field"]),
                text(&l["here"]["value"]),
                l["at"].as_u64().unwrap() + 1,
                l["of"],
                text(&l["prev"]["unit"]),
                text(&l["next"]["unit"]),
            )
        })
        .collect()
}

#[test]
fn going_on_by_any_of_the_fields() {
    let s = attempts();
    // The walk: d b (task 1, P2), a e (1, P10), c (2, P2).
    let by_task = ["task", "person"];
    assert_eq!(
        place(&s, by_task, json!({}), "b"),
        [
            "task 1 1/2 <- >c",
            "person P2 1/2 <- >a",
            "try 10 2/2 <d >a"
        ]
    );
    // After a task's last person comes the next task's first one.
    assert_eq!(
        place(&s, by_task, json!({}), "e"),
        [
            "task 1 1/2 <- >c",
            "person P10 2/2 <d >c",
            "try 1 2/2 <a >c"
        ]
    );
    // Going back a task stays with the person, at their first attempt.
    assert_eq!(
        place(&s, by_task, json!({}), "c"),
        ["task 2 2/2 <d >-", "person P2 1/1 <a >-", "try 0 1/1 <e >-"]
    );
    let by_person = ["person", "task"];
    assert_eq!(
        place(&s, by_person, json!({}), "a")[0],
        "person P10 2/2 <d >-"
    );
    assert_eq!(
        place(&s, by_person, json!({}), "c")[0],
        "person P2 1/2 <- >a"
    );

    // Staying within a task, its last person is the last one; the task itself can go on.
    assert_eq!(
        place(&s, by_task, json!({"task": "1"}), "e"),
        [
            "task 1 1/2 <- >c",
            "person P10 2/2 <d >-",
            "try 1 2/2 <a >-"
        ]
    );
    // Staying with a person, only their tasks count; the person can go on within the task.
    assert_eq!(
        place(&s, by_task, json!({"person": "P2"}), "b"),
        [
            "task 1 1/2 <- >c",
            "person P2 1/2 <- >a",
            "try 10 2/2 <d >c"
        ]
    );
    // A unit that is not in there has no place.
    assert!(place(&s, by_task, json!({"person": "P2"}), "a").is_empty());
}

#[test]
fn what_is_beside_a_unit_and_what_is_left_to_code() {
    let mut s = attempts();
    let alex = Identity::New {
        name: "Alex".into(),
    };
    s.set_identity(alex, 100, entropy(1)).unwrap();
    let joy = create(&mut s, 110, "code", "Joy", None);
    run(
        &mut s,
        120,
        json!({"command": "set_codes", "units": ["a", "d"], "add": [joy]}),
    );
    let at = |query: &str, within: Value, unit: &str, level: Option<usize>| {
        let view = json!({"filters": [], "group_by": ["task", "person"], "page_size": 1,
            "order": {"kind": "sorted", "keys": [{"field": "try", "descending": false}]}});
        let mut q =
            json!({"query": query, "view": view, "within": within, "keep": [], "unit": unit});
        if let Some(level) = level {
            q["level"] = json!(level);
        }
        ask(&s, q)
    };
    let step = |unit: &str, value: &str, units: usize, coded: usize| json!({"unit": unit, "value": value, "units": units, "coded": coded});
    // The people on the task, also when staying with one of them; one's own is where one is.
    for within in [json!({}), json!({"person": "P2"})] {
        assert_eq!(
            at("beside", within, "b", Some(1))["steps"],
            json!([step("b", "P2", 2, 1), step("a", "P10", 2, 1)])
        );
    }
    assert_eq!(
        at("beside", json!({}), "b", Some(2))["steps"],
        json!([step("d", "9", 1, 1), step("b", "10", 1, 0)])
    );
    let next = |within: Value, unit: &str| {
        let info = at("place", within, unit, None);
        (
            info["total"].as_u64().unwrap(),
            info["coded"].as_u64().unwrap(),
            info["next_uncoded"]["unit"].as_str().map(String::from),
        )
    };
    assert_eq!(next(json!({}), "b"), (5, 2, Some("e".into())));
    assert_eq!(
        next(json!({}), "c"),
        (5, 2, Some("b".into())),
        "round again"
    );
    assert_eq!(next(json!({"task": "2"}), "c"), (1, 0, None));

    let view = json!({"filters": [], "group_by": ["task"], "page_size": 1,
        "order": {"kind": "source"}});
    for bad in [
        json!({"query": "place", "view": view, "within": {"person": "P2"}, "keep": [], "unit": "a"}),
        json!({"query": "beside", "view": view, "within": {}, "keep": [], "unit": "a", "level": 2}),
    ] {
        let query: Query = serde_json::from_value(bad).unwrap();
        assert!(s.query(&query).is_err());
    }
}

#[test]
fn a_filter_for_a_merged_group_finds_what_is_in_the_other_one() {
    let mut c = crate::common::pair::Copies::new();
    let found = |c: &crate::common::pair::Copies, group: &str, has: bool| {
        let filter = json!({"kind": "has_code", "code": group, "by": "anyone", "has": has});
        let filter = c.fill(&filter);
        ids(c.s("ana"), json!([filter]))
    };
    let by = found(&c, "$affect", true);
    assert_eq!(by, ["u1"]);
    c.act("ana", &crate::common::pair::merge("$affect", "$rest"));
    assert_eq!(found(&c, "$affect", true), ["u1"]);
    assert_eq!(found(&c, "$affect", false), ["u2", "u3", "u4"]);
    c.act("ana", &crate::common::pair::codes("u2", &["$other"]));
    assert_eq!(found(&c, "$affect", true), ["u1", "u2"]);
}

#[test]
fn requests_that_make_no_sense_are_refused() {
    let (mut s, joy, fear, ..) = two_coders();
    let refused = |s: &Session, query: Value| {
        let query: Query = serde_json::from_value(query).unwrap();
        s.query(&query).unwrap_err().message
    };
    let mut wrong = common::view(json!([]));
    wrong["page_size"] = json!(0);
    let right = common::view(json!([]));
    let query = json!({"query": "compare", "view": wrong, "scope": {"kind": "view", "view": right},
        "show": "all", "page": 0});
    assert!(refused(&s, query).contains("1–500 units"));
    let filter = json!([{"kind": "other_codebook", "by": "consensus"}]);
    let query = json!({"query": "select", "view": common::view(filter)});
    assert!(refused(&s, query).contains("other_codebook"));

    // The agreement on a code that is merged is that on the other one.
    let pairs =
        |code: &str| json!({"query": "agreement_pairs", "scope": {"kind": "all"}, "code": code});
    let of_joy = ask(&s, pairs(&joy.to_string()));
    assert!(refused(&s, pairs("c_0000000009")).contains("no code"));
    let merge = json!({"command": "merge_node", "from": fear, "into": joy});
    run(&mut s, 200, merge);
    assert_eq!(ask(&s, pairs(&fear.to_string())), of_joy);
    run(&mut s, 210, json!({"command": "delete_node", "id": joy}));
    assert!(refused(&s, pairs(&fear.to_string())).contains("no code"));
}

#[test]
fn a_unit_that_is_not_in_the_walk_does_not_make_it_empty() {
    let (s, ..) = two_coders();
    let mine = json!([{"kind": "coded", "by": "me", "coded": true}]);
    let place = ask(
        &s,
        json!({"query": "place", "view": common::view(mine), "within": {}, "keep": [], "unit": "u3"}),
    );
    let levels = json!([]);
    assert_eq!(place["levels"], levels);
    assert_eq!([&place["total"], &place["coded"]], [&json!(2), &json!(2)]);
}

/// The codes column names codes of one codebook. A code that is renamed in another one has nothing
/// to do with it.
#[test]
fn names_in_the_data_are_kept_for_their_own_codebook_only() {
    let mut s = with_codes_column();
    let joy = create(&mut s, 110, "code", "Joy", None);
    let new = json!({"command": "create_codebook", "name": "Two"});
    let two = run(&mut s, 120, new).created.remove(0);
    run(
        &mut s,
        130,
        json!({"command": "use_codebook", "codebook": two}),
    );
    let other = create(&mut s, 140, "code", "Joy", None);
    let rename = |s: &mut Session, now: u64, id: &NodeId, name: &str| {
        run(
            s,
            now,
            json!({"command": "edit_node", "id": id, "name": name}),
        );
    };
    rename(&mut s, 150, &other, "Delight");
    let names = |s: &Session| s.setup().0.codes.as_ref().unwrap().names.clone();
    assert_eq!(names(&s), BTreeMap::new());
    let first = json!({"command": "use_codebook", "codebook": "b_0000000000"});
    run(&mut s, 160, first);
    rename(&mut s, 170, &joy, "Happiness");
    let kept = names(&s);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept["Joy"].to_string(), joy.to_string());
    assert_eq!(suggested(&s).0.len(), 3);
}

/// A setup can only name a codebook that there is, unless it did before.
#[test]
fn a_codes_column_is_of_a_codebook_that_there_is() {
    let mut s = with_codes_column();
    let mut setup = s.setup().0.clone();
    setup.codes.as_mut().unwrap().codebook = Some(CodebookId::parse("b_0000000009").unwrap());
    let put = json!({"command": "put_setup", "setup": setup});
    let e = s.execute(command(put), 200, entropy(1)).unwrap_err();
    assert!(e.message.contains("no codebook b_0000000009"), "{e}");
}
