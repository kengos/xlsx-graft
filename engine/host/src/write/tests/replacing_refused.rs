//! `replaceRows` on a worksheet whose table cannot take the rows, end to end
//! through the public functions: each refusal as its code, its args, and the line
//! and pointer of its location, and which one is reported when more than one
//! holds.

use super::existing_cells::{MODIFIED, OPEN};
use super::existing_headers::workbook_of;
use super::existing_rows::{op, refusal, refused, replace};
use super::following::{no_range, sheet, table};
use serde_json::{Value, json};

const HEADER: &str = r#"[{"cells":["c1","c2","c3"]},{"cells":[1,2,3]},{"cells":[1,2,3]}]"#;

/// The refusal of `lines`, after `open`, on the sheet `ledger` with `tables`.
fn found_with(ledger: &str, tables: &[String], lines: &[&str]) -> Value {
    let lines: Vec<&str> = [&[OPEN], lines, &[MODIFIED]].concat();
    refusal(&lines, &workbook_of(ledger, tables, &[]))
}

/// As [`found_with`], for the table of [`table`] over `A1:C5`.
fn found(ledger: &str, lines: &[&str]) -> Value {
    found_with(ledger, &[table(1, "A1:C5", "")], lines)
}

/// The refusal `reason` of the `replaceRows` op on line `line`.
fn at_op(reason: &str, hint: &str, line: u64) -> Value {
    refused(reason, "replaceRows", hint, (line, ""), &json!({}))
}

