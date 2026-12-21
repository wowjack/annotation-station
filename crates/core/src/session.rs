//! A project opened by one coder (`crates/core/ARCHITECTURE.md` §5).

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::codes_column;
use crate::command::{self, Command, Context};
use crate::compat::{self, Compatibility};
use crate::error::{CoreError, Result};
use crate::export::{self, ExportRequest, Exported};
use crate::format::coder::{self, CoderDoc};
use crate::format::project::{self, ProjectJson};
use crate::format::{FileVersion, ProjectFile, units};
use crate::ids::{CodebookId, CoderId};
use crate::merge::{Effective, SetupEntry, StateFlag};
use crate::model::{Dataset, MAX_CODER_NAME, MAX_TIME_MS, Reg, check_text};
use crate::query::{self, Query, QueryResult};
use crate::setup::Setup;

/// A stamp this far ahead of the loading machine's clock is reported (5 minutes).
pub const CLOCK_AHEAD_MS: u64 = 5 * 60 * 1000;

/// Who "I" am.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum Identity {
    /// A coder who already has a file in the project.
    Existing { coder: CoderId },
    /// A new coder; the id is made from the name.
    New { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum FileStatus {
    Ok,
    Invalid,
    NewerVersion,
    WrongProject,
    TooLarge,
    /// The embedder could not read it at all.
    Unreadable,
}

/// The state of one file in `coders/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct FileReport {
    pub name: String,
    pub status: FileStatus,
    /// Whose file it is, if known.
    pub coder: Option<CoderId>,
    /// A copy whose content is already in `<coder>.json`: safe to delete by hand.
    pub redundant: bool,
    /// Why it could not be used.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct SavePlan {
    pub write: bool,
    pub blocked: Option<SaveBlock>,
}

/// Why the current coder's file must not be written (FORMATS §6 rule 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub enum SaveBlock {
    NoIdentity,
    /// The last attempt to read my file failed.
    OwnFileUnreadable,
    /// My file was read but is not a valid file of mine.
    OwnFileInvalid,
    /// A file of mine was written by a newer version of the app.
    NewerVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct Executed {
    pub revision: u64,
    /// Ids of nodes created.
    pub created: Vec<String>,
    /// Units or nodes changed; 1 for a name or the setup.
    pub affected: usize,
}

#[derive(Debug, Clone)]
struct FileEntry {
    status: FileStatus,
    detail: Option<String>,
    /// The last valid document read from this file during the session.
    doc: Option<CoderDoc>,
    /// The coder of `doc`, or of a newer-version file that names one.
    coder: Option<CoderId>,
    /// The bytes last passed to `put_file`; `None` after a failed read.
    bytes: Option<Vec<u8>>,
    /// How far the document's stamps were ahead of the clock when it was loaded.
    ahead_ms: Option<u64>,
    /// The version `doc` was read from, and what converting it lost.
    version: Option<(FileVersion, Vec<String>)>,
}

/// One opened project as seen by one coder.
#[derive(Debug, Clone)]
pub struct Session {
    /// `project.json` and `data/units.json` as loaded, for bundles.
    project_json: Vec<u8>,
    units_json: Vec<u8>,
    project: ProjectJson,
    /// The versions `project.json` and `data/units.json` are in, and what converting
    /// `project.json` lost.
    versions: (FileVersion, FileVersion, Vec<String>),
    /// What `project.json` says the columns are for, or the default.
    setup: Setup,
    dataset: Dataset,
    /// Lowercased field values per unit, for search (`view::engine::search_text`).
    search_text: Vec<String>,
    files: BTreeMap<String, FileEntry>,
    me: Option<CoderId>,
    /// The current coder's document: the join of everything they wrote in this session
    /// and every valid document of theirs read in it. It only grows, so nothing is ever
    /// dropped because a file changed on disk.
    mine: Option<CoderDoc>,
    /// The codebook the state is seen through, if not the one I code with.
    viewing: Option<CodebookId>,
    effective: Effective,
    /// The highest stamp seen in a valid document or issued (FORMATS §1.4).
    clock: u64,
    revision: u64,
}

