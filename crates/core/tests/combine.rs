//! Merging two copies of a project that were coded apart (SPEC §3.7): what both have is kept,
//! and whatever would change or lose something is refused with the reason.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::combine::{Combined, NamedBundle, combine};
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::export::{ExportRequest, bundle};
use annotation_station_core::format::ProjectFile;
use annotation_station_core::ids::{CoderId, NodeId};
use annotation_station_core::session::{Identity, Session};
use common::{create, entropy, project_files, project_files_with, run};
use serde_json::{Value, json};

struct Base {
    zip: Vec<u8>,
    owner: CoderId,
    joy: NodeId,
    fear: NodeId,
    group: NodeId,
}

fn zip(s: &Session) -> Vec<u8> {
    s.export(&ExportRequest::Bundle {}).unwrap().bytes
}

fn open(zip: &[u8]) -> Session {
    let files = bundle::unpack(zip).unwrap();
    let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
    for f in &files[2..] {
        s.put_file(f.path.strip_prefix("coders/").unwrap(), &f.bytes, 1_000_000);
    }
    s
}

/// What Olga sends to everybody: a codebook, and one unit coded.
fn base() -> Base {
    let (p, u) = project_files();
    let mut s = Session::open(&p, &u).unwrap();
    let new = Identity::New {
        name: "Olga".into(),
    };
    let owner = s.set_identity(new, 10, entropy(10)).unwrap();
    let group = create(&mut s, 11, "group", "Affect", None);
    let joy = create(&mut s, 12, "code", "Joy", Some(&group));
    let fear = create(&mut s, 13, "code", "Fear", Some(&group));
    apply(&mut s, 14, "u1", &joy);
    Base {
        zip: zip(&s),
        owner,
        joy,
        fear,
        group,
    }
}

/// Somebody new opens a copy.
fn join(zip: &[u8], name: &str, now: u64) -> Session {
    let mut s = open(zip);
    let new = Identity::New { name: name.into() };
    s.set_identity(new, now, entropy(now)).unwrap();
    s
}

/// Somebody who is in the project goes on in a copy.
fn resume(zip: &[u8], coder: &CoderId) -> Session {
    let mut s = open(zip);
    let coder = coder.clone();
    s.set_identity(Identity::Existing { coder }, 50, entropy(50))
        .unwrap();
    s
}

fn apply(s: &mut Session, now: u64, unit: &str, code: &NodeId) {
    run(
        s,
        now,
        json!({"command": "set_codes", "units": [unit], "add": [code]}),
    );
}

fn merge(a: &[u8], b: &[u8]) -> Result<Combined, CoreError> {
    let named = |name, bytes| NamedBundle { name, bytes };
    let there = combine(named("A.zip", a), named("B.zip", b));
    let back = combine(named("B.zip", b), named("A.zip", a));
    // Which file is chosen first makes no difference to what can be merged, or to the work.
    match (&there, &back) {
        (Ok(x), Ok(y)) => assert_eq!(
            bundle::unpack(&x.file.bytes).unwrap()[2..],
            bundle::unpack(&y.file.bytes).unwrap()[2..]
        ),
        (Err(x), Err(y)) => assert_eq!(x.code, y.code),
        _ => panic!("merging A with B and B with A differ: {there:?} {back:?}"),
    }
    there
}

/// Every reason given for refusing.
fn refused(a: &[u8], b: &[u8]) -> String {
    let e = merge(a, b).unwrap_err();
    assert_eq!(e.code, ErrorCode::CannotMerge, "{e}");
    assert!(
        e.message
            .starts_with("These projects cannot be merged. Nothing was changed.\n• ")
    );
    e.message
}

/// Changes one file of a bundle.
fn edited(zip: &[u8], path: &str, change: impl Fn(&mut Value)) -> Vec<u8> {
    let files: Vec<ProjectFile> = (bundle::unpack(zip).unwrap().into_iter())
        .map(|mut f| {
            if f.path == path {
                let mut v: Value = serde_json::from_slice(&f.bytes).unwrap();
                change(&mut v);
                f.bytes = serde_json::to_vec(&v).unwrap();
            }
            f
        })
        .collect();
    bundle::pack(&files).unwrap()
}

