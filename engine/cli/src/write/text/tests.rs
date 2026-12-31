//! Unit tests for the text form of a write session's result: each result is
//! made by a real session, and the whole text is compared.

use super::WriteText;
use std::io::Cursor;
use std::path::Path;
use xlsx_graft_host::{FailOn, Failure, Input, SheetEntry, WriteReport, WriteSetup, write_bytes};
use xlsx_graft_spool::MemorySpools;

const CREATE: &str = r#"{"op":"create"}"#;
const OPEN: &str = r#"{"op":"open"}"#;
const SAVE: &str = r#"{"op":"save"}"#;

/// The result of the session that runs `ops` (one op a line) under `policy`,
/// over the workbook `input` names in `fixtures/` (none: a created one).
fn session(ops: &[&str], policy: &[u8], input: Option<&str>) -> WriteReport {
    let bytes = input.map(|name| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        std::fs::read(dir.join(name)).unwrap()
    });
    let mut setup = WriteSetup::read(Input::Bytes(policy)).unwrap();
    let mut ops = Cursor::new(ops.join("\n").into_bytes());
    write_bytes(setup.request(&mut ops), bytes.as_deref(), &mut MemorySpools).0
}

/// The text of `report`, written to `out.xlsx`.
fn text(report: &WriteReport) -> String {
    WriteText {
        report,
        output: Path::new("out.xlsx"),
    }
    .to_string()
}

