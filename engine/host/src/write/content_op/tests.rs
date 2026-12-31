//! The content ops read from their JSON: what each takes and each fault, with
//! its place in the op.

use super::{Content, ContentFault, ContentOp, read};
use crate::write::fields::OpFault;
use crate::write::op::{self, Raw};
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;

/// What reading the op `text` gives, with `salt` as the salt the engine asks
/// for when the op gives none.
fn parse(text: &str, salt: u8) -> Result<Option<Content>, OpFault> {
    let mut raw: Raw = op::read(1, text.as_bytes().to_vec()).unwrap();
    match read(&mut raw, &mut || Ok([salt; 16])) {
        Ok(content) => Ok(content),
        Err(ContentFault::Op(fault)) => Err(fault),
        Err(ContentFault::Salt(error)) => panic!("the salt source failed: {error}"),
    }
}

fn content(text: &str) -> Content {
    parse(text, 0).unwrap().unwrap()
}

/// The reason, the place and the hint of the fault of the op `text`.
fn fault(text: &str) -> (OpReason, String, String) {
    let Err(fault) = parse(text, 0) else {
        panic!("no fault: {text}");
    };
    (fault.reason, fault.pointer.unwrap_or_default(), fault.hint)
}

fn is(reason: OpReason, pointer: &str, hint: &str) -> (OpReason, String, String) {
    (reason, pointer.to_owned(), hint.to_owned())
}