#[test]
fn both_reviewers_are_in_the_merged_project() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    apply(&mut ann, 110, "u1", &b.joy);
    apply(&mut ann, 111, "u2", &b.joy);
    let calm = create(&mut ann, 112, "code", "Calm", Some(&b.group));
    apply(&mut ann, 113, "u3", &calm);
    run(
        &mut ann,
        114,
        json!({"command": "set_consensus", "units": ["u1"], "codes": [b.joy]}),
    );
    apply(&mut bob, 110, "u1", &b.fear);
    let anger = create(&mut bob, 111, "code", "Anger", None);
    apply(&mut bob, 112, "u4", &anger);
    run(
        &mut bob,
        113,
        json!({"command": "add_comment", "unit": "u4", "text": "unsure"}),
    );

    let merged = merge(&zip(&ann), &zip(&bob)).unwrap();
    assert_eq!(merged.file.name, "test-merged.zip");
    assert_eq!(merged.report.project, "Test");
    assert_eq!(merged.report.notes, Vec::<String>::new());
    let coders: Vec<(&str, usize, Vec<&str>)> = (merged.report.coders.iter())
        .map(|c| {
            let from = c.from.iter().map(String::as_str).collect();
            (c.name.as_str(), c.units_coded, from)
        })
        .collect();
    assert_eq!(
        coders,
        [
            ("Ann", 3, vec!["A.zip"]),
            ("Bob", 2, vec!["B.zip"]),
            ("Olga", 1, vec!["A.zip", "B.zip"])
        ]
    );

    // It opens like any other, and everybody has exactly what they had.
    let s = open(&merged.file.bytes);
    let eff = s.effective();
    for side in [&ann, &bob] {
        let me = side.identity().unwrap();
        assert_eq!(eff.coders[me], side.effective().coders[me]);
        for (id, node) in &side.effective().nodes {
            assert_eq!(eff.nodes[id].name, node.name);
        }
    }
    assert_eq!(eff.consensus.len(), 1);
    assert_eq!(eff.displayed().len(), 5);
    assert_eq!(
        common::comments(&s, bob.identity().unwrap(), "u4"),
        ["unsure"]
    );
}

#[test]
fn a_coder_who_went_on_has_their_later_work() {
    let b = base();
    let mut olga = resume(&b.zip, &b.owner);
    run(
        &mut olga,
        60,
        json!({"command": "set_codes", "units": ["u1"], "add": [b.fear], "remove": [b.joy]}),
    );
    let mut bob = join(&b.zip, "Bob", 100);
    apply(&mut bob, 110, "u1", &b.joy);
    let merged = merge(&zip(&olga), &zip(&bob)).unwrap();
    assert_eq!(
        merged.report.notes,
        ["\"Olga\" is in both files. The merged project has their later work, from A.zip."]
    );
    let s = open(&merged.file.bytes);
    assert_eq!(
        s.effective().coders[&b.owner],
        olga.effective().coders[&b.owner]
    );
}

#[test]
fn one_coder_who_went_on_in_both_is_refused() {
    let b = base();
    // Two people who both said they were Olga, on different units and on the same one.
    for (first, second) in [("u2", "u3"), ("u1", "u1")] {
        let (mut x, mut y) = (resume(&b.zip, &b.owner), resume(&b.zip, &b.owner));
        apply(&mut x, 60, first, &b.fear);
        apply(&mut x, 61, "u4", &b.fear);
        run(
            &mut y,
            62,
            json!({"command": "set_codes", "units": [second], "add": [b.fear], "remove": [b.joy]}),
        );
        let why = refused(&zip(&x), &zip(&y));
        assert!(
            why.contains("\"Olga\"") && why.contains("under their own name"),
            "{why}"
        );
    }
    // The later one wrote over all that the earlier one did, so it looks complete.
    let (mut x, mut y) = (resume(&b.zip, &b.owner), resume(&b.zip, &b.owner));
    apply(&mut x, 60, "u2", &b.fear);
    apply(&mut x, 70, "u3", &b.fear);
    apply(&mut y, 65, "u2", &b.joy);
    apply(&mut y, 75, "u3", &b.joy);
    assert!(refused(&zip(&x), &zip(&y)).contains("went on separately"));
}

