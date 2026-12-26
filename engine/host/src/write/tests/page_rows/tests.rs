//! The comparison of an observed diagnostic with the pages, over small pages
//! written in the tests.

use super::{Observed, Pages, allowed, has_word, listed, sections};
use serde_json::json;
use std::collections::BTreeMap;

fn pages() -> Pages {
    let diagnostics = "\
intro

## op_invalid

| Reason | What | Hint | Pointer |
| --- | --- | --- | --- |
| `a` | x | The key | `/sheet` |
| `p` | x | empty | `/op` when there is an op, else none |
| `q` | x | empty | empty |
| `r` | x | empty | none |
| `formula_too_long` | x | empty | `/f` |
| `e` | x | empty | `/f` |
| `xy` | x | empty | `/f` |

```
## op_refused
| Reason | What | Hint | Pointer |
| --- | --- | --- | --- |
| `zz` | x | x | x |
```

## op_refused

| Reason | What | Hint | Pointer |
| --- | --- | --- | --- |
| `s` | x | `/x` | `/y` |
| `t` | x | empty | `/y` |

## cell_truncated

| Reason | What | Hint | Pointer |
| --- | --- | --- | --- |
| `u` | x | x | x |
";
    let rules = "\
## cell
- Faults: `a`, `p`, `q`, `r`, `formula_*`, `x*` (see `zz`).
- Refusals: `s`
";
    Pages::parse(diagnostics, rules)
}

fn check(
    code: &str,
    op: &str,
    reason: &str,
    hint: &str,
    pointer: Option<&str>,
) -> Result<(), String> {
    let observed = Observed {
        code,
        op,
        reason,
        hint,
        pointer,
    };
    allowed(&observed, &pages())
}

#[test]
fn the_pages_are_read_into_rows_and_lists() {
    let pages = pages();
    let row = |code: &str, reason: &str, hint: &str, pointer: &str| {
        (
            (code.to_owned(), reason.to_owned()),
            (hint.to_owned(), pointer.to_owned()),
        )
    };
    assert_eq!(
        pages.rows,
        BTreeMap::from([
            row("op_invalid", "a", "The key", "`/sheet`"),
            row(
                "op_invalid",
                "p",
                "empty",
                "`/op` when there is an op, else none"
            ),
            row("op_invalid", "q", "empty", "empty"),
            row("op_invalid", "r", "empty", "none"),
            row("op_invalid", "formula_too_long", "empty", "`/f`"),
            row("op_invalid", "e", "empty", "`/f`"),
            row("op_invalid", "xy", "empty", "`/f`"),
            row("op_refused", "s", "`/x`", "`/y`"),
            row("op_refused", "t", "empty", "`/y`"),
        ])
    );
    assert_eq!(
        pages.lists,
        BTreeMap::from([(
            "cell".to_owned(),
            ["a", "p", "q", "r", "formula_*", "x*", "s"]
                .map(str::to_owned)
                .to_vec()
        )])
    );
}

#[test]
fn a_heading_inside_a_fence_is_not_a_section() {
    let found = sections("## a\nx\n```\n## b\n```\n## c\ny");
    let headings: Vec<&str> = found.iter().map(|(heading, _)| heading.as_str()).collect();
    assert_eq!(headings, ["a", "c"]);
    assert_eq!(found[0].1, ["x", "```", "## b", "```"]);
}

#[test]
fn the_listed_reasons_are_the_backticked_words_outside_parentheses() {
    assert_eq!(
        listed("- Faults: `a`, `b_*` (the `x` of `/y`), `c` and `d` (see `e`)."),
        ["a", "b_*", "c", "d"]
    );
}

#[test]
fn a_word_is_found_between_characters_that_are_not_letters() {
    assert!(has_word("`/op` when there is an op, else none", "none"));
    assert!(has_word("none", "none"));
    assert!(!has_word("nonempty, nonetheless", "none"));
}

#[test]
fn a_code_other_than_op_invalid_and_op_refused_is_not_compared() {
    assert_eq!(
        check("cell_truncated", "cell", "no_such_reason", "x", None),
        Ok(())
    );
}

#[test]
fn a_reason_with_no_row_in_the_table_of_its_code_fails() {
    assert_eq!(
        check("op_invalid", "cell", "s", "", Some("/y")),
        Err("pages/diagnostics-write.md: the table under \"## op_invalid\" has no row for the reason `s`".to_owned())
    );
    assert_eq!(
        check("op_refused", "", "nope", "", Some("")),
        Err("pages/diagnostics-write.md: the table under \"## op_refused\" has no row for the reason `nope`".to_owned())
    );
}

#[test]
fn the_pointer_cell_must_say_none_for_a_diagnostic_with_no_pointer() {
    assert_eq!(check("op_invalid", "cell", "p", "", None), Ok(()));
    assert_eq!(
        check("op_invalid", "cell", "a", "x", None),
        Err(
            "pages/diagnostics-write.md: the row `a` under \"## op_invalid\" has the pointer cell \"`/sheet`\" but the diagnostic has no pointer; the cell must say `none`".to_owned(),
        )
    );
}

#[test]
fn the_pointer_cell_must_not_be_only_none_for_an_empty_pointer() {
    assert_eq!(check("op_invalid", "cell", "q", "", Some("")), Ok(()));
    assert_eq!(
        check("op_invalid", "cell", "r", "", Some("")),
        Err(
            "pages/diagnostics-write.md: the row `r` under \"## op_invalid\" has the pointer cell \"none\" but the diagnostic has the pointer \"\"; the cell must not be only `none`".to_owned(),
        )
    );
}

