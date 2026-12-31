//! `Failure`: the code, the message and the detail of each way a host fails,
//! and the JSON they are written as.

mod files;
mod quoting;
mod system;
mod write;

use super::Failure;
use xlsx_graft_read::{Refusal, SheetKind};

/// `failure` as the JSON of a result's `error`.
fn json(failure: &Failure) -> String {
    serde_json::to_string(failure).unwrap()
}

#[test]
fn a_refused_sheet_is_its_code_and_message_with_no_detail_when_the_name_is_short() {
    let name = || "X".to_owned();
    let kind = SheetKind::Macrosheet;
    let cases = [
        (
            Refusal::WorkbookUnreadable,
            r#"{"code":"workbook_unreadable","message":"the workbook cannot be read; the diagnostics say why","detail":null}"#,
        ),
        (
            Refusal::NoSuchName(name()),
            r#"{"code":"sheet_not_found","message":"no sheet is named \"X\"","detail":null}"#,
        ),
        (
            Refusal::NoSuchIndex { index: 3, count: 2 },
            r#"{"code":"sheet_not_found","message":"there is no sheet at index 3: the workbook has 2, from index 0","detail":null}"#,
        ),
        (
            Refusal::Duplicate(name()),
            r#"{"code":"sheet_ambiguous","message":"more than one sheet is named \"X\", letter case aside","detail":null}"#,
        ),
        (
            Refusal::NotWorksheet { name: name(), kind },
            r#"{"code":"sheet_not_worksheet","message":"sheet \"X\" is a macro sheet, whose cells are not read","detail":null}"#,
        ),
        (
            Refusal::SheetUnreadable(name()),
            r#"{"code":"sheet_unreadable","message":"sheet \"X\" cannot be read; the diagnostics say why","detail":null}"#,
        ),
    ];
    for (refusal, expected) in cases {
        assert_eq!(json(&refusal.into()), expected);
    }
}

/// The names a message quotes, each as it is quoted and whether that is less
/// than the whole of it.
fn names() -> [(String, String, bool); 3] {
    let fits = "L".repeat(200);
    [
        (fits.clone(), fits.clone(), false),
        ("L".repeat(201), format!("{fits}…"), true),
        ("a\nb".to_owned(), "ab".to_owned(), true),
    ]
}

#[test]
fn a_name_the_caller_asked_for_is_whole_in_the_detail_when_the_message_cuts_it() {
    for (name, quoted, cut) in names() {
        for refusal in [Refusal::NoSuchName, Refusal::Duplicate] {
            let whole = refusal(name.clone()).to_string();
            let failure = Failure::from(refusal(name.clone()));
            assert_eq!(failure.message, whole.replace(&name, &quoted));
            assert_eq!(failure.detail, cut.then_some(whole));
        }
    }
}

#[test]
fn a_name_of_the_workbook_is_never_in_the_detail() {
    let chart = |name: String| Refusal::NotWorksheet {
        name,
        kind: SheetKind::Chartsheet,
    };
    for (name, quoted, _) in names() {
        for refusal in [
            &chart as &dyn Fn(String) -> Refusal,
            &Refusal::SheetUnreadable,
        ] {
            let whole = refusal(name.clone()).to_string();
            let failure = Failure::from(refusal(name.clone()));
            assert_eq!(failure.message, whole.replace(&name, &quoted));
            assert_eq!(failure.detail, None);
        }
    }
}
