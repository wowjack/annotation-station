//! What there is to see of a merge before it is finished (SPEC §3.9): the counts, the lists and
//! the details. `incoming.rs` tests what comes out.

use crate::common::merging::leave_everything;
use crate::common::pair::{Copies, codes, create, edit, on_node};
use annotation_station_core::incoming::{
    About, Choice, Incoming, Listing, MergeFilter, MergeList, PER_PAGE, Section, Which,
};
use annotation_station_core::setup::Setup;
use serde_json::{Value, json};

const BOOK: &str = "b_0000000000";

/// What both did without knowing of each other, after both copies said the same.
fn apart(before: &[Value], ana: &[Value], bo: &[Value]) -> Copies {
    let mut c = Copies::new();
    c.all_act("ana", before);
    c.in_step("ana", "bo");
    c.all_act("bo", bo);
    c.all_act("ana", ana);
    c
}

fn put(id: &str, parent: Option<&str>) -> Value {
    json!({"command": "move_node", "id": id, "parent": parent})
}

fn agree(unit: &str, codes: Value) -> Value {
    json!({"command": "set_consensus", "units": [unit], "codes": codes})
}

fn node(id: &str, part: &str) -> Value {
    json!({"about": "node", "codebook": BOOK, "node": id, "part": part})
}

fn whole_node(id: &str) -> Value {
    json!({"about": "new_node", "codebook": BOOK, "node": id})
}

fn coding(coder: &str, unit: &str) -> Value {
    json!({"about": "coding", "coder": coder, "unit": unit})
}

fn about(c: &Copies, json: &Value) -> About {
    serde_json::from_value(c.fill(json)).unwrap()
}

fn list(taken: &Incoming, show: Listing, section: Option<Section>, page: usize) -> MergeList {
    let filter = MergeFilter {
        show,
        section,
        by: None,
    };
    taken.list(&filter, page)
}

/// A list of everything in a section, as it is read.
fn all_in(c: &Copies, taken: &Incoming, section: Section) -> Vec<Value> {
    let list = list(taken, Listing::Everything, Some(section), 0);
    let items = list.items.iter().map(|i| serde_json::to_value(i).unwrap());
    items.map(|item| c.read(&item)).collect()
}

/// These members of each item.
fn only(items: &[Value], members: &[&str]) -> Vec<Value> {
    let cut = |item: &Value| members.iter().map(|m| item[m].clone()).collect();
    items.iter().map(cut).collect()
}

/// Everything about what one change is about.
fn detail(c: &Copies, taken: &Incoming, change: &Value) -> Value {
    let detail = taken.detail(&about(c, change)).unwrap();
    c.read(&serde_json::to_value(detail).unwrap())
}

#[test]
fn the_overview_counts_what_there_is_to_look_at() {
    let mut c = apart(
        &[],
        &[edit("$fear", "name", "Panic"), codes("u2", &["$fear"])],
        &[
            edit("$fear", "name", "Dread"),
            codes("u2", &["$joy"]),
            codes("u3", &["$joy"]),
            create("code", "Calm", None, "calm"),
        ],
    );
    let read = |c: &Copies, taken: &Incoming, now| {
        c.read(&serde_json::to_value(taken.overview(now)).unwrap())
    };
    let mut taken = c.open("ana", "bo");
    let is = read(&c, &taken, 0);
    let should = json!({
        "by": "$bo",
        "exported": 1,
        "all": {"changes": 4, "ask": 1, "open": 1, "left_out": 0},
        "sections": [
            {"section": "codebooks", "counted": {"changes": 2, "ask": 1, "open": 1, "left_out": 0}},
            {"section": "codings", "counted": {"changes": 2, "ask": 0, "open": 0, "left_out": 0}},
        ],
        "unlike_mine": 1,
        "coders": [
            {"id": "$ana", "name": "Ana", "changes": 0},
            {"id": "$bo", "name": "Bo", "changes": 4},
        ],
        "unseen": 2,
        "ahead": [],
    });
    // The coders are in the order of their ids.
    assert_eq!(is, should);
    leave_everything(&mut taken);
    let all = json!({"changes": 4, "ask": 1, "open": 0, "left_out": 4});
    assert_eq!(read(&c, &taken, 0)["all"], all);

    // Bo's computer is an hour ahead.
    c.wait(3_600_000);
    c.act("bo", &codes("u4", &["$joy"]));
    let taken = c.open("ana", "bo");
    assert_eq!(read(&c, &taken, 0)["ahead"], json!(["$bo"]));
    assert_eq!(read(&c, &taken, 3_600_000)["ahead"], json!([]));
}

