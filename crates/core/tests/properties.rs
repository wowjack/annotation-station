//! Property tests of coder files, the merge and commands (`crates/core/ARCHITECTURE.md`
//! §17). Documents are drawn from small pools of ids and stamps so that concurrent links,
//! cycles, ties and deletions are common.
//!
//! The milestone M2 exit check ran these with `PROPTEST_CASES=10000`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use annotation_station_core::combine::{NamedBundle, combine};
use annotation_station_core::command::Command;
use annotation_station_core::export::{ExportRequest, bundle};
use annotation_station_core::format::coder::{
    self, CodeSet, CodebookRegs, CoderDoc, Comment, NodeRegs, UnitRegs,
};
use annotation_station_core::format::json::canonical;
use annotation_station_core::ids::{
    CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId,
};
use annotation_station_core::merge::{Effective, StateFlag};
use annotation_station_core::model::{Color, NodeKind, Reg};
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use annotation_station_core::view::Scope;
use common::{UNITS, entropy, project_id};
use proptest::prelude::*;

const CODERS: [&str; 3] = ["ann-0001", "bob-0002", "cat-0003"];
const GROUPS: usize = 4;
const CODES: usize = 6;

fn group(i: usize) -> GroupId {
    GroupId::parse(&format!("g_{:010}", i + 1)).unwrap()
}

fn code(i: usize) -> CodeId {
    CodeId::parse(&format!("c_{:010}", i + 1)).unwrap()
}

fn node(i: usize) -> NodeId {
    if i < GROUPS {
        NodeId::Group(group(i))
    } else {
        NodeId::Code(code(i - GROUPS))
    }
}

fn all_nodes() -> Vec<NodeId> {
    (0..GROUPS + CODES).map(node).collect()
}

/// The original codebook and one other.
fn book(i: usize) -> CodebookId {
    if i == 0 {
        CodebookId::original()
    } else {
        CodebookId::parse("b_1111111111").unwrap()
    }
}

fn coder_id(i: usize) -> CoderId {
    CoderId::parse(CODERS[i]).unwrap()
}

fn reg<T: std::fmt::Debug + Clone>(
    value: impl Strategy<Value = T>,
) -> impl Strategy<Value = Reg<T>> {
    (1u64..30, value).prop_map(|(t, v)| Reg::new(t, v))
}

fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("A".to_owned()),
        Just("B".to_owned()),
        Just("Ünïcode".to_owned())
    ]
}

fn codes() -> impl Strategy<Value = CodeSet> {
    prop::sample::subsequence((0..CODES).map(code).collect::<Vec<_>>(), 0..3)
        .prop_map(|c| CodeSet(c.into_iter().collect()))
}

fn node_list() -> impl Strategy<Value = Vec<NodeId>> {
    prop::sample::subsequence(all_nodes(), 0..5).prop_shuffle()
}

fn color() -> impl Strategy<Value = Option<Color>> {
    prop_oneof![
        Just(None),
        Just(Some(Color::parse("#e5a50a").unwrap())),
        Just(Some(Color::parse("#1c71d8").unwrap()))
    ]
}

fn node_regs(id: NodeId) -> impl Strategy<Value = NodeRegs> {
    let is_group = id.as_group().is_some();
    (
        prop::option::of(reg(text())),
        prop::option::of(reg(text())),
        prop::option::of(reg(color())),
        prop::option::of(reg(prop::option::of((0..GROUPS).prop_map(group)))),
        prop::option::of(reg(any::<bool>())),
        prop::option::of(reg(prop::option::of((0..CODES).prop_map(code)))),
        prop::option::of(reg(node_list())),
    )
        .prop_map(
            move |(name, description, color, parent, deleted, merged_into, children)| NodeRegs {
                name,
                description,
                color,
                parent,
                deleted,
                merged_into: if is_group { None } else { merged_into },
                children: if is_group { children } else { None },
            },
        )
}

fn setup_with(page_size: u32) -> Setup {
    Setup {
        page_size,
        ..Setup::default_for(&["text".into()])
    }
}

fn setup() -> impl Strategy<Value = Setup> {
    (10u32..20).prop_map(setup_with)
}

fn comment_id() -> impl Strategy<Value = CommentId> {
    (1u8..6).prop_map(|n| CommentId::parse(&format!("m_000000000{n}")).unwrap())
}

