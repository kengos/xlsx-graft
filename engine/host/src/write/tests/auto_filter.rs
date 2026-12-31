//! The `autoFilter` op end to end through the public functions, on a sheet
//! the session added and on a worksheet the workbook had: the whole worksheet
//! and the whole `definedNames` written, and for each refusal or fault the
//! whole diagnostic (its code, its args, and its line and pointer).

use super::defined_names::after;
use super::layout::{
    DATA, MODIFIED, OPEN, PLAIN, SAVE, data, found, found_in, invalid, on_data, refused, result,
    run, workbook, workbook_of, workbook_with, written,
};
use crate::support::zip_entry;
use serde_json::json;

const CREATE: &str = r#"{"op":"create"}"#;
const ADD: &str = r#"{"op":"addSheet","name":"Report"}"#;

/// The worksheet of a sheet added with no rows, with `filter` where the schema
/// puts the `autoFilter`.
fn report_sheet(filter: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{}{filter}</worksheet>",
        concat!(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
            r#"<dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/><sheetData/>"#,
        )
    )
}

/// The op `autoFilter` for the sheet `sheet` with the range `range`, JSON.
fn filter(sheet: &str, range: &str) -> String {
    format!(r#"{{"op":"autoFilter","sheet":"{sheet}","range":{range}}}"#)
}

/// The workbook part from the end of `sheets` to the end of the root.
fn after_sheets(bytes: &[u8]) -> String {
    let part = zip_entry(bytes, "xl/workbook.xml").unwrap();
    let (_, rest) = part.split_once("</sheets>").unwrap();
    rest.strip_suffix("</workbook>").unwrap().to_owned()
}

/// The `definedNames` of one hidden `_xlnm._FilterDatabase`, of the sheet at
/// the position `local`, with the formula `formula`.
fn one_name(local: u32, formula: &str) -> String {
    format!(
        r#"<definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="{local}" hidden="1">{formula}</definedName></definedNames>"#
    )
}

/// The worksheet and the end of the workbook part of a session that creates a
/// workbook with the sheet `Report` and runs `ops`.
fn created(ops: &[&str]) -> (String, String) {
    let lines = [&[CREATE, ADD], ops, &[SAVE]].concat();
    let (report, bytes) = run(&lines, None);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], json!([]));
    let bytes = bytes.unwrap();
    // The built-in sheet that `addSheet` replaces was `sheet1.xml`.
    let sheet = zip_entry(&bytes, "xl/worksheets/sheet2.xml").unwrap();
    (sheet, after_sheets(&bytes))
}

