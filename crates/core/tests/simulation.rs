//! Seeded multi-replica simulation (`crates/core/ARCHITECTURE.md` §17).
//!
//! People (some on two devices) run random commands and the sync cycle of
//! `web/ARCHITECTURE.md` §5.1 against a shared folder that behaves like a sync client:
//! each device sees files late, in any order, possibly skipping versions; reads can be
//! truncated; files can briefly vanish from listings; writes can fail; devices restart and
//! lose unsaved edits; clocks are skewed, one by days. A write over a version the writer
//! has not seen becomes a "conflicted copy", as sync clients do.
//!
//! At quiescence every replica must have the same state, equal to the join of every
//! version ever written; no replica may have written anything but its own file, or over
//! an own file it could not read.
//!
//! The milestone M2 exit check ran this with `PROPTEST_CASES=10000`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::collections::BTreeMap;

use annotation_station_core::command::Command;
use annotation_station_core::format::coder::{self, CoderDoc};
use annotation_station_core::ids::{CodeId, CoderId, GroupId, NodeId, UnitId};
use annotation_station_core::merge::Effective;
use annotation_station_core::model::{Color, NodeKind};
use annotation_station_core::session::{FileStatus, Identity, Session};
use annotation_station_core::view::ViewDef;
use common::{UNITS, entropy, project_id};
use proptest::prelude::*;

/// splitmix64
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
    fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())].clone())
    }
}

/// The shared folder: every version of every file, in order.
#[derive(Default)]
struct Folder {
    files: BTreeMap<String, Vec<Vec<u8>>>,
    /// Every write, as `(intended file, actual file, bytes)`.
    written: Vec<(String, String, Vec<u8>)>,
    conflicts: usize,
}

struct Replica {
    session: Session,
    coder: CoderId,
    skew: i64,
    /// The version of each file last delivered to this device.
    seen: BTreeMap<String, usize>,
    /// Consecutive listings a known file was missing from.
    missing: BTreeMap<String, u8>,
}

#[derive(Default, Debug)]
struct Stats {
    commands: usize,
    writes: usize,
    failed_writes: usize,
    truncated_reads: usize,
    hidden: usize,
    gone: usize,
    restarts: usize,
    skipped_versions: usize,
    conflicted_copies: usize,
}

struct Faults {
    on: bool,
}

impl Replica {
    fn now(&self, global: u64) -> u64 {
        (global as i64 + self.skew).max(1) as u64
    }

    /// Delivers files as `seen` says, into a fresh session.
    fn fresh_session(&self, folder: &Folder, now: u64) -> Session {
        let mut s = common::open();
        for (name, &v) in &self.seen {
            s.put_file(name, &folder.files[name][v], now);
        }
        s
    }

