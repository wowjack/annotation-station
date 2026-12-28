//! Property tests of coder files, the merge and commands (`crates/core/ARCHITECTURE.md`
//! §17). Documents are drawn from small pools of ids and stamps so that concurrent links,
//! cycles, ties and deletions are common.
//!
//! The milestone M2 exit check ran these with `PROPTEST_CASES=10000`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use annotation_station_core::codebooks::Part;
use annotation_station_core::command::{Command, Work};
use annotation_station_core::export::bundle;
use annotation_station_core::format::coder::{
    self, CodeSet, CodebookRegs, CoderDoc, Coding, Comment, CommentedOn, LeftOutRegs, NodeRegs,
    NoticedRegs, RowVersion, UnitRegs,
};
use annotation_station_core::ids::{BatchId, CodeId, CoderId, CommentId, NodeId, UnitId};
use annotation_station_core::incoming::{
    About, Act, BookPart, Choice, Decisions, Incoming, Note, SetupPart, Which,
};
use annotation_station_core::merge::{Effective, LeftOut, Out, StateFlag, coding_codebook};
use annotation_station_core::model::{Color, CopyNumber, Reg, Stamp};
use annotation_station_core::query::{CodeNews, PageUnit, Query, QueryResult, Show};
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use annotation_station_core::view::{Filter, Order, Scope, View, Who};
use common::merging::{
    assert_alike, assert_eq_told, assert_nothing, assert_same, assert_shown, decide, decided, file,
    finish, incoming, listed, nodes, once_upon_a_time, take_in,
};
use common::random::{
    BATCHES, CODES, GROUPS, all_nodes, book, code, command_for, group, node, project, seed,
    setup_with,
};
use common::{Pool, UNITS, batch_id, entropy, project_id, registers};
use proptest::prelude::*;

const CODERS: [&str; 3] = ["ann-0001", "bob-0002", "cat-0003"];
fn coder_id(i: usize) -> CoderId {
    CoderId::parse(CODERS[i]).unwrap()
}

