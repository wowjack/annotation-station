//! Comments on units, codes and groups (SPEC §4.2, §5.8; FORMATS §4.3): threads one level deep,
//! each coder's in their own file, editable and deletable by their author only.

use crate::common;
use crate::common::pair::{Copies, codes, comment, create, merge, on_node};
use crate::common::{Pool, ask, coder as join, comments, entropy, run, unit};
use annotation_station_core::error::ErrorCode;
use annotation_station_core::format::coder;
use annotation_station_core::ids::{CodebookId, CommentId, NodeId};
use annotation_station_core::incoming::{About, Choice, Incoming, Section, Which};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::Session;
use serde_json::{Value, json};

fn rejected(s: &mut Session, now: u64, json: Value) -> (ErrorCode, String) {
    let e = s
        .execute(common::command(json), now, entropy(now))
        .unwrap_err();
    (e.code, e.message)
}

fn add(s: &mut Session, now: u64, u: &str, text: &str, reply_to: Option<&str>) -> String {
    let mut c = json!({"command": "add_comment", "on": {"kind": "unit", "unit": u}, "text": text});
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
    let mut f = Pool::default();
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
    let data = &bo.project().data;
    let saved = coder::parse(&common::own_bytes(&bo), &common::project_id(), data).unwrap();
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
            json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "  "}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "x".repeat(10_001)}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u2"}, "text": "x", "reply_to": first}),
            ErrorCode::InvalidRequest,
        ),
        (
            json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u9"}, "text": "x"}),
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
    let mut f = Pool::default();
    let (mut alex, a) = join("Alex", &f, 100);
    let first = add(&mut alex, 110, "u1", "Frist", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = join("Bo", &f, 130);
    let reply = add(&mut bo, 140, "u1", "Typo?", Some(&first));

    // Only by their author.
    for c in [
        json!({"command": "edit_comment", "comment": first, "text": "x"}),
        json!({"command": "delete_comment", "comment": first}),
    ] {
        let (code, message) = rejected(&mut bo, 150, c);
        assert_eq!(code, ErrorCode::InvalidRequest);
        assert!(message.contains("your own"), "{message}");
    }

    run(
        &mut alex,
        200,
        json!({"command": "edit_comment", "comment": first, "text": "First"}),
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
        json!({"command": "delete_comment", "comment": first}),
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
        json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "x", "reply_to": first}),
    );
    assert_eq!(code, ErrorCode::InvalidRequest);
    let (code, _) = rejected(
        &mut alex,
        330,
        json!({"command": "delete_comment", "comment": first}),
    );
    assert_eq!(code, ErrorCode::InvalidRequest);
    run(
        &mut bo,
        340,
        json!({"command": "delete_comment", "comment": reply}),
    );
    assert!(listed(&bo, "u1").is_empty());
}

#[test]
fn two_copies_of_a_coder_keep_both_comments_and_the_later_edit() {
    let f = Pool::default();
    let (mut phone, me) = join("Cy", &f, 100);
    let first = add(&mut phone, 110, "u1", "one", None);
    let mut laptop = phone.clone();
    add(&mut phone, 200, "u1", "from the phone", None);
    add(&mut laptop, 201, "u1", "from the laptop", None);
    run(
        &mut phone,
        300,
        json!({"command": "edit_comment", "comment": first, "text": "one (phone)"}),
    );
    run(
        &mut laptop,
        310,
        json!({"command": "edit_comment", "comment": first, "text": "one (laptop)"}),
    );
    let mut f = Pool::default();
    f.sync(&mut phone, 400);
    f.sync(&mut laptop, 400);
    f.sync(&mut phone, 400);
    for s in [&phone, &laptop] {
        assert_eq!(
            comments(s, &me, "u1"),
            ["one (laptop)", "from the phone", "from the laptop"]
        );
    }
}

/// The comments on a code or group as they are listed: by whom, what they say, and whether they
/// are an answer. If one was written about something else that is merged into it, also about what.
fn about(c: &Copies, who: &str, node: &str) -> Vec<Value> {
    let query = json!({"query": "node_comments", "id": c.id(node)});
    let info = c.read(&ask(c.s(who), query));
    assert_eq!(info["node"]["id"], node);
    let all = info["comments"].as_array().unwrap().iter();
    all.map(|comment| {
        let answer = !comment["reply_to"].is_null();
        let mut out = json!([comment["coder"], comment["text"], answer]);
        if !comment["about"].is_null() {
            assert!(comment["about"]["id"].is_string());
            out.as_array_mut()
                .unwrap()
                .push(comment["about"]["name"].clone());
        }
        out
    })
    .collect()
}

