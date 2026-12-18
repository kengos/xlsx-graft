//! `write` in its text form, the default: the whole text and the exit status
//! of each way a session ends.

use crate::write::{OPS, run_with};
use crate::{stderr, stdout};

#[test]
fn text_is_the_default_format_and_goes_to_stdout() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let path = out.to_str().unwrap();
    let output = run_with(&["write", "--output", path], OPS);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!(
            "wrote {path}\n  Sheet1 (added): rows 1 to 1\n0 errors, 0 warnings, 0 notices — ok\n"
        )
    );
    assert_eq!(stderr(&output), "");
}

#[test]
fn an_op_that_is_not_valid_prints_its_line_and_no_path() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"create\"}\n{\"op\":\"addSheet\"}\n{\"op\":\"save\"}\n";
    let output = run_with(&["write", "--output", out.to_str().unwrap()], ops);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        concat!(
            "error\n",
            "  op_invalid line 2 — the op has no `name`\n",
            "1 error, 0 warnings, 0 notices — not ok\n",
        )
    );
    assert_eq!(stderr(&output), "");
    assert!(!out.exists());
}

#[test]
fn a_fault_of_the_policy_prints_its_diagnostic_with_exit_2() {
    let folder = tempfile::tempdir().unwrap();
    let (out, policy) = (folder.path().join("out.xlsx"), folder.path().join("p.json"));
    std::fs::write(&policy, r#"{"maxEntryBytes":0}"#).unwrap();
    let args = [
        "write",
        "--output",
        out.to_str().unwrap(),
        "--policy",
        policy.to_str().unwrap(),
    ];
    let output = run_with(&args, OPS);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout(&output),
        concat!(
            "error\n",
            "  policy_invalid — the policy `maxEntryBytes` is out of range; it must be 1 to 9007199254740991\n",
            "1 error, 0 warnings, 0 notices — not ok\n",
        )
    );
    assert_eq!(stderr(&output), "");
    assert!(!out.exists());
}

#[test]
fn an_input_workbook_that_cannot_be_opened_prints_why_with_exit_1() {
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let ops = "{\"op\":\"open\"}\n{\"op\":\"save\"}\n";
    let args = [
        "write",
        "/no/such/in.xlsx",
        "--output",
        out.to_str().unwrap(),
    ];
    let output = run_with(&args, ops);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        concat!(
            "could not write: /no/such/in.xlsx could not be opened: No such file or directory (os error 2)\n",
            "0 errors, 0 warnings, 0 notices — not ok\n",
        )
    );
    assert_eq!(stderr(&output), "");
    assert!(!out.exists());
}
