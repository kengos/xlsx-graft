//! The formulas of the cells a session writes end to end through the public
//! functions: what a `formula` cell is written as in a sheet the session
//! added (with its `result`, as an array formula or a dynamic array), the
//! workbook that is calculated again when it is opened, the metadata part a
//! dynamic array refers to, what changes when the targets name an application
//! other than Excel, and each way a formula is refused or not valid, with its
//! place in the op.

use super::{fixture as fixture_path, path_report};
use crate::support::{FIXTURES, main_rels, package, played, rel_of, rels, zip_entry};
use serde_json::{Value, json};

const CREATE: &str = r#"{"op":"create"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"Data"}"#;
const SHEET: &str = "xl/worksheets/sheet2.xml";
const RESULTS: &str =
    r#"{"op":"rows","sheet":"Data","rows":[{"cells":[1,2,{"formula":"SUM(A1:B1)","result":3}]}]}"#;
const SPILL: &str = r#"{"op":"cell","sheet":"Data","at":"E2","formula":"SEQUENCE(1,3)"}"#;
const ARRAY: &str = r#"{"op":"cell","sheet":"Data","at":"A3","formula":"A1:B1*2","array":"A3:B3"}"#;

/// The metadata part the engine adds to a workbook that has none: the one
/// Excel writes for a dynamic array.
const METADATA: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
    r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray"><metadataTypes count="1"><metadataType name="XLDAPR" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1"/></metadataTypes><futureMetadata name="XLDAPR" count="1"><bk><extLst><ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}"><xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata><cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata></metadata>"#
);

fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// The result and the workbook of a session that is `ok`.
fn written(lines: &[&str], input: Option<&[u8]>) -> (Value, Vec<u8>) {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], true, "{report}");
    (report, bytes.unwrap())
}

/// The first diagnostic of a session that is not `ok`: its code, its `args`,
/// the line and the pointer of its location.
fn found(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    json!({
        "code": first["code"],
        "args": first["args"],
        "line": first["location"]["line"],
        "pointer": first["location"]["pointer"],
    })
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).unwrap()
}

/// The text of `text` from the first `from` to the end of the first `to`
/// after it.
fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap();
    let end = start + text[start..].find(to).unwrap() + to.len();
    &text[start..end]
}

fn entry(bytes: &[u8], name: &str) -> String {
    zip_entry(bytes, name).unwrap()
}

#[test]
fn formulas_of_rows_and_cells_are_written_and_the_workbook_is_calculated_when_it_is_opened() {
    let (report, bytes) = written(&[CREATE, ADD, RESULTS, SPILL, ARRAY, SAVE], None);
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
            "stylesPart": {"cellFormats": 1, "cellFormatsAdded": 0},
            "sheets": [{"name": "Data", "added": true, "firstRow": 1, "lastRow": 3, "rowsOp": null}]
        })
    );
    let sheet = entry(&bytes, SHEET);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c>"#,
            r#"<c r="C1"><f>SUM(A1:B1)</f><v>3</v></c></row>"#,
            r#"<row r="2"><c r="E2" cm="1"><f t="array" ref="E2">_xlfn.SEQUENCE(1,3)</f></c></row>"#,
            r#"<row r="3"><c r="A3"><f t="array" ref="A3:B3">A1:B1*2</f></c></row></sheetData>"#
        )
    );
    let book = entry(&bytes, "xl/workbook.xml");
    assert_eq!(
        between(&book, "<calcPr", "/>"),
        r#"<calcPr fullCalcOnLoad="1"/>"#
    );
    assert_eq!(entry(&bytes, "xl/metadata.xml"), METADATA);
    let rels = entry(&bytes, "xl/_rels/workbook.xml.rels");
    assert!(
        rels.contains(r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata" Target="metadata.xml""#),
        "{rels}"
    );
    let types = entry(&bytes, "[Content_Types].xml");
    assert!(
        types.contains(r#"<Override PartName="/xl/metadata.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml"/>"#),
        "{types}"
    );
}

#[test]
fn a_session_that_writes_no_formula_does_not_ask_for_a_calculation_or_add_metadata() {
    let rows = r#"{"op":"rows","sheet":"Data","rows":[{"cells":[1,{"string":"=A1"}]}]}"#;
    let (_, bytes) = written(&[CREATE, ADD, rows, SAVE], None);
    let book = entry(&bytes, "xl/workbook.xml");
    assert!(!book.contains("fullCalcOnLoad"), "{book}");
    assert_eq!(zip_entry(&bytes, "xl/metadata.xml"), None);
}

#[test]
fn a_result_is_written_as_a_number_a_string_or_a_boolean_and_left_out_when_not_given() {
    let rows = json!({"op": "rows", "sheet": "Data", "rows": [{"cells": [
        {"formula": "1+1", "result": 2},
        {"formula": "\"a\"&\"b\"", "result": "ab"},
        {"formula": "1=1", "result": true},
        {"formula": "A1*0.75", "result": 1.5},
        {"formula": "2*2"},
    ]}]})
    .to_string();
    let (_, bytes) = written(&[CREATE, ADD, &rows, SAVE], None);
    let sheet = entry(&bytes, SHEET);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c>"#,
            r#"<c r="B1" t="str"><f>"a"&amp;"b"</f><v>ab</v></c>"#,
            r#"<c r="C1" t="b"><f>1=1</f><v>1</v></c>"#,
            r#"<c r="D1"><f>A1*0.75</f><v>1.5</v></c>"#,
            r#"<c r="E1"><f>2*2</f></c></row></sheetData>"#
        )
    );
}

