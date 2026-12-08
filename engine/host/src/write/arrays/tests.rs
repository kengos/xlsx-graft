//! The metadata of the dynamic arrays of a session: read from the workbook
//! by the first formula that needs it and kept for the others, and the
//! workbooks that cannot give it.

use super::{DynamicArrays, stopped};
use crate::support::{main_rels, package, rel_of, rels};
use crate::write::stop::Stop;
use crate::write::styles_part::Open;
use std::io::Cursor;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_write::{WriteError, WriteLimits};

const SHEET: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
const METADATA: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata";
const BOOK: &str = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;

/// A workbook of one sheet whose workbook part has the relationships `extra`
/// besides the one to the sheet.
fn workbook(book: &str, extra: &str) -> Package<Cursor<Vec<u8>>> {
    let rels = rels(&format!(
        "{}{extra}",
        rel_of("rId1", SHEET, "worksheets/sheet1.xml")
    ));
    let bytes = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", &rels),
        ("xl/worksheets/sheet1.xml", "<worksheet/>"),
    ]);
    let opened = Package::open(
        Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

/// What `arrays.number` gives for `package`, as the `Stop` or the number.
fn number(arrays: &mut DynamicArrays, package: &mut Package<Cursor<Vec<u8>>>) -> Result<u32, Stop> {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut open = Open {
        package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 4,
        op: "rows",
    };
    arrays.number(&mut open).map(|number| number.get())
}

#[test]
fn the_first_number_reads_the_workbook_and_the_next_is_the_same_and_finish_gives_the_metadata() {
    let mut arrays = DynamicArrays::default();
    let mut package = workbook(BOOK, "");
    assert_eq!(number(&mut arrays, &mut package).ok(), Some(1));
    assert_eq!(number(&mut arrays, &mut package).ok(), Some(1));
    assert_eq!(arrays.finish().map(|array| array.number().get()), Some(1));
}

#[test]
fn a_session_that_asked_for_no_number_has_no_metadata_to_finish() {
    assert!(DynamicArrays::default().finish().is_none());
}

#[test]
fn a_workbook_that_cannot_be_read_ends_the_session() {
    let mut package = workbook("<workbook", "");
    let ended = number(&mut DynamicArrays::default(), &mut package);
    assert!(matches!(ended, Err(Stop::Closed)));
}

#[test]
fn a_metadata_part_outside_the_package_is_refused_with_its_target() {
    let outside = format!(
        r#"<Relationship Id="rId9" Type="{METADATA}" Target="https://example.test/metadata.xml" TargetMode="External"/>"#
    );
    let mut package = workbook(BOOK, &outside);
    let Err(Stop::Refused(refused)) = number(&mut DynamicArrays::default(), &mut package) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::MetadataUnreadable);
    assert_eq!((refused.line, refused.op.as_str()), (4, "rows"));
    assert_eq!(refused.hint, "https://example.test/metadata.xml");
}

#[test]
fn a_failure_of_the_engine_other_than_an_unreadable_part_is_its_failure() {
    let error = WriteError::Io(std::io::Error::other("it failed"));
    assert!(matches!(stopped(error, 4, "rows"), Stop::Failed(_)));
    let error = WriteError::MetadataUnreadable {
        name: "/xl/metadata.xml".to_owned(),
    };
    let Stop::Refused(refused) = stopped(error, 4, "cell") else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::MetadataUnreadable);
    assert_eq!(
        (refused.line, refused.op.as_str(), refused.hint.as_str()),
        (4, "cell", "/xl/metadata.xml")
    );
}
