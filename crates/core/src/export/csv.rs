//! CSV as FORMATS §8 wants it: UTF-8 with BOM, RFC 4180 quoting, `\r\n`.

use ::csv::{Terminator, WriterBuilder};

use super::Row;
use crate::error::{CoreError, Result};

/// So spreadsheet programs detect the encoding.
const BOM: &[u8] = b"\xEF\xBB\xBF";

pub(super) fn write(rows: &[Row]) -> Result<Vec<u8>> {
    let failed = |e: String| CoreError::invalid_request(format!("the CSV cannot be written: {e}"));
    let mut writer = WriterBuilder::new()
        .terminator(Terminator::CRLF)
        .from_writer(BOM.to_vec());
    for row in rows {
        writer
            .write_record(row.iter().map(|cell| cell.as_bytes()))
            .map_err(|e| failed(e.to_string()))?;
    }
    writer.into_inner().map_err(|e| failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn cells_are_quoted_when_they_must_be_and_written_verbatim() {
        let rows = vec![
            vec!["a".into(), "b".into()],
            vec!["x,y".into(), "say \"hi\"".into()],
            vec!["two\nlines".into(), "=1+1".into()],
            vec!["".into(), "é".into()],
        ];
        assert_eq!(
            String::from_utf8(super::write(&rows).unwrap()).unwrap(),
            "\u{feff}a,b\r\n\"x,y\",\"say \"\"hi\"\"\"\r\n\"two\nlines\",=1+1\r\n,é\r\n"
        );
    }
}
