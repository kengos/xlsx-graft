//! Unit tests for the book: what opening finds, which sheet a choice
//! opens or why none, and the diagnostics' JSON.

use super::{Reader, XlsxGraftBook};
use crate::message::lent;
use crate::sheet::*;
use crate::status::*;
use crate::tests::workbook::{
    Sheet, chartsheet, dialogsheet, macrosheet, unrelated, worksheet, xlsx,
};
use serde_json::Value;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use xlsx_graft_read::SheetChoice;

/// The book of the workbook of `sheets`.
fn open(sheets: &[Sheet<'_>]) -> XlsxGraftBook {
    XlsxGraftBook::open(Box::new(Cursor::new(xlsx(sheets)))).unwrap()
}

/// The diagnostics of `book`, parsed.
fn diagnostics(book: &mut XlsxGraftBook) -> Value {
    serde_json::from_str(book.diagnostics().unwrap()).unwrap()
}

/// The status `choice` opens the rows of `book` with: `OK` when it opens
/// them.
fn status(book: &XlsxGraftBook, choice: SheetChoice<'_>) -> i32 {
    book.rows(choice)
        .map_or_else(|status| status, |_| XLSX_GRAFT_OK)
}

#[test]
fn the_sheets_are_listed_with_their_names_kinds_and_states() {
    let mut hidden = worksheet("Hidden", "");
    hidden.state = "hidden";
    let mut very = chartsheet("Chart");
    very.state = "veryHidden";
    let book = open(&[
        worksheet("Data", ""),
        hidden,
        very,
        dialogsheet("Dialog"),
        macrosheet("Macro"),
        unrelated("Lost"),
    ]);
    let sheets: Vec<(String, u32, u32)> = (book.sheets().unwrap().iter())
        .map(|sheet| {
            // SAFETY: a sheet's name points at `name_len` bytes of the book,
            // which is alive for the call.
            let name = unsafe { std::slice::from_raw_parts(sheet.name, sheet.name_len) };
            let name = String::from_utf8(name.to_vec()).unwrap();
            (name, sheet.kind, sheet.state)
        })
        .collect();
    let expected = [
        ("Data", XLSX_GRAFT_SHEET_WORKSHEET, XLSX_GRAFT_STATE_VISIBLE),
        (
            "Hidden",
            XLSX_GRAFT_SHEET_WORKSHEET,
            XLSX_GRAFT_STATE_HIDDEN,
        ),
        (
            "Chart",
            XLSX_GRAFT_SHEET_CHARTSHEET,
            XLSX_GRAFT_STATE_VERY_HIDDEN,
        ),
        (
            "Dialog",
            XLSX_GRAFT_SHEET_DIALOGSHEET,
            XLSX_GRAFT_STATE_VISIBLE,
        ),
        (
            "Macro",
            XLSX_GRAFT_SHEET_MACROSHEET,
            XLSX_GRAFT_STATE_VISIBLE,
        ),
        ("Lost", XLSX_GRAFT_SHEET_UNKNOWN, XLSX_GRAFT_STATE_VISIBLE),
    ];
    let expected = expected.map(|(name, kind, state)| (name.to_owned(), kind, state));
    assert_eq!(sheets, expected);
}

#[test]
fn a_sheet_is_opened_by_index_or_by_name_letter_case_aside() {
    let book = open(&[worksheet("Data", ""), worksheet("Más", "")]);
    for choice in [
        SheetChoice::Index(1),
        SheetChoice::Name("MÁS"),
        SheetChoice::Name("Data"),
    ] {
        assert_eq!(status(&book, choice), XLSX_GRAFT_OK, "{choice:?}");
    }
}

#[test]
fn each_sheet_that_cannot_be_opened_says_why() {
    let book = open(&[
        worksheet("Data", ""),
        worksheet("data", ""),
        chartsheet("Chart"),
        unrelated("Lost"),
        macrosheet("Macro"),
    ]);
    let cases = [
        (SheetChoice::Index(5), XLSX_GRAFT_ERR_SHEET_NOT_FOUND),
        (SheetChoice::Index(4), XLSX_GRAFT_ERR_SHEET_NOT_WORKSHEET),
        (SheetChoice::Name("Nope"), XLSX_GRAFT_ERR_SHEET_NOT_FOUND),
        (SheetChoice::Name("DATA"), XLSX_GRAFT_ERR_SHEET_AMBIGUOUS),
        (
            SheetChoice::Name("chart"),
            XLSX_GRAFT_ERR_SHEET_NOT_WORKSHEET,
        ),
        (SheetChoice::Index(3), XLSX_GRAFT_ERR_SHEET_UNREADABLE),
        (SheetChoice::Index(0), XLSX_GRAFT_OK),
    ];
    for (choice, expected) in cases {
        assert_eq!(status(&book, choice), expected, "{choice:?}");
    }
}

#[test]
fn the_first_sheet_refused_is_the_books_error_as_read_says_it() {
    let mut book = open(&[worksheet("Data", ""), chartsheet("Chart")]);
    assert_eq!(diagnostics(&mut book)["error"], Value::Null);
    status(&book, SheetChoice::Index(7));
    status(&book, SheetChoice::Name("chart"));
    let expected = serde_json::json!({
        "code": "sheet_not_found",
        "message": "there is no sheet at index 7: the workbook has 2, from index 0",
        "detail": null,
    });
    assert_eq!(diagnostics(&mut book)["error"], expected);
}

/// The error a book of `sheets` keeps when `choice` is refused.
fn refused(sheets: &[Sheet<'_>], choice: SheetChoice<'_>) -> Value {
    let mut book = open(sheets);
    status(&book, choice);
    diagnostics(&mut book)["error"].take()
}

#[test]
fn the_name_asked_for_is_quoted_short_and_is_whole_in_the_detail() {
    let (fits, long) = ("L".repeat(200), "L".repeat(201));
    let cut = format!("{fits}…");
    let cases = [
        (fits.as_str(), fits.as_str()),
        (&long, &cut),
        ("a\nb", "ab"),
    ];
    for (asked, quoted) in cases {
        let error = refused(&[worksheet("Data", "")], SheetChoice::Name(asked));
        let expected = serde_json::json!({
            "code": "sheet_not_found",
            "message": format!("no sheet is named \"{quoted}\""),
            "detail": (asked != quoted).then(|| format!("no sheet is named \"{asked}\"")),
        });
        assert_eq!(error, expected);
    }
}

#[test]
fn a_name_of_the_workbook_is_quoted_short_and_on_one_line() {
    let (fits, long) = ("L".repeat(200), "L".repeat(201));
    let cut = format!("{fits}…");
    let cases = [
        (fits.as_str(), fits.as_str()),
        (&long, &cut),
        ("a&#10;b", "ab"),
    ];
    for (name, quoted) in cases {
        let error = refused(&[chartsheet(name)], SheetChoice::Index(0));
        let expected = serde_json::json!({
            "code": "sheet_not_worksheet",
            "message": format!("sheet \"{quoted}\" is a chartsheet, which holds no cells"),
            "detail": null,
        });
        assert_eq!(error, expected);
    }
}

#[test]
fn a_workbook_that_cannot_be_read_still_opens_and_says_why() {
    let mut book = XlsxGraftBook::open(Box::new(Cursor::new(b"not a zip".to_vec()))).unwrap();
    assert_eq!(
        diagnostics(&mut book)["error"]["code"],
        "workbook_unreadable"
    );
    assert_eq!(book.sheets(), Err(XLSX_GRAFT_ERR_WORKBOOK_UNREADABLE));
    let status = status(&book, SheetChoice::Index(0));
    assert_eq!(status, XLSX_GRAFT_ERR_WORKBOOK_UNREADABLE);
    let report = diagnostics(&mut book);
    assert_eq!(report["has_errors"], true);
    assert_eq!(report["error"]["code"], "workbook_unreadable");
    assert!(!report["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn a_clean_workbook_has_no_diagnostics() {
    let mut book = open(&[worksheet("Data", "")]);
    let report = diagnostics(&mut book);
    assert_eq!(
        report,
        serde_json::json!({"has_errors": false, "error": null, "diagnostics": []})
    );
}

#[test]
fn the_diagnostics_are_the_ones_every_host_prints() {
    let mut book = open(&[worksheet("Data", ""), worksheet("DATA", "")]);
    let report = diagnostics(&mut book);
    assert_eq!(report["diagnostics"][0]["code"], "sheet_name_duplicate");
    assert_eq!(report["diagnostics"].as_array().unwrap().len(), 1);
}

/// A reader whose every read and seek fails.
struct Failing;

impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the disk is gone"))
    }
}

impl Seek for Failing {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::Error::other("the disk is gone"))
    }
}

#[test]
fn the_host_failing_makes_no_book_and_keeps_why() {
    let reader: Reader = Box::new(Failing);
    let status = XlsxGraftBook::open(reader).map(|_| ()).unwrap_err();
    assert_eq!(status, XLSX_GRAFT_ERR_IO);
    let (ptr, len) = lent();
    // SAFETY: the message is alive until the next failure on this thread.
    let message = unsafe { std::slice::from_raw_parts(ptr, len) };
    assert!(String::from_utf8_lossy(message).contains("the disk is gone"));
}
