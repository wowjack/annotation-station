//! `sheet-per-group`: one sheet per participant (SPEC §2.5).

use std::collections::BTreeSet;

use super::table::{self, UnitsBuilder};
use super::tabular::{self, RawTable, Tables};
use super::{Imported, Importer, SourceFile};
use crate::error::{CoreError, Result};
use crate::ids::truncate;
use crate::options::{Choice, OptionKind, OptionSpec, OptionValue, Options, Resolved, resolve};

pub(crate) struct SheetPerGroup;

impl Importer for SheetPerGroup {
    fn id(&self) -> &'static str {
        "sheet-per-group"
    }

    fn label(&self) -> &'static str {
        "Sheet per group"
    }

    fn description(&self) -> &'static str {
        "A workbook with one sheet per participant (or other group), all with the same columns: \
         every data row of every sheet becomes a unit."
    }

    fn accepts(&self) -> &'static [&'static str] {
        &["xlsx"]
    }

    fn options(&self, files: &[SourceFile], chosen: &Options) -> Result<Vec<OptionSpec>> {
        let tables = tabular::read(table::single_file(files)?)?;
        Ok(specs(&tables, chosen))
    }

    fn import(&self, files: &[SourceFile], chosen: &Options) -> Result<Imported> {
        let tables = tabular::read(table::single_file(files)?)?;
        let resolved = resolve(&specs(&tables, chosen), chosen)?;
        run(&tables, resolved)
    }
}

/// The chosen sheets in workbook order; all of them when none of the chosen exist.
fn chosen_sheets<'t>(tables: &'t Tables, names: &[String]) -> Vec<&'t RawTable> {
    let chosen: Vec<&RawTable> = tables
        .tables
        .iter()
        .filter(|t| names.contains(&t.name))
        .collect();
    if chosen.is_empty() {
        tables.tables.iter().collect()
    } else {
        chosen
    }
}

fn specs(tables: &Tables, chosen: &Options) -> Vec<OptionSpec> {
    let names: Vec<String> = match chosen.get("sheets") {
        Some(OptionValue::List(l)) => l.clone(),
        _ => Vec::new(),
    };
    let sheets = chosen_sheets(tables, &names);
    let rows = sheets.iter().map(|t| t.rows.len()).max().unwrap_or(0);
    let header_row = table::chosen_row(chosen, "header_row", rows, 1);
    let columns = sheets
        .first()
        .map_or_else(Vec::new, |t| table::header(t, header_row).names);
    vec![
        OptionSpec {
            key: "sheets".into(),
            label: "Sheets".into(),
            help: "The sheets to import. They must all have the same columns.".into(),
            required: true,
            kind: OptionKind::MultiChoice {
                choices: tables
                    .tables
                    .iter()
                    .map(|t| Choice::plain(&t.name))
                    .collect(),
                default: tables.tables.iter().map(|t| t.name.clone()).collect(),
            },
        },
        OptionSpec {
            key: "sheet_field".into(),
            label: "Name of the sheet field".into(),
            help: "The field that holds each unit's sheet name.".into(),
            required: true,
            kind: OptionKind::Text {
                default: "participant".into(),
            },
        },
        table::header_row_spec(rows),
        table::id_columns_spec(&columns),
    ]
}

fn run(tables: &Tables, r: Resolved) -> Result<Imported> {
    let sheets = chosen_sheets(tables, r.list("sheets"));
    let header_row = table::resolved_row(&r, "header_row").unwrap_or(1);
    let sheet_field = r.text("sheet_field").trim().to_owned();

    let mut headers = Vec::with_capacity(sheets.len());
    for t in &sheets {
        if header_row > t.rows.len() {
            return Err(
                CoreError::import(format!("{} has no row {header_row}", t.label))
                    .with("table", &t.label),
            );
        }
        headers.push(table::header(t, header_row));
    }
    let (Some(first), Some(first_header)) = (sheets.first(), headers.first()) else {
        return Err(CoreError::import("the workbook has no sheets"));
    };
    let columns = &first_header.names;
    let expected: BTreeSet<&String> = columns.iter().collect();
    for (t, h) in sheets.iter().zip(&headers).skip(1) {
        let found: BTreeSet<&String> = h.names.iter().collect();
        if found != expected {
            let list = |set: Vec<&&String>| {
                set.iter()
                    .map(|n| format!("{:?}", truncate(n)))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let missing = list(expected.difference(&found).collect());
            let extra = list(found.difference(&expected).collect());
            let mut message = format!(
                "{} does not have the same columns as {}:",
                t.label, first.label
            );
            if !missing.is_empty() {
                message.push_str(&format!(" missing {missing}"));
            }
            if !extra.is_empty() {
                message.push_str(&format!(
                    "{} extra {extra}",
                    if missing.is_empty() { "" } else { ";" }
                ));
            }
            return Err(CoreError::import(message).with("table", &t.label));
        }
    }
    if columns.contains(&sheet_field) {
        return Err(CoreError::invalid_request(format!(
            "the sheet field cannot be called {sheet_field:?}: a column already has that name"
        ))
        .with("option", "sheet_field"));
    }

    let mut fields = vec![sheet_field];
    fields.extend(columns.iter().cloned());
    let mut units = UnitsBuilder::new(fields.len());
    let mut empty_rows = 0;
    let mut warnings = Vec::new();
    for (t, h) in sheets.iter().zip(&headers) {
        // This sheet's column for each field, in the first sheet's order.
        let order = table::column_indices(&h.names, columns);
        let ids = table::column_indices(&h.names, r.list("id_columns"));
        for row in header_row + 1..=t.rows.len() {
            if table::row_is_empty(t, row) {
                empty_rows += 1;
                continue;
            }
            let row_id = table::row_id(t, row, &ids, &h.names)?;
            table::unit_id(&row_id, t, row)?;
            let id = table::unit_id(&format!("{}|{row_id}", t.name), t, row)?;
            let mut values = vec![t.name.clone()];
            values.extend(order.iter().map(|&c| t.cell(row, c).to_owned()));
            units.push(id, table::place(t, row), values)?;
        }
        warnings.extend(t.warnings.iter().cloned());
        warnings.extend(h.warnings.iter().cloned());
    }
    Ok(Imported {
        dataset: units.finish(
            fields,
            &sheets
                .iter()
                .map(|t| t.label.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        )?,
        numbered: r.list("id_columns").is_empty(),
        options: r.into_options(),
        skipped: table::skipped([("empty rows", empty_rows)]),
        warnings,
    })
}
