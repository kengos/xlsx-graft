//! The place of the cells a `SheetEdit` writes: in a row of the part (before,
//! between and after its cells), in a row the part lacks (before, between
//! and after its rows, in an empty `sheetData`, in a part with none), with
//! a row's height, the `spans` of the rows that are written and of the rows
//! that are not, the rows and cells that have no `r`, and the rows and cells
//! that are as they were.

use super::{at, refusal, sheet, sheet_with_views, text};
use crate::sheet::SheetEdit;
use xlsx_graft_cell::{CellValue, DateSystem};

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// Writes the number `n` in `cell`, with no format of its own.
fn put(edit: &mut SheetEdit, cell: &str, n: i64) {
    let value = CellValue::Integer(n);
    let _ = edit.set_cell(at(cell), &value, None, SYSTEM).unwrap();
}

#[test]
fn a_cell_the_part_lacks_is_written_in_the_order_of_the_columns() {
    let xml = sheet(r#"<sheetData><row r="2"><c r="B2"/><c r="D2"/></row></sheetData>"#);
    let got = text(&xml, |edit| {
        // Not in the order of the columns.
        put(edit, "E2", 5);
        put(edit, "A2", 1);
        put(edit, "C2", 3);
    });
    let expected = sheet(
        r#"<sheetData><row r="2"><c r="A2"><v>1</v></c><c r="B2"/><c r="C2"><v>3</v></c><c r="D2"/><c r="E2"><v>5</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_row_the_part_lacks_is_written_in_the_order_of_the_rows_with_its_cells() {
    let xml = sheet(r#"<sheetData><row r="2"><c r="A2"/></row><row r="4"/></sheetData>"#);
    let got = text(&xml, |edit| {
        put(edit, "B5", 5);
        put(edit, "A1", 1);
        edit.set_cell_style(at("C3"), 2).unwrap();
        put(edit, "A3", 3);
    });
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"/></row><row r="3"><c r="A3"><v>3</v></c><c r="C3" s="2"/></row><row r="4"/><row r="5"><c r="B5"><v>5</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn an_empty_sheetdata_and_a_part_with_none_are_filled() {
    for (xml, expected) in [
        (
            sheet("<sheetData/>"),
            sheet(r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#),
        ),
        (
            sheet("<sheetData></sheetData>"),
            sheet(r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#),
        ),
        (
            sheet("<pageMargins/>"),
            sheet(
                r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData><pageMargins/>"#,
            ),
        ),
    ] {
        assert_eq!(text(&xml, |edit| put(edit, "B2", 1)), expected);
    }
}

#[test]
fn a_height_and_cells_are_written_in_the_same_row_or_in_different_rows() {
    let xml = sheet_with_views(
        r#"<sheetData><row r="1" ht="5" customHeight="1"><c r="A1"/></row><row r="2"><c r="A2"/></row></sheetData>"#,
    );
    let got = text(&xml, |edit| {
        edit.set_row_height(1, Some(9.0)).unwrap();
        put(edit, "B1", 1);
        edit.set_row_height(2, None).unwrap();
        edit.set_row_height(3, Some(7.0)).unwrap();
        put(edit, "A3", 3);
        // A row the part lacks, whose height is removed: no height.
        edit.set_row_height(4, None).unwrap();
        put(edit, "A4", 4);
        // A row with a height and no cell.
        edit.set_row_height(5, Some(2.0)).unwrap();
    });
    let expected = sheet_with_views(
        r#"<sheetData><row r="1" ht="9" customHeight="1"><c r="A1"/><c r="B1"><v>1</v></c></row><row r="2"><c r="A2"/></row><row r="3" ht="7" customHeight="1"><c r="A3"><v>3</v></c></row><row r="4"><c r="A4"><v>4</v></c></row><row r="5" ht="2" customHeight="1"/></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_row_with_a_cell_written_loses_its_spans_and_the_other_rows_keep_them() {
    let xml = sheet_with_views(
        r#"<sheetData><row r="1" spans="1:2"><c r="A1"/></row><row r="2" spans="1:2"><c r="A2"/></row><row r="3" spans="1:2"/><row r="4" spans="1:2"/></sheetData>"#,
    );
    let got = text(&xml, |edit| {
        put(edit, "B2", 1);
        // An empty row, with a cell written, and one with a height only.
        put(edit, "A3", 3);
        edit.set_row_height(4, Some(1.0)).unwrap();
    });
    let expected = sheet_with_views(
        r#"<sheetData><row r="1" spans="1:2"><c r="A1"/></row><row r="2"><c r="A2"/><c r="B2"><v>1</v></c></row><row r="3"><c r="A3"><v>3</v></c></row><row r="4" spans="1:2" ht="1" customHeight="1"/></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn the_rows_and_cells_up_to_the_last_one_written_are_as_they_were() {
    let odd = r#"<row  r='1' spans="1:2"><c r="A1"   s='2'><v>1</v></c> <!-- x --></row>"#;
    let xml = sheet(&format!(
        r#"<sheetData>{odd}<row r="2"><c r="A2" s='5' t="s"><v>1</v></c><c r="B2"/></row><row r="3"><c r="A3"/></row></sheetData>"#
    ));
    let got = text(&xml, |edit| put(edit, "A3", 1));
    assert!(got.contains(odd), "{got}");
    assert!(got.contains(r#"<row r="2"><c r="A2" s='5' t="s"><v>1</v></c><c r="B2"/></row>"#));
}

#[test]
fn the_children_of_a_row_that_are_not_cells_are_written_in_their_own_place() {
    let xml = sheet(
        r#"<sheetData><row r="1"> <c r="A1"/><other/><c r="C1"/>  <extLst><ext/></extLst> </row></sheetData>"#,
    );
    let got = text(&xml, |edit| put(edit, "B1", 2));
    let expected = sheet(
        r#"<sheetData><row r="1"> <c r="A1"/><other/><c r="B1"><v>2</v></c><c r="C1"/>  <extLst><ext/></extLst> </row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_cell_to_write_after_the_last_c_is_written_before_the_extlst_of_the_row() {
    for ext in ["<extLst><ext uri=\"x\"/></extLst>", "<extLst/>"] {
        let xml = sheet(&format!(
            r#"<sheetData><row r="1"><c r="A1"/>{ext}</row></sheetData>"#
        ));
        let got = text(&xml, |edit| put(edit, "C1", 3));
        let expected = sheet(&format!(
            r#"<sheetData><row r="1"><c r="A1"/><c r="C1"><v>3</v></c>{ext}</row></sheetData>"#
        ));
        assert_eq!(got, expected);
    }
}

#[test]
fn the_cells_to_write_in_a_row_with_only_an_extlst_are_written_before_it() {
    for ext in ["<extLst><ext/></extLst>", "<extLst/>"] {
        let xml = sheet(&format!(r#"<sheetData><row r="1">{ext}</row></sheetData>"#));
        let got = text(&xml, |edit| {
            put(edit, "B1", 2);
            put(edit, "A1", 1);
        });
        let expected = sheet(&format!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c>{ext}</row></sheetData>"#
        ));
        assert_eq!(got, expected);
    }
}

#[test]
fn a_c_after_the_extlst_is_written_as_it_is_and_the_cells_to_write_are_not_written_twice() {
    let xml = sheet(r#"<sheetData><row r="1"><c r="A1"/><extLst/><c r="B1"/></row></sheetData>"#);
    let got = text(&xml, |edit| put(edit, "C1", 3));
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"/><c r="C1"><v>3</v></c><extLst/><c r="B1"/></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_row_with_no_r_is_the_one_after_the_row_before_and_a_cell_with_none_the_next_column() {
    let xml = sheet(r#"<sheetData><row><c/><c/></row><row><c r="C2"/></row></sheetData>"#);
    let got = text(&xml, |edit| {
        put(edit, "B1", 1);
        put(edit, "D1", 3);
        put(edit, "A2", 4);
    });
    let expected = sheet(
        r#"<sheetData><row><c/><c r="B1"><v>1</v></c><c r="D1"><v>3</v></c></row><row><c r="A2"><v>4</v></c><c r="C2"/></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_cell_whose_column_is_not_after_the_greatest_read_is_written_as_it_is() {
    let xml =
        sheet(r#"<sheetData><row r="1"><c r="C1"/><c r="B1" s="1"/><c r="C1"/></row></sheetData>"#);
    let got = text(&xml, |edit| {
        put(edit, "B1", 2);
        put(edit, "D1", 4);
    });
    // The cell B1 the table has comes before C1; the B1 that follows is as it was.
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="B1"><v>2</v></c><c r="C1"/><c r="B1" s="1"/><c r="C1"/><c r="D1"><v>4</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_cell_that_is_not_in_its_row_refuses_the_write() {
    let cases = [
        r#"<c r="A2"/>"#,
        r#"<c r="x"/>"#,
        r#"<c r="A0"/>"#,
        r#"<c r="$A$1"/>"#,
        r#"<c r="XFE1"/>"#,
        // No `r` after the last column.
        r#"<c r="XFD1"/><c/>"#,
    ];
    for cell in cases {
        let xml = sheet(&format!(
            r#"<sheetData><row r="1">{cell}</row></sheetData>"#
        ));
        let got = refusal(&xml, |edit| put(edit, "A1", 1));
        assert!(got.starts_with("xml_schema_invalid "), "{cell}: {got}");
        assert!(got.contains("invalid_value: r"), "{cell}: {got}");
    }
}

#[test]
fn a_cell_that_is_not_in_its_row_is_not_checked_after_the_last_cell_written() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="2"><c r="A9"/><c r="x"/></row></sheetData>"#,
    );
    let got = text(&xml, |edit| put(edit, "A1", 1));
    assert_eq!(
        got,
        sheet(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A9"/><c r="x"/></row></sheetData>"#
        )
    );
}

#[test]
fn a_cell_in_the_last_column_is_written_after_the_cells_of_a_row_and_in_a_row_with_none() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="2"/><row r="3"><c r="B3"/></row></sheetData>"#,
    );
    let got = text(&xml, |edit| {
        put(edit, "XFD1", 1);
        put(edit, "XFD2", 2);
        put(edit, "XFD3", 3);
        put(edit, "XFD4", 4);
    });
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"/><c r="XFD1"><v>1</v></c></row><row r="2"><c r="XFD2"><v>2</v></c></row><row r="3"><c r="B3"/><c r="XFD3"><v>3</v></c></row><row r="4"><c r="XFD4"><v>4</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_cell_in_the_last_column_is_the_only_cell_written_in_a_row_the_part_lacks() {
    let got = text(&sheet("<sheetData/>"), |edit| put(edit, "XFD1", 1));
    let expected = sheet(r#"<sheetData><row r="1"><c r="XFD1"><v>1</v></c></row></sheetData>"#);
    assert_eq!(got, expected);
}

#[test]
fn a_child_of_a_row_that_is_not_a_c_or_an_extlst_is_written_as_it_is_with_its_own_children() {
    let xml = sheet(
        r#"<sheetData><row r="1"><c r="A1"/><other><a/></other><extLst><ext uri="x"><a/></ext></extLst></row></sheetData>"#,
    );
    let got = text(&xml, |edit| put(edit, "A1", 1));
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><other><a/></other><extLst><ext uri="x"><a/></ext></extLst></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn a_cell_with_no_r_after_a_cell_out_of_order_counts_from_that_cell() {
    // The `c` with no `r` follows B1, so it is C1, not after the greatest
    // column read (C1 too), and is written as it is; D1 is written after it.
    let xml = sheet(r#"<sheetData><row r="1"><c r="C1"/><c r="B1"/><c/></row></sheetData>"#);
    let got = text(&xml, |edit| put(edit, "D1", 4));
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="C1"/><c r="B1"/><c/><c r="D1"><v>4</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}
