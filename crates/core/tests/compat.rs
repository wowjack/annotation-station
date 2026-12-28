//! Projects made by released versions still open, and say the same (`docs/VERSIONING.md`).
//!
//! `tests/fixtures/compat/<version>/project` holds the files of a project as that version wrote
//! them. **They are never edited**: they stand for what people have on their disks. `expected/` is
//! what this build makes of them. Run with `BLESS=1` to rewrite it; read the diff before committing.
//!
//! A release that changes the formats adds a project of its own with `just freeze-fixture`, which
//! runs the ignored test below. Of versions before 3.0 there are only codebook files.

// Test code: a panic is how a check fails.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use annotation_station_core::export::bundle;
use annotation_station_core::format::coder::{
    CodebookRegs, CoderDoc, Comment, LeftOutRegs, NodeRegs, NoticedRegs, UnitRegs,
};
use annotation_station_core::format::{FORMAT_VERSION, ProjectFile, codebook_file};
use annotation_station_core::ids::CodebookId;
use annotation_station_core::import::{Adding, ImportJob};
use annotation_station_core::incoming::{Incoming, Which};
use annotation_station_core::options::Options;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::{CodesColumn, Setup};
use common::merging::{assert_nothing, file, incoming};
use common::pair::{Copies, codes, comment, create, edit, merge, on_node};
use common::{ask, bundle_at, entropy, view};
use serde_json::{Value, json};
use zip::ZipArchive;

/// Later than anything in the frozen projects.
const NOW: u64 = 1_900_000_000_000;

/// What says whose copy it was. It is in the `.zip`, but not part of the project.
const ORIGIN: &str = "export.json";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compat")
}

