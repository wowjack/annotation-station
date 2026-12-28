//! Which of several coders' registers counts (FORMATS §5.3): the one with the highest stamp, and
//! among equal stamps the one of the coder with the highest id.

use std::collections::{BTreeMap, BTreeSet};

use super::Decision;
use crate::format::coder::CoderDoc;
use crate::ids::CoderId;
use crate::model::Reg;

/// What somebody decided for everybody, and when: the register that counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Won<T> {
    pub t: u64,
    pub by: CoderId,
    pub v: T,
}

/// The same with the value where it is in the document.
pub(crate) type Win<'a, T> = Won<&'a T>;

impl<T> Won<T> {
    pub fn decided(&self) -> Decision {
        let (t, by) = (self.t, self.by.clone());
        Decision { t, by }
    }
}

impl<T: Clone> Won<&T> {
    pub fn cloned(self) -> Won<T> {
        let Self { t, by, v } = self;
        let v = v.clone();
        Won { t, by, v }
    }
}

/// The one that counts of a register, which every document has at the same place.
pub(crate) fn winner<'a, T>(
    docs: impl IntoIterator<Item = &'a CoderDoc>,
    reg: impl Fn(&'a CoderDoc) -> Option<&'a Reg<T>>,
) -> Option<Win<'a, T>> {
    let regs = docs
        .into_iter()
        .filter_map(|doc| Some((&doc.coder, reg(doc)?)));
    let (by, reg) = regs.max_by_key(|(by, reg)| (reg.t, *by))?;
    Some(Won {
        t: reg.t,
        by: by.clone(),
        v: &reg.v,
    })
}

/// The same for each entry of a map of registers.
pub(crate) fn winners<'a, K: Clone + Ord + 'a, T: Clone + 'a>(
    docs: &[&'a CoderDoc],
    map: impl Fn(&'a CoderDoc) -> Option<&'a BTreeMap<K, Reg<T>>>,
) -> BTreeMap<K, Won<T>> {
    let maps = docs.iter().filter_map(|doc| map(doc));
    let keys: BTreeSet<&K> = maps.flat_map(BTreeMap::keys).collect();
    let docs = || docs.iter().copied();
    let won = |key: &K| {
        Some((
            key.clone(),
            winner(docs(), |doc| map(doc)?.get(key))?.cloned(),
        ))
    };
    keys.into_iter().filter_map(won).collect()
}
