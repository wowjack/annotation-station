//! Every case under `tests/fixtures/import/` imports to its golden files (docs/ROADMAP.md,
//! M1 exit check). A case directory holds:
//!
//! - `case.json`: `{"importer": …, "source": "<file name>", "options": {…}}`;
//! - the source file, or for `.xlsx` a readable description `<name>.json` from which the
//!   workbook is built (see [`build_xlsx`]);
//! - `expected/`: `options.json` (the options form for the chosen options), and either
//!   `error.json`, or `project.json`, `units.json` and `report.json`.
//!
//! Run with `BLESS=1` to rewrite the expected files; review the diff before committing.

// Test code: a panic is how a check fails. (clippy.toml covers `#[test]` functions but
// not the helpers of an integration test.)
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fs;
use std::path::{Path, PathBuf};

use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::import::{ImportJob, MAX_SOURCE_BYTES};
use annotation_station_core::model::MAX_UNITS;
use annotation_station_core::options::Options;
use annotation_station_core::session::Session;
use annotation_station_core::view::{Grouping, ViewDef};
use rust_xlsxwriter::{DocProperties, ExcelDateTime, Format, Formula, Workbook};
use serde::Deserialize;
use serde_json::{Value, json};

const MODIFIED: u64 = 1_796_300_000_000;
const NOW: u64 = 1_796_400_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    importer: String,
    source: String,
    #[serde(default)]
    options: Options,
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import")
}

/// The source file's bytes: as stored, or built from `<name>.json` for `.xlsx`.
fn source_bytes(dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(name);
    if name.ends_with(".xlsx") {
        let description = fs::read(dir.join(format!("{name}.json"))).unwrap();
        build_xlsx(&serde_json::from_slice(&description).unwrap())
    } else {
        fs::read(path).unwrap()
    }
}

/// Builds a workbook from `{"sheets": [{"name": …, "rows": [[cell, …], …]}]}`. A cell is
/// a string, a number, a boolean, `null` (no cell), or one of `{"date": "2026-03-01"}`,
/// `{"datetime": "2026-03-01T14:30:00"}`, `{"time": "14:30:00"}`,
/// `{"formula": "=1+2", "result": "3"}`.
fn build_xlsx(description: &Value) -> Vec<u8> {
    let mut workbook = Workbook::new();
    // A fixed creation time keeps the bytes, and so the recorded size, the same every run.
    let created = ExcelDateTime::from_ymd(2026, 1, 1).unwrap();
    workbook.set_properties(&DocProperties::new().set_creation_datetime(&created));
    for sheet in description["sheets"].as_array().unwrap() {
        let ws = workbook.add_worksheet();
        ws.set_name(sheet["name"].as_str().unwrap()).unwrap();
        for (r, row) in sheet["rows"].as_array().unwrap().iter().enumerate() {
            for (c, cell) in row.as_array().unwrap().iter().enumerate() {
                let (r, c) = (r as u32, c as u16);
                match cell {
                    Value::Null => {}
                    Value::String(s) => drop(ws.write_string(r, c, s).unwrap()),
                    Value::Number(n) => drop(ws.write_number(r, c, n.as_f64().unwrap()).unwrap()),
                    Value::Bool(b) => drop(ws.write_boolean(r, c, *b).unwrap()),
                    Value::Object(o) => {
                        let dated = [
                            ("date", "yyyy-mm-dd"),
                            ("datetime", "yyyy-mm-dd hh:mm:ss"),
                            ("time", "hh:mm:ss"),
                        ]
                        .into_iter()
                        .find_map(|(key, fmt)| o.get(key).map(|v| (v.as_str().unwrap(), fmt)));
                        if let Some((text, fmt)) = dated {
                            let dt = ExcelDateTime::parse_from_str(text).unwrap();
                            ws.write_datetime_with_format(
                                r,
                                c,
                                &dt,
                                &Format::new().set_num_format(fmt),
                            )
                            .unwrap();
                        } else {
                            let formula = Formula::new(o["formula"].as_str().unwrap())
                                .set_result(o["result"].as_str().unwrap());
                            ws.write_formula(r, c, formula).unwrap();
                        }
                    }
                    Value::Array(_) => panic!("a cell cannot be an array"),
                }
            }
        }
    }
    workbook.save_to_buffer().unwrap()
}

fn error_json(e: &CoreError) -> Value {
    json!({"code": e.code, "message": e.message})
}

fn pretty(value: &Value) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).unwrap();
    text.push('\n');
    text.into_bytes()
}

/// What a case produces, by expected file name.
fn run_case(dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let case: Case = serde_json::from_slice(&fs::read(dir.join("case.json")).unwrap()).unwrap();
    let mut job = ImportJob::new();
    job.add_file(&case.source, source_bytes(dir, &case.source), MODIFIED)
        .unwrap();

    let options = match job.options(&case.importer, &case.options) {
        Ok(specs) => serde_json::to_value(specs).unwrap(),
        Err(e) => json!({"error": error_json(&e)}),
    };
    let mut out = vec![("options.json", pretty(&options))];
    // As the wizard does it: the project starts with the default view.
    let views: Vec<ViewDef> = job
        .preview(&case.importer, &case.options)
        .map(|p| vec![p.default_view])
        .unwrap_or_default();
    match job.create_project(
        &case.importer,
        &case.options,
        "Fixture",
        &views,
        NOW,
        [0; 16],
    ) {
        Err(e) => out.push(("error.json", pretty(&error_json(&e)))),
        Ok(files) => {
            let preview = job.preview(&case.importer, &case.options).unwrap();
            let report = json!({"total": preview.total, "skipped": preview.skipped, "warnings": preview.warnings});
            out.push(("report.json", pretty(&report)));
            for file in files {
                let name = file.path.rsplit('/').next().unwrap();
                out.push((
                    if name == "units.json" {
                        "units.json"
                    } else {
                        "project.json"
                    },
                    file.bytes,
                ));
            }
        }
    }
    out
}

