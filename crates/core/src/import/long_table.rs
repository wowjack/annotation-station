//! `long-table`: one row per unit (SPEC §2.3).

use super::table::{self, UnitsBuilder};
use super::tabular::{self, Tables};
use super::{Imported, Importer, SourceFile};
use crate::error::{CoreError, Result};
use crate::options::{OptionSpec, Options, Resolved, resolve};

pub(crate) struct LongTable;

impl Importer for LongTable {
    fn id(&self) -> &'static str {
        "long-table"
    }

    fn label(&self) -> &'static str {
        "Long table"
    }

    fn description(&self) -> &'static str {
        "One row per unit: every data row becomes a unit and every column a field."
    }

    fn accepts(&self) -> &'static [&'static str] {
        &["csv", "tsv", "xlsx"]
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

fn specs(tables: &Tables, chosen: &Options) -> Vec<OptionSpec> {
    let mut specs: Vec<OptionSpec> = table::sheet_spec(tables).into_iter().collect();
    let t = table::chosen_table(tables, table::chosen_text(chosen, "sheet"));
    let rows = t.map_or(0, |t| t.rows.len());
    specs.push(table::header_row_spec(rows));
    let names = t.map_or_else(Vec::new, |t| {
        table::header(t, table::chosen_row(chosen, "header_row", rows, 1)).names
    });
    specs.push(table::id_columns_spec(&names));
    specs
}

fn run(tables: &Tables, r: Resolved) -> Result<Imported> {
    let t = table::resolved_table(tables, &r)?;
    let header_row = table::resolved_row(&r, "header_row").unwrap_or(1);
    let header = table::header(t, header_row);
    if header.names.is_empty() {
        return Err(CoreError::import(format!("{} is empty", t.label)));
    }
    let ids = table::column_indices(&header.names, r.list("id_columns"));
    let mut units = UnitsBuilder::new(header.names.len());
    let mut empty_rows = 0;
    for row in header_row + 1..=t.rows.len() {
        if table::row_is_empty(t, row) {
            empty_rows += 1;
            continue;
        }
        let id = table::row_id(t, row, &ids, &header.names)?;
        let values = (0..header.names.len())
            .map(|c| t.cell(row, c).to_owned())
            .collect();
        units.push(table::unit_id(&id, t, row)?, table::place(t, row), values)?;
    }
    Ok(Imported {
        dataset: units.finish(header.names, &t.label)?,
        options: r.into_options(),
        numbered: ids.is_empty(),
        skipped: table::skipped([("empty rows", empty_rows)]),
        warnings: [t.warnings.clone(), header.warnings].concat(),
    })
}
