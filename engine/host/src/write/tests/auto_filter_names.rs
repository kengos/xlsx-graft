//! `autoFilter` and the names of the workbook, through the public functions:
//! a sheet whose name a formula cannot hold, one whose name breaks only
//! another rule of Excel, and a table that has the name of the filter.

use super::auto_filter::{DATA, OPEN, SAVE, after_sheets, found, sheet, written};
use super::existing_cells::workbook_with;
use super::existing_headers::workbook_of;
use super::following::table;
use crate::support::zip_entry;
use serde_json::{Value, json};

/// The `autoFilter` op of the sheet `name` with the JSON `range`.
fn filter(name: &str, range: &str) -> String {
    json!({"op": "autoFilter", "sheet": name, "range": serde_json::from_str::<Value>(range).unwrap()})
        .to_string()
}

/// A workbook of one empty worksheet named `name`.
fn named(name: &str) -> Vec<u8> {
    // As the workbook part writes them.
    let name = &name.replace('\t', "&#9;").replace('\u{1}', "_x0001_");
    workbook_with(&[(name, &sheet("<sheetData/>"))], None, ("", false))
}

/// The `op_refused` of the `autoFilter` op on line 2.
fn refused(reason: &str, hint: &str, pointer: &str) -> Value {
    json!({
        "code": "op_refused",
        "args": {"reason": reason, "op": "autoFilter", "hint": hint},
        "location": {"line": 2, "pointer": pointer},
    })
}

#[test]
fn a_range_on_a_sheet_whose_name_a_formula_cannot_hold_is_refused_and_null_is_taken() {
    let long = format!("{}:", "a".repeat(31));
    for name in [
        "a[b", "A:B", "A[1]", "[1]S", "[x", "x]", "a/b*?", "a\\", &long,
    ] {
        let input = named(name);
        assert_eq!(
            found(&[OPEN, &filter(name, r#""A1:B2""#), SAVE], Some(&input)),
            refused("sheet_name_invalid", "character", "/sheet"),
            "{name}"
        );
        let (_, bytes) = written(&[OPEN, &filter(name, "null"), SAVE], Some(&input));
        assert_eq!(after_sheets(&bytes), "", "{name}");
    }
}

#[test]
fn a_renamed_sheet_takes_the_filter_its_old_name_did_not() {
    let rename = r#"{"op":"renameSheet","sheet":"A:B","name":"AB1"}"#;
    let lines = [OPEN, rename, &filter("AB1", r#""A1:B2""#), SAVE];
    let (_, bytes) = written(&lines, Some(&named("A:B")));
    assert_eq!(after_sheets(&bytes), one_name("'AB1'!$A$1:$B$2"));
}

/// The `definedNames` of the filter of the first sheet, of the formula
/// `formula`.
fn one_name(formula: &str) -> String {
    format!(
        r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">{formula}</definedName></definedNames>"#
    )
}

#[test]
fn a_range_on_a_sheet_whose_name_breaks_only_another_rule_is_written() {
    let long = "a".repeat(40);
    for (name, prefix) in [
        (&*long, &*long),
        ("History", "History"),
        ("", "''"),
        ("'x'", "'''x'''"),
        ("a|b!c", "'a|b!c'"),
        ("a\tb", "'a\tb'"),
        ("\u{1}", "'_x0001_'"),
    ] {
        let lines = [OPEN, &filter(name, r#""A1:B2""#), SAVE];
        let (_, bytes) = written(&lines, Some(&named(name)));
        assert_eq!(
            zip_entry(&bytes, DATA).unwrap(),
            sheet(r#"<sheetData/><autoFilter ref="A1:B2"/>"#)
        );
        let formula = format!("{prefix}!$A$1:$B$2");
        assert_eq!(after_sheets(&bytes), one_name(&formula), "{name}");
    }
}

#[test]
fn a_range_is_refused_when_a_table_has_the_name_of_the_filter_and_null_is_taken() {
    let named = "_xlnm._FILTERdatabase";
    let given = table(1, "A1:C3", "").replace(r#""T1""#, &format!(r#""{named}""#));
    let input = workbook_of(&sheet("<sheetData/>"), &[given], &[]);
    // The table is on the sheet `Ledger`: the names are of the workbook.
    for name in ["Ledger", "Notes"] {
        assert_eq!(
            found(&[OPEN, &filter(name, r#""E1:F2""#), SAVE], Some(&input)),
            refused("defined_name_table", named, ""),
            "{name}"
        );
        written(&[OPEN, &filter(name, "null"), SAVE], Some(&input));
    }
}
