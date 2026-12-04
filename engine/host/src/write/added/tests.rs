//! `AddedSheet`: the rows and the cells written to a sheet the session added,
//! the order they must come in, and the sheet finished into its worksheet.

use super::{AddedSheet, Maker, Pushed, SharedSheet, Totals, cell_stop, rows_stop};
use crate::rows::RowsReadError;
use crate::write::op_run::{Cut, Run};
use crate::write::session::Sink;
use crate::write::spools::Spools;
use crate::write::spools::split;
use crate::write::stop::Stop;
use crate::write::totals::MAX_MERGES;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;
use xlsx_graft_cell::{CellError, CellRef, DateSystem};
use xlsx_graft_diagnostics::{OpReason, OpRefusal};
use xlsx_graft_spool::{MemorySpools, Spool, SpoolFactory};
use xlsx_graft_write::sheet::{CellRange, NewWorksheet};
use xlsx_graft_write::{PartWriter, WriteError};

type Shared = Rc<RefCell<NewWorksheet>>;

fn sheet() -> (AddedSheet<'static>, Shared) {
    let shared = Rc::new(RefCell::new(NewWorksheet::new(false)));
    let maker = Maker::new(Spools::Files, 1 << 20, DateSystem::Base1900);
    (AddedSheet::new("S", Rc::clone(&shared), maker), shared)
}

fn run(op: &str) -> Run<'_> {
    Run {
        line: 5,
        op,
        cuts: Vec::new(),
    }
}

/// The line of a `rows` op that holds the batch `rows`.
fn line(rows: &Value) -> Vec<u8> {
    rows.to_string().into_bytes()
}

fn none(_: &str) -> Option<u32> {
    None
}

