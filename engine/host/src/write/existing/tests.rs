//! `ExistingSheet`: the refusal of the ops it does not take, the failure of
//! the engine for a value the ops were not checked for, and the refusal of
//! the ranges held at the save.

use super::{ExistingOp, ExistingSheet, Finished};
use crate::rows::Lookups;
use crate::support::package;
use crate::write::content_op::{Alert, ValidationKind, ValidationOp};
use crate::write::op_run::Run;
use crate::write::row_stream::Maker;
use crate::write::session::Sink;
use crate::write::spools::{SharedSpools, Spools, split};
use crate::write::stop::{Extra, Stop};
use crate::write::styles::Styles;
use crate::write::styles_part::Open;
use crate::write::totals::Totals;
use std::cell::Cell;
use std::io::{self, Cursor};
use std::num::NonZeroU32;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_package::{Limits, Package, PartName};
use xlsx_graft_spool::{MemorySpools, Spool, SpoolFactory};
use xlsx_graft_style::Style;
use xlsx_graft_write::WriteLimits;
use xlsx_graft_write::sheet::{CellRange, FrozenPanes, SheetEdit};

const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;

pub(super) fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

/// The lookups of an op that names no style: none is declared.
pub(super) const LOOKUPS: Lookups<'static> = Lookups {
    style: &|_| None,
    dynamic_array: &|| NonZeroU32::MIN,
    formula_results: true,
};

/// The name of the sheet, which only a `dataValidation` op reads.
const NAME: fn() -> String = String::new;

/// What an op that is not a `cell` op is read with.
pub(super) const READING: (&Lookups<'static>, Option<&Style>) = (&LOOKUPS, None);

fn opened() -> Package<Cursor<Vec<u8>>> {
    let bytes = package(&[("xl/worksheets/sheet1.xml", SHEET)]);
    let opened = Package::open(
        Cursor::new(bytes),
        &Limits::default(),
        &mut Diagnostics::new(),
    );
    opened.unwrap().unwrap()
}

pub(super) fn sheet() -> ExistingSheet<'static> {
    let mut opened = opened();
    let part = PartName::parse("/xl/worksheets/sheet1.xml").unwrap();
    let limits = WriteLimits::default();
    let edit = SheetEdit::open(&mut opened, &part, &limits, &mut Diagnostics::new());
    let system = DateSystem::Compatibility1900;
    let maker = Maker::new(
        Spools::Files,
        SharedSpools::new(Spools::Files),
        1 << 20,
        system,
    );
    ExistingSheet::new(edit.unwrap().unwrap(), part, system, maker)
}

/// `sheet.finish`, with the styles of a session that declared none and a
/// package that holds the same part.
pub(super) fn finished(sheet: ExistingSheet<'_>) -> Result<Finished, Stop> {
    let mut package = opened();
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut open = Open {
        package: &mut package,
        strict: false,
        limits: &limits,
        diagnostics: &mut diagnostics,
        line: 0,
        op: "cell",
    };
    sheet.finish(&mut Styles::default(), &mut open)
}

pub(super) fn run() -> Run<'static> {
    Run {
        line: 9,
        op: "merge",
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

pub(super) fn refused(stop: Stop) -> (u64, String, OpRefusal, String, Extra) {
    let Stop::Refused(refused) = stop else {
        panic!("not refused: {stop:?}");
    };
    let refused = *refused;
    (
        refused.line,
        refused.pointer,
        refused.reason,
        refused.hint,
        refused.extra,
    )
}

#[test]
fn a_value_the_engine_refuses_is_a_failure_of_the_engine() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let widths = sheet.apply(
        &mut run(),
        ExistingOp::ColumnWidth {
            first: 5,
            last: 3,
            width: Some(1.0),
        },
        READING,
        &NAME,
        &mut totals,
    );
    assert!(matches!(widths, Err(Stop::Failed(_))));
    let heights = sheet.apply(
        &mut run(),
        ExistingOp::RowHeight {
            row: 0,
            height: Some(1.0),
        },
        READING,
        &NAME,
        &mut totals,
    );
    assert!(matches!(heights, Err(Stop::Failed(_))));
    let panes = FrozenPanes::new(1, 1).unwrap();
    assert!(
        sheet
            .apply(
                &mut run(),
                ExistingOp::Freeze(panes),
                READING,
                &NAME,
                &mut totals
            )
            .is_ok()
    );
    // Nothing was counted for the values that were refused.
    assert_eq!(
        (
            totals.column_runs,
            totals.row_heights,
            sheet.held().row_heights
        ),
        (0, 0, 0)
    );
}

