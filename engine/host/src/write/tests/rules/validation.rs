//! The faults of a `dataValidation` op, in the order the engine checks the
//! keys: the keys the op does not take, `sheet` and `range`, `type`, the keys
//! the `type` does not take, the operator and the bounds or the list or the
//! formula, `allowBlank` and `dropdown`, `prompt` and `alert`.

use super::{ADD, CREATE, SAVE, assert_faults, created, report, run};

/// The op with `keys` after `sheet` and `range`.
fn dv(keys: &str) -> String {
    format!(r#"{{"op":"dataValidation","sheet":"S","range":"A1:A5"{keys}}}"#)
}

/// The op `keys` make, and the report of the session it is expected to give.
fn fault(keys: &str, expected: &'static str) -> (String, &'static str) {
    (dv(keys), expected)
}

/// Whether the op `op`, the third line of a created workbook, is accepted.
fn accepted(op: &str) -> bool {
    run(&[CREATE, ADD, op, SAVE], None).0["ok"] == true
}

#[test]
fn the_keys_the_op_does_not_take_are_reported_first_by_the_first_in_byte_order() {
    let cases = [
        fault(
            r#","type":"list","values":["a"],"zzz":1,"bogus":2"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/bogus"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a"],"allow_blank":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":"allowBlank"},"location":{"line":3,"pointer":"/allow_blank"}}]}"#,
        ),
        (
            r#"{"op":"dataValidation","bogus":1}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/bogus"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn the_sheet_and_the_range_are_needed_and_the_range_is_one_range_or_one_cell() {
    let cases = [
        (
            r#"{"op":"dataValidation","range":"A1","type":"custom","formula":"1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"sheet"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"dataValidation","sheet":"S","type":"custom","formula":"1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"range"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"dataValidation","sheet":1,"range":"A1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            r#"{"op":"dataValidation","sheet":"S","range":1}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for range in ["A:A", "A1:B2 D1:E2", "x", "", "A1:", "1:1"] {
        let op = format!(
            r#"{{"op":"dataValidation","sheet":"S","range":"{range}","type":"custom","formula":"1"}}"#
        );
        assert_eq!(
            created(&op),
            report(
                r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#
            ),
            "{range}"
        );
    }
    for range in ["A1:B2", "C3", "B2:A1"] {
        let op = format!(
            r#"{{"op":"dataValidation","sheet":"S","range":"{range}","type":"custom","formula":"1"}}"#
        );
        assert!(accepted(&op), "{range}");
    }
}

#[test]
fn the_type_is_needed_and_is_one_of_the_seven() {
    let cases = [
        fault(
            "",
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"type"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/type"}}]}"#,
        ),
        fault(
            r#","type":"anything""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/type"}}]}"#,
        ),
        fault(
            r#","type":"text_length""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"dataValidation","hint":"textLength"},"location":{"line":3,"pointer":"/type"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn a_key_the_type_does_not_take_is_reported_with_the_types_that_take_it() {
    let cases = [
        fault(
            r#","type":"list","operator":"equal","values":["a"]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"whole, decimal, date, time, textLength"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            r#","type":"custom","formula":"1","min":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"whole, decimal, date, time, textLength"},"location":{"line":3,"pointer":"/min"}}]}"#,
        ),
        fault(
            r#","type":"custom","formula":"1","max":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"whole, decimal, date, time, textLength"},"location":{"line":3,"pointer":"/max"}}]}"#,
        ),
        fault(
            r#","type":"custom","formula":"1","value":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"whole, decimal, date, time, textLength"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"equal","value":1,"values":["a"]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"list"},"location":{"line":3,"pointer":"/values"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"equal","value":1,"formula":"1""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"list, custom"},"location":{"line":3,"pointer":"/formula"}}]}"#,
        ),
        fault(
            r#","type":"date","operator":"equal","value":{"date":"2026-01-01"},"dropdown":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"list"},"location":{"line":3,"pointer":"/dropdown"}}]}"#,
        ),
        fault(
            r#","type":"custom","formula":"1","dropdown":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"list"},"location":{"line":3,"pointer":"/dropdown"}}]}"#,
        ),
        // The first of the keys in byte order: `dropdown` is before `values`.
        fault(
            r#","type":"time","values":["a"],"dropdown":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"list"},"location":{"line":3,"pointer":"/dropdown"}}]}"#,
        ),
        // A key the type does not take is reported before a key it lacks.
        fault(
            r#","type":"list","operator":"equal""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"whole, decimal, date, time, textLength"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn a_compared_type_needs_an_operator_and_the_bounds_the_operator_takes() {
    let cases = [
        fault(
            r#","type":"whole""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"operator"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"is""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"greater_than","value":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"dataValidation","hint":"greaterThan"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"between","max":2"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"min"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"notBetween","min":2"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"max"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"equal""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"value"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"between","min":1,"max":2,"value":3"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"equal, notEqual, lessThan, lessThanOrEqual, greaterThan, greaterThanOrEqual"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            r#","type":"whole","operator":"equal","value":1,"min":0"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"between, notBetween"},"location":{"line":3,"pointer":"/min"}}]}"#,
        ),
        // The first in byte order of `max` and `min`.
        fault(
            r#","type":"whole","operator":"lessThan","value":1,"min":0,"max":3"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"between, notBetween"},"location":{"line":3,"pointer":"/max"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    // Every operator but the two of two bounds takes one `value`.
    for operator in [
        "equal",
        "notEqual",
        "lessThan",
        "lessThanOrEqual",
        "greaterThan",
        "greaterThanOrEqual",
    ] {
        let keys = format!(r#","type":"whole","operator":"{operator}","min":0,"value":1"#);
        let expected = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"between, notBetween"},"location":{"line":3,"pointer":"/min"}}]}"#;
        assert_eq!(created(&dv(&keys)), report(expected), "{operator}");
        let keys = format!(r#","type":"whole","operator":"{operator}","value":1"#);
        assert!(accepted(&dv(&keys)), "{operator}");
    }
}

#[test]
fn the_bound_of_each_type_is_a_form_that_type_takes() {
    let on =
        |kind: &str, bound: &str| format!(r#","type":"{kind}","operator":"equal","value":{bound}"#);
    let cases = [
        fault(
            &on("whole", "1.5"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", "2.0"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", r#""1""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", "true"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", "null"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"date":"2026-01-01"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", "{}"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"number":1.5}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer"},"location":{"line":3,"pointer":"/value/number"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"formula":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/value/formula"}}]}"#,
        ),
        fault(
            &on("decimal", r#""1""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("decimal", r#"{"string":"a"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("decimal", r#"{"number":"1"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a number"},"location":{"line":3,"pointer":"/value/number"}}]}"#,
        ),
        fault(
            &on("textLength", "1.5"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an integer of 0 or more or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("textLength", "-1"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"0 or more"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("textLength", r#"{"number":-1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"0 or more"},"location":{"line":3,"pointer":"/value/number"}}]}"#,
        ),
        fault(
            &on("date", "45000"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"{\"date\"}, {\"datetime\"} or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("date", r#"{"time":"01:00"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"{\"date\"}, {\"datetime\"} or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("date", r#"{"number":45000}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"{\"date\"}, {\"datetime\"} or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("date", r#"{"date":5}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/value/date"}}]}"#,
        ),
        fault(
            &on("time", r#"{"datetime":"2026-01-01T01:00"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"{\"time\"} or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("time", "0.5"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"{\"time\"} or {\"formula\"}"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("time", r#"{"time":true}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/value/time"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"date":"2026-01-01","number":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"tags_too_many","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"bogus":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/value/bogus"}}]}"#,
        ),
        fault(
            &on("whole", r#"{"Number":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/value/Number"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    let accepted_forms = [
        on("whole", "1"),
        on("whole", "-5"),
        on("whole", r#"{"number":3}"#),
        on("whole", r#"{"formula":"Settings!$B$1"}"#),
        on("decimal", "1.5"),
        on("decimal", r#"{"number":1e3}"#),
        on("textLength", "0"),
        on("date", r#"{"date":"2026-01-01"}"#),
        on("date", r#"{"datetime":"2026-01-01T01:00:00"}"#),
        on("date", r#"{"formula":"TODAY()"}"#),
        on("time", r#"{"time":"01:00"}"#),
        on("time", r#"{"formula":"NOW()"}"#),
    ];
    for keys in accepted_forms {
        assert!(accepted(&dv(&keys)), "{keys}");
    }
}

#[test]
fn the_two_bounds_are_checked_in_the_order_min_then_max() {
    let between = |min: &str, max: &str| {
        format!(r#","type":"decimal","operator":"between","min":{min},"max":{max}"#)
    };
    let cases = [
        fault(
            &between("1", r#""x""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/max"}}]}"#,
        ),
        fault(
            &between(r#""x""#, r#""y""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/min"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    assert!(accepted(&dv(&between("1", "2"))));
}

#[test]
fn a_list_is_values_or_a_formula_and_each_value_is_one_value_of_the_dropdown() {
    let cases = [
        fault(
            r#","type":"list""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"values"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a"],"formula":"A1:A2""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"formula"},"location":{"line":3,"pointer":"/values"}}]}"#,
        ),
        fault(
            r#","type":"list","values":"a""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an array"},"location":{"line":3,"pointer":"/values"}}]}"#,
        ),
        fault(
            r#","type":"list","values":[]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 or more values"},"location":{"line":3,"pointer":"/values"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a",1]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/values/1"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a",""]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"list_value_empty","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/values/1"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a","b,c"]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"list_value_comma","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/values/1"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a,b",""]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"list_value_comma","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/values/0"}}]}"#,
        ),
        fault(
            r#","type":"list","formula":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/formula"}}]}"#,
        ),
        fault(
            r#","type":"custom""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"formula"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","type":"custom","formula":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/formula"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for keys in [
        r#","type":"list","values":["a","b"],"dropdown":false"#,
        r#","type":"list","formula":"Lists!$A$1:$A$20""#,
        r#","type":"custom","formula":"A1>0""#,
    ] {
        assert!(accepted(&dv(keys)), "{keys}");
    }
}

#[test]
fn the_values_of_a_list_joined_by_commas_are_at_most_255_utf_16_code_units() {
    let list = |values: &[String]| {
        let json = serde_json::to_string(values).unwrap();
        dv(&format!(r#","type":"list","values":{json}"#))
    };
    let many = |length: usize| "a".repeat(length);
    let too_long = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"list_too_long","op":"dataValidation","hint":"","max":255},"location":{"line":3,"pointer":"/values"}}]}"#;
    // 127, the comma and 127 are 255 code units; one more is 256.
    assert!(accepted(&list(&[many(127), many(127)])));
    assert_eq!(created(&list(&[many(127), many(128)])), report(too_long));
    // One value of 255 is allowed, 256 is not.
    assert!(accepted(&list(&[many(255)])));
    assert_eq!(created(&list(&[many(256)])), report(too_long));
    // A character outside the Basic Multilingual Plane is two code units.
    assert_eq!(created(&list(&["\u{1F600}".repeat(128)])), report(too_long));
    assert!(accepted(&list(&[format!("{}a", "\u{1F600}".repeat(127))])));
}

#[test]
fn allow_blank_and_dropdown_are_booleans() {
    let cases = [
        fault(
            r#","type":"custom","formula":"1","allowBlank":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/allowBlank"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a"],"dropdown":"yes""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/dropdown"}}]}"#,
        ),
        // The two booleans are read in byte order of their keys: `allowBlank`
        // before `dropdown`, whichever the op writes first.
        fault(
            r#","type":"list","values":["a"],"allowBlank":1,"dropdown":"yes""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/allowBlank"}}]}"#,
        ),
        fault(
            r#","type":"list","values":["a"],"dropdown":"yes","allowBlank":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/allowBlank"}}]}"#,
        ),
        // `dropdown` is read before `prompt`.
        fault(
            r#","type":"list","values":["a"],"dropdown":"yes","prompt":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/dropdown"}}]}"#,
        ),
        // `allowBlank` is read before `prompt`.
        fault(
            r#","type":"custom","formula":"1","allowBlank":1,"prompt":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/allowBlank"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn the_prompt_has_a_title_of_1_to_32_and_a_message_of_1_to_255_code_units() {
    let on = |prompt: &str| format!(r#","type":"custom","formula":"1","prompt":{prompt}"#);
    let title = format!(r#"{{"title":"{}","message":"m"}}"#, "t".repeat(33));
    let message = format!(r#"{{"message":"{}"}}"#, "m".repeat(256));
    let cases = [
        fault(
            &on("1"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an object"},"location":{"line":3,"pointer":"/prompt"}}]}"#,
        ),
        fault(
            &on(r#"{"message":"m","bogus":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/prompt/bogus"}}]}"#,
        ),
        fault(
            &on(r#"{"title":"t"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"message"},"location":{"line":3,"pointer":"/prompt"}}]}"#,
        ),
        fault(
            &on("{}"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"dataValidation","hint":"message"},"location":{"line":3,"pointer":"/prompt"}}]}"#,
        ),
        fault(
            &on(r#"{"title":1,"message":"m"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/prompt/title"}}]}"#,
        ),
        fault(
            &on(r#"{"message":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/prompt/message"}}]}"#,
        ),
        fault(
            &on(r#"{"title":"","message":"m"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/prompt/title"}}]}"#,
        ),
        fault(
            &on(&title),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/prompt/title"}}]}"#,
        ),
        fault(
            &on(r#"{"message":""}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 255"},"location":{"line":3,"pointer":"/prompt/message"}}]}"#,
        ),
        fault(
            &on(&message),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 255"},"location":{"line":3,"pointer":"/prompt/message"}}]}"#,
        ),
        // The title is read before the `message`, which the prompt lacks.
        fault(
            &on(r#"{"title":""}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/prompt/title"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    let longest = format!(
        r#"{{"title":"{}","message":"{}"}}"#,
        "t".repeat(32),
        "m".repeat(255)
    );
    assert!(accepted(&dv(&on(&longest))));
}

#[test]
fn the_title_and_the_message_of_a_prompt_are_counted_in_utf_16_code_units() {
    let on = |prompt: &str| {
        dv(&format!(
            r#","type":"custom","formula":"1","prompt":{prompt}"#
        ))
    };
    let emoji = "\u{1F600}";
    let title = |text: String| on(&format!(r#"{{"title":"{text}","message":"m"}}"#));
    let message = |text: String| on(&format!(r#"{{"message":"{text}"}}"#));
    for op in [
        // 32 code units: 16 characters of 2 code units each, and 32 characters of 3 bytes each in UTF-8.
        title(emoji.repeat(16)),
        title("あ".repeat(32)),
        // 255 code units.
        message(format!("{}a", emoji.repeat(127))),
        message("あ".repeat(255)),
    ] {
        assert!(accepted(&op), "{op}");
    }
    let title_expected = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/prompt/title"}}]}"#;
    let message_expected = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 255"},"location":{"line":3,"pointer":"/prompt/message"}}]}"#;
    for (op, expected) in [
        // 33 code units, 17 characters.
        (title(format!("{}a", emoji.repeat(16))), title_expected),
        (title("あ".repeat(33)), title_expected),
        // 256 code units, 129 characters.
        (
            message(format!("{}ab", emoji.repeat(127))),
            message_expected,
        ),
        (message("あ".repeat(256)), message_expected),
    ] {
        assert_eq!(created(&op), report(expected), "{op}");
    }
}

#[test]
fn the_alert_has_a_style_a_title_and_a_message_and_show_false_takes_none_of_them() {
    let on = |alert: &str| format!(r#","type":"custom","formula":"1","alert":{alert}"#);
    let title = format!(r#"{{"title":"{}"}}"#, "t".repeat(33));
    let message = format!(r#"{{"message":"{}"}}"#, "m".repeat(225));
    let cases = [
        fault(
            &on("true"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an object"},"location":{"line":3,"pointer":"/alert"}}]}"#,
        ),
        fault(
            &on(r#"{"bogus":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/alert/bogus"}}]}"#,
        ),
        fault(
            &on(r#"{"show":"no"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a boolean"},"location":{"line":3,"pointer":"/alert/show"}}]}"#,
        ),
        fault(
            &on(r#"{"show":false,"title":"t"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"show"},"location":{"line":3,"pointer":"/alert/title"}}]}"#,
        ),
        fault(
            &on(r#"{"show":false,"message":"m"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"show"},"location":{"line":3,"pointer":"/alert/message"}}]}"#,
        ),
        fault(
            &on(r#"{"show":false,"style":"stop"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"show"},"location":{"line":3,"pointer":"/alert/style"}}]}"#,
        ),
        // The first in byte order of `style` and `title`.
        fault(
            &on(r#"{"show":false,"title":"t","style":"stop"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"dataValidation","hint":"show"},"location":{"line":3,"pointer":"/alert/style"}}]}"#,
        ),
        fault(
            &on(r#"{"style":1}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"a string"},"location":{"line":3,"pointer":"/alert/style"}}]}"#,
        ),
        fault(
            &on(r#"{"style":"error"}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"dataValidation","hint":""},"location":{"line":3,"pointer":"/alert/style"}}]}"#,
        ),
        fault(
            &on(r#"{"title":""}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/alert/title"}}]}"#,
        ),
        fault(
            &on(&title),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 32"},"location":{"line":3,"pointer":"/alert/title"}}]}"#,
        ),
        fault(
            &on(r#"{"message":""}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 224"},"location":{"line":3,"pointer":"/alert/message"}}]}"#,
        ),
        fault(
            &on(&message),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"dataValidation","hint":"1 to 224"},"location":{"line":3,"pointer":"/alert/message"}}]}"#,
        ),
        // The prompt is read before the alert.
        fault(
            r#","type":"custom","formula":"1","alert":1,"prompt":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"dataValidation","hint":"an object"},"location":{"line":3,"pointer":"/prompt"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for alert in [
        r#"{"show":false}"#,
        r#"{"show":true,"style":"warning","title":"t","message":"m"}"#,
        r#"{"style":"information"}"#,
    ] {
        assert!(accepted(&dv(&on(alert))), "{alert}");
    }
    let longest = format!(r#"{{"message":"{}"}}"#, "m".repeat(224));
    assert!(accepted(&dv(&on(&longest))));
}
