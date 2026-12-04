//! A write session: the ops a caller sends as NDJSON, applied in order to a
//! workbook that is made or opened, and written when the session ends. One
//! engine serves every host, so a host reads the ops, the policy and the
//! limits the same way and gives the same [`WriteReport`].
//!
//! # The ops
//!
//! The ops are read from a [`BufRead`], one JSON object on each line, and
//! each has an `op` that names it. A line of only ASCII white space is
//! skipped, and still counts in the line numbers a diagnostic gives. A line is
//! at most [`WriteLimits::max_line_bytes`] bytes, not counting its line break
//! (`\n` or `\r\n`), and holds at most 1,024 JSON values (each object,
//! array, string, number, boolean and `null`; the keys are not counted, and
//! neither is the object that is the line itself), or, for a `rows` op, at
//! most 1,024 outside its `rows` and `columns`, whose values are not counted: a line with more is `values_too_many` (hint
//! `1024`, no pointer). A short line can write many values (`{"":0},` is 6
//! bytes for 2), so the number of bytes alone does not bound what reading it
//! takes.
//!
//! The first op is `create` or `open`, the last is `save`, and none follows
//! `save`:
//!
//! ```text
//! {"op":"open","rules":{"failOn":"warn"}}
//! {"op":"save","properties":{"modified":"2026-11-30T12:00:00Z"}}
//! ```
//!
//! - `create` makes a new workbook from the engine's built-in blank one, and
//!   takes no input workbook. `default` may give the `font` of its cell format
//!   0 (`name` and `size`, both needed) and the `rowHeight` of its worksheets.
//!   The workbook has no sheet until its first `addSheet` adds one: a
//!   `renameSheet`, `deleteSheet`, `moveSheet`, `setSheetState`,
//!   `activateSheet`, `setDefinedName`, `removeDefinedName` or `save` before
//!   it is `no_sheet_added` (`style` is allowed; an op name the engine does
//!   not know is `unknown_value`).
//! - `open` edits the input workbook, which a session that opens it is given.
//! - `save` writes the workbook. `properties` may give the dates `created`
//!   and `modified`, each as `YYYY-MM-DDThh:mm:ssZ` (UTC): the engine reads no
//!   clock. With one of them given, the other is the same date. For an opened
//!   workbook only `modified` may be given: its `created` date is kept.
//! - `create` and `open` may take `rules`, the rules of
//!   [`prepare`](crate::prepare). A fault of the rules is reported as
//!   `rules_invalid` or `target_invalid`, with the `line` of the op and the
//!   `pointer` `/rules` in the location.
//!
//! - `addSheet` adds a sheet, with its `name` and, counted from 1, its
//!   `position` (last when it is not given). `renameSheet` gives the `sheet`
//!   a new `name`, `deleteSheet` deletes it, `moveSheet` moves it to a
//!   `position`, `setSheetState` makes it `visible`, `hidden` or
//!   `veryHidden` as its `state`, and `activateSheet` makes it the active
//!   sheet. A sheet is named as the workbook names it, letter case aside.
//!   `setDefinedName` sets the defined `name` to a `formula` (written without
//!   a leading `=`), scoped to the sheet `scope` or, when that is not given,
//!   the workbook, and `removeDefinedName` removes it. The first `addSheet` of
//!   a created workbook replaces its built-in sheet and may give no position
//!   but 1. The result's `sheets` lists the sheets the workbook has.
//! - `style` declares a style under a `name` (a string of one or more
//!   characters, compared as written): the groups `font`, `fill`, `border`,
//!   `numberFormat`, `alignment` and `protection` state what it changes, each
//!   value checked against the range its key takes. A color is a string
//!   `#RRGGBB` or an object `{"theme": 0 to 11, "tint": -1 to 1}`. A name is
//!   declared once, and declaring a style changes nothing in the workbook. It
//!   is taken before the first `addSheet` of a created workbook too.
//!
//! # The ops that write a sheet the session added
//!
//! `rows`, `cell`, `merge`, `columnWidth`, `freezePanes` and `protectSheet`
//! write to the sheet they name as `sheet` (letter case aside) when the
//! session added it with `addSheet` and has not deleted it; a `renameSheet`
//! keeps what the sheet holds. A `rows` op that names a sheet the workbook had
//! before the session is refused as `rows_on_existing_sheet`, and a `cell` op
//! as `sheet_not_added`; the other four write to such a sheet too, as
//! `existing.rs` says. A name that is no sheet of the workbook is
//! `sheet_missing`. A sheet the session added holds no value, width, merge,
//! row height or protection to change, so `clearValues: true`, `width: null`
//! and `replaceFormat: true` are refused as `clear_on_added_sheet`,
//! `width_reset_on_added_sheet` and `format_replace_on_added_sheet`, and
//! `unmerge`, `rowHeight` and `unprotectSheet` as `unmerge_on_added_sheet`,
//! `row_height_on_added_sheet` and `unprotect_on_added_sheet`.
//!
//! - `rows` writes the `rows` of a batch, and may give the `columns` that
//!   say the type and cell format of columns 1, 2, …; the shape, the types
//!   and the tags are in `docs/rows-json.md`. A row that leaves out its `row`
//!   is the row after the row before it, and the first row of a `rows` op is
//!   the row after the last row the sheet was given. A row is written when it
//!   is given, so the rows must come from the top of the sheet to the bottom:
//!   a row that is not after the last one is `row_out_of_order`, with its
//!   `row` and `lastRow`. The line is read one row at a time, each row pushed
//!   to the sheet as it is read, so the faults of a `rows` op come in the order
//!   of the document: the keys of the op, its `columns`, whether `rows` is there
//!   and an array, then each row from the first (a refusal of row 2,
//!   `row_out_of_order`, comes before a fault of row 3). The rows before the
//!   one with the fault are pushed to the sheet when it is found; the session
//!   fails and writes no workbook.
//! - `cell` writes the cell `at` (`B3`) with the value and the `style` a
//!   tagged cell of a row gives (`{"op":"cell","sheet":"S","at":"B3",
//!   "number":5,"style":"Head"}`), at once: the sheet holds none of the cells
//!   of the row. A cell with no value and no `style` (`{"value":null}`) is
//!   `required`, with the hint `value`. It must be after what the sheet
//!   holds: in a row after the last row given, or, in the row a `cell` op
//!   opened, in a column after the last cell's; any other cell is
//!   `cell_behind_rows` with the `lastRow` and, in the open row, the
//!   `lastColumn`. The open row is the row that `cell` ops are adding cells
//!   to, and it has no height. A `rows` op closes the open row, and its first
//!   row follows it.
//! - `merge` merges the `range` (`A1:B2`; one cell is `single_cell_range`).
//!   The sheets of a session hold at most 262,144 ranges in all (the most one
//!   sheet may hold in Excel), because the session keeps each range until it
//!   saves, and a sheet that is deleted is no longer counted; a range past
//!   that is `merges_too_many`. A range that overlaps another is found when the
//!   workbook is saved, as `merge_overlap` at the line of the later range of
//!   the first overlap the engine finds, which is not always the first op that
//!   overlaps: a fault of another op after it is reported first.
//! - `columnWidth` gives the `columns` (`B` or `B:D`) the `width`, from 0 to
//!   255; a later op replaces the width of a column. The session keeps the
//!   columns that have a width as runs, each a column or neighbouring columns
//!   that one op gave a width, and a later op shortens or removes the runs it
//!   overlaps. The sheets of a session hold at most 65,536 runs in all, and a
//!   sheet that is deleted is no longer counted; an op that leaves more is
//!   `column_widths_too_many`.
//! - `freezePanes` freezes the first `rows` rows and `columns` columns (each
//!   0 when left out; 0 and 0 freeze nothing); the panes of a later op replace
//!   those of an earlier one.
//! - `protectSheet` protects the sheet, with the `password` (hashed with the
//!   `salt`, 16 bytes in base64 or, when left out, those of
//!   [`WriteRequest::salt`], and the `spinCount`, 100000 when left out) and
//!   what `allow` says is allowed (fifteen booleans named as the dialog of
//!   Excel names them); the protection of a later op replaces that of an
//!   earlier one.
//! - `unmerge`, `rowHeight` and `unprotectSheet` are for a sheet the workbook
//!   had: `unmerge` removes a merged range (`range`), `rowHeight` gives a
//!   `row` the `height` in points (0 to 409) or none (`null`), and
//!   `unprotectSheet` removes the protection.
//!
//! The memory a sheet takes does not grow with the number of its rows or of
//! its cells: a sheet that was given a row holds, until the session saves,
//! the state of one compressor (about 0.45 MiB with its buffers) and the bytes
//! of the row or the cell being written, which are at most 64 KiB once the row
//! is written. A workbook written to a file (`write_path`) keeps the
//! compressed rows of each sheet in a temporary file, open from the first
//! byte; one written to memory (`write_bytes`) keeps up to
//! [`part_spill_bytes`](xlsx_graft_write::WriteLimits::part_spill_bytes) of
//! them for each sheet in memory before the host's scratch storage takes them.
//! So the sheets of a session that were given a row are at most 8, the sheets
//! a session deleted not counted: a `rows` or `cell` op that gives a row to a
//! ninth sheet is `sheets_with_rows_too_many`, with `max` 8 and the pointer
//! `/sheet`. A `rows` op with no row writes no row, so the sheet it names is
//! not counted. Once the limit is reached, a sheet that holds rows is still given
//! more rows, and every sheet, with rows or not, is still given `merge`,
//! `columnWidth`, `freezePanes` and `protectSheet`.
//!
//! A `style` is added to the styles part of the workbook (the part is read,
//! or, for a workbook that has none, made from the built-in one, named
//! `/xl/styles.xml` or, when a part of the package has that name already, the
//! first of `/xl/styles2.xml`, `/xl/styles3.xml`, … that is free) when the
//! first `rows` or `cell` op uses it: a style that no op uses changes
//! nothing.
//!
//! The result's `stylesPart` counts the cell formats of the styles part of
//! the workbook written, as `cellFormats` (how many there are) and
//! `cellFormatsAdded` (how many more than the workbook had before the
//! session). The numbers are those of `xl/styles.xml`, not of the `style` ops:
//! a style used on an existing cell lays over that cell's format, so the
//! cell formats added can be more than the styles declared. `stylesPart` is
//! `null` when the result is not `ok`. A number for another list of the styles
//! part is added only for a list the writer limits, as `<list>` and
//! `<list>Added` (`fonts`, `numberFormats`). To watch the most cell formats
//! Excel opens, test `jq -e '.ok and .stylesPart.cellFormats < 60000'`: in
//! `jq`, `null < 60000` is true, so `ok` is tested too. A list that would hold
//! more items than the styles part may is `style_items_too_many`, with the
//! list's name as the hint (`cellFormats`, `fonts`, `numberFormats`) and the
//! most it may hold as `max`. The `sheets` of the result say, for each sheet,
//! whether the session `added` it and, for such a sheet, its `firstRow` and
//! `lastRow`.
//!
//! An op that is not valid is `op_invalid` and one the workbook refuses is
//! `op_refused`; the first one stops the session, and no workbook is
//! written. The `line` and the `pointer` (RFC 6901) of the location say where.

