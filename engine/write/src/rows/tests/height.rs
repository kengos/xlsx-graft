//! `Row::height`: the `ht` and `customHeight` written, the heights accepted
//! and refused, the order of the checks, a row that has a height and no
//! cell, and `written_rows`.

use super::{at, finished, num, render, writer};
use crate::{Row, RowCell, WriteError};
use xlsx_graft_cell::CellValue;
use xlsx_graft_spool::MemorySpools;

/// The row `number` holding `cells` with the height `height`.
fn tall<'a>(number: u32, height: f64, cells: &'a [RowCell<'a>]) -> Row<'a> {
    let mut row = Row::new(number, cells);
    row.height = Some(height);
    row
}

#[test]
fn a_new_row_has_no_height() {
    assert_eq!(Row::new(1, &[]).height, None);
}

#[test]
fn a_height_is_written_as_ht_and_custom_height_on_the_row_start_tag() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    writer.push(&tall(2, 20.0, &[num(2, 1.0)])).unwrap();
    writer.push(&tall(3, 12.5, &[num(1, 1.0)])).unwrap();
    writer.push(&Row::new(4, &[num(1, 1.0)])).unwrap();
    let mut rows = writer.finish().unwrap();
    assert_eq!(
        render(&mut rows),
        concat!(
            r#"<row r="2" ht="20" customHeight="1"><c r="B2"><v>1</v></c></row>"#,
            r#"<row r="3" ht="12.5" customHeight="1"><c r="A3"><v>1</v></c></row>"#,
            r#"<row r="4"><c r="A4"><v>1</v></c></row>"#,
        )
    );
}

#[test]
fn the_heights_0_and_409_are_accepted() {
    let mut rows = finished_heights(&[(1, 0.0), (2, 409.0)]);
    assert_eq!(
        render(&mut rows),
        concat!(
            r#"<row r="1" ht="0" customHeight="1"/>"#,
            r#"<row r="2" ht="409" customHeight="1"/>"#,
        )
    );
}

/// Rows with no cell, each with the height given.
fn finished_heights(heights: &[(u32, f64)]) -> crate::SpooledRows {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    for (number, height) in heights {
        writer.push(&tall(*number, *height, &[])).unwrap();
    }
    writer.finish().unwrap()
}

#[test]
fn a_height_that_is_not_finite_or_is_outside_0_to_409_is_refused_and_the_writer_is_unchanged() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    for height in [
        -1.0,
        -0.001,
        409.001,
        409.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        let error = writer.push(&tall(3, height, &[num(1, 1.0)])).unwrap_err();
        let WriteError::RowHeightOutOfRange { row, height: given } = error else {
            panic!("{error:?}");
        };
        assert_eq!(row, 3);
        assert!(given == height || (given.is_nan() && height.is_nan()));
    }
    // Row 3 was never pushed, so it can be pushed now.
    writer.push(&tall(3, 9.0, &[num(2, 5.0)])).unwrap();
    let mut rows = writer.finish().unwrap();
    assert_eq!(
        render(&mut rows),
        r#"<row r="3" ht="9" customHeight="1"><c r="B3"><v>5</v></c></row>"#
    );
    assert_eq!(rows.cells(), Some((at(2, 3), at(2, 3))));
    assert_eq!(rows.written_rows(), Some((3, 3)));
}

#[test]
fn the_error_message_names_the_row_and_the_height() {
    let error = WriteError::RowHeightOutOfRange {
        row: 3,
        height: 410.0,
    };
    assert_eq!(
        error.to_string(),
        "the height 410 of row 3 is not a number from 0 to 409"
    );
}

#[test]
fn the_row_number_and_the_row_order_are_checked_before_the_height() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    let error = writer.push(&tall(0, -1.0, &[])).unwrap_err();
    assert!(
        matches!(error, WriteError::RowOutOfRange { row: 0 }),
        "{error:?}"
    );
    writer.push(&Row::new(5, &[num(1, 1.0)])).unwrap();
    let error = writer.push(&tall(5, -1.0, &[])).unwrap_err();
    assert!(
        matches!(error, WriteError::RowOutOfOrder { row: 5, last: 5 }),
        "{error:?}"
    );
}

