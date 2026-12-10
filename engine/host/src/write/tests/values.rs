//! How many JSON values a line of a session may hold, which values are
//! counted, and the order in which the faults of a `rows` op are found: the
//! keys of the op, its `columns`, then its `rows` in the order the document
//! writes them.

use crate::support::played;
use serde_json::{Value, json};

const CREATE: &str = r#"{"op":"create"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"Rows"}"#;
const SAVE: &str = r#"{"op":"save"}"#;

/// The most values a line holds, outside the `rows` and `columns` of a `rows`
/// op.
const MAX: usize = 1_024;

fn run(lines: &[&str]) -> Value {
    played(&(lines.join("\n") + "\n"), None).0
}

/// The first diagnostic of a session that is not `ok`: its code, reason, op,
/// line, pointer (`null` when it has none), hint and `row` and `lastRow`.
fn found(lines: &[&str]) -> Value {
    let report = run(lines);
    assert_eq!(report["ok"], false, "{report}");
    let first = &report["diagnostics"][0];
    let args = &first["args"];
    json!([
        first["code"],
        args["reason"],
        args["op"],
        first["location"]["line"],
        first["location"]["pointer"],
        args["hint"],
        [args["row"], args["lastRow"]],
    ])
}

/// The elements `from` to `to` of the array `seen`.
fn pick(seen: &Value, from: usize, to: usize) -> Value {
    Value::Array(seen.as_array().unwrap()[from..to].to_vec())
}

/// A line of the op `op` that has a key `x` holding an array of `elements`
/// zeros: with `op` and `elements`, `elements + 2` values (`op` is one, the
/// array is one) and `sheet`, which a content op needs, `elements + 3`.
fn padded(op: &str, extra: &str, elements: usize) -> String {
    let zeros = vec!["0"; elements].join(",");
    format!(r#"{{"op":"{op}"{extra},"x":[{zeros}]}}"#)
}

#[test]
fn a_line_of_1024_values_is_read_and_a_line_of_1025_is_values_too_many() {
    for op in ["merge", "style", "setDefinedName", "save"] {
        let within = padded(op, "", MAX - 2);
        let over = padded(op, "", MAX - 1);
        let (invalid, many) = (found(&[CREATE, ADD, &within]), found(&[CREATE, ADD, &over]));
        assert_eq!(
            pick(&invalid, 0, 2),
            json!(["op_invalid", "unknown_key"]),
            "{op}"
        );
        assert_eq!(
            many,
            json!([
                "op_invalid",
                "values_too_many",
                op,
                3,
                null,
                "1024",
                [null, null]
            ]),
            "{op}"
        );
    }
}

#[test]
fn the_first_line_is_counted_too() {
    let within = padded("create", "", MAX - 2);
    let over = padded("open", "", MAX - 1);
    assert_eq!(found(&[&within])[1], "unknown_key");
    let seen = found(&[&over]);
    assert_eq!(pick(&seen, 1, 4), json!(["values_too_many", "open", 1]));
}

#[test]
fn a_value_that_is_not_an_object_has_no_values_to_count_and_is_not_object() {
    let array = format!("[{}]", vec!["0"; 5_000].join(","));
    let seen = found(&[CREATE, &array]);
    assert_eq!(pick(&seen, 1, 4), json!(["not_object", "", 2]));
}

#[test]
fn the_values_of_the_rows_and_the_columns_of_a_rows_op_are_not_counted() {
    let rows: Vec<Value> = (0..3_000).map(|row| json!({"cells": [row, "a"]})).collect();
    let columns: Vec<Value> = (0..2_000).map(|_| json!({"type": "auto"})).collect();
    let op = json!({"op": "rows", "sheet": "Rows", "columns": columns, "rows": rows});
    let report = run(&[CREATE, ADD, &op.to_string(), SAVE]);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["sheets"][0]["lastRow"], 3_000);
}

