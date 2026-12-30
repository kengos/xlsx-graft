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
//! neither is the object that is the line itself), or, for a `rows`,
//! `appendRows` or `replaceRows` op, at most 1,024 outside its `rows` and
//! `columns`, whose values are not counted: a line with more is
//! `values_too_many` (hint `1024`, no pointer). A short line can write many
//! values (`{"":0},` is 6 bytes for 2), so the number of bytes alone does not
//! bound what reading it takes.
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
//! # The ops that write the content of a sheet
//!
//! `rows`, `cell`, `merge`, `columnWidth`, `freezePanes`, `protectSheet`,
//! `dataValidation` and `conditionalFormat` write to a sheet the session added
//! with `addSheet`; `cell`, `merge`, `unmerge`, `columnWidth`, `rowHeight`,
//! `freezePanes`, `protectSheet`, `unprotectSheet`, `appendRows`,
//! `replaceRows`, `dataValidation`, `conditionalFormat`,
//! `removeDataValidation` and `removeConditionalFormat` change a sheet the
//! workbook had. Each op and the faults it gives are described in the file
//! that applies it:
//!
//! - which ops write to which sheet, and the refusals of an op for the wrong
//!   kind of sheet: `engine/host/src/write/added.rs`
//! - `appendRows` and `replaceRows`, and what the ops that change the rows of a
//!   sheet the workbook had refuse after an `appendRows` or `replaceRows` op
//!   named the sheet:
//!   `engine/host/src/write/existing/rows.rs`
//! - `rows` and `cell`, and the memory a sheet takes:
//!   `engine/host/src/write/added/cells.rs`
//! - `merge`, `columnWidth`, `freezePanes` and `protectSheet` on a sheet the
//!   session added: `engine/host/src/write/added/layout.rs`
//! - `unmerge`, `rowHeight` and `unprotectSheet`, and `merge`, `columnWidth`,
//!   `freezePanes` and `protectSheet` on a sheet the workbook had:
//!   `engine/host/src/write/existing.rs`
//! - `cell` on a sheet the workbook had (a value, a cell format laid over the
//!   cell's own or replacing it, and the refusal of a value for a cell a
//!   formula owns): `engine/host/src/write/existing/cells.rs`
//! - `dataValidation` and `removeDataValidation`: the op is read in
//!   `engine/host/src/write/content_op/rules.rs` and the files under it (the
//!   keys, their types and values, the keys a `type` takes, the ranges and
//!   the counts), `engine/host/src/write/rules/validation.rs` makes the
//!   engine's rule of it, `engine/host/src/write/added/validations.rs` and
//!   `engine/host/src/write/existing/validations.rs` give it to a sheet the
//!   session added and to one the workbook had (`removeDataValidation` is
//!   refused for a sheet the session added), and
//!   `engine/host/src/write/save/rules.rs` makes the refusal found when the
//!   workbook is saved
//! - `conditionalFormat` and `removeConditionalFormat`: the op is read in the
//!   same files, and `engine/host/src/write/rules.rs` holds the rules a sheet
//!   is given and counts them against the limit of the session
//!   (`removeConditionalFormat` is refused for a sheet the session added).
//!   The saved worksheet does not hold them yet
//! - the `style` ops and when the styles part is written:
//!   `engine/host/src/write/styles.rs`
//! - the formulas of `rows` and `cell` (the tag `formula`, with `result` and
//!   `array`), the calculation the workbook asks for when it is opened and
//!   the metadata part of the dynamic arrays:
//!   `engine/host/src/write/book.rs` and `engine/host/src/write/arrays.rs`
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
//! # Verifying the workbook written
//!
//! The workbook a session writes is verified by [`crate::save`] before it is
//! kept, under the options the policy and the `rules` of the first op make.
//! When the session `open`s a workbook, the findings of the input are computed
//! first by `baseline_path` (a file) or `baseline_bytes` (bytes); a created
//! workbook has no input findings. A finding the input had too is in the
//! result's `carriedDiagnostics` and never fails the save, unless the input
//! has more findings as strong as `failOn` than `maxDiagnostics` (raise
//! `maxDiagnostics`); so a workbook with a macro the rules deny can be opened,
//! given a value and saved. A finding the write introduced is in
//! `diagnostics`; when it is as strong as `failOn`, no output is written, the
//! file at the path is as it was, and no bytes are returned. An input whose
//! findings cannot be computed ends the session with the report of
//! `baseline_path` or `baseline_bytes` as its result. A workbook written that
//! cannot be read back is an `io` `error`.
//!
//! A `setDefinedName` op accepts a formula of any length up to
//! [`WriteLimits::max_line_bytes`]. A `cell` or `rows` op refuses a formula
//! longer than 8,192 UTF-16 code units. A formula longer in UTF-8 bytes than
//! the policy's `maxFormulaBytes` fails the save with `formula_too_long`.
//!
//! An op that is not valid is `op_invalid` and one the workbook refuses is
//! `op_refused`; the first one stops the session, and no workbook is
//! written. The `line` and the `pointer` (RFC 6901) of the location say where.

mod added;
mod apply;
mod arrays;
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
mod rules;
mod save;
mod session;
mod setup;
mod sheet_op;
mod skeleton;
mod spools;
mod stop;
mod style_op;
mod styles;
mod styles_part;
mod totals;

pub use report::{RowsOp, SheetEntry, StylesPartReport, WriteReport};
pub use setup::WriteSetup;

use crate::open::open_regular;
use crate::policy::Policy;
use crate::save::{baseline_bytes, baseline_path};
use session::{Opener, Reader, Sink};
use std::io::{self, BufRead, Cursor};
use std::path::Path;
use stop::Stop;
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
    /// `protectSheet` op that gives a password and no salt calls it once. When
    /// the salt source returns an error, the session ends at that op with an
    /// `io` error and writes no workbook.
    pub salt: &'a mut dyn FnMut() -> io::Result<[u8; 16]>,
}

/// The limits of a write session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteLimits {
    /// The most bytes a line of ops may take, not counting its line break:
    /// [`DEFAULT_MAX_LINE_BYTES`](Self::DEFAULT_MAX_LINE_BYTES) unless set;
    /// [`WriteSetup`] sets it from the policy's `maxOpsLineBytes`.
    /// A `rows` op is read one row at a time (a row has at most 16,384 cells)
    /// with no JSON value tree, and any other op holds at most 1,024 values
    /// (the line's own object not counted), so what reading a line takes does
    /// not grow with the values the line writes. Measured: the peak of the
    /// whole process that writes a session of the worst ops (lines of nearly
    /// 1 MiB) is 17 MiB (the session verifies the workbook it writes), which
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
        Box::new(move |options| {
            let baseline = baseline_path(path, options).map_err(Stop::baseline)?;
            let file = open_regular(path).map_err(Stop::Failed)?;
            Ok((baseline, Box::new(file) as Reader<'_>))
        })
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
        Box::new(move |options| {
            let baseline = baseline_bytes(bytes, options).map_err(Stop::baseline)?;
            Ok((baseline, Box::new(Cursor::new(bytes)) as Reader<'_>))
        })
    });
    let done = session::run(request, opener, Sink::Bytes(spools));
    (done.report, done.bytes)
}

#[cfg(test)]
mod tests;
