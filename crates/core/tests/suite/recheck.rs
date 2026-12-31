//! What a coder should look at again (SPEC §4.12; FORMATS §5.13): which changes make a unit one to
//! re-check, whoever made them, and what takes it from the list.

use std::collections::BTreeMap;

use crate::common;
use crate::common::merging::leave_everything;
use crate::common::pair::{Copies, codes, create, edit, merge, on_node};
use crate::common::{ask, command, entropy, found, page, run};
use annotation_station_core::error::ErrorCode;
use annotation_station_core::ids::CodebookId;
use annotation_station_core::incoming::{Choice, Section, Which};
use annotation_station_core::session::Session;
use serde_json::{Value, json};

fn nothing_applies(unit: &str) -> Value {
    json!({"command": "set_nothing_applies", "units": [unit], "on": true})
}

fn still_right(units: &[&str], on: bool) -> Value {
    json!({"command": "set_checked", "units": units, "on": on})
}

/// A change of a code in a few words.
fn in_words(news: &Value) -> String {
    let of = |key: &str| news[key].as_str().unwrap().to_owned();
    let into = news["into"]["name"].as_str();
    let into = into.map_or(String::new(), |into| format!(" into {into}"));
    format!("{} {}{into}", of("change"), of("name"))
}

/// Which units somebody should look at again, and why. Wherever it is asked, the answer is the
/// same.
fn why(s: &Session) -> Value {
    let mut out = json!({});
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    let mut values = 0;
    for unit in page(s) {
        let news = &unit["recheck"];
        if news.is_null() {
            continue;
        }
        let mut why: Vec<String> = Vec::new();
        for change in news["codes"].as_array().unwrap() {
            why.push(in_words(change));
            *counted.entry(in_words(change)).or_default() += 1;
        }
        if !news["values"].is_null() {
            why.push("values".into());
            values += 1;
        }
        assert!(!why.is_empty(), "{unit} is listed for nothing");
        out[unit["id"].as_str().unwrap()] = json!(why);
    }
    let units: Vec<_> = out.as_object().unwrap().keys().cloned().collect();
    let all = ask(s, json!({"query": "recheck"}));
    assert_eq!(all["units"], json!(units));
    assert_eq!(all["values"], json!(values));
    let codes = all["codes"].as_array().unwrap().iter();
    let codes = codes.map(|c| (in_words(c), c["units"].as_u64().unwrap() as usize));
    assert_eq!(codes.collect::<BTreeMap<_, _>>(), counted);
    assert_eq!(found(s, &json!({"kind": "to_recheck"})), units);
    let project = ask(s, json!({"query": "project"}));
    assert_eq!(project["to_recheck"], json!(units.len()));
    out
}

#[test]
fn what_i_change_myself_concerns_what_i_coded_before() {
    let mut c = Copies::new();
    let nothing = json!({});
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &nothing_applies("u3"));
    assert_eq!(why(c.s("ana")), nothing);

    // A new code could apply to any of them, but not to one that is not coded yet.
    c.act("ana", &create("code", "Calm", Some("$affect"), "calm"));
    let new = json!(["added Calm"]);
    assert_eq!(why(c.s("ana")), json!({"u1": new, "u2": new, "u3": new}));
    // Another look takes them from the list, whether the codes change or not.
    c.act("ana", &still_right(&["u1"], true));
    c.act("ana", &codes("u2", &["$calm"]));
    assert_eq!(why(c.s("ana")), json!({"u3": new}));

    // Better names, saying what a code was taken for all along, and groups change nothing.
    c.act("ana", &edit("$joy", "name", "Gladness"));
    c.act("ana", &edit("$joy", "description", "Being glad"));
    c.act("ana", &create("group", "More", None, "more"));
    c.act("ana", &edit("$affect", "description", "What one feels"));
    c.act(
        "ana",
        &edit("$affect", "description", "What somebody feels"),
    );
    assert_eq!(why(c.s("ana")), json!({"u3": new}));
    // To take a code for something else does.
    c.act("ana", &edit("$joy", "description", "Being glad for others"));
    let described = json!(["described Gladness"]);
    assert_eq!(why(c.s("ana")), json!({"u1": described, "u3": new}));
    c.act("ana", &edit("$joy", "description", ""));
    assert_eq!(why(c.s("ana")), json!({"u3": new}));

    c.act("ana", &merge("$fear", "$joy"));
    let merged = json!(["merged Fear into Gladness"]);
    assert_eq!(why(c.s("ana")), json!({"u2": merged, "u3": new}));
    c.act("ana", &on_node("delete_node", "$calm"));
    // A code that is gone is no longer one to consider.
    let both = json!(["deleted Calm", "merged Fear into Gladness"]);
    assert_eq!(why(c.s("ana")), json!({"u2": both}));
    // Without any of its codes, a unit is not coded any more, but it was.
    c.act("ana", &on_node("delete_node", "$joy"));
    let gone = json!({"u1": ["deleted Gladness"], "u2": ["deleted Fear", "deleted Calm"]});
    assert_eq!(why(c.s("ana")), gone);
    assert_eq!(page(c.s("ana"))[0]["codes"][c.id("$ana")], Value::Null);

    // What is as it was is no reason any more. That Calm is new still is.
    c.act("ana", &on_node("restore_node", "$joy"));
    c.act("ana", &on_node("restore_node", "$calm"));
    assert_eq!(why(c.s("ana")), json!({"u2": merged, "u3": new}));
    c.act("ana", &on_node("unmerge_node", "$fear"));
    assert_eq!(why(c.s("ana")), json!({"u3": new}));
}

