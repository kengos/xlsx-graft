//! Writing sessions end to end through the public functions: the workbooks
//! made and opened, what the engine writes into them, and the file and the
//! memory they are written to.

use crate::support::{
    FIXTURES, main_rels, package, played, rels, with_an_error_found_on_open, zip_entry, zip_names,
};
use crate::{Policy, WriteLimits, WriteRequest, write_bytes, write_path};
use serde_json::Value;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use xlsx_graft_spool::MemorySpools;

mod add_table;
mod add_table_refused;
mod auto_filter;
mod auto_filter_names;
mod defined_names;
mod existing_cells;
mod existing_clear;
mod existing_headers;
mod existing_pivot;
mod existing_rows;
mod following;
mod formulas;
mod hyperlink;
mod hyperlink_book;
mod hyperlink_invalid;
mod hyperlink_limits;
mod hyperlink_refused;
mod layout;
mod note;
mod note_anchor;
mod note_book;
mod note_existing;
mod note_invalid;
mod note_limits;
mod note_refused;
mod number_properties;
mod numbers;
mod overlap_order;
mod replacing;
mod replacing_refused;
mod rows;
mod salt;
mod schema;
mod self_verify;
mod shared_table;
mod sheets;
mod styles;
mod values;

const CREATE: &str = r#"{"op":"create"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"Sheet1"}"#;
const DATES: &str = r#"{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}"#;
const MODIFIED: &str = r#"{"op":"save","properties":{"modified":"2027-03-04T05:06:07Z"}}"#;

fn ops(lines: &[&str]) -> String {
    lines.join("\n") + "\n"
}

fn fixture(name: &str) -> PathBuf {
    Path::new(FIXTURES).join(name)
}

/// The workbook the session `lines` makes, or opens from `input`.
fn written(lines: &[&str], input: Option<&[u8]>) -> Vec<u8> {
    let (report, bytes) = played(&ops(lines), input);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{report}");
    bytes.unwrap()
}

fn core(bytes: &[u8]) -> String {
    zip_entry(bytes, "docProps/core.xml").unwrap()
}

