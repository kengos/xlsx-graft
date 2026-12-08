//! [`DynamicArrays`]: the metadata a session's dynamic array formulas refer to
//! with their `cm`, read from the workbook when the first such formula is
//! written, and given to the package edit when the workbook is saved.

use super::stop::Stop;
use super::styles_part::Open;
use std::io::{Read, Seek};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::WriteError;
use xlsx_graft_write::metadata::DynamicArray;

/// The workbook's metadata for dynamic arrays, once a formula needed it.
#[derive(Default)]
pub(super) struct DynamicArrays {
    opened: Option<DynamicArray>,
}

impl DynamicArrays {
    /// The `cm` of the cell of a dynamic array formula. The first call reads
    /// the workbook and its metadata part through `open`; the part is given
    /// to the package edit by [`DynamicArrays::finish`].
    ///
    /// # Errors
    ///
    /// `op_refused` with `metadata_unreadable` for a metadata part that cannot
    /// be read; `Stop::Closed` when the workbook cannot be read whole (the
    /// diagnostics say why); `Stop::Failed` for the engine's other failures.
    pub(super) fn number<R: Read + Seek>(
        &mut self,
        open: &mut Open<'_, R>,
    ) -> Result<NonZeroU32, Stop> {
        let array = match &mut self.opened {
            Some(array) => array,
            None => self.opened.insert(read(open)?),
        };
        Ok(array.number())
    }

    /// What the package edit is given: the metadata of the workbook when a
    /// formula used it.
    pub(super) fn finish(self) -> Option<DynamicArray> {
        self.opened
    }
}

/// Reads the metadata of the workbook through `open`.
fn read<R: Read + Seek>(open: &mut Open<'_, R>) -> Result<DynamicArray, Stop> {
    let read = DynamicArray::open(&mut *open.package, open.limits, &mut *open.diagnostics);
    let found = read.map_err(|error| stopped(error, open.line, open.op))?;
    found.ok_or(Stop::Closed)
}

/// The `Stop` of the `error` of reading the metadata in the op `op` on line
/// `line`: a refusal for a part that cannot be read, else the engine's
/// failure.
fn stopped(error: WriteError, line: u64, op: &str) -> Stop {
    match error {
        WriteError::MetadataUnreadable { name } => {
            Stop::refused(line, op, "", OpRefusal::MetadataUnreadable, &name)
        }
        other => Stop::from(other),
    }
}

#[cfg(test)]
mod tests;
