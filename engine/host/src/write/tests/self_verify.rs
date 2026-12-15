//! The self-verifying save of a write session, end to end through the public
//! functions: the workbook written is verified against the findings of the
//! workbook the session opened, and the whole result JSON is compared as a
//! string. A finding the input already had is `carriedDiagnostics` and never
//! fails the save; a finding the write introduced that is as strong as
//! `failOn` is in `diagnostics`, and the save writes nothing.

use super::{ADD, CREATE, DATES, fixture, ops};
use crate::support::{zip_entry, zip_names};
use crate::{Input, Policy, WriteLimits, WriteRequest, write_bytes, write_path};
use std::io::Cursor;
use std::path::Path;
use xlsx_graft_spool::MemorySpools;

const OPEN: &str = r#"{"op":"open"}"#;
const MODIFIED: &str = r#"{"op":"save","properties":{"modified":"2027-03-04T05:06:07Z"}}"#;
const VALUE: &str = r#"{"op":"cell","sheet":"Sheet1","at":"C3","value":42}"#;
const CREATE_ALLOWING: &str =
    r#"{"op":"create","rules":{"targets":["excel >= 2016"],"functions":{"allow":["WEBSERVICE"]}}}"#;
const WEB: &str =
    r#"{"op":"cell","sheet":"Sheet1","at":"A1","formula":"WEBSERVICE(\"https://example.com\")"}"#;

/// The result JSON and the workbook of the session `lines` over `input`,
/// written to memory.
fn in_memory(lines: &[&str], input: Option<&[u8]>) -> (String, Option<Vec<u8>>) {
    let text = ops(lines);
    let mut reader = Cursor::new(text.as_bytes());
    let mut salt = <[u8; 16]>::default;
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let (report, bytes) = write_bytes(request, input, &mut MemorySpools);
    (report.to_json().unwrap(), bytes)
}

/// The result JSON of the session `lines` over the file `input`, written to
/// the file `output`.
fn in_file(lines: &[&str], input: Option<&Path>, output: &Path) -> String {
    let text = ops(lines);
    let mut reader = Cursor::new(text.as_bytes());
    let mut salt = <[u8; 16]>::default;
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    write_path(request, input, output).to_json().unwrap()
}

/// The records of the two macro findings of `macro.xlsm`, which the default
/// rules deny.
const MACRO_RECORDS: &str = r#"{"code":"part_denied","severity":"error","message":"the part, or a relationship it declares, holds macro content, which is denied unless the template allows it","args":{"kind":"macro"},"location":{"part":"/xl/workbook.xml"},"decidedBy":{"kind":"default"},"fix":{"in":"template","list":"parts.allow","add":"macro"},"origin":"verify/src/parts.rs:239"},{"code":"part_denied","severity":"error","message":"the part, or a relationship it declares, holds macro content, which is denied unless the template allows it","args":{"kind":"macro"},"location":{"part":"/xl/vbaProject.bin"},"decidedBy":{"kind":"default"},"fix":{"in":"template","list":"parts.allow","add":"macro"},"origin":"verify/src/parts.rs:239"}"#;

/// The records of the two findings a `WEBSERVICE` formula in cell A1 of the
/// worksheet part `{PART}` gives.
const WEB_RECORDS: &str = r#"{"code":"target_function_unsupported","severity":"error","message":"a formula calls WEBSERVICE; targets lists excel-mac versions that lack it (2024, 365); 1 time(s), the first here","args":{"name":"WEBSERVICE","app":"excel_mac","unsupported":"2024, 365","unverified":"","requires":"","fallback":"unknown","count":1},"location":{"part":"{PART}","place":"A1"},"decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than WEBSERVICE so the workbook works in excel-mac"},"origin":"verify/src/formulas/found.rs:74"},{"code":"function_dangerous","severity":"error","message":"a formula calls, or may call, WEBSERVICE, which the engine finds dangerous (it sends data to, or reads data from, a service on the network), so it is denied unless the template allows it; 1 time(s), the first here","args":{"name":"WEBSERVICE","reason":"it sends data to, or reads data from, a service on the network","count":1},"location":{"part":"{PART}","place":"A1"},"decidedBy":{"kind":"default"},"fix":{"in":"template","list":"functions.allow","add":"WEBSERVICE"},"origin":"verify/src/formulas/found.rs:74"}"#;