#[test]
fn codes_are_listed_in_their_tree_whatever_is_decided() {
    let c = apart(
        &[],
        &[create("code", "Mine", Some("$affect"), "mine")],
        &[
            create("code", "Calm", Some("$affect"), "calm"),
            edit("$other", "name", "Others"),
            create("group", "Place", None, "place"),
            create("code", "Home", Some("$place"), "home"),
            put("$affect", None),
            json!({"command": "rename_codebook", "codebook": BOOK, "name": "Emotions"}),
        ],
    );
    let mut taken = c.open("ana", "bo");
    let of = |taken: &Incoming| {
        let items = all_in(&c, taken, Section::Codebooks);
        let count = |item: &Value| item["changes"].as_array().unwrap().len();
        let short = |item: &Value| json!([item["about"]["node"], item["depth"], count(item)]);
        items.iter().map(short).collect::<Vec<_>>()
    };
    // The codebook's name and the order of its groups are one item.
    let should = [
        json!([null, 0, 2]),
        json!(["$affect", 0, 0]),
        json!(["$calm", 1, 1]),
        json!(["$rest", 0, 0]),
        json!(["$other", 1, 1]),
        json!(["$place", 0, 1]),
        json!(["$home", 1, 1]),
    ];
    assert_eq!(of(&taken), should);
    let first = &all_in(&c, &taken, Section::Codebooks)[0];
    assert_eq!(first["name"], "Emotions");

    leave_everything(&mut taken);
    assert_eq!(of(&taken), should);
    let items = all_in(&c, &taken, Section::Codebooks);
    assert_eq!(items[0]["name"], "Codebook");
    assert_eq!(items[4]["node"], "Other");
    assert_eq!(
        only(&items[5..], &["node", "place"]),
        [
            json!(["Place (gone)", []]),
            json!(["Home (gone)", ["Place"]])
        ]
    );
    // Elsewhere there are only the changes.
    let left_out = list(&taken, Listing::LeftOut, None, 0);
    assert_eq!(left_out.total, 5);
    assert!(
        left_out
            .items
            .iter()
            .all(|item| item.changes.iter().len() > 0)
    );
}

#[test]
fn units_are_listed_as_in_the_data() {
    let c = apart(
        &[],
        &[codes("u2", &["$joy"]), codes("u4", &["$other"])],
        &[
            codes("u4", &["$other"]),
            codes("u3", &["$joy"]),
            codes("u2", &["$fear"]),
            agree("u3", json!(["$joy"])),
            agree("u1", json!([])),
        ],
    );
    let taken = c.open("ana", "bo");
    let units = |items: &[Value]| -> Vec<Value> {
        items
            .iter()
            .map(|item| item["unit"]["id"].clone())
            .collect()
    };
    let codings = all_in(&c, &taken, Section::Codings);
    assert_eq!(units(&codings), ["u2", "u3", "u4"]);
    assert_eq!(
        codings[0]["unit"],
        json!({"id": "u2", "groups": [], "text": "u2 in 1 · x"})
    );
    let unlike: Vec<_> = codings
        .iter()
        .map(|item| item["unlike_mine"] == true)
        .collect();
    assert_eq!(unlike, [true, false, false]);
    let unlike = list(&taken, Listing::UnlikeMine, None, 0);
    assert_eq!(unlike.total, 1);
    let agreed = all_in(&c, &taken, Section::Consensus);
    assert_eq!(units(&agreed), ["u1", "u3"]);
}

