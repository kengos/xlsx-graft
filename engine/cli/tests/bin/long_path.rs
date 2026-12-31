//! A path that is too long for a message, or of two lines: JSON has it whole
//! in the `detail` of `error`, and the text is one short line without it.

use crate::{fixture, printed, run, stderr, stdout};
use serde_json::{Value, json};

const GONE: &str = "No such file or directory (os error 2)";

/// The paths of no file, and how a message quotes each.
fn paths() -> [(String, String); 2] {
    let long = format!("/no/such/{}", "d".repeat(200));
    let cut = format!("/no/such/{}…", "d".repeat(191));
    [(long, cut), ("/no/a\nb".to_owned(), "/no/ab".to_owned())]
}

/// Asserts that the command `args` fails with `message`, whole in `detail`.
fn assert_said(args: &[&str], message: &str, detail: &str) {
    let mut asked = args.to_vec();
    let text = run(&asked);
    assert_eq!(text.status.code(), Some(1), "{args:?}");
    let said = format!("{}{}", stdout(&text), stderr(&text));
    assert!(said.contains(message), "{said}");
    assert!(!said.contains(detail), "{said}");
    asked.extend(["--format", "json"]);
    let output = run(&asked);
    assert_eq!(output.status.code(), Some(1), "{args:?}");
    let error: Value = printed(&output)["error"].take();
    assert_eq!(
        error,
        json!({ "code": "io", "message": message, "detail": detail })
    );
}

#[test]
fn of_a_workbook_that_is_not_there() {
    for (path, quoted) in paths() {
        let say = |path: &str| format!("{path} could not be opened: {GONE}");
        let commands = [
            vec!["verify", &path],
            vec!["tree", &path],
            vec!["describe-sheet", &path],
        ];
        for command in commands {
            assert_said(&command, &say(&quoted), &say(&path));
        }
    }
}

#[test]
fn of_a_policy_that_is_not_there() {
    let book = fixture("table.xlsx");
    let folder = tempfile::tempdir().unwrap();
    let out = folder.path().join("out.xlsx");
    let out = out.to_str().unwrap();
    for (path, quoted) in paths() {
        let say = |path: &str| format!("the policy {path} could not be read: {GONE}");
        let commands = [
            vec!["verify", &book, "--policy", &path],
            vec!["write", &book, "--output", out, "--policy", &path],
        ];
        for command in commands {
            assert_said(&command, &say(&quoted), &say(&path));
        }
    }
}
