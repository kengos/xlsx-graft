//! `SheetEdit::append_rows` and `last_row`: the rows written at the end of
//! `sheetData` (in a part that has rows, an empty `sheetData`, a part with
//! none, and under a root with a prefix), the `dimension` they widen, the
//! one append a `SheetEdit` takes, the row `AppendOverlap` compares the
//! first appended row with, the calls refused for a row of the appended
//! rows, and the last row the `open` scan counts.

use super::{at, open, r, refusal, sheet, text};
use crate::sheet::{SheetEdit, SheetError};
use crate::{Row, RowCell, RowsWriter, SpooledRows};
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_spool::MemorySpools;

const SYSTEM: DateSystem = DateSystem::Compatibility1900;

/// A sheet whose last row is 3.
const BASE: &str =
    r#"<sheetData><row r="1"><c r="A1"/></row><row r="3"><c r="A3"/></row></sheetData>"#;

/// The rows `spec` gives (a row number and the columns of its cells, each
/// holding the integer 1), as `RowsWriter::finish` returns them.
pub(super) fn spooled(spec: &[(u32, &[u16])]) -> SpooledRows {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for (number, columns) in spec {
        let cells: Vec<RowCell<'_>> = (columns.iter())
            .map(|&column| RowCell::new(column, None, CellValue::Integer(1)))
            .collect();
        writer.push(&Row::new(*number, &cells)).unwrap();
    }
    writer.finish().unwrap()
}

/// Writes the number 1 in `cell`.
fn put(edit: &mut SheetEdit, cell: &str) {
    let value = CellValue::Integer(1);
    let _ = edit.set_cell(at(cell), &value, None, SYSTEM).unwrap();
}

