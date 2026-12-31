//! Adding the units of a file to a project (SPEC §2.7).

use std::collections::BTreeMap;

use crate::common;
use crate::common::merging::{assert_nothing, file, incoming, opened, take_in};
use crate::common::pair::{abouts, codes};
use crate::common::{entropy, found, page, run};
use annotation_station_core::error::Result;
use annotation_station_core::format::ProjectFile;
use annotation_station_core::format::batch::Batch;
use annotation_station_core::ids::UnitId;
use annotation_station_core::import::{Adding, ImportJob};
use annotation_station_core::model::MAX_UNITS;
use annotation_station_core::options::Options;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use serde_json::{Value, json};

const KEEP: Adding = Adding {
    update: false,
    repeat: false,
};
const UPDATE: Adding = Adding {
    update: true,
    repeat: false,
};
const REPEAT: Adding = Adding {
    update: false,
    repeat: true,
};

/// A table in a file, and the columns that identify its rows.
#[derive(Clone, Copy)]
struct Table<'a>(&'a str, &'a [&'a str]);

impl Table<'_> {
    fn job(&self) -> (ImportJob, Options) {
        let job = ImportJob::new("table.csv", self.0.as_bytes().to_vec(), 1).unwrap();
        let options = json!({"id_columns": self.1});
        (job, serde_json::from_value(options).unwrap())
    }

    /// What of it is new to a project.
    fn beside(&self, s: &Session) -> Value {
        let (job, options) = self.job();
        serde_json::to_value(job.compare(s, "long-table", &options).unwrap()).unwrap()
    }

    /// How many units of it are new, there with the same values, left out, there with other
    /// values, and there under another id.
    fn counts(&self, s: &Session) -> [u64; 5] {
        let found = self.beside(s);
        let counts = ["new", "same", "left_out", "changed", "repeated"];
        counts.map(|key| found[key].as_u64().unwrap())
    }

    fn add_to(&self, s: &Session, how: Adding, now: u64) -> Result<Vec<ProjectFile>> {
        let (job, options) = self.job();
        job.add_to(s, "long-table", &options, how, now, entropy(now))
    }

    /// The project with it, as the same person has it.
    fn added(&self, s: &Session, how: Adding, now: u64) -> Session {
        let files = self.add_to(s, how, now).unwrap();
        opened(Project::read(&files).unwrap(), s, now)
    }
}

/// Ana's project, made from a table.
fn made_from(table: Table) -> Session {
    let (job, options) = table.job();
    let preview = job.preview("long-table", &options).unwrap();
    let setup: &Setup = &preview.default_setup;
    let files = job.create_project("long-table", &options, "P", setup, 1, entropy(1));
    let mut s = Session::open(&files.unwrap(), 1).unwrap();
    let name = "Ana".into();
    s.set_identity(Identity::New { name }, 2, entropy(2))
        .unwrap();
    s
}

/// The same project as somebody else has it.
fn joined_by(name: &str, s: &Session, now: u64) -> Session {
    let mut theirs = Session::new(s.project().clone(), now);
    let name = name.into();
    theirs
        .set_identity(Identity::New { name }, now, entropy(now))
        .unwrap();
    theirs
}

/// Every unit that counts, with the values that are not empty.
fn units(s: &Session) -> Vec<(String, BTreeMap<String, String>)> {
    let data = s.dataset();
    let units = data.units().iter().map(|unit| {
        let values = data.fields().iter().cloned().zip(unit.values.clone());
        let values = values.filter(|(_, value)| !value.is_empty());
        (unit.id.to_string(), values.collect())
    });
    units.collect()
}

/// The ids of the units that count, and what each says in the field `text`.
fn texts(s: &Session) -> Vec<(String, String)> {
    let units = units(s).into_iter();
    units
        .map(|(id, values)| (id, values["text"].clone()))
        .collect()
}

fn told(texts: &[(&str, &str)]) -> Vec<(String, String)> {
    let texts = texts.iter();
    texts
        .map(|(id, text)| ((*id).into(), (*text).into()))
        .collect()
}

fn last_batch(s: &Session) -> &Batch {
    s.project().data.batches().last().unwrap()
}