fn check_now(now_ms: u64) -> Result<()> {
    if (1..=MAX_TIME_MS).contains(&now_ms) {
        Ok(())
    } else {
        Err(CoreError::invalid_request(
            "the current time is out of range",
        ))
    }
}

impl Session {
    /// Parses `project.json` and `data/units.json`. Fails if either is invalid or their
    /// project ids differ.
    pub fn open(project_json: &[u8], units_json: &[u8]) -> Result<Self> {
        let project = project::read(project_json).map_err(|e| e.with("file", "project.json"))?;
        let units = units::read(units_json).map_err(|e| e.with("file", "data/units.json"))?;
        let versions = (project.version, units.version, project.losses);
        let (project, units) = (project.doc, units.doc);
        if units.project != project.project {
            return Err(CoreError::invalid_file(format!(
                "data/units.json belongs to project {}, but project.json is {}",
                units.project, project.project
            )));
        }
        project
            .validate_setup(units.dataset.fields())
            .map_err(|e| e.with("file", "project.json"))?;
        let setup = match &project.setup {
            Some(setup) => setup.clone(),
            None => Setup::default_for(units.dataset.fields()),
        };
        let mut session = Self {
            project_json: project_json.to_vec(),
            units_json: units_json.to_vec(),
            effective: Effective::default(),
            project,
            versions,
            setup,
            search_text: crate::view::engine::search_text(&units.dataset),
            dataset: units.dataset,
            files: BTreeMap::new(),
            me: None,
            mine: None,
            viewing: None,
            clock: 0,
            revision: 0,
        };
        session.rebuild();
        session.revision = 0;
        Ok(session)
    }

    /// A file in `coders/` was read. Never fails: the outcome is in the report. If the
    /// bytes are not a valid file, the previous valid document of this name stays in use.
    pub fn put_file(&mut self, name: &str, bytes: &[u8], now_ms: u64) -> FileReport {
        if let Some(entry) = self.files.get(name)
            && entry.bytes.as_deref() == Some(bytes)
        {
            return self.report(name, entry);
        }
        let parsed = coder::read(bytes, &self.project.project, &self.dataset);
        let previous = self.files.remove(name);
        let mut entry = previous.unwrap_or(FileEntry {
            status: FileStatus::Ok,
            detail: None,
            doc: None,
            coder: None,
            bytes: None,
            ahead_ms: None,
            version: None,
        });
        entry.bytes = Some(bytes.to_vec());
        match parsed {
            Ok(read) => {
                let doc = read.doc;
                entry.version = Some((read.version, read.losses));
                let max = doc.max_stamp();
                self.clock = self.clock.max(max);
                entry.ahead_ms = max
                    .checked_sub(now_ms)
                    .filter(|ahead| *ahead > CLOCK_AHEAD_MS);
                entry.status = FileStatus::Ok;
                entry.detail = None;
                entry.coder = Some(doc.coder.clone());
                if self.me.as_ref() == Some(&doc.coder) {
                    self.mine = Some(match self.mine.take() {
                        Some(mine) => coder::join(&mine, &doc).unwrap_or(mine),
                        None => doc.clone(),
                    });
                }
                entry.doc = Some(doc);
            }
            Err(e) => {
                entry.status = match e.detail.get("problem").map(String::as_str) {
                    Some("too_large") => FileStatus::TooLarge,
                    Some("newer_version") => FileStatus::NewerVersion,
                    Some("wrong_project") => FileStatus::WrongProject,
                    _ => FileStatus::Invalid,
                };
                if entry.status == FileStatus::NewerVersion {
                    entry.coder = coder::peek_coder(bytes).or(entry.coder.take());
                }
                entry.detail = Some(e.message);
            }
        }
        let report = self.report(name, &entry);
        self.files.insert(name.to_owned(), entry);
        self.rebuild();
        report
    }

