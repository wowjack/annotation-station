//! A synthetic project at the design target (`crates/core/ARCHITECTURE.md` §18) and the
//! operations whose budgets are checked. `run.mjs` times them from JavaScript.

use std::collections::{BTreeMap, BTreeSet};

use annotation_station_core::command::Command;
use annotation_station_core::data::Data;
use annotation_station_core::format::ProjectFile;
use annotation_station_core::format::batch::{Batch, ImportRecipe, SourceInfo};
use annotation_station_core::format::coder::{
    CodeSet, CoderDoc, Comment, CommentedOn, Said, UnitRegs,
};
use annotation_station_core::format::project::ProjectJson;
use annotation_station_core::ids::{
    BatchId, CodeId, CodebookId, CoderId, CommentId, GroupId, NodeId, ProjectId, UnitId,
};
use annotation_station_core::incoming::{
    Choice, Decisions, Incoming, Listing, MergeFilter, Section, Which,
};
use annotation_station_core::model::{Dataset, Reg, Unit};
use annotation_station_core::project::Project;
use annotation_station_core::session::{Identity, Session};
use annotation_station_core::setup::Setup;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

/// splitmix64: deterministic data.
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
    fn bytes(&mut self) -> [u8; 16] {
        let (a, b) = (self.next().to_le_bytes(), self.next().to_le_bytes());
        let mut out = [0; 16];
        for (o, i) in out.iter_mut().zip(a.iter().chain(b.iter())) {
            *o = *i;
        }
        out
    }
}

fn err(e: impl std::fmt::Debug) -> JsError {
    JsError::new(&format!("{e:?}"))
}

#[wasm_bindgen]
pub struct Bench {
    files: Vec<ProjectFile>,
    session: Session,
    step: u64,
    /// My copy before the others had coded anything, and a file with all they did.
    merge: (Session, Vec<u8>),
    incoming: Incoming,
}

/// What is there to merge if everybody first worked on their own: `project` without the codings
/// of the others in my copy, and with 60 codes renamed and 20 added by the next coder in theirs,
/// 30 of which I have renamed too.
fn to_merge(project: &Project, t: u64, rng: &mut Rng) -> Result<(Session, Vec<u8>), JsError> {
    let mut coders = project.coders.keys().cloned();
    let mut work = |project: Project, first: usize, new: usize| -> Result<Session, JsError> {
        let mut s = Session::new(project, t);
        let coder = coders.next().ok_or_else(|| JsError::new("no coders"))?;
        let who = Identity::Existing { coder, copy: None };
        s.set_identity(who, t, rng.bytes()).map_err(err)?;
        let codes: Vec<NodeId> = s.effective().displayed();
        let renamed = codes.into_iter().skip(first).take(60);
        let renamed = renamed.map(|id| serde_json::json!({"command": "edit_node", "id": id, "name": format!("Called by {first}")}));
        let new = (0..new).map(|n| serde_json::json!({"command": "create_node", "kind": "code", "name": format!("New {n}")}));
        for command in renamed.chain(new) {
            let command = serde_json::from_value(command).map_err(err)?;
            s.execute(command, t, rng.bytes()).map_err(err)?;
        }
        Ok(s)
    };
    let mut before = project.clone();
    for doc in before.coders.values_mut().skip(1) {
        doc.units.clear();
    }
    let mine = work(before, 0, 0)?;
    let theirs = work(project.clone(), 30, 20)?;
    let request = serde_json::json!({"export": "bundle", "exported_ms": t, "date": "2026-12-04"});
    let request = serde_json::from_value(request).map_err(err)?;
    let file = theirs.export(&request).map_err(err)?;
    Ok((mine, file.bytes))
}

