//! The project's data (FORMATS §5.11): its batches of rows, and which units there are, with which
//! values, by what the coders decided about them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::error::{CoreError, Result};
use crate::format::batch::Batch;
use crate::format::coder::{CoderDoc, RowVersion};
use crate::ids::{BatchId, UnitId};
use crate::merge::winner::{Won, winners};
use crate::model::{Dataset, Unit, check_size};

/// Data files in a project (FORMATS §1.6).
pub const MAX_BATCHES: usize = 100;

/// Every batch of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    /// In the order they were added.
    batches: Vec<Batch>,
    /// Every unit of every batch, as if nobody had decided anything.
    all: Arc<Dataset>,
}

/// What the coders decided about units and batches: the winning registers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rulings {
    /// Which version of a unit counts, if it does.
    pub units: BTreeMap<UnitId, Won<RowVersion>>,
    /// Whether a batch counts.
    pub batches: BTreeMap<BatchId, Won<bool>>,
}

impl Rulings {
    pub fn of(docs: &[&CoderDoc]) -> Self {
        Self {
            units: winners(docs, |doc| Some(&doc.rows)),
            batches: winners(docs, |doc| Some(&doc.batches)),
        }
    }

    pub fn counts(&self, batch: &Batch) -> bool {
        self.batches.get(&batch.id).is_none_or(|ruling| ruling.v)
    }
}

impl Data {
    /// Puts the batches in order and checks the limits that concern all of them together.
    pub fn new(mut batches: Vec<Batch>) -> Result<Self> {
        batches.sort_by(|a, b| (a.added, &a.id).cmp(&(b.added, &b.id)));
        let Some(first) = batches.first() else {
            return Err(CoreError::invalid_file("the project has no data file"));
        };
        if batches.len() > MAX_BATCHES {
            return Err(CoreError::limit(format!(
                "the project has {} data files; at most {MAX_BATCHES} are allowed",
                batches.len()
            )));
        }
        let mut ids = BTreeSet::new();
        if let Some(twice) = batches.iter().find(|b| !ids.insert(&b.id)) {
            return Err(CoreError::invalid_file(format!(
                "the project has the batch {} twice",
                twice.id
            )));
        }
        let all = Arc::clone(&first.dataset);
        let mut data = Self { batches, all };
        if data.batches.len() > 1 {
            let units: BTreeSet<&UnitId> = (data.batches.iter())
                .flat_map(|b| b.dataset.units().iter().map(|u| &u.id))
                .collect();
            check_size(units.len(), data.fields().len())?;
            data.all = Arc::new(data.assemble(&Rulings::default()));
        }
        Ok(data)
    }

    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    pub fn batch(&self, id: &BatchId) -> Option<&Batch> {
        self.batches.iter().find(|b| &b.id == id)
    }

    /// Every unit there is, whether it counts or not: what the coders' files can refer to.
    pub fn all(&self) -> &Arc<Dataset> {
        &self.all
    }

    /// The units that count.
    pub fn counting(&self, rulings: &Rulings) -> Arc<Dataset> {
        if rulings == &Rulings::default() {
            Arc::clone(&self.all)
        } else {
            Arc::new(self.assemble(rulings))
        }
    }

    /// The batch as whose version a unit counts; `None` if it is left out.
    pub fn version(&self, unit: &UnitId, rulings: &Rulings) -> Option<&Batch> {
        let counts = (rulings.units.get(unit)).is_none_or(|ruling| ruling.v.counts);
        self.chosen(unit, rulings).filter(|_| counts)
    }

    /// The same, or as whose it would count were it not left out; `None` if every batch that has
    /// it is.
    pub fn chosen(&self, unit: &UnitId, rulings: &Rulings) -> Option<&Batch> {
        self.chosen_of(unit, rulings, |_| true)
    }

    /// The same, or as whose it counted last if every batch that has it is left out by now.
    pub fn last_chosen(&self, unit: &UnitId, rulings: &Rulings) -> Option<&Batch> {
        let left_out = |batch: &&Batch| {
            let ruling = rulings.batches.get(&batch.id);
            ruling.map(|ruling| (ruling.t, ruling.by.clone()))
        };
        self.chosen(unit, rulings).or_else(|| {
            let mut having = self
                .batches
                .iter()
                .filter(|b| b.dataset.unit(unit).is_some());
            let first = having.next()?;
            Some(having.fold(first, |last, batch| {
                if left_out(&batch) >= left_out(&last) {
                    batch
                } else {
                    last
                }
            }))
        })
    }

    /// The same if one more batch did not count.
    pub fn version_without(
        &self,
        unit: &UnitId,
        rulings: &Rulings,
        batch: &BatchId,
    ) -> Option<&Batch> {
        self.chosen_of(unit, rulings, |b| &b.id != batch)
    }

    fn chosen_of(
        &self,
        unit: &UnitId,
        rulings: &Rulings,
        which: impl Fn(&Batch) -> bool,
    ) -> Option<&Batch> {
        let chosen = rulings.units.get(unit).map(|ruling| &ruling.v.batch);
        let mut last = None;
        for batch in (self.batches.iter()).filter(|b| rulings.counts(b) && which(b)) {
            if batch.dataset.unit(unit).is_some() {
                last = Some(batch);
                if chosen == Some(&batch.id) {
                    break;
                }
            }
        }
        last
    }

    /// What a batch says about a unit, for every field that there is.
    pub fn values<'a>(&self, batch: &'a Batch, unit: &UnitId) -> Vec<&'a str> {
        let unit = batch.dataset.unit(unit);
        let value = |field: &String| Some(unit?.value(batch.dataset.field_index(field)?));
        let fields = self.all.fields().iter();
        fields.map(|field| value(field).unwrap_or("")).collect()
    }

    /// The fields of every batch, in the order they first appear.
    fn fields(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        (self.batches.iter())
            .flat_map(|b| b.dataset.fields())
            .filter(|f| seen.insert(f.as_str()))
            .cloned()
            .collect()
    }

    fn assemble(&self, rulings: &Rulings) -> Dataset {
        let fields = self.fields();
        // Where each batch has each field.
        let columns: BTreeMap<&BatchId, Vec<Option<usize>>> = (self.batches.iter())
            .map(|b| {
                let at = fields.iter().map(|f| b.dataset.field_index(f)).collect();
                (&b.id, at)
            })
            .collect();
        let mut seen: BTreeSet<&UnitId> = BTreeSet::new();
        let mut units = Vec::new();
        for id in (self.batches.iter().filter(|b| rulings.counts(b)))
            .flat_map(|b| b.dataset.units())
            .map(|u| &u.id)
            .filter(|id| seen.insert(*id))
        {
            let version = self.version(id, rulings);
            let Some((batch, unit)) = version.and_then(|b| Some((b, b.dataset.unit(id)?))) else {
                continue;
            };
            let value = |at: &Option<usize>| at.map_or("", |i| unit.value(i)).to_owned();
            units.push(Unit {
                id: id.clone(),
                values: (columns.get(&batch.id).into_iter().flatten())
                    .map(value)
                    .collect(),
            });
        }
        Dataset::indexed(fields, units)
    }
}
