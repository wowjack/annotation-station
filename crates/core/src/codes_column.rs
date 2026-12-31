//! The codes a column of the data lists by name (SPEC §6.5), as the work of one more coder.
//! Worked out from the data and the codebook after `merge`, never written to a file.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{CodeId, CoderId, NodeId};
use crate::merge::{CoderState, Effective};
use crate::model::Dataset;
use crate::setup::{CodesColumn, name_key};

/// What became of the codes column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnState {
    /// The id its codes are shown under.
    pub coder: CoderId,
    /// Names in the data that no code has, each once.
    pub unmatched: Vec<String>,
}

/// Which code each name stands for: what the setup says, else the code called that, the
/// first in the codebook if several are. Codes that are gone come last: they still resolve
/// to what they were merged into, or to nothing once deleted.
fn codes_by_name(column: &CodesColumn, eff: &Effective) -> BTreeMap<String, CodeId> {
    let mut out: BTreeMap<String, CodeId> = column
        .names
        .iter()
        .filter(|(_, code)| eff.resolved.contains_key(*code))
        .map(|(name, code)| (name_key(name), code.clone()))
        .collect();
    let displayed = eff.displayed();
    for id in displayed.iter().chain(eff.nodes.keys()) {
        if let (NodeId::Code(code), Some(node)) = (id, eff.node(id))
            && !node.placeholder
        {
            out.entry(name_key(&node.name))
                .or_insert_with(|| code.clone());
        }
    }
    out
}

/// Adds the column's codes to the state, as those of one more coder who codes with the
/// column's codebook. If a coder of that name
/// has coded already, these are taken to be the same codes, put into a file by hand or by an
/// earlier version, and are not added a second time. `own` is the state seen through the column's
/// codebook, if that is another one.
pub fn add(column: &CodesColumn, dataset: &Dataset, eff: &mut Effective, own: Option<&Effective>) {
    let Some(field) = dataset.field_index(&column.field) else {
        return; // checked when the setup was read or written
    };
    let name = name_key(&column.label);
    let coded = |c: &CoderState| !c.codes.is_empty() || !c.elsewhere.is_empty();
    if (eff.coders.values()).any(|c| name_key(&c.name) == name && coded(c)) {
        return;
    }
    let Some(coder) = CoderId::for_column(&column.label, |id| eff.coders.contains_key(id)) else {
        return; // all 65536 ids are taken
    };
    let codes = codes_by_name(column, own.unwrap_or(eff));
    let book = column.codebook();
    let mut state = CoderState {
        name: column.label.clone(),
        uses: book.clone(),
        ..CoderState::default()
    };
    let mut unmatched: BTreeSet<&str> = BTreeSet::new();
    for unit in dataset.units() {
        let value = unit.value(field);
        // Which names of another codebook's codes match nothing is that codebook's business.
        if let Some(own) = own {
            let code = |name: &&str| own.resolve(codes.get(&name_key(name))?);
            if column.split(value).iter().any(|name| code(name).is_some()) {
                state.elsewhere.insert(unit.id.clone(), book.clone());
            }
            continue;
        }
        let mut set: BTreeSet<CodeId> = BTreeSet::new();
        for name in column.split(value) {
            match codes.get(&name_key(name)) {
                Some(code) => set.extend(eff.resolve(code).cloned()),
                None => drop(unmatched.insert(name)),
            }
        }
        if !set.is_empty() {
            state.codes.insert(unit.id.clone(), set);
        }
    }
    eff.column = Some(ColumnState {
        coder: coder.clone(),
        unmatched: unmatched.into_iter().map(String::from).collect(),
    });
    eff.coders.insert(coder, state);
}

/// Whether the column lists a code by this name.
pub fn lists(column: &CodesColumn, dataset: &Dataset, name: &str) -> bool {
    let key = name_key(name);
    dataset.field_index(&column.field).is_some_and(|f| {
        dataset
            .units()
            .iter()
            .any(|u| column.split(u.value(f)).iter().any(|n| name_key(n) == key))
    })
}
