//! The `addTable` op read from its JSON: what it holds, each fault with its
//! place and hint, and which fault of several is reported.

use super::TableOp;
use crate::write::content_op::ContentOp;
use crate::write::content_op::tests::{content, fault, is};
use serde_json::{Value, json};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpReason::{
    ColumnNameTaken, NotCellReference, OutOfRange, Required, UnknownKey, UnknownValue, WrongType,
};

/// The JSON of a whole op, with the keys of `changes` in place of its own; a
/// key whose value is the string `-` is left out.
fn op(changes: &Value) -> String {
    let mut op = json!({
        "op": "addTable", "sheet": "S", "name": "Sales", "at": "B3", "columns": ["Item", "Amount"],
    });
    let keys = op.as_object_mut().unwrap();
    for (key, value) in changes.as_object().unwrap() {
        if value == "-" {
            keys.remove(key);
        } else {
            keys.insert(key.clone(), value.clone());
        }
    }
    op.to_string()
}

fn table(changes: &Value) -> TableOp {
    let ContentOp::AddTable(table) = content(&op(changes)).op else {
        panic!("not addTable");
    };
    table
}

#[test]
fn the_keys_left_out_have_their_defaults() {
    assert_eq!(content(&op(&json!({}))).sheet, "S");
    let expected = TableOp {
        name: "Sales".to_owned(),
        at: CellRef::parse("B3").unwrap(),
        columns: vec!["Item".to_owned(), "Amount".to_owned()],
        last_row: None,
        style: Some("TableStyleMedium2".to_owned()),
        filter_buttons: true,
    };
    assert_eq!(table(&json!({})), expected);
    let given = json!({"lastRow": 4, "tableStyle": null, "filterButtons": false});
    let expected = TableOp {
        last_row: Some(4),
        style: None,
        filter_buttons: false,
        ..expected
    };
    assert_eq!(table(&given), expected);
}

#[test]
fn the_values_at_the_limits_are_taken() {
    let last = table(&json!({"at": "XFD1048575", "columns": ["a"], "lastRow": 1_048_576}));
    assert_eq!(last.last_row, Some(1_048_576));
    // 255 UTF-16 code units, as 127 pairs and a letter; an accent does not
    // make two names one, and a space is a name.
    let long = format!("{}x", "😀".repeat(127));
    let names = json!(["e", "é", long, " ", "_x000a_"]);
    let read = table(&json!({"columns": names}));
    assert_eq!(json!(read.columns), names);
}

#[test]
fn a_table_style_is_one_of_the_sixty_built_into_excel() {
    for style in [
        "TableStyleLight1",
        "TableStyleLight21",
        "TableStyleMedium1",
        "TableStyleMedium28",
        "TableStyleDark1",
        "TableStyleDark11",
    ] {
        let read = table(&json!({"tableStyle": style}));
        assert_eq!(read.style.as_deref(), Some(style));
    }
    for style in [
        "",
        "TableStyle",
        "TableStyleLight",
        "TableStyleLight0",
        "TableStyleLight22",
        "TableStyleMedium29",
        "TableStyleMedium02",
        "TableStyleDark12",
        "tableStyleDark1",
        "TableStyleMedium2 ",
        "table_style_dark1",
    ] {
        assert_eq!(
            fault(&op(&json!({"tableStyle": style}))),
            is(UnknownValue, "/tableStyle", ""),
            "{style}"
        );
    }
}

#[test]
fn none_is_no_style_as_null_is() {
    let none = table(&json!({"tableStyle": "none"}));
    assert_eq!(none.style, None);
    assert_eq!(none, table(&json!({"tableStyle": null})));
    for style in ["None", "NONE", "none ", " none"] {
        assert_eq!(
            fault(&op(&json!({"tableStyle": style}))),
            is(UnknownValue, "/tableStyle", ""),
            "{style}"
        );
    }
}

