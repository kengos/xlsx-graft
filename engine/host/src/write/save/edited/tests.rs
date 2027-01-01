//! `edited`: which error a save returns when more than one step fails.

use super::edited;
use crate::failure::Failure;
use crate::write::book::{Edits, SheetPlace, SheetTable, SheetWithNotes};
use crate::write::op::Properties;
use crate::write::stop::{Extra, Stop};
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use std::cell::Cell;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;
use xlsx_graft_cell::{CellRef, DateTime};
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::metadata::DynamicArray;
use xlsx_graft_write::notes::{Note, SheetNotes};
use xlsx_graft_write::sheet::{CellRange, SheetEdit};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::table::{NewTable, TableChange, TableEdit};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
const PART: &str = "/xl/worksheets/sheet1.xml";

/// A workbook of the worksheets `A` (the part `PART`) and `B`, whose package
/// relationship to the core properties part targets
/// `https://example.com/core.xml`, outside the package.
fn package_with_external_core_properties() -> Package<Cursor<Vec<u8>>> {
    package_with_parts(&[])
}

/// The workbook part of the sheets `A` and `B`.
fn two_sheet_book() -> String {
    format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    )
}

/// As [`package_with_external_core_properties`], with the parts `extra`
/// (name and content) added to the package.
fn package_with_parts(extra: &[(&str, &str)]) -> Package<Cursor<Vec<u8>>> {
    let book = two_sheet_book();
    package_with_workbook(&book, extra)
}

/// As [`package_with_parts`], with `book` as the workbook part.
fn package_with_workbook(book: &str, extra: &[(&str, &str)]) -> Package<Cursor<Vec<u8>>> {
    let bytes = bytes_with_workbook(book, "", extra);
    let mut diagnostics = Diagnostics::new();
    let opened = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    opened.unwrap().unwrap()
}

/// The zip of [`package_with_workbook`]: `book` is the workbook part, `types`
/// is more `Override` elements of the content types part, and `extra` more
/// parts (name and content).
fn bytes_with_workbook(book: &str, types: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let core =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    let main = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="{core}" Target="https://example.com/core.xml" TargetMode="External"/></Relationships>"#
    );
    let book_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{R}/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#
    );
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}{types}</Types>"#,
        part("xl/workbook.xml", "sheet.main"),
        part("xl/worksheets/sheet1.xml", "worksheet"),
        part("xl/worksheets/sheet2.xml", "worksheet"),
    );
    let mut entries = vec![
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", book_rels.as_str()),
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/worksheets/sheet2.xml", SHEET),
    ];
    entries.extend(extra);
    crate::support::zip(&entries)
}

/// The edits of a save that freezes the first row of the worksheet `A`
/// (`PART`), after deleting `A` when `deleted` is true.
fn edits(deleted: bool) -> Edits<Cursor<Vec<u8>>> {
    let mut package = package_with_external_core_properties();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut structure = StructureEdit::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    if deleted {
        structure.delete_sheet("A").unwrap();
    }
    let part = PartName::parse(PART).unwrap();
    let mut sheet = SheetEdit::open(&mut package, &part, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    sheet.freeze_panes(1, 0).unwrap();
    Edits {
        package,
        structure: Some(structure),
        tables: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        sheet_edits: vec![sheet],
        table_edits: Vec::new(),
        cached: Vec::new(),
        refreshed: Vec::new(),
        arrays: None,
    }
}

/// The error of `edited` for `edits`, with the dates of the `save` on line 5
/// set.
fn stop_of(edits: Edits<Cursor<Vec<u8>>>) -> Stop {
    stop_with_styles(edits, Styles::default())
}

/// As [`stop_of`], with the cell formats `styles` holds.
fn stop_with_styles(edits: Edits<Cursor<Vec<u8>>>, styles: Styles) -> Stop {
    let modified = DateTime::from_iso("2026-01-02T03:04:05").ok();
    let properties = Properties {
        created: None,
        modified,
    };
    let limits = WriteLimits::default();
    match edited(edits, styles, properties, 5, &limits) {
        Ok(_) => panic!("not an error"),
        Err(stop) => stop,
    }
}

#[test]
fn the_dates_of_a_workbook_that_refuses_them_are_refused_when_no_earlier_step_fails() {
    let Stop::Refused(refused) = stop_of(edits(false)) else {
        panic!("not refused");
    };
    assert_eq!(
        (
            refused.line,
            refused.op.as_str(),
            refused.pointer.as_str(),
            refused.reason,
            refused.hint.as_str(),
            refused.extra,
        ),
        (
            5,
            "save",
            "/properties",
            OpRefusal::CorePropertiesExternal,
            "https://example.com/core.xml",
            Extra::default(),
        ),
    );
}

#[test]
fn the_engine_failure_of_a_worksheet_edit_comes_before_the_refusal_of_the_dates() {
    let Stop::Failed(failure) = stop_of(edits(true)) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io(format!("the package has no part {PART}"))
    );
}

