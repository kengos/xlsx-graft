//! The workbooks `ops` writes, read back: the entries of each, the dates and
//! the font the sessions give, and the command lines and failures `run`
//! returns an error for.

use crate::ops::session::{first_worksheet, session};
use crate::tests::Refuses;
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package, PartName, ZipArchive, ZipLimits};
use xlsx_graft_spool::TempFiles;
use xlsx_graft_write::{PackageEdit, WriteLimits, write_file_atomically};

/// The repository's `fixtures/` folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn args(words: &[&Path]) -> Vec<OsString> {
    words
        .iter()
        .map(|word| word.as_os_str().to_owned())
        .collect()
}

/// Runs `ops` over `from` into `to`, returning what it printed.
fn ops(from: &Path, to: &Path) -> Result<String, FixturesGenError> {
    let mut out = Vec::new();
    run(&args(&[Path::new("ops"), from, to]), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// The text of the entry `name` of the workbook at `path`, when it has one.
fn entry(path: &Path, name: &str) -> Option<String> {
    let mut diagnostics = Diagnostics::new();
    let bytes = fs::read(path).unwrap();
    let mut archive = ZipArchive::open(Cursor::new(bytes), &ZipLimits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = archive.position(name.as_bytes())?;
    let mut entry = archive
        .open_entry(index, &mut diagnostics)
        .unwrap()
        .unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    Some(text)
}

#[test]
fn run_writes_the_created_workbooks_eight_sessions_of_each_fixture_and_the_replaced_chart_and_pivot_and_prints_each_path()
 {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("made").join("ops");
    let printed = ops(&fixtures(), &to).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines[0], to.join("ops-create.xlsx").to_str().unwrap());
    assert_eq!(lines[1], to.join("ops-create-font.xlsx").to_str().unwrap());
    let sources: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("xlsx" | "xlsm")
            )
        })
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(lines[2], to.join("ops-sheets.xlsx").to_str().unwrap());
    assert_eq!(lines[3], to.join("ops-rows.xlsx").to_str().unwrap());
    assert_eq!(lines[4], to.join("ops-formulas.xlsx").to_str().unwrap());
    assert_eq!(lines[5], to.join("ops-rules.xlsx").to_str().unwrap());
    assert_eq!(lines.len(), 6 + 8 * sources.len() + 2);
    assert_eq!(
        lines[lines.len() - 2],
        to.join("chart-replace.xlsx").to_str().unwrap()
    );
    assert_eq!(
        lines[lines.len() - 1],
        to.join("pivot-ops.xlsx").to_str().unwrap()
    );
    for line in &lines {
        assert!(Path::new(line).is_file(), "{line}");
    }
    assert!(to.join("table-opened.xlsx").is_file());
    assert!(to.join("macro-opened.xlsm").is_file());
    assert!(to.join("table-sheets.xlsx").is_file());
    assert!(to.join("macro-sheets.xlsm").is_file());
    assert!(to.join("table-rows.xlsx").is_file());
    assert!(to.join("macro-rows.xlsm").is_file());
    assert!(to.join("table-layout.xlsx").is_file());
    assert!(to.join("macro-layout.xlsm").is_file());
    assert!(to.join("table-formulas.xlsx").is_file());
    assert!(to.join("macro-formulas.xlsm").is_file());
    assert!(to.join("table-cells.xlsx").is_file());
    assert!(to.join("macro-cells.xlsm").is_file());
    assert!(to.join("table-append.xlsx").is_file());
    assert!(to.join("macro-append.xlsm").is_file());
    assert!(to.join("table-rules.xlsx").is_file());
    assert!(to.join("macro-rules.xlsm").is_file());
    assert!(to.join("chart-replace.xlsx").is_file());
    assert!(to.join("pivot-ops.xlsx").is_file());
}