#[wasm_bindgen]
impl Bench {
    /// `units` units, `coders` coders (each coding about 90% of the units with 1–3
    /// codes), `nodes` codebook nodes (one group per five).
    #[wasm_bindgen(constructor)]
    pub fn new(units: usize, coders: usize, nodes: usize) -> Result<Bench, JsError> {
        let mut rng = Rng(42);
        let project = ProjectId::generate(&rng.bytes());
        let fields: Vec<String> = ["participant", "question", "response"]
            .map(String::from)
            .to_vec();
        let unit_ids: Vec<UnitId> = (0..units)
            .map(|i| UnitId::parse(&format!("R_{i:05}|Q{}", i % 7)).map_err(err))
            .collect::<Result<_, _>>()?;
        let dataset = Dataset::new(
            fields.clone(),
            unit_ids
                .iter()
                .enumerate()
                .map(|(i, id)| Unit {
                    id: id.clone(),
                    values: vec![format!("P{}", i / 7), format!("Q{}", i % 7), "An answer of about a hundred characters, as survey responses often are, give or take.".into()],
                })
                .collect(),
        )
        .map_err(err)?;
        let info = ProjectJson {
            project: project.clone(),
            name: "Benchmark".into(),
            created: 1,
            app: "0".into(),
            setup: Setup::default_for(&fields),
        };
        let batch = Batch {
            project: project.clone(),
            id: BatchId::generate(&rng.bytes()),
            added: 1,
            by: None,
            import: ImportRecipe {
                importer: "long-table".into(),
                options: BTreeMap::new(),
                sources: vec![SourceInfo {
                    name: "b.csv".into(),
                    size: 1,
                    modified: 1,
                }],
            },
            dataset: dataset.into(),
        };

        let groups: Vec<GroupId> = (0..nodes / 5)
            .map(|_| GroupId::generate(&rng.bytes()))
            .collect();
        let codes: Vec<CodeId> = (0..nodes - groups.len())
            .map(|_| CodeId::generate(&rng.bytes()))
            .collect();
        let coder_ids: Vec<CoderId> = (0..coders)
            .map(|i| CoderId::parse(&format!("coder{i}-{:04x}", i)).map_err(err))
            .collect::<Result<_, _>>()?;
        let mut t = 1_800_000_000_000u64;
        let mut stamp = || {
            t += 1;
            t
        };
        let book = CodebookId::original();
        let mut docs = Vec::new();
        for (ci, coder) in coder_ids.iter().enumerate() {
            let mut doc = CoderDoc::new(
                project.clone(),
                coder.clone(),
                Reg::new(stamp(), format!("Coder {ci}")),
            );
            if ci == 0 {
                let in_group = |n: usize| groups.get(n).cloned();
                let group = |(n, id): (usize, &GroupId)| {
                    let parent = in_group(n / 4).filter(|p| n % 4 != 0 && p != id);
                    (NodeId::Group(id.clone()), format!("Group {n}"), parent)
                };
                let code = |(n, id): (usize, &CodeId)| {
                    let parent = in_group(n % groups.len().max(1));
                    (NodeId::Code(id.clone()), format!("Code {n}"), parent)
                };
                let nodes = groups.iter().enumerate().map(group);
                for (id, name, parent) in nodes.chain(codes.iter().enumerate().map(code)) {
                    let regs = [Said::Name(name), Said::Parent(parent)];
                    let regs = regs.map(|said| Reg::new(stamp(), said));
                    doc.book_mut(&book)
                        .nodes
                        .insert(id, regs.into_iter().collect());
                }
            }
            for u in &unit_ids {
                if rng.below(10) == 0 {
                    continue;
                }
                let set: BTreeSet<CodeId> = (0..1 + rng.below(3))
                    .filter_map(|_| codes.get(rng.below(codes.len())).cloned())
                    .collect();
                let mut regs = UnitRegs {
                    codes: Some(Reg::new(stamp(), Some(CodeSet(set.clone())))),
                    ..UnitRegs::default()
                };
                if rng.below(10) == 0 {
                    let t = stamp();
                    let comment = Comment {
                        text: "A short comment about this answer.".into(),
                        reply_to: None,
                        posted: t,
                        deleted: false,
                    };
                    let id = CommentId::generate(&rng.bytes());
                    regs.comments.insert(id, Reg::new(t, comment));
                }
                if rng.below(20) == 0 {
                    regs.discuss = Some(Reg::new(stamp(), true));
                }
                doc.units.insert(u.clone(), regs);
                if ci == 0 && rng.below(3) == 0 {
                    let agreed = Reg::new(stamp(), Some(CodeSet(set)));
                    doc.book_mut(&book).consensus.insert(u.clone(), agreed);
                }
            }
            docs.push(doc);
        }
        let project = Project {
            info,
            data: Data::new(vec![batch]).map_err(err)?,
            coders: docs.into_iter().map(|d| (d.coder.clone(), d)).collect(),
        };
        let merge = to_merge(&project, t, &mut rng)?;
        let incoming = Incoming::open(&merge.0, &merge.1, Decisions::default()).map_err(err)?;
        let files = project.files();
        let mut session = Session::open(&files, t).map_err(err)?;
        let first = coder_ids
            .first()
            .cloned()
            .ok_or_else(|| JsError::new("no coders"))?;
        let who = Identity::Existing {
            coder: first,
            copy: None,
        };
        session.set_identity(who, t, rng.bytes()).map_err(err)?;
        Ok(Bench {
            files,
            session,
            step: t,
            merge,
            incoming,
        })
    }

