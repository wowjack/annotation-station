//! Every export of the fixture project equals its golden file, codebook files round-trip, and crafted bundles are refused.
//!
//! `tests/fixtures/export/project` is a project folder; `expected/` holds what it exports
//! to. The workbook is compared as the cells read back from it. `e2e/test_export.py`
//! downloads the same files through the app. Run with `BLESS=1` to rewrite `expected/`;
//! review the diff before committing.

// Test code: a panic is how a check fails.
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use crate::common;
use crate::common::{Pool, create, entropy, run};
use annotation_station_core::VERSION;
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::export::{ExportRequest, Exported, bundle};
use annotation_station_core::format::export::{self as export_note, Origin};
use annotation_station_core::format::{FORMAT_VERSION, ProjectFile, codebook_file};
use annotation_station_core::ids::{CoderId, ProjectId};
use annotation_station_core::session::{Identity, Session};
use calamine::{Data, Reader, Xlsx};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const NOW: u64 = 1_796_500_000_000;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/export")
}

/// Where the fixture project's units are.
const DATA: &str = "data/d_0000000001.json";

/// The files of the fixture project: `project.json`, the units, then the coders by name.
fn folder() -> Vec<ProjectFile> {
    let dir = fixtures().join("project");
    let mut coders: Vec<String> = fs::read_dir(dir.join("coders"))
        .unwrap()
        .map(|e| format!("coders/{}", e.unwrap().file_name().to_str().unwrap()))
        .collect();
    coders.sort();
    ["project.json".to_owned(), DATA.to_owned()]
        .into_iter()
        .chain(coders)
        .map(|path| ProjectFile {
            bytes: fs::read(dir.join(&path)).unwrap(),
            path,
        })
        .collect()
}

fn open(files: &[ProjectFile]) -> Session {
    Session::open(files, NOW).unwrap()
}

/// The fixture project as Ana sees it.
fn ana() -> Session {
    let mut s = open(&folder());
    let who = Identity::Existing {
        coder: serde_json::from_value(json!("ana-0001")).unwrap(),
        copy: None,
    };
    s.set_identity(who, NOW, [0; 16]).unwrap();
    s
}

fn export(s: &Session, request: Value) -> Result<Exported, CoreError> {
    s.export(&serde_json::from_value::<ExportRequest>(request).unwrap())
}

fn expect_golden(name: &str, actual: &[u8]) {
    let path = fixtures().join("expected").join(name);
    if std::env::var_os("BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
    }
    let expected = fs::read(&path).unwrap_or_default();
    assert!(
        expected == actual,
        "{name} differs.\n--- expected\n{}\n--- actual\n{}",
        String::from_utf8_lossy(&expected),
        String::from_utf8_lossy(actual)
    );
}

#[test]
fn csv_and_codebook_exports_equal_their_golden_files() {
    let s = ana();
    let view = json!({"kind": "view", "view": {
        "filters": [
            {"kind": "field_is", "field": "condition", "values": ["treatment"]},
            {"kind": "text", "query": "n"}
        ],
        "group_by": [], "order": {"kind": "source"}, "page_size": 10
    }});
    for (golden, name, mime, request) in [
        (
            "codes.csv",
            "codes.csv",
            "text/csv",
            json!({"export": "codes"}),
        ),
        (
            "codebook.json",
            "codebook.json",
            "application/json",
            json!({"export": "codebook"}),
        ),
        (
            "agreement.csv",
            "agreement.csv",
            "text/csv",
            json!({"export": "agreement", "scope": {"kind": "all"}}),
        ),
        (
            "agreement-units.csv",
            "agreement.csv",
            "text/csv",
            json!({"export": "agreement", "coders": ["bo-0002", "ana-0001"],
                "scope": {"kind": "units", "ids": ["r1", "r5", "r5"]}}),
        ),
        (
            "summary.csv",
            "summary.csv",
            "text/csv",
            json!({"export": "summary", "scope": {"kind": "all"}, "source": "me",
                "by_field": "condition"}),
        ),
        (
            "summary-view.csv",
            "summary.csv",
            "text/csv",
            json!({"export": "summary", "scope": view, "source": "consensus"}),
        ),
    ] {
        let file = export(&s, request).unwrap();
        assert_eq!(file.name, name);
        assert!(file.mime.starts_with(mime), "{}", file.mime);
        expect_golden(golden, &file.bytes);
    }
}

