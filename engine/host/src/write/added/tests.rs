//! `AddedSheet`: the merged ranges, the layout and the sheet finished into its
//! worksheet.

use super::{AddedOp, AddedSheet, SharedSheet, Totals};
use crate::rows::tests::lookups;
use crate::write::op_run::Run;
use crate::write::row_stream::Maker;
use crate::write::spools::{SharedSpools, Spools};
use crate::write::stop::Stop;
use crate::write::totals::MAX_MERGES;
use std::cell::RefCell;
use std::rc::Rc;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::PartWriter;
use xlsx_graft_write::sheet::{CellRange, NewWorksheet};

type Shared = Rc<RefCell<NewWorksheet>>;

fn sheet() -> (AddedSheet<'static>, Shared) {
    let shared = Rc::new(RefCell::new(NewWorksheet::new(false)));
    let maker = Maker::new(
        Spools::Files,
        SharedSpools::new(Spools::Files),
        1 << 20,
        DateSystem::Base1900,
    );
    (AddedSheet::new("S", Rc::clone(&shared), maker), shared)
}

fn run(op: &str) -> Run<'_> {
    Run {
        line: 5,
        op,
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

/// The `<sheetData>` the sheet is written with once it is finished.
fn written(sheet: AddedSheet<'_>, shared: &Shared) -> (Option<(u32, u32)>, String) {
    let rows = sheet.finish(None).ok().unwrap();
    let mut out = Vec::new();
    SharedSheet(Rc::clone(shared)).write(&mut out).unwrap();
    (rows, String::from_utf8(out).unwrap())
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
    let panes = xlsx_graft_write::sheet::FrozenPanes::new(1, 1).unwrap();
    let protection = xlsx_graft_write::sheet::SheetProtection::default();
    let mut layout_run = run("freezePanes");
    let none = &lookups(&|_| None);
    sheet
        .apply(&mut layout_run, AddedOp::Freeze(panes), none, totals)
        .unwrap();
    sheet
        .apply(&mut layout_run, AddedOp::Protect(protection), none, totals)
        .unwrap();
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
    let Err(Stop::Refused(refused)) = sheet.finish(None) else {
        panic!("not refused");
    };
    assert_eq!((refused.reason, refused.line), (OpRefusal::MergeOverlap, 5));
}
