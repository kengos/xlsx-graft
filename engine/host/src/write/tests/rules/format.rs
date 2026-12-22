//! The faults of a `conditionalFormat` op, in the order the engine checks
//! the keys: the keys the op does not take, `sheet` and `range`, `rule`, the
//! keys the `rule` does not take, what the `rule` needs (its operator and
//! bounds, formula, text, rank, average, period, icon set, points and color),
//! then `style`, `stopIfTrue`, `reverse` and `showValue`.

use super::{ADD, CREATE, SAVE, assert_faults, created, report, run};

/// The op with `keys` after `sheet` and `range`.
fn cf(keys: &str) -> String {
    format!(r#"{{"op":"conditionalFormat","sheet":"S","range":"A1:A5"{keys}}}"#)
}

/// The op `keys` make, and the report of the session it is expected to give.
fn fault(keys: &str, expected: &'static str) -> (String, &'static str) {
    (cf(keys), expected)
}

/// Whether the op `keys` make, the third line of a created workbook, is
/// accepted.
fn accepted(keys: &str) -> bool {
    run(&[CREATE, ADD, &cf(keys), SAVE], None).0["ok"] == true
}

#[test]
fn the_keys_of_the_op_the_sheet_the_range_and_the_rule_are_checked_first() {
    let cases = [
        fault(
            r#","rule":"duplicateValues","style":"Red","bogus":1,"zzz":2"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/bogus"}}]}"#,
        ),
        fault(
            r#","rule":"duplicateValues","style":"Red","stop_if_true":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"conditionalFormat","hint":"stopIfTrue"},"location":{"line":3,"pointer":"/stop_if_true"}}]}"#,
        ),
        (
            r#"{"op":"conditionalFormat","range":"A1","rule":"uniqueValues"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"sheet"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"conditionalFormat","sheet":"S","rule":"uniqueValues"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"range"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"conditionalFormat","sheet":"S","range":"A:B","rule":"uniqueValues"}"#
                .to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        fault(
            "",
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"rule"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","rule":3"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/rule"}}]}"#,
        ),
        fault(
            r#","rule":"hot""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/rule"}}]}"#,
        ),
        fault(
            r#","rule":"contains_text""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":"containsText"},"location":{"line":3,"pointer":"/rule"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn a_key_the_rule_does_not_take_is_reported_with_the_rules_that_take_it() {
    let styled = r#","style":"Red""#;
    let cases = [
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":1,"rank":3{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"top, bottom"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"expression","formula":"1","operator":"equal"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"cellIs"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            r##","rule":"dataBar","color":"#638EC6","style":"Red""##,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"every rule but colorScale, dataBar, iconSet"},"location":{"line":3,"pointer":"/style"}}]}"#,
        ),
        fault(
            r#","rule":"colorScale","stopIfTrue":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"every rule but colorScale, dataBar, iconSet"},"location":{"line":3,"pointer":"/stopIfTrue"}}]}"#,
        ),
        fault(
            r##","rule":"iconSet","iconSet":"3Arrows","color":"#000000""##,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"dataBar"},"location":{"line":3,"pointer":"/color"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"top","rank":1,"points":[]{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"colorScale, dataBar, iconSet"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"containsText","text":"a","formula":"1"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"expression"},"location":{"line":3,"pointer":"/formula"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"aboveAverage","percent":true{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"top, bottom"},"location":{"line":3,"pointer":"/percent"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"timePeriod","period":"today","text":"a"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"containsText, notContainsText, beginsWith, endsWith"},"location":{"line":3,"pointer":"/text"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"uniqueValues","period":"today"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"timePeriod"},"location":{"line":3,"pointer":"/period"}}]}"#,
        ),
        fault(
            r##","rule":"dataBar","color":"#638EC6","reverse":true"##,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"iconSet"},"location":{"line":3,"pointer":"/reverse"}}]}"#,
        ),
        fault(
            r#","rule":"colorScale","showValue":true"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"dataBar, iconSet"},"location":{"line":3,"pointer":"/showValue"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"top","rank":1,"orEqual":true{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"aboveAverage, belowAverage"},"location":{"line":3,"pointer":"/orEqual"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"top","rank":1,"stdDev":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"aboveAverage, belowAverage"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &format!(
                r#","rule":"cellIs","operator":"equal","value":1,"iconSet":"3Arrows"{styled}"#
            ),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"iconSet"},"location":{"line":3,"pointer":"/iconSet"}}]}"#,
        ),
        fault(
            &format!(r##","rule":"expression","formula":"1","color":"#000000"{styled}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"dataBar"},"location":{"line":3,"pointer":"/color"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"expression","formula":"1","min":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"cellIs"},"location":{"line":3,"pointer":"/min"}}]}"#,
        ),
        // The first of the keys in byte order: `percent` is before `rank`.
        fault(
            &format!(
                r#","rule":"cellIs","operator":"equal","value":1,"rank":1,"percent":true{styled}"#
            ),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"top, bottom"},"location":{"line":3,"pointer":"/percent"}}]}"#,
        ),
        // A key the rule does not take is reported before a key it lacks.
        fault(
            r#","rule":"expression","text":"a""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"containsText, notContainsText, beginsWith, endsWith"},"location":{"line":3,"pointer":"/text"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}

#[test]
fn a_cell_is_rule_has_an_operator_and_the_bounds_it_takes() {
    let styled = r#","style":"Red""#;
    let cases = [
        fault(
            &format!(r#","rule":"cellIs"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"operator"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":3{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"is","value":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/operator"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"between","max":2{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"min"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"notBetween","min":2{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"max"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"value"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"between","min":1,"max":2,"value":3{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"equal, notEqual, lessThan, lessThanOrEqual, greaterThan, greaterThanOrEqual"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":1,"max":3{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"between, notBetween"},"location":{"line":3,"pointer":"/max"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":"a"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or an object with one tag"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":true{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or an object with one tag"},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":{{"number":"1"}}{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number"},"location":{"line":3,"pointer":"/value/number"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":{{"string":1}}{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/value/string"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"cellIs","operator":"equal","value":{{"bool":true}}{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/value/bool"}}]}"#,
        ),
        fault(
            &format!(
                r#","rule":"cellIs","operator":"equal","value":{{"string":"a","date":"x"}}{styled}"#
            ),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"tags_too_many","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/value"}}]}"#,
        ),
        // The two bounds are read in the order `min`, `max`.
        fault(
            &format!(r#","rule":"cellIs","operator":"between","min":1,"max":"x"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or an object with one tag"},"location":{"line":3,"pointer":"/max"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for keys in [
        r#","rule":"cellIs","operator":"greaterThan","value":1000,"style":"Red""#,
        r#","rule":"cellIs","operator":"equal","value":{"string":"Closed"},"style":"Red""#,
        r#","rule":"cellIs","operator":"equal","value":{"date":"2026-01-01"},"style":"Red""#,
        r#","rule":"cellIs","operator":"equal","value":{"time":"01:00"},"style":"Red""#,
        r#","rule":"cellIs","operator":"equal","value":{"datetime":"2026-01-01T01:00"},"style":"Red""#,
        r#","rule":"cellIs","operator":"notBetween","min":1,"max":{"formula":"B1"},"style":"Red""#,
        r#","rule":"cellIs","operator":"equal","value":{"number":2.5},"style":"Red""#,
    ] {
        assert!(accepted(keys), "{keys}");
    }
}

