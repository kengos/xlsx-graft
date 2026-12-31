//! The layout ops on a worksheet the workbook had, end to end through the
//! public functions: `merge`, `unmerge`, `columnWidth`, `rowHeight`,
//! `freezePanes`, `protectSheet` and `unprotectSheet`. Each success is the
//! whole result and the worksheet written, and each refusal or fault is the
//! whole diagnostic: its code, its args, and its line and pointer.

use crate::support::{main_rels, played, rel_of, rels, zip, zip_entry};
use serde_json::{Value, json};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(super) const OPEN: &str = r#"{"op":"open"}"#;
pub(super) const MODIFIED: &str =
    r#"{"op":"save","properties":{"modified":"2027-03-04T05:06:07Z"}}"#;
pub(super) const SAVE: &str = r#"{"op":"save"}"#;

/// The sheet `Data` as the workbook has it: a column width, a row with a
/// height, a protection and two merged ranges (`A1:B1` and `D1:E2`), and a
/// table `J10:K12` (in its Relationships part).
pub(super) const DATA: &str = concat!(
    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#,
    r#"<cols><col min="2" max="2" width="9" customWidth="1"/></cols>"#,
    r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
    r#"<row r="2" ht="30" customHeight="1"><c r="A2"><v>2</v></c></row></sheetData>"#,
    r#"<sheetProtection sheet="1" objects="1" scenarios="1"/>"#,
    r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/></mergeCells>"#,
    r#"</worksheet>"#,
);
pub(super) const PLAIN: &str = concat!(
    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>"#,
    r#"<sheetData/></worksheet>"#,
);
pub(super) const CHART: &str = concat!(
    r#"<chartsheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>"#,
);

/// The workbook of the sheets `Data`, `Chart` (a chartsheet) and `Plain`,
/// the last the active sheet, with `plain` as the part of `Plain`.
pub(super) fn workbook_with(plain: &str) -> Vec<u8> {
    workbook_of("Plain", "Items", plain)
}

/// As [`workbook_with`], with the last sheet named `last` and the table named
/// `table`, both written as they are in an attribute.
pub(super) fn workbook_of(last: &str, table: &str, plain: &str) -> Vec<u8> {
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><bookViews><workbookView activeTab="2"/></bookViews><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Chart" sheetId="2" r:id="rId2"/><sheet name="{last}" sheetId="3" r:id="rId3"/></sheets></workbook>"#
    );
    let kind = |name: &str| format!("{R}/{name}");
    let book_rels = rels(&format!(
        "{}{}{}",
        rel_of("rId1", &kind("worksheet"), "worksheets/sheet1.xml"),
        rel_of("rId2", &kind("chartsheet"), "chartsheets/sheet2.xml"),
        rel_of("rId3", &kind("worksheet"), "worksheets/sheet3.xml"),
    ));
    let data_rels = rels(&rel_of("rId1", &kind("table"), "../tables/table1.xml"));
    let table = format!(
        r#"<table xmlns="{NS}" id="1" name="{table}" displayName="{table}" ref="J10:K12"><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#
    );
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}{}{}</Types>"#,
        part("xl/workbook.xml", "sheet.main"),
        part("xl/worksheets/sheet1.xml", "worksheet"),
        part("xl/chartsheets/sheet2.xml", "chartsheet"),
        part("xl/worksheets/sheet3.xml", "worksheet"),
        part("xl/tables/table1.xml", "table"),
    );
    zip(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
        ("xl/worksheets/sheet1.xml", DATA),
        ("xl/worksheets/_rels/sheet1.xml.rels", &data_rels),
        ("xl/tables/table1.xml", &table),
        ("xl/chartsheets/sheet2.xml", CHART),
        ("xl/worksheets/sheet3.xml", plain),
    ])
}

pub(super) fn workbook() -> Vec<u8> {
    workbook_with(PLAIN)
}

pub(super) fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// The result and the workbook of a session that is `ok`.
pub(super) fn written(lines: &[&str]) -> (Value, Vec<u8>) {
    let (report, bytes) = run(lines, Some(&workbook()));
    assert_eq!(report["ok"], true, "{report}");
    (report, bytes.unwrap())
}

/// The first diagnostic of a session that is not `ok`, whole but for its
/// severity: its code, its args and the line and the pointer of its location.
pub(super) fn found(lines: &[&str]) -> Value {
    found_in(lines, Some(&workbook()))
}