#[test]
fn a_refused_question_is_a_refused_export() {
    let s = ana();
    for request in [
        json!({"export": "agreement", "scope": {"kind": "all"}, "coders": ["ana-0001"]}),
        json!({"export": "summary", "scope": {"kind": "all"}, "source": "anyone"}),
        json!({"export": "summary", "scope": {"kind": "all"}, "source": "me", "by_field": "x"}),
    ] {
        let e = export(&s, request.clone()).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidRequest, "{request}");
    }
}

fn workbook(created_ms: u64) -> Vec<u8> {
    let file = export(
        &ana(),
        json!({"export": "workbook", "created_ms": created_ms}),
    )
    .unwrap();
    assert_eq!(file.name, "annotations.xlsx");
    file.bytes
}

/// Every file of a zip archive, by name.
fn entries(bytes: &[u8]) -> Vec<(String, String)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).unwrap();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            (entry.name().unwrap().into_owned(), text)
        })
        .collect()
}

#[test]
fn the_workbook_holds_the_golden_cells_and_no_formula() {
    let bytes = workbook(NOW);
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(&bytes)).unwrap();
    let mut sheets = serde_json::Map::new();
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).unwrap();
        let rows: Vec<Vec<String>> = range
            .rows()
            .map(|row| {
                row.iter()
                    .map(|cell| match cell {
                        Data::String(s) => s.clone(),
                        Data::Empty => String::new(),
                        other => panic!("{name}: {other:?} is not text"),
                    })
                    .collect()
            })
            .collect();
        sheets.insert(name, json!(rows));
    }
    assert_eq!(sheets.keys().collect::<Vec<_>>(), ["codebook", "codes"]);
    let mut text = serde_json::to_string_pretty(&sheets).unwrap();
    text.push('\n');
    expect_golden("annotations.xlsx.json", text.as_bytes());

    let files = entries(&bytes);
    let worksheets = files
        .iter()
        .filter(|(n, _)| n.starts_with("xl/worksheets/"));
    for (name, xml) in worksheets.clone() {
        assert!(!xml.contains("<f>") && !xml.contains("<f "), "{name}");
    }
    assert_eq!(worksheets.count(), 2);
}

#[test]
fn the_codes_sheet_has_the_rows_of_the_csv() {
    let csv = export(&ana(), json!({"export": "codes"})).unwrap().bytes;
    let csv: Vec<Vec<String>> = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(csv.strip_prefix(b"\xEF\xBB\xBF").unwrap())
        .records()
        .map(|r| r.unwrap().iter().map(str::to_owned).collect())
        .collect();
    let golden = fs::read(fixtures().join("expected/annotations.xlsx.json")).unwrap();
    let golden: Value = serde_json::from_slice(&golden).unwrap();
    assert_eq!(golden["codes"], json!(csv));
}

#[test]
fn the_workbook_depends_on_the_request_and_not_on_the_clock() {
    assert_eq!(workbook(NOW), workbook(NOW));
    let core = |bytes: &[u8]| {
        let files = entries(bytes);
        let found = files.into_iter().find(|(n, _)| n == "docProps/core.xml");
        found.unwrap().1
    };
    // NOW is 2026-12-05T19:46:40Z.
    assert!(core(&workbook(NOW)).contains("2026-12-05T19:46:40Z"));
    assert!(core(&workbook(0)).contains("1970-01-01T00:00:00Z"));
    let e = export(
        &ana(),
        json!({"export": "workbook", "created_ms": u64::MAX}),
    )
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidRequest);
}

#[test]
fn a_codebook_survives_the_trip_into_another_project() {
    let file = export(&ana(), json!({"export": "codebook"})).unwrap().bytes;
    let text = String::from_utf8(file.clone()).unwrap();
    let import = json!({"command": "import_codebook", "file": text});

    let mut s = common::open();
    let who = Identity::New { name: "Zoe".into() };
    s.set_identity(who, NOW, entropy(1)).unwrap();
    let done = run(&mut s, NOW, import.clone());
    let nodes = codebook_file::parse(&file).unwrap().len();
    assert_eq!((done.created.len(), done.affected), (nodes, nodes));
    let again = export(&s, json!({"export": "codebook"})).unwrap().bytes;
    assert_eq!(String::from_utf8(again).unwrap(), text);

    // A second import adds them all again, after what is there.
    run(&mut s, NOW, import);
    let twice = export(&s, json!({"export": "codebook"})).unwrap().bytes;
    let one = codebook_file::parse(&file).unwrap();
    assert_eq!(
        codebook_file::parse(&twice).unwrap(),
        [one.clone(), one].concat()
    );
    // It is in Zoe's file, which others read.
    let other = Session::new(s.project().clone(), NOW);
    let seen = export(&other, json!({"export": "codebook"})).unwrap().bytes;
    assert_eq!(seen, twice);
}

