//! The filters a setup says everybody starts with (SPEC §6.1).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::{FORMAT_VERSION, project};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::Session;
use annotation_station_core::setup::Setup;
use annotation_station_core::view::Filter;
use common::{Folder, coder, entropy, run};
use serde_json::json;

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
    assert!(text.contains("\"version\": \"2.0\","), "{text}");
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
        file.contains(&format!("\"version\": {},", FORMAT_VERSION.to_json())),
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
