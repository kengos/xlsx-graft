//! Sessions that hold data validations and conditional formats: a created
//! and an opened workbook are written as they are without the ops, and the
//! ops that a sheet cannot take are refused.

use super::{ADD, CREATE, OPEN, SAVE, found, report, run, workbook};

const MODIFIED: &str = r#"{"op":"save","properties":{"modified":"2027-03-04T05:06:07Z"}}"#;
const STYLES: [&str; 3] = [
    r#"{"op":"style","name":"Red","font":{"bold":true}}"#,
    r#"{"op":"style","name":"Grey"}"#,
    r#"{"op":"style","name":"Bold","font":{"bold":true}}"#,
];

/// Ten ops, one or more of each kind of rule, for the sheet `sheet`.
fn examples(sheet: &str) -> Vec<String> {
    let lines = [
        r#"{"op":"dataValidation","sheet":"@","range":"C2:C500","type":"list","values":["Open","Shipped","Closed"],"alert":{"message":"Pick a status"}}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"D2:D500","type":"list","formula":"Lists!$A$1:$A$20"}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"E2:E500","type":"date","operator":"between","min":{"date":"2026-01-01"},"max":{"date":"2026-12-31"},"prompt":{"message":"Order date (2026)"}}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"F2:F500","type":"whole","operator":"between","min":1,"max":{"formula":"Settings!$B$1"}}"#,
        r#"{"op":"conditionalFormat","sheet":"@","range":"G2:G500","rule":"cellIs","operator":"greaterThan","value":1000,"style":"Red"}"#,
        r#"{"op":"conditionalFormat","sheet":"@","range":"A2:H500","rule":"expression","formula":"$H2=\"Closed\"","style":"Grey"}"#,
        r##"{"op":"conditionalFormat","sheet":"@","range":"I2:I500","rule":"colorScale","points":[{"type":"min","color":"#F8696B"},{"type":"percentile","value":50,"color":"#FFEB84"},{"type":"max","color":"#63BE7B"}]}"##,
        r##"{"op":"conditionalFormat","sheet":"@","range":"J2:J500","rule":"dataBar","color":"#638EC6"}"##,
        r#"{"op":"conditionalFormat","sheet":"@","range":"K2:K500","rule":"top","rank":10,"percent":true,"style":"Bold"}"#,
        r#"{"op":"conditionalFormat","sheet":"@","range":"L2:L500","rule":"containsText","text":"urgent","style":"Red"}"#,
    ];
    lines.iter().map(|line| line.replace('@', sheet)).collect()
}

#[test]
fn a_created_workbook_with_rules_is_the_workbook_without_them() {
    let ops = examples("S");
    let mut with: Vec<&str> = vec![CREATE, ADD];
    with.extend(STYLES);
    with.extend(ops.iter().map(String::as_str));
    with.push(SAVE);
    let (report, bytes) = run(&with, None);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report}");
    let mut without: Vec<&str> = vec![CREATE, ADD];
    without.extend(STYLES);
    without.push(SAVE);
    let (_, expected) = run(&without, None);
    assert_eq!(bytes, expected);
}

#[test]
fn an_opened_workbook_with_rules_is_the_workbook_without_them() {
    let input = workbook();
    let ops = examples("Data");
    let removes = [
        r#"{"op":"removeDataValidation","sheet":"Data","range":"A1:B2"}"#,
        r#"{"op":"removeConditionalFormat","sheet":"data","range":"C3"}"#,
    ];
    let mut with: Vec<&str> = vec![OPEN];
    with.extend(STYLES);
    with.extend(ops.iter().map(String::as_str));
    with.extend(removes);
    with.push(MODIFIED);
    let (report, bytes) = run(&with, Some(&input));
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report}");
    let mut without: Vec<&str> = vec![OPEN];
    without.extend(STYLES);
    without.push(MODIFIED);
    let (_, expected) = run(&without, Some(&input));
    assert_eq!(bytes, expected);
}

#[test]
fn a_rule_op_is_applied_to_a_sheet_added_in_an_opened_workbook_too() {
    let add = r#"{"op":"addSheet","name":"New"}"#;
    let ops = examples("New");
    let mut with: Vec<&str> = vec![OPEN, add];
    with.extend(STYLES);
    with.extend(ops.iter().map(String::as_str));
    with.push(MODIFIED);
    let (report, bytes) = run(&with, Some(&workbook()));
    assert_eq!(report["ok"], true, "{report}");
    let mut without: Vec<&str> = vec![OPEN, add];
    without.extend(STYLES);
    without.push(MODIFIED);
    assert_eq!(bytes, run(&without, Some(&workbook())).1);
}

#[test]
fn a_remove_op_for_a_sheet_the_session_added_is_refused() {
    let cases = [
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":"A1:B2"}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"remove_data_validation_on_added_sheet","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/op"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"s","range":"A1"}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"remove_conditional_format_on_added_sheet","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/op"}}]}"#,
        ),
    ];
    for (op, expected) in cases {
        assert_eq!(
            found(&[CREATE, ADD, op, SAVE], None),
            report(expected),
            "{op}"
        );
    }
    let add = r#"{"op":"addSheet","name":"S"}"#;
    let op = r#"{"op":"removeDataValidation","sheet":"S","range":"A1:B2"}"#;
    let expected = r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"remove_data_validation_on_added_sheet","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/op"}}]}"#;
    assert_eq!(
        found(&[OPEN, add, op, SAVE], Some(&workbook())),
        report(expected)
    );
}

#[test]
fn a_rule_op_for_a_sheet_the_workbook_lacks_or_a_sheet_that_is_not_a_worksheet_is_refused() {
    // Each op, its keys after `sheet` and `range`, and the report of the op on
    // a sheet the workbook lacks (line 2), on a chartsheet (line 2) and, in a
    // created workbook, on a sheet it lacks (line 3).
    let ops = [
        (
            "dataValidation",
            r#","type":"custom","formula":"1""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"dataValidation","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"not_worksheet","op":"dataValidation","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            "conditionalFormat",
            r#","rule":"uniqueValues","style":"Red""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"conditionalFormat","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"not_worksheet","op":"conditionalFormat","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            "removeDataValidation",
            "",
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"removeDataValidation","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"not_worksheet","op":"removeDataValidation","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            "removeConditionalFormat",
            "",
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"removeConditionalFormat","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"not_worksheet","op":"removeConditionalFormat","hint":""},"location":{"line":2,"pointer":"/sheet"}}]}"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"sheet_missing","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
    ];
    let input = workbook();
    for (op, keys, missing, chart, created) in ops {
        let on =
            |sheet: &str| format!(r#"{{"op":"{op}","sheet":"{sheet}","range":"A1:B2"{keys}}}"#);
        let found_missing = found(&[OPEN, &on("Nowhere"), SAVE], Some(&input));
        assert_eq!(found_missing, report(missing), "{op}");
        let found_chart = found(&[OPEN, &on("Chart"), SAVE], Some(&input));
        assert_eq!(found_chart, report(chart), "{op}");
        let found_created = found(&[CREATE, ADD, &on("Nowhere"), SAVE], None);
        assert_eq!(found_created, report(created), "{op}");
    }
}

#[test]
fn an_op_that_is_not_valid_is_reported_before_its_sheet_is_looked_up() {
    let op = r#"{"op":"dataValidation","sheet":"Nowhere","range":"A1","type":"list"}"#;
    let expected = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"values"},"location":{"line":3,"pointer":""}}]}"#;
    assert_eq!(found(&[CREATE, ADD, op, SAVE], None), report(expected));
}
