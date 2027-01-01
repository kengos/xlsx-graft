//! The [`Failure`] a [`WriteError`] is: which of its sentences the operating
//! system says, and so can be whole in `detail`, and which can hold the name of
//! a part or a relationship of the workbook, and so cannot.

use super::Failure;
use xlsx_graft_diagnostics::Echo;
use xlsx_graft_spool::SpoolError;
use xlsx_graft_write::WriteError;

impl Failure {
    /// The `io` failure `error` is.
    pub(crate) fn of_write(error: WriteError) -> Self {
        match error {
            WriteError::Io(error) => {
                Self::io_error(&error, |error| WriteError::Io(error).to_string())
            }
            WriteError::Spool(SpoolError::Io(error)) => Self::io_error(&error, |error| {
                WriteError::Spool(SpoolError::Io(error)).to_string()
            }),
            // Each variant is listed, so that one added to the writer is
            // placed on purpose on one side or the other.
            error @ (WriteError::Unusable
            | WriteError::EntryNameTooLong { .. }
            | WriteError::PartMissing { .. }
            | WriteError::PartExists { .. }
            | WriteError::PartReserved { .. }
            | WriteError::RelationshipsUnknown { .. }
            | WriteError::GraphIncomplete
            | WriteError::RelationshipTypeInvalid { .. }
            | WriteError::RelationshipTargetInvalid { .. }
            | WriteError::RowOutOfOrder { .. }
            | WriteError::RowOutOfRange { .. }
            | WriteError::RowHeightOutOfRange { .. }
            | WriteError::ColumnOutOfRange { .. }
            | WriteError::CellOutOfOrder { .. }
            | WriteError::NoOpenRow
            | WriteError::CellRefused { .. }
            | WriteError::BlankUnreadable
            | WriteError::CellInFormula { .. }
            | WriteError::CorePropertiesExternal { .. }
            | WriteError::MetadataUnreadable { .. }
            | WriteError::Invalid(_)) => {
                Self::io(Echo::new(&error.to_string()).as_str().to_owned())
            }
        }
    }
}
