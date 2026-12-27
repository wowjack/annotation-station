//! What the three table importers share (SPEC §2.2).

use std::collections::{BTreeMap, BTreeSet};

use super::tabular::{Kind, RawTable, Tables, column_letters};
use super::{Skipped, SourceFile};
use crate::error::{CoreError, Result};
use crate::ids::{UnitId, truncate};
use crate::model::{Dataset, MAX_UNITS, Unit};
use crate::options::{Choice, OptionKind, OptionSpec, OptionValue, Options, Resolved};

/// Values in a project: units × fields (FORMATS §1.6).
pub const MAX_VALUES: usize = 10_000_000;

/// The one file a version 1 importer reads.
pub(crate) fn single_file<'a, 'b>(files: &'a [SourceFile<'b>]) -> Result<&'a SourceFile<'b>> {
    match files {
        [file] => Ok(file),
        _ => Err(CoreError::import(format!(
            "version 1 importers read exactly one file; {} were chosen",
            files.len()
        ))),
    }
}

/// A cell is empty when it holds nothing but whitespace.
pub(crate) fn is_empty(cell: &str) -> bool {
    cell.trim().is_empty()
}

/// Whether every cell of 1-based `row` is empty.
pub(crate) fn row_is_empty(table: &RawTable, row: usize) -> bool {
    row.checked_sub(1)
        .and_then(|r| table.rows.get(r))
        .is_none_or(|cells| cells.iter().all(|c| is_empty(c)))
}

/// Field names from a header row.
pub(crate) struct Header {
    pub names: Vec<String>,
    pub warnings: Vec<String>,
}

/// Field names from 1-based `row`, one per column of the table: the header text without
/// surrounding whitespace; `column_<n>` for an empty header; a repeated name gets the
/// first free suffix `_2`, `_3`, … and a warning.
pub(crate) fn header(table: &RawTable, row: usize) -> Header {
    let base: Vec<String> = (0..table.width())
        .map(|c| match table.cell(row, c).trim() {
            "" => format!("column_{}", c + 1),
            name => name.to_owned(),
        })
        .collect();
    let mut taken: BTreeSet<String> = base.iter().cloned().collect();
    let mut first_seen = BTreeSet::new();
    let mut next_suffix: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = Vec::with_capacity(base.len());
    let mut warnings = Vec::new();
    for (column, name) in base.into_iter().enumerate() {
        if first_seen.insert(name.clone()) {
            names.push(name);
            continue;
        }
        let suffix = next_suffix.entry(name.clone()).or_insert(2);
        let renamed = loop {
            let candidate = format!("{name}_{suffix}");
            *suffix += 1;
            if taken.insert(candidate.clone()) {
                break candidate;
            }
        };
        warnings.push(format!(
            "column {} of {} repeats the header {:?}; it is named {:?}",
            column_letters(column),
            table.label,
            truncate(&name),
            truncate(&renamed)
        ));
        names.push(renamed);
    }
    Header { names, warnings }
}

/// The 0-based positions of `chosen` names among `names`, in the order chosen.
pub(crate) fn column_indices(names: &[String], chosen: &[String]) -> Vec<usize> {
    chosen
        .iter()
        .filter_map(|c| names.iter().position(|n| n == c))
        .collect()
}

/// `row 7 of survey.csv`
pub(crate) fn place(table: &RawTable, row: usize) -> String {
    format!("row {row} of {}", table.label)
}

/// The id of 1-based `row`: its id columns' cells joined with `|`, or `r<row>` when no id
/// columns were chosen. A row whose id cells are all empty has no id, which is an error.
pub(crate) fn row_id(
    table: &RawTable,
    row: usize,
    id_columns: &[usize],
    names: &[String],
) -> Result<String> {
    if id_columns.is_empty() {
        return Ok(format!("r{row}"));
    }
    let cells: Vec<&str> = id_columns.iter().map(|&c| table.cell(row, c)).collect();
    if cells.iter().all(|c| is_empty(c)) {
        let columns: Vec<&str> = id_columns
            .iter()
            .filter_map(|&c| names.get(c).map(String::as_str))
            .collect();
        return Err(CoreError::import(format!(
            "{} has no id: its id columns ({}) are empty",
            place(table, row),
            columns.join(", ")
        ))
        .with("table", &table.label)
        .with("row", row));
    }
    Ok(cells.join("|"))
}

/// Checks a unit id built for `row`.
pub(crate) fn unit_id(id: &str, table: &RawTable, row: usize) -> Result<UnitId> {
    UnitId::parse(id).map_err(|e| {
        CoreError::import(format!("{}: {}", place(table, row), e.message))
            .with("table", &table.label)
            .with("row", row)
    })
}

