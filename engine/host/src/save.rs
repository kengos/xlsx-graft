//! [`save_verified_path`] and [`save_verified_bytes`]: a workbook written,
//! verified, and kept only when the write introduced no finding as strong as
//! `failOn` and the check dropped none that strong.
//!
//! A save is verified against a [`Baseline`], the findings of the workbook
//! it was made from ([`baseline_path`], [`baseline_bytes`]), so that a
//! finding the input already had (a macro the rules deny, in a workbook that
//! holds one) is reported as `carried` and does not fail the save: only the
//! findings the write `introduced` decide `ok`.

use crate::open::open_regular;
use crate::{Counts, FailOn, Failure, Options, Record, Report};
use std::io::{BufReader, Cursor, Read, Seek, Write};
use std::path::Path;
use thiserror::Error;
use xlsx_graft_diagnostics::{Diagnostics, Severity};
use xlsx_graft_spool::SpoolFactory;
use xlsx_graft_verify::{Baseline, DefaultFunctions, VerifyError};
use xlsx_graft_write::{Verdict, WriteError, WriteLimits, write_bytes_checked, write_file_checked};

/// What a self-verifying save found in the workbook it wrote.
#[derive(Debug)]
pub struct Saved {
    /// No finding the write introduced is as strong as `fail_on`, and the
    /// collector dropped no finding that is: the workbook was kept (the
    /// file replaced, or `bytes` filled).
    ///
    /// Findings the collector dropped past `maxDiagnostics` cannot be
    /// compared with the input's: when the output drops errors (or, under
    /// `failOn` warn, warnings) the save fails, even if the input dropped
    /// some too.
    pub ok: bool,
    /// How strict the check was, as the policy and the rules say.
    pub fail_on: FailOn,
    /// How many of each severity `introduced` lists.
    pub counts: Counts,
    /// How many of each severity `carried` lists.
    pub carried_counts: Counts,
    /// The workbook written, when [`save_verified_bytes`] kept it: `Some`
    /// only when `ok` is true, and always `None` after
    /// [`save_verified_path`], which has replaced the file instead.
    pub bytes: Option<Vec<u8>>,
    /// The findings of the workbook written that the input did not have, or
    /// had fewer times: what decides `ok`.
    pub introduced: Vec<Record>,
    /// The findings of the workbook written that the input had too:
    /// reported, never failing the save.
    pub carried: Vec<Record>,
}

