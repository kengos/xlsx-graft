//! The formulas of the data validations a session added follow the
//! `renameSheet` and `deleteSheet` ops that come after them: the worksheet
//! part of the saved workbook, for a sheet the session added (`S`) and for a
//! sheet the workbook had (`Data`), and the refusal of a formula that becomes
//! too long.

use super::removed::{holding, part};
use super::written::{ADDED_HEAD, EXT_OPEN, saved};
use super::{CREATE, NS, OPEN, SAVE, assert_report, run};
use serde_json::json;

/// The start of the worksheet part of a sheet added to an opened workbook,
/// which has no `sheetFormatPr`, that has no row.
fn added_head() -> String {
    ADDED_HEAD.replace(r#"<sheetFormatPr defaultRowHeight="15"/>"#, "")
}

const ADDED_PART: &str = "xl/worksheets/sheet2.xml";
const HAD_PART: &str = "xl/worksheets/sheet1.xml";

/// The ops that add the sheets `S` and `Lists`, after `open`.
const ADD_S: &str = r#"{"op":"addSheet","name":"S"}"#;
const ADD_LISTS: &str = r#"{"op":"addSheet","name":"Lists"}"#;

fn list(sheet: &str, range: &str, formula: &str) -> String {
    format!(
        r#"{{"op":"dataValidation","sheet":"{sheet}","range":"{range}","type":"list","formula":"{formula}"}}"#
    )
}

fn custom(sheet: &str, range: &str, formula: &str) -> String {
    format!(
        r#"{{"op":"dataValidation","sheet":"{sheet}","range":"{range}","type":"custom","formula":"{formula}"}}"#
    )
}

fn rename(sheet: &str, name: &str) -> String {
    format!(r#"{{"op":"renameSheet","sheet":"{sheet}","name":"{name}"}}"#)
}

fn delete(sheet: &str) -> String {
    format!(r#"{{"op":"deleteSheet","sheet":"{sheet}"}}"#)
}

/// The workbook the sessions of these tests open: the worksheet `Data`.
fn input() -> Vec<u8> {
    holding(&part(&[], &[]))
}

/// The list rule of the x14 extension of `range` with the source `formula`.
fn list_item(range: &str, formula: &str) -> String {
    format!(
        r#"<x14:dataValidation type="list" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>{range}</xm:sqref></x14:dataValidation>"#
    )
}

/// The custom rule of the x14 extension of `range` with `formula`.
fn custom_item(range: &str, formula: &str) -> String {
    format!(
        r#"<x14:dataValidation type="custom" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>{range}</xm:sqref></x14:dataValidation>"#
    )
}

/// The `extLst` of the x14 rules `items`.
fn extension(items: &[String]) -> String {
    format!(
        r#"{EXT_OPEN}<x14:dataValidations count="{}">{}</x14:dataValidations></ext></extLst>"#,
        items.len(),
        items.concat()
    )
}

/// Asserts that the session of `open`, `addSheet` of `S` and `Lists`, `ops`
/// and `save` over [`input`] writes the worksheet of the added `S` with the
/// data validations `added` and the worksheet of `Data` with `had`.
fn assert_parts(ops: &[String], added: &str, had: &str) {
    let mut lines = vec![OPEN, ADD_S, ADD_LISTS];
    lines.extend(ops.iter().map(String::as_str));
    lines.push(SAVE);
    let input = input();
    assert_eq!(
        saved(&lines, Some(&input), ADDED_PART),
        format!("{}{added}</worksheet>", added_head()),
        "{ops:?}"
    );
    assert_eq!(
        saved(&lines, Some(&input), HAD_PART),
        format!(r#"<worksheet xmlns="{NS}"><sheetData/>{had}</worksheet>"#),
        "{ops:?}"
    );
}

#[test]
fn a_rename_of_the_rules_sheet_and_of_the_sheet_named_writes_the_new_names_quoted() {
    let formula = "COUNTIF(Lists!$A:$A,A1)>0";
    let ops = [
        custom("S", "A1", formula),
        custom("Data", "A1", formula),
        rename("S", "New Data"),
        rename("Data", "Old's"),
        rename("Lists", "R&D"),
    ];
    let rule = |own: &str| {
        let written = format!("COUNTIF('R&amp;D'!$A:$A,{own}!A1)&gt;0");
        extension(&[custom_item("A1", &written)])
    };
    assert_parts(&ops, &rule("'New Data'"), &rule("'Old''s'"));
}

#[test]
fn two_names_swapped_are_followed_by_the_rules_that_name_them() {
    let rules = |sheet: &str| {
        [
            list(sheet, "A1", "Lists!$A$1:$A$3"),
            list(sheet, "A2", "Items!$A$1:$A$3"),
        ]
    };
    let mut ops = vec![r#"{"op":"addSheet","name":"Items"}"#.to_owned()];
    ops.extend(rules("S"));
    ops.extend(rules("Data"));
    ops.extend([
        rename("Lists", "Held"),
        rename("Items", "Lists"),
        rename("Held", "Items"),
    ]);
    let swapped = extension(&[
        list_item("A1", "Items!$A$1:$A$3"),
        list_item("A2", "Lists!$A$1:$A$3"),
    ]);
    assert_parts(&ops, &swapped, &swapped);
}

#[test]
fn a_rule_added_after_a_rename_takes_only_the_renames_made_after_it() {
    let ops = [
        list("S", "A1", "Lists!$A$1:$A$3"),
        list("Data", "A1", "Lists!$A$1:$A$3"),
        rename("Lists", "Archive"),
        ADD_LISTS.to_owned(),
        list("S", "A2", "Lists!$A$1:$A$3"),
        list("Data", "A2", "Lists!$A$1:$A$3"),
    ];
    let rules = extension(&[
        list_item("A1", "Archive!$A$1:$A$3"),
        list_item("A2", "Lists!$A$1:$A$3"),
    ]);
    assert_parts(&ops, &rules, &rules);
}

#[test]
fn a_delete_of_the_sheet_named_writes_ref_and_a_sheet_added_with_its_name_later_does_not_undo_it() {
    let rules = |sheet: &str| {
        [
            list(sheet, "A1", "Lists!$A$1:$A$3"),
            custom(sheet, "A2", "COUNTIF(Lists!$A$1:$A$3,A2)>0"),
        ]
    };
    let mut ops = rules("S").to_vec();
    ops.extend(rules("Data"));
    ops.extend([delete("Lists"), ADD_LISTS.to_owned()]);
    ops.push(list("S", "A3", "Lists!$A$1:$A$3"));
    ops.push(list("Data", "A3", "Lists!$A$1:$A$3"));
    let rules = |own: &str| {
        extension(&[
            list_item("A1", "#REF!"),
            custom_item("A2", &format!("COUNTIF(#REF!,{own}!A2)&gt;0")),
            list_item("A3", "Lists!$A$1:$A$3"),
        ])
    };
    assert_parts(&ops, &rules("'S'"), &rules("Data"));
}

#[test]
fn a_rule_that_names_no_sheet_is_written_the_same_after_a_rename() {
    let ops = [
        custom("S", "A1", "LEN(A1)<5"),
        custom("Data", "A1", "LEN(A1)<5"),
        rename("S", "T"),
        rename("Data", "U"),
    ];
    let plain = r#"<dataValidations count="1"><dataValidation type="custom" allowBlank="1" showErrorMessage="1" sqref="A1"><formula1>LEN(A1)&lt;5</formula1></dataValidation></dataValidations>"#;
    assert_parts(&ops, plain, plain);
}

#[test]
fn a_formula_of_a_cell_written_before_a_rename_keeps_the_old_name() {
    let cell = |sheet: &str| {
        format!(r#"{{"op":"cell","sheet":"{sheet}","at":"A1","formula":"Lists!A1"}}"#)
    };
    let (added, had) = (cell("S"), cell("Data"));
    let renamed = rename("Lists", "Items");
    let lines = [OPEN, ADD_S, ADD_LISTS, &added, &had, &renamed, SAVE];
    let input = input();
    let row = r#"<sheetData><row r="1"><c r="A1"><f>Lists!A1</f></c></row></sheetData>"#;
    let head = added_head().replace("<sheetData/>", row);
    assert_eq!(
        saved(&lines, Some(&input), ADDED_PART),
        format!("{head}</worksheet>")
    );
    assert_eq!(
        saved(&lines, Some(&input), HAD_PART),
        format!(r#"<worksheet xmlns="{NS}">{row}</worksheet>"#)
    );
}

#[test]
fn a_ref_written_into_a_rule_does_not_ask_for_a_calculation_on_load() {
    let op = list("S", "A1", "Lists!$A$1:$A$3");
    let deleted = delete("Lists");
    let lines = [CREATE, ADD_S, ADD_LISTS, &op, &deleted, SAVE];
    let book = saved(&lines, None, "xl/workbook.xml");
    assert_eq!(
        book,
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView/></bookViews><sheets><sheet name=\"S\" sheetId=\"2\" r:id=\"rId3\"/></sheets></workbook>"
    );
}

#[test]
fn a_ref_written_into_a_rule_of_a_sheet_the_workbook_had_does_not_ask_for_a_calculation_on_load() {
    let op = list("Data", "A1", "Lists!$A$1:$A$3");
    let deleted = delete("Lists");
    let lines = [OPEN, ADD_LISTS, &op, &deleted, SAVE];
    let book = saved(&lines, Some(&input()), "xl/workbook.xml");
    assert_eq!(
        book,
        "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Data\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
    );
}

/// A custom formula of 8,190 code units that names the sheet `L`.
fn long_formula() -> String {
    format!("L!A1{}", "+1".repeat(4093))
}

#[test]
fn a_formula_that_a_rename_makes_8192_code_units_is_written_and_one_of_8193_is_refused() {
    let add_l = r#"{"op":"addSheet","name":"L"}"#;
    let formula = long_formula();
    let input = input();
    for (sheet, part) in [("S", ADDED_PART), ("Data", HAD_PART)] {
        let op = custom(sheet, "A1", &formula);
        let fits = rename("L", "L_x");
        let lines = [OPEN, ADD_S, add_l, &op, &fits, SAVE];
        let written = saved(&lines, Some(&input), part);
        let expected = custom_item("A1", &formula.replacen("L!", "L_x!", 1));
        assert!(
            written.ends_with(&format!("{}</worksheet>", extension(&[expected]))),
            "{sheet}: {written}"
        );
        let long = rename("L", "L_xy");
        let lines = [OPEN, ADD_S, add_l, &op, &long, SAVE];
        assert_report(
            &lines,
            Some(&input),
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"formula_too_long","op":"dataValidation","hint":"","max":8192},"location":{"line":4,"pointer":""}}]}"#,
        );
        let (report, bytes) = run(&lines, Some(&input));
        assert_eq!((&report["ok"], bytes), (&json!(false), None));
    }
}

#[test]
fn the_rules_of_a_sheet_deleted_after_them_are_not_checked_for_length() {
    let add_l = r#"{"op":"addSheet","name":"L"}"#;
    let formula = long_formula();
    let (added, had) = (custom("S", "A1", &formula), custom("Data", "A1", &formula));
    let ops = [
        OPEN,
        ADD_S,
        add_l,
        &added,
        &had,
        &rename("L", "L_xy"),
        &delete("S"),
        &delete("Data"),
        SAVE,
    ];
    assert_report(&ops, Some(&input()), r#"{"ok":true,"diagnostics":[]}"#);
}