    /// One sync cycle (web/ARCHITECTURE.md §5.1) through a faulty sync client.
    fn cycle(
        &mut self,
        folder: &mut Folder,
        global: u64,
        rng: &mut Rng,
        faults: &Faults,
        stats: &mut Stats,
    ) {
        let now = self.now(global);
        let own = self.coder.file_name();
        let names: Vec<String> = folder.files.keys().cloned().collect();
        for name in names {
            let latest = folder.files[&name].len() - 1;
            if faults.on && self.seen.contains_key(&name) && rng.chance(5) {
                // Briefly missing from the listing; gone after two listings in a row.
                stats.hidden += 1;
                let m = self.missing.entry(name.clone()).or_default();
                *m += 1;
                if *m == 2 {
                    self.session.file_gone(&name);
                    self.seen.remove(&name);
                    stats.gone += 1;
                }
                continue;
            }
            self.missing.remove(&name);
            let from = self.seen.get(&name).map_or(0, |v| *v);
            let deliver = if !faults.on || rng.chance(70) {
                latest
            } else if rng.chance(70) {
                from + rng.below(latest - from + 1)
            } else {
                from // not synced yet
            };
            if !self.seen.contains_key(&name) && faults.on && rng.chance(30) {
                continue; // a new file not arrived yet
            }
            if deliver > from + 1 {
                stats.skipped_versions += 1;
            }
            let mut bytes = folder.files[&name][deliver].clone();
            if faults.on && rng.chance(4) {
                bytes.truncate(rng.below(bytes.len()));
                stats.truncated_reads += 1;
                self.session.put_file(&name, &bytes, now);
                continue; // a half-written read: delivered again next time
            }
            self.seen.insert(name.clone(), deliver);
            self.session.put_file(&name, &bytes, now);
        }

        let plan = self.session.save_plan();
        if !plan.write {
            return;
        }
        // The rules this simulation exists to check.
        assert_eq!(
            self.session.own_file_name().as_deref(),
            Some(own.as_str()),
            "writes only its own file"
        );
        let own_report = self
            .session
            .file_reports()
            .into_iter()
            .find(|r| r.name == own);
        assert!(
            own_report
                .as_ref()
                .is_none_or(|r| r.status == FileStatus::Ok),
            "wrote over an own file it could not read: {own_report:?}"
        );
        if faults.on && rng.chance(5) {
            stats.failed_writes += 1;
            return;
        }
        let bytes = self.session.own_file_bytes();
        let unseen = folder
            .files
            .get(&own)
            .is_some_and(|v| self.seen.get(&own) != Some(&(v.len() - 1)));
        let actual = if unseen {
            // Someone else (this person's other device) wrote since this device last
            // saw the file: the sync client keeps both.
            folder.conflicts += 1;
            format!("{} (conflicted copy {}).json", self.coder, folder.conflicts)
        } else {
            own.clone()
        };
        folder
            .written
            .push((own.clone(), actual.clone(), bytes.clone()));
        let versions = folder.files.entry(actual.clone()).or_default();
        versions.push(bytes.clone());
        if actual == own {
            self.seen.insert(own.clone(), versions.len() - 1);
        }
        stats.writes += 1;
        self.session.put_file(&own, &bytes, now);
    }

    fn restart(&mut self, folder: &Folder, global: u64, stats: &mut Stats) {
        let now = self.now(global);
        let mut s = self.fresh_session(folder, now);
        if s.set_identity(
            Identity::Existing {
                coder: self.coder.clone(),
            },
            now,
            entropy(now),
        )
        .is_ok()
        {
            self.session = s;
            self.missing.clear();
            stats.restarts += 1;
        }
    }
}

