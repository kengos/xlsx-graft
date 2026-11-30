//! `StructureEdit::strict` for a Transitional and a Strict workbook, and a
//! `NewWorksheet` given to `add_sheet` on each: the part written has the
//! namespaces of the workbook and the rows, and the workbook part lists it.
//! It also covers an `io::Error` of the output at each byte while `NewSheet`
//! writes the empty worksheet.

use super::super::new_sheet::NewSheet;
use super::rewrite::{STRICT_NS, STRICT_R};
use super::{NS, R, StructureEdit, applied, package, package_raw};
use crate::sheet::{FrozenPanes, NewWorksheet};
use crate::tests::Sink;
use crate::{PartWriter, Row, RowCell, RowsWriter, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_cell::{CellValue, DateSystem};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::Package;
use xlsx_graft_spool::MemorySpools;

/// A Strict workbook of one sheet `Alpha`.
fn strict_package() -> Package<Cursor<Vec<u8>>> {
    let text = format!(
        r#"<workbook xmlns="{STRICT_NS}" xmlns:r="{STRICT_R}"><sheets><sheet name="Alpha" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let rels = format!(
        r#"<Relationship Id="rId1" Type="{STRICT_R}/worksheet" Target="worksheets/sheet1.xml"/>"#
    );
    package_raw(&text, &rels, 1, &[], "")
}

fn transitional_package() -> Package<Cursor<Vec<u8>>> {
    package("", &[("Alpha", "")], "", &[])
}

/// A worksheet whose one row 3 holds the integer 7 in column B, with frozen
/// panes.
fn worksheet(strict: bool) -> NewWorksheet {
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    let cells = [RowCell::new(2, None, CellValue::Integer(7))];
    writer.push(&Row::new(3, &cells)).unwrap();
    let mut sheet = NewWorksheet::new(strict);
    sheet.rows = Some(writer.finish().unwrap());
    sheet.panes = Some(FrozenPanes::new(1, 0).unwrap());
    sheet
}

#[test]
fn the_edit_says_whether_the_workbook_opened_is_strict() {
    for (mut package, strict) in [(transitional_package(), false), (strict_package(), true)] {
        let mut diagnostics = Diagnostics::new();
        let edit = StructureEdit::open(&mut package, &WriteLimits::default(), &mut diagnostics);
        assert_eq!(edit.unwrap().unwrap().strict(), strict);
    }
}

#[test]
fn a_new_worksheet_added_to_each_flavor_is_written_in_its_namespaces() {
    for (package, main, rels) in [
        (transitional_package(), NS, R),
        (strict_package(), STRICT_NS, STRICT_R),
    ] {
        let output = applied(package, |edit| {
            let content = worksheet(edit.strict());
            edit.add_sheet("New", None, Some(Box::new(content)))
                .unwrap();
        });
        let part = output.part("/xl/worksheets/sheet2.xml").unwrap();
        let expected = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                "<worksheet xmlns=\"{}\" xmlns:r=\"{}\"><dimension ref=\"B3\"/>",
                "<sheetViews><sheetView workbookViewId=\"0\">",
            ),
            main, rels
        );
        assert!(part.starts_with(&expected), "{part}");
        assert!(part.contains(
            r#"<sheetData><row r="3"><c r="B3"><v>7</v></c></row></sheetData></worksheet>"#
        ));
        assert!(
            output
                .part("/xl/workbook.xml")
                .unwrap()
                .contains(r#"name="New""#)
        );
    }
}

#[test]
fn a_failure_of_the_output_while_writing_an_empty_sheet_is_an_io_error_at_any_byte() {
    let mut whole = Vec::new();
    NewSheet { strict: false }.write(&mut whole).unwrap();
    for fail_after in 0..whole.len() {
        let mut sink = Sink::failing_after(fail_after);
        let result = NewSheet { strict: false }.write(&mut sink);
        assert!(matches!(result, Err(WriteError::Io(_))), "{fail_after}");
    }
}
