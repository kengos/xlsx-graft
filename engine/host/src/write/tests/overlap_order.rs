//! The order in which the overlaps of one sheet are reported when the session
//! saves, as the reference page `diagnostics-write` gives it: the session has
//! one of each kind, and the op of the kind reported is taken out in turn.

use super::add_table::add;
use super::auto_filter::{OPEN, SAVE, found, sheet, workbook};
use super::{ADD, CREATE};
use serde_json::{Value, json};

/// A kind of overlap: the op it is reported at, and its reason, hint and
/// pointer.
type Kind<'a> = (&'a str, &'a str, &'a str, &'a str);

/// An op of the sheet `name` with the range `range`.
fn over(name: &str, op: &str, range: &str) -> String {
    json!({"op": op, "sheet": name, "range": range}).to_string()
}

/// An `addTable` of two columns from `at` to the row `last`.
fn table(name: &str, table: &str, at: &str, last: u32) -> String {
    let keys = format!(r#""name":"{table}","at":"{at}","columns":["a","b"],"lastRow":{last}"#);
    add(name, &keys)
}

/// Asserts that the session `start`, then `ops`, then `save` reports each of
/// `kinds` in turn, once the ops of those before it are taken out.
fn assert_in_order(start: &[&str], mut ops: Vec<&str>, kinds: &[Kind<'_>], input: Option<&[u8]>) {
    for (op, reason, hint, pointer) in kinds {
        let at = ops.iter().position(|given| given == op).unwrap();
        let lines = [start, &ops, &[SAVE]].concat();
        let name = &serde_json::from_str::<Value>(op).unwrap()["op"];
        let expected = json!({
            "code": "op_refused",
            "args": {"reason": reason, "op": name, "hint": hint},
            "location": {"line": start.len() + at + 1, "pointer": pointer},
        });
        assert_eq!(found(&lines, input), expected);
        ops.remove(at);
    }
}

#[test]
fn the_merges_of_a_sheet_the_workbook_had_come_before_its_tables_and_its_filter() {
    let had = r#"<sheetData/><mergeCells count="1"><mergeCell ref="E1:F1"/></mergeCells>"#;
    // The sheet has a table over J10:K12 too.
    let input = workbook(&sheet(had), "");
    let filter = over("Data", "autoFilter", "A9:C20");
    let (one, two) = (
        table("Data", "One", "A5", 9),
        table("Data", "Two", "B9", 11),
    );
    let three = table("Data", "Three", "F1", 2);
    let over_one = over("Data", "merge", "A7:A8");
    let (first, second) = (
        over("Data", "merge", "P1:Q1"),
        over("Data", "merge", "Q1:R1"),
    );
    let over_table = over("Data", "merge", "K12:L13");
    let ops = [
        &filter,
        &one,
        &two,
        &three,
        &over_one,
        &first,
        &second,
        &over_table,
    ];
    let kinds = [
        (&*over_table, "merge_table", "J10:K12", "/range"),
        (&*second, "merge_overlap", "P1:Q1", "/range"),
        (&*two, "table_overlap", "A5:B9", "/at"),
        (&*over_one, "merge_table", "A5:B9", "/range"),
        (&*three, "table_merge", "E1:F1", "/at"),
        (&*filter, "auto_filter_table", "A5:B9", "/range"),
    ];
    let ops = ops.map(String::as_str).to_vec();
    assert_in_order(&[OPEN], ops, &kinds, Some(&input));
}

#[test]
fn the_merges_of_a_sheet_the_session_added_come_before_its_tables_and_its_filter() {
    let filter = over("Sheet1", "autoFilter", "A9:C20");
    let one = table("Sheet1", "One", "A5", 9);
    let two = table("Sheet1", "Two", "B9", 11);
    let over_one = over("Sheet1", "merge", "A7:A8");
    let (first, second) = (
        over("Sheet1", "merge", "P1:Q1"),
        over("Sheet1", "merge", "Q1:R1"),
    );
    let ops = [&filter, &one, &two, &over_one, &first, &second];
    let kinds = [
        (&*second, "merge_overlap", "P1:Q1", "/range"),
        (&*two, "table_overlap", "A5:B9", "/at"),
        (&*over_one, "merge_table", "A5:B9", "/range"),
        (&*filter, "auto_filter_table", "A5:B9", "/range"),
    ];
    let ops = ops.map(String::as_str).to_vec();
    assert_in_order(&[CREATE, ADD], ops, &kinds, None);
}

#[test]
fn the_links_of_a_sheet_come_after_every_other_overlap() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let link = |name: &str, range: &str| {
        let to = json!({"sheet": name});
        json!({"op": "hyperlink", "sheet": name, "range": range, "target": to}).to_string()
    };
    for (name, start, input) in [
        ("Sheet1", &[CREATE, ADD][..], None),
        ("Data", &[OPEN][..], Some(&*input)),
    ] {
        let (one, two) = (link(name, "A1"), link(name, "A1:B1"));
        let (first, second) = (over(name, "merge", "P1:Q1"), over(name, "merge", "Q1:R1"));
        let filter = over(name, "autoFilter", "A9:C20");
        let of_filter = table(name, "One", "A5", 9);
        let ops = [&one, &two, &filter, &of_filter, &first, &second];
        let kinds = [
            (&*second, "merge_overlap", "P1:Q1", "/range"),
            (&*filter, "auto_filter_table", "A5:B9", "/range"),
            (&*two, "hyperlink_overlap", "A1", "/range"),
        ];
        let ops = ops.map(String::as_str).to_vec();
        assert_in_order(start, ops, &kinds, input);
    }
}
