//! The table of a worksheet the workbook had whose rows `replaceRows` ops
//! replace, end to end through the public functions: the whole table part
//! written when the new rows hold its header, and each refusal, as its reason,
//! its hint and its place, when they do not or when the range the table would
//! have meets another range.

use super::existing_headers::workbook_of_tables;
use super::existing_rows::{append, ledger_result, op, refusal, refused, replace, sheet_1};
use super::follow_append::{LEDGER_RELS, after, items, items_with, repacked, rows, targeted_again};
use super::tables::table;
use super::{MODIFIED, written};
use crate::support::{played, zip_entry};
use serde_json::{Value, json};

const OPEN: &str = r#"{"op":"open"}"#;

/// The refusal of the session of `ops` on a sheet with the content `body` and
/// the tables `tables`.
fn refusal_of(body: &str, tables: &[String], ops: &[&str]) -> Value {
    let input = workbook_of_tables(body, tables, &[]);
    refusal(&[&[OPEN], ops, &[MODIFIED]].concat(), &input)
}

/// The refusal `reason` of the first `replaceRows` op, on line `line`, with the
/// range `hint`.
fn replace_refused(reason: &str, hint: &str, line: u64) -> Value {
    refused(reason, "replaceRows", hint, (line, ""), &json!({}))
}

/// The refusal of the rows `given` for the table `Items` on `A1:C5`.
fn refusal_of_rows(given: &str) -> Value {
    refusal_of(&rows(5, ""), &[items("A1:C5")], &[&replace(given)])
}

#[test]
fn a_table_ends_at_the_last_row_that_replaces_its_rows() {
    let input = workbook_of_tables(&rows(3, ""), &[items("A1:C3")], &[]);
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]},{"cells":[2]},{"cells":[3]}]"#);
    let ops = [OPEN, &given, MODIFIED].join("\n") + "\n";
    let (report, bytes) = played(&ops, Some(&input));
    let expected = ledger_result(3, (json!(1), json!(4)), json!("replaceRows"));
    assert_eq!(report, expected);
    let part = zip_entry(&bytes.unwrap(), "xl/tables/table1.xml").unwrap();
    assert_eq!(part, items("A1:C4"));
}