#[test]
fn an_array_formula_has_the_range_of_its_array_whichever_way_the_corners_are_written() {
    let cells = [
        r#"{"op":"cell","sheet":"Data","at":"A1","formula":"B1:B3","array":"A1:A3"}"#,
        r#"{"op":"cell","sheet":"Data","at":"C1","formula":"B1:B3","array":"C1"}"#,
        r#"{"op":"cell","sheet":"Data","at":"G1","formula":"SEQUENCE(2)","array":"G1:G2"}"#,
        r#"{"op":"cell","sheet":"Data","at":"D5","formula":"B1:B3","array":"E7:D5"}"#,
    ];
    let (_, bytes) = written(
        &[CREATE, ADD, cells[0], cells[1], cells[2], cells[3], SAVE],
        None,
    );
    let sheet = entry(&bytes, SHEET);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A3">B1:B3</f></c>"#,
            r#"<c r="C1"><f t="array" ref="C1">B1:B3</f></c>"#,
            r#"<c r="G1" cm="1"><f t="array" ref="G1:G2">_xlfn.SEQUENCE(2)</f></c></row>"#,
            r#"<row r="5"><c r="D5"><f t="array" ref="D5:E7">B1:B3</f></c></row></sheetData>"#
        )
    );
}

#[test]
fn a_dynamic_array_uses_the_number_of_the_metadata_part_the_workbook_has_and_keeps_the_part_unchanged()
 {
    let input = fixture("dynamic-array.xlsx");
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"SEQUENCE(3)"}"#;
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let (report, bytes) = written(&[OPEN, add, cell, SAVE], Some(&input));
    assert_eq!(
        report["sheets"][1],
        json!({"name": "Added", "added": true, "firstRow": 1, "lastRow": 1, "rowsOp": null})
    );
    let sheet = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1" cm="1"><f t="array" ref="A1">_xlfn.SEQUENCE(3)</f></c></row></sheetData>"#
    );
    assert_eq!(
        entry(&bytes, "xl/metadata.xml"),
        entry(&input, "xl/metadata.xml")
    );
    let book = entry(&bytes, "xl/workbook.xml");
    assert_eq!(
        between(&book, "<calcPr", "/>"),
        r#"<calcPr calcId="181029" fullCalcOnLoad="1"/>"#
    );
    assert_eq!(zip_entry(&bytes, "xl/calcChain.xml"), None);
    let types = entry(&bytes, "[Content_Types].xml");
    assert!(!types.contains("calcChain"), "{types}");
    // The sheet the workbook had keeps the values Excel calculated.
    let first = entry(&bytes, "xl/worksheets/sheet1.xml");
    let had = entry(&input, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&first, "<sheetData>", "</sheetData>"),
        between(&had, "<sheetData>", "</sheetData>")
    );
}

#[test]
fn a_metadata_part_that_lacks_the_dynamic_array_entries_is_written_again_with_them() {
    let input = fixture("formulas.xlsx");
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"SEQUENCE(3)"}"#;
    let (_, bytes) = written(&[OPEN, add, cell, SAVE], Some(&input));
    let before = entry(&input, "xl/metadata.xml");
    let after = entry(&bytes, "xl/metadata.xml");
    assert!(!before.contains("XLDAPR"));
    assert_eq!(
        after,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:xlrd="http://schemas.microsoft.com/office/spreadsheetml/2017/richdata"><metadataTypes count="2"><metadataType name="XLRICHVALUE" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1"/><metadataType name="XLDAPR" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1"/></metadataTypes><futureMetadata name="XLRICHVALUE" count="1"><bk><extLst><ext uri="{3e2802c4-a4d2-4d8b-9148-e3be6c30e623}"><xlrd:rvb i="0"/></ext></extLst></bk></futureMetadata><futureMetadata name="XLDAPR" count="1"><bk><extLst><ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}"><xda:dynamicArrayProperties xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray" fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata><cellMetadata count="1"><bk><rc t="2" v="0"/></bk></cellMetadata><valueMetadata count="1"><bk><rc t="1" v="0"/></bk></valueMetadata></metadata>"#
        )
    );
    let sheet = entry(&bytes, "xl/worksheets/sheet5.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1" cm="1"><f t="array" ref="A1">_xlfn.SEQUENCE(3)</f></c></row></sheetData>"#
    );
}

/// The `open` op whose rules name LibreOffice besides Excel.
const OPEN_FOR_LIBREOFFICE: &str =
    r#"{"op":"open","rules":{"targets":["excel >= 2024","libreoffice >= 24.8"]}}"#;

