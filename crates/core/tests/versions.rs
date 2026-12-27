//! Versions of the files (FORMATS §1.2, `docs/VERSIONING.md`): what is read, converted,
//! refused and written, for every kind of file, starting from the frozen projects of
//! `tests/fixtures/compat/` (`tests/compat.rs`).

// Test code: a panic is how a check fails.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use annotation_station_core::combine::{NamedBundle, combine};
use annotation_station_core::error::{CoreError, ErrorCode};
use annotation_station_core::export::bundle;
use annotation_station_core::format::history::HISTORY;
use annotation_station_core::format::{
    FORMAT_VERSION, FileVersion, ProjectFile, codebook_file, coder, project, units,
};
use annotation_station_core::ids::{CoderId, ProjectId};
use annotation_station_core::model::Dataset;
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{FileStatus, Identity, SaveBlock, Session};
use common::{Folder, entropy, run};
use proptest::prelude::*;
use serde_json::{Value, json};

const NOW: u64 = 1_950_000_000_000;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compat")
}

/// The files of a frozen project, `project.json` and `data/units.json` first.
fn frozen(version: &str) -> Vec<ProjectFile> {
    let dir = fixtures().join(version).join("project");
    let file = |path: String| ProjectFile {
        bytes: fs::read(dir.join(&path)).unwrap(),
        path,
    };
    let mut coders: Vec<String> = fs::read_dir(dir.join("coders"))
        .unwrap()
        .map(|e| format!("coders/{}", e.unwrap().file_name().to_string_lossy()))
        .collect();
    coders.sort();
    let mut files = vec![file("project.json".into()), file("data/units.json".into())];
    files.extend(coders.into_iter().map(file));
    files
}

fn get<'a>(files: &'a [ProjectFile], path: &str) -> &'a [u8] {
    &files.iter().find(|f| f.path == path).unwrap().bytes
}

/// The project id and data of a set of project files.
fn data(files: &[ProjectFile]) -> (ProjectId, Dataset) {
    let u = units::parse(get(files, "data/units.json")).unwrap();
    (u.project, u.dataset)
}

/// `bytes`, a file written by this build, with its `version` member set to `version` (JSON).
fn with_version(bytes: &[u8], version: &str) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let current = format!("\"version\": {}", FORMAT_VERSION.to_json());
    assert_eq!(text.matches(&current).count(), 1, "{text}");
    text.replacen(&current, &format!("\"version\": {version}"), 1)
        .into_bytes()
}

/// `bytes` with `member` added at the top level, after `format`.
fn with_member(bytes: &[u8], member: &str) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let (head, rest) = text.split_once("\"format\"").unwrap();
    format!("{head}{member}, \"format\"{rest}").into_bytes()
}

/// A minimal codebook file of this build.
fn codebook_bytes() -> Vec<u8> {
    let text = r##"{"format":"annotation-station/codebook","version":1,"nodes":[
        {"kind":"group","name":"Affect","description":"","color":"#e5a50a","children":[
            {"kind":"code","name":"Joy","description":"Glad.","color":null}]},
        {"kind":"code","name":"None","description":"","color":null}]}"##;
    codebook_file::write(&codebook_file::parse(text.as_bytes()).unwrap()).unwrap()
}

/// Reads a file of one kind; `Ok` holds what it reads as, for comparing.
type Reader = fn(&[ProjectFile], &[u8]) -> Result<(String, FileVersion), CoreError>;

fn read_project(_: &[ProjectFile], b: &[u8]) -> Result<(String, FileVersion), CoreError> {
    project::read(b).map(|r| (format!("{:?}", r.doc), r.version))
}

fn read_units(_: &[ProjectFile], b: &[u8]) -> Result<(String, FileVersion), CoreError> {
    units::read(b).map(|r| (format!("{:?}", r.doc), r.version))
}

fn read_coder(files: &[ProjectFile], b: &[u8]) -> Result<(String, FileVersion), CoreError> {
    let (p, d) = data(files);
    coder::read(b, &p, &d).map(|r| (format!("{:?}", r.doc), r.version))
}

