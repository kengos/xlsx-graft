//! The sheet ops of a session end to end through the public functions: the
//! workbook a created or opened workbook becomes, the `sheets` of the result,
//! and each way an op is refused, with its place in the op.

use crate::support::{FIXTURES, played, zip_entry};
use crate::{Input, Policy, prepare, verify_bytes};
use serde_json::{Value, json};

const CREATE: &str = r#"{"op":"create"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;
const ADD_A: &str = r#"{"op":"addSheet","name":"A"}"#;
const ADD_B: &str = r#"{"op":"addSheet","name":"B"}"#;

fn run(lines: &[&str], input: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), input)
}

/// The names of the `sheets` of a result that is `ok`.
fn sheets(lines: &[&str], input: Option<&[u8]>) -> Vec<String> {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], true, "{report}");
    assert!(bytes.is_some());
    report["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|sheet| sheet["name"].as_str().unwrap().to_owned())
        .collect()
}

/// What the first diagnostic says: code, reason, op, line, pointer, hint and
/// `max` (each `null` when it is not there).
fn found(lines: &[&str], input: Option<&[u8]>) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    assert_eq!(report["counts"]["error"], 1, "{report}");
    assert_eq!(report["sheets"], json!([]), "{report}");
    let first = &report["diagnostics"][0];
    json!([
        first["code"],
        first["args"]["reason"],
        first["args"]["op"],
        first["location"]["line"],
        first["location"]["pointer"],
        first["args"]["hint"],
        first["args"]["max"],
    ])
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).unwrap()
}

#[test]
fn a_created_workbook_needs_a_sheet_before_it_is_saved() {
    assert_eq!(
        found(&[CREATE, SAVE], None),
        json!([
            "op_invalid",
            "no_sheet_added",
            "save",
            2,
            null,
            "addSheet",
            null
        ])
    );
    let rename = r#"{"op":"renameSheet","sheet":"Sheet1","name":"X"}"#;
    assert_eq!(
        found(&[CREATE, rename, ADD_A, SAVE], None),
        json!([
            "op_invalid",
            "no_sheet_added",
            "renameSheet",
            2,
            "/op",
            "addSheet",
            null
        ])
    );
}

#[test]
fn the_first_sheet_of_a_created_workbook_replaces_the_built_in_one() {
    assert_eq!(sheets(&[CREATE, ADD_A, ADD_B, SAVE], None), ["A", "B"]);
    for name in ["Sheet1", "sheet1"] {
        let add = json!({"op": "addSheet", "name": name}).to_string();
        let (report, bytes) = run(&[CREATE, &add, SAVE], None);
        let entry =
            json!({"name": name, "added": true, "firstRow": null, "lastRow": null, "rowsOp": null});
        assert_eq!(report["sheets"], json!([entry]), "{report}");
        let workbook = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
        assert_eq!(workbook.matches("<sheet ").count(), 1, "{workbook}");
        assert!(!workbook.contains("Sheet2"), "{workbook}");
    }
}

#[test]
fn a_sheet_is_added_at_a_position_counted_from_1() {
    let first = r#"{"op":"addSheet","name":"First","position":1}"#;
    let middle = r#"{"op":"addSheet","name":"Middle","position":2}"#;
    assert_eq!(
        sheets(&[CREATE, ADD_A, first, ADD_B, middle, SAVE], None),
        ["First", "Middle", "A", "B"]
    );
    let at_start = r#"{"op":"addSheet","name":"Only","position":1}"#;
    assert_eq!(sheets(&[CREATE, at_start, SAVE], None), ["Only"]);
}