#[test]
fn each_key_that_is_not_valid_is_a_fault_at_its_place() {
    let units = "1 to 255 UTF-16 code units";
    let control = "no control characters";
    let cases = [
        (json!({"sheet": "-"}), is(Required, "", "sheet")),
        (json!({"name": "-"}), is(Required, "", "name")),
        (json!({"at": "-"}), is(Required, "", "at")),
        (json!({"columns": "-"}), is(Required, "", "columns")),
        (json!({"sheet": 1}), is(WrongType, "/sheet", "a string")),
        (json!({"name": 1}), is(WrongType, "/name", "a string")),
        (json!({"at": 1}), is(WrongType, "/at", "a string")),
        (
            json!({"columns": "a"}),
            is(WrongType, "/columns", "an array"),
        ),
        (
            json!({"columns": null}),
            is(WrongType, "/columns", "an array"),
        ),
        (
            json!({"columns": ["a", 1]}),
            is(WrongType, "/columns/1", "a string"),
        ),
        (
            json!({"lastRow": "4"}),
            is(WrongType, "/lastRow", "an integer"),
        ),
        (
            json!({"lastRow": 4.5}),
            is(WrongType, "/lastRow", "an integer"),
        ),
        (
            json!({"lastRow": -4}),
            is(WrongType, "/lastRow", "an integer"),
        ),
        (
            json!({"lastRow": null}),
            is(WrongType, "/lastRow", "an integer"),
        ),
        (
            json!({"tableStyle": 2}),
            is(WrongType, "/tableStyle", "a string or null"),
        ),
        (
            json!({"filterButtons": "no"}),
            is(WrongType, "/filterButtons", "a boolean"),
        ),
        (json!({"range": "A1:B2"}), is(UnknownKey, "/range", "")),
        (
            json!({"last_row": 4}),
            is(UnknownKey, "/last_row", "lastRow"),
        ),
        (json!({"at": "B3:C4"}), is(NotCellReference, "/at", "")),
        (
            json!({"at": "B1048576"}),
            is(OutOfRange, "/at", "1 to 1048575"),
        ),
        (
            json!({"columns": []}),
            is(OutOfRange, "/columns", "1 to 16383"),
        ),
        (
            json!({"at": "XFC1", "columns": ["a", "b", "c"]}),
            is(OutOfRange, "/columns", "1 to 2"),
        ),
        (
            json!({"columns": ["a", ""]}),
            is(OutOfRange, "/columns/1", units),
        ),
        (
            json!({"columns": ["😀".repeat(128)]}),
            is(OutOfRange, "/columns/0", units),
        ),
        (
            json!({"columns": ["a\nb"]}),
            is(OutOfRange, "/columns/0", control),
        ),
        (
            json!({"columns": ["a", "\u{85}"]}),
            is(OutOfRange, "/columns/1", control),
        ),
        (
            json!({"columns": ["\u{fffe}"]}),
            is(OutOfRange, "/columns/0", control),
        ),
        (
            json!({"columns": ["Item", "b", "ITEM"]}),
            is(ColumnNameTaken, "/columns/2", "Item"),
        ),
        (
            json!({"lastRow": 3}),
            is(OutOfRange, "/lastRow", "4 to 1048576"),
        ),
        (
            json!({"lastRow": 1_048_577}),
            is(OutOfRange, "/lastRow", "4 to 1048576"),
        ),
        (
            json!({"lastRow": 4_294_967_300_u64}),
            is(OutOfRange, "/lastRow", "4 to 1048576"),
        ),
    ];
    for (changes, expected) in cases {
        assert_eq!(fault(&op(&changes)), expected, "{changes}");
    }
}

#[test]
fn the_keys_are_checked_in_the_order_of_the_page() {
    let mut wrong = json!({
        "name": 1, "at": "?", "columns": [], "lastRow": 0, "tableStyle": "x", "filterButtons": 1,
    });
    for (key, valid) in [
        ("name", json!("Sales")),
        ("at", json!("B3")),
        ("columns", json!(["a"])),
        ("lastRow", json!(4)),
        ("tableStyle", json!(null)),
    ] {
        assert_eq!(fault(&op(&wrong)).1, format!("/{key}"));
        wrong[key] = valid;
    }
    assert_eq!(fault(&op(&wrong)).1, "/filterButtons");
}