/// The nine findings of `formulas.xlsx` under the targets of
/// `OPEN_FOR_LIBREOFFICE`, which lists LibreOffice versions that lack, or are
/// not confirmed to have, the functions `formulas.xlsx` calls: eight of them are
/// `target_function_unsupported` and `H24` is `function_dangerous`. The input
/// has them, so they are carried.
const LIBREOFFICE_CARRIED: &str = r#"[{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"LAMBDA","requires":"","unsupported":"24.8, 25.2, 25.8, 26.2, 26.8","unverified":""},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than LAMBDA so the workbook works in libreoffice"},"location":{"part":"/xl/workbook.xml","place":"definedName MyLambda"},"message":"a formula calls LAMBDA; targets lists libreoffice versions that lack it (24.8, 25.2, 25.8, 26.2, 26.8); 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"FILTER","requires":"dynamic_array","unsupported":"","unverified":"24.8, 25.2, 25.8, 26.2, 26.8"},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than FILTER so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H1"},"message":"a formula calls FILTER; targets lists libreoffice versions that are not confirmed to have it (24.8, 25.2, 25.8, 26.2, 26.8); in some of them, it needs dynamic_array as well, which is missing or not confirmed there; 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"SEQUENCE","requires":"dynamic_array","unsupported":"","unverified":"24.8, 25.2, 25.8, 26.2, 26.8"},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than SEQUENCE so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"J1"},"message":"a formula calls SEQUENCE; targets lists libreoffice versions that are not confirmed to have it (24.8, 25.2, 25.8, 26.2, 26.8); in some of them, it needs dynamic_array as well, which is missing or not confirmed there; 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"SORT","requires":"dynamic_array","unsupported":"","unverified":"24.8, 25.2, 25.8, 26.2, 26.8"},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than SORT so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H5"},"message":"a formula calls SORT; targets lists libreoffice versions that are not confirmed to have it (24.8, 25.2, 25.8, 26.2, 26.8); in some of them, it needs dynamic_array as well, which is missing or not confirmed there; 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":2,"fallback":"unknown","name":"LAMBDA","requires":"","unsupported":"24.8, 25.2, 25.8, 26.2, 26.8","unverified":""},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than LAMBDA so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H9"},"message":"a formula calls LAMBDA; targets lists libreoffice versions that lack it (24.8, 25.2, 25.8, 26.2, 26.8); 2 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"BYROW","requires":"","unsupported":"24.8, 25.2, 25.8, 26.2, 26.8","unverified":""},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than BYROW so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H11"},"message":"a formula calls BYROW; targets lists libreoffice versions that lack it (24.8, 25.2, 25.8, 26.2, 26.8); 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"MAP","requires":"","unsupported":"24.8, 25.2, 25.8, 26.2, 26.8","unverified":""},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than MAP so the workbook works in libreoffice"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H14"},"message":"a formula calls MAP; targets lists libreoffice versions that lack it (24.8, 25.2, 25.8, 26.2, 26.8); 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"app":"libreoffice","count":1,"fallback":"unknown","name":"LAMBDA","requires":"","unsupported":"24.8, 25.2, 25.8, 26.2, 26.8","unverified":""},"code":"target_function_unsupported","decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than LAMBDA so the workbook works in libreoffice"},"location":{"definedName":"MyLambda","part":"/xl/worksheets/sheet1.xml","place":"H17"},"message":"a formula calls LAMBDA; targets lists libreoffice versions that lack it (24.8, 25.2, 25.8, 26.2, 26.8); 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"},{"args":{"count":1,"name":"WEBSERVICE","reason":"it sends data to, or reads data from, a service on the network"},"code":"function_dangerous","decidedBy":{"kind":"default"},"fix":{"add":"WEBSERVICE","in":"template","list":"functions.allow"},"location":{"part":"/xl/worksheets/sheet1.xml","place":"H24"},"message":"a formula calls, or may call, WEBSERVICE, which the engine finds dangerous (it sends data to, or reads data from, a service on the network), so it is denied unless the template allows it; 1 time(s), the first here","origin":"verify/src/formulas/found.rs:74","severity":"error"}]"#;

/// The result of the session that opens `formulas.xlsx` with
/// `OPEN_FOR_LIBREOFFICE`, adds the sheet `Added` with two formulas and merges
/// `AA1000:AB1001`: the findings of the input are carried and the session is
/// `ok`.
fn libreoffice_result() -> Value {
    let carried: Value = serde_json::from_str(LIBREOFFICE_CARRIED).unwrap();
    let sheet = |name: &str, added: bool, rows: Value| {
        json!({
            "name": name,
            "added": added,
            "firstRow": rows[0],
            "lastRow": rows[1],
            "rowsOp": null,
        })
    };
    let none = || json!([null, null]);
    json!({
        "ok": true,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 9, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [],
        "carriedDiagnostics": carried,
        "stylesPart": {"cellFormats": 1, "cellFormatsAdded": 0},
        "sheets": [
            sheet("Sheet1", false, none()),
            sheet("Sheet2", false, none()),
            sheet("it's", false, none()),
            sheet("a b", false, none()),
            sheet("Added", true, json!([1, 2])),
        ],
    })
}