/// A random command against what the replica currently sees.
fn random_command(eff: &Effective, rng: &mut Rng) -> Command {
    let units: Vec<UnitId> = UNITS.iter().map(|u| UnitId::parse(u).unwrap()).collect();
    let live = eff.displayed();
    let all: Vec<NodeId> = eff.nodes.keys().cloned().collect();
    let groups: Vec<GroupId> = live.iter().filter_map(|n| n.as_group().cloned()).collect();
    let codes: Vec<CodeId> = live.iter().filter_map(|n| n.as_code().cloned()).collect();
    let any_code: Vec<CodeId> = all.iter().filter_map(|n| n.as_code().cloned()).collect();
    let unit = rng.pick(&units).unwrap();
    let some_codes = |rng: &mut Rng, from: &[CodeId]| {
        (0..rng.below(3))
            .filter_map(|_| rng.pick(from))
            .collect::<Vec<_>>()
    };
    let fallback = || Command::CreateNode {
        kind: NodeKind::Code,
        name: "Code".into(),
        parent: None,
        color: None,
        description: None,
    };
    match rng.below(15) {
        0 | 1 => Command::SetCodes {
            units: vec![unit],
            add: some_codes(rng, &codes),
            remove: some_codes(rng, &any_code),
        },
        2 => Command::SetNote {
            unit,
            text: rng.pick(&["", "note", "other note"]).unwrap().into(),
        },
        3 => Command::SetDiscuss {
            unit,
            on: rng.chance(50),
        },
        4 | 5 => Command::CreateNode {
            kind: if rng.chance(40) {
                NodeKind::Group
            } else {
                NodeKind::Code
            },
            name: rng.pick(&["Joy", "Fear", "Joy", "Topic"]).unwrap().into(),
            parent: if rng.chance(60) {
                rng.pick(&groups)
            } else {
                None
            },
            color: None,
            description: None,
        },
        6 => match rng.pick(&live) {
            Some(id) => Command::EditNode {
                id,
                name: Some(rng.pick(&["Renamed", "Other"]).unwrap().into()),
                description: None,
                color: if rng.chance(30) {
                    Some(Some(Color::parse("#c01c28").unwrap()))
                } else {
                    None
                },
            },
            None => fallback(),
        },
        7 => match rng.pick(&live) {
            Some(id) => {
                let parent = if rng.chance(60) {
                    rng.pick(&groups)
                } else {
                    None
                };
                let before = if rng.chance(50) {
                    rng.pick(eff.children(parent.as_ref()))
                } else {
                    None
                };
                Command::MoveNode { id, parent, before }
            }
            None => fallback(),
        },
        8 => rng
            .pick(&live)
            .map_or_else(fallback, |id| Command::DeleteNode { id }),
        14 => Command::ImportCodebook {
            file: r#"{"format":"annotation-station/codebook","version":1,"nodes":[
                {"kind":"group","name":"Topic","description":"","color":null,"children":[
                {"kind":"code","name":"Joy","description":"d","color":null},
                {"kind":"code","name":"Fear","description":"","color":null}]}]}"#
                .into(),
        },
        9 => {
            let deleted: Vec<NodeId> = eff
                .nodes
                .iter()
                .filter(|(_, n)| n.deleted)
                .map(|(id, _)| id.clone())
                .collect();
            rng.pick(&deleted)
                .map_or_else(fallback, |id| Command::RestoreNode { id })
        }
        10 => match (rng.pick(&codes), rng.pick(&codes)) {
            (Some(from), Some(into)) => Command::MergeCode { from, into },
            _ => fallback(),
        },
        11 => {
            let merged: Vec<CodeId> = eff.merged.keys().cloned().collect();
            rng.pick(&merged)
                .map_or_else(fallback, |id| Command::UnmergeCode { id })
        }
        12 => {
            let def: ViewDef = serde_json::from_value(serde_json::json!({"name": rng.pick(&["A", "B"]).unwrap(),
                "filters": [], "group_by": null, "order": {"kind": "source"}, "layout": "table", "page_size": 50,
                "fields": [{"field": "text", "renderer": "text", "options": {}}]}))
            .unwrap();
            let existing: Vec<_> = eff.views.keys().cloned().collect();
            if rng.chance(30) && !existing.is_empty() {
                Command::DeleteView {
                    id: rng.pick(&existing).unwrap(),
                }
            } else {
                Command::PutView {
                    id: if rng.chance(50) {
                        rng.pick(&existing)
                    } else {
                        None
                    },
                    def,
                }
            }
        }
        _ => Command::SetConsensus {
            units: vec![unit],
            codes: some_codes(rng, &codes),
        },
    }
}

