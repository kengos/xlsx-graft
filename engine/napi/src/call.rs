//! The one place this crate crosses into the C ABI.
//!
//! The C entry points lend pointers into memory the library owns; this module
//! copies what they lend into owned values ([`Outcome`], and the rows of
//! `book.rs` and `rows.rs`), so nothing borrowed from the library reaches
//! JavaScript.

mod book;
mod handle;
mod rows;
mod verify;
mod view;
mod write;

pub use book::{Book, Sheet, Sheets};
pub use rows::{Cell, Next, Row, Rows};
pub use verify::{check_policy, verify_bytes, verify_path};
pub use view::{describe_sheet_bytes, describe_sheet_path, tree_bytes, tree_path};
pub use write::{Finished, Write};
use xlsx_graft_capi::{
    XLSX_GRAFT_ERR_IO, XLSX_GRAFT_ERR_REQUEST_INVALID, XLSX_GRAFT_OK, xlsx_graft_error_detail,
    xlsx_graft_error_message, xlsx_graft_version,
};

/// What one call produced, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The C ABI's status code, passed through unchanged: the JS SDK maps it
    /// to a diagnostic as the other SDKs do.
    pub status: i32,
    /// The call's value, present only when `status` is `XLSX_GRAFT_OK`.
    pub value: Option<String>,
    /// Why the call failed, present only when `status` is
    /// `XLSX_GRAFT_ERR_IO` or `XLSX_GRAFT_ERR_REQUEST_INVALID`.
    pub message: Option<String>,
    /// The whole of what `message` says, present only when `message` quotes a
    /// path or a sentence of the operating system in less than the whole of it.
    pub detail: Option<String>,
}

/// The engine version, such as `"0.0.0"`.
#[must_use]
pub fn version() -> Outcome {
    let mut ptr = std::ptr::null();
    let mut len = 0;
    // SAFETY: both arguments are writable, aligned slots of the declared
    // types, which is the entry point's whole contract.
    let status = unsafe { xlsx_graft_version(&raw mut ptr, &raw mut len) };
    // SAFETY: on XLSX_GRAFT_OK the library wrote a pointer to `len` static
    // UTF-8 bytes; on any other status `read` looks at neither.
    unsafe { read(status, ptr, len) }
}

/// Copies a lent string out, when the status says one was written.
///
/// The C ABI says to read the out-parameters only on `XLSX_GRAFT_OK`, so any
/// other status, including one this crate does not know yet, comes back
/// without a value.
///
/// # Safety
///
/// When `status` is `XLSX_GRAFT_OK`, `ptr` must be non-null and point at
/// `len` readable bytes (`len` at most `isize::MAX`) that stay alive for the
/// call.
unsafe fn read(status: i32, ptr: *const u8, len: usize) -> Outcome {
    if status != XLSX_GRAFT_OK {
        let Reason { message, detail } = reason(status);
        return Outcome {
            status,
            value: None,
            message,
            detail,
        };
    }
    // SAFETY: the caller's contract for XLSX_GRAFT_OK.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    // The library documents its strings as UTF-8, so a replacement decode
    // only matters if the engine has a bug, and then it keeps the status.
    let value = String::from_utf8_lossy(bytes).into_owned();
    Outcome {
        status,
        value: Some(value),
        message: None,
        detail: None,
    }
}

/// Why a call failed, each part `None` when there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Reason {
    /// One short line.
    message: Option<String>,
    /// The whole of what `message` says, when `message` says less.
    detail: Option<String>,
}

/// Why the call failed, when `status` is `XLSX_GRAFT_ERR_IO` or
/// `XLSX_GRAFT_ERR_REQUEST_INVALID`: the C ABI's message and detail for the
/// call just made on this thread, which is the thread JavaScript runs on.
fn reason(status: i32) -> Reason {
    if status != XLSX_GRAFT_ERR_IO && status != XLSX_GRAFT_ERR_REQUEST_INVALID {
        return Reason::default();
    }
    Reason {
        message: lent(xlsx_graft_error_message),
        // The C ABI lends no bytes for a message that is whole.
        detail: lent(xlsx_graft_error_detail).filter(|detail| !detail.is_empty()),
    }
}

/// What `ask`, one of the two entry points of a call's reason, lends, copied
/// out.
fn lent(ask: unsafe extern "C" fn(*mut *const u8, *mut usize) -> i32) -> Option<String> {
    let mut ptr = std::ptr::null();
    let mut len = 0;
    // SAFETY: both arguments are writable, aligned slots of the declared
    // types.
    let read = unsafe { ask(&raw mut ptr, &raw mut len) };
    // Read only on OK, not through `read`, which would ask again for the
    // reason of a status that is not.
    (read == XLSX_GRAFT_OK).then(|| {
        // SAFETY: on XLSX_GRAFT_OK the library wrote a pointer to `len`
        // UTF-8 bytes alive until the next failure on this thread.
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        String::from_utf8_lossy(bytes).into_owned()
    })
}

/// `handle` when `status` is `XLSX_GRAFT_OK`, else null: the handle an open
/// may be taken to own. On any other status the C ABI says to read no
/// out-parameter, so it is never closed.
fn owned<T>(status: i32, handle: *mut T) -> *mut T {
    if status == XLSX_GRAFT_OK {
        return handle;
    }
    std::ptr::null_mut()
}

#[cfg(test)]
mod tests;