#[test]
fn a_sheet_the_session_added_gets_the_element_and_a_hidden_defined_name() {
    let (sheet, names) = created(&[&filter("report", r#""D10:A1""#)]);
    assert_eq!(sheet, report_sheet(r#"<autoFilter ref="A1:D10"/>"#));
    assert_eq!(names, one_name(0, "Report!$A$1:$D$10"));
}

#[test]
fn the_last_op_of_a_sheet_the_session_added_wins_and_null_removes_the_filter() {
    let (first, second, none) = (
        filter("Report", r#""A1:D10""#),
        filter("Report", r#""B2:XFD1048576""#),
        filter("Report", "null"),
    );
    let (sheet, names) = created(&[&first, &none, &second]);
    assert_eq!(sheet, report_sheet(r#"<autoFilter ref="B2:XFD1048576"/>"#));
    assert_eq!(names, one_name(0, "Report!$B$2:$XFD$1048576"));
    for ops in [vec![&*none], vec![&*first, &*none]] {
        let (sheet, names) = created(&ops);
        assert_eq!(sheet, report_sheet(""));
        assert_eq!(names, "");
    }
}

/// A worksheet that has a filter with a condition and a sort, and the sort
/// state after it.
const FILTERED: &str = concat!(
    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<sheetPr filterMode="1"/><sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>"#,
    r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2" hidden="1"><c r="A2"><v>2</v></c></row></sheetData>"#,
    r#"<autoFilter ref="A1:B2"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn>"#,
    r#"<sortState ref="A2:B2"><sortCondition ref="A2:A2"/></sortState></autoFilter>"#,
    r#"<sortState ref="A2:B2"><sortCondition ref="B2:B2"/></sortState>"#,
    r#"<pageMargins left="1" right="1" top="1" bottom="1" header="1" footer="1"/></worksheet>"#,
);

/// [`FILTERED`] with `filter` in place of its `autoFilter` and its
/// `sortState`.
fn filtered_with(filter: &str) -> String {
    let (before, rest) = FILTERED.split_once("<autoFilter").unwrap();
    let (_, after) = rest.split_once("<pageMargins").unwrap();
    format!("{before}{filter}<pageMargins{after}")
}

#[test]
fn a_filter_the_workbook_had_is_replaced_without_its_conditions_and_its_sort() {
    let input = workbook_with(FILTERED);
    let op = filter("plain", r#""A1:C3""#);
    let (report, bytes) = run(&[OPEN, &op, MODIFIED], Some(&input));
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    let bytes = bytes.unwrap();
    assert_eq!(
        zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap(),
        filtered_with(r#"<autoFilter ref="A1:C3"/>"#)
    );
    assert_eq!(after_sheets(&bytes), one_name(2, "Plain!$A$1:$C$3"));
    // The other sheets are as they were.
    assert_eq!(data(&bytes), DATA);

    let op = filter("Plain", "null");
    let (_, bytes) = run(&[OPEN, &op, SAVE], Some(&input));
    let bytes = bytes.unwrap();
    assert_eq!(
        zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap(),
        filtered_with("")
    );
    assert_eq!(after_sheets(&bytes), "");
}

#[test]
fn a_worksheet_with_no_filter_gets_one_and_null_leaves_it_as_it_was() {
    // `J1:K9` ends in the row above the table `J10:K12`, `L10:M12` starts in
    // the column after it.
    for range in ["J1:K9", "L10:M12"] {
        let op = on_data("autoFilter", &format!(r#","range":"{range}""#));
        let (_, bytes) = written(&[OPEN, &op, SAVE]);
        let element = format!(r#"<autoFilter ref="{range}"/><mergeCells "#);
        assert_eq!(data(&bytes), DATA.replace("<mergeCells ", &element));
    }
    let none = on_data("autoFilter", r#","range":null"#);
    let (report, bytes) = written(&[OPEN, &none, SAVE]);
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    assert_eq!(data(&bytes), DATA);
    assert_eq!(after_sheets(&bytes), "");
}

#[test]
fn the_defined_name_follows_the_sheet_ops_after_it() {
    let op = filter("Report", r#""A1:D10""#);
    let rename = r#"{"op":"renameSheet","sheet":"Report","name":"It's 1"}"#;
    let add = r#"{"op":"addSheet","name":"Other"}"#;
    let to_end = r#"{"op":"moveSheet","sheet":"It's 1","position":2}"#;
    let (_, names) = created(&[&op, rename, add, to_end]);
    assert_eq!(names, one_name(1, "'It''s 1'!$A$1:$D$10"));
    let delete = r#"{"op":"deleteSheet","sheet":"Report"}"#;
    let lines = [CREATE, ADD, &op, add, delete, SAVE];
    let (report, bytes) = run(&lines, None);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(after_sheets(&bytes.unwrap()), "");
    // The name takes the quotes of the name the sheet has when the op is read.
    let (_, names) = created(&[rename, &filter("It's 1", r#""A1:D10""#)]);
    assert_eq!(names, one_name(0, "'It''s 1'!$A$1:$D$10"));
}

#[test]
fn a_later_op_for_the_same_defined_name_wins() {
    let op = filter("Report", r#""A1:D10""#);
    let set = r#"{"op":"setDefinedName","name":"_XLNM._filterdatabase","scope":"Report","formula":"Report!$A$1:$B$2"}"#;
    let remove = r#"{"op":"removeDefinedName","name":"_xlnm._FilterDatabase","scope":"Report"}"#;
    let element = report_sheet(r#"<autoFilter ref="A1:D10"/>"#);
    assert_eq!(
        created(&[&op, set]),
        (element.clone(), one_name(0, "Report!$A$1:$B$2"))
    );
    assert_eq!(created(&[&op, remove]), (element, String::new()));
    // The op after them wins over them.
    assert_eq!(created(&[set, &op]).1, one_name(0, "Report!$A$1:$D$10"));
}

#[test]
fn the_op_is_taken_before_and_after_the_rows_are_replaced_and_asks_for_no_calculation() {
    let op = on_data("autoFilter", r#","range":"A1:B2""#).replace("Data", "Plain");
    let rows = r#"{"op":"replaceRows","sheet":"Plain","rows":[{"cells":[7]}]}"#;
    let (_, before) = written(&[OPEN, &op, rows, SAVE]);
    let (_, after) = written(&[OPEN, rows, &op, SAVE]);
    let expected = PLAIN.replace(
        "<sheetData/>",
        r#"<sheetData><row r="1"><c r="A1"><v>7</v></c></row></sheetData><autoFilter ref="A1:B2"/>"#,
    );
    for bytes in [before, after] {
        let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
        assert_eq!(plain, expected);
    }
    // The end of the workbook part has no `calcPr`.
    let (_, bytes) = written(&[OPEN, &op, SAVE]);
    assert_eq!(after_sheets(&bytes), one_name(2, "Plain!$A$1:$B$2"));
}

#[test]
fn a_range_that_shares_a_cell_with_a_table_is_refused_at_the_save_when_no_later_op_replaces_it() {
    let on = |range: &str| on_data("autoFilter", &format!(r#","range":{range}"#));
    let (clear, over, corner) = (on(r#""A1:B2""#), on(r#""J10:K12""#), on(r#""K12:L13""#));
    for op in [&over, &corner] {
        let expected = refused("auto_filter_table", "autoFilter", "J10:K12", 3, "/range");
        assert_eq!(found(&[OPEN, &clear, op, SAVE]), expected, "{op}");
    }
    let (_, bytes) = written(&[OPEN, &over, &clear, SAVE]);
    let element = r#"<autoFilter ref="A1:B2"/><mergeCells "#;
    assert_eq!(data(&bytes), DATA.replace("<mergeCells ", element));
    let (_, bytes) = written(&[OPEN, &over, &on("null"), SAVE]);
    assert_eq!(data(&bytes), DATA);
}

#[test]
fn a_merge_refused_at_the_save_is_reported_before_a_filter_on_an_earlier_line() {
    let filter = on_data("autoFilter", r#","range":"J10:K12""#);
    let merge = on_data("merge", r#","range":"K12:L13""#);
    assert_eq!(
        found(&[OPEN, &filter, &merge, SAVE]),
        refused("merge_table", "merge", "J10:K12", 3, "/range")
    );
}

/// The `definedName` elements of a workbook: the filter of the sheet `A` with
/// the attributes `attributes` after its scope and the formula `formula`, and
/// around it a name of the workbook and the filter of the sheet `B`.
fn filter_names(attributes: &str, formula: &str) -> String {
    format!(
        concat!(
            r#"<definedName name="Total">1</definedName>"#,
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="0"{}>{}</definedName>"#,
            r#"<definedName name="_xlnm._FilterDatabase" localSheetId="1">B!$A$1:$B$2</definedName>"#,
        ),
        attributes, formula
    )
}

#[test]
fn the_defined_name_the_workbook_had_is_written_hidden_with_its_other_attributes_or_removed() {
    for (had, written) in [
        ("", r#" hidden="1""#),
        (r#" hidden="0" comment="c""#, r#" hidden="1" comment="c""#),
    ] {
        let names = filter_names(had, "A!$A$1:$B$2");
        assert_eq!(
            after(&names, &filter("A", r#""A1:C3""#)),
            format!(
                "<definedNames>{}</definedNames>",
                filter_names(written, "'A'!$A$1:$C$3")
            )
        );
        assert_eq!(
            after(&names, &filter("A", "null")),
            concat!(
                r#"<definedNames><definedName name="Total">1</definedName>"#,
                r#"<definedName name="_xlnm._FilterDatabase" localSheetId="1">B!$A$1:$B$2</definedName></definedNames>"#,
            )
        );
    }
}

#[test]
fn a_range_on_a_sheet_whose_name_has_a_character_that_no_sheet_name_may_hold_is_refused() {
    let long = format!("{}:", "a".repeat(31));
    for name in ["A:B", "A[1]", "[1]S", "a/b*?", "[x", &long] {
        let input = workbook_of(name, "Items", PLAIN);
        let expected = refused("sheet_name_invalid", "autoFilter", "character", 2, "/sheet");
        let op = filter(name, r#""A1:B2""#);
        assert_eq!(found_in(&[OPEN, &op, SAVE], Some(&input)), expected);
        // `null` writes no formula, so the name is not checked.
        let op = filter(name, "null");
        let (report, bytes) = run(&[OPEN, &op, SAVE], Some(&input));
        assert_eq!(report["ok"], true, "{name}: {report}");
        let bytes = bytes.unwrap();
        let plain = zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap();
        assert_eq!((&*plain, &*after_sheets(&bytes)), (PLAIN, ""));
    }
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
    ] {
        let input = workbook_of(name, "Items", PLAIN);
        let op = filter(name, r#""A1:B2""#);
        let (report, bytes) = run(&[OPEN, &op, SAVE], Some(&input));
        assert_eq!(report["ok"], true, "{name}: {report}");
        let bytes = bytes.unwrap();
        assert_eq!(
            zip_entry(&bytes, "xl/worksheets/sheet3.xml").unwrap(),
            PLAIN.replace("<sheetData/>", r#"<sheetData/><autoFilter ref="A1:B2"/>"#)
        );
        let formula = format!("{prefix}!$A$1:$B$2");
        assert_eq!(after_sheets(&bytes), one_name(2, &formula));
    }
}

#[test]
fn a_range_is_refused_when_a_table_has_the_defined_name_of_the_filter() {
    let input = workbook_of("Plain", "_xlnm._FilterDatabase", PLAIN);
    let op = filter("Plain", r#""A1:B2""#);
    let hint = "_xlnm._FilterDatabase";
    assert_eq!(
        found_in(&[OPEN, &op, SAVE], Some(&input)),
        refused("defined_name_table", "autoFilter", hint, 2, "")
    );
    let (report, _) = run(&[OPEN, &filter("Plain", "null"), SAVE], Some(&input));
    assert_eq!(report["ok"], true, "{report}");
}

#[test]
fn a_filter_or_its_sort_inside_an_alternate_content_is_refused_for_a_range_and_for_null() {
    let filter_wrapped = concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><autoFilter ref="A1:B2"/></mc:Choice></mc:AlternateContent>"#,
    );
    let sort_wrapped = concat!(
        r#"<autoFilter ref="A1:B2"/>"#,
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Choice Requires="x"><controls/></mc:Choice>"#,
        r#"<mc:Fallback><sortState ref="A1:B2"/></mc:Fallback></mc:AlternateContent>"#,
    );
    for (body, name) in [(filter_wrapped, "autoFilter"), (sort_wrapped, "sortState")] {
        let plain = PLAIN.replace("<sheetData/>", &format!("<sheetData/>{body}"));
        let input = workbook_with(&plain);
        let offset = plain.find("<mc:AlternateContent").unwrap();
        for range in [r#""A1:C3""#, "null"] {
            let op = filter("Plain", range);
            assert_eq!(
                found_in(&[OPEN, &op, SAVE], Some(&input)),
                json!({
                    "code": "xml_schema_invalid",
                    "args": {"offset": offset, "reason": "unexpected_element", "name": name},
                    "location": {"part": "/xl/worksheets/sheet3.xml"},
                }),
                "{name} {range}"
            );
        }
    }
}

#[test]
fn a_sheet_that_is_missing_or_is_not_a_worksheet_is_refused() {
    for range in [r#""A1:B2""#, "null"] {
        let missing = filter("Nope", range);
        let expected = refused("sheet_missing", "autoFilter", "", 2, "/sheet");
        assert_eq!(found(&[OPEN, &missing, SAVE]), expected);
        let chart = filter("Chart", range);
        let expected = refused("not_worksheet", "autoFilter", "", 2, "/sheet");
        assert_eq!(found(&[OPEN, &chart, SAVE]), expected);
    }
    let op = filter("Report", "null");
    let expected = invalid("no_sheet_added", "autoFilter", "addSheet", 2, "/op");
    assert_eq!(found_in(&[CREATE, &op, SAVE], None), expected);
}

#[test]
fn a_filter_is_refused_when_the_workbook_holds_the_most_defined_names() {
    let names: String = (0..65_535)
        .map(|n| format!(r#"<definedName name="n_{n}">1</definedName>"#))
        .collect();
    let input = super::defined_names::book(&names);
    let (on_a, on_b) = (filter("A", r#""A1:B2""#), filter("B", r#""A1:B2""#));
    let expected = refused("defined_names_too_many", "autoFilter", "", 3, "");
    assert_eq!(
        found_in(&[OPEN, &on_a, &on_b, SAVE], Some(&input)),
        expected
    );
    // A range in place of one the sheet has, and `null`, add no name.
    let lines = [OPEN, &on_a, &on_a, &filter("B", "null"), SAVE];
    let (report, _) = run(&lines, Some(&input));
    assert_eq!(report["ok"], true, "{}", report["diagnostics"]);
}

#[test]
fn each_fault_of_the_op_is_at_its_key() {
    let cases = [
        ("", invalid("required", "autoFilter", "range", 2, "")),
        (
            r#","range":1"#,
            invalid("wrong_type", "autoFilter", "a string or null", 2, "/range"),
        ),
        (
            r#","range":["A1:B2"]"#,
            invalid("wrong_type", "autoFilter", "a string or null", 2, "/range"),
        ),
        (
            r#","range":"""#,
            invalid("not_range", "autoFilter", "", 2, "/range"),
        ),
        (
            r#","range":"A1:XFE1""#,
            invalid("not_range", "autoFilter", "", 2, "/range"),
        ),
        (
            r#","range":"Data!A1:B2""#,
            invalid("not_range", "autoFilter", "", 2, "/range"),
        ),
        (
            r#","range":"B2""#,
            invalid("single_cell_range", "autoFilter", "", 2, "/range"),
        ),
        (
            r#","range":"B2:B2""#,
            invalid("single_cell_range", "autoFilter", "", 2, "/range"),
        ),
        (
            r#","range":null,"ref":"A1:B2""#,
            invalid("unknown_key", "autoFilter", "", 2, "/ref"),
        ),
    ];
    for (keys, expected) in cases {
        let op = on_data("autoFilter", keys);
        assert_eq!(found(&[OPEN, &op, SAVE]), expected, "{op}");
    }
    let expected = invalid("required", "autoFilter", "sheet", 2, "");
    let op = r#"{"op":"autoFilter","range":null}"#;
    assert_eq!(found_in(&[OPEN, op, SAVE], Some(&workbook())), expected);
}
