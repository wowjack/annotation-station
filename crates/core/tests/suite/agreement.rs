//! Agreement against published values and an independent implementation (R's `irr`; see
//! `fixtures/agreement/README.md`), and the `agreement` queries (SPEC §8).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::common;
use crate::common::{create, entropy, run};
use annotation_station_core::agreement::{
    AgreementInfo, Judged, PairAgreement, Stat, Undefined, cohen, fleiss, krippendorff,
};
use annotation_station_core::error::ErrorCode;
use annotation_station_core::ids::NodeId;
use annotation_station_core::query::QueryResult;
use annotation_station_core::session::{Identity, Session};
use serde_json::{Value, json};

fn csv_rows(name: &str) -> Vec<Vec<String>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/agreement")
        .join(name);
    csv::Reader::from_path(path)
        .unwrap()
        .into_records()
        .map(|r| r.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

/// Ratings by unit and rater, as category numbers from 0.
fn ratings(case: &str) -> (Vec<Vec<Option<usize>>>, usize) {
    let rows = csv_rows(&format!("{case}.csv"));
    let categories: BTreeSet<&String> = rows
        .iter()
        .flat_map(|r| &r[1..])
        .filter(|v| !v.is_empty())
        .collect();
    let ratings = rows
        .iter()
        .map(|r| {
            r[1..]
                .iter()
                .map(|v| categories.iter().position(|c| *c == v))
                .collect()
        })
        .collect();
    (ratings, categories.len())
}

fn judged(units: &[Vec<Option<usize>>], categories: usize) -> Vec<Judged> {
    units
        .iter()
        .map(|unit| {
            let mut counts = vec![0; categories];
            for category in unit.iter().flatten() {
                counts[*category] += 1;
            }
            (counts, 1)
        })
        .collect()
}

/// What `irr` computed: (case, code, statistic) → value.
fn reference() -> BTreeMap<(String, String, String), Option<f64>> {
    csv_rows("reference.csv")
        .into_iter()
        .map(|r| {
            let value = (!r[3].is_empty()).then(|| r[3].parse().unwrap());
            ((r[0].clone(), r[1].clone(), r[2].clone()), value)
        })
        .collect()
}

#[track_caller]
fn same(ours: Option<f64>, theirs: Option<f64>, what: &str) {
    match (ours, theirs) {
        (Some(a), Some(b)) => assert!((a - b).abs() < 1e-12, "{what}: {a} against {b}"),
        _ => assert_eq!(ours, theirs, "{what}"),
    }
}

#[test]
fn published_examples_give_the_published_values() {
    let rounded = |v: f64| (v * 1000.0).round() / 1000.0;
    assert_eq!(rounded(cohen(&[vec![20, 5], vec![10, 15]]).unwrap()), 0.4);
    for (case, kappa) in [("fleiss-10x14", 0.210), ("fleiss-1971", 0.430)] {
        let (units, categories) = ratings(case);
        assert_eq!(
            rounded(fleiss(&judged(&units, categories)).unwrap()),
            kappa,
            "{case}"
        );
    }
    for (case, alpha) in [
        ("krippendorff-binary", 0.095),
        ("krippendorff-missing", 0.743),
    ] {
        let (units, categories) = ratings(case);
        let ours = krippendorff(&judged(&units, categories)).unwrap();
        assert_eq!(rounded(ours), alpha, "{case}");
    }
}

#[test]
fn the_statistics_equal_an_independent_implementation() {
    let reference = reference();
    let get = |case: &str, statistic: &str| {
        reference[&(case.to_owned(), String::new(), statistic.to_owned())]
    };
    for case in [
        "cohen-2x2",
        "fleiss-10x14",
        "fleiss-1971",
        "krippendorff-binary",
        "krippendorff-missing",
    ] {
        let (units, categories) = ratings(case);
        let raters = units[0].len();
        for a in 0..raters {
            for b in a + 1..raters {
                let mut table = vec![vec![0; categories]; categories];
                for unit in &units {
                    if let (Some(x), Some(y)) = (unit[a], unit[b]) {
                        table[x][y] += 1;
                    }
                }
                let statistic = format!("cohen_kappa_{}_{}", a + 1, b + 1);
                same(
                    cohen(&table).ok(),
                    get(case, &statistic),
                    &format!("{case} {statistic}"),
                );
            }
        }
        let complete: Vec<_> = units
            .iter()
            .filter(|u| u.iter().all(Option::is_some))
            .cloned()
            .collect();
        same(
            fleiss(&judged(&complete, categories)).ok(),
            get(case, "fleiss_kappa"),
            case,
        );
        same(
            krippendorff(&judged(&units, categories)).ok(),
            get(case, "krippendorff_alpha"),
            case,
        );
    }
}

#[test]
fn for_complete_data_alpha_follows_from_fleiss_kappa() {
    for case in [
        "cohen-2x2",
        "fleiss-10x14",
        "fleiss-1971",
        "krippendorff-binary",
    ] {
        let (units, categories) = ratings(case);
        let judged = judged(&units, categories);
        let kappa = fleiss(&judged).unwrap();
        let judgements = (units.len() * units[0].len()) as f64;
        same(
            krippendorff(&judged).ok(),
            Some(kappa + (1.0 - kappa) / judgements),
            case,
        );
    }
}

const CODES: [&str; 6] = ["Always", "Loops", "Never", "Rare", "Recursion", "Tests"];

/// A project holding the codings of `codings.csv`: four coders, and their ids in column
/// order. The session is the last coder's.
fn project() -> (Session, Vec<String>, BTreeMap<&'static str, NodeId>) {
    let rows = csv_rows("codings.csv");
    let project = common::project_of(rows.iter().map(|r| r[0].clone()));
    let mut folder = common::Pool::default();
    let mut codes = BTreeMap::new();
    let mut coders = Vec::new();
    let mut session = None;
    for (k, name) in ["Ana", "Bo", "Cy", "Di"].iter().enumerate() {
        let t = 1_000 * (k as u64 + 1);
        let mut s = Session::new(project.clone(), t);
        folder.load(&mut s, t);
        let identity = Identity::New {
            name: (*name).into(),
        };
        coders.push(s.set_identity(identity, t, entropy(t)).unwrap().to_string());
        if k == 0 {
            for (i, code) in CODES.iter().enumerate() {
                codes.insert(*code, create(&mut s, t + i as u64, "code", code, None));
            }
        }
        for (i, row) in rows.iter().enumerate() {
            if !row[k + 1].is_empty() {
                let add: Vec<&NodeId> = row[k + 1].split(';').map(|c| &codes[c]).collect();
                run(
                    &mut s,
                    t + 100 + i as u64,
                    json!({"command": "set_codes", "units": [row[0]], "add": add}),
                );
            }
        }
        folder.sync(&mut s, t + 500);
        session = Some(s);
    }
    (session.unwrap(), coders, codes)
}

fn query(s: &Session, query: Value) -> QueryResult {
    s.query(&serde_json::from_value(query).unwrap()).unwrap()
}

fn agreement(s: &Session, scope: Value, coders: Option<&[&String]>) -> AgreementInfo {
    match query(
        s,
        json!({"query": "agreement", "scope": scope, "coders": coders}),
    ) {
        QueryResult::Agreement(a) => a,
        other => panic!("{other:?}"),
    }
}

fn pairs(s: &Session, code: &NodeId) -> Vec<PairAgreement> {
    let q = json!({"query": "agreement_pairs", "scope": {"kind": "all"}, "code": code});
    match query(s, q) {
        QueryResult::AgreementPairs(p) => p.pairs,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_projects_codings_equal_an_independent_implementation() {
    let (s, coders, codes) = project();
    let reference = reference();
    let get = |code: &str, statistic: &str| {
        reference[&("codings".to_owned(), code.to_owned(), statistic.to_owned())]
    };
    let info = agreement(&s, json!({"kind": "all"}), None);
    assert_eq!(info.codes.len(), CODES.len());
    for (name, row) in CODES.iter().zip(&info.codes) {
        assert_eq!(Some(&row.code), codes[name].as_code(), "codebook order");
        for (statistic, stat) in [
            ("percent_agreement", row.percent),
            ("cohen_kappa", row.cohen),
            ("fleiss_kappa", row.fleiss),
            ("krippendorff_alpha", row.krippendorff),
        ] {
            same(
                stat.value,
                get(name, statistic),
                &format!("{name} {statistic}"),
            );
            assert_eq!(stat.value.is_none(), stat.undefined.is_some());
        }
        let pairs = pairs(&s, &codes[name]);
        assert_eq!(pairs.len(), 6);
        for p in pairs {
            let column =
                |c: &dyn ToString| coders.iter().position(|k| *k == c.to_string()).unwrap() + 1;
            let statistic = format!("cohen_kappa_{}_{}", column(&p.a), column(&p.b));
            same(
                p.cohen.value,
                get(name, &statistic),
                &format!("{name} {statistic}"),
            );
        }
    }
    same(info.exact_set.value, get("", "exact_set"), "exact set");

    // The overall rows cover the codes that have a value.
    let defined: Vec<f64> = info.codes.iter().filter_map(|c| c.cohen.value).collect();
    let overall = info.overall.cohen.unwrap();
    assert_eq!((defined.len(), overall.codes), (4, 4));
    same(
        Some(overall.mean),
        Some(defined.iter().sum::<f64>() / 4.0),
        "mean",
    );
    assert!(defined.contains(&overall.min) && defined.contains(&overall.max));
    assert!(
        defined
            .iter()
            .all(|v| (overall.min..=overall.max).contains(v))
    );
}

/// What the header must add up to, counted from the fixture itself.
fn expected_counts(rows: &[Vec<String>], columns: &[usize]) -> [u64; 4] {
    let mut out = [rows.len() as u64, 0, 0, 0];
    for row in rows {
        match columns.iter().filter(|c| !row[**c].is_empty()).count() {
            0 => out[2] += 1,
            1 => out[1] += 1,
            _ => out[3] += 1,
        }
    }
    out
}

#[test]
fn scope_and_coders_change_the_header_with_the_rows() {
    let (s, coders, _) = project();
    let rows = csv_rows("codings.csv");
    let some_units: Vec<&String> = rows[10..30].iter().map(|r| &r[0]).collect();
    for (scope, rows) in [
        (json!({"kind": "all"}), &rows[..]),
        (json!({"kind": "units", "ids": some_units}), &rows[10..30]),
    ] {
        for columns in [vec![1, 2, 3, 4], vec![2, 4], vec![3, 4], vec![1, 3, 4]] {
            let chosen: Vec<&String> = columns.iter().map(|c| &coders[c - 1]).collect();
            let info = agreement(&s, scope.clone(), Some(&chosen));
            let [in_scope, one, none, compared] = expected_counts(rows, &columns);
            assert_eq!(
                (info.in_scope, info.one_coder, info.no_coder),
                (in_scope, one, none)
            );
            assert_eq!(in_scope, one + none + compared);
            let all = |r: &&Vec<String>| columns.iter().all(|c| !r[*c].is_empty());
            let by_all = rows.iter().filter(all).count() as u64;
            for code in &info.codes {
                assert_eq!(code.krippendorff.n, compared);
                assert_eq!(code.fleiss.n, by_all);
                assert_eq!(code.percent.n, info.exact_set.n);
            }
        }
    }
}

#[test]
fn merged_codes_count_as_their_target_and_deleted_ones_not_at_all() {
    let (mut s, _, codes) = project();
    let before = agreement(&s, json!({"kind": "all"}), None);
    run(
        &mut s,
        9_000,
        json!({"command": "merge_node", "from": codes["Never"], "into": codes["Loops"]}),
    );
    run(
        &mut s,
        9_001,
        json!({"command": "delete_node", "id": codes["Rare"]}),
    );
    let after = agreement(&s, json!({"kind": "all"}), None);
    let row = |info: &AgreementInfo, name: &str| {
        info.codes
            .iter()
            .find(|c| Some(&c.code) == codes[name].as_code())
            .cloned()
    };
    assert_eq!((after.codes.len(), row(&after, "Rare")), (4, None));
    assert_eq!(
        row(&after, "Loops"),
        row(&before, "Loops"),
        "nobody used Never"
    );
    run(
        &mut s,
        9_002,
        json!({"command": "merge_node", "from": codes["Tests"], "into": codes["Loops"]}),
    );
    let merged = agreement(&s, json!({"kind": "all"}), None);
    assert_ne!(row(&merged, "Loops"), row(&after, "Loops"));
    assert_eq!(row(&merged, "Tests"), None);
}

/// Where nothing applies, every code is absent: SPEC §8.2.
#[test]
fn nothing_applies_counts_as_no_code() {
    let mut f = common::Pool::default();
    let (mut alex, a) = common::coder("Alex", &f, 100);
    let joy = create(&mut alex, 101, "code", "Joy", None);
    f.sync(&mut alex, 110);
    let (mut bo, b) = common::coder("Bo", &f, 120);
    let code = |units: Value| json!({"command": "set_codes", "units": units, "add": [joy]});
    let nothing =
        |units: Value| json!({"command": "set_nothing_applies", "units": units, "on": true});
    run(&mut alex, 200, code(json!(["u1", "u3"])));
    run(&mut alex, 201, nothing(json!(["u2", "u4"])));
    run(&mut bo, 202, code(json!(["u1"])));
    run(&mut bo, 203, nothing(json!(["u2", "u3"])));
    f.sync(&mut bo, 210);
    f.sync(&mut alex, 211);

    let (a, b) = (a.to_string(), b.to_string());
    let info = agreement(&alex, json!({"kind": "all"}), Some(&[&a, &b]));
    // They compare on u1 to u3, and differ on u3; Bo has not coded u4.
    assert_eq!((info.in_scope, info.one_coder, info.no_coder), (4, 1, 0));
    let figures = &info.codes[0];
    assert_eq!(figures.percent.n, 3);
    same(figures.percent.value, Some(2.0 / 3.0), "percent");
    // By hand: 2/3 agree; by chance 2/3 · 1/3 + 1/3 · 2/3 = 4/9.
    same(figures.cohen.value, Some(0.4), "kappa");
    same(info.exact_set.value, Some(2.0 / 3.0), "the same coding");
}

#[test]
fn undefined_statistics_say_why_and_requests_are_checked() {
    let (s, coders, codes) = project();
    let rows = csv_rows("codings.csv");
    let info = agreement(&s, json!({"kind": "all"}), None);
    let never = &info.codes[2];
    for stat in [never.cohen, never.fleiss, never.krippendorff] {
        assert_eq!(
            (stat.value, stat.undefined),
            (None, Some(Undefined::NoVariation))
        );
    }
    // Units only Ana coded: nothing to compare with Di.
    let only_ana: Vec<&String> = rows
        .iter()
        .filter(|r| !r[1].is_empty() && r[4].is_empty())
        .map(|r| &r[0])
        .collect();
    assert!(!only_ana.is_empty());
    let info = agreement(
        &s,
        json!({"kind": "units", "ids": only_ana}),
        Some(&[&coders[0], &coders[3]]),
    );
    let nothing = Stat {
        value: None,
        undefined: Some(Undefined::NoComparison),
        n: 0,
    };
    assert_eq!(info.one_coder, only_ana.len() as u64);
    assert_eq!(info.exact_set, nothing);
    for c in &info.codes {
        assert_eq!([c.percent, c.cohen, c.fleiss, c.krippendorff], [nothing; 4]);
    }
    assert_eq!(info.overall.percent, None);

    for request in [
        json!({"query": "agreement", "scope": {"kind": "all"}, "coders": [coders[0]]}),
        json!({"query": "agreement", "scope": {"kind": "all"}, "coders": [coders[0], coders[0]]}),
        json!({"query": "agreement", "scope": {"kind": "all"}, "coders": [coders[0], "zed-0000"]}),
        json!({"query": "agreement", "scope": {"kind": "units", "ids": []}}),
        json!({"query": "agreement_pairs", "scope": {"kind": "units", "ids": []}, "code": codes["Loops"]}),
    ] {
        let e = s
            .query(&serde_json::from_value(request.clone()).unwrap())
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidRequest, "{request}");
    }
}

/// Units that stand for none do not say how many coders there are.
#[test]
fn units_that_are_there_no_times_do_not_count() {
    use annotation_station_core::agreement::fleiss;
    let units = [(vec![2, 1], 3), (vec![0, 3], 2), (vec![3, 0], 1)];
    let expected = fleiss(&units);
    assert!(expected.is_ok());
    let nothing = (vec![0, 0], 0);
    let none = std::slice::from_ref(&nothing);
    let with = [none, &units, none].concat();
    assert_eq!(fleiss(&with), expected);
    assert_eq!(fleiss(none), Err(Undefined::NoComparison));
}

#[test]
fn pairs_are_of_a_code_that_is_there() {
    let (mut s, coders, codes) = project();
    let all = pairs(&s, &codes["Loops"]);
    assert_eq!(all.len(), 6, "every two of four");
    // Two of them say the same as they do among all.
    let of_two = json!({"query": "agreement_pairs", "scope": {"kind": "all"},
        "coders": [coders[0], coders[2]], "code": codes["Loops"]});
    let QueryResult::AgreementPairs(two) = query(&s, of_two) else {
        panic!("no pairs");
    };
    let same = all
        .iter()
        .filter(|pair| [pair.a.as_str(), pair.b.as_str()] == [&coders[0], &coders[2]]);
    assert_eq!(two.pairs, same.cloned().collect::<Vec<_>>());

    let gone = [
        json!({"command": "merge_node", "from": codes["Never"], "into": codes["Loops"]}),
        json!({"command": "delete_node", "id": codes["Rare"]}),
    ];
    for (command, t) in gone.into_iter().zip(9_000..) {
        run(&mut s, t, command);
    }
    assert_eq!(
        pairs(&s, &codes["Never"]),
        pairs(&s, &codes["Loops"]),
        "merged"
    );
    for code in [json!(codes["Rare"]), json!("c_9999999999")] {
        let request = json!({"query": "agreement_pairs", "scope": {"kind": "all"}, "code": code});
        let why = s
            .query(&serde_json::from_value(request).unwrap())
            .unwrap_err();
        assert_eq!(why.code, ErrorCode::InvalidRequest, "{code}");
    }
}
