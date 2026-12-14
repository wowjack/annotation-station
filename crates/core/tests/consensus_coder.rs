//! The consensus coder (FORMATS §1.3; SPEC §3.2, §7.2) and the filters a setup starts with
//! (SPEC §6.1).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::{coder as coder_file, project};
use annotation_station_core::ids::{CoderId, NodeId};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use annotation_station_core::view::Filter;
use common::{Folder, coder, create, entropy, run, unit};
use serde_json::{Value, json};

fn ask(s: &Session, query: Value) -> Value {
    let query: Query = serde_json::from_value(query).unwrap();
    serde_json::to_value(s.query(&query).unwrap()).unwrap()
}

fn view(filters: Value) -> Value {
    json!({"filters": filters, "group_by": [], "order": {"kind": "source"}, "page_size": 10})
}

fn shown(s: &Session, filters: Value) -> Vec<String> {
    let answer = ask(s, json!({"query": "select", "view": view(filters)}));
    serde_json::from_value(answer["units"].clone()).unwrap()
}

/// Alex codes u1 with Joy and u2 with Joy and Fear; Bo codes u2 with Joy. The folder holds
/// both files.
fn two_coders() -> (Folder, NodeId, NodeId, CoderId, CoderId) {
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
    f.sync(&mut alex, 120);
    let (mut bo, b) = coder("Bo", &f, 130);
    run(
        &mut bo,
        140,
        json!({"command": "set_codes", "units": ["u2"], "add": [joy]}),
    );
    f.sync(&mut bo, 150);
    (f, joy, fear, a, b)
}

fn as_consensus(f: &Folder, now: u64) -> (Session, CoderId) {
    let mut s = common::open();
    f.load(&mut s, now);
    let id = s
        .set_identity(Identity::Consensus {}, now, entropy(now))
        .unwrap();
    (s, id)
}

fn consensus_of(s: &Session, u: &str) -> Vec<String> {
    s.effective()
        .consensus
        .get(&unit(u))
        .map(|c| c.codes.iter().map(ToString::to_string).collect())
        .unwrap_or_default()
}

fn coding(s: &Session, coder: &CoderId, u: &str) -> Vec<String> {
    s.effective().coders[coder]
        .codes
        .get(&unit(u))
        .map(|c| c.iter().map(ToString::to_string).collect())
        .unwrap_or_default()
}

#[test]
fn what_the_consensus_coder_applies_is_the_consensus() {
    let (mut f, joy, fear, a, b) = two_coders();
    let (mut s, me) = as_consensus(&f, 200);
    assert!(me.is_consensus());
    assert_eq!(s.own_document().unwrap().name.v, "Consensus");

    // Applying codes sets each unit's consensus, from what it is now.
    run(
        &mut s,
        210,
        json!({"command": "set_codes", "units": ["u2"], "add": [joy]}),
    );
    run(
        &mut s,
        211,
        json!({"command": "set_codes", "units": ["u1", "u2"], "add": [fear]}),
    );
    assert_eq!(consensus_of(&s, "u1"), [fear.to_string()]);
    let both = {
        let mut v = vec![joy.to_string(), fear.to_string()];
        v.sort();
        v
    };
    assert_eq!(consensus_of(&s, "u2"), both);
    assert_eq!(s.effective().consensus[&unit("u2")].by, me);
    // Removing takes a code out of the consensus, and out of the last one clears it.
    run(
        &mut s,
        212,
        json!({"command": "set_codes", "units": ["u1"], "remove": [fear]}),
    );
    assert!(consensus_of(&s, "u1").is_empty());

    // Nobody's own coding changes, and the consensus coder has none.
    assert_eq!(coding(&s, &a, "u1"), [joy.to_string()]);
    assert_eq!(coding(&s, &b, "u2"), [joy.to_string()]);
    assert!(s.own_document().unwrap().units.is_empty());

    // Everyone else sees it once the file is there.
    f.sync(&mut s, 220);
    let (mut alex, _) = {
        let mut alex = common::open();
        f.load(&mut alex, 230);
        let id = alex
            .set_identity(Identity::Existing { coder: a.clone() }, 230, entropy(1))
            .unwrap();
        (alex, id)
    };
    assert_eq!(consensus_of(&alex, "u2"), both);
    // The consensus coder is a coder with a file, marked as such.
    let QueryResult::Project(info) = alex.query(&Query::Project {}).unwrap() else {
        panic!()
    };
    let marked: Vec<(String, bool)> = info
        .coders
        .iter()
        .map(|c| (c.name.clone(), c.consensus))
        .collect();
    assert!(marked.contains(&("Consensus".into(), true)));
    assert!(marked.contains(&("Alex".into(), false)));
    // Alex's own codes are still Alex's.
    run(
        &mut alex,
        240,
        json!({"command": "set_codes", "units": ["u3"], "add": [joy]}),
    );
    assert_eq!(coding(&alex, &a, "u3"), [joy.to_string()]);
    assert!(consensus_of(&alex, "u3").is_empty());
}

