//! [`SheetError`]: why a worksheet value cannot be made.

use super::CellRange;
use thiserror::Error;
use xlsx_graft_cell::CellRef;

/// A value for a worksheet that Excel cannot hold: the caller's mistake,
/// refused when the value is made, so any value `new` returned can be
/// written without another check. A reason can be added later, so a
/// `match` needs a wildcard arm.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum SheetError {
    /// Columns outside 1 to 16,384 (A to XFD), or the first after the last.
    #[error("the columns {first} to {last} are not in 1 to 16384 in order")]
    ColumnRange {
        /// The first column, from 1.
        first: u16,
        /// The last column.
        last: u16,
    },
    /// A column width that is not finite, below 0 or above 255.
    #[error("the column width {width} is not a number from 0 to 255")]
    ColumnWidth {
        /// The width as the caller gave it.
        width: f64,
    },
    /// Column widths whose columns are not in ascending order without
    /// overlap (Excel rewrites overlapping `col` elements).
    #[error(
        "the columns {first} to {last} overlap or precede the columns of the previous column width"
    )]
    ColumnsOverlap {
        /// The first column of the width that breaks the order.
        first: u16,
        /// The last column of the width that breaks the order.
        last: u16,
    },
    /// A row outside 1 to 1,048,576.
    #[error("the row {row} is not in 1 to 1048576")]
    RowRange {
        /// The row as the caller gave it.
        row: u32,
    },
    /// A row height that is not finite, below 0 or above 409.
    #[error("the row height {height} is not a number from 0 to 409")]
    RowHeight {
        /// The height as the caller gave it.
        height: f64,
    },
    /// More rows or columns frozen than the sheet has to scroll: past
    /// 1,048,575 rows or 16,383 columns.
    #[error("{rows} rows and {columns} columns cannot be frozen: at most 1048575 and 16383")]
    FreezeRange {
        /// The rows as the caller gave them.
        rows: u32,
        /// The columns as the caller gave them.
        columns: u16,
    },
    /// An [`Sqref`](crate::sheet::Sqref) with no cell range.
    #[error("no cell range is given")]
    SqrefEmpty,
    /// More cell ranges than one [`Sqref`](crate::sheet::Sqref) takes.
    #[error("{count} cell ranges are more than the {limit} one element takes")]
    SqrefTooMany {
        /// How many ranges the caller gave.
        count: usize,
        /// The most one takes.
        limit: usize,
    },
    /// A merged range of one cell.
    #[error("the range {range} is one cell, which cannot be merged")]
    MergeSingleCell {
        /// The range.
        range: CellRange,
    },
    /// Two merged ranges that share a cell.
    #[error("the merged range {range} overlaps {other}")]
    MergeOverlap {
        /// The range that comes later in the order given.
        range: CellRange,
        /// The range it overlaps.
        other: CellRange,
    },
    /// More merged ranges than a sheet holds.
    #[error("{count} merged ranges are more than the {limit} a sheet holds")]
    TooManyMerges {
        /// How many ranges the caller gave; for a
        /// [`SheetEdit`](crate::sheet::SheetEdit), how many the sheet would
        /// hold after the merge.
        count: usize,
        /// The most a sheet holds.
        limit: usize,
    },
    /// A range to unmerge that the sheet does not merge.
    #[error("the range {range} is not merged")]
    MergeMissing {
        /// The range, as the caller gave it.
        range: CellRange,
    },
    /// A range to merge that shares a cell with a table of the sheet:
    /// Excel does not merge cells of a table.
    #[error("the range {range} overlaps the table {table}")]
    MergeTable {
        /// The range the caller gave.
        range: CellRange,
        /// The `ref` of the table it overlaps.
        table: CellRange,
    },
    /// A data validation to add that shares a cell with one the sheet holds:
    /// a cell has one data validation.
    #[error("the data validation of {range} overlaps the one of {other}")]
    DataValidationOverlap {
        /// The range of the rule to add.
        range: CellRange,
        /// The range of the rule the sheet holds that it shares a cell with.
        other: CellRange,
    },
    /// A range to remove the data validations of that holds no data
    /// validation.
    #[error("no data validation is in {range}")]
    DataValidationMissing {
        /// The range, as the caller gave it.
        range: CellRange,
    },
    /// A rule to remove that only partly lies in the range given: a rule is
    /// removed whole.
    #[error("only part of the rule of {rule} is in {range}")]
    RulePartlyInRange {
        /// The range the caller gave.
        range: CellRange,
        /// The smallest range that holds every range of the rule.
        rule: CellRange,
    },
    /// One list of rules of the sheet (that of SpreadsheetML itself or that of
    /// the x14 extension) has, or would have with the rule to add, more cell
    /// ranges than are held. The ranges of removed rules count.
    #[error("a list of rules of the sheet can have at most {limit} cell ranges")]
    RuleRangesTooMany {
        /// The most ranges held of one list.
        limit: usize,
    },
    /// A sheet protection password with no character.
    #[error("the sheet protection password is empty")]
    PasswordEmpty,
    /// A password longer than 255 UTF-16 code units.
    #[error("the sheet protection password is {length} UTF-16 code units, at most 255")]
    PasswordTooLong {
        /// The length in UTF-16 code units.
        length: usize,
    },
    /// A spin count of 0 or past 10,000,000.
    #[error("the spin count {spin_count} is not in 1 to 10000000")]
    SpinCount {
        /// The spin count as the caller gave it.
        spin_count: u32,
    },
    /// A value that a cell cannot hold, given to
    /// [`SheetEdit::set_cell`](crate::sheet::SheetEdit::set_cell).
    #[error("the value of the cell {at} is refused: {reason}")]
    CellValue {
        /// The cell the value was given for.
        at: CellRef,
        /// Why the value was refused.
        reason: CellValueReason,
    },
    /// A second call to
    /// [`SheetEdit::append_rows`](crate::sheet::SheetEdit::append_rows): a
    /// `SheetEdit` takes one append, also when the rows of the first had no
    /// cell.
    #[error("the rows are already appended")]
    RowsAppended,
    /// Rows to append whose first written row (a row with a cell or a height)
    /// is not after the last row of the sheet
    /// ([`SheetEdit::last_row`](crate::sheet::SheetEdit::last_row)).
    #[error("the appended rows start at row {first}, which is not after row {last}")]
    AppendOverlap {
        /// The first row written of the rows appended.
        first: u32,
        /// The last row of the sheet when `append_rows` was called.
        last: u32,
    },
    /// A call that touches a row of the appended rows (the first of them or
    /// any after it): the appended rows are written as they were made.
    #[error("the row {row} is in the appended rows, which start at row {first}")]
    RowInAppended {
        /// The row the call touches: for
        /// [`SheetEdit::clear_merged_values`](crate::sheet::SheetEdit::clear_merged_values),
        /// the last row of its range.
        row: u32,
        /// The first row written of the appended rows.
        first: u32,
    },
    /// A call that changes the rows of `sheetData`
    /// ([`set_cell`](crate::sheet::SheetEdit::set_cell),
    /// [`set_cell_style`](crate::sheet::SheetEdit::set_cell_style),
    /// [`set_row_height`](crate::sheet::SheetEdit::set_row_height),
    /// [`append_rows`](crate::sheet::SheetEdit::append_rows),
    /// [`clear_merged_values`](crate::sheet::SheetEdit::clear_merged_values) or a
    /// second [`replace_rows`](crate::sheet::SheetEdit::replace_rows)) after
    /// `replace_rows`: the rows were replaced by the rows a `RowsWriter` wrote.
    #[error("the rows of sheetData are replaced")]
    RowsReplaced,
    /// [`SheetEdit::replace_rows`](crate::sheet::SheetEdit::replace_rows)
    /// after [`set_cell`](crate::sheet::SheetEdit::set_cell),
    /// [`set_cell_style`](crate::sheet::SheetEdit::set_cell_style),
    /// [`set_row_height`](crate::sheet::SheetEdit::set_row_height),
    /// [`append_rows`](crate::sheet::SheetEdit::append_rows) (also with no
    /// row to write) or
    /// [`clear_merged_values`](crate::sheet::SheetEdit::clear_merged_values).
    #[error("the rows of sheetData are already edited, so they cannot be replaced")]
    RowsEdited,
}

/// Why [`SheetEdit::set_cell`](crate::sheet::SheetEdit::set_cell) refused a
/// value: the reasons of `xlsx_graft_cell::CellError` that come from the
/// value and the cell `at` alone (not from writing, which `apply` does later).
/// A reason can be added later, so a `match` needs a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CellValueReason {
    /// A number that is not finite (NaN or an infinity).
    #[error("the number is not finite")]
    NotFinite,
    /// An integer whose absolute value is past 2^53.
    #[error("the integer is past 2^53")]
    InexactInteger,
    /// A date, date-time or elapsed time that has no serial date-time in the
    /// date system.
    #[error("the date or time has no serial date-time in the date system")]
    DateOutOfRange,
    /// An array formula whose last cell is above or to the left of the cell
    /// it is written in.
    #[error(
        "the last cell of the array formula is above or to the left of the cell the formula is written in"
    )]
    ArrayRange,
}