#[test]
fn the_sheets_workbook_has_the_sheets_the_ops_arrange_and_the_dates_they_give() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("ops-sheets.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let names: Vec<&str> = workbook
        .split("<sheet ")
        .skip(1)
        .map(|sheet| sheet.split('"').nth(1).unwrap())
        .collect();
    assert_eq!(names, ["Hidden", "Summary", "Values"]);
    assert!(workbook.contains(r#"state="hidden""#), "{workbook}");
    assert!(workbook.contains("Values!$A$1"), "{workbook}");
    assert!(!workbook.contains("Local"), "{workbook}");
    let core = entry(&path, "docProps/core.xml").unwrap();
    assert!(core.contains("2026-01-01T00:00:00Z"), "{core}");
}

#[test]
fn an_opened_workbook_gets_a_first_sheet_a_defined_name_and_the_active_tab_on_it() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-sheets.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let first = workbook.split("<sheet ").nth(1).unwrap();
    assert!(first.starts_with(r#"name="Added""#), "{workbook}");
    assert!(workbook.contains("AddedCell"), "{workbook}");
    assert!(workbook.contains("Added!$A$1"), "{workbook}");
    let core = entry(&path, "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn the_created_workbooks_have_the_dates_and_the_font_their_sessions_give() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    for name in ["ops-create.xlsx", "ops-create-font.xlsx"] {
        let core = entry(&dir.path().join(name), "docProps/core.xml").unwrap();
        assert!(core.contains("2026-01-01T00:00:00Z"), "{name}: {core}");
        assert!(core.contains("2026-11-30T12:00:00Z"), "{name}: {core}");
    }
    let plain = entry(&dir.path().join("ops-create.xlsx"), "xl/styles.xml").unwrap();
    assert!(!plain.contains("Yu Gothic"));
    let font = entry(&dir.path().join("ops-create-font.xlsx"), "xl/styles.xml").unwrap();
    assert!(font.contains("Yu Gothic"));
    let sheet = entry(
        &dir.path().join("ops-create-font.xlsx"),
        "xl/worksheets/sheet2.xml",
    )
    .unwrap();
    assert!(sheet.contains(r#"defaultRowHeight="20""#), "{sheet}");
}

#[test]
fn an_opened_workbook_has_its_modified_date_written_anew() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let core = entry(&dir.path().join("table-opened.xlsx"), "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn run_refuses_a_command_line_that_is_not_two_directories() {
    for words in [
        &["ops"][..],
        &["ops", "one"][..],
        &["ops", "a", "b", "c"][..],
    ] {
        let words: Vec<OsString> = words.iter().map(OsString::from).collect();
        let err = run(&words, &mut Vec::new()).unwrap_err();
        assert!(matches!(err, FixturesGenError::Usage));
        assert_eq!(err.exit_status(), 2);
    }
}

#[test]
fn run_returns_an_io_error_when_the_target_folder_is_a_file_or_the_source_is_not_there() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    fs::write(&file, b"x").unwrap();
    let err = ops(&fixtures(), &file.join("inside")).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err}");
    let err = ops(&dir.path().join("none"), dir.path()).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err}");
    assert_eq!(err.exit_status(), 1);
}

#[test]
fn a_workbook_that_is_no_zip_is_an_error_whose_message_holds_the_report_json() {
    let from = tempfile::tempdir().unwrap();
    fs::write(from.path().join("broken.xlsx"), b"not a zip").unwrap();
    let to = tempfile::tempdir().unwrap();
    let err = ops(from.path(), to.path()).unwrap_err();
    let target = to.path().join("broken-opened.xlsx");
    assert!(
        matches!(&err, FixturesGenError::Ops { path, detail } if path == &target && detail.starts_with(r#"{"ok":false"#)),
        "{err}"
    );
    assert_eq!(err.exit_status(), 1);
    assert!(!target.exists());
}

#[test]
fn run_returns_an_output_error_when_writing_a_path_to_the_output_fails() {
    let dir = tempfile::tempdir().unwrap();
    let err = run(
        &args(&[Path::new("ops"), &fixtures(), dir.path()]),
        &mut Refuses,
    )
    .unwrap_err();
    assert!(matches!(err, FixturesGenError::Output(_)));
    assert!(dir.path().join("ops-create.xlsx").exists());
}

#[test]
fn the_rows_workbook_has_the_rows_the_cells_and_the_layout_the_ops_give() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("ops-rows.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let names: Vec<&str> = workbook
        .split("<sheet ")
        .skip(1)
        .map(|sheet| sheet.split('"').nth(1).unwrap())
        .collect();
    assert_eq!(names, ["Rows", "Empty"]);
    let rows = entry(&path, "xl/worksheets/sheet2.xml").unwrap();
    let empty = entry(&path, "xl/worksheets/sheet3.xml").unwrap();
    assert!(empty.contains("<sheetData/>"), "{empty}");
    assert!(rows.contains(r#"<dimension ref="A1:E15"/>"#), "{rows}");
    assert!(
        rows.contains(r#"<row r="3" ht="30" customHeight="1">"#),
        "{rows}"
    );
    assert!(
        rows.contains(r#"<row r="10">"#) && rows.contains(r#"<row r="13">"#),
        "{rows}"
    );
    assert!(rows.contains(r#"<c r="A15""#), "{rows}");
    assert!(rows.contains(r#"<mergeCell ref="G1:H2"/>"#), "{rows}");
    assert!(
        rows.contains(r#"<col min="1" max="2" width="14""#),
        "{rows}"
    );
    assert!(
        rows.contains(r#"<col min="3" max="3" width="12.5""#),
        "{rows}"
    );
    assert!(rows.contains("<pane"), "{rows}");
    assert!(
        rows.contains(r#"<sheetProtection algorithmName="SHA-512""#),
        "{rows}"
    );
    assert!(rows.contains("_x005F"), "{rows}");
    // The string of 32,768 characters is cut by one.
    assert!(
        rows.contains(&format!("<t>{}</t>", "x".repeat(32_767))),
        "{rows}"
    );
    assert!(!rows.contains(&"x".repeat(32_768)));
}

#[test]
fn an_opened_workbook_gets_a_first_sheet_of_rows_and_the_cell_formats_they_use() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-rows.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    let first = workbook.split("<sheet ").nth(1).unwrap();
    assert!(first.starts_with(r#"name="Added""#), "{workbook}");
    let before = entry(&fixtures().join("table.xlsx"), "xl/styles.xml").unwrap();
    let after = entry(&path, "xl/styles.xml").unwrap();
    assert_ne!(before, after);
    assert!(
        after.contains(r##"numFmtId="4""##) || after.contains("#,##0.00"),
        "{after}"
    );
}

#[test]
fn a_workbook_without_a_styles_part_is_given_one_when_its_session_uses_a_style() {
    let dir = tempfile::tempdir().unwrap();
    let stripped = dir.path().join("stripped.xlsx");
    let package = Package::open(
        fs::File::open(fixtures().join("table.xlsx")).unwrap(),
        &Limits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap();
    let mut edit = PackageEdit::new(package);
    edit.remove(&PartName::parse("/xl/styles.xml").unwrap())
        .unwrap();
    write_file_atomically(&stripped, |out| {
        let mut diagnostics = Diagnostics::new();
        let limits = WriteLimits::default();
        let finished = edit.finish(out, &mut TempFiles::new(), &limits, &mut diagnostics);
        finished.map(|written| written.map(drop))
    })
    .unwrap();
    assert_eq!(entry(&stripped, "xl/styles.xml"), None);
    let target = dir.path().join("styled.xlsx");
    session(
        include_str!("ops-rows-opened.ndjson"),
        Some(&stripped),
        &target,
    )
    .unwrap();
    let styles = entry(&target, "xl/styles.xml").unwrap();
    assert!(styles.contains("<b/>"), "{styles}");
    let relationships = entry(&target, "xl/_rels/workbook.xml.rels").unwrap();
    assert!(relationships.contains("styles.xml"), "{relationships}");
}

#[test]
fn an_opened_workbook_has_the_layout_of_its_first_worksheet_changed() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let sheet = |name: &str| entry(&dir.path().join(name), "xl/worksheets/sheet1.xml").unwrap();
    let table = sheet("table-layout.xlsx");
    for expected in [
        r#"<mergeCells count="1"><mergeCell ref="AA1000:AB1001"/></mergeCells>"#,
        r#"<col min="2" max="2" width="20" customWidth="1"/><col min="4" max="4" width="20" customWidth="1"/>"#,
        r#"<row r="1" spans="1:6" ht="30" customHeight="1">"#,
        r#"<row r="500" ht="24" customHeight="1"/>"#,
        r#"<pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/>"#,
        r#"<sheetProtection algorithmName="SHA-512""#,
        r#"spinCount="100""#,
    ] {
        assert!(table.contains(expected), "{expected}: {table}");
    }
    assert!(!table.contains("AD1000"), "{table}");
    // The ranges the sheet merged are kept, and the one the session gave is
    // merged after them.
    let merged = sheet("merged-layout.xlsx");
    assert!(merged.contains(r#"<mergeCells count="3">"#), "{merged}");
    assert!(merged.contains(r#"<mergeCell ref="A1:C1"/>"#), "{merged}");
    assert!(
        merged.contains(r#"<mergeCell ref="AA1000:AB1001"/>"#),
        "{merged}"
    );
    let core = entry(&dir.path().join("table-layout.xlsx"), "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn an_opened_workbook_has_cells_and_cell_formats_written_on_its_first_worksheet() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-cells.xlsx");
    let sheet = entry(&path, "xl/worksheets/sheet1.xml").unwrap();
    let row = &sheet[sheet.find(r#"<row r="2000""#).unwrap()..];
    let row = &row[..row.find("</row>").unwrap()];
    assert_eq!(
        row,
        concat!(
            r#"<row r="2000"><c r="AA2000"><v>1</v></c><c r="AB2000" s="1"><v>2</v></c>"#,
            r#"<c r="AC2000" s="3"/>"#,
            r#"<c r="AD2000" s="1" t="inlineStr"><is><t>x</t></is></c><c r="AE2000"/>"#,
            r#"<c r="AF2000"><f>SUM(AA2000:AB2000)</f></c>"#,
        )
    );
    let book = entry(&path, "xl/workbook.xml").unwrap();
    assert!(book.contains(r#"fullCalcOnLoad="1""#), "{book}");
    let core = entry(&path, "docProps/core.xml").unwrap();
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
}

#[test]
fn the_first_worksheet_is_found_by_its_name_and_a_workbook_that_cannot_be_read_has_none() {
    assert_eq!(first_worksheet(&fixtures().join("table.xlsx")), "Data");
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.xlsx");
    fs::write(&broken, b"not a zip").unwrap();
    assert_eq!(first_worksheet(&broken), "");
    assert_eq!(first_worksheet(&dir.path().join("none.xlsx")), "");
}

#[test]
fn the_formulas_workbook_has_its_formulas_with_results_and_asks_to_be_calculated() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("ops-formulas.xlsx");
    let sheet = entry(&path, "xl/worksheets/sheet2.xml").unwrap();
    for expected in [
        r#"<f>SUM(A1:C1)</f><v>6</v>"#,
        r#"<f>A3&amp;B3</f><v>ab</v>"#,
        r#"<f>ISNUMBER(A3)</f><v>0</v>"#,
        r#"<f t="array" ref="F4:F6">TRANSPOSE(A1:C1)</f><v>1</v>"#,
        r#"<c r="H4" cm="1"><f t="array" ref="H4">_xlfn.SEQUENCE(3)</f></c>"#,
    ] {
        assert!(sheet.contains(expected), "{expected}: {sheet}");
    }
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    assert!(
        workbook.contains(r#"<calcPr fullCalcOnLoad="1"/>"#),
        "{workbook}"
    );
    let metadata = entry(&path, "xl/metadata.xml").unwrap();
    assert!(metadata.contains("XLDAPR"), "{metadata}");
}

#[test]
fn an_opened_workbook_is_calculated_when_opened_and_loses_the_cached_values_of_its_formulas() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("formulas-formulas.xlsx");
    let workbook = entry(&path, "xl/workbook.xml").unwrap();
    assert!(workbook.contains(r#"fullCalcOnLoad="1""#), "{workbook}");
    let app = entry(&path, "docProps/app.xml").unwrap();
    assert!(
        app.contains("<Application>xlsx-graft</Application>"),
        "{app}"
    );
    let first = workbook.split("<sheet ").nth(1).unwrap();
    assert!(first.starts_with(r#"name="Formulas""#), "{workbook}");
    let parts = |path: &Path| -> Vec<String> {
        (1..=9)
            .filter_map(|n| entry(path, &format!("xl/worksheets/sheet{n}.xml")))
            .collect()
    };
    let written = parts(&path);
    let added = written
        .iter()
        .find(|sheet| sheet.contains("<f>SUM(A1:C1)</f>"));
    let added = added.unwrap();
    assert!(!added.contains("</f><v>"), "{added}");
    let before = parts(&fixtures().join("formulas.xlsx"));
    assert!(before.iter().any(|sheet| sheet.contains("</f><v>")));
    assert!(written.iter().all(|sheet| !sheet.contains("</f><v>")));
}

#[test]
fn an_opened_workbook_has_rows_appended_after_the_cells_and_the_merge_that_cleared_values() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-append.xlsx");
    let sheet = entry(&path, "xl/worksheets/sheet1.xml").unwrap();
    let tail = &sheet[sheet.find(r#"<row r="1000""#).unwrap()..];
    let tail = &tail[..tail.find("</sheetData>").unwrap()];
    assert_eq!(
        tail,
        concat!(
            r#"<row r="1000"><c r="AA1000"><v>1</v></c></row>"#,
            r#"<row r="1001"><c r="AB1001"/></row>"#,
            r#"<row r="1002"><c r="A1002" t="inlineStr"><is><t>appended</t></is></c>"#,
            r#"<c r="B1002"><v>1.5</v></c></row>"#,
            r#"<row r="1003"><c r="A1003" t="inlineStr"><is><t>after</t></is></c>"#,
            r#"<c r="B1003" t="inlineStr"><is><t>two</t></is></c></row>"#,
            r#"<row r="1004" ht="24" customHeight="1"><c r="A1004" t="inlineStr"><is><t>more</t></is></c>"#,
            r#"<c r="B1004" t="b"><v>1</v></c></row>"#,
        )
    );
    let book = entry(&path, "xl/workbook.xml").unwrap();
    assert!(book.contains(r#"fullCalcOnLoad="1""#), "{book}");
}

#[test]
fn the_chart_workbook_has_the_rows_of_its_first_worksheet_replaced() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("chart-replace.xlsx");
    let sheet = entry(&path, "xl/worksheets/sheet1.xml").unwrap();
    let data = &sheet[sheet.find("<sheetData>").unwrap()..];
    let data = &data[..data.find("</sheetData>").unwrap()];
    assert_eq!(
        data,
        concat!(
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c>"#,
            r#"<c r="B1" t="inlineStr"><is><t>Price</t></is></c></row>"#,
            r#"<row r="2"><c r="A2" t="inlineStr"><is><t>a</t></is></c><c r="B2"><v>1.5</v></c></row>"#,
            r#"<row r="3" ht="24" customHeight="1"><c r="A3" t="inlineStr"><is><t>b</t></is></c>"#,
            r#"<c r="B3"><v>2.25</v></c></row>"#,
            r#"<row r="4"><c r="A4" t="inlineStr"><is><t>c</t></is></c></row>"#,
        )
    );
    assert!(entry(&path, "xl/charts/chart1.xml").is_some());
}

#[test]
fn the_pivot_workbook_has_the_table_body_written_the_header_styled_and_its_cache_refreshed() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("pivot-ops.xlsx");
    let sheet = entry(&path, "xl/worksheets/sheet2.xml").unwrap();
    let data = &sheet[sheet.find("<sheetData>").unwrap()..];
    let data = &data[..data.find("</sheetData>").unwrap()];
    assert_eq!(
        data,
        concat!(
            r#"<sheetData><row r="1"><c r="A1" s="1" t="s"><v>0</v></c>"#,
            r#"<c r="B1" s="5" t="s"><v>1</v></c><c r="C1" s="1" t="s"><v>2</v></c></row>"#,
            r#"<row r="2"><c r="A2" t="s"><v>3</v></c><c r="B2"><v>200</v></c>"#,
            r#"<c r="C2"><v>10</v></c></row>"#,
            r#"<row r="3"><c r="A3" t="s"><v>4</v></c><c r="B3"><v>300</v></c>"#,
            r#"<c r="C3"><v>20</v></c></row>"#,
            r#"<row r="4"><c r="A4" t="s"><v>3</v></c><c r="B4"><v>500</v></c>"#,
            r#"<c r="C4"><v>30</v></c></row>"#,
            r#"<row r="5"><c r="A5" t="s"><v>5</v></c><c r="B5"><v>100</v></c>"#,
            r#"<c r="C5"><v>40</v></c></row>"#,
        )
    );
    let cache = entry(&path, "xl/pivotCache/pivotCacheDefinition1.xml").unwrap();
    let root = &cache[cache.find("<pivotCacheDefinition").unwrap()..];
    let root = &root[..root.find('>').unwrap()];
    assert_eq!(
        root,
        concat!(
            r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="xr" "#,
            r#"xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" r:id="rId1" "#,
            r#"refreshedDate="46335.395979050925" createdVersion="8" refreshedVersion="8" "#,
            r#"minRefreshableVersion="3" recordCount="4" "#,
            r#"xr:uid="{5D97A224-0613-0342-B161-8440B44FBC18}" refreshOnLoad="1""#,
        )
    );
}

#[test]
fn a_protection_with_a_password_and_no_salt_is_written_with_a_salt_of_16_zero_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("protected.xlsx");
    let ops = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"A\"}\n",
        "{\"op\":\"protectSheet\",\"sheet\":\"A\",\"password\":\"secret\"}\n",
        "{\"op\":\"save\"}\n",
    );
    session(ops, None, &target).unwrap();
    let sheet = entry(&target, "xl/worksheets/sheet2.xml").unwrap();
    assert!(
        sheet.contains("saltValue=\"AAAAAAAAAAAAAAAAAAAAAA==\""),
        "{sheet}"
    );
}

/// The `dataValidations` element and the `extLst` element of the worksheet
/// part `part` of the workbook at `path`, without what is between them.
fn validations(path: &Path, part: &str) -> String {
    let sheet = entry(path, part).unwrap();
    let element = |name: &str| {
        let from = sheet.find(&format!("<{name}")).unwrap();
        let end = format!("</{name}>");
        let to = sheet[from..].find(&end).unwrap() + from + end.len();
        &sheet[from..to]
    };
    format!("{}{}", element("dataValidations"), element("extLst"))
}

#[test]
fn the_rules_workbook_has_a_data_validation_of_each_type_with_those_that_name_a_sheet_in_x14() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("ops-rules.xlsx");
    let plain = concat!(
        r#"<dataValidations count="10">"#,
        r#"<dataValidation type="whole" allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="Quantity" error="Enter 1 to 10" promptTitle="Quantity" prompt="A whole number from 1 to 10" sqref="B2"><formula1>1</formula1><formula2>10</formula2></dataValidation>"#,
        r#"<dataValidation type="decimal" errorStyle="warning" operator="greaterThanOrEqual" showErrorMessage="1" error="Below 0" sqref="B3"><formula1>0</formula1></dataValidation>"#,
        r#"<dataValidation type="date" errorStyle="information" operator="greaterThan" allowBlank="1" showErrorMessage="1" error="Not after 2026-01-01" sqref="B4"><formula1>46023</formula1></dataValidation>"#,
        r#"<dataValidation type="time" allowBlank="1" sqref="B5"><formula1>0.375</formula1><formula2>0.7083333333333334</formula2></dataValidation>"#,
        r#"<dataValidation type="textLength" operator="lessThanOrEqual" allowBlank="1" showErrorMessage="1" sqref="B6"><formula1>20</formula1></dataValidation>"#,
        r#"<dataValidation type="list" allowBlank="1" showErrorMessage="1" sqref="B7"><formula1>"Open,Shipped,Closed"</formula1></dataValidation>"#,
        r#"<dataValidation type="list" allowBlank="1" showErrorMessage="1" sqref="B8"><formula1>"a, "</formula1></dataValidation>"#,
        r#"<dataValidation type="list" allowBlank="1" showDropDown="1" showErrorMessage="1" sqref="B9"><formula1>" lead,trail "</formula1></dataValidation>"#,
        r#"<dataValidation type="custom" allowBlank="1" showErrorMessage="1" sqref="B12"><formula1>LEN(B12)&lt;5</formula1></dataValidation>"#,
        r#"<dataValidation type="date" allowBlank="1" showErrorMessage="1" sqref="B14"><formula1>46023</formula1><formula2>46387.75</formula2></dataValidation>"#,
        r#"</dataValidations>"#,
    );
    let extension = concat!(
        r#"<extLst><ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#,
        r#"<x14:dataValidations count="6">"#,
        r#"<x14:dataValidation type="list" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>'Status Lists'!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>B10</xm:sqref></x14:dataValidation>"#,
        r#"<x14:dataValidation type="list" allowBlank="1" showDropDown="1" showErrorMessage="1"><x14:formula1><xm:f>'Q1 Data'!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>B11</xm:sqref></x14:dataValidation>"#,
        r#"<x14:dataValidation type="custom" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>COUNTIF('Status Lists'!$A$1:$A$3,'Input Rules'!B13)&gt;0</xm:f></x14:formula1><xm:sqref>B13</xm:sqref></x14:dataValidation>"#,
        r#"<x14:dataValidation type="whole" operator="lessThanOrEqual" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>'Status Lists'!$B$1</xm:f></x14:formula1><xm:sqref>B15</xm:sqref></x14:dataValidation>"#,
        r#"<x14:dataValidation type="list" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>#REF!</xm:f></x14:formula1><xm:sqref>B16</xm:sqref></x14:dataValidation>"#,
        r#"<x14:dataValidation type="custom" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>COUNTIF(#REF!,'Input Rules'!B17)&gt;0</xm:f></x14:formula1><xm:sqref>B17</xm:sqref></x14:dataValidation>"#,
        r#"</x14:dataValidations></ext></extLst>"#,
    );
    assert_eq!(
        validations(&path, "xl/worksheets/sheet2.xml"),
        format!("{plain}{extension}")
    );
}

#[test]
fn an_opened_workbook_has_data_validations_added_to_its_first_worksheet_and_one_removed() {
    let dir = tempfile::tempdir().unwrap();
    ops(&fixtures(), dir.path()).unwrap();
    let path = dir.path().join("table-rules.xlsx");
    assert_eq!(
        validations(&path, "xl/worksheets/sheet1.xml"),
        concat!(
            r#"<dataValidations count="1"><dataValidation type="whole" allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="Quantity" error="Enter 1 to 10" promptTitle="Quantity" prompt="A whole number from 1 to 10" sqref="AA2000"><formula1>1</formula1><formula2>10</formula2></dataValidation></dataValidations>"#,
            r#"<extLst><ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#,
            r#"<x14:dataValidations count="1"><x14:dataValidation type="list" errorStyle="warning" allowBlank="1" showInputMessage="1" showErrorMessage="1" error="Not a status" prompt="Pick a status"><x14:formula1><xm:f>RuleLists!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>AB2000</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>"#,
        )
    );
}
