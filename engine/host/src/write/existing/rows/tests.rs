//! `SheetRows` and the `appendRows` and `replaceRows` ops of an
//! `ExistingSheet`: what the ops that change the rows refuse after an
//! `appendRows` or `replaceRows` op named the sheet, the rows the sheet gives
//! to its edit when it is finished, and the sheets the session writes rows to.

use super::super::tests::{READING, finished, refused, sheet};
use super::super::{ExistingOp, ExistingSheet};
use super::RowsWritten;
use crate::write::op_run::Run;
use crate::write::report::RowsOp;
use crate::write::stop::{Extra, Stop};
use crate::write::totals::Totals;
use xlsx_graft_diagnostics::OpRefusal;

fn run(line: u64, op: &'static str) -> Run<'static> {
    Run {
        line,
        op,
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

/// An `appendRows` op for the sheet `S` that gives the rows `rows` (a JSON
/// array).
fn append(rows: &str) -> ExistingOp {
    let line = format!(r#"{{"op":"appendRows","sheet":"S","rows":{rows}}}"#);
    ExistingOp::AppendRows(line.into_bytes())
}

/// A `replaceRows` op for the sheet `S` that gives the rows `rows` (a JSON
/// array).
fn replace(rows: &str) -> ExistingOp {
    let line = format!(r#"{{"op":"replaceRows","sheet":"S","rows":{rows}}}"#);
    ExistingOp::ReplaceRows(line.into_bytes())
}

/// Applies `op` as the op `name` of line `line` to `sheet`.
fn apply(
    sheet: &mut ExistingSheet<'_>,
    op: ExistingOp,
    (line, name): (u64, &'static str),
    totals: &mut Totals,
) -> Result<(), Stop> {
    sheet.apply(&mut run(line, name), op, READING, &String::new, totals)
}

/// What `SheetRows::refusal` of `sheet` gives for a `cell` op on line 7 that
/// writes to the row `row` (`/r` the pointer of `rows_replaced`, `/a` that of
/// `row_in_appended_rows`): the line, the pointer, the reason and the numbers;
/// `None` when the row is accepted.
fn refusal(sheet: &ExistingSheet<'_>, row: u32) -> Option<(u64, String, OpRefusal, Extra)> {
    let stop = sheet
        .rows
        .refusal(&run(7, "cell"), row, ("/r", "/a"))
        .err()?;
    let (line, pointer, reason, _, extra) = refused(stop);
    Some((line, pointer, reason, extra))
}

#[test]
fn a_sheet_that_no_appendrows_or_replacerows_named_refuses_no_row_and_has_no_writer() {
    let sheet = sheet();
    assert_eq!(refusal(&sheet, 1), None);
    assert_eq!(sheet.rows.held(), 0);
    let done = finished(sheet).unwrap();
    assert!(done.rows.is_none());
}

#[test]
fn after_appendrows_the_rows_from_the_first_row_written_are_refused_and_the_rows_above_it_are_not()
{
    let mut sheet = sheet();
    let mut totals = Totals::default();
    let rows = r#"[{"row":10,"cells":[1]},{"row":12,"cells":[1]}]"#;
    apply(&mut sheet, append(rows), (2, "appendRows"), &mut totals).unwrap();
    assert_eq!(refusal(&sheet, 9), None);
    let extra = |row| Extra {
        row: Some(row),
        first_row: Some(10),
        ..Extra::default()
    };
    let expected = |row| {
        Some((
            7,
            String::from("/a"),
            OpRefusal::RowInAppendedRows,
            extra(row),
        ))
    };
    assert_eq!(refusal(&sheet, 10), expected(10));
    assert_eq!(refusal(&sheet, 11), expected(11));
    assert_eq!(refusal(&sheet, 1_048_576), expected(1_048_576));
    // The sheet has one writer, and the session counts the sheet once.
    assert_eq!((sheet.rows.held(), totals.sheets_with_rows), (1, 1));
}

#[test]
fn after_appendrows_ops_that_wrote_no_row_every_row_is_accepted_and_the_sheet_with_a_writer_is_counted_once()
 {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    apply(&mut sheet, append("[]"), (2, "appendRows"), &mut totals).unwrap();
    let rows = r#"[{"cells":[]},{"cells":[]}]"#;
    apply(&mut sheet, append(rows), (3, "appendRows"), &mut totals).unwrap();
    assert_eq!(refusal(&sheet, 1), None);
    assert_eq!(refusal(&sheet, 1_000), None);
    assert_eq!((sheet.rows.held(), totals.sheets_with_rows), (1, 1));
    // The rows with no cell and no height are not written.
    let written = finished(sheet).unwrap().rows.unwrap();
    assert_eq!((written.op, written.rows), (RowsOp::AppendRows, None));
}

#[test]
fn after_replacerows_every_row_is_refused_at_the_pointer_given_for_rows_replaced() {
    let mut sheet = sheet();
    let mut totals = Totals::default();
    apply(&mut sheet, replace("[]"), (2, "replaceRows"), &mut totals).unwrap();
    let expected = Some((
        7,
        String::from("/r"),
        OpRefusal::RowsReplaced,
        Extra::default(),
    ));
    assert_eq!(refusal(&sheet, 1), expected);
    assert_eq!(refusal(&sheet, 5_000), expected);
    // An op with no row makes no writer.
    assert_eq!((sheet.rows.held(), totals.sheets_with_rows), (0, 0));
}

#[test]
fn a_replacerows_after_an_appendrows_that_wrote_no_row_and_an_appendrows_after_a_replacerows_are_refused()
 {
    let numbers = |stop: Stop| {
        let (line, pointer, reason, hint, extra) = refused(stop);
        (line, pointer, reason, hint, extra)
    };
    let edited = (
        5,
        String::new(),
        OpRefusal::RowsEdited,
        String::new(),
        Extra::default(),
    );
    let replaced = (
        6,
        String::new(),
        OpRefusal::RowsReplaced,
        String::new(),
        Extra::default(),
    );
    let mut totals = Totals::default();
    // An `appendRows` is a change of the rows, though it wrote no row.
    let mut appended = sheet();
    apply(&mut appended, append("[]"), (2, "appendRows"), &mut totals).unwrap();
    let stop = apply(
        &mut appended,
        replace("[]"),
        (5, "replaceRows"),
        &mut totals,
    );
    assert_eq!(numbers(stop.unwrap_err()), edited);
    let mut replacing = sheet();
    apply(
        &mut replacing,
        replace("[]"),
        (2, "replaceRows"),
        &mut totals,
    )
    .unwrap();
    apply(
        &mut replacing,
        replace("[]"),
        (3, "replaceRows"),
        &mut totals,
    )
    .unwrap();
    let stop = apply(&mut replacing, append("[]"), (6, "appendRows"), &mut totals);
    assert_eq!(numbers(stop.unwrap_err()), replaced);
}

#[test]
fn a_sheet_that_is_finished_gives_its_rows_to_its_edit_and_says_which_op_wrote_them() {
    let mut totals = Totals::default();
    let mut appended = sheet();
    let rows = r#"[{"cells":[1]},{"row":4,"cells":[1,2]}]"#;
    apply(&mut appended, append(rows), (2, "appendRows"), &mut totals).unwrap();
    let RowsWritten { op, rows } = finished(appended).unwrap().rows.unwrap();
    assert_eq!((op, rows), (RowsOp::AppendRows, Some((1, 4))));
    let mut replaced = sheet();
    let rows = r#"[{"row":2,"cells":[1]}]"#;
    apply(
        &mut replaced,
        replace(rows),
        (2, "replaceRows"),
        &mut totals,
    )
    .unwrap();
    let RowsWritten { op, rows } = finished(replaced).unwrap().rows.unwrap();
    assert_eq!((op, rows), (RowsOp::ReplaceRows, Some((2, 2))));
    let mut emptied = sheet();
    apply(&mut emptied, replace("[]"), (2, "replaceRows"), &mut totals).unwrap();
    let RowsWritten { op, rows } = finished(emptied).unwrap().rows.unwrap();
    assert_eq!((op, rows), (RowsOp::ReplaceRows, None));
}

#[test]
fn the_ninth_sheet_given_rows_is_refused_and_a_sheet_with_a_writer_is_counted_once() {
    let mut totals = Totals::default();
    let mut sheets: Vec<ExistingSheet<'static>> = (0..8).map(|_| sheet()).collect();
    for sheet in &mut sheets {
        let rows = r#"[{"cells":[1]}]"#;
        apply(sheet, append(rows), (2, "appendRows"), &mut totals).unwrap();
        // A second `appendRows` on the same sheet does not count it again.
        apply(sheet, append(rows), (3, "appendRows"), &mut totals).unwrap();
    }
    assert_eq!(totals.sheets_with_rows, 8);
    let mut ninth = sheet();
    let stop = apply(
        &mut ninth,
        replace(r#"[{"cells":[1]}]"#),
        (4, "replaceRows"),
        &mut totals,
    );
    let (line, pointer, reason, _, extra) = refused(stop.unwrap_err());
    assert_eq!(
        (line, pointer.as_str(), reason),
        (4, "/sheet", OpRefusal::SheetsWithRowsTooMany)
    );
    assert_eq!(extra.max, Some(8));
    // The ninth sheet still accepts a `replaceRows` op with no row, which makes
    // no writer.
    apply(&mut ninth, replace("[]"), (5, "replaceRows"), &mut totals).unwrap();
    assert_eq!(ninth.held().sheets_with_rows, 0);
    assert_eq!(sheets[0].held().sheets_with_rows, 1);
    totals.remove(sheets.remove(0).held());
    assert_eq!(totals.sheets_with_rows, 7);
}
