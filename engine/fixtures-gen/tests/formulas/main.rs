//! `xlsx-graft-fixtures-gen formulas` over every workbook of `fixtures/` and
//! over the workbook it makes from the built-in blank one, read back: each
//! result is checked by `xlsx-graft-verify` (the error diagnostics it reports
//! are the ones it reports for the workbook before the edit, none for the new
//! workbook), the twelve cells of `AA2000:AA2011` in the first worksheet are
//! the `<c>` elements below to the character, the workbook asks for a
//! calculation when it opens (`fullCalcOnLoad`) and has no calcChain, the
//! other-applications copy has no cached value in any formula cell and
//! `xlsx-graft` as its Application, every entry the edit does not touch is
//! the original's to the compressed bytes, and the reader reads the workbook
//! with no diagnostic.
//!
//! The test is here and not in the crate's unit tests because it reads the
//! results with the verifier, and the workbooks are the real ones of
//! `fixtures/`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test binary: a panic is how a failing case reports"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::{Diagnostics, Limit, Severity};
use xlsx_graft_package::{Limits, Package, ZipArchive, ZipLimits};
use xlsx_graft_read::{Book, ReadLimits, Row, SheetKind, Value, Workbook, WorkbookPart};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_verify::{DefaultFunctions, Rules, Targets};

/// The `<c>` element of each of `AA2000` to `AA2011` of the first worksheet
/// of every workbook, with the cached value. `cm="1"` in each workbook: a
/// workbook of `fixtures/` that has an `XLDAPR` cell metadata (`dynamic-array`
/// and `python-in-excel`) has one `bk` of it at the first place, and any other
/// gets one added as the first.
const CELLS: [&str; 12] = [
    r#"<c r="AA2000" cm="1"><f t="array" ref="AA2000:AC2000">_xlfn.SEQUENCE(1,3)</f><v>1</v></c>"#,
    r#"<c r="AA2001"><f>_xlfn.XLOOKUP(2,AA2000:AC2000,AA2000:AC2000)</f><v>2</v></c>"#,
    r#"<c r="AA2002"><f>_xlfn.XMATCH(3,AA2000:AC2000)</f></c>"#,
    r#"<c r="AA2003" cm="1"><f t="array" ref="AA2003:AC2003">_xlfn._xlws.SORT(AA2000:AC2000,,-1,TRUE)</f><v>3</v></c>"#,
    r#"<c r="AA2004"><f>_xlfn.LET(_xlpm.x,2,_xlpm.x*3)</f><v>6</v></c>"#,
    r#"<c r="AA2005" cm="1"><f t="array" ref="AA2005">_xlfn.LAMBDA(_xlpm.x,_xlpm.x+1)(1)</f><v>2</v></c>"#,
    r#"<c r="AA2006" cm="1"><f t="array" ref="AA2006">_xlfn.LAMBDA(_xlpm.x,_xlop.y,IF(_xlfn.ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))(5)</f><v>5</v></c>"#,
    r#"<c r="AA2007" t="b"><f>_xlfn.REGEXTEST("abc","b")</f><v>1</v></c>"#,
    r#"<c r="AA2008" t="str"><f>_xlfn.CONCAT("a","b")</f><v>ab</v></c>"#,
    r#"<c r="AA2009" t="e"><f>_xlfn.XLOOKUP(9,AA2000:AC2000,AA2000:AC2000)</f><v>#N/A</v></c>"#,
    r#"<c r="AA2010"><f t="array" ref="AA2010:AC2010">AA2000:AC2000*2</f><v>2</v></c>"#,
    r#"<c r="AA2011"><f>SUM(AA2000:AC2000)</f><v>6</v></c>"#,
];

/// What the reader reads in `AA2000` to `AA2011` of the same workbooks: the
/// cached values (`AA2002` has none).
const CACHED: [Value<'static>; 12] = [
    Value::Number(1.0),
    Value::Number(2.0),
    Value::Empty,
    Value::Number(3.0),
    Value::Number(6.0),
    Value::Number(2.0),
    Value::Number(5.0),
    Value::Bool(true),
    Value::String("ab"),
    Value::Error("#N/A"),
    Value::Number(2.0),
    Value::Number(6.0),
];