#[test]
fn an_unmerge_lowers_the_count_of_the_ranges_held_by_the_sheet_and_by_the_session() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let merge = |text: &str| ExistingOp::Merge(range(text));
    for text in ["A1:B2", "D1:E2", "A1:B2", "G1:H2", "J1:K2"] {
        sheet
            .apply(&mut run(), merge(text), READING, &NAME, &mut totals)
            .unwrap();
    }
    assert_eq!((sheet.held().merges, totals.merges), (5, 5));
    // Both ranges with the corners `A1:B2` are removed by one `unmerge`.
    let unmerge = ExistingOp::Unmerge(range("B2:A1"));
    sheet
        .apply(&mut run(), unmerge, READING, &NAME, &mut totals)
        .unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (3, 3));
    // A range removed and merged again is held once.
    sheet
        .apply(&mut run(), merge("A1:B2"), READING, &NAME, &mut totals)
        .unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (4, 4));
    totals.remove(sheet.held());
    assert_eq!(totals.merges, 0);
}

#[test]
fn finish_returns_the_edit_when_its_ranges_are_merged_and_an_error_for_the_ranges_refused() {
    let mut ok = sheet();
    let mut totals = Totals::default();
    let merge = ExistingOp::Merge(range("A1:B2"));
    ok.apply(&mut run(), merge, READING, &NAME, &mut totals)
        .unwrap();
    assert!(finished(ok).is_ok());
    let mut overlapping = sheet();
    for (line, text) in [(3, "A1:B2"), (5, "B2:C3")] {
        let mut run = Run {
            line,
            op: "merge",
            cuts: Vec::new(),
            formulas: false,
            changes: 0,
        };
        let merge = ExistingOp::Merge(range(text));
        overlapping
            .apply(&mut run, merge, READING, &NAME, &mut totals)
            .unwrap();
    }
    let stop = finished(overlapping).err().unwrap();
    let expected = (
        5,
        "/range".to_owned(),
        OpRefusal::MergeOverlap,
        "A1:B2".to_owned(),
        Extra::default(),
    );
    assert_eq!(refused(stop), expected);
}

#[test]
fn removing_what_an_existing_sheet_holds_subtracts_its_merges_runs_and_rows() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let ops = [
        ExistingOp::Merge(range("A1:B2")),
        ExistingOp::ColumnWidth {
            first: 1,
            last: 2,
            width: None,
        },
        ExistingOp::ColumnWidth {
            first: 4,
            last: 4,
            width: Some(3.0),
        },
        ExistingOp::RowHeight {
            row: 3,
            height: Some(2.0),
        },
        ExistingOp::RowHeight {
            row: 3,
            height: None,
        },
    ];
    for op in ops {
        sheet
            .apply(&mut run(), op, READING, &NAME, &mut totals)
            .unwrap();
    }
    let counted = |totals: &Totals| (totals.merges, totals.column_runs, totals.row_heights);
    assert_eq!(counted(&totals), (1, 2, 1));
    assert_eq!(
        (
            sheet.held().merges,
            sheet.held().column_runs,
            sheet.held().row_heights
        ),
        (1, 2, 1)
    );
    totals.remove(sheet.held());
    assert_eq!(counted(&totals), (0, 0, 0));
}

#[test]
fn the_range_of_a_merge_that_clears_values_is_counted_and_an_unmerge_removes_it() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let clear = ExistingOp::ClearMerge(range("D1:E2"));
    sheet
        .apply(&mut run(), clear, READING, &NAME, &mut totals)
        .unwrap();
    let merge = ExistingOp::Merge(range("G1:H2"));
    sheet
        .apply(&mut run(), merge, READING, &NAME, &mut totals)
        .unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (2, 2));
    let unmerge = ExistingOp::Unmerge(range("D1:E2"));
    sheet
        .apply(&mut run(), unmerge, READING, &NAME, &mut totals)
        .unwrap();
    assert_eq!((sheet.held().merges, totals.merges), (1, 1));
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
fn the_data_validations_of_an_existing_sheet_spill_at_the_limit_of_the_maker() {
    let made = Cell::new(0);
    let mut factory = Counting(&made);
    let (spools, _) = split(Sink::Bytes(&mut factory));
    // The rules spill from the first byte, and the parts of the session at
    // the default limit, which one rule does not reach.
    let system = DateSystem::Compatibility1900;
    let maker = Maker::new(spools.clone(), SharedSpools::new(spools), 0, system);
    let mut package = opened();
    let name = PartName::parse("/xl/worksheets/sheet1.xml").unwrap();
    let index = package.parts().iter().position(|part| *part.name() == name);
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let made_of = (system, maker);
    let opened = ExistingSheet::open(
        &mut package,
        index.unwrap(),
        &limits,
        &mut diagnostics,
        made_of,
    );
    let rule = ValidationOp {
        range: range("A1"),
        kind: ValidationKind::Custom("1".to_owned()),
        allow_blank: true,
        prompt: None,
        alert: Alert::Hidden,
    };
    let op = ExistingOp::DataValidation(rule);
    let mut totals = Totals::default();
    let added = opened
        .unwrap()
        .apply(&mut run(), op, READING, &NAME, &mut totals);
    assert!(added.is_ok());
    assert_eq!(made.get(), 1);
}
