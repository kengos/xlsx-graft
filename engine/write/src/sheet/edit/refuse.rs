//! The refusal of a part whose edited element cannot be placed or written:
//! one that comes after the place its kind was written (the part's children
//! are out of the schema's order) or that is wrapped in `mc:AlternateContent`;
//! a second `ext` of one kind, or a second list in one; and an
//! `mc:AlternateContent` that is a child of a list written again, or that
//! holds another such list or `ext` beside it.

use crate::error::WriteError;
use crate::sheet::WorksheetChild;
use xlsx_graft_diagnostics::{Diagnostic, Echo, SchemaReason};

/// The error that refuses the part for the element of `kind` that starts at
/// `offset` (the element, or the wrapper that holds it):
/// `xml_schema_invalid`, `unexpected_element`, naming the kind.
pub(super) fn refuse(offset: u64, kind: WorksheetChild) -> WriteError {
    refuse_named(offset, kind.local_name())
}

/// As [`refuse`], naming the element `name`.
pub(super) fn refuse_named(offset: u64, name: &str) -> WriteError {
    WriteError::Invalid(Diagnostic::XmlSchemaInvalid {
        offset,
        reason: SchemaReason::UnexpectedElement,
        name: Echo::new(name),
    })
}

/// The error that refuses the part for a `row` or a `c` whose `r` is not
/// the number or the reference of a row or a cell in its place, at `offset`:
/// `xml_schema_invalid`, `invalid_value`, `r`.
pub(super) fn invalid_ref(offset: u64) -> WriteError {
    WriteError::Invalid(Diagnostic::XmlSchemaInvalid {
        offset,
        reason: SchemaReason::InvalidValue,
        name: Echo::new("r"),
    })
}
