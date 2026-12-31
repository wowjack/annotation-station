//! The imported data: units and their fields.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{CoreError, Result};
use crate::format::json::{canonical, exactly};
use crate::ids::{UnitId, is_its_text, truncate};

/// Units in a project (FORMATS §1.6).
pub const MAX_UNITS: usize = 20_000;
/// Values in a project: units × fields (FORMATS §1.6).
pub const MAX_VALUES: usize = 10_000_000;

/// The highest stamp, and the highest time in milliseconds a file may hold (FORMATS §1.4).
pub const MAX_TIME_MS: u64 = 8_640_000_000_000_000;

/// Which of a coder's copies of the project something was written in (FORMATS §1.4). Any other than
/// the one in which they joined, like on a second computer, has a nine-digit number drawn by chance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", type = "number")
)]
pub struct CopyNumber(u32);

impl CopyNumber {
    /// The copy in which they joined.
    pub const FIRST: Self = Self(0);
    const OTHERS: Range<u32> = 100_000_000..1_000_000_000;

    /// A number for another copy: the first of four candidates (one per four bytes of entropy)
    /// that is not `taken`; `None` if all of them are.
    pub fn generate(entropy: &[u8; 16], taken: impl Fn(Self) -> bool) -> Option<Self> {
        let Range { start, end } = Self::OTHERS;
        let (chances, _) = entropy.as_chunks::<4>();
        let mut numbers = (chances.iter())
            .map(|chance| Self(start + u32::from_le_bytes(*chance) % (end - start)));
        numbers.find(|n| !taken(*n))
    }

    fn is_first(&self) -> bool {
        *self == Self::FIRST
    }

    /// For the member `c` of a register, which is left out for the first copy.
    fn another<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let number = Self::deserialize(d)?;
        if number.is_first() {
            return Err(D::Error::custom("\"c\" is left out for the first copy"));
        }
        Ok(number)
    }
}

impl TryFrom<u32> for CopyNumber {
    type Error = String;
    fn try_from(n: u32) -> Result<Self, String> {
        if n == 0 || Self::OTHERS.contains(&n) {
            Ok(Self(n))
        } else {
            Err(format!(
                "{n} is not the number of a copy: 0, or nine digits"
            ))
        }
    }
}

impl From<CopyNumber> for u32 {
    fn from(n: CopyNumber) -> Self {
        n.0
    }
}

impl fmt::Display for CopyNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// When a coder writes something, and in which of their copies of the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub t: u64,
    pub copy: CopyNumber,
}

impl Stamp {
    pub fn reg<T>(self, v: T) -> Reg<T> {
        let Self { t, copy: c } = self;
        Reg { c, t, v }
    }
}

/// The time of what is written now, later than everything seen up to `clock` (FORMATS §1.4).
pub(crate) fn next_stamp(clock: u64, now_ms: u64) -> Result<u64> {
    let t = now_ms.max(clock.saturating_add(1));
    if t > MAX_TIME_MS {
        return Err(CoreError::invalid_request(
            "no stamp is left: a file's clock is at the end of time",
        ));
    }
    Ok(t)
}

/// A register: a value and the stamp of the command that wrote it (FORMATS §1.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "T: Deserialize<'de>"))]
pub struct Reg<T> {
    #[serde(
        default,
        skip_serializing_if = "CopyNumber::is_first",
        deserialize_with = "CopyNumber::another"
    )]
    pub c: CopyNumber,
    pub t: u64,
    /// Required even when `T` is an `Option`: `{"t": 1}` is not a register.
    #[serde(deserialize_with = "exactly")]
    pub v: T,
}

impl<T> Reg<T> {
    /// One written in the first copy.
    pub fn new(t: u64, v: T) -> Self {
        let c = CopyNumber::FIRST;
        Self { c, t, v }
    }

    pub fn stamp(&self) -> Stamp {
        let (t, copy) = (self.t, self.c);
        Stamp { t, copy }
    }

    /// Whether this one counts if the other is of the same register and coder: the one with the
    /// higher `(t, c, canonical bytes of v)` does (FORMATS §5.2).
    pub(crate) fn counts_over(&self, other: &Self) -> bool
    where
        T: Serialize,
    {
        let order = (self.t, self.c).cmp(&(other.t, other.c));
        order
            .then_with(|| canonical(&self.v).cmp(&canonical(&other.v)))
            .is_ge()
    }
}

/// A color: `#rrggbb` in lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "typegen",
    derive(ts_rs::TS),
    ts(export, export_to = "types.ts", type = "string")
)]
pub struct Color(String);