#[test]
fn rows_are_written_at_the_end_of_sheetdata_after_the_rows_of_the_part() {
    let got = text(&sheet(BASE), |edit| {
        edit.append_rows(spooled(&[(5, &[1, 2]), (7, &[3])]))
            .unwrap();
    });
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="3"><c r="A3"/></row><row r="5"><c r="A5"><v>1</v></c><c r="B5"><v>1</v></c></row><row r="7"><c r="C7"><v>1</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn rows_are_written_after_the_rows_a_height_and_a_cell_add_in_the_same_stream() {
    let got = text(&sheet(BASE), |edit| {
        put(edit, "B1");
        put(edit, "A4");
        edit.set_row_height(5, Some(9.0)).unwrap();
        edit.append_rows(spooled(&[(7, &[1])])).unwrap();
    });
    // `set_row_height` adds a `sheetViews` because the part has none.
    let expected = sheet(
        r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"/><c r="B1"><v>1</v></c></row><row r="3"><c r="A3"/></row><row r="4"><c r="A4"><v>1</v></c></row><row r="5" ht="9" customHeight="1"/><row r="7"><c r="A7"><v>1</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}

#[test]
fn an_empty_sheetdata_and_a_part_with_none_get_the_rows() {
    let rows = r#"<row r="2"><c r="B2"><v>1</v></c></row>"#;
    for (xml, expected) in [
        (
            sheet("<sheetData/>"),
            sheet(&format!("<sheetData>{rows}</sheetData>")),
        ),
        (
            sheet("<sheetData></sheetData>"),
            sheet(&format!("<sheetData>{rows}</sheetData>")),
        ),
        (
            sheet("<pageMargins/>"),
            sheet(&format!("<sheetData>{rows}</sheetData><pageMargins/>")),
        ),
    ] {
        let got = text(&xml, |edit| {
            edit.append_rows(spooled(&[(2, &[2])])).unwrap()
        });
        assert_eq!(got, expected);
    }
}

#[test]
fn a_root_with_a_prefix_gets_the_appended_rows_with_the_prefix_on_every_element() {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let appended = r#"<x:row r="3"><x:c r="A3"><x:v>1</x:v></x:c></x:row>"#;
    for (body, expected) in [
        (
            r#"<x:sheetData><x:row r="1"><x:c r="A1"/></x:row></x:sheetData>"#,
            format!(r#"<x:sheetData><x:row r="1"><x:c r="A1"/></x:row>{appended}</x:sheetData>"#),
        ),
        (
            "<x:sheetData/>",
            format!("<x:sheetData>{appended}</x:sheetData>"),
        ),
        (
            "<x:pageMargins/>",
            format!("<x:sheetData>{appended}</x:sheetData><x:pageMargins/>"),
        ),
    ] {
        let xml = format!(r#"<x:worksheet xmlns:x="{ns}">{body}</x:worksheet>"#);
        let got = text(&xml, |edit| {
            edit.append_rows(spooled(&[(3, &[1])])).unwrap();
        });
        assert_eq!(
            got,
            format!(r#"<x:worksheet xmlns:x="{ns}">{expected}</x:worksheet>"#)
        );
    }
}

#[test]
fn the_prefix_is_written_on_the_inline_string_elements_and_on_each_cell_of_a_row() {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let xml = format!(r#"<x:worksheet xmlns:x="{ns}"><x:sheetData/></x:worksheet>"#);
    let got = text(&xml, |edit| {
        let mut spools = MemorySpools;
        let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
        let cells = [
            RowCell::new(1, Some(2), CellValue::String("a<b&c")),
            RowCell::new(2, None, CellValue::Bool(true)),
        ];
        writer.push(&Row::new(4, &cells)).unwrap();
        edit.append_rows(writer.finish().unwrap()).unwrap();
    });
    let expected = format!(
        r#"<x:worksheet xmlns:x="{ns}"><x:sheetData><x:row r="4"><x:c r="A4" s="2" t="inlineStr"><x:is><x:t>a&lt;b&amp;c</x:t></x:is></x:c><x:c r="B4" t="b"><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>"#
    );
    assert_eq!(got, expected);
}

#[test]
fn the_dimension_is_widened_to_hold_the_appended_cells_and_a_part_with_none_gets_none() {
    let cases = [
        (r#"<dimension ref="A1:B2"/>"#, r#"<dimension ref="A1:D6"/>"#),
        (r#"<dimension ref="A1:E9"/>"#, r#"<dimension ref="A1:E9"/>"#),
        (r#"<dimension ref="zz"/>"#, r#"<dimension ref="zz"/>"#),
    ];
    for (current, expected) in cases {
        let xml = sheet(&format!("{current}<sheetData/>"));
        let got = text(&xml, |edit| {
            edit.append_rows(spooled(&[(5, &[2]), (6, &[4])])).unwrap();
        });
        assert!(
            got.starts_with(&sheet(expected).replace("</worksheet>", "")),
            "{got}"
        );
    }
    let got = text(&sheet("<sheetData/>"), |edit| {
        edit.append_rows(spooled(&[(2, &[1])])).unwrap();
    });
    assert!(!got.contains("dimension"));
}

#[test]
fn the_dimension_is_widened_to_the_cells_written_and_the_appended_cells_together() {
    let xml = sheet(r#"<dimension ref="B2:C3"/><sheetData/>"#);
    let got = text(&xml, |edit| {
        put(edit, "A2");
        edit.append_rows(spooled(&[(5, &[6])])).unwrap();
    });
    assert!(got.contains(r#"<dimension ref="A2:F5"/>"#), "{got}");
}

#[test]
fn rows_with_no_cell_write_nothing_and_leave_a_dimension_after_sheetdata_as_it_is() {
    let xml = sheet(r#"<sheetData/><dimension ref="A1"/>"#);
    let got = text(&xml, |edit| edit.append_rows(spooled(&[(5, &[])])).unwrap());
    assert_eq!(got, xml);
    // With a cell, the edit widens `dimension`, which is after `sheetData`, so
    // the part is refused.
    let got = refusal(&xml, |edit| {
        edit.append_rows(spooled(&[(5, &[1])])).unwrap()
    });
    assert!(got.starts_with("xml_schema_invalid"), "{got}");
}

#[test]
fn only_one_append_is_taken_even_when_the_first_had_no_cell() {
    let mut edit = open(&sheet(BASE));
    assert_eq!(edit.append_rows(spooled(&[(5, &[])])), Ok(()));
    let error = edit.append_rows(spooled(&[(6, &[1])])).unwrap_err();
    assert_eq!(error, SheetError::RowsAppended);
    assert_eq!(error.to_string(), "the rows are already appended");
    // The first rows are the ones written.
    let got = text(&sheet(BASE), |edit| {
        edit.append_rows(spooled(&[(5, &[1])])).unwrap();
        assert_eq!(
            edit.append_rows(spooled(&[(9, &[1])])),
            Err(SheetError::RowsAppended)
        );
    });
    assert!(got.contains(r#"<row r="5">"#) && !got.contains(r#"<row r="9">"#));
}

#[test]
fn the_rows_must_start_after_the_last_row_of_the_part() {
    let mut edit = open(&sheet(BASE));
    assert_eq!(edit.last_row(), 3);
    for first in [1, 2, 3] {
        let error = edit.append_rows(spooled(&[(first, &[1])])).unwrap_err();
        assert_eq!(error, SheetError::AppendOverlap { first, last: 3 });
    }
    assert_eq!(
        SheetError::AppendOverlap { first: 3, last: 3 }.to_string(),
        "the appended rows start at row 3, which is not after row 3"
    );
    // A refused append changes nothing: the next one is taken.
    assert_eq!(edit.append_rows(spooled(&[(4, &[1])])), Ok(()));
    assert_eq!(edit.last_row(), 4);
}

#[test]
fn rows_with_no_cell_are_not_compared_with_last_row() {
    let mut edit = open(&sheet(BASE));
    assert_eq!(edit.append_rows(spooled(&[(2, &[])])), Ok(()));
    assert_eq!(edit.last_row(), 3);
}

#[test]
fn last_row_counts_the_row_each_call_touches() {
    type Call = fn(&mut SheetEdit);
    let calls: [(&str, u32, Call); 5] = [
        ("set_cell", 6, |edit| put(edit, "C6")),
        ("set_cell_style", 6, |edit| {
            edit.set_cell_style(at("C6"), 2).unwrap();
        }),
        ("set_row_height", 6, |edit| {
            edit.set_row_height(6, Some(9.0)).unwrap();
        }),
        // A height removed is a call that touched the row too.
        ("set_row_height None", 6, |edit| {
            edit.set_row_height(6, None).unwrap();
        }),
        ("clear_merged_values", 6, |edit| {
            edit.merge(r("A5:B6")).unwrap();
            edit.clear_merged_values(r("A5:B6")).unwrap();
        }),
    ];
    for (name, row, call) in calls {
        let mut edit = open(&sheet(BASE));
        call(&mut edit);
        assert_eq!(edit.last_row(), row, "{name}");
        let error = edit.append_rows(spooled(&[(row, &[1])])).unwrap_err();
        assert_eq!(
            error,
            SheetError::AppendOverlap {
                first: row,
                last: row
            },
            "{name}"
        );
        assert_eq!(
            edit.append_rows(spooled(&[(row + 1, &[1])])),
            Ok(()),
            "{name}"
        );
    }
}

#[test]
fn a_lower_row_touched_leaves_the_last_row_as_it_was() {
    let mut edit = open(&sheet(BASE));
    put(&mut edit, "A2");
    edit.set_row_height(1, Some(9.0)).unwrap();
    assert_eq!(edit.last_row(), 3);
}

#[test]
fn the_last_row_counts_the_appended_rows_last_row() {
    let mut edit = open(&sheet("<sheetData/>"));
    assert_eq!(edit.last_row(), 0);
    edit.append_rows(spooled(&[(2, &[1]), (8, &[1])])).unwrap();
    assert_eq!(edit.last_row(), 8);
}

#[test]
fn the_last_row_of_the_part_is_the_greatest_r_of_its_rows() {
    let cases = [
        (sheet("<pageMargins/>"), 0),
        (sheet("<sheetData/>"), 0),
        (sheet("<sheetData></sheetData>"), 0),
        // Out of order.
        (
            sheet(r#"<sheetData><row r="5"/><row r="3"/></sheetData>"#),
            5,
        ),
        // A row with no `r` follows the row before it, and an `r` with spaces
        // is read.
        (
            sheet(r#"<sheetData><row r=" 4 "/><row/><row/></sheetData>"#),
            6,
        ),
        (sheet("<sheetData><row/></sheetData>"), 1),
        // An `r` that is not a row of the sheet is not counted (`apply`
        // refuses the part); an `r` that is not a number is read as the row
        // after the row before it.
        (
            sheet(r#"<sheetData><row r="2"/><row r="0"/></sheetData>"#),
            2,
        ),
        (
            sheet(r#"<sheetData><row r="2"/><row r="1048577"/></sheetData>"#),
            2,
        ),
        (
            sheet(r#"<sheetData><row r="2"/><row r="x"/></sheetData>"#),
            3,
        ),
        (
            sheet(r#"<sheetData><row r="1048576"/></sheetData>"#),
            1_048_576,
        ),
        // A row of another namespace, a `row` that is not a child of
        // `sheetData` and the cells of a row are not rows.
        (
            sheet(
                r#"<sheetData><row xmlns="urn:x" r="9"/><row r="2"><c r="A2"/></row></sheetData>"#,
            ),
            2,
        ),
        (
            sheet(r#"<sheetData><extLst><row r="9"/></extLst></sheetData>"#),
            0,
        ),
        (
            sheet(r#"<other><row r="9"/></other><sheetData><row r="2"/></sheetData>"#),
            2,
        ),
    ];
    for (xml, last) in cases {
        assert_eq!(open(&xml).last_row(), last, "{xml}");
    }
    let prefixed = r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetData><x:row r="7"/></x:sheetData></x:worksheet>"#;
    assert_eq!(open(prefixed).last_row(), 7);
}

#[test]
fn a_row_of_the_appended_rows_is_refused_to_every_call_that_touches_a_row() {
    let mut edit = open(&sheet(BASE));
    edit.merge(r("A6:B7")).unwrap();
    edit.append_rows(spooled(&[(5, &[1]), (9, &[1])])).unwrap();
    let first = 5;
    let refused = |row| SheetError::RowInAppended { row, first };
    let value = CellValue::Integer(1);
    assert_eq!(
        edit.set_cell(at("B5"), &value, None, SYSTEM),
        Err(refused(5))
    );
    assert_eq!(
        edit.set_cell(at("B12"), &value, None, SYSTEM),
        Err(refused(12))
    );
    assert_eq!(edit.set_cell_style(at("B6"), 2), Err(refused(6)));
    assert_eq!(edit.set_row_height(8, Some(9.0)), Err(refused(8)));
    assert_eq!(edit.set_row_height(8, None), Err(refused(8)));
    assert_eq!(edit.clear_merged_values(r("A6:B7")), Err(refused(7)));
    assert_eq!(
        refused(7).to_string(),
        "the row 7 is in the appended rows, which start at row 5"
    );
}

#[test]
fn the_rows_before_the_first_appended_row_and_a_row_out_of_range_are_not_refused_with_row_in_appended()
 {
    let mut edit = open(&sheet(BASE));
    edit.append_rows(spooled(&[(5, &[1])])).unwrap();
    let value = CellValue::Integer(1);
    assert!(edit.set_cell(at("B4"), &value, None, SYSTEM).is_ok());
    assert_eq!(edit.set_cell_style(at("B4"), 2), Ok(()));
    assert_eq!(edit.set_row_height(4, Some(9.0)), Ok(()));
    // A row that is not a row of the sheet is `RowRange`, not a row of the
    // appended rows.
    assert_eq!(
        edit.set_row_height(2_000_000, Some(9.0)),
        Err(SheetError::RowRange { row: 2_000_000 })
    );
}

#[test]
fn a_call_refused_for_the_appended_rows_changes_nothing() {
    let got = text(&sheet(BASE), |edit| {
        edit.append_rows(spooled(&[(5, &[1])])).unwrap();
        let value = CellValue::Integer(7);
        assert!(edit.set_cell(at("A5"), &value, None, SYSTEM).is_err());
        assert!(edit.set_cell_style(at("A6"), 4).is_err());
        assert!(edit.set_row_height(5, Some(9.0)).is_err());
    });
    let expected = sheet(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="3"><c r="A3"/></row><row r="5"><c r="A5"><v>1</v></c></row></sheetData>"#,
    );
    assert_eq!(got, expected);
}
