//! CSV, TSV and XLSX files to raw tables (`crates/core/ARCHITECTURE.md` §11.2).

use std::io::Cursor;

use calamine::{DataRef, ExcelDateTime, Reader, Xlsx};

use super::SourceFile;
use crate::error::{CoreError, Result};

/// Rows in a table: the most a spreadsheet can hold.
pub const MAX_ROWS: usize = 1_048_576;
/// Columns in a table: the most a spreadsheet can hold.
pub const MAX_COLUMNS: usize = 16_384;
/// Cells read from one source file, counting empty cells left of filled ones, and empty rows above
/// filled ones as one each: that is the memory they take.
pub const MAX_CELLS: usize = 10_000_000;
/// Cells of one table that a warning names. Of the others it says how many they are.
pub const MAX_WARNINGS: usize = 100;

/// One sheet, or the whole of a CSV or TSV file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTable {
    /// The sheet name; for CSV and TSV, the file name.
    pub name: String,
    /// How messages name this table: `survey.csv`, or `sheet "P1" of survey.xlsx`.
    pub label: String,
    /// `rows[i]` is row `i + 1` as a spreadsheet numbers it. Rows have different
    /// lengths; a missing cell is empty.
    pub rows: Vec<Vec<String>>,
    /// Problems with individual cells (for example a formula error).
    pub warnings: Vec<String>,
}

impl RawTable {
    /// The cell at 1-based `row` and 0-based `column`; empty when absent.
    pub fn cell(&self, row: usize, column: usize) -> &str {
        row.checked_sub(1)
            .and_then(|r| self.rows.get(r))
            .and_then(|cells| cells.get(column))
            .map_or("", String::as_str)
    }

    /// The number of columns: the length of the longest row.
    pub fn width(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }
}

/// Whether a source file holds sheets (XLSX) or a single table (CSV, TSV).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Delimited,
    Workbook,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
    pub kind: Kind,
    /// In file order (workbook order for sheets).
    pub tables: Vec<RawTable>,
}

/// The lowercase extension of a file name, without the dot; empty if none.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

pub fn read(file: &SourceFile) -> Result<Tables> {
    match extension(&file.name).as_str() {
        "csv" => read_delimited(file, b','),
        "tsv" => read_delimited(file, b'\t'),
        "xlsx" => read_xlsx(file),
        _ => Err(CoreError::import(format!(
            "{} cannot be read: only .csv, .tsv and .xlsx files can be imported",
            file.name
        ))
        .with("file", &file.name)),
    }
}

/// Counts the cells of a file against [`MAX_CELLS`] and positions against the spreadsheet limits.
struct Budget {
    cells: usize,
}

impl Budget {
    fn new() -> Self {
        Self { cells: 0 }
    }

    /// Accounts for a cell in 1-based `row` of the table called `label` that makes the row `columns`
    /// long, adding `added` cells to the total.
    fn take(&mut self, label: &str, row: usize, columns: usize, added: usize) -> Result<()> {
        if row > MAX_ROWS {
            return Err(CoreError::limit(format!(
                "{label} has more than {MAX_ROWS} rows, the most a spreadsheet can hold"
            )));
        }
        if columns > MAX_COLUMNS {
            return Err(CoreError::limit(format!(
                "row {row} of {label} has more than {MAX_COLUMNS} columns, the most a spreadsheet can hold"
            ))
            .with("row", row));
        }
        self.cells = self.cells.saturating_add(added);
        if self.cells > MAX_CELLS {
            return Err(CoreError::limit(format!(
                "{label} has more than {MAX_CELLS} cells (counting empty cells left of filled ones and empty rows above them)"
            )));
        }
        Ok(())
    }
}

/// A sheet while it is read.
struct Sheet {
    table: RawTable,
    /// Cells with errors that no warning names.
    unnamed: usize,
}

impl Sheet {
    fn new(name: String, label: String) -> Self {
        let table = RawTable {
            name,
            label,
            rows: Vec::new(),
            warnings: Vec::new(),
        };
        Self { table, unnamed: 0 }
    }

