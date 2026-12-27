//! Property tests of coder files, the merge and commands (`crates/core/ARCHITECTURE.md`
//! §17). Documents are drawn from small pools of ids and stamps so that concurrent links,
//! cycles, ties and deletions are common.
//!
//! The milestone M2 exit check ran these with `PROPTEST_CASES=10000`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use annotation_station_core::command::{Command, Work};
use annotation_station_core::export::bundle;
use annotation_station_core::format::coder::{
    self, CodeSet, CodebookRegs, CoderDoc, Coding, Comment, LeftOutRegs, NodeRegs, NoticedRegs,
    RowVersion, UnitRegs,
};
use annotation_station_core::ids::{
    BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, UnitId,
};
use annotation_station_core::merge::{Effective, Out, StateFlag};
use annotation_station_core::model::{Color, NodeKind, Reg};
use annotation_station_core::project::Project;
use annotation_station_core::query::{Query, QueryResult};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use annotation_station_core::view::Scope;
use common::{Pool, UNITS, batch, batch_id, entropy, project_from, project_id};
use proptest::prelude::*;
use serde_json::Value;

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

/// Which units each batch of the project has: `u3` is in both, with different values.
const BATCHES: [&[&str]; 2] = [&["u1", "u2", "u3"], &["u3", "u4"]];

