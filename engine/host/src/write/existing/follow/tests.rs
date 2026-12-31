//! `replace_table` when the part of the table cannot be read again: the session
//! ends with what is wrong with the part, and no refusal of the rows.

use super::super::rows::RowsWritten;
use super::replace_table;
use crate::support::{package, rel_of, rels};
use crate::write::report::RowsOp;
use crate::write::stop::Stop;
use crate::write::styles_part::Open;
use crate::write::tables::ChangedTables;
use std::io::Cursor;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::SheetEdit;

const TABLE: &str = r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" ref="A1:B3"><tableColumns><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#;

/// A package of one worksheet whose table part is `table`.
fn opened(table: &str) -> Package<Cursor<Vec<u8>>> {
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table";
    let related = rels(&rel_of("rId1", kind, "../tables/table1.xml"));
    let bytes = package(&[
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/worksheets/_rels/sheet1.xml.rels", &related),
        ("xl/tables/table1.xml", table),
    ]);
    let limits = Limits::default();
    let opened = Package::open(Cursor::new(bytes), &limits, &mut Diagnostics::new());
    opened.unwrap().unwrap()
}

/// How `replace_table` ends, and each diagnostic as its code and its part, for
/// the rows whose header is `header` when the table part, [`TABLE`] when the
/// sheet was opened, is `later` by then.
fn ended(header: [&str; 2], later: &str) -> (Result<bool, Stop>, Vec<String>) {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let part = PartName::parse("/xl/worksheets/sheet1.xml").unwrap();
    let edit = SheetEdit::open(&mut opened(TABLE), &part, &limits, &mut diagnostics);
    let mut edit = edit.unwrap().unwrap();
    let rows = RowsWritten {
        op: RowsOp::ReplaceRows,
        rows: Some((1, 1)),
        line: 4,
        cells: None,
        header: header.map(|text| Some(text.to_owned())).to_vec(),
    };
    let mut open = Open {
        package: &mut opened(later),
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 9,
        op: "save",
    };
    let changed = ChangedTables::default();
    let ended = replace_table(&mut edit, Some(&rows), &changed, &mut open);
    let found = (diagnostics.records().iter())
        .map(|record| {
            let part = record.location.part.as_ref().unwrap();
            format!("{} {part}", record.diagnostic.code())
        })
        .collect();
    (ended.map(|table| table.is_some()), found)
}

#[test]
fn a_table_part_that_cannot_be_read_again_ends_the_session_with_its_diagnostic() {
    let (ended, found) = ended(["b", "a"], &TABLE[..TABLE.len() - 3]);
    assert!(matches!(ended, Err(Stop::Closed)), "{ended:?}");
    assert_eq!(found, ["xml_malformed /xl/tables/table1.xml"]);
}

#[test]
fn a_header_that_is_not_the_names_of_a_part_that_is_read_again_is_the_refusal_alone() {
    let (taken, found) = ended(["b", "a"], TABLE);
    assert!(matches!(taken, Ok(true)), "{taken:?}");
    assert_eq!(found, [""; 0]);
    let (refused, found) = ended(["b", "x"], TABLE);
    let Err(Stop::Refused(refused)) = refused else {
        panic!("not refused: {refused:?}");
    };
    assert_eq!((refused.line, refused.hint.as_str()), (4, "A1:B3"));
    assert_eq!(found, [""; 0]);
}