/// The result of writing one value into `macro.xlsm`, which holds a macro the
/// default rules deny: the macro's findings are carried, not introduced.
fn macro_carried() -> String {
    format!(
        concat!(
            r#"{{"ok":true,"failOn":"error","counts":{{"error":0,"warn":0,"notice":0}},"#,
            r#""carriedCounts":{{"error":2,"warn":0,"notice":0}},"error":null,"diagnostics":[],"#,
            r#""carriedDiagnostics":[{records}],"#,
            r#""stylesPart":{{"cellFormats":1,"cellFormatsAdded":0}},"#,
            r#""sheets":[{{"name":"Sheet1","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}}]}}"#
        ),
        records = MACRO_RECORDS
    )
}

/// The result of a created workbook whose `cell` op writes a formula that
/// calls `WEBSERVICE`: the write introduced the findings.
fn introduced() -> String {
    format!(
        concat!(
            r#"{{"ok":false,"failOn":"error","counts":{{"error":2,"warn":0,"notice":0}},"#,
            r#""carriedCounts":{{"error":0,"warn":0,"notice":0}},"error":null,"#,
            r#""diagnostics":[{records}],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}}"#
        ),
        records = WEB_RECORDS.replace("{PART}", "/xl/worksheets/sheet2.xml")
    )
}

/// The result of the formula that calls `WEBSERVICE` written into the first
/// sheet of `macro.xlsm`: the write introduced two findings and the input's
/// two macro findings are carried although the save failed.
fn macro_and_introduced() -> String {
    format!(
        concat!(
            r#"{{"ok":false,"failOn":"error","counts":{{"error":2,"warn":0,"notice":0}},"#,
            r#""carriedCounts":{{"error":2,"warn":0,"notice":0}},"error":null,"#,
            r#""diagnostics":[{introduced}],"carriedDiagnostics":[{carried}],"#,
            r#""stylesPart":null,"sheets":[]}}"#
        ),
        introduced = WEB_RECORDS.replace("{PART}", "/xl/worksheets/sheet1.xml"),
        carried = MACRO_RECORDS
    )
}

/// The result of a created workbook with a first sheet `Sheet1` that has one
/// row, whose formula the rules allow.
const ALLOWED: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"diagnostics":[],"#,
    r#""carriedDiagnostics":[],"stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#
);