fn at(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

/// The `<sheetData>` the sheet is written with once it is finished.
fn written(sheet: AddedSheet<'_>, shared: &Shared) -> (Option<(u32, u32)>, String) {
    let rows = sheet.finish().ok().unwrap();
    let mut out = Vec::new();
    SharedSheet(Rc::clone(shared)).write(&mut out).unwrap();
    (rows, String::from_utf8(out).unwrap())
}

#[test]
fn rows_follow_the_last_row_given_and_the_first_row_of_a_batch_follows_the_batch_before() {
    let (mut sheet, shared) = sheet();
    let mut run = run("rows");
    let first = json!({"rows": [{"cells": [1]}, {"cells": [2]}]});
    assert!(
        sheet
            .rows(&mut run, &line(&first), &none, &mut Totals::default())
            .is_ok()
    );
    let second = json!({"rows": [{"cells": [3]}, {"row": 9, "cells": [4]}, {"cells": [5]}]});
    assert!(
        sheet
            .rows(&mut run, &line(&second), &none, &mut Totals::default())
            .is_ok()
    );
    let (rows, xml) = written(sheet, &shared);
    assert_eq!(rows, Some((1, 10)));
    for row in [1, 2, 3, 9, 10] {
        assert!(xml.contains(&format!(r#"<row r="{row}">"#)), "{xml}");
    }
}

#[test]
fn a_row_that_is_not_after_the_row_before_is_refused_with_both_numbers() {
    let (mut sheet, _) = sheet();
    let mut run = run("rows");
    let rows = json!({"rows": [{"row": 4, "cells": [1]}, {"row": 4, "cells": [2]}]});
    let Err(Stop::Refused(refused)) =
        sheet.rows(&mut run, &line(&rows), &none, &mut Totals::default())
    else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::RowOutOfOrder);
    assert_eq!(refused.pointer, "/rows/1/row");
    assert_eq!(
        (refused.extra.row, refused.extra.last_row),
        (Some(4), Some(4))
    );
}

#[test]
fn a_date_out_of_range_is_refused_at_its_cell() {
    let (mut sheet, _) = sheet();
    let rows = json!({"columns": [{}, {"type": "date"}], "rows": [{"cells": [1, "1800-01-01"]}]});
    let Err(Stop::Refused(refused)) = sheet.rows(
        &mut run("rows"),
        &line(&rows),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::DateOutOfRange);
    assert_eq!(refused.pointer, "/rows/0/cells/1");
}

#[test]
fn a_fault_of_the_batch_is_an_invalid_op() {
    let (mut sheet, _) = sheet();
    let rows = json!({"rows": 1});
    let Err(Stop::Invalid { line, op, fault }) = sheet.rows(
        &mut run("rows"),
        &line(&rows),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not invalid");
    };
    assert_eq!((line, op.as_str()), (5, "rows"));
    assert_eq!(fault.pointer.as_deref(), Some("/rows"));
}

#[test]
fn cells_open_a_row_that_the_next_rows_op_or_the_save_closes() {
    let (mut sheet, shared) = sheet();
    let mut run = run("cell");
    let put = |sheet: &mut AddedSheet<'_>, run: &mut Run<'_>, place: &str, tagged: Value| {
        sheet.cell(run, at(place), &tagged, &none, &mut Totals::default())
    };
    assert!(put(&mut sheet, &mut run, "B3", json!({"value": 1})).is_ok());
    assert!(put(&mut sheet, &mut run, "D3", json!({"string": "x"})).is_ok());
    assert!(put(&mut sheet, &mut run, "A5", json!({"number": 2.5})).is_ok());
    let rows = json!({"rows": [{"cells": ["after"]}]});
    assert!(
        sheet
            .rows(&mut run, &line(&rows), &none, &mut Totals::default())
            .is_ok()
    );
    assert!(put(&mut sheet, &mut run, "C9", json!({"bool": true})).is_ok());
    let (rows, xml) = written(sheet, &shared);
    assert_eq!(rows, Some((3, 9)));
    for expected in [
        r#"<c r="B3""#,
        r#"<c r="D3""#,
        r#"<c r="A5""#,
        r#"<row r="6">"#,
        r#"<c r="C9""#,
    ] {
        assert!(xml.contains(expected), "{expected}: {xml}");
    }
    assert!(run.cuts.is_empty());
}

#[test]
fn a_cell_behind_the_last_one_is_refused_with_the_last_row_and_column() {
    let cell = |at_: &str| (at(at_), json!({"value": 1}));
    let cases = [
        ("C3", Some(3_u64), Some(4_u64)),
        ("D3", Some(3), Some(4)),
        ("A2", Some(3), None),
        ("A1", Some(3), None),
    ];
    for (place, last_row, last_column) in cases {
        let (mut sheet, _) = sheet();
        let mut run = run("cell");
        let (first, value) = cell("D3");
        assert!(
            sheet
                .cell(&mut run, first, &value, &none, &mut Totals::default())
                .is_ok()
        );
        let (second, value) = cell(place);
        let Err(Stop::Refused(refused)) =
            sheet.cell(&mut run, second, &value, &none, &mut Totals::default())
        else {
            panic!("not refused: {place}");
        };
        assert_eq!(refused.reason, OpRefusal::CellBehindRows, "{place}");
        assert_eq!(refused.pointer, "/at");
        assert_eq!(
            (refused.extra.last_row, refused.extra.last_column),
            (last_row, last_column),
            "{place}"
        );
    }
}

#[test]
fn a_cell_in_a_row_already_pushed_is_refused_with_the_last_row_alone() {
    let (mut sheet, _) = sheet();
    let mut run = run("cell");
    let rows = json!({"rows": [{"cells": [1]}, {"cells": [2]}]});
    assert!(
        sheet
            .rows(&mut run, &line(&rows), &none, &mut Totals::default())
            .is_ok()
    );
    let Err(Stop::Refused(refused)) = sheet.cell(
        &mut run,
        at("Z2"),
        &json!({"value": 1}),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not refused");
    };
    assert_eq!(
        (refused.extra.last_row, refused.extra.last_column),
        (Some(2), None)
    );
}

#[test]
fn a_fault_of_a_cell_is_an_invalid_op_and_a_date_out_of_range_is_refused() {
    let (mut sheet, _) = sheet();
    let mut run = run("cell");
    let Err(Stop::Invalid { fault, .. }) = sheet.cell(
        &mut run,
        at("A1"),
        &json!({"date": "2026-13-45"}),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not invalid");
    };
    assert_eq!(fault.pointer.as_deref(), Some(""));
    let Err(Stop::Refused(refused)) = sheet.cell(
        &mut run,
        at("A1"),
        &json!({"date": "1800-01-01"}),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::DateOutOfRange);
    assert_eq!(refused.pointer, "");
}

#[test]
fn a_string_cut_to_the_length_of_a_cell_is_recorded_with_its_pointer_and_cell_reference() {
    let (mut sheet, _) = sheet();
    let long = "x".repeat(32_768);
    let mut cell_run = run("cell");
    assert!(
        sheet
            .cell(
                &mut cell_run,
                at("C3"),
                &json!({"string": long}),
                &none,
                &mut Totals::default()
            )
            .is_ok()
    );
    assert_eq!(
        cell_run.cuts,
        [Cut {
            pointer: String::new(),
            place: at("C3")
        }]
    );
    let mut rows_run = run("rows");
    let rows = json!({"rows": [{"cells": [null, long]}]});
    assert!(
        sheet
            .rows(&mut rows_run, &line(&rows), &none, &mut Totals::default())
            .is_ok()
    );
    assert_eq!(
        rows_run.cuts,
        [Cut {
            pointer: String::from("/rows/0/cells/1"),
            place: at("B4")
        }]
    );
}

#[test]
fn a_style_of_a_cell_is_the_cell_format_the_lookup_gives() {
    let (mut sheet, shared) = sheet();
    let lookup = |name: &str| (name == "Head").then_some(4);
    let tagged = json!({"value": "x", "style": "Head"});
    assert!(
        sheet
            .cell(
                &mut run("cell"),
                at("A1"),
                &tagged,
                &lookup,
                &mut Totals::default()
            )
            .is_ok()
    );
    let (_, xml) = written(sheet, &shared);
    assert!(xml.contains(r#"<c r="A1" s="4""#), "{xml}");
}

#[test]
fn the_sheets_of_a_session_hold_no_more_merged_ranges_than_a_sheet_can_in_all() {
    let (mut first, _) = sheet();
    let (mut second, _) = sheet();
    let run = run("merge");
    let mut totals = Totals::default();
    for number in 0..MAX_MERGES {
        let row = u32::try_from(number).unwrap() + 1;
        let range = CellRange::parse(&format!("A{row}:B{row}")).unwrap();
        let sheet = if number % 2 == 0 {
            &mut first
        } else {
            &mut second
        };
        assert!(sheet.merge(&run, range, &mut totals).is_ok());
    }
    assert_eq!(totals.merges, 262_144);
    assert_eq!(
        (first.held().merges, second.held().merges),
        (131_072, 131_072)
    );
    for sheet in [&mut first, &mut second] {
        let range = CellRange::parse("D1:E1").unwrap();
        let Err(Stop::Refused(refused)) = sheet.merge(&run, range, &mut totals) else {
            panic!("not refused");
        };
        assert_eq!(refused.reason, OpRefusal::MergesTooMany);
        assert_eq!(refused.extra.max, Some(262_144));
        assert_eq!(refused.pointer, "/range");
    }
    assert_eq!(totals.merges, 262_144);
}

#[test]
fn the_layout_is_written_into_the_worksheet_when_the_sheet_is_finished() {
    let (mut sheet, shared) = sheet();
    let totals = &mut Totals::default();
    let width = sheet.column_width(&run("columnWidth"), (2, 3, 9.0), totals);
    assert!(width.is_ok());
    sheet.freeze(xlsx_graft_write::sheet::FrozenPanes::new(1, 1).unwrap());
    sheet.protect(xlsx_graft_write::sheet::SheetProtection::default());
    assert!(
        sheet
            .merge(
                &run("merge"),
                CellRange::parse("A1:B2").unwrap(),
                &mut Totals::default()
            )
            .is_ok()
    );
    let (rows, xml) = written(sheet, &shared);
    assert_eq!(rows, None);
    for expected in [
        "<cols>",
        "<pane",
        "<sheetProtection",
        r#"<mergeCell ref="A1:B2"/>"#,
    ] {
        assert!(xml.contains(expected), "{expected}: {xml}");
    }
}

#[test]
fn a_sheet_with_a_merge_that_overlaps_is_refused_as_merge_overlap() {
    let (mut sheet, _) = sheet();
    let mut first = run("merge");
    first.line = 3;
    assert!(
        sheet
            .merge(
                &first,
                CellRange::parse("A1:B2").unwrap(),
                &mut Totals::default()
            )
            .is_ok()
    );
    assert!(
        sheet
            .merge(
                &run("merge"),
                CellRange::parse("B2:C3").unwrap(),
                &mut Totals::default()
            )
            .is_ok()
    );
    let Err(Stop::Refused(refused)) = sheet.finish() else {
        panic!("not refused");
    };
    assert_eq!((refused.reason, refused.line), (OpRefusal::MergeOverlap, 5));
}

#[test]
fn an_error_of_pushing_a_row_other_than_the_callers_mistakes_is_the_engines_failure() {
    let error = RowsReadError::Push {
        index: 0,
        row_given: false,
        error: Pushed::Write(WriteError::Unusable),
    };
    let stop = rows_stop(error, &run("rows"));
    assert!(matches!(stop, Stop::Failed(_)));
}

#[test]
fn an_error_of_writing_a_cell_other_than_a_date_out_of_range_is_the_engines_failure() {
    let refused = |source| WriteError::CellRefused {
        at: at("A1"),
        source,
    };
    assert!(matches!(
        cell_stop(refused(CellError::NotFinite), &run("cell")),
        Stop::Failed(_)
    ));
    assert!(matches!(
        cell_stop(refused(CellError::DateOutOfRange), &run("cell")),
        Stop::Refused(_)
    ));
    assert!(matches!(
        cell_stop(WriteError::Unusable, &run("cell")),
        Stop::Failed(_)
    ));
}

/// `count` bytes of lowercase letters that deflate poorly, from `seed`.
fn letters(seed: u32, count: usize) -> String {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            char::from(b'a' + state.to_le_bytes()[0] % 26)
        })
        .collect()
}

/// Spools of memory that count how many were made.
struct Counting<'a>(&'a Cell<usize>);

impl SpoolFactory for Counting<'_> {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        self.0.set(self.0.get() + 1);
        MemorySpools.create()
    }
}

