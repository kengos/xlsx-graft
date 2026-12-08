//! Reading the bytes of a batch in passes: the rows pushed before a fault, a
//! key that is written twice, the order of the document against the order of
//! the checks, a value that is not the kind a key takes, and bytes that are
//! not a batch.

use super::{read_bytes, styles};
use crate::rows::{JsonAt, Lookups, RowsJsonReason, RowsReadError, ValueForm, read_rows};
use xlsx_graft_cell::CellValue;

/// The error the bytes `json` are refused with.
fn refused(json: &str) -> (JsonAt, RowsJsonReason) {
    let error = read_bytes(json.as_bytes(), 0).unwrap_err();
    (error.at, error.reason)
}

/// The cells of the only row of `json`, as (column, value) pairs.
fn cells(json: &str) -> Vec<(u16, CellValue<'static>)> {
    let batch = read_bytes(json.as_bytes(), 0).unwrap();
    let rows: Vec<_> = batch.rows().collect();
    assert_eq!(rows.len(), 1);
    rows[0].cells.iter().map(|c| (c.column, c.value)).collect()
}

#[test]
fn each_row_is_pushed_when_it_is_read_and_the_rows_before_a_fault_stay_pushed() {
    let json = br#"{"rows": [{"row": 1, "cells": [1]}, {"row": 2, "cells": [2]},
        {"row": 3, "cells": [{"number": "x"}]}, {"row": 4, "cells": [4]}]}"#;
    let mut pushed = Vec::new();
    let outcome = read_rows(json, &Lookups { style: &styles }, 0, &mut |row| {
        pushed.push(row.number);
        Ok::<(), ()>(())
    });
    let Err(RowsReadError::Json(error)) = outcome else {
        panic!("not a fault of the JSON");
    };
    assert_eq!(
        error.at,
        JsonAt::Cell {
            row_index: 2,
            cell_index: 0,
            row: 3,
            form: ValueForm::Other
        }
    );
    assert_eq!(pushed, [1, 2]);
}

#[test]
fn an_error_of_push_ends_the_reading_before_the_faults_of_the_rows_after_it() {
    let json = br#"{"rows": [{"cells": []}, {"cells": []}, {"bogus": 1}]}"#;
    let mut pushed = 0;
    let outcome = read_rows(json, &Lookups { style: &styles }, 0, &mut |_| {
        pushed += 1;
        if pushed == 2 { Err("stop") } else { Ok(()) }
    });
    assert!(matches!(
        outcome,
        Err(RowsReadError::Push {
            index: 1,
            row_given: false,
            error: "stop"
        })
    ));
}

#[test]
fn the_last_of_a_key_that_is_written_twice_is_the_one_read() {
    // `rows` twice: the first has a fault and is not used.
    let json = r#"{"rows": [{"cells": [{"number": "x"}]}], "rows": [{"row": 5, "cells": ["a"]}]}"#;
    assert_eq!(cells(json), [(1, CellValue::String("a"))]);
    // `columns` twice, the first of which is not an array.
    let json = r#"{"columns": 1, "columns": [{"type": "number"}], "rows": [{"cells": [2]}]}"#;
    assert_eq!(cells(json), [(1, CellValue::Integer(2))]);
    // The last `columns` is not an array.
    let json = r#"{"columns": [], "columns": 1, "rows": []}"#;
    assert_eq!(refused(json), (JsonAt::Columns, RowsJsonReason::NotArray));
    // The last `rows` is not an array.
    let json = r#"{"rows": [], "rows": 1}"#;
    assert_eq!(refused(json), (JsonAt::Root, RowsJsonReason::NotArray));
    // `cells`, `row`, `height`, a cell's `style` and its tag, twice.
    let json = r#"{"rows": [{"cells": 1, "cells": ["a"], "row": 0, "row": 3,
        "height": 999, "height": 4}]}"#;
    let batch = read_bytes(json.as_bytes(), 0).unwrap();
    let row = batch.rows().next().unwrap();
    assert_eq!((row.number, row.height, row.cells.len()), (3, Some(4.0), 1));
    let json = r#"{"rows": [{"cells": [{"style": "nope", "string": "a", "style": "date1", "string": "b"}]}]}"#;
    let found = cells(json);
    assert_eq!(found, [(1, CellValue::String("b"))]);
    let batch = read_bytes(json.as_bytes(), 0).unwrap();
    let cell = batch.rows().next().unwrap().cells[0];
    assert_eq!(cell.style, Some(1));
}