impl Color {
    pub fn parse(s: &str) -> Result<Self> {
        let hex = s.strip_prefix('#').unwrap_or("");
        if hex.len() == 6 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(Self(s.to_owned()))
        } else {
            Err(CoreError::invalid_request(format!(
                "{:?} is not a color: use #rrggbb in lowercase hex",
                truncate(s)
            )))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

is_its_text!(Color);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum NodeKind {
    Group,
    Code,
}

/// Colors given in turn to new top-level nodes (SPEC §5.1): readable as chip backgrounds,
/// with dark or light text, and distinct from one another.
pub const PALETTE: [&str; 12] = [
    "#1c71d8", "#2ec27e", "#e5a50a", "#c64600", "#c01c28", "#813d9c", "#865e3c", "#0e7c86",
    "#d6336c", "#5e5c64", "#3a944a", "#9a6d00",
];

/// Text limits in characters (FORMATS §1.6).
pub const MAX_NODE_NAME: usize = 200;
pub const MAX_TEXT: usize = 10_000;
pub const MAX_CODER_NAME: usize = 80;

/// Checks a string's length in characters and that it has no control characters other
/// than line breaks and tabs (which notes and descriptions may contain) when
/// `multiline`; `what` names it in the error.
pub fn check_text(what: &str, s: &str, min: usize, max: usize, multiline: bool) -> Result<()> {
    let chars = s.chars().count();
    if chars < min || chars > max || (min > 0 && s.trim().is_empty()) {
        return Err(CoreError::invalid_request(format!(
            "{what} must be {min}–{max} characters"
        )));
    }
    let allowed = |c: char| multiline && matches!(c, '\n' | '\r' | '\t');
    if s.chars().any(|c| c.is_control() && !allowed(c)) {
        return Err(CoreError::invalid_request(format!(
            "{what} must not contain control characters"
        )));
    }
    Ok(())
}

/// One codable item. `values` is aligned with [`Dataset::fields`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub id: UnitId,
    pub values: Vec<String>,
}

impl Unit {
    /// Its value of the field at `field` (see [`Dataset::field_index`]).
    pub fn value(&self, field: usize) -> &str {
        self.values.get(field).map_or("", String::as_str)
    }
}

/// Every unit of a project, in source order, with the field names in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dataset {
    fields: Vec<String>,
    units: Vec<Unit>,
    index: BTreeMap<UnitId, usize>,
    columns: BTreeMap<String, usize>,
}

impl Dataset {
    /// Checks that field names are non-empty and distinct, every unit has a value for
    /// every field, unit ids are distinct, and the limits [`MAX_UNITS`] and [`MAX_VALUES`].
    pub fn new(fields: Vec<String>, units: Vec<Unit>) -> Result<Self> {
        check_fields(&fields)?;
        check_size(units.len(), fields.len())?;
        let mut seen = BTreeSet::new();
        for unit in &units {
            if unit.values.len() != fields.len() {
                return Err(CoreError::invalid_file(format!(
                    "unit {:?} has {} values for {} fields",
                    truncate(unit.id.as_str()),
                    unit.values.len(),
                    fields.len()
                ))
                .with("unit", &unit.id));
            }
            if !seen.insert(&unit.id) {
                return Err(CoreError::invalid_file(format!(
                    "the unit id {:?} appears twice",
                    truncate(unit.id.as_str())
                ))
                .with("unit", &unit.id));
            }
        }
        Ok(Self::indexed(fields, units))
    }

    /// The same without the checks, for units taken from datasets that passed them.
    pub(crate) fn indexed(fields: Vec<String>, units: Vec<Unit>) -> Self {
        let places = units.iter().enumerate().map(|(i, u)| (u.id.clone(), i));
        let columns = fields.iter().enumerate().map(|(i, f)| (f.clone(), i));
        Self {
            index: places.collect(),
            columns: columns.collect(),
            fields,
            units,
        }
    }

    /// Field names in display order.
    pub fn fields(&self) -> &[String] {
        &self.fields
    }

    /// Where a field's value is in [`Unit::values`].
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.columns.get(name).copied()
    }

    /// In source order.
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn unit(&self, id: &UnitId) -> Option<&Unit> {
        self.place(id).and_then(|i| self.units.get(i))
    }

    /// Where a unit is in source order.
    pub fn place(&self, id: &UnitId) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }
}

