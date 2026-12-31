//! Coding independently (SPEC §4.11): what others said about a unit is withheld from me until I
//! have coded it. `properties.rs` tests by chance that nothing tells it.

use std::collections::BTreeMap;

use crate::common;
use crate::common::pair::{Copies, codes, on_node};
use crate::common::{ask, command, entropy, found, page, run, view};
use annotation_station_core::error::ErrorCode;
use annotation_station_core::export::ExportRequest;
use annotation_station_core::ids::CodebookId;
use annotation_station_core::incoming::{About, Choice, Incoming, Which};
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::{CodesColumn, Setup};
use serde_json::{Value, json};

const BOOK: &str = "b_0000000000";

fn set(on: bool) -> Value {
    json!({"command": "set_independent", "on": on})
}

fn nothing_applies(unit: &str) -> Value {
    json!({"command": "set_nothing_applies", "units": [unit], "on": true})
}

fn flag(unit: &str) -> Value {
    json!({"command": "set_flag", "unit": unit, "on": true})
}

fn say(unit: &str, text: &str, called: &str) -> Value {
    let on = json!({"kind": "unit", "unit": unit});
    json!({"command": "add_comment", "on": on, "text": text, "as": called})
}

fn agree(unit: &str, codes: Value) -> Value {
    json!({"command": "set_consensus", "units": [unit], "codes": codes})
}

/// Ana has coded u1 only, and Bo all but u4. They code independently, and both copies are the same.
fn team() -> Copies {
    let mut c = Copies::new();
    let bo = [
        say("u1", "Fear, I think", "one"),
        codes("u2", &["$joy"]),
        flag("u2"),
        say("u2", "Is it?", "two"),
        agree("u2", json!(["$joy"])),
        nothing_applies("u3"),
        agree("u1", json!(["$fear"])),
        flag("u1"),
    ];
    c.all_act("bo", &bo);
    c.act("ana", &set(true));
    c.in_step("ana", "bo");
    c
}

/// What the workspace shows of a unit besides its values.
fn shown(c: &Copies, who: &str, unit: usize) -> Value {
    let unit = c.read(&page(c.s(who))[unit]);
    let texts = unit["comments"].as_array().unwrap().iter();
    let texts: Vec<_> = texts.map(|c| c["text"].clone()).collect();
    json!([
        unit["codes"],
        unit["flagged_by"],
        texts,
        unit["consensus"]["codes"],
        unit["withheld"]
    ])
}

#[test]
fn the_workspace_shows_only_my_own_work() {
    let mut c = team();
    let there = |coders: usize, comments: usize, comparable: bool| json!({"coders": coders, "comments": comments, "comparable": comparable});
    let all = |c: &Copies| [0, 1, 2, 3].map(|unit| shown(c, "ana", unit));
    let independent = all(&c);
    let expected = [
        json!([{"$ana": ["$joy"]}, [], [], null, there(1, 1, true)]),
        json!([{}, [], [], null, there(1, 1, false)]),
        json!([{}, [], [], null, there(1, 0, false)]),
        json!([{}, [], [], null, there(0, 0, false)]),
    ];
    assert_eq!(independent, expected);

    // My answer to a comment that is not shown stands for itself.
    let answer = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Joy!", "reply_to": "$one"});
    c.act("ana", &answer);
    c.act("ana", &flag("u1"));
    let own = json!([{"$ana": ["$joy"]}, ["$ana"], ["Joy!"], null, there(1, 1, true)]);
    assert_eq!(shown(&c, "ana", 0), own);

    // Whether I am nobody yet makes no difference.
    c.copy("ana", "new");
    assert_eq!(
        shown(&c, "new", 0),
        json!([{}, [], [], null, there(2, 2, false)])
    );

    c.act("ana", &set(false));
    let first = json!([
        {"$ana": ["$joy"], "$bo": ["$fear"]},
        ["$ana", "$bo"],
        ["Fear, I think", "Joy!"],
        ["$fear"],
        null,
    ]);
    assert_eq!(shown(&c, "ana", 0), first);
}

