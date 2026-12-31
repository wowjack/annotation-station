//! Work and data that do not count (SPEC §3.7; FORMATS §5.11 and §5.12): what is left out is
//! nowhere to be seen but in the list of it, and comes back as it was.

use crate::common;
use crate::common::{
    Pool, ask, batch, coder as join, command, create, entropy, page, project_from, run, view,
};
use annotation_station_core::export::{ExportRequest, bundle};
use annotation_station_core::ids::{CoderId, NodeId};
use annotation_station_core::session::{Identity, Session};
use serde_json::{Value, json};

fn export(s: &Session, request: Value) -> Vec<u8> {
    let request: ExportRequest = serde_json::from_value(request).unwrap();
    s.export(&request).unwrap().bytes
}

/// Everything there is to see of a project, but for what is left out.
fn seen(s: &Session) -> Value {
    let all = json!({"kind": "all"});
    let mut project = ask(s, json!({"query": "project"}));
    project["coders"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .for_each(|c| {
            c.as_object_mut().unwrap().remove("left_out").unwrap();
        });
    let texts = [
        json!({"export": "codes"}),
        json!({"export": "summary", "scope": all, "source": "consensus"}),
    ];
    json!([
        project,
        page(s),
        ask(s, json!({"query": "codebook"})),
        ask(
            s,
            json!({"query": "compare", "view": view(json!([])), "scope": all, "show": "all", "page": 0})
        ),
        texts.map(|t| String::from_utf8(export(s, t)).unwrap()),
    ])
}

fn leave_out(s: &mut Session, now: u64, what: &Value) -> usize {
    run(s, now, json!({"command": "leave_out", "what": what})).affected
}

fn bring_back(s: &mut Session, now: u64, what: &Value) -> usize {
    run(s, now, json!({"command": "bring_back", "what": what})).affected
}

fn refused(s: &mut Session, now: u64, json: Value) -> String {
    let before = s.revision();
    let error = s.execute(command(json), now, entropy(now)).unwrap_err();
    assert_eq!(s.revision(), before);
    error.message
}

/// The list of what is left out, without what the interface does not need to be told apart.
fn list(s: &Session) -> Value {
    ask(s, json!({"query": "left_out"}))["entries"].clone()
}

/// How many codings are left out of whose work.
fn counts(s: &Session) -> Value {
    ask(s, json!({"query": "left_out_in", "scope": {"kind": "all"}}))["codings"].clone()
}

struct Team {
    pool: Pool,
    ana: Session,
    bo: Session,
    ids: [CoderId; 2],
    joy: NodeId,
    fear: NodeId,
}

/// Ana and Bo coded u1 and u2; Bo flagged u1, and both talk about it. Nothing applies to u3 for
/// Bo. The project has two batches: u3 is in both, and only the second one has u4.
fn team() -> Team {
    let rows = |units: &[&str], n: u64| {
        let rows = units
            .iter()
            .map(|u| ((*u).to_owned(), vec![format!("{u} in {n}")]));
        rows.collect::<Vec<_>>()
    };
    let project = project_from(vec![
        batch(1, &["text"], rows(&["u1", "u2", "u3"], 1).into_iter()),
        batch(2, &["text"], rows(&["u3", "u4"], 2).into_iter()),
    ]);
    let mut pool = Pool::default();
    let start = |name: &str, pool: &Pool, now: u64| {
        let mut s = Session::new(project.clone(), now);
        pool.load(&mut s, now);
        let id = s.set_identity(Identity::New { name: name.into() }, now, entropy(now));
        (s, id.unwrap())
    };
    let (mut ana, ana_id) = start("Ana", &pool, 100);
    let joy = create(&mut ana, 101, "code", "Joy", None);
    let fear = create(&mut ana, 102, "code", "Fear", None);
    code(&mut ana, 110, &["u1", "u2"], &joy);
    let asked =
        json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Is it?"});
    let asked = run(&mut ana, 111, asked).created.remove(0);
    pool.sync(&mut ana, 120);
    let (mut bo, bo_id) = start("Bo", &pool, 130);
    code(&mut bo, 140, &["u1"], &joy);
    code(&mut bo, 141, &["u2"], &fear);
    run(
        &mut bo,
        142,
        json!({"command": "set_nothing_applies", "units": ["u3"], "on": true}),
    );
    run(
        &mut bo,
        143,
        json!({"command": "set_flag", "unit": "u1", "on": true}),
    );
    let answer = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "It is.", "reply_to": asked});
    run(&mut bo, 144, answer);
    run(
        &mut bo,
        145,
        json!({"command": "set_consensus", "units": ["u1"], "codes": [joy]}),
    );
    pool.sync(&mut bo, 150);
    pool.sync(&mut ana, 160);
    Team {
        pool,
        ana,
        bo,
        ids: [ana_id, bo_id],
        joy,
        fear,
    }
}

