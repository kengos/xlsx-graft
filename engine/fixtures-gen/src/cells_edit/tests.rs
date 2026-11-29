//! `cells-edit` over small workbooks: what it writes into the first sheet,
//! which cells it leaves alone, what it prints for an edit the engine refuses,
//! and the workbooks and folders it skips or refuses.

use super::scan::{WANTED, overlap};
use super::sheet::{FAR, MERGES};
use crate::{FixturesGenError, run};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::{DeflateWriter, ZipWriter};

pub(super) const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub(super) const TYPES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The parts of a workbook of one sheet, `Sheet 1`, whose part is `kind` and
/// whose text is `xml`, with `book_pr` in its workbook part.
fn parts(kind: &str, xml: &str, book_pr: &str) -> Vec<(String, String)> {
    let types = concat!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/></Types>"#,
    );
    let main = format!(
        r#"<Relationship Id="rId1" Type="{TYPES}/officeDocument" Target="xl/workbook.xml"/>"#
    );
    let sheet = format!(
        r#"<Relationship Id="rId1" Type="{TYPES}/{kind}" Target="worksheets/sheet1.xml"/>"#
    );
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{TYPES}">{book_pr}<sheets><sheet name="Sheet 1" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    vec![
        ("[Content_Types].xml".to_owned(), types.to_owned()),
        (
            "_rels/.rels".to_owned(),
            format!(r#"<Relationships xmlns="{RELS}">{main}</Relationships>"#),
        ),
        ("xl/workbook.xml".to_owned(), book),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!(r#"<Relationships xmlns="{RELS}">{sheet}</Relationships>"#),
        ),
        ("xl/worksheets/sheet1.xml".to_owned(), xml.to_owned()),
    ]
}

/// A worksheet of the main namespace around `body`.
fn worksheet(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}">{body}</worksheet>"#)
}

/// The zip that holds `parts`.
pub(super) fn zip(parts: &[(String, String)]) -> Vec<u8> {
    let mut spools = MemorySpools;
    let mut zip = ZipWriter::new(Vec::new());
    for (name, xml) in parts {
        let mut content = DeflateWriter::new(&mut spools, 1 << 20);
        content.write_all(xml.as_bytes()).unwrap();
        let content = content.finish().unwrap();
        zip.write_deflated(name.as_bytes(), content).unwrap();
    }
    zip.finish().unwrap()
}

pub(super) fn cells_edit(
    from: &Path,
    to: &Path,
    out: &mut dyn Write,
) -> Result<(), FixturesGenError> {
    let args: Vec<OsString> = vec!["cells-edit".into(), from.into(), to.into()];
    run(&args, out)
}

/// What `cells-edit` prints and where it writes, for a folder holding
/// `book.xlsx` of `parts`.
fn edited(parts: &[(String, String)]) -> (String, tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("book.xlsx"), zip(parts)).unwrap();
    let to = dir.path().join("to");
    let mut out = Vec::new();
    cells_edit(&from, &to, &mut out).unwrap();
    (String::from_utf8(out).unwrap(), dir, to.join("book.xlsx"))
}

/// [`edited`] for a workbook of one worksheet whose text is `body`.
fn of(body: &str) -> (String, String) {
    let (out, _dir, path) = edited(&parts("worksheet", &worksheet(body), ""));
    (out, part_text(&path, "/xl/worksheets/sheet1.xml"))
}

/// The text of the part `name` of the workbook at `path`.
pub(super) fn part_text(path: &Path, name: &str) -> String {
    let file = std::fs::File::open(path).unwrap();
    let mut diagnostics = Diagnostics::new();
    let mut package = Package::open(file, &Limits::default(), &mut diagnostics)
        .unwrap()
        .unwrap();
    let index = (package.parts().iter())
        .position(|part| part.name().as_str() == name)
        .unwrap();
    let limit = xlsx_graft_diagnostics::Limit::default_of(1 << 28);
    let text = package
        .read_xml_part(index, limit, &mut diagnostics)
        .unwrap()
        .unwrap();
    String::from_utf8(text).unwrap()
}