/// Asserts that the workbook `bytes` of the session that opened `macro.xlsm`
/// has the value of `VALUE` in its first sheet and still holds the macro.
fn assert_macro_workbook_with_value(bytes: &[u8]) {
    let sheet = zip_entry(bytes, "xl/worksheets/sheet1.xml").unwrap();
    assert!(sheet.contains(r#"<c r="C3"><v>42</v></c>"#), "{sheet}");
    assert!(zip_names(bytes).contains(&String::from("xl/vbaProject.bin")));
}

#[test]
fn a_finding_the_input_already_had_is_carried_and_the_workbook_is_written_to_memory() {
    let input = std::fs::read(fixture("macro.xlsm")).unwrap();
    let (json, bytes) = in_memory(&[OPEN, VALUE, MODIFIED], Some(&input));
    assert_eq!(json, macro_carried());
    assert_macro_workbook_with_value(&bytes.unwrap());
}

#[test]
fn a_finding_the_input_already_had_is_carried_and_the_workbook_is_written_to_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let json = in_file(
        &[OPEN, VALUE, MODIFIED],
        Some(&fixture("macro.xlsm")),
        &output,
    );
    assert_eq!(json, macro_carried());
    assert_macro_workbook_with_value(&std::fs::read(&output).unwrap());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_finding_the_write_introduced_fails_the_save_and_returns_no_bytes() {
    let (json, bytes) = in_memory(&[CREATE, ADD, WEB, DATES], None);
    assert_eq!(json, introduced());
    assert_eq!(bytes, None);
}

#[test]
fn a_finding_the_write_introduced_leaves_the_output_file_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    std::fs::write(&output, b"kept").unwrap();
    let json = in_file(&[CREATE, ADD, WEB, DATES], None, &output);
    assert_eq!(json, introduced());
    assert_eq!(std::fs::read(&output).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_failed_check_still_lists_the_findings_the_input_had_and_returns_no_bytes() {
    let input = std::fs::read(fixture("macro.xlsm")).unwrap();
    let (json, bytes) = in_memory(&[OPEN, WEB, MODIFIED], Some(&input));
    assert_eq!(json, macro_and_introduced());
    assert_eq!(bytes, None);
}

#[test]
fn a_failed_check_still_lists_the_findings_the_input_had_and_leaves_the_output_file() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    std::fs::write(&output, b"kept").unwrap();
    let json = in_file(
        &[OPEN, WEB, MODIFIED],
        Some(&fixture("macro.xlsm")),
        &output,
    );
    assert_eq!(json, macro_and_introduced());
    assert_eq!(std::fs::read(&output).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_function_the_rules_allow_is_written_to_memory_and_to_a_file() {
    let session = [CREATE_ALLOWING, ADD, WEB, DATES];
    let (json, bytes) = in_memory(&session, None);
    assert_eq!(json, ALLOWED);
    let bytes = bytes.unwrap();
    let sheet = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    assert!(sheet.contains("WEBSERVICE"), "{sheet}");
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    assert_eq!(in_file(&session, None, &output), ALLOWED);
    assert_eq!(std::fs::read(&output).unwrap(), bytes);
}

/// The result of a created workbook with a defined name `Big` whose formula is
/// longer than the 64 KiB the default policy allows a formula.
const FORMULA_TOO_LONG: &str = concat!(
    r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[{"code":"formula_too_long","severity":"error","message":"a formula is longer than the limit, so it is refused unread: 65537 bytes at the longest, the limit 65536; 1 time(s), the first here","args":{"size":65537,"limit":65536,"count":1},"location":{"part":"/xl/workbook.xml","place":"definedName Big"},"decidedBy":{"kind":"limit","name":"maxFormulaBytes","value":65536,"source":"default"},"fix":{"in":"policy","line":"maxFormulaBytes: 65537"},"origin":"verify/src/judging.rs:90"}],"#,
    r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#
);

#[test]
fn a_defined_name_formula_longer_than_the_policys_limit_is_accepted_by_the_op_and_fails_the_save() {
    let name = format!(
        r#"{{"op":"setDefinedName","name":"Big","formula":"{}"}}"#,
        "1".repeat(65_537)
    );
    let (json, bytes) = in_memory(&[CREATE, ADD, &name, DATES], None);
    assert_eq!(json, FORMULA_TOO_LONG);
    assert_eq!(bytes, None);
}

/// The result whose `error` is an `io` failure saying `message`, and nothing
/// else: the session ended before it wrote a workbook.
fn io_error(message: &str) -> String {
    format!(
        concat!(
            r#"{{"ok":false,"failOn":"error","counts":{{"error":0,"warn":0,"notice":0}},"#,
            r#""carriedCounts":{{"error":0,"warn":0,"notice":0}},"error":{{"code":"io","message":{message}}},"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}}"#
        ),
        message = serde_json::to_string(message).unwrap()
    )
}

#[test]
fn an_input_path_that_is_a_directory_is_an_io_error_with_no_diagnostics() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let json = in_file(&[OPEN, MODIFIED], Some(folder.path()), &output);
    let message = format!("{} is not a regular file", folder.path().display());
    assert_eq!(json, io_error(&message));
    assert!(!output.exists());
}

#[test]
fn an_input_path_that_does_not_exist_is_an_io_error_with_no_diagnostics() {
    let folder = tempfile::tempdir().unwrap();
    let (input, output) = (
        folder.path().join("none.xlsx"),
        folder.path().join("out.xlsx"),
    );
    let json = in_file(&[OPEN, MODIFIED], Some(&input), &output);
    let message = format!(
        "{} could not be opened: No such file or directory (os error 2)",
        input.display()
    );
    assert_eq!(json, io_error(&message));
    assert!(!output.exists());
}

#[test]
fn a_finding_of_the_session_is_listed_before_the_findings_the_write_introduced() {
    let long = format!(
        r#"{{"op":"cell","sheet":"Sheet1","at":"B1","string":"{}"}}"#,
        "a".repeat(32_768)
    );
    let (json, bytes) = in_memory(&[CREATE, ADD, WEB, &long, DATES], None);
    assert_eq!(
        json,
        format!(
            concat!(
                r#"{{"ok":false,"failOn":"error","counts":{{"error":2,"warn":1,"notice":0}},"#,
                r#""carriedCounts":{{"error":0,"warn":0,"notice":0}},"error":null,"#,
                r#""diagnostics":[{truncated},{introduced}],"carriedDiagnostics":[],"#,
                r#""stylesPart":null,"sheets":[]}}"#
            ),
            truncated = r#"{"code":"cell_truncated","severity":"warn","message":"the text of a cell of the sheet `Sheet1` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length","args":{"sheet":"Sheet1"},"location":{"place":"B1","line":4,"pointer":""},"decidedBy":null,"fix":null,"origin":"host/src/write/op_run.rs:49"}"#,
            introduced = WEB_RECORDS.replace("{PART}", "/xl/worksheets/sheet2.xml")
        )
    );
    assert_eq!(bytes, None);
}

/// As `in_memory`, under the policy `policy` and on the workbook `input` when
/// it is given: the whole result JSON and the bytes written.
fn in_memory_under(
    policy: &str,
    input: Option<&[u8]>,
    lines: &[&str],
) -> (String, Option<Vec<u8>>) {
    let text = ops(lines);
    let mut reader = Cursor::new(text.as_bytes());
    let mut salt = <[u8; 16]>::default;
    let policy = Policy::read(Input::Bytes(policy.as_bytes())).unwrap();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let (report, bytes) = write_bytes(request, input, &mut MemorySpools);
    (report.to_json().unwrap(), bytes)
}

#[test]
fn the_session_and_the_verification_each_keep_max_diagnostics_findings_and_each_add_a_notice() {
    // The session lists its first finding and a notice for the second, then
    // the verification lists the first finding of the write and a notice for
    // the second.
    let long = |at: &str| {
        let text = "a".repeat(32_768);
        format!(r#"{{"op":"cell","sheet":"Sheet1","at":"{at}","string":"{text}"}}"#)
    };
    let session = [CREATE, ADD, WEB, &long("B1"), &long("C1"), DATES];
    let (json, _) = in_memory_under(r#"{"maxDiagnostics":1}"#, None, &session);
    assert_eq!(
        json,
        concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":1,"notice":2},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"diagnostics":["#,
            r#"{"code":"cell_truncated","severity":"warn","message":"the text of a cell of the sheet `Sheet1` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length","args":{"sheet":"Sheet1"},"location":{"place":"B1","line":4,"pointer":""},"decidedBy":null,"fix":null,"origin":"host/src/write/op_run.rs:49"},"#,
            r#"{"code":"diagnostics_truncated","severity":"notice","message":"1 more diagnostic(s), 0 of them error(s), were found after the first 1 and are not listed","args":{"dropped":1,"droppedErrors":0,"limit":1},"location":{},"decidedBy":{"kind":"limit","name":"maxDiagnostics","value":1,"source":"policy"},"fix":null,"origin":"host/src/write/report/verified.rs:25"},"#,
            r#"{"code":"target_function_unsupported","severity":"error","message":"a formula calls WEBSERVICE; targets lists excel-mac versions that lack it (2024, 365); 1 time(s), the first here","args":{"name":"WEBSERVICE","app":"excel_mac","unsupported":"2024, 365","unverified":"","requires":"","fallback":"unknown","count":1},"location":{"part":"/xl/worksheets/sheet2.xml","place":"A1"},"decidedBy":{"kind":"template"},"fix":{"in":"workbook","text":"call a function other than WEBSERVICE so the workbook works in excel-mac"},"origin":"verify/src/formulas/found.rs:74"},"#,
            r#"{"code":"diagnostics_truncated","severity":"notice","message":"1 more diagnostic(s), 1 of them error(s), were found after the first 1 and are not listed","args":{"dropped":1,"droppedErrors":1,"limit":1},"location":{},"decidedBy":{"kind":"limit","name":"maxDiagnostics","value":1,"source":"policy"},"fix":null,"origin":"host/src/save.rs:134"}],"#,
            r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#
        )
    );
}

#[test]
fn an_input_with_more_findings_as_strong_as_fail_on_than_max_diagnostics_cannot_be_saved() {
    let input = std::fs::read(fixture("macro.xlsm")).unwrap();
    let (json, bytes) = in_memory_under(
        r#"{"maxDiagnostics":1}"#,
        Some(&input),
        &[OPEN, VALUE, MODIFIED],
    );
    assert_eq!(
        json,
        r#"{"ok":false,"failOn":"error","counts":{"error":0,"warn":0,"notice":1},"carriedCounts":{"error":1,"warn":0,"notice":0},"error":null,"diagnostics":[{"code":"diagnostics_truncated","severity":"notice","message":"1 more diagnostic(s), 1 of them error(s), were found after the first 1 and are not listed","args":{"dropped":1,"droppedErrors":1,"limit":1},"location":{},"decidedBy":{"kind":"limit","name":"maxDiagnostics","value":1,"source":"policy"},"fix":null,"origin":"host/src/save.rs:134"}],"carriedDiagnostics":[{"code":"part_denied","severity":"error","message":"the part, or a relationship it declares, holds macro content, which is denied unless the template allows it","args":{"kind":"macro"},"location":{"part":"/xl/workbook.xml"},"decidedBy":{"kind":"default"},"fix":{"in":"template","list":"parts.allow","add":"macro"},"origin":"verify/src/parts.rs:239"}],"stylesPart":null,"sheets":[]}"#
    );
    assert_eq!(bytes, None);
}
