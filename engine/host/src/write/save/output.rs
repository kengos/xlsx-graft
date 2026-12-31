//! Writing the edited package to a file or to memory, and verifying what was
//! written before it is kept.

use super::super::report::reaches_fail_on;
use super::super::spools::{Dest, Spools};
use super::check::Check;
use crate::failure::Failure;
use crate::report::FailOn;
use crate::save::{Saved, SelfVerifyError, save_verified_bytes, save_verified_path};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::PackageError;
use xlsx_graft_verify::VerifyError;
use xlsx_graft_write::{PackageEdit, WriteLimits};

/// Writes `edit` to `dest`, its large parts held in `spools`, and verifies
/// what was written against `check` (see [`crate::save`]). Returns `None`
/// when the diagnostics meet `fail_on` and nothing was written.
pub(super) fn output<R: Read + Seek>(
    dest: Dest<'_>,
    edit: PackageEdit<'_, R>,
    spools: &mut Spools<'_>,
    limits: &WriteLimits,
    fail_on: FailOn,
    diagnostics: &mut Diagnostics,
    check: &Check,
) -> Result<Option<Saved>, SelfVerifyError> {
    // The closure that writes the parts gets its own clone of `spools`.
    let mut writer_spools = spools.clone();
    let write = |out: &mut dyn std::io::Write| {
        let finished = edit.finish(out, &mut writer_spools, limits, diagnostics)?;
        Ok(finished
            .filter(|_| !reaches_fail_on(diagnostics, fail_on))
            .map(|_| ()))
    };
    match dest {
        Dest::Path(path) => save_verified_path(path, &check.baseline, &check.options, write),
        Dest::Bytes => save_verified_bytes(&check.baseline, &check.options, spools, limits, write),
    }
}

/// The failure, and the [`Saved`] when the workbook was written, of how
/// writing ended.
pub(super) fn outcome(
    written: Result<Option<Saved>, SelfVerifyError>,
) -> (Option<Failure>, Option<Saved>) {
    match written {
        Ok(saved) => (None, saved),
        Err(SelfVerifyError::Write(error)) => (Some(Failure::of_write(error)), None),
        Err(SelfVerifyError::Verify(VerifyError::Package(PackageError::Io(error)))) => {
            let failure = Failure::io_error(&error, |error| {
                let error = PackageError::Io(error);
                format!("the workbook written could not be read back: {error}")
            });
            (Some(failure), None)
        }
    }
}

#[cfg(test)]
mod tests;
