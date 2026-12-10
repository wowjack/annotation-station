//! The import and bundle entry points never panic, whatever the bytes and options
//! (SECURITY.md §6.4; `crates/core/ARCHITECTURE.md` §2.3).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use annotation_station_core::export::bundle;
use annotation_station_core::import::ImportJob;
use annotation_station_core::options::{OptionValue, Options};
use proptest::prelude::*;
use rust_xlsxwriter::{DocProperties, ExcelDateTime, Workbook};

const IMPORTERS: [&str; 3] = ["long-table", "wide-table", "sheet-per-group"];

/// Every way the job can be asked about one file.
fn exercise(name: &str, bytes: Vec<u8>, options: &Options) {
    let mut job = ImportJob::new();
    job.add_file(name, bytes, 1).unwrap();
    for importer in IMPORTERS {
        let _ = job.options(importer, options);
        let _ = job.preview(importer, options);
        let _ = job.create_project(importer, options, "p", 1, [7; 16]);
    }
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