    /// A file in `coders/` could not be read at all (an I/O error named `why`).
    pub fn file_unreadable(&mut self, name: &str, why: &str) {
        let entry = self.files.entry(name.to_owned()).or_insert(FileEntry {
            status: FileStatus::Unreadable,
            detail: None,
            doc: None,
            coder: None,
            bytes: None,
            ahead_ms: None,
            version: None,
        });
        entry.status = FileStatus::Unreadable;
        entry.detail = Some(why.to_owned());
        entry.bytes = None;
        self.revision += 1;
    }

    /// A file in `coders/` no longer exists. Its content stops counting, except that the
    /// current coder's own work is kept.
    pub fn file_gone(&mut self, name: &str) {
        if self.files.remove(name).is_some() {
            self.rebuild();
        }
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
        let (me, mine) = match who {
            Identity::Existing { coder } => {
                if !self
                    .files
                    .values()
                    .any(|f| f.coder.as_ref() == Some(&coder))
                {
                    return Err(CoreError::invalid_request(format!(
                        "there is no coder {coder} in this project"
                    )));
                }
                let mut mine: Option<CoderDoc> = None;
                for doc in self
                    .files
                    .values()
                    .filter_map(|f| f.doc.as_ref())
                    .filter(|d| d.coder == coder)
                {
                    mine = Some(match mine {
                        Some(m) => coder::join(&m, doc)?,
                        None => doc.clone(),
                    });
                }
                (coder, mine)
            }
            Identity::New { name } => {
                check_text("A coder name", &name, 1, MAX_CODER_NAME, false)?;
                let id = CoderId::generate(&name, &entropy, |id| {
                    self.effective.coders.contains_key(id)
                        || self.files.contains_key(&id.file_name())
                        || self.files.values().any(|f| f.coder.as_ref() == Some(id))
                })
                .ok_or_else(|| {
                    CoreError::invalid_request("no free coder id was found; try again")
                })?;
                let t = self.next_stamp(now_ms)?;
                let doc =
                    CoderDoc::new(self.project.project.clone(), id.clone(), Reg::new(t, name));
                (id, Some(doc))
            }
        };
        self.me = Some(me.clone());
        self.mine = mine;
        self.rebuild();
        Ok(me)
    }

    fn next_stamp(&mut self, now_ms: u64) -> Result<u64> {
        let t = now_ms.max(self.clock.saturating_add(1));
        if t > MAX_TIME_MS {
            return Err(CoreError::invalid_request(
                "no stamp is left: a file's clock is at the end of time",
            ));
        }
        self.clock = t;
        Ok(t)
    }

    /// Applies one user action as the current coder, with one stamp.
    pub fn execute(
        &mut self,
        command: Command,
        now_ms: u64,
        entropy: [u8; 16],
    ) -> Result<Executed> {
        check_now(now_ms)?;
        let mine = self.mine.as_ref().ok_or_else(|| {
            CoreError::invalid_request("choose who you are first (or your file cannot be read)")
        })?;
        let through = |id: &CodebookId| self.effective_of(id);
        let ctx = Context {
            dataset: &self.dataset,
            effective: &self.effective,
            mine,
            setup: self.setup().0,
            search_text: &self.search_text,
            entropy,
            through: &through,
        };
        let plan = command::plan(&command, &ctx)?;
        // Only creating things can take a file past the limits: never write one that
        // could not be read back. The stamp does not matter here, only its length.
        if !plan.created.is_empty() {
            let mut next = mine.clone();
            command::apply(plan.writes.clone(), &plan.codebook, MAX_TIME_MS, &mut next);
            coder::check_limits(&next)?;
        }
        if !plan.writes.is_empty() {
            let t = self.next_stamp(now_ms)?;
            if let Some(mine) = self.mine.as_mut() {
                command::apply(plan.writes, &plan.codebook, t, mine);
            }
            self.rebuild();
        }
        Ok(Executed {
            revision: self.revision,
            created: plan.created,
            affected: plan.affected,
        })
    }

    pub fn query(&self, query: &Query) -> Result<QueryResult> {
        query::run(self, query)
    }

    /// A file to download, made from the current state.
    pub fn export(&self, request: &ExportRequest) -> Result<Exported> {
        export::run(self, request)
    }

