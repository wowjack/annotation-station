//! Comments on units (SPEC §4.2; FORMATS §4.3, §4.7): threads one level deep, each coder's in
//! their own file, editable and deletable by their author only.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::coder;
use annotation_station_core::ids::{CoderId, CommentId};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use common::{Folder, coder as join, comments, entropy, run, unit};
use serde_json::{Value, json};

fn rejected(s: &mut Session, now: u64, json: Value) -> (ErrorCode, String) {
    let e = s
        .execute(common::command(json), now, entropy(now))
        .unwrap_err();
    (e.code, e.message)
}

fn add(s: &mut Session, now: u64, u: &str, text: &str, reply_to: Option<&str>) -> String {
    let mut c = json!({"command": "add_comment", "unit": u, "text": text});
    if let Some(r) = reply_to {
        c["reply_to"] = json!(r);
    }
    run(s, now, c).created.remove(0)
}

/// The comments on a unit as the page query lists them: (author, text, thread, deleted).
fn listed(s: &Session, u: &str) -> Vec<(String, String, Option<String>, bool)> {
    let view = json!({"filters": [], "group_by": [], "order": {"kind": "source"}, "page_size": 10});
    let q: Query =
        serde_json::from_value(json!({"query": "page", "view": view, "page": 0})).unwrap();
    let QueryResult::Page(page) = s.query(&q).unwrap() else {
        panic!()
    };
    let unit = page.units.iter().find(|x| x.id.as_str() == u).unwrap();
    unit.comments
        .iter()
        .map(|c| {
            let name = s.effective().coders[&c.coder].name.clone();
            (
                name,
                c.text.clone(),
                c.reply_to.as_ref().map(ToString::to_string),
                c.deleted,
            )
        })
        .collect()
}

#[test]
fn comments_are_threads_one_level_deep() {
    let mut f = Folder::default();
    let (mut alex, _) = join("Alex", &f, 100);
    let first = add(&mut alex, 110, "u1", "Is this [[Joy]]?", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = join("Bo", &f, 130);
    let answer = add(&mut bo, 140, "u1", "I think so.", Some(&first));
    // A reply to a reply answers the same thread.
    let again = add(&mut bo, 150, "u1", "Or not.", Some(&answer));
    let other = add(&mut bo, 160, "u1", "Something else.", None);
    f.sync(&mut bo, 170);
    f.sync(&mut alex, 180);
    let thread = Some(first.clone());
    let expected = vec![
        ("Alex".into(), "Is this [[Joy]]?".into(), None, false),
        ("Bo".into(), "I think so.".into(), thread.clone(), false),
        ("Bo".into(), "Or not.".into(), thread, false),
        ("Bo".into(), "Something else.".into(), None, false),
    ];
    assert_eq!(listed(&alex, "u1"), expected);
    assert_eq!(listed(&bo, "u1"), expected);
    assert!(listed(&bo, "u2").is_empty());
    let saved = coder::parse(&bo.own_file_bytes(), &common::project_id(), bo.dataset()).unwrap();
    assert_eq!(
        saved.units[&unit("u1")].comments[&CommentId::parse(&again).unwrap()]
            .v
            .reply_to
            .as_ref()
            .map(ToString::to_string),
        Some(first.clone())
    );

    // Nothing empty, nothing to an unknown comment, nothing on an unknown unit.
    for (bad, code) in [
        (
            json!({"command": "add_comment", "unit": "u1", "text": "  "}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "unit": "u1", "text": "x".repeat(10_001)}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "unit": "u2", "text": "x", "reply_to": first}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "unit": "u9", "text": "x"}),
            ErrorCode::UnknownUnit,
        ),
    ] {
        assert_eq!(rejected(&mut alex, 190, bad).0, code);
    }
    assert_eq!(comments(&bo, bo.identity().unwrap(), "u1").len(), 3);
    let _ = other;
}

