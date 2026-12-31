//! The `appendRows` and `replaceRows` ops on a worksheet the workbook had, and
//! the `merge` with `clearValues` with them (the rows where it is
//! `row_in_appended_rows` or `rows_replaced`, and the last row of its range,
//! which the first row of a later `appendRows` follows), end to end through the
//! public functions: the rows written after the rows of the part or in place of
//! them, the `firstRow`, `lastRow` and `rowsOp` of the result, the
//! recalculation the ops ask for, and each refusal as the whole diagnostic (its
//! code, its args, and the line and pointer of its location). The expected
//! values are literals.

use super::existing_cells::{
    BOLD, MODIFIED, OPEN, STYLES, between, calc_pr, entry, found, run, workbook_with, written,
};
use crate::support::played;
use serde_json::{Value, json};

pub(super) const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET_1: &str = "xl/worksheets/sheet1.xml";

/// The body of the worksheet `Ledger`: its last row is 3.
pub(super) const LEDGER: &str = concat!(
    r#"<dimension ref="A1:B3"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
    r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row></sheetData>"#,
);

/// The body of the worksheet `Notes`.
const NOTES: &str = r#"<sheetData><row r="1"><c r="A1"><v>9</v></c></row></sheetData>"#;

/// The worksheet part with `body` as its content.
pub(super) fn part(body: &str) -> String {
    format!(r#"<worksheet xmlns="{NS}">{body}</worksheet>"#)
}

/// The workbook of the sheets `Ledger` (the part `body` gives) and `Notes`.
pub(super) fn book_of(body: &str) -> Vec<u8> {
    let (ledger, notes) = (part(body), part(NOTES));
    let sheets = [("Ledger", ledger.as_str()), ("Notes", notes.as_str())];
    workbook_with(&sheets, Some(STYLES), ("", false))
}

pub(super) fn book() -> Vec<u8> {
    book_of(LEDGER)
}

/// The op `name` of the sheet `sheet` with the keys `keys` (written after
/// `"sheet"`, each as `,"key":value`).
pub(super) fn op(name: &str, sheet: &str, keys: &str) -> String {
    format!(r#"{{"op":"{name}","sheet":"{sheet}"{keys}}}"#)
}

pub(super) fn append(rows: &str) -> String {
    op("appendRows", "Ledger", &format!(r#","rows":{rows}"#))
}

pub(super) fn replace(rows: &str) -> String {
    op("replaceRows", "Ledger", &format!(r#","rows":{rows}"#))
}

pub(super) fn cell(at: &str, keys: &str) -> String {
    op("cell", "Ledger", &format!(r#","at":"{at}"{keys}"#))
}

pub(super) fn clear(range: &str) -> String {
    op(
        "merge",
        "Ledger",
        &format!(r#","range":"{range}","clearValues":true"#),
    )
}

/// The `sheets` entry of a sheet the workbook had.
pub(super) fn existing(name: &str, rows: (Value, Value), rows_op: Value) -> Value {
    json!({"name": name, "added": false, "firstRow": rows.0, "lastRow": rows.1, "rowsOp": rows_op})
}

/// The result of a session that wrote the workbook, whose styles part has
/// `formats` cell formats (the workbook has 3), and the sheets `sheets`.
pub(super) fn result(formats: u32, sheets: &Value) -> Value {
    json!({
        "ok": true,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [],
        "carriedDiagnostics": [],
        "stylesPart": {"cellFormats": formats, "cellFormatsAdded": formats - 3},
        "sheets": sheets,
    })
}

/// The result of a session that changed only the sheet `Ledger`: `sheets`
/// lists `Ledger` and `Notes`, and the `firstRow`, `lastRow` and `rowsOp` of
/// `Notes` are `null`.
pub(super) fn ledger_result(formats: u32, rows: (Value, Value), rows_op: Value) -> Value {
    let sheets = json!([
        existing("Ledger", rows, rows_op),
        existing("Notes", (Value::Null, Value::Null), Value::Null)
    ]);
    result(formats, &sheets)
}

/// The result of a session whose ops kept the 3 cell formats and gave no
/// `appendRows` or `replaceRows` op for `Ledger` or `Notes`: the `firstRow`,
/// `lastRow` and `rowsOp` of both are `null`.
pub(super) fn untouched() -> Value {
    ledger_result(3, (Value::Null, Value::Null), Value::Null)
}

/// The first diagnostic of a session that is not `ok`: its code, its args
/// and the line and the pointer of its location.
pub(super) fn refusal(lines: &[&str], input: &[u8]) -> Value {
    let report = found(lines, input);
    // A session that failed as `io` has an `error` and no diagnostic.
    assert_eq!(report["error"], Value::Null, "{report}");
    let first = &report["diagnostics"][0];
    json!({"code": first["code"], "args": first["args"], "location": first["location"]})
}

/// The diagnostic of an op that is refused; `extra` holds the args other than
/// `reason`, `op` and `hint` (`max`, `row`, `lastRow`, `firstRow`).
pub(super) fn refused(
    reason: &str,
    op: &str,
    hint: &str,
    place: (u64, &str),
    extra: &Value,
) -> Value {
    let mut args = json!({"reason": reason, "op": op, "hint": hint});
    for (key, number) in extra.as_object().into_iter().flatten() {
        args[key] = number.clone();
    }
    json!({
        "code": "op_refused",
        "args": args,
        "location": {"line": place.0, "pointer": place.1},
    })
}

/// The diagnostic of the refusal `reason`, whose args are only `reason`, `op`
/// and the empty `hint`.
pub(super) fn plain(reason: &str, op: &str, line: u64, pointer: &str) -> Value {
    refused(reason, op, "", (line, pointer), &json!({}))
}

pub(super) fn sheet_1(bytes: &[u8]) -> String {
    entry(bytes, SHEET_1)
}

fn sheet_2(bytes: &[u8]) -> String {
    entry(bytes, "xl/worksheets/sheet2.xml")
}

pub(super) const FULL_CALC: &str = r#"<calcPr fullCalcOnLoad="1"/>"#;

#[test]
fn two_appendrows_ops_write_their_rows_after_the_last_row_of_the_part_one_after_the_other() {
    let first = append(r#"[{"cells":[1,2]},{"cells":[3]}]"#);
    let second = append(r#"[{"cells":[4]}]"#);
    let (report, bytes) = written(&[OPEN, &first, &second, MODIFIED], &book());
    let rows = (json!(4), json!(6));
    assert_eq!(report, ledger_result(3, rows, json!("appendRows")));
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:B6"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row>"#,
            r#"<row r="4"><c r="A4"><v>1</v></c><c r="B4"><v>2</v></c></row>"#,
            r#"<row r="5"><c r="A5"><v>3</v></c></row>"#,
            r#"<row r="6"><c r="A6"><v>4</v></c></row></sheetData>"#,
        ))
    );
    assert_eq!(sheet_2(&bytes), part(NOTES));
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
}

#[test]
fn the_first_row_of_appendrows_follows_the_last_row_of_the_part_a_row_that_only_has_a_format_included()
 {
    let body = LEDGER.replace(
        "</sheetData>",
        r#"<row r="8" s="1" customFormat="1"/></sheetData>"#,
    );
    let rows = append(r#"[{"cells":[1]}]"#);
    let (report, bytes) = written(&[OPEN, &rows, MODIFIED], &book_of(&body));
    let appended = r#"<row r="9"><c r="A9"><v>1</v></c></row></sheetData>"#;
    let sheet = part(
        &body
            .replace("A1:B3", "A1:B9")
            .replace("</sheetData>", appended),
    );
    assert_eq!(
        report,
        ledger_result(3, (json!(9), json!(9)), json!("appendRows"))
    );
    assert_eq!(sheet_1(&bytes), sheet);
}

#[test]
fn the_first_row_of_appendrows_follows_the_cells_the_ops_before_it_wrote_and_the_cells_whose_format_is_held_until_the_save()
 {
    // B10 is a value, row 12 has a height, and F20 only has a style that is
    // laid over the format of the cell when the session saves.
    let ops = [
        OPEN,
        BOLD,
        &cell("B10", r#","value":1"#),
        &op("rowHeight", "Ledger", r#","row":12,"height":20"#),
        &cell("F20", r#","style":"Bold""#),
        &append(r#"[{"cells":[1]}]"#),
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(4, (json!(21), json!(21)), json!("appendRows"))
    );
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:F21"/>"#,
            r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row>"#,
            r#"<row r="10"><c r="B10"><v>1</v></c></row>"#,
            r#"<row r="12" ht="20" customHeight="1"/>"#,
            r#"<row r="20"><c r="F20" s="3"/></row>"#,
            r#"<row r="21"><c r="A21"><v>1</v></c></row></sheetData>"#,
        ))
    );
}

#[test]
fn a_row_of_appendrows_that_is_not_after_the_last_row_is_row_out_of_order_with_the_row_and_the_last_row()
 {
    let numbered = |row: u32| append(&format!(r#"[{{"cells":[1]}},{{"row":{row},"cells":[1]}}]"#));
    let extra = |row: u64, last: u64| json!({"row": row, "lastRow": last});
    // The last row of the part is 3, so a row the `appendRows` op gives must be
    // row 4 or a later one.
    let low = append(r#"[{"row":3,"cells":[1]}]"#);
    assert_eq!(
        refusal(&[OPEN, &low, MODIFIED], &book()),
        refused(
            "row_out_of_order",
            "appendRows",
            "",
            (2, "/rows/0/row"),
            &extra(3, 3)
        )
    );
    assert_eq!(
        refusal(&[OPEN, &numbered(4), MODIFIED], &book()),
        refused(
            "row_out_of_order",
            "appendRows",
            "",
            (2, "/rows/1/row"),
            &extra(4, 4)
        )
    );
    // The rows of a later op follow row 7, the last row of the op before it.
    let first = append(r#"[{"row":7,"cells":[1]}]"#);
    let behind = append(r#"[{"row":7,"cells":[1]}]"#);
    assert_eq!(
        refusal(&[OPEN, &first, &behind, MODIFIED], &book()),
        refused(
            "row_out_of_order",
            "appendRows",
            "",
            (3, "/rows/0/row"),
            &extra(7, 7)
        )
    );
    // Row 4, the row after the last row of the part, is the first row an
    // `appendRows` op may give.
    let ok = append(r#"[{"row":4,"cells":[1]}]"#);
    assert!(run(&[OPEN, &ok, MODIFIED], &book()).0["ok"] == true);
}

#[test]
fn a_cell_a_row_height_and_a_merge_that_clears_values_on_a_row_not_above_the_first_appended_row_are_refused_with_the_row_and_the_first_row()
 {
    let numbers = |row: u64| json!({"row": row, "firstRow": 10});
    let rows = append(r#"[{"row":10,"cells":[1]},{"row":12,"cells":[1]}]"#);
    let cases = [
        (cell("A10", r#","value":1"#), "cell", "/at", numbers(10)),
        (cell("A11", r#","value":null"#), "cell", "/at", numbers(11)),
        (
            cell("C40", r#","style":"Bold""#),
            "cell",
            "/at",
            numbers(40),
        ),
        (
            op("rowHeight", "Ledger", r#","row":10,"height":20"#),
            "rowHeight",
            "/row",
            numbers(10),
        ),
        (
            op("rowHeight", "Ledger", r#","row":11,"height":null"#),
            "rowHeight",
            "/row",
            numbers(11),
        ),
        (clear("D9:E10"), "merge", "/range", numbers(10)),
        (clear("D8:E30"), "merge", "/range", numbers(30)),
    ];
    for (later, name, pointer, extra) in cases {
        let ops = [OPEN, BOLD, &rows, &later, MODIFIED];
        let expected = refused("row_in_appended_rows", name, "", (4, pointer), &extra);
        assert_eq!(refusal(&ops, &book()), expected, "{later}");
    }
}

#[test]
fn a_cell_a_row_height_and_a_merge_that_clears_values_above_the_first_appended_row_are_applied() {
    let ops = [
        OPEN,
        &append(r#"[{"row":10,"cells":[1]}]"#),
        &cell("A9", r#","value":5"#),
        &op("rowHeight", "Ledger", r#","row":9,"height":20"#),
        &clear("D8:E9"),
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(10), json!(10)), json!("appendRows"))
    );
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:B10"/>"#,
            r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row>"#,
            r#"<row r="9" ht="20" customHeight="1"><c r="A9"><v>5</v></c></row>"#,
            r#"<row r="10"><c r="A10"><v>1</v></c></row></sheetData>"#,
            r#"<mergeCells count="1"><mergeCell ref="D8:E9"/></mergeCells>"#,
        ))
    );
}

#[test]
fn after_an_appendrows_that_wrote_no_row_the_next_appendrows_follows_the_last_row_of_the_cells_heights_and_cleared_ranges_of_the_ops_between_them()
 {
    // The row of the first `appendRows` has neither a cell nor a height, so the
    // op writes no row. The op after it writes a cell or a height to row 20, or
    // merges D19:E20 with `clearValues` (which writes no cell, since the range
    // holds no value, but whose last row is counted); the second `appendRows`
    // starts after row 20.
    let empty = append(r#"[{"cells":[]}]"#);
    let next = append(r#"[{"cells":[1]}]"#);
    let row_3 = r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row>"#;
    let row_21 = r#"<row r="21"><c r="A21"><v>1</v></c></row>"#;
    let cases = [
        (
            cell("A20", r#","value":1"#),
            r#"<row r="20"><c r="A20"><v>1</v></c></row>"#,
        ),
        (
            op("rowHeight", "Ledger", r#","row":20,"height":20"#),
            r#"<row r="20" ht="20" customHeight="1"/>"#,
        ),
        (clear("D19:E20"), ""),
    ];
    for (raise, row_20) in cases {
        let ops = [OPEN, &empty, &raise, &next, MODIFIED];
        let (report, bytes) = written(&ops, &book());
        let rows = (json!(21), json!(21));
        assert_eq!(
            report,
            ledger_result(3, rows, json!("appendRows")),
            "{raise}"
        );
        let sheet = sheet_1(&bytes);
        assert_eq!(
            between(&sheet, r#"<row r="3">"#, "</sheetData>"),
            format!("{row_3}{row_20}{row_21}</sheetData>"),
            "{raise}"
        );
        // A row that gives its number is refused when it is not after row 20.
        let low = append(r#"[{"row":20,"cells":[1]}]"#);
        let extra = json!({"row": 20, "lastRow": 20});
        let expected = refused(
            "row_out_of_order",
            "appendRows",
            "",
            (4, "/rows/0/row"),
            &extra,
        );
        let ops = [OPEN, &empty, &raise, &low, MODIFIED];
        assert_eq!(refusal(&ops, &book()), expected, "{raise}");
    }
}

#[test]
fn the_next_appendrows_follows_the_rows_an_appendrows_gave_with_neither_a_cell_nor_a_height() {
    // The rows 4 and 5 are given and not written; the second `appendRows`
    // follows row 5, the last row given, not row 3, the last row of the part.
    let empty = append(r#"[{"cells":[]},{"cells":[]}]"#);
    let next = append(r#"[{"cells":[1]}]"#);
    let (report, bytes) = written(&[OPEN, &empty, &next, MODIFIED], &book());
    let rows = (json!(6), json!(6));
    assert_eq!(report, ledger_result(3, rows, json!("appendRows")));
    let row_3 = r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><v>7</v></c></row>"#;
    let row_6 = r#"<row r="6"><c r="A6"><v>1</v></c></row>"#;
    assert_eq!(
        between(&sheet_1(&bytes), r#"<row r="3">"#, "</sheetData>"),
        format!("{row_3}{row_6}</sheetData>")
    );
    // A row that gives its number is refused when it is not after row 5.
    let low = append(r#"[{"row":5,"cells":[1]}]"#);
    let extra = json!({"row": 5, "lastRow": 5});
    let expected = refused(
        "row_out_of_order",
        "appendRows",
        "",
        (3, "/rows/0/row"),
        &extra,
    );
    assert_eq!(refusal(&[OPEN, &empty, &low, MODIFIED], &book()), expected);
}

#[test]
fn appendrows_writes_row_1048576_after_a_part_that_ends_at_row_1048575_and_is_op_invalid_after_a_part_that_ends_at_row_1048576()
 {
    let rows = |last: u32| {
        let body =
            format!(r#"<sheetData><row r="{last}"><c r="A{last}"><v>1</v></c></row></sheetData>"#);
        (book_of(&body), body)
    };
    let next = append(r#"[{"cells":[1]}]"#);
    // Row 1,048,575 is the last row of the part: the row after it is 1,048,576,
    // the last row a sheet may have.
    let (input, body) = rows(1_048_575);
    let (report, bytes) = written(&[OPEN, &next, MODIFIED], &input);
    let last = (json!(1_048_576), json!(1_048_576));
    assert_eq!(report, ledger_result(3, last, json!("appendRows")));
    let appended = r#"<row r="1048576"><c r="A1048576"><v>1</v></c></row></sheetData>"#;
    let expected = part(&body.replace("</sheetData>", appended));
    assert_eq!(sheet_1(&bytes), expected);
    // Row 1,048,576 is the last row of the part: no row a sheet may have is
    // after it, so the first row of the `appendRows` op is `op_invalid` with
    // the reason `out_of_range`.
    let (input, _) = rows(1_048_576);
    let expected = json!({
        "code": "op_invalid",
        "args": {"reason": "out_of_range", "op": "appendRows", "hint": "1 to 1048576"},
        "location": {"line": 2, "pointer": "/rows/0"},
    });
    assert_eq!(refusal(&[OPEN, &next, MODIFIED], &input), expected);
}

#[test]
fn the_first_appended_row_is_the_first_row_that_has_a_cell_or_a_height() {
    let rows = r#"[{"cells":[]},{"height":20,"cells":[]},{"cells":[1]}]"#;
    let ops = [OPEN, &append(rows), &cell("A4", r#","value":5"#), MODIFIED];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(5), json!(6)), json!("appendRows"))
    );
    let sheet = sheet_1(&bytes);
    let expected = concat!(
        r#"<row r="4"><c r="A4"><v>5</v></c></row>"#,
        r#"<row r="5" ht="20" customHeight="1"/>"#,
        r#"<row r="6"><c r="A6"><v>1</v></c></row>"#,
    );
    assert_eq!(
        between(&sheet, r#"<row r="4">"#, "</sheetData>"),
        format!("{expected}</sheetData>")
    );
    // Row 5 is the first appended row: a cell in it is refused, one in row 4
    // is not.
    let ops = [OPEN, &append(rows), &cell("A5", r#","value":5"#), MODIFIED];
    let expected = refused(
        "row_in_appended_rows",
        "cell",
        "",
        (3, "/at"),
        &json!({"row": 5, "firstRow": 5}),
    );
    assert_eq!(refusal(&ops, &book()), expected);
}

#[test]
fn replacerows_writes_the_rows_in_place_of_the_rows_of_the_part_from_row_1() {
    let rows = replace(r#"[{"cells":[1]},{"row":3,"cells":[2]}]"#);
    let (report, bytes) = written(&[OPEN, &rows, MODIFIED], &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(1), json!(3)), json!("replaceRows"))
    );
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:A3"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>2</v></c></row></sheetData>"#,
        ))
    );
    assert_eq!(sheet_2(&bytes), part(NOTES));
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
}

#[test]
fn the_rows_of_a_later_replacerows_follow_the_rows_of_the_one_before_it_and_a_replacerows_with_no_row_empties_the_sheet()
 {
    let (one, two) = (replace(r#"[{"cells":[1]}]"#), replace(r#"[{"cells":[2]}]"#));
    let (report, bytes) = written(&[OPEN, &one, &two, MODIFIED], &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(1), json!(2)), json!("replaceRows"))
    );
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:A2"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c></row></sheetData>"#,
        ))
    );
    let empty = replace("[]");
    let (report, bytes) = written(&[OPEN, &empty, MODIFIED], &book());
    assert_eq!(
        report,
        ledger_result(3, (Value::Null, Value::Null), json!("replaceRows"))
    );
    assert_eq!(
        sheet_1(&bytes),
        part(r#"<dimension ref="A1"/><sheetData/>"#)
    );
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
}

#[test]
fn an_appendrows_with_no_row_changes_no_row_and_still_asks_for_a_calculation() {
    let empty = append("[]");
    let (report, bytes) = written(&[OPEN, &empty, MODIFIED], &book());
    assert_eq!(
        report,
        ledger_result(3, (Value::Null, Value::Null), json!("appendRows"))
    );
    assert_eq!(sheet_1(&bytes), part(LEDGER));
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
}

#[test]
fn a_sheet_with_only_cell_ops_and_a_sheet_that_no_op_named_have_a_null_first_row_last_row_and_rows_op()
 {
    let ops = [OPEN, &cell("C3", r#","value":1"#), MODIFIED];
    let (report, _) = written(&ops, &book());
    assert_eq!(report, untouched());
}

#[test]
fn after_a_replacerows_a_cell_a_row_height_an_appendrows_and_a_merge_that_clears_values_are_refused()
 {
    let replaced = replace(r#"[{"cells":[1]}]"#);
    let cases = [
        (cell("A9", r#","value":1"#), "cell", ""),
        (cell("A9", r#","style":"Bold""#), "cell", ""),
        (
            op("rowHeight", "Ledger", r#","row":9,"height":null"#),
            "rowHeight",
            "",
        ),
        (append(r#"[{"cells":[1]}]"#), "appendRows", ""),
        (append("[]"), "appendRows", ""),
        (clear("D1:E2"), "merge", "/clearValues"),
    ];
    for (later, name, pointer) in cases {
        let ops = [OPEN, BOLD, &replaced, &later, MODIFIED];
        let expected = plain("rows_replaced", name, 4, pointer);
        assert_eq!(refusal(&ops, &book()), expected, "{later}");
    }
}

#[test]
fn after_a_replacerows_the_ops_that_do_not_change_the_rows_and_another_replacerows_are_accepted() {
    let ops = [
        OPEN,
        &replace(r#"[{"cells":[1]}]"#),
        &op("merge", "Ledger", r#","range":"D1:E2""#),
        &op("unmerge", "Ledger", r#","range":"D1:E2""#),
        &op("columnWidth", "Ledger", r#","columns":"B","width":12"#),
        &op("freezePanes", "Ledger", r#","rows":1"#),
        &op("protectSheet", "Ledger", ""),
        &op("unprotectSheet", "Ledger", ""),
        &replace(r#"[{"cells":[2]}]"#),
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(1), json!(2)), json!("replaceRows"))
    );
    let sheet = sheet_1(&bytes);
    let data = concat!(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
        r#"<row r="2"><c r="A2"><v>2</v></c></row></sheetData>"#,
    );
    assert_eq!(between(&sheet, "<sheetData>", "</sheetData>"), data);
    assert!(sheet.contains(r#"<col min="2" max="2" width="12" customWidth="1"/>"#));
    assert!(sheet.contains(r#"<pane ySplit="1""#));
    assert!(!sheet.contains("sheetProtection"));
    assert!(!sheet.contains("mergeCell"));
}

#[test]
fn a_replacerows_after_a_cell_a_row_height_an_appendrows_or_a_merge_that_clears_values_is_refused()
{
    let earlier = [
        cell("A9", r#","value":1"#),
        cell("A9", r#","style":"Bold""#),
        op("rowHeight", "Ledger", r#","row":9,"height":20"#),
        op("rowHeight", "Ledger", r#","row":1,"height":null"#),
        append(r#"[{"cells":[1]}]"#),
        append("[]"),
        clear("D1:E2"),
    ];
    for before in earlier {
        let rows = replace(r#"[{"cells":[1]}]"#);
        let ops = [OPEN, BOLD, &before, &rows, MODIFIED];
        let expected = plain("rows_edited", "replaceRows", 4, "");
        assert_eq!(refusal(&ops, &book()), expected, "{before}");
    }
    // A `merge` without `clearValues` and a `columnWidth` on `Ledger`, and a
    // `cell` op on the sheet `Notes`, do not change the rows of `Ledger`.
    let ops = [
        OPEN,
        &op("merge", "Ledger", r#","range":"D1:E2""#),
        &op("columnWidth", "Ledger", r#","columns":"B","width":12"#),
        &cell("A1", r#","value":1"#).replace("Ledger", "Notes"),
        &replace(r#"[{"cells":[1]}]"#),
        MODIFIED,
    ];
    assert_eq!(written(&ops, &book()).0["ok"], true);
}

#[test]
fn appendrows_and_replacerows_on_a_sheet_the_session_added_are_refused_with_the_hint_rows() {
    let create = r#"{"op":"create"}"#;
    let add = r#"{"op":"addSheet","name":"Rows"}"#;
    for name in ["appendRows", "replaceRows"] {
        let line = op(name, "Rows", r#","rows":[]"#);
        let report = run_created(&[create, add, &line, MODIFIED]);
        let first = &report["diagnostics"][0];
        let got =
            json!({"code": first["code"], "args": first["args"], "location": first["location"]});
        let expected = refused(
            "rows_on_added_sheet",
            name,
            "rows",
            (3, "/sheet"),
            &json!({}),
        );
        assert_eq!(got, expected);
    }
    // `rows` on a sheet the workbook had is refused with
    // `rows_on_existing_sheet`, which has no hint.
    let rows = op("rows", "Ledger", r#","rows":[]"#);
    let expected = plain("rows_on_existing_sheet", "rows", 2, "/sheet");
    assert_eq!(refusal(&[OPEN, &rows, MODIFIED], &book()), expected);
}

/// The report of a session that creates a workbook; the report is not `ok`,
/// and no workbook is written.
fn run_created(lines: &[&str]) -> Value {
    let (report, bytes) = played(&(lines.join("\n") + "\n"), None);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    report
}

#[test]
fn the_first_appended_row_stays_the_first_row_of_the_first_appendrows_after_a_second_one() {
    let (first, second) = (
        append(r#"[{"cells":[1]},{"cells":[1]}]"#),
        append(r#"[{"cells":[1]}]"#),
    );
    let numbers = json!({"row": 5, "firstRow": 4});
    let expected = refused("row_in_appended_rows", "cell", "", (4, "/at"), &numbers);
    let ops = [
        OPEN,
        &first,
        &second,
        &cell("A5", r#","value":1"#),
        MODIFIED,
    ];
    assert_eq!(refusal(&ops, &book()), expected);
    let ops = [OPEN, &first, &second, MODIFIED];
    let (report, _) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(4), json!(6)), json!("appendRows"))
    );
}

#[test]
fn after_an_appendrows_with_no_row_the_next_appendrows_computes_the_last_row_of_the_sheet_again() {
    let (empty, rows) = (append("[]"), append(r#"[{"cells":[1]}]"#));
    let value = cell("A20", r#","value":1"#);
    let (report, _) = written(&[OPEN, &empty, &value, &rows, MODIFIED], &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(21), json!(21)), json!("appendRows"))
    );
    let extra = json!({"row": 20, "lastRow": 20});
    let low = append(r#"[{"row":20,"cells":[1]}]"#);
    let expected = refused(
        "row_out_of_order",
        "appendRows",
        "",
        (4, "/rows/0/row"),
        &extra,
    );
    assert_eq!(
        refusal(&[OPEN, &empty, &value, &low, MODIFIED], &book()),
        expected
    );
}

/// The workbook of `count` sheets `S1`, `S2`, … with no row.
fn book_of_sheets(count: usize) -> Vec<u8> {
    let names: Vec<String> = (1..=count).map(|n| format!("S{n}")).collect();
    let empty = part("<sheetData/>");
    let sheets: Vec<(&str, &str)> = names
        .iter()
        .map(|name| (name.as_str(), empty.as_str()))
        .collect();
    workbook_with(&sheets, Some(STYLES), ("", false))
}

#[test]
fn the_sheets_the_workbook_had_that_are_given_rows_count_toward_the_limit_of_8_and_a_deleted_sheet_does_not()
 {
    let input = book_of_sheets(9);
    let rows =
        |name: &str, sheet: u32| op(name, &format!("S{sheet}"), r#","rows":[{"cells":[1]}]"#);
    let mut eight: Vec<String> = (1..=4).map(|n| rows("appendRows", n)).collect();
    eight.extend((5..=8).map(|n| rows("replaceRows", n)));
    let lines = |tail: &[&str]| -> Vec<String> {
        let mut all = vec![String::from(OPEN)];
        all.extend(eight.iter().cloned());
        all.extend(tail.iter().map(|line| (*line).to_owned()));
        all
    };
    let over = |name: &str| {
        let extra = json!({"max": 8});
        refused(
            "sheets_with_rows_too_many",
            name,
            "",
            (10, "/sheet"),
            &extra,
        )
    };
    for name in ["appendRows", "replaceRows"] {
        let all = lines(&[&rows(name, 9), MODIFIED]);
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        assert_eq!(refusal(&all, &input), over(name));
    }
    // A sheet given a row is counted once however many rows it is given, and
    // a sheet given only an op with no row (S9) is not counted.
    let empty = op("replaceRows", "S9", r#","rows":[]"#);
    let more = rows("appendRows", 1);
    let all = lines(&[&more, &empty, MODIFIED]);
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let (report, _) = written(&all, &input);
    let sheets = report["sheets"].as_array().unwrap();
    assert_eq!(sheets.len(), 9);
    let first = existing("S1", (json!(1), json!(2)), json!("appendRows"));
    assert_eq!(sheets[0], first);
    let last = existing("S9", (Value::Null, Value::Null), json!("replaceRows"));
    assert_eq!(sheets[8], last);
    // After S1, a sheet given rows, is deleted, a ninth sheet can be given
    // rows.
    let delete = r#"{"op":"deleteSheet","sheet":"S1"}"#;
    let all = lines(&[delete, &rows("appendRows", 9), MODIFIED]);
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let (report, _) = written(&all, &input);
    assert_eq!(report["sheets"].as_array().unwrap().len(), 8);
}

#[test]
fn a_string_past_the_most_a_cell_holds_in_appended_rows_is_cut_and_reported_at_its_cell() {
    let long = "a".repeat(32_768);
    let rows = append(&format!(r#"[{{"cells":["{long}"]}}]"#));
    let (mut report, _) = written(&[OPEN, &rows, MODIFIED], &book());
    for diagnostic in report["diagnostics"].as_array_mut().unwrap() {
        diagnostic.as_object_mut().unwrap().remove("origin");
    }
    assert_eq!(
        report["diagnostics"],
        json!([{
            "code": "cell_truncated",
            "severity": "warn",
            "message": "the text of a cell of the sheet `Ledger` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length",
            "decidedBy": null,
            "fix": null,
            "args": {"sheet": "Ledger"},
            "location": {"line": 2, "pointer": "/rows/0/cells/0", "place": "A4"},
        }])
    );
}

#[test]
fn a_formula_with_no_text_in_appendrows_and_replacerows_is_malformed_at_its_cell() {
    for (name, write) in [
        ("appendRows", append as fn(&str) -> String),
        ("replaceRows", replace),
    ] {
        for formula in ["", " "] {
            let rows = write(&format!(
                r#"[{{"cells":[1]}},{{"cells":[1,{{"formula":"{formula}"}}]}}]"#
            ));
            assert_eq!(
                refusal(&[OPEN, &rows, MODIFIED], &book()),
                json!({
                    "code": "op_invalid",
                    "args": {"reason": "formula_malformed", "op": name, "hint": ""},
                    "location": {"line": 2, "pointer": "/rows/1/cells/1"},
                }),
                "{name} {formula:?}"
            );
        }
    }
}
