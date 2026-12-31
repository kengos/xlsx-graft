//! [`Failure`]: why the engine gives no result of a workbook, or stopped
//! before the end of one, apart from what the workbook holds: the `error` of
//! every result.

use serde::Serialize;

/// The engine failed to open or read the package, apart from anything the
/// workbook holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Failure {
    /// The stable code: `io`.
    pub code: &'static str,
    /// What failed, in English.
    pub message: String,
}

impl Failure {
    /// An `io` failure: `message` says what could not be done.
    pub(crate) fn io(message: String) -> Self {
        Self::new("io", message)
    }

    /// A failure with `code` and `message`; [`Failure::io`] gives it the
    /// code `io`.
    pub(crate) fn new(code: &'static str, message: String) -> Self {
        Self { code, message }
    }
}