#[test]
fn an_expression_and_the_text_rules_need_their_formula_or_text() {
    let styled = r#","style":"Red""#;
    let long = format!(
        r#","rule":"beginsWith","text":"{}"{styled}"#,
        "a".repeat(256)
    );
    let cases = [
        fault(
            &format!(r#","rule":"expression"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"formula"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"expression","formula":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/formula"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"containsText"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"text"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"notContainsText","text":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/text"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"endsWith","text":""{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 255"},"location":{"line":3,"pointer":"/text"}}]}"#,
        ),
        fault(
            &long,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 255"},"location":{"line":3,"pointer":"/text"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    let longest = format!(
        r#","rule":"beginsWith","text":"{}"{styled}"#,
        "a".repeat(255)
    );
    assert!(accepted(&longest));
}

#[test]
fn the_text_of_a_text_rule_is_counted_in_utf_16_code_units() {
    let on = |text: String| format!(r#","rule":"beginsWith","text":"{text}","style":"Red""#);
    let emoji = "\u{1F600}";
    for keys in [
        // 255 code units.
        on(format!("{}a", emoji.repeat(127))),
        on("あ".repeat(255)),
    ] {
        assert!(accepted(&keys), "{keys}");
    }
    let expected = r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 255"},"location":{"line":3,"pointer":"/text"}}]}"#;
    for keys in [
        // 256 code units, 129 characters.
        on(format!("{}ab", emoji.repeat(127))),
        on("あ".repeat(256)),
    ] {
        assert_eq!(created(&cf(&keys)), report(expected), "{keys}");
    }
}

#[test]
fn top_and_bottom_take_a_rank_of_1_to_1000_or_1_to_100_for_a_percent() {
    let styled = r#","style":"Red""#;
    let on = |rule: &str, keys: &str| format!(r#","rule":"{rule}"{keys}{styled}"#);
    let cases = [
        fault(
            &on("top", ""),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"rank"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &on("top", r#","rank":"3""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("bottom", r#","rank":1.5"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("bottom", r#","rank":2.0"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("top", r#","rank":-1"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("top", r#","rank":0"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 1000"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("top", r#","rank":1001"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 1000"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("top", r#","rank":101,"percent":true"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 100"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("bottom", r#","rank":0,"percent":true"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 100"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        fault(
            &on("top", r#","rank":1,"percent":1"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/percent"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for keys in [
        on("top", r#","rank":1000"#),
        on("top", r#","rank":1,"percent":false"#),
        on("bottom", r#","rank":100,"percent":true"#),
    ] {
        assert!(accepted(&keys), "{keys}");
    }
}

#[test]
fn an_average_rule_takes_or_equal_or_a_standard_deviation_of_1_to_3_and_not_both() {
    let styled = r#","style":"Red""#;
    let on = |rule: &str, keys: &str| format!(r#","rule":"{rule}"{keys}{styled}"#);
    let cases = [
        fault(
            &on("aboveAverage", r#","orEqual":true,"stdDev":1"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"orEqual"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &on("belowAverage", r#","orEqual":1"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/orEqual"}}]}"#,
        ),
        fault(
            &on("belowAverage", r#","stdDev":"1""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &on("aboveAverage", r#","stdDev":1.5"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &on("aboveAverage", r#","stdDev":-1"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an integer"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &on("aboveAverage", r#","stdDev":0"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 3"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
        fault(
            &on("belowAverage", r#","stdDev":4"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 3"},"location":{"line":3,"pointer":"/stdDev"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for keys in [
        on("aboveAverage", ""),
        on("aboveAverage", r#","orEqual":true"#),
        on("belowAverage", r#","stdDev":3"#),
    ] {
        assert!(accepted(&keys), "{keys}");
    }
}

#[test]
fn a_time_period_rule_takes_one_of_the_ten_periods() {
    let styled = r#","style":"Red""#;
    let cases = [
        fault(
            &format!(r#","rule":"timePeriod"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"period"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &format!(r#","rule":"timePeriod","period":1{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/period"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"timePeriod","period":"last_week"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":"lastWeek"},"location":{"line":3,"pointer":"/period"}}]}"#,
        ),
        fault(
            &format!(r#","rule":"timePeriod","period":"lastYear"{styled}"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/period"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for period in [
        "today",
        "yesterday",
        "tomorrow",
        "last7Days",
        "thisWeek",
        "lastWeek",
        "nextWeek",
        "thisMonth",
        "lastMonth",
        "nextMonth",
    ] {
        assert!(
            accepted(&format!(
                r#","rule":"timePeriod","period":"{period}"{styled}"#
            )),
            "{period}"
        );
    }
}

#[test]
fn a_color_scale_has_two_or_three_points_each_with_a_color() {
    let on = |points: &str| format!(r#","rule":"colorScale","points":{points}"#);
    let min = r##"{"type":"min","color":"#F8696B"}"##;
    let max = r##"{"type":"max","color":"#63BE7B"}"##;
    let cases = [
        fault(
            r#","rule":"colorScale""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"points"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &on("{}"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an array"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on("[]"),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2 or 3"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on(&format!("[{min}]")),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2 or 3"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on(&format!("[{min},{max},{min},{max}]")),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2 or 3"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on(&format!("[{min},1]")),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"an object"},"location":{"line":3,"pointer":"/points/1"}}]}"#,
        ),
        fault(
            &on(&format!(r#"[{min},{{"type":"max","bogus":1}}]"#)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/points/1/bogus"}}]}"#,
        ),
        fault(
            &on(&format!(r##"[{min},{{"color":"#000000"}}]"##)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"type"},"location":{"line":3,"pointer":"/points/1"}}]}"#,
        ),
        fault(
            &on(&format!(r##"[{min},{{"type":5,"color":"#000000"}}]"##)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/points/1/type"}}]}"#,
        ),
        fault(
            &on(&format!(
                r##"[{min},{{"type":"median","color":"#000000"}}]"##
            )),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/points/1/type"}}]}"#,
        ),
        fault(
            &on(&format!(
                r##"[{min},{{"type":"max","value":1,"color":"#000000"}}]"##
            )),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"number, percent, percentile, formula"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(&format!(
                r##"[{{"type":"min","value":1,"color":"#000000"}},{max}]"##
            )),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"number, percent, percentile, formula"},"location":{"line":3,"pointer":"/points/0/value"}}]}"#,
        ),
        fault(
            &on(&format!(
                r##"[{min},{{"type":"number","color":"#000000"}}]"##
            )),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"value"},"location":{"line":3,"pointer":"/points/1"}}]}"#,
        ),
        fault(
            &on(&format!(r#"[{min},{{"type":"max"}}]"#)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"color"},"location":{"line":3,"pointer":"/points/1"}}]}"#,
        ),
        fault(
            &on(&format!(r#"[{min},{{"type":"max","color":"red"}}]"#)),
            r##"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_color","op":"conditionalFormat","hint":"#RRGGBB"},"location":{"line":3,"pointer":"/points/1/color"}}]}"##,
        ),
        fault(
            &on(&format!(r#"[{min},{{"type":"max","color":1}}]"#)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string or an object"},"location":{"line":3,"pointer":"/points/1/color"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    let mid = r##"{"type":"percentile","value":50,"color":{"theme":4,"tint":0.5}}"##;
    for points in [
        format!("[{min},{max}]"),
        format!("[{min},{mid},{max}]"),
        format!(r##"[{{"type":"number","value":{{"formula":"A1"}},"color":"#000000"}},{max}]"##),
    ] {
        assert!(accepted(&on(&points)), "{points}");
    }
}

#[test]
fn the_value_of_a_point_is_a_number_in_the_range_of_its_type_or_a_formula() {
    let on = |point: &str| {
        format!(r##","rule":"colorScale","points":[{{"type":"min","color":"#000000"}},{point}]"##)
    };
    let cases = [
        fault(
            &on(r##"{"type":"number","value":"5","color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"percent","value":true,"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"percentile","value":{"date":"2026-01-01"},"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a number or {\"formula\"}"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"percent","value":101,"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"0 to 100"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"percentile","value":-1,"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"0 to 100"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"percent","value":{"number":101},"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"0 to 100"},"location":{"line":3,"pointer":"/points/1/value/number"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"formula","value":5,"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"{\"formula\"}"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"formula","value":{"number":5},"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"{\"formula\"}"},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"formula","value":{"formula":1},"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/points/1/value/formula"}}]}"#,
        ),
        fault(
            &on(r##"{"type":"number","value":{"formula":"A1","number":1},"color":"#000000"}"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"tags_too_many","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/points/1/value"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for point in [
        r##"{"type":"number","value":-12.5,"color":"#000000"}"##,
        r##"{"type":"number","value":{"number":3},"color":"#000000"}"##,
        r##"{"type":"percent","value":0,"color":"#000000"}"##,
        r##"{"type":"percentile","value":100,"color":"#000000"}"##,
        r##"{"type":"formula","value":{"formula":"AVERAGE(A1:A9)"},"color":"#000000"}"##,
    ] {
        assert!(accepted(&on(point)), "{point}");
    }
}

#[test]
fn a_data_bar_has_a_color_and_two_points_without_colors() {
    let bar = r##","rule":"dataBar","color":"#638EC6""##;
    let min = r#"{"type":"min"}"#;
    let max = r#"{"type":"max"}"#;
    let cases = [
        fault(
            r#","rule":"dataBar""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"color"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","rule":"dataBar","color":"blue""#,
            r##"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_color","op":"conditionalFormat","hint":"#RRGGBB"},"location":{"line":3,"pointer":"/color"}}]}"##,
        ),
        fault(
            &format!(r#"{bar},"points":[{min}]"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &format!(r#"{bar},"points":[{min},{max},{max}]"#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &format!(r##"{bar},"points":[{{"type":"min","color":"#000000"}},{max}]"##),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"colorScale"},"location":{"line":3,"pointer":"/points/0/color"}}]}"#,
        ),
        // The points are checked before the color: a bar with neither a color
        // nor two points, or with a color that is not one, reports the points.
        fault(
            r#","rule":"dataBar","points":[{"type":"min"}]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            r#","rule":"dataBar","color":"blue","points":[{"type":"min"}]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"2"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &format!(r#"{bar},"showValue":"yes""#),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/showValue"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for keys in [
        bar.to_string(),
        format!(r#"{bar},"points":[{min},{max}],"showValue":false"#),
        format!(
            r#"{bar},"points":[{{"type":"number","value":0}},{{"type":"percent","value":90}}]"#
        ),
    ] {
        assert!(accepted(&keys), "{keys}");
    }
}

#[test]
fn an_icon_set_has_one_of_the_17_names_and_as_many_points_as_it_has_icons() {
    let points = |count: usize| {
        let point = r#"{"type":"percent","value":10}"#;
        format!("[{}]", vec![point; count].join(","))
    };
    let on = |set: &str, count: usize| {
        format!(
            r#","rule":"iconSet","iconSet":"{set}","points":{}"#,
            points(count)
        )
    };
    let cases = [
        fault(
            r#","rule":"iconSet""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"iconSet"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","rule":"iconSet","iconSet":3"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/iconSet"}}]}"#,
        ),
        fault(
            &on("3Stars", 3),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/iconSet"}}]}"#,
        ),
        fault(
            &on("3_arrows", 3),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":"3Arrows"},"location":{"line":3,"pointer":"/iconSet"}}]}"#,
        ),
        fault(
            r#","rule":"iconSet","iconSet":"3Arrows""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"points"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            &on("3TrafficLights1", 2),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"3"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on("4Arrows", 3),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"4"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on("5Rating", 4),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"5"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            &on("5Quarters", 6),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"points_count","op":"conditionalFormat","hint":"5"},"location":{"line":3,"pointer":"/points"}}]}"#,
        ),
        fault(
            r#","rule":"iconSet","iconSet":"3Flags","points":[{"type":"min"},{"type":"percent","value":1},{"type":"percent","value":2}]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/points/0/type"}}]}"#,
        ),
        fault(
            r#","rule":"iconSet","iconSet":"3Flags","points":[{"type":"percent","value":1},{"type":"percent","value":2},{"type":"max"}]"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_value","op":"conditionalFormat","hint":""},"location":{"line":3,"pointer":"/points/2/type"}}]}"#,
        ),
        fault(
            r##","rule":"iconSet","iconSet":"3Flags","points":[{"type":"percent","value":1,"color":"#000000"},{"type":"percent","value":2},{"type":"percent","value":3}]"##,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"key_not_for_type","op":"conditionalFormat","hint":"colorScale"},"location":{"line":3,"pointer":"/points/0/color"}}]}"#,
        ),
        fault(
            &format!(r#"{},"reverse":1,"showValue":2"#, on("3Flags", 3)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/reverse"}}]}"#,
        ),
        fault(
            &format!(r#"{},"showValue":2"#, on("3Flags", 3)),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/showValue"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    let sets = [
        ("3Arrows", 3),
        ("3ArrowsGray", 3),
        ("3Flags", 3),
        ("3TrafficLights1", 3),
        ("3TrafficLights2", 3),
        ("3Signs", 3),
        ("3Symbols", 3),
        ("3Symbols2", 3),
        ("4Arrows", 4),
        ("4ArrowsGray", 4),
        ("4RedToBlack", 4),
        ("4Rating", 4),
        ("4TrafficLights", 4),
        ("5Arrows", 5),
        ("5ArrowsGray", 5),
        ("5Rating", 5),
        ("5Quarters", 5),
    ];
    for (set, count) in sets {
        assert!(accepted(&on(set, count)), "{set}");
    }
    assert!(accepted(&format!(
        r#"{},"reverse":true,"showValue":false"#,
        on("3Arrows", 3)
    )));
}

#[test]
fn a_rule_that_takes_a_style_needs_it_and_takes_stop_if_true() {
    let cases = [
        fault(
            r#","rule":"uniqueValues""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"style"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","rule":"duplicateValues","style":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/style"}}]}"#,
        ),
        fault(
            r#","rule":"containsBlanks","style":"Red","stopIfTrue":"yes""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a boolean"},"location":{"line":3,"pointer":"/stopIfTrue"}}]}"#,
        ),
        // What the rule needs is read before `style`.
        fault(
            r#","rule":"expression""#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"formula"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        fault(
            r#","rule":"top","rank":0,"style":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"out_of_range","op":"conditionalFormat","hint":"1 to 1000"},"location":{"line":3,"pointer":"/rank"}}]}"#,
        ),
        // `style` is read before `stopIfTrue`.
        fault(
            r#","rule":"notContainsErrors","style":1,"stopIfTrue":1"#,
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"conditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/style"}}]}"#,
        ),
    ];
    assert_faults(&cases);
    for rule in [
        "uniqueValues",
        "duplicateValues",
        "containsBlanks",
        "notContainsBlanks",
        "containsErrors",
        "notContainsErrors",
    ] {
        assert!(
            accepted(&format!(
                r#","rule":"{rule}","style":"Red","stopIfTrue":true"#
            )),
            "{rule}"
        );
    }
}

#[test]
fn the_conditional_format_of_each_example_line_is_accepted() {
    let lines = [
        r#","rule":"cellIs","operator":"greaterThan","value":1000,"style":"Red""#,
        r#","rule":"expression","formula":"$H2=\"Closed\"","style":"Grey""#,
        r##","rule":"colorScale","points":[{"type":"min","color":"#F8696B"},{"type":"percentile","value":50,"color":"#FFEB84"},{"type":"max","color":"#63BE7B"}]"##,
        r##","rule":"dataBar","color":"#638EC6""##,
        r#","rule":"top","rank":10,"percent":true,"style":"Bold""#,
        r#","rule":"containsText","text":"urgent","style":"Red""#,
    ];
    for keys in lines {
        assert!(accepted(keys), "{keys}");
    }
    assert_eq!(
        created(&cf(r#","rule":"expression""#)),
        report(
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"conditionalFormat","hint":"formula"},"location":{"line":3,"pointer":""}}]}"#,
        ),
    );
}
