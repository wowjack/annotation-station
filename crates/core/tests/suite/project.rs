//! A project is read from all of its files, or not at all (FORMATS §5.1).

use crate::common;
use crate::common::{Pool, batch, batch_id, coder, create, project_from, run};
use annotation_station_core::data::{Data, MAX_BATCHES};
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::format::ProjectFile;
use annotation_station_core::format::coder::RowVersion;
use annotation_station_core::model::Reg;
use annotation_station_core::project::Project;
use annotation_station_core::session::Session;
use annotation_station_core::setup::Setup;
use serde_json::json;

/// Two coders with some work each.
fn files() -> Vec<ProjectFile> {
    let mut f = Pool::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let joy = create(&mut alex, 110, "code", "Joy", None);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    run(
        &mut bo,
        140,
        json!({"command": "set_codes", "units": ["u1"], "add": [joy]}),
    );
    bo.project().files()
}

fn refused(files: &[ProjectFile]) -> CoreError {
    Project::read(files).unwrap_err()
}

#[test]
fn a_project_gives_the_files_it_was_read_from() {
    let mut files = files();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths[..2], ["project.json", "data/d_0000000001.json"]);
    assert_eq!(paths.len(), 4);
    let project = Project::read(&files).unwrap();
    assert_eq!(project.files(), files);
    // In whatever order they come.
    files.reverse();
    assert_eq!(Project::read(&files).unwrap(), project);
}

#[test]
fn a_problem_with_one_file_refuses_all() {
    let good = files();
    for (path, message) in [
        ("project.json", "the project has no project.json"),
        ("data/d_0000000001.json", "the project has no data file"),
    ] {
        let rest: Vec<_> = good.iter().filter(|f| f.path != path).cloned().collect();
        assert_eq!(refused(&rest).message, message);
    }
    let with = |path: &str, bytes: &[u8]| {
        let mut files = good.clone();
        files.push(ProjectFile {
            path: path.into(),
            bytes: bytes.into(),
        });
        refused(&files)
    };
    let bo = &good[3];
    let e = with(&bo.path, &bo.bytes);
    assert_eq!(e.message, format!("{}: the file is there twice", bo.path));
    let e = with("coders/bo.txt", &bo.bytes);
    assert_eq!(e.message, "\"coders/bo.txt\" is not part of a project");
    let e = with("coders/cy-0001.json", &bo.bytes);
    assert!(e.message.contains("holds the work of bo-"), "{}", e.message);
    assert_eq!(e.detail["file"], "coders/cy-0001.json");
    let e = with("coders/cy-0001.json", b"{");
    assert_eq!(e.code, ErrorCode::InvalidFile);
    let other = String::from_utf8(bo.bytes.clone()).unwrap();
    let other = other.replace("p_0000000001", "p_0000000002");
    let e = with("coders/cy-0001.json", other.as_bytes());
    assert_eq!(e.code, ErrorCode::WrongProject);

    let data = String::from_utf8(good[1].bytes.clone()).unwrap();
    let e = with("data/d_0000000002.json", data.as_bytes());
    assert!(e.message.contains("holds the batch d_0000000001"), "{e:?}");
    let other = data.replace("p_0000000001", "p_0000000002");
    let e = with("data/d_0000000001x.json", other.as_bytes());
    assert!(e.message.contains("not part of a project"), "{e:?}");
    let other = other.replace("d_0000000001", "d_0000000002");
    let e = with("data/d_0000000002.json", other.as_bytes());
    assert!(
        e.message.contains("belongs to the project p_0000000002"),
        "{e:?}"
    );
    assert_eq!(e.code, ErrorCode::WrongProject);
    assert_eq!(e.detail["file"], "data/d_0000000002.json");
}

/// One would hide the other.
#[test]
fn two_comments_with_the_same_id_are_refused() {
    let say = json!({"command": "add_comment", "on": {"kind": "unit", "unit": "u1"}, "text": "Hm"});
    let mut f = Pool::default();
    let (mut alex, _) = coder("Alex", &f, 100);
    let first = run(&mut alex, 110, say.clone()).created.remove(0);
    f.sync(&mut alex, 120);
    let (mut bo, _) = coder("Bo", &f, 130);
    let second = run(&mut bo, 140, say).created.remove(0);
    let mut files = bo.project().files();
    let of_bo = String::from_utf8(files[3].bytes.clone()).unwrap();
    assert!(of_bo.contains(&second));
    files[3].bytes = of_bo.replace(&second, &first).into();
    let e = refused(&files);
    assert_eq!(e.code, ErrorCode::InvalidFile);
    let expected = format!("two comments have the id {first}, and one of them is by bo-");
    assert!(e.message.starts_with(&expected), "{e:?}");
}

/// The time it takes to put data together grows with the fields, not with their square: this test
/// would take minutes.
#[test]
fn many_fields_in_many_data_files_are_put_together_quickly() {
    let fields: Vec<String> = (0..60_000).map(|i| format!("field {i}")).collect();
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    let batches = [1, 2].map(|n| {
        let values = vec![n.to_string(); fields.len()];
        batch(n, &fields, [("u1".to_owned(), values)].into_iter())
    });
    let data = Data::new(batches.to_vec()).unwrap();
    let unit = &data.all().units()[0];
    assert!(unit.values.iter().all(|v| v == "2"));
    assert_eq!(data.values(&batches[0], &unit.id), vec!["1"; fields.len()]);
    let setup = Setup::default_for(data.all().fields());
    setup.validate(data.all().fields()).unwrap();
}