const FIRST: Table = Table("id,text\na,one\nb,two\n", &["id"]);

#[test]
fn only_what_is_new_is_added() {
    let s = made_from(FIRST);
    let more = Table("id,text\nb,two\nc,three\nd,four\n", &["id"]);
    let found = more.beside(&s);
    assert_eq!(more.counts(&s), [2, 1, 0, 0, 0]);
    let new = json!([{"id": "c", "values": ["c", "three"]}, {"id": "d", "values": ["d", "four"]}]);
    assert_eq!(found["units"], new);
    assert_eq!(found["new_fields"], json!([]));
    assert_eq!(found["missing_fields"], json!([]));

    let with = more.added(&s, KEEP, 10);
    assert_eq!(
        texts(&with),
        told(&[("a", "one"), ("b", "two"), ("c", "three"), ("d", "four")])
    );
    let batch = last_batch(&with);
    assert_eq!((batch.dataset.len(), batch.added), (2, 10));
    assert_eq!(batch.by.as_ref(), with.identity());
    assert_eq!(batch.import.sources[0].name, "table.csv");
    assert_eq!(batch.import.options.len(), 2, "all options are recorded");
    // Nothing was decided that would not be so anyway.
    assert_eq!(with.own_document(), s.own_document());

    // Added again, it has nothing new.
    assert_eq!(more.counts(&with), [0, 3, 0, 0, 0]);
    let refused = more.add_to(&with, UPDATE, 11).unwrap_err();
    assert_eq!(refused.message, "nothing in the file is new to the project");
}

#[test]
fn it_is_added_later_than_all_that_is_there() {
    let mut s = made_from(FIRST);
    run(&mut s, 500, codes_of_new_code("a"));
    let with = Table("id,text\nc,three\n", &["id"]).added(&s, KEEP, 10);
    let last = s.clock();
    assert_eq!(last_batch(&with).added, last + 1);
}

/// Makes a code; there is none in the project yet.
fn codes_of_new_code(name: &str) -> Value {
    json!({"command": "create_node", "kind": "code", "name": name})
}

#[test]
fn other_values_are_only_taken_if_one_says_so() {
    let mut s = made_from(FIRST);
    let code = run(&mut s, 5, codes_of_new_code("Joy")).created[0].clone();
    run(&mut s, 6, codes("b", &[&code]));
    let corrected = Table("id,text\na,one\nb,TWO\nc,three\n", &["id"]);
    assert_eq!(corrected.counts(&s), [1, 1, 0, 1, 0]);
    let changes =
        json!([{"id": "b", "fields": [{"field": "text", "mine": "two", "theirs": "TWO"}]}]);
    assert_eq!(corrected.beside(&s)["changes"], changes);

    let kept = corrected.added(&s, KEEP, 10);
    assert_eq!(
        texts(&kept),
        told(&[("a", "one"), ("b", "two"), ("c", "three")])
    );
    // What was kept is asked again the next time.
    assert_eq!(corrected.counts(&kept), [0, 2, 0, 1, 0]);

    let updated = corrected.added(&s, UPDATE, 10);
    assert_eq!(
        texts(&updated),
        told(&[("a", "one"), ("b", "TWO"), ("c", "three")])
    );
    assert_eq!(corrected.counts(&updated), [0, 3, 0, 0, 0]);
    for with in [&kept, &updated] {
        let me = &with.effective().coders[with.identity().unwrap()];
        let coded: Vec<_> = me.codes.keys().map(ToString::to_string).collect();
        assert_eq!(coded, ["b"], "the coding stays");
    }
    // It was given before the values were what they are.
    assert_eq!(to_recheck(&kept), Vec::<String>::new());
    assert_eq!(to_recheck(&updated), ["b"]);
    let before = &page(&updated)[1]["recheck"]["values"]["before"];
    assert_eq!(before, &json!({"text": "two"}));
    // A column that the project did not have can matter, too.
    let noted = Table("id,note\nb,!\n", &["id"]).added(&s, UPDATE, 10);
    assert_eq!(to_recheck(&noted), ["b"]);
}

fn to_recheck(s: &Session) -> Vec<String> {
    found(s, &json!({"kind": "to_recheck"}))
}

