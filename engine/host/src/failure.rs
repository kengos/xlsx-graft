//! [`Failure`]: why the engine gives no result of a workbook, or stopped
//! before the end of one, apart from what the workbook holds: the `error` of
//! every result, `{"code": ..., "message": ..., "detail": ...}`.
//!
//! `message` is one short line: a path, a name or a sentence of the operating
//! system is quoted in it as an [`Echo`]. `detail` is the same sentence with
//! that text whole, and is there only when `message` quotes less than it. Only
//! what the caller gave and what the operating system says can be in `detail`:
//! a name that comes from the workbook is quoted short and nothing more, as a
//! workbook is somebody else's and decides how long its names are.

mod write;

use serde::Serialize;
use std::io;
use xlsx_graft_diagnostics::Echo;
use xlsx_graft_package::PackageError;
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
    /// The whole of what `message` says, line feeds included, when `message`
    /// quotes a path, a name the caller gave or a sentence of the operating
    /// system in less than the whole of it. `None` when `message` is whole,
    /// and when what it cut comes from the workbook.
    pub detail: Option<String>,
}

impl Failure {
    /// An `io` failure that says `message`, which quotes nothing that has to be
    /// kept short.
    #[must_use]
    pub fn io(message: String) -> Self {
        Self::new("io", message)
    }

    /// An `io` failure that says the sentence `say` makes of `text`: a path,
    /// or what the operating system says.
    #[must_use]
    pub fn io_quoting(text: &str, say: impl Fn(&str) -> String) -> Self {
        Self::quoting("io", text, say)
    }

    /// An `io` failure that says the sentence `say` makes of `error`, of which
    /// the text is quoted.
    pub(crate) fn io_error(error: &io::Error, say: impl Fn(io::Error) -> String) -> Self {
        Self::io_quoting(&error.to_string(), |text| say(io::Error::other(text)))
    }

    /// The `io` failure of a package that `error` kept from being read.
    pub(crate) fn of_package(PackageError::Io(error): PackageError) -> Self {
        Self::io_error(&error, |error| {
            let error = PackageError::Io(error);
            format!("the package could not be read: {error}")
        })
    }

    /// A failure with `code` that says the sentence `say` makes of `text`, the
    /// caller's or the operating system's: of its [`Echo`] in `message`, and of
    /// all of it in `detail` when that is another sentence.
    fn quoting(code: &'static str, text: &str, say: impl Fn(&str) -> String) -> Self {
        let message = say(Echo::new(text).as_str());
        let whole = say(text);
        Self {
            code,
            detail: (whole != message).then_some(whole),
            message,
        }
    }

    /// A failure with `code` that says `message`, with no `detail`.
    fn new(code: &'static str, message: String) -> Self {
        Self {
            code,
            message,
            detail: None,
        }
    }
}

impl From<Refusal> for Failure {
    /// The failure a [`Refusal`] is. The name the caller asked for is whole in
    /// `detail` when `message` quotes less than it; the name a sheet has in the
    /// workbook is not.
    fn from(refusal: Refusal) -> Self {
        let code = refusal.code();
        let asked = |name: &str, refusal: fn(String) -> Refusal| {
            Self::quoting(code, name, |name| refusal(name.to_owned()).to_string())
        };
        let echoed = |name: &str| Echo::new(name).as_str().to_owned();
        let refusal = match refusal {
            Refusal::NoSuchName(name) => return asked(&name, Refusal::NoSuchName),
            Refusal::Duplicate(name) => return asked(&name, Refusal::Duplicate),
            Refusal::NotWorksheet { name, kind } => Refusal::NotWorksheet {
                name: echoed(&name),
                kind,
            },
            Refusal::SheetUnreadable(name) => Refusal::SheetUnreadable(echoed(&name)),
            unnamed @ (Refusal::WorkbookUnreadable | Refusal::NoSuchIndex { .. }) => unnamed,
        };
        Self::new(code, refusal.to_string())
    }
}

#[cfg(test)]
mod tests;
