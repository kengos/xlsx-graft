//! [`Around`]: what a sheet holds where a table may not be, and the refusal
//! of the first overlap of it with the tables added, and with the table whose rows
//! a `replaceRows` op replaced. Excel repairs a workbook
//! in which a table shares a cell with another table or a merged range, and a
//! sheet's filter is not laid over one. The ranges of array formulas and of
//! pivot tables are not compared.

use super::PlacedTable;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, overlap_indices};

/// What a sheet holds where a table may not be.
pub(in super::super) struct Around<'a> {
    /// The ranges of the tables the sheet had, as they are when it is saved.
    pub(in super::super) tables: &'a [CellRange],
    /// The ranges the sheet had merged, none of which an op unmerged.
    pub(in super::super) merged: &'a [CellRange],
    /// The ranges that `merge` ops merge, each with the line of its op. No two
    /// of them share a cell.
    pub(in super::super) merges: &'a [(CellRange, u64)],
    /// The range of the filter the sheet has when it is saved, with the line of
    /// the `autoFilter` op that gave it; no line for the filter it had.
    pub(in super::super) filter: Option<(CellRange, Option<u64>)>,
}

impl Around<'_> {
    /// Compares the tables `added` to the sheet with one another and with what
    /// the sheet holds. The kinds are compared in the order of the errors
    /// below, and of one kind the first overlap found is reported.
    ///
    /// # Errors
    ///
    /// - `table_overlap` at the `addTable` op, the later of two: the range of
    ///   the other table.
    /// - `merge_table` at the `merge` op: the range of the table.
    /// - `table_merge` at the `addTable` op: the range the sheet had merged.
    /// - `auto_filter_table` at the `autoFilter` op, for a table the sheet had
    ///   too: the range of the table. For the filter the sheet had, at the
    ///   `addTable` op: the range of the filter.
    pub(in super::super) fn check(&self, added: &[PlacedTable]) -> Result<(), Stop> {
        let ranges: Vec<CellRange> = added.iter().map(|placed| placed.table.range).collect();
        // With no table added, only the filter of an op is to be compared, with
        // the tables the sheet had.
        let found = if added.is_empty() {
            None
        } else {
            (self.table(added, &ranges))
                .or_else(|| self.merge(&ranges))
                .or_else(|| self.merged(added, &ranges))
        };
        (found.or_else(|| self.filter(added, &ranges))).map_or(Ok(()), Err)
    }

    /// Compares `range`, which the table of the sheet has once the `replaceRows` op
    /// on line `line` replaced its rows, with what the sheet had: the ranges of
    /// the ops are compared with it by the merge of those of `merge` ops and by
    /// [`check`](Self::check).
    ///
    /// # Errors
    ///
    /// At the `replaceRows` op, in this order: `table_merge` with the first range
    /// the sheet had merged that shares a cell with `range`, and
    /// `auto_filter_table` with the range of the filter the sheet had.
    pub(in super::super) fn check_replaced(&self, range: CellRange, line: u64) -> Result<(), Stop> {
        let merged = self.merged.iter().find(|merged| merged.overlaps(range));
        let merged = merged.map(|merged| (OpRefusal::TableMerge, *merged));
        let filter = self.filter.filter(|(_, line)| line.is_none());
        let filter = filter.filter(|(filter, _)| filter.overlaps(range));
        let filter = filter.map(|(filter, _)| (OpRefusal::AutoFilterTable, filter));
        merged.or(filter).map_or(Ok(()), |(reason, other)| {
            let hint = other.to_string();
            Err(Stop::refused(line, "replaceRows", "", reason, &hint))
        })
    }

    /// Two tables that share a cell, one of them added.
    fn table(&self, added: &[PlacedTable], ranges: &[CellRange]) -> Option<Stop> {
        let (later, earlier) = overlap_indices(self.tables, ranges)?;
        let other = self.tables.iter().chain(ranges).nth(earlier)?;
        let placed = added.get(later.checked_sub(self.tables.len())?)?;
        Some(at_table(placed, OpRefusal::TableOverlap, *other))
    }

    /// The range of a `merge` op that shares a cell with a table added.
    fn merge(&self, ranges: &[CellRange]) -> Option<Stop> {
        let merges: Vec<CellRange> = self.merges.iter().map(|(range, _)| *range).collect();
        let (later, earlier) = overlap_indices(ranges, &merges)?;
        let table = ranges.get(earlier)?.to_string();
        let (_, line) = self.merges.get(later.checked_sub(ranges.len())?)?;
        let reason = OpRefusal::MergeTable;
        Some(Stop::refused(*line, "merge", "/range", reason, &table))
    }

    /// A table added that shares a cell with a range the sheet had merged.
    fn merged(&self, added: &[PlacedTable], ranges: &[CellRange]) -> Option<Stop> {
        let (later, earlier) = overlap_indices(self.merged, ranges)?;
        let placed = added.get(later.checked_sub(self.merged.len())?)?;
        let merged = self.merged.get(earlier)?;
        Some(at_table(placed, OpRefusal::TableMerge, *merged))
    }

    /// The filter of the sheet and a table that share a cell: the first of the
    /// tables the sheet had, for the filter of an op, then of those added.
    fn filter(&self, added: &[PlacedTable], ranges: &[CellRange]) -> Option<Stop> {
        let (filter, line) = self.filter?;
        let reason = OpRefusal::AutoFilterTable;
        let Some(line) = line else {
            let mut added = added.iter();
            let placed = added.find(|placed| placed.table.range.overlaps(filter))?;
            return Some(at_table(placed, reason, filter));
        };
        let mut tables = self.tables.iter().chain(ranges);
        let table = tables.find(|table| table.overlaps(filter))?.to_string();
        Some(Stop::refused(line, "autoFilter", "/range", reason, &table))
    }
}

/// The refusal `reason` of the `addTable` op of `placed`, whose table shares a
/// cell with `other`.
fn at_table(placed: &PlacedTable, reason: OpRefusal, other: CellRange) -> Stop {
    let hint = other.to_string();
    Stop::refused(placed.line, "addTable", "/at", reason, &hint)
}

#[cfg(test)]
mod tests;