#[test]
fn targets_that_name_another_application_than_excel_remove_the_cached_values_and_do_not_write_the_results()
 {
    let input = fixture("formulas.xlsx");
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+2","result":3}"#;
    let rows = r#"{"op":"rows","sheet":"Added","rows":[{"row":2,"cells":[{"formula":"A1*2","result":6}]}]}"#;
    let merge = r#"{"op":"merge","sheet":"Sheet1","range":"AA1000:AB1001"}"#;
    let (report, bytes) = written(
        &[OPEN_FOR_LIBREOFFICE, add, cell, rows, merge, SAVE],
        Some(&input),
    );
    assert_eq!(report, libreoffice_result());
    let added = entry(&bytes, "xl/worksheets/sheet5.xml");
    assert_eq!(
        between(&added, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1"><f>1+2</f></c></row><row r="2"><c r="A2"><f>A1*2</f></c></row></sheetData>"#
    );
    let app = entry(&bytes, "docProps/app.xml");
    assert!(
        app.contains("<Application>xlsx-graft</Application>"),
        "{app}"
    );
    // The sheet the workbook had, which the `merge` also edits, has the
    // cached value of each formula cell removed.
    let first = entry(&bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&first, "<sheetData>", "</sheetData>"),
        r##"<sheetData><row r="1" spans="1:10"><c r="A1"><v>1</v></c><c r="B1"><v>1</v></c><c r="D1" t="s"><v>0</v></c><c r="E1" t="s"><v>1</v></c><c r="F1" t="s"><v>2</v></c><c r="G1" t="s"><v>3</v></c><c r="H1"><f>_xlfn._xlws.FILTER(A1:A3,B1:B3&gt;1)</f></c><c r="J1"><f>_xlfn.SEQUENCE(3)</f></c></row><row r="2" spans="1:10"><c r="A2"><v>2</v></c><c r="B2"><v>2</v></c><c r="D2"><v>2</v></c><c r="E2"><v>2</v></c><c r="F2"><v>2</v></c><c r="G2"><f>#REF!&amp;T[[#This Row],[a"b]]</f></c></row><row r="3" spans="1:10"><c r="A3"><v>3</v></c><c r="B3"><v>3</v></c><c r="D3"><v>3</v></c><c r="E3"><v>3</v></c><c r="F3"><v>3</v></c><c r="G3"><f>#REF!&amp;T[[#This Row],[a"b]]</f></c></row><row r="5" spans="1:10"><c r="H5"><f>_xlfn._xlws.SORT(A1:A3)</f></c></row><row r="9" spans="1:10"><c r="H9"><f>_xlfn.LAMBDA(_xlpm.x,_xlpm.x+1)(A1)</f></c></row><row r="10" spans="1:10"><c r="H10"><f>_xlfn.LET(_xlpm.v,A1,_xlpm.v*2)</f></c></row><row r="11" spans="1:10"><c r="H11"><f>_xlfn.BYROW(A1:B3,_xleta.SUM)</f></c></row><row r="14" spans="1:10"><c r="H14"><f>_xlfn.MAP(A1:A3,_xlfn.LAMBDA(_xlpm.x,_xlpm.x*2))</f></c></row><row r="17" spans="8:8"><c r="H17"><f>MyLambda(A1)</f></c></row><row r="18" spans="8:8"><c r="H18"><f>SUM(#REF!)</f></c></row><row r="19" spans="8:8"><c r="H19"><f>SUM(T[a"b])</f></c></row><row r="20" spans="8:8"><c r="H20"><f>SUM(T[x'[y']])</f></c></row><row r="21" spans="8:8"><c r="H21"><f>'it''s'!A1+'a b'!A1</f></c></row><row r="22" spans="8:8"><c r="H22"><f>SUM(Sheet1:Sheet2!A1)</f></c></row><row r="24" spans="8:8"><c r="H24" vm="1"><f ca="1">_xlfn.WEBSERVICE("https://example.com")</f></c></row><row r="25" spans="8:8"><c r="H25"><f>SUM(_xlfn.ANCHORARRAY(J1))</f></c></row><row r="26" spans="8:8"><c r="H26"><f>A1:A3</f></c></row><row r="27" spans="8:8"><c r="H27"><f>LOG10(100)+Rate</f></c></row><row r="28" spans="8:8"><c r="H28"><f>IF(TRUE,"SUM(""x"")",0)</f></c></row><row r="29" spans="8:8"><c r="H29"><f>SUM({1,2;3,4})</f></c></row></sheetData>"##
    );
    assert!(
        first.contains(r#"<mergeCell ref="AA1000:AB1001"/>"#),
        "{first}"
    );
    let book = entry(&bytes, "xl/workbook.xml");
    assert_eq!(
        between(&book, "<calcPr", "/>"),
        r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#
    );
}

#[test]
fn targets_that_name_another_application_than_excel_remove_the_values_of_the_cells_an_array_spilled_to()
 {
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"C1:C2","array":"A1:A2"}"#;
    let value = r#"{"op":"cell","sheet":"Added","at":"A2","value":7}"#;
    let (_, bytes) = written(
        &[OPEN_FOR_LIBREOFFICE, add, cell, value, SAVE],
        Some(&fixture("dynamic-array.xlsx")),
    );
    // The sheet the session added keeps the value an op wrote in the range.
    let added = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(
        between(&added, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A2">C1:C2</f></c></row><row r="2"><c r="A2"><v>7</v></c></row></sheetData>"#
    );
    let sheet = entry(&bytes, "xl/worksheets/sheet1.xml");
    // The numbers of column B are typed in, not calculated, so they stay.
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1" spans="1:6"><c r="A1" cm="1"><f t="array" ref="A1:A5">_xlfn.SEQUENCE(5)</f></c><c r="B1"><v>3</v></c><c r="C1" cm="1"><f t="array" ref="C1:C4">_xlfn._xlws.SORT(B1:B4)</f></c><c r="D1" cm="1"><f t="array" ref="D1:D2">_xlfn._xlws.FILTER(B1:B4,B1:B4&gt;2)</f></c><c r="E1" cm="1"><f t="array" ref="E1:E2">_xlfn.UNIQUE({1;1;2})</f></c><c r="F1"><f>SUM(_xlfn.ANCHORARRAY(A1))</f></c></row><row r="2" spans="1:6"><c r="A2"></c><c r="B2"><v>1</v></c><c r="C2"></c><c r="D2"></c><c r="E2"></c></row><row r="3" spans="1:6"><c r="A3"></c><c r="B3"><v>4</v></c><c r="C3"></c></row><row r="4" spans="1:6"><c r="A4"></c><c r="B4"><v>2</v></c><c r="C4"></c></row><row r="5" spans="1:6"><c r="A5"></c></row></sheetData>"#
    );
}