mod added;
mod apply;
mod book;
mod column_runs;
mod content_op;
mod existing;
mod fields;
mod lines;
mod op;
mod op_run;
mod report;
mod row_stream;
mod rows_fault;
mod save;
mod session;
mod sheet_op;
mod skeleton;
mod spools;
mod stop;
mod style_op;
mod styles;
mod styles_part;
mod totals;

pub use report::{SheetEntry, StylesPartReport, WriteReport};

use crate::open::open_regular;
use crate::policy::Policy;
use session::{Opener, Reader, Sink};
use std::io::{BufRead, Cursor};
use std::path::Path;
use xlsx_graft_spool::SpoolFactory;

/// What a write session reads and runs under.
pub struct WriteRequest<'a> {
    /// The ops, one JSON object on each line.
    pub ops: &'a mut dyn BufRead,
    /// The host's policy: its limits and how strict the result is.
    pub policy: &'a Policy,
    /// The limits of the session.
    pub limits: WriteLimits,
    /// Gives 16 random bytes each time it is called. The engine reads no
    /// random source itself; an op that needs one asks the host. A
    /// `protectSheet` op that gives a password and no salt calls it once.
    pub salt: &'a mut dyn FnMut() -> [u8; 16],
}

/// The limits of a write session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteLimits {
    /// The most bytes a line of ops may take, not counting its line break:
    /// [`DEFAULT_MAX_LINE_BYTES`](Self::DEFAULT_MAX_LINE_BYTES) unless set.
    /// A `rows` op is read one row at a time (a row has at most 16,384 cells)
    /// with no JSON value tree, and any other op holds at most 1,024 values
    /// (the line's own object not counted), so what reading a line takes does not grow with the values the line
    /// writes. Measured: the peak of the whole process that writes a session
    /// of the worst ops (lines of nearly 1 MiB) is 14 to 15 MiB, which
    /// `make bench:memory` checks against `BENCH_MEMORY_OPS_PEAK_MIB`
    /// (docs/benchmarks.md).
    pub max_line_bytes: u64,
    /// The limits the engine writes under: how much of a part stays in memory
    /// and what the XML it reads is held to.
    pub edit: xlsx_graft_write::WriteLimits,
}

