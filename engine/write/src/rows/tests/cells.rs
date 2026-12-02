//! `RowsWriter::open_row`, `push_cell` and `close_row`: a row written one
//! cell at a time gives the bytes and the counts a pushed row gives, what each
//! call refuses, and what `push`, `open_row` and `finish` do with a row that
//! is still open.

use super::{num, render};
use crate::{Row, RowCell, RowsWriter, WriteError};
use xlsx_graft_cell::{CellRef, CellValue, Date, DateSystem, Written};
use xlsx_graft_spool::MemorySpools;

fn at(column: u16, row: u32) -> CellRef {
    CellRef::new(column, row).unwrap()
}

/// Pushes `cell`, which holds no string that is cut.
fn put(writer: &mut RowsWriter<'_>, cell: &RowCell<'_>) {
    assert_eq!(writer.push_cell(cell).unwrap(), Written::Whole);
}

#[test]
fn cells_of_an_open_row_give_the_bytes_and_the_counts_of_the_row_pushed() {
    let long = "a".repeat(32_768);
    let text = RowCell::new(4, Some(3), CellValue::String(&long));
    let cells = [num(2, 1.5), text];
    let mut spools = MemorySpools;
    let mut pushed = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    pushed.push(&Row::new(7, &cells)).unwrap();
    let mut pushed = pushed.finish().unwrap();

    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(7).unwrap();
    assert_eq!(writer.push_cell(&cells[0]).unwrap(), Written::Whole);
    assert_eq!(writer.last_truncated(), &[] as &[u16]);
    assert_eq!(writer.push_cell(&cells[1]).unwrap(), Written::Truncated);
    assert_eq!(writer.last_truncated(), &[4]);
    writer.close_row().unwrap();
    let mut opened = writer.finish().unwrap();

    assert_eq!(render(&mut opened), render(&mut pushed));
    assert_eq!(opened.cells(), pushed.cells());
    assert_eq!(opened.cells(), Some((at(2, 7), at(4, 7))));
    assert_eq!(opened.rows(), Some((7, 7)));
    assert_eq!(opened.truncated(), 1);
    assert!(!opened.has_heights());
}

#[test]
fn the_row_start_and_the_end_are_written_with_the_first_cell_and_the_close() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, 0, DateSystem::Base1900);
    writer.open_row(2).unwrap();
    put(&mut writer, &num(1, 1.0));
    put(&mut writer, &num(3, 2.0));
    writer.close_row().unwrap();
    writer.open_row(5).unwrap();
    put(&mut writer, &num(2, 3.0));
    writer.close_row().unwrap();
    assert_eq!(
        render(&mut writer.finish().unwrap()),
        concat!(
            r#"<row r="2"><c r="A2"><v>1</v></c><c r="C2"><v>2</v></c></row>"#,
            r#"<row r="5"><c r="B5"><v>3</v></c></row>"#,
        )
    );
}

#[test]
fn a_date_cell_is_written_in_the_date_system_of_the_writer() {
    let date = Date::from_iso("1904-01-02").unwrap();
    let mut out = Vec::new();
    for system in [DateSystem::Base1904, DateSystem::Base1900] {
        let mut spools = MemorySpools;
        let mut writer = RowsWriter::new(&mut spools, u64::MAX, system);
        writer.open_row(1).unwrap();
        put(&mut writer, &RowCell::new(1, None, CellValue::Date(date)));
        out.push(render(&mut writer.finish().unwrap()));
    }
    assert_eq!(out[0], r#"<row r="1"><c r="A1"><v>1</v></c></row>"#);
    assert_eq!(out[1], r#"<row r="1"><c r="A1"><v>1463</v></c></row>"#);
}

#[test]
fn a_row_opened_and_closed_with_no_cell_writes_nothing_and_counts_for_the_order() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(4).unwrap();
    writer.close_row().unwrap();
    let error = writer.open_row(4).unwrap_err();
    assert!(
        matches!(error, WriteError::RowOutOfOrder { row: 4, last: 4 }),
        "{error:?}"
    );
    writer.open_row(5).unwrap();
    writer.close_row().unwrap();
    let mut rows = writer.finish().unwrap();
    assert_eq!(render(&mut rows), "");
    assert_eq!((rows.rows(), rows.cells()), (None, None));
}

#[test]
fn close_row_with_no_open_row_does_nothing() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.close_row().unwrap();
    writer.open_row(1).unwrap();
    put(&mut writer, &num(1, 1.0));
    writer.close_row().unwrap();
    writer.close_row().unwrap();
    assert_eq!(
        render(&mut writer.finish().unwrap()),
        r#"<row r="1"><c r="A1"><v>1</v></c></row>"#
    );
}