pub(super) fn found_in(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    json!({"code": first["code"], "args": first["args"], "location": first["location"]})
}

/// The diagnostic of an op that is refused.
pub(super) fn refused(reason: &str, op: &str, hint: &str, line: u64, pointer: &str) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": op, "hint": hint},
        "location": {"line": line, "pointer": pointer},
    })
}

/// As [`refused`], with `max`.
pub(super) fn refused_max(reason: &str, op: &str, line: u64, pointer: &str, max: u64) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": op, "hint": "", "max": max},
        "location": {"line": line, "pointer": pointer},
    })
}

/// The diagnostic of an op that is not valid.
pub(super) fn invalid(reason: &str, op: &str, hint: &str, line: u64, pointer: &str) -> Value {
    json!({
        "code": "op_invalid",
        "args": {"reason": reason, "op": op, "hint": hint},
        "location": {"line": line, "pointer": pointer},
    })
}

/// The result of a session that wrote a workbook of the three sheets.
pub(super) fn result(sheets: &[&str]) -> Value {
    let sheet = |name: &&str| json!({"name": name, "added": false, "firstRow": null, "lastRow": null, "rowsOp": null});
    json!({
        "ok": true,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [],
        "carriedDiagnostics": [],
        "stylesPart": {"cellFormats": 0, "cellFormatsAdded": 0},
        "sheets": sheets.iter().map(sheet).collect::<Vec<_>>(),
    })
}

/// The worksheet `Data` of the workbook `bytes`.
pub(super) fn data(bytes: &[u8]) -> String {
    zip_entry(bytes, "xl/worksheets/sheet1.xml").unwrap()
}

