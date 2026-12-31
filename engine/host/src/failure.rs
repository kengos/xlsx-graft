//! [`Failure`]: why the engine gives no result of a workbook, or stopped
//! before the end of one, apart from what the workbook holds: the `error` of
//! every result.

use serde::Serialize;
use xlsx_graft_diagnostics::Echo;
use xlsx_graft_read::Refusal;

/// Why there is no result, or only a part of one: the engine failed to open,
/// read or write a file, or the workbook or the sheet asked for cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Failure {
    /// The stable code: `io`, or the code of a [`Refusal`] (`sheet_not_found`
    /// and the like).
    pub code: &'static str,
    /// What failed, in English.
    pub message: String,
}

impl Failure {
    /// An `io` failure: `message` says what could not be done.
    #[must_use]
    pub fn io(message: String) -> Self {
        Self::new("io", message)
    }

    /// A failure with `code` and `message`; [`Failure::io`] gives it the
    /// code `io`.
    pub(crate) fn new(code: &'static str, message: String) -> Self {
        Self { code, message }
    }
}

impl From<Refusal> for Failure {
    /// The failure a [`Refusal`] is. Its names are the workbook's or the
    /// caller's, and the message goes back to the caller (the MCP server
    /// returns it), so each is written as an [`Echo`] writes it first.
    fn from(refusal: Refusal) -> Self {
        let echoed = |name: String| Echo::new(&name).as_str().to_owned();
        let refusal = match refusal {
            Refusal::NoSuchName(name) => Refusal::NoSuchName(echoed(name)),
            Refusal::Duplicate(name) => Refusal::Duplicate(echoed(name)),
            Refusal::NotWorksheet { name, kind } => Refusal::NotWorksheet {
                name: echoed(name),
                kind,
            },
            Refusal::SheetUnreadable(name) => Refusal::SheetUnreadable(echoed(name)),
            other => other,
        };
        Self::new(refusal.code(), refusal.to_string())
    }
}

#[cfg(test)]
mod tests;