impl WriteLimits {
    /// The most bytes a line of ops may take unless set: 1 MiB. A caller
    /// that sends many rows splits them over several `rows` ops of at most
    /// this size. What reading a line of this size takes is in
    /// [`max_line_bytes`](WriteLimits::max_line_bytes).
    pub const DEFAULT_MAX_LINE_BYTES: u64 = 1 << 20;
}

impl Default for WriteLimits {
    fn default() -> Self {
        Self {
            max_line_bytes: Self::DEFAULT_MAX_LINE_BYTES,
            edit: xlsx_graft_write::WriteLimits::default(),
        }
    }
}

/// Runs the session `request` holds, over the workbook at `input` (none for
/// a session that creates one), and writes the workbook to `output`.
///
/// `output` is written whole or not at all: the workbook goes to a temporary
/// file in the same folder, which replaces `output` only when the session
/// ends in `ok`, and is removed otherwise, so `output` is as it was. A
/// failure to read the input or the ops, or to write the output, is the
/// report's `error`.
#[must_use]
pub fn write_path(request: WriteRequest<'_>, input: Option<&Path>, output: &Path) -> WriteReport {
    let opener = input.map(|path| -> Opener<'_> {
        Box::new(move || open_regular(path).map(|file| -> Reader<'_> { Box::new(file) }))
    });
    session::run(request, opener, Sink::Path(output)).report
}

/// Runs the session `request` holds, over the workbook `input` holds (none for
/// a session that creates one), and returns the workbook written, in memory;
/// `spools` is the scratch storage of the parts that are large. The workbook
/// is `Some` only when the report is `ok`.
#[must_use]
pub fn write_bytes(
    request: WriteRequest<'_>,
    input: Option<&[u8]>,
    spools: &mut dyn SpoolFactory,
) -> (WriteReport, Option<Vec<u8>>) {
    let opener = input.map(|bytes| -> Opener<'_> {
        Box::new(move || Ok(Box::new(Cursor::new(bytes)) as Reader<'_>))
    });
    let done = session::run(request, opener, Sink::Bytes(spools));
    (done.report, done.bytes)
}

#[cfg(test)]
mod tests;