/// The same cells in the other-applications copy: no `<v>`, and no `t`
/// that says how the `<v>` is read.
const UNCACHED: [&str; 12] = [
    r#"<c r="AA2000" cm="1"><f t="array" ref="AA2000:AC2000">_xlfn.SEQUENCE(1,3)</f></c>"#,
    r#"<c r="AA2001"><f>_xlfn.XLOOKUP(2,AA2000:AC2000,AA2000:AC2000)</f></c>"#,
    r#"<c r="AA2002"><f>_xlfn.XMATCH(3,AA2000:AC2000)</f></c>"#,
    r#"<c r="AA2003" cm="1"><f t="array" ref="AA2003:AC2003">_xlfn._xlws.SORT(AA2000:AC2000,,-1,TRUE)</f></c>"#,
    r#"<c r="AA2004"><f>_xlfn.LET(_xlpm.x,2,_xlpm.x*3)</f></c>"#,
    r#"<c r="AA2005" cm="1"><f t="array" ref="AA2005">_xlfn.LAMBDA(_xlpm.x,_xlpm.x+1)(1)</f></c>"#,
    r#"<c r="AA2006" cm="1"><f t="array" ref="AA2006">_xlfn.LAMBDA(_xlpm.x,_xlop.y,IF(_xlfn.ISOMITTED(_xlpm.y),_xlpm.x,_xlpm.x+_xlpm.y))(5)</f></c>"#,
    r#"<c r="AA2007"><f>_xlfn.REGEXTEST("abc","b")</f></c>"#,
    r#"<c r="AA2008"><f>_xlfn.CONCAT("a","b")</f></c>"#,
    r#"<c r="AA2009"><f>_xlfn.XLOOKUP(9,AA2000:AC2000,AA2000:AC2000)</f></c>"#,
    r#"<c r="AA2010"><f t="array" ref="AA2010:AC2010">AA2000:AC2000*2</f></c>"#,
    r#"<c r="AA2011"><f>SUM(AA2000:AC2000)</f></c>"#,
];

/// The repository's `fixtures/` folder.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The paths of the workbooks in `fixtures/` (`.xlsx` and `.xlsm`), sorted.
fn workbooks() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("xlsx" | "xlsm")
            )
        })
        .collect();
    paths.sort();
    paths
}

/// What `formulas` printed and where it wrote.
fn formulas() -> (String, tempfile::TempDir) {
    let to = tempfile::tempdir().unwrap();
    let args: Vec<OsString> = vec!["formulas".into(), folder().into(), to.path().into()];
    let mut out = Vec::new();
    xlsx_graft_fixtures_gen::run(&args, &mut out).unwrap();
    (String::from_utf8(out).unwrap(), to)
}