#[test]
fn a_created_workbook_is_one_empty_sheet_with_the_dates_the_op_gives() {
    let bytes = written(&[CREATE, ADD, DATES], None);
    assert_eq!(
        zip_names(&bytes),
        [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/styles.xml",
            "xl/worksheets/sheet2.xml",
            "docProps/core.xml",
        ]
    );
    let core = core(&bytes);
    assert!(core.contains("2026-01-01T00:00:00Z"), "{core}");
    assert!(core.contains("2026-11-30T12:00:00Z"), "{core}");
    assert!(
        zip_entry(&bytes, "xl/workbook.xml")
            .unwrap()
            .contains(r#"name="Sheet1""#)
    );
}

#[test]
fn a_created_workbook_without_dates_has_no_core_properties() {
    let bytes = written(&[CREATE, ADD, r#"{"op":"save"}"#], None);
    assert_eq!(zip_entry(&bytes, "docProps/core.xml"), None);
    assert_eq!(zip_names(&bytes).len(), 6);
}

#[test]
fn the_date_given_alone_stands_for_the_other_when_a_workbook_is_created() {
    for (properties, date) in [
        (
            r#"{"created":"2026-05-06T07:08:09Z"}"#,
            "2026-05-06T07:08:09Z",
        ),
        (
            r#"{"modified":"2026-05-06T07:08:09Z"}"#,
            "2026-05-06T07:08:09Z",
        ),
    ] {
        let save = format!(r#"{{"op":"save","properties":{properties}}}"#);
        let core = core(&written(&[CREATE, ADD, &save], None));
        assert_eq!(core.matches(date).count(), 2, "{core}");
    }
}

#[test]
fn a_created_workbook_has_the_font_and_the_row_height_of_the_op() {
    let create =
        r#"{"op":"create","default":{"font":{"name":"Yu Gothic","size":11},"rowHeight":20}}"#;
    let bytes = written(&[create, ADD, r#"{"op":"save"}"#], None);
    assert!(
        zip_entry(&bytes, "xl/styles.xml")
            .unwrap()
            .contains("Yu Gothic")
    );
    let sheet = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    assert!(sheet.contains(r#"defaultRowHeight="20""#), "{sheet}");
}

#[test]
fn the_same_ops_write_the_same_bytes() {
    let first = written(&[CREATE, ADD, DATES], None);
    assert_eq!(first, written(&[CREATE, ADD, DATES], None));
    let input = std::fs::read(fixture("table.xlsx")).unwrap();
    let opened = written(&[r#"{"op":"open"}"#, MODIFIED], Some(&input));
    assert_eq!(
        opened,
        written(&[r#"{"op":"open"}"#, MODIFIED], Some(&input))
    );
}

#[test]
fn an_opened_workbook_has_its_modified_date_written_anew_and_nothing_else_changed() {
    let input = std::fs::read(fixture("table.xlsx")).unwrap();
    let before = core(&input);
    let after = core(&written(&[r#"{"op":"open"}"#, MODIFIED], Some(&input)));
    assert!(after.contains("2027-03-04T05:06:07Z"), "{after}");
    assert_ne!(before, after);
    let output = written(&[r#"{"op":"open"}"#, MODIFIED], Some(&input));
    assert_eq!(zip_names(&output), zip_names(&input));
    for name in zip_names(&input)
        .iter()
        .filter(|name| *name != "docProps/core.xml")
    {
        assert_eq!(zip_entry(&output, name), zip_entry(&input, name), "{name}");
    }
}

#[test]
fn an_opened_workbook_saved_without_dates_is_written_as_it_is() {
    let input = std::fs::read(fixture("chart.xlsx")).unwrap();
    let output = written(&[r#"{"op":"open"}"#, r#"{"op":"save"}"#], Some(&input));
    assert_eq!(zip_names(&output), zip_names(&input));
    for name in zip_names(&input) {
        assert_eq!(
            zip_entry(&output, &name),
            zip_entry(&input, &name),
            "{name}"
        );
    }
}

#[test]
fn an_opened_workbook_without_core_properties_gets_the_one_date_as_both() {
    let created = written(&[CREATE, ADD, r#"{"op":"save"}"#], None);
    let output = written(&[r#"{"op":"open"}"#, MODIFIED], Some(&created));
    let core = core(&output);
    assert_eq!(core.matches("2027-03-04T05:06:07Z").count(), 2, "{core}");
}

#[test]
fn every_workbook_of_fixtures_is_opened_and_saved_and_opened_again() {
    let mut names: Vec<_> = std::fs::read_dir(FIXTURES)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("xlsx" | "xlsm")
            )
        })
        .collect();
    names.sort();
    assert!(names.len() > 5);
    for path in names {
        let input = std::fs::read(&path).unwrap();
        let session = ops(&[r#"{"op":"open"}"#, MODIFIED]);
        let (report, bytes) = played(&session, Some(&input));
        assert_eq!(report["ok"], true, "{}: {report}", path.display());
        let (again, _) = played(&session, bytes.as_deref());
        assert_eq!(again["ok"], true, "{}: {again}", path.display());
    }
}

/// A package whose package relationship to the core properties part is
/// `core_rel`.
fn with_core_relationship(core_rel: &str) -> Vec<u8> {
    let office =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
    let main = rels(&format!(
        r#"<Relationship Id="rId1" Type="{office}" Target="xl/workbook.xml"/>{core_rel}"#
    ));
    assert_ne!(main, main_rels());
    package(&[("_rels/.rels", &main), ("xl/workbook.xml", "<workbook/>")])
}

#[test]
fn a_core_properties_relationship_to_outside_the_package_refuses_the_dates() {
    let kind =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    let external = format!(
        r#"<Relationship Id="rId2" Type="{kind}" Target="https://example.com/core.xml" TargetMode="External"/>"#
    );
    let input = with_core_relationship(&external);
    let (report, bytes) = played(&ops(&[r#"{"op":"open"}"#, MODIFIED]), Some(&input));
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    let refused = report["diagnostics"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(refused["code"], "op_refused");
    assert_eq!(refused["args"]["reason"], "core_properties_external");
    assert_eq!(refused["args"]["op"], "save");
    assert_eq!(refused["args"]["hint"], "https://example.com/core.xml");
    assert_eq!(refused["location"]["line"], 2);
    assert_eq!(refused["location"]["pointer"], "/properties");
}

#[test]
fn a_core_properties_relationship_to_no_part_refuses_the_dates() {
    let kind =
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
    let dangling =
        format!(r#"<Relationship Id="rId2" Type="{kind}" Target="docProps/missing.xml"/>"#);
    let input = with_core_relationship(&dangling);
    let (report, bytes) = played(&ops(&[r#"{"op":"open"}"#, MODIFIED]), Some(&input));
    assert_eq!(bytes, None);
    let refused = report["diagnostics"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(refused["code"], "op_refused");
    assert_eq!(refused["args"]["reason"], "relationships_unknown");
    assert_eq!(refused["args"]["op"], "save");
    assert_eq!(refused["args"]["hint"], "/_rels/.rels");
}

#[test]
fn a_core_part_the_package_already_holds_without_a_relationship_is_an_io_error() {
    let input = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", "<workbook/>"),
        ("docProps/core.xml", "<x/>"),
    ]);
    let (report, bytes) = played(&ops(&[r#"{"op":"open"}"#, MODIFIED]), Some(&input));
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"]["code"], "io");
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("docProps/core.xml")
    );
}

/// Runs `lines` through `write_path`.
fn path_report(lines: &[&str], input: Option<&Path>, output: &Path) -> Value {
    let text = ops(lines);
    let mut reader = Cursor::new(text.as_bytes());
    let mut salt = || Ok([0; 16]);
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let report = write_path(request, input, output);
    serde_json::from_str(&report.to_json().unwrap()).unwrap()
}

#[test]
fn a_session_is_written_to_a_file_with_the_bytes_it_gives_in_memory() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("created.xlsx");
    let report = path_report(&[CREATE, ADD, DATES], None, &output);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(
        std::fs::read(&output).unwrap(),
        written(&[CREATE, ADD, DATES], None)
    );
    let opened = folder.path().join("opened.xlsx");
    let input = fixture("table.xlsx");
    let report = path_report(&[r#"{"op":"open"}"#, MODIFIED], Some(&input), &opened);
    assert_eq!(report["ok"], true, "{report}");
    let bytes = std::fs::read(&input).unwrap();
    assert_eq!(
        std::fs::read(&opened).unwrap(),
        written(&[r#"{"op":"open"}"#, MODIFIED], Some(&bytes))
    );
}

#[test]
fn a_session_that_fails_leaves_the_output_as_it_was_and_no_file_beside_it() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("kept.xlsx");
    std::fs::write(&output, b"kept").unwrap();
    let report = path_report(&[CREATE, r#"{"op":"addSheet"}"#], None, &output);
    assert_eq!(report["ok"], false);
    assert_eq!(std::fs::read(&output).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn an_output_in_a_folder_that_is_not_there_is_an_io_error() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("missing").join("out.xlsx");
    let report = path_report(&[CREATE, ADD, DATES], None, &output);
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"]["code"], "io");
    let message = report["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("writing the zip failed"), "{message}");
}

#[test]
fn an_input_that_is_not_a_regular_file_is_an_io_error() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let report = path_report(
        &[r#"{"op":"open"}"#, MODIFIED],
        Some(folder.path()),
        &output,
    );
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"]["code"], "io");
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("is not a regular file")
    );
    assert!(!output.exists());
}

#[test]
fn the_input_of_a_create_session_is_refused_even_when_it_is_a_path() {
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("out.xlsx");
    let input = fixture("table.xlsx");
    let report = path_report(&[CREATE, DATES], Some(&input), &output);
    assert_eq!(report["diagnostics"][0]["args"]["reason"], "input_given");
    assert!(!output.exists());
}

#[test]
fn the_workbook_in_memory_is_returned_only_with_a_report_that_is_ok() {
    let mut reader = Cursor::new(
        &b"{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"A\"}\n{\"op\":\"save\"}\n"[..],
    );
    let mut salt = || Ok([0; 16]);
    let policy = Policy::default();
    let request = WriteRequest {
        ops: &mut reader,
        policy: &policy,
        limits: WriteLimits::default(),
        salt: &mut salt,
    };
    let (report, bytes) = write_bytes(request, None, &mut MemorySpools);
    assert!(report.ok);
    assert!(bytes.is_some());
}

/// The bytes of `table.xlsx` with the compression method of its third entry
/// set to 99, which no reader supports, so that entry cannot be copied.
fn with_an_unreadable_entry() -> Vec<u8> {
    let mut bytes = std::fs::read(fixture("table.xlsx")).unwrap();
    let central = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, w)| w == b"PK\x01\x02");
    let at = central.map(|(at, _)| at).nth(2).unwrap();
    bytes[at + 10] = 99;
    bytes
}

#[test]
fn an_entry_that_cannot_be_read_is_a_diagnostic_and_no_workbook_is_written() {
    let input = with_an_unreadable_entry();
    let (report, bytes) = played(&ops(&[r#"{"op":"open"}"#, MODIFIED]), Some(&input));
    assert_eq!(bytes, None);
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"], Value::Null);
    let codes: Vec<&str> = (report["diagnostics"].as_array().unwrap().iter())
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"zip_unsupported_compression"), "{codes:?}");
    assert!(codes.contains(&"write_entry_unreadable"), "{codes:?}");
    let folder = tempfile::tempdir().unwrap();
    let (input_path, output) = (
        folder.path().join("in.xlsx"),
        folder.path().join("out.xlsx"),
    );
    std::fs::write(&input_path, &input).unwrap();
    let report = path_report(&[r#"{"op":"open"}"#, MODIFIED], Some(&input_path), &output);
    assert_eq!(report["ok"], false);
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_session_with_an_error_found_on_open_writes_no_file_and_keeps_the_output() {
    let input = with_an_error_found_on_open();
    let session = [r#"{"op":"open"}"#, r#"{"op":"save"}"#];
    let folder = tempfile::tempdir().unwrap();
    let (input_path, output) = (
        folder.path().join("in.xlsx"),
        folder.path().join("out.xlsx"),
    );
    std::fs::write(&input_path, &input).unwrap();
    std::fs::write(&output, b"kept").unwrap();
    let report = path_report(&session, Some(&input_path), &output);
    assert_eq!(report["ok"], false, "{report}");
    assert!(report["counts"]["error"].as_u64().unwrap() > 0, "{report}");
    assert_eq!(std::fs::read(&output).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
    let (report, bytes) = played(&ops(&session), Some(&input));
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
}
