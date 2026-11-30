//! `Book`: the order a created workbook takes its first sheet in, what an
//! op does to the sheets it holds, and the names it lists when it is saved.

use super::Book;
use crate::support::{main_rels, package};
use crate::write::sheet_op::SheetOp;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::{Diagnostics, OpReason, OpRefusal};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_write::{WriteLimits, blank};

fn created() -> Book<std::io::Cursor<Vec<u8>>> {
    let package = blank::package(&blank::Defaults::default()).unwrap();
    Book::new(package, true, None)
}

fn add(name: &str, position: Option<u64>) -> SheetOp {
    SheetOp::Add {
        name: name.to_owned(),
        position,
    }
}

fn apply(book: &mut Book<std::io::Cursor<Vec<u8>>>, op: &SheetOp) -> Result<(), Stop> {
    book.sheet(7, op, &WriteLimits::default(), &mut Diagnostics::new())
}

fn names(book: Book<std::io::Cursor<Vec<u8>>>) -> Vec<String> {
    book.saved(&WriteLimits::default()).names
}

#[test]
fn a_created_book_is_the_built_in_one_until_its_first_sheet_is_added() {
    let mut book = created();
    assert!(book.is_placeholder());
    assert!(apply(&mut book, &add("Data", None)).is_ok());
    assert!(!book.is_placeholder());
    assert_eq!(names(book), ["Data"]);
}

#[test]
fn an_op_other_than_add_sheet_before_the_first_sheet_is_no_sheet_added() {
    let mut book = created();
    let op = SheetOp::Delete {
        sheet: "Sheet1".to_owned(),
    };
    let Err(Stop::Invalid { line, op, fault }) = apply(&mut book, &op) else {
        panic!("not invalid");
    };
    assert_eq!((line, op.as_str()), (7, "deleteSheet"));
    assert_eq!(fault.reason, OpReason::NoSheetAdded);
    assert_eq!(fault.pointer.as_deref(), Some("/op"));
    assert_eq!(fault.hint, "addSheet");
    assert!(book.is_placeholder());
}

#[test]
fn the_first_sheet_takes_no_position_but_1() {
    for (position, reason, max) in [
        (0, OpRefusal::PositionFromOne, None),
        (2, OpRefusal::PositionOutOfRange, Some(1)),
    ] {
        let mut book = created();
        let Err(Stop::Refused {
            line,
            op,
            pointer,
            reason: found,
            max: found_max,
            ..
        }) = apply(&mut book, &add("A", Some(position)))
        else {
            panic!("not refused");
        };
        assert_eq!((line, op.as_str()), (7, "addSheet"));
        assert_eq!(pointer, "/position");
        assert_eq!((found, found_max), (reason, max));
    }
    let mut book = created();
    assert!(apply(&mut book, &add("A", Some(1))).is_ok());
}

#[test]
fn the_first_sheet_replaces_the_built_in_one_when_named_sheet1_letter_case_aside_or_sheet2() {
    for name in ["Sheet1", "SHEET1", "Sheet2"] {
        let mut book = created();
        assert!(apply(&mut book, &add(name, None)).is_ok(), "{name}");
        assert_eq!(names(book), [name]);
    }
}

#[test]
fn an_empty_first_sheet_name_is_sheet_name_invalid_and_the_book_is_still_the_built_in_blank_one() {
    let mut book = created();
    let Err(Stop::Refused { reason, hint, .. }) = apply(&mut book, &add("", None)) else {
        panic!("not refused");
    };
    assert_eq!(
        (reason, hint.as_str()),
        (OpRefusal::SheetNameInvalid, "empty")
    );
    assert!(book.is_placeholder());
}

#[test]
fn after_the_first_sheet_add_sheet_and_move_sheet_take_positions_counted_from_1() {
    let mut book = created();
    assert!(apply(&mut book, &add("A", None)).is_ok());
    assert!(apply(&mut book, &add("B", Some(1))).is_ok());
    let to_end = SheetOp::Move {
        sheet: "B".to_owned(),
        position: 2,
    };
    assert!(apply(&mut book, &to_end).is_ok());
    assert_eq!(names(book), ["A", "B"]);
}

fn without_a_readable_workbook() -> Package<std::io::Cursor<Vec<u8>>> {
    let bytes = package(&[
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", "<workbook"),
    ]);
    Package::open(
        std::io::Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    )
    .unwrap()
    .unwrap()
}

#[test]
fn an_unreadable_workbook_part_ends_the_session_at_the_first_sheet_op_and_lists_no_names() {
    let mut book = Book::new(without_a_readable_workbook(), false, None);
    let mut diagnostics = Diagnostics::new();
    let op = add("A", None);
    let ended = book.sheet(2, &op, &WriteLimits::default(), &mut diagnostics);
    assert!(matches!(ended, Err(Stop::Closed)));
    assert!(diagnostics.has_errors());
    let book = Book::new(without_a_readable_workbook(), false, None);
    assert_eq!(names(book), Vec::<String>::new());
}