pub(super) fn on_data(op: &str, keys: &str) -> String {
    format!(r#"{{"op":"{op}","sheet":"Data"{keys}}}"#)
}

/// A worksheet `Data` as the layout ops below write it, around `views`,
/// `cols`, `rows`, `protection` and `merges`.
fn data_with(views: &str, cols: &str, rows: &str, protection: &str, merges: &str) -> String {
    format!(
        r#"<worksheet xmlns="{NS}"><sheetViews>{views}</sheetViews>{cols}<sheetData>{rows}</sheetData>{protection}{merges}</worksheet>"#
    )
}

const ROW_1: &str = r#"<c r="A1"><v>1</v></c></row>"#;
const ROW_2: &str = r#"<c r="A2"><v>2</v></c></row>"#;

#[test]
fn the_layout_ops_change_the_worksheet_of_a_sheet_the_workbook_had() {
    let ops = [
        OPEN,
        &on_data("merge", r#","range":"G1:H2""#),
        &on_data("unmerge", r#","range":"D1:E2""#),
        &on_data("columnWidth", r#","columns":"B","width":null"#),
        &on_data("columnWidth", r#","columns":"C:D","width":12.5"#),
        &on_data("rowHeight", r#","row":1,"height":40"#),
        &on_data("rowHeight", r#","row":2,"height":null"#),
        &on_data("freezePanes", r#","rows":1,"columns":1"#),
        &on_data("unprotectSheet", ""),
        r#"{"op":"protectSheet","sheet":"plain"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops);
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    let pane = concat!(
        r#"<sheetView workbookViewId="0">"#,
        r#"<pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/>"#,
        r#"<selection pane="bottomRight" activeCell="B2" sqref="B2"/></sheetView>"#,
    );
    let expected = data_with(
        pane,
        r#"<cols><col min="3" max="4" width="12.5" customWidth="1"/></cols>"#,
        &format!(r#"<row r="1" ht="40" customHeight="1">{ROW_1}<row r="2">{ROW_2}"#),
        "",
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="G1:H2"/></mergeCells>"#,
    );
    assert_eq!(data(&bytes), expected);
    let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
    let expected = PLAIN.replace(
        "<sheetData/>",
        r#"<sheetData/><sheetProtection sheet="1" objects="1" scenarios="1"/>"#,
    );
    assert_eq!(plain, expected);
    // The chartsheet, which no op changes, is as it was.
    assert_eq!(
        zip_entry(&bytes, "xl/chartsheets/sheet2.xml").unwrap(),
        CHART
    );
}

#[test]
fn a_row_height_of_0_and_409_and_of_the_first_and_last_row_is_written() {
    let ops = [
        OPEN,
        &on_data("rowHeight", r#","row":1,"height":0"#),
        &on_data("rowHeight", r#","row":1048576,"height":409"#),
        SAVE,
    ];
    let (report, bytes) = written(&ops);
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    let expected = DATA
        .replace(r#"<row r="1">"#, r#"<row r="1" ht="0" customHeight="1">"#)
        .replace(
            "</sheetData>",
            r#"<row r="1048576" ht="409" customHeight="1"/></sheetData>"#,
        );
    assert_eq!(data(&bytes), expected);
}

#[test]
fn an_unmerge_lets_a_later_merge_use_the_cells_and_removes_a_range_an_earlier_merge_gave() {
    let ops = [
        OPEN,
        &on_data("unmerge", r#","range":"E2:D1""#),
        &on_data("merge", r#","range":"E1:F2""#),
        &on_data("merge", r#","range":"H1:I2""#),
        &on_data("unmerge", r#","range":"H1:I2""#),
        SAVE,
    ];
    let (_, bytes) = written(&ops);
    let merges =
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="E1:F2"/></mergeCells>"#;
    let expected = DATA.replace(
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/></mergeCells>"#,
        merges,
    );
    assert_eq!(data(&bytes), expected);
}

#[test]
fn a_range_that_overlaps_the_sheet_a_table_or_an_earlier_range_is_refused_at_its_own_line_at_the_save()
 {
    let merge = |range: &str| on_data("merge", &format!(r#","range":"{range}""#));
    let cases = [
        // A range of the sheet.
        (
            ["F1:G2", "B1:C2"],
            refused("merge_overlap", "merge", "A1:B1", 3, "/range"),
        ),
        // An earlier op's range.
        (
            ["F1:G2", "G2:H3"],
            refused("merge_overlap", "merge", "F1:G2", 3, "/range"),
        ),
        // A table of the sheet.
        (
            ["F1:G2", "K12:L13"],
            refused("merge_table", "merge", "J10:K12", 3, "/range"),
        ),
    ];
    for (ranges, expected) in cases {
        let (first, second) = (merge(ranges[0]), merge(ranges[1]));
        assert_eq!(
            found(&[OPEN, &first, &second, SAVE]),
            expected,
            "{ranges:?}"
        );
    }
    // The overlap is found at the save: a fault of a later op comes first.
    let (first, second) = (merge("F1:G2"), merge("G2:H3"));
    let later = r#"{"op":"merge","sheet":"Nope","range":"A1:B2"}"#;
    let expected = refused("sheet_missing", "merge", "", 4, "/sheet");
    assert_eq!(found(&[OPEN, &first, &second, later, SAVE]), expected);
}

#[test]
fn when_two_pairs_of_ranges_overlap_the_pair_that_is_first_from_the_top_row_down_is_reported() {
    let merge = |range: &str| on_data("merge", &format!(r#","range":"{range}""#));
    let ops = ["G10:H11", "H11:I12", "G1:H2", "H2:I3"].map(merge);
    let all = [OPEN, &ops[0], &ops[1], &ops[2], &ops[3], SAVE];
    // The op at line 5 is the one that overlaps `G1:H2`, though the op at
    // line 3 is the first that a merge of one range at a time would refuse.
    let expected = refused("merge_overlap", "merge", "G1:H2", 5, "/range");
    assert_eq!(found(&all), expected);
}

#[test]
fn the_ranges_the_sheet_holds_at_the_save_are_checked_after_every_unmerge() {
    let merge = |range: &str| on_data("merge", &format!(r#","range":"{range}""#));
    let unmerge = |range: &str| on_data("unmerge", &format!(r#","range":"{range}""#));
    let (shifted, again) = (merge("E1:F2"), merge("D1:E2"));
    // E1:F2 overlaps D1:E2 of the sheet, which a later unmerge removes.
    let ops = [OPEN, &shifted, &unmerge("D1:E2"), SAVE];
    let (_, bytes) = written(&ops);
    let merges =
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="E1:F2"/></mergeCells>"#;
    let expected = DATA.replace(
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/></mergeCells>"#,
        merges,
    );
    assert_eq!(data(&bytes), expected);
    // A range that the sheet holds too, merged and then unmerged: both go.
    let ops = [OPEN, &again, &unmerge("D1:E2"), SAVE];
    let (_, bytes) = written(&ops);
    let merges = r#"<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#;
    let expected = DATA.replace(
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/></mergeCells>"#,
        merges,
    );
    assert_eq!(data(&bytes), expected);
}

#[test]
fn an_unmerge_of_a_range_that_is_not_merged_is_refused() {
    let unmerge = |range: &str| on_data("unmerge", &format!(r#","range":"{range}""#));
    let expected = refused("merge_missing", "unmerge", "", 2, "/range");
    assert_eq!(found(&[OPEN, &unmerge("A1:B2"), SAVE]), expected);
    // A range that was removed is no longer merged, a range given neither.
    let (first, again) = (unmerge("D1:E2"), unmerge("D1:E2"));
    let expected = refused("merge_missing", "unmerge", "", 3, "/range");
    assert_eq!(found(&[OPEN, &first, &again, SAVE]), expected);
    let merge = on_data("merge", r#","range":"F1:G2""#);
    let (once, twice) = (unmerge("F1:G2"), unmerge("F1:G2"));
    let expected = refused("merge_missing", "unmerge", "", 4, "/range");
    assert_eq!(found(&[OPEN, &merge, &once, &twice, SAVE]), expected);
}

#[test]
fn a_layout_op_of_a_sheet_that_is_not_a_worksheet_is_refused() {
    let keys = [
        ("merge", r#","range":"A1:B2""#),
        ("unmerge", r#","range":"A1:B2""#),
        ("columnWidth", r#","columns":"A","width":3"#),
        ("rowHeight", r#","row":1,"height":3"#),
        ("freezePanes", r#","rows":1"#),
        ("protectSheet", ""),
        ("unprotectSheet", ""),
        ("cell", r#","at":"A1","value":1"#),
        ("merge", r#","range":"A1:B2","clearValues":true"#),
    ];
    for (op, keys) in keys {
        let line = format!(r#"{{"op":"{op}","sheet":"CHART"{keys}}}"#);
        let expected = refused("not_worksheet", op, "", 2, "/sheet");
        assert_eq!(found(&[OPEN, &line, SAVE]), expected, "{line}");
    }
    // `rows` is refused for any sheet the workbook had, first.
    let rows = r#"{"op":"rows","sheet":"Chart","rows":[]}"#;
    let expected = refused("rows_on_existing_sheet", "rows", "", 2, "/sheet");
    assert_eq!(found(&[OPEN, rows, SAVE]), expected);
}

#[test]
fn the_merge_that_clears_values_of_a_sheet_the_workbook_had_is_checked_when_its_op_is_applied() {
    // `A1:B2` overlaps the range `A1:B1` the sheet has, found when the op is
    // applied.
    let clear = on_data("merge", r#","range":"A1:B2","clearValues":true"#);
    let expected = refused("merge_overlap", "merge", "A1:B1", 2, "/range");
    assert_eq!(found(&[OPEN, &clear, SAVE]), expected);
    let missing = r#"{"op":"unmerge","sheet":"Nope","range":"A1:B2"}"#;
    let expected = refused("sheet_missing", "unmerge", "", 2, "/sheet");
    assert_eq!(found(&[OPEN, missing, SAVE]), expected);
}

#[test]
fn the_ops_for_a_sheet_the_workbook_had_are_refused_on_a_sheet_the_session_added() {
    let add = r#"{"op":"addSheet","name":"Rows"}"#;
    let on = |op: &str, keys: &str| format!(r#"{{"op":"{op}","sheet":"rows"{keys}}}"#);
    let cases = [
        (
            on("unmerge", r#","range":"A1:B2""#),
            refused("unmerge_on_added_sheet", "unmerge", "", 3, "/op"),
        ),
        (
            on("rowHeight", r#","row":1,"height":3"#),
            refused("row_height_on_added_sheet", "rowHeight", "height", 3, "/op"),
        ),
        (
            on("unprotectSheet", ""),
            refused("unprotect_on_added_sheet", "unprotectSheet", "", 3, "/op"),
        ),
    ];
    for (op, expected) in &cases {
        assert_eq!(found(&[OPEN, add, op, SAVE]), *expected, "{op}");
        let created = found_in(&[r#"{"op":"create"}"#, add, op, SAVE], None);
        assert_eq!(created, *expected, "{op}");
    }
}

#[test]
fn each_fault_of_a_row_height_is_at_its_key() {
    let op = |keys: &str| format!(r#"{{"op":"rowHeight","sheet":"Data"{keys}}}"#);
    let cases = [
        (
            op(r#","row":0,"height":1"#),
            invalid("out_of_range", "rowHeight", "1 to 1048576", 2, "/row"),
        ),
        (
            op(r#","row":1048577,"height":1"#),
            invalid("out_of_range", "rowHeight", "1 to 1048576", 2, "/row"),
        ),
        (
            op(r#","row":4294967297,"height":1"#),
            invalid("out_of_range", "rowHeight", "1 to 1048576", 2, "/row"),
        ),
        (
            op(r#","row":"1","height":1"#),
            invalid("wrong_type", "rowHeight", "an integer", 2, "/row"),
        ),
        (
            op(r#","row":1.5,"height":1"#),
            invalid("wrong_type", "rowHeight", "an integer", 2, "/row"),
        ),
        (
            op(r#","row":2.0,"height":1"#),
            invalid("wrong_type", "rowHeight", "an integer", 2, "/row"),
        ),
        (
            op(r#","height":1"#),
            invalid("required", "rowHeight", "row", 2, ""),
        ),
        (
            op(r#","row":1"#),
            invalid("required", "rowHeight", "height", 2, ""),
        ),
        (
            op(r#","row":1,"height":"tall""#),
            invalid("wrong_type", "rowHeight", "a number or null", 2, "/height"),
        ),
        (
            op(r#","row":1,"height":410"#),
            invalid("out_of_range", "rowHeight", "0 to 409", 2, "/height"),
        ),
        (
            op(r#","row":1,"height":-0.5"#),
            invalid("out_of_range", "rowHeight", "0 to 409", 2, "/height"),
        ),
        (
            op(r#","row":1,"height":1,"rows":2"#),
            invalid("unknown_key", "rowHeight", "", 2, "/rows"),
        ),
    ];
    for (line, expected) in &cases {
        assert_eq!(found(&[OPEN, line, SAVE]), *expected, "{line}");
    }
}

#[test]
fn a_renamed_sheet_keeps_what_the_ops_gave_it_and_the_old_name_is_missing() {
    let ops = [
        OPEN,
        &on_data("merge", r#","range":"F1:G2""#),
        r#"{"op":"renameSheet","sheet":"Data","name":"Main"}"#,
        r#"{"op":"merge","sheet":"MAIN","range":"H1:I2"}"#,
        r#"{"op":"deleteSheet","sheet":"Chart"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops);
    assert_eq!(report, result(&["Main", "Plain"]));
    let merges = r#"<mergeCells count="4"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/><mergeCell ref="F1:G2"/><mergeCell ref="H1:I2"/></mergeCells>"#;
    let expected = DATA.replace(
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="D1:E2"/></mergeCells>"#,
        merges,
    );
    assert_eq!(data(&bytes), expected);
    let old = on_data("merge", r#","range":"A1:B2""#);
    let rename = r#"{"op":"renameSheet","sheet":"Data","name":"Main"}"#;
    let expected = refused("sheet_missing", "merge", "", 3, "/sheet");
    assert_eq!(found(&[OPEN, rename, &old, SAVE]), expected);
}

#[test]
fn a_renamed_and_activated_sheet_keeps_its_tab_selected_and_its_frozen_pane() {
    // `Plain` is the active sheet; the rename and the activation set
    // `tabSelected` on `Data`, and the pane is written after them.
    let ops = [
        OPEN,
        r#"{"op":"renameSheet","sheet":"Data","name":"Main"}"#,
        r#"{"op":"activateSheet","sheet":"Main"}"#,
        r#"{"op":"freezePanes","sheet":"Main","rows":1}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops);
    assert_eq!(report, result(&["Main", "Chart", "Plain"]));
    let pane = concat!(
        r#"<sheetView workbookViewId="0" tabSelected="1">"#,
        r#"<pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/>"#,
        r#"<selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView>"#,
    );
    let expected = DATA.replace(r#"<sheetView workbookViewId="0"/>"#, pane);
    assert_eq!(data(&bytes), expected);
    let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
    assert_eq!(plain, PLAIN.replace(r#" tabSelected="1""#, ""));
}

#[test]
fn a_sheet_part_that_cannot_be_read_ends_the_session_with_the_diagnostic_of_the_part() {
    let input = workbook_with("<worksheet");
    let merge = r#"{"op":"merge","sheet":"Plain","range":"A1:B2"}"#;
    let (report, bytes) = run(&[OPEN, merge, SAVE], Some(&input));
    assert_eq!(bytes, None);
    let diagnostics: Vec<Value> = (report["diagnostics"].as_array().unwrap().iter())
        .map(|d| json!({"code": d["code"], "part": d["location"]["part"]}))
        .collect();
    assert_eq!(
        diagnostics,
        [json!({"code": "xml_malformed", "part": "/xl/worksheets/sheet3.xml"})],
        "{report}"
    );
}

/// The `n` ops that merge `A1:B1` of `Data`.
fn merges(n: usize) -> Vec<String> {
    vec![on_data("merge", r#","range":"A1:B1""#); n]
}

/// The letters of the column `number`, counted from 1 (`A` is 1).
fn letters(number: u32) -> String {
    let mut letters = Vec::new();
    let mut rest = number;
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(b'A' + u8::try_from(rest % 26).unwrap_or(0)));
        rest /= 26;
    }
    letters.iter().rev().collect()
}

/// The `columnWidth` ops that give each of the 16,384 columns of `sheet` a
/// width of its own run: the widths alternate.
fn column_widths(sheet: &str) -> Vec<String> {
    (1..=16_384_u32)
        .map(|column| {
            let width = column % 2 + 1;
            let letters = letters(column);
            let keys = format!(r#","columns":"{letters}","width":{width}"#);
            format!(r#"{{"op":"columnWidth","sheet":"{sheet}"{keys}}}"#)
        })
        .collect()
}

fn heights(n: usize) -> Vec<String> {
    (1..=n)
        .map(|row| on_data("rowHeight", &format!(r#","row":{row},"height":15"#)))
        .collect()
}

fn lines<'a>(head: &[&'a str], body: &'a [String], tail: &[&'a str]) -> Vec<&'a str> {
    let mut all = head.to_vec();
    all.extend(body.iter().map(String::as_str));
    all.extend(tail);
    all
}

#[test]
fn the_most_merged_ranges_of_a_session_are_refused_at_their_line_and_a_deleted_sheet_is_not_counted()
 {
    let body = merges(262_144);
    let over = on_data("merge", r#","range":"D1:E2""#);
    let ops = lines(&[OPEN], &body, &[&over, SAVE]);
    let expected = refused_max(
        "merges_too_many",
        "merge",
        1 + 262_144 + 1,
        "/range",
        262_144,
    );
    assert_eq!(found(&ops), expected);
    // With the sheet deleted, another sheet takes a range.
    let plain = r#"{"op":"merge","sheet":"Plain","range":"A1:B1"}"#;
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    let ops = lines(&[OPEN], &body, &[delete, plain, SAVE]);
    let (report, bytes) = written(&ops);
    assert_eq!(report, result(&["Chart", "Plain"]));
    let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
    let merges = r#"<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#;
    assert_eq!(
        plain,
        PLAIN.replace("</worksheet>", &format!("{merges}</worksheet>"))
    );
}

#[test]
fn the_most_rows_with_a_height_are_refused_for_a_new_row_and_a_deleted_sheet_is_not_counted() {
    let body = heights(65_536);
    // A row that has a height already is counted once, a new row is refused.
    let again = on_data("rowHeight", r#","row":1,"height":20"#);
    let over = on_data("rowHeight", r#","row":65537,"height":20"#);
    let ops = lines(&[OPEN], &body, &[&again, &over, SAVE]);
    let expected = refused_max(
        "row_heights_too_many",
        "rowHeight",
        1 + 65_536 + 2,
        "/row",
        65_536,
    );
    assert_eq!(found(&ops), expected);
    // With the sheet deleted, another sheet takes a height.
    let plain = r#"{"op":"rowHeight","sheet":"Plain","row":1,"height":20}"#;
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    let ops = lines(&[OPEN], &body, &[delete, plain, SAVE]);
    let (_, bytes) = written(&ops);
    let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
    let rows = r#"<sheetData><row r="1" ht="20" customHeight="1"/></sheetData>"#;
    assert_eq!(plain, PLAIN.replace("<sheetData/>", rows));
}

#[test]
fn the_most_runs_of_columns_of_a_session_count_the_sheets_the_workbook_had() {
    let adds: Vec<String> = (1..=3)
        .map(|n| format!(r#"{{"op":"addSheet","name":"S{n}"}}"#))
        .collect();
    let mut body = adds;
    for sheet in ["S1", "S2", "S3", "Data"] {
        body.extend(column_widths(sheet));
    }
    let over = r#"{"op":"columnWidth","sheet":"Plain","columns":"A","width":9}"#;
    let ops = lines(&[OPEN], &body, &[over, SAVE]);
    let expected = refused_max(
        "column_widths_too_many",
        "columnWidth",
        1 + 3 + 65_536 + 1,
        "/columns",
        65_536,
    );
    assert_eq!(found(&ops), expected);
}

#[test]
fn an_unmerge_of_a_range_held_lowers_the_count_of_merged_ranges_of_the_session() {
    let held: Vec<String> = (1..=262_144)
        .map(|row| on_data("merge", &format!(r#","range":"G{row}:H{row}""#)))
        .collect();
    let unmerge = on_data("unmerge", r#","range":"G1:H1""#);
    let again = on_data("merge", r#","range":"J1:K1""#);
    let over = on_data("merge", r#","range":"M1:N1""#);
    let ops = lines(&[OPEN], &held, &[&unmerge, &again, &over, SAVE]);
    let expected = refused_max(
        "merges_too_many",
        "merge",
        1 + 262_144 + 3,
        "/range",
        262_144,
    );
    assert_eq!(found(&ops), expected);
}

#[test]
fn a_sheet_part_that_cannot_be_opened_for_a_layout_op_ends_the_session_with_its_diagnostic_only() {
    let merge = r#"{"op":"merge","sheet":"Plain","range":"A1:B2"}"#;
    let diagnostic = |code: &str, args: Value, decided_by: Value, fix: &str, message: &str| {
        json!({
            "code": code,
            "severity": "error",
            "args": args,
            "decidedBy": decided_by,
            "fix": {"in": "workbook", "text": fix},
            "location": {"part": "/xl/worksheets/sheet3.xml"},
            "message": message,
        })
    };
    let malformed = diagnostic(
        "xml_malformed",
        json!({"detail": "syntax error: tag not closed: `>` not found before end of input", "offset": 0}),
        json!({"kind": "standard", "ref": "XML 1.0 (Fifth Edition) §2.1"}),
        "save the workbook again from Excel or the tool that wrote it",
        "the XML is not well-formed at byte 0: syntax error: tag not closed: `>` not found before end of input",
    );
    let schema = diagnostic(
        "xml_schema_invalid",
        json!({"name": "chartsheet", "offset": 0, "reason": "unexpected_element"}),
        json!({"kind": "standard", "ref": "ECMA-376-2:2021 Annex C, ECMA-376-1:2016 Annex A"}),
        "save the workbook again from Excel",
        "the XML breaks its schema at byte 0 (unexpected_element: chartsheet)",
    );
    let chartsheet =
        r#"<chartsheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>"#;
    for (part, diagnostic) in [("<worksheet", malformed), (chartsheet, schema)] {
        let input = workbook_with(part);
        let (mut report, bytes) = run(&[OPEN, merge, SAVE], Some(&input));
        assert_eq!(bytes, None);
        // Where in the engine's source the diagnostic was made is not compared.
        report["diagnostics"][0]
            .as_object_mut()
            .unwrap()
            .remove("origin");
        let expected = json!({
            "ok": false,
            "failOn": "error",
            "counts": {"error": 1, "warn": 0, "notice": 0},
            "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
            "error": null,
            "diagnostics": [diagnostic],
            "carriedDiagnostics": [],
            "stylesPart": null,
            "sheets": [],
        });
        assert_eq!(report, expected);
    }
}

#[test]
fn the_ranges_of_the_part_and_the_ranges_given_past_the_most_a_sheet_holds_are_refused_at_the_save()
{
    let held: String = (1..=262_143)
        .map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#))
        .collect();
    let plain = PLAIN.replace(
        "<sheetData/>",
        &format!(r#"<sheetData/><mergeCells count="262143">{held}</mergeCells>"#),
    );
    let input = workbook_with(&plain);
    let on_plain = |range: &str| format!(r#"{{"op":"merge","sheet":"Plain","range":"{range}"}}"#);
    let (first, second) = (on_plain("D1:E1"), on_plain("G1:H1"));
    let expected = refused_max("merges_too_many", "merge", 3, "/range", 262_144);
    let found = found_in(&[OPEN, &first, &second, SAVE], Some(&input));
    assert_eq!(found, expected);
    // The most is held when one range is given.
    let (report, bytes) = run(&[OPEN, &first, MODIFIED], Some(&input));
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    assert!(bytes.is_some());
}

#[test]
fn a_part_that_holds_more_than_the_most_merged_ranges_refuses_only_the_merge_ops_for_it() {
    let held: String = (1..=262_145)
        .map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#))
        .collect();
    let merges = format!(r#"<mergeCells count="262145">{held}</mergeCells>"#);
    let plain = PLAIN.replace("<sheetData/>", &format!("<sheetData/>{merges}"));
    let input = workbook_with(&plain);
    let freeze = r#"{"op":"freezePanes","sheet":"Plain","rows":1}"#;
    let (report, bytes) = run(&[OPEN, freeze, MODIFIED], Some(&input));
    // The input's own finding is carried: the session did not introduce it.
    let mut expected = result(&["Data", "Chart", "Plain"]);
    expected["carriedCounts"]["error"] = json!(1);
    expected["carriedDiagnostics"] = json!([{
        "code": "merged_cells_too_many",
        "severity": "error",
        "message": "the sheet merges 262145 ranges; the limit is 262144",
        "args": {"count": 262_145, "limit": 262_144},
        "location": {"part": "/xl/worksheets/sheet3.xml"},
        "decidedBy": {"kind": "limit", "name": "maxMergedCells", "source": "default", "value": 262_144},
        "fix": {"in": "policy", "line": "maxMergedCells: 262145"},
        "origin": "verify/src/sheet/merges.rs:101"
    }]);
    assert_eq!(report, expected);
    let saved = zip_entry(&bytes.unwrap(), "xl/worksheets/sheet3.xml").unwrap();
    let pane = concat!(
        r#"<sheetView tabSelected="1" workbookViewId="0">"#,
        r#"<pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/>"#,
        r#"<selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView>"#,
    );
    let expected = PLAIN
        .replace(r#"<sheetView tabSelected="1" workbookViewId="0"/>"#, pane)
        .replace("<sheetData/>", &format!("<sheetData/>{merges}"));
    assert_eq!(saved, expected);
    let merge = r#"{"op":"merge","sheet":"Plain","range":"D1:E1"}"#;
    let found = found_in(&[OPEN, freeze, merge, SAVE], Some(&input));
    assert_eq!(
        found,
        refused_max("merges_too_many", "merge", 3, "/range", 262_144)
    );
}

#[test]
fn a_deleted_sheet_the_workbook_had_no_longer_counts_its_runs_of_columns() {
    let adds: Vec<String> = (1..=4)
        .map(|n| format!(r#"{{"op":"addSheet","name":"S{n}"}}"#))
        .collect();
    let mut body = adds;
    for sheet in ["S1", "S2", "S3", "Data"] {
        body.extend(column_widths(sheet));
    }
    body.push(r#"{"op":"deleteSheet","sheet":"Data"}"#.to_owned());
    body.extend(column_widths("Plain"));
    let over = r#"{"op":"columnWidth","sheet":"S4","columns":"A","width":9}"#;
    let ops = lines(&[OPEN], &body, &[over, SAVE]);
    let expected = refused_max(
        "column_widths_too_many",
        "columnWidth",
        1 + body.len() as u64 + 1,
        "/columns",
        65_536,
    );
    assert_eq!(found(&ops), expected);
}

#[test]
fn each_fault_of_an_unmerge_and_an_unprotect_sheet_is_at_its_key() {
    let unmerge = |keys: &str| format!(r#"{{"op":"unmerge","sheet":"Data"{keys}}}"#);
    let cases = [
        (
            unmerge(r#","range":"A1:""#),
            invalid("not_range", "unmerge", "", 2, "/range"),
        ),
        (
            unmerge(r#","range":"C3""#),
            invalid("single_cell_range", "unmerge", "", 2, "/range"),
        ),
        (
            unmerge(r#","range":"A1:B2","clearValues":true"#),
            invalid("unknown_key", "unmerge", "", 2, "/clearValues"),
        ),
        (
            on_data("unprotectSheet", r#","password":"x""#),
            invalid("unknown_key", "unprotectSheet", "", 2, "/password"),
        ),
    ];
    for (line, expected) in &cases {
        assert_eq!(found(&[OPEN, line, SAVE]), *expected, "{line}");
    }
}
