//! `Book`: the order a created workbook takes its first sheet in, what an
//! op does to the sheets it holds, and the names it lists when it is saved.

use super::Book;
use crate::support::{main_rels, package};
use crate::write::content_op::CellOp;
use crate::write::content_op::{Content, ContentOp};
use crate::write::sheet_op::SheetOp;
use crate::write::spools::Spools;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use serde_json::json;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::{Diagnostics, OpReason, OpRefusal};
use xlsx_graft_package::{Limits, Package};
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::{WriteLimits, blank};

fn created() -> Book<'static, std::io::Cursor<Vec<u8>>> {
    let package = blank::package(&blank::Defaults::default()).unwrap();
    Book::new(package, true, None, false, Spools::Files)
}

fn add(name: &str, position: Option<u64>) -> SheetOp {
    SheetOp::Add {
        name: name.to_owned(),
        position,
    }
}

fn apply(book: &mut Book<'_, std::io::Cursor<Vec<u8>>>, op: &SheetOp) -> Result<(), Stop> {
    book.sheet(7, op, &WriteLimits::default(), &mut Diagnostics::new())
}

fn names(book: Book<'_, std::io::Cursor<Vec<u8>>>) -> Vec<String> {
    let saved = book.saved(
        &mut Styles::default(),
        &WriteLimits::default(),
        &mut Diagnostics::new(),
    );
    let Ok(saved) = saved else {
        panic!("not saved");
    };
    saved.sheets.into_iter().map(|sheet| sheet.name).collect()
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
        let Err(Stop::Refused(refused)) = apply(&mut book, &add("A", Some(position))) else {
            panic!("not refused");
        };
        assert_eq!((refused.line, refused.op.as_str()), (7, "addSheet"));
        assert_eq!(refused.pointer, "/position");
        assert_eq!((refused.reason, refused.extra.max), (reason, max));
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
    let Err(Stop::Refused(refused)) = apply(&mut book, &add("", None)) else {
        panic!("not refused");
    };
    assert_eq!(
        (refused.reason, refused.hint.as_str()),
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
    let mut book = Book::new(
        without_a_readable_workbook(),
        false,
        None,
        false,
        Spools::Files,
    );
    let mut diagnostics = Diagnostics::new();
    let op = add("A", None);
    let ended = book.sheet(2, &op, &WriteLimits::default(), &mut diagnostics);
    assert!(matches!(ended, Err(Stop::Closed)));
    assert!(diagnostics.has_errors());
    let book = Book::new(
        without_a_readable_workbook(),
        false,
        None,
        false,
        Spools::Files,
    );
    assert_eq!(names(book), Vec::<String>::new());
}

fn merge(sheet: &str, range: &str) -> Content {
    Content {
        sheet: sheet.to_owned(),
        op: ContentOp::Merge {
            range: CellRange::parse(range).unwrap(),
            clear_values: false,
        },
    }
}

fn apply_content(
    book: &mut Book<'_, std::io::Cursor<Vec<u8>>>,
    content: Content,
) -> Result<(), Stop> {
    apply_named(book, "merge", content)
}

fn apply_named(
    book: &mut Book<'_, std::io::Cursor<Vec<u8>>>,
    name: &str,
    content: Content,
) -> Result<(), Stop> {
    let mut diagnostics = Diagnostics::new();
    let limits = WriteLimits::default();
    let mut styles = Styles::default();
    book.content(9, name, content, &mut styles, &limits, &mut diagnostics)
}

#[test]
fn the_merged_ranges_of_all_the_sheets_added_count_and_a_sheet_deleted_no_longer_counts_its_ranges()
{
    let mut book = created();
    for name in ["A", "B"] {
        assert!(apply(&mut book, &add(name, None)).is_ok());
    }
    for number in 1..=262_144_u32 {
        let range = format!("A{number}:B{number}");
        assert!(apply_content(&mut book, merge("A", &range)).is_ok());
    }
    let Err(Stop::Refused(refused)) = apply_content(&mut book, merge("B", "A1:B1")) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::MergesTooMany);
    assert_eq!(refused.extra.max, Some(262_144));
    // A sheet renamed keeps its ranges, and one deleted no longer counts them.
    let rename = SheetOp::Rename {
        sheet: "A".to_owned(),
        name: "C".to_owned(),
    };
    assert!(apply(&mut book, &rename).is_ok());
    assert!(apply_content(&mut book, merge("B", "A1:B1")).is_err());
    let delete = SheetOp::Delete {
        sheet: "C".to_owned(),
    };
    assert!(apply(&mut book, &delete).is_ok());
    assert!(apply_content(&mut book, merge("B", "A1:B1")).is_ok());
}

fn rows(sheet: &str) -> Content {
    let line = json!({"rows": [{"cells": [1]}]}).to_string();
    Content {
        sheet: sheet.to_owned(),
        op: ContentOp::Rows(line.into_bytes()),
    }
}

fn cell(sheet: &str, at: &str) -> Content {
    let cell = CellOp {
        at: CellRef::parse(at).unwrap(),
        replace_format: false,
        tagged: json!({"value": 1}),
    };
    Content {
        sheet: sheet.to_owned(),
        op: ContentOp::Cell(cell),
    }
}

fn width(sheet: &str, first: u16, last: u16, width: f64) -> Content {
    let op = ContentOp::ColumnWidth {
        first,
        last,
        width: Some(width),
    };
    Content {
        sheet: sheet.to_owned(),
        op,
    }
}