#[test]
fn there_is_one_consensus_coder() {
    let (mut f, joy, ..) = two_coders();
    let (mut first, id) = as_consensus(&f, 200);
    run(
        &mut first,
        210,
        json!({"command": "set_codes", "units": ["u1"], "add": [joy]}),
    );
    f.sync(&mut first, 220);
    // Whoever chooses Consensus next continues in the same file.
    let (again, same) = as_consensus(&f, 230);
    assert_eq!(same, id);
    assert_eq!(consensus_of(&again, "u1"), [joy.to_string()]);
    let mut s = common::open();
    f.load(&mut s, 240);
    s.set_identity(Identity::Existing { coder: id.clone() }, 240, entropy(2))
        .unwrap();

    // Nobody can join under that name by accident.
    let mut s = common::open();
    f.load(&mut s, 250);
    let new = Identity::New {
        name: " consensus ".into(),
    };
    let e = s.set_identity(new, 250, entropy(3)).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidRequest);
    assert!(e.message.contains("Consensus"), "{}", e.message);
    let fine = Identity::New {
        name: "Consensus team".into(),
    };
    assert!(
        !s.set_identity(fine, 250, entropy(3))
            .unwrap()
            .is_consensus()
    );
}

#[test]
fn for_the_consensus_coder_me_is_the_consensus() {
    let (f, joy, fear, ..) = two_coders();
    let (mut s, me) = as_consensus(&f, 200);
    run(
        &mut s,
        210,
        json!({"command": "set_codes", "units": ["u1", "u2"], "add": [joy]}),
    );
    run(
        &mut s,
        211,
        json!({"command": "set_codes", "units": ["u2"], "add": [fear]}),
    );
    // Filters on what I applied look at the consensus.
    assert_eq!(
        shown(&s, json!([{"kind": "coded", "by": "me", "coded": false}])),
        ["u3", "u4"]
    );
    assert_eq!(
        shown(
            &s,
            json!([{"kind": "has_code", "code": fear, "by": "me", "has": true}])
        ),
        ["u2"]
    );
    // The consensus coder is nobody whose codes differ from the others'.
    assert_eq!(shown(&s, json!([{"kind": "disagreement"}])), ["u2"]);
    // Coded means with a consensus; the next uncoded unit is the next without one.
    let place = ask(
        &s,
        json!({"query": "place", "view": view(json!([])), "within": {}, "keep": [], "unit": "u1"}),
    );
    assert_eq!(place["coded"], 2);
    assert_eq!(place["next_uncoded"]["unit"], "u3");
    // The selection and the codebook count the consensus.
    let selected = ask(&s, json!({"query": "selection", "units": ["u1", "u2"]}));
    assert_eq!(selected["codes"][joy.to_string()], 2);
    assert_eq!(selected["codes"][fear.to_string()], 1);
    let book = ask(&s, json!({"query": "codebook"}));
    let joy_row = book["tree"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == joy.to_string())
        .unwrap();
    assert_eq!(joy_row["counts"][me.to_string()], 2);
}

#[test]
fn a_setup_can_say_which_filters_everybody_starts_with() {
    let fields = ["text".to_owned()];
    let filters = vec![Filter::Disagreement {}];
    let setup = Setup {
        filters: filters.clone(),
        ..Setup::default_for(&fields)
    };
    // In project.json.
    let (bytes, units) = common::project_files();
    let mut p = project::parse(&bytes).unwrap();
    p.setup = Some(setup.clone());
    let written = project::write(&p);
    let text = String::from_utf8(written.clone()).unwrap();
    assert!(text.contains("\"version\": 4,"), "{text}");
    assert!(
        text.contains("\"filters\": [{\"kind\": \"disagreement\"}]"),
        "{text}"
    );
    let s = Session::open(&written, &units).unwrap();
    let QueryResult::Project(info) = s.query(&Query::Project {}).unwrap() else {
        panic!()
    };
    assert_eq!(info.setup.filters, filters);

    // Changed by a coder, in their file.
    let f = Folder::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    run(
        &mut alex,
        110,
        json!({"command": "put_setup", "setup": setup}),
    );
    let file = String::from_utf8(alex.own_file_bytes()).unwrap();
    assert!(
        file.contains(&format!("\"version\": {},", coder_file::VERSION)),
        "{file}"
    );
    assert!(
        file.contains("\"filters\":[{\"kind\":\"disagreement\"}]"),
        "{file}"
    );

    // A filter that does not fit the data is refused, as in a view.
    let bad = Setup {
        filters: vec![Filter::FieldIs {
            field: "nope".into(),
            values: vec!["x".into()],
        }],
        ..Setup::default_for(&fields)
    };
    let e = alex
        .execute(
            common::command(json!({"command": "put_setup", "setup": bad})),
            120,
            entropy(4),
        )
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidRequest);
    assert!(e.message.contains("nope"), "{}", e.message);
}
