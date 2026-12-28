//! Taking in another copy, change by change (SPEC §3.8): what is shown, what has to be settled,
//! and what comes out. `simulation.rs` and `properties.rs` test the same with chance.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeSet;
use std::slice::from_ref;

use annotation_station_core::data::Data;
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::format::coder::CoderDoc;
use annotation_station_core::ids::{CoderId, CommentId, NodeId, ProjectId};
use annotation_station_core::incoming::{
    About, Choice, Decisions, Fate, Incoming, Section, Which, Why,
};
use annotation_station_core::model::{MAX_TIME_MS, Reg};
use annotation_station_core::project::Project;
use annotation_station_core::session::Session;
use annotation_station_core::setup::Setup;
use common::merging::{
    assert_alike, assert_nothing, assert_nothing_came_in, assert_same, everything, file, incoming,
    leave_everything, seen,
};
use common::pair::{Copies, abouts, codes, comment, create, edit, merge, on_node};
use serde_json::{Value, json};

const BOOK: &str = "b_0000000000";

/// What Bo did after both copies said the same, as Ana left them.
fn after(ana: &[Value], bo: &[Value]) -> Copies {
    let mut c = Copies::new();
    c.all_act("ana", ana);
    c.in_step("ana", "bo");
    c.all_act("bo", bo);
    c
}

/// What both did without knowing of each other, after both copies said the same.
fn apart(before: &[Value], ana: &[Value], bo: &[Value]) -> Copies {
    let mut c = after(before, bo);
    c.all_act("ana", ana);
    c
}

fn node(id: &str, part: &str) -> Value {
    json!({"about": "node", "codebook": BOOK, "node": id, "part": part})
}

fn new_node(id: &str) -> Value {
    json!({"about": "new_node", "codebook": BOOK, "node": id})
}

fn coding(coder: &str, unit: &str) -> Value {
    json!({"about": "coding", "coder": coder, "unit": unit})
}

fn put(id: &str, parent: Option<&str>) -> Value {
    json!({"command": "move_node", "id": id, "parent": parent})
}

fn agree(unit: &str, codes: Value) -> Value {
    json!({"command": "set_consensus", "units": [unit], "codes": codes})
}

fn leave_out(what: Value) -> Value {
    json!({"command": "leave_out", "what": what})
}

fn bring_back(what: Value) -> Value {
    json!({"command": "bring_back", "what": what})
}

fn fates(taken: &Incoming) -> Vec<Fate> {
    taken.changes().map(|c| c.fate.clone()).collect()
}

fn decide(taken: &mut Incoming, c: &Copies, change: &Value, choice: Value) {
    let which = Which::One {
        change: serde_json::from_value(c.fill(change)).unwrap(),
    };
    let choice = serde_json::from_value(c.fill(&choice)).unwrap();
    taken.decide([which], Some(choice));
}

fn take_everything(taken: &mut Incoming) {
    taken.decide(everything(), Some(Choice::Take {}));
}

/// What Bo did comes in as these changes, unless Ana leaves them out. Then she has what she had,
/// and Bo finds that as an ordinary change in turn. Either way, nothing in the file is new when it
/// comes again.
#[track_caller]
fn comes_in(c: &Copies, expected: &[Value]) {
    let taken = c.open("ana", "bo");
    assert_eq!(json!(abouts(taken.changes())), c.fill(&json!(expected)));
    for change in taken.changes() {
        assert!(!change.ask && change.fate == Fate::Take {}, "{change:?}");
    }
    let mut after = c.clone();
    after.finish("ana", &taken);
    assert_alike(
        after.s("ana").project(),
        after.s("bo").project(),
        "it is not what Bo has",
    );
    assert_nothing(after.open("ana", "bo").changes(), "still new");

    let mut left = c.open("ana", "bo");
    leave_everything(&mut left);
    let mut after = c.clone();
    after.finish("ana", &left);
    let was = seen(c.s("ana"));
    let there = seen(c.s("bo"));
    assert_nothing_came_in(was, seen(after.s("ana")), &there, c.id("$ana"));
    let mut others = after.s("ana").project().clone();
    let mine = c.s("bo").project().coders[after.s("ana").identity().unwrap()].clone();
    others.coders.insert(mine.coder.clone(), mine);
    assert_same(
        &others,
        c.s("bo").project(),
        "somebody else's work was changed",
    );
    assert_nothing(after.open("ana", "bo").changes(), "asked again");

    let back = after.open("bo", "ana");
    assert!(back.changes().next().is_some(), "Bo is not told");
    let mut agreed = after.clone();
    agreed.merge("bo", "ana");
    assert_alike(
        agreed.s("bo").project(),
        agreed.s("ana").project(),
        "Bo cannot agree",
    );
    let mut back = back;
    leave_everything(&mut back);
    after.finish("bo", &back);
    assert_nothing(after.open("bo", "ana").changes(), "Bo is asked again");
    after.merge("ana", "bo");
    assert_alike(
        after.s("ana").project(),
        after.s("bo").project(),
        "Ana cannot give in",
    );
}

/// What both did cannot both hold: nothing comes in before this change is settled. Kept, Ana has
/// what she had; taken, what Bo has. Bo finds either as an ordinary change.
#[track_caller]
fn conflicts(c: &Copies, change: &Value, why: &Value) {
    let taken = c.open("ana", "bo");
    let open: Vec<_> = taken.changes().filter(|c| c.is_open()).collect();
    assert_eq!(
        json!(abouts(open.iter().copied())),
        c.fill(&json!([change]))
    );
    assert!(open[0].ask && !open[0].decided);
    assert_eq!(serde_json::to_value(&open[0].why).unwrap(), c.fill(why));
    let error = taken.accept(5000, [0; 16]).unwrap_err();
    assert_eq!(error.message, "there is still something to decide");

    for (choice, like) in [("leave", "ana"), ("take", "bo")] {
        let mut taken = c.open("ana", "bo");
        decide(&mut taken, c, change, json!({"choice": choice}));
        let mut after = c.clone();
        after.finish("ana", &taken);
        assert_eq!(seen(after.s("ana")), seen(c.s(like)), "{choice}");
        assert_nothing(after.open("ana", "bo").changes(), "asked again");
        after.merge("bo", "ana");
        assert_alike(
            after.s("bo").project(),
            after.s("ana").project(),
            "Bo has something else",
        );
    }
}

#[test]
fn copies_that_say_the_same_have_nothing_new() {
    let c = after(&[], &[]);
    let taken = c.open("ana", "bo");
    assert_nothing(taken.changes(), "new");
    assert_eq!(taken.unseen(), 0);
}

#[test]
fn codings_and_flags_come_in() {
    let u1 = [coding("$bo", "u1")];
    let u2 = [coding("$bo", "u2")];
    comes_in(&after(&[], &[codes("u2", &["$joy"])]), &u2);
    comes_in(&after(&[], &[codes("u1", &["$joy"])]), &u1);
    let nothing = json!({"command": "set_nothing_applies", "units": ["u2"], "on": true});
    comes_in(&after(&[], &[nothing]), &u2);
    let discuss = json!({"command": "set_discuss", "unit": "u2", "on": true});
    comes_in(&after(&[], from_ref(&discuss)), &u2);
    comes_in(&after(&[], &[codes("u2", &["$joy"]), discuss]), &u2);
}