fn unit_id() -> impl Strategy<Value = UnitId> {
    prop::sample::select(UNITS.to_vec()).prop_map(|u| UnitId::parse(u).unwrap())
}

/// A codebook's registers.
fn codebook_regs(i: usize) -> impl Strategy<Value = CodebookRegs> {
    let nodes = prop::collection::vec(
        (0..GROUPS + CODES).prop_flat_map(|i| (Just(node(i)), node_regs(node(i)))),
        0..8,
    )
    .prop_map(|entries| entries.into_iter().collect::<BTreeMap<_, _>>());
    let consensus = prop::collection::btree_map(unit_id(), reg(codes()), 0..3);
    (
        prop::option::of(reg(text())),
        prop::option::of(reg(any::<bool>())),
        prop::option::of(reg(node_list())),
        nodes,
        consensus,
    )
        .prop_map(
            move |(name, locked, root_children, nodes, consensus)| CodebookRegs {
                name,
                // Only the second codebook is made from another.
                from: (i == 1).then(|| Reg::new(3, vec![book(0)])),
                locked,
                root_children,
                nodes,
                consensus,
            },
        )
}

/// A valid document of coder `c`.
fn doc(c: usize) -> impl Strategy<Value = CoderDoc> {
    let units = prop::collection::btree_map(
        unit_id(),
        (
            prop::option::of(reg((0..2usize).prop_map(book))),
            prop::option::of(reg(codes())),
            prop::option::of(reg(any::<bool>())),
            prop::collection::btree_map(comment_id(), reg(text()), 0..3),
        )
            .prop_map(|(codebook, codes, discuss, comments)| UnitRegs {
                codebook,
                codes,
                discuss,
                note: None,
                comments: comments
                    .into_iter()
                    .map(|(id, r)| {
                        let comment = Comment {
                            text: r.v,
                            reply_to: None,
                            posted: r.t,
                            deleted: false,
                        };
                        (id, Reg::new(r.t, comment))
                    })
                    .collect(),
            }),
        0..4,
    );
    let codebooks = (
        prop::option::of(codebook_regs(0)),
        prop::option::of(codebook_regs(1)),
    )
        .prop_map(|(a, b)| {
            let mut out = BTreeMap::new();
            out.extend(a.map(|a| (book(0), a)));
            out.extend(b.map(|b| (book(1), b)));
            out
        });
    (
        reg(text()),
        prop::option::of(reg((0..2usize).prop_map(book))),
        units,
        prop::option::of(reg(setup())),
        codebooks,
    )
        .prop_map(move |(name, uses, units, setup, codebooks)| CoderDoc {
            project: project_id(),
            coder: coder_id(c),
            name,
            uses,
            units,
            setup,
            codebooks,
        })
}

/// The structural guarantees of the merge (§17): a forest of exactly the live nodes, and a
/// `resolve` that is idempotent and only ever yields live codes.
fn check_invariants(eff: &Effective) {
    let shown = eff.displayed();
    let shown_set: BTreeSet<&NodeId> = shown.iter().collect();
    assert_eq!(shown.len(), shown_set.len(), "a node is displayed twice");
    let live: BTreeSet<&NodeId> = eff
        .nodes
        .iter()
        .filter(|(_, n)| n.live)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(
        shown_set, live,
        "the displayed nodes are exactly the live ones"
    );
    for id in &shown {
        let n = &eff.nodes[id];
        match &n.displayed_parent {
            None => assert!(eff.roots.contains(id)),
            Some(g) => {
                let p = &eff.nodes[&NodeId::Group(g.clone())];
                assert!(p.live && p.children.contains(id));
            }
        }
    }
    for (c, r) in &eff.resolved {
        if let Some(r) = r {
            assert_eq!(eff.resolve(r), Some(r), "resolve is idempotent");
            let n = &eff.nodes[&NodeId::Code(r.clone())];
            assert!(
                n.live && !n.deleted && n.merged_into.is_none(),
                "{c} resolves to a live code"
            );
        } else {
            assert!(eff.nodes[&NodeId::Code(c.clone())].deleted);
        }
    }
    for state in eff.coders.values() {
        for set in state.codes.values() {
            assert!(!set.is_empty() && set.iter().all(|c| eff.is_live_code(c)));
        }
    }
}

