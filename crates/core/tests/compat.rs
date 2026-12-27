//! Every released version of the formats still opens (`docs/VERSIONING.md`).
//!
//! `tests/fixtures/compat/<version>/project` is a project folder as that version wrote it.
//! It is **never edited**: it is the proof that this build still reads what people have on
//! their disks. `expected/` is what this build makes of it: every coder's file as it would
//! write it, the setup, and what it tells the user. Run with `BLESS=1` to rewrite
//! `expected/`; review the diff before committing.
//!
//! A release that changes the formats freezes a project of its own version with
//! `just freeze-fixture` (the ignored test below).

// Test code: a panic is how a check fails.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use annotation_station_core::format::project::{self, ImportRecipe, ProjectJson, SourceInfo};
use annotation_station_core::format::{FORMAT_VERSION, FileVersion, ProjectFile, units};
use annotation_station_core::ids::{CodebookId, UnitId};
use annotation_station_core::model::{Dataset, Unit};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{FileStatus, Identity, Session};
use annotation_station_core::setup::{CodesColumn, Setup};
use annotation_station_core::view::Filter;
use common::{Folder, entropy, run};
use serde_json::{Value, json};

const NOW: u64 = 1_900_000_000_000;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compat")
}

/// Every file of a project folder, `project.json` first.
fn read_folder(dir: &Path) -> Vec<ProjectFile> {
    let file = |path: &str| ProjectFile {
        path: path.to_owned(),
        bytes: fs::read(dir.join(path)).unwrap(),
    };
    let mut files = vec![file("project.json"), file("data/units.json")];
    let mut coders: Vec<String> = fs::read_dir(dir.join("coders"))
        .unwrap()
        .map(|e| format!("coders/{}", e.unwrap().file_name().to_string_lossy()))
        .collect();
    coders.sort();
    files.extend(coders.iter().map(|p| file(p)));
    files
}

/// A session on the files, every one of which must be readable.
fn open(files: &[ProjectFile]) -> Session {
    let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
    for f in &files[2..] {
        let name = f.path.trim_start_matches("coders/");
        let report = s.put_file(name, &f.bytes, NOW);
        assert_eq!(
            report.status,
            FileStatus::Ok,
            "{}: {:?}",
            f.path,
            report.detail
        );
    }
    s
}

fn pretty(value: &impl serde::Serialize) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).unwrap();
    text.push('\n');
    text.into_bytes()
}

/// What this build makes of a project: file name → content.
fn outcome(s: &Session) -> BTreeMap<String, Vec<u8>> {
    let mut out: BTreeMap<String, Vec<u8>> = s
        .project_files()
        .into_iter()
        .filter(|f| f.path.starts_with("coders/"))
        .map(|f| (f.path, f.bytes))
        .collect();
    let QueryResult::Project(info) = s.query(&Query::Project {}).unwrap() else {
        panic!()
    };
    out.insert("setup.json".into(), pretty(&info.setup));
    let QueryResult::Compatibility(report) = s.query(&Query::Compatibility {}).unwrap() else {
        panic!()
    };
    let mut report = serde_json::to_value(&*report).unwrap();
    // The one thing that changes with every release.
    report.as_object_mut().unwrap().remove("app");
    out.insert("compatibility.json".into(), pretty(&report));
    out
}

fn expected_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let name = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn versions() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

#[test]
fn every_released_version_still_opens() {
    let mut failed = Vec::new();
    for dir in versions() {
        let files = read_folder(&dir.join("project"));
        let s = open(&files);
        let actual = outcome(&s);
        let expected_dir = dir.join("expected");
        if std::env::var_os("BLESS").is_some() {
            let _ = fs::remove_dir_all(&expected_dir);
            for (name, bytes) in &actual {
                let path = expected_dir.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, bytes).unwrap();
            }
        }
        let expected = expected_files(&expected_dir);
        for name in actual.keys().chain(expected.keys()) {
            if actual.get(name) != expected.get(name) {
                failed.push(format!(
                    "{}/expected/{name} differs.\n--- expected\n{}\n--- actual\n{}",
                    dir.display(),
                    String::from_utf8_lossy(expected.get(name).map_or(&[][..], |b| b)),
                    String::from_utf8_lossy(actual.get(name).map_or(&[][..], |b| b)),
                ));
            }
        }

        // What this build wrote reads back as the same project, in the current version.
        let written: Vec<ProjectFile> = s.project_files();
        let again = open(&written);
        assert_eq!(again.project_files(), written, "{}", dir.display());
        let QueryResult::Compatibility(report) = again.query(&Query::Compatibility {}).unwrap()
        else {
            panic!()
        };
        let coders: Vec<FileVersion> = report
            .files
            .iter()
            .filter(|f| f.name.starts_with("coders/"))
            .map(|f| f.version)
            .collect();
        assert!(!coders.is_empty() && coders.iter().all(|v| *v == FORMAT_VERSION));
        assert!(report.losses.iter().all(|l| !l.name.starts_with("coders/")));
    }
    assert!(
        failed.is_empty(),
        "{}\n(BLESS=1 rewrites)",
        failed.join("\n\n")
    );
}