#[test]
fn a_coding_that_was_left_out_does_not_come_back_as_it_was_before() {
    let mut c = after(&[], &[codes("u1", &["$joy"])]);
    let mut taken = c.open("ana", "bo");
    leave_everything(&mut taken);
    c.finish("ana", &taken);
    let of_bo = |c: &Copies| seen(c.s("ana"))["work"][c.id("$bo")].clone();
    assert_eq!(of_bo(&c), Value::Null);
    // It is offered again as soon as Bo changes it.
    c.act("bo", &codes("u1", &["$other"]));
    assert_eq!(
        json!(abouts(c.open("ana", "bo").changes())),
        c.fill(&json!([coding("$bo", "u1")]))
    );
    c.merge("ana", "bo");
    let joy_fear_other = c.fill(&json!(["$joy", "$fear", "$other"]));
    let mut expected: Vec<_> = joy_fear_other.as_array().unwrap().clone();
    expected.sort_by_key(|v| v.as_str().unwrap().to_owned());
    assert_eq!(of_bo(&c)["codes on u1"], json!([BOOK, expected]));
}

#[test]
fn a_coding_that_shows_as_before_is_not_left_out_with_the_rest() {
    let replace =
        json!({"command": "set_codes", "units": ["u1"], "add": ["$joy"], "remove": ["$fear"]});
    let bo = [replace, codes("u2", &["$other"]), merge("$fear", "$joy")];
    let mut c = after(&[], &bo);
    c.act("ana", &merge("$fear", "$joy"));
    let mut taken = c.open("ana", "bo");
    assert_eq!(
        json!(abouts(taken.changes())),
        c.fill(&json!([coding("$bo", "u2")]))
    );
    leave_everything(&mut taken);
    c.finish("ana", &taken);
    let of_bo = seen(c.s("ana"))["work"][c.id("$bo")].clone();
    assert_eq!(of_bo, json!({"codes on u1": [BOOK, [c.id("$joy")]]}));
}

#[test]
fn what_somebody_took_away_is_only_shown() {
    let remove = json!({"command": "set_codes", "units": ["u1"], "remove": ["$fear"]});
    let c = after(&[], &[remove]);
    let mut taken = c.open("ana", "bo");
    leave_everything(&mut taken);
    let change = taken.changes().next().unwrap();
    assert_eq!((&change.fate, change.decided), (&Fate::Shown {}, false));
    let mut after = c.clone();
    after.finish("ana", &taken);
    assert_alike(
        after.s("ana").project(),
        after.s("bo").project(),
        "it stayed",
    );
}

#[test]
fn comments_come_in() {
    let on_bo = [json!({"about": "comment", "coder": "$bo", "comment": "$hm"})];
    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Hm", "as": "hm"});
    comes_in(&after(&[], from_ref(&say)), &on_bo);
    let on_joy = comment("$joy", "Relief?", "hm");
    comes_in(&after(&[], &[on_joy]), &on_bo);

    let mut c = after(&[], &[say]);
    c.in_step("ana", "bo");
    let mut deleted = c.clone();
    let edit = json!({"command": "edit_comment", "comment": "$hm", "text": "Hm!"});
    c.act("bo", &edit);
    comes_in(&c, &on_bo);
    let delete = json!({"command": "delete_comment", "comment": "$hm"});
    deleted.act("bo", &delete);
    let taken = deleted.open("ana", "bo");
    assert_eq!(fates(&taken), [Fate::Shown {}]);
}

/// Ana, Bo and Cy, who has coded u2, all with the same.
fn with_cy() -> Copies {
    let mut c = Copies::new();
    c.copy("ana", "cy");
    c.join("cy", "Cy");
    c.act("cy", &codes("u2", &["$joy"]));
    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u2"}, "text": "Hm", "as": "hm"});
    c.act("cy", &say);
    c.merge("bo", "cy");
    c
}

#[test]
fn a_new_coder_comes_in_with_their_work() {
    let c = with_cy();
    let comment = json!({"about": "comment", "coder": "$cy", "comment": "$hm"});
    let cy = json!({"about": "coder", "coder": "$cy"});
    comes_in(&c, &[cy.clone(), coding("$cy", "u2"), comment]);

    // Left out as a whole, there is nothing else to decide about.
    let mut taken = c.open("ana", "bo");
    decide(&mut taken, &c, &cy, json!({"choice": "leave"}));
    assert_eq!(json!(abouts(taken.changes())), c.fill(&json!([cy])));
    let mut c = c;
    c.finish("ana", &taken);
    assert_eq!(seen(c.s("ana"))["work"][c.id("$cy")], Value::Null);

    // What they do later stays out, too, but is offered.
    c.act("cy", &codes("u3", &["$fear"]));
    let taken = c.open("ana", "cy");
    assert_eq!(fates(&taken), [Fate::Leave {}]);
    assert_eq!(json!(abouts(taken.changes())), c.fill(&json!([cy])));
}

#[test]
fn somebody_new_who_did_nothing_and_a_new_name_are_only_shown() {
    let mut c = Copies::new();
    c.in_step("ana", "bo");
    c.copy("bo", "cy");
    c.join("cy", "Cy");
    c.merge("bo", "cy");
    c.act("bo", &json!({"command": "set_name", "name": "Bob"}));
    let taken = c.open("ana", "bo");
    let expected = json!([
        {"about": "coder_name", "coder": "$bo"},
        {"about": "coder", "coder": "$cy"},
    ]);
    assert_eq!(json!(abouts(taken.changes())), c.fill(&expected));
    assert!(taken.changes().all(|c| c.fate == Fate::Shown {}));
}

#[test]
fn work_that_somebody_left_out_or_brought_back_comes_in() {
    let whole = json!({"kind": "coder", "coder": "$cy"});
    let codings = json!({"kind": "codings", "coder": "$cy", "units": ["u2"]});
    let comments = json!({"kind": "comments", "coder": "$cy", "comments": ["$hm"]});
    let mine = json!({"kind": "codings", "coder": "$ana", "units": ["u1"]});
    for (what, change) in [
        (whole, json!({"about": "coder", "coder": "$cy"})),
        (codings, coding("$cy", "u2")),
        (
            comments,
            json!({"about": "comment", "coder": "$cy", "comment": "$hm"}),
        ),
        (mine, coding("$ana", "u1")),
    ] {
        let mut c = with_cy();
        c.in_step("ana", "bo");
        c.act("bo", &leave_out(what.clone()));
        let by: Vec<_> = (c.open("ana", "bo").changes())
            .map(|c| c.by.as_ref().unwrap().by.to_string())
            .collect();
        assert_eq!(by, [c.id("$bo")]);
        comes_in(&c, from_ref(&change));
        c.in_step("ana", "bo");
        c.act("bo", &bring_back(what));
        comes_in(&c, &[change]);
    }
}

