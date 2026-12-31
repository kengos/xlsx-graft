//! `autoFilter` end to end through the public functions, on a sheet the
//! session added and on a sheet the workbook had: the whole worksheet, the
//! whole `definedNames` and the whole result of each success, and the whole
//! diagnostic of each refusal and fault.

use super::existing_cells::workbook_with;
use super::{ADD, CREATE, DATES, fixture, ops};
use crate::support::{main_rels, played, rel_of, rels, zip, zip_entry, zip_names};
use serde_json::{Value, json};

pub(super) const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const STRICT: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(super) const OPEN: &str = r#"{"op":"open"}"#;
pub(super) const SAVE: &str = r#"{"op":"save"}"#;
pub(super) const DATA: &str = "xl/worksheets/sheet1.xml";

/// The start of the root of a worksheet the session added.
pub(super) const ADDED: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#;

/// The filter Excel saves with a condition and a sort, the rows its condition
/// hides and the `filterMode` that says so.
const FILTERED: &str = concat!(
    r#"<sheetPr filterMode="1"/><sheetData>"#,
    r#"<row r="1"><c r="A1"><v>1</v></c></row>"#,
    r#"<row r="2" hidden="1"><c r="A2"><v>2</v></c></row></sheetData>"#,
    r#"<autoFilter ref="A1:B3"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn>"#,
    r#"<sortState ref="A2:B3"><sortCondition ref="A2:A3"/></sortState></autoFilter>"#,
    r#"<sortState ref="A2:B3"><sortCondition ref="B2:B3"/></sortState>"#,
    r#"<mergeCells count="1"><mergeCell ref="G1:H1"/></mergeCells>"#,
);

/// The name Excel saves for the filter of [`FILTERED`].
const FILTER_NAME: &str = r#"<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Data!$A$1:$B$3</definedName>"#;

/// A worksheet around `body`.
pub(super) fn sheet(body: &str) -> String {
    format!(r#"<worksheet xmlns="{MAIN}">{body}</worksheet>"#)
}

/// The workbook of the sheets `Data` (the worksheet `data`, with a table
/// `J10:K12` that has a header row and a table `M1:N3` that has none),
/// `Chart` (a chartsheet) and `Plain` (an empty worksheet), with the
/// `definedNames` element `names`.
pub(super) fn workbook(data: &str, names: &str) -> Vec<u8> {
    let kind = |name: &str| format!("{R}/{name}");
    let book = format!(
        r#"<workbook xmlns="{MAIN}" xmlns:r="{R}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Chart" sheetId="2" r:id="rId2"/><sheet name="Plain" sheetId="3" r:id="rId3"/></sheets>{names}</workbook>"#
    );
    let book_rels = rels(&format!(
        "{}{}{}",
        rel_of("rId1", &kind("worksheet"), "worksheets/sheet1.xml"),
        rel_of("rId2", &kind("chartsheet"), "chartsheets/sheet2.xml"),
        rel_of("rId3", &kind("worksheet"), "worksheets/sheet3.xml"),
    ));
    let data_rels = rels(&format!(
        "{}{}",
        rel_of("rId1", &kind("table"), "../tables/table1.xml"),
        rel_of("rId2", &kind("table"), "../tables/table2.xml"),
    ));
    let table = |id: u8, keys: &str| {
        format!(
            r#"<table xmlns="{MAIN}" id="{id}" name="T{id}_" displayName="T{id}_" {keys}><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#
        )
    };
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/xl/{name}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}{}{}{}</Types>"#,
        part("workbook", "sheet.main"),
        part("worksheets/sheet1", "worksheet"),
        part("chartsheets/sheet2", "chartsheet"),
        part("worksheets/sheet3", "worksheet"),
        part("tables/table1", "table"),
        part("tables/table2", "table"),
    );
    let chart = format!(
        r#"<chartsheet xmlns="{MAIN}"><sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>"#
    );
    zip(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
        (DATA, data),
        ("xl/worksheets/_rels/sheet1.xml.rels", &data_rels),
        ("xl/tables/table1.xml", &table(1, r#"ref="J10:K12""#)),
        (
            "xl/tables/table2.xml",
            &table(2, r#"ref="M1:N3" headerRowCount="0""#),
        ),
        ("xl/chartsheets/sheet2.xml", &chart),
        ("xl/worksheets/sheet3.xml", &sheet("<sheetData/>")),
    ])
}

/// The workbook whose sheet `Data` has the filter of [`FILTERED`].
fn filtered() -> Vec<u8> {
    let names = format!("<definedNames>{FILTER_NAME}</definedNames>");
    workbook(&sheet(FILTERED), &names)
}

/// The `autoFilter` op of the sheet `name` with the JSON `range`.
fn filter(name: &str, range: &str) -> String {
    format!(r#"{{"op":"autoFilter","sheet":"{name}","range":{range}}}"#)
}

/// The result and the workbook of the session `lines`, which is `ok` and has
/// no diagnostic.
pub(super) fn written(lines: &[&str], input: Option<&[u8]>) -> (Value, Vec<u8>) {
    let (report, bytes) = played(&ops(lines), input);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], json!([]), "{report}");
    (report, bytes.unwrap())
}

