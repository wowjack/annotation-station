//! Several people who work on their own copies and take in each other's files, deciding by chance
//! (`crates/core/ARCHITECTURE.md` §17).

use std::collections::BTreeMap;

use crate::common::entropy;
use crate::common::merging::{
    Decided, assert_alike, assert_nothing, assert_nothing_came_in, assert_same, assert_shown,
    decide, decided, elsewhere, file, finish, incoming, kinds, leave_everything, leave_open, nodes,
    once_upon_a_time, opened, put_away, seen, story, take_in, tell,
};
use crate::common::random::{Seed, all_nodes, batch_of, command_for, group, pick, project, seed};
use annotation_station_core::data::Data;
use annotation_station_core::format::coder::{CodebookRegs, Said};
use annotation_station_core::ids::{CodebookId, CoderId};
use annotation_station_core::incoming::{About, Choice, Fate, Incoming, Which, Why};
use annotation_station_core::model::Reg;
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use proptest::prelude::*;

/// Whose copies there are: the first and the last are one person's, on two computers.
const COPIES: usize = 4;
const NAMES: [&str; COPIES] = ["Ann", "Bob", "Cat", "Ann"];

/// What one of them does next.
#[derive(Debug, Clone)]
enum Step {
    Do(usize, Seed),
    /// Looks through a codebook, which one does not have to code with.
    Look(usize, Option<u8>),
    /// Adds units to their copy.
    Add(usize, u64),
    /// Takes in the file of another, as it is now.
    Merge(usize, usize, Decided),
    /// Begins to, notes something, and finishes only after more work of their own.
    MergeLater(usize, usize, Decided, Vec<Seed>, Decided),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let who = || 0..COPIES;
    let step = prop_oneof![
        12 => (who(), seed()).prop_map(|(who, seed)| Step::Do(who, seed)),
        1 => (who(), prop::option::of(any::<u8>())).prop_map(|(who, n)| Step::Look(who, n)),
        1 => (who(), 3u64..5).prop_map(|(who, n)| Step::Add(who, n)),
        3 => (who(), 1..COPIES, decided())
            .prop_map(|(who, other, d)| Step::Merge(who, (who + other) % COPIES, d)),
        1 => (who(), 1..COPIES, decided(), prop::collection::vec(seed(), 0..4), decided())
            .prop_map(|(who, other, d, seeds, rest)| {
                Step::MergeLater(who, (who + other) % COPIES, d, seeds, rest)
            }),
    ];
    prop::collection::vec(step, 1..40)
}

/// The same copy with another batch: some of its units are there already.
fn with_batch(s: &Session, n: u64, now: u64) -> Option<Session> {
    let units = [["u1", "u5"], ["u5", "u6"]][n as usize % 2];
    let added = batch_of(n, &units);
    if s.project().data.batch(&added.id).is_some() {
        return None;
    }
    let mut batches = s.project().data.batches().to_vec();
    batches.push(added);
    let project = Project {
        data: Data::new(batches).unwrap(),
        ..s.project().clone()
    };
    Some(opened(project, s, now))
}

/// The codes and groups that everybody starts with: the second group is in the first, and two
/// codes are in each of the first three.
fn codebook(by: &CoderId) -> CodebookRegs {
    let node = |(i, id): (usize, _)| {
        let parent = match i {
            1 => Some(group(0)),
            4.. => Some(group((i - 4) / 2)),
            _ => None,
        };
        let name = Said::Name(format!("Node {i}"));
        let said = [Said::Made(by.clone()), name, Said::Parent(parent)];
        (id, said.map(|v| Reg::new(10, v)).into_iter().collect())
    };
    CodebookRegs {
        nodes: all_nodes().into_iter().enumerate().map(node).collect(),
        ..CodebookRegs::default()
    }
}

/// Three people who joined copies of the first one's project.
fn people() -> Vec<Session> {
    let mut first = Session::new(project(), 1);
    let ann = Identity::New {
        name: NAMES[0].into(),
    };
    let ann = first.set_identity(ann, 10, entropy(1)).unwrap();
    let mut project = first.project().clone();
    let doc = project.coders.get_mut(&ann).unwrap();
    doc.codebooks.insert(CodebookId::original(), codebook(&ann));
    let join = |name: &str, n| {
        let mut s = Session::new(project.clone(), 20);
        let name = name.to_owned();
        s.set_identity(Identity::New { name }, 20, entropy(n))
            .unwrap();
        s
    };
    let ann = opened(project.clone(), &first, 10);
    let other = elsewhere(&ann, 10);
    vec![ann, join(NAMES[1], 2), join(NAMES[2], 3), other]
}

/// Does what a seed says, if that is possible.
fn act(s: &mut Session, seed: &Seed, now: u64, chance: [u8; 16]) {
    if let Some(cmd) = command_for(seed, s)
        && let Ok(done) = s.execute(cmd.clone(), now, chance)
        && done.affected > 0
    {
        let me = s.identity().unwrap();
        let json = serde_json::to_string(&cmd).unwrap();
        let created = done.created.join(" ");
        tell(format!("{me} at {}: {json} {created}", s.clock()));
    }
}

