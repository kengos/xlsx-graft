//! What the sheets of a session may hold in all, and [`Totals`], the counts
//! the limits are held against. A session keeps what each sheet holds until it
//! saves, so the limits are on the session and not on each sheet.

use super::op_run::Run;
use super::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;

/// The most merged ranges the sheets of a session hold in all: the most one
/// sheet may hold in Excel, which `MergedCells::new` also refuses.
pub(super) const MAX_MERGES: usize = 262_144;

/// The most runs of columns that have a width the sheets of a session hold in
/// all.
pub(super) const MAX_COLUMN_RUNS: usize = 65_536;

/// The most rows of the sheets of a session that an op gave a height, in all:
/// the session keeps the number of each until it saves.
pub(super) const MAX_ROW_HEIGHTS: usize = 65_536;

/// The most tables that `addTable` ops add to the sheets of a session in all:
/// the session keeps each until it saves.
pub(super) const MAX_TABLES: usize = 1_024;

/// The most columns the tables that `addTable` ops add to the sheets of a
/// session have in all: the session keeps the name of each, of at most 255
/// UTF-16 code units, until it saves.
pub(super) const MAX_TABLE_COLUMNS: usize = 16_384;

/// The most links that `hyperlink` ops add to the sheets of a session in all,
/// and that one sheet they add one to holds: the most a sheet may hold in Excel.
pub(super) const MAX_LINKS: usize = 65_530;

/// The most notes that `note` ops add to the sheets of a session in all: the
/// session keeps each until it saves. The engine leaves numbers for the frames of
/// as many in the part a sheet has.
pub(super) const MAX_NOTES: usize = 65_536;

/// The most bytes the links that `hyperlink` ops and the notes that `note` ops add
/// to the sheets of a session take in all, each as `held_size.rs` counts it, and
/// with them the relationships an existing sheet has when a link adds one to it:
/// the session keeps each until it saves, and its own verification reads no
/// Relationships part past 16 MiB.
pub(super) const MAX_HELD_TEXT: usize = 15 * 1024 * 1024;

/// The most sheets of a session that are written rows at once: each holds the
/// state of a compressor and a buffer, about 0.45 MiB, until the session
/// saves.
pub(super) const MAX_SHEETS_WITH_ROWS: usize = 8;

/// What the sheets of a session that were added or opened and not deleted
/// hold in all.
#[derive(Default)]
pub(super) struct Totals {
    /// The merged ranges.
    pub(super) merges: usize,
    /// The runs of columns that have a width.
    pub(super) column_runs: usize,
    /// The sheets that were written a row or a cell.
    pub(super) sheets_with_rows: usize,
    /// The rows of the sheets the workbook had that an op gave a height.
    pub(super) row_heights: usize,
    /// The tables that `addTable` ops added.
    pub(super) tables: usize,
    /// The columns of those tables.
    pub(super) table_columns: usize,
    /// The links that `hyperlink` ops added.
    pub(super) links: usize,
    /// The notes that `note` ops added.
    pub(super) notes: usize,
    /// The bytes those links and notes take.
    pub(super) held_text: usize,
}

/// What the sheet a link is added to holds besides the links the session
/// counts.
#[derive(Default)]
pub(super) struct LinkedSheet {
    /// The links of the sheet, the one added included.
    pub(super) links: usize,
    /// The bytes of the relationships the sheet had, when the link adds one to
    /// them.
    pub(super) relationships: usize,
}

/// What one sheet of a session holds: the counts [`Totals`] adds up.
pub(super) struct Held {
    /// The merged ranges.
    pub(super) merges: usize,
    /// The runs of columns that have a width.
    pub(super) column_runs: usize,
    /// `1` when the sheet was written a row or a cell, else `0`.
    pub(super) sheets_with_rows: usize,
    /// The rows that an op gave a height.
    pub(super) row_heights: usize,
    /// The tables that `addTable` ops added.
    pub(super) tables: usize,
    /// The columns of those tables.
    pub(super) table_columns: usize,
    /// The links that `hyperlink` ops added.
    pub(super) links: usize,
    /// The notes that `note` ops added.
    pub(super) notes: usize,
    /// The bytes those links and notes take.
    pub(super) held_text: usize,
}

impl Totals {
    /// Subtracts `held`, what a sheet the session deleted held, from the
    /// counts.
    pub(super) fn remove(&mut self, held: Held) {
        self.merges -= held.merges;
        self.column_runs -= held.column_runs;
        self.sheets_with_rows -= held.sheets_with_rows;
        self.row_heights -= held.row_heights;
        self.tables -= held.tables;
        self.table_columns -= held.table_columns;
        self.links -= held.links;
        self.notes -= held.notes;
        self.held_text -= held.held_text;
    }

    /// Counts one more merged range, for the op `run`.
    ///
    /// # Errors
    ///
    /// `merges_too_many` when the sheets of the session hold the most ranges
    /// already; nothing is counted then.
    pub(super) fn add_merge(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.merges >= MAX_MERGES {
            let reason = OpRefusal::MergesTooMany;
            return Err(too_many(run, "/range", reason, MAX_MERGES));
        }
        self.merges += 1;
        Ok(())
    }

    /// Changes the count of the runs of columns that have a width by what the
    /// op `run` changed on one sheet: the sheet held `before` runs before the
    /// op and holds `after` runs now. The count is changed before it is
    /// compared with `MAX_COLUMN_RUNS`, and stays changed when the op is
    /// refused.
    ///
    /// # Errors
    ///
    /// `column_widths_too_many` when the sheets of the session hold more than
    /// the most runs.
    pub(super) fn count_column_runs(
        &mut self,
        before: usize,
        after: usize,
        run: &Run<'_>,
    ) -> Result<(), Stop> {
        self.column_runs = self.column_runs + after - before;
        if self.column_runs > MAX_COLUMN_RUNS {
            let reason = OpRefusal::ColumnWidthsTooMany;
            return Err(too_many(run, "/columns", reason, MAX_COLUMN_RUNS));
        }
        Ok(())
    }

