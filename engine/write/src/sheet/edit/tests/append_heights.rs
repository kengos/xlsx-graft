//! `SheetEdit::append_rows` with rows that have a height: a row with only a
//! height is written, counts for the first row compared with `last_row`, for
//! `last_row`, and for the rows the later calls refuse.

use super::{VIEWS, open, sheet, sheet_with_views, text};
use crate::sheet::SheetError;
use crate::{Row, RowCell, RowsWriter, SpooledRows};
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_spool::MemorySpools;

/// A sheet whose last row is 3.
const BASE: &str =
    r#"<sheetData><row r="1"><c r="A1"/></row><row r="3"><c r="A3"/></row></sheetData>"#;

/// The rows `spec` gives (a row number, its height and the columns of its
/// cells, each holding the integer 1), as `RowsWriter::finish` returns them.
pub(super) fn spooled(spec: &[(u32, Option<f64>, &[u16])]) -> SpooledRows {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for (number, height, columns) in spec {
        let cells: Vec<RowCell<'_>> = (columns.iter())
            .map(|&column| RowCell::new(column, None, CellValue::Integer(1)))
            .collect();
        let mut row = Row::new(*number, &cells);
        row.height = *height;
        writer.push(&row).unwrap();
    }
    writer.finish().unwrap()
}

#[test]
fn a_row_with_a_height_is_written_with_it_and_a_row_with_only_a_height_is_written_empty() {
    let got = text(&sheet_with_views(BASE), |edit| {
        edit.append_rows(spooled(&[(5, Some(9.0), &[2]), (6, Some(30.0), &[])]))
            .unwrap();
    });
    let expected = sheet_with_views(concat!(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="3"><c r="A3"/></row>"#,
        r#"<row r="5" ht="9" customHeight="1"><c r="B5"><v>1</v></c></row>"#,
        r#"<row r="6" ht="30" customHeight="1"/></sheetData>"#,
    ));
    assert_eq!(got, expected);
}

#[test]
fn rows_with_only_heights_are_written_and_leave_the_dimension_as_it_was() {
    let xml = sheet(&format!(r#"<dimension ref="A1:C3"/>{VIEWS}<sheetData/>"#));
    let got = text(&xml, |edit| {
        edit.append_rows(spooled(&[(9, Some(9.0), &[])])).unwrap();
    });
    let expected = sheet(&format!(
        r#"<dimension ref="A1:C3"/>{VIEWS}<sheetData><row r="9" ht="9" customHeight="1"/></sheetData>"#
    ));
    assert_eq!(got, expected);
}

#[test]
fn a_row_with_only_a_height_not_after_the_last_row_of_the_part_is_refused() {
    let mut edit = open(&sheet(BASE));
    for first in [1, 2, 3] {
        // The first row with a cell is after the last row, the first row
        // written is not.
        let rows = spooled(&[(first, Some(9.0), &[]), (6, None, &[1])]);
        let error = edit.append_rows(rows).unwrap_err();
        assert_eq!(error, SheetError::AppendOverlap { first, last: 3 });
    }
    assert_eq!(edit.append_rows(spooled(&[(4, Some(9.0), &[])])), Ok(()));
}

#[test]
fn the_last_row_is_the_last_row_written_with_only_a_height_included() {
    let mut edit = open(&sheet("<sheetData/>"));
    edit.append_rows(spooled(&[(2, None, &[1]), (8, Some(9.0), &[])]))
        .unwrap();
    assert_eq!(edit.last_row(), 8);
}

#[test]
fn a_call_that_touches_the_first_row_written_with_only_a_height_is_refused() {
    let mut edit = open(&sheet(BASE));
    edit.append_rows(spooled(&[(4, Some(9.0), &[]), (6, None, &[1])]))
        .unwrap();
    assert_eq!(
        edit.set_row_height(4, Some(1.0)),
        Err(SheetError::RowInAppended { row: 4, first: 4 })
    );
    assert_eq!(edit.set_row_height(3, Some(1.0)), Ok(()));
}
