//! Tests for `SheetEdit`, on workbooks built in memory, opened with
//! `SheetEdit::open`, changed through its calls and written by a `PackageEdit`:
//! `open` covers what is read of the part and refused, `merges`, `merge_all`,
//! `columns`, `rows`, `panes`, `protection`, `auto_filter` (with
//! `auto_filter_wrapped` for a filter in an `mc:AlternateContent` and
//! `auto_filter_properties` for worksheets of any shape), `table_parts` (with
//! `table_parts_properties` for worksheets of any shape), `legacy_drawing`,
//! `column_spans` (how wide each column is shown), `notes` (with
//! `notes_properties` for parts of any shape), `cells` (with `cells_rows` for the
//! rows they are in, `cells_formula` for the cells a formula owns), `append`
//! (the rows added at the end and `last_row`), `append_heights` (the rows
//! appended that have a height), `replace` (the rows of `sheetData` replaced),
//! `clear` (the values of merged ranges cleared), `formats` (the `s` of cells
//! read again), `headers` (the header rows of the tables), `views` (the
//! `sheetViews` a height adds) and `dimension` what each concern writes
//! (exact XML), `order` the order of the root's children, the prefix of the
//! root and what is written as it was, `refuse` a part whose edited element is
//! out of order or wrapped, `wrapped` the look-ahead into an
//! `mc:AlternateContent`, `veil` which parts are refused for one around an
//! element or inside one that is read (with `veil_properties` for one in any place), and `chain` the use after `StructureEdit`.

mod append;
mod append_heights;
mod auto_filter;
mod auto_filter_properties;
mod auto_filter_wrapped;
mod cells;
mod cells_formula;
mod cells_rows;
mod chain;
mod clear;
mod column_spans;
mod columns;
mod dimension;
mod edges;
mod formats;
mod headers;
mod hyperlinks;
mod hyperlinks_properties;
mod legacy_drawing;
mod merge_all;
mod merges;
mod notes;
mod notes_failures;
mod notes_properties;
mod open;
mod order;
mod panes;
mod protection;
mod refuse;
mod replace;
mod rows;
mod table_parts;
mod table_parts_properties;
mod veil;
mod veil_properties;
mod views;
mod wrapped;

use super::SheetEdit;
use crate::sheet::CellRange;
use crate::tests::{Sink, stored};
use crate::{PackageEdit, WriteError, WriteLimits};
use std::io::Cursor;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_spool::MemorySpools;

pub(super) const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const STRICT_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
pub(super) const TABLE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";
const WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const WORKBOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";

/// The part the tests edit: the first sheet.
pub(super) const SHEET: &str = "/xl/worksheets/sheet1.xml";

/// A worksheet of the main namespace around `body`.
pub(super) fn sheet(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}">{body}</worksheet>"#)
}

/// The `sheetViews` that a height adds to a part that has none.
pub(super) const VIEWS: &str = r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#;

/// A worksheet of the main namespace around [`VIEWS`] and then `body`, for
/// the tests of calls that set a height (`set_row_height`, `append_rows` and
/// `replace_rows` with a `Row::height`) on a part that has no `sheetViews`,
/// in tests that do not check the `sheetViews` the call adds (the tests in
/// `views.rs` check it).
///
/// `body` must not contain a `sheetViews`, a `sheetPr` or a `dimension`: with
/// a `sheetViews`, the part would have two; with a `sheetPr` or a
/// `dimension`, `VIEWS` would be written before it, and ECMA-376-1:2016
/// §18.3.1.99 puts these two elements, and no other, before `sheetViews`. A
/// test whose part has one of the three passes [`sheet`] a body with `VIEWS`
/// written in the order of the schema.
///
/// # Panics
///
/// When `body` contains one of those three elements; the message names it.
pub(super) fn sheet_with_views(body: &str) -> String {
    for name in ["sheetViews", "sheetPr", "dimension"] {
        // The whole name followed by what can end it (XML 1.0 §3.1: `>`,
        // `/>` or white space), so that `<sheetProtection` is not found as a
        // `sheetPr`.
        let found = [">", "/>", " ", "\t", "\n", "\r"]
            .iter()
            .any(|end| body.contains(&format!("<{name}{end}")));
        assert!(!found, "body has a {name} element");
    }
    sheet(&format!("{VIEWS}{body}"))
}

