//! Adding the units of a file to a project (SPEC §2.7): what of it the project has already, and the
//! batch that comes of the rest.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Imported, PREVIEW_UNITS, PreviewUnit, Skipped};
use crate::data::Data;
use crate::error::{CoreError, Result};
use crate::format::ProjectFile;
use crate::format::batch::{Batch, ImportRecipe};
use crate::format::coder::{self, RowVersion};
use crate::hash::fnv1a64;
use crate::ids::{BatchId, UnitId, fresh};
use crate::model::{Dataset, Stamp, Unit, next_stamp};
use crate::project::Project;
use crate::session::{Session, check_now};

/// What the units of a file are to a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Addition {
    /// The fields of the file.
    pub fields: Vec<String>,
    /// Those of them that the project does not have, and those that only the project has.
    pub new_fields: Vec<String>,
    pub missing_fields: Vec<String>,
    /// How many units the project does not have.
    pub new: usize,
    /// How many it has, with the same values.
    pub same: usize,
    /// How many are left out in the project.
    pub left_out: usize,
    /// How many it has with other values.
    pub changed: usize,
    /// How many it does not have by their id, though it has a unit with the same values.
    pub repeated: usize,
    /// The first [`PREVIEW_UNITS`] of the new ones, and of the repeated ones.
    pub units: Vec<PreviewUnit>,
    pub repeats: Vec<PreviewUnit>,
    /// What differs in the first [`PREVIEW_UNITS`] of the changed ones.
    pub changes: Vec<ChangedUnit>,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ChangedUnit {
    pub id: String,
    /// In the order of the file's fields.
    pub fields: Vec<ChangedField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct ChangedField {
    pub field: String,
    /// What the project says, and what the file does.
    pub mine: String,
    pub theirs: String,
}

/// What is to become of units that are there in some way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Adding {
    /// Those that the project has with other values get the ones of the file.
    pub update: bool,
    /// Those with the values of a unit that has another id are units of their own.
    pub repeat: bool,
}

/// What a unit of the file is to the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    New,
    Same,
    LeftOut,
    Changed,
    Repeated,
}

/// The units of a file beside those of a project.
struct Comparison<'a> {
    session: &'a Session,
    there: &'a Dataset,
    file: &'a Dataset,
    /// Where the project has each field of the file, if it does.
    columns: Vec<Option<usize>>,
}

/// A field that a file and the project say something else about, and what each says.
type Difference<'a> = (&'a String, &'a str, &'a str);

impl<'a> Comparison<'a> {
    fn new(session: &'a Session, file: &'a Dataset) -> Self {
        let there = session.dataset();
        let fields = file.fields().iter();
        Self {
            columns: fields.map(|field| there.field_index(field)).collect(),
            session,
            there,
            file,
        }
    }

    /// What the file says about a unit that the project does not. What it has no field for stays
    /// as it is; what the project has none for is empty there.
    fn differences(
        &self,
        known: &'a Unit,
        unit: &'a Unit,
    ) -> impl Iterator<Item = Difference<'a>> + use<'a, '_> {
        let mine = self
            .columns
            .iter()
            .map(|at| at.map_or("", |i| known.value(i)));
        let theirs = self.file.fields().iter().zip(&unit.values);
        (mine.zip(theirs))
            .map(|(mine, (field, theirs))| (field, mine, theirs.as_str()))
            .filter(|(_, mine, theirs)| mine != theirs)
    }

    /// What each unit of the file is to the project, in the order of the file.
    fn known(&self) -> Vec<Known> {
        let rulings = &self.session.rulings().units;
        let mut by_values = None;
        let known = |unit: &Unit| {
            if let Some(known) = self.there.unit(&unit.id) {
                let same = self.differences(known, unit).next().is_none();
                return if same { Known::Same } else { Known::Changed };
            }
            if rulings.get(&unit.id).is_some_and(|r| !r.v.counts) {
                return Known::LeftOut;
            }
            let by_values = by_values.get_or_insert_with(|| ByValues::of(self));
            if by_values.take(self.file, unit) {
                Known::Repeated
            } else {
                Known::New
            }
        };
        self.file.units().iter().map(known).collect()
    }
}

/// The values of a unit by field, without the empty ones.
fn said<'a>(dataset: &'a Dataset, unit: &'a Unit) -> BTreeMap<&'a str, &'a str> {
    let values = dataset.fields().iter().zip(&unit.values);
    let values = values.filter(|(_, value)| !value.is_empty());
    values.map(|(f, v)| (f.as_str(), v.as_str())).collect()
}