/// Now and then, a register was written in another copy than the first.
fn reg<T: std::fmt::Debug + Clone>(
    value: impl Strategy<Value = T>,
) -> impl Strategy<Value = Reg<T>> {
    let copy = prop_oneof![9 => Just(0), 1 => Just(100_000_001)];
    (1u64..30, copy, value).prop_map(|(t, copy, v)| {
        let copy = CopyNumber::try_from(copy).unwrap();
        Stamp { t, copy }.reg(v)
    })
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

fn setup() -> impl Strategy<Value = Setup> {
    (10u32..20).prop_map(setup_with)
}

/// Comment ids are unique in a project, so those of coder `c` on the `on`th thing are its own.
fn comment_id(c: usize, on: usize) -> impl Strategy<Value = CommentId> {
    (1u8..6).prop_map(move |n| CommentId::parse(&format!("m_{c}{on:08}{n}")).unwrap())
}

/// Comments of coder `c` on the `on`th thing: the units, then the nodes.
fn comments(c: usize, on: usize) -> impl Strategy<Value = BTreeMap<CommentId, Reg<Comment>>> {
    let comment = reg(text()).prop_map(|r| {
        let at = r.stamp();
        at.reg(Comment {
            text: r.v,
            reply_to: None,
            posted: at.t,
            deleted: false,
        })
    });
    prop::collection::btree_map(comment_id(c, on), comment, 0..3)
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

/// What of coder `c` is left out.
fn left_out(c: usize) -> impl Strategy<Value = LeftOutRegs> {
    (
        prop::option::of(earlier()),
        prop::collection::btree_map(unit_id(), earlier(), 0..3),
        prop::collection::btree_map(
            (0..UNITS.len() + GROUPS + CODES).prop_flat_map(move |on| comment_id(c, on)),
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

/// A register of a stamp no later than its own.
fn noticed_at() -> impl Strategy<Value = Reg<u64>> {
    (1u64..30).prop_flat_map(|t| (1..=t).prop_map(move |v| Reg::new(t, v)))
}

fn noticed() -> impl Strategy<Value = NoticedRegs> {
    let stamp = || prop::option::of(noticed_at());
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

/// A valid document of coder `c`. Several in one test would not fit on the stack.
fn doc(c: usize) -> BoxedStrategy<CoderDoc> {
    let unit_regs = move |on: usize| {
        (
            prop::option::of(reg(any::<bool>())),
            prop::option::of(reg(coding())),
            comments(c, on),
            prop::option::of(reg(any::<bool>())),
        )
            .prop_map(|(checked, codes, comments, discuss)| UnitRegs {
                checked,
                // It is written with the codes, so what was written at one time has only one.
                codebook: codes.as_ref().and_then(|codes| {
                    let at = codes.stamp();
                    let codebook = [None, Some(book(0)), Some(book(1))][at.t as usize % 3].clone();
                    codebook.map(|codebook| at.reg(codebook))
                }),
                coded: codes.as_ref().and_then(|codes| {
                    let at = codes.stamp();
                    (at.t % 5 > 2).then(|| at.reg(at.t - 2))
                }),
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
        if let Some(noticed) = noticed {
            let at = noticed.stamp();
            let (unit, batch) = noticed.v;
            units.entry(unit).or_default().noticed = Some(at.reg(batch));
        }
        units
    });
    let nodes = 0..GROUPS + CODES;
    let commented = nodes.prop_flat_map(move |i| (Just(node(i)), comments(c, UNITS.len() + i)));
    let on_nodes = (
        prop::collection::vec(commented, 0..3)
            .prop_map(|on| on.into_iter().collect::<BTreeMap<_, _>>()),
        prop::collection::btree_map((0..CODES).prop_map(code), noticed(), 0..3),
    );
    let row = (unit_in_batch(), any::<bool>()).prop_flat_map(|((unit, batch), counts)| {
        let version = RowVersion { batch, counts };
        (Just(unit), reg(Just(version)))
    });
    let of = |c| (Just(coder_id(c)), left_out(c));
    let decided = (
        prop::option::of(reg(any::<bool>())),
        prop::collection::vec(row, 0..3).prop_map(|rows| rows.into_iter().collect()),
        prop::collection::btree_map((1u64..3).prop_map(batch_id), reg(any::<bool>()), 0..2),
        prop::collection::vec((0..CODERS.len()).prop_flat_map(of), 0..3)
            .prop_map(|out| out.into_iter().collect::<BTreeMap<_, _>>()),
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
        // What was replaced since can have been later than what there is.
        prop::option::of(0u64..10),
    )
        .prop_map(
            move |(name, uses, units, on_nodes, setup, decided, codebooks, more)| {
                let (code_comments, noticed) = on_nodes;
                let (independent, rows, batches, left_out) = decided;
                let mut doc = CoderDoc {
                    project: project_id(),
                    coder: coder_id(c),
                    name,
                    uses,
                    copies: BTreeMap::new(),
                    units,
                    code_comments,
                    noticed,
                    setup,
                    independent,
                    rows,
                    batches,
                    left_out,
                    codebooks,
                };
                let mut copies = BTreeMap::new();
                for reg in registers(&doc).values() {
                    let until: &mut u64 = copies.entry(reg.c).or_default();
                    *until = reg.t.max(*until);
                }
                let several = copies.keys().any(|c| *c != CopyNumber::FIRST);
                if several || more.is_some() {
                    let more = more.unwrap_or(0);
                    copies.values_mut().for_each(|until| *until += more);
                    doc.copies = copies;
                }
                doc
            },
        )
        .boxed()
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
fn session_with(docs: &[CoderDoc]) -> Session {
    let mut pool = Pool::default();
    for doc in docs {
        let known = pool.0.remove(&doc.coder);
        let joined = known.map_or_else(|| doc.clone(), |k| coder::join(&k, doc).unwrap());
        pool.0.insert(doc.coder.clone(), joined);
    }
    let mut s = Session::new(project(), 1);
    pool.load(&mut s, 1);
    s
}

/// The units that I should look at again, by all that tells which these are and why.
fn to_recheck(s: &Session) -> BTreeSet<UnitId> {
    let QueryResult::Recheck(all) = s.query(&Query::Recheck {}).unwrap() else {
        panic!()
    };
    let reason = |news: &CodeNews| (news.learned, news.code.clone(), news.change);
    let mut units = Vec::new();
    let (mut values, mut codes) = (0, BTreeMap::new());
    for unit in page_of(s, Vec::new()) {
        let Some(news) = unit.recheck else { continue };
        assert!(!news.codes.is_empty() || news.values.is_some());
        values += usize::from(news.values.is_some());
        for code in &news.codes {
            *codes.entry(reason(code)).or_default() += 1;
        }
        units.push(unit.id);
    }
    assert_eq!(all.units, units);
    assert_eq!(all.values, values);
    let counted = all.codes.iter().map(|c| (reason(&c.news), c.units));
    assert_eq!(counted.collect::<BTreeMap<_, usize>>(), codes);
    let found = page_of(s, vec![Filter::ToRecheck {}]).into_iter();
    assert_eq!(found.map(|unit| unit.id).collect::<Vec<_>>(), units);
    units.into_iter().collect()
}

fn view_of(filters: Vec<Filter>) -> View {
    View {
        filters,
        group_by: Vec::new(),
        order: Order::Source {},
        page_size: 50,
    }
}

fn page_of(s: &Session, filters: Vec<Filter>) -> Vec<PageUnit> {
    let QueryResult::Page(page) = s.query(&first_page(filters)).unwrap() else {
        panic!()
    };
    page.units
}

fn first_page(filters: Vec<Filter>) -> Query {
    Query::Page {
        view: view_of(filters),
        page: 0,
        keep: Vec::new(),
    }
}

/// The same document, but where the coder said something about a unit that is withheld from
/// whoever is at `s`, it says something else. Which of the possible things depends on `by`.
fn said_otherwise(doc: &CoderDoc, s: &Session, by: u64) -> CoderDoc {
    let mut doc = doc.clone();
    let (eff, me) = (s.effective(), s.identity());
    if Some(&doc.coder) == me {
        return doc;
    }
    let live: Vec<CodeId> = eff
        .displayed()
        .iter()
        .filter_map(|id| id.as_code().cloned())
        .collect();
    // Codes that nobody defined are in the codebook as long as they are used: these stay.
    let undefined = |code: &&CodeId| {
        let node = eff.node(&NodeId::Code((*code).clone()));
        node.is_some_and(|node| node.placeholder)
    };
    let mut by = by;
    let mut other_than = |said: Option<&CodeSet>| {
        by = by.rotate_left(7).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let codes = live.iter().enumerate().filter(|(i, _)| by >> i & 1 == 1);
        let stay = said
            .into_iter()
            .flat_map(|CodeSet(codes)| codes.iter().filter(undefined));
        CodeSet(codes.map(|(_, code)| code).chain(stay).cloned().collect())
    };
    let state = &eff.coders[&doc.coder];
    for (unit, regs) in &mut doc.units {
        if !eff.withholds(unit, me) {
            continue;
        }
        let said = |codes: &Reg<Coding>| eff.coding(&codes.v).is_some();
        if regs.codes.as_ref().is_some_and(said) && coding_codebook(regs) == eff.codebook {
            let codes = &mut regs.codes.as_mut().unwrap().v;
            *codes = Some(other_than(codes.as_ref()));
        }
        // That something is left out is told, and a flag alone can be that.
        if state.left_out == LeftOut::default() {
            let flag = regs.discuss.get_or_insert(Reg::new(1, false));
            flag.v = !flag.v;
        }
        for comment in regs.comments.values_mut().filter(|c| !c.v.deleted) {
            comment.v.text = "Something else".into();
        }
    }
    if let Some(book) = doc.codebooks.get_mut(&eff.codebook) {
        for (unit, reg) in &mut book.consensus {
            if eff.withholds(unit, me) && eff.consensus.contains_key(unit) {
                reg.v = Some(other_than(reg.v.as_ref()));
            }
        }
    }
    doc
}

/// Whatever a session tells of units one by one.
fn told(s: &Session) -> Vec<(Query, serde_json::Value)> {
    let whose = [Who::Me, Who::Anyone, Who::Consensus]
        .into_iter()
        .chain((0..3).map(|i| Who::Coder(coder_id(i))));
    let mut filters = vec![Filter::Disagreement {}, Filter::ToRecheck {}];
    for by in whose {
        for yes in [true, false] {
            let codes = all_nodes().into_iter().map(|code| Filter::HasCode {
                by: by.clone(),
                code,
                has: yes,
            });
            filters.extend(codes);
            filters.push(Filter::Coded {
                by: by.clone(),
                coded: yes,
            });
        }
        filters.push(Filter::NothingApplies { by: by.clone() });
        if by != Who::Consensus {
            filters.push(Filter::Discuss { by: by.clone() });
            filters.push(Filter::OtherCodebook { by });
        }
    }
    let mut queries: Vec<Query> = Vec::new();
    for filters in std::iter::once(Vec::new()).chain(filters.into_iter().map(|f| vec![f])) {
        queries.push(first_page(filters));
    }
    let compare = |show| Query::Compare {
        view: view_of(Vec::new()),
        scope: Scope::All {},
        show,
        page: 0,
    };
    queries.extend([Show::All, Show::Disagreements, Show::Unresolved].map(compare));
    queries.push(Query::LeftOut {});
    let answers = queries.into_iter().map(|query| {
        let answer = serde_json::to_value(s.query(&query).unwrap()).unwrap();
        (query, answer)
    });
    answers.collect()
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

/// Anything a decision can be about, whether there is a change like that or not.
fn about() -> impl Strategy<Value = About> {
    let coder = || (0..CODERS.len()).prop_map(coder_id);
    let codebook = || (0..2usize).prop_map(book);
    let any_node = || (0..GROUPS + CODES).prop_map(node);
    let part = prop::sample::select(vec![
        Part::Name,
        Part::Description,
        Part::Color,
        Part::Parent,
        Part::MergedInto,
        Part::Deleted,
    ]);
    let book_part = prop::sample::select(vec![BookPart::Name, BookPart::Locked, BookPart::Deleted]);
    let project = prop_oneof![
        Just(About::Setup {
            part: SetupPart::PageSize
        }),
        Just(About::Independent {}),
        Just(About::Uses {}),
        coder().prop_map(|coder| About::Coder { coder }),
        (1u64..3).prop_map(|n| About::Batch { batch: batch_id(n) }),
        unit_id().prop_map(|unit| About::Unit { unit }),
    ];
    let codebooks = prop_oneof![
        codebook().prop_map(|codebook| About::NewCodebook { codebook }),
        (codebook(), book_part).prop_map(|(codebook, part)| About::Codebook { codebook, part }),
        (codebook(), prop::option::of((0..GROUPS).prop_map(group)))
            .prop_map(|(codebook, group)| About::Order { codebook, group }),
    ];
    let nodes = prop_oneof![
        1 => (codebook(), any_node())
            .prop_map(|(codebook, node)| About::NewNode { codebook, node }),
        2 => (codebook(), any_node(), part).prop_map(|(codebook, node, part)| About::Node {
            codebook,
            node,
            part
        }),
    ];
    let work = prop_oneof![
        (coder(), unit_id()).prop_map(|(coder, unit)| About::Coding { coder, unit }),
        (codebook(), unit_id()).prop_map(|(codebook, unit)| About::Consensus { codebook, unit }),
        (0..CODERS.len(), 0..UNITS.len() + GROUPS + CODES)
            .prop_flat_map(|(c, on)| (Just(coder_id(c)), comment_id(c, on)))
            .prop_map(|(coder, comment)| About::Comment { coder, comment }),
    ];
    prop_oneof![1 => project, 1 => codebooks, 3 => nodes, 2 => work]
}

/// Decisions as they could be in a damaged file, or about another one.
fn decisions() -> impl Strategy<Value = Decisions> {
    let choice = prop_oneof![
        Just(Choice::Take {}),
        Just(Choice::Leave {}),
        Just(Choice::Separate {}),
        text().prop_map(|text| Choice::Write { text }),
        ((0..GROUPS + CODES).prop_map(node), prop::option::of(text()))
            .prop_map(|(node, description)| Choice::SameAs { node, description }),
    ];
    let which = prop_oneof![
        4 => about().prop_map(|change| Which::One { change }),
        1 => (
            prop::option::of(about().prop_map(|a| a.section())),
            prop::option::of((0..CODERS.len()).prop_map(coder_id)),
            any::<bool>()
        )
            .prop_map(|(section, by, asked)| Which::All { section, by, asked }),
    ];
    let act = (which, prop::option::weighted(0.9, choice), 0u64..40)
        .prop_map(|(which, choice, at)| Act { which, choice, at });
    let on = prop_oneof![
        unit_id().prop_map(|unit| CommentedOn::Unit { unit }),
        (0..GROUPS + CODES).prop_map(|i| CommentedOn::Node { node: node(i) }),
    ];
    let note = (on, text()).prop_map(|(on, text)| Note { on, text });
    (
        prop::collection::vec(act, 0..12),
        prop::collection::vec(note, 0..3),
    )
        .prop_map(|(acts, notes)| Decisions { acts, notes })
}

/// The documents of a copy as it can be: nothing in a codebook is later than its lock.
fn copy(docs: &[&CoderDoc]) -> Vec<CoderDoc> {
    let mut docs: Vec<CoderDoc> = docs.iter().map(|d| (*d).clone()).collect();
    for book in [book(0), book(1)] {
        let locks = docs.iter().filter_map(|d| {
            let lock = d.codebooks.get(&book)?.locked.as_ref()?;
            Some((lock.t, d.coder.clone(), lock.v))
        });
        let Some((until, _, true)) = locks.max() else {
            continue;
        };
        for regs in docs.iter_mut().filter_map(|d| d.codebooks.get_mut(&book)) {
            fn cut<T>(reg: &mut Option<Reg<T>>, until: u64) {
                *reg = reg.take().filter(|r| r.t <= until);
            }
            cut(&mut regs.root_children, until);
            for node in regs.nodes.values_mut() {
                cut(&mut node.children, until);
                cut(&mut node.color, until);
                cut(&mut node.deleted, until);
                cut(&mut node.description, until);
                cut(&mut node.made, until);
                cut(&mut node.merged_into, until);
                cut(&mut node.name, until);
                cut(&mut node.parent, until);
            }
            regs.nodes.retain(|_, node| !node.is_empty());
        }
    }
    docs
}

/// A session of one of the coders who have a document.
fn session_of(c: usize, docs: &[CoderDoc]) -> Session {
    let mut s = session_with(docs);
    let coder = coder_id(c);
    let who = Identity::Existing { coder, copy: None };
    s.set_identity(who, 50, entropy(0)).unwrap();
    s
}

proptest! {
    #[test]
    fn any_two_copies_can_be_merged(
        mine in (doc(0), doc(1), doc(2)),
        theirs in (doc(0), doc(1), doc(2)),
        decided in decided(),
    ) {
        once_upon_a_time();
        let mut s = session_of(0, &copy(&[&mine.0, &mine.1, &mine.2]));
        let other = file(&session_with(&copy(&[&theirs.0, &theirs.1, &theirs.2])));
        let before = s.clone();
        let mut taken = incoming(&s, &other);
        decide(&mut taken, &nodes(&s), &decided);
        finish(&mut s, &taken, 100);
        check_invariants(s.effective());
        assert_shown(&taken, &before, &s);
        let again = incoming(&s, &other);
        assert_nothing(again.changes(), "still new");
        let merged = again.accept(200, entropy(1)).unwrap();
        assert_same(&merged.project, s.project(), "taking it in again wrote something");
    }

    /// SPEC §4.12: wherever it is asked, the same units are to re-check, for the same reasons.
    #[test]
    fn what_is_to_re_check_is_told_the_same_everywhere(docs in (doc(0), doc(1), doc(2))) {
        let mut s = session_of(0, &copy(&[&docs.0, &docs.1, &docs.2]));
        let listed = to_recheck(&s);
        let units: Vec<UnitId> = s.dataset().units().iter().map(|unit| unit.id.clone()).collect();
        let mut check = |on: bool| {
            let now = s.clock() + 1;
            let command = Command::SetChecked { units: units.clone(), on };
            let done = s.execute(command, now, entropy(now)).unwrap();
            (done.affected, to_recheck(&s))
        };
        prop_assert_eq!(check(true), (listed.len(), BTreeSet::new()));
        let (affected, all) = check(false);
        prop_assert!(affected == all.len() && listed.is_subset(&all), "{listed:?} {all:?}");
        prop_assert_eq!(check(false), (0, all.clone()));
        prop_assert_eq!(check(true), (all.len(), BTreeSet::new()));
        prop_assert_eq!(check(false), (all.len(), all.clone()));
        // Other codes are another look, too, and to say the same again is none.
        if let Some(unit) = all.first() {
            for on in [true, false] {
                let now = s.clock() + 1;
                let command = Command::SetNothingApplies { units: vec![unit.clone()], on };
                let done = s.execute(command, now, entropy(now)).unwrap();
                prop_assert_eq!(to_recheck(&s).contains(unit), done.affected == 0);
            }
        }
    }

    /// SPEC §4.11: whatever others said about units that I have not coded, I am told the same.
    #[test]
    fn what_is_withheld_is_told_nowhere(docs in (doc(0), doc(1), doc(2)), other in any::<u64>()) {
        let mut mine = docs.0.clone();
        mine.independent = Some(Reg::new(100, true));
        let docs = copy(&[&mine, &docs.1, &docs.2]);
        let s = session_of(0, &docs);
        let changed: Vec<_> = docs.iter().map(|doc| said_otherwise(doc, &s, other)).collect();
        let t = session_of(0, &changed);
        for ((query, one), (_, other)) in told(&s).iter().zip(told(&t)) {
            assert_eq_told(one, &other, &format!("{query:?}"));
        }
    }

    #[test]
    fn what_was_decided_about_a_copy_comes_out_the_same_there(
        mine in (doc(0), doc(2)),
        theirs in (doc(0), doc(1), doc(2)),
        decided in decided(),
    ) {
        once_upon_a_time();
        let mut s = session_of(0, &copy(&[&mine.0, &mine.1]));
        let mut other = session_of(1, &copy(&[&theirs.0, &theirs.1, &theirs.2]));
        let mut taken = incoming(&s, &file(&other));
        decide(&mut taken, &nodes(&s), &decided);
        finish(&mut s, &taken, 100);
        take_in(&mut other, &s, 200);
        assert_alike(other.project(), s.project(), "their copy is not the same");
    }

    #[test]
    fn whatever_the_decisions_nothing_panics(
        mine in (doc(0), doc(1)),
        theirs in (doc(0), doc(1), doc(2)),
        decisions in decisions(),
    ) {
        let s = session_of(0, &[mine.0, mine.1]);
        let other = file(&session_with(&[theirs.0, theirs.1, theirs.2]));
        let taken = Incoming::open(&s, &other, decisions).unwrap();
        let open = taken.changes().any(|c| c.is_open());
        listed(&taken);
        if let Ok(merged) = taken.accept(100, entropy(1)) {
            prop_assert!(!open);
            check_invariants(Session::new(merged.project, 100).effective());
        }
    }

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
        let s = session_with(&[a, b, c, copy]);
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
        let coders = [docs.0.coder.clone(), docs.1.coder.clone()];
        let s = session_with(&[docs.0, docs.1]);
        for coder in &coders {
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
        let mut files = session_with(&[d]).project().files();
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
        let mut s = session_with(&[others.0, others.1]);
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
                    prop_assert!(reg.t > clock, "{path} stamped {} after seeing {clock}", reg.t);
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
                            let agreed = agreed && !old.withholds(&u, s.identity());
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