fn answer(node: &str, to: &str, text: &str, called: &str) -> Value {
    let mut json = comment(node, text, called);
    json["reply_to"] = json!(to);
    json
}

#[test]
fn a_code_is_discussed_as_a_unit_is() {
    let mut c = Copies::new();
    c.act("ana", &comment("$joy", "Also relief?", "first"));
    c.act("ana", &comment("$affect", "Is this too broad?", "group"));
    c.merge("bo", "ana");
    c.act("bo", &answer("$joy", "$first", "I would say so.", "second"));
    c.act("bo", &comment("$joy", "And pride?", "third"));
    c.merge("ana", "bo");
    c.act(
        "ana",
        &answer("$joy", "$second", "Then I describe it so.", "fourth"),
    );
    let thread = [
        json!(["$ana", "Also relief?", false]),
        json!(["$bo", "I would say so.", true]),
        json!(["$ana", "Then I describe it so.", true]),
        json!(["$bo", "And pride?", false]),
    ];
    assert_eq!(about(&c, "ana", "$joy"), thread);
    assert_eq!(
        about(&c, "ana", "$affect"),
        [json!(["$ana", "Is this too broad?", false])]
    );
    assert_eq!(about(&c, "ana", "$fear"), [json!(null); 0]);

    // Everybody changes only their own.
    let change = json!({"command": "edit_comment", "comment": "$third", "text": "x"});
    let error = |c: &Copies, json: &Value| rejected(&mut c.s("ana").clone(), 1000, c.fill(json));
    assert!(error(&c, &change).1.contains("your own"));
    c.act("bo", &change);
    c.act(
        "bo",
        &json!({"command": "delete_comment", "comment": "$second"}),
    );
    c.merge("ana", "bo");
    let texts = about(&c, "ana", "$joy").into_iter().map(|c| c[1].clone());
    assert_eq!(
        json!(texts.collect::<Vec<_>>()),
        json!(["Also relief?", "Then I describe it so.", "x"])
    );

    // There has to be something that is discussed.
    let nowhere = json!({"command": "add_comment", "on": {"kind": "node", "node": "c_0000000009"}, "text": "x"});
    assert!(
        error(&c, &nowhere)
            .1
            .contains("there is no c_0000000009 in this codebook")
    );
    let ask_about = Query::NodeComments {
        id: NodeId::parse("c_0000000009").unwrap(),
    };
    assert_eq!(
        c.s("ana").query(&ask_about).unwrap_err().code,
        ErrorCode::InvalidRequest
    );
    let of_another = json!({"command": "add_comment", "on": {"kind": "node", "node": "$fear"}, "text": "x", "reply_to": "$first"});
    assert_eq!(error(&c, &of_another).0, ErrorCode::InvalidRequest);
}

