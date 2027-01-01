//! `accepted`: the ops refused for a sheet the workbook had, and the ops
//! accepted as an `ExistingOp`.

use super::ExistingOp;
use crate::write::content_op::{CellOp, ContentOp};
use crate::write::links::Refused;
use serde_json::json;
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::CellRange;

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn cell() -> ContentOp {
    ContentOp::Cell(CellOp {
        at: CellRef::parse("A1").unwrap(),
        replace_format: false,
        tagged: json!({"value": 1}),
    })
}

/// The op taken, no link of which is looked up.
fn accepted(op: ContentOp, worksheet: bool) -> Result<ExistingOp, Refused> {
    super::accepted(op, (worksheet, false), |_| {
        unreachable!("a link was looked up")
    })
}

fn refusal(op: ContentOp, worksheet: bool) -> Option<Refused> {
    accepted(op, worksheet).err()
}

#[test]
fn the_rows_op_and_the_sheets_that_are_not_worksheets_are_refused_before_the_part_is_read() {
    let rows = || ContentOp::Rows(Vec::new());
    let keep = || ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: false,
    };
    assert_eq!(
        refusal(rows(), true),
        Some(("/sheet", OpRefusal::RowsOnExistingSheet, ""))
    );
    assert_eq!(
        refusal(rows(), false),
        Some(("/sheet", OpRefusal::RowsOnExistingSheet, ""))
    );
    assert_eq!(
        refusal(cell(), false),
        Some(("/sheet", OpRefusal::NotWorksheet, ""))
    );
    assert!(refusal(cell(), true).is_none());
    assert_eq!(
        refusal(keep(), false),
        Some(("/sheet", OpRefusal::NotWorksheet, ""))
    );
    assert_eq!(refusal(keep(), true), None);
    assert_eq!(refusal(ContentOp::Unprotect, true), None);
}

#[test]
fn the_ops_that_write_rows_and_the_merge_that_clears_values_are_accepted_on_a_worksheet_and_refused_as_not_worksheet_otherwise()
 {
    let line = || br#"{"op":"appendRows"}"#.to_vec();
    assert!(matches!(
        accepted(ContentOp::AppendRows(line()), true),
        Ok(ExistingOp::AppendRows(bytes)) if bytes == line()
    ));
    assert!(matches!(
        accepted(ContentOp::ReplaceRows(line()), true),
        Ok(ExistingOp::ReplaceRows(bytes)) if bytes == line()
    ));
    let clear = || ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: true,
    };
    assert!(matches!(
        accepted(clear(), true),
        Ok(ExistingOp::ClearMerge(clear)) if clear == range("A1:B2")
    ));
    let not_worksheet = Some(("/sheet", OpRefusal::NotWorksheet, ""));
    assert_eq!(refusal(ContentOp::AppendRows(line()), false), not_worksheet);
    assert_eq!(
        refusal(ContentOp::ReplaceRows(line()), false),
        not_worksheet
    );
    assert_eq!(refusal(clear(), false), not_worksheet);
}

#[test]
fn a_cell_op_is_accepted_whole() {
    let Ok(ExistingOp::Cell(accepted)) = accepted(cell(), true) else {
        panic!("not accepted");
    };
    assert_eq!(accepted.at, CellRef::parse("A1").unwrap());
    assert!(!accepted.replace_format);
    assert_eq!(accepted.tagged, json!({"value": 1}));
}

#[test]
fn the_ops_that_change_the_layout_are_accepted_as_the_matching_existing_op() {
    let merge = ContentOp::Merge {
        range: range("A1:B2"),
        clear_values: false,
    };
    assert!(matches!(
        accepted(merge, true),
        Ok(ExistingOp::Merge(merge)) if merge == range("A1:B2")
    ));
    let unmerge = ContentOp::Unmerge(range("C3:D4"));
    assert!(matches!(
        accepted(unmerge, true),
        Ok(ExistingOp::Unmerge(unmerge)) if unmerge == range("C3:D4")
    ));
    let width = ContentOp::ColumnWidth {
        first: 2,
        last: 3,
        width: Some(4.5),
    };
    assert!(matches!(
        accepted(width, true),
        Ok(ExistingOp::ColumnWidth {
            first: 2,
            last: 3,
            width: Some(4.5)
        })
    ));
    let height = ContentOp::RowHeight {
        row: 7,
        height: None,
    };
    assert!(matches!(
        accepted(height, true),
        Ok(ExistingOp::RowHeight {
            row: 7,
            height: None
        })
    ));
    assert!(matches!(
        accepted(ContentOp::Unprotect, true),
        Ok(ExistingOp::Unprotect)
    ));
}
