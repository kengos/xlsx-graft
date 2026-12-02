//! The ops that write the content of a sheet the session added, end to end
//! through the public functions: `rows`, `cell`, `merge`, `columnWidth`,
//! `freezePanes` and `protectSheet`, the styles part they add cell formats to,
//! the `sheets` and `stylesPart` of the result, and each way an op is
//! refused or not valid, with its place in the op.

use crate::support::{FIXTURES, main_rels, package, played, rel_of, rels, zip_entry};
use crate::{Input, Policy, prepare, verify_bytes};
use serde_json::{Value, json};

const CREATE: &str = r#"{"op":"create"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"Rows"}"#;
const BOLD: &str = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
const MONEY: &str = r#"{"op":"style","name":"Money","numberFormat":"0.00"}"#;
const SHEET: &str = "xl/worksheets/sheet2.xml";

fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// The workbook a session that is `ok` makes, and its result.
fn written(lines: &[&str], input: Option<&[u8]>) -> (Value, Vec<u8>) {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], true, "{report}");
    (report, bytes.unwrap())
}

/// The first diagnostic of a session that is not `ok`: code, reason, op, line,
/// pointer, hint and the numbers `row`, `lastRow`, `lastColumn` and `max`
/// (each `null` when it is not there).
fn found(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    let args = &first["args"];
    json!([
        first["code"],
        args["reason"],
        args["op"],
        first["location"]["line"],
        first["location"]["pointer"],
        args["hint"],
        [
            args["row"],
            args["lastRow"],
            args["lastColumn"],
            args["max"]
        ],
    ])
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).unwrap()
}

/// How many `xf` the `cellXfs` of the styles part of the workbook `bytes` has;
/// 0 for a workbook with no styles part.
fn cell_formats_of(bytes: &[u8]) -> u64 {
    let Some(styles) = zip_entry(bytes, "xl/styles.xml") else {
        return 0;
    };
    let start = styles.find("<cellXfs").unwrap();
    let end = styles.find("</cellXfs>").unwrap();
    styles[start..end].matches("<xf ").count() as u64
        + styles[start..end].matches("<xf/>").count() as u64
}

/// `stylesPart` of a result as the pair `cellFormats`, `cellFormatsAdded`.
fn styles_part(report: &Value) -> Value {
    let part = &report["stylesPart"];
    json!([part["cellFormats"], part["cellFormatsAdded"]])
}

fn errors_of(bytes: &[u8]) -> u64 {
    let prepared = prepare(&Policy::default(), Input::Absent);
    verify_bytes(bytes, &prepared).counts.error
}