/// Whoever left out some work or brought it back is told from whoever did it, also if both did
/// something since, and if they are the same person.
#[test]
fn leaving_work_out_is_told_from_changing_it() {
    let edit = |text: &str| json!({"command": "edit_comment", "comment": "$hm", "text": text});
    for (what, change) in [
        (
            json!({"kind": "codings", "coder": "$cy", "units": ["u2"]}),
            codes("u2", &["$fear"]),
        ),
        (
            json!({"kind": "comments", "coder": "$cy", "comments": ["$hm"]}),
            edit("Hm?"),
        ),
    ] {
        let mut c = with_cy();
        c.merge("ana", "bo");
        c.copy("ana", "dan");
        c.join("dan", "Dan");
        let told = |c: &Copies, from: &str, by: &str, ruled: bool, why: Option<Why>| {
            let taken = c.open("ana", from);
            let is_work =
                |about: &About| matches!(about, About::Coding { .. } | About::Comment { .. });
            let work = taken.changes().find(|c| is_work(&c.change));
            let work = work.unwrap();
            assert_eq!(work.by.as_ref().unwrap().by.as_str(), c.id(by));
            assert_eq!((work.ruled, work.why.clone()), (ruled, why), "{what}");
        };
        // Cy changes it, and leaves out what they did themselves.
        let mut cy = c.clone();
        cy.act("cy", &change);
        told(&cy, "cy", "$cy", false, None);
        let mut cy = c.clone();
        cy.act("cy", &leave_out(what.clone()));
        told(&cy, "cy", "$cy", true, None);
        // Cy changes it, and Dan leaves out what it is then.
        let mut dan = c.clone();
        dan.act("cy", &change);
        dan.merge("dan", "cy");
        dan.act("dan", &leave_out(what.clone()));
        told(&dan, "dan", "$dan", true, None);
        // Ana leaves it out, and Cy, who has taken that, brings it back or changes it.
        c.act("ana", &leave_out(what.clone()));
        c.in_step("ana", "cy");
        let mut back = c.clone();
        back.act("cy", &bring_back(what.clone()));
        told(&back, "cy", "$cy", true, None);
        c.act("cy", &change);
        told(&c, "cy", "$cy", false, Some(Why::LeftOutBefore {}));
    }
}

#[test]
fn new_codes_and_groups_come_in() {
    let calm = create("code", "Calm", Some("$affect"), "calm");
    comes_in(&after(&[], &[calm]), &[new_node("$calm")]);
    let place = create("group", "Place", None, "place");
    let home = create("code", "Home", Some("$place"), "home");
    let c = after(&[], &[place, home, codes("u2", &["$home"])]);
    comes_in(
        &c,
        &[new_node("$place"), new_node("$home"), coding("$bo", "u2")],
    );

    // Without the group, what is in it stays out unless something else is decided. Then Bo's
    // coding says nothing.
    let mut taken = c.open("ana", "bo");
    decide(
        &mut taken,
        &c,
        &new_node("$place"),
        json!({"choice": "leave"}),
    );
    assert_eq!(fates(&taken), [Fate::Leave {}, Fate::Leave {}]);
    decide(
        &mut taken,
        &c,
        &new_node("$home"),
        json!({"choice": "take"}),
    );
    assert_eq!(
        fates(&taken),
        [Fate::Leave {}, Fate::Take {}, Fate::Take {}]
    );
    let mut c = c;
    c.finish("ana", &taken);
    let state = c.s("ana").effective();
    assert!(!state.is_live(&c.node("$place")));
    assert!(state.roots.contains(&c.node("$home")));
}

#[test]
fn changes_to_codes_and_groups_come_in() {
    let cases = [
        (
            vec![],
            edit("$joy", "name", "Delight"),
            node("$joy", "name"),
        ),
        (
            vec![],
            edit("$joy", "description", "Any"),
            node("$joy", "description"),
        ),
        (
            vec![],
            edit("$affect", "color", "#112233"),
            node("$affect", "color"),
        ),
        (vec![], put("$joy", Some("$rest")), node("$joy", "parent")),
        (
            vec![],
            put("$rest", Some("$affect")),
            node("$rest", "parent"),
        ),
        (vec![], merge("$joy", "$fear"), node("$joy", "merged_into")),
        (
            vec![],
            merge("$affect", "$rest"),
            node("$affect", "merged_into"),
        ),
        (
            vec![merge("$joy", "$fear")],
            on_node("unmerge_node", "$joy"),
            node("$joy", "merged_into"),
        ),
        (
            vec![],
            on_node("delete_node", "$joy"),
            node("$joy", "deleted"),
        ),
        (
            vec![],
            on_node("delete_node", "$affect"),
            node("$affect", "deleted"),
        ),
        (
            vec![on_node("delete_node", "$affect")],
            on_node("restore_node", "$affect"),
            node("$affect", "deleted"),
        ),
        (
            vec![],
            put("$joy", Some("$affect")),
            json!({"about": "order", "codebook": BOOK, "group": "$affect"}),
        ),
        (
            vec![],
            put("$affect", None),
            json!({"about": "order", "codebook": BOOK, "group": null}),
        ),
    ];
    for (before, bo, change) in cases {
        comes_in(&after(&before, &[bo]), &[change]);
    }
}

#[test]
fn codebooks_come_in() {
    let two = json!({"command": "create_codebook", "name": "Two", "from": BOOK, "as": "two"});
    let c = after(&[], from_ref(&two));
    comes_in(&c, &[json!({"about": "new_codebook", "codebook": "$two"})]);
    let mut left = c.clone();
    let mut taken = c.open("ana", "bo");
    leave_everything(&mut taken);
    left.finish("ana", &taken);
    let id = serde_json::from_value(json!(c.id("$two"))).unwrap();
    assert!(left.s("ana").effective().books[&id].deleted());

    let part = |part| json!({"about": "codebook", "codebook": "$two", "part": part});
    let delete = json!({"command": "delete_codebook", "codebook": "$two"});
    let lock = |on| json!({"command": "lock_codebook", "codebook": "$two", "locked": on});
    let rename = json!({"command": "rename_codebook", "codebook": "$two", "name": "Second"});
    let restore = json!({"command": "restore_codebook", "codebook": "$two"});
    for (before, bo, change) in [
        (vec![two.clone()], rename, part("name")),
        (vec![two.clone()], lock(true), part("locked")),
        (vec![two.clone(), lock(true)], lock(false), part("locked")),
        (vec![two.clone()], delete.clone(), part("deleted")),
        (vec![two, delete], restore, part("deleted")),
    ] {
        comes_in(&after(&before, &[bo]), &[change]);
    }
}

#[test]
fn what_was_agreed_on_comes_in() {
    let change = [json!({"about": "consensus", "codebook": BOOK, "unit": "u1"})];
    let joy = agree("u1", json!(["$joy"]));
    comes_in(&after(&[], from_ref(&joy)), &change);
    comes_in(&after(&[], &[agree("u1", json!([]))]), &change);
    comes_in(
        &after(from_ref(&joy), &[agree("u1", json!(["$fear"]))]),
        &change,
    );
    comes_in(&after(&[joy], &[agree("u1", Value::Null)]), &change);
}

#[test]
fn units_come_in() {
    let batch = json!({"about": "batch", "batch": "$more"});
    let unit = json!({"about": "unit", "unit": "u1"});
    let more = |units: Value| json!({"act": "add", "batch": 3, "units": units, "as": "more"});
    comes_in(
        &after(&[], &[more(json!({"u5": "five", "u6": "six"}))]),
        from_ref(&batch),
    );
    comes_in(
        &after(&[], &[more(json!({"u1": "one", "u5": "five"}))]),
        &[batch.clone(), unit.clone()],
    );
    let these = json!({"kind": "units", "units": ["u1"]});
    comes_in(&after(&[], &[leave_out(these.clone())]), from_ref(&unit));
    comes_in(
        &after(&[leave_out(these.clone())], &[bring_back(these)]),
        &[unit],
    );
    let all = json!({"kind": "batch", "batch": "$more"});
    let added = more(json!({"u5": "five"}));
    comes_in(
        &after(from_ref(&added), &[leave_out(all.clone())]),
        from_ref(&batch),
    );
    comes_in(
        &after(&[added, leave_out(all.clone())], &[bring_back(all)]),
        &[batch],
    );
}