/// The failure of `edited` for `edits`, which must fail with an engine
/// failure and not a refusal.
fn failure_of(edits: Edits<Cursor<Vec<u8>>>) -> Failure {
    let Stop::Failed(failure) = stop_of(edits) else {
        panic!("not failed");
    };
    failure
}

/// The metadata of dynamic arrays of a workbook that has no metadata part:
/// it adds `/xl/metadata.xml`, which fails in a package that has one.
fn metadata_to_add() -> DynamicArray {
    let mut package = package_with_external_core_properties();
    let opened = DynamicArray::open(
        &mut package,
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

#[test]
fn the_failure_to_remove_cached_values_comes_before_the_failure_of_the_metadata_and_the_dates() {
    let mut edits = edits(false);
    let name = PartName::parse("/xl/worksheets/missing.xml").unwrap();
    edits.cached = vec![name];
    edits.arrays = Some(metadata_to_add());
    assert_eq!(
        failure_of(edits),
        Failure::io("the package has no part /xl/worksheets/missing.xml".to_owned())
    );
}

#[test]
fn the_failure_to_change_a_table_comes_after_that_of_a_worksheet_and_before_the_cached_values() {
    let missing = |name: &str| PartName::parse(name).unwrap();
    let with_table = |deleted: bool| {
        let mut edits = edits(deleted);
        edits.table_edits = vec![TableEdit {
            part: missing("/xl/tables/missing.xml"),
            change: TableChange::FillInsertRow,
        }];
        edits.cached = vec![missing("/xl/worksheets/missing.xml")];
        failure_of(edits)
    };
    let failure = |name: &str| Failure::io(format!("the package has no part {name}"));
    assert_eq!(with_table(false), failure("/xl/tables/missing.xml"));
    assert_eq!(with_table(true), failure(PART));
}

/// A table to add to the first of the worksheet edits, the one of `PART`.
fn table_to_add() -> SheetTable {
    SheetTable {
        line: 3,
        place: SheetPlace::Existing(0, PartName::parse(PART).unwrap()),
        table: NewTable {
            name: "Sales".to_owned(),
            range: CellRange::parse("A1:A2").unwrap(),
            columns: vec!["Item".to_owned()],
            style: None,
            filter_buttons: false,
        },
    }
}

#[test]
fn a_table_to_add_with_no_structure_edit_is_a_failure_before_that_of_a_worksheet() {
    for deleted in [false, true] {
        let mut edits = edits(deleted);
        edits.tables = vec![table_to_add()];
        edits.structure = None;
        assert_eq!(
            failure_of(edits),
            Failure::io(
                "a table cannot be added: no op opened the structure of the workbook".to_owned()
            )
        );
    }
}

#[test]
fn a_note_to_add_with_no_structure_edit_is_a_failure_before_that_of_a_worksheet() {
    for deleted in [false, true] {
        let mut edits = edits(deleted);
        edits.notes = vec![SheetWithNotes {
            place: SheetPlace::Existing(0, PartName::parse(PART).unwrap()),
            had: SheetNotes::default(),
            notes: vec![Note {
                cell: CellRef::parse("B2").unwrap(),
                text: "a".to_owned(),
                author: String::new(),
            }],
        }];
        edits.structure = None;
        assert_eq!(
            failure_of(edits),
            Failure::io(
                "a note cannot be added: no op opened the structure of the workbook".to_owned()
            )
        );
    }
}

#[test]
fn the_failure_of_the_metadata_comes_before_the_refusal_of_the_dates() {
    let mut edits = edits(false);
    edits.package = package_with_parts(&[("xl/metadata.xml", "<metadata/>")]);
    edits.structure = None;
    edits.sheet_edits = Vec::new();
    edits.arrays = Some(metadata_to_add());
    assert_eq!(
        failure_of(edits),
        Failure::io(
            "the name /xl/metadata.xml is the same part as a name of the package, or a folder of one, or in a folder of one"
                .to_owned()
        )
    );
}

/// The styles of a workbook that has no styles part, with one cell format
/// used: writing them adds `/xl/styles.xml`, which fails in a package that
/// has a part of that name.
fn styles_to_add() -> Styles {
    let mut package = package_with_external_core_properties();
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut open = Open {
        package: &mut package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 3,
        op: "rows",
    };
    let mut styles = Styles::default();
    styles
        .declare("Money", Style::number_format("0.00"))
        .unwrap();
    assert!(matches!(styles.resolve("Money", &mut open), Ok(Some(_))));
    styles
}

#[test]
fn the_failure_of_the_styles_part_comes_before_the_failure_of_the_metadata() {
    let mut edits = edits(false);
    edits.package = package_with_parts(&[
        ("xl/styles.xml", "<styleSheet/>"),
        ("xl/metadata.xml", "<metadata/>"),
    ]);
    edits.structure = None;
    edits.sheet_edits = Vec::new();
    edits.arrays = Some(metadata_to_add());
    let Stop::Failed(failure) = stop_with_styles(edits, styles_to_add()) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io(
            "the name /xl/styles.xml is the same part as a name of the package, or a folder of one, or in a folder of one"
                .to_owned()
        )
    );
}

#[test]
fn a_workbook_that_the_pivot_refresh_cannot_read_whole_does_not_fail_the_save() {
    let mut edits = edits(false);
    edits.package = package_with_workbook("<other/>", &[]);
    edits.structure = None;
    edits.sheet_edits = Vec::new();
    edits.refreshed = vec![PartName::parse(PART).unwrap()];
    let modified = DateTime::from_iso("2026-01-02T03:04:05").ok();
    let properties = Properties {
        created: None,
        modified,
    };
    let limits = WriteLimits::default();
    // The package's relationship to the core properties part is outside the
    // package, so the dates are what refuses; the pivot refresh is not.
    let Err(Stop::Refused(refused)) = edited(edits, Styles::default(), properties, 5, &limits)
    else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::CorePropertiesExternal);
}