/// The notes of whoever is at `s`, on what can have one in the copy that comes in.
fn note(taken: &mut Incoming, text: &str) {
    let on = taken.changes().find_map(|c| taken.detail(&c.change)?.on);
    if let Some(on) = on {
        taken.note(on, text.to_owned()).unwrap();
    }
}

/// Runs the steps, and `check` after each merge: with the copy of whoever took in another one,
/// with what it was before, and with the other copy.
fn run(steps: &[Step], mut check: impl FnMut(&Session, &Session, &Session)) -> Vec<Session> {
    let mut all = people();
    once_upon_a_time();
    for (i, step) in steps.iter().enumerate() {
        let now = 100 + i as u64 % 3; // clocks that barely move
        let chance = entropy(1000 + i as u64);
        match step {
            Step::Do(who, seed) => act(&mut all[*who], seed, now, chance),
            Step::Look(who, which) => {
                let books: Vec<CodebookId> = all[*who].effective().books.keys().cloned().collect();
                let which = which.and_then(|n| pick(&books, n));
                drop(all[*who].set_viewing(which)); // not through one that nobody has defined
            }
            Step::Add(who, n) => {
                if let Some(s) = with_batch(&all[*who], *n, now) {
                    all[*who] = s;
                }
            }
            Step::Merge(who, from, decided) => {
                let before = all[*who].clone();
                let mut taken = incoming(&before, &file(&all[*from]));
                decide(&mut taken, &nodes(&before), decided);
                finish(&mut all[*who], &taken, now);
                check(&all[*who], &before, &all[*from]);
            }
            Step::MergeLater(who, from, decided, seeds, rest) => {
                let file = file(&all[*from]);
                let mut begun = incoming(&all[*who], &file);
                decide(&mut begun, &nodes(&all[*who]), decided);
                note(&mut begun, "Later");
                // They are kept as text until then.
                let kept = serde_json::to_string(begun.decisions()).unwrap();
                tell(format!("{} keeps {kept}", all[*who].identity().unwrap()));
                for (n, seed) in seeds.iter().enumerate() {
                    act(
                        &mut all[*who],
                        seed,
                        now,
                        entropy(2000 + 10 * i as u64 + n as u64),
                    );
                }
                let before = all[*who].clone();
                let kept = serde_json::from_str(&kept).unwrap();
                let mut taken = Incoming::open(&before, &file, kept).unwrap();
                decide(&mut taken, &nodes(&before), rest);
                finish(&mut all[*who], &taken, now);
                let written = &all[*who].own_document().unwrap();
                for note in &taken.decisions().notes {
                    let mut comments = written.comments_on().filter(|(on, _)| on == &note.on);
                    let there =
                        comments.any(|(_, all)| all.values().any(|c| c.v.text == note.text));
                    assert!(there, "{note:?} is lost after\n{}", story());
                }
                check(&all[*who], &before, &all[*from]);
            }
        }
    }
    all
}