/// The range of an A1 range.
pub(super) fn r(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

/// The cell of an A1 reference.
pub(super) fn at(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

/// The name of the part `name`.
pub(super) fn part(name: &str) -> PartName {
    PartName::parse(name).unwrap()
}

/// The zip of a workbook of the sheets `Alpha`, `Beta` and `Gamma` (as many
/// as `sheets` has contents, in `xl/worksheets/sheet<n>.xml`), and the parts
/// `extra` (name, media type, content: no override for an empty media type).
pub(super) fn zip(sheets: &[&str], extra: &[(&str, &str, &str)]) -> Vec<u8> {
    zip_with("", sheets, extra)
}

/// As [`zip`], with `before` (such as `bookViews`) before the `sheets`
/// element of the workbook part.
pub(super) fn zip_with(before: &str, sheets: &[&str], extra: &[(&str, &str, &str)]) -> Vec<u8> {
    let names = ["Alpha", "Beta", "Gamma"];
    let list: String = (names.iter().zip(1..=sheets.len()))
        .map(|(name, n)| format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#))
        .collect();
    let workbook = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}">{before}<sheets>{list}</sheets></workbook>"#
    );
    let rels: String = (1..=sheets.len())
        .map(|n| {
            format!(
                r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            )
        })
        .collect();
    let mut entries: Vec<(String, String, String)> = vec![
        ("xl/workbook.xml".into(), WORKBOOK.into(), workbook),
        (
            "xl/_rels/workbook.xml.rels".into(),
            String::new(),
            format!(r#"<Relationships xmlns="{REL}">{rels}</Relationships>"#),
        ),
    ];
    for (n, content) in (1..).zip(sheets) {
        let name = format!("xl/worksheets/sheet{n}.xml");
        entries.push((name, WORKSHEET.into(), (*content).into()));
    }
    entries.extend(
        (extra.iter())
            .map(|(name, kind, content)| ((*name).into(), (*kind).into(), (*content).into())),
    );
    let overrides: String = (entries.iter())
        .filter(|(_, kind, _)| !kind.is_empty())
        .map(|(name, kind, _)| format!(r#"<Override PartName="/{name}" ContentType="{kind}"/>"#))
        .collect();
    let types = format!(
        r#"<Types xmlns="{TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    );
    let root = format!(
        r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    let mut all = vec![
        ("[Content_Types].xml".to_owned(), types),
        ("_rels/.rels".to_owned(), root),
    ];
    all.extend(
        entries
            .into_iter()
            .map(|(name, _, content)| (name, content)),
    );
    let pairs: Vec<(&[u8], &[u8])> = (all.iter())
        .map(|(name, content)| (name.as_bytes(), content.as_bytes()))
        .collect();
    stored(&pairs)
}

/// The package of the zip `bytes`, read without a diagnostic.
pub(super) fn package(bytes: Vec<u8>) -> Package<Cursor<Vec<u8>>> {
    let mut diagnostics = Diagnostics::new();
    let package = Package::open(Cursor::new(bytes), &Limits::default(), &mut diagnostics);
    assert!(diagnostics.records().is_empty());
    package.unwrap().unwrap()
}

/// The edit of the sheet `xml`, opened without a diagnostic.
pub(super) fn open(xml: &str) -> SheetEdit {
    let mut package = package(zip(&[xml], &[]));
    let mut diagnostics = Diagnostics::new();
    let edit = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut diagnostics,
    );
    assert!(diagnostics.records().is_empty());
    edit.unwrap().unwrap()
}

/// The package written by `PackageEdit::finish`, as bytes.
pub(super) struct Output {
    bytes: Vec<u8>,
}

impl Output {
    /// The text of the part `name`.
    pub(super) fn part(&self, name: &str) -> String {
        let mut diagnostics = Diagnostics::new();
        let package = Package::open(
            Cursor::new(self.bytes.clone()),
            &Limits::default(),
            &mut diagnostics,
        );
        let mut package = package.unwrap().unwrap();
        let index = package.find(&part(name));
        let xlsx_graft_package::Presence::Part(index) = index else {
            panic!("no part {name}");
        };
        let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 28);
        let bytes = package.read_xml_part(index, limit, &mut diagnostics);
        String::from_utf8(bytes.unwrap().unwrap()).unwrap()
    }

    /// The text of the part the tests edit.
    pub(super) fn sheet(&self) -> String {
        self.part(SHEET)
    }

    /// Whether the zip holds `text` as it is: a part copied from a package
    /// whose entries are stored is, a part written again is deflated.
    pub(super) fn holds(&self, text: &str) -> bool {
        let needle = text.as_bytes();
        (self.bytes.windows(needle.len())).any(|window| window == needle)
    }
}

/// Writes `edit`, which must give a zip.
pub(super) fn finish(edit: PackageEdit<'_, Cursor<Vec<u8>>>) -> Output {
    let mut diagnostics = Diagnostics::new();
    let bytes = edit
        .finish(
            Sink::default(),
            &mut MemorySpools,
            &WriteLimits::default(),
            &mut diagnostics,
        )
        .unwrap();
    assert!(diagnostics.records().is_empty());
    Output {
        bytes: bytes.unwrap().bytes,
    }
}

/// Opens the sheet `xml`, lets `act` call the edit, applies it and writes
/// the package.
pub(super) fn run(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> Output {
    run_in(zip(&[xml], &[]), act)
}

/// As [`run`], on the package `bytes`.
pub(super) fn run_in(bytes: Vec<u8>, act: impl FnOnce(&mut SheetEdit)) -> Output {
    let mut package = package(bytes);
    let mut diagnostics = Diagnostics::new();
    let mut sheet = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    act(&mut sheet);
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    finish(edit)
}

/// The text of the sheet `xml` after `act`.
pub(super) fn text(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> String {
    run(xml, act).sheet()
}

/// What [`outcome`] says of a sheet `xml` that must be refused after `act`.
pub(super) fn refusal(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> String {
    outcome(xml, act).unwrap_err()
}

/// Opens the sheet `xml`, lets `act` call the edit, applies it and writes
/// the package: the text of the sheet, or, when the part is refused, the one
/// diagnostic, given as `code message part`, and no zip.
pub(super) fn outcome(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> Result<String, String> {
    let mut package = package(zip(&[xml], &[]));
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut sheet = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    act(&mut sheet);
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    let written = edit
        .finish(
            Sink::default(),
            &mut MemorySpools,
            &limits,
            &mut diagnostics,
        )
        .unwrap();
    let records = diagnostics.records();
    if let Some(sink) = written {
        assert!(records.is_empty());
        return Ok(Output { bytes: sink.bytes }.sheet());
    }
    assert_eq!(records.len(), 1, "{} diagnostics", records.len());
    let at = records[0]
        .location
        .part
        .as_ref()
        .map(|echo| echo.as_str().to_owned());
    let diagnostic = &records[0].diagnostic;
    Err(format!(
        "{} {} {}",
        diagnostic.code(),
        diagnostic.message(),
        at.unwrap_or_default()
    ))
}

/// Opens the sheet `xml`, lets `act` call the edit, applies it and writes
/// the package, which must fail: the [`WriteError`] `finish` returns.
pub(super) fn failure(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> WriteError {
    let mut package = package(zip(&[xml], &[]));
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut sheet = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    act(&mut sheet);
    let mut edit = PackageEdit::new(package);
    sheet.apply(&mut edit).unwrap();
    let written = edit.finish(
        Sink::default(),
        &mut MemorySpools,
        &limits,
        &mut diagnostics,
    );
    assert!(diagnostics.records().is_empty());
    written.err().unwrap()
}