#[test]
fn a_unit_is_told_by_its_groups_and_the_other_fields_shown() {
    let fields = ["text".to_owned(), "topic".to_owned()];
    let mut setup = serde_json::to_value(Setup::default_for(&fields)).unwrap();
    setup["group_by"] = json!(["topic"]);
    let grouped = json!({"command": "put_setup", "setup": setup});
    let c = apart(&[grouped], &[], &[codes("u2", &["$joy"])]);
    let codings = all_in(&c, &c.open("ana", "bo"), Section::Codings);
    assert_eq!(
        codings[0]["unit"],
        json!({"id": "u2", "groups": ["x"], "text": "u2 in 1"})
    );
}

/// What the copies say of a change: what both did last if mine changed it, mine and Bo's.
#[track_caller]
fn says(c: &Copies, change: &Value, before: Value, mine: Value, theirs: Value) {
    let taken = c.open("ana", "bo");
    let detail = detail(c, &taken, change);
    let changes = detail["item"]["changes"].as_array().unwrap();
    let found = changes.iter().find(|c| &c["change"] == change);
    let found = found.unwrap_or_else(|| panic!("{change} is not among {changes:?}"));
    assert_eq!(
        [&found["before"], &found["mine"], &found["theirs"]],
        [&before, &mine, &theirs]
    );
}

#[test]
fn each_change_says_what_the_copies_say() {
    let text = |text: &str| json!({"value": "text", "text": text});
    let on = |on: bool| json!({"value": "on", "on": on});
    let color = |color: Value| json!({"value": "color", "color": color});
    let place = |groups: &[&str]| json!({"value": "place", "groups": groups});
    let into = |node: Value| json!({"value": "node", "node": node});
    let codes_of =
        |codes: Value| json!({"value": "codes", "codes": codes, "flag": false, "codebook": null});
    let none = || Value::Null;

    let name = |name| edit("$joy", "name", name);
    says(
        &apart(&[], &[], &[name("Glee")]),
        &node("$joy", "name"),
        none(),
        text("Joy"),
        text("Glee"),
    );
    let both = apart(&[], &[name("Fun")], &[name("Glee")]);
    says(
        &both,
        &node("$joy", "name"),
        text("Joy"),
        text("Fun"),
        text("Glee"),
    );

    let colored = |of| edit("$joy", "color", of);
    let both = apart(&[], &[colored("#112233")], &[colored("#445566")]);
    says(
        &both,
        &node("$joy", "color"),
        color(none()),
        color(json!("#112233")),
        color(json!("#445566")),
    );
    let both = apart(&[], &[put("$joy", None)], &[put("$joy", Some("$rest"))]);
    says(
        &both,
        &node("$joy", "parent"),
        place(&["Affect"]),
        place(&[]),
        place(&["Rest"]),
    );
    let merge = |into| json!({"command": "merge_node", "from": "$joy", "into": into});
    let both = apart(&[], &[merge("$fear")], &[merge("$other")]);
    says(
        &both,
        &node("$joy", "merged_into"),
        into(none()),
        into(json!("Fear")),
        into(json!("Other")),
    );
    let delete = on_node("delete_node", "$joy");
    let both = apart(&[], &[codes("u2", &["$joy"])], &[delete]);
    says(&both, &node("$joy", "deleted"), none(), on(false), on(true));

    let order = json!({"about": "order", "codebook": BOOK, "group": "$affect"});
    let nodes = |nodes: &[&str]| json!({"value": "nodes", "nodes": nodes});
    let c = apart(&[], &[], &[put("$joy", Some("$affect"))]);
    says(
        &c,
        &order,
        none(),
        nodes(&["Joy", "Fear"]),
        nodes(&["Fear", "Joy"]),
    );

    // Codes are called as they come out.
    let c = apart(&[], &[], &[name("Glee"), codes("u1", &["$joy"])]);
    let mine = codes_of(json!(["Fear"]));
    says(
        &c,
        &coding("$bo", "u1"),
        none(),
        mine,
        codes_of(json!(["Glee", "Fear"])),
    );
    let agreed = json!({"about": "consensus", "codebook": BOOK, "unit": "u1"});
    let both = apart(
        &[],
        &[agree("u1", json!([]))],
        &[agree("u1", json!(["$joy"]))],
    );
    let was = codes_of(none());
    says(
        &both,
        &agreed,
        was,
        codes_of(json!([])),
        codes_of(json!(["Joy"])),
    );

    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Hm", "as": "hm"});
    let again = json!({"command": "edit_comment", "comment": "$hm", "text": "Hm!"});
    let comment = json!({"about": "comment", "coder": "$bo", "comment": "$hm"});
    let said = |text: &str| json!({"value": "comment", "text": text});
    let mut c = apart(&[], &[], &[say]);
    says(&c, &comment, none(), none(), said("Hm"));
    c.in_step("ana", "bo");
    c.act("bo", &again);
    says(&c, &comment, none(), said("Hm"), said("Hm!"));

    let independent = json!({"command": "set_independent", "on": true});
    let c = apart(&[], &[], &[independent]);
    says(
        &c,
        &json!({"about": "independent"}),
        none(),
        on(false),
        on(true),
    );

    let rename = |name| json!({"command": "rename_codebook", "codebook": BOOK, "name": name});
    let part = |part| json!({"about": "codebook", "codebook": BOOK, "part": part});
    let both = apart(&[], &[rename("A")], &[rename("B")]);
    says(&both, &part("name"), text("Codebook"), text("A"), text("B"));
    let lock = json!({"command": "lock_codebook", "codebook": BOOK, "locked": true});
    says(
        &apart(&[], &[], &[lock]),
        &part("locked"),
        none(),
        on(false),
        on(true),
    );

    let new = create("code", "Calm", Some("$affect"), "calm");
    let c = apart(&[], &[], &[new, edit("$calm", "description", "At ease")]);
    let calm = json!({"value": "new_node", "description": "At ease", "color": "#1c71d8", "groups": ["Affect"]});
    says(&c, &whole_node("$calm"), none(), none(), calm);
    let two = json!({"command": "create_codebook", "name": "Two", "from": BOOK, "as": "two"});
    let c = apart(&[], &[], &[two]);
    let new = json!({"value": "new_codebook", "codes": 3, "from": ["Codebook"], "locked": false});
    says(
        &c,
        &json!({"about": "new_codebook", "codebook": "$two"}),
        none(),
        none(),
        new,
    );
}