fn setup_with(member: &str, value: Value) -> Value {
    let fields = ["text".to_owned(), "topic".to_owned()];
    let mut setup = serde_json::to_value(Setup::default_for(&fields)).unwrap();
    setup[member] = value;
    json!({"command": "put_setup", "setup": setup})
}

#[test]
fn settings_come_in_part_by_part() {
    let text = json!({"field": "text", "renderer": "text", "options": {}, "table": true});
    let column = json!({"field": "topic", "separator": ",", "label": "Given", "names": {}});
    for (part, value) in [
        ("group_by", json!(["topic"])),
        (
            "order",
            json!({"kind": "sorted", "keys": [{"field": "text", "descending": true}]}),
        ),
        ("show", json!([text])),
        ("codes", column),
        ("layout", json!("list")),
        ("page_size", json!(20)),
        ("filters", json!([{"kind": "disagreement"}])),
    ] {
        let c = after(&[], &[setup_with(part, value)]);
        comes_in(&c, &[json!({"about": "setup", "part": part})]);
    }
    let on = json!({"command": "set_independent", "on": true});
    let off = json!({"command": "set_independent", "on": false});
    let change = [json!({"about": "independent"})];
    comes_in(&after(&[], from_ref(&on)), &change);
    comes_in(&after(&[on], &[off]), &change);

    // Two parts changed apart from each other both hold.
    let mut c = apart(
        &[],
        &[setup_with("page_size", json!(20))],
        &[setup_with("layout", json!("list"))],
    );
    c.merge("ana", "bo");
    let setup = c.s("ana").setup().0;
    let setup = serde_json::to_value(setup).unwrap();
    assert_eq!(
        (&setup["page_size"], &setup["layout"]),
        (&json!(20), &json!("list"))
    );
}

#[test]
fn what_both_changed_has_to_be_settled() {
    let both = json!({"why": "both_changed"});
    let changed = |ana, bo, change| conflicts(&apart(&[], &[ana], &[bo]), &change, &both);
    changed(
        edit("$joy", "name", "Delight"),
        edit("$joy", "name", "Happiness"),
        node("$joy", "name"),
    );
    changed(
        edit("$joy", "description", "One"),
        edit("$joy", "description", "Two"),
        node("$joy", "description"),
    );
    changed(
        edit("$joy", "color", "#112233"),
        edit("$joy", "color", "#445566"),
        node("$joy", "color"),
    );
    changed(
        put("$joy", Some("$rest")),
        put("$joy", None),
        node("$joy", "parent"),
    );
    changed(
        merge("$joy", "$fear"),
        merge("$joy", "$other"),
        node("$joy", "merged_into"),
    );
    changed(
        agree("u1", json!(["$joy"])),
        agree("u1", json!(["$fear"])),
        json!({"about": "consensus", "codebook": BOOK, "unit": "u1"}),
    );
    changed(
        setup_with("page_size", json!(20)),
        setup_with("page_size", json!(30)),
        json!({"about": "setup", "part": "page_size"}),
    );
    let rename = |name| json!({"command": "rename_codebook", "codebook": BOOK, "name": name});
    changed(
        rename("Mine"),
        rename("Theirs"),
        json!({"about": "codebook", "codebook": BOOK, "part": "name"}),
    );
    let more =
        |batch| json!({"act": "add", "batch": batch, "units": {"u1": format!("in {batch}")}});
    let c = apart(&[], &[more(3)], &[more(4)]);
    let taken = c.open("ana", "bo");
    let open: Vec<_> = taken.changes().filter(|c| c.is_open()).collect();
    assert_eq!(
        json!(abouts(open.into_iter())),
        json!([{"about": "unit", "unit": "u1"}])
    );
}

#[test]
fn the_same_change_made_twice_is_not_new() {
    for change in [
        edit("$joy", "name", "Delight"),
        put("$joy", Some("$rest")),
        merge("$joy", "$fear"),
        on_node("delete_node", "$joy"),
        agree("u1", json!(["$joy"])),
        setup_with("page_size", json!(20)),
        leave_out(json!({"kind": "units", "units": ["u1"]})),
    ] {
        let change = from_ref(&change);
        let c = apart(&[], change, change);
        assert_nothing(c.open("ana", "bo").changes(), "new");
    }
}

#[test]
fn different_orders_are_not_worth_a_question() {
    let c = apart(
        &[create("code", "Calm", Some("$affect"), "calm")],
        &[put("$joy", Some("$affect"))],
        &[put("$fear", Some("$affect"))],
    );
    let taken = c.open("ana", "bo");
    let order = json!({"about": "order", "codebook": BOOK, "group": "$affect"});
    assert_eq!(json!(abouts(taken.changes())), c.fill(&json!([order])));
    assert_eq!(fates(&taken), [Fate::Leave {}]);
}

fn since(nodes: Value, uses: usize) -> Value {
    json!({"why": "changed_since", "nodes": nodes, "uses": uses})
}

#[test]
fn a_deletion_has_to_be_settled_if_my_copy_went_on() {
    let deleted = node("$joy", "deleted");
    let delete = on_node("delete_node", "$joy");
    let edited = edit("$joy", "description", "Any");
    let c = apart(&[], &[edited], from_ref(&delete));
    conflicts(&c, &deleted, &since(json!(["$joy"]), 0));
    let c = apart(&[], &[codes("u2", &["$joy"])], &[delete]);
    conflicts(&c, &deleted, &since(json!([]), 1));

    // What I put into a group in the meantime is not deleted with it.
    let into = create("code", "Calm", Some("$affect"), "calm");
    let mut c = apart(&[], &[into], &[on_node("delete_node", "$affect")]);
    let taken = c.open("ana", "bo");
    let open = taken.changes().next().unwrap();
    assert_eq!(
        serde_json::to_value(&open.why).unwrap(),
        c.fill(&since(json!(["$affect"]), 0))
    );
    let mut taken = c.open("ana", "bo");
    take_everything(&mut taken);
    c.finish("ana", &taken);
    let state = c.s("ana").effective();
    assert!(!state.is_live(&c.node("$joy")) && !state.is_live(&c.node("$affect")));
    assert_eq!(state.roots, [c.node("$rest"), c.node("$calm")]);
}

#[test]
fn my_deletion_has_to_be_settled_if_the_other_copy_went_on() {
    let went_on = [edit("$joy", "description", "Any"), codes("u2", &["$joy"])];
    let mut c = apart(&[], &[on_node("delete_node", "$joy")], &went_on);
    let taken = c.open("ana", "bo");
    let open: Vec<_> = taken.changes().filter(|c| c.is_open()).collect();
    let why = c.fill(&since(json!(["$joy"]), 1));
    assert_eq!(
        json!(abouts(open.iter().copied())),
        c.fill(&json!([node("$joy", "deleted")]))
    );
    assert_eq!(
        (&open[0].by, serde_json::to_value(&open[0].why).unwrap()),
        (&None, why)
    );
    let mut stays = c.clone();
    let mut taken = c.open("ana", "bo");
    leave_everything(&mut taken);
    stays.finish("ana", &taken);
    assert!(!stays.s("ana").effective().is_live(&c.node("$joy")));
    // To take it in is to restore it.
    let mut taken = c.open("ana", "bo");
    take_everything(&mut taken);
    c.finish("ana", &taken);
    assert_eq!(seen(c.s("ana")), seen(c.s("bo")));
}