#[test]
fn another_dataset_is_refused() {
    let b = base();
    let mut ann = join(&b.zip, "Ann", 100);
    apply(&mut ann, 110, "u1", &b.joy);
    let with = |fields: &[&str], rows: &[(&str, &str)]| {
        let rows = rows
            .iter()
            .map(|(id, v)| ((*id).to_owned(), vec![(*v).to_owned(); fields.len()]));
        let (p, u) = project_files_with(fields, rows);
        zip(&Session::open(&p, &u).unwrap())
    };
    let same = [
        ("u1", "text of u1"),
        ("u2", "text of u2"),
        ("u3", "text of u3"),
        ("u4", "text of u4"),
    ];
    let mut other = same;
    other[2].1 = "another text";
    let mut turned = same;
    turned.reverse();
    for (data, why) in [
        (with(&["text", "age"], &same), "only in B.zip: \"age\""),
        (with(&["text"], &same[..3]), "only in A.zip: \"u4\""),
        (with(&["text"], &other), "data is not the same: \"u3\""),
        (with(&["text"], &turned), "units are in a different order"),
    ] {
        let message = refused(&zip(&ann), &data);
        assert!(message.contains(why), "{message}");
    }
}

#[test]
fn two_projects_made_separately_are_refused() {
    let b = base();
    let mut ann = join(&b.zip, "Ann", 100);
    apply(&mut ann, 110, "u1", &b.joy);
    let (p, u) = project_files();
    let change = |bytes: &[u8]| {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        text.replace("p_0000000001", "p_0000000002").into_bytes()
    };
    let other = zip(&Session::open(&change(&p), &change(&u)).unwrap());
    let why = refused(&zip(&ann), &other);
    assert!(why.contains("two projects, not two copies of one"), "{why}");
    assert!(why.contains("p_0000000002"), "{why}");

    for (member, value, what) in [
        (
            "name",
            json!("Other"),
            "called \"Test\" in A.zip and \"Other\" in B.zip",
        ),
        ("created", json!(2), "how the project was made"),
    ] {
        let other = edited(&b.zip, "project.json", |v| v[member] = value.clone());
        let why = refused(&zip(&ann), &other);
        assert!(why.contains(what), "{why}");
    }
}

#[test]
fn a_different_structure_is_refused() {
    let b = base();
    let mut bob = join(&b.zip, "Bob", 100);
    apply(&mut bob, 110, "u2", &b.joy);
    let bob = zip(&bob);
    let setup = |change: Value| {
        let s = open(&b.zip);
        let mut setup = serde_json::to_value(s.setup().0).unwrap();
        for (part, value) in change.as_object().unwrap() {
            setup[part] = value.clone();
        }
        json!({"command": "put_setup", "setup": setup})
    };
    for (command, why) in [
        (
            json!({"command": "edit_node", "id": b.joy, "name": "Delight"}),
            "The code \"Joy\" of B.zip would be renamed \"Delight\".",
        ),
        (
            json!({"command": "edit_node", "id": b.joy, "description": "Glad"}),
            "The code \"Joy\" of B.zip would get another description.",
        ),
        (
            json!({"command": "edit_node", "id": b.group, "color": "#2ec27e"}),
            "The group \"Affect\" of B.zip would get another color.",
        ),
        (
            json!({"command": "move_node", "id": b.joy}),
            "The code \"Joy\" of B.zip would move to the top level.",
        ),
        (
            json!({"command": "delete_node", "id": b.joy}),
            "The code \"Joy\" of B.zip would be deleted.",
        ),
        (
            json!({"command": "merge_code", "from": b.joy, "into": b.fear}),
            "The code \"Joy\" of B.zip would be merged into \"Fear\".",
        ),
        (
            setup(json!({"page_size": 77, "group_by": ["text"]})),
            "not the same as in B.zip: grouping, page size.",
        ),
        (
            setup(json!({"order": {"kind": "shuffled", "seed": 5}, "layout": "table"})),
            "not the same as in B.zip: order, layout.",
        ),
        (
            setup(json!({"filters": [{"kind": "disagreement"}]})),
            "not the same as in B.zip: starting filters.",
        ),
    ] {
        let mut ann = join(&b.zip, "Ann", 100);
        run(&mut ann, 120, command);
        let message = refused(&zip(&ann), &bob);
        assert!(message.contains(why), "{message}");
    }
}

#[test]
fn a_change_that_both_made_is_no_difference() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    for (s, t) in [(&mut ann, 120), (&mut bob, 130)] {
        run(
            s,
            t,
            json!({"command": "edit_node", "id": b.joy, "name": "Delight"}),
        );
    }
    assert!(merge(&zip(&ann), &zip(&bob)).is_ok());
}