proptest! {
    #[test]
    fn what_is_shown_is_what_comes_out(steps in steps(), decided in decided()) {
        run(&steps, |s, _, other| {
            // Once more the other way round, where the other copy knows more of what comes in.
            let mut after = other.clone();
            let mut taken = incoming(other, &file(s));
            decide(&mut taken, &nodes(other), &decided);
            finish(&mut after, &taken, 500);
            assert_shown(&taken, other, &after);
        });
    }

    /// What is said to be new for whoever has the other copy is what they are shown.
    #[test]
    fn what_the_other_copy_does_not_know_is_what_is_new_there(steps in steps()) {
        run(&steps, |s, _, other| {
            for (mine, theirs) in [(s, other), (other, s)] {
                let unseen = incoming(mine, &file(theirs)).unseen();
                let there = incoming(theirs, &file(mine));
                let new: Vec<_> = there.changes().map(|c| serde_json::to_string(c).unwrap()).collect();
                assert_eq!(unseen, new.len(), "{}\nafter\n{}", new.join("\n"), story());
            }
        });
    }

    #[test]
    fn a_file_that_was_taken_in_has_nothing_new(steps in steps()) {
        run(&steps, |s, _, other| {
            let again = incoming(s, &file(other));
            assert_nothing(again.changes(), "still new");
            let merged = again.accept(500, entropy(1)).unwrap();
            let merged = opened(merged.project, s, 500);
            assert_same(merged.project(), s.project(), "taking it in again wrote something");
        });
    }

    #[test]
    fn whoever_takes_in_what_was_decided_about_their_file_gets_the_same(steps in steps()) {
        run(&steps, |s, _, other| {
            let mut other = other.clone();
            // What Ann did on two computers cannot be decided by anybody else. She is not asked
            // about it while the unit is left out.
            let me = other.identity().unwrap().clone();
            let hers = |about: &About| match about {
                About::Coding { coder, .. } => coder == &me,
                about => matches!(about, About::Uses {}),
            };
            let taken = incoming(&other, &file(s));
            let mut open = taken.changes().filter(|c| c.is_open());
            let hides = |s: &Session| s.dataset().units().len() < s.project().data.all().units().len();
            let on_two = me.as_str().starts_with("ann-") && s.identity() != Some(&me);
            if on_two && (hides(s) || hides(&other) || open.any(|c| hers(&c.change))) {
                return;
            }
            take_in(&mut other, s, 500);
            assert_alike(other.project(), s.project(), "their copy is not the same");
        });
    }

    #[test]
    fn whoever_leaves_everything_out_sees_what_they_saw(steps in steps()) {
        run(&steps, |_, before, other| {
            let mut taken = incoming(before, &file(other));
            leave_everything(&mut taken);
            let mut after = before.clone();
            finish(&mut after, &taken, 500);
            let me = before.identity().unwrap().as_str();
            assert_nothing_came_in(seen(before), seen(&after), &seen(other), me);
        });
    }

    #[test]
    fn whatever_there_is_to_decide_makes_a_difference(steps in steps(), which in any::<u8>(), decided in decided()) {
        run(&steps, |_, before, other| {
            let mut taken = incoming(before, &file(other));
            decide(&mut taken, &nodes(before), &decided);
            // A coder or an import makes none if everything in it is left out piece by piece.
            let whole = |about: &About| matches!(about, About::Coder { .. } | About::Batch { .. });
            let changes = taken.changes().filter(|c| c.fate != Fate::Shown {});
            // Nor is it said of what is withheld from me that it makes none: that would tell of it.
            let withheld = |about: &About| taken.detail(about).unwrap().withheld;
            let changes = changes.map(|c| c.change.clone());
            let changes = changes.filter(|about| !whole(about) && !withheld(about));
            let changes: Vec<_> = changes.collect();
            let Some(change) = pick(&changes, which) else { return };
            let mut contradict = false;
            let [with, without] = [Choice::Take {}, Choice::Leave {}].map(|choice| {
                let mut taken = incoming(before, &file(other));
                decide(&mut taken, &nodes(before), &decided);
                let which = Which::One {
                    change: change.clone(),
                };
                taken.decide([which], Some(choice));
                leave_open(&mut taken);
                // Then one of them gives way, whatever is decided.
                contradict |= taken
                    .changes()
                    .any(|c| matches!(c.why, Some(Why::CannotBothHold { .. })));
                let mut after = before.clone();
                finish(&mut after, &taken, 500);
                (seen(&after), put_away(&after))
            });
            let differs = with != without || contradict;
            assert!(differs, "{change:?} makes no difference after\n{}", story());
        });
    }

    #[test]
    fn a_copy_that_has_all_of_mine_comes_in_as_it_is(steps in steps()) {
        run(&steps, |s, _, _| {
            // Somebody new goes on from my copy.
            let mut other = Session::new(s.project().clone(), 500);
            let dan = Identity::New { name: "Dan".into() };
            other.set_identity(dan, 500, entropy(4)).unwrap();
            for (i, step) in steps.iter().enumerate() {
                if let Step::Do(_, seed) = step
                    && let Some(cmd) = command_for(seed, &other)
                {
                    drop(other.execute(cmd, 500, entropy(5000 + i as u64)));
                }
            }
            let taken = incoming(s, &file(&other));
            let decided = taken.changes().filter(|c| !matches!(c.fate, Fate::Take {} | Fate::Shown {}));
            assert_nothing(decided, "not just taken in");
            let merged = taken.accept(900, entropy(1)).unwrap();
            assert_alike(&merged.project, other.project(), "it is not the same");
        });
    }

    #[test]
    fn copies_passed_around_come_to_the_same(steps in steps(), last in (decided(), decided(), decided())) {
        let mut all = run(&steps, |_, _, _| {});
        for (from, decided) in [(1, &last.0), (2, &last.1), (3, &last.2)] {
            let mut taken = incoming(&all[0], &file(&all[from]));
            decide(&mut taken, &nodes(&all[0]), decided);
            finish(&mut all[0], &taken, 600);
        }
        let first = all[0].clone();
        for s in &mut all[1..] {
            take_in(s, &first, 700);
            assert_alike(s.project(), first.project(), "not everybody has the same");
        }
    }
}

/// Not a test: what there is to decide, to see that the others test something.
#[test]
#[ignore = "prints statistics"]
fn statistics() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..2000 {
        let steps = steps().new_tree(&mut runner).unwrap().current();
        run(&steps, |_, before, other| {
            *counts.entry("merges".into()).or_default() += 1;
            for kind in kinds(&incoming(before, &file(other))) {
                *counts.entry(kind).or_default() += 1;
            }
        });
    }
    for (what, n) in counts {
        println!("{n:7} {what}");
    }
}