fn read_codebook(_: &[ProjectFile], b: &[u8]) -> Result<(String, FileVersion), CoreError> {
    codebook_file::parse(b).map(|nodes| (format!("{nodes:?}"), FORMAT_VERSION))
}

/// Every kind of file as this build writes it: kind, bytes, the last number it had before
/// 2.0, and its reader.
fn every_kind() -> Vec<(&'static str, Vec<u8>, u64, Reader)> {
    let files = frozen("2.0");
    vec![
        (
            "project",
            get(&files, "project.json").to_vec(),
            4,
            read_project as Reader,
        ),
        (
            "units",
            get(&files, "data/units.json").to_vec(),
            1,
            read_units,
        ),
        (
            "coder",
            get(&files, "coders/ana-fbd7.json").to_vec(),
            5,
            read_coder,
        ),
        ("codebook", codebook_bytes(), 1, read_codebook),
    ]
}

#[test]
fn the_last_numbered_version_reads_as_2_0() {
    let files = frozen("2.0");
    for (kind, bytes, last, read) in every_kind() {
        let (now, v) = read(&files, &bytes).unwrap();
        assert_eq!(v, FORMAT_VERSION, "{kind}");
        let old = with_version(&bytes, &last.to_string());
        let (then, v) = read(&files, &old).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
        assert_eq!(then, now, "{kind}");
        if kind != "codebook" {
            assert_eq!(v, FileVersion::Legacy(last), "{kind}");
        }
    }
    // Every coder file, through a session too: nothing is lost.
    for f in files.iter().filter(|f| f.path.starts_with("coders/")) {
        let (p, d) = data(&files);
        let old = coder::read(&with_version(&f.bytes, "5"), &p, &d).unwrap();
        let new = coder::read(&f.bytes, &p, &d).unwrap();
        assert_eq!(old.doc, new.doc, "{}", f.path);
        assert!(old.losses.is_empty());
        assert_eq!(coder::write(&old.doc), f.bytes, "{}", f.path);
    }
}