#[test]
fn a_project_has_at_most_a_hundred_data_files() {
    let with = |n: usize| {
        let batches = (1..=n as u64).map(|i| batch(i, &["text"], std::iter::empty()));
        Data::new(batches.collect())
    };
    assert_eq!(with(MAX_BATCHES).unwrap().batches().len(), 100);
    let e = with(MAX_BATCHES + 1).unwrap_err();
    assert_eq!(e.code, ErrorCode::LimitExceeded);

    let twice = [1, 2, 1].map(|i| batch(i, &["text"], std::iter::empty()));
    let e = Data::new(twice.to_vec()).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidFile);
    assert!(e.message.contains("the batch d_0000000001 twice"), "{e:?}");
}

/// Limits that concern all data files together are checked before anything is put together.
#[test]
fn too_many_units_in_all_data_files_together_are_refused() {
    let files = |second: usize| {
        let batches = [(1, 0), (2, second)].map(|(n, from)| {
            let rows = (from..from + 12_000).map(|i| (format!("u{i}"), vec![String::new()]));
            batch(n, &["text"], rows)
        });
        let info = common::project().info;
        let info = annotation_station_core::format::project::write(&info);
        let info = ProjectFile {
            path: "project.json".into(),
            bytes: info,
        };
        let batches = batches
            .iter()
            .map(annotation_station_core::format::batch::file);
        [info].into_iter().chain(batches).collect::<Vec<_>>()
    };
    // Mostly the same units: 12 000 + 6 000 different ones.
    assert_eq!(
        Project::read(&files(6_000)).unwrap().data.all().len(),
        18_000
    );
    let e = refused(&files(12_000));
    assert_eq!(e.code, ErrorCode::LimitExceeded, "{e:?}");
}

fn words(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|t| (*t).to_owned()).collect()
}

/// FORMATS §5.11.
#[test]
fn units_come_from_every_batch_that_counts() {
    let row = |id: &str, values: &[&str]| (id.to_owned(), words(values));
    let first = [
        row("u1", &["one", "A"]),
        row("u2", &["two", "A"]),
        row("u3", &["three", "B"]),
    ];
    let second = [
        row("u3", &["x", "three, corrected"]),
        row("u4", &["y", "four"]),
    ];
    let project = project_from(vec![
        batch(20, &["extra", "text"], second.into_iter()),
        batch(10, &["text", "condition"], first.into_iter()),
    ]);
    let ids = project.data.batches().iter().map(|b| b.id.clone());
    assert_eq!(ids.collect::<Vec<_>>(), [batch_id(10), batch_id(20)]);
    // Read back from its files, in any order, it is the same.
    let mut files = project.files();
    files.reverse();
    assert_eq!(Project::read(&files).unwrap(), project);

    let units = |s: &Session| -> Vec<(String, Vec<String>)> {
        assert_eq!(s.dataset().fields(), ["text", "condition", "extra"]);
        let units = s.dataset().units().iter();
        units
            .map(|u| (u.id.to_string(), u.values.clone()))
            .collect()
    };
    let mut s = Session::new(project.clone(), 100);
    let all = vec![
        row("u1", &["one", "A", ""]),
        row("u2", &["two", "A", ""]),
        row("u3", &["three, corrected", "", "x"]),
        row("u4", &["four", "", "y"]),
    ];
    assert_eq!(units(&s), all);
    // Stamps go on from when units were added.
    let who = annotation_station_core::session::Identity::New { name: "Al".into() };
    s.set_identity(who, 5, common::entropy(1)).unwrap();
    assert_eq!(s.clock(), 21);

    // What the coders decided about units and batches.
    let mut doc = s.own_document().unwrap().clone();
    let with = |doc: &annotation_station_core::format::coder::CoderDoc| {
        let mut project = project.clone();
        project.coders.insert(doc.coder.clone(), doc.clone());
        // Their files say so, too.
        Session::open(&project.files(), 100).unwrap()
    };
    let version = |n, counts| {
        let batch = batch_id(n);
        Reg::new(30, RowVersion { batch, counts })
    };
    doc.rows.insert(common::unit("u1"), version(10, false));
    doc.rows.insert(common::unit("u3"), version(10, true));
    let expected = vec![
        all[1].clone(),
        row("u3", &["three", "B", ""]),
        all[3].clone(),
    ];
    assert_eq!(units(&with(&doc)), expected);
    // Without the batch chosen for u3, the other one is left.
    doc.batches.insert(batch_id(10), Reg::new(31, false));
    assert_eq!(units(&with(&doc)), all[2..]);
    doc.batches.insert(batch_id(20), Reg::new(31, false));
    assert_eq!(units(&with(&doc)), []);
}

/// Nothing is written before somebody says who they are, and then only their own file.
#[test]
fn a_session_writes_the_current_coders_file_only() {
    assert_eq!(common::open().own_file(), None);
    let files = files();
    let mut s = Session::open(&files, 200).unwrap();
    assert_eq!(s.own_file(), None);
    let bo = s.project().coders.keys().nth(1).unwrap().clone();
    let who = annotation_station_core::session::Identity::Existing {
        coder: bo,
        copy: None,
    };
    s.set_identity(who, 200, common::entropy(1)).unwrap();
    assert_eq!(s.own_file().as_ref(), Some(&files[3]));
    create(&mut s, 210, "code", "Fear", None);
    let now = s.project().files();
    assert_eq!(now[..3], files[..3]);
    assert_eq!(Some(&now[3]), s.own_file().as_ref());
    assert_ne!(now[3], files[3]);
}
