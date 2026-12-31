//! Inter-rater agreement (`crates/core/ARCHITECTURE.md` §9): the statistics for nominal
//! data with any number of categories, and their use per code, where a coder's judgement
//! on a unit is "present", "absent" or missing.
//!
//! Sums are kept as integers as long as possible, so whether a statistic is defined is
//! decided exactly, not by comparing floating-point numbers.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::ids::{CodeId, CoderId, UnitId};
use crate::merge::Effective;

/// Why a statistic has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum Undefined {
    /// No unit was judged by the coders the statistic needs.
    NoComparison,
    /// Every judgement was the same, so agreement by chance is certain.
    NoVariation,
}

type Value = std::result::Result<f64, Undefined>;

/// A statistic, or why it has none, and how much it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Stat {
    pub value: Option<f64>,
    /// Set exactly when `value` is not.
    pub undefined: Option<Undefined>,
    /// Comparisons, coder pairs or units, depending on the statistic.
    pub n: u64,
}

impl Stat {
    fn new(value: Value, n: u64) -> Self {
        Self {
            value: value.ok(),
            undefined: value.err(),
            n,
        }
    }
}

/// How many units had these judgements: the judgements per category, and the units.
pub type Judged = (Vec<u64>, u64);

fn ratio(a: u64, b: u64) -> f64 {
    a as f64 / b as f64
}

fn square_sum(counts: &[u64]) -> u64 {
    counts.iter().map(|n| n * n).sum()
}

/// Judgements per category over all units.
fn category_totals<'a>(units: impl IntoIterator<Item = &'a Judged>) -> Vec<u64> {
    let mut totals: Vec<u64> = Vec::new();
    for (counts, times) in units {
        totals.resize(totals.len().max(counts.len()), 0);
        for (total, n) in totals.iter_mut().zip(counts) {
            *total += n * times;
        }
    }
    totals
}

/// Cohen's κ (§9.3) of a square table: rows are the first coder's categories, columns the
/// second's.
pub fn cohen(table: &[Vec<u64>]) -> Value {
    let rows = table.iter().map(|r| r.iter().sum::<u64>());
    let columns = (0..table.len()).map(|c| table.iter().filter_map(|r| r.get(c)).sum::<u64>());
    let n: u64 = rows.clone().sum();
    if n == 0 {
        return Err(Undefined::NoComparison);
    }
    let same: u64 = table.iter().enumerate().filter_map(|(i, r)| r.get(i)).sum();
    let by_chance: u64 = rows.zip(columns).map(|(r, c)| r * c).sum();
    if by_chance == n * n {
        return Err(Undefined::NoVariation);
    }
    let (po, pe) = (ratio(same, n), ratio(by_chance, n * n));
    Ok((po - pe) / (1.0 - pe))
}

/// Fleiss' κ (§9.4) over units that were all judged by the same number of coders.
pub fn fleiss(units: &[Judged]) -> Value {
    let units = || units.iter().filter(|(_, times)| *times > 0);
    let subjects: u64 = units().map(|(_, times)| times).sum();
    let coders: u64 = units().next().map_or(0, |(counts, _)| counts.iter().sum());
    if subjects == 0 || coders < 2 {
        return Err(Undefined::NoComparison);
    }
    let judgements = subjects * coders;
    let totals = category_totals(units());
    if totals.contains(&judgements) {
        return Err(Undefined::NoVariation);
    }
    let agreeing: u64 = units()
        .map(|(counts, times)| (square_sum(counts) - coders) * times)
        .sum();
    let p = ratio(agreeing, judgements * (coders - 1));
    let pe: f64 = totals.iter().map(|t| ratio(*t, judgements).powi(2)).sum();
    Ok((p - pe) / (1.0 - pe))
}