#[test]
fn targets_that_name_another_application_than_excel_carry_the_findings_of_the_input_when_written_to_a_file()
 {
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+2","result":3}"#;
    let rows = r#"{"op":"rows","sheet":"Added","rows":[{"row":2,"cells":[{"formula":"A1*2","result":6}]}]}"#;
    let merge = r#"{"op":"merge","sheet":"Sheet1","range":"AA1000:AB1001"}"#;
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let session = [OPEN_FOR_LIBREOFFICE, add, cell, rows, merge, SAVE];
    let report = path_report(&session, Some(&fixture_path("formulas.xlsx")), &output);
    assert_eq!(report, libreoffice_result());
    let (_, in_memory) = written(&session, Some(&fixture("formulas.xlsx")));
    assert_eq!(std::fs::read(&output).unwrap(), in_memory);
}

#[test]
fn the_same_ops_under_excel_targets_write_the_results_and_keep_the_cached_values_and_the_application()
 {
    let input = fixture("formulas.xlsx");
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+2","result":3}"#;
    let (_, bytes) = written(&[OPEN, add, cell, SAVE], Some(&input));
    let added = entry(&bytes, "xl/worksheets/sheet5.xml");
    assert_eq!(
        between(&added, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1"><f>1+2</f><v>3</v></c></row></sheetData>"#
    );
    let app = entry(&bytes, "docProps/app.xml");
    assert!(
        app.contains("<Application>Microsoft Macintosh Excel</Application>"),
        "{app}"
    );
    let first = entry(&bytes, "xl/worksheets/sheet1.xml");
    let had = entry(&input, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&first, "<sheetData>", "</sheetData>"),
        between(&had, "<sheetData>", "</sheetData>")
    );
}

#[test]
fn targets_that_name_another_application_leave_a_workbook_with_no_formula_as_it_is() {
    let input = fixture("formulas.xlsx");
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let (_, bytes) = written(&[OPEN_FOR_LIBREOFFICE, add, SAVE], Some(&input));
    let first = entry(&bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(first, entry(&input, "xl/worksheets/sheet1.xml"));
    let app = entry(&bytes, "docProps/app.xml");
    assert!(
        app.contains("<Application>Microsoft Macintosh Excel</Application>"),
        "{app}"
    );
}

/// A workbook of the worksheets `One` and `Two`, each with a formula cell
/// that holds the value Excel calculated.
fn two_sheets() -> Vec<u8> {
    const SHEET: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    const BOOK: &str = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/><sheet name="Two" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    const CELLS: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f><v>4</v></c></row></sheetData></worksheet>"#;
    let rels = rels(&format!(
        "{}{}",
        rel_of("rId1", SHEET, "worksheets/sheet1.xml"),
        rel_of("rId2", SHEET, "worksheets/sheet2.xml")
    ));
    package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", BOOK),
        ("xl/_rels/workbook.xml.rels", &rels),
        ("xl/worksheets/sheet1.xml", CELLS),
        ("xl/worksheets/sheet2.xml", CELLS),
    ])
}

#[test]
fn a_worksheet_that_no_op_names_has_the_cached_values_of_its_formulas_removed_for_another_application()
 {
    let input = two_sheets();
    let merge = r#"{"op":"merge","sheet":"One","range":"D1:E2"}"#;
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+2"}"#;
    let ops = [OPEN_FOR_LIBREOFFICE, merge, add, cell, SAVE];
    let (_, bytes) = written(&ops, Some(&input));
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let sheet = entry(&bytes, name);
        assert_eq!(
            between(&sheet, "<sheetData>", "</sheetData>"),
            r#"<sheetData><row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f></c></row></sheetData>"#,
            "{name}"
        );
    }
    // Under Excel's targets the same workbook keeps the value in both.
    let ops = [OPEN, merge, add, cell, SAVE];
    let (_, bytes) = written(&ops, Some(&input));
    let kept = entry(&bytes, "xl/worksheets/sheet2.xml");
    assert_eq!(
        between(&kept, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f><v>4</v></c></row></sheetData>"#
    );
}

#[test]
fn a_wrong_result_is_checked_though_not_written_when_targets_name_another_application() {
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let cell = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+2","result":[1]}"#;
    let (report, bytes) = run(
        &[OPEN_FOR_LIBREOFFICE, add, cell, SAVE],
        Some(&fixture("formulas.xlsx")),
    );
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    let mut diagnostics = report["diagnostics"].clone();
    diagnostics[0].as_object_mut().unwrap().remove("origin");
    assert_eq!(
        diagnostics,
        json!([{
            "code": "op_invalid",
            "severity": "error",
            "message": "the op has a value that is not a number, a string or a boolean",
            "args": {"reason": "wrong_type", "op": "cell", "hint": "a number, a string or a boolean"},
            "location": {"line": 3, "pointer": "/result"},
            "decidedBy": null,
            "fix": null
        }]),
        "{report}"
    );
}