/// A sheet whose row 1 has the value cells A1 to H1 (a number each), and
/// whose row 5 has the cells E5 and F5.
fn full() -> String {
    let row: String = ('A'..='H')
        .map(|column| format!(r#"<c r="{column}1" s="2"><v>1</v></c>"#))
        .collect();
    format!(
        r#"<dimension ref="A1:H5"/><sheetData><row r="1">{row}</row><row r="5"><c r="E5"><v>5</v></c><c r="F5" t="s"><v>0</v></c></row></sheetData>"#
    )
}

#[test]
fn the_first_five_value_cells_are_written_over_and_the_sixth_loses_its_format() {
    let (out, text) = of(&full());
    assert_eq!(out.lines().count(), 1, "{out}");
    for wanted in [
        r#"<c r="A1" s="2"><v>2.5</v></c>"#,
        r#"<c r="B1" s="2" t="inlineStr"><is><t>graft</t></is></c>"#,
        r#"<c r="C1" s="2"><v>45292</v></c>"#,
        r#"<c r="D1" s="2" t="b"><v>1</v></c>"#,
        r#"<c r="E1" s="2" t="e"><v>#DIV/0!</v></c>"#,
        r#"<c r="G1" s="2"><v>1</v></c>"#,
    ] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
    // The sixth has the cell format 0: no `s`.
    assert!(text.contains(r#"<c r="F1"><v>1</v></c>"#), "{text}");
}

#[test]
fn cells_the_sheet_lacks_a_row_height_and_a_cell_in_its_row_are_written() {
    let (_, text) = of(&full());
    for wanted in [
        r#"<c r="AA2000"><v>1.5</v></c>"#,
        r#"<c r="AB2000" t="inlineStr"><is><t>text</t></is></c>"#,
        r#"<c r="AC2000" t="b"><v>1</v></c>"#,
        r#"<c r="AD2000" t="e"><v>#DIV/0!</v></c>"#,
        r#"<c r="AE2000"><v>45292</v></c>"#,
        r#"<row r="500" ht="24" customHeight="1"><c r="AA500"><v>500</v></c></row>"#,
    ] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
    assert_eq!(FAR, ["AA2000", "AB2000", "AC2000", "AD2000", "AE2000"]);
}

#[test]
fn a_range_is_merged_and_its_cell_written_to_is_cleared() {
    let (out, text) = of(&full());
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(
        text.contains(r#"<mergeCell ref="AA1000:AB1001"/>"#),
        "{text}"
    );
    assert!(text.contains(r#"<c r="AB1000"/>"#), "{text}");
    assert!(!text.contains("hidden"), "{text}");
    assert_eq!(MERGES[0], ("AA1000:AB1001", "AB1000"));
}

#[test]
fn rows_are_appended_two_rows_after_the_last_row_and_the_dimension_holds_them() {
    let (_, text) = of(&full());
    let appended = concat!(
        r#"<row r="2002"><c r="A2002"><v>3.5</v></c></row>"#,
        r#"<row r="2003"><c r="A2003" t="inlineStr"><is><t>appended</t></is></c></row>"#,
        r#"<row r="2004"><c r="A2004"><v>45292</v></c></row></sheetData>"#,
    );
    assert!(text.contains(appended), "{text}");
    assert!(text.contains(r#"<dimension ref="A1:AE2004"/>"#), "{text}");
}

#[test]
fn the_date_is_counted_in_the_date_system_of_the_workbook() {
    let book_pr = r#"<workbookPr date1904="1"/>"#;
    let (_out, _dir, path) = edited(&parts("worksheet", &worksheet(&full()), book_pr));
    let text = part_text(&path, "/xl/worksheets/sheet1.xml");
    assert!(
        text.contains(r#"<c r="C1" s="2"><v>43830</v></c>"#),
        "{text}"
    );
    assert!(text.contains(r#"<c r="A2004"><v>43830</v></c>"#), "{text}");
}

#[test]
fn a_cell_that_holds_a_formula_or_is_in_the_range_of_one_is_not_written_over() {
    let body = concat!(
        r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:B2">1</f><v>1</v></c>"#,
        r#"<c r="B1"><v>2</v></c><c r="C1"><f>1</f><v>3</v></c>"#,
        r#"<c r="D1"><f t="dataTable" ref="D1:E2" dt2D="1" r1="A1" r2="A2"/><v>4</v></c>"#,
        r#"<c r="E1"><v>5</v></c><c r="F1"><v>6</v></c></row>"#,
        r#"<row r="2"><c r="A2"><v>7</v></c><c r="B2"><v>7</v></c></row></sheetData>"#,
    );
    let (out, text) = of(body);
    // F1 is the one cell that holds a value, no formula, and is not in the
    // range of the array formula or the data table: the one written over.
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(text.contains(r#"<c r="F1"><v>2.5</v></c>"#), "{text}");
    for kept in [
        r#"<c r="A1"><f t="array" ref="A1:B2">1</f><v>1</v></c>"#,
        r#"<c r="B1"><v>2</v></c>"#,
        r#"<c r="C1"><f>1</f><v>3</v></c>"#,
        r#"<c r="E1"><v>5</v></c>"#,
        r#"<c r="A2"><v>7</v></c>"#,
    ] {
        assert!(text.contains(kept), "{kept}: {text}");
    }
}

#[test]
fn fewer_than_five_cells_to_write_over_is_printed_and_a1_gets_the_format() {
    let body = r#"<sheetData><row r="1"><c r="A1" s="3"><f>1</f><v>1</v></c><c r="B1" s="3"><v>1</v></c></row></sheetData>"#;
    let (out, text) = of(body);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[1].starts_with("  wrote values over 1 cells of the sheet, not 5: "),
        "{out}"
    );
    assert!(text.contains(r#"<c r="B1" s="3"><v>2.5</v></c>"#), "{text}");
    // A1 holds a formula: its format is the one written, the formula stays.
    assert!(text.contains(r#"<c r="A1"><f>1</f><v>1</v></c>"#), "{text}");
    assert_eq!(WANTED, 6);
}

#[test]
fn the_merged_ranges_of_the_sheet_are_cleared_unless_they_hold_a_formula_or_a_cell_written() {
    let row: String = ('A'..='G')
        .map(|column| format!(r#"<c r="{column}1"><v>1</v></c>"#))
        .collect();
    let body = format!(
        r#"<sheetData><row r="1">{row}<c r="J1"><v>8</v></c><c r="K1"><v>9</v></c></row><row r="4"><c r="H4"><v>1</v></c><c r="I4"><f>1</f><v>1</v></c></row><row r="5"><c r="E5"><v>5</v></c><c r="F5"><v>6</v></c></row></sheetData><mergeCells count="4"><mergeCell ref="E5:F6"/><mergeCell ref="H4:I5"/><mergeCell ref="J1:K2"/><mergeCell ref="A1:B2"/></mergeCells>"#
    );
    let (_, text) = of(&body);
    // E5:F6 holds no formula and no cell written: F5 is cleared, E5 is the
    // top-left cell. J1:K2 likewise: K1 is cleared.
    assert!(text.contains(r#"<c r="F5"/>"#), "{text}");
    assert!(text.contains(r#"<c r="E5"><v>5</v></c>"#), "{text}");
    assert!(text.contains(r#"<c r="K1"/>"#), "{text}");
    assert!(text.contains(r#"<c r="J1"><v>8</v></c>"#), "{text}");
    // H4:I5 holds a formula, A1:B2 cells written over: they are not cleared.
    assert!(text.contains(r#"<c r="I4"><f>1</f><v>1</v></c>"#), "{text}");
    assert!(
        text.contains(r#"<c r="B1" t="inlineStr"><is><t>graft</t></is></c>"#),
        "{text}"
    );
}

#[test]
fn a_merged_range_over_the_range_of_an_array_formula_is_not_cleared() {
    let body = concat!(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>1</v></c><c r="C1"><v>1</v></c>"#,
        r#"<c r="D1"><v>1</v></c><c r="E1"><v>1</v></c><c r="F1"><v>1</v></c></row>"#,
        r#"<row r="7"><c r="H7"><f t="array" ref="H7:I8">1</f><v>1</v></c><c r="I7"><v>2</v></c></row></sheetData>"#,
        r#"<mergeCells count="1"><mergeCell ref="H7:I8"/></mergeCells>"#,
    );
    // Clearing I7 would be refused by the engine, so the workbook is written
    // only if the range is left alone.
    let (out, text) = of(body);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(text.contains(r#"<c r="I7"><v>2</v></c>"#), "{text}");
}

#[test]
fn the_second_range_is_merged_when_the_first_is_refused_and_printed() {
    let body = r#"<mergeCells count="1"><mergeCell ref="AB1001:AC1002"/></mergeCells>"#;
    let (out, text) = of(body);
    let lines: Vec<&str> = out.lines().collect();
    // The first line is the path and the second the sheet having no cell to
    // write over.
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[2].starts_with("  merged AD3000:AE3001, not AA1000:AB1001 ("),
        "{out}"
    );
    assert!(text.contains(r#"ref="AD3000:AE3001""#), "{text}");
    assert!(text.contains(r#"<c r="AE3000"/>"#), "{text}");
}

#[test]
fn no_merge_is_made_when_both_ranges_are_refused() {
    let body = concat!(
        r#"<mergeCells count="2"><mergeCell ref="AA1000:AA1001"/>"#,
        r#"<mergeCell ref="AD3000:AD3001"/></mergeCells>"#,
    );
    let (out, text) = of(body);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[2].starts_with("  merged no range: AA1000:AB1001 ("),
        "{out}"
    );
    assert!(lines[2].contains(", AD3000:AE3001 ("), "{out}");
    assert!(text.contains(r#"count="2""#), "{text}");
}

#[test]
fn a_sheet_with_no_sheetdata_gets_one_with_the_cells_and_the_appended_rows() {
    let (_, text) = of("<pageMargins/>");
    assert!(text.contains(r#"<row r="2002">"#), "{text}");
    assert!(text.contains(r#"<c r="A1"/>"#), "{text}");
}

#[test]
fn a_first_sheet_that_is_not_a_worksheet_is_not_edited_and_the_workbook_is_still_written() {
    let chart = format!(r#"<chartsheet xmlns="{NS}"/>"#);
    let (out, _dir, result) = edited(&parts("chartsheet", &chart, ""));
    let note = "  did not edit the first sheet: it is not a worksheet\n";
    assert_eq!(out, format!("{}\n{note}", result.display()));
    let text = part_text(&result, "/xl/worksheets/sheet1.xml");
    assert!(text.contains("chartsheet"), "{text}");
}

#[test]
fn a_first_sheet_that_cannot_be_read_is_not_edited_and_the_workbook_is_still_written() {
    let broken = format!(r#"<worksheet xmlns="{NS}"><sheetData></worksheet>"#);
    let (out, _dir, _) = edited(&parts("worksheet", &broken, ""));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[1].starts_with("  did not edit the first sheet: the diagnostics are "),
        "{out}"
    );
}

#[test]
fn a_workbook_with_no_sheet_is_written_with_a_note_that_it_is_not_a_worksheet() {
    let mut book = parts("worksheet", &worksheet(""), "");
    book[2].1 = format!(r#"<workbook xmlns="{NS}"><sheets/></workbook>"#);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("book.xlsx"), zip(&book)).unwrap();
    let mut out = Vec::new();
    cells_edit(dir.path(), &dir.path().join("to"), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("it is not a worksheet"), "{out}");
}

#[test]
fn a_dimension_after_sheetdata_that_needs_widening_skips_the_workbook() {
    let body = r#"<sheetData/><dimension ref="A1"/>"#;
    let (out, _dir, _result) = edited(&parts("worksheet", &worksheet(body), ""));
    assert!(out.starts_with("skipped "), "{out}");
    assert!(
        out.contains("book.xlsx: the diagnostics are xml_schema_invalid"),
        "{out}"
    );
}

#[test]
fn a_workbook_it_cannot_read_is_skipped_and_the_next_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("a.xlsx"), b"not a zip").unwrap();
    std::fs::write(
        from.join("b.xlsx"),
        zip(&parts("worksheet", &worksheet(""), "")),
    )
    .unwrap();
    std::fs::create_dir(from.join("c.xlsx")).unwrap();
    let to = dir.path().join("to");
    let mut out = Vec::new();
    cells_edit(&from, &to, &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.lines().next().unwrap().starts_with("skipped "), "{out}");
    assert!(to.join("b.xlsx").exists() && !to.join("a.xlsx").exists());
    assert!(out.contains("c.xlsx: "), "{out}");
}

#[test]
fn a_workbook_that_cannot_be_written_to_its_place_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(
        from.join("book.xlsx"),
        zip(&parts("worksheet", &worksheet(""), "")),
    )
    .unwrap();
    let to = dir.path().join("to");
    // A folder is where the workbook is to be written.
    std::fs::create_dir_all(to.join("book.xlsx")).unwrap();
    let mut out = Vec::new();
    cells_edit(&from, &to, &mut out).unwrap();
    assert!(String::from_utf8(out).unwrap().starts_with("skipped "));
}

#[test]
fn cells_edit_refuses_a_command_line_that_is_not_two_directories() {
    for words in [
        &["cells-edit"][..],
        &["cells-edit", "a"],
        &["cells-edit", "a", "b", "c"],
    ] {
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        let err = run(&args, &mut Vec::new()).unwrap_err();
        assert!(matches!(err, FixturesGenError::Usage));
    }
}

#[test]
fn cells_edit_returns_an_io_error_for_a_folder_it_cannot_read_or_write_to() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let err = cells_edit(&missing, &dir.path().join("to"), &mut Vec::new()).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err:?}");
    let file = dir.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let err = cells_edit(dir.path(), &file, &mut Vec::new()).unwrap_err();
    assert!(matches!(err, FixturesGenError::Io { .. }), "{err:?}");
}

/// A writer that fails.
struct Failing;

impl Write for Failing {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn cells_edit_returns_an_output_error_when_a_line_cannot_be_printed() {
    let dir = tempfile::tempdir().unwrap();
    let book = zip(&parts("worksheet", &worksheet(""), ""));
    std::fs::write(dir.path().join("book.xlsx"), book).unwrap();
    let err = cells_edit(dir.path(), &dir.path().join("to"), &mut Failing).unwrap_err();
    assert!(matches!(err, FixturesGenError::Output(_)), "{err:?}");
}

#[test]
fn overlap_is_true_for_ranges_that_share_a_cell_and_false_for_ranges_that_touch() {
    let r = |text: &str| CellRange::parse(text).unwrap();
    assert!(overlap(r("A1:B2"), r("B2:C3")));
    assert!(overlap(r("A1:C3"), r("B2")));
    assert!(!overlap(r("A1:B2"), r("C1:D2")));
    assert!(!overlap(r("A1:B2"), r("A3:B4")));
    assert!(!overlap(r("C3:D4"), r("A1:B2")));
}

#[test]
fn a_value_or_a_formula_in_an_element_below_the_cell_does_not_make_it_one_or_the_other() {
    // B1 has a `v` only inside another element; C1 has a `v` before its `f`,
    // so it holds a formula; D1 has an `f` only inside another element.
    let body = concat!(
        r#"<sheetData><row r="1"><c r="A1"><x><v>1</v></x></c><c r="B1"><x><is/></x></c>"#,
        r#"<c r="C1"><v>3</v><f>1</f></c><c r="D1"><x><f>1</f></x><v>4</v></c></row></sheetData>"#,
    );
    let (out, text) = of(body);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(out.contains("wrote values over 1 cells"), "{out}");
    assert!(!text.contains("<x><f>"), "{text}");
    assert!(text.contains(r#"<c r="D1"><v>2.5</v></c>"#), "{text}");
    assert!(text.contains(r#"<c r="C1"><v>3</v><f>1</f></c>"#), "{text}");
}

#[test]
fn exactly_five_cells_to_write_over_print_nothing() {
    let five: String = ('A'..='E')
        .map(|column| format!(r#"<c r="{column}1"><v>1</v></c>"#))
        .collect();
    let body = format!(r#"<sheetData><row r="1">{five}</row></sheetData>"#);
    let (out, _) = of(&body);
    assert_eq!(out.lines().count(), 1, "{out}");
}

#[test]
fn the_eighth_value_cell_in_a_merged_range_is_cleared() {
    // Eight cells hold a value: the merged range G2:H3 holds the seventh (G2,
    // its top-left cell) and the eighth (H2), neither of which is one of the
    // six cells written, so the value of H2 is cleared.
    let six: String = ('A'..='F')
        .map(|column| format!(r#"<c r="{column}1"><v>1</v></c>"#))
        .collect();
    let body = format!(
        r#"<sheetData><row r="1">{six}</row><row r="2"><c r="G2"><v>7</v></c><c r="H2"><v>8</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="G2:H3"/></mergeCells>"#
    );
    let (_, text) = of(&body);
    assert!(
        text.contains(r#"<c r="G2"><v>7</v></c><c r="H2"/>"#),
        "{text}"
    );
}

/// [`of`] for a workbook whose sheet has the relationships `rels` (the
/// `Relationship` elements) and the parts `extra` (name and text).
fn of_related(body: &str, rels: &str, extra: &[(&str, &str)]) -> (String, String) {
    let rels = format!(r#"<Relationships xmlns="{RELS}">{rels}</Relationships>"#);
    of_rels_part(body, &rels, extra)
}

/// [`of_related`] with the text of the Relationships part itself.
fn of_rels_part(body: &str, rels: &str, extra: &[(&str, &str)]) -> (String, String) {
    let mut book = parts("worksheet", &worksheet(body), "");
    let rels = rels.to_owned();
    book.push(("xl/worksheets/_rels/sheet1.xml.rels".to_owned(), rels));
    for (name, text) in extra {
        book.push(((*name).to_owned(), (*text).to_owned()));
    }
    let (out, _dir, path) = edited(&book);
    (out, part_text(&path, "/xl/worksheets/sheet1.xml"))
}

/// A `Relationship` of `kind` (a type under the relationships namespace of
/// the package) to the part `target`.
fn relationship(id: u32, kind: &str, target: &str) -> String {
    format!(r#"<Relationship Id="rId{id}" Type="{TYPES}/{kind}" Target="{target}"/>"#)
}

/// A table part whose `ref` is `range`.
fn table(range: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><table xmlns="{NS}" id="1" name="T" displayName="T" ref="{range}"/>"#
    )
}

/// A sheet of two rows, 1 and 2, of the cells A to F, whose values are all
/// numbers.
fn two_rows() -> String {
    let row = |n: u32| -> String {
        ('A'..='F')
            .map(|column| format!(r#"<c r="{column}{n}"><v>{n}</v></c>"#))
            .collect()
    };
    format!(
        r#"<sheetData><row r="1">{}</row><row r="2">{}</row></sheetData>"#,
        row(1),
        row(2)
    )
}

#[test]
fn no_cell_in_the_range_of_a_table_is_written_over_header_row_or_not() {
    let rels = relationship(1, "table", "../tables/table1.xml");
    let table = table("A1:C3");
    let (out, text) = of_related(&two_rows(), &rels, &[("xl/tables/table1.xml", &table)]);
    assert_eq!(out.lines().count(), 1, "{out}");
    for kept in [
        r#"<c r="A1"><v>1</v></c>"#,
        r#"<c r="B1"><v>1</v></c>"#,
        r#"<c r="C1"><v>1</v></c>"#,
        r#"<c r="A2"><v>2</v></c>"#,
        r#"<c r="C2"><v>2</v></c>"#,
    ] {
        assert!(text.contains(kept), "{kept}: {text}");
    }
    // The first cells outside the table are written over.
    assert!(text.contains(r#"<c r="D1"><v>2.5</v></c>"#), "{text}");
    assert!(
        text.contains(r#"<c r="E1" t="inlineStr"><is><t>graft</t></is></c>"#),
        "{text}"
    );
    assert!(
        text.contains(r#"<c r="E2" t="e"><v>#DIV/0!</v></c>"#),
        "{text}"
    );
}

#[test]
fn a1_in_a_table_gets_no_cell_format_and_the_output_says_so() {
    let body = r#"<sheetData><row r="1"><c r="A1" s="3"><v>1</v></c><c r="B1"><v>1</v></c><c r="C1"><v>1</v></c></row></sheetData>"#;
    let rels = relationship(1, "table", "../tables/table1.xml");
    let table = table("A1:B1");
    let (out, text) = of_related(body, &rels, &[("xl/tables/table1.xml", &table)]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[1].starts_with("  wrote values over 1 cells of the sheet, not 5: "),
        "{out}"
    );
    assert_eq!(
        lines[2],
        "  did not write the cell format 0: A1 is in the range of a table"
    );
    assert!(text.contains(r#"<c r="A1" s="3"><v>1</v></c>"#), "{text}");
    assert!(text.contains(r#"<c r="C1"><v>2.5</v></c>"#), "{text}");
}

#[test]
fn a_merged_range_that_shares_a_cell_with_a_table_is_not_cleared() {
    let body = format!(
        r#"{}<mergeCells count="1"><mergeCell ref="E1:F2"/></mergeCells>"#,
        two_rows()
    );
    let rels = relationship(1, "table", "../tables/table1.xml");
    let table = table("F2:F2");
    let (_, text) = of_related(&body, &rels, &[("xl/tables/table1.xml", &table)]);
    assert!(text.contains(r#"<c r="F2"><v>2</v></c>"#), "{text}");
}

#[test]
fn a_table_part_that_cannot_be_read_stops_every_write_over_the_cells_of_the_sheet() {
    let body = format!(
        r#"{}<mergeCells count="1"><mergeCell ref="E1:F2"/></mergeCells>"#,
        two_rows().replace(r#"<c r="A1">"#, r#"<c r="A1" s="3">"#)
    );
    let rels = relationship(1, "table", "../tables/table1.xml");
    // A part that is not a table, and a table whose `ref` is not a range (a
    // part that is not XML is refused by `SheetEdit::open` before this).
    for table in [
        format!(r#"<other xmlns="{NS}" ref="A1:B2"/>"#),
        format!(r#"<table xmlns="{NS}" ref="zz"/>"#),
    ] {
        let (out, text) = of_related(&body, &rels, &[("xl/tables/table1.xml", &table)]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2, "{out}");
        assert_eq!(
            lines[1],
            "  wrote no value or cell format 0 over the cells of the sheet and cleared no merged range the sheet already had: a table part of the sheet cannot be read, or its relationships are not all known"
        );
        assert!(
            !text.contains("<v>2.5</v>") && !text.contains("graft"),
            "{text}"
        );
        assert!(text.contains(r#"<c r="A1" s="3"><v>1</v></c>"#), "{text}");
        assert!(text.contains(r#"<c r="F2"><v>2</v></c>"#), "{text}");
        // The cells that do not depend on the sheet's cells are written.
        assert!(text.contains(r#"<c r="AA2000"><v>1.5</v></c>"#), "{text}");
    }
}

#[test]
fn only_the_table_parts_the_sheet_targets_inside_the_package_are_read() {
    // An external target and a part of another type are not tables, and a
    // table of the Strict type is.
    let rels = [
        format!(
            r#"<Relationship Id="rId1" Type="{TYPES}/table" Target="http://example.com/t.xml" TargetMode="External"/>"#
        ),
        relationship(2, "hyperlink", "../tables/table1.xml"),
        r#"<Relationship Id="rId3" Type="http://purl.oclc.org/ooxml/officeDocument/relationships/table" Target="../tables/table2.xml"/>"#.to_owned(),
    ]
    .concat();
    let extra = [
        ("xl/tables/table1.xml", "not xml".to_owned()),
        ("xl/tables/table2.xml", table("A1:A1")),
    ];
    let extra: Vec<(&str, &str)> = extra.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let (out, text) = of_related(&two_rows(), &rels, &extra);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(text.contains(r#"<c r="A1"><v>1</v></c>"#), "{text}");
    assert!(text.contains(r#"<c r="B1"><v>2.5</v></c>"#), "{text}");
}

#[test]
fn a_sheet_whose_relationships_part_cannot_be_read_has_tables_that_are_not_known() {
    let body = format!(
        r#"{}<tableParts count="1"><tablePart r:id="rId1" xmlns:r="{TYPES}"/></tableParts>"#,
        two_rows().replace(r#"<c r="A1">"#, r#"<c r="A1" s="3">"#)
    );
    // The Relationships part is not well formed, so which part is a table is
    // not known.
    let rels = format!(r#"<Relationships xmlns="{RELS}"><Relationship"#);
    let (out, text) = of_rels_part(&body, &rels, &[]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[1].starts_with("  wrote no value or cell format 0 over the cells"),
        "{out}"
    );
    assert!(text.contains(r#"<c r="A1" s="3"><v>1</v></c>"#), "{text}");
    assert!(!text.contains("<v>2.5</v>"), "{text}");
}

#[test]
fn a_table_part_with_children_is_read_by_the_ref_of_its_root() {
    let rels = relationship(1, "table", "../tables/table1.xml");
    let table = format!(
        r#"<table xmlns="{NS}" id="1" name="T" displayName="T" ref="A1:C3"><autoFilter ref="A1:C3"/><tableColumns count="1"><tableColumn id="1" name="x"/></tableColumns></table>"#
    );
    let (out, text) = of_related(&two_rows(), &rels, &[("xl/tables/table1.xml", &table)]);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(text.contains(r#"<c r="A1"><v>1</v></c>"#), "{text}");
    assert!(text.contains(r#"<c r="D1"><v>2.5</v></c>"#), "{text}");
}