/// The reader the tests of a failing read use: bytes in memory whose reads
/// fail when they start in a range a test sets after the package is opened,
/// and so does a seek to the start of the range.
struct Poisoned {
    inner: Cursor<Vec<u8>>,
    /// The first and the end of the range of failing reads; empty (0, 0)
    /// until a test sets it.
    range: Rc<Cell<(u64, u64)>>,
}

impl Read for Poisoned {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (start, end) = self.range.get();
        if (start..end).contains(&self.inner.position()) {
            return Err(io::Error::other("the disk went away"));
        }
        self.inner.read(buf)
    }
}

impl Seek for Poisoned {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let (start, end) = self.range.get();
        if start < end && pos == SeekFrom::Start(start) {
            return Err(io::Error::other("the disk went away"));
        }
        self.inner.seek(pos)
    }
}

/// The text of the pivot cache definition of the workbook of
/// [`package_with_parts`] whose data is on the worksheet `A` (`PART`).
const CACHE: &str = r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cacheSource type="worksheet"><worksheetSource ref="A1:B2" sheet="A"/></cacheSource></pivotCacheDefinition>"#;

/// The part of [`CACHE`].
const CACHE_PART: &str = "xl/pivotCache/pivotCacheDefinition1.xml";

/// The edits of a save of the workbook of [`package_with_parts`], with the
/// pivot cache definition [`CACHE`], read through a [`Poisoned`] reader, with
/// no sheet op and no worksheet edit, a metadata part (so that adding the
/// metadata of dynamic arrays fails), and the range set by `poison` (given
/// the bytes of the zip and the range to set) after the package is opened.
/// `refreshed` is the worksheet `A` when `written` is true.
fn poisoned_edits(written: bool, poison: impl FnOnce(&[u8]) -> (u64, u64)) -> Edits<Poisoned> {
    let book = two_sheet_book();
    let kind =
        "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";
    let types = format!(r#"<Override PartName="/{CACHE_PART}" ContentType="{kind}"/>"#);
    let bytes = bytes_with_workbook(
        &book,
        &types,
        &[(CACHE_PART, CACHE), ("xl/metadata.xml", "<metadata/>")],
    );
    let range = Rc::new(Cell::new((0, 0)));
    let range_to_set = poison(&bytes);
    let reader = Poisoned {
        inner: Cursor::new(bytes),
        range: Rc::clone(&range),
    };
    let package = Package::open(reader, &Limits::default(), &mut Diagnostics::new());
    range.set(range_to_set);
    let refreshed = if written {
        vec![PartName::parse(PART).unwrap()]
    } else {
        Vec::new()
    };
    Edits {
        package: package.unwrap().unwrap(),
        structure: None,
        tables: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        sheet_edits: Vec::new(),
        table_edits: Vec::new(),
        cached: Vec::new(),
        refreshed,
        arrays: None,
    }
}

/// The range of the bytes of the whole zip `bytes`.
fn whole(bytes: &[u8]) -> (u64, u64) {
    (0, bytes.len() as u64)
}

/// The range of the bytes of the part [`CACHE_PART`]'s content in `bytes`
/// (the zip stores every entry).
fn cache_bytes(bytes: &[u8]) -> (u64, u64) {
    let needle = CACHE.as_bytes();
    let start = bytes.windows(needle.len()).position(|w| w == needle);
    let start = start.unwrap() as u64;
    (start, start + needle.len() as u64)
}

/// The result of `edited` for `edits`, with the dates of a `save` on line 5.
fn saved(edits: Edits<Poisoned>) -> Result<(), Stop> {
    let properties = Properties {
        created: None,
        modified: DateTime::from_iso("2026-01-02T03:04:05").ok(),
    };
    let limits = WriteLimits::default();
    edited(edits, Styles::default(), properties, 5, &limits).map(drop)
}

#[test]
fn a_failing_read_of_the_workbook_for_the_pivot_caches_is_a_failure_before_the_dates() {
    let Err(Stop::Failed(failure)) = saved(poisoned_edits(true, whole)) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io("writing the zip failed: the disk went away".to_owned())
    );
}

#[test]
fn a_save_that_wrote_no_value_to_a_worksheet_does_not_read_the_workbook_for_the_pivot_caches() {
    // Reading the workbook would fail, so the refusal of the dates is the
    // error only when the workbook is not read.
    let Err(Stop::Refused(refused)) = saved(poisoned_edits(false, whole)) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::CorePropertiesExternal);
}

#[test]
fn the_failure_of_the_pivot_caches_comes_before_the_failure_of_the_metadata() {
    // Only the bytes of the cache part fail to read, so the workbook is read
    // and the cache part is the one `PivotRefresh::apply` fails on.
    let mut edits = poisoned_edits(true, cache_bytes);
    edits.arrays = Some(metadata_to_add());
    let Err(Stop::Failed(failure)) = saved(edits) else {
        panic!("not failed");
    };
    assert_eq!(
        failure,
        Failure::io("writing the zip failed: the disk went away".to_owned())
    );
}
