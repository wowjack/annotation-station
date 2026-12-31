//! A project opened by one coder (`crates/core/ARCHITECTURE.md` §5).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::codes_column;
use crate::command::{self, Command, Plan};
use crate::data::Rulings;
use crate::error::{CoreError, Result};
use crate::export::{self, ExportRequest, Exported};
use crate::format::ProjectFile;
use crate::format::coder::{self, CoderDoc};
use crate::ids::{CodebookId, CoderId, UnitId};
use crate::merge::{Effective, StateFlag, Won};
use crate::model::{
    CopyNumber, Dataset, MAX_CODER_NAME, MAX_TIME_MS, Reg, Stamp, check_text, next_stamp,
};
use crate::project::Project;
use crate::query::{self, Query, QueryResult};
use crate::recheck::News;
use crate::setup::Setup;
use crate::view::engine::{self, search_text};

/// A stamp this far ahead of the clock of the machine opening the project is reported (5 minutes).
pub const CLOCK_AHEAD_MS: u64 = 5 * 60 * 1000;

/// Who "I" am.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Identity {
    /// A coder who already has a file in the project. `copy` is the number under which they worked
    /// in this copy of it before. If it is new to them, or that is not known any more, it gets one.
    Existing {
        coder: CoderId,
        #[cfg_attr(feature = "typegen", ts(optional))]
        copy: Option<CopyNumber>,
    },
    /// A new coder; the id is made from the name.
    New { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Executed {
    pub revision: u64,
    /// Ids of nodes created.
    pub created: Vec<String>,
    /// Units or nodes changed; 1 for a name or the setup.
    pub affected: usize,
}

/// One opened project as seen by one coder.
#[derive(Debug, Clone)]
pub struct Session {
    /// Every file of the project. What I do changes my own document in it.
    project: Project,
    /// What `project.json` says the columns are for, or the default.
    setup: Setup,
    /// What the coders decided about units and batches.
    rulings: Rulings,
    /// The units that count by that, with the values that count.
    dataset: Arc<Dataset>,
    /// The units of the data that do not.
    absent: BTreeSet<UnitId>,
    /// Lowercased field values per unit that counts, for search.
    search_text: Vec<String>,
    /// Coders whose stamps were far ahead of the clock when the project was opened.
    ahead: Vec<StateFlag>,
    me: Option<CoderId>,
    /// Which of my copies of the project this is.
    copy: CopyNumber,
    /// The codebook the state is seen through, if not the one I code with.
    viewing: Option<CodebookId>,
    effective: Effective,
    /// The units that I should look at again (SPEC §4.12).
    to_recheck: BTreeSet<UnitId>,
    /// The highest stamp in the project or issued since (FORMATS §1.4).
    clock: u64,
    revision: u64,
}

pub(crate) fn check_now(now_ms: u64) -> Result<()> {
    if (1..=MAX_TIME_MS).contains(&now_ms) {
        Ok(())
    } else {
        Err(CoreError::invalid_request(
            "the current time is out of range",
        ))
    }
}

impl Session {
    /// Opens a project from all of its files.
    pub fn open(files: &[ProjectFile], now_ms: u64) -> Result<Self> {
        Ok(Self::new(Project::read(files)?, now_ms))
    }

    pub fn new(project: Project, now_ms: u64) -> Self {
        let written = || project.coders.values().map(|d| (&d.coder, d.max_stamp()));
        // Nobody can be named for the first import: whoever made the project was no coder yet.
        let imported = project.data.batches().iter();
        let imported = imported.filter_map(|b| Some((b.by.as_ref()?, b.added)));
        let mut last: BTreeMap<&CoderId, u64> = BTreeMap::new();
        for (coder, t) in written().chain(imported) {
            let last = last.entry(coder).or_default();
            *last = t.max(*last);
        }
        let ahead = (last.into_iter())
            .filter_map(|(coder, t)| {
                let by_ms = t.checked_sub(now_ms).filter(|ms| *ms > CLOCK_AHEAD_MS)?;
                let coder = coder.clone();
                Some(StateFlag::ClockAhead { coder, by_ms })
            })
            .collect();
        let added = project.data.batches().iter().map(|b| b.added);
        let mut session = Self {
            setup: project.info.setup.clone(),
            rulings: Rulings::default(),
            dataset: Arc::clone(project.data.all()),
            absent: BTreeSet::new(),
            search_text: search_text(project.data.all()),
            ahead,
            me: None,
            copy: CopyNumber::FIRST,
            viewing: None,
            effective: Effective::default(),
            to_recheck: BTreeSet::new(),
            clock: (written().map(|(_, t)| t).chain(added))
                .max()
                .unwrap_or_default(),
            revision: 0,
            project,
        };
        session.rebuild();
        session.revision = 0;
        session
    }

    /// Chooses who "I" am, once per session. Returns the coder id.
    pub fn set_identity(
        &mut self,
        who: Identity,
        now_ms: u64,
        entropy: [u8; 16],
    ) -> Result<CoderId> {
        if self.me.is_some() {
            return Err(CoreError::invalid_request(
                "the identity was already chosen; open the project again to switch",
            ));
        }
        check_now(now_ms)?;
        let me = match who {
            Identity::Existing { coder, copy } => {
                let Some(doc) = self.project.coders.get(&coder) else {
                    return Err(CoreError::unknown_coder(&coder));
                };
                let known = doc.known();
                let new = || CopyNumber::generate(&entropy, |n| known.contains_key(&n));
                self.copy = copy.or_else(new).ok_or_else(|| {
                    CoreError::invalid_request("no free number was found for this copy; try again")
                })?;
                coder
            }
            Identity::New { name } => {
                check_text("A coder name", &name, 1, MAX_CODER_NAME, false)?;
                // The effective state also has the coder of the codes column.
                let id = CoderId::generate(&name, &entropy, |id| {
                    self.effective.coders.contains_key(id) || self.project.coders.contains_key(id)
                })
                .ok_or_else(|| {
                    CoreError::invalid_request("no free coder id was found; try again")
                })?;
                self.clock = next_stamp(self.clock, now_ms)?;
                let name = Reg::new(self.clock, name);
                let doc = CoderDoc::new(self.project.info.project.clone(), id.clone(), name);
                self.project.coders.insert(id.clone(), doc);
                id
            }
        };
        self.me = Some(me.clone());
        self.rebuild();
        Ok(me)
    }

    /// The number of this copy, for [`Identity::Existing`] the next time.
    pub fn copy(&self) -> CopyNumber {
        self.copy
    }

    /// Applies one user action as the current coder, with one stamp.
    pub fn execute(
        &mut self,
        command: Command,
        now_ms: u64,
        entropy: [u8; 16],
    ) -> Result<Executed> {
        check_now(now_ms)?;
        let mine = self
            .own_document()
            .ok_or_else(|| CoreError::invalid_request("choose who you are first"))?;
        let (t, copy) = (next_stamp(self.clock, now_ms)?, self.copy);
        let at = Stamp { t, copy };
        let mut plan = command::plan(&command, self, mine, at, entropy)?;
        let changes = plan.changes();
        plan.mine.went_on(mine, at);
        let Plan {
            mine,
            created,
            affected,
            ..
        } = plan;
        if changes {
            // Never keep what could not be read back from the file.
            coder::check_limits(&mine)?;
            self.clock = t;
            self.project.coders.insert(mine.coder.clone(), mine);
            self.rebuild();
        }
        Ok(Executed {
            revision: self.revision,
            created,
            affected,
        })
    }

    pub fn query(&self, query: &Query) -> Result<QueryResult> {
        query::run(self, query)
    }

    /// A file to download, made from the current state.
    pub fn export(&self, request: &ExportRequest) -> Result<Exported> {
        export::run(self, request)
    }

    /// The current coder's file, as it is to be saved.
    pub fn own_file(&self) -> Option<ProjectFile> {
        self.own_document().map(coder::file)
    }

    /// Increases whenever a call changed anything observable through `query`.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn identity(&self) -> Option<&CoderId> {
        self.me.as_ref()
    }

    pub fn effective(&self) -> &Effective {
        &self.effective
    }

    /// The units that count, with the values that count.
    pub fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    /// What the coders decided about units and batches.
    pub fn rulings(&self) -> &Rulings {
        &self.rulings
    }

    /// What a view is evaluated against, with `me` as the current coder.
    pub fn view_context(&self) -> engine::Context<'_> {
        engine::Context {
            dataset: &self.dataset,
            effective: &self.effective,
            me: self.me.as_ref(),
            search_text: &self.search_text,
            to_recheck: &self.to_recheck,
        }
    }

    /// The units that I should look at again, and what I learned of that is why.
    pub fn to_recheck(&self) -> &BTreeSet<UnitId> {
        &self.to_recheck
    }

    pub fn news(&self) -> Option<News<'_>> {
        let (data, rulings) = (&self.project.data, &self.rulings);
        let mine = self.own_document()?;
        News::of(mine, &self.effective, &self.dataset, data, rulings)
    }

    /// Every file, with what I did since the project was opened.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// What the columns are for, and the entry that says so if a coder saved it.
    pub fn setup(&self) -> (&Setup, Option<&Won<Setup>>) {
        let saved = self.effective.setup.as_ref();
        (saved.map_or(&self.setup, |won| &won.v), saved)
    }

    /// The highest stamp seen or issued.
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Coders whose stamps were far ahead of the clock when the project was opened.
    pub fn clocks_ahead(&self) -> &[StateFlag] {
        &self.ahead
    }

    /// The current coder's document: everything they wrote.
    pub fn own_document(&self) -> Option<&CoderDoc> {
        self.project.coders.get(self.me.as_ref()?)
    }

    /// The codebook the current coder codes with: the original one before an identity is
    /// chosen.
    pub fn my_codebook(&self) -> CodebookId {
        self.own_document().map(CoderDoc::uses).unwrap_or_default()
    }

    /// Sees the state through another codebook (for comparing, agreement and summaries), or
    /// with `None` through the one I code with again.
    pub fn set_viewing(&mut self, codebook: Option<CodebookId>) -> Result<()> {
        if let Some(id) = &codebook {
            self.effective.known_book(id)?;
        }
        self.viewing = codebook;
        self.rebuild();
        Ok(())
    }

    /// The state seen through one of the project's codebooks.
    pub fn seen_through(&self, codebook: &CodebookId) -> Result<Cow<'_, Effective>> {
        self.effective.known_book(codebook)?;
        Ok(if &self.effective.codebook == codebook {
            Cow::Borrowed(&self.effective)
        } else {
            Cow::Owned(self.effective_of(codebook))
        })
    }

    /// The effective state seen through `codebook`, computed afresh.
    pub fn effective_of(&self, codebook: &CodebookId) -> Effective {
        let mut effective = Effective::build(&self.documents(), codebook, &self.absent);
        let setup = effective.setup.as_ref().map_or(&self.setup, |won| &won.v);
        if let Some(column) = setup.codes.clone() {
            let book = column.codebook();
            effective.refer_to(&book);
            // Whether its names say anything follows from the codebook that they are for.
            let own = (&book != codebook)
                .then(|| Effective::build(&self.documents(), &book, &self.absent));
            codes_column::add(&column, &self.dataset, &mut effective, own.as_ref());
        }
        effective
    }

    fn documents(&self) -> Vec<&CoderDoc> {
        self.project.coders.values().collect()
    }

    /// Recomputes which units count and the effective state from every document, and bumps the
    /// revision.
    fn rebuild(&mut self) {
        let rulings = Rulings::of(&self.documents());
        if rulings != self.rulings {
            let data = &self.project.data;
            self.dataset = data.counting(&rulings);
            self.search_text = search_text(&self.dataset);
            self.absent = (data.all().units().iter().map(|u| &u.id))
                .filter(|id| self.dataset.unit(id).is_none())
                .cloned()
                .collect();
            self.rulings = rulings;
        }
        let codebook = self.viewing.clone().unwrap_or_else(|| self.my_codebook());
        self.effective = self.effective_of(&codebook);
        self.to_recheck = self.news().map(|news| news.units()).unwrap_or_default();
        self.revision += 1;
    }
}