/// A hash of these texts that is the same on every machine.
fn hash_of<'a>(texts: impl Iterator<Item = &'a str>) -> u64 {
    let mut bytes = Vec::new();
    for text in texts {
        // So that no two lists of texts are the same bytes.
        bytes.extend((text.len() as u64).to_le_bytes());
        bytes.extend(text.as_bytes());
    }
    fnv1a64(&bytes)
}

/// The units of the project that the file does not have by their id, to be found by their values.
struct ByValues<'a>(BTreeMap<u64, Vec<(&'a Dataset, &'a Unit)>>);

impl<'a> ByValues<'a> {
    fn of(compared: &Comparison<'a>) -> Self {
        let (session, there) = (compared.session, compared.there);
        let (data, rulings) = (&session.project().data, session.rulings());
        let left_out = rulings.units.iter().filter(|(_, ruling)| !ruling.v.counts);
        let left_out = left_out.filter_map(|(id, _)| {
            let dataset: &Dataset = &data.chosen(id, rulings)?.dataset;
            Some((dataset, dataset.unit(id)?))
        });
        let counting = there.units().iter().map(|unit| (there, unit));
        let mut units: BTreeMap<u64, Vec<(&Dataset, &Unit)>> = BTreeMap::new();
        for (dataset, unit) in counting.chain(left_out) {
            if compared.file.unit(&unit.id).is_none() {
                let key = Self::key(&said(dataset, unit));
                units.entry(key).or_default().push((dataset, unit));
            }
        }
        Self(units)
    }

    fn key(said: &BTreeMap<&str, &str>) -> u64 {
        hash_of(said.iter().flat_map(|(field, value)| [*field, *value]))
    }

    /// Whether there is one with the same values. Each is found once.
    fn take(&mut self, file: &Dataset, unit: &Unit) -> bool {
        let wanted = said(file, unit);
        let Some(alike) = self.0.get_mut(&Self::key(&wanted)) else {
            return false;
        };
        let found = alike.iter().position(|(d, u)| said(d, u) == wanted);
        found.map(|i| alike.swap_remove(i)).is_some()
    }
}

/// What the file has that the project does not.
pub(super) fn preview(session: &Session, imported: Imported) -> Addition {
    let file = &imported.dataset;
    let compared = Comparison::new(session, file);
    let there = compared.there;
    let known = compared.known();
    let count = |what: Known| known.iter().filter(|k| **k == what).count();
    let units = |what: Known| {
        let units = known.iter().zip(file.units());
        let units = units
            .filter(move |(k, _)| **k == what)
            .map(|(_, unit)| unit);
        units.take(PREVIEW_UNITS)
    };
    let changes = units(Known::Changed).filter_map(|unit| {
        let differences = compared.differences(there.unit(&unit.id)?, unit);
        let fields = differences.map(|(field, mine, theirs)| ChangedField {
            field: field.clone(),
            mine: mine.to_owned(),
            theirs: theirs.to_owned(),
        });
        Some(ChangedUnit {
            id: unit.id.to_string(),
            fields: fields.collect(),
        })
    });
    Addition {
        fields: file.fields().to_vec(),
        new_fields: only_in(file, there),
        missing_fields: only_in(there, file),
        new: count(Known::New),
        same: count(Known::Same),
        left_out: count(Known::LeftOut),
        changed: count(Known::Changed),
        repeated: count(Known::Repeated),
        units: units(Known::New).map(PreviewUnit::of).collect(),
        repeats: units(Known::Repeated).map(PreviewUnit::of).collect(),
        changes: changes.collect(),
        skipped: imported.skipped,
        warnings: imported.warnings,
    }
}

/// The fields of `these` that `those` does not have.
fn only_in(these: &Dataset, those: &Dataset) -> Vec<String> {
    let fields = these.fields().iter();
    let fields = fields.filter(|field| those.field_index(field).is_none());
    fields.cloned().collect()
}