#[test]
fn that_codes_are_still_right_can_be_taken_back() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &create("code", "Calm", None, "calm"));
    c.act("ana", &codes("u3", &["$calm"]));
    let listed = why(c.s("ana"));
    let new = json!(["added Calm"]);
    assert_eq!(listed, json!({"u1": new, "u2": new}));
    let check = |c: &mut Copies, units: &[&str], on: bool| {
        let s = c.of.get_mut("ana").unwrap();
        let (now, before) = (s.clock() + 1, s.revision());
        let done = run(s, now, still_right(units, on));
        assert_eq!(done.affected > 0, s.revision() > before);
        done.affected
    };
    // Only for those on the list, and each once.
    assert_eq!(check(&mut c, &["u1", "u1", "u2", "u3", "u4"], true), 2);
    assert_eq!(why(c.s("ana")), json!({}));
    assert_eq!(check(&mut c, &["u1", "u2", "u3", "u4"], true), 0);
    assert_eq!(check(&mut c, &["u1", "u2", "u3", "u4"], false), 2);
    assert_eq!(why(c.s("ana")), listed);
    assert_eq!(check(&mut c, &["u1", "u2", "u3", "u4"], false), 0);

    // Later changes put a unit there again, with nothing but these.
    check(&mut c, &["u1", "u2"], true);
    c.act("ana", &create("code", "Pride", None, "pride"));
    let newer = json!(["added Pride"]);
    assert_eq!(
        why(c.s("ana")),
        json!({"u1": newer, "u2": newer, "u3": newer})
    );
    check(&mut c, &["u1"], false);
    let both = json!(["added Pride", "added Calm"]);
    assert_eq!(
        why(c.s("ana")),
        json!({"u1": both, "u2": newer, "u3": newer})
    );
    // With other codes, it does not matter any more when one looked at the earlier ones.
    c.act("ana", &codes("u2", &["$pride"]));
    assert_eq!(why(c.s("ana")), json!({"u1": both, "u3": newer}));

    let unknown = command(still_right(&["u1", "u9"], true));
    let error = c
        .s("ana")
        .clone()
        .execute(unknown, 9999, entropy(1))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::UnknownUnit);
}

/// Bo changes the codebook, and Ana codes on without knowing of it.
fn changed_by_bo() -> Copies {
    let mut c = Copies::new();
    c.act("bo", &create("code", "Calm", Some("$affect"), "calm"));
    c.act("bo", &edit("$joy", "description", "Being glad"));
    c.act("bo", &edit("$fear", "name", "Dread"));
    c.act("bo", &create("code", "Worry", None, "worry"));
    c.act("bo", &on_node("delete_node", "$other"));
    c.act("bo", &on_node("delete_node", "$worry"));
    c.act("ana", &codes("u2", &["$fear", "$other"]));
    c.act("ana", &nothing_applies("u3"));
    assert_eq!(why(c.s("ana")), json!({}));
    c
}