#[test]
fn filters_find_only_what_is_not_withheld() {
    let c = team();
    let ana = c.s("ana");
    let find = |filter: Value| found(ana, &c.fill(&filter));
    let by = |who: &str| -> [Vec<String>; 6] {
        let has = |code: &str, has: bool| json!({"kind": "has_code", "by": who, "code": code, "has": has});
        [
            find(has("$joy", true)),
            find(has("$joy", false)),
            find(json!({"kind": "nothing_applies", "by": who})),
            find(json!({"kind": "flagged", "by": who})),
            find(json!({"kind": "coded", "by": who, "coded": true})),
            find(json!({"kind": "coded", "by": who, "coded": false})),
        ]
    };
    let units = |names: [&str; 6]| -> [Vec<String>; 6] {
        names.map(|n| n.split_whitespace().map(str::to_owned).collect())
    };
    // That somebody has coded a unit is no secret.
    assert_eq!(by("$bo"), units(["", "u1", "", "u1", "u1 u2 u3", "u4"]));
    assert_eq!(by("anyone"), units(["u1", "", "", "u1", "u1 u2 u3", "u4"]));
    assert_eq!(
        by("me"),
        units(["u1", "u2 u3 u4", "", "", "u1", "u2 u3 u4"])
    );
    let of_consensus =
        find(json!({"kind": "has_code", "by": "consensus", "code": "$fear", "has": true}));
    assert_eq!(of_consensus, ["u1"]);
    let of_consensus =
        find(json!({"kind": "has_code", "by": "consensus", "code": "$joy", "has": true}));
    assert_eq!(of_consensus, Vec::<String>::new());
    assert_eq!(find(json!({"kind": "disagreement"})), ["u1"]);
}

fn compare(s: &Session, scope: &Value) -> Value {
    let query = json!({"query": "compare", "view": view(json!([])), "scope": scope, "show": "all", "page": 0});
    ask(s, query)
}

#[test]
fn compare_lists_the_units_that_i_have_coded() {
    let mut c = team();
    let all = json!({"kind": "all"});
    let info = compare(c.s("ana"), &all);
    assert_eq!(
        json!([info["in_scope"], info["withheld"], info["total"]]),
        json!([4, 3, 1])
    );
    let unit = c.read(&info["units"][0]["unit"]);
    assert_eq!(unit["codes"], json!({"$ana": ["$joy"], "$bo": ["$fear"]}));
    assert_eq!(unit["flagged_by"], json!(["$bo"]));
    assert_eq!(unit["comments"][0]["text"], "Fear, I think");
    assert_eq!(unit["consensus"]["codes"], json!(["$fear"]));
    assert_eq!(unit["withheld"], Value::Null);

    // Cy and Bo say the same of u2, and Ana of none that both have coded.
    c.copy("bo", "cy");
    c.join("cy", "Cy");
    c.act("cy", &codes("u2", &["$joy"]));
    c.act("cy", &codes("u1", &["$fear"]));
    c.merge("ana", "cy");
    // Before they coded independently, Ana took back what was agreed on.
    c.act("ana", &set(false));
    c.act(
        "ana",
        &json!({"command": "set_consensus", "units": ["u1", "u2"], "codes": null}),
    );
    c.act("ana", &set(true));
    let unanimous = |c: &Copies| compare(c.s("ana"), &all)["unanimous"].clone();
    assert_eq!(unanimous(&c), 0);
    let accept = json!({"command": "accept_unanimous", "scope": all});
    let accept_all = |c: &mut Copies| {
        let s = c.of.get_mut("ana").unwrap();
        run(s, s.clock() + 1, accept.clone()).affected
    };
    assert_eq!(accept_all(&mut c), 0);
    c.act("ana", &codes("u2", &["$joy"]));
    assert_eq!(unanimous(&c), 1);
    assert_eq!(accept_all(&mut c), 1);
}

#[test]
fn nobody_agrees_to_what_is_withheld() {
    let mut c = team();
    let refused = |c: &Copies, json: Value| {
        let mut s = c.s("ana").clone();
        let now = s.clock() + 1;
        let error = s
            .execute(command(c.fill(&json)), now, entropy(now))
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidRequest);
        error.message
    };
    let why = "units are coded independently; code u2 before you decide on its consensus";
    assert_eq!(refused(&c, agree("u2", json!([]))), why);
    let accept = json!({"command": "accept_coder", "units": ["u1", "u2"], "coder": "$bo"});
    assert_eq!(refused(&c, accept.clone()), why);
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &agree("u2", json!([])));
    c.act("ana", &accept);
}

