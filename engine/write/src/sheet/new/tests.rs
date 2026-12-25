//! Tests for `NewWorksheet`, through `PartWriter::write`: the order of the
//! root's children, the `dimension`, the namespaces, the rows' bytes, and
//! the failures of the output and of the spool the rows are held in.

use super::NewWorksheet;
use crate::sheet::tests::{range, written};
use crate::sheet::{
    ColumnWidth, Columns, DataValidation, DataValidations, DataValidationsWriter, FrozenPanes,
    MergedCells, SheetFormat, SheetProtection, Sqref, ValidationKind, ValidationRule,
};
use crate::tests::{Sink, Unreadables};
use crate::{PartWriter, Row, RowCell, RowsWriter, SpooledRows, WriteError};
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_spool::{MemorySpools, SpoolFactory};

/// The `sheetViews` of a worksheet whose `panes` is `None`.
const VIEWS: &str = r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#;

const TRANSITIONAL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#;

const STRICT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main" xmlns:r="http://purl.oclc.org/ooxml/officeDocument/relationships">"#;

/// The rows of `cells` (row number, column, value), one cell to a row, in
/// the order given, held in `spools` once they pass `spill_at` bytes; a row
/// whose column is 0 has no cell.
fn rows_in(
    spools: &mut dyn SpoolFactory,
    spill_at: u64,
    cells: &[(u32, u16, CellValue<'_>)],
) -> SpooledRows {
    let mut writer = RowsWriter::new(spools, spill_at, DateSystem::Base1900);
    for (number, column, value) in cells {
        let one = [RowCell::new(*column, None, *value)];
        let row = if *column == 0 {
            Row::new(*number, &[])
        } else {
            Row::new(*number, &one)
        };
        writer.push(&row).unwrap();
    }
    writer.finish().unwrap()
}

fn rows(cells: &[(u32, u16, CellValue<'_>)]) -> SpooledRows {
    rows_in(&mut MemorySpools, u64::MAX, cells)
}

/// What `write` writes for `sheet`.
fn text(sheet: &mut NewWorksheet) -> String {
    let mut out = Vec::new();
    sheet.write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The data validations of one custom rule for each of `formulas`: of `A1`,
/// or of `B1` when the formula names a sheet.
fn validations(formulas: &[&str]) -> DataValidations {
    let mut spools = MemorySpools;
    let mut writer = DataValidationsWriter::new(&mut spools, u64::MAX);
    for formula in formulas {
        let rule = ValidationRule {
            sqref: Sqref::from(range(if formula.contains('!') { "B1" } else { "A1" })),
            kind: ValidationKind::Custom((*formula).to_owned()),
            allow_blank: false,
            prompt: None,
            alert: None,
        };
        let validation = DataValidation::new(&rule, "Orders", DateSystem::Base1900).unwrap();
        writer.push(&validation).unwrap();
    }
    writer.finish()
}

/// What the rule of the formula `1` is written as.
const DATA_VALIDATIONS: &str = r#"<dataValidations count="1"><dataValidation type="custom" sqref="A1"><formula1>1</formula1></dataValidation></dataValidations>"#;

/// What the rule of the formula `S!A1` is written as.
const EXT_LST: &str = r#"<extLst><ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:dataValidations count="1"><x14:dataValidation type="custom"><x14:formula1><xm:f>S!A1</xm:f></x14:formula1><xm:sqref>B1</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>"#;

/// A worksheet with every field set, over `rows`.
fn full(strict: bool, rows: SpooledRows) -> NewWorksheet {
    let mut sheet = NewWorksheet::new(strict);
    sheet.rows = Some(rows);
    sheet.format = Some(SheetFormat::new(15.0).unwrap());
    sheet.columns = Some(Columns::new(vec![ColumnWidth::new(1, 2, 12.5).unwrap()]).unwrap());
    sheet.panes = Some(FrozenPanes::new(1, 0).unwrap());
    sheet.merges = Some(MergedCells::new(vec![range("D1:E2")]).unwrap());
    sheet.protection = Some(SheetProtection::default());
    sheet.validations = Some(validations(&["S!A1", "1"]));
    sheet
}

#[test]
fn a_worksheet_with_nothing_set_is_a_dimension_of_a1_and_an_empty_sheet_data() {
    let mut sheet = NewWorksheet::new(false);
    assert_eq!(
        text(&mut sheet),
        format!(r#"{TRANSITIONAL}<dimension ref="A1"/>{VIEWS}<sheetData/></worksheet>"#)
    );
}

#[test]
fn every_field_is_written_in_the_order_of_the_schema() {
    let cells = [(3, 2, CellValue::Integer(7))];
    let mut sheet = full(false, rows(&cells));
    let mut rows = rows(&cells);
    let mut body = Vec::new();
    rows.write_sheet_data(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();
    let expected = [
        TRANSITIONAL.to_owned(),
        r#"<dimension ref="B3"/>"#.to_owned(),
        written(|out| sheet.panes.as_ref().unwrap().write_sheet_views(out, "")),
        written(|out| sheet.format.as_ref().unwrap().write(out, "")),
        written(|out| sheet.columns.as_ref().unwrap().write(out, "")),
        format!("<sheetData>{body}</sheetData>"),
        written(|out| sheet.protection.as_ref().unwrap().write(out, "")),
        written(|out| sheet.merges.as_ref().unwrap().write(out, "")),
        DATA_VALIDATIONS.to_owned(),
        EXT_LST.to_owned(),
        "</worksheet>".to_owned(),
    ]
    .concat();
    assert!(expected.contains("<sheetViews>") && expected.contains("<mergeCells"));
    assert_eq!(text(&mut sheet), expected);
}

#[test]
fn a_sheet_views_with_one_sheet_view_and_no_pane_is_written_between_the_dimension_and_the_sheet_format_pr_when_panes_is_none()
 {
    let mut sheet = NewWorksheet::new(false);
    assert!(sheet.panes.is_none());
    sheet.format = Some(SheetFormat::new(15.0).unwrap());
    let format = written(|out| sheet.format.as_ref().unwrap().write(out, ""));
    assert_eq!(
        text(&mut sheet),
        format!(r#"{TRANSITIONAL}<dimension ref="A1"/>{VIEWS}{format}<sheetData/></worksheet>"#)
    );
    // Panes that freeze nothing write the same `sheetViews`.
    sheet.panes = Some(FrozenPanes::new(0, 0).unwrap());
    assert!(text(&mut sheet).contains(&format!(r#"/>{VIEWS}{format}"#)));
    // Panes that freeze rows write a `sheetView` with a `pane`, not `VIEWS`.
    sheet.panes = Some(FrozenPanes::new(1, 0).unwrap());
    let xml = text(&mut sheet);
    assert!(xml.contains("<pane ") && !xml.contains(VIEWS), "{xml}");
}

#[test]
fn only_the_fields_set_are_written() {
    let mut sheet = NewWorksheet::new(false);
    sheet.merges = Some(MergedCells::new(vec![range("A1:B2")]).unwrap());
    let merges = written(|out| sheet.merges.as_ref().unwrap().write(out, ""));
    assert_eq!(
        text(&mut sheet),
        format!(r#"{TRANSITIONAL}<dimension ref="A1"/>{VIEWS}<sheetData/>{merges}</worksheet>"#)
    );
    let mut sheet = NewWorksheet::new(false);
    sheet.panes = Some(FrozenPanes::new(0, 2).unwrap());
    let xml = text(&mut sheet);
    assert!(xml.contains("<sheetViews>") && !xml.contains("tabSelected"));
    assert!(!xml.contains("<cols") && !xml.contains("<sheetFormatPr"));
}

#[test]
fn data_validations_are_written_only_where_their_form_goes() {
    let head = format!(r#"{TRANSITIONAL}<dimension ref="A1"/>{VIEWS}<sheetData/>"#);
    for (formulas, written) in [
        (&["1"][..], DATA_VALIDATIONS),
        (&["S!A1"][..], EXT_LST),
        (&[][..], ""),
    ] {
        let mut sheet = NewWorksheet::new(false);
        sheet.validations = Some(validations(formulas));
        assert_eq!(text(&mut sheet), format!("{head}{written}</worksheet>"));
    }
}

#[test]
fn a_strict_worksheet_writes_the_data_validations_of_both_forms() {
    let mut sheet = NewWorksheet::new(true);
    sheet.validations = Some(validations(&["1", "S!A1"]));
    assert_eq!(
        text(&mut sheet),
        format!(
            r#"{STRICT}<dimension ref="A1"/>{VIEWS}<sheetData/>{DATA_VALIDATIONS}{EXT_LST}</worksheet>"#
        )
    );
}

#[test]
fn the_dimension_is_the_extent_of_the_cells_of_the_rows() {
    let wide = [
        (1, 1, CellValue::Integer(1)),
        (4, 3, CellValue::Integer(2)),
        (10, 2, CellValue::Integer(3)),
    ];
    for (cells, expected) in [
        (
            vec![(1, 0, CellValue::Empty), (2, 0, CellValue::Empty)],
            "A1",
        ),
        (vec![(3, 2, CellValue::Integer(1))], "B3"),
        (wide.to_vec(), "A1:C10"),
    ] {
        let mut sheet = NewWorksheet::new(false);
        sheet.rows = Some(rows(&cells));
        let xml = text(&mut sheet);
        assert!(
            xml.contains(&format!(r#"<dimension ref="{expected}"/>"#)),
            "{expected}: {xml}"
        );
    }
}

#[test]
fn rows_without_cells_leave_a_sheet_data_with_no_rows() {
    let mut sheet = NewWorksheet::new(false);
    sheet.rows = Some(rows(&[(1, 0, CellValue::Empty)]));
    assert_eq!(
        text(&mut sheet),
        format!(r#"{TRANSITIONAL}<dimension ref="A1"/>{VIEWS}<sheetData></sheetData></worksheet>"#)
    );
}

#[test]
fn a_strict_worksheet_is_written_in_the_strict_namespaces() {
    let mut sheet = NewWorksheet::new(true);
    assert!(sheet.strict);
    assert_eq!(
        text(&mut sheet),
        format!(r#"{STRICT}<dimension ref="A1"/>{VIEWS}<sheetData/></worksheet>"#)
    );
    assert!(!NewWorksheet::new(false).strict);
}

#[test]
fn the_bytes_of_the_rows_are_written_as_they_are() {
    let cells = [
        (1, 1, CellValue::String("a<b & \u{e9}")),
        (2, 1, CellValue::Number(2.5)),
        (3, 2, CellValue::Bool(true)),
    ];
    let mut expected = Vec::new();
    rows(&cells).write_sheet_data(&mut expected).unwrap();
    let expected = String::from_utf8(expected).unwrap();
    assert!(expected.contains("a&lt;b &amp;"));
    // The same rows, held in a spool.
    let mut spools = MemorySpools;
    let mut sheet = NewWorksheet::new(false);
    sheet.rows = Some(rows_in(&mut spools, 0, &cells));
    assert!(text(&mut sheet).contains(&format!("<sheetData>{expected}</sheetData>")));
}

#[test]
fn a_failure_of_the_output_at_any_byte_is_returned() {
    let cells = [(3, 2, CellValue::Integer(7))];
    let whole = text(&mut full(false, rows(&cells))).len();
    for fail_after in 0..whole {
        let mut sink = Sink::failing_after(fail_after);
        let result = full(false, rows(&cells)).write(&mut sink);
        assert!(matches!(result, Err(WriteError::Io(_))), "{fail_after}");
    }
    let mut sink = Sink::failing_after(whole);
    full(false, rows(&cells)).write(&mut sink).unwrap();
    assert_eq!(sink.bytes.len(), whole);
}

#[test]
fn rows_held_in_a_spool_that_cannot_be_read_are_a_spool_error() {
    // Letters that do not deflate well, so the rows pass the 65,536 bytes
    // the buffer keeps in memory once spilled and bytes reach the spool.
    let mut state = 1_u64;
    let texts: Vec<String> = (0..1_000)
        .map(|_| {
            (0..200)
                .map(|_| {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1);
                    char::from(b'a' + ((state >> 59) % 26) as u8)
                })
                .collect()
        })
        .collect();
    let cells: Vec<_> = (1..)
        .zip(&texts)
        .map(|(row, text)| (row, 1, CellValue::String(text)))
        .collect();
    let mut sheet = NewWorksheet::new(false);
    sheet.rows = Some(rows_in(&mut Unreadables, 0, &cells));
    let result = sheet.write(&mut Vec::new());
    assert!(matches!(result, Err(WriteError::Spool(_))), "{result:?}");
}