#[test]
fn units_and_coders_say_what_counts() {
    let none = || Value::Null;
    let more = |batch: u64, units: Value| json!({"act": "add", "batch": batch, "units": units, "as": "more"});
    let fields = |text: &str| {
        let fields = json!({"text": text, "topic": "x"});
        json!({"value": "unit", "fields": fields})
    };
    let unit = json!({"about": "unit", "unit": "u1"});
    let batch = json!({"about": "batch", "batch": "$more"});
    let c = apart(&[], &[], &[more(3, json!({"u1": "one", "u5": "five"}))]);
    let import = json!({"value": "import", "units": 2, "new": 1, "counts": true});
    says(&c, &batch, none(), none(), import);
    says(&c, &unit, none(), fields("u1 in 1"), fields("one"));
    let taken = c.open("ana", "bo");
    let shown = detail(&c, &taken, &batch);
    let ids: Vec<_> = (shown["units"].as_array().unwrap().iter())
        .map(|unit| unit["id"].clone())
        .collect();
    assert_eq!(ids, ["u1", "u5"]);
    assert_eq!(shown["item"]["name"], "3.csv");

    let these = json!({"kind": "units", "units": ["u1"]});
    let c = apart(&[], &[], &[json!({"command": "leave_out", "what": these})]);
    let out = json!({"value": "unit", "fields": null});
    says(&c, &unit, none(), fields("u1 in 1"), out);

    let coder = |id: &str| json!({"about": "coder", "coder": id});
    let does = |counts, codings, comments| json!({"value": "coder", "counts": counts, "codings": codings, "comments": comments});
    let mut c = Copies::new();
    c.copy("bo", "cy");
    c.join("cy", "Cy");
    c.act("cy", &codes("u2", &["$joy"]));
    c.merge("bo", "cy");
    says(&c, &coder("$cy"), none(), none(), does(true, 1, 0));
    c.in_step("ana", "bo");
    let whole = json!({"kind": "coder", "coder": "$cy"});
    c.act("bo", &json!({"command": "leave_out", "what": whole}));
    says(
        &c,
        &coder("$cy"),
        none(),
        does(true, 1, 0),
        does(false, 1, 0),
    );
}