#[test]
fn fixtures_import_to_their_golden_files() {
    let bless = std::env::var_os("BLESS").is_some();
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(dirs.len() >= 15, "fixtures are missing");
    let mut failures = Vec::new();
    for dir in &dirs {
        let expected_dir = dir.join("expected");
        let produced = run_case(dir);
        if bless {
            let _ = fs::remove_dir_all(&expected_dir);
            fs::create_dir_all(&expected_dir).unwrap();
            for (name, bytes) in &produced {
                fs::write(expected_dir.join(name), bytes).unwrap();
            }
            continue;
        }
        let mut expected: Vec<String> = fs::read_dir(&expected_dir)
            .map(|rd| {
                rd.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        expected.sort();
        let mut names: Vec<String> = produced.iter().map(|(n, _)| (*n).to_owned()).collect();
        names.sort();
        if expected != names {
            failures.push(format!(
                "{}: expected files {expected:?}, produced {names:?}",
                dir.display()
            ));
            continue;
        }
        for (name, bytes) in &produced {
            let golden = fs::read(expected_dir.join(name)).unwrap();
            if &golden != bytes {
                failures.push(format!(
                    "{}/expected/{name} differs:\n--- expected\n{}\n--- produced\n{}",
                    dir.display(),
                    String::from_utf8_lossy(&golden),
                    String::from_utf8_lossy(bytes)
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases failed (BLESS=1 rewrites):\n\n{}",
        failures.len(),
        dirs.len(),
        failures.join("\n\n")
    );
}

#[test]
fn oversized_source_files_are_refused_unread() {
    let mut job = ImportJob::new();
    let err = job
        .add_file("big.csv", vec![b'x'; MAX_SOURCE_BYTES + 1], MODIFIED)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::LimitExceeded);
    assert!(err.message.contains("at most 50 MB"), "{}", err.message);
    assert!(
        job.add_file("ok.csv", vec![b'x'; MAX_SOURCE_BYTES], MODIFIED)
            .is_ok()
    );
}

#[test]
fn the_unit_limit_is_enforced() {
    let csv = |rows: usize| {
        let mut s = String::from("text\n");
        for i in 0..rows {
            s.push_str(&format!("answer {i}\n"));
        }
        s.into_bytes()
    };
    let mut at_limit = ImportJob::new();
    at_limit
        .add_file("ok.csv", csv(MAX_UNITS), MODIFIED)
        .unwrap();
    assert_eq!(
        at_limit
            .preview("long-table", &Options::new())
            .unwrap()
            .total,
        MAX_UNITS
    );

    let mut over = ImportJob::new();
    over.add_file("big.csv", csv(MAX_UNITS + 1), MODIFIED)
        .unwrap();
    let err = over.preview("long-table", &Options::new()).unwrap_err();
    assert_eq!(err.code, ErrorCode::LimitExceeded);
    assert!(
        err.message.contains("more than 20000 units"),
        "{}",
        err.message
    );
}

#[test]
fn version_1_importers_read_exactly_one_file() {
    let mut job = ImportJob::new();
    job.add_file("a.csv", b"x\n1\n".to_vec(), MODIFIED).unwrap();
    job.add_file("b.csv", b"x\n2\n".to_vec(), MODIFIED).unwrap();
    for importer in ["long-table", "wide-table"] {
        let err = job.options(importer, &Options::new()).unwrap_err();
        assert!(
            err.message.contains("exactly one file; 2 were chosen"),
            "{}",
            err.message
        );
    }
}

#[test]
fn project_names_and_times_are_checked() {
    let mut job = ImportJob::new();
    job.add_file("a.csv", b"x\n1\n".to_vec(), MODIFIED).unwrap();
    let create = |name: &str, now| {
        job.create_project("long-table", &Options::new(), name, &[], now, [0; 16])
    };
    assert!(create("  ", NOW).is_err());
    assert!(create(&"x".repeat(201), NOW).is_err());
    assert!(create("a\tb", NOW).is_err());
    assert!(create("ok", 0).is_err());
    let files = create("  Study 1 ", NOW).unwrap();
    assert!(String::from_utf8_lossy(&files[0].bytes).contains("\"name\": \"Study 1\""));
    assert!(job.options("no-such-importer", &Options::new()).is_err());
}

#[test]
fn a_project_is_created_with_the_views_it_is_given() {
    let mut job = ImportJob::new();
    job.add_file("a.csv", b"who,text\nP1,hi\nP2,ho\n".to_vec(), MODIFIED)
        .unwrap();
    let none = Options::new();
    let first = job.preview("long-table", &none).unwrap().default_view;
    let second = ViewDef {
        name: "By person".into(),
        group_by: Some(Grouping::One("who".into())),
        ..first.clone()
    };
    let create =
        |views: &[ViewDef]| job.create_project("long-table", &none, "Study", views, NOW, [7; 16]);

    let files = create(&[second.clone(), first.clone()]).unwrap();
    let session = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
    let views = &session.project().views;
    assert_eq!(
        views.iter().map(|v| &v.view).collect::<Vec<_>>(),
        [&second, &first]
    );
    assert_ne!(views[0].id, views[1].id);

    let bad = ViewDef {
        group_by: Some(Grouping::One("nobody".into())),
        ..second
    };
    let err = create(&[first, bad]).unwrap_err();
    assert!(
        err.message.starts_with("the view \"By person\": ") && err.message.contains("nobody"),
        "{}",
        err.message
    );
}