#[test]
fn the_height_is_checked_before_the_cells() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    let cells = [
        RowCell::new(0, None, CellValue::Number(f64::NAN)),
        num(0, 1.0),
    ];
    let error = writer.push(&tall(1, -1.0, &cells)).unwrap_err();
    assert!(
        matches!(error, WriteError::RowHeightOutOfRange { row: 1, .. }),
        "{error:?}"
    );
    // With a height in range, the cells are checked.
    let error = writer.push(&tall(1, 5.0, &cells)).unwrap_err();
    assert!(
        matches!(error, WriteError::ColumnOutOfRange { .. }),
        "{error:?}"
    );
}

#[test]
fn a_row_with_a_height_and_no_cell_is_written_as_an_empty_row_that_is_no_cell_range() {
    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    writer.push(&tall(3, 9.0, &[])).unwrap();
    // The row counts for the order.
    let error = writer.push(&Row::new(3, &[num(1, 1.0)])).unwrap_err();
    assert!(matches!(error, WriteError::RowOutOfOrder { last: 3, .. }));
    let mut rows = writer.finish().unwrap();
    assert_eq!(render(&mut rows), r#"<row r="3" ht="9" customHeight="1"/>"#);
    assert_eq!(rows.cells(), None);
    assert_eq!(rows.written_rows(), Some((3, 3)));
    assert_eq!(rows.truncated(), 0);
}

#[test]
fn written_rows_is_the_first_and_last_row_written_a_row_with_only_a_height_included() {
    let none = finished(&[(2, &[]), (4, &[])]);
    assert_eq!(none.written_rows(), None);
    assert_eq!(finished(&[]).written_rows(), None);

    let mut spools = MemorySpools;
    let mut writer = writer(&mut spools);
    // Rows with neither a cell nor a height are not written.
    writer.push(&Row::new(2, &[])).unwrap();
    writer.push(&tall(3, 9.0, &[])).unwrap();
    writer.push(&Row::new(5, &[num(4, 1.0)])).unwrap();
    writer.push(&Row::new(7, &[])).unwrap();
    writer.push(&tall(9, 1.0, &[])).unwrap();
    writer.push(&Row::new(10, &[])).unwrap();
    let rows = writer.finish().unwrap();
    assert_eq!(rows.written_rows(), Some((3, 9)));
    // The cells' range does not include the rows with only a height.
    assert_eq!(rows.cells(), Some((at(4, 5), at(4, 5))));

    let rows = finished(&[(6, &[num(1, 1.0)])]);
    assert_eq!(rows.written_rows(), Some((6, 6)));
}

#[test]
fn has_heights_is_true_only_when_one_of_the_rows_written_has_a_height() {
    assert!(!finished(&[]).has_heights());
    assert!(!finished(&[(2, &[num(1, 1.0)])]).has_heights());
    let mut spools = MemorySpools;
    let mut pushed = writer(&mut spools);
    pushed.push(&Row::new(1, &[num(1, 1.0)])).unwrap();
    pushed.push(&tall(2, 9.0, &[])).unwrap();
    assert!(pushed.finish().unwrap().has_heights());
    let mut spools = MemorySpools;
    let mut pushed = writer(&mut spools);
    pushed.push(&tall(2, 9.0, &[num(3, 1.0)])).unwrap();
    assert!(pushed.finish().unwrap().has_heights());
    // A row with a height, then a row with a cell and no height: the last
    // row written has no height, and one row written has.
    let mut spools = MemorySpools;
    let mut pushed = writer(&mut spools);
    pushed.push(&tall(1, 9.0, &[])).unwrap();
    pushed.push(&Row::new(2, &[num(1, 1.0)])).unwrap();
    assert!(pushed.finish().unwrap().has_heights());
}

#[test]
fn a_row_that_is_refused_does_not_set_has_heights() {
    let mut spools = MemorySpools;
    let mut pushed = writer(&mut spools);
    // Each row below has a height and is refused: a height outside 0 to 409,
    // cells whose columns are not ascending, the row number 0, and a row
    // number that is not after the row before it.
    assert!(pushed.push(&tall(1, 410.0, &[])).is_err());
    assert!(
        pushed
            .push(&tall(2, 9.0, &[num(2, 1.0), num(1, 1.0)]))
            .is_err()
    );
    assert!(pushed.push(&tall(0, 9.0, &[])).is_err());
    // Row 3 has neither a cell nor a height and is not written, but it becomes
    // the last row: the next row 3 is refused because 3 is not after 3.
    pushed.push(&Row::new(3, &[])).unwrap();
    assert!(pushed.push(&tall(3, 9.0, &[])).is_err());
    assert!(!pushed.finish().unwrap().has_heights());
}