#[test]
fn rows_are_written_with_their_styles_heights_and_the_row_numbers_left_out() {
    let rows = json!({"op": "rows", "sheet": "rows",
        "columns": [{"type": "string", "style": "Bold"}, {"type": "number", "style": "Money"}, {"type": "date"}],
        "rows": [
            {"cells": ["a", 1.5, "2026-01-02"]},
            {"height": 30, "cells": ["b", 2]},
            {"row": 10, "cells": [null, 3]},
            {"cells": []},
            {"cells": [{"value": "last", "style": "Bold"}]},
        ]})
    .to_string();
    let (report, bytes) = written(&[CREATE, BOLD, MONEY, ADD, &rows, SAVE], None);
    assert_eq!(report["diagnostics"], json!([]), "{report}");
    assert_eq!(
        report["sheets"],
        json!([{"name": "Rows", "added": true, "firstRow": 1, "lastRow": 12}])
    );
    // The built-in workbook's cell formats and the two the styles use.
    let total = cell_formats_of(&bytes);
    assert!(total > 2, "{total}");
    assert_eq!(styles_part(&report), json!([total, 2]), "{report}");
    let sheet = zip_entry(&bytes, SHEET).unwrap();
    assert!(sheet.contains(r#"<dimension ref="A1:C12"/>"#), "{sheet}");
    assert!(sheet.contains(r#"<row r="1">"#), "{sheet}");
    assert!(
        sheet.contains(r#"<row r="2" ht="30" customHeight="1">"#),
        "{sheet}"
    );
    assert!(sheet.contains(r#"<c r="B10""#), "{sheet}");
    assert!(sheet.contains(r#"<row r="12">"#), "{sheet}");
    assert!(!sheet.contains(r#"<row r="11""#), "{sheet}");
    let styles = zip_entry(&bytes, "xl/styles.xml").unwrap();
    assert!(styles.contains("<font><b/>"), "{styles}");
    assert!(styles.contains(r#"numFmtId="2""#), "{styles}");
    assert_eq!(errors_of(&bytes), 0);
}

#[test]
fn a_cell_goes_after_the_rows_and_after_the_cells_before_it() {
    let rows = r#"{"op":"rows","sheet":"Rows","rows":[{"cells":["a","b"]},{"cells":["c"]}]}"#;
    let cell = |at: &str| format!(r#"{{"op":"cell","sheet":"Rows","at":"{at}","value":"x"}}"#);
    let more = r#"{"op":"rows","sheet":"Rows","rows":[{"cells":["after"]}]}"#;
    let ops = [
        CREATE,
        ADD,
        rows,
        &cell("A4"),
        &cell("C4"),
        &cell("E4"),
        more,
        SAVE,
    ];
    let (report, bytes) = written(&ops, None);
    assert_eq!(
        report["sheets"],
        json!([{"name": "Rows", "added": true, "firstRow": 1, "lastRow": 5}])
    );
    let sheet = zip_entry(&bytes, SHEET).unwrap();
    assert!(
        sheet.contains(r#"<c r="C4""#) && sheet.contains(r#"<c r="E4""#),
        "{sheet}"
    );
    assert!(sheet.contains(r#"<row r="5">"#), "{sheet}");
    assert_eq!(errors_of(&bytes), 0);

    let behind = |ops: &[&str]| found(ops, None);
    let (c4, b4, a3, a2) = (cell("C4"), cell("B4"), cell("A3"), cell("A2"));
    let expect = |line: u64, last: u64, column: Value| {
        json!([
            "op_refused",
            "cell_behind_rows",
            "cell",
            line,
            "/at",
            "",
            [null, last, column, null]
        ])
    };
    assert_eq!(
        behind(&[CREATE, ADD, rows, &cell("A4"), &c4, &c4, SAVE]),
        expect(6, 4, json!(3))
    );
    assert_eq!(
        behind(&[CREATE, ADD, rows, &cell("A4"), &c4, &b4, SAVE]),
        expect(6, 4, json!(3))
    );
    assert_eq!(
        behind(&[CREATE, ADD, rows, &cell("A4"), &a3, SAVE]),
        expect(5, 4, Value::Null)
    );
    assert_eq!(
        behind(&[CREATE, ADD, rows, &a2, SAVE]),
        expect(4, 2, Value::Null)
    );
}

#[test]
fn the_layout_is_written_and_a_later_op_replaces_the_panes_and_the_protection_of_an_earlier_one() {
    let ops = [
        CREATE,
        ADD,
        r#"{"op":"merge","sheet":"Rows","range":"A1:B2"}"#,
        r#"{"op":"merge","sheet":"Rows","range":"D1:E1","clearValues":false}"#,
        r#"{"op":"columnWidth","sheet":"Rows","columns":"B:D","width":12.5}"#,
        r#"{"op":"columnWidth","sheet":"Rows","columns":"C","width":20}"#,
        r#"{"op":"freezePanes","sheet":"Rows","rows":1}"#,
        r#"{"op":"freezePanes","sheet":"Rows","rows":2,"columns":1}"#,
        r#"{"op":"protectSheet","sheet":"Rows"}"#,
        r#"{"op":"protectSheet","sheet":"Rows","password":"pw","salt":"AAAAAAAAAAAAAAAAAAAAAA==","spinCount":10,"allow":{"formatCells":true}}"#,
        SAVE,
    ];
    let (report, bytes) = written(&ops, None);
    assert_eq!(
        report["sheets"],
        json!([{"name": "Rows", "added": true, "firstRow": null, "lastRow": null}])
    );
    let sheet = zip_entry(&bytes, SHEET).unwrap();
    for expected in [
        r#"<mergeCell ref="A1:B2"/>"#,
        r#"<mergeCell ref="D1:E1"/>"#,
        r#"<col min="2" max="2" width="12.5""#,
        r#"<col min="3" max="3" width="20""#,
        r#"<col min="4" max="4" width="12.5""#,
        r#"ySplit="2""#,
        r#"xSplit="1""#,
        r#"spinCount="10""#,
        r#"algorithmName="SHA-512""#,
    ] {
        assert!(sheet.contains(expected), "{expected}: {sheet}");
    }
    assert!(!sheet.contains(r#"ySplit="1""#), "{sheet}");
    assert_eq!(errors_of(&bytes), 0);
}

/// The beginnings a session may have: it creates a workbook, or it opens one.
fn starts() -> [(Vec<&'static str>, Option<Vec<u8>>); 2] {
    [
        (vec![CREATE, ADD], None),
        (vec![OPEN, ADD], Some(fixture("table.xlsx"))),
    ]
}

#[test]
fn a_range_that_overlaps_an_earlier_one_is_refused_at_its_own_line_when_the_workbook_is_saved() {
    let merge = |range: &str| format!(r#"{{"op":"merge","sheet":"Rows","range":"{range}"}}"#);
    let (first, second, third) = (merge("A1:B2"), merge("D1:E1"), merge("B2:C3"));
    for (start, input) in starts() {
        let mut ops = start.clone();
        ops.extend([first.as_str(), &second, &third, SAVE]);
        assert_eq!(
            found(&ops, input.as_deref()),
            json!([
                "op_refused",
                "merge_overlap",
                "merge",
                5,
                "/range",
                "A1:B2",
                [null, null, null, null]
            ])
        );
        // A fault of a later op is found first: the overlap is found at the save.
        let later = r#"{"op":"merge","sheet":"Nope","range":"F1:G2"}"#;
        let mut ops = start;
        ops.extend([first.as_str(), &third, later, SAVE]);
        let seen = found(&ops, input.as_deref());
        assert_eq!(seen[1], "sheet_missing");
    }
}

#[test]
fn clear_values_width_null_and_replace_format_are_refused_on_an_added_sheet() {
    let refused = |op: &str, reason: &str, pointer: &str| {
        json!([
            "op_refused",
            reason,
            op,
            3,
            pointer,
            "",
            [null, null, null, null]
        ])
    };
    let cases = [
        (
            r#"{"op":"merge","sheet":"Rows","range":"A1:B2","clearValues":true}"#,
            refused("merge", "clear_on_added_sheet", "/clearValues"),
        ),
        (
            r#"{"op":"columnWidth","sheet":"Rows","columns":"A","width":null}"#,
            refused("columnWidth", "width_reset_on_added_sheet", "/width"),
        ),
        (
            r#"{"op":"cell","sheet":"Rows","at":"A1","value":1,"replaceFormat":true}"#,
            refused("cell", "format_replace_on_added_sheet", "/replaceFormat"),
        ),
        (
            r#"{"op":"merge","sheet":"Nope","range":"A1:B2"}"#,
            refused("merge", "sheet_missing", "/sheet"),
        ),
    ];
    for (start, input) in starts() {
        for (op, expected) in &cases {
            let mut ops = start.clone();
            ops.extend([op, SAVE]);
            assert_eq!(found(&ops, input.as_deref()), *expected, "{op}");
        }
    }
}

#[test]
fn the_ops_of_a_sheet_the_workbook_had_are_refused() {
    let input = fixture("table.xlsx");
    let report = run(&[OPEN, SAVE], Some(&input)).0;
    let sheet = report["sheets"][0]["name"].as_str().unwrap().to_owned();
    let refused = |op: &str, reason: &str| {
        json!([
            "op_refused",
            reason,
            op,
            2,
            "/sheet",
            "",
            [null, null, null, null]
        ])
    };
    let rows = json!({"op": "rows", "sheet": sheet, "rows": []}).to_string();
    assert_eq!(
        found(&[OPEN, &rows, SAVE], Some(&input)),
        refused("rows", "rows_on_existing_sheet")
    );
    let others = [
        ("cell", json!({"at": "A1", "value": 1})),
        ("merge", json!({"range": "A1:B2"})),
        ("columnWidth", json!({"columns": "A", "width": 3})),
        ("freezePanes", json!({"rows": 1})),
        ("protectSheet", json!({})),
    ];
    for (name, keys) in others {
        let mut op = keys;
        op["op"] = json!(name);
        op["sheet"] = json!(sheet.to_uppercase());
        assert_eq!(
            found(&[OPEN, &op.to_string(), SAVE], Some(&input)),
            refused(name, "sheet_not_added"),
            "{name}"
        );
    }
}

#[test]
fn rows_out_of_order_and_dates_out_of_range_are_refused_with_the_place_and_the_numbers() {
    let rows = |text: &str| format!(r#"{{"op":"rows","sheet":"Rows","rows":{text}}}"#);
    let same = rows(r#"[{"row":3,"cells":[1]},{"row":3,"cells":[2]}]"#);
    assert_eq!(
        found(&[CREATE, ADD, &same, SAVE], None),
        json!([
            "op_refused",
            "row_out_of_order",
            "rows",
            3,
            "/rows/1/row",
            "",
            [3, 3, null, null]
        ])
    );
    let (first, behind) = (
        rows(r#"[{"row":5,"cells":[1]}]"#),
        rows(r#"[{"row":2,"cells":[1]}]"#),
    );
    assert_eq!(
        found(&[CREATE, ADD, &first, &behind, SAVE], None),
        json!([
            "op_refused",
            "row_out_of_order",
            "rows",
            4,
            "/rows/0/row",
            "",
            [2, 5, null, null]
        ])
    );
    let date = r#"{"op":"rows","sheet":"Rows","columns":[{"type":"string"},{"type":"date"}],"rows":[{"cells":["a","1800-01-01"]}]}"#;
    assert_eq!(
        found(&[CREATE, ADD, date, SAVE], None),
        json!([
            "op_refused",
            "date_out_of_range",
            "rows",
            3,
            "/rows/0/cells/1",
            "",
            [null, null, null, null]
        ])
    );
}

#[test]
fn a_fault_of_the_rows_is_an_invalid_op_at_its_place() {
    let cases = [
        (r#"{"op":"rows","sheet":"Rows"}"#, "required", "", "rows"),
        (
            r#"{"op":"rows","sheet":"Rows","rows":[{"cells":[{"style":"Nope","value":1}]}]}"#,
            "style_undeclared",
            "/rows/0/cells/0",
            "",
        ),
        (
            r#"{"op":"rows","sheet":"Rows","rows":[{"height":500,"cells":[]}]}"#,
            "out_of_range",
            "/rows/0/height",
            "0 to 409",
        ),
        (
            r#"{"op":"rows","sheet":"Rows","rows":[{"cells":[{"date":"2026-13-45"}]}]}"#,
            "value_text_invalid",
            "/rows/0/cells/0",
            "YYYY-MM-DD",
        ),
        (
            r#"{"op":"rows","sheet":"Rows","row":[]}"#,
            "unknown_key",
            "/row",
            "",
        ),
    ];
    for (op, reason, pointer, hint) in cases {
        let seen = found(&[CREATE, ADD, op, SAVE], None);
        assert_eq!(
            (&seen[0], &seen[1]),
            (&json!("op_invalid"), &json!(reason)),
            "{op}: {seen}"
        );
        assert_eq!(seen[4], pointer, "{op}: {seen}");
        assert_eq!(seen[5], hint, "{op}: {seen}");
    }
}

#[test]
fn a_string_cut_to_the_length_of_a_cell_is_a_warning_with_its_place() {
    let long = "x".repeat(32_768);
    let rows =
        json!({"op": "rows", "sheet": "Rows", "rows": [{"cells": ["short", long]}]}).to_string();
    let cell = json!({"op": "cell", "sheet": "Rows", "at": "C3", "string": long}).to_string();
    let (report, bytes) = written(&[CREATE, ADD, &rows, &cell, SAVE], None);
    let warnings = report["diagnostics"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{report}");
    let first = &warnings[0];
    assert_eq!(first["code"], "cell_truncated");
    assert_eq!(first["severity"], "warn");
    assert_eq!(first["args"]["sheet"], "Rows");
    assert_eq!(first["location"]["line"], 3);
    assert_eq!(first["location"]["pointer"], "/rows/0/cells/1");
    assert_eq!(first["location"]["place"], "B1");
    assert_eq!(warnings[1]["location"]["line"], 4);
    assert_eq!(warnings[1]["location"]["pointer"], "");
    assert_eq!(warnings[1]["location"]["place"], "C3");
    assert!(bytes.len() > 100);
    let strict = r#"{"op":"create","rules":{"failOn":"warn"}}"#;
    let (report, bytes) = run(&[strict, ADD, &rows, SAVE], None);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
}

#[test]
fn a_style_the_workbook_lacks_is_added_to_its_styles_part_and_one_it_has_is_not() {
    let input = fixture("chart.xlsx");
    let rows = r#"{"op":"rows","sheet":"Added","rows":[{"cells":[{"value":1,"style":"Money"},{"value":2,"style":"Money"}]}]}"#;
    let add = r#"{"op":"addSheet","name":"Added"}"#;
    let (report, bytes) = written(&[OPEN, MONEY, BOLD, add, rows, SAVE], Some(&input));
    let before = zip_entry(&input, "xl/styles.xml").unwrap();
    let had = cell_formats_of(&input);
    assert_eq!(styles_part(&report), json!([had + 1, 1]), "{report}");
    let after = zip_entry(&bytes, "xl/styles.xml").unwrap();
    let count = |xml: &str| -> u32 {
        let at = xml.find("<cellXfs count=\"").unwrap() + 16;
        xml[at..].split('"').next().unwrap().parse().unwrap()
    };
    assert_eq!(count(&after), count(&before) + 1);
    assert_eq!(errors_of(&bytes), 0);
    let (without, same) = written(&[OPEN, MONEY, add, SAVE], Some(&input));
    // The styles part no op used is counted as the workbook has it.
    assert_eq!(styles_part(&without), json!([had, 0]), "{without}");
    assert_eq!(zip_entry(&same, "xl/styles.xml"), Some(before));
}

/// A workbook of one sheet with no styles part.
fn without_styles() -> Vec<u8> {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet_xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        (
            "xl/_rels/workbook.xml.rels",
            &rels(&rel_of("rId1", sheet, "worksheets/sheet1.xml")),
        ),
        ("xl/worksheets/sheet1.xml", sheet_xml),
    ])
}

#[test]
fn a_workbook_without_a_styles_part_is_given_one_when_a_style_is_used() {
    let input = without_styles();
    let rows = r#"{"op":"rows","sheet":"New","rows":[{"cells":[{"value":1,"style":"Money"}]}]}"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let (report, bytes) = written(&[OPEN, MONEY, add, rows, SAVE], Some(&input));
    // The workbook had no cell format: the built-in part's one and the one
    // the style adds are both counted as added.
    assert_eq!(styles_part(&report), json!([2, 2]), "{report}");
    let styles = zip_entry(&bytes, "xl/styles.xml").unwrap();
    assert!(styles.contains(r#"numFmtId="2""#), "{styles}");
    let relationships = zip_entry(&bytes, "xl/_rels/workbook.xml.rels").unwrap();
    assert!(relationships.contains("styles.xml"), "{relationships}");
    let (plain, same) = written(&[OPEN, MONEY, add, SAVE], Some(&input));
    assert_eq!(styles_part(&plain), json!([0, 0]), "{plain}");
    assert_eq!(zip_entry(&same, "xl/styles.xml"), None);
}

#[test]
fn a_sheet_added_to_an_opened_workbook_with_no_row_is_an_empty_worksheet_with_a_dimension_of_a1() {
    let input = fixture("chart.xlsx");
    let add = r#"{"op":"addSheet","name":"Empty"}"#;
    let (_, bytes) = written(&[OPEN, add, SAVE], Some(&input));
    // The worksheet a sheet added without content had before the ops that
    // write to it (the bytes of the engine's empty worksheet), with one more
    // element: `dimension`, which says `A1` for a sheet with no cell.
    let empty = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" "#,
        r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
        r#"<dimension ref="A1"/>"#,
        r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData/></worksheet>"#,
    );
    let found = (1..=9)
        .filter_map(|n| zip_entry(&bytes, &format!("xl/worksheets/sheet{n}.xml")))
        .filter(|xml| xml == empty)
        .count();
    assert_eq!(found, 1);
    assert_eq!(errors_of(&bytes), 0);
}

#[test]
fn a_styles_part_the_workbook_does_not_relate_to_is_kept_and_the_built_in_one_has_another_name() {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet_xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let stray =
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>"#;
    let input = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        (
            "xl/_rels/workbook.xml.rels",
            &rels(&rel_of("rId1", sheet, "worksheets/sheet1.xml")),
        ),
        ("xl/worksheets/sheet1.xml", sheet_xml),
        ("xl/STYLES.xml", stray),
    ]);
    let rows = r#"{"op":"rows","sheet":"New","rows":[{"cells":[{"value":1,"style":"Money"}]}]}"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let (report, bytes) = written(&[OPEN, MONEY, add, rows, SAVE], Some(&input));
    assert_eq!(styles_part(&report), json!([2, 2]), "{report}");
    assert_eq!(zip_entry(&bytes, "xl/STYLES.xml").as_deref(), Some(stray));
    let styles = zip_entry(&bytes, "xl/styles2.xml").unwrap();
    assert!(styles.contains(r#"numFmtId="2""#), "{styles}");
    let relationships = zip_entry(&bytes, "xl/_rels/workbook.xml.rels").unwrap();
    assert!(relationships.contains("styles2.xml"), "{relationships}");
    assert_eq!(errors_of(&bytes), 0);
}

#[test]
fn a_renamed_sheet_keeps_its_rows_and_a_deleted_one_is_not_written() {
    let rows = |sheet: &str, cell: &str| {
        format!(r#"{{"op":"rows","sheet":"{sheet}","rows":[{{"cells":["{cell}"]}}]}}"#)
    };
    let ops = [
        CREATE,
        r#"{"op":"addSheet","name":"A"}"#,
        r#"{"op":"addSheet","name":"B"}"#,
        &rows("A", "kept"),
        &rows("B", "dropped"),
        r#"{"op":"renameSheet","sheet":"a","name":"Renamed"}"#,
        r#"{"op":"deleteSheet","sheet":"B"}"#,
        r#"{"op":"addSheet","name":"b"}"#,
        &rows("RENAMED", "more"),
        SAVE,
    ];
    let (report, bytes) = written(&ops, None);
    assert_eq!(
        report["sheets"],
        json!([
            {"name": "Renamed", "added": true, "firstRow": 1, "lastRow": 2},
            {"name": "b", "added": true, "firstRow": null, "lastRow": null},
        ])
    );
    let all: String = (2..=4)
        .filter_map(|n| zip_entry(&bytes, &format!("xl/worksheets/sheet{n}.xml")))
        .collect();
    assert!(all.contains("kept") && all.contains("more"), "{all}");
    assert!(!all.contains("dropped"), "{all}");
    assert_eq!(errors_of(&bytes), 0);
}

#[test]
fn the_same_ops_write_the_same_bytes() {
    let rows = r#"{"op":"rows","sheet":"Rows","columns":[{"style":"Money"}],"rows":[{"cells":[1]},{"cells":[2]}]}"#;
    let ops = [
        CREATE,
        MONEY,
        ADD,
        rows,
        r#"{"op":"protectSheet","sheet":"Rows","password":"p","spinCount":5}"#,
        SAVE,
    ];
    assert_eq!(written(&ops, None).1, written(&ops, None).1);
}

#[test]
fn a_content_op_before_the_first_sheet_of_a_created_workbook_is_no_sheet_added() {
    let rows = r#"{"op":"rows","sheet":"Rows","rows":[]}"#;
    assert_eq!(
        found(&[CREATE, rows, ADD, SAVE], None),
        json!([
            "op_invalid",
            "no_sheet_added",
            "rows",
            2,
            "/op",
            "addSheet",
            [null, null, null, null]
        ])
    );
}

#[test]
fn a_styles_part_that_cannot_be_read_ends_the_session_when_a_style_is_used() {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let styles = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet_xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let relationships = rels(&format!(
        "{}{}",
        rel_of("rId1", sheet, "worksheets/sheet1.xml"),
        rel_of("rId2", styles, "styles.xml")
    ));
    let input = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", &relationships),
        ("xl/worksheets/sheet1.xml", sheet_xml),
        ("xl/styles.xml", "<styleSheet"),
    ]);
    let rows = r#"{"op":"rows","sheet":"New","rows":[{"cells":[{"value":1,"style":"Money"}]}]}"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let (report, bytes) = run(&[OPEN, MONEY, add, rows, SAVE], Some(&input));
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let first = &report["diagnostics"][0];
    assert_eq!(first["location"]["part"], "/xl/styles.xml", "{report}");
    // Without the style the part is not read, and the workbook is written.
    assert_eq!(run(&[OPEN, MONEY, add, SAVE], Some(&input)).0["ok"], true);
}

#[test]
fn a_sheet_the_workbook_had_is_renamed_without_a_sheet_the_session_added_following() {
    let input = fixture("table.xlsx");
    let first = run(&[OPEN, SAVE], Some(&input)).0["sheets"][0]["name"]
        .as_str()
        .unwrap()
        .to_owned();
    let rename = json!({"op": "renameSheet", "sheet": first, "name": "Other"}).to_string();
    let (report, _) = written(&[OPEN, &rename, SAVE], Some(&input));
    assert_eq!(report["sheets"][0]["name"], "Other");
    assert_eq!(report["sheets"][0]["added"], false);
}

/// A workbook whose styles part has the most cell formats it may.
fn with_the_most_cell_formats() -> Vec<u8> {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let styles = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet_xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let styles_xml = format!(
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellXfs count="65490">{}</cellXfs></styleSheet>"#,
        "<xf/>".repeat(65_490)
    );
    let relationships = rels(&format!(
        "{}{}",
        rel_of("rId1", sheet, "worksheets/sheet1.xml"),
        rel_of("rId2", styles, "styles.xml")
    ));
    package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", &relationships),
        ("xl/worksheets/sheet1.xml", sheet_xml),
        ("xl/styles.xml", &styles_xml),
    ])
}

#[test]
fn a_style_that_needs_a_cell_format_past_the_most_a_styles_part_may_have_is_refused() {
    let input = with_the_most_cell_formats();
    let rows = r#"{"op":"rows","sheet":"New","rows":[{"cells":[{"value":1,"style":"Money"}]}]}"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    assert_eq!(
        found(&[OPEN, MONEY, add, rows, SAVE], Some(&input)),
        json!([
            "op_refused",
            "style_items_too_many",
            "rows",
            4,
            "",
            "cellFormats",
            [null, null, null, 65_490]
        ])
    );
    // A result that is not `ok` has `null` for its styles part.
    let (report, _) = run(&[OPEN, MONEY, add, rows, SAVE], Some(&input));
    assert_eq!(report["stylesPart"], Value::Null, "{report}");
}

/// A workbook of one sheet whose styles part is not XML.
fn with_unreadable_styles() -> Vec<u8> {
    let sheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let styles = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
    let book = r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet_xml = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let relationships = rels(&format!(
        "{}{}",
        rel_of("rId1", sheet, "worksheets/sheet1.xml"),
        rel_of("rId2", styles, "styles.xml")
    ));
    package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", &relationships),
        ("xl/worksheets/sheet1.xml", sheet_xml),
        ("xl/styles.xml", "<styleSheet"),
    ])
}

#[test]
fn the_styles_part_key_of_the_result_is_null_when_the_styles_part_cannot_be_read_and_the_result_is_ok()
 {
    let input = with_unreadable_styles();
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let (report, _) = written(&[OPEN, add, SAVE], Some(&input));
    assert_eq!(report["stylesPart"], Value::Null, "{report}");
    assert_eq!(report["sheets"][1]["name"], "New");
}

#[test]
fn a_rows_op_on_an_added_sheet_that_was_deleted_is_sheet_missing() {
    let rows =
        |sheet: &str| format!(r#"{{"op":"rows","sheet":"{sheet}","rows":[{{"cells":[1]}}]}}"#);
    let ops = [
        CREATE,
        r#"{"op":"addSheet","name":"A"}"#,
        r#"{"op":"addSheet","name":"B"}"#,
        r#"{"op":"deleteSheet","sheet":"A"}"#,
        &rows("A"),
        SAVE,
    ];
    let seen = found(&ops, None);
    assert_eq!(seen[1], "sheet_missing", "{seen}");
    assert_eq!(seen[3], 5, "{seen}");
}

#[test]
fn a_style_that_is_a_cell_format_the_workbook_has_adds_no_styles_part() {
    let input = without_styles();
    let plain = r#"{"op":"style","name":"Plain"}"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let rows = r#"{"op":"rows","sheet":"New","rows":[{"cells":[{"value":1,"style":"Plain"}]}]}"#;
    let (report, bytes) = written(&[OPEN, plain, add, rows, SAVE], Some(&input));
    assert_eq!(styles_part(&report), json!([0, 0]), "{report}");
    assert_eq!(zip_entry(&bytes, "xl/styles.xml"), None);
}

#[test]
fn an_op_that_is_refused_leaves_no_warning_for_the_cells_it_cut() {
    let long = "x".repeat(32_768);
    let rows = json!({"op": "rows", "sheet": "Rows", "columns": [{}, {"type": "date"}],
        "rows": [{"cells": [long, "2026-01-01"]}, {"cells": [1, "1800-01-01"]}]})
    .to_string();
    let (report, bytes) = run(&[CREATE, ADD, &rows, SAVE], None);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    let codes: Vec<&Value> = (report["diagnostics"].as_array().unwrap().iter())
        .map(|d| &d["code"])
        .collect();
    assert_eq!(codes, [&json!("op_refused")], "{report}");
}

#[test]
fn rows_for_a_ninth_sheet_are_refused_and_the_rows_of_a_deleted_sheet_are_not_counted() {
    let adds: Vec<String> = (1..=10)
        .map(|n| format!(r#"{{"op":"addSheet","name":"S{n}"}}"#))
        .collect();
    let rows: Vec<String> = (1..=10)
        .map(|n| format!(r#"{{"op":"rows","sheet":"S{n}","rows":[{{"cells":[1]}}]}}"#))
        .collect();
    let mut ops: Vec<&str> = vec![CREATE];
    ops.extend(adds.iter().map(String::as_str));
    ops.extend(rows[..8].iter().map(String::as_str));
    // The sheet S9, the ninth to be written rows, is the one of line 20: the
    // line of `create`, ten `addSheet` and eight `rows` come before it.
    ops.extend([rows[8].as_str(), SAVE]);
    let expected = json!([
        "op_refused",
        "sheets_with_rows_too_many",
        "rows",
        20,
        "/sheet",
        "",
        [null, null, null, 8]
    ]);
    assert_eq!(found(&ops, None), expected);

    // With a sheet that holds rows deleted, the ninth sheet takes its rows.
    let mut ops: Vec<&str> = vec![CREATE];
    ops.extend(adds.iter().map(String::as_str));
    ops.extend(rows[..8].iter().map(String::as_str));
    ops.extend([
        r#"{"op":"deleteSheet","sheet":"S1"}"#,
        rows[8].as_str(),
        SAVE,
    ]);
    let (report, _) = written(&ops, None);
    assert_eq!(report["sheets"][7]["name"], "S9", "{report}");
    assert_eq!(report["sheets"][7]["firstRow"], 1, "{report}");
}

#[test]
fn a_column_width_past_the_most_runs_of_a_session_is_refused_at_its_line() {
    let adds: Vec<String> = (1..=5)
        .map(|n| format!(r#"{{"op":"addSheet","name":"S{n}"}}"#))
        .collect();
    let mut widths: Vec<String> = Vec::new();
    for sheet in 1..=4 {
        for column in 1..=16_384_u32 {
            let width = column % 2 + 1;
            widths.push(format!(
                r#"{{"op":"columnWidth","sheet":"S{sheet}","columns":"{}","width":{width}}}"#,
                CellRefColumn(column)
            ));
        }
    }
    let over = r#"{"op":"columnWidth","sheet":"S5","columns":"A","width":9}"#;
    let mut ops: Vec<&str> = vec![CREATE];
    ops.extend(adds.iter().map(String::as_str));
    ops.extend(widths.iter().map(String::as_str));
    ops.extend([over, SAVE]);
    let expected = json!([
        "op_refused",
        "column_widths_too_many",
        "columnWidth",
        1 + 5 + 65_536 + 1,
        "/columns",
        "",
        [null, null, null, 65_536]
    ]);
    assert_eq!(found(&ops, None), expected);
}

/// The letters of the column `number`, counted from 1 (`A` is 1).
struct CellRefColumn(u32);

impl std::fmt::Display for CellRefColumn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut letters = Vec::new();
        let mut rest = self.0;
        while rest > 0 {
            rest -= 1;
            letters.push(char::from(b'A' + u8::try_from(rest % 26).unwrap_or(0)));
            rest /= 26;
        }
        letters.reverse();
        write!(f, "{}", letters.into_iter().collect::<String>())
    }
}