/// The `op_invalid` a `cell` op with the JSON `cell` (after `op`, `sheet` and
/// `at`) gives at `at`, as `found` says it, for the session that is the
/// created workbook with the sheet `Data` and that op on line 3.
fn invalid_cell(at: &str, cell: &str) -> Value {
    let op = format!(r#"{{"op":"cell","sheet":"Data","at":"{at}",{cell}}}"#);
    found(&[CREATE, ADD, &op], None)
}

/// As [`invalid_cell`] for the `rows` op of one row holding `cells`.
fn invalid_rows(cells: &str) -> Value {
    let op = format!(r#"{{"op":"rows","sheet":"Data","rows":[{{"cells":[{cells}]}}]}}"#);
    found(&[CREATE, ADD, &op], None)
}

/// What `found` says of an `op_invalid` of the op `op` on line 3.
fn invalid(op: &str, reason: &str, hint: &str, pointer: &str) -> Value {
    json!({
        "code": "op_invalid",
        "args": {"reason": reason, "op": op, "hint": hint},
        "line": 3,
        "pointer": pointer,
    })
}

#[test]
fn a_formula_that_prepare_refuses_is_invalid_at_its_key_of_a_cell_op_and_its_cell_of_a_rows_op() {
    let too_long = format!(r#""formula":"{}1""#, "1+".repeat(4_100));
    let cases = [
        (
            r#""formula":"=SUM(A1)""#,
            "formula_leading_equals",
            "",
            "/formula",
        ),
        (r#""formula":"\"a""#, "formula_malformed", "", "/formula"),
        (
            r#""formula":"ENCODEURL(A1)""#,
            "formula_prefix_unknown",
            "ENCODEURL",
            "/formula",
        ),
        (
            r#""formula":"SUM (A1)""#,
            "formula_space_before_paren",
            "SUM(",
            "/formula",
        ),
        (
            r#""formula":"LAMBDA([x],y,x)(,1)""#,
            "formula_required_after_optional",
            "Y",
            "/formula",
        ),
        (
            r#""formula":"A1#""#,
            "formula_spill_operator",
            "ANCHORARRAY",
            "/formula",
        ),
        (
            r#""formula":"@A1:A3""#,
            "formula_implicit_intersection",
            "SINGLE",
            "/formula",
        ),
        (too_long.as_str(), "formula_too_long", "", "/formula"),
    ];
    for (cell, reason, hint, pointer) in cases {
        let with_max = |mut fault: Value| {
            if reason == "formula_too_long" {
                fault["args"]["max"] = json!(8192);
            }
            fault
        };
        assert_eq!(
            invalid_cell("A3", cell),
            with_max(invalid("cell", reason, hint, pointer)),
            "{cell}"
        );
        let in_rows = format!("1,2,{{{cell}}}");
        assert_eq!(
            invalid_rows(&in_rows),
            with_max(invalid("rows", reason, hint, "/rows/0/cells/2")),
            "{cell}"
        );
    }
}

#[test]
fn a_formula_of_8192_utf16_code_units_is_written_and_one_of_8193_is_too_long() {
    let formula = |units: usize| format!(r#""formula":"{}""#, "1".repeat(units));
    let op = format!(
        r#"{{"op":"cell","sheet":"Data","at":"A1",{}}}"#,
        formula(8_192)
    );
    let (_, bytes) = written(&[CREATE, ADD, &op, SAVE], None);
    let sheet = entry(&bytes, SHEET);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        format!(
            r#"<sheetData><row r="1"><c r="A1"><f>{}</f></c></row></sheetData>"#,
            "1".repeat(8_192)
        )
    );
    let mut expected = invalid("cell", "formula_too_long", "", "/formula");
    expected["args"]["max"] = json!(8192);
    assert_eq!(invalid_cell("A1", &formula(8_193)), expected);
}

#[test]
fn an_array_that_is_not_at_the_cell_or_not_a_range_and_a_result_that_is_not_a_scalar_are_invalid() {
    let cases = [
        (
            r#""formula":"1","array":"Z9""#,
            "array_not_at_cell",
            "A3",
            "/array",
        ),
        (
            r#""formula":"1","array":"B3:C4""#,
            "array_not_at_cell",
            "A3",
            "/array",
        ),
        (r#""formula":"1","array":"A3:""#, "not_range", "", "/array"),
        (
            r#""formula":"1","array":1"#,
            "wrong_type",
            "string",
            "/array",
        ),
        (
            r#""formula":"1","result":[1]"#,
            "wrong_type",
            "a number, a string or a boolean",
            "/result",
        ),
        (
            r#""formula":"1","result":null"#,
            "wrong_type",
            "a number, a string or a boolean",
            "/result",
        ),
        (
            r#""formula":"1","result":9007199254740993"#,
            "inexact_integer",
            "",
            "/result",
        ),
        (r#""formula":1"#, "wrong_type", "string", "/formula"),
        (r#""number":1,"result":2"#, "unknown_key", "", "/result"),
        (r#""value":1,"array":"A3""#, "unknown_key", "", "/array"),
        (r#""formula":"1","number":2"#, "tags_too_many", "", ""),
    ];
    for (cell, reason, hint, pointer) in cases {
        assert_eq!(
            invalid_cell("A3", cell),
            invalid("cell", reason, hint, pointer),
            "{cell}"
        );
    }
    let in_rows = invalid_rows(r#"1,2,{"formula":"1","array":"D1"}"#);
    assert_eq!(
        in_rows,
        invalid("rows", "array_not_at_cell", "C1", "/rows/0/cells/2")
    );
    let in_rows = invalid_rows(r#"{"formula":"1","result":{"a":1}}"#);
    assert_eq!(
        in_rows,
        invalid(
            "rows",
            "wrong_type",
            "a number, a string or a boolean",
            "/rows/0/cells/0"
        )
    );
}

#[test]
fn a_formula_cell_of_a_sheet_the_workbook_had_is_written_and_the_workbook_is_calculated_when_it_is_opened()
 {
    let input = fixture("formulas.xlsx");
    let cell = r#"{"op":"cell","sheet":"Sheet1","at":"AA1","formula":"1+1"}"#;
    let (report, bytes) = written(&[OPEN, cell, SAVE], Some(&input));
    let sheet = |name: &str| json!({"name": name, "added": false, "firstRow": null, "lastRow": null, "rowsOp": null});
    let expected = json!({
        "ok": true,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 2, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [],
        "carriedDiagnostics": [
            {
                "code": "target_function_unsupported",
                "severity": "error",
                "message": "a formula calls WEBSERVICE; targets lists excel-mac versions that lack it (2024, 365); 1 time(s), the first here",
                "args": {"name": "WEBSERVICE", "app": "excel_mac", "unsupported": "2024, 365", "unverified": "", "requires": "", "fallback": "unknown", "count": 1},
                "location": {"part": "/xl/worksheets/sheet1.xml", "place": "H24"},
                "decidedBy": {"kind": "template"},
                "fix": {"in": "workbook", "text": "call a function other than WEBSERVICE so the workbook works in excel-mac"},
                "origin": "verify/src/formulas/found.rs:74"
            },
            {
                "code": "function_dangerous",
                "severity": "error",
                "message": "a formula calls, or may call, WEBSERVICE, which the engine finds dangerous (it sends data to, or reads data from, a service on the network), so it is denied unless the template allows it; 1 time(s), the first here",
                "args": {"name": "WEBSERVICE", "reason": "it sends data to, or reads data from, a service on the network", "count": 1},
                "location": {"part": "/xl/worksheets/sheet1.xml", "place": "H24"},
                "decidedBy": {"kind": "default"},
                "fix": {"in": "template", "list": "functions.allow", "add": "WEBSERVICE"},
                "origin": "verify/src/formulas/found.rs:74"
            }
        ],
        "stylesPart": {"cellFormats": 1, "cellFormatsAdded": 0},
        "sheets": [sheet("Sheet1"), sheet("Sheet2"), sheet("it's"), sheet("a b")],
    });
    assert_eq!(report, expected);
    let first = entry(&bytes, "xl/worksheets/sheet1.xml");
    let row = between(&first, r#"<row r="1""#, "</row>");
    assert_eq!(
        row,
        concat!(
            r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>1</v></c>"#,
            r#"<c r="D1" t="s"><v>0</v></c><c r="E1" t="s"><v>1</v></c>"#,
            r#"<c r="F1" t="s"><v>2</v></c><c r="G1" t="s"><v>3</v></c>"#,
            r#"<c r="H1"><f>_xlfn._xlws.FILTER(A1:A3,B1:B3&gt;1)</f><v>2</v></c>"#,
            r#"<c r="J1"><f>_xlfn.SEQUENCE(3)</f><v>1</v></c>"#,
            r#"<c r="AA1"><f>1+1</f></c></row>"#,
        )
    );
    let book = entry(&bytes, "xl/workbook.xml");
    assert_eq!(
        between(&book, "<calcPr", "/>"),
        r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#
    );
}

/// A workbook of one sheet whose workbook part has a relationship of the sheet
/// metadata type to a part outside the package.
fn outside_metadata() -> Vec<u8> {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let metadata =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let outside = format!(
        r#"<Relationship Id="rId9" Type="{metadata}" Target="https://example.test/metadata.xml" TargetMode="External"/>"#
    );
    let rels = rels(&format!(
        "{}{outside}",
        rel_of("rId1", sheet, "worksheets/sheet1.xml")
    ));
    package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", &rels),
        ("xl/worksheets/sheet1.xml", "<worksheet/>"),
    ])
}

#[test]
fn a_dynamic_array_in_a_workbook_whose_metadata_part_cannot_be_read_is_refused_before_a_fault_of_the_op()
 {
    let input = outside_metadata();
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let spill = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"SEQUENCE(1)"}"#;
    let refused = json!({
        "code": "op_refused",
        "args": {"reason": "metadata_unreadable", "op": "cell", "hint": "https://example.test/metadata.xml"},
        "line": 3,
        "pointer": "",
    });
    assert_eq!(found(&[OPEN, add, spill], Some(&input)), refused);
    // The op also has a `result` that is not a value; the metadata is
    // refused first, as a styles part that cannot be read is.
    let both = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"SEQUENCE(1)","result":[1]}"#;
    assert_eq!(found(&[OPEN, add, both], Some(&input)), refused);
    // An ordinary formula needs no metadata.
    let plain = r#"{"op":"cell","sheet":"Added","at":"A1","formula":"1+1"}"#;
    let (report, _) = written(&[OPEN, add, plain, SAVE], Some(&input));
    assert_eq!(report["ok"], true);
}

#[test]
fn a_formula_in_a_rows_op_alone_makes_the_workbook_calculate_on_load() {
    let plain = r#"{"op":"rows","sheet":"Data","rows":[{"cells":[1,2]}]}"#;
    let later = r#"{"op":"rows","sheet":"Data","rows":[{"cells":[3,{"formula":"A2"}]}]}"#;
    let (_, bytes) = written(&[CREATE, ADD, plain, later, SAVE], None);
    let book = entry(&bytes, "xl/workbook.xml");
    assert_eq!(
        between(&book, "<calcPr", "/>"),
        r#"<calcPr fullCalcOnLoad="1"/>"#
    );
}

/// The `calcPr` of the workbook that the ops `ops` write to the sheet `Data`
/// of a created workbook.
fn calc_pr_after(ops: &[&str]) -> String {
    let mut lines = vec![CREATE, ADD];
    lines.extend(ops);
    lines.push(SAVE);
    let (_, bytes) = written(&lines, None);
    between(&entry(&bytes, "xl/workbook.xml"), "<calcPr", "/>").to_owned()
}

#[test]
fn a_formula_in_the_first_row_of_a_rows_op_makes_the_workbook_calculate_when_a_row_without_one_follows()
 {
    let rows =
        r#"{"op":"rows","sheet":"Data","rows":[{"cells":[{"formula":"1+1"}]},{"cells":[2]}]}"#;
    assert_eq!(calc_pr_after(&[rows]), r#"<calcPr fullCalcOnLoad="1"/>"#);
}

#[test]
fn two_rows_with_formulas_in_one_rows_op_make_the_workbook_calculate_when_it_is_opened() {
    let rows = r#"{"op":"rows","sheet":"Data","rows":[{"cells":[{"formula":"1+1"}]},{"cells":[{"formula":"2+2"}]}]}"#;
    assert_eq!(calc_pr_after(&[rows]), r#"<calcPr fullCalcOnLoad="1"/>"#);
}

/// The diagnostics of a report, each without its `origin` (the place in the
/// engine's source that made it).
fn without_origin(report: &Value) -> Value {
    let mut diagnostics = report["diagnostics"].clone();
    for diagnostic in diagnostics.as_array_mut().unwrap() {
        diagnostic.as_object_mut().unwrap().remove("origin");
    }
    diagnostics
}

/// What the warning `cell_truncated` is for a cell at `place` of the sheet
/// `Data`, at `pointer` of the op on `line`.
fn truncated(line: u64, pointer: &str, place: &str) -> Value {
    json!({
        "code": "cell_truncated",
        "severity": "warn",
        "message": "the text of a cell of the sheet `Data` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length",
        "args": {"sheet": "Data"},
        "location": {"line": line, "pointer": pointer, "place": place},
        "decidedBy": null,
        "fix": null
    })
}

#[test]
fn a_result_string_past_32767_units_is_cut_with_a_warning_at_its_cell_in_rows_and_cell_ops() {
    let long = "x".repeat(32_768);
    let rows = json!({"op": "rows", "sheet": "Data", "rows": [
        {"cells": [1, {"formula": "A1&\"\"", "result": long}]}]})
    .to_string();
    let cell = json!({"op": "cell", "sheet": "Data", "at": "A3", "formula": "1", "result": long})
        .to_string();
    let (report, bytes) = written(&[CREATE, ADD, &rows, &cell, SAVE], None);
    assert_eq!(
        without_origin(&report),
        json!([
            truncated(3, "/rows/0/cells/1", "B1"),
            truncated(4, "/result", "A3")
        ]),
        "{report}"
    );
    let sheet = entry(&bytes, SHEET);
    let cut = "x".repeat(32_767);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        format!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="B1" t="str"><f>A1&amp;""</f><v>{cut}</v></c></row><row r="3"><c r="A3" t="str"><f>1</f><v>{cut}</v></c></row></sheetData>"#
        )
    );
}

#[test]
fn a_result_string_is_not_cut_or_warned_of_when_targets_name_another_application() {
    let long = "x".repeat(32_768);
    let cell = json!({"op": "cell", "sheet": "Data", "at": "A1", "formula": "1", "result": long})
        .to_string();
    let open_for_libreoffice =
        r#"{"op":"create","rules":{"targets":["excel >= 2024","libreoffice >= 24.8"]}}"#;
    let (report, bytes) = written(&[open_for_libreoffice, ADD, &cell, SAVE], None);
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
            "stylesPart": {"cellFormats": 1, "cellFormatsAdded": 0},
            "sheets": [{"name": "Data", "added": true, "firstRow": 1, "lastRow": 1, "rowsOp": null}]
        })
    );
    let sheet = entry(&bytes, SHEET);
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        r#"<sheetData><row r="1"><c r="A1"><f>1</f></c></row></sheetData>"#
    );
}

#[test]
fn a_formula_text_past_16384_units_is_too_long_before_any_other_fault_is_looked_for() {
    let formula = |units: usize| format!(r#""formula":"={}""#, "1".repeat(units - 1));
    // 16,384 units reach `prepare`, which finds the leading `=` first.
    assert_eq!(
        invalid_cell("A1", &formula(16_384)),
        invalid("cell", "formula_leading_equals", "", "/formula")
    );
    // 16,385 units are refused as too long, before `prepare` is called.
    let mut expected = invalid("cell", "formula_too_long", "", "/formula");
    expected["args"]["max"] = json!(8192);
    assert_eq!(invalid_cell("A1", &formula(16_385)), expected);
    // The same in a `rows` op, at the cell.
    let mut in_rows = invalid("rows", "formula_too_long", "", "/rows/0/cells/0");
    in_rows["args"]["max"] = json!(8192);
    assert_eq!(invalid_rows(&format!("{{{}}}", formula(16_385))), in_rows);
}

#[test]
fn a_formula_with_no_text_is_malformed_in_a_cell_op_an_array_formula_and_a_rows_op() {
    for formula in ["", " ", " \t\n", "\u{3000}"] {
        let text = json!(formula);
        let tag = format!(r#""formula":{text}"#);
        let expected = invalid("cell", "formula_malformed", "", "/formula");
        assert_eq!(invalid_cell("A1", &tag), expected, "{formula:?}");
        let array = format!(r#"{tag},"array":"A1:B2""#);
        assert_eq!(invalid_cell("A1", &array), expected, "{formula:?}");
        assert_eq!(
            invalid_rows(&format!("1,{{{tag}}}")),
            invalid("rows", "formula_malformed", "", "/rows/0/cells/1"),
            "{formula:?}"
        );
    }
}

#[test]
fn white_space_past_16384_units_is_too_long_and_not_malformed() {
    let blank = |units: usize| format!(r#""formula":"{}""#, " ".repeat(units));
    assert_eq!(
        invalid_cell("A1", &blank(16_384)),
        invalid("cell", "formula_malformed", "", "/formula")
    );
    let mut expected = invalid("cell", "formula_too_long", "", "/formula");
    expected["args"]["max"] = json!(8192);
    assert_eq!(invalid_cell("A1", &blank(16_385)), expected);
}