#[test]
fn what_is_left_out_is_only_said_to_be_there() {
    let mut c = team();
    let out = |what: Value| json!({"command": "leave_out", "what": what});
    c.act(
        "ana",
        &out(json!({"kind": "codings", "coder": "$bo", "units": ["u1", "u2"]})),
    );
    c.act(
        "ana",
        &out(json!({"kind": "comments", "coder": "$bo", "comments": ["$one", "$two"]})),
    );
    let list =
        |c: &Copies| c.read(&ask(c.s("ana"), json!({"query": "left_out"})))["entries"].clone();
    let there = |unit: &str, codes: Value, flagged: bool, withheld: bool| json!({"unit": unit, "codes": codes, "codebook": null, "flagged": flagged, "withheld": withheld});
    let comment = |id: &str, unit: &str, text: Value| json!({"id": id, "on": {"kind": "unit", "unit": unit}, "node": null, "text": text});
    let first = list(&c);
    assert_eq!(
        first[1]["what"]["units"],
        json!([
            there("u1", json!(["$fear"]), true, false),
            there("u2", Value::Null, false, true)
        ])
    );
    let comments = json!([
        comment("$one", "u1", json!("Fear, I think")),
        comment("$two", "u2", Value::Null)
    ]);
    let mut listed: Vec<Value> = first[0]["what"]["comments"].as_array().unwrap().clone();
    listed.sort_by_key(|c| c["on"]["unit"].to_string());
    assert_eq!(json!(listed), comments);
    // My own is always told, and so is Bo's to Bo.
    c.act(
        "ana",
        &out(json!({"kind": "codings", "coder": "$ana", "units": ["u1"]})),
    );
    assert_eq!(
        list(&c)[0]["what"]["units"],
        json!([there("u1", json!(["$joy"]), false, false)])
    );
    c.merge("bo", "ana");
    let of_bo = page(c.s("bo"))[1]["left_out"]["coding"].clone();
    assert_eq!(c.read(&of_bo), there("u2", json!(["$joy"]), true, false));

    c.act("ana", &codes("u2", &["$fear"]));
    let units = list(&c)[2]["what"]["units"].clone();
    assert_eq!(units[1], there("u2", json!(["$joy"]), true, false));
}

fn change(taken: &Incoming, c: &Copies, about: &Value) -> Value {
    let about: About = serde_json::from_value(c.fill(about)).unwrap();
    let detail = taken.detail(&about).unwrap();
    c.read(&serde_json::to_value(detail).unwrap())
}