/// The release checklist: a version that changes the formats freezes a project of its own.
#[test]
fn the_current_version_has_a_frozen_project() {
    let dir = fixtures().join(FORMAT_VERSION.to_string()).join("project");
    assert!(
        dir.join("project.json").exists(),
        "no frozen project for format version {FORMAT_VERSION}: run `just freeze-fixture`"
    );
    let files = read_folder(&dir);
    let s = open(&files);
    let QueryResult::Compatibility(report) = s.query(&Query::Compatibility {}).unwrap() else {
        panic!()
    };
    assert!(report.files.iter().all(|f| f.version == FORMAT_VERSION));
    assert!(!report.converts && report.notes.is_empty() && report.losses.is_empty());
}

#[test]
fn version_1_is_told_what_version_2_changed() {
    let s = open(&read_folder(&fixtures().join("1.x/project")));
    let QueryResult::Compatibility(report) = s.query(&Query::Compatibility {}).unwrap() else {
        panic!()
    };
    assert!(report.converts);
    assert_eq!(report.oldest_major, 1);
    assert_eq!(report.oldest.to_string(), "1.x");
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].version.to_string(), "2.0");
    let lost: Vec<(&str, &str)> = report
        .losses
        .iter()
        .map(|l| (l.name.as_str(), l.what.as_str()))
        .collect();
    assert_eq!(
        lost,
        [
            (
                "project.json",
                "The project had 2 views. The first one became its setup; the others are not kept."
            ),
            (
                "coders/alex-7f3a.json",
                "The views this coder shared are not kept."
            ),
        ]
    );
}

/// Writes `fixtures/compat/<FORMAT_VERSION>/project`: a project that uses every part of the
/// formats, made by this build. Refuses to overwrite a frozen project.
#[test]
#[ignore = "run by `just freeze-fixture` when a release changes the formats"]
fn freeze_fixture() {
    let dir = fixtures().join(FORMAT_VERSION.to_string()).join("project");
    assert!(
        !dir.exists(),
        "{} is frozen and must not change",
        dir.display()
    );
    let files = scenario();
    for f in &files {
        let path = dir.join(&f.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &f.bytes).unwrap();
    }
}