fn open(bytes: &[u8]) -> Package<Cursor<Vec<u8>>> {
    Package::open(
        Cursor::new(bytes.to_vec()),
        &Limits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap()
}

/// The text of the XML part `name` of `bytes`.
fn part_text(bytes: &[u8], name: &str) -> String {
    let mut package = open(bytes);
    let index = (package.parts().iter())
        .position(|part| part.name().as_str() == name)
        .unwrap_or_else(|| panic!("no part {name}"));
    let limit = Limit::default_of(1 << 28);
    let text = package
        .read_xml_part(index, limit, &mut Diagnostics::new())
        .unwrap()
        .unwrap();
    String::from_utf8(text).unwrap()
}

/// The names of the worksheet parts of `bytes`, in the order of its sheets,
/// read with the reader (which has no diagnostic for the workbook).
fn worksheets(bytes: &[u8]) -> Vec<String> {
    let mut package = open(bytes);
    let mut diagnostics = Diagnostics::new();
    let found = Workbook::find(&package, &mut diagnostics).unwrap();
    let read = WorkbookPart::read(
        &mut package,
        &found,
        &ReadLimits::default(),
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    assert!(
        diagnostics.records().is_empty(),
        "{:?}",
        diagnostics.records()
    );
    (read.sheets().iter())
        .filter_map(|sheet| sheet.part())
        .filter(|part| part.kind() == SheetKind::Worksheet)
        .map(|part| package.parts()[part.index()].name().as_str().to_owned())
        .collect()
}

/// The `<c>` element of the cell `at` in the worksheet text `sheet`.
fn cell(sheet: &str, at: &str) -> String {
    let start = sheet
        .find(&format!(r#"<c r="{at}""#))
        .unwrap_or_else(|| panic!("no cell {at}"));
    let end = sheet[start..].find("</c>").unwrap() + start + "</c>".len();
    sheet[start..end].to_owned()
}

/// The codes of the diagnostics of error severity `verify` pushes for
/// `bytes` against Excel and Excel for Mac 365 (the default targets are
/// Excel 2024, which has no REGEXTEST), sorted.
fn errors(bytes: &[u8]) -> Vec<String> {
    let mut diagnostics = Diagnostics::new();
    let targets = Targets::parse(
        &["excel 365", "excel-mac 365"],
        &[] as &[&str],
        &mut Diagnostics::new(),
    )
    .unwrap();
    xlsx_graft_verify::verify(
        Cursor::new(bytes),
        &xlsx_graft_verify::Limits::default(),
        &Rules::default(),
        &DefaultFunctions,
        &targets,
        &mut diagnostics,
    )
    .unwrap();
    let mut codes: Vec<String> = (diagnostics.records().iter())
        .filter(|record| record.diagnostic.severity() == Severity::Error)
        .map(|record| record.diagnostic.code().as_str().to_owned())
        .collect();
    codes.sort();
    codes
}

/// The entries of the zip `bytes`: name to (method, CRC-32, compressed bytes).
fn entries(bytes: &[u8]) -> BTreeMap<String, (String, u32, Vec<u8>)> {
    let archive = ZipArchive::open(
        Cursor::new(bytes.to_vec()),
        &ZipLimits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap();
    (archive.entries().iter())
        .map(|entry| {
            let range = entry.data_range();
            let data = bytes[range.start as usize..range.end as usize].to_vec();
            let name = String::from_utf8_lossy(entry.name()).into_owned();
            (name, (format!("{:?}", entry.method()), entry.crc32(), data))
        })
        .collect()
}

/// The inflated bytes of the zip entry `name` of `bytes`, as text.
fn entry_text(bytes: &[u8], name: &str) -> String {
    let mut archive = ZipArchive::open(
        Cursor::new(bytes.to_vec()),
        &ZipLimits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap();
    let index = (archive.entries().iter())
        .position(|entry| entry.name() == name.as_bytes())
        .unwrap_or_else(|| panic!("no entry {name}"));
    let mut diagnostics = Diagnostics::new();
    let mut reader = archive
        .open_entry(index, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut text = Vec::new();
    reader.read_to_end(&mut text).unwrap();
    String::from_utf8(text).unwrap()
}

/// The names of the entries whose method, CRC-32 or compressed bytes differ
/// between `before` and `after`, or that only one has, sorted.
fn changed(before: &[u8], after: &[u8]) -> Vec<String> {
    let (before, after) = (entries(before), entries(after));
    let mut names: Vec<String> = before
        .keys()
        .chain(after.keys())
        .filter(|name| before.get(*name) != after.get(*name))
        .cloned()
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Asserts that `sheet` has the twelve cells `expected` says, in `AA2000` to
/// `AA2011`.
fn assert_cells(sheet: &str, expected: &[&str; 12], label: &str) {
    for (at, expected) in (2000..).zip(expected) {
        assert_eq!(cell(sheet, &format!("AA{at}")), *expected, "{label}");
    }
}

/// The cached values of `AA2000` to `AA2011` in the first worksheet of
/// `bytes`, read with `xlsx-graft-read` (which reads a formula cell's cached
/// value, not its formula), with no diagnostic.
fn read_cached(bytes: &[u8]) -> Vec<Value<'static>> {
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        Cursor::new(bytes),
        &Limits::default(),
        &ReadLimits::default(),
        &mut MemorySpools,
        &mut diagnostics,
    )
    .unwrap()
    .unwrap();
    let first = (book.sheets().iter())
        .position(|sheet| {
            sheet
                .part()
                .is_some_and(|p| p.kind() == SheetKind::Worksheet)
        })
        .unwrap();
    let mut rows = book.rows(first).unwrap();
    let mut row = Row::new();
    let mut found = Vec::new();
    while rows.next_row(&mut row, &mut diagnostics).unwrap() {
        if (2000..=2011).contains(&row.number()) {
            // AA is the 27th column. A string and an error value borrow
            // from the row, so they are copied out.
            found.push(match row.get(26) {
                Some(Value::String(text)) => Value::String(leak(text)),
                Some(Value::Error(text)) => Value::Error(leak(text)),
                Some(Value::Number(number)) => Value::Number(number),
                Some(Value::Bool(flag)) => Value::Bool(flag),
                Some(Value::Empty) | None => Value::Empty,
                Some(other) => panic!("{other:?}"),
            });
        }
    }
    assert!(
        diagnostics.records().is_empty(),
        "{:?}",
        diagnostics.records()
    );
    found
}

/// `text` as a `&'static str` (the test process is short-lived).
fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

/// Asserts that no formula cell of the worksheet text `sheet` has a `<v>`.
/// The test splits the text at `</c>` and looks for `<f` and `<v` in what
/// follows the last `<c ` of each piece, which holds only for the worksheet
/// parts this test reads: ones the engine wrote or rewrote, whose cells are
/// `<c ...>...</c>` or `<c .../>` and whose formula cells have no comment,
/// CDATA or extension list inside them.
fn assert_uncached(sheet: &str, label: &str) {
    for piece in sheet.split("</c>") {
        let Some((_, open)) = piece.rsplit_once("<c ") else {
            continue;
        };
        if open.contains("<f") {
            assert!(!open.contains("<v"), "{label}: <c {open}");
        }
    }
}

/// The workbooks of `fixtures/` that already have an `XLDAPR` cell metadata,
/// so the metadata part is not written again.
const HAS_DYNAMIC_ARRAY_METADATA: [&str; 2] = ["dynamic-array", "python-in-excel"];

/// Checks the workbook `after`, written by `formulas` from `before` (`None`
/// for the new workbook, made from the blank one named `label`), as the
/// module says.
fn check_formulas(before: Option<(&str, &[u8])>, after: &[u8], label: &str) {
    let expected_errors = before.map(|(_, bytes)| errors(bytes)).unwrap_or_default();
    assert_eq!(errors(after), expected_errors, "{label}");
    let first = worksheets(after).remove(0);
    assert_cells(&part_text(after, &first), &CELLS, label);
    assert_eq!(read_cached(after), CACHED, "{label}");
    let book = part_text(after, "/xl/workbook.xml");
    assert!(book.contains(r#"fullCalcOnLoad="1""#), "{label}: {book}");
    assert!(!entries(after).contains_key("xl/calcChain.xml"), "{label}");
    for name in [
        "[Content_Types].xml",
        "xl/_rels/workbook.xml.rels",
        "xl/workbook.xml",
    ] {
        let text = entry_text(after, name);
        assert!(!text.contains("calcChain"), "{label}: {name}");
    }
    let metadata = part_text(after, "/xl/metadata.xml");
    assert!(metadata.contains(r#"name="XLDAPR""#), "{label}: {metadata}");
    let Some((stem, before)) = before else { return };
    let mut expected = vec![
        "[Content_Types].xml",
        "xl/_rels/workbook.xml.rels",
        "xl/workbook.xml",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([first.trim_start_matches('/').to_owned()])
    .collect::<Vec<String>>();
    if !HAS_DYNAMIC_ARRAY_METADATA.contains(&stem) {
        expected.push("xl/metadata.xml".to_owned());
    }
    if entries(before).contains_key("xl/calcChain.xml") {
        expected.push("xl/calcChain.xml".to_owned());
    }
    expected.sort();
    assert_eq!(changed(before, after), expected, "{label}");
}

/// Checks `after`, written by `formulas` from `before`, the workbook with the
/// formulas, as the other-applications copy: the worksheets are written
/// again, and so is `docProps/app.xml` when the workbook has one.
fn check_other_apps(before: &[u8], after: &[u8], label: &str) {
    assert_eq!(errors(after), errors(before), "{label}");
    let sheets = worksheets(after);
    assert_cells(&part_text(after, &sheets[0]), &UNCACHED, label);
    assert_eq!(read_cached(after), [Value::Empty; 12], "{label}");
    for sheet in &sheets {
        assert_uncached(&part_text(after, sheet), label);
    }
    let mut expected: Vec<String> = (sheets.iter())
        .map(|name| name.trim_start_matches('/').to_owned())
        .collect();
    if entries(before).contains_key("docProps/app.xml") {
        let app = part_text(after, "/docProps/app.xml");
        assert!(
            app.contains("<Application>xlsx-graft</Application>"),
            "{label}: {app}"
        );
        expected.push("docProps/app.xml".to_owned());
    }
    expected.sort();
    assert_eq!(changed(before, after), expected, "{label}");
}

#[test]
fn each_workbook_of_fixtures_is_written_with_the_formulas_and_an_other_apps_copy() {
    let (out, to) = formulas();
    assert!(!out.contains("skipped"), "{out}");
    for path in workbooks() {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let ext = path.extension().unwrap().to_string_lossy().into_owned();
        let with = to.path().join(format!("{stem}-formulas.{ext}"));
        let other = to.path().join(format!("{stem}-other-apps.{ext}"));
        assert!(out.contains(&format!("{}\n", with.display())), "{out}");
        assert!(out.contains(&format!("{}\n", other.display())), "{out}");
        let original = std::fs::read(&path).unwrap();
        let written = std::fs::read(&with).unwrap();
        check_formulas(Some((&stem, &original)), &written, &stem);
        check_other_apps(&written, &std::fs::read(&other).unwrap(), &stem);
    }
}

#[test]
fn the_new_workbook_is_written_with_the_formulas_and_an_other_apps_copy() {
    let (out, to) = formulas();
    let new = to.path().join("formulas-new.xlsx");
    let other = to.path().join("formulas-new-other-apps.xlsx");
    assert!(out.contains(&format!("{}\n", new.display())), "{out}");
    assert!(out.contains(&format!("{}\n", other.display())), "{out}");
    let written = std::fs::read(&new).unwrap();
    check_formulas(None, &written, "formulas-new");
    check_other_apps(&written, &std::fs::read(&other).unwrap(), "formulas-new");
}