    /// Puts what is in a cell where it is; both numbers start at 0.
    fn put(
        &mut self,
        budget: &mut Budget,
        row: usize,
        column: usize,
        value: &DataRef,
    ) -> Result<()> {
        let RawTable {
            label,
            rows,
            warnings,
            ..
        } = &mut self.table;
        let mut problem = None;
        let text = cell_text(value, &mut |p| problem = Some(p));
        if let Some(problem) = problem {
            budget.take(label, row + 1, column + 1, 1)?;
            if warnings.len() < MAX_WARNINGS {
                let at = column_letters(column);
                warnings.push(format!(
                    "{at}{} on {label} {problem}; it was imported as empty",
                    row + 1
                ));
            } else {
                self.unnamed += 1;
            }
        }
        if text.is_empty() {
            return Ok(());
        }
        let length = rows.get(row).map_or(0, Vec::len);
        let above = row.saturating_sub(rows.len());
        let added = (column + 1).saturating_sub(length) + above;
        budget.take(label, row + 1, column + 1, added)?;
        if rows.len() <= row {
            rows.resize_with(row + 1, Vec::new);
        }
        if let Some(cells) = rows.get_mut(row) {
            if cells.len() <= column {
                cells.resize_with(column + 1, String::new);
            }
            if let Some(slot) = cells.get_mut(column) {
                *slot = text;
            }
        }
        Ok(())
    }

    fn done(self) -> RawTable {
        let mut table = self.table;
        if self.unnamed > 0 {
            table.warnings.push(format!(
                "{} more cells on {} contain errors; they were imported as empty",
                self.unnamed, table.label
            ));
        }
        table
    }
}

fn read_delimited(file: &SourceFile, delimiter: u8) -> Result<Tables> {
    let bytes = file
        .bytes
        .strip_prefix(b"\xEF\xBB\xBF")
        .unwrap_or(&file.bytes);
    if let Err(e) = std::str::from_utf8(bytes) {
        let line = bytes
            .get(..e.valid_up_to())
            .map_or(0, |b| b.iter().filter(|&&c| c == b'\n').count())
            + 1;
        return Err(CoreError::import(format!(
            "{} is not UTF-8 text (line {line}). Save it again as \"CSV UTF-8\" and choose it again.",
            file.name
        ))
        .with("file", &file.name)
        .with("line", line));
    }
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(bytes);
    let mut record = csv::ByteRecord::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut budget = Budget::new();
    loop {
        let before = usize::try_from(reader.position().byte()).unwrap_or(usize::MAX);
        let more = reader.read_byte_record(&mut record).map_err(|e| {
            CoreError::import(format!("{} could not be read: {e}", file.name))
                .with("file", &file.name)
        })?;
        if !more {
            break;
        }
        // The reader skips blank lines; they are rows of the table all the same.
        let blank = blank_lines_before(bytes, before);
        let row = rows.len() + blank + 1;
        budget.take(&file.name, row, record.len(), record.len() + blank)?;
        rows.resize_with(row - 1, Vec::new);
        let cells = record
            .iter()
            // The whole input is valid UTF-8 and delimiters are ASCII, so every field is.
            .map(|field| String::from_utf8_lossy(field).into_owned())
            .collect();
        rows.push(cells);
    }
    Ok(Tables {
        kind: Kind::Delimited,
        tables: vec![RawTable {
            name: file.name.to_owned(),
            label: file.name.to_owned(),
            rows,
            warnings: Vec::new(),
        }],
    })
}

