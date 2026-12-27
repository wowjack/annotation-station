//! The project as a whole: its coders, its files and anything that needs attention.

use std::collections::BTreeSet;

use serde::Serialize;

use super::codebook::{BookRef, book_ref, codes_in};
use crate::format::project::ImportRecipe;
use crate::ids::{CodebookId, CoderId, ProjectId};
use crate::merge::{StateFlag, coding_codebook};
use crate::session::{FileReport, SavePlan, Session};
use crate::setup::Setup;

/// The project, its coders, its files and anything that needs attention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct ProjectInfo {
    pub project: ProjectId,
    pub name: String,
    pub created: u64,
    pub app: String,
    pub import: ImportRecipe,
    pub fields: Vec<String>,
    pub units: usize,
    pub coders: Vec<CoderInfo>,
    /// Units that at least one coder has coded, with any codebook.
    pub units_coded: usize,
    /// The codebook the state is seen through, and the one I code with.
    pub codebook: BookRef,
    pub my_codebook: CodebookId,
    /// Codings made with other codebooks than this one, which it leaves out.
    pub left_out: usize,
    /// My codings made with another codebook than the one I code with.
    pub outdated: usize,
    /// Codes in the codebook.
    pub codes: usize,
    pub me: Option<CoderId>,
    /// What the columns are for.
    pub setup: Setup,
    /// Who saved that, and when; `null` if it is what `project.json` says.
    pub setup_by: Option<CoderId>,
    pub setup_t: Option<u64>,
    /// Names in the codes column that no code has.
    pub unmatched_codes: Vec<String>,
    pub files: Vec<FileReport>,
    pub flags: Vec<StateFlag>,
    pub save: SavePlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export))]
pub struct CoderInfo {
    pub id: CoderId,
    pub name: String,
    /// For the codes column (SPEC §6.5), its field: nobody can be this coder.
    pub column: Option<String>,
    /// Units with at least one code, with any codebook.
    pub units_coded: usize,
    /// The codebook this coder codes with.
    pub uses: CodebookId,
}

pub(super) fn project(session: &Session) -> ProjectInfo {
    let p = session.project();
    let (setup, saved) = session.setup();
    let eff = session.effective();
    let mut flags = eff.flags.clone();
    flags.extend(session.file_flags());
    flags.sort();
    ProjectInfo {
        project: p.project.clone(),
        name: p.name.clone(),
        created: p.created,
        app: p.app.clone(),
        import: p.import.clone(),
        fields: session.dataset().fields().to_vec(),
        units: session.dataset().len(),
        coders: eff
            .coders
            .iter()
            .map(|(id, c)| CoderInfo {
                id: id.clone(),
                name: c.name.clone(),
                column: eff
                    .column
                    .as_ref()
                    .filter(|column| column.coder == *id)
                    .and(setup.codes.as_ref())
                    .map(|codes| codes.field.clone()),
                units_coded: c.codes.len() + c.elsewhere.len(),
                uses: c.uses.clone(),
            })
            .collect(),
        units_coded: eff
            .coders
            .values()
            .flat_map(|c| c.codes.keys().chain(c.elsewhere.keys()))
            .collect::<BTreeSet<_>>()
            .len(),
        codebook: book_ref(eff, &eff.codebook),
        my_codebook: session.my_codebook(),
        left_out: eff.coders.values().map(|c| c.elsewhere.len()).sum(),
        outdated: session.own_document().map_or(0, |doc| {
            let mine = doc.uses();
            (doc.units.values())
                .filter(|u| u.codes.as_ref().is_some_and(|c| !c.v.0.is_empty()))
                .filter(|u| coding_codebook(u) != mine)
                .count()
        }),
        codes: codes_in(eff),
        me: session.identity().cloned(),
        setup: setup.clone(),
        setup_by: saved.map(|s| s.by.clone()),
        setup_t: saved.map(|s| s.t),
        unmatched_codes: eff
            .column
            .as_ref()
            .map(|c| c.unmatched.clone())
            .unwrap_or_default(),
        files: session.file_reports(),
        flags,
        save: session.save_plan(),
    }
}