fn code(s: &mut Session, now: u64, units: &[&str], code: &NodeId) {
    run(
        s,
        now,
        json!({"command": "set_codes", "units": units, "add": [code]}),
    );
}

#[test]
fn it_is_nowhere_to_be_seen_and_comes_back_as_it_was() {
    let t = team();
    let [ana, bo] = &t.ids;
    let mut s = t.ana.clone();
    let answer = page(&s)[0]["comments"][1]["id"].clone();
    let before = seen(&s);
    let files = export(&s, common::bundle_at(1));
    let kinds = [
        (json!({"kind": "coder", "coder": bo}), 4), // three units and a comment
        (json!({"kind": "coder", "coder": ana}), 3),
        (
            json!({"kind": "codings", "coder": bo, "units": ["u1", "u3", "u4"]}),
            2,
        ),
        (
            json!({"kind": "comments", "coder": bo, "comments": [answer]}),
            1,
        ),
        (json!({"kind": "units", "units": ["u1", "u4"]}), 2),
        (json!({"kind": "batch", "batch": "d_0000000002"}), 2),
    ];
    for (now, (what, affected)) in (200..).step_by(10).zip(kinds) {
        assert_eq!(leave_out(&mut s, now, &what), affected, "{what}");
        let without = seen(&s);
        assert_ne!(without, before, "{what}");
        assert_eq!(list(&s).as_array().unwrap().len(), 1, "{what}");
        assert_eq!(list(&s)[0]["decided"], json!({"t": now, "by": ana}));
        assert_eq!(list(&s)[0]["what"]["kind"], what["kind"]);
        // Doing it again changes nothing, and nobody else's file is touched.
        let revision = s.revision();
        assert_eq!(leave_out(&mut s, now + 1, &what), 0, "{what}");
        assert_eq!(s.revision(), revision);
        assert_eq!(s.project().coders[bo], t.ana.project().coders[bo]);
        // It is still in the file one sends on, and so is that it is left out.
        let sent = bundle::unpack(&export(&s, common::bundle_at(1))).unwrap();
        let mut again = Session::new(sent.project, 1000);
        again
            .set_identity(
                Identity::Existing {
                    coder: ana.clone(),
                    copy: None,
                },
                1000,
                entropy(1000),
            )
            .unwrap();
        assert_eq!(seen(&again), without, "{what}");
        assert_eq!(bring_back(&mut again, 1001, &what), affected, "{what}");
        assert_eq!(seen(&again), before, "{what}");

        assert_eq!(bring_back(&mut s, now + 2, &what), affected, "{what}");
        assert_eq!(seen(&s), before, "{what}");
        assert_eq!(list(&s), json!([]), "{what}");
        assert_eq!(bring_back(&mut s, now + 3, &what), 0, "{what}");
    }
    assert_ne!(export(&s, common::bundle_at(1)), files);
}