    /// The project folder: `project.json` and `data/units.json` exactly as loaded, and
    /// one canonical file per coder with everything known of their work.
    pub fn project_files(&self) -> Vec<ProjectFile> {
        let mut files = vec![
            ProjectFile {
                path: project::PATH.to_owned(),
                bytes: self.project_json.clone(),
            },
            ProjectFile {
                path: units::PATH.to_owned(),
                bytes: self.units_json.clone(),
            },
        ];
        files.extend(self.documents().iter().map(|doc| ProjectFile {
            path: format!("coders/{}", doc.coder.file_name()),
            bytes: coder::write(doc),
        }));
        files
    }

    /// Should the embedder write the current coder's file now? (FORMATS §6)
    pub fn save_plan(&self) -> SavePlan {
        let blocked = self.save_block();
        let write = blocked.is_none()
            && self.me.as_ref().is_some_and(|me| {
                self.files
                    .get(&me.file_name())
                    .and_then(|f| f.bytes.as_deref())
                    != Some(&self.own_file_bytes())
            });
        SavePlan { write, blocked }
    }

    fn save_block(&self) -> Option<SaveBlock> {
        let Some(me) = &self.me else {
            return Some(SaveBlock::NoIdentity);
        };
        if self
            .files
            .values()
            .any(|f| f.status == FileStatus::NewerVersion && f.coder.as_ref() == Some(me))
        {
            return Some(SaveBlock::NewerVersion);
        }
        if let Some(own) = self.files.get(&me.file_name()) {
            match own.status {
                FileStatus::Unreadable => return Some(SaveBlock::OwnFileUnreadable),
                FileStatus::NewerVersion => return Some(SaveBlock::NewerVersion),
                FileStatus::Invalid | FileStatus::WrongProject | FileStatus::TooLarge => {
                    return Some(SaveBlock::OwnFileInvalid);
                }
                FileStatus::Ok if own.doc.as_ref().is_some_and(|d| &d.coder != me) => {
                    return Some(SaveBlock::OwnFileInvalid);
                }
                FileStatus::Ok => {}
            }
        }
        if self.mine.is_none() {
            return Some(SaveBlock::OwnFileInvalid);
        }
        None
    }

    /// Canonical bytes of the current coder's file; empty without an identity.
    pub fn own_file_bytes(&self) -> Vec<u8> {
        self.mine.as_ref().map(coder::write).unwrap_or_default()
    }

    /// The name of the current coder's file in `coders/`.
    pub fn own_file_name(&self) -> Option<String> {
        self.me.as_ref().map(CoderId::file_name)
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

    pub fn dataset(&self) -> &Dataset {
        &self.dataset
    }

    /// What a view is evaluated against, with `me` as the current coder.
    pub fn view_context(&self) -> crate::view::engine::Context<'_> {
        crate::view::engine::Context {
            dataset: &self.dataset,
            effective: &self.effective,
            me: self.me.as_ref(),
            search_text: &self.search_text,
        }
    }

    pub fn project(&self) -> &ProjectJson {
        &self.project
    }

    /// What the columns are for, and the entry that says so if a coder saved it.
    pub fn setup(&self) -> (&Setup, Option<&SetupEntry>) {
        let saved = self.effective.setup.as_ref();
        (saved.map_or(&self.setup, |e| &e.setup), saved)
    }

    /// The highest stamp seen or issued.
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Reports for every known file, by name.
    pub fn file_reports(&self) -> Vec<FileReport> {
        self.files
            .iter()
            .map(|(name, entry)| self.report(name, entry))
            .collect()
    }

    /// The versions of the project's readable files: `project.json`, `data/units.json`
    /// and every coder file whose last valid content is in use.
    pub fn compatibility(&self) -> Compatibility {
        let (project, units, lost) = &self.versions;
        let own = vec![
            (project::PATH.to_owned(), *project, lost.clone()),
            (units::PATH.to_owned(), *units, Vec::new()),
        ];
        let mut files = Vec::new();
        for (name, entry) in &self.files {
            if let (Some((version, lost)), Some(_)) = (&entry.version, &entry.doc) {
                let path = if name.contains('/') {
                    name.clone()
                } else {
                    format!("coders/{name}")
                };
                files.push((path, *version, lost.clone()));
            }
        }
        compat::report(own, files)
    }