#[test]
fn moves_and_merges_that_cannot_both_hold_have_to_be_settled() {
    let cannot = |id| json!({"why": "cannot_both_hold", "nodes": [id]});
    let c = apart(
        &[],
        &[put("$rest", Some("$affect"))],
        &[put("$affect", Some("$rest"))],
    );
    conflicts(&c, &node("$affect", "parent"), &cannot("$rest"));
    for (a, b) in [("$joy", "$fear"), ("$affect", "$rest")] {
        let c = apart(&[], &[merge(a, b)], &[merge(b, a)]);
        conflicts(&c, &node(b, "merged_into"), &cannot(a));
    }
}

/// Both made a code called the same in the same group and used it, Bo with this description.
fn made_twice(mine: &str, theirs: &str) -> Copies {
    let create = |name: &str, description: &str, called: &str| {
        let mut json = create("code", name, Some("$affect"), called);
        json["description"] = json!(description);
        json
    };
    apart(
        &[],
        &[create("Calm", mine, "calm"), codes("u2", &["$calm"])],
        &[create("calm ", theirs, "quiet"), codes("u2", &["$quiet"])],
    )
}

/// The codes that are called so, and who has them on which units.
fn who_has(c: &Copies, copy: &str, name: &str) -> Vec<(NodeId, Vec<String>)> {
    let state = c.s(copy).effective();
    let called = state.displayed().into_iter();
    let called = called.filter(|id| state.nodes[id].name.trim().eq_ignore_ascii_case(name));
    let mut out = Vec::new();
    for id in called {
        let mut who = Vec::new();
        for (coder, of) in &state.coders {
            for (unit, codes) in &of.codes {
                if codes.iter().any(|code| Some(code) == id.as_code()) {
                    who.push(format!("{} {unit}", &coder.as_str()[..2]));
                }
            }
        }
        out.push((id, who));
    }
    out
}

#[test]
fn a_code_made_twice_becomes_one() {
    let mut c = made_twice("", "At ease");
    let taken = c.open("ana", "bo");
    let same = json!({"fate": "same", "node": "$calm", "description": null});
    assert_eq!(
        serde_json::to_value(fates(&taken)).unwrap(),
        c.fill(&json!([same, {"fate": "take"}]))
    );
    let bo_first = {
        let mut c = c.clone();
        c.merge("bo", "ana");
        c.merge("ana", "bo");
        c
    };
    // Both find out by themselves, and then hear of each other.
    let mut both = c.clone();
    let (to_ana, to_bo) = (c.open("ana", "bo"), c.open("bo", "ana"));
    both.finish("ana", &to_ana);
    both.finish("bo", &to_bo);
    both.in_step("ana", "bo");
    c.finish("ana", &taken);
    c.merge("bo", "ana");
    let stays = c.node("$calm").min(c.node("$quiet"));
    // It is called as whoever matched them first had it. If both did, that depends on the ids.
    let either = if stays == c.node("$calm") {
        "calm"
    } else {
        "Calm"
    };
    for (c, name) in [(&c, "Calm"), (&bo_first, "calm"), (&both, either)] {
        for copy in ["ana", "bo"] {
            let state = c.s(copy).effective();
            assert_eq!(
                who_has(c, copy, "calm"),
                [(stays.clone(), vec!["an u2".into(), "bo u2".into()])]
            );
            let node = &state.nodes[&stays];
            assert_eq!(
                (node.name.trim(), node.description.as_str()),
                (name, "At ease")
            );
            assert_eq!(node.parent.as_ref(), c.node("$affect").as_group());
        }
        assert_nothing(c.open("ana", "bo").changes(), "new");
    }
}

#[test]
fn one_description_is_chosen_for_a_code_made_twice() {
    let c = made_twice("Not upset", "At ease");
    let taken = c.open("ana", "bo");
    let open = taken.changes().next().unwrap();
    let why = json!({"why": "other_description", "node": "$calm"});
    assert!(open.is_open());
    assert_eq!(serde_json::to_value(&open.why).unwrap(), c.fill(&why));

    let settle = |choice: Value| {
        let mut taken = c.open("ana", "bo");
        decide(&mut taken, &c, &new_node("$quiet"), choice);
        let mut c = c.clone();
        c.finish("ana", &taken);
        let called = who_has(&c, "ana", "calm");
        let state = c.s("ana").effective();
        let described = called
            .iter()
            .map(|(id, _)| state.nodes[id].description.clone());
        described.collect::<BTreeSet<_>>()
    };
    let same = |text| json!({"choice": "same_as", "node": "$calm", "description": text});
    let descriptions = |all: &[&str]| all.iter().map(|d| (*d).to_owned()).collect();
    assert_eq!(settle(same("Neither")), descriptions(&["Neither"]));
    let theirs = descriptions(&["At ease"]);
    assert_eq!(settle(json!({"choice": "take"})), theirs);
    let two = descriptions(&["Not upset", "At ease"]);
    assert_eq!(settle(json!({"choice": "separate"})), two);
    let mine = descriptions(&["Not upset"]);
    assert_eq!(settle(json!({"choice": "leave"})), mine);
}

#[test]
fn a_code_with_the_name_of_one_elsewhere_has_to_be_settled() {
    let mut c = apart(
        &[],
        &[create("code", "Calm", Some("$affect"), "calm")],
        &[
            create("code", "Calm", None, "quiet"),
            codes("u2", &["$quiet"]),
        ],
    );
    let taken = c.open("ana", "bo");
    let open = taken.changes().next().unwrap();
    let why = json!({"why": "same_name", "nodes": ["$calm"]});
    assert!(open.is_open());
    assert_eq!(serde_json::to_value(&open.why).unwrap(), c.fill(&why));
    // Until then, what was coded with it is there to be seen.
    let coded = taken.detail(&serde_json::from_value(c.fill(&coding("$bo", "u2"))).unwrap());
    let coded = c.read(&serde_json::to_value(&coded.unwrap().item.changes[0].theirs).unwrap());
    assert_eq!(coded["codes"], json!(["Calm"]));
    // It cannot be the same as a group, or as something that is not there.
    let new = new_node("$quiet");
    for node in ["$affect", "$quiet"] {
        let mut taken = c.open("ana", "bo");
        decide(
            &mut taken,
            &c,
            &new,
            json!({"choice": "same_as", "node": node}),
        );
        assert!(taken.changes().next().unwrap().is_open());
    }
    let mut taken = c.open("ana", "bo");
    decide(
        &mut taken,
        &c,
        &new,
        json!({"choice": "same_as", "node": "$calm"}),
    );
    c.finish("ana", &taken);
    let stays = c.node("$calm").min(c.node("$quiet"));
    assert_eq!(
        who_has(&c, "ana", "calm"),
        [(stays.clone(), vec!["bo u2".to_owned()])]
    );
    let parent = &c.s("ana").effective().nodes[&stays].parent;
    assert_eq!(parent.as_ref(), c.node("$affect").as_group());
}