/// Runs one simulation; returns what happened.
fn simulate(seed: u64) -> Stats {
    let mut rng = Rng(seed);
    let mut stats = Stats::default();
    let mut folder = Folder::default();
    let mut global: u64 = 1_800_000_000_000;
    let skews = [
        0,
        0,
        -3_600_000,
        3_600_000,
        10 * 86_400_000,
        -1_799_999_999_000,
    ];

    // People join; some also work on a second device.
    let people = 2 + rng.below(2);
    let mut replicas: Vec<Replica> = Vec::new();
    for p in 0..people {
        let skew = skews[rng.below(skews.len())];
        let now = (global as i64 + skew).max(1) as u64;
        let mut session = common::open();
        for (name, versions) in &folder.files {
            session.put_file(name, versions.last().unwrap(), now);
        }
        let coder = session
            .set_identity(
                Identity::New {
                    name: format!("Person {p}"),
                },
                now,
                entropy(seed ^ p as u64),
            )
            .unwrap();
        let mut r = Replica {
            session,
            coder,
            skew,
            seen: BTreeMap::new(),
            missing: BTreeMap::new(),
        };
        for (name, versions) in &folder.files {
            r.seen.insert(name.clone(), versions.len() - 1);
        }
        r.cycle(
            &mut folder,
            global,
            &mut rng,
            &Faults { on: false },
            &mut stats,
        );
        replicas.push(r);
        if rng.chance(50) {
            let mut device = Replica {
                session: common::open(),
                coder: replicas.last().unwrap().coder.clone(),
                skew: skews[rng.below(skews.len())],
                seen: folder
                    .files
                    .iter()
                    .map(|(n, v)| (n.clone(), v.len() - 1))
                    .collect(),
                missing: BTreeMap::new(),
            };
            device.restart(&folder, global, &mut stats);
            replicas.push(device);
        }
    }

    // Random work with faults.
    let steps = 30 + rng.below(50);
    for step in 0..steps {
        global += 1 + rng.below(2_000) as u64;
        let r = rng.below(replicas.len());
        let replica = &mut replicas[r];
        match rng.below(10) {
            0..=4 => {
                let cmd = random_command(replica.session.effective(), &mut rng);
                let now = replica.now(global);
                if replica
                    .session
                    .execute(cmd, now, entropy(seed ^ (step as u64) << 8))
                    .is_ok()
                {
                    stats.commands += 1;
                }
            }
            5..=8 => replica.cycle(
                &mut folder,
                global,
                &mut rng,
                &Faults { on: true },
                &mut stats,
            ),
            _ => replica.restart(&folder, global, &mut stats),
        }
    }

    // Quiescence: no more commands or faults; cycle until nobody writes.
    let mut quiet_rounds = 0;
    for _ in 0..30 {
        global += 5_000;
        let before = folder.written.len();
        for r in replicas.iter_mut() {
            r.cycle(
                &mut folder,
                global,
                &mut rng,
                &Faults { on: false },
                &mut stats,
            );
        }
        quiet_rounds = if folder.written.len() == before {
            quiet_rounds + 1
        } else {
            0
        };
        if quiet_rounds == 2 {
            break;
        }
    }
    assert_eq!(
        quiet_rounds, 2,
        "seed {seed}: the replicas did not stop writing"
    );

    // Everyone agrees, and on exactly the join of everything ever written.
    let reference = replicas[0].session.effective().clone();
    for r in &replicas {
        assert!(
            !r.session.save_plan().write && r.session.save_plan().blocked.is_none(),
            "seed {seed}: not settled"
        );
        assert_eq!(
            r.session.effective(),
            &reference,
            "seed {seed}: replicas disagree"
        );
    }
    let dataset = replicas[0].session.dataset().clone();
    let mut joined: BTreeMap<CoderId, CoderDoc> = BTreeMap::new();
    for (intended, _, bytes) in &folder.written {
        let doc = coder::parse(bytes, &project_id(), &dataset)
            .unwrap_or_else(|e| panic!("seed {seed}: wrote an invalid file: {e:?}"));
        assert_eq!(&doc.coder.file_name(), intended);
        let merged = match joined.remove(&doc.coder) {
            Some(acc) => coder::join(&acc, &doc).unwrap(),
            None => doc,
        };
        joined.insert(merged.coder.clone(), merged);
    }
    let docs: Vec<&CoderDoc> = joined.values().collect();
    assert_eq!(
        Effective::build(&[], &docs),
        reference,
        "seed {seed}: the state is not the join of everything written"
    );
    stats.conflicted_copies = folder.conflicts;
    stats
}

proptest! {
    #[test]
    fn replicas_converge_on_the_join_of_everything_written(seed in any::<u64>()) {
        simulate(seed);
    }
}

/// The faults the simulation is meant to inject really happen.
#[test]
fn every_fault_occurs() {
    let mut total = Stats::default();
    for seed in 0..100 {
        let s = simulate(seed);
        total.commands += s.commands;
        total.writes += s.writes;
        total.failed_writes += s.failed_writes;
        total.truncated_reads += s.truncated_reads;
        total.hidden += s.hidden;
        total.gone += s.gone;
        total.restarts += s.restarts;
        total.skipped_versions += s.skipped_versions;
        total.conflicted_copies += s.conflicted_copies;
    }
    let counts = [
        total.commands,
        total.writes,
        total.failed_writes,
        total.truncated_reads,
        total.hidden,
        total.gone,
        total.restarts,
        total.skipped_versions,
        total.conflicted_copies,
    ];
    assert!(counts.iter().all(|c| *c > 0), "{total:?}");
}