#[test]
fn a_coding_is_shown_with_its_unit_and_what_others_say() {
    let mut c = apart(
        &[],
        &[codes("u2", &["$joy"]), agree("u2", json!(["$joy"]))],
        &[codes("u2", &["$fear"])],
    );
    let change = coding("$bo", "u2");
    let mut taken = c.open("ana", "bo");
    let shown = detail(&c, &taken, &change);
    assert_eq!(shown["fields"], json!({"text": "u2 in 1", "topic": "x"}));
    let on = |coder: &str, codes: &[&str]| json!({"coder": coder, "codes": codes, "flag": false});
    let mut both = [on("$ana", &["Joy"]), on("$bo", &["Fear"])];
    both.sort_by_key(|of| c.id(of["coder"].as_str().unwrap()).to_owned());
    assert_eq!(shown["codings"], json!(both));
    assert_eq!(shown["consensus"], json!(["Joy"]));
    assert_eq!(shown["on"], json!({"kind": "unit", "unit": "u2"}));

    let which = Which::One {
        change: about(&c, &change),
    };
    taken.decide([which], Some(Choice::Leave {}));
    let unit = serde_json::from_value(json!({"kind": "unit", "unit": "u2"})).unwrap();
    taken.note(unit, "Not at all".into()).unwrap();
    let shown = detail(&c, &taken, &change);
    assert_eq!(shown["codings"], json!([on("$ana", &["Joy"])]));
    assert_eq!(shown["note"], "Not at all");

    // There is a word about a reply only with what it replies to.
    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Fear?", "as": "one"});
    c.act("ana", &say);
    c.in_step("ana", "bo");
    let reply = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Yes", "reply_to": "$one", "as": "two"});
    c.act("bo", &reply);
    let taken = c.open("ana", "bo");
    let shown = detail(
        &c,
        &taken,
        &json!({"about": "comment", "coder": "$bo", "comment": "$two"}),
    );
    assert_eq!(shown["reply_to"], json!({"by": "$ana", "text": "Fear?"}));
    assert_eq!(taken.detail(&about(&c, &coding("$bo", "u4"))), None);
}

#[test]
fn a_code_is_shown_with_its_use_and_what_goes_with_it() {
    let mut c = apart(
        &[],
        &[codes("u2", &["$joy"])],
        &[on_node("delete_node", "$affect")],
    );
    let taken = c.open("ana", "bo");
    let shown = detail(&c, &taken, &whole_node("$affect"));
    let mut uses =
        [("$ana", 2), ("$bo", 1)].map(|(coder, units)| json!({"coder": coder, "units": units}));
    uses.sort_by_key(|of| c.id(of["coder"].as_str().unwrap()).to_owned());
    assert_eq!(shown["uses"], json!(uses));
    let mut along: Vec<_> = shown["nodes"].as_array().unwrap().clone();
    along.sort_by_key(|of| of["node"].to_string());
    // It is not decided yet, so nothing is gone.
    assert_eq!(
        along,
        [
            json!({"node": "Fear", "depth": 0}),
            json!({"node": "Joy", "depth": 0})
        ]
    );
    assert_eq!(shown["on"], json!({"kind": "node", "node": "$affect"}));

    let two = json!({"command": "create_codebook", "name": "Two", "from": BOOK, "as": "two"});
    c = apart(&[], &[], &[two]);
    let taken = c.open("ana", "bo");
    let shown = detail(
        &c,
        &taken,
        &json!({"about": "new_codebook", "codebook": "$two"}),
    );
    let of = |name: &str, depth: usize| json!({"node": name, "depth": depth});
    let inside = [
        of("Affect", 0),
        of("Joy", 1),
        of("Fear", 1),
        of("Rest", 0),
        of("Other", 1),
    ];
    assert_eq!(shown["nodes"], json!(inside));
}