/// Every file under a directory by its path there.
fn files_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut left = vec![dir.to_owned()];
    while let Some(next) = left.pop() {
        for entry in fs::read_dir(&next).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else {
                let name = path.strip_prefix(dir).unwrap().to_str().unwrap();
                out.insert(name.to_owned(), fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn write_all(dir: &Path, files: &BTreeMap<String, Vec<u8>>) {
    for (name, bytes) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// The frozen projects by the version that wrote them, with every file of the `.zip`.
fn frozen() -> Vec<(String, Vec<ProjectFile>)> {
    let mut versions: Vec<PathBuf> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("project").is_dir())
        .collect();
    versions.sort();
    let of = |dir: PathBuf| {
        let files = files_in(&dir.join("project")).into_iter();
        let files = files.map(|(path, bytes)| ProjectFile { path, bytes });
        let version = dir.file_name().unwrap().to_str().unwrap().to_owned();
        (version, files.collect())
    };
    versions.into_iter().map(of).collect()
}

/// A project as Ana sees it, who made each of them.
fn opened_by_ana(project: Project) -> Session {
    let ana = project.coders.values().find(|doc| doc.name.v == "Ana");
    let coder = ana.unwrap().coder.clone();
    let mut s = Session::new(project, NOW);
    let who = Identity::Existing { coder, copy: None };
    s.set_identity(who, NOW, entropy(NOW)).unwrap();
    s
}

/// What this build makes of a project: what the app shows of it, and its exports.
fn outcome(s: &Session) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let everything = view(json!([]));
    let all = json!({"kind": "all"});
    let books = ask(s, json!({"query": "codebooks"}));
    for (name, query) in [
        ("project", json!({"query": "project"})),
        ("codebook", json!({"query": "codebook"})),
        (
            "units",
            json!({"query": "page", "view": everything, "page": 0}),
        ),
        (
            "compare",
            json!({"query": "compare", "view": everything, "scope": all, "show": "all", "page": 0}),
        ),
        ("left-out", json!({"query": "left_out"})),
        ("recheck", json!({"query": "recheck"})),
    ] {
        out.insert(format!("{name}.json"), pretty(&ask(s, query)));
    }
    out.insert("codebooks.json".into(), pretty(&books));
    for (name, request) in [
        ("codes.csv", json!({"export": "codes"})),
        ("codebook-file.json", json!({"export": "codebook"})),
        (
            "agreement.csv",
            json!({"export": "agreement", "scope": all}),
        ),
        (
            "summary.csv",
            json!({"export": "summary", "scope": all, "source": "consensus"}),
        ),
    ] {
        let request = serde_json::from_value(request).unwrap();
        out.insert(name.into(), s.export(&request).unwrap().bytes);
    }
    out
}

fn pretty(value: &Value) -> Vec<u8> {
    (serde_json::to_string_pretty(value).unwrap() + "\n").into_bytes()
}

#[test]
fn every_released_version_still_opens() {
    let mut wrong = Vec::new();
    for (version, files) in frozen() {
        let zip = bundle::pack_as_is(&files).unwrap();
        let opened = bundle::unpack(&zip).unwrap_or_else(|e| panic!("{version}: {e:?}"));
        assert!(opened.origin.is_some(), "{version}: nobody made it");
        let s = opened_by_ana(opened.project);
        let is = outcome(&s);
        let dir = fixtures().join(&version).join("expected");
        if std::env::var_os("BLESS").is_some() {
            let _ = fs::remove_dir_all(&dir);
            write_all(&dir, &is);
        }
        let should = files_in(&dir);
        for name in is
            .keys()
            .chain(should.keys().filter(|n| !is.contains_key(*n)))
        {
            let text = |of: &BTreeMap<String, Vec<u8>>| {
                String::from_utf8(of.get(name).cloned().unwrap_or_default()).unwrap()
            };
            if is.get(name) != should.get(name) {
                let (is, should) = (text(&is), text(&should));
                wrong.push(format!(
                    "{version}/{name} is\n{is}\nand should be\n{should}"
                ));
            }
        }
        // Whoever has it already has nothing to merge.
        assert_nothing(incoming(&s, &zip).changes(), &version);
        assert_nothing(incoming(&s, &file(&s)).changes(), &version);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Projects from before 3.0 do not open, but their codebooks can be taken along.
#[test]
fn codebook_files_from_before_3_0_open() {
    for (version, header) in [("1.0", "1"), ("2.0", "\"2.0\"")] {
        let path = fixtures().join(version).join("codebook.json");
        let then = fs::read_to_string(path).unwrap();
        let nodes = codebook_file::parse(then.as_bytes()).unwrap();
        assert_eq!(nodes.len(), 8, "{version}");
        let now = String::from_utf8(codebook_file::write(&nodes).unwrap()).unwrap();
        let header = format!("\"version\": {header}");
        let replaced = then.replace(&header, &format!("\"version\": \"{FORMAT_VERSION}\""));
        assert_ne!(replaced, then, "{version}");
        assert_eq!(now, replaced, "{version}");
    }
}

/// The checklist of `docs/VERSIONING.md`: a release that changes the formats freezes a project.
#[test]
fn the_current_version_has_a_frozen_project_with_everything_in_it() {
    let current = FORMAT_VERSION.to_string();
    let found = frozen()
        .into_iter()
        .find(|(version, _)| *version == current);
    let Some((_, mut files)) = found else {
        panic!("no project is frozen for version {current}: run `just freeze-fixture`");
    };
    files.retain(|file| file.path != ORIGIN);
    let project = Project::read(&files).unwrap();
    let missing = missing(&project);
    assert!(
        missing.is_empty(),
        "nothing in it has {}",
        missing.join(", ")
    );
}

/// Writes the project of the current version. One that is there is never replaced.
#[test]
#[ignore = "run by `just freeze-fixture` for a release that changes the formats"]
fn freeze_fixture() {
    let dir = fixtures().join(FORMAT_VERSION.to_string()).join("project");
    assert!(!dir.exists(), "{} is frozen", dir.display());
    let study = study();
    let files = study.into_iter().map(|file| (file.path, file.bytes));
    write_all(&dir, &files.collect());
}

/// The parts of the formats that a project does not use. A new part does not compile here until it
/// is among them, which is when to add it to `study`.
fn missing(project: &Project) -> Vec<&'static str> {
    let mut used: BTreeMap<&'static str, bool> = BTreeMap::new();
    let mut uses = |what, is: bool| *used.entry(what).or_default() |= is;
    let changed = project.coders.values().filter_map(|doc| doc.setup.as_ref());
    for setup in project.info.setup.iter().chain(changed.map(|reg| &reg.v)) {
        let Setup {
            group_by,
            order: _,
            show: _,
            codes,
            layout: _,
            page_size: _,
            filters,
        } = setup;
        uses("setup.group_by", !group_by.is_empty());
        uses("setup.codes", codes.is_some());
        uses("setup.filters", !filters.is_empty());
        if let Some(CodesColumn {
            field: _,
            separator: _,
            label: _,
            names,
            codebook,
        }) = codes
        {
            uses("setup.codes.names", !names.is_empty());
            uses("setup.codes.codebook", codebook.is_some());
        }
    }
    for batch in project.data.batches() {
        uses("a batch somebody added", batch.by.is_some());
        uses("a batch nobody added", batch.by.is_none());
    }
    for doc in project.coders.values() {
        let CoderDoc {
            project: _,
            coder: _,
            name: _,
            uses: codes_with,
            copies,
            units,
            code_comments,
            noticed,
            setup,
            independent,
            rows,
            batches,
            left_out,
            codebooks,
        } = doc;
        uses("uses", codes_with.is_some());
        uses("copies", !copies.is_empty());
        uses("setup", setup.is_some());
        uses("independent", independent.is_some());
        uses("rows that count", rows.values().any(|r| r.v.counts));
        uses("rows left out", rows.values().any(|r| !r.v.counts));
        uses("batches", !batches.is_empty());
        uses("code_comments", !code_comments.is_empty());
        let on_units = units.values().flat_map(|regs| regs.comments.values());
        for reg in on_units.chain(code_comments.values().flat_map(BTreeMap::values)) {
            let Comment {
                text: _,
                reply_to,
                posted,
                deleted,
            } = &reg.v;
            uses("a reply", reply_to.is_some());
            uses("a deleted comment", *deleted);
            uses("an edited comment", !*deleted && reg.t > *posted);
        }
        for regs in units.values() {
            let UnitRegs {
                checked,
                codebook,
                coded,
                codes,
                comments,
                discuss,
                noticed,
            } = regs;
            uses("units.checked", checked.is_some());
            uses("units.codebook", codebook.is_some());
            uses("units.coded", coded.is_some());
            let codes = codes.as_ref().map(|reg| reg.v.as_ref());
            uses(
                "codes",
                codes.is_some_and(|c| c.is_some_and(|c| !c.0.is_empty())),
            );
            uses(
                "nothing applies",
                codes.is_some_and(|c| c.is_some_and(|c| c.0.is_empty())),
            );
            uses("codes taken back", codes == Some(None));
            uses("units.comments", !comments.is_empty());
            uses("units.discuss", discuss.is_some());
            uses("units.noticed", noticed.is_some());
        }
        for regs in noticed.values() {
            let NoticedRegs {
                deleted,
                description,
                made,
                merged_into,
                name,
            } = regs;
            uses("noticed.deleted", deleted.is_some());
            uses("noticed.description", description.is_some());
            uses("noticed.made", made.is_some());
            uses("noticed.merged_into", merged_into.is_some());
            uses("noticed.name", name.is_some());
        }
        for LeftOutRegs {
            all,
            units,
            comments,
        } in left_out.values()
        {
            uses("left_out.all", all.is_some());
            uses("left_out.units", !units.is_empty());
            uses("left_out.comments", !comments.is_empty());
        }
        for (id, regs) in codebooks {
            let CodebookRegs {
                name,
                from,
                deleted,
                locked,
                root_children,
                nodes,
                consensus,
            } = regs;
            uses("codebooks.name", name.is_some());
            uses("the first codebook", *id == CodebookId::original());
            let from = from.as_ref().map(|reg| reg.v.len());
            uses("an empty codebook", from == Some(0));
            uses("a copy of a codebook", from == Some(1));
            uses("a codebook merged of two", from == Some(2));
            uses("codebooks.deleted", deleted.is_some());
            uses("codebooks.locked", locked.is_some());
            uses("codebooks.root_children", root_children.is_some());
            for reg in consensus.values() {
                uses(
                    "a consensus",
                    reg.v.as_ref().is_some_and(|c| !c.0.is_empty()),
                );
                uses(
                    "a consensus on nothing",
                    reg.v.as_ref().is_some_and(|c| c.0.is_empty()),
                );
                uses("a consensus taken back", reg.v.is_none());
            }
            for regs in nodes.values() {
                let NodeRegs {
                    children,
                    color,
                    deleted,
                    description,
                    made,
                    merged_into,
                    name,
                    parent,
                } = regs;
                uses("nodes.children", children.is_some());
                uses(
                    "nodes.color",
                    color.as_ref().is_some_and(|reg| reg.v.is_some()),
                );
                uses(
                    "a color inherited again",
                    color.as_ref().is_some_and(|reg| reg.v.is_none()),
                );
                uses("nodes.deleted", deleted.is_some());
                uses("nodes.description", description.is_some());
                uses("nodes.made", made.is_some());
                uses("nodes.merged_into", merged_into.is_some());
                uses("nodes.name", name.is_some());
                uses("nodes.parent", parent.is_some());
            }
        }
    }
    let missing = used.into_iter().filter(|(_, is)| !is);
    missing.map(|(what, _)| what).collect()
}

const ANSWERS: &str = "\
student,task,answer,suggested
S1,loops,\"I kept losing my place, so I printed \"\"i\"\" each time.\",Debugging
S2,loops,Für mich war es einfach.,
S3,loops,\"I gave up.
Then I asked a friend.\",Asking for help; Giving up
S1,lists,Appending was fun!,Joy
S2,lists,=SUM(A1:A3) is what I tried first.,
S3,lists,,Giving up
";

/// Two more rows, and one that says something else, without the column of codes but with another.
const MORE: &str = "\
student,task,answer,year
S2,loops,For me it was easy.,2
S4,loops,The error message told me.,1
S4,lists,I copied it from the slides.,1
";

const PILOT: &str = "\
student,task,answer
P1,loops,test test
P2,loops,asdf
";

/// What a file is imported with.
fn table(name: &str, text: &str) -> (ImportJob, Options) {
    let mut job = ImportJob::new();
    job.add_file(name, text.as_bytes().to_vec(), 1_796_300_000_000)
        .unwrap();
    let options = json!({"id_columns": ["student", "task"]});
    (job, serde_json::from_value(options).unwrap())
}

/// Adds the units of a file, with its values where the project says something else.
fn add_file(c: &mut Copies, who: &str, name: &str, text: &str) {
    let (job, options) = table(name, text);
    let how = Adding {
        update: true,
        repeat: false,
    };
    c.replace(who, |s, now| {
        let files = job.add_to(s, "long-table", &options, how, now, entropy(now));
        files.unwrap()
    });
}

fn decide(taken: &mut Incoming, c: &Copies, change: Value, choice: Value) {
    let change = serde_json::from_value(c.fill(&change)).unwrap();
    let choice = serde_json::from_value(c.fill(&choice)).unwrap();
    taken.decide([Which::One { change }], Some(choice));
}

fn consensus(unit: &str, codes: Value) -> Value {
    json!({"command": "set_consensus", "units": [unit], "codes": codes})
}

fn leave_out(what: Value) -> Value {
    json!({"command": "leave_out", "what": what})
}

fn says(unit: &str, text: &str, reply_to: Option<&str>, called: &str) -> Value {
    let on = json!({"kind": "unit", "unit": unit});
    let mut json = json!({"command": "add_comment", "on": on, "text": text, "as": called});
    if let Some(comment) = reply_to {
        json["reply_to"] = json!(comment);
    }
    json
}

/// The `.zip` that Ana has at the end of a small study by three people, file by file. Together
/// they use every part of the formats.
fn study() -> Vec<ProjectFile> {
    let start = 1_796_400_000_000;
    let (job, options) = table("answers.csv", ANSWERS);
    let setup = json!({
        "group_by": ["task"],
        "order": {"kind": "sorted", "keys": [{"field": "student", "descending": false}]},
        "show": [
            {"field": "student", "renderer": "text", "options": {}, "table": true},
            {"field": "answer", "renderer": "featured", "options": {}, "table": true},
        ],
        "codes": {"field": "suggested", "separator": ";", "label": "Suggested", "names": {}},
        "layout": "list",
        "page_size": 20,
        "filters": [{"kind": "coded", "by": "me", "coded": false}],
    });
    let files = job.create_project(
        "long-table",
        &options,
        "Every feature",
        &serde_json::from_value(setup).unwrap(),
        start,
        entropy(start),
    );
    let first = Session::open(&files.unwrap(), start).unwrap();
    let mut c = Copies::starting("ana", first, start);

    // Ana begins a codebook.
    c.join("ana", "Ana");
    c.act("ana", &json!({"command": "set_independent", "on": true}));
    let felt = json!({
        "command": "create_node", "kind": "group", "name": "Affect", "color": "#e5a50a",
        "description": "How it felt", "as": "affect",
    });
    c.act("ana", &felt);
    for (kind, name, parent, called) in [
        ("code", "Joy", Some("$affect"), "joy"),
        ("code", "Frustration", Some("$affect"), "frustration"),
        ("code", "Unsure", Some("$affect"), "unsure"),
        ("group", "Strategies", None, "strategies"),
        ("code", "Debugging", Some("$strategies"), "debugging"),
        ("code", "Giving up", Some("$strategies"), "giving-up"),
        ("code", "Other", None, "other"),
    ] {
        c.act("ana", &create(kind, name, parent, called));
    }

    // Cy only tries it out. Bo codes, and changes the codebook.
    c.copy("ana", "cy");
    c.join("cy", "Cy");
    c.act("cy", &codes("S1|loops", &["$other"]));
    c.act("cy", &says("S1|loops", "Just a test", None, "test"));
    c.copy("ana", "bo");
    c.join("bo", "Bo");
    c.wait(60_000);
    let nothing =
        |unit: &str, on: bool| json!({"command": "set_nothing_applies", "units": [unit], "on": on});
    let flag = |unit: &str| json!({"command": "set_discuss", "unit": unit, "on": true});
    c.all_act(
        "bo",
        &[
            codes("S1|loops", &["$frustration"]),
            nothing("S2|loops", true),
            codes("S3|loops", &["$giving-up"]),
            nothing("S3|lists", true),
            nothing("S3|lists", false),
            codes("S1|lists", &["$joy", "$other"]),
            flag("S1|lists"),
            says("S1|loops", "Is this [[Frustration]]?\nOr [[Unsure]]?", None, "question"),
            says("S2|loops", "Tpyo", None, "typo"),
            says("S3|loops", "Not about the loop at all.", None, "beside-it"),
            json!({"command": "delete_comment", "comment": "$typo"}),
            json!({"command": "edit_comment", "comment": "$question", "text": "Is this [[Frustration]]?"}),
        ],
    );

    // Meanwhile Ana codes the same units, and makes a code that Bo makes, too.
    c.all_act(
        "ana",
        &[
            codes("S1|loops", &["$frustration", "$debugging"]),
            codes("S2|loops", &["$joy"]),
            codes("S3|loops", &["$giving-up", "$unsure"]),
            codes("S1|lists", &["$joy"]),
            codes("S2|lists", &["$debugging", "$other"]),
            create("code", "Asking for help", Some("$strategies"), "help"),
            codes("S3|loops", &["$help"]),
        ],
    );
    c.wait(60_000);
    c.all_act(
        "bo",
        &[
            create("code", "Asking for help", Some("$strategies"), "help-too"),
            codes("S3|loops", &["$help-too"]),
            create("code", "Copying", Some("$strategies"), "copying"),
            edit("$frustration", "description", "Blocked by the task, and says so"),
            edit("$joy", "name", "Enjoyment"),
            edit("$other", "color", "#9a9996"),
            json!({"command": "move_node", "id": "$strategies", "before": "$affect"}),
            merge("$unsure", "$frustration"),
            json!({"command": "move_node", "id": "$giving-up", "parent": "$strategies", "before": "$debugging"}),
            on_node("delete_node", "$other"),
            comment("$copying", "From the slides, for example.", "example"),
        ],
    );

    // Ana merges Bo's file: some of it stays out, the code they both made becomes one, and one that
    // she has used since goes.
    c.merge("ana", "cy");
    let mut taken = c.open("ana", "bo");
    let book = CodebookId::original().to_string();
    let twin = json!({"about": "new_node", "codebook": book, "node": "$help-too"});
    decide(
        &mut taken,
        &c,
        twin,
        json!({"choice": "same_as", "node": "$help"}),
    );
    let coding = json!({"about": "coding", "coder": "$bo", "unit": "S2|loops"});
    decide(&mut taken, &c, coding, json!({"choice": "leave"}));
    let deletion = json!({"about": "node", "codebook": book, "node": "$other", "part": "deleted"});
    decide(&mut taken, &c, deletion, json!({"choice": "take"}));
    let said = json!({"about": "comment", "coder": "$bo", "comment": "$beside-it"});
    decide(&mut taken, &c, said, json!({"choice": "leave"}));
    c.finish("ana", &taken);
    // The one with the smaller id stands for both.
    let help = ["$help", "$help-too"]
        .into_iter()
        .min_by_key(|name| c.node(name));
    let help = help.unwrap();
    c.wait(60_000);
    c.all_act(
        "ana",
        &[
            says(
                "S1|loops",
                "Yes: \"I kept losing my place\".",
                Some("$question"),
                "answer",
            ),
            comment("$copying", "Only if they say so.", "only-if"),
            json!({"command": "set_checked", "units": ["S1|loops"], "on": true}),
            json!({"command": "edit_node", "id": "$frustration", "color": "#c01c28"}),
            json!({"command": "edit_node", "id": "$frustration", "color": null}),
            consensus("S1|loops", json!(["$frustration"])),
            consensus("S2|loops", json!([])),
            consensus("S3|loops", json!([help])),
            consensus("S3|loops", Value::Null),
        ],
    );

    // A second version of the codebook, the first one locked; and what else can be done with them.
    let copy = |name: &str, from: &str, called: &str| json!({"command": "create_codebook", "name": name, "from": from, "as": called});
    c.all_act(
        "ana",
        &[
            copy("Version 2", &book, "second"),
            json!({"command": "lock_codebook", "codebook": book, "locked": true}),
            json!({"command": "use_codebook", "codebook": "$second"}),
            copy("Draft", "$second", "draft"),
            create("code", "Joking", Some("$affect"), "joking"),
            json!({"command": "merge_codebooks", "a": "$second", "b": "$draft", "name": "Version 3", "as": "third"}),
            json!({"command": "create_codebook", "name": "Scratch", "as": "scratch"}),
            json!({"command": "delete_codebook", "codebook": "$scratch"}),
            consensus("S1|lists", json!(["$joy"])),
        ],
    );
    let mut setup = json!(c.s("ana").setup().0);
    setup["codes"]["codebook"] = json!("$second");
    setup["filters"] = json!([{"kind": "disagreement"}]);
    c.act("ana", &json!({"command": "put_setup", "setup": setup}));

    // Some of it is done on another computer.
    c.second("ana", "laptop");
    c.act("laptop", &flag("S3|lists"));
    c.act(
        "laptop",
        &says("S3|lists", "They left it empty.", None, "empty"),
    );
    c.merge("ana", "laptop");

    // More data. What was for trying things out is left out.
    c.wait(60_000);
    add_file(&mut c, "ana", "more.csv", MORE);
    add_file(&mut c, "ana", "pilot.csv", PILOT);
    let pilot = c.s("ana").project().data.batches().last().unwrap();
    let pilot = json!({"kind": "batch", "batch": pilot.id});
    let unit = |unit: &str| json!({"kind": "units", "units": [unit]});
    c.all_act(
        "ana",
        &[
            leave_out(pilot),
            leave_out(unit("S4|loops")),
            leave_out(unit("S4|lists")),
            json!({"command": "bring_back", "what": unit("S4|loops")}),
            leave_out(json!({"kind": "coder", "coder": "$cy"})),
        ],
    );

    // Bo gets all that, and goes on with the second version.
    c.merge("bo", "ana");
    c.wait(60_000);
    c.all_act(
        "bo",
        &[
            json!({"command": "use_codebook", "codebook": "$second"}),
            codes("S4|loops", &["$debugging", "$joking"]),
            codes("S2|lists", &["$copying"]),
        ],
    );
    c.merge("ana", "bo");
    let ana = c.s("ana");
    let request = serde_json::from_value(bundle_at(ana.clock() + 60_000)).unwrap();
    unzipped(&ana.export(&request).unwrap().bytes)
}

fn unzipped(zip: &[u8]) -> Vec<ProjectFile> {
    let mut zip = ZipArchive::new(Cursor::new(zip)).unwrap();
    let files = (0..zip.len()).map(|i| {
        let mut entry = zip.by_index(i).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let path = entry.name().unwrap().into_owned();
        ProjectFile { path, bytes }
    });
    files.collect()
}
