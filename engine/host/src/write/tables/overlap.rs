//! The refusals of a table added whose range shares a cell with another range
//! of its sheet: [`apart`] for the tables, [`off_merges`] for the merged
//! ranges and [`off_filters`] for the auto filter. Each finds the pair that is
//! first from the top row of the sheet down, in O((n + k) log 16,384) for n
//! ranges and k tables.

use super::PlacedTable;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, overlap_indices};

/// A range of the sheet that is no table's, with the line of the op that gave
/// it; `None` for one the part has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::write) struct Taken {
    pub(in crate::write) range: CellRange,
    pub(in crate::write) line: Option<u64>,
}

/// Checks that the tables added `tables`, in the order of their ops, share no
/// cell with each other nor with the tables `part` of the sheet.
///
/// # Errors
///
/// `table_overlap` at the `/at` of the op of the table, of two added the
/// later one's, with the range of the other as the hint.
pub(in crate::write) fn apart(part: &[CellRange], tables: &[PlacedTable]) -> Result<(), Stop> {
    let given: Vec<CellRange> = tables.iter().map(|placed| placed.table.range).collect();
    let Some((later, earlier)) = overlap_indices(part, &given) else {
        return Ok(());
    };
    let table = later.checked_sub(part.len()).and_then(|at| tables.get(at));
    let other = part.iter().chain(&given).nth(earlier);
    refused(table.zip(other).map(|(table, other)| {
        let reason = OpRefusal::TableOverlap;
        Stop::refused(table.line, "addTable", "/at", reason, &other.to_string())
    }))
}

/// Checks that the tables added `tables`, which [`apart`] took, share no cell
/// with the ranges `merges` the sheet merges.
///
/// # Errors
///
/// `merge_table` at the `/range` of the `merge` op that gave the merged range,
/// with the range of the table as the hint, or, for a range the part merges,
/// `table_merge` at the `/at` of the op of the table, with the merged range as
/// the hint.
pub(in crate::write) fn off_merges(merges: &[Taken], tables: &[PlacedTable]) -> Result<(), Stop> {
    refused(
        shared(merges, tables).map(|(merge, placed)| match merge.line {
            Some(line) => {
                let hint = placed.table.range.to_string();
                Stop::refused(line, "merge", "/range", OpRefusal::MergeTable, &hint)
            }
            None => {
                let (hint, reason) = (merge.range.to_string(), OpRefusal::TableMerge);
                Stop::refused(placed.line, "addTable", "/at", reason, &hint)
            }
        }),
    )
}

/// Checks that the tables added `tables`, which [`apart`] took, share no cell
/// with the ranges `filters` of the auto filter of the sheet.
///
/// # Errors
///
/// `auto_filter_table` at the `/range` of the `autoFilter` op, with the range
/// of the table as the hint, or, for a filter the part has, at the `/at` of the
/// op of the table, with the range of the filter as the hint.
pub(in crate::write) fn off_filters(filters: &[Taken], tables: &[PlacedTable]) -> Result<(), Stop> {
    let reason = OpRefusal::AutoFilterTable;
    refused(
        shared(filters, tables).map(|(filter, placed)| match filter.line {
            Some(line) => {
                let hint = placed.table.range.to_string();
                Stop::refused(line, "autoFilter", "/range", reason, &hint)
            }
            None => {
                let hint = filter.range.to_string();
                Stop::refused(placed.line, "addTable", "/at", reason, &hint)
            }
        }),
    )
}

/// The first of `others` and `tables` that share a cell; no two of `tables`
/// do.
fn shared<'a>(others: &[Taken], tables: &'a [PlacedTable]) -> Option<(Taken, &'a PlacedTable)> {
    let held: Vec<CellRange> = others.iter().map(|taken| taken.range).collect();
    let given: Vec<CellRange> = tables.iter().map(|placed| placed.table.range).collect();
    let (table, other) = overlap_indices(&held, &given)?;
    let table = tables.get(table.checked_sub(held.len())?)?;
    Some((*others.get(other)?, table))
}

/// The refusal `found` as an error.
fn refused(found: Option<Stop>) -> Result<(), Stop> {
    found.map_or(Ok(()), Err)
}