/// The number of line breaks between the reader's position before a record (just after
/// the previous record's terminator, or inside its `\r\n`) and the record's first byte.
fn blank_lines_before(bytes: &[u8], mut at: usize) -> usize {
    if at > 0 && bytes.get(at - 1) == Some(&b'\r') && bytes.get(at) == Some(&b'\n') {
        at += 1; // the rest of the previous record's terminator
    }
    let mut breaks = 0;
    while let Some(&b) = bytes.get(at) {
        match b {
            b'\r' => {
                at += if bytes.get(at + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
            }
            b'\n' => at += 1,
            _ => break,
        }
        breaks += 1;
    }
    breaks
}

fn read_xlsx(file: &SourceFile) -> Result<Tables> {
    let unreadable = |e: &dyn std::fmt::Display| {
        CoreError::import(format!(
            "{} is not a readable .xlsx workbook ({e})",
            file.name
        ))
        .with("file", &file.name)
    };
    let mut workbook: Xlsx<_> = Xlsx::new(Cursor::new(&file.bytes)).map_err(|e| unreadable(&e))?;
    let mut tables = Vec::new();
    let mut budget = Budget::new();
    for name in workbook.sheet_names() {
        let label = format!("sheet {name:?} of {}", file.name);
        let mut reader = workbook
            .worksheet_cells_reader(&name)
            .map_err(|e| unreadable(&e))?;
        let mut sheet = Sheet::new(name, label);
        while let Some(cell) = reader.next_cell().map_err(|e| unreadable(&e))? {
            let (row, column) = cell.get_position();
            sheet.put(&mut budget, row as usize, column as usize, cell.get_value())?;
        }
        tables.push(sheet.done());
    }
    Ok(Tables {
        kind: Kind::Workbook,
        tables,
    })
}

/// A cell's value as text (SPEC §2.2). `problem` is told about cells read as empty.
fn cell_text(value: &DataRef, problem: &mut dyn FnMut(String)) -> String {
    match value {
        DataRef::Int(i) => i.to_string(),
        DataRef::Float(f) => float_text(*f),
        DataRef::String(s) | DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => s.clone(),
        DataRef::SharedString(s) => (*s).to_owned(),
        DataRef::Bool(b) => b.to_string(),
        DataRef::DateTime(dt) => datetime_text(dt),
        DataRef::Error(e) => {
            problem(format!("contains the error {e}"));
            String::new()
        }
        DataRef::Empty => String::new(),
    }
}

/// The shortest text that reads back as the same number; never an exponent.
fn float_text(f: f64) -> String {
    if f == 0.0 {
        "0".to_owned() // also for -0
    } else {
        f.to_string()
    }
}

/// `2026-03-01`, `2026-03-01T14:30:00`, `14:30:00` (a time without a date), or
/// `36:15:00` (a duration); milliseconds are added only when not zero.
fn datetime_text(dt: &ExcelDateTime) -> String {
    let serial = dt.as_f64();
    if dt.is_duration() {
        let total_ms = (serial.abs() * 86_400_000.0).round() as u64;
        let sign = if serial < 0.0 { "-" } else { "" };
        let (h, rest) = (total_ms / 3_600_000, total_ms % 3_600_000);
        let (m, s, ms) = (rest / 60_000, rest % 60_000 / 1000, rest % 1000);
        return format!("{sign}{h:02}:{m:02}:{s:02}{}", millis(ms));
    }
    let (year, month, day, h, m, s, ms) = dt.to_ymd_hms_milli();
    let time = format!("{h:02}:{m:02}:{s:02}{}", millis(u64::from(ms)));
    if (0.0..1.0).contains(&serial) {
        time
    } else if (h, m, s, ms) == (0, 0, 0, 0) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{time}")
    }
}

fn millis(ms: u64) -> String {
    if ms == 0 {
        String::new()
    } else {
        format!(".{ms:03}")
    }
}