fn session_with(files: &[(&str, &CoderDoc)]) -> Session {
    let mut s = common::open();
    for (name, doc) in files {
        let report = s.put_file(name, &coder::write(doc), 1);
        assert_eq!(
            report.status,
            annotation_station_core::session::FileStatus::Ok,
            "{:?}",
            report.detail
        );
    }
    s
}

/// Every register of a document by path, with its stamp and canonical value.
fn registers(doc: &CoderDoc) -> BTreeMap<String, (u64, String)> {
    let mut out = BTreeMap::new();
    let value = serde_json::to_value(doc.units.clone()).unwrap();
    fn add(out: &mut BTreeMap<String, (u64, String)>, prefix: &str, v: &serde_json::Value) {
        for (k, regs) in v.as_object().unwrap() {
            for (field, r) in regs.as_object().unwrap() {
                // A map of registers, such as the comments on a unit.
                let entries: Vec<(String, &serde_json::Value)> = if r.get("t").is_some() {
                    vec![(String::new(), r)]
                } else {
                    let map = r.as_object().unwrap();
                    map.iter().map(|(id, r)| (format!("/{id}"), r)).collect()
                };
                for (id, r) in entries {
                    out.insert(
                        format!("{prefix}/{k}/{field}{id}"),
                        (r["t"].as_u64().unwrap(), canonical(&r["v"])),
                    );
                }
            }
        }
    }
    add(&mut out, "units", &value);
    for (id, book) in &doc.codebooks {
        add(
            &mut out,
            &format!("{id}/nodes"),
            &serde_json::to_value(book.nodes.clone()).unwrap(),
        );
        let mut one = |name: &str, r: Option<(u64, String)>| {
            if let Some(r) = r {
                out.insert(format!("{id}/{name}"), r);
            }
        };
        one("name", book.name.as_ref().map(|r| (r.t, canonical(&r.v))));
        one("from", book.from.as_ref().map(|r| (r.t, canonical(&r.v))));
        one(
            "locked",
            book.locked.as_ref().map(|r| (r.t, canonical(&r.v))),
        );
        one(
            "root",
            book.root_children.as_ref().map(|r| (r.t, canonical(&r.v))),
        );
        for (k, r) in &book.consensus {
            out.insert(format!("{id}/consensus/{k}"), (r.t, canonical(&r.v)));
        }
    }
    out.insert("name".into(), (doc.name.t, canonical(&doc.name.v)));
    if let Some(r) = &doc.uses {
        out.insert("uses".into(), (r.t, canonical(&r.v)));
    }
    if let Some(r) = &doc.setup {
        out.insert("setup".into(), (r.t, canonical(&r.v)));
    }
    out
}

/// A command chosen by indices into whatever exists when it runs.
#[derive(Debug, Clone)]
enum Seed {
    Codes(u8, Vec<u8>, Vec<u8>),
    Comment(u8, bool),
    Discuss(u8, bool),
    Create(bool, Option<u8>),
    Edit(u8, Option<u8>),
    Move(u8, Option<u8>, Option<u8>),
    Delete(u8),
    Restore(u8),
    Merge(u8, u8),
    Unmerge(u8),
    Setup(u8),
    Consensus(u8, Vec<u8>),
    AcceptCoder(u8),
    AcceptUnanimous,
}

fn seed() -> impl Strategy<Value = Seed> {
    let i = any::<u8>;
    let list = || prop::collection::vec(any::<u8>(), 0..3);
    prop_oneof![
        (i(), list(), list()).prop_map(|(u, a, r)| Seed::Codes(u, a, r)),
        (i(), any::<bool>()).prop_map(|(u, b)| Seed::Comment(u, b)),
        (i(), any::<bool>()).prop_map(|(u, b)| Seed::Discuss(u, b)),
        (any::<bool>(), prop::option::of(i())).prop_map(|(g, p)| Seed::Create(g, p)),
        (i(), prop::option::of(i())).prop_map(|(n, c)| Seed::Edit(n, c)),
        (i(), prop::option::of(i()), prop::option::of(i()))
            .prop_map(|(n, p, b)| Seed::Move(n, p, b)),
        i().prop_map(Seed::Delete),
        i().prop_map(Seed::Restore),
        (i(), i()).prop_map(|(a, b)| Seed::Merge(a, b)),
        i().prop_map(Seed::Unmerge),
        i().prop_map(Seed::Setup),
        (i(), list()).prop_map(|(u, c)| Seed::Consensus(u, c)),
        i().prop_map(Seed::AcceptCoder),
        Just(Seed::AcceptUnanimous),
    ]
}

