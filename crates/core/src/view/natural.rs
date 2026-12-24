//! Natural order (`crates/core/ARCHITECTURE.md` §10): "P2" before "P10".

use std::cmp::Ordering;

/// A string split into runs of ASCII digits and runs of anything else, ready to compare:
/// first by every run's numeric value or lowercase form, and only if all of those are
/// equal, by the digit runs' lengths ("7" before "07") and then the exact bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NaturalKey(Vec<Run>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Run {
    /// Digits without leading zeros (at least "0"), and the run's length with them.
    Digits { value: String, len: usize },
    /// The run lowercased, and as written.
    Text { lower: String, raw: String },
}

impl Run {
    fn primary(&self, other: &Self) -> Ordering {
        match (self, other) {
            // Digit strings without leading zeros compare as numbers: by length, then digits.
            (Run::Digits { value: a, .. }, Run::Digits { value: b, .. }) => {
                a.len().cmp(&b.len()).then_with(|| a.cmp(b))
            }
            (Run::Text { lower: a, .. }, Run::Text { lower: b, .. }) => a.cmp(b),
            (Run::Digits { .. }, Run::Text { .. }) => Ordering::Less,
            (Run::Text { .. }, Run::Digits { .. }) => Ordering::Greater,
        }
    }

    fn secondary(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Run::Digits { len: a, .. }, Run::Digits { len: b, .. }) => a.cmp(b),
            (Run::Text { raw: a, .. }, Run::Text { raw: b, .. }) => a.as_bytes().cmp(b.as_bytes()),
            _ => Ordering::Equal,
        }
    }
}

impl Ord for NaturalKey {
    fn cmp(&self, other: &Self) -> Ordering {
        let pairs = || self.0.iter().zip(&other.0);
        pairs()
            .map(|(a, b)| a.primary(b))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| self.0.len().cmp(&other.0.len()))
            .then_with(|| {
                pairs()
                    .map(|(a, b)| a.secondary(b))
                    .find(|o| o.is_ne())
                    .unwrap_or(Ordering::Equal)
            })
    }
}

impl PartialOrd for NaturalKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl NaturalKey {
    pub fn new(s: &str) -> Self {
        let mut runs = Vec::new();
        let mut rest = s;
        while let Some(first) = rest.chars().next() {
            let digits = first.is_ascii_digit();
            let end = rest
                .char_indices()
                .find(|(_, c)| c.is_ascii_digit() != digits)
                .map_or(rest.len(), |(i, _)| i);
            let (run, tail) = rest.split_at(end);
            runs.push(if digits {
                let trimmed = run.trim_start_matches('0');
                Run::Digits {
                    value: if trimmed.is_empty() {
                        "0".to_owned()
                    } else {
                        trimmed.to_owned()
                    },
                    len: run.len(),
                }
            } else {
                Run::Text {
                    lower: run.to_lowercase(),
                    raw: run.to_owned(),
                }
            });
            rest = tail;
        }
        Self(runs)
    }
}

/// FNV-1a, 64 bits. Implemented here because the standard hasher's output may change.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn natural_cmp(a: &str, b: &str) -> Ordering {
        NaturalKey::new(a).cmp(&NaturalKey::new(b))
    }

    fn sorted(items: &[&str]) -> Vec<String> {
        let mut v: Vec<String> = items.iter().map(|s| (*s).to_owned()).collect();
        v.sort_by(|a, b| natural_cmp(a, b));
        v
    }

    #[test]
    fn numbers_compare_by_value() {
        assert_eq!(
            sorted(&["P10", "P2", "P1", "p3"]),
            ["P1", "P2", "p3", "P10"]
        );
        assert_eq!(
            sorted(&["file007", "file7", "file07", "file6"]),
            ["file6", "file7", "file07", "file007"]
        );
        assert_eq!(
            sorted(&["a99999999999999999999", "a100000000000000000000"]),
            ["a99999999999999999999", "a100000000000000000000"]
        );
        assert_eq!(sorted(&["0", "00", "1"]), ["0", "00", "1"]);
        assert_eq!(
            sorted(&["a1c", "a01b"]),
            ["a01b", "a1c"],
            "values decide before lengths"
        );
    }

    #[test]
    fn text_ignores_case_first_then_bytes_and_digits_come_first() {
        assert_eq!(sorted(&["b", "B", "a", "A"]), ["A", "a", "B", "b"]);
        assert_eq!(sorted(&["x", "1", "x1", ""]), ["", "1", "x", "x1"]);
        assert_eq!(sorted(&["Q1", "Q1a", "Q1_b"]), ["Q1", "Q1_b", "Q1a"]);
        assert_eq!(
            sorted(&["2026-03-10", "2026-03-09", "2026-3-11"]),
            ["2026-03-09", "2026-03-10", "2026-3-11"]
        );
    }

    #[test]
    fn fnv1a64_matches_the_reference_values() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    proptest! {
        #[test]
        fn natural_order_is_a_total_order(a in ".{0,8}", b in ".{0,8}", c in ".{0,8}") {
            let (ab, ba) = (natural_cmp(&a, &b), natural_cmp(&b, &a));
            prop_assert_eq!(ab, ba.reverse());
            prop_assert_eq!(natural_cmp(&a, &a), Ordering::Equal);
            if ab != Ordering::Greater && natural_cmp(&b, &c) != Ordering::Greater {
                prop_assert_ne!(natural_cmp(&a, &c), Ordering::Greater);
            }
            if ab == Ordering::Equal {
                prop_assert_eq!(&a, &b, "only equal strings are equal");
            }
        }
    }
}