/// Alex left out the coding she knew: when its coder changes it, it counts again.
#[test]
fn a_coding_counts_again_when_its_coder_changes_it() {
    let mut t = team();
    let bo = &t.ids[1];
    let what = json!({"kind": "codings", "coder": bo, "units": ["u1", "u2"]});
    // Bo goes on without knowing about it.
    leave_out(&mut t.ana, 200, &what);
    assert_eq!(counts(&t.ana), json!({bo.as_str(): 2}));
    code(&mut t.bo, 210, &["u1"], &t.fear);
    t.pool.sync(&mut t.bo, 220);
    t.pool.sync(&mut t.ana, 230);
    let shown = page(&t.ana);
    assert_eq!(shown[0]["codes"][bo.as_str()].as_array().unwrap().len(), 2);
    // The flag is as old as it was, so it stays out.
    assert_eq!(shown[0]["flagged_by"], json!([]));
    assert_eq!(shown[1]["codes"][bo.as_str()], Value::Null);
    assert_eq!(counts(&t.ana), json!({bo.as_str(): 1}));
    let units = &list(&t.ana)[0]["what"]["units"];
    let flag =
        json!({"unit": "u1", "codes": null, "codebook": null, "flagged": true, "withheld": false});
    assert_eq!(units[0], flag);
    assert_eq!(units[1]["codes"], json!([t.fear]));

    // Bo sees what became of theirs, and by whom.
    t.pool.sync(&mut t.bo, 240);
    let shown = page(&t.bo);
    assert_eq!(shown[0]["left_out"], Value::Null);
    let own = json!({
        "decided": {"t": 200, "by": t.ids[0]},
        "with_all": false,
        "coding": {"unit": "u2", "codes": [t.fear], "codebook": null, "flagged": false, "withheld": false},
    });
    assert_eq!(shown[1]["left_out"], own);
    assert_eq!(page(&t.ana)[1]["left_out"], Value::Null);
    // Coding the unit again starts from nothing.
    code(&mut t.bo, 250, &["u2"], &t.joy);
    assert_eq!(page(&t.bo)[1]["codes"][bo.as_str()], json!([t.joy]));
    assert_eq!(page(&t.bo)[1]["left_out"], Value::Null);
}

#[test]
fn everything_a_coder_did_is_left_out_up_to_then() {
    let mut t = team();
    let bo = t.ids[1].clone();
    let all = json!({"kind": "coder", "coder": bo});
    let one = json!({"kind": "codings", "coder": bo, "units": ["u2"]});
    leave_out(&mut t.ana, 200, &one);
    leave_out(&mut t.ana, 210, &all);
    let work = json!([{
        "decided": {"t": 210, "by": t.ids[0]},
        "what": {"kind": "coder", "coder": bo, "units": 3, "comments": 1},
    }]);
    assert_eq!(list(&t.ana), work);
    // One coding cannot come back alone, and says so.
    let error = refused(
        &mut t.ana,
        220,
        json!({"command": "bring_back", "what": one}),
    );
    assert!(error.contains("bring back all of it"), "{error}");
    // Bo is told that it is more than this coding.
    t.pool.sync(&mut t.ana, 230);
    t.pool.sync(&mut t.bo, 240);
    assert_eq!(page(&t.bo)[0]["left_out"]["with_all"], json!(true));
    // What Bo does from now on counts.
    code(&mut t.bo, 250, &["u4"], &t.joy);
    assert_eq!(page(&t.bo)[3]["codes"][bo.as_str()], json!([t.joy]));
    // What was left out by itself as well is still so once everything is back.
    bring_back(&mut t.bo, 260, &all);
    let shown = page(&t.bo);
    assert_eq!(shown[0]["codes"][bo.as_str()], json!([t.joy]));
    assert_eq!(shown[1]["codes"][bo.as_str()], Value::Null);
    assert_eq!(list(&t.bo)[0]["what"]["kind"], "codings");
}

/// A comment that is left out keeps the place of its replies, as a deleted one does.
#[test]
fn comments_that_are_left_out() {
    let t = team();
    let mut s = t.bo;
    let [ana, bo] = &t.ids;
    let comments = |s: &Session| page(s)[0]["comments"].as_array().unwrap().clone();
    let [asked, answer] = [0, 1].map(|i| comments(&s)[i]["id"].clone());
    let of =
        |coder: &CoderId, id: &Value| json!({"kind": "comments", "coder": coder, "comments": [id]});
    leave_out(&mut s, 200, &of(ana, &asked));
    let shown = comments(&s);
    assert_eq!(shown.len(), 2);
    assert_eq!(
        (&shown[0]["text"], &shown[0]["left_out"]),
        (&json!(""), &json!(true))
    );
    assert_eq!(shown[1]["reply_to"], asked);
    let on = json!({"kind": "unit", "unit": "u1"});
    let expected = json!([{"id": asked, "on": on, "node": null, "text": "Is it?"}]);
    assert_eq!(list(&s)[0]["what"]["comments"], expected);
    let answering = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "No.", "reply_to": asked});
    assert!(refused(&mut s, 210, answering).contains("to answer"));
    leave_out(&mut s, 220, &of(bo, &answer));
    assert_eq!(comments(&s), Vec::<Value>::new());
    // One that is deleted cannot be left out.
    bring_back(&mut s, 230, &of(bo, &answer));
    run(
        &mut s,
        240,
        json!({"command": "delete_comment", "comment": answer}),
    );
    let gone = json!({"command": "leave_out", "what": of(bo, &answer)});
    assert!(refused(&mut s, 250, gone).contains("there is no comment"));
}

