//! `write`: the session's result in each way it ends, the exit status of
//! each, and the files it writes or leaves alone. The JSON cases compare the
//! whole line (a diagnostic without its `origin`, which names a line of the
//! engine's source).

use crate::{fixture, stderr, stdout, xlsx_graft};
use serde_json::Value;
use std::io::Write;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};

/// The ops of the session the success case runs.
pub(crate) const OPS: &str = concat!(
    r#"{"op":"create"}"#,
    "\n",
    r#"{"op":"addSheet","name":"Sheet1"}"#,
    "\n",
    r#"{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}"#,
    "\n",
    r#"{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}"#,
    "\n",
);

/// The result of opening `fixtures/table.xlsx` and saving it.
const OPEN_JSON: &str = concat!(
    r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
    r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
    r#""diagnostics":[],"carriedDiagnostics":[],"#,
    r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
    r#""sheets":[{"name":"Data","added":false,"firstRow":null,"lastRow":null,"rowsOp":null}]}"#,
);

/// Runs `xlsx-graft` with `args` and `stdin` as its standard input.
pub(crate) fn run_with(args: &[&str], stdin: &str) -> Output {
    let mut child = xlsx_graft()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A session that stops reads no more, so the pipe may be closed already.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

/// The result `output` printed, without the `origin` of each diagnostic.
pub(crate) fn printed(output: &Output) -> Value {
    assert_eq!(stdout(output).lines().count(), 1);
    let mut value: Value = serde_json::from_str(stdout(output)).unwrap();
    for record in value["diagnostics"].as_array_mut().unwrap() {
        record.as_object_mut().unwrap().remove("origin");
    }
    value
}

pub(crate) fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_session_that_creates_a_workbook_writes_it_and_prints_the_result() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--format",
            "json",
        ],
        OPS,
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        concat!(
            r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
            r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#,
            "\n",
        )
    );
    assert_eq!(stderr(&output), "");
    assert_eq!(&std::fs::read(&out).unwrap()[..2], b"PK");
}

#[test]
fn the_long_help_names_the_limits_only_a_write_session_reads() {
    let output = crate::run(&["write", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = stdout(&output);
    assert!(help.contains("maxOpsLineBytes"), "{help}");
    assert!(help.contains("partSpillBytes"), "{help}");
}

#[test]
fn an_op_that_is_not_valid_stops_the_session_with_exit_1_and_writes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"create\"}\n{\"op\":\"addSheet\"}\n{\"op\":\"save\"}\n";
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--format",
            "json",
        ],
        ops,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[{"code":"op_invalid","severity":"error","message":"#,
            r#""the op has no `name`","#,
            r#""args":{"reason":"required","op":"addSheet","hint":"name"},"#,
            r#""location":{"line":2,"pointer":""},"decidedBy":null,"fix":null}],"#,
            r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
        ))
    );
    assert!(!out.exists());
}

#[test]
fn a_fault_of_the_policy_is_exit_2_and_the_ops_are_not_read() {
    // The standard input stays open and empty: a session that read the ops
    // would wait for the end of the standard input, and the process would not
    // exit. The test kills it after a deadline and fails.
    let folder = tempfile::tempdir().unwrap();
    let (out, policy) = (folder.path().join("out.xlsx"), folder.path().join("p.json"));
    std::fs::write(&policy, r#"{"maxEntryBytes":0}"#).unwrap();
    let mut child = xlsx_graft()
        .args([
            "write",
            "--output",
            out.to_str().unwrap(),
            "--policy",
            policy.to_str().unwrap(),
            "--format",
            "json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = child.stdin.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("write read the standard input after a policy that is not valid");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(stdin);
    assert_eq!(status.code(), Some(2));
    assert!(!out.exists());
}

#[test]
fn a_fault_of_the_policy_is_exit_2_with_the_result_of_the_policy() {
    let folder = tempfile::tempdir().unwrap();
    let (out, policy) = (folder.path().join("out.xlsx"), folder.path().join("p.json"));
    std::fs::write(&policy, r#"{"maxEntryBytes":0}"#).unwrap();
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--policy",
            policy.to_str().unwrap(),
            "--format",
            "json",
        ],
        OPS,
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[{"code":"policy_invalid","severity":"error","message":"#,
            r#""the policy `maxEntryBytes` is out of range; it must be 1 to 9007199254740991","#,
            r#""args":{"key":"maxEntryBytes","reason":"out_of_range","hint":"1 to 9007199254740991"},"#,
            r#""location":{},"decidedBy":null,"fix":null}],"carriedDiagnostics":[],"#,
            r#""stylesPart":null,"sheets":[]}"#,
        ))
    );
    assert!(!out.exists());
}

#[test]
fn the_policy_file_is_the_policy_of_the_session() {
    let folder = tempfile::tempdir().unwrap();
    let (out, policy) = (folder.path().join("out.xlsx"), folder.path().join("p.json"));
    std::fs::write(&policy, r#"{"failOn":"warn"}"#).unwrap();
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--policy",
            policy.to_str().unwrap(),
            "--format",
            "json",
        ],
        OPS,
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        concat!(
            r#"{"ok":true,"failOn":"warn","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
            r#""sheets":[{"name":"Sheet1","added":true,"firstRow":1,"lastRow":1,"rowsOp":null}]}"#,
            "\n",
        )
    );
    assert_eq!(&std::fs::read(&out).unwrap()[..2], b"PK");
}

#[test]
fn a_policy_file_that_cannot_be_read_is_an_io_error_with_exit_1() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--policy",
            "/no/such/policy.json",
            "--format",
            "json",
        ],
        OPS,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"#,
            r#""error":{"code":"io","message":"the policy /no/such/policy.json could not be read: "#,
            r#"No such file or directory (os error 2)","detail":null},"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
        ))
    );
    assert!(!out.exists());
}