/// Collects units, enforcing the unit and value limits as it goes and the uniqueness of
/// ids at the end.
pub(crate) struct UnitsBuilder {
    fields: usize,
    units: Vec<Unit>,
    places: BTreeMap<UnitId, Vec<String>>,
}

impl UnitsBuilder {
    pub fn new(fields: usize) -> Self {
        Self {
            fields,
            units: Vec::new(),
            places: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, id: UnitId, place: String, values: Vec<String>) -> Result<()> {
        if self.units.len() >= MAX_UNITS {
            return Err(CoreError::limit(format!(
                "the import would create more than {MAX_UNITS} units, the most a project can hold"
            )));
        }
        if (self.units.len() + 1).saturating_mul(self.fields) > MAX_VALUES {
            return Err(CoreError::limit(format!(
                "the import would create more than {MAX_VALUES} values (units × fields); \
                 choose fewer columns or fewer units"
            )));
        }
        self.places.entry(id.clone()).or_default().push(place);
        self.units.push(Unit { id, values });
        Ok(())
    }

    /// `source` names what was read, for the message when nothing came of it.
    pub fn finish(self, fields: Vec<String>, source: &str) -> Result<Dataset> {
        let repeated: Vec<String> = self
            .places
            .iter()
            .filter(|(_, places)| places.len() > 1)
            .take(5)
            .map(|(id, places)| format!("{:?} ({})", truncate(id.as_str()), places.join(", ")))
            .collect();
        if !repeated.is_empty() {
            return Err(CoreError::import(format!(
                "unit ids must be unique, but some repeat: {}. Choose id columns that identify each unit.",
                repeated.join("; ")
            )));
        }
        if self.units.is_empty() {
            return Err(CoreError::import(format!(
                "the import produced no units: {source} has nothing to import below its header"
            )));
        }
        Dataset::new(fields, self.units)
    }
}

/// `[("empty rows", 3), …]` without the zero counts.
pub(crate) fn skipped<const N: usize>(counts: [(&str, u64); N]) -> Vec<Skipped> {
    counts
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(reason, count)| Skipped {
            reason: reason.to_owned(),
            count,
        })
        .collect()
}

// Option forms. `options()` is asked after every change and must answer even when the
// answers so far do not fit together, so these helpers fall back to defaults instead of
// failing; `import()` then checks the answers strictly with `resolve`.

/// The `sheet` choice, for workbooks.
pub(crate) fn sheet_spec(tables: &Tables) -> Option<OptionSpec> {
    (tables.kind == Kind::Workbook).then(|| OptionSpec {
        key: "sheet".into(),
        label: "Sheet".into(),
        help: "The sheet to import.".into(),
        required: true,
        kind: OptionKind::Choice {
            choices: tables
                .tables
                .iter()
                .map(|t| Choice::plain(&t.name))
                .collect(),
            default: tables.tables.first().map(|t| t.name.clone()),
        },
    })
}

/// The chosen sheet if it exists, otherwise the first table.
pub(crate) fn chosen_table<'t>(tables: &'t Tables, sheet: Option<&str>) -> Option<&'t RawTable> {
    sheet
        .and_then(|name| tables.tables.iter().find(|t| t.name == name))
        .or_else(|| tables.tables.first())
}

pub(crate) fn chosen_text<'o>(chosen: &'o Options, key: &str) -> Option<&'o str> {
    match chosen.get(key) {
        Some(OptionValue::Text(s)) => Some(s),
        _ => None,
    }
}

/// A chosen row number if it is one of `rows`, otherwise `fallback`.
pub(crate) fn chosen_row(chosen: &Options, key: &str, rows: usize, fallback: usize) -> usize {
    match chosen.get(key) {
        Some(OptionValue::Integer(n)) => {
            usize::try_from(*n).ok().filter(|n| (1..=rows).contains(n))
        }
        _ => None,
    }
    .unwrap_or(fallback)
}

pub(crate) fn row_spec(
    key: &str,
    label: &str,
    help: &str,
    rows: usize,
    default: Option<usize>,
) -> OptionSpec {
    let max = rows.max(default.unwrap_or(1)).max(1);
    OptionSpec {
        key: key.into(),
        label: label.into(),
        help: help.into(),
        required: false,
        kind: OptionKind::Integer {
            min: 1,
            max: i64::try_from(max).unwrap_or(i64::MAX),
            default: default.and_then(|d| i64::try_from(d).ok()),
        },
    }
}

pub(crate) fn header_row_spec(rows: usize) -> OptionSpec {
    row_spec(
        "header_row",
        "Header row",
        "The row holding the column names.",
        rows,
        Some(1),
    )
}

pub(crate) fn columns_spec(
    key: &str,
    label: &str,
    help: &str,
    required: bool,
    names: &[String],
) -> OptionSpec {
    OptionSpec {
        key: key.into(),
        label: label.into(),
        help: help.into(),
        required,
        kind: OptionKind::MultiChoice {
            choices: names.iter().map(|n| Choice::plain(n)).collect(),
            default: Vec::new(),
        },
    }
}