#[test]
fn what_others_changed_counts_from_when_it_reached_me() {
    let mut c = changed_by_bo();
    let mut taken = c.open("ana", "bo");
    let everything = taken.changes().count();
    // Ana used what Bo deleted without knowing that.
    let asked = Which::All {
        section: None,
        by: None,
        asked: true,
    };
    taken.decide([asked], Some(Choice::Take {}));
    c.finish("ana", &taken);
    let new = json!(["added Calm"]);
    let all = json!({
        "u1": ["described Joy", "added Calm"],
        "u2": ["renamed Dread", "added Calm", "deleted Other"],
        "u3": new,
    });
    let sorted = |why: &Value| -> Value {
        let units = why.as_object().unwrap().iter().map(|(unit, why)| {
            let mut why: Vec<String> = serde_json::from_value(why.clone()).unwrap();
            why.sort();
            (unit.clone(), json!(why))
        });
        Value::Object(units.collect())
    };
    assert_eq!(sorted(&why(c.s("ana"))), sorted(&all));
    // For Bo, who made these changes, u1 was coded before Calm was there.
    assert_eq!(why(c.s("bo")), json!({"u1": new}));
    // Nobody else is told what is on somebody's list.
    let taken_back = c.open("bo", "ana");
    let about: Vec<_> = taken_back.changes().map(|c| c.change.section()).collect();
    assert_eq!(about, [Section::Codings; 2]);
    c.merge("bo", "ana");
    assert_eq!(why(c.s("bo")), json!({"u1": new}));

    // That there is no description any more says nothing about what the code is for.
    c.act("ana", &still_right(&["u1", "u2", "u3"], true));
    c.act("bo", &edit("$joy", "description", ""));
    c.merge("ana", "bo");
    assert_eq!(why(c.s("ana")), json!({}));

    // What Ana leaves out does not reach her.
    let mut c = changed_by_bo();
    leave_everything(&mut taken);
    assert_eq!(taken.changes().count(), everything);
    c.finish("ana", &taken);
    assert_eq!(why(c.s("ana")), json!({}));
}

#[test]
fn a_code_can_be_merged_by_several_steps() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &merge("$fear", "$joy"));
    c.act("ana", &still_right(&["u2"], true));
    c.act("ana", &merge("$joy", "$other"));
    let merged = json!(["merged Joy into Other"]);
    assert_eq!(why(c.s("ana")), json!({"u1": merged, "u2": merged}));
    c.act("ana", &still_right(&["u2"], false));
    let both = json!(["merged Joy into Other", "merged Fear into Other"]);
    assert_eq!(why(c.s("ana")), json!({"u1": merged, "u2": both}));
}

#[test]
fn a_code_that_two_made_is_only_news_if_it_became_another() {
    let mut c = Copies::new();
    for (who, called) in [("ana", "mine"), ("bo", "theirs")] {
        c.act(who, &create("code", "Calm", None, called));
        c.act(who, &codes("u3", &[&format!("${called}")]));
    }
    let same = c.clone();
    for (into, from) in [("ana", "bo"), ("bo", "ana")] {
        let mut c = same.clone();
        c.merge(into, from);
        let before = why(same.s(into));
        assert_eq!(why(c.s(into)), before, "{into}");
    }
    // Whoever gets another description has to look again, whichever id the code has then.
    for (into, from) in [("ana", "bo"), ("bo", "ana")] {
        for take in [true, false] {
            let mut c = same.clone();
            c.act("ana", &edit("$mine", "description", "At rest"));
            c.act("bo", &edit("$theirs", "description", "Not moving"));
            let mut taken = c.open(into, from);
            let choice = if take {
                Choice::Take {}
            } else {
                Choice::Leave {}
            };
            let asked: Vec<_> = taken.changes().filter(|c| c.is_open()).collect();
            let [open] = asked[..] else {
                panic!("{asked:?}")
            };
            let (change, node) = (open.change.clone(), into == "ana");
            let mine = c.node(if node { "$mine" } else { "$theirs" });
            let same_as = Choice::SameAs {
                node: mine,
                description: (!take).then(|| if node { "At rest" } else { "Not moving" }.into()),
            };
            taken.decide(
                [Which::One { change }],
                Some(if take { choice } else { same_as }),
            );
            c.finish(into, &taken);
            let news = why(c.s(into))["u3"].clone();
            let expected = if take {
                json!(["described Calm"])
            } else {
                Value::Null
            };
            assert_eq!(news, expected, "{into} {take}");
        }
    }
}