#[test]
fn a_group_made_twice_becomes_one_with_what_is_in_both() {
    let place = |called: &str, codes: [(&str, &str); 2]| {
        let mut all = vec![create("group", "Place", None, called)];
        let into = format!("${called}");
        all.extend(codes.map(|(name, called)| create("code", name, Some(&into), called)));
        all
    };
    let mut c = apart(
        &[],
        &place("place", [("Home", "home"), ("Work", "work")]),
        &place("site", [("School", "school"), ("home", "house")]),
    );
    c.merge("ana", "bo");
    c.merge("bo", "ana");
    for copy in ["ana", "bo"] {
        let state = c.s(copy).effective();
        let group = c.node("$place").min(c.node("$site"));
        let inside = &state.nodes[&group].children;
        let names: Vec<&str> = inside
            .iter()
            .map(|id| state.nodes[id].name.as_str())
            .collect();
        assert_eq!(names, ["Home", "Work", "School"]);
    }
}

#[test]
fn what_is_in_a_new_group_is_left_out_with_it_but_not_before() {
    let c = apart(
        &[],
        &[create("group", "Place", Some("$rest"), "place")],
        &[
            create("group", "Place", None, "site"),
            create("code", "School", Some("$site"), "school"),
            put("$joy", Some("$site")),
            codes("u2", &["$school"]),
        ],
    );
    let mut taken = c.open("ana", "bo");
    assert_eq!(fates(&taken).len(), 4);
    let (site, school) = (new_node("$site"), new_node("$school"));
    let fate = |taken: &Incoming, about: &Value| {
        let about = serde_json::from_value(c.fill(about)).unwrap();
        let detail = taken.detail(&about).unwrap();
        let gone = detail.item.node.unwrap().gone;
        let fates = detail.item.changes.into_iter().map(|c| c.change.fate);
        (fates.collect::<Vec<_>>(), gone)
    };
    assert_eq!(fate(&taken, &site), (vec![Fate::Open {}], false));
    assert_eq!(fate(&taken, &school), (vec![Fate::Take {}], false));
    let moved = new_node("$joy");
    assert_eq!(fate(&taken, &moved), (vec![Fate::Take {}], false));

    decide(&mut taken, &c, &site, json!({"choice": "leave"}));
    assert_eq!(fate(&taken, &site), (vec![Fate::Leave {}], true));
    assert_eq!(fate(&taken, &school), (vec![Fate::Leave {}], true));
    assert_eq!(fate(&taken, &moved), (vec![Fate::Leave {}], false));
}

#[test]
fn what_i_locked_stays_as_it_is_unless_i_say_so() {
    let lock = |on| json!({"command": "lock_codebook", "codebook": BOOK, "locked": on});
    let name = node("$joy", "name");
    let c = apart(&[], &[lock(true)], &[edit("$joy", "name", "Delight")]);
    let taken = c.open("ana", "bo");
    assert_eq!(json!(abouts(taken.changes())), c.fill(&json!([name])));
    assert_eq!(fates(&taken), [Fate::Leave {}]);

    let called = |c: &Copies, copy: &str| {
        let state = c.s(copy).effective();
        let locked = state.books[&state.codebook].locked();
        (state.nodes[&c.node("$joy")].name.clone(), locked)
    };
    let mut left = c.clone();
    left.finish("ana", &taken);
    assert_eq!(called(&left, "ana"), ("Joy".to_owned(), true));
    left.merge("bo", "ana");
    assert_eq!(called(&left, "bo"), ("Joy".to_owned(), true));
    // Unlocking it later does not bring back what was left out.
    left.act("ana", &lock(false));
    assert_eq!(called(&left, "ana"), ("Joy".to_owned(), false));

    let mut taken = c.open("ana", "bo");
    decide(&mut taken, &c, &name, json!({"choice": "take"}));
    let mut c = c;
    c.finish("ana", &taken);
    c.merge("bo", "ana");
    for copy in ["ana", "bo"] {
        assert_eq!(called(&c, copy), ("Delight".to_owned(), true));
    }
}

#[test]
fn a_lock_that_sets_back_what_i_changed_has_to_be_settled() {
    let lock = json!({"command": "lock_codebook", "codebook": BOOK, "locked": true});
    let c = apart(&[], &[edit("$joy", "name", "Delight")], &[lock]);
    let locked = json!({"about": "codebook", "codebook": BOOK, "part": "locked"});
    conflicts(&c, &locked, &since(json!(["$joy"]), 0));
}

#[test]
fn my_own_work_comes_from_another_computer() {
    let mut c = after(&[], &[]);
    c.second("ana", "desk");
    c.act("ana", &codes("u2", &["$joy"]));
    c.act("desk", &codes("u3", &["$fear"]));
    let two = json!({"command": "create_codebook", "name": "Two", "from": BOOK, "as": "two"});
    c.act("desk", &two);
    c.act(
        "desk",
        &json!({"command": "use_codebook", "codebook": "$two"}),
    );
    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Hm", "as": "hm"});
    c.act("desk", &say);
    let taken = c.open("ana", "desk");
    let new: Vec<_> = taken.changes().map(|c| c.change.section()).collect();
    use Section::{Codebooks, Codings, Comments, Project};
    assert_eq!(new, [Codebooks, Project, Codings, Codings, Comments]);
    assert!(taken.changes().all(|c| !c.ask));
    c.finish("ana", &taken);
    c.merge("desk", "ana");
    assert_alike(
        c.s("desk").project(),
        c.s("ana").project(),
        "not the same on both",
    );

    // The same unit coded differently on both has to be settled, wherever it was done last.
    c.act("ana", &codes("u4", &["$joy"]));
    c.act("desk", &codes("u4", &["$fear"]));
    for (into, from, kept, other) in [
        ("ana", "desk", "$joy", "$fear"),
        ("desk", "ana", "$fear", "$joy"),
    ] {
        for (choice, code) in [("leave", kept), ("take", other)] {
            let mut c = c.clone();
            let mut taken = c.open(into, from);
            let open: Vec<_> = taken.changes().filter(|c| c.is_open()).collect();
            let u4 = coding("$ana", "u4");
            assert_eq!(json!(abouts(open.into_iter())), c.fill(&json!([u4])));
            decide(&mut taken, &c, &u4, json!({"choice": choice}));
            c.finish(into, &taken);
            assert_nothing(c.open(into, from).changes(), "asked again");
            c.merge(from, into);
            for copy in ["ana", "desk"] {
                let work = &seen(c.s(copy))["work"][c.id("$ana")];
                assert_eq!(work["codes on u4"], json!([c.id("$two"), [c.id(code)]]));
            }
        }
    }
}

#[test]
fn an_older_version_of_my_own_work_is_not_new() {
    let mut c = after(&[codes("u2", &["$joy"])], &[]);
    c.act("ana", &codes("u2", &["$fear"]));
    c.act(
        "ana",
        &json!({"command": "set_codes", "units": ["u1"], "remove": ["$joy"]}),
    );
    let taken = c.open("ana", "bo");
    assert_nothing(taken.changes(), "new");
    assert_eq!(taken.unseen(), 2);
}