#[test]
fn the_cells_of_an_open_row_are_deflated_as_they_are_given_and_not_held_until_the_row_ends() {
    let made = Cell::new(0);
    let mut factory = Counting(&made);
    let (spools, _) = split(Sink::Bytes(&mut factory));
    let maker = Maker::new(spools, 1 << 16, DateSystem::Base1900);
    let shared = Rc::new(RefCell::new(NewWorksheet::new(false)));
    let mut sheet = AddedSheet::new("S", shared, maker);
    let mut run = run("cell");
    // 40 cells of 32,767 letters each are about 600 KiB deflated: the
    // writer spills past 64 KiB while the row is open, before any other op
    // or the save closes the row.
    for column in 1..=40_u16 {
        let place = CellRef::new(column, 3).unwrap();
        let tagged = json!({"string": letters(u32::from(column), 40_000)});
        assert!(
            sheet
                .cell(&mut run, place, &tagged, &none, &mut Totals::default())
                .is_ok()
        );
    }
    assert_eq!(made.get(), 1);
    assert_eq!(run.cuts.len(), 40);
}

#[test]
fn the_cells_that_are_not_text_are_written_as_they_are_to_the_open_row() {
    let (mut sheet, shared) = sheet();
    let mut run = run("cell");
    let tagged = [
        json!({"date": "2026-01-02"}),
        json!({"time": "03:04:05"}),
        json!({"datetime": "2026-01-02T03:04:05"}),
        json!({"duration": "01:02:03"}),
        json!({"bool": true}),
        json!({"error": "#N/A"}),
        json!({"number": 2.5}),
    ];
    for (index, value) in tagged.iter().enumerate() {
        let place = CellRef::new(u16::try_from(index + 1).unwrap(), 1).unwrap();
        assert_eq!(
            sheet
                .cell(&mut run, place, value, &none, &mut Totals::default())
                .ok(),
            Some(())
        );
    }
    let (rows, xml) = written(sheet, &shared);
    assert_eq!(rows, Some((1, 1)));
    assert_eq!(xml.matches("<c r=").count(), 7, "{xml}");
}