/// Every file of the project with the units of `imported` added to it, as a batch of the current
/// coder's.
pub(super) fn add(
    session: &Session,
    imported: &Imported,
    import: ImportRecipe,
    how: Adding,
    now_ms: u64,
    entropy: &[u8; 16],
) -> Result<Vec<ProjectFile>> {
    check_now(now_ms)?;
    let before = session
        .own_document()
        .ok_or_else(|| CoreError::invalid_request("choose who you are first"))?;
    let compared = Comparison::new(session, &imported.dataset);
    let t = next_stamp(session.clock(), now_ms)?;
    let project = session.project();
    let batch = Batch {
        project: project.info.project.clone(),
        id: fresh(entropy, BatchId::generate, |id| {
            project.data.batch(id).is_some()
        })?,
        added: t,
        by: Some(before.coder.clone()),
        import,
        dataset: Arc::new(coming_in(&compared, how)?),
    };
    let batches = project.data.batches().iter().cloned();
    let data = Data::new(batches.chain([batch.clone()]).collect())?;
    // Where somebody decided for a version, this one only counts if it is said.
    let ids = batch.dataset.units().iter().map(|unit| &unit.id);
    let counts = |id: &UnitId| {
        let version = data.version(id, session.rulings());
        version.is_some_and(|version| version.id == batch.id)
    };
    let at = Stamp {
        t,
        copy: session.copy(),
    };
    let mut mine = before.clone();
    for id in ids.clone().filter(|id| !counts(id)) {
        let batch = batch.id.clone();
        let version = RowVersion {
            batch,
            counts: true,
        };
        mine.rows.insert(id.clone(), at.reg(version));
    }
    // Whatever I have coded is there, so in the batch it has other values.
    let coded = |id: &&UnitId| {
        let codes = before.units.get(*id).and_then(|regs| regs.codes.as_ref());
        compared.there.unit(id).is_some() && codes.is_some_and(|codes| codes.v.is_some())
    };
    for id in ids.filter(coded) {
        mine.unit_mut(id).noticed = Some(at.reg(batch.id.clone()));
    }
    mine.went_on(before, at);
    coder::check_limits(&mine)?;

    let mut coders = project.coders.clone();
    coders.insert(mine.coder.clone(), mine);
    let info = project.info.clone();
    let files = Project { info, data, coders }.files();
    // Never hand out what could not be opened again.
    Project::read(&files)?;
    Ok(files)
}

/// The units of the file that are added. One that gets other values keeps those for which the file
/// has no field.
fn coming_in(compared: &Comparison, how: Adding) -> Result<Dataset> {
    let Comparison { there, file, .. } = compared;
    let known = compared.known();
    let updates = how.update && known.contains(&Known::Changed);
    let kept = if updates {
        only_in(there, file)
    } else {
        Vec::new()
    };
    let places: Vec<_> = (kept.iter().filter_map(|f| there.field_index(f))).collect();
    let comes_in = |known: &Known| match known {
        Known::New => true,
        Known::Changed => how.update,
        Known::Repeated => how.repeat,
        Known::Same | Known::LeftOut => false,
    };
    let units = known.iter().zip(file.units());
    let units = units.filter(|(known, _)| comes_in(known)).map(|(_, unit)| {
        let before = there.unit(&unit.id);
        let kept = places.iter().map(|at| before.map_or("", |u| u.value(*at)));
        Unit {
            id: unit.id.clone(),
            values: (unit.values.iter().cloned())
                .chain(kept.map(str::to_owned))
                .collect(),
        }
    });
    let units: Vec<Unit> = units.collect();
    if units.is_empty() {
        return Err(CoreError::invalid_request(
            "nothing in the file is new to the project",
        ));
    }
    Dataset::new([file.fields(), &kept].concat(), units)
}

/// Ids for units that are only called by their rows, which say nothing about those of another
/// file: with a hash of all the file says before them (FORMATS §3).
pub(super) fn told_apart(dataset: &Dataset) -> Result<Dataset> {
    let units = dataset.units().iter();
    let texts = units.flat_map(|unit| {
        let id = std::iter::once(unit.id.as_str());
        id.chain(unit.values.iter().map(String::as_str))
    });
    let fields = dataset.fields().iter().map(String::as_str);
    let file = hash_of(fields.chain(texts)) >> 32;
    let units = dataset.units().iter().map(|unit| {
        let id = UnitId::parse(&format!("{file:08x}|{}", unit.id));
        Ok(Unit {
            id: id.map_err(|e| CoreError::import(e.message))?,
            values: unit.values.clone(),
        })
    });
    Dataset::new(dataset.fields().to_vec(), units.collect::<Result<_>>()?)
}