/// Krippendorff's α for nominal data (§9.5). Units with fewer than two judgements are
/// ignored.
pub fn krippendorff(units: &[Judged]) -> Value {
    let pairable: Vec<Judged> = units
        .iter()
        .filter(|(counts, times)| *times > 0 && counts.iter().sum::<u64>() >= 2)
        .cloned()
        .collect();
    let totals = category_totals(&pairable);
    let n: u64 = totals.iter().sum();
    if n == 0 {
        return Err(Undefined::NoComparison);
    }
    if totals.contains(&n) {
        return Err(Undefined::NoVariation);
    }
    // Each unit's ordered pairs of different judgements, divided by its judgements − 1.
    let observed: f64 = pairable
        .iter()
        .map(|(counts, times)| {
            let m: u64 = counts.iter().sum();
            ratio((m * m - square_sum(counts)) * times, m - 1)
        })
        .sum();
    let expected = ratio(n * n - square_sum(&totals), n - 1);
    Ok(1.0 - observed / expected)
}

/// The agreement of some coders over a set of units.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct AgreementInfo {
    /// The coders compared.
    pub coders: Vec<CoderId>,
    pub in_scope: u64,
    /// Units left out because only one of these coders coded them.
    pub one_coder: u64,
    /// Units left out because none of them coded them.
    pub no_coder: u64,
    /// Every live code, in codebook order.
    pub codes: Vec<CodeAgreement>,
    pub overall: OverallAgreement,
    /// Over all pairs of coders and the units both coded, the share where their whole
    /// codings are the same; `n` counts those comparisons.
    pub exact_set: Stat,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CodeAgreement {
    pub code: CodeId,
    /// `n` counts pairwise comparisons.
    pub percent: Stat,
    /// The mean over the pairs of coders for which it is defined; `n` counts those pairs.
    pub cohen: Stat,
    /// `n` counts the units all the coders coded.
    pub fleiss: Stat,
    /// `n` counts the units at least two of the coders coded.
    pub krippendorff: Stat,
}

/// Each statistic over the codes for which it is defined; absent if there are none.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct OverallAgreement {
    pub percent: Option<Spread>,
    pub cohen: Option<Spread>,
    pub fleiss: Option<Spread>,
    pub krippendorff: Option<Spread>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Spread {
    pub mean: f64,
    pub min: f64,
    pub max: f64,
    /// How many codes have a value.
    pub codes: usize,
}

fn spread(values: impl Iterator<Item = Option<f64>>) -> Option<Spread> {
    let values: Vec<f64> = values.flatten().collect();
    (!values.is_empty()).then(|| Spread {
        mean: values.iter().sum::<f64>() / values.len() as f64,
        min: values.iter().copied().fold(f64::INFINITY, f64::min),
        max: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        codes: values.len(),
    })
}

/// Cohen's κ of one code for one pair of coders; `n` counts the units both coded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PairAgreement {
    pub a: CoderId,
    pub b: CoderId,
    pub cohen: Stat,
}

/// What one pass over the units counts. A code's judgements are kept only where somebody
/// used it: the rest follow from the units counted for all codes.
pub struct Tally {
    coders: Vec<CoderId>,
    in_scope: u64,
    one_coder: u64,
    no_coder: u64,
    /// Pairs of coder indexes, each once.
    pairs: Vec<(usize, usize)>,
    /// Per pair: units both coded.
    both_coded: Vec<u64>,
    /// Comparisons in which the whole codings are the same.
    same_set: u64,
    /// Units by how many of the coders coded them, from two up.
    by_coders: BTreeMap<u64, u64>,
    codes: BTreeMap<CodeId, CodeTally>,
}

struct CodeTally {
    /// Per pair, over the units both coded: used by the first, by the second, by both.
    pairs: Vec<[u64; 3]>,
    /// Units by (how many coded it, how many of them used the code), where somebody did.
    used: BTreeMap<(u64, u64), u64>,
}

