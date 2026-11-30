//! [`op`]: an op after the first, other than `save`, applied to the workbook
//! the session holds, or, for `style`, declared in the session's table of
//! styles.

use super::book::Book;
use super::fields::OpFault;
use super::op::{self, Raw};
use super::sheet_op;
use super::stop::Stop;
use super::style_op;
use super::styles::Styles;
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpReason};
use xlsx_graft_write::WriteLimits;

/// The op names a line after the first may give.
const VALID: [&str; 10] = [
    "addSheet",
    "renameSheet",
    "deleteSheet",
    "moveSheet",
    "setSheetState",
    "activateSheet",
    "setDefinedName",
    "removeDefinedName",
    "style",
    "save",
];

/// Applies the op `raw` on line `line` to `book`. `create` and `open` after
/// the first line are `open_not_first`, and a name not in `VALID` is
/// `unknown_value`.
pub(super) fn op<R: Read + Seek>(
    raw: &Raw,
    line: u64,
    book: &mut Book<R>,
    styles: &mut Styles,
    limits: &WriteLimits,
    diagnostics: &mut Diagnostics,
) -> Result<(), Stop> {
    let invalid = |fault| Stop::in_op(line, &raw.name, fault);
    if matches!(raw.name.as_str(), "create" | "open") {
        return Err(invalid(OpFault::at(OpReason::OpenNotFirst, "/op", "")));
    }
    if raw.name == "style" {
        let declared = style_op::read(raw).map_err(invalid)?;
        return styles
            .declare(&declared.name, declared.style)
            .map_err(invalid);
    }
    match sheet_op::read(raw).map_err(invalid)? {
        Some(sheet) => book.sheet(line, &sheet, limits, diagnostics),
        None => Err(invalid(op::unknown(raw, &VALID))),
    }
}