fn pick<T: Clone>(items: &[T], i: u8) -> Option<T> {
    (!items.is_empty()).then(|| items[i as usize % items.len()].clone())
}

/// Turns a seed into a command against the current state.
fn command_for(seed: &Seed, eff: &Effective) -> Option<Command> {
    let units: Vec<UnitId> = UNITS.iter().map(|u| UnitId::parse(u).unwrap()).collect();
    let all: Vec<NodeId> = eff.nodes.keys().cloned().chain(all_nodes()).collect();
    let live = eff.displayed();
    let groups: Vec<GroupId> = live.iter().filter_map(|n| n.as_group().cloned()).collect();
    let codes: Vec<CodeId> = all.iter().filter_map(|n| n.as_code().cloned()).collect();
    let many = |is: &[u8]| {
        is.iter()
            .filter_map(|i| pick(&codes, *i))
            .collect::<Vec<_>>()
    };
    Some(match seed {
        Seed::Codes(u, a, r) => Command::SetCodes {
            units: vec![pick(&units, *u)?],
            add: many(a),
            remove: many(r),
        },
        Seed::Comment(u, b) => Command::AddComment {
            unit: pick(&units, *u)?,
            text: if *b { "n".into() } else { "m".into() },
            reply_to: None,
        },
        Seed::Discuss(u, b) => Command::SetDiscuss {
            unit: pick(&units, *u)?,
            on: *b,
        },
        Seed::Create(g, p) => Command::CreateNode {
            kind: if *g { NodeKind::Group } else { NodeKind::Code },
            name: "New".into(),
            parent: p.and_then(|p| pick(&groups, p)),
            color: None,
            description: None,
        },
        Seed::Edit(n, c) => Command::EditNode {
            id: pick(&all, *n)?,
            name: Some("Edited".into()),
            description: None,
            color: c.map(|c| (c % 2 == 0).then(|| Color::parse("#2ec27e").unwrap())),
        },
        Seed::Move(n, p, b) => {
            let parent = p.and_then(|p| pick(&groups, p));
            let before = b.and_then(|b| pick(eff.children(parent.as_ref()), b));
            Command::MoveNode {
                id: pick(&live, *n)?,
                parent,
                before,
            }
        }
        Seed::Delete(n) => Command::DeleteNode {
            id: pick(&all, *n)?,
        },
        Seed::Restore(n) => Command::RestoreNode {
            id: pick(&all, *n)?,
        },
        Seed::Merge(a, b) => Command::MergeCode {
            from: pick(&codes, *a)?,
            into: pick(&codes, *b)?,
        },
        Seed::Unmerge(a) => Command::UnmergeCode {
            id: pick(&codes, *a)?,
        },
        Seed::Setup(n) => Command::PutSetup {
            setup: setup_with(10 + u32::from(*n)),
        },
        Seed::Consensus(u, c) => Command::SetConsensus {
            units: vec![pick(&units, *u)?],
            codes: many(c),
        },
        Seed::AcceptCoder(c) => Command::AcceptCoder {
            units,
            coder: pick(&eff.coders.keys().cloned().collect::<Vec<_>>(), *c)?,
        },
        Seed::AcceptUnanimous => Command::AcceptUnanimous {
            scope: Scope::All {},
        },
    })
}

fn cycle_flags(eff: &Effective) -> BTreeSet<StateFlag> {
    eff.flags
        .iter()
        .filter(|f| {
            matches!(
                f,
                StateFlag::ParentCycle { .. } | StateFlag::MergeCycle { .. }
            )
        })
        .cloned()
        .collect()
}

fn own_doc(s: &Session) -> CoderDoc {
    coder::parse(&s.own_file_bytes(), &s.project().project, s.dataset()).unwrap()
}