#[test]
fn what_was_said_about_a_code_stays_with_it() {
    let mut c = Copies::new();
    c.act("ana", &comment("$fear", "Or anxiety?", "of_fear"));
    c.act("ana", &comment("$joy", "Also relief?", "of_joy"));
    let of_fear = json!(["$ana", "Or anxiety?", false]);
    // In one of the lists of a codebook.
    let count = |c: &Copies, list: &str, node: &str| {
        let book = c.read(&ask(c.s("ana"), json!({"query": "codebook"})));
        let all = book[list].as_array().unwrap();
        let is_it = |entry: &&Value| entry["id"] == node || entry["node"]["id"] == node;
        all.iter().find(is_it).unwrap()["comments"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(
        (count(&c, "tree", "$fear"), count(&c, "tree", "$joy")),
        (1, 1)
    );

    // With the code that it is merged into, and by itself.
    c.act("ana", &merge("$fear", "$joy"));
    let both = [
        json!(["$ana", "Or anxiety?", false, "Fear"]),
        json!(["$ana", "Also relief?", false]),
    ];
    assert_eq!(about(&c, "ana", "$joy"), both);
    assert_eq!(about(&c, "ana", "$fear"), [of_fear]);
    assert_eq!(
        (count(&c, "tree", "$joy"), count(&c, "merged", "$fear")),
        (2, 1)
    );
    // An answer is about what the comment was about.
    c.act("ana", &answer("$joy", "$of_fear", "x", "none"));
    c.act("ana", &comment("$joy", "Then both.", "both"));
    assert_eq!(about(&c, "ana", "$fear").len(), 2);
    c.act("ana", &on_node("unmerge_node", "$fear"));
    let texts = |all: Vec<Value>| {
        all.iter()
            .map(|c| c[1].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(texts(about(&c, "ana", "$fear")), ["Or anxiety?", "x"]);
    assert_eq!(
        texts(about(&c, "ana", "$joy")),
        ["Also relief?", "Then both."]
    );

    // In the trash, where one can still ask why.
    c.act("ana", &on_node("delete_node", "$joy"));
    c.act("ana", &comment("$joy", "Never used.", "why"));
    assert_eq!(count(&c, "trash", "$joy"), 3);
    assert_eq!(
        texts(about(&c, "ana", "$joy")).pop().unwrap(),
        "Never used."
    );
    c.act("ana", &on_node("restore_node", "$joy"));
    assert_eq!(count(&c, "tree", "$joy"), 3);

    // In every codebook that has it, also a locked one.
    let book = "b_0000000000";
    c.act(
        "ana",
        &json!({"command": "create_codebook", "name": "Next", "from": book, "as": "next"}),
    );
    c.act(
        "ana",
        &json!({"command": "create_codebook", "name": "Empty", "as": "empty"}),
    );
    c.act(
        "ana",
        &json!({"command": "lock_codebook", "codebook": book, "locked": true}),
    );
    c.act("ana", &comment("$joy", "In the final version?", "locked"));
    assert_eq!(count(&c, "tree", "$joy"), 4);
    let mut look_at = |name: &str| {
        let book = CodebookId::parse(c.id(name)).unwrap();
        c.of.get_mut("ana")
            .unwrap()
            .set_viewing(Some(book))
            .unwrap();
        c.clone()
    };
    assert_eq!(count(&look_at("$next"), "tree", "$joy"), 4);
    let none = ask(look_at("$empty").s("ana"), json!({"query": "codebook"}))["tree"].clone();
    assert_eq!(none, json!([]));
}

#[test]
fn a_comment_on_a_code_can_come_in_or_not() {
    let mut c = Copies::new();
    c.act("bo", &create("code", "Calm", Some("$affect"), "calm"));
    c.act("bo", &comment("$calm", "Which we lacked.", "new"));
    c.act("bo", &comment("$joy", "Also relief?", "of_joy"));
    c.act("bo", &comment("$fear", "I do not need this.", "of_fear"));
    c.act("bo", &on_node("delete_node", "$fear"));
    c.act("bo", &comment("$other", "What is this for?", "of_other"));
    c.act("bo", &codes("u2", &["$calm"]));
    let mut taken = c.open("ana", "bo");
    let shown = |taken: &Incoming, about: Value| {
        let about: About = serde_json::from_value(c.fill(&about)).unwrap();
        let detail = taken.detail(&about).unwrap();
        c.read(&serde_json::to_value(detail).unwrap())
    };
    let texts = |detail: &Value| -> Vec<String> {
        let comments = detail["comments"].as_array().unwrap().iter();
        comments
            .map(|c| c["text"].as_str().unwrap().to_owned())
            .collect()
    };
    // Beside what is changed about a code stands what was said about it, also if it is deleted.
    let gone =
        json!({"about": "node", "codebook": "b_0000000000", "node": "$fear", "part": "deleted"});
    assert_eq!(texts(&shown(&taken, gone)), ["I do not need this."]);
    let new = json!({"about": "new_node", "codebook": "b_0000000000", "node": "$calm"});
    assert_eq!(texts(&shown(&taken, new)), ["Which we lacked."]);
    let mut merged = c.clone();
    merged.act("bo", &merge("$other", "$joy"));
    merged.act(
        "bo",
        &json!({"command": "edit_node", "id": "$joy", "name": "Delight"}),
    );
    let renamed =
        json!({"about": "node", "codebook": "b_0000000000", "node": "$joy", "part": "name"});
    let detail = shown(&merged.open("ana", "bo"), renamed);
    assert_eq!(texts(&detail), ["Also relief?", "What is this for?"]);
    assert_eq!(detail["comments"][0]["about"], json!(null));
    assert_eq!(detail["comments"][1]["about"]["name"], "Other");

    assert_eq!(taken.overview(0).all.changes, 7);
    let all = Which::All {
        section: Some(Section::Comments),
        by: None,
        asked: false,
    };
    taken.decide([all], Some(Choice::Leave {}));
    c.finish("ana", &taken);
    assert_eq!(about(&c, "ana", "$joy"), [json!(null); 0]);
    let list =
        c.read(&ask(c.s("ana"), json!({"query": "left_out"})))["entries"][0]["what"]["comments"]
            .clone();
    let mut listed: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|c| json!([c["node"]["name"], c["text"]]))
        .collect();
    listed.sort_by_key(ToString::to_string);
    let expected = [
        json!(["Calm", "Which we lacked."]),
        json!(["Fear", "I do not need this."]),
        json!(["Joy", "Also relief?"]),
        json!(["Other", "What is this for?"]),
    ];
    assert_eq!(listed, expected);
    let back = json!({"command": "bring_back", "what": {"kind": "comments", "coder": "$bo", "comments": ["$of_joy"]}});
    c.act("ana", &back);
    assert_eq!(
        about(&c, "ana", "$joy"),
        [json!(["$bo", "Also relief?", false])]
    );
}

/// What only this session's coder wrote, as if nobody else's file had come along.
fn only(s: &Session) -> Pool {
    let doc = s.own_document().unwrap();
    Pool([(doc.coder.clone(), doc.clone())].into())
}

/// The texts of a unit's comments, and which one's thread each is in.
fn threads(s: &Session, u: &str) -> Vec<(String, Option<String>)> {
    let page = ask(
        s,
        json!({"query": "page", "view": common::view(json!([])), "page": 0}),
    );
    let units = page["units"].as_array().unwrap();
    let unit = units.iter().find(|x| x["id"] == u).unwrap();
    let all = unit["comments"].as_array().unwrap();
    let text = |id: &Value| all.iter().find(|c| &c["id"] == id).unwrap()["text"].clone();
    let string = |v: Value| v.as_str().unwrap().to_owned();
    all.iter()
        .map(|c| {
            let thread = (!c["reply_to"].is_null()).then(|| string(text(&c["reply_to"])));
            (string(c["text"].clone()), thread)
        })
        .collect()
}

/// Whoever answers without the file in which the thread starts takes an answer for its start.
#[test]
fn an_answer_is_in_the_thread_however_far_from_its_start() {
    let mut all = Pool::default();
    let mut last: Option<(Pool, String)> = None;
    let mut session = None;
    for (n, name) in ["Ana", "Bo", "Cy", "Di", "Ed"].iter().enumerate() {
        let now = 100 * (n as u64 + 1);
        let none = Pool::default();
        let (mut s, _) = join(name, last.as_ref().map_or(&none, |(pool, _)| pool), now);
        let to = last.as_ref().map(|(_, id)| id.as_str());
        let id = add(&mut s, now + 10, "u1", name, to);
        last = Some((only(&s), id));
        all.0.extend(only(&s).0);
        session = Some(s);
    }
    let mut s = session.unwrap();
    all.load(&mut s, 1000);
    let in_ana = |text: &str| (text.to_owned(), Some("Ana".to_owned()));
    let mut expected = vec![("Ana".to_owned(), None)];
    expected.extend(["Bo", "Cy", "Di", "Ed"].map(in_ana));
    assert_eq!(threads(&s, "u1"), expected);
    // An answer to the last one belongs to the thread, too.
    let (_, last) = last.unwrap();
    add(&mut s, 1010, "u1", "Thanks", Some(&last));
    assert_eq!(
        threads(&s, "u1").last(),
        Some(&("Thanks".into(), Some("Ana".into())))
    );
}

/// No app writes that, but a file can say it.
#[test]
fn comments_that_answer_each_other_in_a_circle_are_all_shown() {
    let (mut s, me) = join("Ana", &Pool::default(), 100);
    let texts = ["one", "two", "three", "four"];
    let ids = [110, 120, 130, 140].map(|t| {
        let text = texts[(t as usize - 110) / 10];
        CommentId::parse(&add(&mut s, t, "u1", text, None)).unwrap()
    });
    // 3 → 2 → 1 → 3, and 4 → 3
    let circle = |answers: &[(usize, usize)]| {
        let mut pool = only(&s);
        let regs = pool.0.get_mut(&me).unwrap().units.get_mut(&unit("u1"));
        let comments = &mut regs.unwrap().comments;
        for (from, to) in answers {
            comments.get_mut(&ids[*from]).unwrap().v.reply_to = Some(ids[*to].clone());
        }
        let (mut s, _) = join("Bo", &Pool::default(), 200);
        pool.load(&mut s, 210);
        threads(&s, "u1")
    };
    let in_one = |text: &str| (text.to_owned(), Some("one".to_owned()));
    let expected = [
        ("one".to_owned(), None),
        in_one("two"),
        in_one("three"),
        in_one("four"),
    ];
    assert_eq!(circle(&[(2, 1), (1, 0), (0, 2), (3, 2)]), expected);
    let two = [
        &expected[..2],
        &[
            ("three".into(), None),
            ("four".into(), Some("three".into())),
        ],
    ];
    assert_eq!(circle(&[(1, 0), (0, 1), (3, 2)]), two.concat());
}