#[test]
fn a_table_gets_shorter_and_keeps_one_row_below_its_header() {
    for (more, expected) in [
        (r#",{"cells":[1]},{"cells":[2]}"#, "A1:C3"),
        (r#",{"cells":[1]}"#, "A1:C2"),
        ("", "A1:C2"),
        // A row with a height alone is not a row of the table, and one with
        // cells beside its columns is.
        (r#",{"cells":[1]},{"height":30,"cells":[]}"#, "A1:C2"),
        (r#",{"cells":[1]},{"cells":[null,null,null,1]}"#, "A1:C3"),
    ] {
        let given = replace(&format!(r#"[{{"cells":["a","b","c"]}}{more}]"#));
        let got = after(&rows(5, ""), &[items("A1:C5")], &[&given]);
        assert_eq!(got, [items(expected)], "{more}");
    }
}

#[test]
fn the_header_is_looked_for_in_its_row_and_the_columns_of_the_table() {
    let given = replace(concat!(
        r#"[{"cells":["Title"]},{"row":3,"cells":["x","a","b","c","a"]},"#,
        r#"{"cells":[1,2]}]"#
    ));
    let got = after(&rows(5, ""), &[items("B3:D5")], &[&given]);
    assert_eq!(got, [items("B3:D4")]);
    // The rows of a later op follow those of the first.
    let header = replace(r#"[{"cells":["Title"]}]"#);
    let more = replace(r#"[{"row":3,"cells":[null,"a","b","c"]},{"row":9,"cells":[1]}]"#);
    let got = after(&rows(5, ""), &[items("B3:D5")], &[&header, &more]);
    assert_eq!(got, [items("B3:D9")]);
}

#[test]
fn a_header_in_the_last_row_of_a_sheet_is_the_whole_table() {
    let given = replace(r#"[{"row":1048576,"cells":["a","b","c"]}]"#);
    let last = items("A1048576:C1048576");
    let got = after(&rows(1, ""), std::slice::from_ref(&last), &[&given]);
    assert_eq!(got, [last]);
}

#[test]
fn the_columns_are_put_in_the_order_of_the_header_with_their_id_and_formula() {
    let formula =
        r#"name="c"><calculatedColumnFormula>1+1</calculatedColumnFormula></tableColumn>"#;
    let before = items("A1:C3").replace(r#"name="c"/>"#, formula);
    let given = replace(r#"[{"cells":["c","a","b"]},{"cells":[1]}]"#);
    let got = after(&rows(3, ""), std::slice::from_ref(&before), &[&given]);
    let (start, rest) = before.split_once(r#"<tableColumn id="1""#).unwrap();
    let (_, end) = rest.split_once("</tableColumns>").unwrap();
    let columns = concat!(
        r#"<tableColumn id="3" name="c"><calculatedColumnFormula>1+1</calculatedColumnFormula></tableColumn>"#,
        r#"<tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns>"#,
    );
    let expected = format!("{start}{columns}{end}").replace("A1:C3", "A1:C2");
    assert_eq!(got, [expected]);
}

#[test]
fn a_name_is_compared_as_it_reads_and_exactly() {
    let named = items("A1:C3").replace(r#"name="b""#, r#"name="b_x000a_&amp;""#);
    let given = |b: &str| replace(&format!(r#"[{{"cells":["a",{b},"c"]}},{{"cells":[1]}}]"#));
    let got = after(
        &rows(3, ""),
        std::slice::from_ref(&named),
        &[&given(r#""b\n&""#)],
    );
    assert_eq!(got, [named.replace("A1:C3", "A1:C2")]);
    let expected = replace_refused("table_header", "A1:C3", 2);
    for other in [r#""b_x000a_&""#, r#""B\n&""#, r#""b\n& ""#, r#""b""#] {
        let got = refusal_of(&rows(3, ""), std::slice::from_ref(&named), &[&given(other)]);
        assert_eq!(got, expected, "{other}");
    }
}

#[test]
fn the_conditions_the_sort_and_the_insert_row_are_removed_and_the_buttons_stay() {
    let kept = items("A1:C3");
    let filtered = items_with("A1:C3", r#"insertRow="1""#).replace(
        r#"<autoFilter ref="A1:C3"/>"#,
        concat!(
            r#"<autoFilter ref="A1:C3"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn></autoFilter>"#,
            r#"<sortState ref="A2:C3"><sortCondition ref="A2:A3"/></sortState>"#,
        ),
    );
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]},{"cells":[1]}]"#);
    let got = after(&rows(3, ""), &[filtered], &[&given]);
    assert_eq!(got, [kept]);
}

#[test]
fn a_button_hidden_for_one_column_is_shown_again() {
    let hidden = items("A1:C3").replace(
        r#"<autoFilter ref="A1:C3"/>"#,
        r#"<autoFilter ref="A1:C3"><filterColumn colId="1" hiddenButton="1"/></autoFilter>"#,
    );
    assert_ne!(hidden, items("A1:C3"));
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]},{"cells":[1]}]"#);
    let got = after(&rows(3, ""), &[hidden], &[&given]);
    assert_eq!(got, [items("A1:C3")]);
}

#[test]
fn rows_without_the_names_of_the_columns_in_the_header_row_are_table_header() {
    let expected = replace_refused("table_header", "A1:C5", 2);
    for given in [
        "[]",
        r#"[{"cells":["a","b"]}]"#,
        r#"[{"cells":["a","b","d"]}]"#,
        r#"[{"cells":["a","b","b"]}]"#,
        r#"[{"cells":["a","b",1]}]"#,
        r#"[{"cells":["a","b",null,"c"]}]"#,
        r#"[{"cells":["a","b",{"formula":"\"c\"","result":"c"}]}]"#,
        r#"[{"row":2,"cells":["a","b","c"]}]"#,
        r#"[{"cells":["a","b"]},{"cells":["a","b","c"]}]"#,
    ] {
        assert_eq!(refusal_of_rows(given), expected, "{given}");
    }
    // The names of two columns are the same, or there are fewer than cells.
    let given = replace(r#"[{"cells":["a","a","c"]}]"#);
    let twice = table(1, "Items", "A1:C5", &["a", "a", "c"]);
    assert_eq!(refusal_of(&rows(5, ""), &[twice], &[&given]), expected);
    let given = replace(r#"[{"cells":["a","b","c"]}]"#);
    let fewer = table(1, "Items", "A1:C5", &["a", "b"]);
    assert_eq!(refusal_of(&rows(5, ""), &[fewer], &[&given]), expected);
    // It is at the first of two ops, and a fault of a later op comes first.
    let first = replace(r#"[{"cells":["a"]}]"#);
    let merge = r#"{"op":"unmerge","sheet":"Ledger","range":"A1:B2"}"#;
    let tables = [items("A1:C5")];
    let got = refusal_of(&rows(5, ""), &tables, &[&first, &replace("[]")]);
    assert_eq!(got, expected);
    let got = refusal_of(&rows(5, ""), &tables, &[&first, merge]);
    let missing = refused("merge_missing", "unmerge", "", (3, "/range"), &json!({}));
    assert_eq!(got, missing);
}

#[test]
fn a_table_that_cannot_take_other_rows_is_table_header_when_the_op_is_read() {
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]}]"#);
    // The op after it has a fault, which is not reached.
    let merge = r#"{"op":"unmerge","sheet":"Ledger","range":"A1:B2"}"#;
    let expected = replace_refused("table_header", "A1:C5", 2);
    let none = r#"headerRowCount="0""#;
    for tables in [
        vec![items_with("A1:C5", r#"totalsRowCount="1""#)],
        vec![items_with("A1:C5", r#"tableType="queryTable""#)],
        vec![items_with("A1:C5", r#"headerRowCount="2""#)],
        vec![items("A1:C5"), table(2, "More", "E1:F5", &["d", "e"])],
        vec![items_with("E1:G5", none), items("A1:C5")],
        vec![items("A1:C5").replace("<autoFilter", "<other/><autoFilter")],
    ] {
        let got = refusal_of(&rows(5, ""), &tables, &[&given, merge]);
        assert_eq!(got, expected, "{tables:?}");
    }
}

#[test]
fn a_table_two_relationships_of_its_sheet_target_keeps_its_range() {
    let tables = [items("A1:C5")];
    let input = targeted_again(&workbook_of_tables(&rows(5, ""), &tables, &[]), 1);
    // Its range cannot be changed, so it cannot take other rows.
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]}]"#);
    let got = refusal(&[OPEN, &given, MODIFIED], &input);
    assert_eq!(got, replace_refused("table_header", "A1:C5", 2));
    // Nor does it follow the rows appended right below it.
    let bytes = written(
        &[OPEN, &append(r#"[{"cells":[1]}]"#), MODIFIED],
        Some(&input),
    );
    let part = zip_entry(&bytes, "xl/tables/table1.xml").unwrap();
    assert_eq!([part], tables);
}

#[test]
fn a_table_the_relationships_of_two_sheets_target_keeps_its_range() {
    let empty = items_with("A1:C2", r#"insertRow="1""#);
    let input = workbook_of_tables(&rows(1, ""), &[empty], &[]);
    let input = repacked(&input, |entries| {
        let rels = zip_entry(&input, LEDGER_RELS).unwrap();
        entries.push(("xl/worksheets/_rels/sheet2.xml.rels".to_owned(), rels));
    });
    let given = replace(r#"[{"cells":["a","b","c"]},{"cells":[1]}]"#);
    let got = refusal(&[OPEN, &given, MODIFIED], &input);
    assert_eq!(got, replace_refused("table_header", "A1:C2", 2));
    // The rows of both sheets are in its range: it is not empty any more.
    let ledger = append(r#"[{"cells":[1]},{"cells":[1]}]"#);
    let notes = op("appendRows", "Notes", r#","rows":[{"cells":[1]}]"#);
    let bytes = written(&[OPEN, &ledger, &notes, MODIFIED], Some(&input));
    let part = zip_entry(&bytes, "xl/tables/table1.xml").unwrap();
    assert_eq!(part, items("A1:C2"));
}

#[test]
fn the_tables_with_no_header_of_a_sheet_whose_rows_are_replaced_stay() {
    let none = r#"headerRowCount="0""#;
    let more = table(2, "More", "E1:F5", &["d", "e"]).replace(" ref=", &format!(" {none} ref="));
    let tables = [items_with("A1:C5", none), more];
    let given = replace(r#"[{"cells":[1]},{"cells":[1]}]"#);
    assert_eq!(after(&rows(5, ""), &tables, &[&given]), tables);
}

#[test]
fn an_array_formula_in_a_column_of_the_table_is_table_array() {
    let header = |more: &str| replace(&format!(r#"[{{"cells":["a","b","c"]}},{more}]"#));
    let array = r#"{"formula":"SUM(A1:B2*2)","array":"RANGE"}"#;
    let at = |cells: &str, range: &str| {
        header(&format!(
            r#"{{"cells":[{cells}{}]}}"#,
            array.replace("RANGE", range)
        ))
    };
    let expected = replace_refused("table_array", "A1:C2", 2);
    let tables = [items("A1:C5")];
    for given in [at("1,1,", "C2"), at("", "A2:B2")] {
        assert_eq!(refusal_of(&rows(5, ""), &tables, &[&given]), expected);
    }
    let got = after(&rows(5, ""), &tables, &[&at("1,1,1,", "D2:E2")]);
    assert_eq!(got, [items("A1:C2")]);
    // An array formula above the header counts too.
    let above = replace(&format!(
        r#"[{{"cells":[{}]}},{{"cells":["a","b","c"]}}]"#,
        array.replace("RANGE", "A1")
    ));
    let got = refusal_of(&rows(5, ""), &[items("A2:C5")], &[&above]);
    assert_eq!(got, replace_refused("table_array", "A2:C3", 2));
    // The header is compared first, and the merged ranges after.
    let wrong = replace(&format!(
        r#"[{{"cells":["a","b"]}},{{"cells":[{}]}}]"#,
        array.replace("RANGE", "A2")
    ));
    let got = refusal_of(&rows(5, ""), &tables, &[&wrong]);
    assert_eq!(got, replace_refused("table_header", "A1:C5", 2));
    let merged = rows(
        5,
        r#"<mergeCells count="1"><mergeCell ref="C2:D2"/></mergeCells>"#,
    );
    let got = refusal_of(&merged, &tables, &[&at("1,1,", "C2")]);
    assert_eq!(got, expected);
}

/// The rows of a header and `count` more.
fn header_and(count: usize) -> String {
    let more = r#",{"cells":[1]}"#.repeat(count);
    replace(&format!(r#"[{{"cells":["a","b","c"]}}{more}]"#))
}

#[test]
fn a_merged_range_that_meets_the_new_range_is_refused_at_the_op_that_gave_one_of_them() {
    let merged = rows(
        3,
        r#"<mergeCells count="1"><mergeCell ref="C6:D6"/></mergeCells>"#,
    );
    let tables = [items("A1:C3")];
    let got = refusal_of(&merged, &tables, &[&header_and(5)]);
    assert_eq!(got, replace_refused("table_merge", "C6:D6", 2));
    assert_eq!(after(&merged, &tables, &[&header_and(4)]), [items("A1:C5")]);
    let unmerge = r#"{"op":"unmerge","sheet":"Ledger","range":"C6:D6"}"#;
    let got = after(&merged, &tables, &[&header_and(5), unmerge]);
    assert_eq!(got, [items("A1:C6")]);
    // A range this session merges, before the rows or after them.
    let merge = r#"{"op":"merge","sheet":"Ledger","range":"C6:D6"}"#;
    let refused_at = |line| {
        refused(
            "merge_table",
            "merge",
            "A1:C6",
            (line, "/range"),
            &json!({}),
        )
    };
    let got = refusal_of(&rows(3, ""), &tables, &[&header_and(5), merge]);
    assert_eq!(got, refused_at(3));
    let got = refusal_of(&rows(3, ""), &tables, &[merge, &header_and(5)]);
    assert_eq!(got, refused_at(2));
    // A range on the rows the table no longer has.
    let got = after(&rows(9, ""), &[items("A1:C9")], &[&header_and(4), merge]);
    assert_eq!(got, [items("A1:C5")]);
}

#[test]
fn an_auto_filter_that_meets_the_new_range_is_refused_at_the_op_that_gave_one_of_them() {
    let filtered = rows(3, r#"<autoFilter ref="B6:D9"/>"#);
    let tables = [items("A1:C3")];
    let got = refusal_of(&filtered, &tables, &[&header_and(5)]);
    assert_eq!(got, replace_refused("auto_filter_table", "B6:D9", 2));
    assert_eq!(
        after(&filtered, &tables, &[&header_and(4)]),
        [items("A1:C5")]
    );
    let none = r#"{"op":"autoFilter","sheet":"Ledger","range":null}"#;
    let got = after(&filtered, &tables, &[&header_and(5), none]);
    assert_eq!(got, [items("A1:C6")]);
    let filter = r#"{"op":"autoFilter","sheet":"Ledger","range":"C6:D9"}"#;
    let got = refusal_of(&rows(3, ""), &tables, &[&header_and(5), filter]);
    let place = (3, "/range");
    let expected = refused(
        "auto_filter_table",
        "autoFilter",
        "A1:C6",
        place,
        &json!({}),
    );
    assert_eq!(got, expected);
    let got = after(&rows(9, ""), &[items("A1:C9")], &[&header_and(4), filter]);
    assert_eq!(got, [items("A1:C5")]);
}

#[test]
fn the_table_of_another_sheet_is_not_looked_at() {
    let tables = [items("A1:C3")];
    let input = workbook_of_tables(&rows(3, ""), &tables, &[]);
    let notes = op("replaceRows", "Notes", r#","rows":[{"cells":[1]}]"#);
    let bytes = written(&[OPEN, &notes, MODIFIED], Some(&input));
    let part = zip_entry(&bytes, "xl/tables/table1.xml").unwrap();
    assert_eq!([part], tables);
    let untouched = workbook_of_tables(&rows(3, ""), &tables, &[]);
    assert_eq!(sheet_1(&bytes), sheet_1(&untouched));
}