#[test]
fn a_sheet_added_with_rows_names_its_first_and_last_row() {
    let ops = [
        CREATE,
        r#"{"op":"addSheet","name":"Sheet1"}"#,
        r#"{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]},{"cells":["b",2]}]}"#,
        SAVE,
    ];
    assert_eq!(
        text(&session(&ops, b"{}", None)),
        concat!(
            "wrote out.xlsx\n",
            "  Sheet1 (added): rows 1 to 2\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn a_sheet_added_without_a_row_is_named_alone() {
    let ops = [CREATE, r#"{"op":"addSheet","name":"Empty"}"#, SAVE];
    assert_eq!(
        text(&session(&ops, b"{}", None)),
        concat!(
            "wrote out.xlsx\n",
            "  Empty (added)\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn an_op_that_is_not_valid_is_listed_with_its_line_and_no_path_is_written() {
    let ops = [CREATE, r#"{"op":"addSheet"}"#, SAVE];
    assert_eq!(
        text(&session(&ops, b"{}", None)),
        concat!(
            "error\n",
            "  op_invalid line 2 — the op has no `name`\n",
            "1 error, 0 warnings, 0 notices — not ok\n",
        )
    );
}

#[test]
fn a_fault_of_the_rules_is_listed_with_its_line_and_pointer() {
    let ops = [r#"{"op":"create","rules":{"failOn":"never"}}"#, SAVE];
    assert_eq!(
        text(&session(&ops, b"{}", None)),
        concat!(
            "error\n",
            "  rules_invalid line 1 at /rules — the rules `failOn` is not a value it takes; it takes error, warn\n",
            "1 error, 0 warnings, 0 notices — not ok\n",
        )
    );
}

#[test]
fn a_file_that_could_not_be_read_is_said_before_the_last_line() {
    let report = WriteReport::io_failure(
        Failure::io(String::from("in.xlsx could not be opened")),
        FailOn::Error,
    );
    assert_eq!(
        text(&report),
        "could not write: in.xlsx could not be opened\n0 errors, 0 warnings, 0 notices — not ok\n"
    );
}

#[test]
fn a_strict_fail_on_is_named_on_the_last_line() {
    let ops = [CREATE, r#"{"op":"addSheet","name":"Empty"}"#, SAVE];
    assert_eq!(
        text(&session(&ops, br#"{"failOn":"warn"}"#, None)),
        concat!(
            "wrote out.xlsx\n",
            "  Empty (added)\n",
            "0 errors, 0 warnings, 0 notices — ok (failOn: warn)\n",
        )
    );
}

#[test]
fn rows_appended_to_a_sheet_the_workbook_had_name_the_op_and_the_rows() {
    let ops = [
        OPEN,
        r#"{"op":"appendRows","sheet":"Sheet1","rows":[{"cells":["D",7]},{"cells":["E",8]}]}"#,
        SAVE,
    ];
    assert_eq!(
        text(&session(&ops, b"{}", Some("chart.xlsx"))),
        concat!(
            "wrote out.xlsx\n",
            "  Sheet1 (appendRows): rows 5 to 6\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn rows_replaced_in_a_sheet_the_workbook_had_name_the_op_with_or_without_rows() {
    let replace = |rows: &str| {
        let op = format!(r#"{{"op":"replaceRows","sheet":"Sheet1","rows":{rows}}}"#);
        text(&session(&[OPEN, &op, SAVE], b"{}", Some("chart.xlsx")))
    };
    assert_eq!(
        replace(r#"[{"cells":["x"]}]"#),
        concat!(
            "wrote out.xlsx\n",
            "  Sheet1 (replaceRows): rows 1 to 1\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
    assert_eq!(
        replace("[]"),
        concat!(
            "wrote out.xlsx\n",
            "  Sheet1 (replaceRows)\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn what_the_input_had_is_listed_under_its_heading_and_counted_after_a_semicolon() {
    let ops = [OPEN, SAVE];
    assert_eq!(
        text(&session(&ops, b"{}", Some("macro.xlsm"))),
        concat!(
            "carried from the input\n",
            "error\n",
            "  part_denied /xl/workbook.xml — the part, or a relationship it declares, holds macro content, which is denied unless the template allows it\n",
            "    fix (rules): add macro to parts.allow\n",
            "  part_denied /xl/vbaProject.bin — the part, or a relationship it declares, holds macro content, which is denied unless the template allows it\n",
            "    fix (rules): add macro to parts.allow\n",
            "wrote out.xlsx\n",
            "  Sheet1\n",
            "0 errors, 0 warnings, 0 notices; carried: 2 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn what_the_input_had_follows_the_diagnostics_of_the_session_and_comes_before_the_path_written() {
    let long = "a".repeat(32_768);
    let append =
        format!(r#"{{"op":"appendRows","sheet":"Sheet1","rows":[{{"cells":["{long}"]}}]}}"#);
    assert_eq!(
        text(&session(&[OPEN, &append, SAVE], b"{}", Some("macro.xlsm"))),
        concat!(
            "warn\n",
            "  cell_truncated A2 line 2 at /rows/0/cells/0 — the text of a cell of the sheet `Sheet1` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length\n",
            "carried from the input\n",
            "error\n",
            "  part_denied /xl/workbook.xml — the part, or a relationship it declares, holds macro content, which is denied unless the template allows it\n",
            "    fix (rules): add macro to parts.allow\n",
            "  part_denied /xl/vbaProject.bin — the part, or a relationship it declares, holds macro content, which is denied unless the template allows it\n",
            "    fix (rules): add macro to parts.allow\n",
            "wrote out.xlsx\n",
            "  Sheet1 (appendRows): rows 2 to 2\n",
            "0 errors, 1 warning, 0 notices; carried: 2 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn a_sheet_name_is_escaped_to_stay_on_its_line_and_a_sheet_without_a_last_row_has_no_range() {
    // A session never makes a sheet with a first row and no last row, so the
    // result is built by hand.
    let mut report = WriteReport::io_failure(Failure::io(String::new()), FailOn::Error);
    report.error = None;
    report.ok = true;
    let sheet = |name: &str, first_row, last_row| SheetEntry {
        name: name.to_owned(),
        added: false,
        first_row,
        last_row,
        rows_op: None,
    };
    report.sheets = vec![
        sheet("a\nb\tc\\d", None, None),
        sheet("Half", Some(3), None),
    ];
    assert_eq!(
        text(&report),
        concat!(
            "wrote out.xlsx\n",
            "  a\\nb\\tc\\\\d\n",
            "  Half\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}

#[test]
fn a_path_is_escaped_to_stay_on_its_line() {
    let ops = [CREATE, r#"{"op":"addSheet","name":"Empty"}"#, SAVE];
    let report = session(&ops, b"{}", None);
    let text = WriteText {
        report: &report,
        output: Path::new("a\nb.xlsx"),
    }
    .to_string();
    assert_eq!(
        text,
        concat!(
            "wrote a\\nb.xlsx\n",
            "  Empty (added)\n",
            "0 errors, 0 warnings, 0 notices — ok\n",
        )
    );
}