#[test]
fn a_cell_with_no_open_row_is_refused_before_the_first_row_and_after_a_close() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    let error = writer.push_cell(&num(1, 1.0)).unwrap_err();
    assert!(matches!(error, WriteError::NoOpenRow), "{error:?}");
    writer.open_row(1).unwrap();
    writer.close_row().unwrap();
    let error = writer.push_cell(&num(1, 1.0)).unwrap_err();
    assert!(matches!(error, WriteError::NoOpenRow), "{error:?}");
    assert_eq!(render(&mut writer.finish().unwrap()), "");
}

#[test]
fn a_cell_that_is_refused_is_not_written_and_the_row_stays_open() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(3).unwrap();
    // Nothing of the row is written before its first cell is accepted.
    let error = writer.push_cell(&num(0, 1.0)).unwrap_err();
    assert!(
        matches!(error, WriteError::ColumnOutOfRange { row: 3, column: 0 }),
        "{error:?}"
    );
    let error = writer.push_cell(&num(1, f64::NAN)).unwrap_err();
    assert!(matches!(error, WriteError::CellRefused { .. }), "{error:?}");
    put(&mut writer, &num(5, 1.0));
    for column in [5, 4] {
        let error = writer.push_cell(&num(column, 2.0)).unwrap_err();
        assert!(
            matches!(error, WriteError::CellOutOfOrder { row: 3, last: 5, column: c } if c == column),
            "{error:?}"
        );
    }
    let error = writer.push_cell(&num(6, f64::INFINITY)).unwrap_err();
    assert!(matches!(error, WriteError::CellRefused { .. }), "{error:?}");
    put(&mut writer, &num(6, 3.0));
    writer.close_row().unwrap();
    let mut rows = writer.finish().unwrap();
    assert_eq!(
        render(&mut rows),
        r#"<row r="3"><c r="E3"><v>1</v></c><c r="F3"><v>3</v></c></row>"#
    );
    assert_eq!(rows.cells(), Some((at(5, 3), at(6, 3))));
}

#[test]
fn a_cut_string_that_is_refused_later_in_the_row_is_not_listed_by_the_next_call() {
    let long = "a".repeat(32_768);
    let text = |column| RowCell::new(column, None, CellValue::String(&long));
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(1).unwrap();
    assert_eq!(writer.push_cell(&text(1)).unwrap(), Written::Truncated);
    assert_eq!(writer.last_truncated(), &[1]);
    // The list is of the last call alone.
    put(&mut writer, &num(2, 1.0));
    assert_eq!(writer.last_truncated(), &[] as &[u16]);
    assert_eq!(writer.push_cell(&text(3)).unwrap(), Written::Truncated);
    assert_eq!(writer.last_truncated(), &[3]);
    assert!(writer.push_cell(&num(3, 1.0)).is_err());
    assert_eq!(writer.last_truncated(), &[] as &[u16]);
    assert_eq!(writer.push_cell(&text(4)).unwrap(), Written::Truncated);
    assert_eq!(writer.last_truncated(), &[4]);
    // Opening a row empties the list too.
    writer.open_row(2).unwrap();
    assert_eq!(writer.last_truncated(), &[] as &[u16]);
    assert_eq!(writer.finish().unwrap().truncated(), 3);
}

#[test]
fn a_row_number_outside_the_sheet_or_not_after_the_last_row_is_refused_by_open_row() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for row in [0, 1_048_577] {
        let error = writer.open_row(row).unwrap_err();
        assert!(
            matches!(error, WriteError::RowOutOfRange { row: r } if r == row),
            "{error:?}"
        );
    }
    writer.push(&Row::new(5, &[num(1, 1.0)])).unwrap();
    for row in [5, 4] {
        let error = writer.open_row(row).unwrap_err();
        assert!(
            matches!(error, WriteError::RowOutOfOrder { row: r, last: 5 } if r == row),
            "{error:?}"
        );
    }
    // A refused `open_row` opens nothing.
    let error = writer.push_cell(&num(1, 1.0)).unwrap_err();
    assert!(matches!(error, WriteError::NoOpenRow), "{error:?}");
    writer.open_row(1_048_576).unwrap();
    put(&mut writer, &num(16_384, 1.0));
    let mut rows = writer.finish().unwrap();
    assert_eq!(rows.rows(), Some((5, 1_048_576)));
    assert!(
        render(&mut rows).ends_with(r#"<row r="1048576"><c r="XFD1048576"><v>1</v></c></row>"#)
    );
}