#[test]
fn a_bad_codebook_file_changes_nothing() {
    let (mut s, _) = common::coder("Zoe", &Pool::default(), NOW);
    create(&mut s, NOW, "code", "Mine", None);
    let (revision, bytes) = (s.revision(), common::own_bytes(&s));
    let bad = |version: &str| {
        format!(
            r#"{{"format":"annotation-station/codebook","version":"{version}","nodes":[
            {{"kind":"code","name":"Fine","description":"","color":null}},
            {{"kind":"code","name":"","description":"","color":null}}]}}"#
        )
    };
    let now = FORMAT_VERSION.to_string();
    for (file, code, message) in [
        (bad(&now), ErrorCode::InvalidFile, "1–200 characters"),
        (
            bad("99.0"),
            ErrorCode::NewerVersion,
            "Annotation Station 99.0",
        ),
    ] {
        let command = common::command(json!({"command": "import_codebook", "file": file}));
        let e = s.execute(command, NOW, entropy(5)).unwrap_err();
        assert_eq!(e.code, code);
        assert!(e.message.contains(message), "{}", e.message);
    }
    assert_eq!((s.revision(), common::own_bytes(&s)), (revision, bytes));
}

/// Imports may not grow a coder's file past what can be read back (FORMATS §1.6).
#[test]
fn an_import_that_would_make_my_file_unreadable_is_refused() {
    let file = |n: usize, description: &str| {
        let node =
            format!(r#"{{"kind":"code","name":"A","description":"{description}","color":null}}"#);
        format!(
            r#"{{"format":"annotation-station/codebook","version":"{FORMAT_VERSION}","nodes":[{}]}}"#,
            vec![node; n].join(",")
        )
    };
    for (text, times) in [(file(6000, ""), 1), (file(500, &"x".repeat(10_000)), 4)] {
        let (mut s, _) = common::coder("Zoe", &Pool::default(), NOW);
        let import = json!({"command": "import_codebook", "file": text});
        for _ in 0..times {
            run(&mut s, NOW, import.clone());
        }
        let before = common::own_bytes(&s);
        let e = s
            .execute(common::command(import), NOW, entropy(9))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded, "{}", e.message);
        assert_eq!(common::own_bytes(&s), before);
    }
}

fn packed(s: &Session) -> Exported {
    export(s, common::bundle_at(NOW)).unwrap()
}

#[test]
fn a_bundle_is_the_project_folder_and_says_who_made_it_when() {
    let file = packed(&ana());
    assert_eq!(file.name, "caf-notes-pilot-ana-2026-12-28.zip");
    let read = bundle::unpack(&file.bytes).unwrap();
    assert_eq!(read.project.files(), folder());
    let origin = read.origin.unwrap();
    assert_eq!(origin.by, Some(CoderId::parse("ana-0001").unwrap()));
    assert_eq!((origin.exported, origin.app.as_str()), (NOW, VERSION));
    assert_eq!(packed(&ana()).bytes, file.bytes);

    // Before choosing who you are, too.
    let file = packed(&open(&folder()));
    assert_eq!(file.name, "caf-notes-pilot-2026-12-28.zip");
    let read = bundle::unpack(&file.bytes).unwrap();
    assert_eq!(read.project.files(), folder());
    assert_eq!(read.origin.unwrap().by, None);

    for (time, day) in [
        (0, "2026-12-28"),
        (NOW, "28.12.2026"),
        (NOW, "../../../../"),
    ] {
        let request = json!({"export": "bundle", "exported_ms": time, "date": day});
        let e = export(&ana(), request).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidRequest, "{time} {day}");
    }
}