/// Two coders using codes, groups, colors, descriptions, a deleted and a merged code, two
/// codebooks, the codes column, consensus, flags, comments with replies, an edited and a
/// deleted comment, and a setup with filters.
fn scenario() -> Vec<ProjectFile> {
    let fields: Vec<String> = ["who", "text", "labels"].map(String::from).to_vec();
    let units: Vec<Unit> = (1..=4)
        .map(|i| Unit {
            id: UnitId::parse(&format!("u{i}")).unwrap(),
            values: vec![
                format!("P{i}"),
                format!("Answer {i}, with \"quotes\" and ünïcode"),
                if i % 2 == 0 {
                    "Joy".into()
                } else {
                    "Joy, Other".into()
                },
            ],
        })
        .collect();
    let dataset = Dataset::new(fields.clone(), units).unwrap();
    let id = common::project_id();
    let setup = Setup {
        codes: Some(CodesColumn {
            field: "labels".into(),
            separator: ",".into(),
            label: "Suggested".into(),
            names: BTreeMap::new(),
            codebook: None,
        }),
        filters: vec![Filter::Disagreement {}],
        ..Setup::default_for(&fields)
    };
    let p = ProjectJson {
        project: id.clone(),
        name: "Every feature".into(),
        created: NOW,
        app: annotation_station_core::VERSION.into(),
        import: ImportRecipe {
            importer: "long-table".into(),
            options: BTreeMap::new(),
            sources: vec![SourceInfo {
                name: "answers.csv".into(),
                size: 100,
                modified: NOW,
            }],
            units: 4,
        },
        setup: Some(setup),
    };
    let (project_json, units_json) = (project::write(&p), units::write(&id, &dataset));
    let mut folder = Folder::default();
    let session = |name: &str, folder: &Folder, t: u64| {
        let mut s = Session::open(&project_json, &units_json).unwrap();
        folder.load(&mut s, t);
        let me = s
            .set_identity(Identity::New { name: name.into() }, t, entropy(t))
            .unwrap();
        (s, me)
    };

    let mut t = NOW + 1000;
    let mut tick = || {
        t += 1000;
        t
    };
    let (mut ana, ana_id) = session("Ana", &folder, tick());
    let mut now = tick();
    let created = |s: &mut Session, now: u64, command: Value| -> String {
        run(s, now, command).created[0].clone()
    };
    let affect = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "group", "name": "Affect", "color": "#e5a50a", "description": "How it felt"}),
    );
    now = tick();
    let joy = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "code", "name": "Joy", "parent": affect}),
    );
    now = tick();
    let frustration = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "code", "name": "Frustration", "parent": affect}),
    );
    now = tick();
    let other = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "code", "name": "Other", "color": "#9a9996"}),
    );
    now = tick();
    let gone = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "code", "name": "Gone"}),
    );
    now = tick();
    let old = created(
        &mut ana,
        now,
        json!({"command": "create_node", "kind": "code", "name": "Old"}),
    );
    let commands = [
        json!({"command": "set_codes", "units": ["u1", "u2"], "add": [joy, frustration]}),
        json!({"command": "set_codes", "units": ["u3"], "add": [other, old, gone]}),
        json!({"command": "delete_node", "id": gone}),
        json!({"command": "merge_code", "from": old, "into": joy}),
        json!({"command": "move_node", "id": other, "before": affect}),
        json!({"command": "set_discuss", "unit": "u2", "on": true}),
        json!({"command": "add_comment", "unit": "u1", "text": "Is this [[Joy]]?"}),
        json!({"command": "set_consensus", "units": ["u1"], "codes": [joy]}),
        json!({"command": "set_name", "name": "Ana B."}),
    ];
    for command in commands {
        now = tick();
        run(&mut ana, now, command);
    }
    let save = |s: &mut Session, folder: &mut Folder, now: u64| folder.sync(s, now);
    now = tick();
    save(&mut ana, &mut folder, now);

    let (mut bo, bo_id) = session("Bo", &folder, tick());
    let first_comment = ana.effective().coders[&ana_id].comments[&common::unit("u1")]
        .keys()
        .next()
        .unwrap()
        .to_string();
    let commands = [
        json!({"command": "set_codes", "units": ["u1"], "add": [joy]}),
        json!({"command": "set_codes", "units": ["u2"], "add": [other]}),
        json!({"command": "add_comment", "unit": "u1", "text": "Yes, Joy.", "reply_to": first_comment}),
        json!({"command": "add_comment", "unit": "u2", "text": "Typo"}),
        json!({"command": "edit_node", "id": frustration, "description": "Annoyed, stuck"}),
    ];
    for command in commands {
        now = tick();
        run(&mut bo, now, command);
    }
    let typo = bo.effective().coders[&bo_id].comments[&common::unit("u2")]
        .keys()
        .next()
        .unwrap()
        .to_string();
    let mine = bo.effective().coders[&bo_id].comments[&common::unit("u1")]
        .keys()
        .next()
        .unwrap()
        .to_string();
    now = tick();
    run(
        &mut bo,
        now,
        json!({"command": "delete_comment", "unit": "u2", "comment": typo}),
    );
    now = tick();
    run(
        &mut bo,
        now,
        json!({"command": "edit_comment", "unit": "u1", "comment": mine, "text": "Yes: Joy."}),
    );
    now = tick();
    let second = created(
        &mut bo,
        now,
        json!({"command": "create_codebook", "name": "Second", "from": CodebookId::original()}),
    );
    for command in [
        json!({"command": "use_codebook", "codebook": second}),
        json!({"command": "edit_node", "id": joy, "name": "Delight"}),
        json!({"command": "set_codes", "units": ["u4"], "add": [joy]}),
        json!({"command": "lock_codebook", "codebook": CodebookId::original(), "locked": true}),
    ] {
        now = tick();
        run(&mut bo, now, command);
    }
    now = tick();
    save(&mut bo, &mut folder, now);

    let mut files = vec![
        ProjectFile {
            path: project::PATH.into(),
            bytes: project_json.clone(),
        },
        ProjectFile {
            path: units::PATH.into(),
            bytes: units_json.clone(),
        },
    ];
    files.extend(folder.0.iter().map(|(name, bytes)| ProjectFile {
        path: format!("coders/{name}"),
        bytes: bytes.clone(),
    }));
    files
}