#[test]
fn one_decision_can_be_about_many_changes() {
    let mut c = with_cy();
    c.act("bo", &codes("u2", &["$joy"]));
    c.act("bo", &edit("$joy", "name", "Delight"));
    let coder = |name: &str| serde_json::from_value(json!(c.id(name))).unwrap();
    let out = |taken: &Incoming| -> Vec<Value> {
        let left = taken.changes().filter(|c| c.fate == Fate::Leave {});
        abouts(left)
    };
    let expect = |all: Value| c.fill(&all).as_array().unwrap().clone();
    let of_cy = json!({"about": "comment", "coder": "$cy", "comment": "$hm"});
    let joy = node("$joy", "name");
    let mut taken = c.open("ana", "bo");
    let all = |section, by| Which::All {
        section,
        by,
        asked: false,
    };
    let codings = all(Some(Section::Codings), None);
    taken.decide([codings.clone()], Some(Choice::Leave {}));
    let both = json!([coding("$bo", "u2"), coding("$cy", "u2")]);
    assert_eq!(out(&taken), expect(both));
    // The later of two decisions counts, whether it is about one change or many.
    decide(
        &mut taken,
        &c,
        &coding("$bo", "u2"),
        json!({"choice": "take"}),
    );
    assert_eq!(out(&taken), expect(json!([coding("$cy", "u2")])));
    taken.decide([codings.clone()], Some(Choice::Leave {}));
    assert_eq!(out(&taken).len(), 2);
    taken.decide([codings], None);
    assert_eq!(out(&taken), expect(json!([])));
    taken.decide(
        [all(Some(Section::Codings), Some(coder("$cy")))],
        Some(Choice::Leave {}),
    );
    assert_eq!(out(&taken), expect(json!([coding("$cy", "u2")])));
    taken.decide([all(None, Some(coder("$bo")))], Some(Choice::Leave {}));
    assert_eq!(
        out(&taken),
        expect(json!([joy, coding("$bo", "u2"), coding("$cy", "u2")]))
    );
    taken.decide([all(None, None)], Some(Choice::Take {}));
    assert_eq!(out(&taken), expect(json!([])));
    decide(&mut taken, &c, &of_cy, json!({"choice": "leave"}));
    assert_eq!(out(&taken), expect(json!([of_cy])));
}

#[test]
fn what_has_to_be_decided_is_not_decided_along_with_the_rest() {
    let c = apart(
        &[],
        &[edit("$joy", "name", "Delight")],
        &[
            edit("$joy", "name", "Happiness"),
            edit("$fear", "name", "Terror"),
        ],
    );
    let fates = |taken: &Incoming| {
        ["$joy", "$fear"].map(|code| {
            let about = c.fill(&node(code, "name"));
            let mut changes = taken.changes();
            let change = changes.find(|c| json!(c.change) == about);
            change.unwrap().fate.clone()
        })
    };
    let all = |asked| {
        [Which::All {
            section: Some(Section::Codebooks),
            by: None,
            asked,
        }]
    };
    let mut taken = c.open("ana", "bo");
    taken.decide(all(false), Some(Choice::Leave {}));
    assert_eq!(fates(&taken), [Fate::Open {}, Fate::Leave {}]);
    taken.decide(all(true), Some(Choice::Take {}));
    assert_eq!(fates(&taken), [Fate::Take {}, Fate::Leave {}]);
}

#[test]
fn a_merge_says_which_units_were_coded() {
    let bo = [
        codes("u2", &["$joy"]),
        codes("u3", &["$fear"]),
        codes("u4", &["$joy"]),
    ];
    let mut c = after(&[], &bo);
    let mut taken = c.open("ana", "bo");
    decide(
        &mut taken,
        &c,
        &coding("$bo", "u3"),
        json!({"choice": "leave"}),
    );
    let merged = taken.accept(100, common::entropy(7)).unwrap();
    let coded: Vec<_> = merged.coded.iter().map(|unit| unit.as_str()).collect();
    assert_eq!(coded, ["u2", "u4"]);
    c.finish("ana", &taken);
    assert_eq!(&merged.project.data, &c.s("ana").project().data);
}

#[test]
fn decisions_can_be_kept_and_are_asked_for_again_if_i_changed_the_same() {
    let mut c = apart(
        &[],
        &[
            edit("$joy", "name", "Delight"),
            edit("$fear", "name", "Dread"),
        ],
        &[
            edit("$joy", "name", "Happiness"),
            edit("$fear", "name", "Terror"),
        ],
    );
    let mut taken = c.open("ana", "bo");
    decide(
        &mut taken,
        &c,
        &node("$joy", "name"),
        json!({"choice": "write", "text": "Bliss"}),
    );
    decide(
        &mut taken,
        &c,
        &node("$fear", "name"),
        json!({"choice": "take"}),
    );
    let kept = serde_json::to_string(taken.decisions()).unwrap();
    c.act("ana", &edit("$fear", "name", "Panic"));
    c.act("ana", &codes("u2", &["$joy"]));
    let again = file(c.s("bo"));
    let again = Incoming::open(c.s("ana"), &again, serde_json::from_str(&kept).unwrap()).unwrap();
    let fate = |id: &str| {
        let about = c.fill(&node(id, "name"));
        let mut changes = again.changes();
        let change = changes.find(|c| serde_json::to_value(&c.change).unwrap() == about);
        change.unwrap().fate.clone()
    };
    assert_eq!(
        fate("$joy"),
        Fate::Write {
            text: "Bliss".into()
        }
    );
    assert_eq!(fate("$fear"), Fate::Open {});
    // Without that, everything is as it was decided.
    c.finish("ana", &taken);
    assert_eq!(c.s("ana").effective().nodes[&c.node("$joy")].name, "Bliss");
    assert_eq!(
        c.s("ana").effective().nodes[&c.node("$fear")].name,
        "Terror"
    );
}

#[test]
fn a_text_that_cannot_be_a_name_settles_nothing() {
    let c = apart(
        &[],
        &[edit("$joy", "name", "Delight")],
        &[edit("$joy", "name", "Happiness")],
    );
    let too_long = "x".repeat(201);
    for text in ["", "  ", "two\nlines", &too_long] {
        let mut taken = c.open("ana", "bo");
        decide(
            &mut taken,
            &c,
            &node("$joy", "name"),
            json!({"choice": "write", "text": text}),
        );
        assert_eq!(fates(&taken), [Fate::Open {}], "{text:?}");
    }
}

#[test]
fn notes_become_comments() {
    let mut c = after(&[], &[edit("$joy", "name", "Delight")]);
    let mut taken = c.open("ana", "bo");
    let on = |json: Value| serde_json::from_value(c.fill(&json)).unwrap();
    let unit = || on(json!({"kind": "unit", "unit": "u1"}));
    taken.note(unit(), "Never mind".into()).unwrap();
    taken
        .note(on(json!({"kind": "node", "node": "$joy"})), "First".into())
        .unwrap();
    taken
        .note(on(json!({"kind": "node", "node": "$joy"})), "Why?".into())
        .unwrap();
    taken.note(unit(), " ".into()).unwrap();
    for refused in [
        (json!({"kind": "unit", "unit": "u9"}), "Hm".to_owned()),
        (
            json!({"kind": "node", "node": "c_9999999999"}),
            "Hm".to_owned(),
        ),
        (json!({"kind": "unit", "unit": "u1"}), "x".repeat(10_001)),
    ] {
        assert!(taken.note(on(refused.0), refused.1).is_err());
    }
    c.finish("ana", &taken);
    let ana = c.s("ana").identity().unwrap();
    let mine = &c.s("ana").project().coders[ana];
    let said: Vec<_> = mine.comments().map(|(_, c)| c.v.text.as_str()).collect();
    assert_eq!(said, ["Why?"]);
    assert!(mine.code_comments.contains_key(&c.node("$joy")));
}

