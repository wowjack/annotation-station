//! The project as a whole: its coders and anything that needs attention.

use std::collections::BTreeSet;

use serde::Serialize;

use super::codebook::{BookRef, book_ref, codes_in};
use super::left_out;
use crate::format::batch::ImportRecipe;
use crate::ids::{BatchId, CodebookId, CoderId, ProjectId};
use crate::merge::{Decision, StateFlag, Won};
use crate::session::Session;
use crate::setup::Setup;

/// The project, its coders and anything that needs attention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ProjectInfo {
    pub project: ProjectId,
    pub name: String,
    pub created: u64,
    pub app: String,
    /// Where the units come from, in the order they were added.
    pub batches: Vec<BatchInfo>,
    pub fields: Vec<String>,
    pub units: usize,
    pub coders: Vec<CoderInfo>,
    /// Units that at least one coder has coded, with any codebook.
    pub units_coded: usize,
    /// The codebook the state is seen through, and the one I code with.
    pub codebook: BookRef,
    pub my_codebook: CodebookId,
    /// Codings made with other codebooks than this one, which do not show in it.
    pub elsewhere: usize,
    /// My codings made with another codebook than the one I code with.
    pub outdated: usize,
    /// How many units I should look at again (SPEC §4.12).
    pub to_recheck: usize,
    /// Codes in the codebook.
    pub codes: usize,
    pub me: Option<CoderId>,
    /// What the columns are for.
    pub setup: Setup,
    /// Who saved that, and when; `null` if it is what `project.json` says.
    pub setup_by: Option<CoderId>,
    pub setup_t: Option<u64>,
    /// Whether units are coded independently (SPEC §4.11), and who said so last and when.
    pub independent: bool,
    pub independent_decided: Option<Decision>,
    /// Names in the codes column that no code has.
    pub unmatched_codes: Vec<String>,
    pub flags: Vec<StateFlag>,
}

/// Units that were added together, from one import (FORMATS §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct BatchInfo {
    pub id: BatchId,
    pub added: u64,
    /// `null` for the one the project was created with.
    pub by: Option<CoderId>,
    pub import: ImportRecipe,
    pub units: usize,
    /// Who left them out, and when; `null` if they count.
    pub left_out: Option<Decision>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CoderInfo {
    pub id: CoderId,
    pub name: String,
    /// For the codes column (SPEC §6.5), its field: nobody can be this coder.
    pub column: Option<String>,
    /// Units this coder has coded, with any codebook.
    pub units_coded: usize,
    /// Units whose codes by this coder are left out.
    pub left_out: usize,
    /// The codebook this coder codes with.
    pub uses: CodebookId,
}

/// How many of my codings were made with another codebook than the one I code with.
fn outdated(session: &Session) -> usize {
    let mine = session.my_codebook();
    let eff = session.effective();
    let Some(me) = session.identity().and_then(|me| eff.coders.get(me)) else {
        return 0;
    };
    let with_this = if eff.codebook == mine {
        0
    } else {
        me.codes.len()
    };
    with_this + me.elsewhere.values().filter(|book| **book != mine).count()
}

pub(super) fn project(session: &Session) -> ProjectInfo {
    let p = &session.project().info;
    let (setup, saved) = session.setup();
    let eff = session.effective();
    let mut flags = eff.flags.clone();
    flags.extend_from_slice(session.clocks_ahead());
    flags.sort();
    ProjectInfo {
        project: p.project.clone(),
        name: p.name.clone(),
        created: p.created,
        app: p.app.clone(),
        batches: (session.project().data.batches().iter())
            .map(|b| BatchInfo {
                id: b.id.clone(),
                added: b.added,
                by: b.by.clone(),
                import: b.import.clone(),
                units: b.dataset.len(),
                left_out: left_out::of_batch(session, &b.id),
            })
            .collect(),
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
                left_out: left_out::codings(session, id, &c.left_out),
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
        elsewhere: eff.coders.values().map(|c| c.elsewhere.len()).sum(),
        outdated: outdated(session),
        to_recheck: session.to_recheck().len(),
        codes: codes_in(eff),
        me: session.identity().cloned(),
        setup: setup.clone(),
        setup_by: saved.map(|s| s.by.clone()),
        setup_t: saved.map(|s| s.t),
        independent: eff.is_independent(),
        independent_decided: eff.independent.as_ref().map(Won::decided),
        unmatched_codes: eff
            .column
            .as_ref()
            .map(|c| c.unmatched.clone())
            .unwrap_or_default(),
        flags,
    }
}