    /// Counts one more table of `columns` columns, for the op `run`.
    ///
    /// # Errors
    ///
    /// `tables_too_many` when the sheets of the session hold the most tables
    /// already, then `table_columns_too_many` when their tables would have
    /// more than the most columns with these; nothing is counted then.
    pub(super) fn add_table(&mut self, columns: usize, run: &Run<'_>) -> Result<(), Stop> {
        if self.tables >= MAX_TABLES {
            let reason = OpRefusal::TablesTooMany;
            return Err(too_many(run, "/op", reason, MAX_TABLES));
        }
        if self.table_columns + columns > MAX_TABLE_COLUMNS {
            let reason = OpRefusal::TableColumnsTooMany;
            return Err(too_many(run, "/columns", reason, MAX_TABLE_COLUMNS));
        }
        self.tables += 1;
        self.table_columns += columns;
        Ok(())
    }

    /// Counts a link of `bytes` bytes, for the op `run`, in place of one of
    /// `replaced` bytes that an earlier op added, on a sheet that then holds
    /// `sheet`.
    ///
    /// # Errors
    ///
    /// `hyperlinks_too_many` when the links the session adds, or those of the
    /// sheet, are more than the most; then `held_text_too_large` when the links
    /// the session adds, with the relationships of the sheet, take more than the
    /// most bytes. Nothing is counted then.
    pub(super) fn add_link(
        &mut self,
        bytes: usize,
        replaced: Option<usize>,
        sheet: &LinkedSheet,
        run: &Run<'_>,
    ) -> Result<(), Stop> {
        let links = self.links + 1 - usize::from(replaced.is_some());
        if links.max(sheet.links) > MAX_LINKS {
            let reason = OpRefusal::HyperlinksTooMany;
            return Err(too_many(run, "/op", reason, MAX_LINKS));
        }
        self.hold_text(bytes, replaced, sheet.relationships, run)?;
        self.links = links;
        Ok(())
    }

    /// Counts a note of `bytes` bytes, for the op `run`, in place of one of
    /// `replaced` bytes that an earlier op added.
    ///
    /// # Errors
    ///
    /// `notes_too_many` when the notes the session adds are more than the most; then
    /// the refusal of [`hold_text`](Self::hold_text). Nothing is counted then.
    pub(super) fn add_note(
        &mut self,
        bytes: usize,
        replaced: Option<usize>,
        run: &Run<'_>,
    ) -> Result<(), Stop> {
        let notes = self.notes + 1 - usize::from(replaced.is_some());
        if notes > MAX_NOTES {
            let reason = OpRefusal::NotesTooMany;
            return Err(too_many(run, "/op", reason, MAX_NOTES));
        }
        self.hold_text(bytes, replaced, 0, run)?;
        self.notes = notes;
        Ok(())
    }

    /// Counts `bytes` bytes more, for the op `run`, in place of `replaced` ones,
    /// beside `besides` ones that are not counted.
    ///
    /// # Errors
    ///
    /// `held_text_too_large` when they are more than the most in all. Nothing is
    /// counted then.
    fn hold_text(
        &mut self,
        bytes: usize,
        replaced: Option<usize>,
        besides: usize,
        run: &Run<'_>,
    ) -> Result<(), Stop> {
        let held_text = self.held_text + bytes - replaced.unwrap_or(0);
        if held_text + besides > MAX_HELD_TEXT {
            let reason = OpRefusal::HeldTextTooLarge;
            return Err(too_many(run, "/op", reason, MAX_HELD_TEXT));
        }
        self.held_text = held_text;
        Ok(())
    }

    /// Counts a sheet that is written its first row or cell, for the op
    /// `run`.
    ///
    /// # Errors
    ///
    /// `sheets_with_rows_too_many` when the session writes rows to the most
    /// sheets already; nothing is counted then.
    pub(super) fn open_rows_sheet(&mut self, run: &Run<'_>) -> Result<(), Stop> {
        if self.sheets_with_rows >= MAX_SHEETS_WITH_ROWS {
            let reason = OpRefusal::SheetsWithRowsTooMany;
            return Err(too_many(run, "/sheet", reason, MAX_SHEETS_WITH_ROWS));
        }
        self.sheets_with_rows += 1;
        Ok(())
    }

    /// Checks the op `run` that gives a row a height: `uncounted` is whether
    /// no op gave that row a height before. Nothing is counted.
    ///
    /// # Errors
    ///
    /// `row_heights_too_many` when `uncounted` is true and the sheets of the
    /// session hold `MAX_ROW_HEIGHTS` rows that an op gave a height already.
    pub(super) fn row_height_refusal(&self, uncounted: bool, run: &Run<'_>) -> Result<(), Stop> {
        if uncounted && self.row_heights >= MAX_ROW_HEIGHTS {
            let reason = OpRefusal::RowHeightsTooMany;
            return Err(too_many(run, "/row", reason, MAX_ROW_HEIGHTS));
        }
        Ok(())
    }
}

/// The `Stop` for the op `run` that would take what the sheets of the session
/// hold in all past `max`: the refusal `reason`, at `pointer` of the op.
fn too_many(run: &Run<'_>, pointer: &str, reason: OpRefusal, max: usize) -> Stop {
    let extra = Extra {
        max: u64::try_from(max).ok(),
        ..Extra::default()
    };
    Stop::refused_with(run.line, run.op, pointer, reason, "", extra)
}
