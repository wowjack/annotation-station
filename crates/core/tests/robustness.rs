//! The import and bundle entry points never panic, whatever the bytes and options
//! (SECURITY.md §6.4; `crates/core/ARCHITECTURE.md` §2.3).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use annotation_station_core::export::bundle;
use annotation_station_core::format::{ProjectFile, batch, codebook_file, project};
use annotation_station_core::import::{Adding, ImportJob};
use annotation_station_core::options::{OptionValue, Options};
use annotation_station_core::session::Session;
use proptest::prelude::*;
use rust_xlsxwriter::{DocProperties, ExcelDateTime, Workbook};

const IMPORTERS: [&str; 3] = ["long-table", "wide-table", "sheet-per-group"];

/// Every way the job can be asked about one file.
fn exercise(name: &str, bytes: Vec<u8>, options: &Options) {
    let mut job = ImportJob::new();
    job.add_file(name, bytes, 1).unwrap();
    let (session, _) = common::coder("Ana", &common::Pool::default(), 1);
    for importer in IMPORTERS {
        let form = job.options(importer, options);
        let like = job.options_like(importer, options);
        assert_eq!(form.is_ok(), like.is_ok());
        if let Ok(preview) = job.preview(importer, options) {
            let setup = preview.default_setup;
            job.create_project(importer, options, "p", &setup, 1, [7; 16])
                .unwrap();
            add(&job, &session, importer, options, preview.total);
        }
    }
}

/// Adds the units of a file to a project, which then has all of them.
fn add(job: &ImportJob, s: &Session, importer: &str, options: &Options, total: usize) {
    let all = Adding {
        update: true,
        repeat: true,
    };
    let before = job.compare(s, importer, options).unwrap();
    let of = [before.new, before.same, before.changed, before.repeated];
    assert_eq!(of.iter().sum::<usize>(), total);
    let files = job.add_to(s, importer, options, all, 2, [7; 16]).unwrap();
    let with = Session::open(&files, 2).unwrap();
    let after = job.compare(&with, importer, options).unwrap();
    assert_eq!(after.same, total);
}

fn option_value() -> impl Strategy<Value = OptionValue> {
    let word = prop_oneof![
        Just("a".to_owned()),
        Just("b".to_owned()),
        Just("column_1".to_owned()),
        Just("Sheet1".to_owned()),
        ".{0,3}",
    ];
    prop_oneof![
        word.clone().prop_map(OptionValue::Text),
        prop::collection::vec(word, 0..3).prop_map(OptionValue::List),
        (-2i64..12).prop_map(OptionValue::Integer),
        any::<bool>().prop_map(OptionValue::Flag),
    ]
}

fn options() -> impl Strategy<Value = Options> {
    let key = prop_oneof![
        Just("sheet"),
        Just("sheets"),
        Just("sheet_field"),
        Just("header_row"),
        Just("label_row"),
        Just("first_data_row"),
        Just("id_columns"),
        Just("question_columns"),
        Just("skip_empty"),
    ];
    prop::collection::btree_map(key.prop_map(str::to_owned), option_value(), 0..5)
}

fn workbook() -> Vec<u8> {
    let mut workbook = Workbook::new();
    let created = ExcelDateTime::from_ymd(2026, 1, 1).unwrap();
    workbook.set_properties(&DocProperties::new().set_creation_datetime(&created));
    for name in ["Sheet1", "Sheet2"] {
        let ws = workbook.add_worksheet();
        ws.set_name(name).unwrap();
        ws.write_string(0, 0, "a").unwrap();
        ws.write_string(0, 1, "b").unwrap();
        ws.write_number(1, 0, 1.5).unwrap();
        ws.write_string(1, 1, "text").unwrap();
    }
    workbook.save_to_buffer().unwrap()
}