#[test]
fn another_codebook_brings_what_is_different_there() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &codes("u3", &["$other"]));
    let copy = json!({"command": "create_codebook", "name": "Second", "from": "b_0000000000", "as": "second"});
    c.act("ana", &copy);
    let second = CodebookId::parse(c.id("$second")).unwrap();
    // What happens in a codebook that she does not code with is none of her concern.
    c.of.get_mut("ana")
        .unwrap()
        .set_viewing(Some(second))
        .unwrap();
    c.act("ana", &create("code", "Calm", Some("$affect"), "calm"));
    c.act("ana", &merge("$fear", "$joy"));
    c.act("ana", &on_node("delete_node", "$other"));
    c.of.get_mut("ana").unwrap().set_viewing(None).unwrap();
    assert_eq!(why(c.s("ana")), json!({}));

    let use_second = json!({"command": "use_codebook", "codebook": "$second"});
    let use_first = json!({"command": "use_codebook", "codebook": "b_0000000000"});
    c.act("ana", &use_second);
    // u3 waits until its code is replaced, which is another list.
    let listed = json!({"u1": ["added Calm"], "u2": ["added Calm", "merged Fear into Joy"]});
    assert_eq!(why(c.s("ana")), listed);
    let outdated = ask(c.s("ana"), json!({"query": "project"}))["outdated"].clone();
    assert_eq!(outdated, json!(1));
    // Fear is still what she gave u2: unmerged, it is that again.
    c.act("ana", &on_node("unmerge_node", "$fear"));
    assert_eq!(
        page(c.s("ana"))[1]["codes"][c.id("$ana")],
        json!([c.id("$fear")])
    );
    assert_eq!(
        why(c.s("ana")),
        json!({"u1": ["added Calm"], "u2": ["added Calm"]})
    );

    // Going back, what was to be looked at there still is, and that Calm is gone is no news.
    c.act("ana", &still_right(&["u1"], true));
    c.act("ana", &use_first);
    assert_eq!(why(c.s("ana")), json!({}));
    c.act("ana", &edit("$fear", "description", "Being afraid"));
    c.act(
        "ana",
        &edit("$fear", "description", "Being afraid of something"),
    );
    let described = json!({"u2": ["described Fear"]});
    assert_eq!(why(c.s("ana")), described);
    c.act("ana", &json!({"command": "create_codebook", "name": "Third", "from": "b_0000000000", "as": "third"}));
    c.act(
        "ana",
        &json!({"command": "use_codebook", "codebook": "$third"}),
    );
    assert_eq!(
        why(c.s("ana")),
        described,
        "only changing the codebook is no look at a unit"
    );
    // That it is still right can be taken back there, too.
    c.act("ana", &still_right(&["u2"], true));
    assert_eq!(why(c.s("ana")), json!({}));
    c.act("ana", &still_right(&["u2"], false));
    assert_eq!(why(c.s("ana")), described);

    // Bo made none of the codes, and only tries the second codebook.
    c.merge("bo", "ana");
    let before = why(c.s("bo"));
    c.act("bo", &use_second);
    assert_eq!(why(c.s("bo")), json!({"u1": ["added Calm"]}));
    c.act("bo", &use_first);
    assert_eq!(why(c.s("bo")), before);
    // Nor is a code new that only was away.
    c.act("bo", &on_node("delete_node", "$other"));
    c.act("bo", &on_node("restore_node", "$other"));
    assert_eq!(why(c.s("bo")), before);
    c.act("ana", &on_node("delete_node", "$other"));
    c.merge("bo", "ana");
    c.act("ana", &on_node("restore_node", "$other"));
    c.merge("bo", "ana");
    assert_eq!(why(c.s("bo")), before);
}

/// A copy of a codebook is written by whoever makes it, which says nothing of what is in it.
#[test]
fn who_changed_a_code_is_known_in_a_copy_of_the_codebook_too() {
    let mut c = Copies::new();
    let whose = |c: &Copies| -> Value {
        let all = c.read(&ask(c.s("ana"), json!({"query": "recheck"})));
        let codes = all["codes"].as_array().unwrap().iter();
        let codes = codes.map(|news| (in_words(news), news["by"].clone()));
        Value::Object(codes.collect())
    };
    c.act("bo", &create("code", "Calm", Some("$affect"), "calm"));
    c.act("bo", &edit("$joy", "name", "Gladness"));
    c.act("bo", &edit("$joy", "description", "Being glad"));
    c.merge("ana", "bo");
    let mut told = json!({
        "added Calm": "$bo", "renamed Gladness": "$bo", "described Gladness": "$bo",
    });
    assert_eq!(whose(&c), told);

    let from = CodebookId::original();
    c.act(
        "ana",
        &json!({"command": "create_codebook", "name": "2", "from": from, "as": "second"}),
    );
    c.act(
        "ana",
        &json!({"command": "use_codebook", "codebook": "$second"}),
    );
    assert_eq!(whose(&c), told);
    c.act("ana", &edit("$joy", "description", "Being glad for others"));
    told["described Gladness"] = json!("$ana");
    assert_eq!(whose(&c), told);

    // Bo's file has another name in the meantime, so nothing says whose the one in the copy is.
    c.act("bo", &edit("$joy", "name", "Happiness"));
    c.merge("ana", "bo");
    told["renamed Gladness"] = Value::Null;
    assert_eq!(whose(&c), told);
}