#[test]
fn the_other_values_of_a_rows_op_are_counted_up_to_1024() {
    let within = padded("rows", r#","sheet":"Rows""#, MAX - 3);
    let over = padded("rows", r#","sheet":"Rows""#, MAX - 2);
    assert_eq!(
        pick(&found(&[CREATE, ADD, &within]), 0, 5),
        json!(["op_invalid", "unknown_key", "rows", 3, "/x"])
    );
    assert_eq!(
        found(&[CREATE, ADD, &over]),
        json!([
            "op_invalid",
            "values_too_many",
            "rows",
            3,
            null,
            "1024",
            [null, null]
        ])
    );
}

#[test]
fn a_line_whose_op_is_not_a_string_is_wrong_type_before_its_values_are_counted() {
    let zeros = vec!["0"; MAX + 5].join(",");
    let line = format!(r#"{{"op":[{zeros}]}}"#);
    let seen = found(&[CREATE, &line]);
    assert_eq!(
        pick(&seen, 1, 6),
        json!(["wrong_type", "", 2, "/op", "a string"])
    );
}

#[test]
fn the_last_rows_and_the_last_columns_of_an_op_are_the_ones_read() {
    let first = r#""columns":[{"type":"nope"}],"rows":[{"row":9,"cells":[{"number":"x"}]}]"#;
    let last = r#""columns":[{"type":"string"}],"rows":[{"row":4,"cells":["a"]}]"#;
    let op = format!(r#"{{"op":"rows","sheet":"Rows",{first},{last}}}"#);
    let report = run(&[CREATE, ADD, &op, SAVE]);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(
        report["sheets"],
        json!([{"name": "Rows", "added": true, "firstRow": 4, "lastRow": 4, "rowsOp": null}])
    );
}

#[test]
fn the_keys_columns_and_rows_are_found_in_that_order_and_before_the_first_row() {
    let op = |text: &str| format!(r#"{{"op":"rows","sheet":"Rows",{text}}}"#);
    let cases = [
        (op(r#""rows":1,"columns":[1],"z":0"#), ("unknown_key", "/z")),
        (
            op(r#""rows":1,"columns":[1]"#),
            ("not_object", "/columns/0"),
        ),
        (op(r#""columns":[]"#), ("required", "")),
        (
            op(r#""rows":[{"cells":[{"number":"x"}]}],"columns":[{"type":"nope"}]"#),
            ("unknown_value", "/columns/0/type"),
        ),
    ];
    for (line, (reason, pointer)) in cases {
        let seen = found(&[CREATE, ADD, &line]);
        assert_eq!(
            (&seen[1], &seen[4]),
            (&json!(reason), &json!(pointer)),
            "{line}"
        );
    }
}

#[test]
fn the_rows_are_read_in_the_order_of_the_document_so_an_earlier_refusal_comes_first() {
    let rows = r#"{"op":"rows","sheet":"Rows","rows":[
        {"row":2,"cells":[1]},{"row":2,"cells":[2]},{"cells":[{"number":"x"}]}]}"#
        .replace('\n', "");
    assert_eq!(
        found(&[CREATE, ADD, &rows, SAVE]),
        json!([
            "op_refused",
            "row_out_of_order",
            "rows",
            3,
            "/rows/1/row",
            "",
            [2, 2]
        ])
    );
    // A fault of an earlier row, and a row out of order after it.
    let rows = r#"{"op":"rows","sheet":"Rows","rows":[
        {"row":5,"cells":[{"number":"x"}]},{"row":1,"cells":[1]}]}"#
        .replace('\n', "");
    let seen = found(&[CREATE, ADD, &rows, SAVE]);
    assert_eq!(pick(&seen, 0, 2), json!(["op_invalid", "wrong_type"]));
    assert_eq!(seen[4], "/rows/0/cells/0");
}

#[test]
fn the_line_after_save_names_its_op_whatever_it_holds() {
    let line = padded("rows", "", 5_000);
    let seen = found(&[CREATE, ADD, SAVE, &line]);
    assert_eq!(pick(&seen, 1, 4), json!(["line_after_save", "rows", 4]));
    let seen = found(&[CREATE, ADD, SAVE, "[1]"]);
    assert_eq!(pick(&seen, 1, 4), json!(["line_after_save", "", 4]));
}

#[test]
fn the_values_of_rows_and_columns_count_for_an_op_that_is_not_a_rows_op() {
    let zeros = vec!["0"; MAX].join(",");
    for key in ["rows", "columns"] {
        let line = format!(r#"{{"op":"merge","sheet":"x","{key}":[{zeros}]}}"#);
        let seen = found(&[CREATE, ADD, &line]);
        assert_eq!(
            pick(&seen, 1, 4),
            json!(["values_too_many", "merge", 3]),
            "{key}"
        );
    }
    let line = format!(
        r#"{{"op":"merge","sheet":"x","rows":[{}]}}"#,
        vec!["0"; MAX - 4].join(",")
    );
    assert_eq!(found(&[CREATE, ADD, &line])[1], "unknown_key");
}

#[test]
fn a_string_cut_in_a_later_row_is_reported_at_that_row() {
    let long = "x".repeat(32_768);
    let rows = json!({"op": "rows", "sheet": "Rows", "rows": [
        {"cells": [1]}, {"cells": [2]}, {"cells": [3, long]}]})
    .to_string();
    let report = run(&[CREATE, ADD, &rows, SAVE]);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(
        report["diagnostics"][0]["location"]["pointer"],
        "/rows/2/cells/1"
    );
}

#[test]
fn a_line_that_is_not_an_object_and_not_json_is_malformed_with_the_column() {
    let deep = "[".repeat(200);
    for (line, column) in [("1e400", 5), ("\"\\ud800\"", 8), (deep.as_str(), 128)] {
        let seen = found(&[CREATE, line]);
        let hint = format!("column {column}");
        assert_eq!(
            pick(&seen, 1, 6),
            json!(["malformed", "", 2, null, hint]),
            "{line}"
        );
    }
}
