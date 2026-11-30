//! Writing the workbook of a session at its `save`: the dates of the core
//! properties, then the zip, to a file or to memory.

use super::book::{Book, Saved};
use super::op::Properties;
use super::report::{WriteReport, reaches_fail_on};
use super::session::{Done, Session, Sink};
use super::stop::Stop;
use crate::report::{FailOn, Failure};
use std::io::{Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, OpRefusal};
use xlsx_graft_spool::{SpoolFactory, TempFiles};
use xlsx_graft_write::core_properties::{CoreDates, set_core_dates};
use xlsx_graft_write::structure::StructureEdit;
use xlsx_graft_write::{PackageEdit, WriteError, WriteLimits, write_file_atomically};

/// The place in the `save` op that holds the dates.
const PROPERTIES: &str = "/properties";

impl Session<'_> {
    /// Writes `book` into `sink`: the sheet ops it holds are applied, then the
    /// dates `properties` give are set, for the `save` on line `line`.
    pub(super) fn write<R: Read + Seek>(
        mut self,
        book: Book<R>,
        line: u64,
        properties: Properties,
        sink: Sink<'_>,
    ) -> Done {
        let limits = self.limits.edit;
        let Saved {
            package,
            structure,
            names,
        } = book.saved(&limits);
        let mut edit = PackageEdit::new(package);
        let refused = apply_structure(structure, &mut edit)
            .err()
            .or_else(|| set_dates(&mut edit, properties, &limits));
        if let Some(error) = refused {
            return self.stopped(refusal(error, line));
        }
        let written = output(sink, edit, &limits, self.fail_on, &mut self.diagnostics);
        let (error, wrote, bytes) = outcome(written);
        let report = WriteReport::finished(self.diagnostics, self.fail_on, error, wrote);
        Done {
            report: report.named(names),
            bytes,
        }
    }
}

/// Applies the sheet ops `structure` holds to `edit`, when a sheet op ran.
fn apply_structure<R: Read + Seek>(
    structure: Option<StructureEdit<'static>>,
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    structure.map_or(Ok(()), |structure| structure.apply(edit).map(drop))
}

/// Gives `edit` the dates `properties` say; the error when the engine
/// refuses them.
fn set_dates<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    properties: Properties,
    limits: &WriteLimits,
) -> Option<WriteError> {
    dates(properties).and_then(|dates| set_core_dates(edit, &dates, limits).err())
}

/// Writes `edit` into `sink`: `Some(bytes)` when it was written, with the
/// bytes when the sink is memory. The workbook is not written to the output
/// (`None`) when the diagnostics, those of reading the input included, meet
/// `fail_on`: the session is not `ok` then, and writes no output.
fn output<R: Read + Seek>(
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
fn outcome(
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

/// The dates to write: `created` and `modified`, each standing for the other
/// when `properties` gives one only. `None` when it gives none.
///
/// `CoreDates::new` refuses only a date with a millisecond. The `save` op
/// reads each date as `YYYY-MM-DDThh:mm:ssZ` and nothing else (19 bytes
/// before the `Z`, with no fraction of a second), so every date it gives has
/// a millisecond of 0 and `CoreDates::new` always accepts it: `.ok()` turns
/// no possible error into `None`.
fn dates(properties: Properties) -> Option<CoreDates> {
    let created = properties.created.or(properties.modified);
    let modified = properties.modified.or(properties.created);
    created
        .zip(modified)
        .and_then(|(created, modified)| CoreDates::new(created, modified).ok())
}

/// What the engine's refusal `error` of the dates means for the session:
/// the workbook refuses them, or the engine failed.
fn refusal(error: WriteError, line: u64) -> Stop {
    match error {
        WriteError::CorePropertiesExternal { target } => Stop::Refused {
            line,
            op: String::from("save"),
            pointer: String::from(PROPERTIES),
            reason: OpRefusal::CorePropertiesExternal,
            hint: target,
            max: None,
        },
        WriteError::RelationshipsUnknown { name } => Stop::Refused {
            line,
            op: String::from("save"),
            pointer: String::from(PROPERTIES),
            reason: OpRefusal::RelationshipsUnknown,
            hint: name,
            max: None,
        },
        other => Stop::from(other),
    }
}
