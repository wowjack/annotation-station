//! The workbook (FORMATS §8.2). Every cell is written with the string API, so no text can
//! become a formula (SECURITY.md T11).

use rust_xlsxwriter::{DocProperties, ExcelDateTime, Workbook, XlsxError};

use super::Row;
use crate::error::{CoreError, Result};

/// A worksheet or cell is too big for the format: reported, never cut short.
fn failed(e: XlsxError) -> CoreError {
    CoreError::limit(format!("the workbook cannot hold this: {e}"))
}

pub(super) fn write(sheets: &[(&str, Vec<Row>)], created_ms: u64) -> Result<Vec<u8>> {
    let created = i64::try_from(created_ms / 1000)
        .ok()
        .and_then(|s| ExcelDateTime::from_timestamp(s).ok())
        .ok_or_else(|| CoreError::invalid_request("the creation time is out of range"))?;
    let mut workbook = Workbook::new();
    // Replaces the clock the library read, which must not show in the output.
    workbook.set_properties(&DocProperties::new().set_creation_datetime(&created));
    for (name, rows) in sheets {
        let sheet = workbook.add_worksheet();
        sheet.set_name(*name).map_err(failed)?;
        for (r, row) in rows.iter().enumerate() {
            // Out of range becomes the largest index, which the library refuses.
            let r = u32::try_from(r).unwrap_or(u32::MAX);
            for (c, cell) in row.iter().enumerate() {
                let c = u16::try_from(c).unwrap_or(u16::MAX);
                sheet.write_string(r, c, cell.as_ref()).map_err(failed)?;
            }
        }
    }
    workbook.save_to_buffer().map_err(failed)
}