proptest! {
    #[test]
    fn join_is_commutative_associative_idempotent(a in doc(0), b in doc(0), c in doc(0)) {
        let ab = coder::join(&a, &b).unwrap();
        prop_assert_eq!(&ab, &coder::join(&b, &a).unwrap());
        prop_assert_eq!(coder::join(&ab, &c).unwrap(), coder::join(&a, &coder::join(&b, &c).unwrap()).unwrap());
        prop_assert_eq!(coder::join(&a, &a).unwrap(), a);
    }

    #[test]
    fn written_documents_parse_back_and_truncations_are_detected(d in doc(1), cut in any::<prop::sample::Index>()) {
        let bytes = coder::write(&d);
        let s = common::open();
        let parsed = coder::parse(&bytes, &project_id(), s.dataset()).unwrap();
        prop_assert_eq!(&parsed, &d);
        prop_assert_eq!(coder::write(&parsed), bytes.clone());
        // Every proper prefix is rejected, except the one lacking only the final newline,
        // which still holds the complete document.
        let end = cut.index(bytes.len() - 1);
        prop_assert!(coder::parse(&bytes[..end], &project_id(), s.dataset()).is_err());
    }

    #[test]
    fn the_merge_is_independent_of_order(a in doc(0), b in doc(1), c in doc(2)) {
        for i in 0..2 {
            let base = Effective::build(&[&a, &b, &c], &book(i));
            check_invariants(&base);
            prop_assert_eq!(&base, &Effective::build(&[&c, &a, &b], &book(i)));
            prop_assert_eq!(&base, &Effective::build(&[&b, &c, &a], &book(i)));
        }
    }

    #[test]
    fn duplicated_and_joined_files_change_nothing(a1 in doc(0), a2 in doc(0), b in doc(1)) {
        let split = session_with(&[("a1.json", &a1), ("b.json", &b), ("a2.json", &a2)]);
        let joined = coder::join(&a1, &a2).unwrap();
        let one = session_with(&[("b.json", &b), ("a.json", &joined)]);
        let twice = session_with(&[("a.json", &joined), ("b.json", &b), ("b copy.json", &b), ("a copy.json", &joined)]);
        prop_assert_eq!(split.effective(), one.effective());
        prop_assert_eq!(one.effective(), twice.effective());
    }

    #[test]
    fn exports_carry_the_whole_state(a in doc(0), b in doc(1), c in doc(2), copy in doc(1)) {
        let s = session_with(&[("a.json", &a), ("b.json", &b), ("c.json", &c), ("b copy.json", &copy)]);
        let export = |s: &Session, what: &str| {
            let request = serde_json::from_value(serde_json::json!({"export": what})).unwrap();
            s.export(&request).unwrap().bytes
        };
        // The bundle, opened as a project, shows the same state.
        let files = bundle::unpack(&export(&s, "bundle")).unwrap();
        let mut unpacked = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
        for f in &files[2..] {
            unpacked.put_file(f.path.strip_prefix("coders/").unwrap(), &f.bytes, 1);
        }
        prop_assert_eq!(unpacked.effective(), s.effective());

        // The codebook, imported into an empty project, is the same codebook.
        let file = export(&s, "codebook");
        let mut other = common::open();
        other.set_identity(Identity::New { name: "Me".into() }, 1, entropy(0)).unwrap();
        let import = Command::ImportCodebook { file: String::from_utf8(file.clone()).unwrap() };
        other.execute(import, 1, entropy(1)).unwrap();
        check_invariants(other.effective());
        prop_assert_eq!(export(&other, "codebook"), file);

        // One row per code of every coding and consensus, and the header.
        let eff = s.effective();
        let applied: usize = eff.coders.values().flat_map(|c| c.codes.values()).map(BTreeSet::len).sum::<usize>()
            + eff.consensus.values().map(|c| c.codes.len()).sum::<usize>();
        let rows = csv::ReaderBuilder::new().from_reader(&export(&s, "codes")[..]).into_records().map(Result::unwrap).count();
        prop_assert_eq!(rows, applied);
    }

    /// SPEC §9: a unit counts once for a group, so no total exceeds the units coded.
    #[test]
    fn no_summary_total_exceeds_the_units_coded(docs in (doc(0), doc(1))) {
        let s = session_with(&[("a.json", &docs.0), ("b.json", &docs.1)]);
        for coder in [&docs.0.coder, &docs.1.coder] {
            let query = serde_json::json!({
                "query": "summary", "scope": {"kind": "all"}, "source": coder.to_string(),
            });
            let Ok(QueryResult::Summary(summary)) = s.query(&serde_json::from_value(query).unwrap()) else {
                panic!("no summary");
            };
            prop_assert!(summary.coded <= summary.in_scope);
            for row in &summary.rows {
                prop_assert!(row.total <= summary.coded, "{row:?} of {}", summary.coded);
            }
            // The codebook panel counts the same, its own way.
            let Ok(QueryResult::Codebook(codebook)) = s.query(&Query::Codebook {}) else {
                panic!("no codebook");
            };
            let panel: Vec<usize> = codebook.tree.iter().map(|n| n.counts.get(coder).copied().unwrap_or(0)).collect();
            let totals: Vec<usize> = summary.rows.iter().map(|r| r.total).collect();
            prop_assert_eq!(panel, totals);
        }
    }

    #[test]
    fn put_file_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..400), d in doc(2), at in any::<prop::sample::Index>(), byte in any::<u8>()) {
        let mut s = common::open();
        s.put_file("x.json", &bytes, 1);
        let mut mutated = coder::write(&d);
        let i = at.index(mutated.len());
        mutated[i] = byte;
        s.put_file("y.json", &mutated, 1);
        check_invariants(s.effective());
    }

    /// Checked with the rows of `codes.csv`: every applied code with its name and groups.
    #[test]
    fn merging_two_copies_is_refused_or_keeps_every_coding(
        shared in doc(2),
        ann in prop::collection::vec(seed(), 1..6),
        bob in prop::collection::vec(seed(), 1..6),
    ) {
        let bytes = |s: &Session, request| s.export(&request).unwrap().bytes;
        let rows = |s: &Session| -> BTreeSet<String> {
            let csv = String::from_utf8(bytes(s, ExportRequest::Codes {})).unwrap();
            csv.lines().map(String::from).collect()
        };
        let copy = |name: &str, seeds: &[Seed], salt: u64| {
            let mut s = session_with(&[("cat-0003.json", &shared)]);
            s.set_identity(Identity::New { name: name.into() }, 100 + salt, entropy(salt)).unwrap();
            for (i, seed) in seeds.iter().enumerate() {
                if let Some(cmd) = command_for(seed, s.effective()) {
                    // Refused commands change nothing.
                    let _ = s.execute(cmd, 110 + salt, entropy(salt + 1 + i as u64));
                }
            }
            s
        };
        let (a, b) = (copy("Ann", &ann, 1000), copy("Bob", &bob, 2000));
        let (x, y) = (bytes(&a, ExportRequest::Bundle {}), bytes(&b, ExportRequest::Bundle {}));
        let merge = |x, y| combine(NamedBundle { name: "a", bytes: x }, NamedBundle { name: "b", bytes: y });
        let (there, back) = (merge(&x, &y), merge(&y, &x));
        prop_assert_eq!(there.is_ok(), back.is_ok());
        let Ok(merged) = there else { return Ok(()) };
        let files = bundle::unpack(&merged.file.bytes).unwrap();
        let mut s = Session::open(&files[0].bytes, &files[1].bytes).unwrap();
        for f in &files[2..] {
            s.put_file(&f.path, &f.bytes, 1);
        }
        check_invariants(s.effective());
        let all = rows(&s);
        let had: BTreeSet<String> = rows(&a).union(&rows(&b)).cloned().collect();
        // Only a code that one copy did not know can get a name, from the other.
        for row in had.difference(&all) {
            prop_assert!(row.contains("(unknown code)"), "{} is gone", row);
        }
        let count = |s: &Session| {
            let csv = String::from_utf8(bytes(s, ExportRequest::Codes {})).unwrap();
            let mut out: BTreeMap<String, usize> = BTreeMap::new();
            for line in csv.lines() {
                let of: Vec<&str> = line.split(',').take(2).collect();
                *out.entry(of.join(",")).or_default() += 1;
            }
            out
        };
        let (in_a, in_b) = (count(&a), count(&b));
        for (of, n) in count(&s) {
            prop_assert_eq!(Some(&n), in_a.get(&of).max(in_b.get(&of)), "codes of {}", of);
        }
    }

    #[test]
    fn commands_stamp_above_everything_seen_and_never_make_cycles(
        others in (doc(1), doc(2)),
        seeds in prop::collection::vec(seed(), 1..25),
    ) {
        let mut s = session_with(&[("b.json", &others.0), ("c.json", &others.1)]);
        s.set_identity(Identity::New { name: "Me".into() }, 100, entropy(0)).unwrap();
        for (i, seed) in seeds.iter().enumerate() {
            let Some(cmd) = command_for(seed, s.effective()) else { continue };
            let before = registers(&own_doc(&s));
            let clock = s.clock();
            let cycles = cycle_flags(s.effective());
            let old = s.effective().clone();
            let now = 100 + (i as u64 % 3); // a clock that barely moves: stamps must still rise
            let Ok(executed) = s.execute(cmd.clone(), now, entropy(i as u64 + 1)) else { continue };
            let after = registers(&own_doc(&s));
            for (path, reg) in &after {
                if before.get(path) != Some(reg) {
                    prop_assert!(reg.0 > clock, "{path} stamped {} after seeing {clock}", reg.0);
                }
            }
            prop_assert!(executed.affected == 0 || after != before);
            // A command never closes a cycle with a link it writes. (Restoring a node can
            // bring back a cycle that concurrent edits made before it was deleted.)
            let writes_links = matches!(
                cmd,
                Command::MoveNode { .. } | Command::MergeCode { .. } | Command::UnmergeCode { .. } | Command::CreateNode { .. }
            );
            if writes_links {
                prop_assert!(cycle_flags(s.effective()).is_subset(&cycles), "{cmd:?} made a cycle");
            }
            check_invariants(s.effective());
            if matches!(
                cmd,
                Command::SetConsensus { .. } | Command::AcceptCoder { .. } | Command::AcceptUnanimous { .. }
            ) {
                for (path, reg) in &after {
                    prop_assert!(
                        path.contains("/consensus/") || before.get(path) == Some(reg),
                        "{cmd:?} wrote {path}"
                    );
                }
                // A code defined in no file counts only while something uses it. Dropping its
                // last use, a consensus, can change what codes merged into it resolve to.
                let eff = s.effective();
                let same_resolution = old.resolved.iter().all(|(c, r)| eff.resolved.get(c) == Some(r));
                if same_resolution {
                    prop_assert_eq!(&eff.coders, &old.coders, "consensus changed a coding");
                    if let Command::AcceptUnanimous { .. } = &cmd {
                        for u in UNITS.map(|u| UnitId::parse(u).unwrap()) {
                            let sets: Vec<_> = old.coders.values().filter_map(|c| c.codes.get(&u)).collect();
                            let agreed = sets.len() >= 2 && sets.iter().all(|x| *x == sets[0]);
                            let expected = if agreed { Some(sets[0]) } else { old.consensus.get(&u).map(|c| &c.codes) };
                            prop_assert_eq!(eff.consensus.get(&u).map(|c| &c.codes), expected, "{}", u);
                        }
                    }
                }
            }
            if let Command::UnmergeCode { id } = &cmd {
                // Only codes whose merge chain ran through `id` change what they count as.
                for (c, r) in &s.effective().resolved {
                    if r.as_ref() != Some(id) {
                        prop_assert_eq!(old.resolved.get(c), Some(r), "unmerging {} changed {}", id, c);
                    }
                }
            }
            if let Command::MoveNode { id, parent, before } = &cmd {
                let eff = s.effective();
                // No other node moves, except those displayed beneath the moved one.
                let carried: BTreeSet<NodeId> = old.beneath(id).into_iter().collect();
                for (other, n) in &eff.nodes {
                    if other != id && n.live && !carried.contains(other) {
                        prop_assert_eq!(&n.displayed_parent, &old.nodes[other].displayed_parent, "moving {} moved {}", id, other);
                    }
                }
                prop_assert_eq!(&eff.node(id).unwrap().displayed_parent, parent);
                let siblings = eff.children(parent.as_ref());
                let at = siblings.iter().position(|n| n == id).unwrap();
                match before {
                    Some(b) => prop_assert_eq!(siblings.get(at + 1), Some(b)),
                    None => prop_assert_eq!(at + 1, siblings.len()),
                }
            }
        }
    }
}