proptest! {
    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        for name in ["x.csv", "x.tsv", "x.xlsx"] {
            exercise(name, bytes.clone(), &Options::new());
        }
    }

    #[test]
    fn near_csv_text_with_any_options_never_panics(
        text in "[ab, \"\t\r\n]{0,60}",
        options in options(),
    ) {
        exercise("x.csv", text.into_bytes(), &options);
    }

    #[test]
    fn mutated_workbooks_never_panic(
        mutations in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..4),
        options in options(),
    ) {
        let mut bytes = workbook();
        for (at, byte) in mutations {
            let i = at.index(bytes.len());
            bytes[i] = byte;
        }
        exercise("x.xlsx", bytes, &options);
    }

    /// A workbook is a zip archive of other files: never a bundle.
    #[test]
    fn mutated_and_arbitrary_archives_are_refused_without_panicking(
        mutations in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..4),
        bytes in prop::collection::vec(any::<u8>(), 0..400),
    ) {
        let mut archive = workbook();
        for (at, byte) in mutations {
            let i = at.index(archive.len());
            archive[i] = byte;
        }
        prop_assert!(bundle::unpack(&archive).is_err());
        prop_assert!(bundle::unpack(&bytes).is_err());
    }

    #[test]
    fn truncated_workbooks_never_panic(end in any::<prop::sample::Index>()) {
        let mut bytes = workbook();
        bytes.truncate(end.index(bytes.len()));
        exercise("x.xlsx", bytes, &Options::new());
    }
}

#[test]
fn the_unmutated_workbook_imports() {
    let mut job = ImportJob::new();
    job.add_file("x.xlsx", workbook(), 1).unwrap();
    assert_eq!(
        job.preview("sheet-per-group", &Options::new())
            .unwrap()
            .total,
        2
    );
}

/// The files of the export fixture: one of each kind a project can hold, an exported codebook,
/// and a `project.json` with a setup.
const FILES: [(&str, &[u8]); 5] = [
    (
        "project.json",
        include_bytes!("fixtures/export/project/project.json"),
    ),
    (
        "data",
        include_bytes!("fixtures/export/project/data/d_0000000001.json"),
    ),
    (
        "ana-0001.json",
        include_bytes!("fixtures/export/project/coders/ana-0001.json"),
    ),
    (
        "codebook.json",
        include_bytes!("fixtures/export/expected/codebook.json"),
    ),
    (
        "project.json with a setup",
        include_bytes!("fixtures/import/long-csv-basic/expected/project.json"),
    ),
];

/// Gives the bytes to every parser of a JSON file, whatever kind of file they are.
/// Returns how many accepted them.
fn read_as_everything(bytes: &[u8]) -> usize {
    // As a coder file, it is one of a whole project.
    let files = [
        ("project.json", FILES[0].1),
        ("data/d_0000000001.json", FILES[1].1),
        ("coders/ana-0001.json", bytes),
    ]
    .map(|(path, bytes)| ProjectFile {
        path: path.into(),
        bytes: bytes.into(),
    });
    let session = Session::open(&files, 1);
    if let Ok(s) = &session {
        s.project().files();
    }
    [
        project::parse(bytes).is_ok(),
        batch::parse(bytes).is_ok(),
        codebook_file::parse(bytes).is_ok(),
        session.is_ok(),
    ]
    .into_iter()
    .filter(|accepted| *accepted)
    .count()
}

#[test]
fn each_fixture_file_is_accepted_by_its_own_parser_only() {
    for (name, bytes) in FILES {
        assert_eq!(read_as_everything(bytes), 1, "{name}");
    }
}

proptest! {
    #[test]
    fn arbitrary_bytes_are_no_project_file(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        prop_assert_eq!(read_as_everything(&bytes), 0);
    }

    #[test]
    fn mutated_project_files_never_panic(
        file in 0..FILES.len(),
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
        cut in any::<prop::sample::Index>(),
    ) {
        let mut bytes = FILES[file].1.to_vec();
        for (at, value) in changes {
            let at = at.index(bytes.len());
            bytes[at] = value;
        }
        read_as_everything(&bytes);
        bytes.truncate(cut.index(bytes.len()));
        read_as_everything(&bytes);
    }
}

/// Nesting that would overflow the stack if it were followed, plainly and as published in
/// RUSTSEC-2026-0650, in the members that are read before anything else is known.
#[test]
fn deeply_nested_json_is_refused() {
    let plain = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    let mut disguised = "1".to_owned();
    for _ in 0..400 {
        let text = format!("{}{disguised}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        disguised = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    for nested in [plain, disguised] {
        for member in ["format", "version", "name"] {
            let file = format!(r#"{{"{member}":{nested}}}"#);
            assert_eq!(read_as_everything(file.as_bytes()), 0, "{member}");
        }
    }
}
