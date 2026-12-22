//! The subcommands of the binary: which module runs for the first command
//! line argument ([`subcommand`]). An argument that names none is a
//! directory, which [`run`](crate::run) writes the books of.

use crate::{
    FixturesGenError, blank, cells, cells_edit, formulas, layout, ops, ops_worst, repack,
    row_height, rows, shared_ops, structure, styles, write_shared,
};
use std::ffi::OsString;
use std::io::Write;

/// Runs the subcommand `command` names with the arguments `rest` that follow
/// it, and gives its result, or `None` when `command` is not a subcommand.
pub(crate) fn subcommand(
    command: &OsString,
    rest: &[OsString],
    out: &mut dyn Write,
) -> Option<Result<(), FixturesGenError>> {
    if let Some(verified) = command.to_str().and_then(write_shared::verified) {
        return Some(write_shared::run(rest, out, verified));
    }
    let run = match command.to_str()? {
        "repack" => repack::run,
        "cells" => cells::run,
        "blank" => blank::run,
        "rows" => rows::run,
        "row-height" => row_height::run,
        "styles" => styles::run,
        "structure" => structure::run,
        "layout" => layout::run,
        "formulas" => formulas::run,
        "cells-edit" => cells_edit::run,
        "ops" => ops::run,
        "ops-worst" => ops_worst::generate,
        "write-ops" => ops_worst::write,
        "shared-ops" => shared_ops::run,
        _ => return None,
    };
    Some(run(rest, out))
}