#[test]
fn an_op_that_is_not_a_content_op_is_none() {
    assert!(
        parse(r#"{"op":"addSheet","name":"A"}"#, 0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn rows_is_the_line_and_the_sheet_it_names() {
    let line = r#"{"op":"rows","sheet":"S","columns":[{}],"rows":[]}"#;
    let read = content(line);
    assert_eq!(read.sheet, "S");
    let ContentOp::Rows(bytes) = read.op else {
        panic!("not rows");
    };
    assert_eq!(bytes, line.as_bytes());
    assert_eq!(
        fault(r#"{"op":"rows","rows":[]}"#),
        is(OpReason::Required, "", "sheet")
    );
    assert_eq!(
        fault(r#"{"op":"rows","sheet":1}"#),
        is(OpReason::WrongType, "/sheet", "a string")
    );
}

#[test]
fn appendrows_and_replacerows_are_read_as_their_line_and_the_sheet_they_name_as_rows_is_read() {
    let append = r#"{"op":"appendRows","sheet":"S","columns":[{}],"rows":[]}"#;
    let read = content(append);
    assert_eq!(read.sheet, "S");
    assert!(matches!(read.op, ContentOp::AppendRows(bytes) if bytes == append.as_bytes()));
    let replace = r#"{"op":"replaceRows","sheet":"T","rows":[{"cells":[1]}]}"#;
    let read = content(replace);
    assert_eq!(read.sheet, "T");
    assert!(matches!(read.op, ContentOp::ReplaceRows(bytes) if bytes == replace.as_bytes()));
    for name in ["appendRows", "replaceRows"] {
        assert_eq!(
            fault(&format!(r#"{{"op":"{name}","rows":[]}}"#)),
            is(OpReason::Required, "", "sheet")
        );
        assert_eq!(
            fault(&format!(r#"{{"op":"{name}","sheet":1}}"#)),
            is(OpReason::WrongType, "/sheet", "a string")
        );
    }
}

#[test]
fn a_cell_is_its_place_its_replace_format_and_its_json_without_them() {
    let read = content(r#"{"op":"cell","sheet":"S","at":"b3","number":5,"style":"Head"}"#);
    let ContentOp::Cell(cell) = read.op else {
        panic!("not a cell");
    };
    assert_eq!((cell.at.column(), cell.at.row()), (2, 3));
    assert!(!cell.replace_format);
    assert_eq!(cell.tagged, json!({"number": 5, "style": "Head"}));
    let read = content(r#"{"op":"cell","sheet":"S","at":"A1","replaceFormat":true,"value":1}"#);
    let ContentOp::Cell(cell) = read.op else {
        panic!("not a cell");
    };
    assert!(cell.replace_format);
    assert_eq!(cell.tagged, json!({"value": 1}));
}

#[test]
fn each_fault_of_a_cell_is_at_its_key() {
    let cases = [
        (
            r#"{"op":"cell","sheet":"S","value":1}"#,
            is(OpReason::Required, "", "at"),
        ),
        (
            r#"{"op":"cell","sheet":"S","at":"A0","value":1}"#,
            is(OpReason::NotCellReference, "/at", ""),
        ),
        (
            r#"{"op":"cell","sheet":"S","at":"A1","value":1,"replaceFormat":"yes"}"#,
            is(OpReason::WrongType, "/replaceFormat", "a boolean"),
        ),
        (
            r#"{"op":"cell","sheet":"S","at":"A1"}"#,
            is(OpReason::Required, "", "value"),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(op), expected, "{op}");
    }
}

#[test]
fn merge_takes_a_range_of_more_than_one_cell_and_clear_values() {
    let read = content(r#"{"op":"merge","sheet":"S","range":"B2:A1","clearValues":true}"#);
    let ContentOp::Merge {
        range,
        clear_values,
    } = read.op
    else {
        panic!("not merge");
    };
    assert_eq!(range.to_string(), "A1:B2");
    assert!(clear_values);
    let ContentOp::Merge { clear_values, .. } =
        content(r#"{"op":"merge","sheet":"S","range":"A1:A2"}"#).op
    else {
        panic!("not merge");
    };
    assert!(!clear_values);
    let cases = [
        (
            r#"{"op":"merge","sheet":"S","range":"A1:B2","what":1}"#,
            is(OpReason::UnknownKey, "/what", ""),
        ),
        (
            r#"{"op":"merge","sheet":"S","range":"A1:B2","clear_values":true}"#,
            is(OpReason::UnknownKey, "/clear_values", "clearValues"),
        ),
        (
            r#"{"op":"merge","sheet":"S"}"#,
            is(OpReason::Required, "", "range"),
        ),
        (
            r#"{"op":"merge","sheet":"S","range":"A1:"}"#,
            is(OpReason::NotRange, "/range", ""),
        ),
        (
            r#"{"op":"merge","sheet":"S","range":"C3"}"#,
            is(OpReason::SingleCellRange, "/range", ""),
        ),
        (
            r#"{"op":"merge","sheet":"S","range":"A1:B2","clearValues":0}"#,
            is(OpReason::WrongType, "/clearValues", "a boolean"),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(op), expected, "{op}");
    }
}

#[test]
fn column_width_takes_columns_in_either_order_and_a_width_or_null() {
    let width = |text: &str| {
        let ContentOp::ColumnWidth { first, last, width } = content(text).op else {
            panic!("not columnWidth");
        };
        (first, last, width)
    };
    let op = |columns: &str, width: &str| {
        format!(r#"{{"op":"columnWidth","sheet":"S","columns":"{columns}","width":{width}}}"#)
    };
    assert_eq!(width(&op("B", "3")), (2, 2, Some(3.0)));
    assert_eq!(width(&op("D:b", "255")), (2, 4, Some(255.0)));
    assert_eq!(width(&op("a:C", "0")), (1, 3, Some(0.0)));
    assert_eq!(width(&op("XFD", "null")), (16_384, 16_384, None));
}

#[test]
fn each_fault_of_a_column_width_is_at_its_key() {
    let op = |columns: &str, width: &str| {
        format!(r#"{{"op":"columnWidth","sheet":"S","columns":"{columns}","width":{width}}}"#)
    };
    let cases = [
        (op("", "1"), is(OpReason::NotColumns, "/columns", "")),
        (op("1", "1"), is(OpReason::NotColumns, "/columns", "")),
        (op("B1", "1"), is(OpReason::NotColumns, "/columns", "")),
        (op("A:", "1"), is(OpReason::NotColumns, "/columns", "")),
        (op("A:1", "1"), is(OpReason::NotColumns, "/columns", "")),
        (op("XFE", "1"), is(OpReason::NotColumns, "/columns", "")),
        (
            op("A", "\"wide\""),
            is(OpReason::WrongType, "/width", "a number or null"),
        ),
        (
            op("A", "256"),
            is(OpReason::OutOfRange, "/width", "0 to 255"),
        ),
        (
            op("A", "-1"),
            is(OpReason::OutOfRange, "/width", "0 to 255"),
        ),
        (
            r#"{"op":"columnWidth","sheet":"S","columns":"A"}"#.to_owned(),
            is(OpReason::Required, "", "width"),
        ),
        (
            r#"{"op":"columnWidth","sheet":"S","width":1}"#.to_owned(),
            is(OpReason::Required, "", "columns"),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(&op), expected, "{op}");
    }
}

#[test]
fn freeze_panes_takes_rows_and_columns_that_are_left_out_as_0() {
    let panes = |text: &str| {
        let ContentOp::Freeze(panes) = content(text).op else {
            panic!("not freezePanes");
        };
        (panes.rows(), panes.columns())
    };
    assert_eq!(panes(r#"{"op":"freezePanes","sheet":"S"}"#), (0, 0));
    assert_eq!(
        panes(r#"{"op":"freezePanes","sheet":"S","rows":2}"#),
        (2, 0)
    );
    let both = r#"{"op":"freezePanes","sheet":"S","rows":1048575,"columns":16383}"#;
    assert_eq!(panes(both), (1_048_575, 16_383));
}

#[test]
fn each_fault_of_freeze_panes_is_at_its_key() {
    let op = |rows: &str, columns: &str| {
        format!(r#"{{"op":"freezePanes","sheet":"S","rows":{rows},"columns":{columns}}}"#)
    };
    let rows = is(OpReason::OutOfRange, "/rows", "0 to 1048575");
    let columns = is(OpReason::OutOfRange, "/columns", "0 to 16383");
    let cases = [
        (op("1048576", "0"), rows.clone()),
        (op("4294967296", "0"), rows),
        (op("0", "16384"), columns.clone()),
        (op("1048575", "16384"), columns.clone()),
        (op("0", "70000"), columns),
        (
            op("1.5", "0"),
            is(OpReason::WrongType, "/rows", "an integer"),
        ),
        (
            op("0", "-1"),
            is(OpReason::WrongType, "/columns", "an integer"),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(&op), expected, "{op}");
    }
}

fn protection(text: &str, salt: u8) -> xlsx_graft_write::sheet::SheetProtection {
    let Some(Content {
        op: ContentOp::Protect(protection),
        ..
    }) = parse(text, salt).unwrap()
    else {
        panic!("not protectSheet");
    };
    protection
}

#[test]
fn protect_sheet_without_a_password_has_the_dialogs_defaults_and_the_keys_of_allow() {
    let plain = protection(r#"{"op":"protectSheet","sheet":"S"}"#, 0);
    assert_eq!(plain, xlsx_graft_write::sheet::SheetProtection::default());
    let keys = [
        "selectLockedCells",
        "selectUnlockedCells",
        "formatCells",
        "formatColumns",
        "formatRows",
        "insertColumns",
        "insertRows",
        "insertHyperlinks",
        "deleteColumns",
        "deleteRows",
        "sort",
        "autoFilter",
        "pivotTables",
        "editObjects",
        "editScenarios",
    ];
    let denied: serde_json::Map<String, Value> = keys
        .iter()
        .map(|key| ((*key).to_owned(), json!(false)))
        .collect();
    let none = protection(
        &json!({"op": "protectSheet", "sheet": "S", "allow": denied}).to_string(),
        0,
    );
    let allowed: serde_json::Map<String, Value> = keys
        .iter()
        .map(|key| ((*key).to_owned(), json!(true)))
        .collect();
    let all = protection(
        &json!({"op": "protectSheet", "sheet": "S", "allow": allowed}).to_string(),
        0,
    );
    let mut written = Vec::new();
    none.write(&mut written, "").unwrap();
    let none = String::from_utf8(written).unwrap();
    assert!(none.contains(r#"selectLockedCells="1""#), "{none}");
    assert!(!none.contains("formatCells"), "{none}");
    let mut written = Vec::new();
    all.write(&mut written, "").unwrap();
    let all = String::from_utf8(written).unwrap();
    assert!(all.contains(r#"formatCells="0""#), "{all}");
    assert!(!all.contains("selectLockedCells"), "{all}");
}

#[test]
fn a_password_is_hashed_with_the_salt_given_or_the_one_asked_for_and_the_spin_count() {
    let given = protection(
        r#"{"op":"protectSheet","sheet":"S","password":"pw","salt":"AAECAwQFBgcICQoLDA0ODw==","spinCount":7}"#,
        9,
    );
    let hash = given.password.unwrap();
    assert_eq!(
        hash.salt(),
        core::array::from_fn(|i| u8::try_from(i).unwrap())
    );
    assert_eq!(hash.spin_count(), 7);
    let asked = protection(r#"{"op":"protectSheet","sheet":"S","password":"pw"}"#, 9);
    let hash = asked.password.unwrap();
    assert_eq!(hash.salt(), [9; 16]);
    assert_eq!(hash.spin_count(), 100_000);
}

#[test]
fn a_salt_is_the_base64_of_16_bytes_with_the_padding_and_no_other_bits() {
    let op = |salt: &str| {
        format!(
            r#"{{"op":"protectSheet","sheet":"S","password":"p","salt":"{salt}","spinCount":1}}"#
        )
    };
    // 16 bytes of 0xFB and 0xFF use the characters `+` and `/`.
    let salted = protection(&op("+//7//v/+//7//v/+//7/w=="), 0);
    assert_eq!(salted.password.unwrap().salt()[0], 0xFB);
    let bad = is(OpReason::NotSalt, "/salt", "16 bytes in base64");
    for salt in [
        "AAAAAAAAAAAAAAAAAAAAAA",
        "AAAAAAAAAAAAAAAAAAAAAA=",
        "AAAAAAAAAAAAAAAAAAAAA===",
        "AAAAAAAAAAAAAAAAAAAAAB==",
        "AAAAAAAAAAAAAAAAAAAA-A==",
        "AAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        assert_eq!(fault(&op(salt)), bad, "{salt}");
    }
}

#[test]
fn each_fault_of_protect_sheet_is_at_its_key() {
    let cases = [
        (
            r#"{"op":"protectSheet","sheet":"S","salt":"AAAAAAAAAAAAAAAAAAAAAA=="}"#,
            is(OpReason::Required, "", "password"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","spinCount":5}"#,
            is(OpReason::Required, "", "password"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","password":""}"#,
            is(
                OpReason::OutOfRange,
                "/password",
                "1 to 255 UTF-16 code units",
            ),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","password":"p","spinCount":0}"#,
            is(OpReason::OutOfRange, "/spinCount", "1 to 10000000"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","password":"p","spinCount":4294967296}"#,
            is(OpReason::OutOfRange, "/spinCount", "1 to 10000000"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","allow":{"format_cells":true}}"#,
            is(OpReason::UnknownKey, "/allow/format_cells", "formatCells"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","allow":{"sort":1}}"#,
            is(OpReason::WrongType, "/allow/sort", "a boolean"),
        ),
        (
            r#"{"op":"protectSheet","sheet":"S","allow":[]}"#,
            is(OpReason::WrongType, "/allow", "an object"),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(op), expected, "{op}");
    }
    let long = "x".repeat(256);
    let op = json!({"op": "protectSheet", "sheet": "S", "password": long}).to_string();
    assert_eq!(
        fault(&op),
        is(
            OpReason::OutOfRange,
            "/password",
            "1 to 255 UTF-16 code units"
        )
    );
}

#[test]
fn unmerge_takes_a_range_of_more_than_one_cell() {
    let ContentOp::Unmerge(range) = content(r#"{"op":"unmerge","sheet":"S","range":"B2:A1"}"#).op
    else {
        panic!("not unmerge");
    };
    assert_eq!(range.to_string(), "A1:B2");
    let cases = [
        (
            r#"{"op":"unmerge","sheet":"S","range":"A1:B2","clearValues":true}"#,
            is(OpReason::UnknownKey, "/clearValues", ""),
        ),
        (
            r#"{"op":"unmerge","sheet":"S"}"#,
            is(OpReason::Required, "", "range"),
        ),
        (
            r#"{"op":"unmerge","sheet":"S","range":"A1:"}"#,
            is(OpReason::NotRange, "/range", ""),
        ),
        (
            r#"{"op":"unmerge","sheet":"S","range":"C3"}"#,
            is(OpReason::SingleCellRange, "/range", ""),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(fault(op), expected, "{op}");
    }
}

#[test]
fn row_height_takes_a_row_and_a_height_or_null() {
    let height = |text: &str| {
        let ContentOp::RowHeight { row, height } = content(text).op else {
            panic!("not rowHeight");
        };
        (row, height)
    };
    let op = |row: &str, height: &str| {
        format!(r#"{{"op":"rowHeight","sheet":"S","row":{row},"height":{height}}}"#)
    };
    assert_eq!(height(&op("1", "0")), (1, Some(0.0)));
    assert_eq!(height(&op("1048576", "409")), (1_048_576, Some(409.0)));
    assert_eq!(height(&op("7", "15.5")), (7, Some(15.5)));
    assert_eq!(height(&op("7", "null")), (7, None));
    let cases = [
        (
            op("0", "1"),
            is(OpReason::OutOfRange, "/row", "1 to 1048576"),
        ),
        (
            op("1048577", "1"),
            is(OpReason::OutOfRange, "/row", "1 to 1048576"),
        ),
        (
            op("4294967297", "1"),
            is(OpReason::OutOfRange, "/row", "1 to 1048576"),
        ),
        (op("-1", "1"), is(OpReason::WrongType, "/row", "an integer")),
        (
            op("1.5", "1"),
            is(OpReason::WrongType, "/row", "an integer"),
        ),
        (
            op("\"1\"", "1"),
            is(OpReason::WrongType, "/row", "an integer"),
        ),
        (
            op("1", "\"tall\""),
            is(OpReason::WrongType, "/height", "a number or null"),
        ),
        (
            op("1", "410"),
            is(OpReason::OutOfRange, "/height", "0 to 409"),
        ),
        (
            op("1", "-0.5"),
            is(OpReason::OutOfRange, "/height", "0 to 409"),
        ),
        (
            r#"{"op":"rowHeight","sheet":"S","height":1}"#.to_owned(),
            is(OpReason::Required, "", "row"),
        ),
        (
            r#"{"op":"rowHeight","sheet":"S","row":1}"#.to_owned(),
            is(OpReason::Required, "", "height"),
        ),
        (
            r#"{"op":"rowHeight","sheet":"S","row":1,"height":1,"width":1}"#.to_owned(),
            is(OpReason::UnknownKey, "/width", ""),
        ),
    ];
    for (op, expected) in &cases {
        assert_eq!(fault(op), *expected, "{op}");
    }
}

#[test]
fn unprotect_sheet_takes_only_its_sheet() {
    let read = content(r#"{"op":"unprotectSheet","sheet":"S"}"#);
    assert_eq!(read.sheet, "S");
    assert!(matches!(read.op, ContentOp::Unprotect));
    assert_eq!(
        fault(r#"{"op":"unprotectSheet","sheet":"S","password":"x"}"#),
        is(OpReason::UnknownKey, "/password", "")
    );
    assert_eq!(
        fault(r#"{"op":"unprotectSheet"}"#),
        is(OpReason::Required, "", "sheet")
    );
}

#[test]
fn auto_filter_takes_a_range_in_either_order_or_null() {
    let range = |text: &str| {
        let ContentOp::AutoFilter(range) = content(text).op else {
            panic!("not autoFilter");
        };
        range.map(|range| range.to_string())
    };
    let op = |range: &str| format!(r#"{{"op":"autoFilter","sheet":"S","range":{range}}}"#);
    assert_eq!(range(&op("null")), None);
    assert_eq!(range(&op(r#""d10:A1""#)), Some("A1:D10".to_owned()));
    assert_eq!(
        fault(r#"{"op":"autoFilter","sheet":"S"}"#),
        is(OpReason::Required, "", "range")
    );
    assert_eq!(
        fault(&op("false")),
        is(OpReason::WrongType, "/range", "a string or null")
    );
    assert_eq!(
        fault(&op(r#""A1:B0""#)),
        is(OpReason::NotRange, "/range", "")
    );
    assert_eq!(
        fault(&op(r#""A1""#)),
        is(OpReason::SingleCellRange, "/range", "")
    );
}