#[test]
fn what_the_other_copy_does_not_know_is_counted() {
    let mut c = after(&[], &[]);
    c.act("ana", &codes("u2", &["$joy"]));
    c.act("ana", &edit("$joy", "name", "Delight"));
    c.act("ana", &create("code", "Calm", None, "calm"));
    let taken = c.open("ana", "bo");
    assert_nothing(taken.changes(), "new");
    assert_eq!(taken.unseen(), 3);
    assert_eq!(c.open("bo", "ana").unseen(), 0);
    let origin = taken.origin().unwrap();
    assert_eq!(
        origin.by.as_ref().map(ToString::to_string).as_deref(),
        Some(c.id("$bo"))
    );
}

#[test]
fn the_codebook_i_code_with_can_differ_between_my_computers() {
    let mut c = after(&[], &[]);
    for (name, called) in [("Two", "two"), ("Three", "three")] {
        let book = json!({"command": "create_codebook", "name": name, "from": BOOK, "as": called});
        c.act("ana", &book);
    }
    c.second("ana", "desk");
    let use_one = |id: &str| json!({"command": "use_codebook", "codebook": id});
    c.act("desk", &use_one("$three"));
    let uses = json!({"about": "uses"});
    let new = c.open("ana", "desk");
    let new = new
        .changes()
        .find(|c| c.change.section() == Section::Project);
    assert!(new.is_some_and(|change| !change.ask && change.fate == Fate::Take {}));
    c.act("ana", &use_one("$two"));
    for (choice, book) in [("leave", "$two"), ("take", "$three")] {
        let mut taken = c.open("ana", "desk");
        decide(&mut taken, &c, &uses, json!({"choice": choice}));
        // The codes were written anew with either.
        let u1 = coding("$ana", "u1");
        decide(&mut taken, &c, &u1, json!({"choice": choice}));
        let mut c = c.clone();
        c.finish("ana", &taken);
        c.merge("desk", "ana");
        for copy in ["ana", "desk"] {
            assert_eq!(c.s(copy).my_codebook().as_str(), c.id(book));
        }
    }
}

/// Why a file cannot be taken in.
fn refused(s: &Session, file: &[u8]) -> CoreError {
    match Incoming::open(s, file, Decisions::default()) {
        Ok(_) => panic!("it is taken in"),
        Err(e) => e,
    }
}

#[test]
fn a_file_that_cannot_be_merged_is_refused_with_the_reason() {
    let c = after(&[], &[]);
    let (ana, bo) = (c.s("ana"), c.s("bo").project());
    let changed = |change: &dyn Fn(&mut Project)| {
        let mut project = bo.clone();
        change(&mut project);
        file(&Session::new(project, 1))
    };
    let e = refused(
        ana,
        &changed(&|p| {
            let other = ProjectId::parse("p_0000000009").unwrap();
            p.info.project = other.clone();
            p.info.name = "Another".into();
            p.coders
                .values_mut()
                .for_each(|d| d.project = other.clone());
            let mut batches = p.data.batches().to_vec();
            batches.iter_mut().for_each(|b| b.project = other.clone());
            p.data = Data::new(batches).unwrap();
        }),
    );
    assert_eq!(e.code, ErrorCode::WrongProject);
    assert_eq!(
        e.message,
        "the file is of another project, \"Another\", not of \"Test\""
    );

    let e = refused(ana, &changed(&|p| p.info.name = "Another".into()));
    assert_eq!(e.code, ErrorCode::InvalidFile);
    assert!(e.message.contains("project.json"), "{e:?}");

    let e = refused(
        ana,
        &changed(&|p| {
            let mut batches = p.data.batches().to_vec();
            batches[1].added += 1;
            p.data = Data::new(batches).unwrap();
        }),
    );
    assert_eq!(e.code, ErrorCode::InvalidFile);
    assert!(
        e.message.contains("is not the same in both copies"),
        "{e:?}"
    );

    let e = refused(
        ana,
        &changed(&|p| {
            for n in 0..99 {
                let id = CoderId::parse(&format!("extra-{n:04}")).unwrap();
                let doc = CoderDoc::new(
                    p.info.project.clone(),
                    id.clone(),
                    Reg::new(1, "Extra".into()),
                );
                p.coders.insert(id, doc);
            }
            p.coders.remove(ana.identity().unwrap());
        }),
    );
    assert_eq!(e.code, ErrorCode::LimitExceeded);
    assert!(e.message.contains("101 coders; at most 100"), "{e:?}");

    let whole = file(c.s("bo"));
    for damaged in [&whole[..whole.len() / 2], b"PK", b""] {
        assert_eq!(refused(ana, damaged).code, ErrorCode::InvalidFile);
    }
    let nobody = Session::new(ana.project().clone(), 1);
    assert_eq!(refused(&nobody, &whole).message, "choose who you are first");
}

#[test]
fn a_file_cannot_hide_a_comment_behind_one_with_the_same_id() {
    let say = |text: &str, called: &str| {
        let on = json!({"kind": "unit", "unit": "u1"});
        json!({"command": "add_comment", "on": on, "text": text, "as": called})
    };
    let mut c = after(&[], &[say("So?", "so")]);
    c.act("ana", &say("Hm", "hm"));
    let id = |name: &str| CommentId::parse(c.id(name)).unwrap();
    let moved = |coder: &str, from: (&str, &str), to: (&str, &str)| {
        let whole = if coder == "$ana" { "ana" } else { "bo" };
        let mut project = c.s(whole).project().clone();
        let coder = CoderId::parse(c.id(coder)).unwrap();
        let units = &mut project.coders.get_mut(&coder).unwrap().units;
        let comment = units.get_mut(&common::unit(from.0)).unwrap();
        let comment = comment.comments.remove(&id(from.1)).unwrap();
        let there = units.entry(common::unit(to.0)).or_default();
        there.comments.insert(id(to.1), comment);
        let e = refused(c.s("ana"), &file(&Session::new(project, 1)));
        assert_eq!(e.code, ErrorCode::InvalidFile);
        let expected = format!("two comments have the id {}", c.id(to.1));
        assert!(e.message.starts_with(&expected), "{e:?}");
    };
    // Bo's with the id of one of Ana's, which their copy does not have; and Ana's own on another
    // unit in a copy of theirs.
    moved("$bo", ("u1", "$so"), ("u1", "$hm"));
    moved("$ana", ("u1", "$hm"), ("u2", "$hm"));
}

#[test]
fn a_file_from_the_end_of_time_changes_nothing() {
    let c = after(&[], &[]);
    let mut project = c.s("bo").project().clone();
    let bo = CoderId::parse(c.id("$bo")).unwrap();
    project.coders.get_mut(&bo).unwrap().name = Reg::new(MAX_TIME_MS, "Bo".into());
    let taken = incoming(c.s("ana"), &file(&Session::new(project, 1)));
    let e = taken.accept(5000, [0; 16]).unwrap_err();
    assert!(e.message.contains("no stamp is left"), "{e:?}");
}