#[test]
fn open_row_closes_the_row_that_is_open_and_checks_the_order_after_it() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(3).unwrap();
    put(&mut writer, &num(1, 1.0));
    let error = writer.open_row(3).unwrap_err();
    assert!(
        matches!(error, WriteError::RowOutOfOrder { row: 3, last: 3 }),
        "{error:?}"
    );
    // The open row was closed, so no cell goes to it any more.
    let error = writer.push_cell(&num(2, 1.0)).unwrap_err();
    assert!(matches!(error, WriteError::NoOpenRow), "{error:?}");
    writer.open_row(4).unwrap();
    put(&mut writer, &num(1, 2.0));
    writer.open_row(6).unwrap();
    put(&mut writer, &num(1, 3.0));
    assert_eq!(
        render(&mut writer.finish().unwrap()),
        concat!(
            r#"<row r="3"><c r="A3"><v>1</v></c></row>"#,
            r#"<row r="4"><c r="A4"><v>2</v></c></row>"#,
            r#"<row r="6"><c r="A6"><v>3</v></c></row>"#,
        )
    );
}

#[test]
fn push_closes_the_row_that_is_open_first() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(2).unwrap();
    put(&mut writer, &num(1, 1.0));
    let error = writer.push(&Row::new(2, &[num(1, 2.0)])).unwrap_err();
    assert!(
        matches!(error, WriteError::RowOutOfOrder { row: 2, last: 2 }),
        "{error:?}"
    );
    let error = writer.push_cell(&num(2, 1.0)).unwrap_err();
    assert!(matches!(error, WriteError::NoOpenRow), "{error:?}");
    writer.open_row(3).unwrap();
    put(&mut writer, &num(1, 3.0));
    writer.push(&Row::new(4, &[num(1, 4.0)])).unwrap();
    assert_eq!(
        render(&mut writer.finish().unwrap()),
        concat!(
            r#"<row r="2"><c r="A2"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>3</v></c></row>"#,
            r#"<row r="4"><c r="A4"><v>4</v></c></row>"#,
        )
    );
}

#[test]
fn finish_closes_the_row_that_is_open() {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    writer.open_row(9).unwrap();
    put(&mut writer, &num(2, 1.0));
    let mut rows = writer.finish().unwrap();
    assert_eq!(
        render(&mut rows),
        r#"<row r="9"><c r="B9"><v>1</v></c></row>"#
    );
    assert_eq!(rows.rows(), Some((9, 9)));
}

#[test]
fn a_spool_that_fails_in_a_cell_makes_the_writer_unusable() {
    let text = |row: u32| format!("{row}{}", "x".repeat(50_000));
    let mut failing = super::storage::Failing;
    let mut writer = RowsWriter::new(&mut failing, 100, DateSystem::Base1900);
    let mut failed = None;
    writer.open_row(1).unwrap();
    for column in 1..=200 {
        let value = text(u32::from(column));
        let cell = RowCell::new(column, None, CellValue::String(&value));
        if let Err(error) = writer.push_cell(&cell) {
            failed = Some(error);
            break;
        }
    }
    let error = failed.unwrap();
    assert!(matches!(error, WriteError::Spool(_)), "{error:?}");
    for error in [
        writer.push_cell(&num(1_000, 1.0)).unwrap_err(),
        writer.close_row().unwrap_err(),
        writer.open_row(2).unwrap_err(),
        writer.push(&Row::new(3, &[])).unwrap_err(),
    ] {
        assert!(matches!(error, WriteError::Unusable), "{error:?}");
    }
    assert!(matches!(writer.finish(), Err(WriteError::Unusable)));
}

#[test]
fn no_open_row_is_an_error_with_a_message_that_says_so() {
    assert_eq!(
        WriteError::NoOpenRow.to_string(),
        "a cell was given with no row open"
    );
}