impl Tally {
    pub fn new<'u>(
        effective: &Effective,
        coders: &BTreeSet<CoderId>,
        units: impl Iterator<Item = &'u UnitId>,
    ) -> Self {
        let coders: Vec<CoderId> = coders.iter().cloned().collect();
        let pairs: Vec<(usize, usize)> = (0..coders.len())
            .flat_map(|i| (i + 1..coders.len()).map(move |j| (i, j)))
            .collect();
        let mut t = Self {
            in_scope: 0,
            one_coder: 0,
            no_coder: 0,
            both_coded: vec![0; pairs.len()],
            same_set: 0,
            by_coders: BTreeMap::new(),
            codes: BTreeMap::new(),
            coders,
            pairs,
        };
        let states: Vec<_> = t.coders.iter().map(|c| effective.coders.get(c)).collect();
        for unit in units {
            t.in_scope += 1;
            let sets: Vec<Option<&BTreeSet<CodeId>>> = states
                .iter()
                .map(|s| s.and_then(|s| s.codes.get(unit)))
                .collect();
            let coded = sets.iter().flatten().count() as u64;
            match coded {
                0 => t.no_coder += 1,
                1 => t.one_coder += 1,
                _ => t.count(&sets, coded),
            }
        }
        t
    }

    /// Counts one unit that at least two coders coded.
    fn count(&mut self, sets: &[Option<&BTreeSet<CodeId>>], coded: u64) {
        *self.by_coders.entry(coded).or_default() += 1;
        let set = |coder: usize| sets.get(coder).copied().flatten();
        for (&(i, j), both) in self.pairs.iter().zip(&mut self.both_coded) {
            if let (Some(a), Some(b)) = (set(i), set(j)) {
                *both += 1;
                self.same_set += u64::from(a == b);
            }
        }
        let used: BTreeSet<&CodeId> = sets.iter().flatten().copied().flatten().collect();
        for code in used {
            let tally = self.codes.entry(code.clone()).or_insert_with(|| CodeTally {
                pairs: vec![[0; 3]; self.pairs.len()],
                used: BTreeMap::new(),
            });
            let users = sets.iter().flatten().filter(|s| s.contains(code)).count() as u64;
            *tally.used.entry((coded, users)).or_default() += 1;
            for (&(i, j), [first, second, both]) in self.pairs.iter().zip(&mut tally.pairs) {
                if let (Some(a), Some(b)) = (set(i), set(j)) {
                    let (a, b) = (a.contains(code), b.contains(code));
                    *first += u64::from(a);
                    *second += u64::from(b);
                    *both += u64::from(a && b);
                }
            }
        }
    }

    /// For each pair, its 2×2 table for a code: absent and present by absent and present.
    fn tables(&self, code: &CodeId) -> Vec<[[u64; 2]; 2]> {
        let used = self.codes.get(code).map(|t| t.pairs.as_slice());
        self.both_coded
            .iter()
            .enumerate()
            .map(|(p, &n)| {
                let [first, second, both] =
                    used.and_then(|u| u.get(p)).copied().unwrap_or_default();
                [
                    [n + both - first - second, second - both],
                    [first - both, both],
                ]
            })
            .collect()
    }

    /// The units at least two coders coded, by how many judged the code absent and present.
    fn judged(&self, code: &CodeId) -> Vec<Judged> {
        let used = self.codes.get(code).map(|t| &t.used);
        let mut unused = self.by_coders.clone();
        let mut out = Vec::new();
        for (&(coded, users), &times) in used.into_iter().flatten() {
            if let Some(left) = unused.get_mut(&coded) {
                *left -= times;
            }
            out.push((vec![coded - users, users], times));
        }
        out.extend(
            unused
                .into_iter()
                .map(|(coded, times)| (vec![coded, 0], times)),
        );
        out.retain(|(_, times)| *times > 0);
        out
    }

    fn pair_stats(&self, code: &CodeId) -> Vec<Stat> {
        self.tables(code)
            .iter()
            .zip(&self.both_coded)
            .map(|(table, &n)| Stat::new(cohen(&table.map(Vec::from)), n))
            .collect()
    }

    /// Cohen's κ of a code for every pair of coders.
    pub fn pairs(&self, code: &CodeId) -> Vec<PairAgreement> {
        self.pairs
            .iter()
            .zip(self.pair_stats(code))
            .filter_map(|(&(i, j), cohen)| {
                Some(PairAgreement {
                    a: self.coders.get(i)?.clone(),
                    b: self.coders.get(j)?.clone(),
                    cohen,
                })
            })
            .collect()
    }

    fn code(&self, code: &CodeId) -> CodeAgreement {
        let comparisons: u64 = self.both_coded.iter().sum();
        let same: u64 = self
            .tables(code)
            .iter()
            .map(|[[absent, _], [_, present]]| absent + present)
            .sum();
        let kappas: Vec<f64> = self
            .pair_stats(code)
            .iter()
            .filter_map(|s| s.value)
            .collect();
        let judged = self.judged(code);
        let everyone = self.coders.len() as u64;
        let by_all: Vec<Judged> = judged
            .iter()
            .filter(|(counts, _)| counts.iter().sum::<u64>() == everyone)
            .cloned()
            .collect();
        CodeAgreement {
            code: code.clone(),
            percent: share(same, comparisons),
            cohen: Stat::new(
                if comparisons == 0 {
                    Err(Undefined::NoComparison)
                } else if kappas.is_empty() {
                    Err(Undefined::NoVariation)
                } else {
                    Ok(kappas.iter().sum::<f64>() / kappas.len() as f64)
                },
                kappas.len() as u64,
            ),
            fleiss: Stat::new(fleiss(&by_all), units_in(&by_all)),
            krippendorff: Stat::new(krippendorff(&judged), units_in(&judged)),
        }
    }

    /// The results for these codes, in this order.
    pub fn info<'c>(&self, codes: impl Iterator<Item = &'c CodeId>) -> AgreementInfo {
        let codes: Vec<CodeAgreement> = codes.map(|c| self.code(c)).collect();
        let over = |pick: fn(&CodeAgreement) -> &Stat| spread(codes.iter().map(|c| pick(c).value));
        AgreementInfo {
            coders: self.coders.clone(),
            in_scope: self.in_scope,
            one_coder: self.one_coder,
            no_coder: self.no_coder,
            overall: OverallAgreement {
                percent: over(|c| &c.percent),
                cohen: over(|c| &c.cohen),
                fleiss: over(|c| &c.fleiss),
                krippendorff: over(|c| &c.krippendorff),
            },
            codes,
            exact_set: share(self.same_set, self.both_coded.iter().sum()),
        }
    }
}