#[test]
fn a_merge_shows_only_what_has_to_be_decided() {
    let mut c = Copies::new();
    c.act("bo", &say("u2", "Before", "before"));
    c.act("bo", &agree("u3", json!(["$joy"])));
    c.act("bo", &agree("u4", json!(["$other"])));
    c.act("ana", &set(true));
    c.in_step("ana", "bo");
    let bo = [
        codes("u2", &["$joy"]),
        codes("u3", &["$joy"]),
        nothing_applies("u4"),
        codes("u1", &["$other"]),
        json!({"command": "edit_comment", "comment": "$before", "text": "After"}),
        say("u1", "Hm", "hm"),
        agree("u2", json!(["$fear"])),
        agree("u3", json!(["$fear"])),
        agree("u4", json!([])),
    ];
    c.all_act("bo", &bo);
    // Ana agreed on something before they began to code independently, and Bo did not know.
    c.act("ana", &set(false));
    c.act("ana", &agree("u4", json!(["$joy"])));
    c.act("ana", &set(true));
    let mut taken = c.open("ana", "bo");

    let coding = |unit: &str| json!({"about": "coding", "coder": "$bo", "unit": unit});
    let agreed = |unit: &str| json!({"about": "consensus", "codebook": BOOK, "unit": unit});
    let comment = |id: &str| json!({"about": "comment", "coder": "$bo", "comment": id});
    let withheld = json!({"value": "withheld"});
    let codes =
        |codes: Value| json!({"value": "codes", "codes": codes, "flag": false, "codebook": null});
    let says = |taken: &Incoming, about: Value| {
        let detail = change(taken, &c, &about);
        let change = &detail["item"]["changes"][0];
        json!([change["mine"], change["theirs"], detail["withheld"]])
    };
    assert_eq!(
        says(&taken, coding("u1")),
        json!([
            codes(json!(["Fear"])),
            codes(json!(["Fear", "Other"])),
            false
        ])
    );
    assert_eq!(
        says(&taken, coding("u2")),
        json!([codes(Value::Null), withheld, true])
    );
    assert_eq!(
        says(&taken, agreed("u2")),
        json!([codes(Value::Null), withheld, true])
    );
    assert_eq!(
        says(&taken, agreed("u3")),
        json!([withheld, withheld, true])
    );
    // This one is to be decided.
    assert_eq!(
        says(&taken, agreed("u4")),
        json!([codes(json!(["Joy"])), codes(json!([])), true])
    );
    assert_eq!(
        says(&taken, comment("$before")),
        json!([withheld, withheld, true])
    );
    let hm = json!({"value": "comment", "text": "Hm"});
    assert_eq!(says(&taken, comment("$hm")), json!([null, hm, false]));

    // Beside a change, there is only what is not withheld.
    let beside = |unit: &str, about: Value| {
        let detail = change(&taken, &c, &about);
        assert_eq!(detail["item"]["unit"]["id"], unit);
        let texts = detail["comments"].as_array().unwrap().iter();
        let texts: Vec<_> = texts.map(|c| c["text"].clone()).collect();
        let coders = detail["codings"].as_array().unwrap().iter();
        let coders: Vec<_> = coders.map(|c| c["coder"].clone()).collect();
        json!([coders, texts, detail["consensus"]])
    };
    assert_eq!(
        beside("u1", coding("u1")),
        json!([["$ana", "$bo"], ["Hm"], null])
    );
    for about in [coding("u2"), agreed("u2"), comment("$before")] {
        assert_eq!(beside("u2", about), json!([[], [], null]));
    }
    assert_eq!(beside("u4", agreed("u4")), json!([[], [], null]));
    // It is counted as unlike mine only where I have coded, too.
    assert_eq!(taken.overview(0).unlike_mine, 1);

    let open = About::Consensus {
        codebook: CodebookId::original(),
        unit: common::unit("u4"),
    };
    taken.decide([Which::One { change: open }], Some(Choice::Take {}));
    c.finish("ana", &taken);
    c.act("ana", &nothing_applies("u2"));
    let only = compare(c.s("ana"), &json!({"kind": "units", "ids": ["u2"]}));
    assert_eq!(only["units"][0]["unit"]["comments"][0]["text"], "After");
}

#[test]
fn a_file_that_turns_it_on_does_not_tell_either() {
    let said = |taken: &Incoming, c: &Copies| {
        let bo = json!({"about": "coding", "coder": "$bo", "unit": "u2"});
        change(taken, c, &bo)["item"]["changes"][0]["theirs"]["value"].clone()
    };
    let mut c = Copies::new();
    c.all_act("bo", &[codes("u2", &["$joy"]), set(true)]);
    let mut taken = c.open("ana", "bo");
    assert_eq!(said(&taken, &c), "withheld");
    let mut decide = |choice: Option<Choice>| {
        let change = About::Independent {};
        taken.decide([Which::One { change }], choice);
        said(&taken, &c)
    };
    assert_eq!(decide(Some(Choice::Leave {})), "codes");
    assert_eq!(decide(None), "withheld");

    // Once it is on in my copy, a file that turns it off tells after it is merged.
    c.in_step("ana", "bo");
    c.all_act("bo", &[codes("u2", &["$fear"]), set(false)]);
    assert_eq!(said(&c.open("ana", "bo"), &c), "withheld");
}

