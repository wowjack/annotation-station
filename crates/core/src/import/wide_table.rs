//! `wide-table`: one row per participant, one column per question (SPEC §2.4).

use super::table::{self, UnitsBuilder};
use super::tabular::{self, Tables, column_letters};
use super::{Imported, Importer, SourceFile};
use crate::error::{CoreError, Result};
use crate::options::{OptionKind, OptionSpec, Options, Resolved, resolve};

pub(crate) struct WideTable;

/// Field names the importer creates; a source column may not already use them.
const QUESTION: &str = "question";
const QUESTION_LABEL: &str = "question_label";
const RESPONSE: &str = "response";

impl Importer for WideTable {
    fn id(&self) -> &'static str {
        "wide-table"
    }

    fn label(&self) -> &'static str {
        "Wide table"
    }

    fn description(&self) -> &'static str {
        "One row per participant and one column per question, as survey platforms export: \
         every answer becomes a unit."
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
    let header_row = table::chosen_row(chosen, "header_row", rows, 1);
    let label_row = table::chosen_row(chosen, "label_row", rows, 0);
    let names = t.map_or_else(Vec::new, |t| table::header(t, header_row).names);
    specs.push(table::header_row_spec(rows));
    specs.push(table::row_spec(
        "label_row",
        "Label row",
        "A row holding each question's full text, if there is one.",
        rows,
        None,
    ));
    specs.push(table::row_spec(
        "first_data_row",
        "First data row",
        "The first row of answers; rows between the header and this one are skipped.",
        rows,
        Some(header_row.max(label_row) + 1),
    ));
    specs.push(table::id_columns_spec(&names));
    specs.push(table::columns_spec(
        "question_columns",
        "Question columns",
        "The columns whose cells become units. Every other column is copied into each unit.",
        true,
        &names,
    ));
    specs.push(OptionSpec {
        key: "skip_empty".into(),
        label: "Skip empty answers".into(),
        help: "Leave out answers that are empty or only whitespace.".into(),
        required: false,
        kind: OptionKind::Flag { default: true },
    });
    specs
}

fn run(tables: &Tables, r: Resolved) -> Result<Imported> {
    let t = table::resolved_table(tables, &r)?;
    let header_row = table::resolved_row(&r, "header_row").unwrap_or(1);
    let label_row = table::resolved_row(&r, "label_row");
    let first_data_row = table::resolved_row(&r, "first_data_row").unwrap_or(header_row + 1);
    if label_row == Some(header_row) {
        return Err(
            CoreError::invalid_request("the label row cannot also be the header row")
                .with("option", "label_row"),
        );
    }
    if first_data_row <= header_row.max(label_row.unwrap_or(0)) {
        return Err(CoreError::invalid_request(
            "the first data row must come after the header row and the label row",
        )
        .with("option", "first_data_row"));
    }

    let header = table::header(t, header_row);
    if let Some((column, name)) = header
        .names
        .iter()
        .enumerate()
        .find(|(_, n)| [QUESTION, QUESTION_LABEL, RESPONSE].contains(&n.as_str()))
    {
        return Err(CoreError::import(format!(
            "column {} of {} is named {name:?}, a name the wide-table importer gives to the \
             fields it creates. Rename that column in the source file and choose the file again.",
            column_letters(column),
            t.label
        ))
        .with("column", column_letters(column)));
    }
    let ids = table::column_indices(&header.names, r.list("id_columns"));
    let mut questions = table::column_indices(&header.names, r.list("question_columns"));
    questions.sort_unstable();
    if let Some(&both) = ids.iter().find(|c| questions.contains(c)) {
        let name = header.names.get(both).cloned().unwrap_or_default();
        return Err(CoreError::invalid_request(format!(
            "{name:?} cannot be both an id column and a question column"
        ))
        .with("option", "question_columns"));
    }
    let carried: Vec<usize> = (0..header.names.len())
        .filter(|c| !questions.contains(c))
        .collect();

    let mut fields: Vec<String> = carried
        .iter()
        .filter_map(|&c| header.names.get(c).cloned())
        .collect();
    fields.push(QUESTION.into());
    if label_row.is_some() {
        fields.push(QUESTION_LABEL.into());
    }
    fields.push(RESPONSE.into());

    let skip_empty = r.flag("skip_empty");
    let mut units = UnitsBuilder::new(fields.len());
    let (mut empty_rows, mut empty_answers) = (0, 0);
    for row in first_data_row..=t.rows.len() {
        if table::row_is_empty(t, row) {
            empty_rows += 1;
            continue;
        }
        let row_id = table::row_id(t, row, &ids, &header.names)?;
        table::unit_id(&row_id, t, row)?;
        for &q in &questions {
            let response = t.cell(row, q);
            if skip_empty && table::is_empty(response) {
                empty_answers += 1;
                continue;
            }
            let question = header.names.get(q).map_or("", String::as_str);
            let mut values: Vec<String> =
                carried.iter().map(|&c| t.cell(row, c).to_owned()).collect();
            values.push(question.to_owned());
            if let Some(label_row) = label_row {
                values.push(t.cell(label_row, q).to_owned());
            }
            values.push(response.to_owned());
            let id = table::unit_id(&format!("{row_id}|{question}"), t, row)?;
            units.push(id, table::place(t, row), values)?;
        }
    }
    Ok(Imported {
        dataset: units.finish(fields, &t.label)?,
        options: r.into_options(),
        numbered: ids.is_empty(),
        skipped: table::skipped([("empty rows", empty_rows), ("empty answers", empty_answers)]),
        warnings: [t.warnings.clone(), header.warnings].concat(),
    })
}