#[test]
fn a_table_that_cannot_take_other_rows_is_refused_when_the_op_is_read() {
    let plain = || table(1, "A1:C5", "");
    let with = |attributes: &str| vec![table(1, "A1:C5", attributes)];
    let twice = plain().replace("</table>", "<tableColumns/></table>");
    let missing = plain().replace(r#" name="c2""#, "");
    let bare = table(2, "E1:G5", r#" headerRowCount="0""#);
    // The rows are those of the table, and the op after them would be refused
    // too: the first is reported when it is read.
    let lines = [replace(HEADER), op("merge", "None", r#","range":"A1:B1""#)];
    let lines = [lines[0].as_str(), &lines[1]];
    for tables in [
        with(r#" totalsRowCount="1""#),
        with(r#" headerRowCount="2""#),
        with(r#" tableType="queryTable""#),
        with(r#" tableType="xml""#),
        vec![plain(), table(2, "E1:G5", "")],
        // One with no header row counts.
        vec![plain(), bare.clone()],
        vec![bare, plain()],
        vec![twice],
        vec![missing],
    ] {
        let got = found_with(&sheet(5, ""), &tables, &lines);
        assert_eq!(got, at_op("table_header", "A1:C5", 2), "{tables:?}");
    }
}

#[test]
fn a_table_beside_a_part_that_gives_no_range_is_refused_when_the_op_is_read() {
    let lines = [replace(HEADER), op("merge", "None", r#","range":"A1:B1""#)];
    let lines = [lines[0].as_str(), &lines[1]];
    for other in no_range(2) {
        let plain = table(1, "A1:C5", "");
        for tables in [[plain.clone(), other.clone()], [other, plain]] {
            let got = found_with(&sheet(5, ""), &tables, &lines);
            assert_eq!(got, at_op("table_header", "A1:C5", 2), "{tables:?}");
        }
    }
}

#[test]
fn a_sheet_that_keeps_a_filter_a_merge_or_a_row_in_a_wrapper_is_refused_as_before() {
    let wrapped = |body: &str| {
        format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Fallback>{body}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    for ledger in [
        sheet(5, &wrapped(r#"<autoFilter ref="Z1:Z2"/>"#)),
        sheet(
            5,
            &wrapped(r#"<mergeCells count="1"><mergeCell ref="Y1:Z2"/></mergeCells>"#),
        ),
        sheet(5, "").replace("</sheetData>", &format!("{}</sheetData>", wrapped(""))),
    ] {
        let got = found(&ledger, &[&replace(HEADER)]);
        assert_eq!(got, at_op("table_header", "A1:C5", 2), "{ledger}");
    }
}

#[test]
fn rows_whose_header_is_not_the_names_of_the_columns_are_refused_at_the_first_op() {
    let first = op("freezePanes", "Ledger", r#","rows":1,"columns":0"#);
    for rows in [
        // One is another name, not there, there twice, not a string, or of
        // another case.
        r#"[{"cells":["c1","c2","new"]}]"#,
        r#"[{"cells":["c1","c2"]}]"#,
        r#"[{"cells":["c1","c2","c1"]}]"#,
        r#"[{"cells":["c1","c2",3]}]"#,
        r#"[{"cells":["c1","c2",{"formula":"A1","result":"c3"}]}]"#,
        r#"[{"cells":["c1","c2","C3"]}]"#,
        // One column to the right, and one row down.
        r#"[{"cells":[null,"c1","c2","c3"]}]"#,
        r#"[{"row":2,"cells":["c1","c2","c3"]}]"#,
        "[]",
    ] {
        let got = found(&sheet(5, ""), &[&first, &replace(rows), &replace("[]")]);
        assert_eq!(got, at_op("table_header", "A1:C5", 3), "{rows}");
    }
}

#[test]
fn a_header_in_the_last_row_of_a_sheet_is_refused_because_no_row_is_below_it() {
    let tables = [table(1, "A1048576:C1048576", "")];
    let header = replace(r#"[{"row":1048576,"cells":["c1","c2","c3"]}]"#);
    let got = found_with(&sheet(5, ""), &tables, &[&header]);
    assert_eq!(got, at_op("table_header", "A1048576:C1048576", 2));
}

#[test]
fn a_fault_of_a_later_op_comes_before_the_header() {
    let merge = op("merge", "None", r#","range":"A1:B1""#);
    let got = found(&sheet(5, ""), &[&replace("[]"), &merge]);
    assert_eq!(got["args"]["reason"], "sheet_missing", "{got}");
    assert_eq!(got["location"]["line"], 3);
}

#[test]
fn an_array_formula_or_a_spill_in_a_column_of_the_table_is_refused_with_the_new_range() {
    let rows = |last: &str| {
        let header = r#"{"cells":["c1","c2","c3"]}"#;
        replace(&format!(r#"[{header},{{"cells":[1]}},{{"cells":{last}}}]"#))
    };
    for last in [
        r#"[null,{"formula":"SEQUENCE(2)"}]"#,
        r#"[null,null,{"formula":"D1:E1","array":"C3:D3"}]"#,
        r#"[{"formula":"D1:D2","array":"A3"}]"#,
    ] {
        let got = found(&sheet(5, ""), &[&rows(last)]);
        assert_eq!(got, at_op("table_array", "A1:C3", 2), "{last}");
    }
    // In a row above the header, for a table that starts lower.
    let above =
        replace(r#"[{"cells":[{"formula":"SEQUENCE(1)"}]},{"row":3,"cells":["c1","c2","c3"]}]"#);
    let got = found_with(&sheet(5, ""), &[table(1, "A3:C5", "")], &[&above]);
    assert_eq!(got, at_op("table_array", "A3:C4", 2));
}

#[test]
fn a_merged_range_or_a_filter_over_the_new_range_is_refused_at_its_op_or_at_the_rows() {
    let rows = replace(HEADER);
    let merges = r#"<mergeCells count="1"><mergeCell ref="C3:D3"/></mergeCells>"#;
    let filter = r#"<autoFilter ref="C3:F9"/>"#;
    let at_range =
        |reason: &str, op: &str, line| refused(reason, op, "A1:C3", (line, "/range"), &json!({}));
    let of_part = |after: &str| found(&sheet(5, after), &[&rows]);
    assert_eq!(of_part(merges), at_op("table_merge", "C3:D3", 2));
    assert_eq!(of_part(filter), at_op("auto_filter_table", "C3:F9", 2));
    let merge = op("merge", "Ledger", r#","range":"C3:D3""#);
    let set = op("autoFilter", "Ledger", r#","range":"C3:F9""#);
    let of_ops = |lines: &[&str]| found(&sheet(5, ""), lines);
    for lines in [[merge.as_str(), &rows], [&rows, &merge]] {
        let line = 2 + lines.iter().position(|line| *line == merge).unwrap() as u64;
        assert_eq!(of_ops(&lines), at_range("merge_table", "merge", line));
    }
    assert_eq!(
        of_ops(&[&rows, &set]),
        at_range("auto_filter_table", "autoFilter", 3)
    );
    // Below the new range, where the table was, nothing is in the way of rows
    // that are more: the new range is the one compared.
    let more = replace(&HEADER.replace(
        "}]",
        r#"},{"cells":[1]},{"cells":[1]},{"cells":[1]},{"cells":[1]}]"#,
    ));
    let below = op("merge", "Ledger", r#","range":"A7:B7""#);
    let expected = refused("merge_table", "merge", "A1:C7", (3, "/range"), &json!({}));
    assert_eq!(of_ops(&[&more, &below]), expected);
}

#[test]
fn the_header_is_checked_first_then_the_array_formulas_then_the_overlaps() {
    let merges =
        r#"<autoFilter ref="B2:F9"/><mergeCells count="1"><mergeCell ref="B2:D2"/></mergeCells>"#;
    let ledger = sheet(5, merges);
    let merge = op("merge", "Ledger", r#","range":"C3:D3""#);
    let rows = |header: &str, value: &str| {
        replace(&format!(
            r#"[{{"cells":["c1","c2","{header}"]}},{{"cells":[{value}]}},{{"cells":[1]}}]"#
        ))
    };
    let spill = r#"{"formula":"SEQUENCE(2)"}"#;
    let of = |lines: &[&str]| found(&ledger, lines);
    assert_eq!(
        of(&[&merge, &rows("x", spill)]),
        at_op("table_header", "A1:C5", 3)
    );
    assert_eq!(
        of(&[&merge, &rows("c3", spill)]),
        at_op("table_array", "A1:C3", 3)
    );
    let first = refused("merge_table", "merge", "A1:C3", (2, "/range"), &json!({}));
    assert_eq!(of(&[&merge, &rows("c3", "1")]), first);
    assert_eq!(of(&[&rows("c3", "1")]), at_op("table_merge", "B2:D2", 2));
}