    /// Opens somebody's file to merge it. Returns how much there is in it to look at.
    pub fn merge_open(&mut self) -> Result<usize, JsError> {
        let (mine, file) = &self.merge;
        self.incoming = Incoming::open(mine, file, Decisions::default()).map_err(err)?;
        Ok(self.incoming.changes().count())
    }

    /// Decides about one change, and finds out what follows for all of them and what the merge
    /// viewer shows then: the counts, a list and that change in full. Returns the length of that.
    pub fn merge_decide(&mut self) -> Result<usize, JsError> {
        self.step += 1;
        // The longest list there is.
        let codings = MergeFilter {
            show: Listing::Everything,
            section: Some(Section::Codings),
            by: None,
        };
        let open = self.incoming.changes().find(|c| c.is_open());
        let change = open.or_else(|| self.incoming.changes().next());
        let change = change.ok_or_else(|| JsError::new("nothing is new"))?;
        let choice = if self.step.is_multiple_of(2) {
            Choice::Take {}
        } else {
            Choice::Leave {}
        };
        let change = change.change.clone();
        let which = Which::One {
            change: change.clone(),
        };
        self.incoming.decide([which], Some(choice));
        let shown = (
            self.incoming.overview(0),
            self.incoming.list(&codings, 0),
            self.incoming.detail(&change),
        );
        Ok(serde_json::to_string(&shown)?.len())
    }

    /// Finishes the merge. Returns how many files the project then has.
    pub fn merge_accept(&mut self) -> Result<usize, JsError> {
        let everything = [false, true].map(|asked| Which::All {
            section: None,
            by: None,
            asked,
        });
        self.incoming.decide(everything, Some(Choice::Take {}));
        let merged = self.incoming.accept(self.step, [1; 16]).map_err(err)?;
        Ok(merged.project.files().len())
    }

    /// One command (a comment): plan, apply, and a full rebuild of the effective state.
    pub fn command(&mut self) -> Result<(), JsError> {
        self.step += 1;
        let text = format!("comment {}", self.step);
        let unit = self
            .session
            .dataset()
            .units()
            .first()
            .map(|u| u.id.clone())
            .ok_or_else(|| JsError::new("no units"))?;
        self.session
            .execute(
                Command::AddComment {
                    on: CommentedOn::Unit { unit },
                    text,
                    reply_to: None,
                },
                self.step,
                // Its lowest bytes first, since an id is made from the first few.
                self.step
                    .to_le_bytes()
                    .repeat(2)
                    .try_into()
                    .unwrap_or([0; 16]),
            )
            .map_err(err)?;
        Ok(())
    }

    /// The canonical bytes of the current coder's file; returns their length.
    pub fn own_file(&self) -> usize {
        self.session.own_file().map_or(0, |f| f.bytes.len())
    }

    /// Opens the project from its files: every one is read and checked.
    pub fn open(&self) -> Result<(), JsError> {
        Session::open(&self.files, self.step).map(drop).map_err(err)
    }

    /// Writes every file of the project; returns how long they are together.
    pub fn files(&self) -> usize {
        let files = self.session.project().files();
        files.iter().map(|f| f.bytes.len()).sum()
    }

    /// Answers a query as the web app asks it. Returns the length of the answer.
    pub fn query(&self, query: &str) -> Result<usize, JsError> {
        let answer = self.session.query(&serde_json::from_str(query)?);
        Ok(serde_json::to_string(&answer.map_err(err)?)?.len())
    }

    /// Returns the size of an export in bytes.
    pub fn export(&self, request: &str) -> Result<usize, JsError> {
        let file = self.session.export(&serde_json::from_str(request)?);
        Ok(file.map_err(err)?.bytes.len())
    }

    /// The size in bytes of all files together.
    pub fn files_size(&self) -> usize {
        self.files.iter().map(|f| f.bytes.len()).sum()
    }
}
