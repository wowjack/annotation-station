//! Random commands against whatever a project has, and the project they run on. Ids come from
//! small pools, so that what different people do often meets.

use annotation_station_core::command::{Command, Work};
use annotation_station_core::comments::Comments;
use annotation_station_core::format::coder::CommentedOn;
use annotation_station_core::ids::{CodeId, CodebookId, CommentId, GroupId, NodeId, UnitId};
use annotation_station_core::merge::{CoderState, Effective};
use annotation_station_core::model::{Color, NodeKind};
use annotation_station_core::project::Project;
use annotation_station_core::setup::Setup;
use annotation_station_core::view::Scope;
use proptest::prelude::*;

use super::{UNITS, batch, batch_id, project_from};

pub const GROUPS: usize = 4;
pub const CODES: usize = 6;

pub fn group(i: usize) -> GroupId {
    GroupId::parse(&format!("g_{:010}", i + 1)).unwrap()
}

pub fn code(i: usize) -> CodeId {
    CodeId::parse(&format!("c_{:010}", i + 1)).unwrap()
}

pub fn node(i: usize) -> NodeId {
    if i < GROUPS {
        NodeId::Group(group(i))
    } else {
        NodeId::Code(code(i - GROUPS))
    }
}

pub fn all_nodes() -> Vec<NodeId> {
    (0..GROUPS + CODES).map(node).collect()
}

/// The original codebook and one other.
pub fn book(i: usize) -> CodebookId {
    if i == 0 {
        CodebookId::original()
    } else {
        CodebookId::parse("b_1111111111").unwrap()
    }
}

/// Which units each batch of the project has: `u3` is in both, with different values.
pub const BATCHES: [&[&str]; 2] = [&["u1", "u2", "u3"], &["u3", "u4"]];

pub fn project() -> Project {
    let batches = BATCHES.iter().zip(1..).map(|(units, n)| {
        let rows = units
            .iter()
            .map(|u| ((*u).to_owned(), vec![format!("{u} in {n}")]));
        batch(n, &["text"], rows)
    });
    project_from(batches.collect())
}

pub fn setup_with(page_size: u32) -> Setup {
    Setup {
        page_size,
        ..Setup::default_for(&["text".into()])
    }
}

const NAMES: [&str; 3] = ["Joy", "joy ", "Anger"];
const TEXTS: [&str; 3] = ["", "One way", "Another way"];

/// A command chosen by indices into whatever exists when it runs.
#[derive(Debug, Clone)]
pub enum Seed {
    Codes(u8, Vec<u8>, Vec<u8>),
    NothingApplies(Vec<u8>, bool),
    /// What it is on, what it says, and which one it answers.
    Comment(u8, bool, Option<u8>),
    /// Which one, and whether it is deleted or edited.
    Recomment(u8, bool),
    Checked(Vec<u8>, bool),
    Independent(bool),
    Discuss(u8, bool),
    /// What to call it, and where to put it.
    Create(bool, u8, Option<u8>),
    /// Name, description and color.
    Edit(u8, Option<u8>, Option<u8>, Option<u8>),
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

pub fn seed() -> impl Strategy<Value = Seed> {
    let i = any::<u8>;
    let list = || prop::collection::vec(any::<u8>(), 0..3);
    prop_oneof![
        (i(), list(), list()).prop_map(|(u, a, r)| Seed::Codes(u, a, r)),
        (list(), any::<bool>()).prop_map(|(u, on)| Seed::NothingApplies(u, on)),
        (i(), any::<bool>(), prop::option::of(i())).prop_map(|(u, b, r)| Seed::Comment(u, b, r)),
        (i(), any::<bool>()).prop_map(|(c, b)| Seed::Recomment(c, b)),
        (list(), any::<bool>()).prop_map(|(u, on)| Seed::Checked(u, on)),
        any::<bool>().prop_map(Seed::Independent),
        (i(), any::<bool>()).prop_map(|(u, b)| Seed::Discuss(u, b)),
        (any::<bool>(), i(), prop::option::of(i())).prop_map(|(g, n, p)| Seed::Create(g, n, p)),
        (
            i(),
            prop::option::of(i()),
            prop::option::of(i()),
            prop::option::of(i())
        )
            .prop_map(|(id, n, d, c)| Seed::Edit(id, n, d, c)),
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

pub fn pick<T: Clone>(items: &[T], i: u8) -> Option<T> {
    (!items.is_empty()).then(|| items[i as usize % items.len()].clone())
}

/// Turns a seed into a command against the current state.
pub fn command_for(seed: &Seed, eff: &Effective) -> Option<Command> {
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
        Seed::Comment(on, b, answer) => {
            let units = units
                .iter()
                .map(|unit| CommentedOn::Unit { unit: unit.clone() });
            let nodes = all
                .iter()
                .map(|node| CommentedOn::Node { node: node.clone() });
            let on = pick(&units.chain(nodes).collect::<Vec<_>>(), *on)?;
            let there: Vec<_> = Comments::on(eff, &on).list();
            let answered = answer.and_then(|c| pick(&there, c));
            Command::AddComment {
                on,
                text: if *b { "n".into() } else { "m".into() },
                reply_to: answered.map(|c| c.id),
            }
        }
        Seed::Recomment(c, delete) => {
            let of = |s: &CoderState| {
                let on = s.comments.values().chain(s.code_comments.values());
                on.flat_map(|c| c.keys().cloned()).collect::<Vec<_>>()
            };
            let there: Vec<CommentId> = eff.coders.values().flat_map(of).collect();
            let comment = pick(&there, *c)?;
            if *delete {
                Command::DeleteComment { comment }
            } else {
                Command::EditComment {
                    comment,
                    text: "o".into(),
                }
            }
        }
        Seed::Checked(u, on) => Command::SetChecked {
            units: u.iter().filter_map(|i| pick(&units, *i)).collect(),
            on: *on,
        },
        Seed::Independent(on) => Command::SetIndependent { on: *on },
        Seed::Discuss(u, b) => Command::SetDiscuss {
            unit: pick(&units, *u)?,
            on: *b,
        },
        Seed::Create(g, n, p) => Command::CreateNode {
            kind: if *g { NodeKind::Group } else { NodeKind::Code },
            name: pick(&NAMES, *n)?.into(),
            parent: p.and_then(|p| pick(&groups, p)),
            color: None,
            description: None,
        },
        Seed::Edit(id, n, d, c) => Command::EditNode {
            id: pick(&all, *id)?,
            name: n.and_then(|n| Some(pick(&NAMES, n)?.into())),
            description: d.and_then(|d| Some(pick(&TEXTS, d)?.into())),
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