/// Why a save failed, apart from the findings of the workbook it wrote.
#[derive(Debug, Error)]
pub enum SelfVerifyError {
    /// Writing the workbook failed, or the file could not be made, synced or
    /// replaced.
    #[error(transparent)]
    Write(#[from] WriteError),
    /// The workbook written could not be read back to be verified.
    #[error(transparent)]
    Verify(#[from] VerifyError),
}

/// What a workbook is read from. `verified`, `baseline_of` and `check`
/// take it as `&mut dyn Source` so that each is one function for every
/// reader, and the coverage gate (a line of a generic function counts as
/// covered only when one instantiation covers it) measures it once.
trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// The findings of the workbook `reader` holds, with the limit the options
/// set on how many are kept.
fn verified(reader: &mut dyn Source, options: &Options) -> Result<Diagnostics, VerifyError> {
    let mut diagnostics = Diagnostics::with_limit(options.limits.max_diagnostics);
    xlsx_graft_verify::verify(
        BufReader::new(reader),
        &options.limits.verify,
        &options.rules,
        &DefaultFunctions,
        &options.targets,
        &mut diagnostics,
    )?;
    Ok(diagnostics)
}

/// The baseline of the workbook `reader` holds; a failure to read the
/// package is the report's `error` (`io`).
fn baseline_of(reader: &mut dyn Source, options: &Options) -> Result<Baseline, Report> {
    match verified(reader, options) {
        Ok(found) => Ok(Baseline::from_diagnostics(&found)),
        Err(VerifyError::Package(error)) => {
            let message = format!("the package could not be read: {error}");
            Err(Report::io_failure(Failure::io(message), options.fail_on))
        }
    }
}

/// The [`Baseline`] of the workbook at `path`, to save an edit of it
/// against; a file that cannot be opened, or a path that is not a regular
/// file, is the report's `error` (as [`verify_path`](crate::verify_path)).
///
/// # Errors
///
/// A [`Report`] whose `error` says why the file could not be read.
pub fn baseline_path(path: &Path, options: &Options) -> Result<Baseline, Report> {
    match open_regular(path) {
        Ok(mut reader) => baseline_of(&mut reader, options),
        Err(failure) => Err(Report::finished(
            Diagnostics::new(),
            options.fail_on,
            Some(failure),
        )),
    }
}

/// The [`Baseline`] of the workbook `bytes` holds. Bytes that are not a zip
/// give findings in the baseline, not an `Err`, as for
/// [`verify_bytes`](crate::verify_bytes).
///
/// # Errors
///
/// A [`Report`] whose `error` says why the package could not be read.
pub fn baseline_bytes(bytes: &[u8], options: &Options) -> Result<Baseline, Report> {
    baseline_of(&mut Cursor::new(bytes), options)
}

/// Verifies the workbook `reader` holds and compares what it finds with
/// `baseline`.
fn check(
    reader: &mut dyn Source,
    baseline: &Baseline,
    options: &Options,
) -> Result<Saved, VerifyError> {
    let compared = baseline.compare(verified(reader, options)?);
    let strict = options.fail_on == FailOn::Warn;
    let introduced_fails =
        compared
            .introduced
            .iter()
            .any(|record| match record.diagnostic.severity() {
                Severity::Error => true,
                Severity::Warn => strict,
                Severity::Notice => false,
            });
    let dropped_fails = compared.dropped_errors > 0 || (strict && compared.dropped_warnings > 0);
    Ok(Saved {
        ok: !(introduced_fails || dropped_fails),
        fail_on: options.fail_on,
        counts: Counts::tally(&compared.introduced),
        carried_counts: Counts::tally(&compared.carried),
        bytes: None,
        introduced: compared.introduced,
        carried: compared.carried,
    })
}

/// `Verdict::Keep` of `saved` when `saved.ok` is true, `Verdict::Discard`
/// otherwise.
fn verdict(saved: Saved) -> Verdict<Saved> {
    if saved.ok {
        Verdict::Keep(saved)
    } else {
        Verdict::Discard(saved)
    }
}

/// Writes the workbook at `path` by `write` (what
/// [`write_file_atomically`](xlsx_graft_write::write_file_atomically) takes),
/// verifies the file written, and renames it to `path` only when
/// [`Saved::ok`] is true; otherwise (a finding the write introduced as strong
/// as `fail_on`, or a finding the collector dropped past `maxDiagnostics`)
/// the file at `path` is as it was, and no temporary file is left.
///
/// `baseline` is that of the workbook `write` edits ([`baseline_path`] or
/// [`baseline_bytes`]), or [`Baseline::empty`] when it writes a new one.
/// `None` is returned when `write` returns `Ok(None)`.
///
/// # Errors
///
/// [`SelfVerifyError::Write`] when the file cannot be made, written, synced,
/// rewound or replaced, or `write` fails; [`SelfVerifyError::Verify`] when
/// the file written cannot be read back.
pub fn save_verified_path(
    path: &Path,
    baseline: &Baseline,
    options: &Options,
    write: impl FnOnce(&mut dyn Write) -> Result<Option<()>, WriteError>,
) -> Result<Option<Saved>, SelfVerifyError> {
    let kept = write_file_checked(path, write, |(), file| {
        let saved = check(file, baseline, options)?;
        Ok::<_, SelfVerifyError>(verdict(saved))
    });
    Ok(kept?.map(Verdict::into_inner))
}

/// Writes the workbook by `write`, holding it in memory up to
/// `limits.part_spill_bytes` and in a spool `spools` makes past that,
/// verifies it, and returns it in [`Saved::bytes`] only when [`Saved::ok`].
///
/// `baseline` is as for [`save_verified_path`]. `write` cannot borrow
/// `spools`, which holds the output while it is checked: a closure that
/// needs a spool factory of its own makes or clones one.
///
/// # Errors
///
/// [`SelfVerifyError::Write`] when `write` fails or a spool does;
/// [`SelfVerifyError::Verify`] when the workbook written cannot be read
/// back.
pub fn save_verified_bytes(
    baseline: &Baseline,
    options: &Options,
    spools: &mut dyn SpoolFactory,
    limits: &WriteLimits,
    write: impl FnOnce(&mut dyn Write) -> Result<Option<()>, WriteError>,
) -> Result<Option<Saved>, SelfVerifyError> {
    let mut out = Vec::new();
    let kept = write_bytes_checked(
        spools,
        limits.part_spill_bytes,
        &mut out,
        write,
        |(), reader| {
            let saved = check(reader, baseline, options)?;
            Ok::<_, SelfVerifyError>(verdict(saved))
        },
    );
    Ok(kept?.map(|kept| match kept {
        Verdict::Keep(mut saved) => {
            saved.bytes = Some(out);
            saved
        }
        Verdict::Discard(saved) => saved,
    }))
}

#[cfg(test)]
mod tests;