#[test]
fn a_cell_with_no_value_and_no_style_is_required_and_one_with_a_style_is_written() {
    let (mut sheet, shared) = sheet();
    let mut run = run("cell");
    let tagged = json!({"value": null});
    let Err(Stop::Invalid { fault, .. }) =
        sheet.cell(&mut run, at("A1"), &tagged, &none, &mut Totals::default())
    else {
        panic!("not invalid");
    };
    assert_eq!(fault.reason, OpReason::Required);
    assert_eq!(fault.pointer.as_deref(), Some(""));
    assert_eq!(fault.hint, "value");
    // A cell refused for that is not written: the same place takes a cell.
    let lookup = |name: &str| (name == "Head").then_some(2);
    let styled = json!({"value": null, "style": "Head"});
    assert!(
        sheet
            .cell(&mut run, at("A1"), &styled, &lookup, &mut Totals::default())
            .is_ok()
    );
    assert!(
        sheet
            .cell(
                &mut run,
                at("B1"),
                &json!({"style": "Head"}),
                &lookup,
                &mut Totals::default()
            )
            .is_ok()
    );
    let (rows, xml) = written(sheet, &shared);
    assert_eq!(rows, Some((1, 1)));
    assert!(
        xml.contains(r#"<c r="A1" s="2"/><c r="B1" s="2"/>"#),
        "{xml}"
    );
}

#[test]
fn a_string_cut_in_an_earlier_push_is_not_a_cut_of_the_next_one() {
    let (mut sheet, _) = sheet();
    let long = "x".repeat(32_768);
    let mut run = run("rows");
    let rows = json!({"rows": [{"cells": [long]}, {"cells": [1]}, {"cells": [2, long]}]});
    assert!(
        sheet
            .rows(&mut run, &line(&rows), &none, &mut Totals::default())
            .is_ok()
    );
    let cuts: Vec<_> = run.cuts.iter().map(|cut| cut.place.to_string()).collect();
    assert_eq!(cuts, ["A1", "B3"]);
    // A `cell` op after the pushes lists the cuts of its own cell only.
    let mut run = self::run("cell");
    assert!(
        sheet
            .cell(
                &mut run,
                at("A4"),
                &json!({"number": 1}),
                &none,
                &mut Totals::default()
            )
            .is_ok()
    );
    assert!(run.cuts.is_empty());
}

#[test]
fn rows_written_to_a_file_spill_from_the_first_byte_and_rows_written_to_memory_at_the_limit() {
    let (files, _) = split(Sink::Path(std::path::Path::new("out.xlsx")));
    let maker = Maker::new(files, 1 << 20, DateSystem::Base1900);
    assert_eq!(maker.spill_at, 0);
    let mut factory = MemorySpools;
    let (memory, _) = split(Sink::Bytes(&mut factory));
    let maker = Maker::new(memory, 1 << 20, DateSystem::Base1900);
    assert_eq!(maker.spill_at, 1 << 20);
}

#[test]
fn a_rows_op_with_no_row_closes_the_open_row_so_no_cell_follows_it_in_that_row() {
    let (mut sheet, _) = sheet();
    let mut run = run("cell");
    assert!(
        sheet
            .cell(
                &mut run,
                at("B3"),
                &json!({"number": 1}),
                &none,
                &mut Totals::default()
            )
            .is_ok()
    );
    assert!(
        sheet
            .rows(
                &mut run,
                &line(&json!({"rows": []})),
                &none,
                &mut Totals::default()
            )
            .is_ok()
    );
    let Err(Stop::Refused(refused)) = sheet.cell(
        &mut run,
        at("D3"),
        &json!({"number": 2}),
        &none,
        &mut Totals::default(),
    ) else {
        panic!("not refused");
    };
    assert_eq!(refused.reason, OpRefusal::CellBehindRows);
    assert_eq!(
        (refused.extra.last_row, refused.extra.last_column),
        (Some(3), None)
    );
}