    /// Flags about files: coders whose stamps are far ahead of the clock.
    pub fn file_flags(&self) -> Vec<StateFlag> {
        let mut ahead: BTreeMap<&CoderId, u64> = BTreeMap::new();
        for f in self.files.values() {
            if let (Some(c), Some(ms)) = (&f.coder, f.ahead_ms) {
                let e = ahead.entry(c).or_default();
                *e = (*e).max(ms);
            }
        }
        ahead
            .into_iter()
            .map(|(coder, by_ms)| StateFlag::ClockAhead {
                coder: coder.clone(),
                by_ms,
            })
            .collect()
    }

    fn report(&self, name: &str, entry: &FileEntry) -> FileReport {
        let redundant = match (&entry.doc, &entry.coder) {
            (Some(doc), Some(c)) if entry.status == FileStatus::Ok && name != c.file_name() => self
                .files
                .get(&c.file_name())
                .and_then(|main| main.doc.as_ref().filter(|_| main.status == FileStatus::Ok))
                .filter(|main| &main.coder == c)
                .is_some_and(|main| coder::join(main, doc).is_ok_and(|j| &j == main)),
            _ => false,
        };
        FileReport {
            name: name.to_owned(),
            status: entry.status,
            coder: entry.coder.clone(),
            redundant,
            detail: entry.detail.clone(),
        }
    }

    /// One document per coder, by coder id: the join of their files, and for the current
    /// coder what `mine` holds.
    pub(crate) fn documents(&self) -> Vec<Cow<'_, CoderDoc>> {
        let mut by_coder: BTreeMap<&CoderId, Cow<CoderDoc>> = BTreeMap::new();
        for doc in self.files.values().filter_map(|f| f.doc.as_ref()) {
            if Some(&doc.coder) == self.me.as_ref() {
                continue;
            }
            match by_coder.get_mut(&doc.coder) {
                // Both are of this coder and project, so joining them cannot fail.
                Some(known) => {
                    if let Ok(joined) = coder::join(known, doc) {
                        *known = Cow::Owned(joined);
                    }
                }
                None => drop(by_coder.insert(&doc.coder, Cow::Borrowed(doc))),
            }
        }
        if let Some(mine) = &self.mine {
            by_coder.insert(&mine.coder, Cow::Borrowed(mine));
        }
        by_coder.into_values().collect()
    }

    /// The current coder's document: everything they wrote.
    pub fn own_document(&self) -> Option<&CoderDoc> {
        self.mine.as_ref()
    }

    /// The codebook the current coder codes with: the original one before an identity is
    /// chosen.
    pub fn my_codebook(&self) -> CodebookId {
        self.mine.as_ref().map(CoderDoc::uses).unwrap_or_default()
    }

    /// Sees the state through another codebook (for comparing, agreement and summaries), or
    /// with `None` through the one I code with again.
    pub fn set_viewing(&mut self, codebook: Option<CodebookId>) -> Result<()> {
        if let Some(id) = &codebook
            && !self.effective.books.get(id).is_some_and(|b| !b.unknown)
        {
            return Err(
                CoreError::invalid_request(format!("there is no codebook {id}"))
                    .with("codebook", id),
            );
        }
        self.viewing = codebook;
        self.rebuild();
        Ok(())
    }

    /// The effective state seen through `codebook`, computed afresh.
    pub fn effective_of(&self, codebook: &CodebookId) -> Effective {
        let documents = self.documents();
        let mut effective = Effective::build(
            &documents.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
            codebook,
        );
        let setup = effective.setup.as_ref().map_or(&self.setup, |e| &e.setup);
        if let Some(column) = setup.codes.clone() {
            codes_column::add(&column, &self.dataset, &mut effective);
        }
        effective
    }

    /// Recomputes the effective state from every document and bumps the revision.
    fn rebuild(&mut self) {
        let codebook = self.viewing.clone().unwrap_or_else(|| self.my_codebook());
        self.effective = self.effective_of(&codebook);
        self.revision += 1;
    }
}