fn project() -> Project {
    let batches = BATCHES.iter().zip(1..).map(|(units, n)| {
        let rows = units
            .iter()
            .map(|u| ((*u).to_owned(), vec![format!("{u} in {n}")]));
        batch(n, &["text"], rows)
    });
    project_from(batches.collect())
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

/// Codes, none of them where nothing applies, or nothing at all.
fn coding() -> impl Strategy<Value = Coding> {
    let codes = prop::sample::subsequence((0..CODES).map(code).collect::<Vec<_>>(), 0..3);
    prop::option::weighted(0.8, codes.prop_map(|c| CodeSet(c.into_iter().collect())))
}

/// A register of a stamp no later than its own, or of 0.
fn earlier() -> impl Strategy<Value = Reg<u64>> {
    (1u64..30).prop_flat_map(|t| (0..=t).prop_map(move |v| Reg::new(t, v)))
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
    let into = if is_group {
        0..GROUPS
    } else {
        GROUPS..GROUPS + CODES
    };
    (
        prop::option::of(reg((0..CODERS.len()).prop_map(coder_id))),
        prop::option::of(reg(text())),
        prop::option::of(reg(text())),
        prop::option::of(reg(color())),
        prop::option::of(reg(prop::option::of((0..GROUPS).prop_map(group)))),
        prop::option::of(reg(any::<bool>())),
        prop::option::of(reg(prop::option::of(into.prop_map(node)))),
        prop::option::of(reg(node_list())),
    )
        .prop_map(
            move |(made, name, description, color, parent, deleted, merged_into, children)| {
                NodeRegs {
                    made,
                    name,
                    description,
                    color,
                    parent,
                    deleted,
                    merged_into,
                    children: children.filter(|_| is_group),
                }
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

/// Comment ids are unique in a file, so those on the `on`th thing are its own.
fn comment_id(on: usize) -> impl Strategy<Value = CommentId> {
    (1u8..6).prop_map(move |n| CommentId::parse(&format!("m_{on:09}{n}")).unwrap())
}

/// Comments on the `on`th thing: the units, then the nodes.
fn comments(on: usize) -> impl Strategy<Value = BTreeMap<CommentId, Reg<Comment>>> {
    let comment = reg(text()).prop_map(|r| {
        let comment = Comment {
            text: r.v,
            reply_to: None,
            posted: r.t,
            deleted: false,
        };
        Reg::new(r.t, comment)
    });
    prop::collection::btree_map(comment_id(on), comment, 0..3)
}

fn unit_id() -> impl Strategy<Value = UnitId> {
    prop::sample::select(UNITS.to_vec()).prop_map(common::unit)
}

/// A unit and a batch that has it.
fn unit_in_batch() -> impl Strategy<Value = (UnitId, BatchId)> {
    let pairs = (1..).zip(BATCHES);
    let pairs = pairs.flat_map(|(n, units)| units.iter().map(move |u| (*u, n)));
    prop::sample::select(pairs.collect::<Vec<_>>())
        .prop_map(|(u, n)| (common::unit(u), batch_id(n)))
}

fn left_out() -> impl Strategy<Value = LeftOutRegs> {
    (
        prop::option::of(earlier()),
        prop::collection::btree_map(unit_id(), earlier(), 0..3),
        prop::collection::btree_map(
            (0..UNITS.len() + GROUPS + CODES).prop_flat_map(comment_id),
            earlier(),
            0..4,
        ),
    )
        .prop_map(|(all, units, comments)| LeftOutRegs {
            all,
            units,
            comments,
        })
}

fn noticed() -> impl Strategy<Value = NoticedRegs> {
    let stamp = || {
        let reg = (1u64..30).prop_flat_map(|t| (1..=t).prop_map(move |v| Reg::new(t, v)));
        prop::option::of(reg)
    };
    (stamp(), stamp(), stamp(), stamp(), stamp()).prop_map(
        |(deleted, description, made, merged_into, name)| NoticedRegs {
            deleted,
            description,
            made,
            merged_into,
            name,
        },
    )
}

/// A codebook's registers.
fn codebook_regs(i: usize) -> impl Strategy<Value = CodebookRegs> {
    let nodes = prop::collection::vec(
        (0..GROUPS + CODES).prop_flat_map(|i| (Just(node(i)), node_regs(node(i)))),
        0..8,
    )
    .prop_map(|entries| entries.into_iter().collect::<BTreeMap<_, _>>());
    let consensus = prop::collection::btree_map(unit_id(), reg(coding()), 0..3);
    (
        prop::option::of(reg(text())),
        prop::option::of(reg(any::<bool>())),
        prop::option::of(reg(any::<bool>())),
        prop::option::of(reg(node_list())),
        nodes,
        consensus,
    )
        .prop_map(
            move |(name, deleted, locked, root_children, nodes, consensus)| CodebookRegs {
                name,
                // Only the second codebook is made from another, and can be deleted.
                from: (i == 1).then(|| Reg::new(3, vec![book(0)])),
                deleted: deleted.filter(|_| i == 1),
                locked,
                root_children,
                nodes,
                consensus,
            },
        )
}

/// A valid document of coder `c`.
fn doc(c: usize) -> impl Strategy<Value = CoderDoc> {
    let unit_regs = |on: usize| {
        (
            prop::option::of(reg(any::<bool>())),
            prop::option::of(reg((0..2usize).prop_map(book))),
            prop::option::of(reg(coding())),
            comments(on),
            prop::option::of(reg(any::<bool>())),
        )
            .prop_map(|(checked, codebook, codes, comments, discuss)| UnitRegs {
                checked,
                codebook,
                codes,
                comments,
                discuss,
                noticed: None,
            })
    };
    let units =
        (0..UNITS.len()).prop_flat_map(move |i| (Just(common::unit(UNITS[i])), unit_regs(i)));
    let units = prop::collection::vec(units, 0..4)
        .prop_map(|units| units.into_iter().collect::<BTreeMap<_, _>>());
    let units = (units, prop::option::of(reg(unit_in_batch()))).prop_map(|(mut units, noticed)| {
        if let Some(Reg {
            t,
            v: (unit, batch),
        }) = noticed
        {
            units.entry(unit).or_default().noticed = Some(Reg::new(t, batch));
        }
        units
    });
    let nodes = 0..GROUPS + CODES;
    let commented = (nodes.clone()).prop_flat_map(|i| (Just(node(i)), comments(UNITS.len() + i)));
    let on_nodes = (
        prop::collection::vec(commented, 0..3)
            .prop_map(|on| on.into_iter().collect::<BTreeMap<_, _>>()),
        prop::collection::btree_map(nodes.prop_map(node), noticed(), 0..3),
    );
    let row = (unit_in_batch(), any::<bool>()).prop_flat_map(|((unit, batch), counts)| {
        let version = RowVersion { batch, counts };
        (Just(unit), reg(Just(version)))
    });
    let decided = (
        prop::option::of(reg(any::<bool>())),
        prop::collection::vec(row, 0..3).prop_map(|rows| rows.into_iter().collect()),
        prop::collection::btree_map((1u64..3).prop_map(batch_id), reg(any::<bool>()), 0..2),
        prop::collection::btree_map((0..CODERS.len()).prop_map(coder_id), left_out(), 0..3),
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
        on_nodes,
        prop::option::of(reg(setup())),
        decided,
        codebooks,
    )
        .prop_map(
            move |(name, uses, units, (code_comments, noticed), setup, decided, codebooks)| {
                let (independent, rows, batches, left_out) = decided;
                CoderDoc {
                    project: project_id(),
                    coder: coder_id(c),
                    name,
                    uses,
                    units,
                    code_comments,
                    noticed,
                    setup,
                    independent,
                    rows,
                    batches,
                    left_out,
                    codebooks,
                }
            },
        )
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
            assert!(set.iter().all(|c| eff.is_live_code(c)));
        }
    }
}

/// The project with these documents; two of one coder are joined.
fn session_with(docs: &[&CoderDoc]) -> Session {
    let mut pool = Pool::default();
    for doc in docs {
        let known = pool.0.remove(&doc.coder);
        let joined = known.map_or_else(|| (*doc).clone(), |k| coder::join(&k, doc).unwrap());
        pool.0.insert(doc.coder.clone(), joined);
    }
    let mut s = Session::new(project(), 1);
    pool.load(&mut s, 1);
    s
}

/// Every register of a document by its path in the file.
fn registers(doc: &CoderDoc) -> BTreeMap<String, (u64, Value)> {
    fn walk(path: &str, value: &Value, out: &mut BTreeMap<String, (u64, Value)>) {
        let Some(members) = value.as_object() else {
            return;
        };
        match (members.get("t").and_then(Value::as_u64), members.get("v")) {
            (Some(t), Some(v)) => drop(out.insert(path.to_owned(), (t, v.clone()))),
            _ => (members.iter()).for_each(|(k, v)| walk(&format!("{path}/{k}"), v, out)),
        }
    }
    let mut out = BTreeMap::new();
    walk(
        "",
        &serde_json::from_slice(&coder::write(doc)).unwrap(),
        &mut out,
    );
    out
}

/// A command chosen by indices into whatever exists when it runs.
#[derive(Debug, Clone)]
enum Seed {
    Codes(u8, Vec<u8>, Vec<u8>),
    NothingApplies(Vec<u8>, bool),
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
    Consensus(u8, Option<Vec<u8>>),
    AcceptCoder(u8),
    AcceptUnanimous,
    /// What kind of work, whose, which, and whether out or back.
    LeaveOut(u8, u8, Vec<u8>, bool),
    /// What to do with a codebook as a whole, and which.
    Book(u8, u8),
}

fn seed() -> impl Strategy<Value = Seed> {
    let i = any::<u8>;
    let list = || prop::collection::vec(any::<u8>(), 0..3);
    prop_oneof![
        (i(), list(), list()).prop_map(|(u, a, r)| Seed::Codes(u, a, r)),
        (list(), any::<bool>()).prop_map(|(u, on)| Seed::NothingApplies(u, on)),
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
        (i(), prop::option::weighted(0.8, list())).prop_map(|(u, c)| Seed::Consensus(u, c)),
        i().prop_map(Seed::AcceptCoder),
        Just(Seed::AcceptUnanimous),
        (i(), i(), list(), any::<bool>()).prop_map(|(k, c, w, out)| Seed::LeaveOut(k, c, w, out)),
        (i(), i()).prop_map(|(what, which)| Seed::Book(what, which)),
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
        Seed::NothingApplies(u, on) => Command::SetNothingApplies {
            units: u.iter().filter_map(|i| pick(&units, *i)).collect(),
            on: *on,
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
        Seed::Merge(a, b) => {
            let from = pick(&all, *a)?;
            let same = all.iter().filter(|id| id.kind() == from.kind());
            let into = pick(&same.cloned().collect::<Vec<_>>(), *b)?;
            Command::MergeNode { from, into }
        }
        Seed::Unmerge(a) => {
            let merged: Vec<NodeId> = eff.merged.keys().cloned().collect();
            Command::UnmergeNode {
                id: pick(&merged, *a).or_else(|| pick(&all, *a))?,
            }
        }
        Seed::Setup(n) => Command::PutSetup {
            setup: setup_with(10 + u32::from(*n)),
        },
        Seed::Consensus(u, c) => Command::SetConsensus {
            units: vec![pick(&units, *u)?],
            codes: c.as_ref().map(|c| many(c)),
        },
        Seed::AcceptCoder(c) => Command::AcceptCoder {
            units,
            coder: pick(&eff.coders.keys().cloned().collect::<Vec<_>>(), *c)?,
        },
        Seed::AcceptUnanimous => Command::AcceptUnanimous {
            scope: Scope::All {},
        },
        Seed::LeaveOut(kind, coder, which, out) => {
            let coder = pick(&eff.coders.keys().cloned().collect::<Vec<_>>(), *coder)?;
            let units = which.iter().filter_map(|i| pick(&units, *i)).collect();
            let what = match kind % 5 {
                0 => Work::Coder { coder },
                1 => Work::Codings { coder, units },
                2 => {
                    let state = &eff.coders[&coder];
                    let on = state.comments.values().chain(state.code_comments.values());
                    let there: Vec<_> = on.flat_map(|c| c.keys().cloned()).collect();
                    let comments = which.iter().filter_map(|i| pick(&there, *i)).collect();
                    Work::Comments { coder, comments }
                }
                3 => Work::Units { units },
                _ => Work::Batch {
                    batch: batch_id(1 + which.len() as u64 % 2),
                },
            };
            if *out {
                Command::LeaveOut { what }
            } else {
                Command::BringBack { what }
            }
        }
        Seed::Book(what, which) => {
            let there: Vec<CodebookId> = eff.books.keys().cloned().collect();
            let codebook = pick(&there, *which)?;
            let name = "Round".to_owned();
            match what % 6 {
                0 => Command::CreateCodebook {
                    name,
                    from: Some(codebook),
                },
                1 => Command::RenameCodebook { codebook, name },
                2 => Command::LockCodebook {
                    codebook,
                    locked: what % 4 < 2,
                },
                3 => Command::DeleteCodebook { codebook },
                4 => Command::RestoreCodebook { codebook },
                _ => Command::UseCodebook { codebook },
            }
        }
    })
}

/// How each piece of `what` is left out now, `None` for one that counts.
fn outs(s: &Session, what: &Work) -> Vec<Option<Out>> {
    let doc = |coder: &CoderId| s.project().coders[coder].clone();
    let left_out = |coder: &CoderId| s.effective().coders[coder].left_out.clone();
    let on_units = |coder: &CoderId, units: Vec<UnitId>| {
        let said = |u: &UnitId| {
            doc(coder)
                .units
                .get(u)
                .map_or(vec![], |r| r.sayings().collect())
        };
        let mut outs = Vec::new();
        for u in &units {
            outs.extend(said(u).into_iter().map(|t| left_out(coder).on_unit(u, t)));
        }
        outs
    };
    let comments = |coder: &CoderId, which: &dyn Fn(&CommentId) -> bool| {
        let doc = doc(coder);
        let there = doc.comments().filter(|(id, c)| !c.v.deleted && which(id));
        there
            .map(|(id, c)| left_out(coder).comment(id, c.t))
            .collect::<Vec<_>>()
    };
    let alone = |counts: bool| {
        let by = coder_id(0);
        (!counts).then_some(Out::Alone(annotation_station_core::merge::Decision {
            t: 1,
            by,
        }))
    };
    match what {
        Work::Coder { coder } => {
            let mut all = on_units(coder, doc(coder).units.into_keys().collect());
            all.extend(comments(coder, &|_| true));
            all
        }
        Work::Codings { coder, units } => on_units(coder, units.clone()),
        Work::Comments {
            coder,
            comments: ids,
        } => comments(coder, &|id| ids.contains(id)),
        Work::Units { units } => {
            let there = |u: &UnitId| alone(s.dataset().unit(u).is_some());
            units.iter().map(there).collect()
        }
        Work::Batch { batch } => {
            vec![alone(
                s.rulings().counts(s.project().data.batch(batch).unwrap()),
            )]
        }
    }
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
    s.own_document().unwrap().clone()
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
        let data = project().data;
        let parsed = coder::parse(&bytes, &project_id(), &data).unwrap();
        prop_assert_eq!(&parsed, &d);
        prop_assert_eq!(coder::write(&parsed), bytes.clone());
        // Every proper prefix is rejected, except the one lacking only the final newline,
        // which still holds the complete document.
        let end = cut.index(bytes.len() - 1);
        prop_assert!(coder::parse(&bytes[..end], &project_id(), &data).is_err());
    }

    #[test]
    fn the_merge_is_independent_of_order(a in doc(0), b in doc(1), c in doc(2)) {
        let absent = BTreeSet::from([common::unit("u2")]);
        for i in 0..2 {
            let base = Effective::build(&[&a, &b, &c], &book(i), &absent);
            check_invariants(&base);
            prop_assert_eq!(&base, &Effective::build(&[&c, &a, &b], &book(i), &absent));
            prop_assert_eq!(&base, &Effective::build(&[&b, &c, &a], &book(i), &absent));
        }
    }

    #[test]
    fn exports_carry_the_whole_state(a in doc(0), b in doc(1), c in doc(2), copy in doc(1)) {
        let s = session_with(&[&a, &b, &c, &copy]);
        let export = |s: &Session, what: &str| {
            let json = if what == "bundle" { common::bundle_at(1) } else { serde_json::json!({"export": what}) };
            s.export(&serde_json::from_value(json).unwrap()).unwrap().bytes
        };
        // The bundle, opened as a project, shows the same state.
        let project = bundle::unpack(&export(&s, "bundle")).unwrap().project;
        prop_assert_eq!(&project, s.project());
        let unpacked = Session::new(project, 1);
        prop_assert_eq!(unpacked.effective(), s.effective());

        // The codebook, imported into an empty project, is the same codebook.
        let file = export(&s, "codebook");
        let mut other = common::open();
        other.set_identity(Identity::New { name: "Me".into() }, 1, entropy(0)).unwrap();
        let import = Command::ImportCodebook { file: String::from_utf8(file.clone()).unwrap() };
        other.execute(import, 1, entropy(1)).unwrap();
        check_invariants(other.effective());
        prop_assert_eq!(export(&other, "codebook"), file);

        // One row per code of every coding and consensus, or one where nothing applies.
        let eff = s.effective();
        let sets = eff.coders.values().flat_map(|c| c.codes.values()).chain(eff.consensus.values().map(|c| &c.codes));
        let applied: usize = sets.map(|codes| codes.len().max(1)).sum();
        let rows = csv::ReaderBuilder::new().from_reader(&export(&s, "codes")[..]).into_records().map(Result::unwrap).count();
        prop_assert_eq!(rows, applied);
    }

    /// SPEC §9: a unit counts once for a group, so no total exceeds the units coded.
    #[test]
    fn no_summary_total_exceeds_the_units_coded(docs in (doc(0), doc(1))) {
        let s = session_with(&[&docs.0, &docs.1]);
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
            let counts = codebook.tree.iter().map(|n| &n.counts).chain([&codebook.nothing_applies]);
            let panel: Vec<usize> = counts.map(|n| n.get(coder).copied().unwrap_or(0)).collect();
            let totals: Vec<usize> = summary.rows.iter().map(|r| r.total).collect();
            prop_assert_eq!(panel, totals);
        }
    }

    #[test]
    fn damaged_coder_files_never_panic(d in doc(2), at in any::<prop::sample::Index>(), byte in any::<u8>()) {
        let mut files = session_with(&[&d]).project().files();
        let bytes = &mut files.last_mut().unwrap().bytes;
        let i = at.index(bytes.len());
        bytes[i] = byte;
        if let Ok(s) = Session::open(&files, 1) {
            check_invariants(s.effective());
        }
    }

    #[test]
    fn commands_stamp_above_everything_seen_and_never_make_cycles(
        others in (doc(1), doc(2)),
        seeds in prop::collection::vec(seed(), 1..25),
    ) {
        let mut s = session_with(&[&others.0, &others.1]);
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
                // The nodes of a copied codebook keep the stamps they had.
                let copied = matches!(cmd, Command::CreateCodebook { .. })
                    && (path.contains("/nodes/") || path.ends_with("/root_children"));
                if before.get(path) != Some(reg) && !copied {
                    prop_assert!(reg.0 > clock, "{path} stamped {} after seeing {clock}", reg.0);
                }
            }
            prop_assert!(executed.affected == 0 || after != before);
            // A command never closes a cycle with a link it writes. (Restoring a node can
            // bring back a cycle that concurrent edits made before it was deleted.)
            let writes_links = matches!(
                cmd,
                Command::MoveNode { .. } | Command::MergeNode { .. } | Command::UnmergeNode { .. } | Command::CreateNode { .. }
            );
            if writes_links {
                prop_assert!(cycle_flags(s.effective()).is_subset(&cycles), "{cmd:?} made a cycle");
            }
            check_invariants(s.effective());
            // Unlocking can: it brings back what was changed after the lock.
            if let Command::DeleteCodebook { .. } | Command::RestoreCodebook { .. } | Command::LockCodebook { locked: true, .. } = &cmd {
                prop_assert_eq!(&s.effective().coders, &old.coders, "{:?} changed a coding", cmd);
                prop_assert!(!s.effective().books[&book(0)].deleted());
            }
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
                        for u in s.dataset().units().iter().map(|u| u.id.clone()) {
                            let sets: Vec<_> = old.coders.values().filter_map(|c| c.codes.get(&u)).collect();
                            let agreed = sets.len() >= 2 && sets.iter().all(|x| *x == sets[0]);
                            let expected = if agreed { Some(sets[0]) } else { old.consensus.get(&u).map(|c| &c.codes) };
                            prop_assert_eq!(eff.consensus.get(&u).map(|c| &c.codes), expected, "{}", u);
                        }
                    }
                }
            }
            if let Command::LeaveOut { what } | Command::BringBack { what } = &cmd {
                prop_assert_eq!(&s.effective().nodes, &old.nodes);
                for out in outs(&s, what) {
                    match (&cmd, what) {
                        (Command::LeaveOut { .. }, _) => prop_assert!(out.is_some()),
                        // Something can still be left out by itself, too.
                        (_, Work::Coder { .. }) => prop_assert!(!matches!(out, Some(Out::WithAll(_)))),
                        _ => prop_assert!(!matches!(out, Some(Out::Alone(_)))),
                    }
                }
            }
            if let Command::MergeNode { from, into } = &cmd {
                let eff = s.effective();
                let (place, inside) = (&old.nodes[from].displayed_parent, old.beneath(from).contains(into));
                // What is in a group goes along with it, and a group inside it takes its place.
                for (other, n) in eff.nodes.iter().filter(|(_, n)| n.live) {
                    let was = &old.nodes[other].displayed_parent;
                    let expected = match was.clone().map(NodeId::Group) {
                        _ if other == into && inside => place.clone(),
                        Some(group) if &group == from => into.as_group().cloned(),
                        _ => was.clone(),
                    };
                    prop_assert_eq!(&n.displayed_parent, &expected, "merging {} into {} moved {}", from, into, other);
                }
                let both = old.nodes[into].children.iter().chain(&old.nodes[from].children);
                let together: Vec<_> = both.filter(|id| ![from, into].contains(id)).cloned().collect();
                prop_assert_eq!(&eff.nodes[into].children, &together);
                if place.as_ref() != into.as_group() {
                    let there = old.children(place.as_ref()).iter();
                    let swapped = there.filter_map(|id| if id != from { Some(id) } else { inside.then_some(into) });
                    prop_assert_eq!(eff.children(place.as_ref()).iter().collect::<Vec<_>>(), swapped.collect::<Vec<_>>());
                }
            }
            if let Command::UnmergeNode { id } = &cmd {
                let eff = s.effective();
                // Only codes whose merge chain ran through `id` change what they count as.
                for (c, r) in &eff.resolved {
                    if r.clone().map(NodeId::Code).as_ref() != Some(id) {
                        prop_assert_eq!(old.resolved.get(c), Some(r), "unmerging {} changed {}", id, c);
                    }
                }
                // Only what was put into it, or into what is merged into it, goes back to it.
                for (other, n) in eff.nodes.iter().filter(|(other, n)| n.live && *other != id) {
                    if n.displayed_parent.clone().map(NodeId::Group).as_ref() != Some(id) {
                        prop_assert_eq!(&n.displayed_parent, &old.nodes[other].displayed_parent, "unmerging {} moved {}", id, other);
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