#[test]
fn a_hidden_sheet_counts_in_the_positions_of_move_sheet_and_add_sheet() {
    let add_c = r#"{"op":"addSheet","name":"C"}"#;
    let hide_b = r#"{"op":"setSheetState","sheet":"B","state":"hidden"}"#;
    let move_c = r#"{"op":"moveSheet","sheet":"C","position":2}"#;
    let (report, bytes) = run(&[CREATE, ADD_A, ADD_B, add_c, hide_b, move_c, SAVE], None);
    let names: Vec<&str> = report["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|sheet| sheet["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["A", "C", "B"]);
    let workbook = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
    assert!(workbook.contains(r#"state="hidden""#), "{workbook}");
    let add_d = r#"{"op":"addSheet","name":"D","position":5}"#;
    let expected = json!([
        "op_refused",
        "position_out_of_range",
        "addSheet",
        7,
        "/position",
        "",
        4
    ]);
    let lines = [CREATE, ADD_A, ADD_B, add_c, hide_b, move_c, add_d, SAVE];
    assert_eq!(found(&lines, None), expected);
}

#[test]
fn a_position_that_is_not_one_of_the_sheets_is_refused_with_the_largest_position_as_max() {
    let add = |position: u64| format!(r#"{{"op":"addSheet","name":"C","position":{position}}}"#);
    let mv = |position: u64| format!(r#"{{"op":"moveSheet","sheet":"A","position":{position}}}"#);
    let cases = [
        (add(0), "position_from_one", "addSheet", Value::Null),
        (add(4), "position_out_of_range", "addSheet", json!(3)),
        (mv(0), "position_from_one", "moveSheet", Value::Null),
        (mv(3), "position_out_of_range", "moveSheet", json!(2)),
    ];
    for (op, reason, name, max) in cases {
        let expected = json!(["op_refused", reason, name, 4, "/position", "", max]);
        assert_eq!(found(&[CREATE, ADD_A, ADD_B, &op, SAVE], None), expected);
    }
    for position in [0, 2] {
        let first = format!(r#"{{"op":"addSheet","name":"C","position":{position}}}"#);
        let (reason, max) = if position == 0 {
            ("position_from_one", Value::Null)
        } else {
            ("position_out_of_range", json!(1))
        };
        let expected = json!(["op_refused", reason, "addSheet", 2, "/position", "", max]);
        assert_eq!(found(&[CREATE, &first, SAVE], None), expected);
    }
}

#[test]
fn a_sheet_name_that_is_not_valid_or_is_taken_is_refused() {
    let add = |name: &str| json!({"op": "addSheet", "name": name}).to_string();
    let rename = |name: &str| json!({"op": "renameSheet", "sheet": "A", "name": name}).to_string();
    let invalid = |op: &str, hint: &str| {
        json!([
            "op_refused",
            "sheet_name_invalid",
            op,
            4,
            "/name",
            hint,
            null
        ])
    };
    assert_eq!(
        found(&[CREATE, ADD_A, ADD_B, &add(""), SAVE], None),
        invalid("addSheet", "empty")
    );
    assert_eq!(
        found(&[CREATE, ADD_A, ADD_B, &rename("a/b"), SAVE], None),
        invalid("renameSheet", "character")
    );
    assert_eq!(
        found(&[CREATE, &add("a/b"), SAVE], None),
        json!([
            "op_refused",
            "sheet_name_invalid",
            "addSheet",
            2,
            "/name",
            "character",
            null
        ])
    );
    assert_eq!(
        found(&[CREATE, ADD_A, &add("a"), SAVE], None),
        json!([
            "op_refused",
            "sheet_name_taken",
            "addSheet",
            3,
            "/name",
            "A",
            null
        ])
    );
}

#[test]
fn the_sheets_are_renamed_moved_deleted_hidden_and_activated() {
    let ops = [
        CREATE,
        ADD_A,
        ADD_B,
        r#"{"op":"addSheet","name":"C"}"#,
        r#"{"op":"renameSheet","sheet":"a","name":"Renamed"}"#,
        r#"{"op":"moveSheet","sheet":"C","position":1}"#,
        r#"{"op":"setSheetState","sheet":"B","state":"hidden"}"#,
        r#"{"op":"activateSheet","sheet":"Renamed"}"#,
        r#"{"op":"addSheet","name":"D"}"#,
        r#"{"op":"deleteSheet","sheet":"D"}"#,
        SAVE,
    ];
    let (report, bytes) = run(&ops, None);
    assert_eq!(
        report["sheets"],
        json!([
            {"name": "C", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
            {"name": "Renamed", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
            {"name": "B", "added": true, "firstRow": null, "lastRow": null, "rowsOp": null},
        ]),
        "{report}"
    );
    let workbook = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
    assert!(workbook.contains(r#"state="hidden""#), "{workbook}");
    assert!(workbook.contains(r#"activeTab="1""#), "{workbook}");
}

#[test]
fn a_sheet_that_cannot_be_deleted_hidden_or_activated_is_refused() {
    let state = r#"{"op":"setSheetState","sheet":"B","state":"hidden"}"#;
    let cases = [
        (
            vec![ADD_A, r#"{"op":"deleteSheet","sheet":"A"}"#],
            json!([
                "op_refused",
                "last_sheet",
                "deleteSheet",
                3,
                "/sheet",
                "",
                null
            ]),
        ),
        (
            vec![ADD_A, ADD_B, state, r#"{"op":"deleteSheet","sheet":"A"}"#],
            json!([
                "op_refused",
                "last_visible_sheet",
                "deleteSheet",
                5,
                "/sheet",
                "",
                null
            ]),
        ),
        (
            vec![
                ADD_A,
                ADD_B,
                state,
                r#"{"op":"setSheetState","sheet":"A","state":"veryHidden"}"#,
            ],
            json!([
                "op_refused",
                "last_visible_sheet",
                "setSheetState",
                5,
                "/state",
                "",
                null
            ]),
        ),
        (
            vec![ADD_A, ADD_B, state, r#"{"op":"activateSheet","sheet":"B"}"#],
            json!([
                "op_refused",
                "sheet_hidden",
                "activateSheet",
                5,
                "/sheet",
                "",
                null
            ]),
        ),
        (
            vec![ADD_A, r#"{"op":"deleteSheet","sheet":"Z"}"#],
            json!([
                "op_refused",
                "sheet_missing",
                "deleteSheet",
                3,
                "/sheet",
                "",
                null
            ]),
        ),
    ];
    for (ops, expected) in cases {
        let mut lines = vec![CREATE];
        lines.extend(ops);
        lines.push(SAVE);
        assert_eq!(found(&lines, None), expected);
    }
}

#[test]
fn a_state_the_op_does_not_take_is_unknown_value_with_the_spelling_when_there_is_one() {
    let state = |state: &str| format!(r#"{{"op":"setSheetState","sheet":"A","state":"{state}"}}"#);
    assert_eq!(
        found(&[CREATE, ADD_A, &state("very_hidden"), SAVE], None),
        json!([
            "op_invalid",
            "unknown_value",
            "setSheetState",
            3,
            "/state",
            "veryHidden",
            null
        ])
    );
    assert_eq!(
        found(&[CREATE, ADD_A, &state("gone"), SAVE], None),
        json!([
            "op_invalid",
            "unknown_value",
            "setSheetState",
            3,
            "/state",
            "",
            null
        ])
    );
}

#[test]
fn defined_names_are_set_and_removed_and_a_wrong_one_is_refused() {
    let set = r#"{"op":"setDefinedName","name":"Total","formula":"A!$A$1"}"#;
    let local = r#"{"op":"setDefinedName","name":"Local","formula":"A!$B$2","scope":"A"}"#;
    let remove = r#"{"op":"removeDefinedName","name":"Local","scope":"A"}"#;
    let (report, bytes) = run(&[CREATE, ADD_A, set, local, SAVE], None);
    assert_eq!(report["ok"], true, "{report}");
    let workbook = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
    assert!(
        workbook.contains("Total") && workbook.contains("Local"),
        "{workbook}"
    );
    let (_, bytes) = run(&[CREATE, ADD_A, set, local, remove, SAVE], None);
    let workbook = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
    assert!(
        workbook.contains("Total") && !workbook.contains("Local"),
        "{workbook}"
    );
    let refused = |op: &str, reason: &str, pointer: &str, hint: &str| {
        let line = 3;
        let name = op.split('"').nth(3).unwrap();
        json!(["op_refused", reason, name, line, pointer, hint, null])
    };
    let cases = [
        (
            r#"{"op":"setDefinedName","name":"A1","formula":"A!$A$1"}"#,
            refused(
                r#"{"op":"setDefinedName"}"#,
                "defined_name_invalid",
                "/name",
                "reference",
            ),
        ),
        (
            r#"{"op":"setDefinedName","name":"X","formula":"A!$A$1","scope":"Z"}"#,
            refused(r#"{"op":"setDefinedName"}"#, "sheet_missing", "/scope", ""),
        ),
        (
            r#"{"op":"setDefinedName","name":"X","formula":"Z!$A$1"}"#,
            refused(
                r#"{"op":"setDefinedName"}"#,
                "formula_sheet_missing",
                "/formula",
                "Z",
            ),
        ),
        (
            r#"{"op":"removeDefinedName","name":"Nope"}"#,
            refused(
                r#"{"op":"removeDefinedName"}"#,
                "defined_name_missing",
                "/name",
                "",
            ),
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(found(&[CREATE, ADD_A, op, SAVE], None), expected);
    }
}

#[test]
fn a_formula_of_a_defined_name_that_starts_with_an_equals_sign_or_has_no_text_is_refused() {
    let cases = [
        ("=A!$A$1", "formula_leading_equals"),
        (" \t=A!$A$1", "formula_leading_equals"),
        ("=", "formula_leading_equals"),
        // The `=` is found before a string that is not closed and a sheet the
        // workbook does not have.
        ("=\"a", "formula_leading_equals"),
        ("=No!A1", "formula_leading_equals"),
        ("", "formula_malformed"),
        (" \t\n", "formula_malformed"),
        ("\u{3000}", "formula_malformed"),
    ];
    for (formula, reason) in cases {
        let op = json!({"op": "setDefinedName", "name": "X", "formula": formula}).to_string();
        assert_eq!(
            found(&[CREATE, ADD_A, &op, SAVE], None),
            json!([
                "op_refused",
                reason,
                "setDefinedName",
                3,
                "/formula",
                "",
                null
            ]),
            "{formula:?}"
        );
    }
}

#[test]
fn the_workbook_a_session_makes_verifies_and_is_the_same_bytes_each_time() {
    let ops = [
        CREATE,
        ADD_A,
        ADD_B,
        r#"{"op":"setDefinedName","name":"N","formula":"B!$A$1"}"#,
        SAVE,
    ];
    let (_, first) = run(&ops, None);
    let (_, second) = run(&ops, None);
    let bytes = first.unwrap();
    assert_eq!(Some(&bytes), second.as_ref());
    let prepared = prepare(&Policy::default(), Input::Absent);
    let report = verify_bytes(&bytes, &prepared);
    assert_eq!(report.counts.error, 0, "{report:?}");
}

#[test]
fn an_opened_workbook_lists_its_sheets_and_takes_the_sheet_ops() {
    let input = fixture("table.xlsx");
    let untouched = sheets(&[OPEN, SAVE], Some(&input));
    assert!(!untouched.is_empty());
    let add = r#"{"op":"addSheet","name":"Added","position":1}"#;
    let edited = sheets(&[OPEN, add, SAVE], Some(&input));
    let mut expected = vec![String::from("Added")];
    expected.extend(untouched);
    assert_eq!(edited, expected);
}

#[test]
fn an_opened_workbook_whose_workbook_part_cannot_be_read_saves_with_no_sheets() {
    let input = crate::support::package(&[
        ("_rels/.rels", &crate::support::main_rels()),
        ("xl/workbook.xml", "<workbook"),
    ]);
    let (report, bytes) = run(&[OPEN, SAVE], Some(&input));
    assert_eq!(report["sheets"], json!([]), "{report}");
    assert_eq!(report["diagnostics"], json!([]), "{report}");
    assert_eq!(report["ok"], true, "{report}");
    assert!(bytes.is_some());
    let (report, bytes) = run(&[OPEN, ADD_A, SAVE], Some(&input));
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    assert_eq!(report["sheets"], json!([]));
    assert_eq!(
        report["diagnostics"][0]["code"], "xml_malformed",
        "{report}"
    );
}