#[test]
fn what_a_file_has_no_column_for_stays_as_it_is() {
    let s = made_from(Table("id,group,text\na,x,one\nb,y,two\n", &["id"]));
    let other = Table("id,text,note\na,ONE,!\nb,two,\nc,three,?\n", &["id"]);
    let found = other.beside(&s);
    assert_eq!(found["new_fields"], json!(["note"]));
    assert_eq!(found["missing_fields"], json!(["group"]));
    // An empty value for a field that the project does not have says nothing new.
    assert_eq!(other.counts(&s), [1, 1, 0, 1, 0]);

    let with = other.added(&s, UPDATE, 10);
    assert_eq!(with.dataset().fields(), ["id", "group", "text", "note"]);
    let said = |fields: &[(&str, &str)]| -> BTreeMap<String, String> {
        let fields = fields.iter();
        fields.map(|(f, v)| ((*f).into(), (*v).into())).collect()
    };
    let expected = [
        (
            "a",
            said(&[("id", "a"), ("group", "x"), ("text", "ONE"), ("note", "!")]),
        ),
        ("b", said(&[("id", "b"), ("group", "y"), ("text", "two")])),
        ("c", said(&[("id", "c"), ("text", "three"), ("note", "?")])),
    ];
    assert_eq!(
        units(&with),
        expected.map(|(id, values)| (id.to_owned(), values))
    );
    assert_eq!(
        last_batch(&with).dataset.fields(),
        ["id", "text", "note", "group"]
    );
    // Without an update, there is no need for the fields that the file does not have.
    let kept = other.added(&s, KEEP, 10);
    assert_eq!(last_batch(&kept).dataset.fields(), ["id", "text", "note"]);
}

#[test]
fn a_unit_that_is_left_out_stays_so() {
    let mut s = made_from(FIRST);
    let b = json!({"kind": "units", "units": ["b"]});
    run(&mut s, 5, json!({"command": "leave_out", "what": b}));
    let more = Table("id,text\nb,TWO\nc,three\n", &["id"]);
    assert_eq!(more.counts(&s), [1, 0, 1, 0, 0]);
    let with = more.added(&s, UPDATE, 10);
    assert_eq!(texts(&with), told(&[("a", "one"), ("c", "three")]));
    assert_eq!(last_batch(&with).dataset.len(), 1);

    // Also if it can only be told by what it says.
    let numbered = Table("id,text\nb,two\nc,three\n", &[]);
    assert_eq!(numbered.counts(&s), [1, 0, 0, 0, 1]);
    assert_eq!(texts(&numbered.added(&s, KEEP, 10)).len(), 2);
}

#[test]
fn units_of_an_import_that_was_left_out_can_be_added_again() {
    let s = made_from(FIRST);
    let mut s = Table("id,text\nc,trhee\n", &["id"]).added(&s, KEEP, 10);
    let batch = last_batch(&s).id.clone();
    let what = json!({"kind": "batch", "batch": batch});
    run(&mut s, 11, json!({"command": "leave_out", "what": what}));
    let again = Table("id,text\nc,three\n", &["id"]);
    assert_eq!(again.counts(&s), [1, 0, 0, 0, 0]);
    let with = again.added(&s, KEEP, 12);
    assert_eq!(texts(&with)[2], ("c".to_owned(), "three".to_owned()));
}