#[test]
fn a_tag_is_one_tag_however_many_times_it_is_written_and_two_tags_are_two() {
    let tagged = |text: &str| format!(r#"{{"rows": [{{"cells": [{text}]}}]}}"#);
    let one = tagged(r#"{"string": "a", "string": "b", "style": "text1"}"#);
    assert_eq!(cells(&one), [(1, CellValue::String("b"))]);
    // The tags in each order of their names, with the first written before and
    // after another, and a tag written again between them.
    for text in [
        r#"{"string": "a", "number": 1}"#,
        r#"{"number": 1, "string": "a"}"#,
        r#"{"number": 1, "string": "a", "number": 2}"#,
        r#"{"string": "a", "number": 1, "string": "b", "bool": true}"#,
    ] {
        let value = tagged(text);
        let (at, reason) = refused(&value);
        assert_eq!(reason, RowsJsonReason::TagCount, "{text}");
        assert!(matches!(at, JsonAt::Cell { .. }));
    }
    // The tag that is the least in dictionary order is the one taken when it
    // is the only tag, and a tag with a name no type has is refused by name.
    let value = tagged(r#"{"zz": 1}"#);
    assert_eq!(refused(&value).1, RowsJsonReason::UnknownKey("zz".into()));
    // A cell that has a `style` and no tag is a cell with only a cell format.
    let value = tagged(r#"{"style": "text1"}"#);
    assert_eq!(cells(&value), [(1, CellValue::Empty)]);
}

#[test]
fn the_keys_a_row_a_column_or_the_batch_does_not_take_are_reported_by_the_first_name() {
    // The least of the names is reported whatever the order they are written
    // in: one that is less than the one kept, and one that is more.
    let (at, reason) = refused(r#"{"rows": [{"cells": [], "zz": 1, "b": 2, "c": 3}]}"#);
    assert_eq!(at, JsonAt::Row { index: 0 });
    assert_eq!(reason, RowsJsonReason::UnknownKey("b".into()));
    let json = r#"{"columns": [{"zz": 1, "b": 2, "c": 3}], "rows": []}"#;
    let (at, reason) = refused(json);
    assert_eq!(at, JsonAt::Column { index: 0 });
    assert_eq!(reason, RowsJsonReason::UnknownKey("b".into()));
    let (at, reason) = refused(r#"{"zz": 1, "rows": [], "b": 2, "c": 3}"#);
    assert_eq!(at, JsonAt::Root);
    assert_eq!(reason, RowsJsonReason::UnknownKey("b".into()));
}

#[test]
fn the_faults_of_the_batch_are_found_in_the_order_keys_columns_rows() {
    // The key `rows` is checked after `columns` and before the rows, and the
    // keys before both.
    let (at, reason) = refused(r#"{"rows": 1, "columns": [1], "zz": 0}"#);
    assert_eq!(
        (at, reason),
        (JsonAt::Root, RowsJsonReason::UnknownKey("zz".into()))
    );
    let (at, reason) = refused(r#"{"rows": 1, "columns": [1]}"#);
    assert_eq!(
        (at, reason),
        (JsonAt::Column { index: 0 }, RowsJsonReason::NotObject)
    );
    let (at, reason) = refused(r#"{"columns": 1, "rows": 1}"#);
    assert_eq!((at, reason), (JsonAt::Columns, RowsJsonReason::NotArray));
    let (at, reason) = refused(r#"{"rows": 1}"#);
    assert_eq!((at, reason), (JsonAt::Root, RowsJsonReason::NotArray));
    let (at, reason) = refused(r#"{"columns": []}"#);
    assert_eq!(
        (at, reason),
        (JsonAt::Root, RowsJsonReason::MissingKey("rows"))
    );
}

#[test]
fn in_a_row_the_checks_come_in_their_order_whatever_the_order_the_row_is_written_in() {
    let cells = vec!["1"; 16_385].join(",");
    let json = format!(r#"{{"rows": [{{"cells": [{cells}], "height": 999, "row": 0, "zz": 1}}]}}"#);
    assert_eq!(
        refused(&json),
        (
            JsonAt::Row { index: 0 },
            RowsJsonReason::UnknownKey("zz".into())
        )
    );
    let json = format!(r#"{{"rows": [{{"cells": [{cells}], "height": 999, "row": 0}}]}}"#);
    assert_eq!(
        refused(&json),
        (JsonAt::Row { index: 0 }, RowsJsonReason::RowNumber)
    );
    let json = format!(r#"{{"rows": [{{"cells": [{cells}], "height": 999}}]}}"#);
    assert_eq!(
        refused(&json),
        (JsonAt::Row { index: 0 }, RowsJsonReason::RowHeight)
    );
    let json = format!(r#"{{"rows": [{{"cells": [{cells}, {{"number": "x"}}]}}]}}"#);
    assert_eq!(
        refused(&json),
        (JsonAt::Row { index: 0 }, RowsJsonReason::TooManyCells)
    );
}

#[test]
fn more_than_16384_columns_are_refused_before_any_column_is_checked() {
    let columns = vec!["{}"; 16_385].join(",");
    let json = format!(r#"{{"columns": [1, {columns}], "rows": []}}"#);
    assert_eq!(
        refused(&json),
        (
            JsonAt::Column { index: 16_384 },
            RowsJsonReason::TooManyCells
        )
    );
}

#[test]
fn a_value_that_is_not_an_object_is_not_a_row_and_not_a_column() {
    for value in ["1", "-1", "1.5", r#""x""#, "true", "null", "[]", "[1, [2]]"] {
        let json = format!(r#"{{"rows": [{{"cells": []}}, {value}]}}"#);
        assert_eq!(
            refused(&json),
            (JsonAt::Row { index: 1 }, RowsJsonReason::NotObject),
            "{value}"
        );
        let json = format!(r#"{{"columns": [{value}], "rows": []}}"#);
        assert_eq!(
            refused(&json),
            (JsonAt::Column { index: 0 }, RowsJsonReason::NotObject),
            "{value}"
        );
        if !value.starts_with('[') {
            let json = format!(r#"{{"rows": [{{"cells": {value}}}]}}"#);
            let expected = (JsonAt::Row { index: 0 }, RowsJsonReason::NotArray);
            assert_eq!(refused(&json), expected, "{value}");
        }
    }
    let json = r#"{"rows": [{"cells": {"a": [1, {"b": null}]}}]}"#;
    assert_eq!(
        refused(json),
        (JsonAt::Row { index: 0 }, RowsJsonReason::NotArray)
    );
}

#[test]
fn each_kind_of_value_is_read_as_a_cell_a_tag_a_row_number_and_a_height() {
    let json = r#"{"rows": [{"row": 2.0, "height": 1e1, "cells": [
        -5, 5, 1.5, "t", true, null, {"number": -7}, {"bool": false}, {"string": "x"}]}]}"#;
    let batch = read_bytes(json.as_bytes(), 0).unwrap();
    let row = batch.rows().next().unwrap();
    assert_eq!((row.number, row.height), (2, Some(10.0)));
    let values: Vec<_> = row.cells.iter().map(|cell| cell.value).collect();
    assert_eq!(
        values,
        [
            CellValue::Integer(-5),
            CellValue::Integer(5),
            CellValue::Number(1.5),
            CellValue::String("t"),
            CellValue::Bool(true),
            CellValue::Integer(-7),
            CellValue::Bool(false),
            CellValue::String("x"),
        ]
    );
    let kinds =
        |value: &str| refused(&format!(r#"{{"rows": [{{"row": {value}, "cells": []}}]}}"#)).1;
    for value in ["[]", "{}", "[1, {\"a\": 2}]", "{\"a\": [1]}"] {
        assert_eq!(kinds(value), RowsJsonReason::RowNumber, "{value}");
    }
    let json = r#"{"rows": [{"cells": [[1, 2]]}]}"#;
    assert!(matches!(refused(json).1, RowsJsonReason::Mismatch { .. }));
    let json = r#"{"rows": [{"cells": [{"style": [1], "string": "a"}]}]}"#;
    assert!(matches!(refused(json).1, RowsJsonReason::Mismatch { .. }));
    let json = r#"{"rows": [{"cells": [{"style": {"a": 1}, "string": "a"}]}]}"#;
    assert!(matches!(refused(json).1, RowsJsonReason::Mismatch { .. }));
}

#[test]
fn a_string_with_an_escape_and_a_key_with_an_escape_are_read_as_the_text_they_stand_for() {
    let json = r#"{"ro\u0077s": [{"c\u0065lls": ["a\u0041\n\"", {"str\u0069ng": "\ud83d\ude00"}],
        "he\u0069ght": 3, "\u0072ow": 9}]}"#;
    let batch = read_bytes(json.as_bytes(), 0).unwrap();
    let row = batch.rows().next().unwrap();
    assert_eq!((row.number, row.height), (9, Some(3.0)));
    assert_eq!(row.cells[0].value, CellValue::String("aA\n\""));
    assert_eq!(row.cells[1].value, CellValue::String("\u{1f600}"));
    let json = r#"{"rows": [{"cells": [], "b\u0069": 1}], "columns": [{"s\u0074yle": "nope"}]}"#;
    assert_eq!(refused(json).1, RowsJsonReason::StyleName("nope".into()));
    let json = r#"{"rows": [{"cells": [], "b\u0069": 1}]}"#;
    assert_eq!(refused(json).1, RowsJsonReason::UnknownKey("bi".into()));
}

#[test]
fn bytes_that_are_not_a_json_object_are_a_fault_at_the_batch() {
    for json in [
        "[]",
        "1",
        "-1",
        "1.5",
        r#""x""#,
        "true",
        "null",
        "[1, {\"a\": [2]}]",
        " \n[] ",
    ] {
        assert_eq!(
            refused(json),
            (JsonAt::Root, RowsJsonReason::NotObject),
            "{json}"
        );
    }
    for (json, column) in [
        ("", 0),
        ("{\"rows\":", 8),
        ("{\"rows\": []} x", 14),
        ("[1,", 3),
        ("x", 1),
    ] {
        assert_eq!(
            refused(json),
            (JsonAt::Root, RowsJsonReason::NotJson(column)),
            "{json:?}"
        );
    }
    // Bytes that are not UTF-8.
    let error = read_bytes(b"{\"rows\": [\"\xff\"]}", 0).unwrap_err();
    assert!(matches!(error.reason, RowsJsonReason::NotJson(_)));
}

#[test]
fn a_nesting_deeper_than_the_parser_allows_is_a_fault_not_a_crash() {
    let deep = format!(
        r#"{{"rows": [{{"cells": [{}{}]}}]}}"#,
        "[".repeat(200),
        "]".repeat(200)
    );
    assert!(matches!(refused(&deep).1, RowsJsonReason::NotJson(_)));
}

#[test]
fn the_text_of_not_json_row_after_last_a_push_error_and_a_json_error_says_what_they_are() {
    assert_eq!(
        RowsJsonReason::NotJson(7).to_string(),
        "not JSON (the parser stopped at column 7)"
    );
    assert_eq!(
        RowsJsonReason::RowAfterLast.to_string(),
        "a row that leaves out `row` follows row 1048576, the last row"
    );
    let push: RowsReadError<String> = RowsReadError::Push {
        index: 3,
        row_given: true,
        error: "late".to_owned(),
    };
    assert_eq!(push.to_string(), "rows[3]: late");
    let json: RowsReadError<String> = RowsReadError::Json(super::refused(&serde_json::json!({})));
    assert_eq!(json.to_string(), "the batch: the key `rows` is missing");
}

#[test]
fn a_text_that_is_not_a_value_says_how_the_type_of_its_column_or_tag_writes_one() {
    for (kind, form) in [
        ("date", ValueForm::Date),
        ("time", ValueForm::Time),
        ("datetime", ValueForm::DateTime),
        ("duration", ValueForm::Duration),
    ] {
        let column =
            format!(r#"{{"columns": [{{"type": "{kind}"}}], "rows": [{{"cells": ["x"]}}]}}"#);
        let tag = format!(r#"{{"rows": [{{"cells": [{{"{kind}": "x"}}]}}]}}"#);
        for json in [column, tag] {
            let error = read_bytes(json.as_bytes(), 0).unwrap_err();
            assert!(
                matches!(error.at, JsonAt::Cell { form: found, .. } if found == form),
                "{json}"
            );
        }
    }
}

#[test]
fn bytes_that_are_not_json_are_not_json_rather_than_not_object_when_they_do_not_start_with_an_object()
 {
    let deep = "[".repeat(200);
    let cases: [(&[u8], usize); 4] = [
        (b"\"\xff\"", 2),
        (b"1e400", 5),
        (b"\"\\ud800\"", 8),
        (deep.as_bytes(), 128),
    ];
    for (bytes, column) in cases {
        let error = read_bytes(bytes, 0).unwrap_err();
        assert_eq!(error.reason, RowsJsonReason::NotJson(column), "{bytes:?}");
    }
}
