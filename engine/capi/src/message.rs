//! Why a call failed: the message and the detail behind
//! [`XLSX_GRAFT_ERR_IO`] and [`XLSX_GRAFT_ERR_REQUEST_INVALID`], kept per
//! thread until the next failure on the same thread replaces both.
//!
//! A failure to open a file, or options of describe_sheet whose keys
//! `SheetRequest::from_arguments` refuses, have no handle that could hold the reason, so the reason is kept
//! in a per-thread value, as `errno` is; `xlsx_graft_error_message` and
//! `xlsx_graft_error_detail` lend it out.

use crate::status::{XLSX_GRAFT_ERR_IO, XLSX_GRAFT_ERR_REQUEST_INVALID};
use std::cell::RefCell;
use std::fmt::Display;
use xlsx_graft_host::Failure;

/// Why the last failure of a thread happened.
struct Reason {
    /// One short line; empty before a failure.
    message: String,
    /// The whole of what `message` says, empty when `message` is whole.
    detail: String,
}

thread_local! {
    /// The reason of the last failure on this thread.
    static REASON: RefCell<Reason> = const {
        RefCell::new(Reason {
            message: String::new(),
            detail: String::new(),
        })
    };
}

/// The `io` [`Failure`] of the host that `error` is.
pub(crate) fn failure(error: impl Display) -> Failure {
    Failure::io_quoting(&error.to_string(), str::to_owned)
}

/// Keeps `error` as this thread's reason, and returns
/// [`XLSX_GRAFT_ERR_IO`].
pub(crate) fn failed(error: impl Display) -> i32 {
    kept(failure(error))
}

/// Keeps `failure` as this thread's reason, and returns
/// [`XLSX_GRAFT_ERR_IO`].
pub(crate) fn kept(failure: Failure) -> i32 {
    keep(failure.message, failure.detail.unwrap_or_default());
    XLSX_GRAFT_ERR_IO
}

/// Keeps `error` as this thread's message, with no detail, and returns
/// [`XLSX_GRAFT_ERR_REQUEST_INVALID`]: `SheetRequest::from_arguments`
/// refused the keys of the options of describe_sheet, and `error` says why.
pub(crate) fn refused(error: impl Display) -> i32 {
    keep(error.to_string(), String::new());
    XLSX_GRAFT_ERR_REQUEST_INVALID
}

/// Replaces this thread's reason.
fn keep(message: String, detail: String) {
    REASON.with_borrow_mut(|reason| *reason = Reason { message, detail });
}

/// This thread's message: a pointer to its UTF-8 bytes and their length,
/// alive until the next failure on this thread, or its end.
pub(crate) fn lent() -> (*const u8, usize) {
    REASON.with_borrow(|reason| (reason.message.as_ptr(), reason.message.len()))
}

/// This thread's detail, as [`lent`] lends its message.
pub(crate) fn lent_detail() -> (*const u8, usize) {
    REASON.with_borrow(|reason| (reason.detail.as_ptr(), reason.detail.len()))
}

#[cfg(test)]
mod tests;