#[test]
fn units_come_back_as_the_version_that_counted() {
    let mut s = team().ana;
    let texts = |s: &Session| -> Vec<String> {
        page(s)
            .iter()
            .map(|u| u["fields"]["text"].as_str().unwrap().to_owned())
            .collect()
    };
    let all = json!({"kind": "units", "units": ["u1", "u2", "u3", "u4"]});
    assert_eq!(texts(&s), ["u1 in 1", "u2 in 1", "u3 in 2", "u4 in 2"]);
    // Without the second batch, u3 is as the first one has it.
    let second = json!({"kind": "batch", "batch": "d_0000000002"});
    leave_out(&mut s, 200, &second);
    assert_eq!(texts(&s), ["u1 in 1", "u2 in 1", "u3 in 1"]);
    leave_out(&mut s, 210, &json!({"kind": "units", "units": ["u3"]}));
    assert_eq!(texts(&s), ["u1 in 1", "u2 in 1"]);
    let entry = json!({"kind": "units", "units": [{"id": "u3", "fields": {"text": "u3 in 1"}}]});
    assert_eq!(list(&s)[0]["what"], entry);
    // u4 has nothing to come back with, while u3 has.
    let error = refused(&mut s, 220, json!({"command": "bring_back", "what": all}));
    assert!(
        error.contains("u4 came with an import that is left out"),
        "{error}"
    );
    bring_back(&mut s, 230, &second);
    assert_eq!(texts(&s), ["u1 in 1", "u2 in 1", "u4 in 2"]);
    bring_back(&mut s, 240, &all);
    assert_eq!(texts(&s), ["u1 in 1", "u2 in 1", "u3 in 1", "u4 in 2"]);
}

