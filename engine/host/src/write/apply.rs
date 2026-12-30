//! [`op`]: an op after the first, other than `save`, applied to the workbook
//! the session holds, or, for `style`, declared in the session's table of
//! styles.

use super::book::Book;
use super::content_op;
use super::content_op::ContentFault;
use super::fields::OpFault;
use super::op::{self, Raw};
use super::sheet_op;
use super::stop::Stop;
use super::style_op;
use super::styles::Styles;
use std::io::{self, Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpReason};
use xlsx_graft_write::WriteLimits;

/// The op names a line after the first may give.
pub(in crate::write) const VALID: [&str; 25] = [
    "addSheet",
    "renameSheet",
    "deleteSheet",
    "moveSheet",
    "setSheetState",
    "activateSheet",
    "setDefinedName",
    "removeDefinedName",
    "style",
    "rows",
    "appendRows",
    "replaceRows",
    "cell",
    "merge",
    "unmerge",
    "columnWidth",
    "rowHeight",
    "freezePanes",
    "protectSheet",
    "unprotectSheet",
    "dataValidation",
    "conditionalFormat",
    "removeDataValidation",
    "removeConditionalFormat",
    "save",
];

/// What an op is applied to: the workbook, the styles declared so far, the
/// limits, the diagnostics to push findings to, and where the salt of a
/// protection password comes from.
pub(super) struct Env<'a, 'b, R> {
    pub(super) book: &'a mut Book<'b, R>,
    pub(super) styles: &'a mut Styles,
    pub(super) limits: &'a WriteLimits,
    pub(super) diagnostics: &'a mut Diagnostics,
    pub(super) salt: &'a mut dyn FnMut() -> io::Result<[u8; 16]>,
}

/// Applies the op `raw` on line `line` to `env`. `create` and `open` after
/// the first line are `open_not_first`, and a name not in `VALID` is
/// `unknown_value`. The JSON of the rows or the cell of a content op is taken
/// out of `raw`. A salt source that returns an error ends the session with an
/// `io` error.
pub(super) fn op<R: Read + Seek>(
    raw: &mut Raw,
    line: u64,
    env: &mut Env<'_, '_, R>,
) -> Result<(), Stop> {
    let name = raw.name.clone();
    let invalid = |fault| Stop::in_op(line, &name, fault);
    if matches!(name.as_str(), "create" | "open") {
        return Err(invalid(OpFault::at(OpReason::OpenNotFirst, "/op", "")));
    }
    if name == "style" {
        let declared = style_op::read(raw).map_err(invalid)?;
        return env
            .styles
            .declare(&declared.name, declared.style)
            .map_err(invalid);
    }
    if let Some(sheet) = sheet_op::read(raw).map_err(invalid)? {
        return env.book.sheet(line, &sheet, env.limits, env.diagnostics);
    }
    let parsed = content_op::read(raw, env.salt).map_err(|fault| match fault {
        ContentFault::Op(fault) => invalid(fault),
        ContentFault::Salt(error) => {
            Stop::io(format!("the salt of a password could not be made: {error}"))
        }
    });
    match parsed? {
        Some(content) => env.book.content(
            line,
            &name,
            content,
            env.styles,
            env.limits,
            env.diagnostics,
        ),
        None => Err(invalid(op::unknown(raw, &VALID))),
    }
}