#[test]
fn the_rows_of_a_file_without_ids_are_never_taken_for_others() {
    let s = made_from(Table("text\none\nyes\nyes\n", &[]));
    assert_eq!(
        texts(&s),
        told(&[("r2", "one"), ("r3", "yes"), ("r4", "yes")])
    );
    let more = Table("text\nyes\ntwo\nyes\nyes\n", &[]);
    // Two of its rows say what two units do. The third has none left.
    assert_eq!(more.counts(&s), [2, 0, 0, 0, 2]);
    let of = |s: &Session| {
        let ids: Vec<String> = texts(s).into_iter().skip(3).map(|(id, _)| id).collect();
        let (file, _) = ids[0].split_once('|').unwrap();
        assert!(file.len() == 8 && file.chars().all(|c| c.is_ascii_hexdigit()));
        let rows = ids
            .iter()
            .map(|id| id.strip_prefix(&format!("{file}|")).unwrap());
        rows.map(str::to_owned).collect::<Vec<_>>()
    };
    let same = more.added(&s, KEEP, 10);
    assert_eq!(of(&same), ["r3", "r5"]);
    let others = more.added(&s, REPEAT, 10);
    assert_eq!(of(&others), ["r2", "r3", "r4", "r5"]);
    // Added again, the units have the same ids.
    assert_eq!(more.counts(&others), [0, 4, 0, 0, 0]);
    // Another file has others, whatever its rows are called.
    let another = Table("text\nthree\nfour\n", &[]);
    assert_eq!(another.counts(&others), [2, 0, 0, 0, 0]);
    let with = another.added(&others, KEEP, 11);
    assert_eq!(with.dataset().len(), 9);
}

#[test]
fn ids_that_were_not_chosen_before_do_not_double_units() {
    let s = made_from(Table("id,text\na,one\nb,two\n", &[]));
    let with_ids = Table("id,text\na,one\nb,two\nc,three\n", &["id"]);
    assert_eq!(with_ids.counts(&s), [1, 0, 0, 0, 2]);
    let repeats = json!([{"id": "a", "values": ["a", "one"]}, {"id": "b", "values": ["b", "two"]}]);
    assert_eq!(with_ids.beside(&s)["repeats"], repeats);
    let with = with_ids.added(&s, KEEP, 10);
    assert_eq!(
        texts(&with),
        told(&[("r2", "one"), ("r3", "two"), ("c", "three")])
    );
}

#[test]
fn two_people_who_add_the_same_file_have_each_unit_once() {
    for ids in [&["id"][..], &[]] {
        let ana = made_from(FIRST);
        let bo = joined_by("Bo", &ana, 5);
        let more = Table("id,text\na,ONE\nc,three\n", ids);
        let mut ana = more.added(&ana, UPDATE, 10);
        let mut bo = more.added(&bo, UPDATE, 11);
        // That Bo added a file, too, is all there is to see.
        let new = incoming(&ana, &file(&bo));
        let seen = abouts(new.changes());
        let kinds: Vec<_> = seen.iter().map(|about| &about["about"]).collect();
        assert_eq!(kinds, ["batch", "coder"]);
        take_in(&mut ana, &bo, 20);
        take_in(&mut bo, &ana, 21);
        assert_eq!(units(&ana), units(&bo));
        assert_eq!(ana.dataset().len(), if ids.is_empty() { 4 } else { 3 });
        assert_nothing(incoming(&ana, &file(&bo)).changes(), "new");
        assert_eq!(more.counts(&ana)[1], 2);
    }
}

#[test]
fn a_version_that_somebody_chose_gives_way_to_a_later_one() {
    let ana = made_from(FIRST);
    let mut bo = joined_by("Bo", &ana, 5);
    let ana = Table("id,text\nb,TWO\n", &["id"]).added(&ana, UPDATE, 10);
    // Bo leaves the new text out, so the first version counts, whatever comes later…
    let mut new = incoming(&bo, &file(&ana));
    let unit = json!({"about": "unit", "unit": "b"});
    let which = json!([{"which": "one", "change": unit}]);
    let which: Vec<_> = serde_json::from_value(which).unwrap();
    new.decide(
        which,
        serde_json::from_value(json!({"choice": "leave"})).unwrap(),
    );
    common::merging::finish(&mut bo, &new, 11);
    assert_eq!(texts(&bo)[1].1, "two");
    assert_eq!(bo.own_document().unwrap().rows.len(), 1);
    // …but what Bo adds and says is to count.
    let with = Table("id,text\nb,Two\n", &["id"]).added(&bo, UPDATE, 12);
    assert_eq!(texts(&with)[1].1, "Two");
    let ruling = &with.own_document().unwrap().rows.values().next().unwrap();
    assert_eq!((ruling.t, &ruling.v.batch), (12, &last_batch(&with).id));
}

