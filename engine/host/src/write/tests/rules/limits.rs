//! The limits of the data validations: of the session, of a list of one
//! sheet and of the cell ranges of a list.

use super::removed::{holding, part};
use super::{ADD, CREATE, OPEN, SAVE, assert_report, run};
use std::fmt::Write;

/// A data validation of the cell `A<row>` of the sheet `sheet`.
fn add(sheet: &str, row: u32) -> String {
    format!(
        r#"{{"op":"dataValidation","sheet":"{sheet}","range":"A{row}","type":"custom","formula":"1"}}"#
    )
}

#[test]
fn the_session_adds_at_most_65534_data_validations_and_those_of_a_deleted_sheet_are_not_counted() {
    let second = r#"{"op":"addSheet","name":"T"}"#;
    let mut ops = vec![CREATE.to_owned(), ADD.to_owned(), second.to_owned()];
    ops.extend((1..=32_767).map(|row| add("S", row)));
    ops.extend((1..=32_767).map(|row| add("T", row)));
    let mut lines: Vec<&str> = ops.iter().map(String::as_str).collect();
    let next = add("S", 40_000);
    lines.extend([next.as_str(), SAVE]);
    assert_report(
        &lines,
        None,
        r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"data_validations_too_many","op":"dataValidation","hint":"","max":65534},"location":{"line":65538,"pointer":""}}]}"#,
    );
    lines.insert(lines.len() - 2, r#"{"op":"deleteSheet","sheet":"T"}"#);
    let (report, _) = run(&lines, None);
    assert_eq!(report["ok"], true, "{report}");
}

#[test]
fn the_data_validations_of_a_sheet_the_workbook_had_are_not_counted_once_it_is_deleted() {
    let mut ops = vec![OPEN.to_owned(), ADD.to_owned()];
    ops.extend((1..=32_767).map(|row| add("Data", row)));
    ops.extend((1..=32_767).map(|row| add("S", row)));
    ops.push(r#"{"op":"deleteSheet","sheet":"Data"}"#.to_owned());
    ops.push(add("S", 40_000));
    ops.push(SAVE.to_owned());
    let lines: Vec<&str> = ops.iter().map(String::as_str).collect();
    let (report, _) = run(&lines, Some(&holding(&part(&[], &[]))));
    assert_eq!(report["ok"], true, "{report}");
}

#[test]
fn a_list_of_a_sheet_holds_at_most_65534_data_validations_with_those_it_had() {
    let had: Vec<String> = (1..=65_533)
        .map(|row| format!(r#"<dataValidation sqref="Z{row}"/>"#))
        .collect();
    let had: Vec<&str> = had.iter().map(String::as_str).collect();
    let input = holding(&part(&had, &[]));
    let (first, second) = (add("Data", 1), add("Data", 2));
    assert_report(
        &[OPEN, &first, &second, SAVE],
        Some(&input),
        r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"data_validations_too_many","op":"dataValidation","hint":"","max":65534},"location":{"line":3,"pointer":""}}]}"#,
    );
}

/// A workbook whose sheet `Data` has one data validation of `count` ranges.
fn with_ranges(count: usize) -> Vec<u8> {
    let mut sqref = String::new();
    for _ in 0..count {
        write!(sqref, "Z1 ").unwrap();
    }
    let rule = format!(r#"<dataValidation sqref="{}"/>"#, sqref.trim_end());
    holding(&part(&[&rule], &[]))
}

#[test]
fn a_list_of_a_sheet_holds_at_most_262144_ranges() {
    let input = with_ranges(262_143);
    let (first, second) = (add("Data", 1), add("Data", 2));
    assert_report(
        &[OPEN, &first, &second, SAVE],
        Some(&input),
        r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"rule_ranges_too_many","op":"dataValidation","hint":"","max":262144},"location":{"line":3,"pointer":""}}]}"#,
    );
    let remove = r#"{"op":"removeDataValidation","sheet":"Data","range":"Z1"}"#;
    assert_report(
        &[OPEN, remove, SAVE],
        Some(&with_ranges(262_145)),
        r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"rule_ranges_too_many","op":"removeDataValidation","hint":"","max":262144},"location":{"line":2,"pointer":""}}]}"#,
    );
}
