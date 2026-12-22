//! The faults of a `removeDataValidation` and a `removeConditionalFormat` op:
//! they take only `op`, `sheet` and `range`.

use super::assert_faults;

#[test]
fn each_remove_op_takes_a_sheet_and_one_range_and_nothing_else() {
    let cases = [
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":"A1","bogus":1,"type":"list"}"#
                .to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/bogus"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":"A1","type":"list"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/type"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","range":"A1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"removeDataValidation","hint":"sheet"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"removeDataValidation","hint":"range"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":2,"range":"A1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"removeDataValidation","hint":"a string"},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":2}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"removeDataValidation","hint":"a string"},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":"A:A"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":"A1:B2 D1:E2"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeDataValidation","sheet":"S","range":""}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeDataValidation","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":"A1","bogus":1,"type":"list"}"#
                .to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/bogus"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":"A1","type":"list"}"#
                .to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"unknown_key","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/type"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","range":"A1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"removeConditionalFormat","hint":"sheet"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"required","op":"removeConditionalFormat","hint":"range"},"location":{"line":3,"pointer":""}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":2,"range":"A1"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"removeConditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/sheet"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":2}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"wrong_type","op":"removeConditionalFormat","hint":"a string"},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":"A:A"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":"A1:B2 D1:E2"}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
        (
            r#"{"op":"removeConditionalFormat","sheet":"S","range":""}"#.to_string(),
            r#"{"ok":false,"diagnostics":[{"code":"op_invalid","args":{"reason":"not_range","op":"removeConditionalFormat","hint":""},"location":{"line":3,"pointer":"/range"}}]}"#,
        ),
    ];
    assert_faults(&cases);
}