#[test]
fn the_pointer_cell_must_be_neither_only_none_nor_only_empty_for_a_pointer() {
    assert_eq!(check("op_invalid", "cell", "a", "x", Some("/x")), Ok(()));
    assert_eq!(
        check("op_invalid", "cell", "r", "", Some("/x")),
        Err(
            "pages/diagnostics-write.md: the row `r` under \"## op_invalid\" has the pointer cell \"none\" but the diagnostic has the pointer \"/x\"; the cell must be neither only `none` nor only `empty`".to_owned(),
        )
    );
    assert_eq!(
        check("op_invalid", "cell", "q", "", Some("/x")),
        Err(
            "pages/diagnostics-write.md: the row `q` under \"## op_invalid\" has the pointer cell \"empty\" but the diagnostic has the pointer \"/x\"; the cell must be neither only `none` nor only `empty`".to_owned(),
        )
    );
}

#[test]
fn the_hint_cell_must_say_empty_for_an_empty_hint() {
    assert_eq!(
        check("op_invalid", "cell", "a", "", Some("/x")),
        Err(
            "pages/diagnostics-write.md: the row `a` under \"## op_invalid\" has the hint cell \"The key\" but the diagnostic has an empty hint; the cell must say `empty`".to_owned(),
        )
    );
}

#[test]
fn the_hint_cell_must_not_be_only_empty_for_a_hint() {
    assert_eq!(check("op_refused", "cell", "s", "h", Some("/y")), Ok(()));
    assert_eq!(
        check("op_refused", "cell", "t", "h", Some("/y")),
        Err(
            "pages/diagnostics-write.md: the row `t` under \"## op_refused\" has the hint cell \"empty\" but the diagnostic has the hint \"h\"; the cell must not be only `empty`".to_owned(),
        )
    );
}

#[test]
fn the_reason_must_be_listed_by_the_section_of_an_op_that_has_one() {
    assert_eq!(check("op_invalid", "cell", "a", "x", Some("/x")), Ok(()));
    assert_eq!(
        check("op_invalid", "cell", "formula_too_long", "", Some("/f")),
        Ok(())
    );
    assert_eq!(
        check("op_invalid", "cell", "e", "", Some("/f")),
        Err("pages/write-ops-cell-rules.md: the section \"## cell\" lists `e` in neither its `Faults` nor its `Refusals` line".to_owned())
    );
}

#[test]
fn an_op_with_no_section_is_not_compared_with_the_lists() {
    assert_eq!(check("op_invalid", "save", "e", "", Some("/f")), Ok(()));
    assert_eq!(check("op_invalid", "", "e", "", Some("/f")), Ok(()));
}

/// The message of the panic that `call` ends with.
fn panic_message(call: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let payload = std::panic::catch_unwind(call).unwrap_err();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn a_diagnostic_of_the_report_is_read_from_its_code_args_and_location() {
    let diagnostic = json!({
        "code": "op_invalid",
        "args": {"op": "dataValidation", "reason": "wrong_type", "hint": "a string"},
        "location": {"line": 3, "pointer": "/at"},
    });
    super::assert_allowed(&diagnostic);
    super::assert_refusal_allowed("save", "table_header", "A1", "/at");
}

#[test]
fn a_diagnostic_of_the_report_that_the_pages_do_not_allow_panics_with_the_message_and_the_diagnostic()
 {
    let diagnostic = json!({"code": "op_invalid", "args": {"reason": "nope"}});
    assert_eq!(
        panic_message(|| super::assert_allowed(&diagnostic)),
        "pages/diagnostics-write.md: the table under \"## op_invalid\" has no row for the reason `nope`: {\"args\":{\"reason\":\"nope\"},\"code\":\"op_invalid\"}"
    );
}

#[test]
fn a_refusal_that_the_pages_do_not_allow_panics_with_the_message() {
    assert_eq!(
        panic_message(|| super::assert_refusal_allowed("save", "nope", "", "")),
        "pages/diagnostics-write.md: the table under \"## op_refused\" has no row for the reason `nope`"
    );
}

#[test]
fn a_name_ends_with_an_underscore_and_a_star_to_list_by_prefix() {
    assert_eq!(
        check("op_invalid", "cell", "xy", "", Some("/f")),
        Err("pages/write-ops-cell-rules.md: the section \"## cell\" lists `xy` in neither its `Faults` nor its `Refusals` line".to_owned())
    );
}

#[test]
#[should_panic(expected = "has two rows for op_invalid `a`")]
fn two_rows_of_a_code_with_the_same_reason_fail() {
    let table = "## op_invalid\n| H |\n| --- |\n| `a` | x | x | x |\n| `a` | x | x | x |\n";
    Pages::parse(table, "");
}

#[test]
fn assert_allowed_reads_the_op_of_the_args_to_find_its_section() {
    let diagnostic = json!({
        "code": "op_invalid",
        "args": {"op": "dataValidation", "reason": "not_salt", "hint": "16 bytes in base64"},
        "location": {"line": 3, "pointer": "/salt"},
    });
    assert_eq!(
        panic_message(|| super::assert_allowed(&diagnostic)),
        "pages/write-ops-cell-rules.md: the section \"## dataValidation\" lists `not_salt` in neither its `Faults` nor its `Refusals` line: {\"args\":{\"hint\":\"16 bytes in base64\",\"op\":\"dataValidation\",\"reason\":\"not_salt\"},\"code\":\"op_invalid\",\"location\":{\"line\":3,\"pointer\":\"/salt\"}}"
    );
}

#[test]
fn assert_refusal_allowed_uses_its_op_to_find_the_section() {
    assert_eq!(
        panic_message(|| super::assert_refusal_allowed(
            "dataValidation",
            "table_header",
            "A1:B2",
            "/at"
        )),
        "pages/write-ops-cell-rules.md: the section \"## dataValidation\" lists `table_header` in neither its `Faults` nor its `Refusals` line"
    );
}