#[test]
fn a_project_has_no_more_than_its_limits_allow() {
    let s = made_from(FIRST);
    let rows = |n: usize| (0..n).map(|i| format!("x{i}\n")).collect::<String>();
    let fits = format!("id\n{}", rows(MAX_UNITS - 2));
    let fits = Table(&fits, &["id"]);
    assert_eq!(fits.added(&s, KEEP, 10).dataset().len(), MAX_UNITS);
    let too_many = format!("id\n{}", rows(MAX_UNITS - 1));
    let refused = Table(&too_many, &["id"]).add_to(&s, KEEP, 10).unwrap_err();
    assert!(refused.message.contains("at most 20000 units"), "{refused}");

    let mut s = s;
    for n in 0..99 {
        let one = format!("id\ny{n}\n");
        s = Table(&one, &["id"]).added(&s, KEEP, 100 + n);
    }
    let refused = Table("id\nz\n", &["id"]).add_to(&s, KEEP, 300).unwrap_err();
    assert!(refused.message.contains("at most 100"), "{refused}");
}

/// The entropy can be the same again, as after going back to an earlier state.
#[test]
fn a_batch_gets_an_id_that_no_other_has() {
    let s = made_from(FIRST);
    let again = |s: &Session, id: &str, now: u64| {
        let text = format!("id\n{id}\n");
        let (job, options) = Table(&text, &["id"]).job();
        job.add_to(s, "long-table", &options, KEEP, now, entropy(7))
    };
    let with = |s: &Session, id: &str, now: u64| {
        let files = again(s, id, now).unwrap();
        opened(Project::read(&files).unwrap(), s, now)
    };
    let one = with(&s, "x", 10);
    let two = with(&one, "y", 20);
    assert_eq!(two.project().data.batches().len(), 3);
    assert_eq!(two.dataset().len(), s.dataset().len() + 2);
    let refused = again(&two, "z", 30).unwrap_err();
    assert!(refused.message.contains("try again"), "{refused}");
}

/// The hash of the file comes before the id of each row, and the id still has its limit.
#[test]
fn ids_with_the_hash_of_their_file_have_the_limit_of_all_ids() {
    let s = made_from(Table("text\none\n", &[]));
    // `<hash of the file>|r2|<question>`
    let around = "00000000|r2|".len();
    let add = |question: usize| {
        let question = "q".repeat(question);
        let text = format!("{question}\nyes\n");
        let job = ImportJob::new("table.csv", text.into_bytes(), 1).unwrap();
        let options = serde_json::from_value(json!({"question_columns": [question]})).unwrap();
        job.preview("wide-table", &options).unwrap();
        job.add_to(&s, "wide-table", &options, KEEP, 10, entropy(3))
    };
    add(UnitId::MAX_BYTES - around).unwrap();
    let refused = add(UnitId::MAX_BYTES - around + 1).unwrap_err();
    assert!(refused.message.contains("1–500 bytes"), "{refused}");
}

#[test]
fn only_a_coder_can_add_units() {
    let s = made_from(FIRST);
    let nobody = Session::new(s.project().clone(), 1);
    let more = Table("id,text\nc,three\n", &["id"]);
    assert_eq!(more.counts(&nobody), [1, 0, 0, 0, 0]);
    let refused = more.add_to(&nobody, KEEP, 10).unwrap_err();
    assert_eq!(refused.message, "choose who you are first");
}

#[test]
fn the_form_starts_with_the_answers_that_fit_the_file() {
    let earlier = json!({"header_row": 3, "id_columns": ["id"], "sheet": "S"});
    let earlier: Options = serde_json::from_value(earlier).unwrap();
    let like = |table: &str| {
        let (job, _) = Table(table, &[]).job();
        let options = job.options_like("long-table", &earlier).unwrap();
        serde_json::to_value(options).unwrap()
    };
    // No sheets in a .csv file, and no third row.
    assert_eq!(like("id,text\na,one\n"), json!({"id_columns": ["id"]}));
    assert_eq!(like("name,text\na,one\n"), json!({}));
    // The columns are those of the header row, which fits.
    let third = json!({"header_row": 3, "id_columns": ["id"]});
    assert_eq!(like("x\ny\nid,text\na,one\n"), third);
}