#[test]
fn other_values_of_a_unit() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    let add = json!({"act": "add", "batch": 3, "units": {"u1": "Another text", "u4": "New", "u5": "Newer"}, "as": "batch"});
    c.act("bo", &add);
    assert_eq!(why(c.s("ana")), json!({}));
    c.merge("ana", "bo");
    // u4 is not coded, u5 was not there, and u2 is as it was.
    assert_eq!(why(c.s("ana")), json!({"u1": ["values"]}));
    let news = page(c.s("ana"))[0]["recheck"]["values"].clone();
    let expected = json!({"batch": c.id("$batch"), "before": {"text": "u1 in 1"}});
    assert_eq!(news, expected);
    // Nor is it kept for later: whoever codes u4 sees it as it is.
    let mine = &c.s("ana").own_document().unwrap().units;
    assert!(!mine.contains_key(&common::unit("u4")));
    // Whoever adds the same again says nothing new.
    let again = json!({"act": "add", "batch": 4, "units": {"u2": "u2 in 1"}});
    c.act("bo", &again);
    c.merge("ana", "bo");
    assert_eq!(why(c.s("ana")), json!({"u1": ["values"]}));

    c.act("ana", &still_right(&["u1"], true));
    assert_eq!(why(c.s("ana")), json!({}));
    let batch = json!({"kind": "batch", "batch": "$batch"});
    c.act("ana", &json!({"command": "leave_out", "what": batch}));
    assert_eq!(
        why(c.s("ana")),
        json!({"u1": ["values"]}),
        "it says something else again"
    );
    c.act("ana", &codes("u1", &["$fear"]));
    c.act("ana", &json!({"command": "bring_back", "what": batch}));
    assert_eq!(why(c.s("ana")), json!({"u1": ["values"]}));
}

#[test]
fn what_is_not_there_to_look_at_is_not_listed() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("ana", &create("code", "Calm", None, "calm"));
    let new = json!(["added Calm"]);
    assert_eq!(why(c.s("ana")), json!({"u1": new, "u2": new}));
    let units = json!({"kind": "units", "units": ["u1"]});
    c.act("ana", &json!({"command": "leave_out", "what": units}));
    assert_eq!(why(c.s("ana")), json!({"u2": new}));
    c.act("ana", &json!({"command": "bring_back", "what": units}));
    let mine = json!({"kind": "codings", "coder": "$ana", "units": ["u2"]});
    c.act("ana", &json!({"command": "leave_out", "what": mine}));
    assert_eq!(why(c.s("ana")), json!({"u1": new}));
    c.act(
        "ana",
        &json!({"command": "set_codes", "units": ["u1"], "remove": ["$joy"]}),
    );
    assert_eq!(why(c.s("ana")), json!({}));
}

#[test]
fn a_list_on_two_computers() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.second("ana", "desk");
    c.act("ana", &create("code", "Calm", None, "calm"));
    c.act("ana", &still_right(&["u1"], true));
    c.merge("desk", "ana");
    // What Ana learned on one computer, and that she looked at u1, is known on the other.
    let left = json!({"u2": ["added Calm"]});
    assert_eq!(why(c.s("desk")), left);
    c.act("desk", &codes("u2", &["$calm"]));
    assert_eq!(why(c.s("desk")), json!({}));
    assert_eq!(why(c.s("ana")), left);
    c.merge("ana", "desk");
    assert_eq!(why(c.s("ana")), json!({}));
}