#[test]
fn every_kind_refuses_a_newer_version_whatever_else_it_holds() {
    let files = frozen("2.0");
    for (kind, bytes, _, read) in every_kind() {
        for version in ["2.1", "2.10", "3.0", "99.0", "18446744073709551615.0"] {
            let newer = with_version(&bytes, &format!("\"{version}\""));
            // A later version may add members, or change everything after the header.
            for file in [
                newer.clone(),
                with_member(&newer, r#""from_the_future": {"a": [1, 2]}"#),
                with_member(&newer, r#""units": "elsewhere""#),
            ] {
                let err = read(&files, &file).unwrap_err();
                assert_eq!(
                    err.code,
                    ErrorCode::NewerVersion,
                    "{kind} {version}: {err:?}"
                );
                assert!(
                    err.message
                        .contains(&format!("Annotation Station {version},")),
                    "{kind}: {}",
                    err.message
                );
                assert!(err.message.contains("reload"), "{}", err.message);
            }
        }
    }
}

#[test]
fn a_version_no_app_wrote_is_invalid_not_newer() {
    let files = frozen("2.0");
    for (kind, bytes, last, read) in every_kind() {
        let mut versions: Vec<String> = [
            "null",
            "true",
            "[]",
            "{}",
            "[2, 0]",
            "\"\"",
            "\"2\"",
            "\"2.0.0\"",
            "\"v2.0\"",
            "\" 2.0\"",
            "\"2.0 \"",
            "\"2.00\"",
            "\"02.0\"",
            "\"2.-0\"",
            "\"+2.0\"",
            "\"1.0\"",
            "\"1.9\"",
            "\"0.9\"",
            "\"1.x\"",
            "\"2,0\"",
            "\"２.０\"",
            "\"2.0\\u0000\"",
            "\"18446744073709551616.0\"",
            "\"2.18446744073709551616\"",
            "2.0",
            "1.0",
            "-1",
            "0",
            "1e0",
            "18446744073709551616",
        ]
        .map(String::from)
        .to_vec();
        versions.push((last + 1).to_string());
        versions.push("6".into());
        for version in versions {
            let file = with_version(&bytes, &version);
            let err = read(&files, &file).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::InvalidFile,
                "{kind} {version}: {err:?}"
            );
        }
        // No version at all, or two.
        let text = String::from_utf8(bytes.clone()).unwrap();
        let current = format!("\"version\": {},", FORMAT_VERSION.to_json());
        for file in [
            text.replacen(&current, "", 1),
            text.replacen(&current, &format!("{current} {current}"), 1),
        ] {
            let err = read(&files, file.as_bytes()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidFile, "{kind}: {file:.80}");
        }
    }
}

/// A file with the last number of its kind is a file of 2.0: converting it must refuse
/// exactly what parsing 2.0 refuses, and read the rest the same.
fn same_rules(kind: &str, files: &[ProjectFile], bytes: &[u8], last: u64, read: Reader) {
    let current = format!("\"version\": {}", FORMAT_VERSION.to_json());
    let old = format!("\"version\": {last}");
    let text = std::str::from_utf8(bytes).unwrap();
    let old_text = text.replacen(&current, &old, 1);
    let a = read(files, text.as_bytes());
    let b = read(files, old_text.as_bytes());
    match (&a, &b) {
        (Ok((x, _)), Ok((y, _))) => assert_eq!(x, y, "{kind}"),
        (Err(x), Err(y)) => assert_eq!(x.code, y.code, "{kind}: {x:?} / {y:?}"),
        _ => panic!("{kind}: 2.0 gives {a:?}\nbut {last} gives {b:?}\nfor {text}"),
    }
}

#[test]
fn numbered_files_are_held_to_the_same_rules() {
    let files = frozen("2.0");
    let (p, _) = data(&files);
    let other = ProjectId::parse("p_0000000002").unwrap();
    for (kind, bytes, last, read) in every_kind() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let mutations: Vec<(&str, String)> = vec![
            ("unchanged", text.clone()),
            ("unknown member", with_member_text(&text, r#""extra": 1"#)),
            (
                "repeated member",
                with_member_text(&text, r#""format": "annotation-station/x""#),
            ),
            (
                "repeated deep key",
                text.replacen("{\"t\":", "{\"t\":1,\"t\":", 1),
            ),
            (
                "repeated field",
                text.replacen("\"text\": ", "\"text\": \"x\", \"text\": ", 1),
            ),
            (
                "null name",
                text.replacen("\"name\": ", "\"name\": null, \"x\": ", 1),
            ),
            ("negative stamp", text.replacen("{\"t\":", "{\"t\":-", 1)),
            ("float stamp", text.replacen("{\"t\":19", "{\"t\":1.9", 1)),
            (
                "other project",
                text.replace(&p.to_string(), &other.to_string()),
            ),
            ("unit not in the data", text.replace("\"u2\"", "\"u9\"")),
            ("bad id", text.replacen("\"c_", "\"C_", 1)),
            ("truncated", text[..text.len() - 3].to_owned()),
            ("trailing", format!("{text}x")),
            ("byte order mark", format!("\u{feff}{text}")),
            (
                "lone surrogate",
                text.replacen("\"Ana B.\"", "\"\\ud800\"", 1),
            ),
            (
                "huge number",
                text.replacen("{\"t\":", "{\"t\":1e999, \"u\":", 1),
            ),
            ("array not object", format!("[{text}]")),
            ("empty", String::new()),
        ];
        for (what, mutated) in mutations {
            same_rules(
                &format!("{kind}, {what}"),
                &files,
                mutated.as_bytes(),
                last,
                read,
            );
        }
    }
}

fn with_member_text(text: &str, member: &str) -> String {
    String::from_utf8(with_member(text.as_bytes(), member)).unwrap()
}

proptest! {
    /// Any change after the header: both versions refuse it or read it the same.
    #[test]
    fn changed_files_read_alike_in_both_versions(
        kind in 0usize..4,
        at in any::<prop::sample::Index>(),
        byte in prop::sample::select(b"{}[]\":,0129aztn\\ -.".to_vec()),
    ) {
        let files = frozen("2.0");
        let (name, bytes, last, read) = every_kind().swap_remove(kind);
        let text = String::from_utf8(bytes).unwrap();
        let header = text.find("\"version\"").unwrap() + 20;
        let at = header + at.index(text.len() - header);
        let mut mutated = text.into_bytes();
        mutated[at] = byte;
        if std::str::from_utf8(&mutated).is_ok() {
            same_rules(name, &files, &mutated, last, read);
        }
    }

    /// Damaged files of every version before 2.0 are refused, never a crash.
    #[test]
    fn damaged_older_files_never_panic(
        file in 0usize..7,
        at in any::<prop::sample::Index>(),
        byte in any::<u8>(),
        cut in any::<bool>(),
    ) {
        let files = frozen("1.x");
        let mut bytes = files[file].bytes.clone();
        let at = at.index(bytes.len());
        if cut { bytes.truncate(at) } else { bytes[at] = byte }
        match file {
            0 => { let _ = Session::open(&bytes, &files[1].bytes); }
            1 => { let _ = Session::open(&files[0].bytes, &bytes); }
            _ => {
                let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
                let _ = s.put_file("x.json", &bytes, NOW);
                let _ = s.query(&Query::Compatibility {});
            }
        }
    }
}

/// A coder file of version `v` (a number) with `members` added.
fn legacy_coder(v: u64, members: &str) -> String {
    format!(
        r#"{{"format":"annotation-station/coder","version":{v},"project":"p_0000000001","coder":"bo-9d9f","name":{{"t":5,"v":"Bo"}}{members}}}"#
    )
}

#[test]
fn each_numbered_coder_file_has_only_its_own_members() {
    let files = frozen("2.0");
    let comment = r#"{"m_aaaaaaaaaa":{"t":5,"v":{"posted":5,"text":"x"}}}"#;
    // Member, as added, and the versions that had it.
    let members: Vec<(&str, String, std::ops::RangeInclusive<u64>)> = vec![
        ("setup", r#","setup":{"t":5,"v":null}"#.into(), 2..=5),
        ("views", r#","views":{}"#.into(), 1..=1),
        ("codebook", r#","codebook":{}"#.into(), 1..=2),
        (
            "root_children",
            r#","root_children":{"t":5,"v":[]}"#.into(),
            1..=2,
        ),
        ("consensus", r#","consensus":{}"#.into(), 1..=2),
        (
            "uses",
            r#","uses":{"t":5,"v":"b_0000000000"}"#.into(),
            3..=5,
        ),
        ("codebooks", r#","codebooks":{}"#.into(), 3..=5),
        (
            "setup.filters",
            r#","setup":{"t":5,"v":{"filters":[{"kind":"disagreement"}]}}"#.into(),
            4..=5,
        ),
        (
            "units[…].codebook",
            r#","units":{"u1":{"codebook":{"t":5,"v":"b_0000000000"}}}"#.into(),
            3..=5,
        ),
        (
            "units[…].note",
            r#","units":{"u1":{"note":{"t":5,"v":"x"}}}"#.into(),
            1..=4,
        ),
        (
            "units[…].comments",
            format!(r#","units":{{"u1":{{"comments":{comment}}}}}"#),
            5..=5,
        ),
    ];
    for (member, added, had) in &members {
        for v in 1..=5 {
            let result = read_coder(&files, legacy_coder(v, added).as_bytes());
            // A version without a setup refuses the setup before its filters.
            let refused = if *member == "setup.filters" && v == 1 {
                "setup"
            } else {
                member
            };
            let unknown = format!("unknown field `{refused}` in version {v}");
            match result {
                Err(e) if e.message.contains(&unknown) => {
                    assert!(!had.contains(&v), "version {v} had {member}: {e:?}");
                }
                other => assert!(
                    had.contains(&v),
                    "version {v} did not have {member}, but: {other:?}"
                ),
            }
        }
        // 2.0 knows none of the members that were dropped.
        if !had.contains(&5) {
            let text = legacy_coder(5, added).replace("\"version\":5", "\"version\":\"2.0\"");
            let err = read_coder(&files, text.as_bytes()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidFile, "{member}");
        }
    }
    // Empty filters in version 3 are as none.
    read_coder(&files, legacy_coder(3, r#","units":{}"#).as_bytes()).unwrap();
}

/// `project.json` of the 2.0 project as a JSON value.
fn project_value() -> Value {
    serde_json::from_slice(get(&frozen("2.0"), "project.json")).unwrap()
}

#[test]
fn each_numbered_project_file_has_only_its_own_members() {
    let views = json!([{"id": "v_1", "view": {"name": "A", "filters": [], "group_by": null,
        "order": {"kind": "source"}, "layout": "list", "page_size": 20,
        "fields": [{"field": "text", "renderer": "text", "options": {}}]}}]);
    let with = |version: Value, setup: Option<Value>, views: Option<Value>| {
        let mut p = project_value();
        let m = p.as_object_mut().unwrap();
        m.insert("version".into(), version);
        match setup {
            Some(s) => m.insert("setup".into(), s),
            None => m.remove("setup"),
        };
        if let Some(v) = views {
            m.insert("views".into(), v);
        }
        serde_json::to_vec(&p).unwrap()
    };
    let setup = project_value()["setup"].clone();
    let mut unfiltered = setup.clone();
    unfiltered.as_object_mut().unwrap().remove("filters");
    let mut filtered = setup.clone();
    filtered["filters"] = json!([{"kind": "disagreement"}]);
    let mut no_filters = setup.clone();
    no_filters["filters"] = json!([]);
    let cases: Vec<(Value, Option<Value>, Option<Value>, bool)> = vec![
        (json!(1), None, None, true),
        (json!(1), None, Some(views.clone()), false),
        (json!(1), Some(setup.clone()), None, false),
        (json!(2), None, Some(views.clone()), true),
        (json!(2), None, Some(json!([])), true),
        (json!(2), None, None, false),
        (json!(2), Some(setup.clone()), Some(views.clone()), false),
        (json!(3), Some(unfiltered.clone()), None, true),
        (json!(3), Some(no_filters), None, true),
        (json!(3), Some(filtered.clone()), None, false),
        (json!(3), None, None, false),
        (
            json!(3),
            Some(unfiltered.clone()),
            Some(views.clone()),
            false,
        ),
        (json!(4), Some(filtered.clone()), None, true),
        (json!(4), None, None, false),
        (json!(4), Some(setup.clone()), Some(views.clone()), false),
        (json!("2.0"), Some(filtered), None, true),
        (json!("2.0"), None, None, true),
        (json!("2.0"), Some(setup), Some(views), false),
    ];
    for (version, setup, views, ok) in cases {
        let what = format!(
            "{version} setup={} views={}",
            setup.is_some(),
            views.is_some()
        );
        let bytes = with(version, setup, views);
        match project::read(&bytes) {
            Ok(read) => {
                assert!(ok, "{what} was read");
                assert!(read.losses.is_empty(), "{what}: {:?}", read.losses);
            }
            Err(e) => {
                assert!(!ok, "{what}: {e:?}");
                assert_eq!(e.code, ErrorCode::InvalidFile, "{what}");
            }
        }
    }
}

#[test]
fn what_converting_drops_is_said_and_nothing_else() {
    let files = frozen("2.0");
    let (p, d) = data(&files);
    // Views that were all deleted are no loss.
    for (views, lost) in [
        (r#","views":{}"#, 0),
        (r#","views":{"v_1a2b3c4d5e":{"t":9,"v":null}}"#, 0),
        (r#","views":{"v_1a2b3c4d5e":{"t":9,"v":{"name":"A"}}}"#, 1),
    ] {
        let read = coder::read(legacy_coder(1, views).as_bytes(), &p, &d).unwrap();
        assert_eq!(read.losses.len(), lost, "{views}");
    }
    // Every other older coder file of the frozen 1.x project converts without loss.
    let old = frozen("1.x");
    let (p, d) = data(&old);
    for f in old.iter().filter(|f| f.path.starts_with("coders/")) {
        let read = coder::read(&f.bytes, &p, &d).unwrap();
        assert!(matches!(read.version, FileVersion::Legacy(_)), "{}", f.path);
        let views = String::from_utf8_lossy(&f.bytes).contains("\"views\"");
        assert_eq!(
            read.losses.is_empty(),
            !views,
            "{}: {:?}",
            f.path,
            read.losses
        );
    }
}

#[test]
fn the_report_follows_the_files_in_use() {
    let old = frozen("1.x");
    let mut s = Session::open(&old[0].bytes, &old[1].bytes).unwrap();
    let names: Vec<String> = old[2..]
        .iter()
        .map(|f| f.path.trim_start_matches("coders/").to_owned())
        .collect();
    for (f, name) in old[2..].iter().zip(&names) {
        s.put_file(name, &f.bytes, NOW);
    }
    let report = |s: &Session| {
        let QueryResult::Compatibility(r) = s.query(&Query::Compatibility {}).unwrap() else {
            panic!()
        };
        *r
    };
    let first = report(&s);
    assert_eq!(first.files.len(), 2 + names.len());
    assert_eq!(first.files[0].name, "project.json");
    assert_eq!(first.files[1].name, "data/units.json");
    assert!(
        first.files[2..]
            .iter()
            .all(|f| f.name.starts_with("coders/"))
    );
    assert_eq!(first.losses.len(), 2);
    assert!(first.converts);

    // A newer file is not read, so it has no version to report.
    let newer = with_version(&frozen("2.0")[2].bytes, "\"3.0\"");
    let r = s.put_file("future.json", &newer, NOW);
    assert_eq!(r.status, FileStatus::NewerVersion);
    assert_eq!(r.coder, Some(CoderId::parse("ana-fbd7").unwrap()));
    assert_eq!(report(&s).files.len(), first.files.len());

    // A damaged copy leaves the last good one in use, with its version.
    let alex = "alex-7f3a.json";
    let r = s.put_file(alex, b"{\"format\":", NOW);
    assert_eq!(r.status, FileStatus::Invalid);
    assert_eq!(report(&s), first);

    // The same coder's file, converted, has nothing left to tell.
    let converted: Vec<ProjectFile> = s.project_files();
    let alex_now = get(&converted, &format!("coders/{alex}"));
    assert!(String::from_utf8_lossy(alex_now).contains("\"version\": \"2.0\""));
    s.put_file(alex, alex_now, NOW);
    let after = report(&s);
    let alex_info = after
        .files
        .iter()
        .find(|f| f.name == format!("coders/{alex}"))
        .unwrap();
    assert_eq!(alex_info.version, FORMAT_VERSION);
    assert_eq!(after.losses.len(), 1, "{:?}", after.losses);

    // A file that is gone is not reported.
    s.file_gone(alex);
    assert_eq!(report(&s).files.len(), first.files.len() - 1);

    // project.json and data/units.json are never rewritten: the project stays one that
    // was made with 1.x when every coder file is converted.
    let files = s.project_files();
    let again = {
        let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
        for f in &files[2..] {
            s.put_file(f.path.trim_start_matches("coders/"), &f.bytes, NOW);
        }
        s
    };
    let r = report(&again);
    assert_eq!(r.oldest, FileVersion::Legacy(1), "it was made with 1.x");
    assert!(r.files[2..].iter().all(|f| f.version == FORMAT_VERSION));
    assert_eq!(r.losses.len(), 1, "only project.json's own: {:?}", r.losses);
    // But nothing is left to convert, so there is nothing to tell.
    assert!(!r.converts && r.notes.is_empty());
}

/// A folder of the 1.x project, as `coders/` file name → bytes.
fn folder(files: &[ProjectFile]) -> Folder {
    Folder(
        files[2..]
            .iter()
            .map(|f| {
                (
                    f.path.trim_start_matches("coders/").to_owned(),
                    f.bytes.clone(),
                )
            })
            .collect(),
    )
}

#[test]
fn project_files_compare_by_version_also_within_1_x() {
    let v2 = get(&frozen("2.0"), "project.json").to_vec();
    let v1 = get(&frozen("1.x"), "project.json").to_vec();
    let v4 = with_version(&v2, "4");
    let newer = |a: &[u8], b: &[u8]| project::is_newer(a, b).unwrap();
    let order = [b"damaged".to_vec(), v1, v4, v2.clone()];
    for (i, a) in order.iter().enumerate() {
        for (j, b) in order.iter().enumerate() {
            assert_eq!(newer(a, b), i > j, "{i} {j}");
        }
    }
    // From a later app: refused rather than taken for older.
    let later = with_version(&v2, "\"9.0\"");
    for (a, b) in [(&later, &v2), (&v2, &later)] {
        let e = project::is_newer(a, b).unwrap_err();
        assert_eq!(e.code, ErrorCode::NewerVersion);
    }
}

#[test]
fn opening_writes_only_my_own_file_in_the_new_version() {
    let old = frozen("1.x");
    for f in &old[2..] {
        let mut dir = folder(&old);
        let mut s = Session::open(&old[0].bytes, &old[1].bytes).unwrap();
        dir.load(&mut s, NOW);
        let me = coder::peek_coder(&f.bytes).unwrap();
        s.set_identity(Identity::Existing { coder: me }, NOW, entropy(1))
            .unwrap();
        dir.sync(&mut s, NOW);
        let name = f.path.trim_start_matches("coders/");
        for (other, bytes) in &dir.0 {
            let before = get(&old, &format!("coders/{other}"));
            if other == name {
                assert_ne!(bytes, before, "{name} is converted when its coder opens it");
                assert!(String::from_utf8_lossy(bytes).contains("\"version\": \"2.0\""));
            } else {
                assert_eq!(bytes, before, "{other} is not mine and stays as it was");
            }
        }
        // The converted file is all the same work.
        let (p, d) = data(&old);
        let then = coder::parse(&f.bytes, &p, &d).unwrap();
        let now = coder::parse(&dir.0[name], &p, &d).unwrap();
        assert_eq!(then, now, "{name}");
        // And nothing more is written until something changes.
        assert!(!s.save_plan().write);
    }
}

#[test]
fn a_newer_own_file_is_never_written_over() {
    let files = frozen("2.0");
    for version in ["\"2.1\"", "\"3.0\""] {
        let mut dir = folder(&files);
        let ana = "ana-fbd7.json";
        dir.0.insert(ana.into(), with_version(&dir.0[ana], version));
        let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
        dir.load(&mut s, NOW);
        // The newer file still says whose it is.
        let ana_id = CoderId::parse("ana-fbd7").unwrap();
        s.set_identity(Identity::Existing { coder: ana_id }, NOW, entropy(2))
            .unwrap();
        let plan = s.save_plan();
        assert!(!plan.write);
        assert_eq!(plan.blocked, Some(SaveBlock::NewerVersion));
        let before = dir.0.clone();
        dir.sync(&mut s, NOW);
        assert_eq!(dir.0, before);
    }
}

#[test]
fn a_bundle_of_an_older_project_opens_as_the_same_project() {
    let old = frozen("1.x");
    let mut s = Session::open(&old[0].bytes, &old[1].bytes).unwrap();
    folder(&old).load(&mut s, NOW);
    let written = s.project_files();
    // The project's own files go as they are; every coder file in the current version.
    assert_eq!(get(&written, "project.json"), get(&old, "project.json"));
    assert_eq!(
        get(&written, "data/units.json"),
        get(&old, "data/units.json")
    );
    let zip = bundle::pack(&written).unwrap();
    let unpacked = bundle::unpack(&zip).unwrap();
    let mut again = Session::open(
        get(&unpacked, "project.json"),
        get(&unpacked, "data/units.json"),
    )
    .unwrap();
    for f in unpacked.iter().filter(|f| f.path.starts_with("coders/")) {
        assert!(String::from_utf8_lossy(&f.bytes).contains("\"version\": \"2.0\""));
        let r = again.put_file(f.path.trim_start_matches("coders/"), &f.bytes, NOW);
        assert_eq!(r.status, FileStatus::Ok);
    }
    assert_eq!(again.effective(), s.effective());
    assert_eq!(again.project_files(), written);
}

#[test]
fn an_older_copy_merges_with_a_converted_one() {
    let old = frozen("1.x");
    // `who` opens the 1.x project, comments, and saves: in 2.0, or as a 1.x app would.
    let work = |who: &str, text: &str, as_1_x: bool| {
        let mut s = Session::open(&old[0].bytes, &old[1].bytes).unwrap();
        let mut dir = folder(&old);
        dir.load(&mut s, NOW);
        let me = CoderId::parse(who).unwrap();
        s.set_identity(Identity::Existing { coder: me }, NOW, entropy(3))
            .unwrap();
        run(
            &mut s,
            NOW,
            json!({"command": "add_comment", "unit": "R_1a2b|Q1", "text": text}),
        );
        dir.sync(&mut s, NOW);
        let mut files = old.clone();
        let name = format!("coders/{who}.json");
        let bytes = s.own_file_bytes();
        let bytes = if as_1_x {
            with_version(&bytes, "5")
        } else {
            bytes
        };
        files.iter_mut().find(|f| f.path == name).unwrap().bytes = bytes;
        if !as_1_x {
            files = s.project_files();
        }
        bundle::pack(&files).unwrap()
    };
    let older = work("eve-6a7b", "Written in 1.x", true);
    let newer = work("bo-91be", "Written in 2.0", false);
    for (a, b) in [(&older, &newer), (&newer, &older)] {
        let merged = combine(
            NamedBundle {
                name: "a.zip",
                bytes: a,
            },
            NamedBundle {
                name: "b.zip",
                bytes: b,
            },
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let files = bundle::unpack(&merged.file.bytes).unwrap();
        let mut m =
            Session::open(get(&files, "project.json"), get(&files, "data/units.json")).unwrap();
        for f in files.iter().filter(|f| f.path.starts_with("coders/")) {
            let r = m.put_file(f.path.trim_start_matches("coders/"), &f.bytes, NOW);
            assert_eq!(r.status, FileStatus::Ok, "{}", f.path);
        }
        for (who, text) in [
            ("eve-6a7b", "Written in 1.x"),
            ("bo-91be", "Written in 2.0"),
        ] {
            let id = CoderId::parse(who).unwrap();
            assert_eq!(
                common::comments(&m, &id, "R_1a2b|Q1")
                    .last()
                    .map(String::as_str),
                Some(text)
            );
        }
        let mut before = Session::open(&old[0].bytes, &old[1].bytes).unwrap();
        folder(&old).load(&mut before, NOW);
        assert_eq!(m.effective().coders.len(), before.effective().coders.len());
    }
}

#[test]
fn every_frozen_project_is_of_the_version_it_is_named_for() {
    let mut names: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(names.contains(&"1.x".to_owned()));
    for name in &names {
        let files = frozen(name);
        let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
        folder(&files).load(&mut s, NOW);
        let QueryResult::Compatibility(r) = s.query(&Query::Compatibility {}).unwrap() else {
            panic!()
        };
        assert_eq!(r.files.len(), files.len(), "{name}: every file is readable");
        if name == "1.x" {
            assert!(
                r.files
                    .iter()
                    .all(|f| matches!(f.version, FileVersion::Legacy(_)))
            );
        } else {
            let v = FileVersion::parse_release(name)
                .unwrap_or_else(|| panic!("{name} is not a version"));
            assert!(v <= FORMAT_VERSION, "{name} is newer than this build");
            assert!(
                r.files.iter().all(|f| f.version == v),
                "{name}: {:?}",
                r.files
            );
        }
    }
    // Every release that changed the formats has its frozen project.
    for release in HISTORY {
        assert!(
            names.contains(&release.version.to_string()),
            "no frozen project for {}",
            release.version
        );
    }
}

#[test]
fn the_frozen_1_x_project_has_every_numbered_coder_version() {
    let old = frozen("1.x");
    let (p, d) = data(&old);
    let mut versions: Vec<FileVersion> = old[2..]
        .iter()
        .map(|f| coder::read(&f.bytes, &p, &d).unwrap().version)
        .collect();
    versions.sort();
    versions.dedup();
    assert_eq!(
        versions,
        (1..=5).map(FileVersion::Legacy).collect::<Vec<_>>()
    );
}