#[test]
fn an_input_workbook_that_cannot_be_opened_is_an_io_error_with_exit_1() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"open\"}\n{\"op\":\"save\"}\n";
    let output = run_with(
        &[
            "write",
            "/no/such/in.xlsx",
            "--output",
            out.to_str().unwrap(),
            "--format",
            "json",
        ],
        ops,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"#,
            r#""error":{"code":"io","message":"/no/such/in.xlsx could not be opened: "#,
            r#"No such file or directory (os error 2)","detail":null},"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
        ))
    );
    assert!(!out.exists());
}

#[test]
fn a_workbook_is_opened_when_it_is_given_and_written_as_the_output() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"open\"}\n{\"op\":\"save\",\"properties\":{\"modified\":\"2026-12-15T00:00:00Z\"}}\n";
    let output = run_with(
        &[
            "write",
            &fixture("table.xlsx"),
            "--output",
            out.to_str().unwrap(),
            "--format",
            "json",
        ],
        ops,
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(printed(&output), json(OPEN_JSON));
    assert_eq!(&std::fs::read(&out).unwrap()[..2], b"PK");
}

#[test]
fn a_fault_of_the_rules_in_the_first_op_is_exit_1_and_writes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"create\",\"rules\":{\"failOn\":\"never\"}}\n{\"op\":\"save\"}\n";
    let output = run_with(
        &[
            "write",
            "--output",
            out.to_str().unwrap(),
            "--format",
            "json",
        ],
        ops,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":false,"failOn":"error","counts":{"error":1,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[{"code":"rules_invalid","severity":"error","message":"#,
            r#""the rules `failOn` is not a value it takes; it takes error, warn","#,
            r#""args":{"key":"failOn","reason":"unknown_value","hint":"error, warn"},"#,
            r#""location":{"line":1,"pointer":"/rules"},"decidedBy":{"kind":"template"},"fix":null}],"#,
            r#""carriedDiagnostics":[],"stylesPart":null,"sheets":[]}"#,
        ))
    );
    assert!(!out.exists());
}

#[test]
fn an_input_and_an_output_at_the_same_path_are_replaced_by_the_workbook_written() {
    let folder = tempfile::tempdir().unwrap();
    let book = folder.path().join("book.xlsx");
    let path = book.to_str().unwrap();
    std::fs::copy(fixture("chart.xlsx"), &book).unwrap();
    let before = std::fs::read(&book).unwrap();
    let ops = concat!(
        r#"{"op":"open"}"#,
        "\n",
        r#"{"op":"appendRows","sheet":"Sheet1","rows":[{"cells":["D",7]}]}"#,
        "\n",
        r#"{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}"#,
        "\n",
    );
    let output = run_with(&["write", path, "--output", path, "--format", "json"], ops);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        printed(&output),
        json(concat!(
            r#"{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"#,
            r#""carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"#,
            r#""diagnostics":[],"carriedDiagnostics":[],"#,
            r#""stylesPart":{"cellFormats":1,"cellFormatsAdded":0},"#,
            r#""sheets":[{"name":"Sheet1","added":false,"firstRow":5,"lastRow":5,"rowsOp":"appendRows"}]}"#,
        ))
    );
    let after = std::fs::read(&book).unwrap();
    assert_eq!(&after[..2], b"PK");
    assert_ne!(after, before);
}
