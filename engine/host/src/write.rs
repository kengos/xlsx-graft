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
//! (`\n` or `\r\n`).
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
//! [`WriteRequest::salt`] is given to the session but no op calls it yet; it
//! is for the ops that write the hash of a protection password.
//!
//! An op that is not valid is `op_invalid` and one the workbook refuses is
//! `op_refused`; the first one stops the session, and no workbook is
//! written. The `line` and the `pointer` (RFC 6901) of the location say where.

mod apply;
mod book;
mod fields;
mod lines;
mod op;
mod report;
mod save;
mod session;
mod sheet_op;
mod stop;
mod style_op;
mod styles;

pub use report::{SheetEntry, WriteReport};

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
    /// random source itself; an op that needs one asks the host. No op calls
    /// it yet: it is for the ops that write the hash of a protection
    /// password.
    pub salt: &'a mut dyn FnMut() -> [u8; 16],
}

/// The limits of a write session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteLimits {
    /// The most bytes a line of ops may take, not counting its line break:
    /// [`DEFAULT_MAX_LINE_BYTES`](Self::DEFAULT_MAX_LINE_BYTES) unless set.
    /// Parsing a line builds a JSON value tree, which can take an order of
    /// magnitude more memory than the bytes of the line (an array element
    /// written in 2 bytes takes 32), so a host sets the limit with that in
    /// mind.
    pub max_line_bytes: u64,
    /// The limits the engine writes under: how much of a part stays in memory
    /// and what the XML it reads is held to.
    pub edit: xlsx_graft_write::WriteLimits,
}

impl WriteLimits {
    /// The most bytes a line of ops may take unless set: 64 MiB.
    pub const DEFAULT_MAX_LINE_BYTES: u64 = 64 << 20;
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