fn refused_by(result: Result<(), Stop>) -> (OpRefusal, String, Option<u64>) {
    let Err(Stop::Refused(refused)) = result else {
        panic!("not refused");
    };
    (refused.reason, refused.pointer.clone(), refused.extra.max)
}

#[test]
fn the_sheets_of_a_session_that_hold_rows_are_at_most_eight_in_all_and_a_sheet_deleted_is_not_counted()
 {
    let mut book = created();
    for number in 1..=10 {
        assert!(apply(&mut book, &add(&format!("S{number}"), None)).is_ok());
    }
    for number in 1..=8 {
        let sheet = format!("S{number}");
        let content = if number % 2 == 0 {
            cell(&sheet, "A1")
        } else {
            rows(&sheet)
        };
        assert!(apply_named(&mut book, "rows", content).is_ok(), "{sheet}");
    }
    let refusal = (
        OpRefusal::SheetsWithRowsTooMany,
        "/sheet".to_owned(),
        Some(8),
    );
    for content in [rows("S9"), cell("S9", "A1")] {
        assert_eq!(refused_by(apply_named(&mut book, "rows", content)), refusal);
    }
    // A `rows` op with no row gives the ninth sheet no writer, so it is not
    // counted and is not refused.
    let empty = Content {
        sheet: "S9".to_owned(),
        op: ContentOp::Rows(br#"{"rows": []}"#.to_vec()),
    };
    assert!(apply_named(&mut book, "rows", empty).is_ok());
    for content in [rows("S9"), cell("S9", "A1")] {
        assert_eq!(refused_by(apply_named(&mut book, "rows", content)), refusal);
    }
    // A sheet that holds rows is written more, and a sheet with none is
    // given the ops that write no row.
    assert!(apply_named(&mut book, "rows", rows("S1")).is_ok());
    assert!(apply_named(&mut book, "cell", cell("S2", "B1")).is_ok());
    assert!(apply_content(&mut book, merge("S9", "A1:B2")).is_ok());
    // A sheet renamed holds its rows still.
    let rename = SheetOp::Rename {
        sheet: "S1".to_owned(),
        name: "R1".to_owned(),
    };
    assert!(apply(&mut book, &rename).is_ok());
    let content = rows("S9");
    assert_eq!(refused_by(apply_named(&mut book, "rows", content)), refusal);
    // A sheet deleted is not counted, one that held no rows or not.
    let delete = SheetOp::Delete {
        sheet: "S10".to_owned(),
    };
    assert!(apply(&mut book, &delete).is_ok());
    let content = rows("S9");
    assert_eq!(refused_by(apply_named(&mut book, "rows", content)), refusal);
    let delete = SheetOp::Delete {
        sheet: "S3".to_owned(),
    };
    assert!(apply(&mut book, &delete).is_ok());
    assert!(apply_named(&mut book, "rows", rows("S9")).is_ok());
}

/// A book with the sheets `A` to `E` added, the columns of the sheets in the
/// first `full` of them each given a width of their own (16,384 runs a sheet).
fn with_runs(full: &str) -> Book<'static, std::io::Cursor<Vec<u8>>> {
    let mut book = created();
    for name in ["A", "B", "C", "D", "E"] {
        assert!(apply(&mut book, &add(name, None)).is_ok());
    }
    for sheet in full.chars().map(String::from) {
        for column in 1..=16_384_u16 {
            let size = f64::from(column % 2) + 1.0;
            let content = width(&sheet, column, column, size);
            assert!(apply_named(&mut book, "columnWidth", content).is_ok());
        }
    }
    book
}

#[test]
fn the_column_widths_of_the_sheets_of_a_session_are_at_most_65536_runs_in_all() {
    let mut book = with_runs("ABCD");
    // Giving a column the width it has, or another, adds no run.
    assert!(apply_named(&mut book, "columnWidth", width("A", 1, 1, 9.0)).is_ok());
    assert!(apply_named(&mut book, "columnWidth", width("D", 16_384, 16_384, 2.0)).is_ok());
    let content = width("E", 1, 1, 5.0);
    let refusal = (
        OpRefusal::ColumnWidthsTooMany,
        "/columns".to_owned(),
        Some(65_536),
    );
    assert_eq!(
        refused_by(apply_named(&mut book, "columnWidth", content)),
        refusal
    );
}

#[test]
fn the_runs_a_later_width_replaces_and_the_runs_of_a_sheet_deleted_are_not_counted() {
    let mut book = with_runs("ABCD");
    // One run replaces the 16,384 of the sheet A, so the sheet E takes 16,383
    // more and not the 16,384th.
    assert!(apply_named(&mut book, "columnWidth", width("A", 1, 16_384, 7.0)).is_ok());
    for column in 1..=16_383_u16 {
        let content = width("E", column, column, f64::from(column % 2) + 1.0);
        assert!(apply_named(&mut book, "columnWidth", content).is_ok());
    }
    let content = width("E", 16_384, 16_384, 1.0);
    let (reason, ..) = refused_by(apply_named(&mut book, "columnWidth", content));
    assert_eq!(reason, OpRefusal::ColumnWidthsTooMany);

    let mut book = with_runs("ABCD");
    let delete = SheetOp::Delete {
        sheet: "A".to_owned(),
    };
    assert!(apply(&mut book, &delete).is_ok());
    for column in 1..=16_384_u16 {
        let content = width("E", column, column, f64::from(column % 2) + 1.0);
        assert!(apply_named(&mut book, "columnWidth", content).is_ok());
    }
}
