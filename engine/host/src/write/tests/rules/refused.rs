//! The data validations the engine refuses after the op is read: its bounds,
//! its formulas and its range.

use super::removed::{holding, part};
use super::{ADD, CREATE, OPEN, SAVE, assert_report, created, report};
use serde_json::json;

/// The data validation of `A1:A5` of the sheet `S` with the keys `keys`.
fn dv(keys: &str) -> String {
    format!(r#"{{"op":"dataValidation","sheet":"S","range":"A1:A5",{keys}}}"#)
}

/// What an `op_invalid` of the third line reports.
fn invalid(reason: &str, hint: &str, pointer: &str) -> serde_json::Value {
    json!({"ok": false, "diagnostics": [{
        "code": "op_invalid",
        "args": {"reason": reason, "op": "dataValidation", "hint": hint},
        "location": {"line": 3, "pointer": pointer},
    }]})
}

#[test]
fn a_formula_the_rule_cannot_hold_is_reported_at_the_formula() {
    let cases = [
        ("=1", "formula_leading_equals", ""),
        ("1+'abc", "formula_malformed", ""),
        ("", "formula_malformed", ""),
        ("  ", "formula_malformed", ""),
        ("!A1", "formula_malformed", ""),
        ("ENCODEURL(A1)", "formula_prefix_unknown", "ENCODEURL"),
        ("SUM (A1)", "formula_space_before_paren", "SUM("),
        (
            "LAMBDA([x],y,x)(1,2)",
            "formula_required_after_optional",
            "Y",
        ),
        ("A1#", "formula_spill_operator", "ANCHORARRAY"),
        ("@A1", "formula_implicit_intersection", "SINGLE"),
        ("[1]Sheet1!A1", "formula_other_workbook", ""),
        ("SUM(Sheet1:Sheet3!A1)", "formula_3d_reference", ""),
        ("SUM(Table1[a])", "formula_structured_reference", ""),
        ("SUM({1,2})", "formula_array_constant", ""),
        ("A1,B1", "formula_union_operator", ""),
        ("A1 B1", "formula_intersection_operator", ""),
        ("LET(x,Lists!A1,x>0)", "formula_lambda_parameter", ""),
        ("Lists!A1+A1:B2:C3", "formula_range_operator", ""),
        ("Lists!A1:A2", "formula_other_sheet_range", "a defined name"),
        ("SUM(Items:'Lists'!A1)", "formula_range_operator", ""),
        ("Lists!SUM(A1", "formula_malformed", ""),
    ];
    for (formula, reason, hint) in cases {
        let op = dv(&format!(r#""type":"custom","formula":"{formula}""#));
        assert_eq!(created(&op), invalid(reason, hint, "/formula"), "{formula}");
    }
    let list = dv(r#""type":"list","formula":"Lists!Items+A1""#);
    assert_eq!(
        created(&list),
        invalid("formula_list_not_reference", "a defined name", "/formula")
    );
}

#[test]
fn a_formula_past_8192_code_units_is_reported_with_the_most() {
    let formula = format!("{}1", "1+".repeat(4096));
    let op = dv(&format!(r#""type":"custom","formula":"{formula}""#));
    assert_eq!(
        created(&op),
        report(
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"formula_too_long","op":"dataValidation","hint":"","max":8192},"location":{"line":3,"pointer":"/formula"}}]}"#
        )
    );
}

#[test]
fn a_formula_of_a_bound_is_reported_at_the_formula_of_that_bound() {
    let bad = r#"{"formula":"=1"}"#;
    let cases = [
        (
            format!(r#""operator":"between","min":{bad},"max":2"#),
            "/min/formula",
        ),
        (
            format!(r#""operator":"notBetween","min":1,"max":{bad}"#),
            "/max/formula",
        ),
        (
            format!(r#""operator":"equal","value":{bad}"#),
            "/value/formula",
        ),
    ];
    for (keys, pointer) in cases {
        let op = dv(&format!(r#""type":"whole",{keys}"#));
        assert_eq!(
            created(&op),
            invalid("formula_leading_equals", "", pointer),
            "{keys}"
        );
    }
}

#[test]
fn a_minimum_above_the_maximum_is_reported_at_max() {
    let cases = [
        r#""type":"whole","operator":"between","min":2,"max":1"#,
        r#""type":"decimal","operator":"notBetween","min":1.5,"max":1"#,
        r#""type":"date","operator":"between","min":{"datetime":"2026-01-01T00:01"},"max":{"date":"2026-01-01"}"#,
        r#""type":"time","operator":"between","min":{"time":"06:00"},"max":{"time":"05:59"}"#,
        r#""type":"textLength","operator":"between","min":2,"max":1"#,
    ];
    for keys in cases {
        assert_eq!(
            created(&dv(keys)),
            invalid("min_after_max", "", "/max"),
            "{keys}"
        );
    }
}

#[test]
fn a_date_with_no_serial_number_is_refused_at_its_tag() {
    let early = r#"{"date":"1800-01-01"}"#;
    let cases = [
        (
            format!(r#""operator":"between","min":{early},"max":{{"date":"2026-01-01"}}"#),
            "/min/date",
        ),
        (
            r#""operator":"between","min":{"date":"2026-01-01"},"max":{"datetime":"1800-01-01T00:00"}"#.to_owned(),
            "/max/datetime",
        ),
        (format!(r#""operator":"equal","value":{early}"#), "/value/date"),
    ];
    for (keys, pointer) in cases {
        let op = dv(&format!(r#""type":"date",{keys}"#));
        let expected = json!({"ok": false, "diagnostics": [{
            "code": "op_refused",
            "args": {"reason": "date_out_of_range", "op": "dataValidation", "hint": ""},
            "location": {"line": 3, "pointer": pointer},
        }]});
        assert_eq!(created(&op), expected, "{keys}");
    }
}

#[test]
fn an_integer_past_2_to_the_53_is_reported_at_the_number() {
    let cases = [
        (
            r#""type":"whole","operator":"equal","value":9007199254740993"#,
            "/value",
        ),
        (
            r#""type":"whole","operator":"equal","value":-9007199254740993"#,
            "/value",
        ),
        (
            r#""type":"whole","operator":"equal","value":18446744073709551615"#,
            "/value",
        ),
        (
            r#""type":"decimal","operator":"between","min":9007199254740993,"max":1"#,
            "/min",
        ),
        (
            r#""type":"textLength","operator":"equal","value":{"number":9007199254740993}"#,
            "/value/number",
        ),
    ];
    for (keys, pointer) in cases {
        assert_eq!(
            created(&dv(keys)),
            invalid("inexact_integer", "", pointer),
            "{keys}"
        );
    }
    let cf = r#"{"op":"conditionalFormat","sheet":"S","range":"A1","rule":"cellIs","operator":"equal","value":9007199254740993,"style":"Red"}"#;
    let point = r##"{"op":"conditionalFormat","sheet":"S","range":"A1","rule":"colorScale","points":[{"type":"number","value":9007199254740993,"color":"#000000"},{"type":"max","color":"#000000"}]}"##;
    for (op, pointer) in [(cf, "/value"), (point, "/points/0/value")] {
        let expected = json!({"ok": false, "diagnostics": [{
            "code": "op_invalid",
            "args": {"reason": "inexact_integer", "op": "conditionalFormat", "hint": ""},
            "location": {"line": 3, "pointer": pointer},
        }]});
        assert_eq!(created(op), expected, "{op}");
    }
}

#[test]
fn a_whole_or_text_length_bound_past_the_64_bit_range_is_wrong_type() {
    let whole = "an integer or {\"formula\"}";
    let length = "an integer of 0 or more or {\"formula\"}";
    let cases = [
        ("whole", "18446744073709551616", "wrong_type", whole),
        ("whole", "-9223372036854775809", "wrong_type", whole),
        ("textLength", "18446744073709551616", "wrong_type", length),
        ("textLength", "-9223372036854775809", "wrong_type", length),
        (
            "textLength",
            "-9007199254740993",
            "out_of_range",
            "0 or more",
        ),
    ];
    for (kind, value, reason, hint) in cases {
        let op = dv(&format!(
            r#""type":"{kind}","operator":"equal","value":{value}"#
        ));
        assert_eq!(
            created(&op),
            invalid(reason, hint, "/value"),
            "{kind} {value}"
        );
    }
}

#[test]
fn a_formula_that_names_a_sheet_is_refused_for_a_sheet_the_workbook_had_too() {
    let cases = [
        ("SUM(Items:'Lists'!A1)", "formula_range_operator"),
        ("Lists!SUM(A1", "formula_malformed"),
    ];
    for (formula, reason) in cases {
        let op = format!(
            r#"{{"op":"dataValidation","sheet":"Data","range":"A1","type":"custom","formula":"{formula}"}}"#
        );
        let input = holding(&part(&[], &[]));
        let expected = json!({"ok": false, "diagnostics": [{
            "code": "op_invalid",
            "args": {"reason": reason, "op": "dataValidation", "hint": ""},
            "location": {"line": 2, "pointer": "/formula"},
        }]});
        assert_eq!(
            super::found(&[OPEN, &op, SAVE], Some(&input)),
            expected,
            "{formula}"
        );
    }
}

#[test]
fn a_date_or_time_that_is_not_written_as_one_is_reported_with_the_form() {
    let cases = [
        (
            r#""type":"date","operator":"equal","value":{"date":"2026-13-01"}"#,
            "YYYY-MM-DD",
            "/value/date",
        ),
        (
            r#""type":"time","operator":"equal","value":{"time":"24:00"}"#,
            "hh:mm:ss",
            "/value/time",
        ),
        (
            r#""type":"date","operator":"equal","value":{"datetime":"2026-01-01 00:00"}"#,
            "YYYY-MM-DDThh:mm:ss",
            "/value/datetime",
        ),
    ];
    for (keys, hint, pointer) in cases {
        assert_eq!(
            created(&dv(keys)),
            invalid("value_text_invalid", hint, pointer),
            "{keys}"
        );
    }
}

#[test]
fn a_rule_that_shares_a_cell_with_a_rule_of_the_sheet_is_refused_with_that_rules_range() {
    let custom = |sheet: &str, range: &str, formula: &str| {
        format!(
            r#"{{"op":"dataValidation","sheet":"{sheet}","range":"{range}","type":"custom","formula":"{formula}"}}"#
        )
    };
    let refused = |line: u64, hint: &str| {
        json!({"ok": false, "diagnostics": [{
            "code": "op_refused",
            "args": {"reason": "data_validation_overlap", "op": "dataValidation", "hint": hint},
            "location": {"line": line, "pointer": "/range"},
        }]})
    };
    // Against a rule added before, of the same list and of the other list.
    for (first, second) in [("1", "1"), ("Lists!A1", "1"), ("1", "Lists!A1")] {
        let ops = [custom("S", "C3", first), custom("S", "B2:D4", second)];
        let lines = [CREATE, ADD, &ops[0], &ops[1], SAVE];
        assert_eq!(super::found(&lines, None), refused(4, "C3:C3"), "{first}");
    }
    let had = r#"<dataValidation sqref="A2:A5"/>"#;
    let input = holding(&part(&[had], &[]));
    let op = custom("Data", "A5:B9", "1");
    assert_eq!(
        super::found(&[OPEN, &op, SAVE], Some(&input)),
        refused(2, "A2:A5")
    );
    let (first, second) = (custom("Data", "C1:C2", "1"), custom("Data", "C2", "1"));
    assert_eq!(
        super::found(&[OPEN, &first, &second, SAVE], Some(&input)),
        refused(3, "C1:C2")
    );
    assert_report(
        &[OPEN, &first, &custom("Data", "C3", "1"), SAVE],
        Some(&input),
        r#"{"ok":true,"diagnostics":[]}"#,
    );
}