/// Refuses more units or values than a project can hold.
pub(crate) fn check_size(units: usize, fields: usize) -> Result<()> {
    if units > MAX_UNITS {
        return Err(CoreError::limit(format!(
            "a project can have at most {MAX_UNITS} units; this one would have {units}"
        ))
        .with("units", units));
    }
    if units.saturating_mul(fields) > MAX_VALUES {
        return Err(CoreError::limit(format!(
            "a project can have at most {MAX_VALUES} values (units × fields); this one would \
             have {units} × {fields}"
        )));
    }
    Ok(())
}

/// Field names must be non-empty and distinct, and there must be at least one.
pub(crate) fn check_fields(fields: &[String]) -> Result<()> {
    if fields.is_empty() {
        return Err(CoreError::invalid_file(
            "a project needs at least one field",
        ));
    }
    let mut seen = BTreeSet::new();
    for field in fields {
        if field.is_empty() {
            return Err(CoreError::invalid_file("a field name must not be empty"));
        }
        if !seen.insert(field.as_str()) {
            return Err(CoreError::invalid_file(format!(
                "the field name {:?} appears twice",
                truncate(field)
            ))
            .with("field", field));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn unit(id: &str, values: &[&str]) -> Unit {
        Unit {
            id: UnitId::parse(id).unwrap(),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
        }
    }

    fn fields(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn a_valid_dataset_indexes_its_units() {
        let d = Dataset::new(
            fields(&["a", "b"]),
            vec![unit("u1", &["1", "2"]), unit("u2", &["3", "4"])],
        )
        .unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(
            d.unit(&UnitId::parse("u2").unwrap()).unwrap().values,
            ["3", "4"]
        );
        assert!(d.unit(&UnitId::parse("u3").unwrap()).is_none());
    }

    #[test]
    fn invalid_datasets_are_rejected() {
        let one = || vec![unit("u1", &["1"])];
        assert!(Dataset::new(vec![], vec![]).is_err());
        assert!(Dataset::new(fields(&[""]), one()).is_err());
        assert!(Dataset::new(fields(&["a", "a"]), vec![unit("u1", &["1", "2"])]).is_err());
        assert!(Dataset::new(fields(&["a", "b"]), one()).is_err());
        assert!(
            Dataset::new(fields(&["a"]), vec![unit("u1", &["1"]), unit("u1", &["2"])]).is_err()
        );
    }

    #[test]
    fn the_limit_of_values_counts_units_times_fields() {
        check_size(1000, MAX_VALUES / 1000).unwrap();
        let e = check_size(1000, MAX_VALUES / 1000 + 1).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert!(check_size(MAX_UNITS, usize::MAX).is_err());
        check_size(0, usize::MAX).unwrap();
    }

    #[test]
    fn the_number_of_a_copy_is_zero_or_has_nine_digits() {
        for n in [0, 100_000_000, 999_999_999] {
            assert_eq!(CopyNumber::try_from(n).map(u32::from), Ok(n));
        }
        for n in [1, 99_999_999, 1_000_000_000, u32::MAX] {
            assert!(CopyNumber::try_from(n).is_err(), "{n}");
        }
    }

    #[test]
    fn texts_have_a_length_in_characters_and_no_control_characters() {
        let ok = |s: &str, multiline| check_text("it", s, 1, 3, multiline).is_ok();
        assert!(ok("é", false) && ok("ééé", false) && !ok("éééé", false));
        assert!(!ok("", false) && !ok(" ", false) && !ok("\n\n", true));
        assert!(check_text("it", "", 0, 3, false).is_ok());
        for line in ["a\n", "a\r", "a\t"] {
            assert!(ok(line, true) && !ok(line, false), "{line:?}");
        }
        for control in ["a\0", "a\u{1b}", "a\u{7f}", "a\u{85}"] {
            assert!(!ok(control, true) && !ok(control, false), "{control:?}");
        }
    }

    #[test]
    fn palette_colors_are_valid_and_distinct() {
        let set: BTreeSet<&str> = PALETTE.iter().copied().collect();
        assert_eq!(set.len(), 12);
        assert!(PALETTE.iter().all(|c| Color::parse(c).is_ok()));
    }

    #[test]
    fn the_unit_limit_is_enforced() {
        let units = |n: usize| {
            (0..n)
                .map(|i| unit(&format!("u{i}"), &["x"]))
                .collect::<Vec<_>>()
        };
        assert!(Dataset::new(fields(&["a"]), units(MAX_UNITS)).is_ok());
        let err = Dataset::new(fields(&["a"]), units(MAX_UNITS + 1)).unwrap_err();
        assert_eq!(err.code, ErrorCode::LimitExceeded);
    }
}
