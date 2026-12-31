//! The `error` of each public function that takes a path, when the file
//! cannot be opened or written: `message` is one short line that keeps the
//! reason, `detail` the whole sentence when `message` quotes less than it.

use crate::write::write_path;
use crate::{
    HostLimits, Input, Policy, SheetRequest, WriteLimits, WriteRequest, baseline_path,
    describe_sheet_path, prepare, tree_path, verify_path,
};
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::io::Cursor;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The `error` of the session `ops` over the workbook at `input`, written to
/// `output`.
fn written(ops: &str, input: Option<&Path>, output: &Path) -> Value {
    let mut ops = Cursor::new(ops.as_bytes());
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut ops,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut || Ok([0; 16]),
    };
    let report = write_path(request, input, output);
    serde_json::to_value(report).unwrap()["error"].take()
}

/// The `error` each function gives for the workbook at `path`.
fn errors(path: &Path) -> [Value; 5] {
    let prepared = prepare(&Policy::default(), Input::Absent);
    let crate::Prepared::Ready(options) = &prepared else {
        panic!("the default policy is valid");
    };
    let limits = HostLimits::default();
    let request = SheetRequest::new(None, None, None, None).unwrap();
    let results = [
        verify_path(path, &prepared).to_json(),
        baseline_path(path, options).unwrap_err().to_json(),
        tree_path(path, &limits).to_json(),
        describe_sheet_path(path, &request, &limits).to_json(),
    ];
    let [verify, baseline, tree, sheet] =
        results.map(|json| serde_json::from_str::<Value>(&json.unwrap()).unwrap()["error"].take());
    let write = written("{\"op\":\"open\"}\n", Some(path), Path::new("/no/out.xlsx"));
    [verify, baseline, tree, sheet, write]
}

/// Asserts that each function says `sentence` of the `quoted` path, and the
/// whole of `sentence` in `detail` when there is one.
fn assert_said(path: &Path, message: &str, detail: Option<&str>) {
    let expected = json!({ "code": "io", "message": message, "detail": detail });
    for error in errors(path) {
        assert_eq!(error, expected);
    }
}

const GONE: &str = "could not be opened: No such file or directory (os error 2)";

/// A path of no file, `chars` characters long.
fn missing(chars: usize) -> String {
    let start = "/no/such/";
    format!("{start}{}", "d".repeat(chars - start.len()))
}

#[test]
fn a_path_that_is_quoted_whole_has_no_detail() {
    for path in ["/no/such/book.xlsx", &missing(200)] {
        assert_said(Path::new(path), &format!("{path} {GONE}"), None);
    }
}

#[test]
fn a_path_of_201_characters_is_cut_in_the_message_and_whole_in_the_detail() {
    let path = missing(201);
    assert_said(
        Path::new(&path),
        &format!("{}… {GONE}", missing(200)),
        Some(&format!("{path} {GONE}")),
    );
}

#[test]
fn a_line_feed_of_a_path_is_in_the_detail_alone() {
    assert_said(
        Path::new("/no/such/a\nb.xlsx"),
        &format!("/no/such/ab.xlsx {GONE}"),
        Some(&format!("/no/such/a\nb.xlsx {GONE}")),
    );
}

#[test]
fn a_byte_of_a_path_that_is_not_utf8_is_a_replacement_character_in_both() {
    let path = Path::new(OsStr::from_bytes(b"/no/such/a\xff\nb"));
    assert_said(
        path,
        &format!("/no/such/a\u{fffd}b {GONE}"),
        Some(&format!("/no/such/a\u{fffd}\nb {GONE}")),
    );
}

/// A folder in `parent` whose path is longer than 200 characters.
fn deep(parent: &Path) -> PathBuf {
    let folder = parent.join("d".repeat(150)).join("e".repeat(150));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The first 200 characters of `text`, and the mark of a cut.
fn cut(text: &str) -> String {
    let kept: String = text.chars().take(200).collect();
    format!("{kept}…")
}

#[test]
fn a_long_path_that_is_not_a_regular_file_keeps_the_reason() {
    let parent = tempfile::tempdir().unwrap();
    let folder = deep(parent.path());
    let path = folder.to_str().unwrap();
    assert_said(
        &folder,
        &format!("{} is not a regular file", cut(path)),
        Some(&format!("{path} is not a regular file")),
    );
}

#[test]
fn an_output_that_cannot_be_made_keeps_the_reason_and_has_its_path_in_the_detail() {
    let parent = tempfile::tempdir().unwrap();
    let folder = deep(parent.path()).join("missing");
    let ops = concat!(
        "{\"op\":\"create\"}\n",
        "{\"op\":\"addSheet\",\"name\":\"A\"}\n",
        "{\"op\":\"save\"}\n",
    );
    let error = written(ops, None, &folder.join("out.xlsx"));
    let detail = error["detail"].as_str().unwrap();
    let reason = "No such file or directory (os error 2)";
    // The name of the temporary file is a random one.
    let system = detail.strip_prefix("writing the zip failed: ").unwrap();
    assert!(
        system.starts_with(&format!("{reason} at path \"{}/", folder.display())),
        "{detail}"
    );
    let message = format!("writing the zip failed: {}", cut(system));
    assert!(message.contains(reason));
    assert_eq!(
        error,
        json!({ "code": "io", "message": message, "detail": detail })
    );
}