#[test]
fn a_project_can_be_left_without_units() {
    let mut s = team().ana;
    for (now, batch) in [(200, "d_0000000001"), (210, "d_0000000002")] {
        leave_out(&mut s, now, &json!({"kind": "batch", "batch": batch}));
    }
    assert_eq!(page(&s), Vec::<Value>::new());
    let project = ask(&s, json!({"query": "project"}));
    assert_eq!(
        (&project["units"], &project["units_coded"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(project["fields"], json!(["text"]));
    seen(&s);
    export(&s, json!({"export": "workbook", "created_ms": 1}));
    export(&s, json!({"export": "codebook"}));
    assert_eq!(list(&s).as_array().unwrap().len(), 2);
}

/// Moving to another codebook takes along what counts, and nothing that was left out.
#[test]
fn switching_codebooks_does_not_bring_anything_back() {
    let mut t = team();
    let bo = t.ids[1].clone();
    leave_out(
        &mut t.ana,
        200,
        &json!({"kind": "codings", "coder": bo, "units": ["u1"]}),
    );
    t.pool.sync(&mut t.ana, 210);
    t.pool.sync(&mut t.bo, 220);
    let made = json!({"command": "create_codebook", "name": "Second", "from": "b_0000000000"});
    let second = run(&mut t.bo, 230, made).created.remove(0);
    run(
        &mut t.bo,
        240,
        json!({"command": "use_codebook", "codebook": second}),
    );
    let shown = page(&t.bo);
    assert_eq!(shown[0]["codes"][bo.as_str()], Value::Null);
    assert_eq!(shown[1]["codes"][bo.as_str()], json!([t.fear]));
    let original = json!({"id": "b_0000000000", "name": "Codebook"});
    let coding = json!({"unit": "u1", "codes": null, "codebook": original, "flagged": true, "withheld": false});
    assert_eq!(shown[0]["left_out"]["coding"], coding);
    // It is not one of those to look at again.
    let outdated = ask(&t.bo, json!({"query": "outdated", "unit": "u1"}));
    assert_eq!(outdated["codebook"], Value::Null);
    assert_eq!(
        ask(&t.bo, json!({"query": "project"}))["outdated"],
        json!(0)
    );
    assert_eq!(counts(&t.bo), json!({}));
}

#[test]
fn requests_are_checked() {
    let t = team();
    let mut s = t.ana;
    let bo = &t.ids[1];
    let wrong = [
        (
            json!({"kind": "coder", "coder": "nobody-0000"}),
            "no coder nobody-0000",
        ),
        (
            json!({"kind": "codings", "coder": "nobody-0000", "units": []}),
            "no coder nobody-0000",
        ),
        (
            json!({"kind": "codings", "coder": bo, "units": ["u1", "u9"]}),
            "u9",
        ),
        (
            json!({"kind": "comments", "coder": bo, "comments": ["m_0000000009"]}),
            "no comment m_0000000009",
        ),
        (json!({"kind": "units", "units": ["u1", "u9"]}), "u9"),
        (
            json!({"kind": "batch", "batch": "d_0000000009"}),
            "no import d_0000000009",
        ),
    ];
    for (what, says) in wrong {
        for command in ["leave_out", "bring_back"] {
            let error = refused(&mut s, 200, json!({"command": command, "what": what}));
            assert!(error.contains(says), "{command} {what}: {error}");
        }
    }
    // Somebody new has done nothing yet that could be left out.
    let (mut cy, id) = join("Cy", &Pool::default(), 300);
    assert_eq!(
        leave_out(&mut cy, 310, &json!({"kind": "coder", "coder": id})),
        0
    );
}

/// What shows nowhere is not left out either: codings of units that do not count, and those that
/// say nothing as their codes are deleted.
#[test]
fn only_what_counts_can_be_left_out() {
    let mut c = crate::common::pair::Copies::new();
    let bo = json!({"kind": "coder", "coder": "$bo"});
    let leave = |what: &Value| json!({"command": "leave_out", "what": what});
    let affected = |c: &crate::common::pair::Copies, what: &Value| {
        let mut ana = c.s("ana").clone();
        run(&mut ana, 9000, c.fill(&leave(what))).affected
    };
    assert_eq!(affected(&c, &bo), 1);
    let unit = json!({"kind": "units", "units": ["u1"]});
    let codings = json!({"kind": "codings", "coder": "$bo", "units": ["u1"]});
    let mut without = c.clone();
    without.act("ana", &leave(&unit));
    assert_eq!(affected(&without, &bo), 0);
    c.act("ana", &json!({"command": "delete_node", "id": "$fear"}));
    assert_eq!(affected(&c, &bo), 0);
    assert_eq!(affected(&c, &codings), 0);
}

#[test]
fn comments_on_a_unit_that_is_left_out_cannot_be_left_out() {
    let mut c = crate::common::pair::Copies::new();
    let on = json!({"kind": "unit", "unit": "u1"});
    c.act(
        "bo",
        &json!({"command": "add_comment", "on": on, "text": "Hm", "as": "hm"}),
    );
    c.merge("ana", "bo");
    c.act(
        "ana",
        &json!({"command": "leave_out", "what": {"kind": "units", "units": ["u1"]}}),
    );
    let what = json!({"kind": "comments", "coder": "$bo", "comments": ["$hm"]});
    let mut ana = c.s("ana").clone();
    for command in ["leave_out", "bring_back"] {
        let json = c.fill(&json!({"command": command, "what": what}));
        assert!(refused(&mut ana, 9000, json).contains("u1"));
    }
}

/// With every field of the project, also those that the unit's own file does not have.
#[test]
fn a_unit_that_is_left_out_has_every_field() {
    let rows = |id: &str, value: &str| [(id.to_owned(), vec![value.to_owned()])].into_iter();
    let batches = vec![
        batch(1, &["text"], rows("u1", "a")),
        batch(2, &["more"], rows("u2", "b")),
    ];
    let mut s = Session::new(project_from(batches), 1);
    let name = "Ana".into();
    s.set_identity(Identity::New { name }, 2, entropy(2))
        .unwrap();
    let fields = page(&s)[0]["fields"].clone();
    assert_eq!(fields, json!({"text": "a", "more": ""}));
    leave_out(&mut s, 10, &json!({"kind": "units", "units": ["u1"]}));
    let list = ask(&s, json!({"query": "left_out"}));
    assert_eq!(list["entries"][0]["what"]["units"][0]["fields"], fields);
}