#[test]
fn what_a_bundle_says_about_itself_is_checked() {
    let origin = Origin {
        project: ana().project().info.project.clone(),
        by: None,
        exported: NOW,
        app: VERSION.into(),
    };
    let with = |note: &[u8]| {
        let files = folder();
        let mut all: Vec<(&str, &[u8])> = files
            .iter()
            .map(|f| (f.path.as_str(), &f.bytes[..]))
            .collect();
        all.push(("export.json", note));
        bundle::unpack(&zip(&all))
    };
    let read = with(&export_note::write(&origin)).unwrap();
    assert_eq!(read.origin.as_ref(), Some(&origin));

    let other = Origin {
        project: ProjectId::parse("p_zzzzzzzzzz").unwrap(),
        ..origin
    };
    for (note, why) in [
        (export_note::write(&other), "another project"),
        (b"{}".to_vec(), "not an Annotation Station file"),
    ] {
        let e = with(&note).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidFile);
        assert_eq!(e.detail["file"], "export.json");
        assert!(e.message.contains(why), "{}", e.message);
    }
}

#[test]
fn a_bundle_has_unsaved_work() {
    let mut s = ana();
    run(
        &mut s,
        NOW,
        json!({"command": "add_comment", "on": {"kind": "unit", "unit": "r6"}, "text": "unsaved"}),
    );
    let files = bundle::unpack(&packed(&s).bytes).unwrap().project.files();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "project.json",
            DATA,
            "coders/ana-0001.json",
            "coders/bo-0002.json"
        ]
    );
    assert_eq!(files[2].bytes, common::own_bytes(&s));
    assert_eq!(files[3].bytes, folder()[3].bytes);
    // The same state, seen from the unpacked folder.
    let seen = |s: &Session| export(s, json!({"export": "codes"})).unwrap().bytes;
    assert_eq!(seen(&open(&files)), seen(&s));
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, bytes) in files {
        zip.start_file(*path, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn only_the_paths_of_a_project_are_accepted() {
    let files = folder();
    let base: Vec<(&str, &[u8])> = files
        .iter()
        .map(|f| (f.path.as_str(), f.bytes.as_slice()))
        .collect();
    let read = bundle::unpack(&zip(&base)).unwrap();
    assert_eq!((read.project.files(), read.origin), (files.clone(), None));
    let ana = files[2].bytes.as_slice();
    for path in [
        "../project.json",
        "coders/../../ana-0001.json",
        "coders/../project.json",
        "/project.json",
        "./project.json",
        "C:\\project.json",
        "data\\d_0000000001.json",
        "data/units.json",
        "data/d_0000000001.txt",
        "data/more/d_0000000002.json",
        "project.json/",
        "Project.json",
        "notes.txt",
        "coders/readme.txt",
        "coders/ana.json",
        "coders/sub/ana-0001.json",
        "coders/ana-0001.json\0.txt",
        "coders/ana-0001 (1).json",
        "study/project.json",
    ] {
        let mut with = base.clone();
        with.push((path, ana));
        let e = bundle::unpack(&zip(&with)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidFile, "{path}: {}", e.message);
    }
    for directory in ["notes/", "data/old/", "../"] {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_directory(directory, SimpleFileOptions::default())
            .unwrap();
        for (path, bytes) in &base {
            zip.start_file(*path, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        let e = bundle::unpack(&zip.finish().unwrap().into_inner()).unwrap_err();
        assert!(e.message.contains("not a file"), "{}", e.message);
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in &base[..2] {
        zip.start_file(*path, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.add_symlink(
        "coders/ana-0001.json",
        "/etc/passwd",
        SimpleFileOptions::default(),
    )
    .unwrap();
    let e = bundle::unpack(&zip.finish().unwrap().into_inner()).unwrap_err();
    assert!(e.message.contains("not a file"), "{}", e.message);
}

/// It can have other paths, which is not what is wrong with it.
#[test]
fn a_bundle_of_a_newer_version_is_refused_for_that() {
    let project = String::from_utf8(folder()[0].bytes.clone()).unwrap();
    let ours = format!("\"version\": \"{FORMAT_VERSION}\"");
    assert!(project.contains(&ours));
    let refused = |version: &str, around: &str, path: &str| {
        let project = project.replace(&ours, &format!("\"version\": {version}"));
        let entries = [
            (format!("{around}{path}"), "{}"),
            (format!("{around}project.json"), project.as_str()),
        ];
        let entries = entries.each_ref().map(|(p, b)| (p.as_str(), b.as_bytes()));
        bundle::unpack(&zip(&entries)).unwrap_err()
    };
    for around in ["", "study/"] {
        let e = refused("\"99.0\"", around, "media/1.png");
        assert_eq!(e.code, ErrorCode::NewerVersion, "{}", e.message);
        let message = "project.json: saved by Annotation Station 99.0";
        assert!(e.message.starts_with(message), "{}", e.message);
        // Otherwise the path is what is wrong.
        for version in [format!("\"{FORMAT_VERSION}\""), "true".to_owned()] {
            let e = refused(&version, around, "data/units.json");
            assert!(e.message.contains("not part of a project"), "{}", e.message);
        }
    }
}

/// For a project that this version cannot open.
#[test]
fn files_are_packed_as_they_are_whatever_they_hold() {
    let mut files = folder();
    let read = bundle::unpack(&bundle::pack_as_is(&files).unwrap()).unwrap();
    assert_eq!(read.project.files(), files);
    files.push(ProjectFile {
        path: "coders/ana-0001 (2).json".into(),
        bytes: b"another copy".to_vec(),
    });
    let zip = bundle::pack_as_is(&files).unwrap();
    assert_eq!(
        bundle::unpack(&zip).unwrap_err().code,
        ErrorCode::InvalidFile
    );
    let mut zip = ZipArchive::new(Cursor::new(zip)).unwrap();
    assert_eq!(zip.len(), files.len());
    for f in &files {
        let mut held = Vec::new();
        zip.by_name(&f.path)
            .unwrap()
            .read_to_end(&mut held)
            .unwrap();
        assert_eq!(held, f.bytes, "{}", f.path);
    }
}

#[test]
fn a_project_folder_zipped_by_hand_is_a_bundle() {
    let files = folder();
    for around in ["", "study/", "Café notes/"] {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        for directory in ["", "data/", "coders/"] {
            let path = format!("{around}{directory}");
            if !path.is_empty() {
                zip.add_directory(path, options).unwrap();
            }
        }
        for litter in [
            "__MACOSX/study/._project.json",
            "__MACOSX/project.json",
            &format!("{around}.DS_Store"),
            &format!("{around}coders/desktop.ini"),
        ] {
            zip.start_file(litter, options).unwrap();
            zip.write_all(b"not ours").unwrap();
        }
        for f in &files {
            zip.start_file(format!("{around}{}", f.path), options)
                .unwrap();
            zip.write_all(&f.bytes).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        assert_eq!(
            bundle::unpack(&bytes).unwrap().project.files(),
            files,
            "in {around:?}"
        );
    }

    // One folder, and nothing beside it.
    let all = |around: &str| -> Vec<(String, &[u8])> {
        files
            .iter()
            .map(|f| (format!("{around}{}", f.path), f.bytes.as_slice()))
            .collect()
    };
    let units = files[1].bytes.as_slice();
    let refused = [
        all("a/b/"),
        all("../study/"),
        [all("study/"), all("other/")].concat(),
        [all("study/"), vec![(DATA.to_owned(), units)]].concat(),
        [all("study/"), vec![("notes.txt".to_owned(), units)]].concat(),
    ];
    for entries in refused {
        let entries: Vec<(&str, &[u8])> = entries.iter().map(|(p, b)| (p.as_str(), *b)).collect();
        let e = bundle::unpack(&zip(&entries)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidFile, "{}", e.message);
    }
}

/// The archive with every `from` in it replaced, where the names of its entries are. Both have the
/// same length: names that nobody can write have to be put there afterwards.
fn renamed(mut zip: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let places: Vec<usize> = (0..zip.len() - from.len())
        .filter(|at| zip[*at..].starts_with(from))
        .collect();
    assert!(places.len() >= 2, "a name is there twice for each file");
    for at in places {
        zip[at..at + to.len()].copy_from_slice(to);
    }
    zip
}

/// What is around the files must be the name of a folder, or `./` for where one is.
#[test]
fn the_folder_around_the_files_leads_nowhere_else() {
    let files = folder();
    let within = |around: &str| {
        let paths = files.iter().map(|f| format!("{around}{}", f.path));
        let paths: Vec<String> = paths.collect();
        let bytes = files.iter().map(|f| f.bytes.as_slice());
        zip(&(paths.iter().map(String::as_str).zip(bytes)).collect::<Vec<_>>())
    };
    for around in ["./", "a..b/", ".../", "C:/"] {
        let read = bundle::unpack(&within(around)).unwrap();
        assert_eq!(read.project.files(), files, "{around:?}");
    }
    for around in ["../", "/", "a\\b/", "..\\/", "a\u{1}/", "a\0/", "a\n/"] {
        let e = bundle::unpack(&within(around)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidFile, "{around:?}");
        assert!(e.message.contains("not part of a project"), "{e:?}");
    }
}

/// Some systems write names in other encodings than UTF-8. Two folders are two all the same.
#[test]
fn folders_whose_names_cannot_be_read_are_not_taken_for_one() {
    let files = folder();
    let within = |folders: [&str; 2]| {
        let paths = files.iter().enumerate();
        let paths = paths.map(|(i, f)| format!("{}/{}", folders[i.min(1)], f.path));
        let paths: Vec<String> = paths.collect();
        let bytes = files.iter().map(|f| f.bytes.as_slice());
        zip(&(paths.iter().map(String::as_str).zip(bytes)).collect::<Vec<_>>())
    };
    let one = renamed(within(["Cafe", "Cafe"]), b"Cafe/", b"Caf\x82/");
    assert_eq!(bundle::unpack(&one).unwrap().project.files(), files);
    let two = renamed(within(["Cafe", "Cafo"]), b"Cafe/", b"Caf\x82/");
    let two = renamed(two, b"Cafo/", b"Caf\x83/");
    let e = bundle::unpack(&two).unwrap_err();
    assert!(e.message.contains("not part of a project"), "{e:?}");
}

#[test]
fn links_encrypted_files_and_repeated_names_are_refused() {
    let files = folder();
    let refused = |bytes: Vec<u8>| {
        let e = bundle::unpack(&bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidFile, "{e:?}");
        e.message
    };
    let all: Vec<(&str, &[u8])> = (files.iter())
        .map(|f| (f.path.as_str(), f.bytes.as_slice()))
        .collect();

    // A link that is called what a folder is.
    let options = SimpleFileOptions::default();
    let mut linked = ZipWriter::new(Cursor::new(Vec::new()));
    linked.add_symlink("dataX", "/etc", options).unwrap();
    for (path, bytes) in &all {
        linked.start_file(*path, options).unwrap();
        linked.write_all(bytes).unwrap();
    }
    let linked = linked.finish().unwrap().into_inner();
    let message = refused(renamed(linked, b"dataX", b"data/"));
    assert!(message.contains("not a file"), "{message}");

    // The bit that says that a file is encrypted, in both headers of the first.
    let mut encrypted = zip(&all);
    let central = encrypted.windows(4).position(|w| w == b"PK\x01\x02");
    encrypted[6] |= 1;
    encrypted[central.unwrap() + 8] |= 1;
    let message = refused(encrypted);
    assert!(message.contains("assword"), "{message}");

    let mut twice = all.clone();
    twice.push(("coders/ana-0002.json", all[2].1));
    refused(renamed(zip(&twice), b"ana-0002", b"ana-0001"));
    let mut files = files.clone();
    files.push(files[2].clone());
    let e = bundle::pack_as_is(&files).unwrap_err();
    assert!(e.message.contains("uplicate"), "{e:?}");
}

#[test]
fn every_file_of_a_bundle_must_be_valid() {
    let files = folder();
    let with = |path: &str, bytes: &[u8]| {
        let all: Vec<(&str, &[u8])> = files
            .iter()
            .map(|f| {
                let replaced = f.path == path;
                (
                    f.path.as_str(),
                    if replaced { bytes } else { f.bytes.as_slice() },
                )
            })
            .collect();
        bundle::unpack(&zip(&all)).unwrap_err()
    };
    let text = |i: usize| String::from_utf8(files[i].bytes.clone()).unwrap();
    for (path, bytes, code, message) in [
        (
            "project.json",
            "{}".into(),
            ErrorCode::InvalidFile,
            "not an",
        ),
        (
            DATA,
            text(1).replace("p_0000000001", "p_0000000002"),
            ErrorCode::WrongProject,
            "belongs to the project p_0000000002",
        ),
        (
            DATA,
            text(1).replace("d_0000000001", "d_0000000002"),
            ErrorCode::InvalidFile,
            "holds the batch d_0000000002",
        ),
        (
            "coders/ana-0001.json",
            "{".into(),
            ErrorCode::InvalidFile,
            "coders/ana-0001.json: not valid JSON",
        ),
        // Bo's work under Ana's name.
        (
            "coders/ana-0001.json",
            text(3),
            ErrorCode::InvalidFile,
            "holds the work of bo-0002",
        ),
        (
            "coders/bo-0002.json",
            text(3).replace("\"version\": \"1.0\"", "\"version\": \"99.0\""),
            ErrorCode::NewerVersion,
            "newer than this one",
        ),
    ] {
        let e = with(path, bytes.as_bytes());
        assert_eq!(e.code, code, "{path}: {}", e.message);
        assert!(e.message.contains(message), "{path}: {}", e.message);
    }
    for (missing, message) in [("project.json", "no project.json"), (DATA, "no data file")] {
        let rest: Vec<(&str, &[u8])> = files
            .iter()
            .filter(|f| f.path != missing)
            .map(|f| (f.path.as_str(), f.bytes.as_slice()))
            .collect();
        let e = bundle::unpack(&zip(&rest)).unwrap_err();
        assert!(e.message.contains(message), "{}", e.message);
    }
}

#[test]
fn an_oversize_coder_file_is_refused() {
    let files = folder();
    let mut all: Vec<(&str, &[u8])> = files
        .iter()
        .map(|f| (f.path.as_str(), f.bytes.as_slice()))
        .collect();
    let big = vec![b' '; 20 * 1024 * 1024 + 1];
    all.push(("coders/cy-0003.json", &big));
    let bytes = zip(&all);
    assert!(bytes.len() < 200_000, "a small archive");
    let e = bundle::unpack(&bytes).unwrap_err();
    assert_eq!(e.code, ErrorCode::LimitExceeded);
    assert_eq!(e.detail["file"], "coders/cy-0003.json");
}

#[test]
fn damaged_bundles_are_errors() {
    let good = packed(&ana()).bytes;
    for cut in (0..good.len()).step_by(37) {
        assert!(bundle::unpack(&good[..cut]).is_err());
    }
    // Whatever one changed byte does, it never yields anything different.
    let whole = bundle::unpack(&good).unwrap();
    for at in 0..good.len() {
        let mut bytes = good.clone();
        bytes[at] ^= 0x55;
        if let Ok(read) = bundle::unpack(&bytes) {
            assert_eq!(read, whole, "byte {at}");
        }
    }
}

#[test]
fn the_scope_column_says_which_units_count() {
    let scope = |filters: serde_json::Value| {
        let view = json!({"filters": filters, "group_by": ["condition"],
            "order": {"kind": "source"}, "page_size": 10});
        let request = json!({"export": "summary", "source": "me",
            "scope": {"kind": "view", "view": view}});
        let request = serde_json::from_value(request).unwrap();
        let file = ana().export(&request).unwrap();
        let mut rows = csv::Reader::from_reader(&file.bytes[..]);
        let headers = rows.headers().unwrap().clone();
        let at = headers.iter().position(|h| h == "scope").unwrap();
        rows.records().next().unwrap().unwrap()[at].to_owned()
    };
    assert_eq!(scope(json!([])), "all units");
    let code = ana()
        .effective()
        .displayed()
        .into_iter()
        .find(|n| n.as_code().is_some())
        .unwrap();
    let name = ana().effective().node(&code).unwrap().name.clone();
    let me = ana()
        .effective()
        .coders
        .values()
        .next()
        .unwrap()
        .name
        .clone();
    assert_eq!(
        scope(json!([
            {"kind": "field_is", "field": "condition", "values": ["treatment", "control"]},
            {"kind": "text", "query": "n"},
            {"kind": "coded", "by": "me", "coded": true},
            {"kind": "coded", "by": "anyone", "coded": false},
            {"kind": "coded", "by": "consensus", "coded": false},
            {"kind": "nothing_applies", "by": "me"},
            {"kind": "nothing_applies", "by": "consensus"},
            {"kind": "has_code", "code": code, "by": "me", "has": false},
            {"kind": "has_code", "code": "c_0000000000", "by": "consensus", "has": true},
            {"kind": "flagged", "by": "zed-0009"},
            {"kind": "disagreement"}
        ])),
        [
            r#"units where: condition is "treatment" or "control""#,
            r#"contains "n""#,
            &format!("coded by {me}"),
            "not coded by anyone",
            "no consensus",
            &format!("nothing applies, says {me}"),
            "nothing applies by consensus",
            &format!(r#"does not have "{name}" from {me}"#),
            r#"has "c_0000000000" in the consensus"#,
            "flagged by zed-0009",
            "coders disagree",
        ]
        .join("; ")
    );
}