#[test]
fn a_new_code_is_compared_with_mine() {
    let units = |code: &str| ["u1", "u2", "u3"].map(|unit| codes(unit, &[code]));
    let mine = [
        create("code", "Frustration", Some("$rest"), "frustration"),
        create("code", "At ease", None, "at_ease"),
        create("group", "Places", None, "places"),
    ];
    let theirs = [
        create("code", "Frustrated", None, "frustrated"),
        create("code", "Calm", None, "calm"),
        create("group", "Place", None, "place"),
        create("code", "Joyful", None, "joyful"),
    ];
    let ana: Vec<_> = mine.into_iter().chain(units("$at_ease")).collect();
    let bo: Vec<_> = theirs.into_iter().chain(units("$calm")).collect();
    let c = apart(&[], &ana, &bo);
    let taken = c.open("ana", "bo");
    let shown = |code: &str| detail(&c, &taken, &whole_node(code));
    let frustrated = shown("$frustrated");
    let first = &frustrated["candidates"][0];
    assert_eq!(
        *first,
        json!({
            "node": "Frustration",
            "place": ["Rest"],
            "description": "",
            "alike": {"alike": "name"},
        })
    );
    assert_eq!(frustrated["item"]["like"], "Frustration");
    let calm = shown("$calm");
    assert_eq!(calm["candidates"][0]["node"], "At ease");
    let alike = json!({"alike": "units", "both": 3, "either": 3});
    assert_eq!(calm["candidates"][0]["alike"], alike);
    // It can be the same as any other of mine, but only as one of the same kind.
    let names = only(calm["candidates"].as_array().unwrap(), &["node"]);
    let others = ["At ease", "Joy", "Fear", "Other", "Frustration"].map(|name| json!([name]));
    assert_eq!(names, others);
    assert_eq!(shown("$place")["item"]["like"], "Places");
    // Bo knew of Joy and made another one.
    assert_eq!(shown("$joyful")["item"]["like"], Value::Null);
}

#[test]
fn long_lists_come_in_pages() {
    let many: Vec<_> = (0..PER_PAGE + 3)
        .map(|i| create("code", &format!("Code {i}"), None, &format!("code{i}")))
        .collect();
    let c = apart(&[], &[], &many);
    let taken = c.open("ana", "bo");
    let page = |page| list(&taken, Listing::Everything, None, page);
    let (first, second) = (page(0), page(1));
    assert_eq!((first.total, first.pages), (PER_PAGE + 3, 2));
    assert_eq!((first.items.len(), second.items.len()), (PER_PAGE, 3));
    assert_eq!(page(9), second);
    let nothing = list(&taken, Listing::LeftOut, None, 3);
    assert_eq!((nothing.total, nothing.page, nothing.pages), (0, 0, 1));
}

fn say(text: &str, called: &str, reply_to: Option<&str>) -> Value {
    let on = json!({"kind": "unit", "unit": "u2"});
    json!({"command": "add_comment", "on": on, "text": text, "reply_to": reply_to, "as": called})
}

#[test]
fn a_comment_answers_only_one_that_is_there() {
    let comment = |called: &str| json!({"about": "comment", "coder": "$bo", "comment": called});
    let mut c = apart(&[say("So?", "so", None)], &[], &[]);
    c.act("bo", &say("Yes", "yes", Some("$so")));
    let quoted = |c: &Copies| detail(c, &c.open("ana", "bo"), &comment("$yes"))["reply_to"].clone();
    assert_eq!(quoted(&c), json!({"by": "$ana", "text": "So?"}));

    let mut deleted = c.clone();
    deleted.act(
        "ana",
        &json!({"command": "delete_comment", "comment": "$so"}),
    );
    assert_eq!(quoted(&deleted), Value::Null);

    let what = json!({"kind": "comments", "coder": "$ana", "comments": ["$so"]});
    c.act("ana", &json!({"command": "leave_out", "what": what}));
    assert_eq!(quoted(&c), Value::Null);
}