#[test]
fn a_deleted_code_is_refused_with_what_hangs_on_it() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    run(
        &mut ann,
        120,
        json!({"command": "delete_node", "id": b.fear}),
    );
    apply(&mut bob, 110, "u2", &b.fear);
    let why = refused(&zip(&ann), &zip(&bob));
    assert!(why.contains("\"Fear\" of B.zip would be deleted"), "{why}");
    assert!(
        why.contains("codes that \"Bob\" applied in B.zip would not stay"),
        "{why}"
    );
}

#[test]
fn two_different_consensuses_are_refused() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    for (s, t, code) in [(&mut ann, 120, &b.joy), (&mut bob, 130, &b.fear)] {
        run(
            s,
            t,
            json!({"command": "set_consensus", "units": ["u2"], "codes": [code]}),
        );
    }
    let why = refused(&zip(&ann), &zip(&bob));
    assert!(
        why.contains("The consensus of A.zip would change for units \"u2\"."),
        "{why}"
    );
}

#[test]
fn new_codes_of_the_same_name_are_refused() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    create(&mut ann, 120, "code", "Calm", None);
    create(&mut ann, 121, "code", "Order", None);
    create(&mut bob, 130, "code", " calm", None);
    // A group and a code can share a name.
    create(&mut bob, 131, "group", "Order", None);
    let why = refused(&zip(&ann), &zip(&bob));
    assert!(why.contains("a new code called \"Calm\""), "{why}");
    assert_eq!(why.matches('•').count(), 1, "{why}");
}

#[test]
fn another_order_is_only_said() {
    let b = base();
    let (mut ann, mut bob) = (join(&b.zip, "Ann", 100), join(&b.zip, "Bob", 100));
    run(
        &mut ann,
        120,
        json!({"command": "move_node", "id": b.fear, "parent": b.group, "before": b.joy}),
    );
    apply(&mut bob, 110, "u2", &b.fear);
    let merged = merge(&zip(&ann), &zip(&bob)).unwrap();
    assert_eq!(
        merged.report.notes,
        ["Some codes or groups are in another order than in B.zip."]
    );
}

#[test]
fn a_file_that_adds_nothing_is_refused() {
    let b = base();
    let mut ann = join(&b.zip, "Ann", 100);
    apply(&mut ann, 110, "u1", &b.joy);
    for (x, y) in [(zip(&ann), zip(&ann)), (zip(&ann), b.zip.clone())] {
        let why = refused(&x, &y);
        assert!(why.contains("is already in"), "{why}");
    }
}

#[test]
fn files_are_told_apart_and_a_bad_one_is_named() {
    let b = base();
    let same = |x: &[u8], y: &[u8]| {
        let named = |bytes| NamedBundle {
            name: "study.zip",
            bytes,
        };
        combine(named(x), named(y)).unwrap_err().message
    };
    let why = same(&b.zip, &b.zip);
    assert!(
        why.contains("study.zip (first)") && why.contains("study.zip (second)"),
        "{why}"
    );
    let why = same(&b.zip, b"no zip");
    assert!(
        why.starts_with("study.zip (second): not a readable"),
        "{why}"
    );

    // One damaged coder file refuses everything, instead of leaving that coder out.
    let path = format!("coders/{}", b.owner.file_name());
    let newer = edited(&b.zip, &path, |v| v["version"] = json!("99.0"));
    let e = merge(&newer, &b.zip).unwrap_err();
    assert_eq!(e.code, ErrorCode::NewerVersion);
    assert!(e.message.starts_with("A.zip: coders/olga-"), "{e}");
}

#[test]
fn a_long_list_of_reasons_is_cut_short() {
    let (p, u) = project_files();
    let start = Session::open(&p, &u).unwrap();
    let (mut ann, mut bob) = (
        join(&zip(&start), "Ann", 100),
        join(&zip(&start), "Bob", 100),
    );
    for i in 0..25 {
        create(&mut ann, 120 + i, "code", &format!("Code {i}"), None);
        create(&mut bob, 220 + i, "code", &format!("Code {i}"), None);
    }
    let why = refused(&zip(&ann), &zip(&bob));
    assert_eq!(why.matches('•').count(), 21);
    assert!(why.ends_with("… and 5 more differences"), "{why}");
}