#[test]
fn figures_and_exports_are_the_same() {
    let mut c = team();
    c.act("ana", &codes("u2", &["$fear"]));
    let all = json!({"kind": "all"});
    let told = |c: &Copies| {
        let s = c.s("ana");
        let queries = [
            json!({"query": "codebook"}),
            json!({"query": "agreement", "scope": all}),
            json!({"query": "summary", "scope": all, "source": c.id("$bo")}),
        ];
        let mut project = ask(s, json!({"query": "project"}));
        let setting = ["independent", "independent_decided"];
        let setting = setting.map(|key| project.as_object_mut().unwrap().remove(key).unwrap());
        let exports = [
            json!({"export": "codes"}),
            json!({"export": "agreement", "scope": all}),
            json!({"export": "summary", "scope": all, "source": "consensus"}),
        ];
        let export = |request: Value| {
            let request: ExportRequest = serde_json::from_value(request).unwrap();
            String::from_utf8(s.export(&request).unwrap().bytes).unwrap()
        };
        (
            setting,
            project,
            queries.map(|q| ask(s, q)),
            exports.map(export),
        )
    };
    let on = told(&c);
    c.act("ana", &set(false));
    let off = told(&c);
    assert_eq!((&on.1, &on.2, &on.3), (&off.1, &off.2, &off.3));
    assert_eq!(
        (on.0[0].clone(), off.0[0].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(off.0[1]["by"], c.id("$ana"));

    // To say it again changes nothing.
    let s = c.of.get_mut("ana").unwrap();
    assert_eq!(run(s, s.clock() + 1, set(false)).affected, 0);
}

#[test]
fn with_another_codebook_a_unit_can_be_one_that_i_have_not_coded() {
    let mut c = team();
    c.act("ana", &codes("u3", &["$other"]));
    c.act(
        "ana",
        &json!({"command": "create_codebook", "name": "Second", "from": BOOK, "as": "second"}),
    );
    let second = CodebookId::parse(c.id("$second")).unwrap();
    let ana = c.of.get_mut("ana").unwrap();
    ana.set_viewing(Some(second)).unwrap();
    c.act("ana", &on_node("delete_node", "$joy"));
    c.of.get_mut("ana").unwrap().set_viewing(None).unwrap();
    assert_eq!(shown(&c, "ana", 0)[4]["comparable"], true);
    c.act(
        "ana",
        &json!({"command": "use_codebook", "codebook": "$second"}),
    );
    // Her code is not in this one, so u1 waits to be coded with it.
    assert_eq!(shown(&c, "ana", 0)[4]["comparable"], false);
    assert_eq!(compare(c.s("ana"), &json!({"kind": "all"}))["withheld"], 3);
}

#[test]
fn codes_that_came_with_the_data_are_somebody_elses() {
    let rows = [("u1", "Joy"), ("u2", "Fear")];
    let rows = rows.map(|(id, labels)| (id.to_owned(), vec![labels.to_owned()]));
    let mut project: Project = common::project_with(&["labels"], rows.into_iter());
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
    let me = Identity::New { name: "Ana".into() };
    s.set_identity(me, 1, entropy(1)).unwrap();
    let joy = common::create(&mut s, 2, "code", "Joy", None);
    common::create(&mut s, 3, "code", "Fear", None);
    run(&mut s, 4, set(true));
    let has_joy = json!({"kind": "has_code", "by": "suggested-0000", "code": joy, "has": true});
    assert_eq!(found(&s, &has_joy), Vec::<String>::new());
    let unit = &page(&s)[0];
    assert_eq!(
        (&unit["codes"], &unit["withheld"]["coders"]),
        (&json!({}), &json!(1))
    );
    run(
        &mut s,
        5,
        json!({"command": "set_codes", "units": ["u1"], "add": [joy]}),
    );
    assert_eq!(found(&s, &has_joy), ["u1"]);
    let listed = compare(&s, &json!({"kind": "all"}));
    assert_eq!(
        listed["units"][0]["unit"]["codes"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
}

/// Whoever has not coded a unit does not learn from an answer whether there is a comment.
#[test]
fn nobody_answers_what_is_withheld() {
    let mut c = team();
    let answer = |to: &str, unit: &str| {
        let on = json!({"kind": "unit", "unit": unit});
        json!({"command": "add_comment", "on": on, "text": "Why?", "reply_to": to})
    };
    let refused = |c: &Copies, to: &str, unit: &str| {
        let mut ana = c.s("ana").clone();
        let command = command(c.fill(&answer(to, unit)));
        ana.execute(command, 5000, entropy(3)).unwrap_err().message
    };
    let id = c.id("$two").to_owned();
    assert!(refused(&c, "$two", "u2").contains("there is no comment"));
    // The same as for one that there never was.
    assert_eq!(
        refused(&c, "$two", "u2").replace(&id, ""),
        refused(&c, "m_0000000001", "u2").replace("m_0000000001", "")
    );
    // Her own she can answer, and the others' once she has coded the unit.
    c.act("ana", &say("u2", "Hm", "own"));
    c.act("ana", &answer("$own", "u2"));
    c.act("ana", &codes("u2", &["$joy"]));
    c.act("ana", &answer("$two", "u2"));
}