#[test]
fn work_that_is_left_out_is_not_counted_for_a_code() {
    let new = [
        create("code", "Zest", None, "zest"),
        codes("u1", &["$zest"]),
        codes("u2", &["$zest"]),
        codes("u3", &["$zest"]),
    ];
    let mine = [
        create("code", "Mood", None, "mood"),
        codes("u1", &["$mood"]),
        codes("u2", &["$mood"]),
        codes("u3", &["$mood"]),
    ];
    let mut c = apart(&[], &mine, &new);
    let zest = whole_node("$zest");
    let shown = |c: &Copies| {
        let detail = detail(c, &c.open("ana", "bo"), &zest);
        let mut candidates = detail["candidates"].as_array().unwrap().iter();
        let mood = candidates.find(|other| other["node"] == "Mood").unwrap();
        (detail["uses"].clone(), mood["alike"].clone())
    };
    let uses = |units: u64| json!([{"coder": "$bo", "units": units}]);
    let alike = json!({"alike": "units", "both": 3, "either": 3});
    assert_eq!(shown(&c), (uses(3), alike));

    let out = |what: Value| json!({"command": "leave_out", "what": what});
    let mut one = c.clone();
    let coding_of_bo = json!({"kind": "codings", "coder": "$bo", "units": ["u3"]});
    one.act("bo", &out(coding_of_bo));
    assert_eq!(shown(&one), (uses(2), Value::Null));
    c.act("bo", &out(json!({"kind": "units", "units": ["u3"]})));
    assert_eq!(shown(&c), (uses(2), Value::Null));
}

#[test]
fn codes_that_are_deleted_are_not_unlike_mine() {
    let mut c = apart(
        &[
            create("code", "Gone", None, "gone"),
            codes("u2", &["$gone"]),
        ],
        &[on_node("delete_node", "$gone")],
        &[codes("u2", &["$joy"]), codes("u1", &["$other"])],
    );
    let unlike = |c: &Copies| {
        let codings = all_in(c, &c.open("ana", "bo"), Section::Codings);
        only(&codings, &["about", "unlike_mine"])
    };
    let expected = |u1: bool, u2: bool| {
        vec![
            json!([coding("$bo", "u1"), u1]),
            json!([coding("$bo", "u2"), u2]),
        ]
    };
    assert_eq!(unlike(&c), expected(true, false));
    c.act("ana", &codes("u2", &["$fear"]));
    assert_eq!(unlike(&c), expected(true, true));
}

/// SPEC §4.11: what is withheld does not depend on which codebook I look at, nor can it be found
/// out by leaving out codes one by one.
#[test]
fn what_is_withheld_stays_so_whatever_i_do() {
    let on = json!({"command": "set_independent", "on": true});
    let two = json!({"command": "create_codebook", "name": "Two", "as": "two"});
    let c = apart(
        &[on, two],
        &[],
        &[
            create("code", "Calm", None, "calm"),
            create("code", "Glee", None, "glee"),
            codes("u1", &["$glee"]),
            codes("u2", &["$calm"]),
            codes("u3", &["$glee"]),
        ],
    );
    let told = |c: &Copies, taken: &Incoming| {
        let sections = [Section::Codings, Section::Consensus];
        let lists = sections.map(|section| all_in(c, taken, section));
        let units = ["u1", "u2", "u3"].map(|unit| coding("$bo", unit));
        let details = units.map(|about| detail(c, taken, &about));
        json!([lists, details])
    };
    let before = told(&c, &c.open("ana", "bo"));
    let withheld = |told: &Value| {
        let details = told[1].as_array().unwrap().iter();
        details.map(|d| d["withheld"].clone()).collect::<Value>()
    };
    assert_eq!(withheld(&before), json!([false, true, true]));

    let mut other = c.clone();
    let two = serde_json::from_value(json!(c.id("$two"))).unwrap();
    other
        .of
        .get_mut("ana")
        .unwrap()
        .set_viewing(Some(two))
        .unwrap();
    assert_eq!(told(&other, &other.open("ana", "bo")), before);

    // Bo's only code on u2 is left out, but that is not to be found out.
    let mut taken = c.open("ana", "bo");
    let calm = Which::One {
        change: about(&c, &whole_node("$calm")),
    };
    taken.decide([calm], Some(Choice::Leave {}));
    let codings = |told: &Value| told[0][0].clone();
    assert_eq!(codings(&told(&c, &taken)), codings(&before));
}
