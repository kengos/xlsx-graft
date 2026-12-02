//! Writing the edited package to a file or to memory.

use super::super::report::reaches_fail_on;
use super::super::session::Sink;
use crate::report::{FailOn, Failure};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::{SpoolFactory, TempFiles};
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits, write_file_atomically};

/// Writes `edit` into `sink`: `Some(bytes)` when it was written, with the
/// bytes when the sink is memory. The workbook is not written to the output
/// (`None`) when the diagnostics, those of reading the input included, meet
/// `fail_on`: the session is not `ok` then, and writes no output.
pub(super) fn output<R: Read + Seek>(
    sink: Sink<'_>,
    edit: PackageEdit<'_, R>,
    limits: &WriteLimits,
    fail_on: FailOn,
    diagnostics: &mut Diagnostics,
) -> Result<Option<Option<Vec<u8>>>, WriteError> {
    match sink {
        Sink::Path(path) => write_file_atomically(path, |out| {
            let finished = edit.finish(out, &mut TempFiles::new(), limits, diagnostics)?;
            Ok(finished
                .filter(|_| !reaches_fail_on(diagnostics, fail_on))
                .map(|_| None))
        }),
        Sink::Bytes(spools) => bytes(edit, spools, limits, fail_on, diagnostics),
    }
}

/// The failure, whether the workbook was written, and its bytes, of how
/// writing ended.
pub(super) fn outcome(
    written: Result<Option<Option<Vec<u8>>>, WriteError>,
) -> (Option<Failure>, bool, Option<Vec<u8>>) {
    match written {
        Ok(Some(bytes)) => (None, true, bytes),
        Ok(None) => (None, false, None),
        Err(error) => (Some(Failure::io(error.to_string())), false, None),
    }
}

/// Writes the edit to memory: `Some(Some(bytes))` when it was written.
fn bytes<R: Read + Seek>(
    edit: PackageEdit<'_, R>,
    spools: &mut dyn SpoolFactory,
    limits: &WriteLimits,
    fail_on: FailOn,
    diagnostics: &mut Diagnostics,
) -> Result<Option<Option<Vec<u8>>>, WriteError> {
    let finished = edit.finish(Vec::new(), spools, limits, diagnostics)?;
    Ok(finished
        .filter(|_| !reaches_fail_on(diagnostics, fail_on))
        .map(Some))
}
