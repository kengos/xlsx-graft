//! `Failure`: the code, the message and the detail of each way a host fails,
//! and the JSON they are written as.

use super::Failure;
use xlsx_graft_read::{Refusal, SheetKind};

/// `failure` as the JSON of a result's `error`.
fn json(failure: &Failure) -> String {
    serde_json::to_string(failure).unwrap()
}

#[test]
fn a_refused_sheet_is_its_code_and_message() {
    let name = || "X".to_owned();
    let kind = SheetKind::Macrosheet;
    let cases = [
        (
            Refusal::WorkbookUnreadable,
            r#"{"code":"workbook_unreadable","message":"the workbook cannot be read; the diagnostics say why"}"#,
        ),
        (
            Refusal::NoSuchName(name()),
            r#"{"code":"sheet_not_found","message":"no sheet is named \"X\""}"#,
        ),
        (
            Refusal::NoSuchIndex { index: 3, count: 2 },
            r#"{"code":"sheet_not_found","message":"there is no sheet at index 3: the workbook has 2, from index 0"}"#,
        ),
        (
            Refusal::Duplicate(name()),
            r#"{"code":"sheet_ambiguous","message":"more than one sheet is named \"X\", letter case aside"}"#,
        ),
        (
            Refusal::NotWorksheet { name: name(), kind },
            r#"{"code":"sheet_not_worksheet","message":"sheet \"X\" is a macro sheet, whose cells are not read"}"#,
        ),
        (
            Refusal::SheetUnreadable(name()),
            r#"{"code":"sheet_unreadable","message":"sheet \"X\" cannot be read; the diagnostics say why"}"#,
        ),
    ];
    for (refusal, expected) in cases {
        assert_eq!(json(&refusal.into()), expected);
    }
}