/// The first diagnostic of a session that is not `ok`, but for its severity.
pub(super) fn found(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = played(&ops(lines), input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    json!({"code": first["code"], "args": first["args"], "location": first["location"]})
}

/// The diagnostic `code` of the `autoFilter` op on line `line`.
fn fault(code: &str, reason: &str, hint: &str, line: u64, pointer: &str) -> Value {
    json!({
        "code": code,
        "args": {"reason": reason, "op": "autoFilter", "hint": hint},
        "location": {"line": line, "pointer": pointer},
    })
}

/// What the workbook part has after its `sheets` element.
pub(super) fn after_sheets(bytes: &[u8]) -> String {
    let part = zip_entry(bytes, "xl/workbook.xml").unwrap();
    let (_, rest) = part.split_once("</sheets>").unwrap();
    rest.strip_suffix("</workbook>").unwrap().to_owned()
}

pub(super) fn data(bytes: &[u8]) -> String {
    zip_entry(bytes, DATA).unwrap()
}

/// The names of the parts of `output` whose content `input` does not have.
pub(super) fn changed(input: &[u8], output: &[u8]) -> Vec<String> {
    let mut names = zip_names(output);
    names.retain(|name| zip_entry(output, name) != zip_entry(input, name));
    names
}

#[test]
fn a_sheet_the_session_added_gets_the_filter_and_its_hidden_defined_name() {
    let lines = [
        CREATE,
        r#"{"op":"addSheet","name":"Report"}"#,
        r#"{"op":"merge","sheet":"Report","range":"F1:G1"}"#,
        r#"{"op":"protectSheet","sheet":"Report"}"#,
        &filter("report", r#""D10:A1""#),
        r#"{"op":"rows","sheet":"Report","rows":[{"cells":["a"]}]}"#,
        DATES,
    ];
    let (report, bytes) = written(&lines, None);
    assert_eq!(
        report,
        json!({
            "ok": true,
            "failOn": "error",
            "counts": {"error": 0, "warn": 0, "notice": 0},
            "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
            "error": null,
            "diagnostics": [],
            "carriedDiagnostics": [],
            "stylesPart": report["stylesPart"],
            "sheets": [{"name": "Report", "added": true, "firstRow": 1, "lastRow": 1, "rowsOp": null}],
        })
    );
    assert_eq!(
        zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap(),
        format!(
            "{ADDED}{}{}{}{}{}{}</worksheet>",
            r#"<dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#,
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c></row></sheetData>"#,
            r#"<sheetProtection sheet="1" objects="1" scenarios="1"/>"#,
            r#"<autoFilter ref="A1:D10"/>"#,
            r#"<mergeCells count="1"><mergeCell ref="F1:G1"/></mergeCells>"#,
            "",
        )
    );
    let rest = after_sheets(&bytes);
    assert!(
        rest.starts_with(r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Report!$A$1:$D$10</definedName></definedNames>"#),
        "{rest}"
    );
    // The op writes no value, so the workbook is not asked to be calculated.
    assert!(!rest.contains("fullCalcOnLoad"), "{rest}");
}

#[test]
fn the_filter_of_a_sheet_the_workbook_had_is_replaced_without_its_conditions() {
    let input = filtered();
    let (report, bytes) = written(&[OPEN, &filter("Data", r#""A1:C9""#), SAVE], Some(&input));
    let entry = |name: &str| json!({"name": name, "added": false, "firstRow": null, "lastRow": null, "rowsOp": null});
    assert_eq!(
        report["sheets"],
        json!([entry("Data"), entry("Chart"), entry("Plain")])
    );
    // The row a condition hid and the `filterMode` stay as they were.
    let (before, rest) = FILTERED.split_once("<autoFilter").unwrap();
    let (_, merges) = rest.split_once("<mergeCells").unwrap();
    assert_eq!(
        data(&bytes),
        sheet(&format!(
            r#"{before}<autoFilter ref="A1:C9"/><mergeCells{merges}"#
        ))
    );
    assert_eq!(
        after_sheets(&bytes),
        r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Data!$A$1:$C$9</definedName></definedNames>"#
    );
    assert_eq!(changed(&input, &bytes), ["xl/workbook.xml", DATA]);
}

#[test]
fn a_sheet_the_workbook_had_with_no_filter_gets_one_at_its_place_in_the_schema() {
    let body = |filter: &str| {
        sheet(&format!(
            r#"<sheetData/>{filter}<mergeCells count="1"><mergeCell ref="G1:H1"/></mergeCells><pageMargins left="1" right="1" top="1" bottom="1" header="1" footer="1"/>"#
        ))
    };
    let input = workbook(&body(""), "");
    let (_, bytes) = written(&[OPEN, &filter("Data", r#""A1:C9""#), SAVE], Some(&input));
    assert_eq!(data(&bytes), body(r#"<autoFilter ref="A1:C9"/>"#));
    assert_eq!(
        after_sheets(&bytes),
        r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Data!$A$1:$C$9</definedName></definedNames>"#
    );
}

#[test]
fn a_strict_workbook_keeps_its_namespace() {
    let strict = |body: &str| sheet(body).replace(MAIN, STRICT);
    let before = strict("<sheetData/>");
    let input = workbook_with(&[("Data", &before)], None, ("", true));
    let (_, bytes) = written(&[OPEN, &filter("Data", r#""A1:B2""#), SAVE], Some(&input));
    assert_eq!(
        data(&bytes),
        strict(r#"<sheetData/><autoFilter ref="A1:B2"/>"#)
    );
    let book = zip_entry(&bytes, "xl/workbook.xml").unwrap();
    assert!(
        book.starts_with(&format!(r#"<workbook xmlns="{STRICT}""#)),
        "{book}"
    );
    assert_eq!(
        after_sheets(&bytes),
        r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Data!$A$1:$B$2</definedName></definedNames>"#
    );
}

#[test]
fn a_later_op_replaces_the_range_of_an_earlier_one() {
    let name = |range: &str| {
        format!(
            r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">{range}</definedName></definedNames>"#
        )
    };
    let input = workbook(&sheet("<sheetData/>"), "");
    let lines = [
        OPEN,
        &filter("Data", r#""A1:B2""#),
        &filter("Data", "null"),
        &filter("Data", r#""C1:D2""#),
        &filter("data", r#""E1:F2""#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        data(&bytes),
        sheet(r#"<sheetData/><autoFilter ref="E1:F2"/>"#)
    );
    assert_eq!(after_sheets(&bytes), name("Data!$E$1:$F$2"));
    let lines = [
        CREATE,
        ADD,
        &filter("Sheet1", r#""A1:B2""#),
        &filter("Sheet1", r#""E1:F2""#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, None);
    let added = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    assert!(added.ends_with(r#"<sheetData/><autoFilter ref="E1:F2"/></worksheet>"#));
    assert!(after_sheets(&bytes).starts_with(&name("Sheet1!$E$1:$F$2")));
}

#[test]
fn null_removes_the_filter_and_its_name() {
    let input = filtered();
    let (_, bytes) = written(&[OPEN, &filter("Data", "null"), SAVE], Some(&input));
    let (before, rest) = FILTERED.split_once("<autoFilter").unwrap();
    let (_, merges) = rest.split_once("<mergeCells").unwrap();
    assert_eq!(data(&bytes), sheet(&format!("{before}<mergeCells{merges}")));
    assert_eq!(after_sheets(&bytes), "");
    // On a sheet the session added, the filter an earlier op gave.
    let lines = [
        CREATE,
        ADD,
        &filter("Sheet1", r#""A1:B2""#),
        &filter("Sheet1", "null"),
        SAVE,
    ];
    let (_, with) = written(&lines, None);
    let (_, without) = written(&[CREATE, ADD, SAVE], None);
    assert_eq!(with, without);
}

#[test]
fn null_on_a_sheet_with_no_filter_changes_no_part() {
    // A `sortState` with no filter is the sort of a range, which stays.
    let body = sheet(r#"<sheetData/><sortState ref="A1:B2"/>"#);
    let names = r#"<definedNames><definedName name="Rate">1</definedName></definedNames>"#;
    let input = workbook(&body, names);
    let lines = [
        OPEN,
        &filter("Data", "null"),
        &filter("Plain", "null"),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(changed(&input, &bytes), Vec::<String>::new());
}

#[test]
fn null_removes_the_name_of_a_sheet_that_has_no_filter() {
    let input = workbook(
        &sheet("<sheetData/>"),
        &format!("<definedNames>{FILTER_NAME}</definedNames>"),
    );
    let (_, bytes) = written(&[OPEN, &filter("Data", "null"), SAVE], Some(&input));
    assert_eq!(after_sheets(&bytes), "");
    assert_eq!(changed(&input, &bytes), ["xl/workbook.xml"]);
}

#[test]
fn the_name_follows_the_sheet_it_is_for() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let set = filter("Data", r#""A1:B2""#);
    let rename = r#"{"op":"renameSheet","sheet":"Data","name":"It's new"}"#;
    let (_, bytes) = written(
        &[
            OPEN,
            &set,
            rename,
            r#"{"op":"moveSheet","sheet":"It's new","position":3}"#,
            SAVE,
        ],
        Some(&input),
    );
    let expected = r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="2" hidden="1">'It''s new'!$A$1:$B$2</definedName></definedNames>"#;
    assert_eq!(after_sheets(&bytes), expected);
    // The op names the sheet as an earlier `renameSheet` named it.
    let renamed = filter("it's NEW", r#""A1:B2""#);
    let (_, bytes) = written(&[OPEN, rename, &renamed, SAVE], Some(&input));
    assert_eq!(
        after_sheets(&bytes),
        expected.replace(r#"localSheetId="2""#, r#"localSheetId="0""#)
    );
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    let (_, bytes) = written(&[OPEN, &set, delete, SAVE], Some(&input));
    assert_eq!(after_sheets(&bytes), "");
}

#[test]
fn a_later_op_on_the_defined_name_wins() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let set = filter("Data", r#""A1:B2""#);
    let name = r#"{"op":"setDefinedName","name":"_xlnm._filterdatabase","scope":"Data","formula":"Data!$A$1:$B$5"}"#;
    let written_name = |range: &str| {
        format!(
            r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Data!{range}</definedName></definedNames>"#
        )
    };
    let filtered = sheet(r#"<sheetData/><autoFilter ref="A1:B2"/>"#);
    for (lines, expected) in [
        ([&set[..], name], written_name("$A$1:$B$5")),
        ([name, &set], written_name("$A$1:$B$2")),
    ] {
        let (_, bytes) = written(&[OPEN, lines[0], lines[1], SAVE], Some(&input));
        assert_eq!(after_sheets(&bytes), expected);
        assert_eq!(data(&bytes), filtered);
    }
    let remove = r#"{"op":"removeDefinedName","name":"_xlnm._FilterDatabase","scope":"Data"}"#;
    let (_, bytes) = written(&[OPEN, &set, remove, SAVE], Some(&input));
    assert_eq!(after_sheets(&bytes), "");
    assert_eq!(data(&bytes), filtered);
}

#[test]
fn a_filter_is_taken_before_and_after_the_rows_are_replaced() {
    let input = std::fs::read(fixture("chart.xlsx")).unwrap();
    let replace = r#"{"op":"replaceRows","sheet":"Sheet1","rows":[{"cells":[1,2]}]}"#;
    let set = filter("Sheet1", r#""A1:B1""#);
    let (_, before) = written(&[OPEN, &set, replace, SAVE], Some(&input));
    let (_, after) = written(&[OPEN, replace, &set, SAVE], Some(&input));
    let sheet = data(&before);
    assert!(sheet.contains(r#"<autoFilter ref="A1:B1"/>"#), "{sheet}");
    assert!(sheet.contains(r#"<c r="B1"><v>2</v></c></row></sheetData>"#));
    assert_eq!(before, after);
}

#[test]
fn an_op_that_is_not_valid_is_a_fault_at_its_key() {
    let invalid =
        |reason: &str, hint: &str, pointer: &str| fault("op_invalid", reason, hint, 3, pointer);
    let cases = [
        ("", invalid("required", "range", "")),
        (
            r#","range":7"#,
            invalid("wrong_type", "a string or null", "/range"),
        ),
        (r#","range":"A:B""#, invalid("not_range", "", "/range")),
        (
            r#","range":"B2:B2""#,
            invalid("single_cell_range", "", "/range"),
        ),
        (
            r#","range":"A1:B2","ref":"A1""#,
            invalid("unknown_key", "", "/ref"),
        ),
    ];
    for (keys, expected) in cases {
        let op = format!(r#"{{"op":"autoFilter","sheet":"Sheet1"{keys}}}"#);
        assert_eq!(
            found(&[CREATE, ADD, &op, SAVE], None),
            expected,
            "added: {keys}"
        );
        let on_data = op.replace("Sheet1", "Data");
        let input = workbook(&sheet("<sheetData/>"), "");
        let mut two = expected;
        two["location"]["line"] = json!(2);
        assert_eq!(found(&[OPEN, &on_data, SAVE], Some(&input)), two, "{keys}");
    }
}

#[test]
fn a_sheet_that_is_missing_or_not_a_worksheet_is_refused() {
    let input = workbook(&sheet("<sheetData/>"), "");
    for range in [r#""A1:B2""#, "null"] {
        for (name, reason) in [("Nope", "sheet_missing"), ("Chart", "not_worksheet")] {
            assert_eq!(
                found(&[OPEN, &filter(name, range), SAVE], Some(&input)),
                fault("op_refused", reason, "", 2, "/sheet"),
                "{name} {range}"
            );
        }
    }
}

#[test]
fn a_filter_whose_name_would_be_the_65537th_is_refused() {
    let names: String = (0..65_536)
        .map(|n| format!(r#"<definedName name="n_{n}">1</definedName>"#))
        .collect();
    let input = workbook(
        &sheet("<sheetData/>"),
        &format!("<definedNames>{names}</definedNames>"),
    );
    assert_eq!(
        found(&[OPEN, &filter("Data", r#""A1:B2""#), SAVE], Some(&input)),
        fault("op_refused", "defined_names_too_many", "", 2, "")
    );
}

#[test]
fn a_range_that_shares_a_cell_with_a_table_is_refused_at_the_save() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let refused = |hint: &str, line| fault("op_refused", "auto_filter_table", hint, line, "/range");
    for (range, table) in [
        (r#""A1:J10""#, "J10:K12"),
        (r#""K12:L13""#, "J10:K12"),
        // A table with no header row.
        (r#""N3:N9""#, "M1:N3"),
    ] {
        assert_eq!(
            found(&[OPEN, &filter("Data", range), SAVE], Some(&input)),
            refused(table, 2),
            "{range}"
        );
    }
    // The other sheets have no table, and ranges beside the tables share no
    // cell with them.
    for (name, range) in [
        ("Plain", r#""A1:N20""#),
        ("Data", r#""A1:I20""#),
        ("Data", r#""J1:L9""#),
        ("Data", r#""J13:N20""#),
        ("Data", r#""L1:L20""#),
    ] {
        written(&[OPEN, &filter(name, range), SAVE], Some(&input));
    }
    // Only the last range is looked at, at the line of its op.
    let over = filter("Data", r#""J10:K12""#);
    let beside = filter("Data", r#""A1:B2""#);
    let none = filter("Data", "null");
    written(&[OPEN, &over, &beside, SAVE], Some(&input));
    written(&[OPEN, &over, &none, SAVE], Some(&input));
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    written(&[OPEN, &over, delete, SAVE], Some(&input));
    assert_eq!(
        found(&[OPEN, &beside, &over, SAVE], Some(&input)),
        refused("J10:K12", 3)
    );
    // A fault of a later op comes first.
    let later = filter("Nope", "null");
    assert_eq!(
        found(&[OPEN, &over, &later, SAVE], Some(&input)),
        fault("op_refused", "sheet_missing", "", 3, "/sheet")
    );
}

#[test]
fn an_overlap_of_a_merge_with_a_table_is_reported_before_the_one_of_the_filter() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let merge = r#"{"op":"merge","sheet":"Data","range":"K12:L13"}"#;
    let over = filter("Data", r#""J10:K12""#);
    let mut expected = fault("op_refused", "merge_table", "J10:K12", 3, "/range");
    expected["args"]["op"] = json!("merge");
    assert_eq!(found(&[OPEN, &over, merge, SAVE], Some(&input)), expected);
}

#[test]
fn a_filter_the_workbook_holds_in_an_alternate_content_is_not_left_there_in_silence() {
    for content in [
        r#"<mc:Choice Requires="x"><autoFilter ref="A1:B2"/></mc:Choice>"#,
        r#"<mc:Choice Requires="x"/><mc:Fallback><autoFilter ref="A1:B2"/></mc:Fallback>"#,
    ] {
        let body = sheet(&format!(
            r#"<sheetData/><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:x="urn:x">{content}</mc:AlternateContent>"#
        ));
        let offset = body.find("<mc:AlternateContent").unwrap();
        let input = workbook(&body, "");
        for range in [r#""A1:C9""#, "null"] {
            assert_eq!(
                found(&[OPEN, &filter("Data", range), SAVE], Some(&input)),
                json!({
                    "code": "xml_schema_invalid",
                    "args": {"offset": offset, "reason": "unexpected_element", "name": "autoFilter"},
                    "location": {"part": format!("/{DATA}")},
                }),
                "{range} {content}"
            );
        }
    }
}

/// A filter by icon as Excel keeps it: an `mc:AlternateContent` in the
/// `filterColumn` (MS-XLSX 2.2.4.12).
const BY_ICON: &str = concat!(
    r#"<autoFilter ref="A1:B9"><filterColumn colId="0">"#,
    r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
    r#"<mc:Choice Requires="x14" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">"#,
    r#"<x14:iconFilter iconSet="3Arrows"/></mc:Choice>"#,
    r#"<mc:Fallback><customFilters><customFilter val="1"/></customFilters></mc:Fallback>"#,
    r#"</mc:AlternateContent></filterColumn></autoFilter>"#,
);

/// A filter with a sort by icon beside it: an `mc:AlternateContent` in the
/// `sortState` (MS-XLSX 2.2.4.12).
const SORTED_BY_ICON: &str = concat!(
    r#"<autoFilter ref="A1:B9"/><sortState ref="A2:B9">"#,
    r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
    r#"<mc:Choice Requires="x14" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">"#,
    r#"<x14:sortCondition sortBy="icon" ref="B2:B9" iconSet="3Arrows"/></mc:Choice>"#,
    r#"<mc:Fallback><sortCondition ref="B2:B9"/></mc:Fallback>"#,
    r#"</mc:AlternateContent></sortState>"#,
);

/// Replaces and removes the filter of a sheet whose filter is `old`: nothing of
/// it stays.
fn replaced_and_removed(old: &str) {
    let body = |filter: &str| sheet(&format!("<sheetData/>{filter}<pageMargins/>"));
    let input = workbook(&body(old), "");
    for (range, expected) in [(r#""A1:C9""#, r#"<autoFilter ref="A1:C9"/>"#), ("null", "")] {
        let (_, bytes) = written(&[OPEN, &filter("Data", range), SAVE], Some(&input));
        assert_eq!(zip_entry(&bytes, DATA).unwrap(), body(expected), "{range}");
    }
}

/// Adds a table to a sheet whose filter is `kept`, of the range `A1:B9`: beside
/// it the table is written and the filter is as it was, over it the table is
/// refused.
fn takes_a_table_beside(kept: &str) {
    let table = |at: &str| {
        format!(
            r#"{{"op":"addTable","sheet":"Data","name":"Sales","at":"{at}","columns":["a","b"]}}"#
        )
    };
    let body =
        |rows: &str, parts: &str| sheet(&format!("<sheetData>{rows}</sheetData>{kept}{parts}"));
    let input = workbook(&body("", ""), "");
    let (_, bytes) = written(&[OPEN, &table("E1"), SAVE], Some(&input));
    let header = r#"<row r="1"><c r="E1" t="inlineStr"><is><t>a</t></is></c><c r="F1" t="inlineStr"><is><t>b</t></is></c></row>"#;
    let parts =
        format!(r#"<tableParts count="1"><tablePart xmlns:r="{R}" r:id="rId3"/></tableParts>"#);
    assert_eq!(zip_entry(&bytes, DATA).unwrap(), body(header, &parts));
    let mut expected = fault("op_refused", "auto_filter_table", "A1:B9", 2, "/at");
    expected["args"]["op"] = json!("addTable");
    assert_eq!(found(&[OPEN, &table("B9"), SAVE], Some(&input)), expected);
}

#[test]
fn a_filter_by_icon_is_replaced_and_removed_whole() {
    replaced_and_removed(BY_ICON);
}

#[test]
fn a_sort_by_icon_is_removed_whole_with_the_filter() {
    replaced_and_removed(SORTED_BY_ICON);
}

#[test]
fn a_table_is_added_beside_a_filter_by_icon() {
    takes_a_table_beside(BY_ICON);
}

#[test]
fn a_table_is_added_beside_a_sort_by_icon() {
    takes_a_table_beside(SORTED_BY_ICON);
}
