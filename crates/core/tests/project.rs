//! A project is read from all of its files, or not at all (FORMATS §1.1).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::format::ProjectFile;
use annotation_station_core::project::Project;
use annotation_station_core::session::Session;
use common::{Pool, coder, create, run};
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
    assert_eq!(paths[..2], ["project.json", "data/units.json"]);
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
    for path in ["project.json", "data/units.json"] {
        let rest: Vec<_> = good.iter().filter(|f| f.path != path).cloned().collect();
        assert_eq!(refused(&rest).message, format!("the project has no {path}"));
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
}

/// Nothing is written before somebody says who they are, and then only their own file.
#[test]
fn a_session_writes_the_current_coders_file_only() {
    assert_eq!(common::open().own_file(), None);
    let files = files();
    let mut s = Session::open(&files, 200).unwrap();
    assert_eq!(s.own_file(), None);
    let bo = s.project().coders.keys().nth(1).unwrap().clone();
    let who = annotation_station_core::session::Identity::Existing { coder: bo };
    s.set_identity(who, 200, common::entropy(1)).unwrap();
    assert_eq!(s.own_file().as_ref(), Some(&files[3]));
    create(&mut s, 210, "code", "Fear", None);
    let now = s.project().files();
    assert_eq!(now[..3], files[..3]);
    assert_eq!(Some(&now[3]), s.own_file().as_ref());
    assert_ne!(now[3], files[3]);
}