fn share(same: u64, comparisons: u64) -> Stat {
    let value = if comparisons == 0 {
        Err(Undefined::NoComparison)
    } else {
        Ok(ratio(same, comparisons))
    };
    Stat::new(value, comparisons)
}

fn units_in(judged: &[Judged]) -> u64 {
    judged.iter().map(|(_, times)| times).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_agreement_is_one() {
        assert_eq!(cohen(&[vec![3, 0], vec![0, 2]]), Ok(1.0));
        let units = [(vec![3, 0], 4), (vec![0, 3], 1)];
        assert_eq!(fleiss(&units), Ok(1.0));
        assert_eq!(krippendorff(&units), Ok(1.0));
    }

    #[test]
    fn without_comparisons_or_variation_there_is_no_value() {
        assert_eq!(
            cohen(&[vec![0, 0], vec![0, 0]]),
            Err(Undefined::NoComparison)
        );
        assert_eq!(
            cohen(&[vec![7, 0], vec![0, 0]]),
            Err(Undefined::NoVariation)
        );
        // One coder varies: defined, and no better than chance.
        assert_eq!(cohen(&[vec![4, 3], vec![0, 0]]), Ok(0.0));
        assert_eq!(fleiss(&[]), Err(Undefined::NoComparison));
        assert_eq!(fleiss(&[(vec![1, 0], 5)]), Err(Undefined::NoComparison));
        assert_eq!(fleiss(&[(vec![0, 3], 5)]), Err(Undefined::NoVariation));
        assert_eq!(
            krippendorff(&[(vec![1, 0], 5), (vec![0, 1], 2)]),
            Err(Undefined::NoComparison)
        );
        // The lone "present" judgement cannot be paired, so it is no variation.
        assert_eq!(
            krippendorff(&[(vec![3, 0], 5), (vec![0, 1], 2)]),
            Err(Undefined::NoVariation)
        );
    }
}