#[test]
fn authors_edit_and_delete_their_own() {
    let mut f = Folder::default();
    let (mut alex, a) = join("Alex", &f, 100);
    let first = add(&mut alex, 110, "u1", "Frist", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = join("Bo", &f, 130);
    let reply = add(&mut bo, 140, "u1", "Typo?", Some(&first));

    // Only by their author.
    for c in [
        json!({"command": "edit_comment", "unit": "u1", "comment": first, "text": "x"}),
        json!({"command": "delete_comment", "unit": "u1", "comment": first}),
    ] {
        let (code, message) = rejected(&mut bo, 150, c);
        assert_eq!(code, ErrorCode::InvalidRequest);
        assert!(message.contains("your own"), "{message}");
    }

    run(
        &mut alex,
        200,
        json!({"command": "edit_comment", "unit": "u1", "comment": first, "text": "First"}),
    );
    f.sync(&mut alex, 210);
    f.sync(&mut bo, 220);
    let view = |s: &Session| -> Vec<(String, Option<u64>, u64)> {
        let q: Query = serde_json::from_value(json!({"query": "page", "view": {"filters": [], "group_by": [], "order": {"kind": "source"}, "page_size": 10}, "page": 0})).unwrap();
        let QueryResult::Page(page) = s.query(&q).unwrap() else {
            panic!()
        };
        page.units[0]
            .comments
            .iter()
            .map(|c| (c.text.clone(), c.edited, c.posted))
            .collect()
    };
    let shown = view(&bo);
    assert_eq!(shown[0].0, "First");
    assert_eq!(shown[0].1, Some(200), "edited, and when");
    assert_eq!(shown[0].2, 110, "posted keeps its time");
    assert_eq!(shown[1].1, None);

    // Deleted with replies, it stays as a deleted entry; without, it is gone.
    run(
        &mut alex,
        300,
        json!({"command": "delete_comment", "unit": "u1", "comment": first}),
    );
    assert!(comments(&alex, &a, "u1").is_empty());
    f.sync(&mut alex, 310);
    f.sync(&mut bo, 320);
    assert_eq!(
        listed(&bo, "u1"),
        vec![
            ("Alex".into(), String::new(), None, true),
            ("Bo".into(), "Typo?".into(), Some(first.clone()), false),
        ]
    );
    // A deleted comment cannot be answered, edited or deleted again.
    let (code, _) = rejected(
        &mut bo,
        330,
        json!({"command": "add_comment", "unit": "u1", "text": "x", "reply_to": first}),
    );
    assert_eq!(code, ErrorCode::InvalidRequest);
    let (code, _) = rejected(
        &mut alex,
        330,
        json!({"command": "delete_comment", "unit": "u1", "comment": first}),
    );
    assert_eq!(code, ErrorCode::InvalidRequest);
    run(
        &mut bo,
        340,
        json!({"command": "delete_comment", "unit": "u1", "comment": reply}),
    );
    assert!(listed(&bo, "u1").is_empty());
}

#[test]
fn two_copies_of_a_coder_keep_both_comments_and_the_later_edit() {
    let f = Folder::default();
    let (mut phone, me) = join("Cy", &f, 100);
    let first = add(&mut phone, 110, "u1", "one", None);
    let mut laptop = common::open();
    laptop.put_file("x.json", &phone.own_file_bytes(), 120);
    laptop
        .set_identity(Identity::Existing { coder: me.clone() }, 120, entropy(1))
        .unwrap();
    add(&mut phone, 200, "u1", "from the phone", None);
    add(&mut laptop, 201, "u1", "from the laptop", None);
    run(
        &mut phone,
        300,
        json!({"command": "edit_comment", "unit": "u1", "comment": first, "text": "one (phone)"}),
    );
    run(
        &mut laptop,
        310,
        json!({"command": "edit_comment", "unit": "u1", "comment": first, "text": "one (laptop)"}),
    );
    let (p, l) = (phone.own_file_bytes(), laptop.own_file_bytes());
    phone.put_file("laptop.json", &l, 400);
    laptop.put_file("phone.json", &p, 400);
    for s in [&phone, &laptop] {
        assert_eq!(
            comments(s, &me, "u1"),
            ["one (laptop)", "from the phone", "from the laptop"]
        );
    }
}

#[test]
fn a_note_of_an_older_file_is_its_coders_comment() {
    let (project, units) = common::project_files();
    let mut s = Session::open(&project, &units).unwrap();
    let id = CoderId::parse("ana-0001").unwrap();
    let old = |note: &str, t: u64| {
        format!(
            "{{\"format\": \"annotation-station/coder\", \"version\": 4, \"project\": \"{}\", \"coder\": \"ana-0001\", \"name\": {{\"t\": 5, \"v\": \"Ana\"}}, \"units\": {{\"u1\": {{\"note\": {{\"t\": {t}, \"v\": \"{note}\"}}}}, \"u2\": {{\"note\": {{\"t\": 6, \"v\": \"\"}}}}}}, \"codebooks\": {{}}}}",
            common::project_id()
        )
    };
    s.put_file("ana-0001.json", old("sarcasm?", 7).as_bytes(), 100);
    assert_eq!(comments(&s, &id, "u1"), ["sarcasm?"]);
    assert!(comments(&s, &id, "u2").is_empty(), "an empty note is none");
    // A copy read apart gives the same comment, so the later note wins as an edit would,
    // and a note emptied later is a deletion that an older copy does not undo.
    s.put_file("ana-0001 (copy).json", old("irony?", 8).as_bytes(), 100);
    assert_eq!(comments(&s, &id, "u1"), ["irony?"]);
    s.put_file("ana-0001 (emptied).json", old("", 9).as_bytes(), 100);
    assert!(comments(&s, &id, "u1").is_empty());
    let made = coder::note_comment(&id, &unit("u1"));
    assert_eq!(made, coder::note_comment(&id, &unit("u1")));
    assert_ne!(made, coder::note_comment(&id, &unit("u2")));

    // Version 5 has comments, not notes; version 4 has notes, not comments.
    let five = old("x", 7).replace("\"version\": 4", "\"version\": 5");
    let e = coder::parse(five.as_bytes(), &common::project_id(), s.dataset()).unwrap_err();
    assert!(e.message.contains("note"), "{}", e.message);

    // Written again, it is a comment.
    s.set_identity(Identity::Existing { coder: id.clone() }, 200, entropy(2))
        .unwrap();
    let written = String::from_utf8(s.own_file_bytes()).unwrap();
    assert!(written.contains("\"version\": \"2.0\","), "{written}");
    assert!(written.contains("\"comments\":{"), "{written}");
    assert!(!written.contains("\"note\""), "{written}");
}