pub(crate) fn id_columns_spec(names: &[String]) -> OptionSpec {
    columns_spec(
        "id_columns",
        "ID columns",
        "Columns that together identify a row, joined with | to form unit ids. \
         Without any, rows are identified by their row number.",
        false,
        names,
    )
}

/// The table named by a resolved `sheet` option, or the only table.
pub(crate) fn resolved_table<'t>(tables: &'t Tables, r: &Resolved) -> Result<&'t RawTable> {
    let sheet = r.text("sheet");
    let table = if sheet.is_empty() {
        tables.tables.first()
    } else {
        tables.tables.iter().find(|t| t.name == sheet)
    };
    table.ok_or_else(|| CoreError::import("the file holds no table"))
}

/// A resolved row-number option.
pub(crate) fn resolved_row(r: &Resolved, key: &str) -> Option<usize> {
    r.integer(key)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n >= 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[&[&str]]) -> RawTable {
        RawTable {
            name: "t".into(),
            label: "t.csv".into(),
            rows: rows
                .iter()
                .map(|r| r.iter().map(|c| (*c).to_owned()).collect())
                .collect(),
            warnings: vec![],
        }
    }

    #[test]
    fn header_names_are_trimmed_generated_and_made_unique() {
        let t = table(&[
            &[" Q1 ", "", "Q1", "Q1_2", "Q1", "  "],
            &["a", "b", "c", "d", "e", "f", "g"],
        ]);
        let h = header(&t, 1);
        assert_eq!(
            h.names,
            [
                "Q1", "column_2", "Q1_3", "Q1_2", "Q1_4", "column_6", "column_7"
            ]
        );
        assert_eq!(h.warnings.len(), 2);
        assert!(
            h.warnings[0]
                .contains("column C of t.csv repeats the header \"Q1\"; it is named \"Q1_3\"")
        );
    }

    #[test]
    fn many_repeated_headers_stay_fast_and_unique() {
        let row: Vec<&str> = vec!["x"; 16_384];
        let h = header(&table(&[&row]), 1);
        let unique: BTreeSet<_> = h.names.iter().collect();
        assert_eq!(unique.len(), 16_384);
        assert_eq!(h.names[16_383], "x_16384");
    }

    #[test]
    fn row_ids_join_id_columns_or_use_the_row_number() {
        let t = table(&[
            &["id", "sub", "v"],
            &["a", "1", "x"],
            &["", " ", "y"],
            &["b", "", "z"],
        ]);
        let names = header(&t, 1).names;
        assert_eq!(row_id(&t, 2, &[], &names).unwrap(), "r2");
        assert_eq!(row_id(&t, 2, &[0, 1], &names).unwrap(), "a|1");
        assert_eq!(row_id(&t, 2, &[1, 0], &names).unwrap(), "1|a");
        assert_eq!(row_id(&t, 4, &[0, 1], &names).unwrap(), "b|");
        let err = row_id(&t, 3, &[0, 1], &names).unwrap_err();
        assert!(
            err.message
                .contains("row 3 of t.csv has no id: its id columns (id, sub) are empty")
        );
    }

    #[test]
    fn repeated_ids_are_listed_with_their_rows() {
        let mut b = UnitsBuilder::new(1);
        for (id, row) in [("a", 2), ("b", 3), ("a", 9)] {
            b.push(
                UnitId::parse(id).unwrap(),
                format!("row {row}"),
                vec!["v".into()],
            )
            .unwrap();
        }
        let err = b.finish(vec!["f".into()], "x.csv").unwrap_err();
        assert!(
            err.message.contains("\"a\" (row 2, row 9)"),
            "{}",
            err.message
        );
    }

    #[test]
    fn empty_imports_and_limits_are_errors() {
        assert!(
            UnitsBuilder::new(1)
                .finish(vec!["f".into()], "x.csv")
                .unwrap_err()
                .message
                .contains("no units: x.csv")
        );
        let mut wide = UnitsBuilder::new(MAX_VALUES / 2 + 1);
        wide.push(UnitId::parse("a").unwrap(), String::new(), vec![])
            .unwrap();
        assert!(
            wide.push(UnitId::parse("b").unwrap(), String::new(), vec![])
                .is_err()
        );
    }

    #[test]
    fn whitespace_only_cells_and_rows_are_empty() {
        let t = table(&[&[" ", "\t"], &["", "x"]]);
        assert!(row_is_empty(&t, 1));
        assert!(!row_is_empty(&t, 2));
        assert!(row_is_empty(&t, 3));
        assert!(row_is_empty(&t, 0));
    }
}