/// `A`, `B`, …, `Z`, `AA`, … for a 0-based column.
pub(crate) fn column_letters(column: usize) -> String {
    let mut n = column + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(char::from(b'A' + rem as u8));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{CellErrorType, ExcelDateTimeType};

    fn file(name: &str, bytes: &[u8]) -> SourceFile {
        SourceFile {
            name: name.to_owned(),
            bytes: bytes.to_owned(),
            modified: 0,
        }
    }

    fn csv(bytes: &[u8]) -> Result<RawTable> {
        read(&file("t.csv", bytes)).map(|t| t.tables.into_iter().next().unwrap())
    }

    fn rows(t: &RawTable) -> Vec<Vec<&str>> {
        t.rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect()
    }

    #[test]
    fn csv_rows_are_numbered_as_a_spreadsheet_numbers_them() {
        let t = csv(b"h1,h2\r\n\r\na,\"multi\nline\"\n\n\n,\nb,c\n  \nd,e").unwrap();
        assert_eq!(
            rows(&t),
            vec![
                vec!["h1", "h2"],
                vec![],
                vec!["a", "multi\nline"],
                vec![],
                vec![],
                vec!["", ""],
                vec!["b", "c"],
                vec!["  "],
                vec!["d", "e"],
            ]
        );
        assert_eq!(t.cell(3, 1), "multi\nline");
        assert_eq!(t.cell(3, 5), "");
        assert_eq!(t.cell(0, 0), "");
        assert_eq!(t.width(), 2);
    }

    #[test]
    fn blank_lines_at_the_start_and_lone_carriage_returns_count() {
        let t = csv(b"\n\r\n\rx\ry").unwrap();
        assert_eq!(rows(&t), vec![vec![], vec![], vec![], vec!["x"], vec!["y"]]);
    }

    #[test]
    fn a_bom_is_stripped_and_tsv_splits_on_tabs() {
        assert_eq!(
            rows(&csv(b"\xEF\xBB\xBFa,b").unwrap()),
            vec![vec!["a", "b"]]
        );
        let file = file("T.TSV", b"a\tb,c");
        assert_eq!(read(&file).unwrap().tables[0].rows, vec![vec!["a", "b,c"]]);
    }

    #[test]
    fn non_utf8_text_is_refused_with_its_line() {
        let err = csv(b"name\nJos\xe9\n").unwrap_err();
        assert!(
            err.message.contains("not UTF-8 text (line 2)"),
            "{}",
            err.message
        );
        assert_eq!(err.detail["line"], "2");
    }

    #[test]
    fn unknown_extensions_are_refused() {
        let file = file("data.ods", b"");
        assert!(
            read(&file)
                .unwrap_err()
                .message
                .contains("only .csv, .tsv and .xlsx")
        );
    }

    #[test]
    fn limits_are_enforced() {
        let wide = format!("{}\n", ",".repeat(MAX_COLUMNS));
        assert!(
            csv(wide.as_bytes())
                .unwrap_err()
                .message
                .contains("columns")
        );
        let ok = format!("{}\n", ",".repeat(MAX_COLUMNS - 1));
        assert!(csv(ok.as_bytes()).is_ok());
        let tall = "\n".repeat(MAX_ROWS) + "x";
        assert!(csv(tall.as_bytes()).unwrap_err().message.contains("rows"));
        let many = (",".repeat(9_999) + "\n").repeat(1001);
        assert!(csv(many.as_bytes()).unwrap_err().message.contains("cells"));
    }

    /// A row takes memory even if nothing is in it.
    #[test]
    fn empty_rows_above_filled_ones_count_as_cells() {
        let mut budget = Budget::new();
        let mut sheet = Sheet::new("s".into(), "sheet \"s\"".into());
        let x = DataRef::SharedString("x");
        sheet.put(&mut budget, 0, 1, &x).unwrap();
        assert_eq!(budget.cells, 2);
        // Four rows without anything, then one with a cell.
        sheet.put(&mut budget, 5, 0, &x).unwrap();
        assert_eq!(budget.cells, 2 + 4 + 1);
        sheet.put(&mut budget, 5, 0, &x).unwrap();
        sheet.put(&mut budget, 3, 0, &x).unwrap();
        assert_eq!(budget.cells, 2 + 4 + 1 + 1);
        // One cell at the very bottom of each sheet: they are not many, but the rows are.
        let mut budget = Budget::new();
        let bottom = |i: usize, budget: &mut Budget| {
            let mut sheet = Sheet::new(format!("s{i}"), format!("s{i}"));
            sheet.put(budget, MAX_ROWS - 1, 0, &x)
        };
        for i in 0..9 {
            bottom(i, &mut budget).unwrap();
        }
        let e = bottom(9, &mut budget).unwrap_err();
        assert_eq!(e.code, crate::error::ErrorCode::LimitExceeded);
        assert!(e.message.contains("s9 has more than"), "{}", e.message);
    }

    #[test]
    fn cells_with_errors_count_and_only_the_first_are_named() {
        let mut budget = Budget::new();
        let mut sheet = Sheet::new("s".into(), "sheet \"s\"".into());
        let error = DataRef::Error(CellErrorType::Div0);
        for row in 0..MAX_WARNINGS + 25 {
            sheet.put(&mut budget, row, 2, &error).unwrap();
        }
        assert_eq!(budget.cells, MAX_WARNINGS + 25);
        let table = sheet.done();
        assert!(table.rows.is_empty());
        assert_eq!(table.warnings.len(), MAX_WARNINGS + 1);
        assert_eq!(
            table.warnings[0],
            "C1 on sheet \"s\" contains the error #DIV/0!; it was imported as empty"
        );
        assert_eq!(
            table.warnings[MAX_WARNINGS],
            "25 more cells on sheet \"s\" contain errors; they were imported as empty"
        );
        budget.cells = MAX_CELLS;
        let mut other = Sheet::new("t".into(), "t".into());
        assert!(other.put(&mut budget, 0, 0, &error).is_err());
        assert!(other.put(&mut budget, 0, 0, &DataRef::Empty).is_ok());
    }

    #[test]
    fn numbers_are_written_in_their_shortest_exact_form() {
        assert_eq!(float_text(0.1), "0.1");
        assert_eq!(float_text(3.0), "3");
        assert_eq!(float_text(-0.0), "0");
        assert_eq!(float_text(1e21), "1000000000000000000000");
        assert_eq!(float_text(1.5e-7), "0.00000015");
        assert_eq!(float_text(-2.25), "-2.25");
    }

    #[test]
    fn dates_and_times_are_iso_8601() {
        let dt = |v: f64, kind| datetime_text(&ExcelDateTime::new(v, kind, false));
        let d = ExcelDateTimeType::DateTime;
        assert_eq!(dt(46082.0, d), "2026-03-01");
        assert_eq!(dt(46082.0 + 14.5 / 24.0, d), "2026-03-01T14:30:00");
        assert_eq!(
            dt(46082.0 + (14.5 * 3600.0 + 0.25) / 86400.0, d),
            "2026-03-01T14:30:00.250"
        );
        assert_eq!(dt(0.6041666666666666, d), "14:30:00");
        assert_eq!(dt(1.5, ExcelDateTimeType::TimeDelta), "36:00:00");
        assert_eq!(dt(-0.5, ExcelDateTimeType::TimeDelta), "-12:00:00");
        let d1904 = ExcelDateTime::new(44620.0, d, true);
        assert_eq!(datetime_text(&d1904), "2026-03-01");
    }

    #[test]
    fn other_cells_become_text_and_errors_are_reported() {
        let mut problems = Vec::new();
        let mut note = |p: String| problems.push(p);
        assert_eq!(cell_text(&DataRef::Int(-7), &mut note), "-7");
        assert_eq!(cell_text(&DataRef::Bool(true), &mut note), "true");
        assert_eq!(cell_text(&DataRef::SharedString("s"), &mut note), "s");
        assert_eq!(cell_text(&DataRef::Empty, &mut note), "");
        assert_eq!(
            cell_text(&DataRef::Error(CellErrorType::Div0), &mut note),
            ""
        );
        assert_eq!(problems, ["contains the error #DIV/0!"]);
    }

    #[test]
    fn column_letters_count_like_a_spreadsheet() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(701), "ZZ");
        assert_eq!(column_letters(702), "AAA");
        assert_eq!(column_letters(MAX_COLUMNS - 1), "XFD");
    }
}