/// A unit that no import counted for comes back with what another one says of it.
#[test]
fn values_that_change_while_a_unit_is_not_there() {
    let mut c = Copies::new();
    let batch = |n: u64| {
        let add = json!({"act": "add", "batch": n, "units": {"u9": format!("in {n}")}});
        let mut add = add;
        add["as"] = json!(format!("b{n}"));
        add
    };
    let what = |command: &str, n: u64| json!({"command": command, "what": {"kind": "batch", "batch": format!("$b{n}")}});
    c.act("ana", &batch(3));
    c.act("ana", &batch(4));
    c.act("ana", &codes("u9", &["$joy"]));
    // She sees it as in 4. When neither counts, there is nothing to look at.
    c.act("ana", &what("leave_out", 3));
    c.act("ana", &what("leave_out", 4));
    assert_eq!(why(c.s("ana")), json!({}));
    let mut same = c.clone();
    same.act("ana", &what("bring_back", 4));
    assert_eq!(why(same.s("ana")), json!({}), "it is as it was");
    c.act("ana", &what("bring_back", 3));
    assert_eq!(why(c.s("ana")), json!({"u9": ["values"]}));
    c.act("ana", &still_right(&["u9"], true));
    assert_eq!(why(c.s("ana")), json!({}));
}

/// Of codes that were imported together, one is merged into another. That they were new to Ana is
/// as long ago as it was.
#[test]
fn codes_that_came_together_and_became_one() {
    let mut c = Copies::new();
    let node = |name: &str| json!({"kind": "code", "name": name, "description": "", "color": null});
    let file = json!({"format": "annotation-station/codebook", "version": "1.0",
        "nodes": [node("One"), node("Two")]});
    c.act(
        "bo",
        &json!({"command": "import_codebook", "file": file.to_string()}),
    );
    let nodes = c.s("bo").effective().nodes.values();
    let named = nodes.map(|n| (n.name.clone(), n.id.to_string()));
    let id: BTreeMap<String, String> = named.collect();
    c.act("bo", &on_node("delete_node", &id["Two"]));
    c.merge("ana", "bo");
    c.act("ana", &codes("u2", &["$fear"]));
    assert_eq!(why(c.s("ana")), json!({"u1": ["added One"]}));
    c.act("bo", &on_node("restore_node", &id["Two"]));
    c.act("bo", &merge(&id["One"], &id["Two"]));
    c.merge("ana", "bo");
    // u2 was coded when it was known, though by the other id.
    assert_eq!(why(c.s("ana")), json!({"u1": ["added Two"]}));
}

/// What one learned while a unit was still coded with the codebook before is news about it when it
/// comes along later.
#[test]
fn units_that_change_the_codebook_later_than_their_coder() {
    let mut c = Copies::new();
    let all = json!({"command": "set_codes", "units": ["u2"], "add": ["$fear", "$other"]});
    c.act("ana", &all);
    let new =
        json!({"command": "create_codebook", "name": "Two", "from": "b_0000000000", "as": "two"});
    c.act("ana", &new);
    let through = |c: &mut Copies, book: Option<&str>| {
        let book = book.map(|b| CodebookId::parse(c.id(b)).unwrap());
        let ana = c.of.get_mut("ana").unwrap();
        ana.set_viewing(book).unwrap();
    };
    through(&mut c, Some("$two"));
    c.act("ana", &on_node("delete_node", "$other"));
    through(&mut c, None);
    let start = json!({"command": "use_codebook", "codebook": "$two"});
    c.act("ana", &start);
    // u2 stays behind, as Other is not in Two. Then Two gets something new, and Other back.
    c.act("ana", &create("code", "Calm", None, "calm"));
    c.act("ana", &on_node("restore_node", "$other"));
    assert_eq!(why(c.s("ana")), json!({"u1": ["added Calm"]}));
    c.act("ana", &start);
    assert_eq!(
        why(c.s("ana")),
        json!({"u1": ["added Calm"], "u2": ["added Calm"]})
    );
}

/// The interface says when a change was made and when one learned of it, which is not before.
#[test]
fn nobody_learns_of_a_change_before_it_is_made() {
    let mut c = Copies::new();
    c.act("ana", &codes("u2", &["$fear"]));
    c.act("bo", &create("code", "Early", None, "early"));
    c.merge("ana", "bo");
    c.act("bo", &create("code", "Late", None, "late"));
    c.act("bo", &merge("$early", "$late"));
    c.merge("ana", "bo");
    let news = ask(c.s("ana"), json!({"query": "recheck"}));
    let codes = news["codes"].as_array().unwrap();
    assert!(!codes.is_empty());
    for change in codes {
        assert!(
            change["t"].as_u64() <= change["learned"].as_u64(),
            "{change}"
        );
        assert_eq!(change["by"].as_str(), Some(c.id("$bo")), "{change}");
    }
}
